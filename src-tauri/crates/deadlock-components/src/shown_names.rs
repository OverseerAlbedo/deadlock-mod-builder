//! Hero, item and ability names and hero tags in an interface language, as the game itself writes
//! them. Display only: every identity (roster hero names, item tokens, saved
//! rows) stays English, and nothing here is part of a build, a receipt or a
//! catalog.
//!
//! The game keeps its names as loose text files beside its archive, one per
//! language (the game's own word: `english`, `schinese`, …):
//! `resource/localization/citadel_gc_hero_names/citadel_gc_hero_names_<language>.txt`
//! and `resource/localization/citadel_gc_mod_names/citadel_gc_mod_names_<language>.txt`.
//! Both are read with `item_names::pairs` (tokens block only, the first of a
//! repeated key wins, escapes resolved).
//!
//! * Heroes: a hero's name token is `<hero definition key>:n`. A roster hero is
//!   joined to its definition key through the game's hero definitions (the
//!   definitions that load the roster model, `heroes::GameModels::target`).
//!   Several keys for one model are narrowed to the one whose English text is
//!   the roster name, or accepted when they all give the same text. Without
//!   definitions (or when they name no key), a hero name token whose English
//!   text is exactly the roster name, and the only one with that text, is used.
//! * Items: an item's name token (`item_names::is_item_token`), keyed casefolded
//!   as `item_names::game_names` keys it.
//! * An entry is left out when its text in the language is empty, a `#`
//!   placeholder, or equal to its English text, or when the English file lacks
//!   the token.
//! * Search words: the game's own search token beside each name token
//!   (`<definition key>_search:n` for a joined hero, `<item token>_search` for
//!   an item), keyed as the names are, with the language file's text as it is
//!   (pinyin and nicknames included). Kept also when equal to English; left out
//!   when absent, empty or a `#` placeholder. Matched by the searches only,
//!   never shown, saved or sent.
//! * Ability names and hero tags: the game's hero text,
//!   `resource/localization/citadel_heroes/citadel_heroes_<language>.txt`
//!   (the file the hero tags are written into). An ability's name token is its
//!   record name, so `abilities` is keyed by the casefolded record; only texts
//!   that read as a name are kept (`is_name_text`, in both files: no text codes,
//!   no sentence, at most `MAX_NAME_CHARS`). A hero tag's token is its text key
//!   (`Citadel_<hero>_HeroTag_<n>`), keyed casefolded in `hero_tags`, with the
//!   language's text exactly as the file writes it: the game spaces the
//!   characters of its Chinese tags apart, and the spaces are kept (the field
//!   shows the game's text as the game shows it). Both are left out as names are
//!   (empty, `#`, equal to English, absent in English).
//! * Nothing here fails: a missing folder, a stub or unreadable file, or an
//!   interface language without a game language gives empty maps.
use crate::heroes::{GameModels, GameTarget, Hero};
use crate::item_names::{self, MAX_FILE_BYTES};
use deadlock_core::text::casefold;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The hero names folder, under `resource/localization/` beside the archive.
pub const HERO_FOLDER: &str = "citadel_gc_hero_names";
/// A hero names file is `<HERO_PREFIX><language>.txt`.
pub const HERO_PREFIX: &str = "citadel_gc_hero_names_";
/// The game's word for English.
pub const ENGLISH: &str = item_names::ENGLISH;

/// Interface language id → the game's word for that language. One line per
/// language; later ones would be, for example, `("ru", "russian")`,
/// `("es", "latam")`, `("pt-BR", "brazilian")`, `("ja", "japanese")`.
pub const LANGUAGES: &[(&str, &str)] = &[("zh-CN", "schinese")];

/// The game's word for an interface language id (ASCII case ignored), `None`
/// for English, an empty id or an id without a game language.
pub fn game_language(id: &str) -> Option<&'static str> {
    LANGUAGES.iter().find(|(known, _)| known.eq_ignore_ascii_case(id.trim())).map(|(_, word)| *word)
}

