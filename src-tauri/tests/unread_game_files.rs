//! While the game is being updated, some of its files cannot be opened. What
//! the app reads then is not its answer for later calls: once the files can be
//! read again, the next call reads them, although the game archive's list of
//! files has not changed. Each kept answer has its own test.
#![cfg(windows)]
use deadlock_desktop::{app::Application, catalogs::ExtraPreviewRequest};
use deadlock_project::{Project, Settings};
use deadlock_resource::{binary, Kind, Value};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

const HERO: &str = "models/heroes_staging/hornet_v3/hornet.vmdl_c";
const CLIP_HERO: &str = "models/heroes_wip/test/test.vmdl_c";
const OTHER_HERO: &str = "models/heroes_wip/abrams/abrams.vmdl_c";
const SKELETON: &str = "animation/test/hero.vnmskel_c";
const CLIP: &str = "models/heroes_wip/test/idle.vnmclip_c";
const ICON: &str = "panorama/images/heroes/vindicta_png.vtex_c";
const ITEM: &str = "panorama/images/items/weapon/basic_magazine_psd.vtex_c";
const SOUND: &str = "sounds/heroes/hornet/voice.vsnd_c";
const EFFECT: &str = "particles/heroes/hornet/card.vpcf_c";
const JET: &str = "particles/abilities/jets/jet_launch.vpcf_c";
const OBJECT: &str = "models/abilities/sample_turret.vmdl_c";
const NAME: &str = "panorama/images/heroes/hero_names/sample.vsvg_c";
const LOGO: &str = deadlock_components::name_pictures::LOGO_STYLE;
const ROSTER: &str = deadlock_components::name_pictures::ROSTER_STYLE;
const HEROES: &str = "scripts/heroes.vdata_c";
const ABILITIES: &str = "scripts/abilities.vdata_c";

/// The effect `hero_sample` plays all the time, on the attachment of a bone the model carries.
const LAMP: &str = "particles/ambient/sample_lamp.vpcf_c";
const GUN: &str = "models/weapons/hornet/hornet_gun.vmdl_c";
/// The hero's decompiled mesh with a bone that the replacement model does not have.
const BASE_MESH: &str = "secondary/chain.dmx";
const BASE_BONE: &str = "dmb_secondary_garment_mid";
const NEW_MESH: &str = "hair_motion/mixed.dmx";
#[path = "../crates/deadlock-components/tests/support/menu_map.rs"]
mod menu_map;

/// The kept answers are the process's: one test at a time.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}
fn value(v: &Json) -> Value {
    Value::new(match v {
        Json::String(s) => Kind::String(s.clone()),
        Json::Array(a) => Kind::Array(a.iter().map(value).collect()),
        Json::Object(o) => Kind::Object(o.iter().map(|(k, v)| (k.clone(), value(v))).collect()),
        Json::Number(n) => n.as_i64().map_or_else(|| Kind::F64(n.as_f64().unwrap()), Kind::I64),
        _ => Kind::Null,
    })
}
fn definition(v: &Json) -> Vec<u8> {
    resource(3, binary::encode(&value(v), [0; 16]).unwrap())
}
/// A compiled file of one DATA block.
fn resource(version: u16, data: Vec<u8>) -> Vec<u8> {
    let mut raw = vec![];
    raw.extend(((28 + data.len()) as u32).to_le_bytes());
    raw.extend([12u16.to_le_bytes(), version.to_le_bytes()].concat());
    raw.extend([8u32.to_le_bytes(), 1u32.to_le_bytes()].concat());
    raw.extend(b"DATA");
    raw.extend([8u32.to_le_bytes(), (data.len() as u32).to_le_bytes()].concat());
    raw.extend(data);
    raw
}
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}
/// A hero's name picture as the game stores it: a checksum, an empty table, the SVG text.
fn name_picture(svg: &str) -> Vec<u8> {
    resource(2, [crc32(svg.as_bytes()).to_le_bytes().to_vec(), vec![0, 0], svg.as_bytes().to_vec()].concat())
}
/// A compiled stylesheet: four bytes, an empty table, the text.
fn style(text: &str) -> Vec<u8> {
    resource(2, [vec![7, 7, 7, 7, 0, 0], text.as_bytes().to_vec()].concat())
}
fn names(rows: &[(&str, &str)]) -> String {
    let rows: String = rows.iter().map(|(k, v)| format!("\t\t\"{k}\" \"{v}\"\r\n")).collect();
    format!("\u{feff}\"lang\"\r\n{{\r\n\t\"Tokens\"\r\n\t{{\r\n{rows}\t}}\r\n}}\r\n")
}

struct Game {
    app: Application,
    project: Project,
    pak: PathBuf,
    parts: BTreeMap<String, PathBuf>,
    _temp: tempfile::TempDir,
}
impl Game {
    /// A small game whose every file is in a numbered package file of its own, as the game's
    /// files lie in `pak01_000.vpk` and on beside the list in `pak01_dir.vpk`.
    fn new() -> Self {
        Self::with(vec![])
    }
    /// The small game with more files, or with other contents of its own.
    fn with(more: Vec<(String, Vec<u8>)>) -> Self {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures");
        let read = |name: &str| fs::read(fixtures.join(name)).unwrap();
        let base = deadlock_vpk::Vpk::open(fixtures.join("components_dir.vpk")).unwrap();
        let mut files: BTreeMap<String, Vec<u8>> = base.entries.values().map(|e| (e.path.clone(), base.read(&e.path).unwrap())).collect();
        let hero = HERO.trim_end_matches("_c");
        let heroes = json!({"hero_sample": {
            "m_strModelName": hero,
            "m_mapBoundAbilities": {"ESlot_Signature_1": "ability_sample_jet"},
            "m_vecHeroTags": ["#Citadel_Sample_HeroTag_1", "#Citadel_Sample_HeroTag_2", "#Citadel_Sample_HeroTag_3"],
            "m_hAmbientParticle": LAMP.trim_end_matches("_c"),
            "m_vecAmbientParticleSettings": [{"m_nCP": 1, "m_strAttachmentName": "lamp_fx"}],
            "m_strLogoImageEnglish": "file://{images}/heroes/hero_names/sample.svg"
        }});
        let abilities = json!({
            "ability_sample_jet": {"m_eAbilityType": "EAbilityType_Signature", "m_LaunchParticle": JET.trim_end_matches("_c"), "m_strTurretModel": OBJECT.trim_end_matches("_c")},
            "upgrade_clip_size": {"m_eAbilityType": "EAbilityType_Item", "m_eItemSlotType": "EItemSlotType_WeaponMod", "m_iItemTier": "EModTier_1", "m_strShopIconLarge": "file://{images}/items/weapon/basic_magazine.psd"}
        });
        for (path, raw) in [
            (HEROES, definition(&heroes)),
            (ABILITIES, definition(&abilities)),
            (ICON, read("icons/embedded.vtex_c")),
            (ITEM, read("icons/embedded.vtex_c")),
            (SOUND, read("sound-data.bin")),
            (EFFECT, read("particle.bin")),
            (JET, read("particle.bin")),
            (LAMP, definition(&json!({"_class": "CParticleSystemDefinition", "m_Initializers": [{"_class": "C_INIT_CreateWithinSphereTransform", "m_TransformInput": {"m_nControlPoint": 1}}]}))),
            (GUN, base.read(CLIP_HERO).unwrap()),
            (OTHER_HERO, base.read(CLIP_HERO).unwrap()),
            (SKELETON, definition(&json!({"m_ID": SKELETON.trim_end_matches("_c"), "m_boneIDs": ["pelvis"], "m_parentIndices": [-1], "m_parentSpaceReferencePose": [[0.0, 0.0, 40.0, 1.0, 0.0, 0.0, 0.0, 1.0]]}))),
            (NAME, name_picture("<svg width=\"500\" height=\"100\" viewBox=\"0 0 500 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0L4 1\"/></svg>")),
            (LOGO, style("CitadelHeroLogo{flow-children: down;}#LogoImage{max-width: 600px;height: 240px;}")),
            (ROSTER, style("#HeroInfo{flow-children: down;width: 600px;}#HeroInfo .HeroNameContainer #HeroLogo{vertical-align: center;max-width: 500px;}")),
            (OBJECT, base.read(CLIP_HERO).unwrap()),
        ] {
            files.insert(path.into(), raw);
        }
        files.extend(more);
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("deadlock/game/citadel");
        fs::create_dir_all(&folder).unwrap();
        let (mut tree, mut parts) = (vec![], BTreeMap::new());
        for (i, (path, raw)) in files.iter().enumerate() {
            let part = folder.join(format!("pak01_{i:03}.vpk"));
            fs::write(&part, raw).unwrap();
            let (dir, file) = path.rsplit_once('/').unwrap();
            let (stem, ext) = file.rsplit_once('.').unwrap();
            for text in [ext, dir, stem] {
                tree.extend([text.as_bytes(), b"\0"].concat());
            }
            tree.extend(crc32(raw).to_le_bytes());
            tree.extend([0u16.to_le_bytes(), (i as u16).to_le_bytes()].concat());
            tree.extend([0u32.to_le_bytes(), (raw.len() as u32).to_le_bytes()].concat());
            tree.extend([0xff, 0xff, 0, 0]);
            parts.insert(path.clone(), part);
        }
        tree.push(0);
        let mut raw = [0x55aa1234u32.to_le_bytes(), 1u32.to_le_bytes(), (tree.len() as u32).to_le_bytes()].concat();
        raw.extend(tree);
        let pak = folder.join("pak01_dir.vpk");
        fs::write(&pak, raw).unwrap();
        let text = |name: &str, rows: &[(&str, &str)]| {
            let path = folder.join("resource/localization").join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, names(rows)).unwrap();
        };
        text("citadel_gc_mod_names/citadel_gc_mod_names_english.txt", &[("upgrade_clip_size", "Sample Clip")]);
        text("citadel_gc_mod_names/citadel_gc_mod_names_schinese.txt", &[("upgrade_clip_size", "样本")]);
        let tags = [("Citadel_Sample_HeroTag_1", "One"), ("Citadel_Sample_HeroTag_2", "Two"), ("Citadel_Sample_HeroTag_3", "Three"), ("ability_sample_jet", "Sample Jet")];
        text("citadel_heroes/citadel_heroes_english.txt", &tags);
        text("citadel_heroes/citadel_heroes_schinese.txt", &tags);
        menu_map::write_map(&folder, "sample", &[menu_map::entity("prop_dynamic", CLIP_HERO.trim_end_matches("_c"), [0.; 3], 0.), menu_map::entity("point_camera", "", [80., 0., 60.], 180.).with("FOV", "55")]);
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = Settings::default();
        settings.pak = pak.display().to_string();
        app.save_settings(&settings).unwrap();
        let mut project = Project::default();
        project.original_model = HERO.into();
        Self { app, project, pak, parts, _temp: temp }
    }
    /// The package file of `path`, held by another program until the answer is dropped.
    fn held(&self, path: &str) -> File {
        match self.parts.get(path) {
            Some(part) => Self::hold(part),
            None => Self::hold(&self.pak.with_file_name("maps").join("ui/hero_prefabs").join(format!("{path}.vpk"))),
        }
    }
    fn held_text(&self, name: &str) -> File {
        Self::hold(&self.pak.with_file_name("resource").join("localization").join(name))
    }
    fn hold(path: &Path) -> File {
        OpenOptions::new().read(true).share_mode(0).open(path).unwrap()
    }
    /// The selection maps beside the package, by name.
    fn maps(&self) -> Vec<String> {
        vec!["sample".into()]
    }
    /// The project with a prepared model, and the hero's decompiled model in the workspace.
    fn replace_model(&mut self) {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-cloth-authoring/tests/fixtures");
        let mut settings = self.app.settings().unwrap();
        settings.workspace = self._temp.path().join("workspace").display().to_string();
        self.app.save_settings(&settings).unwrap();
        let model = self.pak.with_file_name("prepared.dmx");
        fs::copy(fixtures.join(NEW_MESH), &model).unwrap();
        self.project.dmx = model.display().to_string();
        self.project.meshes.insert("body".into(), deadlock_project::MeshMapping::One("@disable".into()));
        let base = Path::new(&settings.workspace).join(&self.project.id).join("base");
        let source = base.join(self.project.source_model());
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::copy(fixtures.join(BASE_MESH), base.join("body.dmx")).unwrap();
        fs::write(source, format!("<!-- kv3 encoding:text:version{{e21c7f3c-8a33-41c5-9977-a76d3a32aa0d}} format:modeldoc28:version{{fb63b6ca-f435-4aa0-a2c7-c66ddc651dca}} -->\n{{ rootNode = {{ _class = \"RootNode\" children = [{{ _class = \"RenderMeshFile\" name = \"body\" filename = \"body.dmx\" }}, {{ _class = \"Attachment\" name = \"lamp_fx\" parent_bone = \"{BASE_BONE}\" }}] }} }}")).unwrap();
    }
    /// What the scan of the installed mods says of a mod with one of the game's effect files.
    fn scan(&self) -> String {
        let root = self._temp.path().join("installed");
        let addons = root.join("game/citadel/addons");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&addons).unwrap();
        let stage = root.join("stage");
        let file = stage.join(JET);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"effect").unwrap();
        deadlock_vpk::write_vpk(&stage, &[JET.to_owned()], &addons.join("pak05_dir.vpk"), None, 2, &mut || Ok(())).unwrap();
        let settings = Settings { deadlock: root.display().to_string(), pak: self.pak.display().to_string(), ..Settings::default() };
        serde_json::to_string(&deadlock_pipeline::mod_update::scan(&settings, &deadlock_core::CancellationToken::new()).unwrap()[0].contents).unwrap()
    }
    /// The package files of `paths`, taken away under another name.
    fn away(&self, paths: &[&str]) -> Vec<PathBuf> {
        let files: Vec<_> = paths.iter().map(|p| self.parts[*p].clone()).collect();
        files.iter().for_each(|f| fs::rename(f, f.with_extension("away")).unwrap());
        files
    }
    /// A copy of the game's clip outside the game, as a file the user chose.
    fn clip_file(&self) -> PathBuf {
        let file = self.pak.with_file_name("chosen.vnmclip_c");
        if !file.is_file() {
            fs::copy(&self.parts[CLIP], &file).unwrap();
        }
        file
    }
    fn back(&self, files: Vec<PathBuf>) {
        files.iter().for_each(|f| fs::rename(f.with_extension("away"), f).unwrap());
    }
    fn preview(&self, kind: &str, target: &str) -> Result<Vec<u8>, String> {
        let request = ExtraPreviewRequest { hero_path: HERO.into(), target: target.into(), kind: kind.into(), source: None, fit: None, audio_fit: None, max_dimension: Some(64), name_layout: None, name_area: None };
        self.app.preview_extra(request).map_err(|e| e.message)
    }
    fn effects(&self) -> Vec<String> {
        self.app.effect_trees(self.project.clone()).unwrap().trees.into_iter().map(|t| t.target).collect()
    }
}

