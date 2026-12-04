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
fn one_hero_render_keeps_its_receipt_and_bytes() {
    // Rows out of slot order and a language holding none of the keys: the
    // receipt keeps the rows as given, the files' order, counts and notes.
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("pak01_dir.vpk");
    let folder = folder(&archive);
    let rows = [row(3, "Third"), row(1, "First")];
    let rendered = hero_tags::render(&folder, &keys(), &rows).unwrap();
    let receipt = &rendered.receipt;
    assert_eq!(receipt.rows, rows.to_vec());
    assert_eq!(receipt.keys, keys().to_vec());
    let files: Vec<_> = receipt.files.iter().map(|f| (f.language.as_str(), f.path.as_str(), f.changed, f.missing.clone())).collect();
    assert_eq!(
        files,
        [
            ("english", "resource/localization/citadel_heroes/citadel_heroes_english.txt", 2, vec![]),
            ("german", "resource/localization/citadel_heroes/citadel_heroes_german.txt", 1, vec!["Citadel_Sample_HeroTag_3".to_owned()]),
        ]
    );
    let skipped: Vec<_> = receipt.skipped.iter().map(|s| (s.file.as_str(), s.reason.as_str())).collect();
    assert_eq!(skipped, [("citadel_heroes_dutch.txt", "it has none of the hero's tags, so the game keeps its own")]);
    assert!(receipt.unknown.is_none());
    let english = &rendered.outputs["resource/localization/citadel_heroes/citadel_heroes_english.txt"];
    assert_eq!(english.as_slice(), text("english", ["First", "Soaring", "Third"], true).as_bytes());
    let game = std::fs::read(folder.join("citadel_heroes_english.txt")).unwrap();
    assert_eq!(receipt.files[0].game_sha256, deadlock_components::resource_fingerprint(&game));
    assert_eq!(receipt.files[0].sha256, deadlock_components::resource_fingerprint(english));
}

/// A made-up heroes text file holding two heroes' tags (the other hero's
/// tags may be missing one by one), with the same byte-order mark and CRLF.
fn two_heroes_text(language: &str, sample: [&str; 3], other: [Option<&str>; 3]) -> String {
    let mut lines = vec!["\u{feff}\"lang\"".to_owned(), "{".into(), format!("\t\"Language\"\t\t\"{language}\""), "\t\"Tokens\"".into(), "\t{".into()];
    for (i, tag) in sample.iter().enumerate() {
        lines.push(format!("\t\t\"Citadel_Sample_HeroTag_{}\"\t\"{tag}\"", i + 1));
    }
    lines.push("\t\t\"citadel_ability_other_desc\"\t\"A <b>bold</b> line\"".into());
    for (i, tag) in other.iter().enumerate() {
        if let Some(tag) = tag {
            lines.push(format!("\t\t\"Citadel_Other_HeroTag_{}\"  \"{tag}\"", i + 1));
        }
    }
    lines.extend(["\t}".into(), "}".into(), String::new()]);
    lines.join("\r\n")
}
fn other_keys() -> [String; 3] {
    ["Citadel_Other_HeroTag_1".into(), "Citadel_Other_HeroTag_2".into(), "Citadel_Other_HeroTag_3".into()]
}