/// The names shown for one interface language.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ShownNames {
    /// The interface language id the answer is for.
    pub language: String,
    /// Roster hero name (English, as the app shows it) → the game's name in the language.
    pub heroes: BTreeMap<String, String>,
    /// Casefolded item token → the game's item name in the language.
    pub items: BTreeMap<String, String>,
    /// Roster hero name (keyed as `heroes`) → the game's search words for it in
    /// the language (`<definition key>_search:n`), as the file has the text.
    pub hero_search: BTreeMap<String, String>,
    /// Casefolded item token (keyed as `items`) → the game's search words for it
    /// in the language (`<item token>_search`), as the file has the text.
    pub item_search: BTreeMap<String, String>,
    /// Casefolded ability record (the token of its name in the game's hero
    /// text) → the ability's name in the language. Also holds the few other
    /// records named in that file (a weapon, a summon); looked up by record only.
    pub abilities: BTreeMap<String, String>,
    /// Casefolded hero tag text key (`citadel_<hero>_herotag_<n>`) → the tag in
    /// the language, exactly as the game's file writes it (spacing kept).
    pub hero_tags: BTreeMap<String, String>,
    /// Roster heroes without a name in the language (sorted).
    pub missing: Vec<String>,
}

/// The longest text read as an ability's name (characters, in either file).
pub const MAX_NAME_CHARS: usize = 48;

fn localization(archive: &Path) -> PathBuf {
    archive.parent().unwrap_or(Path::new("")).join("resource").join("localization")
}
/// A hero names file beside an archive.
pub fn hero_file(archive: &Path, language: &str) -> PathBuf {
    localization(archive).join(HERO_FOLDER).join(format!("{HERO_PREFIX}{language}.txt"))
}
/// An item names file beside an archive.
pub fn item_file(archive: &Path, language: &str) -> PathBuf {
    item_names::folder(archive).join(format!("{}{language}.txt", item_names::PREFIX))
}
/// The game's hero text file (ability names, hero tags) beside an archive.
pub fn heroes_text_file(archive: &Path, language: &str) -> PathBuf {
    localization(archive).join(crate::hero_tags::FOLDER).join(format!("{}{language}.txt", crate::hero_tags::PREFIX))
}
/// The six files an answer for `language` reads (hero names, item names and
/// the hero text, each English then the language), for keeping an answer while
/// they are the same.
pub fn files(archive: &Path, language: &str) -> [PathBuf; 6] {
    [
        hero_file(archive, ENGLISH),
        hero_file(archive, language),
        item_file(archive, ENGLISH),
        item_file(archive, language),
        heroes_text_file(archive, ENGLISH),
        heroes_text_file(archive, language),
    ]
}
/// Whether a hero text token is a hero tag's text key.
fn is_hero_tag_token(key: &str) -> bool {
    key.contains("_herotag_")
}
/// Whether a text reads as a name: one line, no text codes (`{…}`, `<…>`,
/// `%`), not a sentence (no closing full stop; an exclamation mark is part of
/// some ability names), at most `MAX_NAME_CHARS`.
fn is_name_text(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && text.chars().count() <= MAX_NAME_CHARS
        && !text.chars().any(|c| matches!(c, '{' | '}' | '<' | '>' | '%') || c.is_control())
        && !text.ends_with(['.', '。'])
}

/// The tokens of a names file (casefolded key → text, escapes resolved);
/// empty when the file is missing, linked, too large or not UTF-8.
pub fn tokens(path: &Path) -> BTreeMap<String, String> {
    let readable = deadlock_vpk::check_unlinked_path(path, false).is_ok()
        && std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= MAX_FILE_BYTES);
    let Some(text) = readable.then(|| crate::unread::read(path).ok()).flatten().and_then(|raw| String::from_utf8(raw).ok()) else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for pair in item_names::pairs(&text).into_iter().filter(|p| p.in_tokens) {
        out.entry(casefold(&pair.key)).or_insert_with(|| item_names::unescape(&text[pair.value]));
    }
    out
}

