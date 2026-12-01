//! The hero's tags on the select screen: the keys from the hero definitions,
//! every language of a heroes text folder written whole with only the tag
//! values changed, and the checks, on small made-up files in the game's format.
use deadlock_components::hero_tags::{self, KEYS_DIFFERENT, KEYS_DISABLED, KEYS_NOT_LOADED, KEYS_NOT_THREE};
use deadlock_project::hero_tags::HeroTagRow;
use deadlock_resource::{Kind, Value};
use std::path::Path;

const MODEL: &str = "models/heroes_wip/sample/sample.vmdl";
fn keys() -> [String; 3] {
    ["Citadel_Sample_HeroTag_1".into(), "Citadel_Sample_HeroTag_2".into(), "Citadel_Sample_HeroTag_3".into()]
}
fn row(slot: u8, text: &str) -> HeroTagRow {
    HeroTagRow { slot, enabled: true, text: text.into() }
}
fn string(text: &str) -> Value {
    Value::new(Kind::String(text.into()))
}
fn hero(model: &str, tags: &[&str], disabled: bool) -> Value {
    Value::new(Kind::Object(vec![
        ("m_strModelName".into(), string(model)),
        ("m_bDisabled".into(), Value::new(Kind::Bool(disabled))),
        ("m_vecHeroTags".into(), Value::new(Kind::Array(tags.iter().map(|t| string(t)).collect()))),
    ]))
}
fn definitions(rows: Vec<(&str, Value)>) -> Value {
    Value::new(Kind::Object(rows.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()))
}
const TAGS: [&str; 3] = ["#Citadel_Sample_HeroTag_1", "#Citadel_Sample_HeroTag_2", "#Citadel_Sample_HeroTag_3"];

#[test]
fn the_keys_come_from_the_enabled_definitions_that_load_the_hero() {
    // The key's hero word is the game's own, not the definition key or the hero's name.
    let doc = definitions(vec![
        ("hero_sample", hero(MODEL, &TAGS, false)),
        ("hero_sample_old", hero(MODEL, &["#Citadel_Other_HeroTag_1", "#Citadel_Other_HeroTag_2", "#Citadel_Other_HeroTag_3"], true)),
        ("hero_two", hero("models/heroes_wip/two/two.vmdl", &TAGS[..2], false)),
        ("hero_off", hero("models/heroes_wip/off/off.vmdl", &TAGS, true)),
        ("hero_a", hero("models/heroes_wip/both/both.vmdl", &TAGS, false)),
        ("hero_b", hero("models/heroes_wip/both/both.vmdl", &["#X_1", "#X_2", "#X_3"], false)),
        ("hero_odd", hero("models/heroes_wip/odd/odd.vmdl", &["#Bad Key", "#B", "#C"], false)),
        ("hero_twice", hero("models/heroes_wip/twice/twice.vmdl", &["#A_1", "#a_1", "#A_3"], false)),
    ]);
    assert_eq!(hero_tags::tag_keys(&doc, "models/heroes_wip/twice/twice.vmdl"), Err(KEYS_NOT_THREE), "three different keys");
    assert_eq!(hero_tags::tag_keys(&doc, &format!("{MODEL}_c")), Ok(keys()), "the disabled definition is not asked");
    assert_eq!(hero_tags::tag_keys(&doc, "models/heroes_wip/two/two.vmdl"), Err(KEYS_NOT_THREE));
    assert_eq!(hero_tags::tag_keys(&doc, "models/heroes_wip/off/off.vmdl"), Err(KEYS_DISABLED));
    assert_eq!(hero_tags::tag_keys(&doc, "models/heroes_wip/both/both.vmdl"), Err(KEYS_DIFFERENT));
    assert_eq!(hero_tags::tag_keys(&doc, "models/heroes_wip/odd/odd.vmdl"), Err(KEYS_NOT_THREE));
    assert_eq!(hero_tags::tag_keys(&doc, "models/heroes_wip/none/none.vmdl"), Err(KEYS_NOT_LOADED));
    // A definition without the field has no tags.
    let bare = definitions(vec![("hero_sample", Value::new(Kind::Object(vec![("m_strModelName".into(), string(MODEL))])))]);
    assert_eq!(hero_tags::tag_keys(&bare, MODEL), Err(KEYS_NOT_THREE));
}

/// A made-up heroes text file: byte-order mark, CRLF, tabs, comments, the
/// hero's three tags among other texts, markup and an escape elsewhere.
fn text(language: &str, tags: [&str; 3], with_third: bool) -> String {
    let mut lines = vec![
        "\u{feff}\"lang\"".to_owned(),
        "{".into(),
        format!("\t\"Language\"\t\t\"{language}\""),
        "\t\"Tokens\"".into(),
        "\t{".into(),
        "\t\t// Sample".into(),
        "\t\t\"citadel_ability_sample_desc\"\t\"Deals <span class=\\\"highlight\\\">{s:Damage}</span> damage\"".into(),
        format!("\t\t\"Citadel_Sample_HeroTag_1\" \"{}\"", tags[0]),
        format!("\t\t\"Citadel_Sample_HeroTag_2\"\t\t\t\t\"{}\"", tags[1]),
    ];
    if with_third {
        lines.push(format!("\t\t\"Citadel_Sample_HeroTag_3\" \t\t\"{}\"", tags[2]));
    }
    lines.extend(["\t\t\"Citadel_Other_HeroTag_1\" \"Other\"".into(), "\t\t// \"Citadel_Sample_HeroTag_1\" \"Commented\"".into(), "\t}".into(), "}".into(), String::new()]);
    lines.join("\r\n")
}
fn folder(archive: &Path) -> std::path::PathBuf {
    let folder = hero_tags::folder(archive);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("citadel_heroes_english.txt"), text("english", ["Sniper", "Soaring", "One Shot Kill"], true)).unwrap();
    std::fs::write(folder.join("citadel_heroes_german.txt"), text("german", ["Scharf", "Fliegend", "Ein Schuss"], false)).unwrap();
    std::fs::write(folder.join("citadel_heroes_danish.txt"), "\u{feff}\"lang\"\r\n{\r\n\t\"Tokens\"\r\n\t{\r\n\t}\r\n}\r\n").unwrap();
    std::fs::write(folder.join("citadel_heroes_dutch.txt"), "\u{feff}\"lang\"\r\n{\r\n\t\"Tokens\"\r\n\t{\r\n\t\t\"Citadel_Other_HeroTag_1\" \"Ander\"\r\n\t}\r\n}\r\n").unwrap();
    std::fs::write(folder.join("notes.txt"), "not a language file").unwrap();
    folder
}

