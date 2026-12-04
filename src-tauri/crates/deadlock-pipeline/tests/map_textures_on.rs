//! Pins a hero build, its receipt and a saved project with map textures
//! switched on: byte for byte what they were before the map textures file
//! existed. A hero mod never holds a map texture, also when the project has one.
use deadlock_core::{
    process::{Runner, RunnerOptions},
    safety, CancellationToken, TimingRecorder,
};
use deadlock_pipeline::{build::BuildService, inspect::ModelPipeline};
use deadlock_project::{customization::ResourceReplacement, item_names::ItemNameRow, map_textures::MapTextureRow, Project, Settings};
use deadlock_vpk::{write_vpk, Vpk};
use std::{fs, path::Path};

const MAGAZINE: &str = "panorama/images/items/weapon/basic_magazine_psd.vtex_c";
const NAMES: &str = "\u{feff}\"lang\"\r\n{\r\n\t\"Language\"\t\t\"English\"\r\n\t\"Tokens\"\r\n\t{\r\n\t\t\"upgrade_clip_size\"\t\t\"Sample Magazine\"\r\n\t}\r\n}\r\n";

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../deadlock-components/tests/fixtures").join(name)
}
fn sha(bytes: &[u8]) -> String {
    safety::digest_reader(&mut &bytes[..], &CancellationToken::new()).unwrap()
}
/// A Panorama RGBA texture that is replaced without the resource compiler.
fn texture(size: u16) -> Vec<u8> {
    let mut data = vec![0u8; 40 + 24 + 1024 + 128];
    data[..2].copy_from_slice(&1u16.to_le_bytes());
    data[2..4].copy_from_slice(&395u16.to_le_bytes());
    data[20..22].copy_from_slice(&size.to_le_bytes());
    data[22..24].copy_from_slice(&size.to_le_bytes());
    data[24..26].copy_from_slice(&1u16.to_le_bytes());
    data[26] = 4;
    data[27] = 1;
    data[32..36].copy_from_slice(&8u32.to_le_bytes());
    data[36..40].copy_from_slice(&2u32.to_le_bytes());
    for (at, kind, offset, length) in [(40, 1u32, 20u32, 1024u32), (52, 3, 1032, 128)] {
        data[at..at + 4].copy_from_slice(&kind.to_le_bytes());
        data[at + 4..at + 8].copy_from_slice(&offset.to_le_bytes());
        data[at + 8..at + 12].copy_from_slice(&length.to_le_bytes());
    }
    data[1090..1092].copy_from_slice(&size.to_le_bytes());
    data[1092..1094].copy_from_slice(&size.to_le_bytes());
    let mut raw = vec![];
    raw.extend((28 + data.len() as u32).to_le_bytes());
    raw.extend(12u16.to_le_bytes());
    raw.extend(1u16.to_le_bytes());
    raw.extend(8u32.to_le_bytes());
    raw.extend(1u32.to_le_bytes());
    raw.extend(b"DATA");
    raw.extend(8u32.to_le_bytes());
    raw.extend((data.len() as u32).to_le_bytes());
    raw.extend(data);
    raw.extend(vec![200u8; usize::from(size) * usize::from(size) * 4]);
    raw
}