#[test]
fn several_heroes_render_into_the_same_files_with_only_their_values_changed() {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("pak01_dir.vpk");
    let folder = hero_tags::folder(&archive);
    std::fs::create_dir_all(&folder).unwrap();
    let english_game = two_heroes_text("english", ["S1", "S2", "S3"], [Some("O1"), Some("O2"), Some("O3")]);
    std::fs::write(folder.join("citadel_heroes_english.txt"), &english_game).unwrap();
    std::fs::write(folder.join("citadel_heroes_french.txt"), two_heroes_text("french", ["s1", "s2", "s3"], [Some("o1"), Some("o2"), None])).unwrap();
    std::fs::write(folder.join("citadel_heroes_danish.txt"), "\u{feff}\"lang\"\r\n{\r\n\t\"Tokens\"\r\n\t{\r\n\t}\r\n}\r\n").unwrap();
    let heroes = vec![(keys(), vec![row(1, "Sample One"), row(3, "Sample Three")]), (other_keys(), vec![row(2, "Other Two"), row(3, "Other Three")])];
    let rendered = hero_tags::render_many(&folder, &heroes).unwrap();
    assert_eq!(rendered.outputs.len(), 2, "the stub is left to the game");
    let english = &rendered.outputs["resource/localization/citadel_heroes/citadel_heroes_english.txt"];
    assert_eq!(
        english.as_slice(),
        two_heroes_text("english", ["Sample One", "S2", "Sample Three"], [Some("O1"), Some("Other Two"), Some("Other Three")]).as_bytes(),
        "both heroes' values, the rest of the game's bytes kept"
    );
    let french = &rendered.outputs["resource/localization/citadel_heroes/citadel_heroes_french.txt"];
    assert_eq!(french.as_slice(), two_heroes_text("french", ["Sample One", "s2", "Sample Three"], [Some("o1"), Some("Other Two"), None]).as_bytes());
    let receipt = &rendered.receipt;
    assert_eq!(receipt.keys, [keys().to_vec(), other_keys().to_vec()].concat());
    assert_eq!(receipt.rows.len(), 4);
    assert_eq!(receipt.files.iter().map(|f| (f.language.as_str(), f.changed)).collect::<Vec<_>>(), [("english", 4), ("french", 3)]);
    assert_eq!(receipt.files[1].missing, ["Citadel_Other_HeroTag_3"]);
    // One hero through `render_many` is `render`.
    let one = hero_tags::render_many(&folder, &heroes[..1]).unwrap();
    let alone = hero_tags::render(&folder, &heroes[0].0, &heroes[0].1).unwrap();
    assert_eq!((one.receipt, one.outputs), (alone.receipt, alone.outputs));
    // The English rule: a key of any hero missing there writes nothing.
    std::fs::write(folder.join("citadel_heroes_english.txt"), two_heroes_text("english", ["S1", "S2", "S3"], [Some("O1"), None, Some("O3")])).unwrap();
    let refused = hero_tags::render_many(&folder, &heroes).unwrap();
    assert!(refused.outputs.is_empty());
    assert!(refused.receipt.unknown.as_deref().is_some_and(|u| u.contains(hero_tags::TAG_MISSING) && u.contains("Citadel_Other_HeroTag_2")), "{:?}", refused.receipt.unknown);
}

