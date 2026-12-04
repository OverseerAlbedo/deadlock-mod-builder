//! The app's items file in an addons folder: what is its own, its number
//! (below every file holding its paths, the lowest free numbers left to the
//! hero tags file), the write and its refusals, and the item pack (pictures
//! and names, or pictures only), which is the app's own on no PC.
use deadlock_components::item_names;
use deadlock_core::CancellationToken;
use deadlock_pipeline::items_package::{self, Contents, Outcome, PackKind};
use deadlock_pipeline::shared_package;
use deadlock_project::item_names::ItemNameRow;
use std::fs;
use std::path::{Path, PathBuf};

const MAGAZINE: &str = "panorama/images/items/weapon/basic_magazine_psd.vtex_c";
const ROUNDS: &str = "panorama/images/items/weapon/rapid_rounds_psd.vtex_c";
const ENGLISH: &str = "resource/localization/citadel_gc_mod_names/citadel_gc_mod_names_english.txt";
const GERMAN: &str = "resource/localization/citadel_gc_mod_names/citadel_gc_mod_names_german.txt";
const HERO_TEXT: &str = "resource/localization/citadel_heroes/citadel_heroes_english.txt";

fn names(language: &str, clip: &str) -> String {
    format!("\u{feff}\"lang\"\r\n{{\r\n\t\"Language\"\t\t\"{language}\"\r\n\t\"Tokens\"\r\n\t{{\r\n\t\t\"upgrade_clip_size\"\t\t\"{clip}\"\r\n\t\t\"upgrade_plain_item\"\t\"Plain\"\r\n\t}}\r\n}}\r\n")
}
struct World {
    _temp: tempfile::TempDir,
    addons: PathBuf,
    archive: PathBuf,
    work: PathBuf,
}
fn world() -> World {
    let temp = tempfile::tempdir().unwrap();
    let citadel = temp.path().join("deadlock/game/citadel");
    let addons = citadel.join("addons");
    fs::create_dir_all(&addons).unwrap();
    let archive = citadel.join("pak01_dir.vpk");
    let folder = item_names::folder(&archive);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("citadel_gc_mod_names_english.txt"), names("English", "Sample Magazine")).unwrap();
    fs::write(folder.join("citadel_gc_mod_names_german.txt"), names("German", "Probe Magazin")).unwrap();
    let work = temp.path().join("work");
    World { addons, archive, work, _temp: temp }
}
/// A package at `path` holding `entries`.
fn package(path: &Path, entries: &[(&str, &[u8])]) {
    let stage = tempfile::tempdir().unwrap();
    for (relative, bytes) in entries {
        let file = stage.path().join(relative);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
    let paths: Vec<String> = entries.iter().map(|(p, _)| (*p).to_owned()).collect();
    deadlock_vpk::write_vpk(stage.path(), &paths, path, None, 2, &mut || Ok(())).unwrap();
}
fn contents() -> Contents {
    Contents {
        pictures: vec![(MAGAZINE.into(), b"magazine picture".to_vec()), (ROUNDS.into(), b"rounds picture".to_vec())],
        names: vec![ItemNameRow { item: "upgrade_clip_size".into(), enabled: true, name: "Renamed Magazine".into() }],
    }
}
fn entries(path: &Path) -> Vec<String> {
    deadlock_vpk::Vpk::open(path).unwrap().entries.keys().cloned().collect()
}

#[test]
fn the_items_file_and_the_tags_file_are_never_each_others_own() {
    let items = [items_package::MARKER, MAGAZINE, ENGLISH];
    assert!(items_package::is_own(items));
    assert!(!shared_package::is_own(items), "the tags file's owner never takes the items file");
    let tags = [shared_package::MARKER, HERO_TEXT];
    assert!(shared_package::is_own(tags));
    assert!(!items_package::is_own(tags));
    // Another file with the marker is not the items file.
    assert!(!items_package::is_own([items_package::MARKER, MAGAZINE, "models/heroes/x.vmdl_c"]));
    // Without the marker (an item pack) it is no one's own.
    assert!(!items_package::is_own([MAGAZINE, ENGLISH]) && !shared_package::is_own([MAGAZINE, ENGLISH]));
}

#[test]
fn the_number_is_the_highest_free_one_below_every_file_holding_its_paths() {
    let w = world();
    let wanted = contents().wanted();
    // Nothing holds its paths: the highest free number.
    package(&w.addons.join("pak02_dir.vpk"), &[("models/a.vmdl_c", b"a")]);
    let found = items_package::look(&w.addons).unwrap();
    assert_eq!(items_package::choose_slot(&found.files, &wanted).unwrap(), 99);
    // A file with one of its pictures at pak10: below it.
    package(&w.addons.join("pak10_dir.vpk"), &[(ROUNDS, b"theirs")]);
    package(&w.addons.join("pak09_dir.vpk"), &[("models/b.vmdl_c", b"b")]);
    let found = items_package::look(&w.addons).unwrap();
    assert_eq!(items_package::choose_slot(&found.files, &wanted).unwrap(), 8);
    // Any names file is a holder of the names (the game reads one whole file per language).
    package(&w.addons.join("pak04_dir.vpk"), &[(GERMAN, b"names")]);
    for n in [3u8, 5, 6, 7, 8] {
        package(&w.addons.join(format!("pak{n:02}_dir.vpk")), &[("models/c.vmdl_c", b"c")]);
    }
    let found = items_package::look(&w.addons).unwrap();
    let error = items_package::choose_slot(&found.files, &wanted).unwrap_err().to_string();
    assert!(error.contains(shared_package::NO_SLOT_BELOW) && error.contains("pak04_dir.vpk") && error.contains("item names"), "{error}");
    // Without names that file holds nothing of it.
    let pictures = Contents { names: vec![], ..contents() }.wanted();
    let error = items_package::choose_slot(&found.files, &pictures).unwrap_err().to_string();
    assert!(error.contains("pak10_dir.vpk") && error.contains("item pictures"), "{error}");
    // A loaded file that cannot be read counts as a holder.
    fs::write(w.addons.join("pak02_dir.vpk"), b"not a package").unwrap();
    let found = items_package::look(&w.addons).unwrap();
    let error = items_package::choose_slot(&found.files, &pictures).unwrap_err().to_string();
    assert!(error.contains("pak02_dir.vpk") && error.contains("could not be read"), "{error}");
}

#[test]
fn the_items_file_leaves_the_lowest_free_number_to_the_hero_tags_file() {
    let w = world();
    // pak02 and pak03 taken, pak04 the only free number below a file with hero text at pak05.
    package(&w.addons.join("pak02_dir.vpk"), &[("models/a.vmdl_c", b"a")]);
    package(&w.addons.join("pak03_dir.vpk"), &[("models/b.vmdl_c", b"b")]);
    package(&w.addons.join("pak05_dir.vpk"), &[(HERO_TEXT, b"their hero text")]);
    let done = items_package::apply(&w.addons, &w.archive, &contents(), &w.work, &CancellationToken::new()).unwrap();
    let Outcome::Written(written) = done else { panic!("{done:?}") };
    assert_eq!(written.path.file_name().unwrap(), "pak99_dir.vpk");
    // The tags file still finds its place, and the items file holds nothing it counts.
    let found = shared_package::look(&w.addons).unwrap();
    assert!(found.own.is_empty());
    assert!(found.files.iter().find(|f| f.name == "pak99_dir.vpk").unwrap().holds.is_empty());
    assert_eq!(shared_package::choose_slot(&found.files, &[shared_package::SharedKind::HeroText]).unwrap(), 4);
    // The items file sees the tags file as a file that only takes its number.
    package(&w.addons.join("pak04_dir.vpk"), &[(shared_package::MARKER, shared_package::MARKER_TEXT.as_bytes()), (HERO_TEXT, b"tags")]);
    let items = items_package::look(&w.addons).unwrap();
    assert_eq!(items.own, vec![w.addons.join("pak99_dir.vpk")]);
    assert!(!items.files.iter().find(|f| f.name == "pak04_dir.vpk").unwrap().holds_items());
}

#[test]
fn the_write_holds_the_pictures_and_whole_names_files_and_touches_nothing_else() {
    let w = world();
    let token = CancellationToken::new();
    package(&w.addons.join("pak20_dir.vpk"), &[("models/a.vmdl_c", b"a")]);
    // Another maker's file with one of the pictures, at a higher number: a holder, named.
    package(&w.addons.join("pak30_dir.vpk"), &[(MAGAZINE, b"theirs")]);
    let before = fs::read(w.addons.join("pak30_dir.vpk")).unwrap();
    let Outcome::Written(written) = items_package::apply(&w.addons, &w.archive, &contents(), &w.work, &token).unwrap() else { panic!() };
    assert_eq!(written.path.file_name().unwrap(), "pak29_dir.vpk");
    assert_eq!(written.holders, ["pak30_dir.vpk"]);
    assert_eq!(fs::read(w.addons.join("pak30_dir.vpk")).unwrap(), before, "another maker's file is never written");
    assert_eq!(entries(&written.path), [MAGAZINE, ROUNDS, items_package::MARKER, ENGLISH, GERMAN]);
    let vpk = deadlock_vpk::Vpk::open(&written.path).unwrap();
    // Whole names files from the game's text as it is now.
    assert_eq!(String::from_utf8(vpk.read(ENGLISH).unwrap()).unwrap(), names("English", "Renamed Magazine"));
    assert_eq!(String::from_utf8(vpk.read(GERMAN).unwrap()).unwrap(), names("German", "Renamed Magazine"));
    drop(vpk);
    assert!(!items_package::names_stale(&w.archive, &written.base));
    // A game update to the names: noticed, never rewritten by itself.
    fs::write(item_names::folder(&w.archive).join("citadel_gc_mod_names_english.txt"), names("English", "Newer Magazine")).unwrap();
    assert!(items_package::names_stale(&w.archive, &written.base));
    // Written again: from the new text, at the same number.
    let Outcome::Written(again) = items_package::apply(&w.addons, &w.archive, &contents(), &w.work, &token).unwrap() else { panic!() };
    assert_eq!(again.path, written.path);
    assert!(!items_package::names_stale(&w.archive, &again.base));
    // A row for an item the game no longer has is left out and listed.
    let gone = Contents { names: vec![ItemNameRow { item: "upgrade_gone".into(), enabled: true, name: "Gone".into() }], ..contents() };
    let Outcome::Written(left) = items_package::apply(&w.addons, &w.archive, &gone, &w.work, &token).unwrap() else { panic!() };
    assert_eq!(left.names.unknown, ["upgrade_gone"]);
    // Nothing to hold: the file goes.
    let Outcome::Deleted { removed, .. } = items_package::apply(&w.addons, &w.archive, &Contents::default(), &w.work, &token).unwrap() else { panic!() };
    assert_eq!(removed, [written.path.clone()]);
    assert!(!written.path.exists() && w.addons.join("pak30_dir.vpk").exists());
}

#[test]
fn a_switched_off_copy_is_never_touched_and_a_file_without_the_marker_is_never_replaced() {
    let w = world();
    let token = CancellationToken::new();
    let off = w.addons.join("pak40_dir.vpk.disabled");
    package(&off, &[(items_package::MARKER, items_package::MARKER_TEXT.as_bytes()), (MAGAZINE, b"old")]);
    let before = fs::read(&off).unwrap();
    let done = items_package::apply(&w.addons, &w.archive, &contents(), &w.work, &token).unwrap();
    assert!(matches!(done, Outcome::SwitchedOff { .. }), "{done:?}");
    let done = items_package::apply(&w.addons, &w.archive, &Contents::default(), &w.work, &token).unwrap();
    assert!(matches!(done, Outcome::SwitchedOff { .. }), "{done:?}");
    assert_eq!(fs::read(&off).unwrap(), before);
    fs::remove_file(&off).unwrap();
    // An item pack someone installed: another maker's file, at a number below which the items file goes.
    let pack = w.addons.join("pak50_dir.vpk");
    package(&pack, &[(MAGAZINE, b"from a friend"), (ENGLISH, b"names")]);
    let before = fs::read(&pack).unwrap();
    let Outcome::Written(written) = items_package::apply(&w.addons, &w.archive, &contents(), &w.work, &token).unwrap() else { panic!() };
    assert_eq!(written.path.file_name().unwrap(), "pak49_dir.vpk");
    let Outcome::Deleted { .. } = items_package::apply(&w.addons, &w.archive, &Contents::default(), &w.work, &token).unwrap() else { panic!() };
    assert_eq!(fs::read(&pack).unwrap(), before, "never written or removed");
    // An install onto the items file's number is refused.
    items_package::apply(&w.addons, &w.archive, &contents(), &w.work, &token).unwrap();
    assert!(items_package::holds_own_items(&w.addons.join("pak49_dir.vpk")));
    assert!(!items_package::holds_own_items(&pack));
}

#[test]
fn an_item_pack_carries_no_marker_and_comes_in_two_kinds() {
    let w = world();
    let token = CancellationToken::new();
    let out = w.work.join("out");
    fs::create_dir_all(&out).unwrap();
    let full = items_package::pack(&out.join("pak60_dir.vpk"), Some(&w.addons), &w.archive, &contents(), PackKind::PicturesAndNames, &w.work, &token).unwrap();
    assert_eq!(entries(&full.path), [MAGAZINE, ROUNDS, ENGLISH, GERMAN]);
    assert!(!items_package::holds_own_items(&full.path) && !shared_package::holds_own_package(&full.path));
    let pictures = items_package::pack(&out.join("pak61_dir.vpk"), Some(&w.addons), &w.archive, &contents(), PackKind::PicturesOnly, &w.work, &token).unwrap();
    assert_eq!(entries(&pictures.path), [MAGAZINE, ROUNDS], "no names file at all");
    // Pictures only of names only: nothing to pack.
    let names_only = Contents { pictures: vec![], ..contents() };
    let error = items_package::pack(&out.join("pak62_dir.vpk"), Some(&w.addons), &w.archive, &names_only, PackKind::PicturesOnly, &w.work, &token).unwrap_err().to_string();
    assert!(error.contains(items_package::PACK_EMPTY), "{error}");
    // Never into the addons folder.
    let error = items_package::pack(&w.addons.join("pak63_dir.vpk"), Some(&w.addons), &w.archive, &contents(), PackKind::PicturesAndNames, &w.work, &token).unwrap_err().to_string();
    assert!(error.contains(items_package::PACK_IN_ADDONS), "{error}");
    assert!(!w.addons.join("pak63_dir.vpk").exists());
    // Only a name the game loads: pakNN_dir.vpk with two digits from 02 to 99.
    for name in ["items.vpk", "pak100_dir.vpk", "pak5_dir.vpk", "pak01_dir.vpk", "pak50_dir_items.vpk"] {
        let error = items_package::pack(&out.join(name), Some(&w.addons), &w.archive, &contents(), PackKind::PicturesAndNames, &w.work, &token).unwrap_err().to_string();
        assert!(error.contains(items_package::PACK_NAME), "{name}: {error}");
        assert!(!out.join(name).exists());
    }
}
