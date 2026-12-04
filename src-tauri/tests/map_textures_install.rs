//! Map textures through the app's commands: the app ships them switched on, and
//! an install applies the project's map pictures after its items while its hero
//! mod never holds a map picture; switched off (a test switch), every command
//! refuses and an install says nothing of map textures. The
//! small game here has none of the listed sheets, so every row is locked and
//! no map textures file is written. One test, so the switch never flips beside
//! another test of this binary.
use deadlock_components::map_pictures::{self as switch, SHEET_CHANGED};
use deadlock_core::safety;
use deadlock_desktop::app::Application;
use deadlock_pipeline::map_package;
use deadlock_project::{item_names::ItemNameRow, map_textures::MapTextureRow, Project, Settings};
use deadlock_vpk::{write_vpk, Vpk};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures").join(name)
}
const NAMES: &str = "\u{feff}\"lang\"\r\n{\r\n\t\"Language\"\t\t\"English\"\r\n\t\"Tokens\"\r\n\t{\r\n\t\t\"upgrade_clip_size\"\t\t\"Sample Magazine\"\r\n\t}\r\n}\r\n";

fn game(temp: &Path) -> Settings {
    let tree = temp.join("game-source");
    let base = Vpk::open(fixture("components_dir.vpk")).unwrap();
    let mut paths = vec![];
    for entry in base.entries.values() {
        safety::atomic_write(&tree.join(&entry.path), base.read(&entry.path).unwrap()).unwrap();
        paths.push(entry.path.clone());
    }
    let abilities = br#"{ upgrade_clip_size = { m_eAbilityType = "EAbilityType_Item" m_eItemSlotType = "EItemSlotType_WeaponMod" m_iItemTier = "EModTier_1" } }"#;
    safety::atomic_write(&tree.join("scripts/abilities.vdata"), abilities).unwrap();
    paths.push("scripts/abilities.vdata".into());
    let pak = temp.join("deadlock/game/citadel/pak01_dir.vpk");
    fs::create_dir_all(pak.parent().unwrap()).unwrap();
    let spare = pak.with_file_name("pak42_dir.vpk");
    write_vpk(&tree, &paths, &spare, None, 2, &mut || Ok(())).unwrap();
    fs::rename(&spare, &pak).unwrap();
    let folder = deadlock_components::item_names::folder(&pak);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("citadel_gc_mod_names_english.txt"), NAMES).unwrap();
    fs::create_dir_all(temp.join("deadlock/game/citadel/addons")).unwrap();
    Settings { workspace: temp.join("workspace").display().to_string(), deadlock: temp.join("deadlock").display().to_string(), pak: pak.display().to_string(), ..Settings::default() }
}
fn project(name: &str, number: u32, picture: &str) -> Project {
    let mut project = Project::default();
    project.name = name.into();
    project.original_model = "models/heroes_staging/hornet_v3/hornet.vmdl".into();
    project.vpk_number = number;
    project.install = true;
    project.customization.enabled = Some(true);
    project.customization.model_enabled = Some(false);
    project.customization.item_names = Some(vec![ItemNameRow { item: "upgrade_clip_size".into(), enabled: true, name: "Renamed Magazine".into() }]);
    project.customization.map_textures = Some(vec![MapTextureRow { picture: picture.into(), source: Some(fixture("icons/profile.png").display().to_string()), fit: "fill".into(), enabled: true }]);
    project
}

#[test]
fn map_textures_reach_only_the_apps_map_textures_file_and_only_while_switched_on() {
    let result = std::panic::catch_unwind(run);
    switch::open_for_test(None);
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

fn run() {
    let temp = tempfile::tempdir().unwrap();
    let settings = game(temp.path());
    let app = Application::new(temp.path().join("state")).unwrap();
    app.save_settings(&settings).unwrap();
    let addons = Path::new(&settings.deadlock).join("game/citadel/addons");
    let picture = switch::catalog().sheets[0].pictures[0].id.clone();
    let saved = |p: &Project| Some(temp.path().join(format!("{}.dmb.json", p.vpk_number)));

    // The app ships the switch on.
    assert!(switch::MAP_TEXTURES && switch::on());
    // Off (a test switch): every command refuses, and an install says nothing of map textures.
    switch::open_for_test(Some(false));
    let first = project("First sample", 30, &picture);
    let refusals = [
        app.check_map_textures_file().map(|_| ()).unwrap_err(),
        app.rewrite_map_textures_file().map(|_| ()).unwrap_err(),
        app.apply_project_map_textures(first.clone(), None, vec![]).map(|_| ()).unwrap_err(),
        app.project_map_textures_state(first.clone()).map(|_| ()).unwrap_err(),
        app.take_back_map_texture(vec![first.id.clone()], picture.clone()).map(|_| ()).unwrap_err(),
        app.map_textures_counts().map(|_| ()).unwrap_err(),
        app.reset_map_textures().map(|_| ()).unwrap_err(),
        app.make_map_texture_pack(temp.path().join("pak40_dir.vpk")).map(|_| ()).unwrap_err(),
        app.map_picture_list(switch::on(), false).map(|_| ()).unwrap_err(),
        app.map_sheet_thumbnails(switch::on(), "x", 64).map(|_| ()).unwrap_err(),
    ];
    for error in refusals {
        assert_eq!(error.message, switch::MAP_TEXTURES_OFF);
    }
    let built = app.build_project(first.clone(), false, false, saved(&first)).unwrap();
    assert!(built.maps.is_none());
    let hero = built.result.installed.unwrap();
    assert!(Vpk::open(&hero).unwrap().entries.keys().all(|e| !e.ends_with(".vtex_c") || !e.contains("hideout")));
    assert!(!temp.path().join("state").join(deadlock_desktop::map_textures_file::VALUES_FILE).exists());

    // On, as the app ships: the install applies the project's map pictures after its items; this game lacks the sheet.
    switch::open_for_test(None);
    let second = project("Second sample", 31, &picture);
    let built = app.build_project(second.clone(), false, false, saved(&second)).unwrap();
    let line = built.maps.clone().unwrap();
    assert!(line.contains(&picture) && line.contains(SHEET_CHANGED), "{line}");
    let found: Vec<_> = fs::read_dir(&addons).unwrap().map(|e| e.unwrap().path()).filter(|p| map_package::holds_own_map(p)).collect();
    assert!(found.is_empty(), "nothing to hold: {found:?}");
    let check = app.check_map_textures_file().unwrap();
    assert_eq!(check.rows.len(), 1);
    assert_eq!(check.rows[0].locked.as_deref(), Some(SHEET_CHANGED));
    assert_eq!(app.map_textures_counts().unwrap().projects, 1);
    let state = app.project_map_textures_state(second.clone()).unwrap();
    assert_eq!(state.applied, [picture.clone()]);
    let empty = app.make_map_texture_pack(temp.path().join("out/pak40_dir.vpk")).unwrap_err().to_string();
    assert!(empty.contains(map_package::PACK_EMPTY), "{empty}");
    let (done, _) = app.reset_map_textures().unwrap();
    assert_eq!(done.pictures, 1);
    assert_eq!(app.project_map_textures_state(second).unwrap().taken_back, [picture]);
}