#[test]
fn a_game_that_can_be_read_is_whole() {
    let _alone = alone();
    let game = Game::new();
    let catalog = game.app.discover_extras(game.project.clone()).unwrap();
    assert!(catalog.icons.iter().any(|r| r.target == ICON && r.supported), "{:?}", catalog.icons);
    assert!(catalog.audio.iter().any(|r| r.target == SOUND && r.supported), "{:?}", catalog.audio);
    for effect in [EFFECT, JET] {
        assert!(catalog.effects.iter().any(|r| r.target == effect && r.supported), "{:?}", catalog.effects);
        assert!(game.effects().iter().any(|t| t == effect), "{:?}", game.effects());
    }
}

#[test]
fn the_effects_that_only_the_ability_definitions_name_are_listed_by_the_next_read() {
    let _alone = alone();
    let game = Game::new();
    let held = game.held(HEROES);
    game.app.discover_extras(game.project.clone()).unwrap();
    drop(held);
    let catalog = game.app.discover_extras(game.project.clone()).unwrap();
    assert!(catalog.effects.iter().any(|r| r.target == JET), "{:?}", catalog.effects);
}

#[test]
fn the_effect_list_of_a_half_read_catalog_is_read_again() {
    let _alone = alone();
    let game = Game::new();
    let held = [game.held(HERO), game.held(EFFECT), game.held(HEROES)];
    game.app.discover_extras(game.project.clone()).unwrap();
    drop(held);
    let effects = game.effects();
    assert!([EFFECT, JET].iter().all(|e| effects.iter().any(|t| t == e)), "{effects:?}");
}

#[test]
fn names_that_could_not_be_read_are_in_the_next_effect_list() {
    let _alone = alone();
    let game = Game::new();
    game.app.discover_extras(game.project.clone()).unwrap();
    let held = [game.held_text("citadel_heroes/citadel_heroes_english.txt"), game.held_text("citadel_gc_mod_names/citadel_gc_mod_names_english.txt")];
    assert!(!game.app.effect_trees(game.project.clone()).unwrap().sources.names);
    drop(held);
    assert!(game.app.effect_trees(game.project.clone()).unwrap().sources.names);
}

#[test]
fn an_effect_file_that_cannot_be_read_leaves_no_effect_list() {
    let _alone = alone();
    let game = Game::new();
    game.app.discover_extras(game.project.clone()).unwrap();
    let held = game.held(JET);
    assert!(game.app.effect_trees(game.project.clone()).is_err());
    drop(held);
    assert!(game.effects().iter().any(|t| t == JET));
}

/// The same words whether a program holds the package file or it is not there, as in the middle
/// of an update: the technical message goes to the details.
#[test]
fn an_effect_list_that_cannot_be_read_says_that_the_game_may_be_updating() {
    let _alone = alone();
    let game = Game::new();
    game.app.discover_extras(game.project.clone()).unwrap();
    let refused = || game.app.effect_trees(game.project.clone()).unwrap_err();
    let held = game.held(JET);
    assert_eq!(refused().message, deadlock_desktop::catalogs::EFFECTS_UNREAD);
    drop(held);
    let away = game.away(&[JET]);
    let error = refused();
    assert_eq!(error.message, deadlock_desktop::catalogs::EFFECTS_UNREAD);
    assert!(error.details.contains("pak01_"), "{}", error.details);
    game.back(away);
    assert!(game.effects().iter().any(|t| t == JET));
}

/// The same when the files were missing or held before the hero's assets were loaded.
#[test]
fn an_effect_list_asked_after_a_half_read_catalog_says_that_the_game_may_be_updating() {
    let _alone = alone();
    let refused = |game: &Game, state: &str| {
        assert!(game.app.discover_extras(game.project.clone()).unwrap().unread > 0, "{state}");
        match game.app.effect_trees(game.project.clone()) {
            Ok(effects) => panic!("{state}: {} effects", effects.trees.len()),
            Err(error) => {
                assert_eq!(error.message, deadlock_desktop::catalogs::EFFECTS_UNREAD, "{state}: {}", error.details);
                assert!(error.help.unwrap().steps[0].contains("Steam has finished updating"), "{state}");
            }
        }
    };
    let whole = |game: &Game, state: &str| {
        let effects = game.effects();
        assert!([EFFECT, JET].iter().all(|e| effects.iter().any(|t| t == e)), "{state}: {effects:?}");
    };
    let game = Game::new();
    let every: Vec<&str> = game.parts.keys().map(String::as_str).collect();
    let away = game.away(&every);
    refused(&game, "all missing");
    game.back(away);
    whole(&game, "all missing");
    for path in [HERO, EFFECT, HEROES] {
        let game = Game::new();
        let held = game.held(path);
        refused(&game, path);
        drop(held);
        whole(&game, path);
    }
}

