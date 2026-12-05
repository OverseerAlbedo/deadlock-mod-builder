//! The app's shared package for hero tags: the merge of the installed mods'
//! values, the number it takes in the addons folder, its marker and what it
//! may replace, the written file and the stale check, on small made-up files
//! in the game's format and on made-up packages in a temporary folder.
use deadlock_components::hero_tags;
use deadlock_core::CancellationToken;
use deadlock_pipeline::shared_package::{
    self, choose_slot, is_own, merge_tags, AddonFile, HeroValues, Outcome, SharedKind, ValuesEntry, MARKER, NOT_OURS, NO_FREE_SLOT, NO_SLOT_BELOW,
};
use deadlock_project::hero_tags::HeroTagRow;
use std::path::{Path, PathBuf};

const SAMPLE: &str = "models/heroes_wip/sample/sample.vmdl";
const OTHER: &str = "models/heroes_wip/other/other.vmdl";
const ENGLISH: &str = "resource/localization/citadel_heroes/citadel_heroes_english.txt";
const GERMAN: &str = "resource/localization/citadel_heroes/citadel_heroes_german.txt";
const PROJECT_MARKER: &str = "resource/deadlock_mod_builder/0123456789abcdef.txt";

fn keys(hero: &str) -> [String; 3] {
    [1, 2, 3].map(|n| format!("Citadel_{hero}_HeroTag_{n}"))
}
fn row(slot: u8, text: &str) -> HeroTagRow {
    HeroTagRow { slot, enabled: true, text: text.into() }
}
fn hero(model: &str, word: &str, rows: Vec<HeroTagRow>) -> HeroValues {
    HeroValues { model: model.into(), keys: keys(word), rows, classes: vec![], colors: None, name_area: None }
}
fn entry(source: &str, recorded: u64, heroes: Vec<HeroValues>) -> ValuesEntry {
    ValuesEntry { source: source.into(), recorded, heroes }
}