#[test]
fn every_language_with_the_tags_is_written_whole_with_only_the_values_changed() {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("pak01_dir.vpk");
    let folder = folder(&archive);
    let rows = [row(1, "Renamed A"), row(3, "Renamed C")];
    let rendered = hero_tags::render(&folder, &keys(), &rows).unwrap();
    let english = String::from_utf8(rendered.outputs["resource/localization/citadel_heroes/citadel_heroes_english.txt"].clone()).unwrap();
    assert_eq!(english, text("english", ["Renamed A", "Soaring", "Renamed C"], true), "the game's file, byte for byte, but the two values");
    let german = String::from_utf8(rendered.outputs["resource/localization/citadel_heroes/citadel_heroes_german.txt"].clone()).unwrap();
    assert_eq!(german, text("german", ["Renamed A", "Fliegend", ""], false), "a key the language lacks is not added");
    assert_eq!(rendered.outputs.len(), 2, "stubs and a language without the hero's tags are left to the game");
    let receipt = &rendered.receipt;
    assert_eq!(receipt.keys, keys().to_vec());
    assert_eq!(receipt.files.iter().map(|f| (f.language.as_str(), f.changed)).collect::<Vec<_>>(), [("english", 2), ("german", 1)]);
    assert_eq!(receipt.files[1].missing, ["Citadel_Sample_HeroTag_3"]);
    assert_eq!(receipt.skipped.len(), 1, "{:?}", receipt.skipped);
    assert!(receipt.skipped[0].file.contains("dutch"));
    let notes = receipt.notes();
    assert!(notes.iter().any(|n| n.contains("german") && n.contains("Citadel_Sample_HeroTag_3")), "{notes:?}");
    // A key the English text lacks: nothing is written, the reason is named.
    std::fs::write(folder.join("citadel_heroes_english.txt"), text("english", ["Sniper", "Soaring", ""], false)).unwrap();
    let missing = hero_tags::render(&folder, &keys(), &[row(3, "Renamed C")]).unwrap();
    assert!(missing.outputs.is_empty());
    assert!(missing.receipt.unknown.as_deref().is_some_and(|u| u.contains(hero_tags::TAG_MISSING) && u.contains("Citadel_Sample_HeroTag_3")));
    // No folder, or no English file with tokens.
    assert!(hero_tags::render(&temp.path().join("nowhere"), &keys(), &rows).unwrap_err().to_string().contains(hero_tags::TEXT_MISSING));
    std::fs::write(folder.join("citadel_heroes_english.txt"), "\u{feff}\"lang\"\r\n{\r\n}\r\n").unwrap();
    assert!(hero_tags::render(&folder, &keys(), &rows).unwrap_err().to_string().contains(hero_tags::TEXT_MISSING));
}

#[test]
fn heroes_text_paths_are_only_the_language_files_of_the_folder() {
    assert!(hero_tags::is_text_file("resource/localization/citadel_heroes/citadel_heroes_english.txt"));
    assert!(hero_tags::is_text_file("Resource/Localization/Citadel_Heroes/Citadel_Heroes_Schinese.txt"));
    for path in [
        "resource/localization/citadel_heroes/notes.txt",
        "resource/localization/citadel_heroes/sub/citadel_heroes_english.txt",
        "resource/localization/citadel_gc_mod_names/citadel_gc_mod_names_english.txt",
        "resource/localization/citadel_heroes_english.txt",
    ] {
        assert!(!hero_tags::is_text_file(path), "{path}");
    }
}

/// The real game's heroes text: every language file carried exactly, the
/// tags of every hero found in the English file. DMB_PAK.
#[test]
#[ignore = "needs the game (DMB_PAK)"]
fn every_game_heroes_text_file_is_carried_exactly() {
    let pak = std::env::var("DMB_PAK").expect("Set DMB_PAK to the game's pak01_dir.vpk");
    let archive = deadlock_vpk::Vpk::open(&pak).unwrap();
    let folder = hero_tags::folder(&archive.path);
    let files = hero_tags::language_files(&folder).unwrap();
    let mut full = 0;
    for (name, _) in &files {
        let raw = std::fs::read(folder.join(name)).unwrap();
        let file = deadlock_components::item_names::NamesFile::read(&raw).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(file.write(&Default::default()).as_bytes(), raw.as_slice(), "{name}");
        full += usize::from(file.has_tokens());
    }
    let roster = deadlock_components::heroes::roster().unwrap();
    let mut settable = 0;
    for hero in &roster {
        let game = hero_tags::game_tags(&archive, &hero.path);
        if game.settable {
            settable += 1;
            assert_eq!(game.tags.len(), 3, "{}", hero.name);
        }
        println!("{}: {:?} {:?}", hero.name, game.tags, game.reason);
    }
    println!("{} files, {full} with tokens; {settable} of {} roster heroes have tags", files.len(), roster.len());
}