/// What the page asks when a tab is opened while it shows a list that is not complete.
#[test]
fn a_half_read_catalog_can_be_read_again_once_the_files_are_back() {
    let _alone = alone();
    let game = Game::new();
    let readable = || game.app.extras_readable(game.project.clone()).unwrap();
    let away = game.away(&[ICON, SOUND]);
    let catalog = game.app.discover_extras(game.project.clone()).unwrap();
    assert!(catalog.unread > 0);
    assert_eq!(serde_json::to_value(&catalog).unwrap()["unread"], catalog.unread);
    assert!(!readable(), "the files are not back");
    game.back(away);
    assert!(readable(), "the files are back");
    let held = game.held(ICON);
    assert!(!readable(), "a program holds one of them");
    drop(held);
    // The effect list loads the assets again by itself: the page's lists are older than those.
    game.effects();
    let held = game.held(ICON);
    assert!(readable(), "a whole catalog is loaded already");
    drop(held);
    assert_eq!(game.app.discover_extras(game.project.clone()).unwrap().unread, 0);
}

/// An update that is done has a new list of files, and may leave old numbered files out.
#[test]
fn a_half_read_catalog_can_be_read_again_after_the_games_list_changed() {
    let _alone = alone();
    let game = Game::new();
    let _away = game.away(&[ICON]);
    game.app.discover_extras(game.project.clone()).unwrap();
    assert!(!game.app.extras_readable(game.project.clone()).unwrap());
    let list = OpenOptions::new().write(true).open(&game.pak).unwrap();
    list.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60)).unwrap();
    drop(list);
    assert!(game.app.extras_readable(game.project.clone()).unwrap());
}

#[test]
fn a_name_area_that_could_not_be_read_is_read_by_the_next_preview() {
    let _alone = alone();
    let game = Game::new();
    game.app.discover_extras(game.project.clone()).unwrap();
    let picture = game.pak.with_file_name("name.svg");
    fs::write(&picture, "<svg width=\"200\" height=\"100\" viewBox=\"0 0 200 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0H200V100H0Z\"/></svg>").unwrap();
    let read = || {
        let request = ExtraPreviewRequest { hero_path: HERO.into(), target: NAME.into(), kind: "icons".into(), source: Some(picture.display().to_string()), fit: None, audio_fit: None, max_dimension: Some(64), name_layout: None, name_area: None };
        let raw = game.app.preview_extra(request).unwrap();
        let length = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
        let head: Json = serde_json::from_slice(&raw[4..4 + length]).unwrap();
        head["details"]["area_read"].as_bool().unwrap()
    };
    let held = game.held(LOGO);
    assert!(!read());
    drop(held);
    assert!(read());
}

#[test]
fn a_half_read_catalog_says_so_and_its_previews_ask_for_a_reload() {
    let _alone = alone();
    let game = Game::new();
    let held = [game.held(ICON), game.held(SOUND)];
    let catalog = game.app.discover_extras(game.project.clone()).unwrap();
    drop(held);
    assert!(!catalog.icons.iter().any(|r| r.target == ICON && r.supported));
    assert!(catalog.warnings.iter().any(|w| w.contains("could not be read")), "{:?}", catalog.warnings);
    for (kind, target) in [("icons", ICON), ("audio", SOUND), ("materials", "models/heroes_staging/hornet_v3/materials/body.vmat_c")] {
        assert_eq!(game.preview(kind, target).unwrap_err(), "Reload character assets", "{kind}");
    }
    let catalog = game.app.discover_extras(game.project.clone()).unwrap();
    assert!(!catalog.warnings.iter().any(|w| w.contains("could not be read")), "{:?}", catalog.warnings);
    game.preview("icons", ICON).unwrap();
    game.preview("audio", SOUND).unwrap();
    assert_ne!(game.preview("icons", "panorama/images/other.vtex_c").unwrap_err(), "Reload character assets", "a whole catalog holds every asset");
}

#[test]
fn item_pictures_and_names_that_could_not_be_read_are_in_the_next_item_list() {
    let _alone = alone();
    let game = Game::new();
    let held = game.held(ITEM);
    let first = game.app.item_catalog(false).unwrap();
    assert!(!first.items.iter().any(|i| i.target == ITEM && i.supported));
    assert!(first.warnings.iter().any(|w| w.contains("could not be read")), "{:?}", first.warnings);
    drop(held);
    let next = game.app.item_catalog(false).unwrap();
    assert!(next.items.iter().any(|i| i.target == ITEM && i.supported), "{:?}", next.items);

    let game = Game::new();
    let held = game.held_text("citadel_gc_mod_names/citadel_gc_mod_names_english.txt");
    game.app.item_catalog(false).unwrap();
    drop(held);
    assert!(game.app.item_catalog(false).unwrap().names_found);
}

#[test]
fn item_names_that_could_not_be_read_are_in_the_next_answer() {
    let _alone = alone();
    let game = Game::new();
    let held = game.held_text("citadel_gc_mod_names/citadel_gc_mod_names_english.txt");
    assert!(!game.app.item_names_state(&[]).unwrap().game.found);
    drop(held);
    assert!(game.app.item_names_state(&[]).unwrap().game.found);
}

#[test]
fn names_in_the_interface_language_that_could_not_be_read_are_in_the_next_answer() {
    let _alone = alone();
    let game = Game::new();
    let held = game.held_text("citadel_gc_mod_names/citadel_gc_mod_names_schinese.txt");
    assert!(game.app.game_names("zh-CN").unwrap().items.is_empty());
    drop(held);
    assert_eq!(game.app.game_names("zh-CN").unwrap().items.len(), 1);
}

#[test]
fn hero_tags_that_could_not_be_read_are_in_the_next_answer() {
    let _alone = alone();
    let game = Game::new();
    let held = game.held(HEROES);
    assert!(!game.app.hero_tags_state(HERO).unwrap().game.settable);
    drop(held);
    assert!(game.app.hero_tags_state(HERO).unwrap().game.settable, "the definitions");

    let game = Game::new();
    let held = game.held_text("citadel_heroes/citadel_heroes_english.txt");
    assert!(!game.app.hero_tags_state(HERO).unwrap().game.settable);
    drop(held);
    assert!(game.app.hero_tags_state(HERO).unwrap().game.settable, "the text file");
}

#[test]
fn ability_objects_that_could_not_be_read_are_in_the_next_list() {
    let _alone = alone();
    let whole = Game::new();
    let whole = serde_json::to_value(whole.app.ability_object_catalog(whole.project.clone(), false).unwrap()).unwrap();
    assert!(whole["rows"].as_array().unwrap().iter().any(|r| OBJECT.starts_with(r["target"].as_str().unwrap())), "{whole}");
    let game = Game::new();
    let held = [game.held(OBJECT), game.held(JET), game.held_text("citadel_heroes/citadel_heroes_english.txt")];
    let first = serde_json::to_value(game.app.ability_object_catalog(game.project.clone(), false).unwrap()).unwrap();
    assert_ne!(first, whole);
    drop(held);
    assert_eq!(serde_json::to_value(game.app.ability_object_catalog(game.project.clone(), false).unwrap()).unwrap(), whole);
}

/// Whichever of the game's files could not be read: an answer is refused, or it is whole, or it
/// says that it is not (`unread`) and is read again.
fn next_is_whole(list: &dyn Fn(&Game) -> Option<Json>) {
    let first = Game::new();
    let whole = list(&first).unwrap();
    assert_eq!(whole["unread"], 0, "{whole}");
    let maps = first.maps();
    for path in first.parts.keys().map(String::as_str).chain(maps.iter().map(String::as_str)) {
        let game = Game::new();
        let held = game.held(path);
        if let Some(half) = list(&game) {
            assert!(half == whole || half["unread"].as_u64().unwrap() > 0, "{path}: {half}");
        }
        drop(held);
        assert_eq!(list(&game).as_ref(), Some(&whole), "{path}");
    }
}
fn clip_project() -> Project {
    let mut project = Project::default();
    project.original_model = CLIP_HERO.into();
    project
}

#[test]
fn clips_that_could_not_be_read_are_in_the_next_list() {
    let _alone = alone();
    let list = |game: &Game| game.app.motion_catalog(clip_project(), false).ok().map(|list| serde_json::to_value(list).unwrap());
    assert!(list(&Game::new()).unwrap()["select_view"].is_object(), "the selection map's camera");
    next_is_whole(&list);
}

#[test]
fn what_can_be_taken_for_a_clip_says_when_it_was_half_read() {
    let _alone = alone();
    next_is_whole(&|game| game.app.taken_clip_check(clip_project(), CLIP.into()).ok().map(|check| serde_json::to_value(check).unwrap()));
}

#[test]
fn the_clips_to_take_say_when_they_were_half_read() {
    let _alone = alone();
    next_is_whole(&|game| game.app.taken_clip_sources(clip_project(), CLIP.into(), CLIP_HERO.trim_end_matches("_c").into()).ok().map(|sources| serde_json::to_value(sources).unwrap()));
}

/// The camera of the selection map decides whether a pose can be turned towards it: without the
/// map both answers say that they were half-read, also when nothing else in them is different.
#[test]
fn the_answers_for_a_clip_count_a_selection_map_that_could_not_be_read() {
    let _alone = alone();
    let game = Game::new();
    let unread = || {
        let check = game.app.taken_clip_check(clip_project(), CLIP.into()).unwrap().unread;
        let sources = game.app.taken_clip_sources(clip_project(), CLIP.into(), CLIP_HERO.trim_end_matches("_c").into()).unwrap().unread;
        (check > 0, sources > 0)
    };
    let held = game.held(&game.maps()[0]);
    assert_eq!(unread(), (true, true));
    drop(held);
    assert_eq!(unread(), (false, false));
}

/// The hero's own definition names the selection map: one that is not there is counted like one
/// that is held, and the list made without it is not kept.
#[test]
fn the_answers_for_a_clip_count_a_selection_map_that_is_gone() {
    let _alone = alone();
    let heroes = json!({"hero_clips": {"m_strModelName": CLIP_HERO.trim_end_matches("_c"), "m_strUIPortraitMap": "maps/ui/hero_prefabs/sample.vmap"}});
    let game = Game::with(vec![(HEROES.into(), definition(&heroes))]);
    let unread = || {
        let list = game.app.motion_catalog(clip_project(), false).unwrap();
        let check = game.app.taken_clip_check(clip_project(), CLIP.into()).unwrap().unread;
        let sources = game.app.taken_clip_sources(clip_project(), CLIP.into(), CLIP_HERO.trim_end_matches("_c").into()).unwrap().unread;
        (list.unread > 0, check > 0, sources > 0, list.select_view.is_some())
    };
    let map = game.pak.with_file_name("maps").join("ui/hero_prefabs/sample.vpk");
    let away = map.with_extension("away");
    fs::rename(&map, &away).unwrap();
    assert_eq!(unread(), (true, true, true, false));
    fs::rename(&away, &map).unwrap();
    assert_eq!(unread(), (false, false, false, true));
}

