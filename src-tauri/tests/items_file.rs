//! The items file switched ON (a test switch; the app ships it off): two
//! projects build and install over a small game, their hero mods carry no
//! item files, and the app's items file holds both projects' item changes.
//! One test, so the switch never flips beside another test of this binary.
use deadlock_components::{item_names, items_file as switch};
use deadlock_core::safety;
use deadlock_desktop::{app::Application, items_file};
use deadlock_pipeline::items_package::{self, PackKind};
use deadlock_project::{customization::ResourceReplacement, item_names::ItemNameRow, Project, Settings};
use deadlock_vpk::{write_vpk, Vpk};
use std::{
    fs,
    path::{Path, PathBuf},
};

const MAGAZINE: &str = "panorama/images/items/weapon/basic_magazine_psd.vtex_c";
const ROUNDS: &str = "panorama/images/items/weapon/rapid_rounds_psd.vtex_c";
const ENGLISH: &str = "resource/localization/citadel_gc_mod_names/citadel_gc_mod_names_english.txt";
const NAMES: &str = "\u{feff}\"lang\"\r\n{\r\n\t\"Language\"\t\t\"English\"\r\n\t\"Tokens\"\r\n\t{\r\n\t\t\"upgrade_clip_size\"\t\t\"Sample Magazine\"\r\n\t\t\"upgrade_rapid_rounds\"\t\"Sample Rounds\"\r\n\t}\r\n}\r\n";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures").join(name)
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
/// A small game (two items with their pictures, English item names) and its settings.
fn game(temp: &Path) -> Settings {
    let tree = temp.join("game-source");
    let base = Vpk::open(fixture("components_dir.vpk")).unwrap();
    let mut paths = vec![];
    for entry in base.entries.values() {
        safety::atomic_write(&tree.join(&entry.path), base.read(&entry.path).unwrap()).unwrap();
        paths.push(entry.path.clone());
    }
    let abilities = br#"{ upgrade_clip_size = { m_eAbilityType = "EAbilityType_Item" m_eItemSlotType = "EItemSlotType_WeaponMod" m_iItemTier = "EModTier_1" m_strShopIconLarge = "file://{images}/items/weapon/basic_magazine.psd" } upgrade_rapid_rounds = { m_eAbilityType = "EAbilityType_Item" m_eItemSlotType = "EItemSlotType_WeaponMod" m_iItemTier = "EModTier_1" m_strShopIconLarge = "file://{images}/items/weapon/rapid_rounds.psd" } }"#;
    for (path, raw) in [("scripts/abilities.vdata", abilities.to_vec()), (MAGAZINE, texture(64)), (ROUNDS, texture(64))] {
        safety::atomic_write(&tree.join(path), raw).unwrap();
        paths.push(path.into());
    }
    let pak = temp.join("deadlock/game/citadel/pak01_dir.vpk");
    fs::create_dir_all(pak.parent().unwrap()).unwrap();
    let spare = pak.with_file_name("pak42_dir.vpk");
    write_vpk(&tree, &paths, &spare, None, 2, &mut || Ok(())).unwrap();
    fs::rename(&spare, &pak).unwrap();
    let folder = item_names::folder(&pak);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("citadel_gc_mod_names_english.txt"), NAMES).unwrap();
    fs::create_dir_all(temp.join("deadlock/game/citadel/addons")).unwrap();
    Settings {
        workspace: temp.join("workspace").display().to_string(),
        deadlock: temp.join("deadlock").display().to_string(),
        pak: pak.display().to_string(),
        ..Settings::default()
    }
}
fn project(name: &str, number: u32, picture: &str, fit: &str, renamed: &str) -> Project {
    let mut project = Project::default();
    project.name = name.into();
    project.original_model = "models/heroes_staging/hornet_v3/hornet.vmdl".into();
    project.vpk_number = number;
    project.install = true;
    project.customization.enabled = Some(true);
    project.customization.model_enabled = Some(false);
    project.customization.item_icons = Some(vec![ResourceReplacement {
        enabled: Some(true),
        source: Some(fixture("icons/profile.png").display().to_string()),
        target: Some(picture.into()),
        fit: Some(fit.into()),
        ..Default::default()
    }]);
    project.customization.item_names = Some(vec![ItemNameRow { item: "upgrade_clip_size".into(), enabled: true, name: renamed.into() }]);
    project
}
fn entries(path: &Path) -> Vec<String> {
    Vpk::open(path).unwrap().entries.keys().cloned().collect()
}
fn english(path: &Path) -> String {
    String::from_utf8(Vpk::open(path).unwrap().read(ENGLISH).unwrap()).unwrap()
}