/// A made-up heroes text file: byte-order mark, CRLF, both heroes' tags.
fn text(language: &str, sample: [&str; 3], other: [&str; 3], extra: &str) -> String {
    let mut lines = vec!["\u{feff}\"lang\"".to_owned(), "{".into(), format!("\t\"Language\"\t\t\"{language}\""), "\t\"Tokens\"".into(), "\t{".into()];
    for (i, tag) in sample.iter().enumerate() {
        lines.push(format!("\t\t\"Citadel_Sample_HeroTag_{}\"\t\"{tag}\"", i + 1));
    }
    lines.push(format!("\t\t\"citadel_ability_sample_desc\"\t\"{extra}\""));
    for (i, tag) in other.iter().enumerate() {
        lines.push(format!("\t\t\"Citadel_Other_HeroTag_{}\" \"{tag}\"", i + 1));
    }
    lines.extend(["\t}".into(), "}".into(), String::new()]);
    lines.join("\r\n")
}
const GAME_SAMPLE: [&str; 3] = ["S1", "S2", "S3"];
const GAME_OTHER: [&str; 3] = ["O1", "O2", "O3"];
/// A game folder (`<temp>/game/pak01_dir.vpk` beside its heroes text) and an addons folder.
struct Game {
    _temp: tempfile::TempDir,
    archive: PathBuf,
    addons: PathBuf,
    work: PathBuf,
}
fn game() -> Game {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("game").join("pak01_dir.vpk");
    let folder = hero_tags::folder(&archive);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("citadel_heroes_english.txt"), text("english", GAME_SAMPLE, GAME_OTHER, "Line")).unwrap();
    std::fs::write(folder.join("citadel_heroes_german.txt"), text("german", ["s1", "s2", "s3"], ["o1", "o2", "o3"], "Zeile")).unwrap();
    std::fs::write(folder.join("citadel_heroes_danish.txt"), "\u{feff}\"lang\"\r\n{\r\n\t\"Tokens\"\r\n\t{\r\n\t}\r\n}\r\n").unwrap();
    let addons = temp.path().join("addons");
    let work = temp.path().join("work");
    std::fs::create_dir_all(&addons).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    Game { archive, addons, work, _temp: temp }
}
/// A package made with the app's own writer, holding `entries` (path, bytes).
fn package(path: &Path, entries: &[(&str, &[u8])]) {
    let stage = tempfile::tempdir().unwrap();
    for (relative, bytes) in entries {
        let file = stage.path().join(relative);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
    let files: Vec<String> = entries.iter().map(|(p, _)| (*p).to_owned()).collect();
    deadlock_vpk::write_vpk(stage.path(), &files, path, None, 2, &mut || Ok(())).unwrap();
}
fn paths(path: &Path) -> Vec<String> {
    let vpk = deadlock_vpk::Vpk::open(path).unwrap();
    let mut out: Vec<String> = vpk.entries.values().map(|e| e.path.to_lowercase()).collect();
    out.sort();
    out
}
fn read(path: &Path, relative: &str) -> Vec<u8> {
    deadlock_vpk::Vpk::open(path).unwrap().read(relative).unwrap()
}
fn names(folder: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    out.sort();
    out
}
fn sample_values() -> Vec<([String; 3], Vec<HeroTagRow>)> {
    vec![(keys("Sample"), vec![row(1, "New One"), row(3, "New Three")]), (keys("Other"), vec![row(2, "Other Two")])]
}

#[test]
fn the_last_recorded_entry_wins_each_tag_and_the_winners_name_it() {
    // Given out of time order: the merge orders by `recorded`.
    let entries = [
        entry("later-mod", 300, vec![hero(SAMPLE, "Sample", vec![row(2, "Later Two")])]),
        entry("first-mod", 100, vec![hero(SAMPLE, "Sample", vec![row(1, "First One"), row(2, "First Two"), row(3, "First Three")])]),
        entry("other-mod", 200, vec![hero(OTHER, "Other", vec![row(1, "Other One"), HeroTagRow { slot: 3, enabled: false, text: "Switched off".into() }])]),
    ];
    let merged = merge_tags(&entries);
    let sample = merged.heroes.iter().find(|(k, _)| *k == keys("Sample")).expect("the sample hero");
    assert_eq!(sample.1, [row(1, "First One"), row(2, "Later Two"), row(3, "First Three")]);
    let other = merged.heroes.iter().find(|(k, _)| *k == keys("Other")).expect("the other hero");
    assert_eq!(other.1, [row(1, "Other One")], "a switched-off row does not count");
    assert_eq!(merged.heroes.len(), 2);
    let winners: Vec<_> = merged.winners.iter().map(|w| (w.model.as_str(), w.slot, w.text.as_str(), w.source.as_str(), w.recorded)).collect();
    assert_eq!(
        winners,
        [
            (OTHER, 1, "Other One", "other-mod", 200),
            (SAMPLE, 1, "First One", "first-mod", 100),
            (SAMPLE, 2, "Later Two", "later-mod", 300),
            (SAMPLE, 3, "First Three", "first-mod", 100),
        ]
    );
    // The same time: the entry given later wins.
    let tie = merge_tags(&[
        entry("a", 5, vec![hero(SAMPLE, "Sample", vec![row(1, "A")])]),
        entry("b", 5, vec![hero(SAMPLE, "Sample", vec![row(1, "B")])]),
    ]);
    assert_eq!(tie.winners[0].source, "b");
    assert!(merge_tags(&[]).heroes.is_empty());
}

fn file(name: &str, holds: bool) -> AddonFile {
    AddonFile { name: name.into(), holds: if holds { vec![SharedKind::HeroText] } else { vec![] }, unreadable: false }
}
/// The number for a package carrying the hero text.
fn choose(files: &[AddonFile]) -> deadlock_core::Result<u8> {
    choose_slot(files, &[SharedKind::HeroText])
}
fn deleted(removed: Vec<PathBuf>) -> Outcome {
    Outcome::Deleted { removed, left: vec![], switched_off: vec![], repairs: Default::default(), dropped: vec![] }
}
#[test]
fn the_number_is_the_lowest_free_one_below_every_loaded_holder_of_the_hero_text() {
    // Taken numbers; exact names at 14 and 18 hold the hero text.
    let taken = [1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 14, 18, 20, 22, 28, 63, 88, 89, 90, 91, 97, 98, 99];
    let files: Vec<AddonFile> = taken.iter().map(|n| file(&format!("pak{n:02}_dir.vpk"), *n == 14 || *n == 18)).collect();
    assert_eq!(choose(&files).unwrap(), 6);
    // A renamed file takes its number but is not loaded, so it is no holder.
    let renamed = [file("pak02_dir.vpk", false), file("pak03.vpk", false), file("pak04_dir_disabled.vpk", false), file("pak05_dirNOTES.vpk", true), file("pak06_readme.txt", false)];
    assert_eq!(choose(&renamed).unwrap(), 7);
    assert_eq!(choose(&[file("pak18_dirNOTES.vpk", true), file("pak02_dir.vpk", false)]).unwrap(), 3);
    // A name with something before `pak` takes no number; case does not matter.
    assert_eq!(choose(&[file("123456_pak02_dir.vpk", true), file("PAK03_DIR.VPK", false)]).unwrap(), 2);
    assert_eq!(choose(&[file("PAK02_DIR.VPK", false)]).unwrap(), 3);
    // The game loads only two-digit numbers: three digits take no number and hold nothing.
    assert_eq!(choose(&[file("pak104_dir.vpk", true), file("pak021_dir.vpk", true)]).unwrap(), 2);
    assert_eq!(shared_package::slot_of("pak104_dir.vpk"), None);
    assert_eq!(shared_package::loaded_slot("pak104_dir.vpk"), None);
    // No free number below the lowest holder: the error names that file.
    let low = choose(&[file("pak02_dir.vpk", false), file("pak03_dir.vpk", false), file("pak04_dir.vpk", true), file("pak09_dir.vpk", true)]).unwrap_err().to_string();
    assert!(low.contains(NO_SLOT_BELOW) && low.contains("pak04_dir.vpk"), "{low}");
    let first = choose(&[file("pak01_dir.vpk", true)]).unwrap_err().to_string();
    assert!(first.contains(NO_SLOT_BELOW) && first.contains("pak01_dir.vpk"), "{first}");
    // Every number taken.
    let full: Vec<AddonFile> = (1..=99).map(|n| file(&format!("pak{n:02}_dir.vpk"), false)).collect();
    assert!(choose(&full).unwrap_err().to_string().contains(NO_FREE_SLOT));
    assert_eq!(choose(&[]).unwrap(), 2);
}

#[test]
fn only_the_shared_package_marker_makes_a_file_the_apps_own() {
    assert!(is_own([MARKER]));
    assert!(is_own([MARKER, ENGLISH, GERMAN]));
    assert!(is_own(["Resource/Deadlock_Mod_Builder/Shared_Package.json", ENGLISH]));
    assert!(!is_own([ENGLISH]), "no marker");
    assert!(!is_own([PROJECT_MARKER]), "a project's marker is not the package's");
    assert!(!is_own([MARKER, PROJECT_MARKER]), "a project's file that also holds the marker path");
    assert!(!is_own([MARKER, ENGLISH, "models/heroes_wip/sample/sample.vmdl_c"]), "anything else in it");
    assert!(!is_own(Vec::<&str>::new()));
}

#[test]
fn a_project_marker_package_is_never_found_replaced_or_removed() {
    let game = game();
    let cancel = CancellationToken::new();
    let project = game.addons.join("pak30_dir.vpk");
    package(&project, &[(PROJECT_MARKER, b"project")]);
    let before = std::fs::read(&project).unwrap();
    assert!(shared_package::find_own(&game.addons).unwrap().is_empty());
    // With values, at another number.
    let written = shared_package::write(&game.addons, 6, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap();
    assert!(matches!(written, Outcome::Written(_)));
    assert_eq!(std::fs::read(&project).unwrap(), before);
    // At its number: refused.
    let refused = shared_package::write(&game.addons, 30, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap_err().to_string();
    assert!(refused.contains(NOT_OURS) && refused.contains("pak30_dir.vpk"), "{refused}");
    assert_eq!(std::fs::read(&project).unwrap(), before);
    // No values left: the app's package goes, the project's file stays.
    let gone = shared_package::write(&game.addons, 6, &game.archive, &[], &[], &game.work, &cancel).unwrap();
    assert_eq!(gone, deleted(vec![game.addons.join("pak06_dir.vpk")]));
    assert_eq!(std::fs::read(&project).unwrap(), before);
    assert_eq!(names(&game.addons), ["pak30_dir.vpk"]);
}

#[test]
fn the_package_replaces_only_its_own_files_and_holds_the_marker_and_the_merged_text() {
    let game = game();
    let cancel = CancellationToken::new();
    // A file at the chosen number without the marker is never replaced.
    let foreign = game.addons.join("pak06_dir.vpk");
    package(&foreign, &[("materials/other.vmat_c", b"another mod")]);
    let before = std::fs::read(&foreign).unwrap();
    let refused = shared_package::write(&game.addons, 6, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap_err().to_string();
    assert!(refused.contains(NOT_OURS) && refused.contains("pak06_dir.vpk"), "{refused}");
    assert_eq!(std::fs::read(&foreign).unwrap(), before);
    // Nor beside a renamed file that takes the number.
    package(&game.addons.join("pak07_dirNOTES.vpk"), &[("materials/sample.vmat_c", b"x")]);
    let renamed = shared_package::write(&game.addons, 7, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap_err().to_string();
    assert!(renamed.contains(NOT_OURS) && renamed.contains("pak07_dirNOTES.vpk"), "{renamed}");
    // Two of the app's packages under other loaded names: both go, one is written.
    package(&game.addons.join("pak40_dir.vpk"), &[(MARKER, b"{\"schema\":1}\n"), (ENGLISH, b"old")]);
    package(&game.addons.join("pak41_dir.vpk"), &[(MARKER, b"{\"schema\":1}\n")]);
    let mut found = shared_package::find_own(&game.addons).unwrap();
    found.sort();
    assert_eq!(found, [game.addons.join("pak40_dir.vpk"), game.addons.join("pak41_dir.vpk")]);
    let Outcome::Written(written) = shared_package::write(&game.addons, 8, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap() else {
        panic!("written")
    };
    let target = game.addons.join("pak08_dir.vpk");
    assert_eq!(written.path, target);
    let mut removed = written.removed.clone();
    removed.sort();
    assert_eq!(removed, [game.addons.join("pak40_dir.vpk"), game.addons.join("pak41_dir.vpk")]);
    assert_eq!(names(&game.addons), ["pak06_dir.vpk", "pak07_dirNOTES.vpk", "pak08_dir.vpk"]);
    assert_eq!(shared_package::find_own(&game.addons).unwrap(), [target.clone()]);
    // What it holds: the marker and the merged text of every language with the keys.
    let mut expected: Vec<String> = [ENGLISH, GERMAN, MARKER].iter().map(|p| p.to_lowercase()).collect();
    expected.sort();
    assert_eq!(paths(&target), expected);
    assert_eq!(read(&target, ENGLISH), text("english", ["New One", "S2", "New Three"], ["O1", "Other Two", "O3"], "Line").into_bytes());
    assert_eq!(read(&target, GERMAN), text("german", ["New One", "s2", "New Three"], ["o1", "Other Two", "o3"], "Zeile").into_bytes());
    assert_eq!(read(&target, MARKER), shared_package::MARKER_TEXT.as_bytes());
    let bytes = std::fs::read(&target).unwrap();
    assert_eq!(written.size, bytes.len() as u64);
    assert_eq!(written.sha256, deadlock_components::resource_fingerprint(&bytes));
    let mut entries = written.entries.clone();
    entries.sort();
    assert_eq!(entries.len(), 3);
    // Its own file at the chosen number is replaced.
    let again = shared_package::write(&game.addons, 8, &game.archive, &[(keys("Sample"), vec![row(2, "Only Two")])], &[], &game.work, &cancel).unwrap();
    assert!(matches!(&again, Outcome::Written(w) if w.removed.is_empty()));
    assert_eq!(read(&target, ENGLISH), text("english", ["S1", "Only Two", "S3"], GAME_OTHER, "Line").into_bytes());
    // No values left: the package is deleted, nothing else.
    let gone = shared_package::write(&game.addons, 8, &game.archive, &[], &[], &game.work, &cancel).unwrap();
    assert_eq!(gone, deleted(vec![target.clone()]));
    assert_eq!(names(&game.addons), ["pak06_dir.vpk", "pak07_dirNOTES.vpk"]);
    assert_eq!(std::fs::read(&foreign).unwrap(), before);
    // Numbers outside 02 to 99.
    for slot in [0, 1, 100] {
        assert!(shared_package::write(&game.addons, slot, &game.archive, &sample_values(), &[], &game.work, &cancel).is_err(), "{slot}");
    }
    assert_eq!(names(&game.work), Vec::<String>::new(), "the private folder is left empty");
}

#[test]
fn no_values_left_removes_the_package_whatever_number_is_given() {
    // Removing needs no free number: a foreign file at the number given changes nothing.
    let game = game();
    let cancel = CancellationToken::new();
    shared_package::write(&game.addons, 9, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap();
    let foreign = game.addons.join("pak06_dir.vpk");
    package(&foreign, &[(ENGLISH, b"another mod's text")]);
    let before = std::fs::read(&foreign).unwrap();
    let gone = shared_package::write(&game.addons, 6, &game.archive, &[], &[], &game.work, &cancel).unwrap();
    assert_eq!(gone, deleted(vec![game.addons.join("pak09_dir.vpk")]));
    assert_eq!(std::fs::read(&foreign).unwrap(), before);
    assert_eq!(names(&game.addons), ["pak06_dir.vpk"]);
}

#[test]
fn a_changed_game_text_makes_the_package_stale_and_a_rewrite_uses_the_new_text() {
    let game = game();
    let cancel = CancellationToken::new();
    let Outcome::Written(written) = shared_package::write(&game.addons, 6, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap() else {
        panic!("written")
    };
    assert!(!shared_package::stale(&game.archive, &written.base));
    // The digests are kept in a state file between runs.
    let kept: Vec<shared_package::BaseDigest> = serde_json::from_str(&serde_json::to_string(&written.base).unwrap()).unwrap();
    assert!(!shared_package::stale(&game.archive, &kept));
    // The game's text changes (another line of the same file).
    let folder = hero_tags::folder(&game.archive);
    std::fs::write(folder.join("citadel_heroes_english.txt"), text("english", GAME_SAMPLE, GAME_OTHER, "New line")).unwrap();
    assert!(shared_package::stale(&game.archive, &kept));
    let Outcome::Written(rebuilt) = shared_package::write(&game.addons, 6, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap() else {
        panic!("written")
    };
    assert_eq!(read(&rebuilt.path, ENGLISH), text("english", ["New One", "S2", "New Three"], ["O1", "Other Two", "O3"], "New line").into_bytes());
    assert!(!shared_package::stale(&game.archive, &rebuilt.base));
    // A language file added or removed.
    std::fs::write(folder.join("citadel_heroes_french.txt"), text("french", GAME_SAMPLE, GAME_OTHER, "Ligne")).unwrap();
    assert!(shared_package::stale(&game.archive, &rebuilt.base));
    std::fs::remove_file(folder.join("citadel_heroes_french.txt")).unwrap();
    std::fs::remove_file(folder.join("citadel_heroes_danish.txt")).unwrap();
    assert!(shared_package::stale(&game.archive, &rebuilt.base));
    assert!(shared_package::stale(&game.archive.with_file_name("elsewhere.vpk").join("x"), &rebuilt.base), "no folder");
}

// ---- Ownership is checked again at every replace and delete; numbers, holders and heroes.

#[test]
fn one_hero_under_two_model_paths_is_merged_by_its_keys_and_time() {
    let entries = [
        entry("later", 200, vec![hero("models/heroes/sample/sample.vmdl", "Sample", vec![row(1, "Later")])]),
        entry("first", 100, vec![hero(SAMPLE, "Sample", vec![row(1, "First"), row(2, "Two")])]),
    ];
    let merged = merge_tags(&entries);
    assert_eq!(merged.heroes, [(keys("Sample"), vec![row(1, "Later"), row(2, "Two")])]);
    assert_eq!(merged.winners.iter().map(|w| (w.slot, w.source.as_str())).collect::<Vec<_>>(), [(1, "later"), (2, "first")]);
}

#[test]
fn a_number_at_or_above_the_lowest_holder_is_refused() {
    let game = game();
    let cancel = CancellationToken::new();
    package(&game.addons.join("pak05_dir.vpk"), &[(ENGLISH, b"another mod's text")]);
    let refused = shared_package::write(&game.addons, 6, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap_err().to_string();
    assert!(refused.contains(NO_SLOT_BELOW) && refused.contains("pak05_dir.vpk"), "{refused}");
    assert_eq!(names(&game.addons), ["pak05_dir.vpk"]);
    assert!(matches!(shared_package::write(&game.addons, 4, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap(), Outcome::Written(_)));
}

#[test]
fn an_unreadable_package_counts_as_a_holder() {
    let game = game();
    let cancel = CancellationToken::new();
    std::fs::write(game.addons.join("pak04_dir.vpk"), b"not a package").unwrap();
    let scan = shared_package::scan(&game.addons).unwrap();
    assert_eq!(scan.files, [AddonFile { name: "pak04_dir.vpk".into(), holds: vec![], unreadable: true }]);
    let refused = shared_package::write(&game.addons, 6, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap_err().to_string();
    assert!(refused.contains(NO_SLOT_BELOW) && refused.contains("pak04_dir.vpk"), "{refused}");
    assert_eq!(choose(&scan.files).unwrap(), 2);
    let full: Vec<AddonFile> = [2, 3].iter().map(|n| file(&format!("pak{n:02}_dir.vpk"), false)).chain(scan.files.clone()).collect();
    assert!(choose(&full).unwrap_err().to_string().contains("pak04_dir.vpk"));
}

#[test]
fn a_hero_whose_keys_the_english_text_lacks_is_left_out_and_named() {
    let game = game();
    let cancel = CancellationToken::new();
    let values = vec![(keys("Missing"), vec![row(1, "X")]), (keys("Sample"), vec![row(2, "Kept")])];
    let Outcome::Written(written) = shared_package::write(&game.addons, 6, &game.archive, &values, &[], &game.work, &cancel).unwrap() else { panic!("written") };
    assert_eq!(written.dropped.len(), 1);
    assert_eq!(written.dropped[0].keys, keys("Missing"));
    assert!(written.dropped[0].reason.contains(hero_tags::TAG_MISSING) && written.dropped[0].reason.contains("Citadel_Missing_HeroTag_1"));
    assert_eq!(read(&written.path, ENGLISH), text("english", ["S1", "Kept", "S3"], GAME_OTHER, "Line").into_bytes());
    // Every hero left out: nothing can show, the package goes and the reasons stay.
    let gone = shared_package::write(&game.addons, 6, &game.archive, &values[..1], &[], &game.work, &cancel).unwrap();
    let Outcome::Deleted { removed, left, dropped, .. } = gone else { panic!("deleted") };
    assert_eq!((removed, left, dropped.len()), (vec![game.addons.join("pak06_dir.vpk")], vec![], 1));
}

#[test]
fn a_file_that_is_no_longer_the_apps_is_never_deleted() {
    // The scan said the app's file was here; a mod manager has put another mod in its place since.
    let game = game();
    let path = game.addons.join("pak05_dir.vpk");
    package(&path, &[("materials/other.vmat_c", b"a user's mod")]);
    let before = std::fs::read(&path).unwrap();
    assert_eq!(shared_package::remove_if_own(&game.addons, &path).unwrap(), shared_package::Removal::NotOwn);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(names(&game.addons), ["pak05_dir.vpk"]);
    assert_eq!(shared_package::remove_if_own(&game.addons, &game.addons.join("pak09_dir.vpk")).unwrap(), shared_package::Removal::Gone);
    package(&game.addons.join("pak07_dir.vpk"), &[(MARKER, b"{\"schema\":1}\n")]);
    assert_eq!(shared_package::remove_if_own(&game.addons, &game.addons.join("pak07_dir.vpk")).unwrap(), shared_package::Removal::Removed);
    assert_eq!(names(&game.addons), ["pak05_dir.vpk"]);
}

#[test]
fn publishing_never_overwrites_a_file_that_appeared_or_changed_owner() {
    let game = game();
    let cancel = CancellationToken::new();
    let pending = game.work.join("pending.vpk");
    package(&pending, &[(MARKER, b"{\"schema\":1}\n"), (ENGLISH, b"new")]);
    // Free when scanned, taken by now.
    let target = game.addons.join("pak06_dir.vpk");
    package(&target, &[("materials/other.vmat_c", b"arrived later")]);
    let before = std::fs::read(&target).unwrap();
    let refused = shared_package::publish(&game.addons, &pending, &target, false, &cancel).unwrap_err().to_string();
    assert!(refused.contains(NOT_OURS), "{refused}");
    assert_eq!(std::fs::read(&target).unwrap(), before);
    // The app's own when scanned, another mod's by now.
    let refused = shared_package::publish(&game.addons, &pending, &target, true, &cancel).unwrap_err().to_string();
    assert!(refused.contains(NOT_OURS), "{refused}");
    assert_eq!(std::fs::read(&target).unwrap(), before);
    assert_eq!(names(&game.addons), ["pak06_dir.vpk"], "no private copy left behind");
    // Still the app's own: replaced.
    let own = game.addons.join("pak07_dir.vpk");
    package(&own, &[(MARKER, b"{\"schema\":1}\n")]);
    shared_package::publish(&game.addons, &pending, &own, true, &cancel).unwrap();
    assert_eq!(std::fs::read(&own).unwrap(), std::fs::read(&pending).unwrap());
    assert_eq!(names(&game.addons), ["pak06_dir.vpk", "pak07_dir.vpk"]);
}

#[cfg(windows)]
#[test]
fn an_old_package_that_cannot_be_removed_is_reported_with_the_new_one() {
    use std::os::windows::fs::OpenOptionsExt;
    let game = game();
    let cancel = CancellationToken::new();
    let old = game.addons.join("pak41_dir.vpk");
    package(&old, &[(MARKER, b"{\"schema\":1}\n")]);
    // Held open without sharing delete, as a running game may hold it.
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&old).unwrap();
    let outcome = shared_package::write(&game.addons, 8, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap();
    let Outcome::Written(written) = outcome else { panic!("written") };
    assert_eq!(written.path, game.addons.join("pak08_dir.vpk"));
    assert_eq!((written.removed.clone(), written.left.clone()), (vec![], vec![old.clone()]));
    assert!(old.exists());
    drop(held);
    // With no values the same: what could not go is named, not an error.
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&old).unwrap();
    let gone = shared_package::write(&game.addons, 8, &game.archive, &[], &[], &game.work, &cancel).unwrap();
    assert!(matches!(&gone, Outcome::Deleted { removed, left, .. } if *removed == [game.addons.join("pak08_dir.vpk")] && *left == [old.clone()]), "{gone:?}");
    drop(held);
    assert_eq!(names(&game.addons), ["pak41_dir.vpk"]);
}

#[test]
fn the_apps_package_switched_off_under_a_name_the_game_does_not_load_is_left_alone() {
    let game = game();
    let cancel = CancellationToken::new();
    for name in ["123_pak05_dir.vpk", "pak40_dirOLD.vpk", "pak02_dir.vpk.disabled", "pak03_dir.vpk.off", "pak04_dir.VPK.bak"] {
        let off = game.addons.join(name);
        package(&off, &[(MARKER, b"{\"schema\":1}\n"), (ENGLISH, b"old")]);
        let before = std::fs::read(&off).unwrap();
        assert_eq!(shared_package::find_own(&game.addons).unwrap(), [off.clone()]);
        for values in [sample_values(), vec![]] {
            let outcome = shared_package::write(&game.addons, 6, &game.archive, &values, &[], &game.work, &cancel).unwrap();
            assert_eq!(outcome, Outcome::SwitchedOff { files: vec![off.clone()], repairs: Default::default() }, "{name}");
            assert_eq!(std::fs::read(&off).unwrap(), before);
            assert_eq!(names(&game.addons), [name]);
        }
        std::fs::remove_file(&off).unwrap();
    }
}

#[test]
fn a_switched_off_name_after_vpk_counts_only_with_the_apps_marker() {
    let game = game();
    let cancel = CancellationToken::new();
    // Another maker's mod switched off this way, and a file that is no package: not the app's, left alone.
    let theirs = game.addons.join("pak02_dir.vpk.disabled");
    package(&theirs, &[(ENGLISH, b"theirs")]);
    let junk = game.addons.join("pak03_dir.vpk.bak");
    std::fs::write(&junk, b"not a package").unwrap();
    let (theirs_bytes, junk_bytes) = (std::fs::read(&theirs).unwrap(), std::fs::read(&junk).unwrap());
    let looked = shared_package::look(&game.addons).unwrap();
    assert!(looked.own.is_empty(), "{looked:?}");
    // Their numbers stay taken, and nothing they hold counts against a number.
    assert_eq!(choose(&looked.files).unwrap(), 4);
    let Outcome::Written(written) = shared_package::write(&game.addons, 4, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap() else { panic!("written") };
    assert_eq!(written.path, game.addons.join("pak04_dir.vpk"));
    assert!(written.switched_off.is_empty());
    assert_eq!((std::fs::read(&theirs).unwrap(), std::fs::read(&junk).unwrap()), (theirs_bytes, junk_bytes));
    // With the app's package loaded too, a switched-off copy is listed and kept, never removed.
    let off = game.addons.join("pak05_dir.vpk.disabled");
    package(&off, &[(MARKER, b"{\"schema\":1}\n"), (ENGLISH, b"old")]);
    let Outcome::Written(again) = shared_package::write(&game.addons, 4, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap() else { panic!("written") };
    assert_eq!(again.switched_off, [off.clone()]);
    let gone = shared_package::write(&game.addons, 4, &game.archive, &[], &[], &game.work, &cancel).unwrap();
    assert!(matches!(&gone, Outcome::Deleted { switched_off, .. } if *switched_off == [off.clone()]), "{gone:?}");
    assert!(off.exists());
}

#[test]
fn a_private_leftover_of_the_apps_package_is_not_a_switched_off_copy() {
    let game = game();
    let leftover = game.addons.join(LEFTOVER);
    package(&leftover, &[(MARKER, b"{\"schema\":1}\n")]);
    let looked = shared_package::look(&game.addons).unwrap();
    assert!(looked.own.is_empty(), "{looked:?}");
    assert_eq!(shared_package::leftovers(&looked.files), [LEFTOVER]);
}

#[test]
fn the_text_read_must_be_the_text_the_digests_name() {
    let game = game();
    let base = shared_package::base_digests(&game.archive).unwrap();
    let folder = hero_tags::folder(&game.archive);
    let receipt = hero_tags::render_many(&folder, &sample_values()).unwrap().receipt;
    shared_package::base_matches(&base, &receipt).unwrap();
    std::fs::write(folder.join("citadel_heroes_english.txt"), text("english", GAME_SAMPLE, GAME_OTHER, "Changed")).unwrap();
    let moved = hero_tags::render_many(&folder, &sample_values()).unwrap().receipt;
    let error = shared_package::base_matches(&base, &moved).unwrap_err().to_string();
    assert!(error.contains(shared_package::BASE_MOVED), "{error}");
}

// ---- A file moved to a private name always finds its way back, or is named.

const LEFTOVER: &str = ".dmb-check-0123456789abcdef0123456789abcdef--pak05_dir.vpk.tmp";

#[test]
fn a_leftover_private_file_goes_back_to_its_name() {
    // A run stopped between moving a file to its private name and moving it back.
    let game = game();
    let cancel = CancellationToken::new();
    let leftover = game.addons.join(LEFTOVER);
    package(&leftover, &[("materials/other.vmat_c", b"a user's mod")]);
    let before = std::fs::read(&leftover).unwrap();
    let scan = shared_package::scan(&game.addons).unwrap();
    assert_eq!(scan.repairs.restored, [game.addons.join("pak05_dir.vpk")]);
    assert!(scan.repairs.stranded.is_empty());
    assert_eq!(std::fs::read(game.addons.join("pak05_dir.vpk")).unwrap(), before);
    assert_eq!(names(&game.addons), ["pak05_dir.vpk"]);
    assert!(scan.files.iter().any(|f| f.name == "pak05_dir.vpk"));
    // `write` reports what its scan put back.
    std::fs::rename(game.addons.join("pak05_dir.vpk"), &leftover).unwrap();
    let Outcome::Written(written) = shared_package::write(&game.addons, 6, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap() else { panic!("written") };
    assert_eq!(written.repairs.restored, [game.addons.join("pak05_dir.vpk")]);
}

#[test]
fn a_leftover_whose_name_is_taken_stays_and_is_named() {
    // Moving back fails when the old name is taken: nothing is replaced, both are named.
    let game = game();
    let cancel = CancellationToken::new();
    let leftover = game.addons.join(LEFTOVER);
    package(&leftover, &[("materials/other.vmat_c", b"a user's mod")]);
    let taken = game.addons.join("pak05_dir.vpk");
    package(&taken, &[("materials/other.vmat_c", b"another mod")]);
    let (left_bytes, taken_bytes) = (std::fs::read(&leftover).unwrap(), std::fs::read(&taken).unwrap());
    let scan = shared_package::scan(&game.addons).unwrap();
    assert!(scan.repairs.restored.is_empty());
    assert_eq!(scan.repairs.stranded, [shared_package::Stranded { private: leftover.clone(), original: taken.clone() }]);
    assert_eq!((std::fs::read(&leftover).unwrap(), std::fs::read(&taken).unwrap()), (left_bytes, taken_bytes));
    let Outcome::Written(written) = shared_package::write(&game.addons, 6, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap() else { panic!("written") };
    assert_eq!(written.repairs.stranded.len(), 1);
    assert!(leftover.exists());
    // A leftover copy of the app's own package whose name is taken is only a stale copy: it goes.
    std::fs::remove_file(&leftover).unwrap();
    package(&leftover, &[(MARKER, b"{\"schema\":1}\n")]);
    let scan = shared_package::scan(&game.addons).unwrap();
    assert!(scan.repairs.stranded.is_empty() && scan.repairs.restored.is_empty());
    assert!(!leftover.exists());
}

#[test]
fn a_read_only_package_of_ours_is_removed_and_leaves_no_private_file() {
    // The standard library deletes a read-only file, so read-only is no reason to keep it.
    let game = game();
    let cancel = CancellationToken::new();
    let old = game.addons.join("pak41_dir.vpk");
    package(&old, &[(MARKER, b"{\"schema\":1}\n")]);
    let mut permissions = std::fs::metadata(&old).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&old, permissions).unwrap();
    let Outcome::Written(written) = shared_package::write(&game.addons, 8, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap() else { panic!("written") };
    assert_eq!((written.removed.clone(), written.left.clone()), (vec![old.clone()], vec![]));
    assert_eq!(written.repairs, Default::default());
    assert_eq!(names(&game.addons), ["pak08_dir.vpk"], "no private file left");
}

#[test]
fn a_switched_off_copy_beside_a_loaded_package_is_left_alone() {
    let game = game();
    let cancel = CancellationToken::new();
    let loaded = game.addons.join("pak41_dir.vpk");
    let off = game.addons.join("pak40_dirOLD.vpk");
    package(&loaded, &[(MARKER, b"{\"schema\":1}\n")]);
    package(&off, &[(MARKER, b"{\"schema\":1}\n"), (ENGLISH, b"old")]);
    let before = std::fs::read(&off).unwrap();
    let Outcome::Written(written) = shared_package::write(&game.addons, 8, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap() else { panic!("written") };
    assert_eq!((written.removed.clone(), written.switched_off.clone()), (vec![loaded.clone()], vec![off.clone()]));
    assert_eq!(std::fs::read(&off).unwrap(), before);
    // Its number is taken: nothing is put beside it.
    let refused = shared_package::write(&game.addons, 40, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap_err().to_string();
    assert!(refused.contains(shared_package::OFF_HERE) && refused.contains("pak40_dirOLD.vpk"), "{refused}");
    // No values: the loaded package goes, the switched-off copy stays.
    let gone = shared_package::write(&game.addons, 8, &game.archive, &[], &[], &game.work, &cancel).unwrap();
    assert!(matches!(&gone, Outcome::Deleted { removed, switched_off, .. } if *removed == [game.addons.join("pak08_dir.vpk")] && *switched_off == [off.clone()]), "{gone:?}");
    assert_eq!(std::fs::read(&off).unwrap(), before);
    assert_eq!(names(&game.addons), ["pak40_dirOLD.vpk"]);
}

#[cfg(windows)]
#[test]
fn a_file_that_no_longer_looks_ours_is_not_moved_at_all() {
    // Held open without sharing delete: any move would fail, so NotOwn shows it was not tried.
    use std::os::windows::fs::OpenOptionsExt;
    let game = game();
    let path = game.addons.join("pak05_dir.vpk");
    package(&path, &[("materials/other.vmat_c", b"a user's mod")]);
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();
    assert_eq!(shared_package::remove_if_own(&game.addons, &path).unwrap(), shared_package::Removal::NotOwn);
    drop(held);
}

// ---- What the reconcile reads from the addons folder.

#[test]
fn the_sources_are_the_loaded_files_with_their_identity_and_english_text() {
    let game = game();
    let english = text("english", ["Old One", "S2", "S3"], GAME_OTHER, "Line");
    package(&game.addons.join("pak05_dir.vpk"), &[(ENGLISH, english.as_bytes()), ("materials/x.vmat_c", b"x"), ("models/heroes_wip/sample/sample.vmdl_c", b"m")]);
    package(&game.addons.join("pak07_dirOFF.vpk"), &[(ENGLISH, english.as_bytes())]);
    package(&game.addons.join("pak09_dir.vpk"), &[("materials/y.vmat_c", b"y")]);
    package(&game.addons.join("pak11_dir.vpk"), &[(MARKER, b"{\"schema\":1}\n")]);
    std::fs::write(game.addons.join("pak12_dir.vpk"), b"not a package").unwrap();
    // A loaded file that cannot be read: the sources are not known, and that is said.
    let scan = shared_package::scan(&game.addons).unwrap();
    let error = shared_package::sources(&game.addons, &scan.files).unwrap_err().to_string();
    assert!(error.contains("pak12_dir.vpk") && error.contains(shared_package::LEFT_AS_IS), "{error}");
    std::fs::remove_file(game.addons.join("pak12_dir.vpk")).unwrap();
    let scan = shared_package::scan(&game.addons).unwrap();
    let sources = shared_package::sources(&game.addons, &scan.files).unwrap();
    let summary: Vec<_> = sources.iter().map(|s| (s.name.as_str(), s.english.is_some())).collect();
    assert_eq!(summary, [("pak05_dir.vpk", true), ("pak09_dir.vpk", false)], "loaded names only, not the app's own");
    assert_eq!(sources[0].identity, deadlock_pipeline::mod_update::identity_of(&game.addons.join("pak05_dir.vpk")).unwrap());
    assert_eq!(sources[0].english.as_deref(), Some(english.as_bytes()));
    assert_eq!(sources[0].models, [SAMPLE], "the hero models the package holds");
}

#[test]
fn an_older_mods_tags_are_read_back_against_the_games_text() {
    let game_text = text("english", GAME_SAMPLE, GAME_OTHER, "Line");
    let mod_text = text("english", ["Mine One", "S2", "Mine Three"], ["Changed", "O2", "O3"], "Old line");
    let rows = shared_package::read_back_tags(game_text.as_bytes(), mod_text.as_bytes(), &keys("Sample"));
    assert_eq!(rows, [row(1, "Mine One"), row(3, "Mine Three")], "only the hero's own tags that differ from the game's");
    assert!(shared_package::read_back_tags(game_text.as_bytes(), game_text.as_bytes(), &keys("Sample")).is_empty());
    assert!(shared_package::read_back_tags(game_text.as_bytes(), b"not a text file", &keys("Sample")).is_empty());
}

#[test]
fn the_install_hook_is_called_only_inside_its_scope() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let seen: Rc<RefCell<Vec<String>>> = Rc::default();
    let values = [hero(SAMPLE, "Sample", vec![row(1, "A")])];
    let project = deadlock_project::Project::default();
    // No hook: nothing happens, nothing fails.
    shared_package::before_copy(&project, "identity-0", &values).unwrap();
    let record = seen.clone();
    let hook: Rc<shared_package::BeforeCopy> = Rc::new(move |call: &shared_package::InstallValues| {
        record.borrow_mut().push(format!("{} {}", call.identity, call.heroes.len()));
        if call.identity == "refuse" { Err(deadlock_core::CoreError::Integrity("refused".into())) } else { Ok(()) }
    });
    let result = shared_package::with_before_copy(hook, || {
        shared_package::before_copy(&project, "identity-1", &values).unwrap();
        shared_package::before_copy(&project, "refuse", &[]).unwrap_err().to_string()
    });
    assert!(result.contains("refused"));
    shared_package::before_copy(&project, "identity-2", &values).unwrap();
    assert_eq!(*seen.borrow(), ["identity-1 1", "refuse 0"]);
}

fn identity_of_file(addons: &Path, name: &str) -> String {
    deadlock_pipeline::mod_update::identity_of(&addons.join(name)).unwrap()
}
fn no_old(_: &shared_package::AddonSource) -> Option<shared_package::OldMod> {
    None
}
fn hero_keys(model: &str) -> Result<[String; 3], &'static str> {
    match model {
        SAMPLE => Ok(keys("Sample")),
        OTHER => Ok(keys("Other")),
        _ => Err(hero_tags::KEYS_NOT_LOADED),
    }
}
fn english_of(outcome: &Outcome) -> String {
    let Outcome::Written(written) = outcome else { panic!("{outcome:?}") };
    String::from_utf8(read(&written.path, ENGLISH)).unwrap()
}

#[test]
fn a_reconcile_merges_the_loaded_mods_and_forgets_a_deleted_or_renamed_one() {
    let game = game();
    let cancel = CancellationToken::new();
    package(&game.addons.join("pak10_dir.vpk"), &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
    package(&game.addons.join("pak11_dir.vpk"), &[("resource/deadlock_mod_builder/bbbb.txt", b"b")]);
    let mut values = std::collections::BTreeMap::new();
    values.insert(identity_of_file(&game.addons, "pak10_dir.vpk"), entry("First", 1, vec![hero(SAMPLE, "Sample", vec![row(1, "Mine")])]));
    values.insert(identity_of_file(&game.addons, "pak11_dir.vpk"), entry("Second", 2, vec![hero(OTHER, "Other", vec![row(2, "Theirs")])]));
    let run = |values: &std::collections::BTreeMap<String, ValuesEntry>| {
        shared_package::reconcile(&game.addons, &game.archive, &game.work, values, &no_old, &hero_keys, &cancel).unwrap()
    };
    // Two mods for two heroes: both heroes' tags show.
    let done = run(&values);
    assert_eq!(english_of(&done.outcome), text("english", ["Mine", "S2", "S3"], ["O1", "Theirs", "O3"], "Line"));
    assert_eq!(done.winners.len(), 2);
    let line = shared_package::summary(&done).unwrap();
    assert!(line.contains("pak02_dir.vpk"), "{line}");
    // Renamed in a mod manager: its values leave.
    std::fs::rename(game.addons.join("pak11_dir.vpk"), game.addons.join("pak11_dir.vpk.off")).unwrap();
    let done = run(&values);
    assert_eq!(english_of(&done.outcome), text("english", ["Mine", "S2", "S3"], GAME_OTHER, "Line"));
    // Deleted: no values left, the package goes.
    std::fs::remove_file(game.addons.join("pak10_dir.vpk")).unwrap();
    let done = run(&values);
    assert!(matches!(&done.outcome, Outcome::Deleted { removed, .. } if removed.len() == 1), "{:?}", done.outcome);
    assert!(!game.addons.join("pak02_dir.vpk").exists());
    assert!(shared_package::summary(&done).unwrap().contains("removed"));
    // Nothing to do: nothing to say.
    let done = run(&values);
    assert_eq!(shared_package::summary(&done), None);
}

#[test]
fn an_older_mod_of_the_app_gives_only_its_own_heroes_tags_and_the_last_installed_wins() {
    let game = game();
    let cancel = CancellationToken::new();
    // An older mod for the first hero whose text also holds stale words of the other hero.
    let old_text = text("english", ["Old One", "S2", "S3"], ["Stale", "O2", "O3"], "Older line");
    package(&game.addons.join("pak09_dir.vpk"), &[(ENGLISH, old_text.as_bytes())]);
    // An older mod with no hero named in its record: the one hero model it holds names it.
    let other_text = text("english", ["Stale too", "S2", "S3"], ["O1", "O2", "Their Three"], "Older line");
    package(&game.addons.join("pak07_dir.vpk"), &[(ENGLISH, other_text.as_bytes()), ("models/heroes_wip/other/other.vmdl_c", b"m")]);
    // An older mod whose hero is not known: nothing is taken from it.
    package(&game.addons.join("pak06_dir.vpk"), &[(ENGLISH, text("english", ["Unknown", "S2", "S3"], GAME_OTHER, "x").as_bytes())]);
    // A mod of another maker that carries the hero text.
    package(&game.addons.join("pak08_dir.vpk"), &[(ENGLISH, text("english", ["Foreign", "S2", "S3"], GAME_OTHER, "x").as_bytes())]);
    package(&game.addons.join("pak10_dir.vpk"), &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
    let mut values = std::collections::BTreeMap::new();
    values.insert(identity_of_file(&game.addons, "pak10_dir.vpk"), entry("Newer", 1, vec![hero(SAMPLE, "Sample", vec![row(1, "Mine"), row(2, "Also")])]));
    let old = |source: &shared_package::AddonSource| match source.name.as_str() {
        "pak09_dir.vpk" => Some(shared_package::OldMod { source: "Older".into(), recorded: 5, model: Some(SAMPLE.into()) }),
        "pak07_dir.vpk" => Some(shared_package::OldMod { source: "Other older".into(), recorded: 6, model: None }),
        "pak06_dir.vpk" => Some(shared_package::OldMod { source: "Unknown older".into(), recorded: 7, model: None }),
        _ => None,
    };
    let done = shared_package::reconcile(&game.addons, &game.archive, &game.work, &values, &old, &hero_keys, &cancel).unwrap();
    // The older mod was installed later: its tag wins; the other slot comes from the newer build.
    // The other hero's stale words in its text are not taken; the second older mod gives the other hero's tag.
    assert_eq!(english_of(&done.outcome), text("english", ["Old One", "Also", "S3"], ["O1", "O2", "Their Three"], "Line"));
    assert_eq!(done.read_back, ["Other older", "Older"], "by file name");
    let Outcome::Written(written) = &done.outcome else { unreachable!() };
    assert_eq!(written.path.file_name().unwrap(), "pak02_dir.vpk");
    assert_eq!(done.hidden, ["pak06_dir.vpk", "pak08_dir.vpk"], "the files whose hero text the package now hides");
    let line = shared_package::summary(&done).unwrap();
    assert!(line.contains("older version") && line.contains("pak06_dir.vpk, pak08_dir.vpk"), "{line}");
}

#[test]
fn doubt_leaves_the_package_as_it_is() {
    let game = game();
    let cancel = CancellationToken::new();
    package(&game.addons.join("pak10_dir.vpk"), &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
    let mut values = std::collections::BTreeMap::new();
    values.insert(identity_of_file(&game.addons, "pak10_dir.vpk"), entry("Mine", 1, vec![hero(SAMPLE, "Sample", vec![row(1, "Mine")])]));
    let run = |values: &std::collections::BTreeMap<String, ValuesEntry>, old: &dyn Fn(&shared_package::AddonSource) -> Option<shared_package::OldMod>, keys: &dyn Fn(&str) -> Result<[String; 3], &'static str>| {
        shared_package::reconcile(&game.addons, &game.archive, &game.work, values, old, keys, &cancel)
    };
    run(&values, &no_old, &hero_keys).unwrap();
    let shared = game.addons.join("pak02_dir.vpk");
    let before = std::fs::read(&shared).unwrap();
    let unchanged = |error: String| {
        assert!(error.contains(shared_package::LEFT_AS_IS), "{error}");
        assert_eq!(std::fs::read(&shared).unwrap(), before, "{error}");
    };
    // The mod with the values is gone, but a loaded file cannot be read: nothing is deleted.
    std::fs::remove_file(game.addons.join("pak10_dir.vpk")).unwrap();
    std::fs::write(game.addons.join("pak12_dir.vpk"), b"not a package").unwrap();
    unchanged(run(&values, &no_old, &hero_keys).unwrap_err().to_string());
    std::fs::remove_file(game.addons.join("pak12_dir.vpk")).unwrap();
    // An older mod whose hero is known, but the game's English text cannot be read.
    package(&game.addons.join("pak09_dir.vpk"), &[(ENGLISH, text("english", ["Old One", "S2", "S3"], GAME_OTHER, "x").as_bytes())]);
    let old = |source: &shared_package::AddonSource| (source.name == "pak09_dir.vpk").then(|| shared_package::OldMod { source: "Older".into(), recorded: 5, model: Some(SAMPLE.into()) });
    let english = hero_tags::folder(&game.archive).join("citadel_heroes_english.txt");
    let game_text = std::fs::read(&english).unwrap();
    std::fs::remove_file(&english).unwrap();
    unchanged(run(&values, &old, &hero_keys).unwrap_err().to_string());
    std::fs::write(&english, &game_text).unwrap();
    // The game's hero definitions cannot be read.
    unchanged(run(&values, &old, &|_| Err(hero_tags::KEYS_NO_DEFINITIONS)).unwrap_err().to_string());
    // Known for certain: the older mod's tag is read back and the package written again.
    let done = run(&values, &old, &hero_keys).unwrap();
    assert_eq!(english_of(&done.outcome), text("english", ["Old One", "S2", "S3"], GAME_OTHER, "Line"));
}

#[test]
fn a_changed_game_text_is_written_again_at_the_next_reconcile() {
    let game = game();
    let cancel = CancellationToken::new();
    package(&game.addons.join("pak10_dir.vpk"), &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
    let mut values = std::collections::BTreeMap::new();
    values.insert(identity_of_file(&game.addons, "pak10_dir.vpk"), entry("Mine", 1, vec![hero(SAMPLE, "Sample", vec![row(1, "Mine")])]));
    let run = || shared_package::reconcile(&game.addons, &game.archive, &game.work, &values, &no_old, &hero_keys, &cancel).unwrap();
    let first = run();
    let Outcome::Written(written) = &first.outcome else { unreachable!() };
    let english = hero_tags::folder(&game.archive).join("citadel_heroes_english.txt");
    std::fs::write(&english, text("english", GAME_SAMPLE, GAME_OTHER, "New line")).unwrap();
    assert!(shared_package::stale(&game.archive, &written.base));
    let second = run();
    assert_eq!(english_of(&second.outcome), text("english", ["Mine", "S2", "S3"], GAME_OTHER, "New line"));
}

#[test]
fn a_bundle_gives_one_values_entry_with_each_forms_rows() {
    let tags = |word: &str, rows: Vec<HeroTagRow>| hero_tags::TagsReceipt { rows, keys: keys(word).to_vec(), ..Default::default() };
    let (first, second, none) = (tags("Sample", vec![row(1, "A")]), tags("Other", vec![row(2, "B")]), tags("Other", vec![]));
    let values = shared_package::hero_values([(SAMPLE, &first), (OTHER, &none), (OTHER, &second)]);
    assert_eq!(values, [hero(SAMPLE, "Sample", vec![row(1, "A")]), hero(OTHER, "Other", vec![row(2, "B")])]);
}

#[test]
fn a_receipt_with_colours_gives_values_with_the_hero_classes_also_without_tag_words() {
    let paint = HeroColors { ability_icons: Some("#00ff00".into()), ..Default::default() };
    let only = hero_tags::TagsReceipt { colors: Some(paint.clone()), classes: vec!["hero_sample".into()], ..Default::default() };
    let both = hero_tags::TagsReceipt { rows: vec![row(1, "A")], keys: keys("Other").to_vec(), colors: Some(paint.clone()), classes: vec!["hero_other".into()], ..Default::default() };
    let no_class = hero_tags::TagsReceipt { colors: Some(paint.clone()), ..Default::default() };
    let values = shared_package::hero_values([(SAMPLE, &only), (OTHER, &both), (OTHER, &no_class)]);
    assert_eq!(values, [colored(SAMPLE, "hero_sample", paint.clone()), HeroValues { classes: vec!["hero_other".into()], colors: Some(paint), ..hero(OTHER, "Other", vec![row(1, "A")]) }]);
}

#[test]
fn a_look_at_the_folder_changes_nothing_and_names_the_leftovers() {
    let game = game();
    package(&game.addons.join("pak10_dir.vpk"), &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
    let private = game.addons.join(".dmb-check-0123456789abcdef0123456789abcdef--pak10_dir.vpk.tmp");
    std::fs::rename(game.addons.join("pak10_dir.vpk"), &private).unwrap();
    let looked = shared_package::look(&game.addons).unwrap();
    assert!(private.is_file(), "a look puts nothing back");
    assert_eq!(shared_package::leftovers(&looked.files), [private.file_name().unwrap().to_string_lossy()]);
    assert_eq!(looked.repairs, Default::default());
    shared_package::scan(&game.addons).unwrap();
    assert!(game.addons.join("pak10_dir.vpk").is_file() && !private.exists(), "a scan puts it back");
}

// ---- The hero colours: the game's two stylesheets in the same package ----

use deadlock_components::hero_styles::{self, ABILITIES_STYLE, TAGS_STYLE};
use deadlock_project::hero_colors::HeroColors;

const TAGS_TEXT: &str = "CitadelHeroTags .heroTag .tagBacker{background-color: black;}\n.hero_sample CitadelHeroTags .heroTag .tagBacker{background-color: sampleColor;box-shadow: 0px 0px 1px sampleColor;}\nCitadelHeroTags .heroTag Label{color: offWhite;}\n";
const ABILITIES_TEXT: &str = "CitadelHeroAbilities{opacity: 1;}\nCitadelHeroAbilities.hero_sample{wash-color: sampleColor;}\n";
/// A compiled stylesheet laid out as the game's: RED2, DATA (four bytes, `00 00`, the text), SrMa.
fn compiled(text: &str) -> Vec<u8> {
    let mut data = vec![7, 7, 7, 7, 0, 0];
    data.extend(text.as_bytes());
    let blocks: [(&str, Vec<u8>); 3] = [("RED2", b"input".to_vec()), ("DATA", data), ("SrMa", b"map".to_vec())];
    let mut out = vec![0u8; 16];
    out[4..6].copy_from_slice(&12u16.to_le_bytes());
    out[8..12].copy_from_slice(&8u32.to_le_bytes());
    out[12..16].copy_from_slice(&3u32.to_le_bytes());
    out.resize(16 + 36, 0);
    for (i, (name, bytes)) in blocks.iter().enumerate() {
        out.resize((out.len() + 15) & !15, 0);
        let (start, at) = (out.len(), 16 + 12 * i);
        out.extend(bytes);
        out[at..at + 4].copy_from_slice(name.as_bytes());
        out[at + 4..at + 8].copy_from_slice(&((start - at - 4) as u32).to_le_bytes());
        out[at + 8..at + 12].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
    }
    let size = out.len() as u32;
    out[..4].copy_from_slice(&size.to_le_bytes());
    out
}
/// The game's archive with the two stylesheets (the tags one with `tags_text`).
fn styled_archive(game: &Game, tags_text: &str) {
    archive_with(game, &[(TAGS_STYLE, &compiled(tags_text)), (ABILITIES_STYLE, &compiled(ABILITIES_TEXT))]);
}
/// The game's archive holding `entries` (the writer never names a package pak01: made under another name).
fn archive_with(game: &Game, entries: &[(&str, &[u8])]) {
    let made = game.archive.with_file_name("pak90_dir.vpk");
    package(&made, entries);
    std::fs::rename(&made, &game.archive).unwrap();
}
fn colors(background: Option<&str>, words: Option<&str>, icons: Option<&str>) -> HeroColors {
    HeroColors { tag_background: background.map(Into::into), tag_words: words.map(Into::into), ability_icons: icons.map(Into::into) }
}
/// A hero with colours only (its tag keys not known).
fn colored(model: &str, class: &str, c: HeroColors) -> HeroValues {
    HeroValues { model: model.into(), keys: Default::default(), rows: vec![], classes: vec![class.into()], colors: Some(c), name_area: None }
}
fn kept_file(addons: &Path, slot: u8) -> PathBuf {
    addons.join(shared_package::slot_name(slot))
}

#[test]
fn each_colour_is_merged_on_its_own_by_hero_class_and_the_last_recorded_wins() {
    let entries = [
        entry("later", 200, vec![colored(SAMPLE, "hero_sample", colors(None, Some("#333333"), None)), colored(OTHER, "hero_other", colors(None, None, Some("#444444")))]),
        entry("first", 100, vec![colored(SAMPLE, "hero_sample", colors(Some("#111111"), Some("#222222"), None))]),
        entry("middle", 150, vec![colored(OTHER, "hero_other", colors(None, None, Some("#555555")))]),
    ];
    let merged = merge_tags(&entries);
    assert!(merged.heroes.is_empty(), "no tag words: no hero text");
    assert_eq!(merged.colors, [("hero_other".to_owned(), colors(None, None, Some("#444444"))), ("hero_sample".to_owned(), colors(Some("#111111"), Some("#333333"), None))]);
    let winners: Vec<_> = merged.winners.iter().map(|w| (w.class.as_str(), w.color, w.text.as_str(), w.source.as_str())).collect();
    use shared_package::ColorValue::*;
    assert_eq!(winners, [
        ("hero_other", Some(AbilityIcons), "#444444", "later"),
        ("hero_sample", Some(TagBackground), "#111111", "first"),
        ("hero_sample", Some(TagWords), "#333333", "later"),
    ]);
    assert_eq!(merged.kinds(), [SharedKind::TagStyle, SharedKind::AbilityStyle]);
    // Tags and colours of one hero merge side by side; a model loading two classes colours both.
    let mut both = hero(SAMPLE, "Sample", vec![row(1, "Word")]);
    both.classes = vec!["hero_sample".into(), "hero_sample_twin".into()];
    both.colors = Some(colors(None, None, Some("#abcdef")));
    let merged = merge_tags(&[entry("one", 1, vec![both])]);
    assert_eq!(merged.heroes, [(keys("Sample"), vec![row(1, "Word")])]);
    assert_eq!(merged.colors.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>(), ["hero_sample", "hero_sample_twin"]);
    assert_eq!(merged.kinds(), [SharedKind::HeroText, SharedKind::AbilityStyle]);
}

#[test]
fn values_saved_before_the_colours_still_load() {
    let values: HeroValues = serde_json::from_str(r#"{"model":"m","keys":["a","b","c"],"rows":[{"slot":1,"text":"A"}]}"#).unwrap();
    assert_eq!((values.classes.len(), values.colors.clone()), (0, None));
    assert!(!serde_json::to_string(&values).unwrap().contains("colors"), "nothing new is written for tags only");
    let winner: shared_package::Winner = serde_json::from_str(r#"{"model":"m","slot":1,"text":"A","source":"s","recorded":1}"#).unwrap();
    assert_eq!((winner.color, winner.class.as_str()), (None, ""));
    let digest: shared_package::BaseDigest = serde_json::from_str(r#"{"name":"citadel_heroes_english.txt","size":1,"modified":2,"sha256":"x"}"#).unwrap();
    assert_eq!(digest.crc32, None);
}

#[test]
fn a_mod_with_colours_and_no_tag_words_keeps_the_package_with_the_restyled_files() {
    let game = game();
    styled_archive(&game, TAGS_TEXT);
    let cancel = CancellationToken::new();
    let values = [("hero_sample".to_owned(), colors(Some("#00ff00"), Some("#ff00ff"), Some("#0000ff")))];
    let Outcome::Written(written) = shared_package::write(&game.addons, 2, &game.archive, &[], &values, &game.work, &cancel).unwrap() else { panic!("written") };
    assert_eq!(paths(&written.path), [ABILITIES_STYLE, TAGS_STYLE, MARKER], "no hero text without tag words");
    assert!(is_own(paths(&written.path).iter().map(String::as_str)), "the app's own: marker and shared files only");
    let game_tags = read(&game.archive, TAGS_STYLE);
    let tags = read(&written.path, TAGS_STYLE);
    assert_eq!(tags, hero_styles::restyle_tags(&game_tags, &values, shared_package::TAG_PATTERN).unwrap());
    let text = hero_styles::style_text(&tags).unwrap();
    assert!(text.contains(".hero_sample CitadelHeroTags .heroTag .tagBacker{background-color: #00ff00;box-shadow: 0px 0px 1px #00ff00;}"), "{text}");
    assert!(text.contains("CitadelHeroTags .heroTag Label{color: offWhite;}.hero_sample CitadelHeroTags .heroTag Label{color: #ff00ff;}"), "{text}");
    assert!(hero_styles::style_text(&read(&written.path, ABILITIES_STYLE)).unwrap().contains("CitadelHeroAbilities.hero_sample{wash-color: #0000ff;}"));
    // The base: the two stylesheets by the archive's size and CRC, no hero text read.
    assert_eq!(written.base.iter().map(|b| (b.name.as_str(), b.crc32.is_some())).collect::<Vec<_>>(), [(TAGS_STYLE, true), (ABILITIES_STYLE, true)]);
    assert!(!shared_package::stale(&game.archive, &written.base));
    // The check after reading: a stylesheet whose entry changed in the meantime is refused, with its help.
    assert!(shared_package::styles_unmoved(&game.archive, &written.base).is_ok());
    let base = written.base.clone();
    styled_archive(&game, &TAGS_TEXT.replace("black", "gray"));
    let moved = shared_package::styles_unmoved(&game.archive, &base).unwrap_err().to_string();
    assert!(moved.contains(shared_package::STYLES_MOVED), "{moved}");
    styled_archive(&game, TAGS_TEXT);
    // Only the icon colour: only the ability stylesheet is carried.
    let icons = [("hero_sample".to_owned(), colors(None, None, Some("#0000ff")))];
    let Outcome::Written(written) = shared_package::write(&game.addons, 2, &game.archive, &[], &icons, &game.work, &cancel).unwrap() else { panic!("written") };
    assert_eq!(paths(&written.path), [ABILITIES_STYLE, MARKER]);
    assert_eq!(written.base.len(), 1);
    // A game update that changes the stylesheet makes the package stale.
    let base = written.base.clone();
    styled_archive(&game, TAGS_TEXT);
    assert!(!shared_package::stale(&game.archive, &base), "the same bytes again");
    archive_with(&game, &[(TAGS_STYLE, &compiled(TAGS_TEXT)), (ABILITIES_STYLE, &compiled("CitadelHeroAbilities{opacity: 0.5;}\n"))]);
    assert!(shared_package::stale(&game.archive, &base));
    // No colour left: the package goes.
    let gone = shared_package::write(&game.addons, 2, &game.archive, &[], &[("hero_sample".to_owned(), HeroColors::default())], &game.work, &cancel).unwrap();
    assert!(matches!(gone, Outcome::Deleted { ref removed, .. } if removed.len() == 1), "{gone:?}");
}

#[test]
fn a_package_of_tag_words_only_never_reads_the_games_stylesheets() {
    let game = game();
    // A stylesheet of a form the app does not know in the archive.
    archive_with(&game, &[(TAGS_STYLE, b"not a compiled stylesheet"), (ABILITIES_STYLE, b"nor this")]);
    let cancel = CancellationToken::new();
    let Outcome::Written(written) = shared_package::write(&game.addons, 2, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap() else { panic!("written") };
    assert!(written.base.iter().all(|b| b.crc32.is_none()));
    assert!(!paths(&written.path).iter().any(|p| p.starts_with("panorama/")));
    assert!(!shared_package::stale(&game.archive, &written.base), "a tags-only package does not go stale by the stylesheets");
    // With colours the same archive is refused plainly.
    let refused = shared_package::write(&game.addons, 2, &game.archive, &sample_values(), &[("hero_sample".to_owned(), colors(None, None, Some("#010101")))], &game.work, &cancel).unwrap_err().to_string();
    assert!(refused.contains(hero_styles::STYLE_FORM), "{refused}");
}

#[test]
fn a_reconcile_puts_two_mods_colours_in_one_package_and_drops_a_removed_mods_colours() {
    let game = game();
    styled_archive(&game, &format!("{TAGS_TEXT}.hero_other CitadelHeroTags .heroTag .tagBacker{{background-color: otherColor;}}\n"));
    let cancel = CancellationToken::new();
    package(&game.addons.join("pak10_dir.vpk"), &[("resource/deadlock_mod_builder/aaaa.txt", b"a")]);
    package(&game.addons.join("pak11_dir.vpk"), &[("resource/deadlock_mod_builder/bbbb.txt", b"b")]);
    let mut values = std::collections::BTreeMap::new();
    values.insert(identity_of_file(&game.addons, "pak10_dir.vpk"), entry("First", 1, vec![colored(SAMPLE, "hero_sample", colors(Some("#111111"), None, None))]));
    values.insert(identity_of_file(&game.addons, "pak11_dir.vpk"), entry("Second", 2, vec![colored(OTHER, "hero_other", colors(Some("#222222"), None, None))]));
    let run = || shared_package::reconcile(&game.addons, &game.archive, &game.work, &values, &no_old, &hero_keys, &cancel).unwrap();
    let done = run();
    let Outcome::Written(written) = &done.outcome else { panic!("{:?}", done.outcome) };
    let text = String::from_utf8(hero_styles::style_text(&read(&written.path, TAGS_STYLE)).unwrap().as_bytes().to_vec()).unwrap();
    assert!(text.contains("background-color: #111111;") && text.contains(".hero_other CitadelHeroTags .heroTag .tagBacker{background-color: #222222;}"), "{text}");
    assert_eq!(done.winners.len(), 2);
    let line = shared_package::summary(&done).unwrap();
    assert_eq!(line, "Hero tags: the app's shared package pak02_dir.vpk now holds the tag and icon colors of the installed mods.");
    // The second mod removed: its colour leaves, the first stays.
    std::fs::remove_file(game.addons.join("pak11_dir.vpk")).unwrap();
    let done = run();
    let Outcome::Written(written) = &done.outcome else { panic!("{:?}", done.outcome) };
    let text = hero_styles::style_text(&read(&written.path, TAGS_STYLE)).unwrap().to_owned();
    assert!(text.contains("background-color: #111111;") && text.contains("{background-color: otherColor;}"), "{text}");
    // Both gone: the package goes.
    std::fs::remove_file(game.addons.join("pak10_dir.vpk")).unwrap();
    let done = run();
    assert!(matches!(done.outcome, Outcome::Deleted { .. }));
    assert!(!kept_file(&game.addons, 2).exists());
    assert_eq!(shared_package::summary(&done).unwrap(), "Hero tags: no installed mod sets tag words or colors now, so the app's shared package was removed.");
}

#[test]
fn a_holder_counts_only_for_the_files_the_package_carries() {
    let game = game();
    styled_archive(&game, TAGS_TEXT);
    let cancel = CancellationToken::new();
    // Another maker's mod at 03 holding the tag stylesheet; 02 is taken.
    package(&game.addons.join("pak02_dir.vpk"), &[("readme.txt", b"x")]);
    package(&game.addons.join("pak03_dir.vpk"), &[(TAGS_STYLE, &compiled(TAGS_TEXT))]);
    let looked = shared_package::look(&game.addons).unwrap();
    assert_eq!(looked.files.iter().map(|f| f.holds.clone()).collect::<Vec<_>>(), [vec![], vec![SharedKind::TagStyle]]);
    // A package with tag colours cannot go below it: refused, naming the file and what it holds.
    let refused = choose_slot(&looked.files, &[SharedKind::TagStyle]).unwrap_err().to_string();
    assert!(refused.contains(NO_SLOT_BELOW) && refused.contains("pak03_dir.vpk") && refused.contains("style file for the hero tags"), "{refused}");
    let words = [("hero_sample".to_owned(), colors(None, Some("#123456"), None))];
    assert!(shared_package::write(&game.addons, 4, &game.archive, &[], &words, &game.work, &cancel).unwrap_err().to_string().contains("pak03_dir.vpk"));
    // Tag words only, or icon colours only: that file is no holder.
    assert_eq!(choose_slot(&looked.files, &[SharedKind::HeroText]).unwrap(), 4);
    assert_eq!(choose_slot(&looked.files, &[SharedKind::AbilityStyle]).unwrap(), 4);
    assert!(matches!(shared_package::write(&game.addons, 4, &game.archive, &sample_values(), &[], &game.work, &cancel).unwrap(), Outcome::Written(_)));
    // The other way round: a hero-text mod refuses tag words, not colours.
    std::fs::remove_file(game.addons.join("pak03_dir.vpk")).unwrap();
    std::fs::remove_file(kept_file(&game.addons, 4)).unwrap();
    package(&game.addons.join("pak03_dir.vpk"), &[(ENGLISH, b"text")]);
    let looked = shared_package::look(&game.addons).unwrap();
    assert!(choose_slot(&looked.files, &[SharedKind::HeroText]).unwrap_err().to_string().contains("hero text"));
    assert_eq!(choose_slot(&looked.files, &[SharedKind::TagStyle, SharedKind::AbilityStyle]).unwrap(), 4);
    assert!(matches!(shared_package::write(&game.addons, 4, &game.archive, &[], &words, &game.work, &cancel).unwrap(), Outcome::Written(_)));
}
#[test]
fn an_earlier_mod_in_front_and_a_name_area_from_another_mod() {
    use deadlock_project::name_area::NameArea;
    let area = NameArea { height: Some(300), width: Some(600), bottom: None, left: None };
    let older = entry("Older mod", 3, vec![hero(SAMPLE, "Sample", vec![row(1, "Old")])]);
    let mut newer = hero(OTHER, "Other", vec![]);
    newer.classes = vec!["hero_other".into()];
    newer.name_area = Some(area.clone());
    let merged = merge_tags(&[older.clone(), entry("Newer mod", 7, vec![newer])]);
    assert_eq!(merged.areas, [("hero_other".to_owned(), area)]);
    assert_eq!(merged.kinds(), [SharedKind::HeroText, SharedKind::NameStyle, SharedKind::RosterStyle]);
    // The earlier mod's own hero text shows its words, but not another mod's name area.
    assert!(!shared_package::all_from(&merged, "Older mod", 3));
    assert!(shared_package::all_from(&merge_tags(&[older]), "Older mod", 3));
    // The earlier mod in front carries the hero text only: in front for the words, not for the name area.
    let planned = shared_package::Planned { entries: vec![], read_back: vec![], holders: vec![], older: vec![("pak03_dir.vpk".into(), "Older mod".into(), 3)] };
    let files = [file("pak02_dir.vpk", false), file("pak03_dir.vpk", true)];
    assert_eq!(shared_package::older_in_front(&files, &merged.kinds(), &planned).map(|o| o.0.as_str()), Some("pak03_dir.vpk"));
    assert_eq!(shared_package::older_in_front(&files, &[SharedKind::NameStyle, SharedKind::RosterStyle], &planned), None);
    // Another add-on with the name stylesheets at a lower number is in front of a package that carries an area.
    let styles = AddonFile { name: "pak05_dir.vpk".into(), holds: vec![SharedKind::NameStyle, SharedKind::RosterStyle], unreadable: false };
    let error = choose_slot(&[file("pak02_dir.vpk", false), file("pak03_dir.vpk", false), file("pak04_dir.vpk", false), styles.clone()], &merged.kinds()).unwrap_err().to_string();
    assert!(error.contains(NO_SLOT_BELOW) && error.contains("pak05_dir.vpk") && error.contains("name area"), "{error}");
    // A package without an area does not mind it.
    assert_eq!(choose(&[file("pak02_dir.vpk", false), styles]).unwrap(), 3);
}