/// A compiled file that names other files, with a DATA block when it has data.
fn naming(references: &[String], data: Option<&Json>) -> Vec<u8> {
    let rows: Vec<_> = references.iter().map(|r| (deadlock_vpk::resource_id(r), r.clone())).collect();
    let mut blocks = vec![(b"RERL", deadlock_components::texture_recolor::reference_table(&rows))];
    blocks.extend(data.map(|d| (b"DATA", binary::encode(&value(d), [0; 16]).unwrap())));
    let mut raw = vec![0u8; 16 + 12 * blocks.len()];
    raw[4..6].copy_from_slice(&12u16.to_le_bytes());
    raw[8..12].copy_from_slice(&8u32.to_le_bytes());
    raw[12..16].copy_from_slice(&(blocks.len() as u32).to_le_bytes());
    for (i, (name, block)) in blocks.iter().enumerate() {
        raw.resize(raw.len().next_multiple_of(16), 0);
        let (at, start) = (16 + 12 * i, raw.len());
        raw[at..at + 4].copy_from_slice(*name);
        raw[at + 4..at + 8].copy_from_slice(&((start - at - 4) as u32).to_le_bytes());
        raw[at + 8..at + 12].copy_from_slice(&(block.len() as u32).to_le_bytes());
        raw.extend(block);
    }
    let size = raw.len() as u32;
    raw[..4].copy_from_slice(&size.to_le_bytes());
    raw
}
/// With an installed game that is whole, a mod with silent sounds and a name picture that fills the
/// name area is built for each hero: no read of the game fails on the way. `DMB_PAK` is only read.
#[test]
#[ignore = "needs DMB_PAK (the game's pak01_dir.vpk) and DMB_HEROES"]
fn an_installed_game_has_every_file_a_build_needs() {
    use deadlock_project::name_pictures::{NameLayout, NameMode, NamePictureRow};
    let _alone = alone();
    let (Ok(pak), Ok(wanted)) = (std::env::var("DMB_PAK"), std::env::var("DMB_HEROES")) else { return };
    let roster = deadlock_components::heroes::roster().unwrap();
    for name in wanted.split(',') {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = Settings::default();
        settings.pak = pak.clone();
        settings.workspace = temp.path().join("workspace").display().to_string();
        app.save_settings(&settings).unwrap();
        let picture = temp.path().join("name.svg");
        fs::write(&picture, "<svg width=\"200\" height=\"100\" viewBox=\"0 0 200 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0H200V100H0Z\"/></svg>").unwrap();
        let mut project = Project::default();
        project.original_model = roster.iter().find(|h| h.name == name).unwrap_or_else(|| panic!("no hero {name}")).path.clone();
        project.install = false;
        project.customization.enabled = Some(true);
        project.customization.model_enabled = Some(false);
        let catalog = app.discover_extras(project.clone()).unwrap();
        let silent = catalog.audio.iter().filter(|r| r.supported).take(3).map(|r| deadlock_project::customization::ResourceReplacement { enabled: Some(true), target: Some(r.target.clone()), silence: Some(true), allow_shared: Some(true), ..Default::default() }).collect();
        project.customization.audio = Some(silent);
        let archive = deadlock_vpk::Vpk::open(&pak).unwrap();
        let names = deadlock_components::name_pictures::names_of(&archive, &project.original_model, &deadlock_components::CancellationToken::new()).unwrap();
        project.customization.name_pictures = Some(vec![NamePictureRow { target: names.english, enabled: true, source: picture.display().to_string(), original_sha256: None, layout: Some(NameLayout { mode: NameMode::Fill, ..Default::default() }) }]);
        app.inspect_project(project.clone()).unwrap_or_else(|e| panic!("{name}: {} {}", e.message, e.details));
        let built = app.build_project(project, false, false, None).unwrap_or_else(|e| panic!("{name}: {} {}", e.message, e.details));
        assert!(Path::new(&built.result.vpk.unwrap()).is_file(), "{name}");
    }
}

/// Two heroes with the clips of a whole set each: some beside the model, some that only a graph
/// names, some that only a graph named by that graph names, and a clip of the menu graph.
fn game_with_sets() -> Game {
    game_with_sets_changed(|_| {})
}
fn game_with_sets_changed(change: impl Fn(&mut Vec<(String, Vec<u8>)>)) -> Game {
    let clip = {
        let game = Game::new();
        fs::read(&game.parts[CLIP]).unwrap()
    };
    let mut files = vec![];
    for (model, name) in [(CLIP_HERO, "test"), (OTHER_HERO, "abrams")] {
        let folder = model.rsplit_once('/').unwrap().0;
        let moves = format!("animation/{name}/moves");
        let graph = |g: &str| format!("animation/{name}/{g}.vnmgraph");
        for path in [format!("{folder}/dash_ground"), format!("{folder}/dash_air_forward"), format!("{moves}/dash_air_back"), format!("{moves}/dash_air_left"), format!("{moves}/dash_air_right"), format!("{moves}/menu_idle")] {
            files.push((format!("{path}.vnmclip_c"), clip.clone()));
        }
        let clips = |list: &[&str]| list.iter().map(|c| format!("{moves}/{c}.vnmclip")).collect::<Vec<_>>();
        files.push((format!("{}_c", graph("air")), naming(&clips(&["dash_air_left", "dash_air_right"]), None)));
        files.push((format!("{}_c", graph("main")), naming(&[clips(&["dash_air_back"]), vec![graph("air")]].concat(), None)));
        files.push((format!("{}_c", graph("menu")), naming(&clips(&["menu_idle"]), None)));
        let data = json!({"m_animGraph2Refs": [{"m_sIdentifier": "ui", "m_hGraph": graph("menu")}]});
        files.push((model.to_string(), naming(&[SKELETON.trim_end_matches("_c").to_string(), graph("main"), graph("menu")], Some(&data))));
    }
    change(&mut files);
    Game::with(files)
}

/// With any one file of the game held or missing, the clips to take are refused, or they are all
/// there with every member of the set, as with every file: `unread` in an answer counts what is
/// not in it (the camera of the selection screen, the other heroes that use a clip).
#[test]
fn an_answer_with_the_clips_to_take_never_has_fewer_of_them() {
    the_clips_to_take_with_one_file_taken_away(false);
}
/// The same while the project's own list of clips was read whole before and is kept.
#[test]
#[ignore = "takes half a minute"]
fn an_answer_with_the_clips_to_take_never_has_fewer_of_them_beside_a_kept_list() {
    the_clips_to_take_with_one_file_taken_away(true);
}
fn the_clips_to_take_with_one_file_taken_away(own_list_kept: bool) {
    let _alone = alone();
    let target = "models/heroes_wip/test/dash_ground.vnmclip_c";
    let ask = |game: &Game, hero: &str| game.app.taken_clip_sources(clip_project(), target.into(), hero.trim_end_matches("_c").into());
    let said = |answer: &deadlock_desktop::taken_clips::TakenSources| json!([answer.clips, answer.set]);
    let sample = game_with_sets();
    let maps = sample.pak.with_file_name("maps");
    let base = sample.pak.parent().unwrap().to_path_buf();
    let mut files: Vec<PathBuf> = walk(&base).into_iter().map(|f| f.strip_prefix(&base).unwrap().to_path_buf()).collect();
    files.sort();
    assert!(files.len() > sample.parts.len() + 4 && maps.is_dir(), "the list, the selection map and the texts too: {files:?}");
    let name_of = |file: &Path| sample.parts.iter().find(|(_, part)| part.file_name() == file.file_name()).map_or(file.display().to_string(), |(path, _)| path.clone());
    let (mut fewer, mut refused, mut half_read) = (vec![], vec![], 0);
    for hero in [CLIP_HERO, OTHER_HERO] {
        let whole = ask(&sample, hero).unwrap();
        assert_eq!(whole.unread, 0);
        assert!(whole.clips.len() >= 6, "{:?}", whole.clips);
        if hero == OTHER_HERO {
            let set = whole.set.as_ref().unwrap();
            assert!(set.members.len() == 5 && set.members.iter().all(|m| m.usable && m.target.is_some() && m.clip.is_some()), "{set:?}");
        }
        for file in &files {
            for how in [Taken::Closed, Taken::Gone] {
                let game = game_with_sets();
                if own_list_kept {
                    assert_eq!(game.app.motion_catalog(clip_project(), false).unwrap().unread, 0);
                }
                let held = how.take(&game.pak.with_file_name(file));
                let key = format!("{hero} | {} | {how:?}", name_of(file));
                match ask(&game, hero) {
                    Err(_) => refused.push(key),
                    Ok(answer) => {
                        half_read += usize::from(answer.unread > 0);
                        if said(&answer) != said(&whole) {
                            fewer.push(format!("{key}: unread {} {}", answer.unread, said(&answer)));
                        }
                    }
                }
                drop(held);
            }
        }
    }
    assert!(fewer.is_empty(), "{fewer:#?}");
    let was_refused = |file: &str| refused.iter().any(|key| key.contains(file));
    // The project's own files are read again only without its kept list.
    let own: &[&str] = if own_list_kept { &[] } else { &["test/dash_air_forward.vnmclip_c", "animation/test/main.vnmgraph_c", CLIP_HERO] };
    for file in ["abrams/moves/dash_air_left.vnmclip_c", "animation/abrams/air.vnmgraph_c", OTHER_HERO].iter().chain(own) {
        assert!(was_refused(file), "{file}: {refused:#?}");
    }
    assert!(half_read > 0, "an answer that says something could not be read");
}
/// The hero's arm poses are made from every clip its graphs name: with a file of one of them that
/// cannot be read there are none, not poses of the other clips.
#[test]
fn arm_poses_are_refused_when_a_file_of_one_clip_cannot_be_read() {
    let _alone = alone();
    let own = "animation/test/lone.vnmskel_c";
    let game = game_with_sets_changed(|files| {
        let clip = &mut files.iter_mut().find(|(path, _)| path == "animation/test/moves/dash_air_left.vnmclip_c").unwrap().1;
        let (from, to) = (SKELETON.trim_end_matches("_c").as_bytes(), own.trim_end_matches("_c").as_bytes());
        let places: Vec<usize> = (0..=clip.len() - from.len()).filter(|at| clip[*at..].starts_with(from)).collect();
        assert!(!places.is_empty() && from.len() == to.len());
        for at in places {
            clip[at..at + to.len()].copy_from_slice(to);
        }
        let graphs = ["animation/test/main.vnmgraph", "animation/test/menu.vnmgraph"];
        let names = [SKELETON.trim_end_matches("_c"), own.trim_end_matches("_c"), graphs[0], graphs[1]].map(str::to_owned);
        let menu = json!({"m_animGraph2Refs": [{"m_sIdentifier": "ui", "m_hGraph": graphs[1]}]});
        files.iter_mut().find(|(path, _)| path == CLIP_HERO).unwrap().1 = naming(&names, Some(&menu));
        files.push((own.into(), definition(&json!({"m_ID": own.trim_end_matches("_c"), "m_boneIDs": ["pelvis"], "m_parentIndices": [-1], "m_parentSpaceReferencePose": [[0.0, 0.0, 40.0, 1.0, 0.0, 0.0, 0.0, 1.0]]}))));
    });
    let archive = deadlock_vpk::Vpk::open(&game.pak).unwrap();
    let skeleton = deadlock_skeleton::Skeleton { names: vec!["pelvis".into()], parents: vec![-1], positions: vec![[0.; 3]], rotations: vec![[0., 0., 0., 1.]], scales: vec![1.], flags: vec![0] };
    let poses = || deadlock_pipeline::own_arms_poses::sample(&archive, CLIP_HERO, &skeleton, &BTreeMap::new(), &deadlock_core::CancellationToken::new()).map(|p| (p.clips, p.skipped));
    let (clips, skipped) = poses().unwrap();
    assert!(clips.len() > 1 && clips.iter().any(|c| c.ends_with("dash_air_left.vnmclip_c")) && skipped.is_empty(), "{clips:?} {skipped:?}");
    let held = game.held(own);
    let error = poses().unwrap_err().to_string();
    assert!(error.contains(deadlock_components::unread::UNREAD), "{error}");
    // What the preparation's answer says: a held file is the game being updated, a game that is not there is not.
    use deadlock_preparation::own_arms::Fallback;
    let reason = |pak: &Path| deadlock_pipeline::own_arms_poses::from_game(pak, CLIP_HERO, &skeleton, &BTreeMap::new(), &deadlock_core::CancellationToken::new()).map(|p| p.clips).map_err(|(reason, _)| reason);
    assert_eq!(reason(&game.pak), Err(Fallback::GameUnread));
    drop(held);
    assert_eq!(poses().unwrap().0, clips);
    assert_eq!(reason(&game.pak), Ok(clips));
    assert_eq!(reason(&game.pak.with_file_name("none_dir.vpk")), Err(Fallback::Poses));
    drop(archive);
    let _held = Game::hold(&game.pak);
    assert_eq!(reason(&game.pak), Err(Fallback::GameUnread));
}