#[test]
fn with_the_items_file_on_item_changes_go_into_the_apps_items_file() {
    switch::open_for_test(Some(true));
    let result = std::panic::catch_unwind(|| {
        run();
        a_game_picture_that_cannot_be_read_stops_the_write();
        a_name_of_a_seasonal_item_is_left_out_with_its_reason();
        a_picture_whose_game_file_changed_stops_apply_item_changes_until_it_is_kept();
    });
    switch::open_for_test(None);
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

/// Whether the game changed an item's picture is not known while the picture cannot be read: the
/// items file and the pack are not written with it, the check says so, and once it can be read
/// all of them go on.
fn a_game_picture_that_cannot_be_read_stops_the_write() {
    let temp = tempfile::tempdir().unwrap();
    let settings = game(temp.path());
    let app = Application::new(temp.path().join("state")).unwrap();
    app.save_settings(&settings).unwrap();
    let sample = project("First sample", 30, MAGAZINE, "contain", "Renamed Magazine");
    app.build_project(sample.clone(), false, false, Some(temp.path().join("sample.dmb.json"))).unwrap();
    let items = Path::new(&settings.deadlock).join("game/citadel/addons/pak99_dir.vpk");
    let whole = fs::read(&settings.pak).unwrap();
    let written = fs::read(&items).unwrap();
    let entry = Vpk::open(Path::new(&settings.pak)).unwrap().entries[MAGAZINE].clone();
    let mut damaged = whole.clone();
    let start = 28 + u32::from_le_bytes(whole[8..12].try_into().unwrap()) as usize + entry.offset as usize;
    damaged[start + entry.length as usize / 2] ^= 0xff;
    fs::write(&settings.pak, damaged).unwrap();
    assert!(Vpk::open(Path::new(&settings.pak)).unwrap().read(MAGAZINE).is_err());

    let unread = deadlock_components::unread::UNREAD;
    let found = app.check_items_file().unwrap();
    assert_eq!(found.state, items_file::CheckState::Unknown, "{found:?}");
    assert!(found.doubt.as_deref().is_some_and(|d| d.contains(unread)), "{found:?}");
    let line = app.rewrite_items_file().unwrap().unwrap();
    assert!(line.contains(items_file::NOT_APPLIED) && line.contains(unread), "{line}");
    assert_eq!(fs::read(&items).unwrap(), written);
    let pack = temp.path().join("out/pak40_dir.vpk");
    let refused = app.make_item_pack(pack.clone(), PackKind::PicturesOnly).unwrap_err();
    assert!(refused.to_string().contains(unread), "{refused}");
    assert!(!pack.exists());

    fs::write(&settings.pak, whole).unwrap();
    assert_eq!(app.check_items_file().unwrap().state, items_file::CheckState::InLine);
    app.rewrite_items_file().unwrap();
    app.make_item_pack(pack.clone(), PackKind::PicturesOnly).unwrap();
    assert!(pack.is_file());
}

/// Apply item changes stops at a picture chosen for another version of the game's file, with the
/// sentence of its help, and writes nothing; with the file's present fingerprint it goes on.
fn a_picture_whose_game_file_changed_stops_apply_item_changes_until_it_is_kept() {
    let temp = tempfile::tempdir().unwrap();
    let settings = game(temp.path());
    let app = Application::new(temp.path().join("state")).unwrap();
    app.save_settings(&settings).unwrap();
    let items = Path::new(&settings.deadlock).join("game/citadel/addons/pak99_dir.vpk");
    let mut sample = project("First sample", 30, MAGAZINE, "contain", "Renamed Magazine");
    sample.customization.item_icons.as_mut().unwrap()[0].original_sha256 = Some("0".repeat(64));
    let line = app.apply_project_items(sample.clone(), None, vec![]).unwrap().unwrap();
    assert!(line.contains(items_file::NOT_APPLIED) && line.contains(&format!("Item icon {MAGAZINE}: {}", deadlock_components::item_icons::ITEM_ICON_CHANGED)), "{line}");
    assert!(!items.exists());
    let now = deadlock_components::resource_fingerprint(&Vpk::open(Path::new(&settings.pak)).unwrap().read(MAGAZINE).unwrap());
    sample.customization.item_icons.as_mut().unwrap()[0].original_sha256 = Some(now);
    let line = app.apply_project_items(sample, None, vec![]).unwrap().unwrap();
    assert!(line.contains("now holds 1 item picture and 1 item name"), "{line}");
    assert!(items.is_file());
}

/// The picture of the project is applied; the name of a seasonal item is not, and the line does not
/// say that the game has no such item.
fn a_name_of_a_seasonal_item_is_left_out_with_its_reason() {
    let temp = tempfile::tempdir().unwrap();
    let settings = game(temp.path());
    let seasonal = item_names::folder(Path::new(&settings.pak)).with_file_name("citadel_christmas_items");
    fs::create_dir_all(&seasonal).unwrap();
    fs::write(seasonal.join("citadel_christmas_items_english.txt"), "\"lang\"\n{\n\"Tokens\"\n{\n\"upgrade_winter_item\" \"Winter Item\"\n}\n}\n").unwrap();
    let app = Application::new(temp.path().join("state")).unwrap();
    app.save_settings(&settings).unwrap();
    let mut sample = project("First sample", 30, MAGAZINE, "contain", "Renamed");
    sample.customization.item_names.as_mut().unwrap()[0].item = "upgrade_winter_item".into();
    let line = app.apply_project_items(sample, None, vec![]).unwrap().unwrap();
    assert!(line.contains("now holds 1 item picture and 0 item names"), "{line}");
    assert!(line.contains("Left out: The app cannot rename seasonal items yet, only replace their pictures: upgrade_winter_item."), "{line}");
}

fn run() {
    let temp = tempfile::tempdir().unwrap();
    let settings = game(temp.path());
    let app = Application::new(temp.path().join("state")).unwrap();
    app.save_settings(&settings).unwrap();
    let addons = Path::new(&settings.deadlock).join("game/citadel/addons");
    let items = addons.join("pak99_dir.vpk");
    let saved = |p: &Project| Some(temp.path().join(format!("{}.dmb.json", p.vpk_number)));

    // The first project: its hero mod holds no item file; the items file holds its picture and name.
    let first = project("First sample", 30, MAGAZINE, "contain", "Renamed Magazine");
    let built = app.build_project(first.clone(), false, false, saved(&first)).unwrap();
    let hero = built.result.installed.clone().unwrap();
    assert!(entries(&hero).iter().all(|e| !switch::is_items_path(e)), "{:?}", entries(&hero));
    let line = built.items.clone().unwrap();
    assert!(line.contains("pak99_dir.vpk") && line.contains("First sample"), "{line}");
    assert_eq!(entries(&items), [MAGAZINE, items_package::MARKER, ENGLISH]);
    assert!(english(&items).contains("\"Renamed Magazine\""));
    assert_eq!(app.check_items_file().unwrap().state, items_file::CheckState::InLine);
    let store = temp.path().join("state").join(items_file::STORE);
    let stored = || fs::read_dir(&store).map(|d| d.count()).unwrap_or(0);
    assert_eq!(stored(), 1, "the picture is kept by content");

    // A project that is built but not installed (or only saved) never reaches the items file.
    let mut unapplied = project("Unapplied sample", 33, ROUNDS, "contain", "Unapplied Magazine");
    unapplied.install = false;
    let before = fs::read(&items).unwrap();
    let built = app.build_project(unapplied.clone(), false, false, saved(&unapplied)).unwrap();
    assert!(built.items.is_none(), "{:?}", built.items);
    assert_eq!(fs::read(&items).unwrap(), before);
    assert_eq!(app.items_counts().unwrap().projects, 1);

    // A second project, applied later: its name wins, the list shows both rows.
    let second = project("Second sample", 31, ROUNDS, "cover", "Other Magazine");
    let built = app.build_project(second.clone(), false, false, saved(&second)).unwrap();
    assert!(entries(&built.result.installed.unwrap()).iter().all(|e| !switch::is_items_path(e)));
    assert_eq!(entries(&items), [MAGAZINE, ROUNDS, items_package::MARKER, ENGLISH]);
    assert!(english(&items).contains("\"Other Magazine\""));
    let found = app.check_items_file().unwrap();
    assert_eq!((found.state, found.rows.len()), (items_file::CheckState::InLine, 4), "{found:?}");
    let names: Vec<_> = found.rows.iter().filter(|r| r.kind == items_file::ChangeKind::Name).map(|r| (r.projects[0].name.as_str(), r.shows)).collect();
    assert_eq!(names, [("Second sample", true), ("First sample", false)]);

    // Back to the game's own: the second name leaves the file at once, and its next install leaves it out.
    app.take_back_item(vec![second.id.clone()], items_file::ChangeKind::Name, "upgrade_clip_size".into()).unwrap();
    assert!(english(&items).contains("\"Renamed Magazine\""));
    app.build_project(second.clone(), true, true, saved(&second)).unwrap();
    assert!(english(&items).contains("\"Renamed Magazine\""), "a taken-back row does not come back by itself");
    let state = app.project_items_state(second.clone()).unwrap();
    assert_eq!((state.taken_back.clone(), state.not_applied), (vec!["upgrade_clip_size".to_owned()], 0), "{state:?}");
    // Applied again from its project's page: it shows again.
    app.apply_project_items(second.clone(), None, vec!["upgrade_clip_size".into()]).unwrap();
    assert!(english(&items).contains("\"Other Magazine\""));

    // The pack, in both kinds; never into the addons folder, no marker of the app.
    let full = app.make_item_pack(temp.path().join("out/pak40_dir.vpk"), PackKind::PicturesAndNames).unwrap().0;
    assert_eq!(entries(&full.path), [MAGAZINE, ROUNDS, ENGLISH]);
    let pictures = app.make_item_pack(temp.path().join("out/pak41_dir.vpk"), PackKind::PicturesOnly).unwrap().0;
    assert_eq!(entries(&pictures.path), [MAGAZINE, ROUNDS], "no names file at all");
    let refused = app.make_item_pack(addons.join("pak40_dir.vpk"), PackKind::PicturesOnly).unwrap_err().to_string();
    assert!(refused.contains(items_package::PACK_IN_ADDONS), "{refused}");

    // The check names a game update and a missing file; writing again brings it in line.
    let names_file = item_names::folder(Path::new(&settings.pak)).join("citadel_gc_mod_names_english.txt");
    fs::write(&names_file, NAMES.replace("Sample Rounds", "Patched Rounds")).unwrap();
    assert_eq!(app.check_items_file().unwrap().reasons, [items_file::Reason::GameUpdated]);
    app.rewrite_items_file().unwrap();
    assert!(english(&items).contains("\"Patched Rounds\""));
    assert_eq!(app.check_items_file().unwrap().state, items_file::CheckState::InLine);
    let kept = fs::read(&items).unwrap();
    fs::remove_file(&items).unwrap();
    assert_eq!(app.check_items_file().unwrap().reasons, [items_file::Reason::MissingOrChanged]);
    fs::write(&items, kept).unwrap();

    // Another maker's loaded file with one of the same pictures: named, never touched.
    let tree = temp.path().join("other-maker");
    safety::atomic_write(&tree.join(MAGAZINE), texture(64)).unwrap();
    write_vpk(&tree, &[MAGAZINE.to_owned()], &addons.join("pak50_dir.vpk"), None, 2, &mut || Ok(())).unwrap();
    let found = app.check_items_file().unwrap();
    assert_eq!(found.holders.iter().map(|h| (h.file.as_str(), h.pictures, h.names)).collect::<Vec<_>>(), [("pak50_dir.vpk", true, false)], "{found:?}");
    fs::remove_file(addons.join("pak50_dir.vpk")).unwrap();

    // A stored picture that is gone is left out with a line, and the file is still in line.
    assert!(stored() >= 1);
    let first_picture = fs::read_dir(&store).unwrap().next().unwrap().unwrap().path();
    fs::remove_file(&first_picture).unwrap();
    let line = app.rewrite_items_file().unwrap().unwrap();
    assert!(line.contains(items_file::PICTURE_NOT_KEPT), "{line}");
    let found = app.check_items_file().unwrap();
    assert_eq!((found.state, found.reasons.clone()), (items_file::CheckState::InLine, vec![]), "{found:?}");

    // A copy of a project (another id, the same changes): ONE row naming both, and taking it back
    // takes it back for both, in one write; a change that differs keeps a row of its own.
    let copy = project("Copied sample", 34, MAGAZINE, "contain", "Renamed Magazine");
    app.build_project(copy.clone(), false, false, saved(&copy)).unwrap();
    let found = app.check_items_file().unwrap();
    let named = |r: &items_file::ListRow| r.projects.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    let pictures: Vec<_> = found.rows.iter().filter(|r| r.kind == items_file::ChangeKind::Picture && r.key == MAGAZINE).collect();
    assert_eq!((pictures.len(), named(pictures[0]), pictures[0].shows), (1, vec!["Copied sample".to_owned(), "First sample".to_owned()], true), "{found:?}");
    let names: Vec<_> = found.rows.iter().filter(|r| r.kind == items_file::ChangeKind::Name).map(|r| (r.value.as_str(), named(r), r.shows, r.shown_by.clone())).collect();
    assert_eq!(names, [
        ("Renamed Magazine", vec!["Copied sample".to_owned(), "First sample".to_owned()], true, None),
        ("Other Magazine", vec!["Second sample".to_owned()], false, Some("Copied sample".to_owned())),
    ]);
    let counts = app.items_counts().unwrap();
    assert_eq!((counts.pictures, counts.names, counts.projects), (2, 2, 3), "the same change counts once");
    app.take_back_item(vec![first.id.clone(), copy.id.clone()], items_file::ChangeKind::Picture, MAGAZINE.into()).unwrap();
    assert_eq!(entries(&items), [ROUNDS, items_package::MARKER, ENGLISH]);
    for each in [&first, &copy] {
        assert_eq!(app.project_items_state(each.clone()).unwrap().taken_back, [MAGAZINE.to_owned()]);
    }

    // Reset all to default: everything taken back, the file removed, the projects untouched.
    let counts = app.items_counts().unwrap();
    assert_eq!((counts.pictures, counts.names, counts.projects), (1, 2, 3));
    let (done, line) = app.reset_items().unwrap();
    assert_eq!(done, counts);
    assert!(!items.exists(), "{line:?}");
    assert_eq!(app.items_counts().unwrap().projects, 0);
    assert_eq!(stored(), 0, "a stored picture goes with the last row naming it");
    assert_eq!(app.check_items_file().unwrap().state, items_file::CheckState::None);

    // A mod built while the items file was off carries its item changes: installing it now is refused.
    switch::open_for_test(Some(false));
    let mut old = project("Old sample", 32, MAGAZINE, "contain", "Old Magazine");
    old.install = false;
    let built = app.build_project(old.clone(), false, false, saved(&old)).unwrap();
    let package = built.result.vpk.unwrap();
    switch::open_for_test(Some(true));
    let refused = app.install_project(built.project, &package, false).unwrap_err().to_string();
    assert!(refused.contains(switch::OLD_BUILD), "{refused}");

    // One installed while the items file was off is never touched; its project's Items page names it.
    switch::open_for_test(Some(false));
    let older = project("Older sample", 42, MAGAZINE, "contain", "Older Magazine");
    let installed = app.build_project(older.clone(), false, false, saved(&older)).unwrap().result.installed.unwrap();
    switch::open_for_test(Some(true));
    let before = fs::read(&installed).unwrap();
    let state = app.project_items_state(older.clone()).unwrap();
    assert_eq!(state.older_build.as_deref(), installed.file_name().and_then(|n| n.to_str()), "{state:?}");
    assert_eq!(app.project_items_state(first.clone()).unwrap().older_build, None);
    assert_eq!(fs::read(&installed).unwrap(), before);
}