#[test]
fn with_map_textures_on_a_build_its_receipt_and_a_saved_project_are_unchanged() {
    let temp = tempfile::tempdir().unwrap();
    let token = CancellationToken::new();
    let tree = temp.path().join("game-source");
    let base = Vpk::open(fixture("components_dir.vpk")).unwrap();
    let mut paths = vec![];
    for entry in base.entries.values() {
        safety::atomic_write(&tree.join(&entry.path), base.read(&entry.path).unwrap()).unwrap();
        paths.push(entry.path.clone());
    }
    for (path, raw) in [
        ("scripts/abilities.vdata", br#"{ upgrade_clip_size = { m_eAbilityType = "EAbilityType_Item" m_eItemSlotType = "EItemSlotType_WeaponMod" m_iItemTier = "EModTier_1" m_strShopIconLarge = "file://{images}/items/weapon/basic_magazine.psd" } }"#.to_vec()),
        (MAGAZINE, texture(64)),
    ] {
        safety::atomic_write(&tree.join(path), raw).unwrap();
        paths.push(path.into());
    }
    let pak = temp.path().join("deadlock/game/citadel/pak01_dir.vpk");
    fs::create_dir_all(pak.parent().unwrap()).unwrap();
    let spare = pak.with_file_name("pak42_dir.vpk");
    write_vpk(&tree, &paths, &spare, None, 2, &mut || Ok(())).unwrap();
    fs::rename(&spare, &pak).unwrap();
    let folder = deadlock_components::item_names::folder(&pak);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("citadel_gc_mod_names_english.txt"), NAMES).unwrap();
    let mut settings = Settings::default();
    settings.workspace = temp.path().join("workspace").display().to_string();
    settings.deadlock = temp.path().join("deadlock").display().to_string();
    settings.pak = pak.display().to_string();
    fs::create_dir_all(Path::new(&settings.deadlock).join("game/citadel/addons")).unwrap();
    let projects = temp.path().join("projects");
    fs::create_dir_all(&projects).unwrap();
    let picture_path = projects.join("picture.png");
    fs::copy(fixture("icons/profile.png"), &picture_path).unwrap();
    let runner = Runner::new(temp.path().join("logs"), token.clone(), RunnerOptions::default()).unwrap();
    let clock = TimingRecorder::new("map textures off");
    let mut project = Project::default();
    project.id = "0123456789abcdef0123456789abcdef".into();
    project.name = "Sample".into();
    project.original_model = "models/heroes_staging/hornet_v3/hornet.vmdl".into();
    project.install = false;
    project.customization.enabled = Some(true);
    project.customization.model_enabled = Some(false);
    project.customization.item_icons = Some(vec![ResourceReplacement {
        enabled: Some(true),
        source: Some(picture_path.display().to_string()),
        target: Some(MAGAZINE.into()),
        fit: Some("contain".into()),
        ..Default::default()
    }]);
    project.customization.item_names = Some(vec![ItemNameRow { item: "upgrade_clip_size".into(), enabled: true, name: "Renamed Magazine".into() }]);
    let file = projects.join("sample.dmbproj");
    project.save(&file).unwrap();
    let saved = fs::read(&file).unwrap();
    let service = BuildService {
        model: ModelPipeline { settings: &settings, runner: &runner, cancel: &token, clock: &clock, log: &|_| {}, reader_root: temp.path() },
    };
    let output = service.build(&mut project, false, false).unwrap().vpk.unwrap();
    let built = Vpk::open(&output).unwrap();
    let contents: Vec<(bool, String)> = built.entries.keys().map(|p| (p.starts_with("resource/deadlock_mod_builder/"), sha(&built.read(p).unwrap()))).collect();
    drop(built);
    // The receipt as written, but for its build folder (a fresh temporary name each time).
    let mut receipt = serde_json::to_value(service.read_manifest(&project).unwrap().customization.unwrap()).unwrap();
    receipt["prepared_content"] = "".into();
    assert_eq!(serde_json::to_string(&receipt).unwrap(), RECEIPT);
    project.save(&file).unwrap();
    let saved_after = fs::read(&file).unwrap();
    let pinned = format!("{contents:?} {} {}", sha(&saved), sha(&saved_after));
    assert_eq!(pinned, PINNED, "the build and the saved project");

    // Switched on, a project with a map picture builds the same hero mod and receipt: the
    // picture goes only to the app's map textures file, at Apply or an install.
    assert!(deadlock_components::map_pictures::MAP_TEXTURES);
    let picture = deadlock_components::map_pictures::catalog().sheets[0].pictures[0].id.clone();
    project.customization.map_textures = Some(vec![MapTextureRow { picture, source: Some(picture_path.display().to_string()), fit: "fill".into(), enabled: true }]);
    fs::remove_file(&output).unwrap();
    let output = service.build(&mut project, false, false).unwrap().vpk.unwrap();
    let built = Vpk::open(&output).unwrap();
    let with_map: Vec<(bool, String)> = built.entries.keys().map(|p| (p.starts_with("resource/deadlock_mod_builder/"), sha(&built.read(p).unwrap()))).collect();
    drop(built);
    assert_eq!(with_map, contents, "a hero mod never holds a map picture");
    let mut receipt = serde_json::to_value(service.read_manifest(&project).unwrap().customization.unwrap()).unwrap();
    receipt["prepared_content"] = "".into();
    assert_eq!(serde_json::to_string(&receipt).unwrap(), RECEIPT);
}
const RECEIPT: &str = r#"{"schema":1,"hero_path":"models/heroes_staging/hornet_v3/hornet.vmdl","model_enabled":false,"icons":{"version":1,"entries":[],"native_validated":false,"in_game_validated":false},"item_icons":{"version":1,"entries":[],"native_validated":false,"in_game_validated":false},"animations":{"files":[],"compile_sources":[],"replacements":[]},"effects":{"schema":1,"kind":"effects","hero_path":"models/heroes_staging/hornet_v3/hornet.vmdl","entries":[],"native_validated":false,"in_game_validated":false},"audio":{"schema":1,"kind":"audio","hero_path":"models/heroes_staging/hornet_v3/hornet.vmdl","entries":[],"native_validated":false,"in_game_validated":false},"materials":{"schema":1,"policy":"compiled-material-parameters-v1","hero_path":"models/heroes_staging/hornet_v3/hornet.vmdl","entries":[]},"effect_edits":{"schema":1,"policy":"effect-edit-v1","hero_path":"models/heroes_staging/hornet_v3/hornet.vmdl","trees":[],"entries":[]},"hero_tags":{"rows":[],"files":[],"marker":"resource/deadlock_mod_builder/0123456789abcdef0123456789abcdef.txt"},"items_file":{"pictures":["panorama/images/items/weapon/basic_magazine_psd.vtex_c"],"names":[{"item":"upgrade_clip_size","enabled":true,"name":"Renamed Magazine"}]},"files":{"resource/deadlock_mod_builder/0123456789abcdef0123456789abcdef.txt":"1dfa55fe89f9f0314ab4565d51789f13ac0c8082c8bb84829a8f7252d76c5080"},"original_resources":{},"prepared_content":"","clothing":null,"native_validated":false,"in_game_validated":false}"#;
/// The mod's one file (the marker) and the saved project's digest before and after the build.
const PINNED: &str = "[(true, \"1dfa55fe89f9f0314ab4565d51789f13ac0c8082c8bb84829a8f7252d76c5080\")] 36ef3e86e9be95978d31f1c4e4abecfe402717c3cb8b84dfb76c232fa4db6191 36ef3e86e9be95978d31f1c4e4abecfe402717c3cb8b84dfb76c232fa4db6191";