/// One held file that many rows of a list hang on is one line of the log, with their number.
#[test]
fn a_held_file_is_one_line_of_the_log_for_all_its_rows() {
    let _alone = alone();
    let game = Game::new();
    let _held = game.held(CLIP_HERO);
    let heroes = game.app.taken_clip_heroes(clip_project()).unwrap();
    let rows = heroes.rows.iter().filter(|r| r.reason.as_deref().is_some_and(|t| t.contains(deadlock_components::unread::UNREAD))).count();
    assert!(rows > 1, "{rows}");
    let part = game.parts[CLIP_HERO].file_name().unwrap().to_str().unwrap();
    let log = game.app.log_text().unwrap();
    let lines: Vec<&str> = log.lines().filter(|line| line.contains(part)).collect();
    assert!(lines.len() == 1 && lines[0].contains(&format!("({rows} entries)")), "{rows} rows: {lines:#?}");
}

/// Every file under `folder`.
fn walk(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).flat_map(|p| if p.is_dir() { walk(&p) } else { vec![p] }).collect()
}

/// This hero's own list is whole and kept; the list of the hero the clip is taken from is half-read.
#[test]
fn the_clips_to_take_count_what_could_not_be_read_for_the_other_hero() {
    let _alone = alone();
    let game = Game::new();
    assert_eq!(game.app.motion_catalog(clip_project(), false).unwrap().unread, 0);
    let unread = || game.app.taken_clip_sources(clip_project(), CLIP.into(), OTHER_HERO.trim_end_matches("_c").into()).unwrap().unread;
    let held = game.held(&game.maps()[0]);
    assert!(unread() > 0);
    drop(held);
    assert_eq!(unread(), 0);
}

/// A game without selection maps has whole lists; a place of the maps that cannot be listed is counted.
#[test]
fn a_game_without_selection_maps_has_a_whole_clip_list() {
    let _alone = alone();
    let maps = |game: &Game| game.pak.with_file_name("maps").join("ui/hero_prefabs");
    let unread = |game: &Game| game.app.motion_catalog(clip_project(), false).unwrap().unread;
    let none = Game::new();
    fs::remove_dir_all(maps(&none)).unwrap();
    assert_eq!(unread(&none), 0);
    let closed = Game::new();
    fs::remove_dir_all(maps(&closed)).unwrap();
    fs::write(maps(&closed), b"").unwrap();
    assert!(unread(&closed) > 0);
}

#[test]
fn the_models_to_choose_a_hero_from_say_when_they_were_half_read() {
    let _alone = alone();
    let list = |game: &Game| Some(serde_json::to_value(game.app.heroes(false).unwrap()).unwrap());
    assert!(list(&Game::new()).unwrap()["rows"].as_array().unwrap().iter().any(|row| row["game"].is_object()), "what the game does with a model");
    next_is_whole(&list);
}

