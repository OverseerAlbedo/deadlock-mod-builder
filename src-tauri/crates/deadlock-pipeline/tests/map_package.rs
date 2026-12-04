//! The app's map textures file in an addons folder: what is its own, its
//! number beside the hero tags file and the items file (each keeps its own),
//! a project install onto its number, and the map texture pack.
use deadlock_core::CancellationToken;
use deadlock_pipeline::map_package::{self, Outcome};
use deadlock_pipeline::{items_package, shared_package};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const SHEET: &str = "materials/test/sheet_color_psd_1.vtex_c";
const OTHER: &str = "materials/test/other_color_psd_2.vtex_c";
const MAGAZINE: &str = "panorama/images/items/weapon/basic_magazine_psd.vtex_c";
const HERO_TEXT: &str = "resource/localization/citadel_heroes/citadel_heroes_english.txt";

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
    let work = temp.path().join("work");
    fs::create_dir_all(&work).unwrap();
    World { archive: citadel.join("pak01_dir.vpk"), addons, work, _temp: temp }
}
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
fn sheets() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([(SHEET.to_owned(), b"painted sheet".to_vec())])
}
fn entries(path: &Path) -> Vec<String> {
    deadlock_vpk::Vpk::open(path).unwrap().entries.keys().cloned().collect()
}
fn written(outcome: Outcome) -> map_package::Written {
    match outcome {
        Outcome::Written(w) => w,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_three_own_files_are_never_each_others_own() {
    let map = [map_package::MARKER, SHEET, OTHER];
    assert!(map_package::is_own(map));
    assert!(!items_package::is_own(map) && !shared_package::is_own(map));
    assert!(!map_package::is_own([items_package::MARKER, MAGAZINE]));
    assert!(!map_package::is_own([shared_package::MARKER, HERO_TEXT]));
    // The marker with anything but compiled textures is not the map textures file; without it, no one's.
    assert!(!map_package::is_own([map_package::MARKER, SHEET, "models/heroes/x.vmdl_c"]));
    assert!(!map_package::is_own([SHEET]));
}

#[test]
fn each_own_file_keeps_its_number_beside_the_others_and_a_holder() {
    let w = world();
    let cancel = CancellationToken::new();
    // Another maker's loaded file with the same sheet at pak60; the tags file at pak02.
    package(&w.addons.join("pak60_dir.vpk"), &[(SHEET, b"their sheet")]);
    package(&w.addons.join("pak02_dir.vpk"), &[(shared_package::MARKER, shared_package::MARKER_TEXT.as_bytes()), (HERO_TEXT, b"tags")]);
    let items = items_package::Contents { pictures: vec![(MAGAZINE.into(), b"magazine".to_vec())], names: vec![] };
    let first_items = match items_package::apply(&w.addons, &w.archive, &items, &w.work, &cancel).unwrap() {
        items_package::Outcome::Written(w) => w.path,
        other => panic!("{other:?}"),
    };
    assert_eq!(first_items.file_name().unwrap(), "pak99_dir.vpk");
    let map = written(map_package::apply(&w.addons, &sheets(), &w.work, &cancel).unwrap());
    assert_eq!(map.path.file_name().unwrap(), "pak59_dir.vpk", "the highest free number below the holder");
    assert_eq!(map.holders, ["pak60_dir.vpk"]);
    // A second write of each: every file keeps its number, none takes another's.
    for _ in 0..2 {
        let again = written(map_package::apply(&w.addons, &BTreeMap::from([(SHEET.to_owned(), b"repainted".to_vec())]), &w.work, &cancel).unwrap());
        assert_eq!(again.path, map.path);
        let items_again = match items_package::apply(&w.addons, &w.archive, &items, &w.work, &cancel).unwrap() {
            items_package::Outcome::Written(w) => w.path,
            other => panic!("{other:?}"),
        };
        assert_eq!(items_again, first_items);
    }
    let tags = shared_package::look(&w.addons).unwrap();
    assert_eq!(tags.own, vec![w.addons.join("pak02_dir.vpk")]);
    assert!(tags.files.iter().filter(|f| f.name == "pak59_dir.vpk" || f.name == "pak99_dir.vpk").all(|f| f.holds.is_empty()));
    let mut names: Vec<String> = fs::read_dir(&w.addons).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["pak02_dir.vpk", "pak59_dir.vpk", "pak60_dir.vpk", "pak99_dir.vpk"]);
    assert_eq!(entries(&map.path), [SHEET, map_package::MARKER]);
    // The holder was never touched.
    assert_eq!(deadlock_vpk::Vpk::open(w.addons.join("pak60_dir.vpk")).unwrap().read(SHEET).unwrap(), b"their sheet");
}

#[test]
fn no_number_below_a_holder_is_refused_and_nothing_to_hold_removes_the_file() {
    let w = world();
    let cancel = CancellationToken::new();
    package(&w.addons.join("pak02_dir.vpk"), &[(SHEET, b"their sheet")]);
    let error = map_package::apply(&w.addons, &sheets(), &w.work, &cancel).unwrap_err().to_string();
    assert!(error.contains(shared_package::NO_SLOT_BELOW) && error.contains("pak02_dir.vpk"), "{error}");
    fs::remove_file(w.addons.join("pak02_dir.vpk")).unwrap();
    let map = written(map_package::apply(&w.addons, &sheets(), &w.work, &cancel).unwrap());
    assert!(map_package::holds_own_map(&map.path));
    assert_eq!(map_package::current(&w.addons), sheets());
    match map_package::apply(&w.addons, &BTreeMap::new(), &w.work, &cancel).unwrap() {
        Outcome::Deleted { removed, .. } => assert_eq!(removed, [map.path.clone()]),
        other => panic!("{other:?}"),
    }
    assert!(!map.path.exists());
    // A switched-off copy is never touched.
    let map = written(map_package::apply(&w.addons, &sheets(), &w.work, &cancel).unwrap());
    let off = w.addons.join("pak99_dir.vpk.off");
    fs::rename(&map.path, &off).unwrap();
    assert!(matches!(map_package::apply(&w.addons, &sheets(), &w.work, &cancel).unwrap(), Outcome::SwitchedOff { .. }));
    assert!(off.is_file() && !map.path.exists());
    // A file without the marker at the number is never replaced.
    let wanted: BTreeSet<String> = sheets().keys().cloned().collect();
    assert!(map_package::look(&w.addons, &wanted).unwrap().own.contains(&off));
}

#[test]
fn the_pack_carries_no_marker_and_is_no_ones_own() {
    let w = world();
    let cancel = CancellationToken::new();
    let out = w.work.join("give/pak40_dir.vpk");
    let error = map_package::pack(&out, Some(&w.addons), &BTreeMap::new(), &w.work, &cancel).unwrap_err().to_string();
    assert!(error.contains(map_package::PACK_EMPTY), "{error}");
    let pack = map_package::pack(&out, Some(&w.addons), &sheets(), &w.work, &cancel).unwrap();
    assert_eq!(entries(&pack.path), [SHEET]);
    assert!(!map_package::holds_own_map(&pack.path));
    for (dest, message) in [(w.addons.join("pak40_dir.vpk"), map_package::PACK_IN_ADDONS), (w.work.join("pak1_dir.vpk"), map_package::PACK_NAME), (w.work.join("pak100_dir.vpk"), map_package::PACK_NAME)] {
        let error = map_package::pack(&dest, Some(&w.addons), &sheets(), &w.work, &cancel).unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}