#[test]
fn a_tag_given_twice_takes_the_later_text_and_a_missing_key_is_named_once() {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("pak01_dir.vpk");
    let folder = folder(&archive);
    let rows = [row(3, "Earlier"), row(3, "Later")];
    let rendered = hero_tags::render(&folder, &keys(), &rows).unwrap();
    let english = &rendered.outputs["resource/localization/citadel_heroes/citadel_heroes_english.txt"];
    assert_eq!(english.as_slice(), text("english", ["Sniper", "Soaring", "Later"], true).as_bytes());
    let german = rendered.receipt.files.iter().find(|f| f.language == "german");
    assert!(german.is_none(), "german holds none of the tags given");
    let both = hero_tags::render(&folder, &keys(), &[row(1, "One"), row(3, "Earlier"), row(3, "Later")]).unwrap();
    let german = both.receipt.files.iter().find(|f| f.language == "german").unwrap();
    assert_eq!(german.missing, ["Citadel_Sample_HeroTag_3"], "named once");
    assert_eq!(both.receipt.files[0].changed, 2);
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

#[test]
fn a_tags_only_project_is_named_by_a_small_marker_file() {
    let marker = hero_tags::project_marker("0123456789abcdef");
    assert_eq!(marker, "resource/deadlock_mod_builder/0123456789abcdef.txt");
    assert_eq!(hero_tags::project_marker("a/../b c"), "resource/deadlock_mod_builder/abc.txt", "only letters, digits, - and _");
    assert_eq!(hero_tags::project_marker(""), "resource/deadlock_mod_builder/project.txt");
    assert!(hero_tags::is_project_marker(&marker));
    assert!(hero_tags::is_packaged_file(&marker));
    assert!(hero_tags::is_packaged_file("resource/localization/citadel_heroes/citadel_heroes_english.txt"));
    for path in ["resource/deadlock_mod_builder/shared_package.json", "resource/deadlock_mod_builder/a/b.txt", "resource/other/x.txt"] {
        assert!(!hero_tags::is_project_marker(path), "{path}");
    }
    // A build writes only the marker: no hero text.
    let temp = tempfile::tempdir().unwrap();
    let mut receipt = hero_tags::TagsReceipt { rows: vec![row(1, "A")], keys: keys().to_vec(), ..Default::default() };
    hero_tags::mark(&mut receipt, "0123456789abcdef", temp.path()).unwrap();
    assert_eq!(receipt.packaged(), [marker.clone()]);
    assert!(temp.path().join(&marker).is_file());
}

#[test]
fn the_colours_go_to_every_enabled_hero_class_that_loads_the_model_and_the_receipt_keeps_them() {
    let doc = definitions(vec![
        ("hero_sample", hero(MODEL, &TAGS, false)),
        ("hero_sample_old", hero(MODEL, &TAGS, true)),
        ("hero_a", hero("models/heroes_wip/both/both.vmdl", &TAGS, false)),
        ("hero_b", hero("models/heroes_wip/both/both.vmdl", &["#X_1", "#X_2", "#X_3"], false)),
        ("hero_off", hero("models/heroes_wip/off/off.vmdl", &TAGS, true)),
        ("hero_bare", Value::new(Kind::Object(vec![("m_strModelName".into(), string("models/heroes_wip/bare/bare.vmdl"))]))),
    ]);
    assert_eq!(hero_tags::hero_classes(&doc, MODEL), Some(vec!["hero_sample".to_owned()]), "the disabled definition is left out");
    assert_eq!(hero_tags::hero_classes(&doc, "models/heroes_wip/both/both.vmdl"), Some(vec!["hero_a".to_owned(), "hero_b".to_owned()]), "tags that differ do not matter");
    assert_eq!(hero_tags::hero_classes(&doc, "models/heroes_wip/bare/bare.vmdl"), Some(vec!["hero_bare".to_owned()]), "no tags needed");
    assert_eq!(hero_tags::hero_classes(&doc, "models/heroes_wip/off/off.vmdl"), None);
    assert_eq!(hero_tags::hero_classes(&doc, "models/heroes_wip/none/none.vmdl"), None);
    // A receipt of colours only is not empty; an older receipt without colours reads as before.
    let paint = deadlock_project::hero_colors::HeroColors { tag_words: Some("#123456".into()), ..Default::default() };
    let receipt = hero_tags::TagsReceipt { colors: Some(paint.clone()), classes: vec!["hero_sample".into()], ..Default::default() };
    assert!(!receipt.is_empty() && receipt.same_colors(Some(&paint)) && !receipt.same_colors(None));
    let json = serde_json::to_string(&receipt).unwrap();
    assert_eq!(serde_json::from_str::<hero_tags::TagsReceipt>(&json).unwrap(), receipt);
    let older = serde_json::to_string(&hero_tags::TagsReceipt { rows: vec![row(1, "A")], keys: keys().to_vec(), ..Default::default() }).unwrap();
    assert!(!older.contains("colors") && !older.contains("classes"), "{older}");
}

#[test]
fn an_older_build_that_carries_the_hero_text_reads_but_does_not_install() {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("pak01_dir.vpk");
    let folder = folder(&archive);
    let old = hero_tags::render(&folder, &keys(), &[row(1, "Renamed A")]).unwrap().receipt;
    assert!(!old.files.is_empty());
    // An older manifest still reads, with its files.
    let json = serde_json::to_string(&old).unwrap();
    let read: hero_tags::TagsReceipt = serde_json::from_str(&json).unwrap();
    assert_eq!(read, old);
    let fixture = deadlock_vpk::Vpk::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/components_dir.vpk")).unwrap();
    let error = hero_tags::verify_entries(&fixture, MODEL, &old, temp.path()).unwrap_err().to_string();
    assert!(error.contains(hero_tags::OLD_BUILD), "{error}");
}