/// The gun models come from the names in the game's list of files alone: no file has to be read,
/// so the first one, which the page chooses, is the same during an update.
#[test]
fn the_gun_models_of_a_hero_need_no_other_file_of_the_game() {
    let _alone = alone();
    let game = Game::new();
    let list = || serde_json::to_value(game.app.discover_weapon_models(game.project.clone()).unwrap()).unwrap();
    let whole = list();
    assert_eq!(whole[0]["path"], GUN.trim_end_matches("_c"), "{whole}");
    let away = game.away(&game.parts.keys().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(list(), whole);
    game.back(away);
}

/// Installed mods say whose files they hold, also after a scan made while the definitions could not be read.
#[test]
fn the_heroes_of_an_installed_mod_are_named_by_the_next_scan() {
    let _alone = alone();
    let whole = {
        let game = Game::new();
        game.scan()
    };
    assert!(whole.contains("Vindicta"), "{whole}");
    for path in [HEROES, ABILITIES] {
        let game = Game::new();
        let held = game.held(path);
        assert_ne!(game.scan(), whole, "{path}");
        drop(held);
        assert_eq!(game.scan(), whole, "{path}");
    }
}

/// Extras → Effects: the effects of parts the replacement model removes.
#[test]
fn effects_of_removed_parts_that_could_not_be_read_are_in_the_next_note() {
    let _alone = alone();
    for path in [LAMP, HEROES] {
        let mut game = Game::new();
        game.replace_model();
        game.app.discover_extras(game.project.clone()).unwrap();
        let ask = || game.app.ambient_effects(game.project.clone()).unwrap().into_iter().map(|part| part.tree).collect::<Vec<_>>();
        let held = game.held(path);
        assert!(ask().is_empty(), "{path}");
        drop(held);
        assert_eq!(ask(), [LAMP], "{path}");
    }
}

#[test]
fn heroes_whose_files_could_not_be_read_are_in_the_next_list_to_take_a_clip_from() {
    let _alone = alone();
    next_is_whole(&|game| game.app.taken_clip_heroes(clip_project()).ok().map(|list| serde_json::to_value(list).unwrap()));
}

/// Every list made from an installed game that is not being changed is whole and kept:
/// no read of a listed file fails. `DMB_PAK`: the game's `pak01_dir.vpk` (only read);
/// `DMB_HEROES`: the heroes' names, separated by commas.
#[test]
#[ignore = "needs DMB_PAK (the game's pak01_dir.vpk) and DMB_HEROES"]
fn an_installed_game_is_read_whole() {
    use deadlock_components::{ability_objects, effect_catalog, effect_trees::HeroEffects, engine_archive, hero_clips, hero_tags, item_icons, name_pictures, resources, unread::Since, CancellationToken};
    let _alone = alone();
    let (Ok(pak), Ok(wanted)) = (std::env::var("DMB_PAK"), std::env::var("DMB_HEROES")) else { return };
    let temp = tempfile::tempdir().unwrap();
    let app = Application::new(temp.path().join("state")).unwrap();
    let mut settings = Settings::default();
    settings.pak = pak.clone();
    settings.workspace = temp.path().join("workspace").display().to_string();
    app.save_settings(&settings).unwrap();
    let cancel = CancellationToken::new();
    let mut whole = true;
    for name in wanted.split(',') {
        let hero = deadlock_components::heroes::roster().unwrap().into_iter().find(|h| h.name == name).unwrap().path;
        let archive = deadlock_vpk::Vpk::open(&pak).unwrap();
        let since = Since::now(Some(&archive));
        let mut say = |what: &str, count: usize| {
            println!("{name}: {what}: {count}; failed reads so far: {}", since.count(Some(&archive)));
            whole &= since.count(Some(&archive)) == 0;
        };
        let rows = resources::discover(&archive, &hero, resources::ResourceKind::Effects, &cancel).unwrap();
        say("effect files", rows.len());
        let index = effect_catalog::game_index(&archive, &cancel).unwrap();
        let effects = HeroEffects::build(&archive, &hero, &rows, &index, &cancel).unwrap();
        say("effects", effects.trees.trees.len());
        say("failed reads of the effects, the index and the engine's archive", effects.unread + index.unread);
        assert!(engine_archive(Path::new(&pak)).is_some());
        say("objects", ability_objects::catalog(&archive, &hero, &cancel).unwrap().rows.len());
        say("items", item_icons::catalog(&archive, &item_icons::Names::beside(Path::new(&pak)), &cancel).unwrap().items.len());
        say("tags", hero_tags::game_tags(&archive, &hero).tags.len());
        say("heroes to take a clip from", hero_clips::source_heroes(&archive, &hero, &cancel).unwrap().len());
        let names = name_pictures::names_of(&archive, &hero, &cancel).unwrap();
        say("name area read", usize::from(name_pictures::hero_area(&archive, &names.hero).read));

        let mut project = Project::default();
        project.original_model = hero.clone();
        for round in ["first", "second"] {
            let time = std::time::Instant::now();
            let catalog = app.discover_extras(project.clone()).unwrap();
            println!("{name}: {round}: icons {}, sounds {}, effects {}, colors {}, failed reads {}, {:.2} s; notes {:?}", catalog.icons.len(), catalog.audio.len(), catalog.effects.len(), catalog.materials.len(), catalog.unread, time.elapsed().as_secs_f64(), catalog.warnings);
            for (kind, rows) in [("sounds", &catalog.audio), ("effects", &catalog.effects)] {
                println!("{name}: {kind} not offered {:?}", rows.iter().filter(|r| !r.supported).map(|r| (&r.target, &r.reason)).take(5).collect::<Vec<_>>());
            }
            whole &= catalog.unread == 0;
            let timed = |what: &str, run: &dyn Fn() -> usize| {
                let time = std::time::Instant::now();
                let count = run();
                println!("{name}: {round}: {what} {count}, {:.3} s", time.elapsed().as_secs_f64());
            };
            timed("effect list", &|| app.effect_trees(project.clone()).unwrap().trees.len());
            timed("objects", &|| app.ability_object_catalog(project.clone(), false).unwrap().rows.len());
            timed("items", &|| {
                let items = app.item_catalog(false).unwrap();
                println!("item notes {:?}", items.warnings);
                items.items.len()
            });
            timed("item names", &|| app.item_names_state(&[]).unwrap().game.names.len());
            timed("tags", &|| app.hero_tags_state(&hero).unwrap().game.tags.len());
            timed("names in Chinese", &|| app.game_names("zh-CN").unwrap().heroes.len());
            timed("heroes to take a clip from", &|| app.taken_clip_heroes(project.clone()).unwrap().rows.len());
        }
    }
    assert!(whole, "a read of a listed file failed");
}

/// The effect list of the app is refused for no hero of an installed game that is not being
/// changed: the heroes of `DMB_HEROES` as the Effects tab asks for it, then every hero of the
/// roster from the same parts. `DMB_PAK` is only read.
#[test]
#[ignore = "needs DMB_PAK (the game's pak01_dir.vpk) and DMB_HEROES"]
fn an_installed_game_has_an_effect_list_for_every_hero() {
    use deadlock_components::{effect_catalog, effect_trees::HeroEffects, resources, CancellationToken};
    let _alone = alone();
    let (Ok(pak), Ok(wanted)) = (std::env::var("DMB_PAK"), std::env::var("DMB_HEROES")) else { return };
    let temp = tempfile::tempdir().unwrap();
    let app = Application::new(temp.path().join("state")).unwrap();
    let mut settings = Settings::default();
    settings.pak = pak.clone();
    settings.workspace = temp.path().join("workspace").display().to_string();
    app.save_settings(&settings).unwrap();
    let roster = deadlock_components::heroes::roster().unwrap();
    let mut faults = vec![];
    for name in wanted.split(',') {
        let mut project = Project::default();
        project.original_model = roster.iter().find(|h| h.name == name).unwrap_or_else(|| panic!("no hero {name}")).path.clone();
        let catalog = app.discover_extras(project.clone()).unwrap();
        let answer = app.effect_trees(project).map(|e| e.trees.len()).map_err(|e| format!("{} {}", e.message, e.details));
        println!("{name}: effects {answer:?}; effect files {}, sounds {}, failed reads {}, notes {:?}", catalog.effects.len(), catalog.audio.len(), catalog.unread, catalog.warnings);
        if catalog.unread > 0 || !matches!(answer, Ok(1..)) {
            faults.push(name.to_owned());
        }
    }
    let cancel = CancellationToken::new();
    let archive = deadlock_vpk::Vpk::open(&pak).unwrap();
    let index = effect_catalog::game_index(&archive, &cancel).unwrap();
    for hero in &roster {
        if !archive.entries.contains_key(&deadlock_core::text::casefold(&deadlock_components::compiled(&hero.path).unwrap())) {
            println!("every hero: {}: its model is not in this game", hero.name);
            continue;
        }
        let before = archive.unread();
        let made = resources::discover(&archive, &hero.path, resources::ResourceKind::Effects, &cancel)
            .and_then(|rows| Ok((rows.len(), HeroEffects::build(&archive, &hero.path, &rows, &index, &cancel)?)))
            .map(|(rows, e)| (rows, e.trees.trees.len(), e.unread));
        let failed = archive.unread() - before;
        println!("every hero: {}: effect files, effects, unread {:?}; failed reads {failed}", hero.name, made.as_ref().map_err(|e| e.to_string()));
        if failed > 0 || !matches!(made, Ok((1.., 1.., 0))) {
            faults.push(hero.name.clone());
        }
    }
    assert!(faults.is_empty(), "{faults:?}");
}

/// The clip lists, the models to choose a hero from and what can be taken for a clip are whole for
/// the heroes of `DMB_HEROES` in an installed game that is not being changed. `DMB_PAK` is only read.
#[test]
#[ignore = "needs DMB_PAK (the game's pak01_dir.vpk) and DMB_HEROES"]
fn an_installed_game_has_whole_clip_lists() {
    let _alone = alone();
    let (Ok(pak), Ok(wanted)) = (std::env::var("DMB_PAK"), std::env::var("DMB_HEROES")) else { return };
    let temp = tempfile::tempdir().unwrap();
    let app = Application::new(temp.path().join("state")).unwrap();
    let mut settings = Settings::default();
    settings.pak = pak;
    settings.workspace = temp.path().join("workspace").display().to_string();
    app.save_settings(&settings).unwrap();
    let models = app.heroes(false).unwrap();
    println!("models {}, with the game's choice {}, failed reads {}", models.rows.len(), models.rows.iter().filter(|m| m.game.is_some()).count(), models.unread);
    let mut failed = models.unread;
    let roster = deadlock_components::heroes::roster().unwrap();
    for name in wanted.split(',') {
        let mut project = Project::default();
        project.original_model = roster.iter().find(|h| h.name == name).unwrap_or_else(|| panic!("no hero {name}")).path.clone();
        let time = std::time::Instant::now();
        let clips = app.motion_catalog(project.clone(), false).unwrap();
        let first = time.elapsed().as_secs_f64();
        let time = std::time::Instant::now();
        app.motion_catalog(project.clone(), false).unwrap();
        let second = time.elapsed().as_secs_f64();
        let heroes = app.taken_clip_heroes(project.clone()).unwrap();
        let clip = clips.animations.iter().find(|c| c.details.menu_screen.is_some()).unwrap_or(&clips.animations[0]).row.target.clone();
        let check = app.taken_clip_check(project.clone(), clip.clone()).unwrap();
        println!("{name}: clips {}, camera {}, failed reads {}, {first:.2} s and {second:.3} s; heroes {} ({}), check ({})", clips.animations.len(), clips.select_view.is_some(), clips.unread, heroes.rows.len(), heroes.unread, check.unread);
        failed += clips.unread + heroes.unread + check.unread;
        match heroes.rows.iter().find(|h| h.usable) {
            Some(other) => {
                let sources = app.taken_clip_sources(project, clip, other.hero.clone()).unwrap();
                println!("{name}: clips to take {} ({})", sources.clips.len(), sources.unread);
                failed += sources.unread;
            }
            None => println!("{name}: no hero to take a clip from: {:?}", heroes.rows[0].reason),
        }
    }
    assert_eq!(failed, 0);
}

/// Every text in an answer.
fn strings(value: &Json, out: &mut Vec<String>) {
    match value {
        Json::String(text) => out.push(text.clone()),
        Json::Array(rows) => rows.iter().for_each(|v| strings(v, out)),
        Json::Object(rows) => rows.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

/// The picture of an item whose package file is held was not changed by the game.
#[test]
fn an_item_picture_that_cannot_be_read_is_not_a_changed_game() {
    let _alone = alone();
    let game = Game::new();
    game.app.item_catalog(true).unwrap();
    let request: ExtraPreviewRequest = serde_json::from_value(json!({"hero_path": HERO, "target": ITEM, "kind": "icon"})).unwrap();
    let held = game.held(ITEM);
    let error = game.app.preview_item_icon(&request).unwrap_err();
    assert_eq!(error.message, deadlock_desktop::catalogs::EFFECTS_UNREAD, "{}", error.details);
    assert!(error.details.contains("(os error 32)"), "{}", error.details);
    drop(held);
    game.app.preview_item_icon(&request).unwrap();
}

/// An object whose own file is held is missing from the list for that reason, not for a change of
/// the game; which objects can be replaced is told from a list made from all files.
#[test]
fn an_ability_object_that_cannot_be_read_is_not_one_the_game_changed() {
    let _alone = alone();
    let game = Game::new();
    let ask = || game.app.ability_object_motion(game.project.clone(), OBJECT.trim_end_matches("_c").into(), None).unwrap_err().message;
    let held = game.held(OBJECT);
    assert_eq!(ask(), deadlock_desktop::catalogs::EFFECTS_UNREAD);
    drop(held);
    assert_eq!(ask(), deadlock_components::ability_objects::NOT_OFFERED, "with every file, this object has no form that can be replaced");
}

/// A list with parts left out says so in the app's words; what the system said of the file stands
/// in the log.
#[test]
fn the_path_behind_a_note_of_a_half_read_list_is_in_the_log() {
    let _alone = alone();
    let game = Game::new();
    let _held = game.held(HEROES);
    let found = game.app.discover_extras(game.project.clone()).unwrap();
    assert!(found.warnings.iter().any(|w| w.contains(deadlock_desktop::catalogs::EFFECTS_UNREAD) && w.contains("Name-based images are still shown")), "{:?}", found.warnings);
    assert!(found.warnings.iter().all(|w| !w.contains("(os error") && !w.contains('\n')), "{:?}", found.warnings);
    let part = game.parts[HEROES].file_name().unwrap().to_str().unwrap();
    assert!(game.app.log_text().unwrap().lines().any(|line| line.contains(part) && line.contains("(os error 32)")));
}

/// Whichever file of the game another program holds, or is missing: no page is given a path or the
/// system's own sentence, as the reason or in an answer's notes. The reason has a sentence of its
/// own, in Chinese too, and the path stands in the details.
#[test]
fn no_reason_is_the_path_of_a_game_file() {
    let _alone = alone();
    let taken = deadlock_project::customization::ResourceReplacement { enabled: Some(true), target: Some(CLIP.into()), taken: Some(deadlock_project::taken_clip::TakenClip::new(OTHER_HERO.trim_end_matches("_c"), CLIP)), ..Default::default() };
    type Ask<'a> = (&'a str, Box<dyn Fn(&Game) -> Result<Json, deadlock_desktop::app::AppError> + 'a>);
    let own = CLIP_HERO.trim_end_matches("_c");
    fn answer<T: serde::Serialize>(asked: deadlock_desktop::app::Result<T>) -> deadlock_desktop::app::Result<Json> {
        asked.map(|value| serde_json::to_value(value).unwrap())
    }
    let asks: Vec<Ask> = vec![
        ("motion_catalog", Box::new(|g| answer(g.app.motion_catalog(clip_project(), true)))),
        ("item_catalog", Box::new(|g| answer(g.app.item_catalog(true)))),
        ("taken_clip_heroes", Box::new(|g| answer(g.app.taken_clip_heroes(clip_project())))),
        ("taken_clip_check", Box::new(|g| answer(g.app.taken_clip_check(clip_project(), CLIP.into())))),
        ("taken_clip_sources", Box::new(|g| answer(g.app.taken_clip_sources(clip_project(), CLIP.into(), OTHER_HERO.trim_end_matches("_c").into())))),
        ("taken_clip_report", Box::new(|g| answer(g.app.taken_clip_report(clip_project(), CLIP.into(), taken.clone())))),
        ("made_clip_check", Box::new(|g| answer(g.app.made_clip_check(clip_project(), CLIP.into())))),
        ("clip_fit", Box::new(|g| answer(g.app.clip_fit(clip_project(), CLIP.into(), g.clip_file().display().to_string())))),
        ("discover_extras", Box::new(|g| answer(g.app.discover_extras(g.project.clone())))),
        ("effect_trees", Box::new(|g| g.app.discover_extras(g.project.clone()).and_then(|_| answer(g.app.effect_trees(g.project.clone()))))),
        ("ability_object_catalog", Box::new(|g| answer(g.app.ability_object_catalog(g.project.clone(), true)))),
        ("ability_object_motion", Box::new(|g| answer(g.app.ability_object_motion(g.project.clone(), OBJECT.trim_end_matches("_c").into(), None)))),
        ("discover_variants", Box::new(|g| answer(g.app.discover_variants(g.project.clone())))),
        ("discover_weapon_models", Box::new(|g| answer(g.app.discover_weapon_models(g.project.clone())))),
        ("heroes", Box::new(|g| answer(g.app.heroes(true)))),
        ("hero_proportions", Box::new(|g| answer(g.app.hero_proportions(own)))),
        ("hero_tags_state", Box::new(|g| answer(g.app.hero_tags_state(HERO)))),
        ("name_area_state", Box::new(|g| answer(g.app.name_area_state(HERO, "")))),
        ("hero_colors_state", Box::new(|g| answer(g.app.hero_colors_state(HERO, "")))),
        ("item_names_state", Box::new(|g| answer(g.app.item_names_state(&[])))),
        ("game_names", Box::new(|g| answer(g.app.game_names("zh-CN")))),
        ("app_volume_sample", Box::new(|g| answer(g.app.app_volume_sample()))),
        ("map_picture_list", Box::new(|g| answer(g.app.map_picture_list(true, true)))),
        ("installed_mods", Box::new(|g| answer(g.app.installed_mods()))),
        ("project_items_state", Box::new(|g| answer(g.app.project_items_state(g.project.clone())))),
    ];
    let mut said = std::collections::BTreeSet::new();
    let mut raw = vec![];
    let parts: Vec<String> = Game::new().parts.keys().cloned().chain(["the list".to_owned()]).collect();
    for part in &parts {
        for held in [true, false] {
            let game = Game::new();
            game.clip_file();
            let path = game.parts.get(part).unwrap_or(&game.pak).clone();
            let _held = held.then(|| Game::hold(&path));
            if !held {
                fs::remove_file(&path).unwrap();
            }
            for (name, ask) in &asks {
                let error = match ask(&game) {
                    Ok(value) => {
                        let mut texts = vec![];
                        strings(&value, &mut texts);
                        raw.extend(texts.iter().filter(|t| [".vpk: ", "(os error"].iter().any(|text| t.contains(text))).map(|t| format!("{name}, {part}, held {held}, in the answer: {t}")));
                        continue;
                    }
                    Err(error) => error,
                };
                said.insert(format!("{name}: {}", error.message.replace(&*game.pak.parent().unwrap().display().to_string(), "...")));
                if [".vpk: ", "(os error"].iter().any(|text| error.message.contains(text)) {
                    raw.push(format!("{name}, {part}, held {held}: {}", error.message));
                } else if error.message == deadlock_desktop::catalogs::EFFECTS_UNREAD {
                    assert!(held || game.parts.contains_key(part), "{name}: a missing list of files is a question for Settings");
                    assert!(error.translations.contains_key("zh-CN") && error.help.is_some() && error.kind == "validation", "{name}, {part}: {error:?}");
                }
            }
        }
    }
    assert!(raw.is_empty(), "{} of them: {raw:#?}", raw.len());
    for name in ["motion_catalog", "item_catalog", "taken_clip_check", "taken_clip_sources", "taken_clip_report", "ability_object_motion"] {
        assert!(said.contains(&format!("{name}: {}", deadlock_desktop::catalogs::EFFECTS_UNREAD)), "{name}");
    }
}

/// How another program has a file: with no other opening allowed, as the running game has an
/// installed mod (others may read it), or it is not there.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Taken { Closed, Playing, Gone }
impl Taken {
    fn take(self, path: &Path) -> Option<File> {
        match self {
            Taken::Closed => Some(Game::hold(path)),
            Taken::Playing => Some(OpenOptions::new().read(true).share_mode(1).open(path).unwrap()),
            Taken::Gone => {
                fs::remove_file(path).unwrap();
                None
            }
        }
    }
}
impl Game {
    /// The game's folder and a workspace in Settings, two mods in addons (`pak05`, and one in
    /// numbered files under the number of the game's own package).
    fn with_mods(&self) -> PathBuf {
        let mut settings = self.app.settings().unwrap();
        settings.deadlock = self._temp.path().join("deadlock").display().to_string();
        settings.workspace = self._temp.path().join("workspace").display().to_string();
        self.app.save_settings(&settings).unwrap();
        let addons = self.pak.with_file_name("addons");
        fs::create_dir_all(&addons).unwrap();
        let stage = self._temp.path().join("stage");
        fs::create_dir_all(stage.join(JET).parent().unwrap()).unwrap();
        fs::write(stage.join(JET), b"effect").unwrap();
        deadlock_vpk::write_vpk(&stage, &[JET.to_owned()], &addons.join("pak05_dir.vpk"), None, 2, &mut || Ok(())).unwrap();
        for file in self.parts.values().chain([&self.pak]) {
            fs::copy(file, addons.join(file.file_name().unwrap())).unwrap();
        }
        addons
    }
    /// A project of the hero with a name picture of the user's, built without the model compiler.
    fn picture_project(&self) -> Project {
        let picture = self._temp.path().join("name.svg");
        fs::write(&picture, "<svg width=\"200\" height=\"100\" viewBox=\"0 0 200 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0H200V100H0Z\"/></svg>").unwrap();
        let mut project = self.project.clone();
        project.vpk_number = 5;
        project.install = true;
        project.customization.enabled = Some(true);
        project.customization.model_enabled = Some(false);
        project.customization.name_pictures = Some(vec![deadlock_project::name_pictures::NamePictureRow { target: NAME.into(), enabled: true, source: picture.display().to_string(), original_sha256: None, layout: None }]);
        project
    }
}
fn files_under(folder: &Path) -> Vec<String> {
    let mut found = vec![];
    let mut open = vec![folder.to_owned()];
    while let Some(folder) = open.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.path().is_dir() { open.push(entry.path()) } else { found.push(entry.path().display().to_string()) }
        }
    }
    found.sort();
    found
}

/// Everything a command says of its answer: the reason and its details, or the answer itself.
fn told<T>(answer: Result<T, deadlock_desktop::app::AppError>, text: impl Fn(T) -> String) -> (String, String) {
    match answer {
        Ok(value) => ("ok".into(), text(value)),
        Err(error) => (error.message, error.details),
    }
}

/// A mod in the game's addons folder that another program holds, that the running game holds, or
/// that is gone: no command says that the game is being updated, also of a mod with the number of
/// the game's own package.
#[test]
fn an_installed_mod_that_cannot_be_read_is_not_the_game_being_updated() {
    let _alone = alone();
    let json = |value: serde_json::Value| value.to_string();
    for (file, how) in ["pak05_dir.vpk", "pak01_dir.vpk", "pak01_003.vpk"].into_iter().flat_map(|f| [Taken::Closed, Taken::Playing, Taken::Gone].map(|h| (f, h))) {
        let game = Game::new();
        let addons = game.with_mods();
        let mut own = game.picture_project();
        own.install = false;
        let built = game.app.build_project(own, false, false, None).unwrap();
        let (vpk, mut project) = (PathBuf::from(built.result.vpk.unwrap()), built.project);
        project.install = true;
        let path = addons.join(file);
        let before = fs::read(&path).unwrap();
        let held = how.take(&path);
        let answers = [
            ("installed_mods", told(game.app.installed_mods(), |v| json(v.iter().map(|m| json!([m.installed.file, m.installed.unreadable, m.installed.note])).collect()))),
            ("update_installed_mods", told(game.app.update_installed_mods(vec![path.clone()]), |v| json(serde_json::to_value(v).unwrap()))),
            ("addons_target", told(game.app.addons_target(Some(&path)), |v| v.display().to_string())),
            ("check_hero_tags", told(game.app.check_hero_tags(), |v| json(serde_json::to_value(v).unwrap()))),
            ("rebuild_hero_tags", told(game.app.rebuild_hero_tags(), |v| format!("{v:?}"))),
            ("reset_hero_tags", told(game.app.reset_hero_tags(), |v| json(serde_json::to_value(v).unwrap()))),
            ("check_items_file", told(game.app.check_items_file(), |v| json(serde_json::to_value(v).unwrap()))),
            ("check_map_textures_file", told(game.app.check_map_textures_file(), |v| json(serde_json::to_value(v).unwrap()))),
            ("get_vpk_slots", told(game.app.get_vpk_slots(project.clone()), |v| json(serde_json::to_value(v).unwrap()))),
            ("choose_free_vpk_slot", told(game.app.choose_free_vpk_slot(project.clone()), |v| json(serde_json::to_value(v).unwrap()))),
            ("install_project", told(game.app.install_project(project.clone(), &vpk, false), |v| format!("{v:?}"))),
            ("install_project, replace", told(game.app.install_project(project.clone(), &vpk, true), |v| format!("{v:?}"))),
            ("build_project, replace", told(game.app.build_project(project.clone(), true, true, None), |v| format!("{:?} {:?}", v.result.installed, v.tags))),
        ];
        for (name, (message, rest)) in answers {
            assert!(![&message, &rest].iter().any(|text| text.contains("game is being updated")), "{name}, {file} {how:?}: {message} {rest}");
        }
        if held.is_some() && file == "pak05_dir.vpk" {
            drop(held);
            assert_eq!(fs::read(&path).unwrap(), before, "a mod that could not be replaced stays as it was");
        }
    }
}

/// With one of the game's files held or missing, Analyze, Prepare and the build stop with the
/// reason that the game is being updated, or answer as with every file; nothing of a build is left
/// that the next one or an install could take, and the mod installed before stays. The build after
/// it, with every file, is made.
#[test]
fn a_build_stops_when_a_game_file_it_needs_cannot_be_read() {
    let _alone = alone();
    let unread = deadlock_desktop::catalogs::EFFECTS_UNREAD;
    // A picture in the game's own size, one fitted to the name area, and a model.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Kind { Picture, Fitted, Model }
    let make = |kind: Kind| {
        let mut game = Game::new();
        let addons = game.with_mods();
        let project = match kind {
            Kind::Model => {
                game.replace_model();
                let mut project = game.project.clone();
                project.imported_source = game._temp.path().join("workspace").join(&project.id).join("base").display().to_string();
                project
            }
            _ => {
                let mut project = game.picture_project();
                if kind == Kind::Fitted {
                    project.customization.name_pictures.as_mut().unwrap()[0].layout = Some(deadlock_project::name_pictures::NameLayout { mode: deadlock_project::name_pictures::NameMode::Fill, ..Default::default() });
                }
                project
            }
        };
        (game, addons, project)
    };
    // What an install or the next build could take, in the project's folder.
    let made = |game: &Game, project: &Project| files_under(&game._temp.path().join("workspace").join(&project.id)).into_iter().filter(|f| f.ends_with(".vpk") || f.ends_with("build-manifest.json") || f.ends_with("customization-build.json")).collect::<Vec<_>>();
    let mut faults = vec![];
    let mut refused = std::collections::BTreeSet::new();
    // The small model is read, and refused for its own contents only after that.
    let (game, _, project) = make(Kind::Model);
    assert!(game.app.inspect_project(project).err().unwrap().message.starts_with("Unsupported or malformed KV3"));
    for kind in [Kind::Picture, Kind::Fitted, Kind::Model] {
        let whole = (kind != Kind::Model).then(|| {
            let (game, addons, project) = make(kind);
            game.app.build_project(project.clone(), false, true, None).unwrap();
            let left = made(&game, &project);
            assert!([".vpk", "build-manifest.json", "customization-build.json"].iter().all(|end| left.iter().any(|f| f.ends_with(end))), "{left:?}");
            fs::read(addons.join("pak05_dir.vpk")).unwrap()
        });
        for part in [HEROES, ABILITIES, NAME, LOGO, ROSTER, HERO, ICON] {
            for how in if part == HEROES || part == HERO { vec![Taken::Closed, Taken::Gone] } else { vec![Taken::Closed] } {
                let (game, addons, project) = make(kind);
                let mods = |folder: &Path| files_under(folder).into_iter().map(|f| (fs::read(&f).unwrap(), f)).collect::<Vec<_>>();
                let before = mods(&addons);
                let path = game.parts[part].clone();
                let bytes = fs::read(&path).unwrap();
                let held = how.take(&path);
                let mut answers = vec![("Analyze", told(game.app.inspect_project(project.clone()), |_| String::new()))];
                if kind == Kind::Model {
                    answers.push(("Prepare", told(game.app.prepare_project(project.clone(), true), |_| String::new())));
                }
                let built = game.app.build_project(project.clone(), false, true, None);
                if let Some(error) = built.as_ref().err().filter(|e| e.message == unread) {
                    let help = error.help.clone().unwrap();
                    assert!(help.steps[0].contains("Steam has finished updating") && help.action.is_none(), "{kind:?}, {part} {how:?}: {help:?}");
                }
                answers.push(("Build", told(built, |_| String::new())));
                for (name, (message, details)) in &answers {
                    if message == unread {
                        refused.insert((format!("{kind:?}"), *name, part.to_owned()));
                    } else if message != "ok" && kind != Kind::Model {
                        faults.push(format!("{kind:?}, {name}, {part} {how:?}: {message} {details}"));
                    }
                }
                if answers.last().unwrap().1.0 == "ok" {
                    if whole.as_ref() != Some(&fs::read(addons.join("pak05_dir.vpk")).unwrap()) {
                        faults.push(format!("{kind:?}, {part} {how:?}: another mod than with every file was built and installed"));
                    }
                } else {
                    let left = made(&game, &project);
                    if !left.is_empty() || mods(&addons) != before {
                        faults.push(format!("{kind:?}, {part} {how:?}: left behind {left:?}"));
                    }
                    if message_is(&answers, unread) && whole.is_some() {
                        drop(held);
                        fs::write(&path, bytes).unwrap();
                        game.app.build_project(project, false, true, None).unwrap();
                        assert_eq!(whole.as_ref(), Some(&fs::read(addons.join("pak05_dir.vpk")).unwrap()), "{kind:?}, {part} {how:?}");
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
    for (kind, name, part) in [("Picture", "Build", HEROES), ("Picture", "Build", NAME), ("Fitted", "Build", LOGO), ("Fitted", "Analyze", ROSTER), ("Model", "Analyze", HERO), ("Model", "Prepare", HERO), ("Model", "Build", HERO)] {
        assert!(refused.contains(&(kind.to_owned(), name, part.to_owned())), "{kind}, {name}, {part}");
    }
}

/// Install checks the package against the game's files: with one of them held it stops, says why,
/// and leaves the mod that is installed.
#[test]
fn an_install_stops_when_a_game_file_it_checks_cannot_be_read() {
    let _alone = alone();
    let mut stopped = std::collections::BTreeSet::new();
    for (part, how) in [NAME, HEROES, LOGO, ROSTER, ABILITIES, HERO].into_iter().flat_map(|p| [(p, Taken::Closed), (p, Taken::Gone)]) {
        let game = Game::new();
        let addons = game.with_mods();
        let mut project = game.picture_project();
        project.install = false;
        project.customization.name_pictures.as_mut().unwrap()[0].layout = Some(deadlock_project::name_pictures::NameLayout { mode: deadlock_project::name_pictures::NameMode::Fill, ..Default::default() });
        let built = game.app.build_project(project, false, false, None).unwrap();
        let vpk = PathBuf::from(built.result.vpk.unwrap());
        let (mod_, before) = (addons.join("pak05_dir.vpk"), files_under(&addons));
        let bytes = fs::read(&mod_).unwrap();
        let path = game.parts[part].clone();
        let part_bytes = fs::read(&path).unwrap();
        let held = how.take(&path);
        let error = game.app.install_project(built.project.clone(), &vpk, true).err();
        if let Some(error) = error {
            assert_eq!(error.message, deadlock_desktop::catalogs::EFFECTS_UNREAD, "{part} {how:?}: {}", error.details);
            let help = error.help.unwrap();
            assert!(help.steps[0].contains("Steam has finished updating") && help.action.is_none(), "{help:?}");
            stopped.insert(part);
            assert!(fs::read(&mod_).unwrap() == bytes && files_under(&addons) == before);
        }
        drop(held);
        fs::write(&path, part_bytes).unwrap();
        game.app.install_project(built.project, &vpk, true).unwrap();
        assert_eq!(fs::read(&mod_).unwrap(), fs::read(&vpk).unwrap());
    }
    assert!(stopped.contains(NAME) && stopped.contains(HEROES), "{stopped:?}");
}
fn message_is(answers: &[(&str, (String, String))], message: &str) -> bool {
    answers.last().is_some_and(|(_, (said, _))| said == message)
}