/// A hero's name token (casefolded): `<definition key>:n`.
fn hero_token(key: &str) -> String {
    format!("{}:n", casefold(key))
}
/// Whether a casefolded token is a hero's name token (not its search or sort words).
fn is_hero_token(key: &str) -> bool {
    key.strip_suffix(":n").is_some_and(|stem| stem.starts_with("hero_") && !stem.ends_with("_search") && !stem.ends_with("_sort") && !stem.contains('/'))
}
/// The shown text of a token in the language, when it is a real name.
fn shown(english: &BTreeMap<String, String>, language: &BTreeMap<String, String>, key: &str) -> Option<String> {
    let english = english.get(key)?;
    let text = language.get(key)?;
    let trimmed = text.trim();
    (!trimmed.is_empty() && !trimmed.starts_with('#') && text != english).then(|| text.clone())
}
/// The search words a token (casefolded) holds in the language, as the file has
/// them; `None` when the file lacks the token or its text is empty or a `#`
/// placeholder. Unlike names, words equal to English are kept.
fn search_words(language: &BTreeMap<String, String>, key: &str) -> Option<String> {
    let text = language.get(key)?;
    let trimmed = text.trim();
    (!trimmed.is_empty() && !trimmed.starts_with('#')).then(|| text.clone())
}
/// A hero's search token for its name token: `hero_x:n` → `hero_x_search:n`.
fn hero_search_token(name_token: &str) -> String {
    format!("{}_search:n", name_token.strip_suffix(":n").unwrap_or(name_token))
}

/// The name token joined to a roster hero (see the module notes), or `None`.
pub fn hero_join(hero: &Hero, english: &BTreeMap<String, String>, definitions: Option<&GameModels>) -> Option<String> {
    if let Some(definitions) = definitions {
        let keys = match definitions.target(&hero.path).ok().flatten() {
            Some(GameTarget::Active { heroes } | GameTarget::PreRelease { heroes } | GameTarget::Disabled { heroes }) => heroes,
            _ => vec![],
        };
        let tokens: BTreeSet<String> = keys.iter().map(|k| hero_token(k)).filter(|t| english.contains_key(t)).collect();
        if tokens.len() == 1 {
            return tokens.into_iter().next();
        }
        let named: Vec<&String> = tokens.iter().filter(|t| english.get(*t).is_some_and(|text| *text == hero.name)).collect();
        if named.len() == 1 {
            return Some(named[0].clone());
        }
        if !tokens.is_empty() {
            // Several definitions with different English names: only when they
            // all read the same is the first one taken.
            let texts: BTreeSet<&String> = tokens.iter().filter_map(|t| english.get(t)).collect();
            return (texts.len() == 1).then(|| tokens.into_iter().next()).flatten();
        }
    }
    let same: Vec<&String> = english.iter().filter(|(key, text)| is_hero_token(key) && **text == hero.name).map(|(key, _)| key).collect();
    (same.len() == 1).then(|| same[0].clone())
}

/// The names of one interface language beside `archive`. `definitions` is asked
/// for the game's hero definitions only when the language's hero file has tokens.
pub fn read(archive: &Path, id: &str, roster: &[Hero], definitions: impl FnOnce() -> Option<GameModels>) -> ShownNames {
    let mut out = ShownNames { language: id.to_owned(), ..Default::default() };
    let Some(language) = game_language(id) else { return out };
    let [hero_english, hero_language, item_english, item_language, text_english, text_language] = files(archive, language);
    let language_heroes = tokens(&hero_language);
    if !language_heroes.is_empty() {
        let english = tokens(&hero_english);
        if !english.is_empty() {
            let definitions = definitions();
            for hero in roster {
                let Some(token) = hero_join(hero, &english, definitions.as_ref()) else { continue };
                if let Some(text) = shown(&english, &language_heroes, &token) {
                    out.heroes.insert(hero.name.clone(), text);
                }
                if let Some(words) = search_words(&language_heroes, &hero_search_token(&token)) {
                    out.hero_search.insert(hero.name.clone(), words);
                }
            }
        }
    }
    let language_items = tokens(&item_language);
    if !language_items.is_empty() {
        let english = tokens(&item_english);
        for key in english.keys().filter(|k| item_names::is_item_token(k)) {
            if let Some(text) = shown(&english, &language_items, key) {
                out.items.insert(key.clone(), text);
            }
            if let Some(words) = search_words(&language_items, &format!("{key}_search")) {
                out.item_search.insert(key.clone(), words);
            }
        }
    }
    let language_text = tokens(&text_language);
    if !language_text.is_empty() {
        let english = tokens(&text_english);
        for key in english.keys() {
            let Some(text) = shown(&english, &language_text, key) else { continue };
            if is_hero_tag_token(key) {
                out.hero_tags.insert(key.clone(), text);
            } else if is_name_text(&english[key]) && is_name_text(&text) {
                out.abilities.insert(key.clone(), text);
            }
        }
    }
    let mut missing: Vec<String> = roster.iter().filter(|h| !out.heroes.contains_key(&h.name)).map(|h| h.name.clone()).collect();
    missing.sort();
    missing.dedup();
    out.missing = missing;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadlock_resource::{Kind, Value};

    fn hero(name: &str, path: &str) -> Hero {
        serde_json::from_value(serde_json::json!({"name": name, "path": path})).unwrap()
    }
    fn definitions(rows: &[(&str, &str)]) -> GameModels {
        let doc = Value::new(Kind::Object(
            rows.iter().map(|(k, m)| (k.to_string(), Value::new(Kind::Object(vec![("m_strModelName".into(), Value::new(Kind::String(m.to_string())))])))).collect(),
        ));
        GameModels::from_definition(&doc).unwrap()
    }
    /// A names file in the game's layout: byte-order mark, CRLF, a header key,
    /// a comment and a tokens block.
    fn names(language: &str, rows: &[(&str, &str)]) -> String {
        let mut text = format!("\u{feff}\"lang\"\r\n{{\r\n\t\"Language\"\t\t\"{language}\"\r\n\t\"Tokens\"\r\n\t{{\r\n\t\t// Names\r\n");
        for (key, value) in rows {
            text.push_str(&format!("\t\t\"{key}\" \"{value}\"\r\n"));
        }
        text.push_str("\t}\r\n}\r\n");
        text
    }
    fn write(archive: &Path, folder: &str, prefix: &str, language: &str, text: &str) {
        let dir = localization(archive).join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{prefix}{language}.txt")), text).unwrap();
    }
    fn heroes_file(archive: &Path, language: &str, rows: &[(&str, &str)]) {
        write(archive, HERO_FOLDER, HERO_PREFIX, language, &names(language, rows));
    }
    fn items_file(archive: &Path, language: &str, rows: &[(&str, &str)]) {
        write(archive, item_names::FOLDER, item_names::PREFIX, language, &names(language, rows));
    }
    fn roster() -> Vec<Hero> {
        vec![
            hero("Sample One", "models/heroes_wip/sample_one/sample_one.vmdl"),
            hero("Sample Two", "models/heroes_wip/sample_two/sample_two.vmdl"),
            hero("Sample Three", "models/heroes_wip/sample_three/sample_three.vmdl"),
            hero("Sample Four", "models/heroes_wip/sample_four/sample_four.vmdl"),
        ]
    }
    fn sample_game(archive: &Path) {
        heroes_file(
            archive,
            "english",
            &[
                ("hero_alpha:n", "Sample One"),
                ("hero_alpha_search:n", "Sample One"),
                ("hero_beta:n", "Old Name"),
                ("hero_gamma:n", "Sample Three"),
                ("hero_delta:n", "Sample Four"),
                ("Steam_RP_hero_alpha", "Sample One"),
            ],
        );
        heroes_file(
            archive,
            "schinese",
            &[
                ("hero_alpha:n", "样本一"),
                ("hero_alpha_search:n", "样本一 yangben"),
                ("hero_beta:n", "样本二"),
                ("hero_gamma:n", "Sample Three"),
                ("hero_delta:n", ""),
                ("hero_only_here:n", "只在这里"),
            ],
        );
        items_file(
            archive,
            "english",
            &[
                ("upgrade_sample_clip", "Sample Clip"),
                ("upgrade_sample_clip_search", "Sample Clip SC"),
                ("upgrade_english_only", "English Only"),
                ("upgrade_same", "Same Name"),
                ("upgrade_quoted", "The \\\"Quoted\\\" One"),
                ("upgrade_sample_clip/modifier_sample", "Sample Clip"),
            ],
        );
        items_file(
            archive,
            "schinese",
            &[
                ("Upgrade_Sample_Clip", "样本弹匣"),
                ("upgrade_sample_clip_search", "样本弹匣 yangben"),
                ("upgrade_same", "Same Name"),
                ("upgrade_quoted", "带\\\"引号\\\"的"),
                ("upgrade_sample_clip/modifier_sample", "样本弹匣"),
                ("upgrade_language_only", "只有中文"),
            ],
        );
    }
    fn sample_definitions() -> GameModels {
        definitions(&[
            ("hero_alpha", "models/heroes_wip/sample_one/sample_one.vmdl"),
            ("hero_beta", "models/heroes_wip/sample_two/sample_two.vmdl"),
            ("hero_gamma", "models/heroes_wip/sample_three/sample_three.vmdl"),
            ("hero_delta", "models/heroes_wip/sample_four/sample_four.vmdl"),
        ])
    }

    #[test]
    fn interface_languages_map_to_the_game_s_words() {
        assert_eq!(game_language("zh-CN"), Some("schinese"));
        assert_eq!(game_language("zh-cn"), Some("schinese"));
        for id in ["en", "", "xx", "english", "schinese"] {
            assert_eq!(game_language(id), None, "{id}");
        }
    }

    #[test]
    fn heroes_and_items_get_the_language_s_names() {
        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("pak01_dir.vpk");
        sample_game(&archive);
        let answer = read(&archive, "zh-CN", &roster(), || Some(sample_definitions()));
        assert_eq!(answer.language, "zh-CN");
        // Joined through the definitions, also where the English texts differ.
        assert_eq!(answer.heroes.get("Sample One").map(String::as_str), Some("样本一"));
        assert_eq!(answer.heroes.get("Sample Two").map(String::as_str), Some("样本二"));
        // Equal to English, or empty: left out.
        assert!(!answer.heroes.contains_key("Sample Three"));
        assert!(!answer.heroes.contains_key("Sample Four"));
        assert_eq!(answer.heroes.len(), 2);
        assert_eq!(answer.missing, ["Sample Four", "Sample Three"]);
        // Items: the name token only, keyed casefolded; the escaped quote resolved.
        assert_eq!(answer.items.get("upgrade_sample_clip").map(String::as_str), Some("样本弹匣"));
        assert_eq!(answer.items.get("upgrade_quoted").map(String::as_str), Some("带\"引号\"的"));
        assert_eq!(answer.items.len(), 2, "{:?}", answer.items);
    }

    #[test]
    fn search_words_are_keyed_as_the_names_with_the_file_s_text() {
        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("pak01_dir.vpk");
        sample_game(&archive);
        let english = [
            ("hero_alpha:n", "Sample One"),
            ("hero_alpha_search:n", "Sample One"),
            ("hero_beta:n", "Old Name"),
            ("hero_gamma:n", "Sample Three"),
            ("hero_delta:n", "Sample Four"),
        ];
        heroes_file(&archive, "english", &english);
        heroes_file(
            &archive,
            "schinese",
            &[
                ("hero_alpha:n", "样本一"),
                ("HERO_ALPHA_SEARCH:n", "样本一 yangben \\\"yi\\\""),
                ("hero_beta:n", "样本二"),
                // Its name equals English (not in `heroes`), its search words are kept.
                ("hero_gamma:n", "Sample Three"),
                ("hero_gamma_search:n", "Sample Three sanhao"),
                // Empty search words: absent.
                ("hero_delta:n", "样本四"),
                ("hero_delta_search:n", "  "),
                ("hero_only_here_search:n", "只在这里"),
            ],
        );
        items_file(
            &archive,
            "schinese",
            &[
                ("upgrade_sample_clip", "样本弹匣"),
                ("Upgrade_Sample_Clip_Search", "样本弹匣 yangben YB"),
                ("upgrade_same", "Same Name"),
                ("upgrade_same_search", "Same Name tongming"),
                ("upgrade_english_only_search", ""),
                ("upgrade_language_only", "只有中文"),
                ("upgrade_language_only_search", "只有中文 zhiyou"),
            ],
        );
        let answer = read(&archive, "zh-CN", &roster(), || Some(sample_definitions()));
        let heroes: Vec<(&str, &str)> = answer.hero_search.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert_eq!(heroes, [("Sample One", "样本一 yangben \"yi\""), ("Sample Three", "Sample Three sanhao")]);
        let items: Vec<(&str, &str)> = answer.item_search.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        // Keyed by the item token, casefolded; an item the English file lacks is left out.
        assert_eq!(items, [("upgrade_same", "Same Name tongming"), ("upgrade_sample_clip", "样本弹匣 yangben YB")]);
        // The names themselves are as before.
        assert_eq!(answer.heroes.get("Sample One").map(String::as_str), Some("样本一"));
        assert!(!answer.heroes.contains_key("Sample Three"));
        // English and unknown languages: no search words either.
        assert!(read(&archive, "en", &roster(), || None).hero_search.is_empty());
        assert!(read(&archive, "en", &roster(), || None).item_search.is_empty());
    }

    #[test]
    fn without_definitions_only_an_exact_unique_english_name_joins() {
        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("pak01_dir.vpk");
        sample_game(&archive);
        let answer = read(&archive, "zh-CN", &roster(), || None);
        assert_eq!(answer.heroes.get("Sample One").map(String::as_str), Some("样本一"));
        assert!(!answer.heroes.contains_key("Sample Two"), "its English text differs from the roster name");
        // Two tokens with the roster name: no guess.
        heroes_file(&archive, "english", &[("hero_alpha:n", "Sample One"), ("hero_alpha2:n", "Sample One")]);
        heroes_file(&archive, "schinese", &[("hero_alpha:n", "样本一"), ("hero_alpha2:n", "样本一b")]);
        let answer = read(&archive, "zh-CN", &roster(), || None);
        assert!(answer.heroes.is_empty(), "{:?}", answer.heroes);
    }

    #[test]
    fn several_definitions_for_one_model_narrow_to_the_roster_name() {
        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("pak01_dir.vpk");
        heroes_file(&archive, "english", &[("hero_alpha:n", "Sample One"), ("hero_alpha_old:n", "Older One")]);
        heroes_file(&archive, "schinese", &[("hero_alpha:n", "样本一"), ("hero_alpha_old:n", "旧的")]);
        let both = definitions(&[("hero_alpha", "models/heroes_wip/sample_one/sample_one.vmdl"), ("hero_alpha_old", "models/heroes_wip/sample_one/sample_one.vmdl")]);
        let answer = read(&archive, "zh-CN", &roster()[..1], || Some(both));
        assert_eq!(answer.heroes.get("Sample One").map(String::as_str), Some("样本一"));
    }

    #[test]
    fn stubs_missing_folders_and_unknown_languages_give_empty_maps() {
        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("pak01_dir.vpk");
        let mut asked = false;
        // No folder at all.
        let answer = read(&archive, "zh-CN", &roster(), || {
            asked = true;
            None
        });
        assert!(answer.heroes.is_empty() && answer.items.is_empty());
        assert_eq!(answer.missing.len(), 4);
        assert!(!asked, "the definitions are not read without the language's names");
        // Stub language files (no tokens).
        sample_game(&archive);
        heroes_file(&archive, "schinese", &[]);
        items_file(&archive, "schinese", &[]);
        let answer = read(&archive, "zh-CN", &roster(), || panic!("not needed for a stub"));
        assert!(answer.heroes.is_empty() && answer.items.is_empty());
        // Not UTF-8: read as empty, never an error.
        std::fs::write(hero_file(&archive, "schinese"), [0xff, 0xfe, 0x00, 0x22]).unwrap();
        assert!(read(&archive, "zh-CN", &roster(), || None).heroes.is_empty());
        // English, an empty id and an unknown id: empty, nothing read.
        for id in ["en", "", "xx-YY"] {
            let answer = read(&archive, id, &roster(), || panic!("nothing to read"));
            assert_eq!(answer, ShownNames { language: id.into(), ..Default::default() });
        }
    }

    fn heroes_text(archive: &Path, language: &str, rows: &[(&str, &str)]) {
        write(archive, crate::hero_tags::FOLDER, crate::hero_tags::PREFIX, language, &names(language, rows));
    }
    fn sample_heroes_text(archive: &Path) {
        heroes_text(
            archive,
            "english",
            &[
                ("Citadel_Sample_HeroTag_1", "Sturdy"),
                ("Citadel_Sample_HeroTag_2", "Quick Hands"),
                ("Citadel_Sample_HeroTag_3", "Same Word"),
                ("citadel_ability_sample_dash", "Sample Dash"),
                ("citadel_ability_sample_dash_desc", "Dash forward and deal {s:damage} damage."),
                ("ability_sample_wall", "Sample Wall"),
                ("ability_sample_shout", "Stand Back!"),
                ("ability_sample_same", "Kept Name"),
                ("ability_sample_empty", "Empty One"),
                ("ability_sample_marked", "Marked One"),
                ("ability_sample_english_only", "English Only"),
                ("citadel_weapon_sample_set", "Sample Blaster"),
                ("sample_stat_label", "A rather long label that says a great deal more than a name"),
            ],
        );
        heroes_text(
            archive,
            "schinese",
            &[
                ("Citadel_Sample_HeroTag_1", "坚  固"),
                ("Citadel_Sample_HeroTag_2", "快 手 快 脚"),
                ("Citadel_Sample_HeroTag_3", "Same Word"),
                ("CITADEL_ABILITY_SAMPLE_DASH", "样本冲刺"),
                ("citadel_ability_sample_dash_desc", "向前冲刺，造成 {s:damage} 点伤害。"),
                ("ability_sample_wall", "样本\\\"墙\\\""),
                ("ability_sample_shout", "退后！"),
                ("ability_sample_same", "Kept Name"),
                ("ability_sample_empty", " "),
                ("ability_sample_marked", "#Citadel_Other"),
                ("ability_sample_language_only", "只有中文"),
                ("citadel_weapon_sample_set", "样本冲击枪"),
                ("sample_stat_label", "很长的标签"),
            ],
        );
    }

    #[test]
    fn ability_names_and_hero_tags_come_from_the_heroes_text() {
        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("pak01_dir.vpk");
        sample_heroes_text(&archive);
        let answer = read(&archive, "zh-CN", &roster(), || panic!("the heroes text needs no definitions"));
        let abilities: Vec<(&str, &str)> = answer.abilities.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        // Keyed by the record (the name's token, casefolded); escapes resolved. Left out: equal to
        // English, empty, a `#` reference, absent in English, descriptions (text with
        // codes or a sentence), long labels, and the hero tags (their own map).
        // A name may end in an exclamation mark.
        assert_eq!(abilities, [("ability_sample_shout", "退后！"), ("ability_sample_wall", "样本\"墙\""), ("citadel_ability_sample_dash", "样本冲刺"), ("citadel_weapon_sample_set", "样本冲击枪")]);
        let tags: Vec<(&str, &str)> = answer.hero_tags.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        // Keyed by the tag's text key, casefolded; the text exactly as the game writes it, its
        // spaces between the characters kept; a tag equal to English left out.
        assert_eq!(tags, [("citadel_sample_herotag_1", "坚  固"), ("citadel_sample_herotag_2", "快 手 快 脚")]);
        // The other maps are untouched by the heroes text.
        assert!(answer.heroes.is_empty() && answer.items.is_empty());
        // English, or the language file missing or a stub: empty maps, never an error.
        assert!(read(&archive, "en", &roster(), || None).abilities.is_empty());
        heroes_text(&archive, "schinese", &[]);
        let stub = read(&archive, "zh-CN", &roster(), || None);
        assert!(stub.abilities.is_empty() && stub.hero_tags.is_empty());
        std::fs::remove_file(heroes_text_file(&archive, "schinese")).unwrap();
        assert!(read(&archive, "zh-CN", &roster(), || None).hero_tags.is_empty());
        // Without the English file nothing is joined.
        sample_heroes_text(&archive);
        std::fs::remove_file(heroes_text_file(&archive, ENGLISH)).unwrap();
        let alone = read(&archive, "zh-CN", &roster(), || None);
        assert!(alone.abilities.is_empty() && alone.hero_tags.is_empty());
    }

    #[test]
    fn the_answer_s_files_include_the_heroes_text_pair() {
        let archive = Path::new("game").join("pak01_dir.vpk");
        let files = files(&archive, "schinese");
        assert_eq!(files.len(), 6);
        assert!(files.contains(&heroes_text_file(&archive, "english")));
        assert!(files.contains(&heroes_text_file(&archive, "schinese")));
        assert!(heroes_text_file(&archive, "schinese").ends_with(Path::new("resource/localization/citadel_heroes/citadel_heroes_schinese.txt")));
    }

    #[test]
    fn hero_name_tokens_leave_out_search_sort_and_presence_words() {
        assert!(is_hero_token("hero_alpha:n"));
        for key in ["hero_alpha_search:n", "hero_alpha_sort:n", "steam_rp_hero_alpha", "hero_alpha", "upgrade_alpha:n"] {
            assert!(!is_hero_token(key), "{key}");
        }
    }
}
