//! Extras: the hero's tags on the select screen (the three short words under
//! the hero's name in the hero grid). They are values of the game's heroes
//! text, loose text files beside the game archive, one per language:
//! `resource/localization/citadel_heroes/citadel_heroes_<language>.txt`. A
//! mod's file of that name is read INSTEAD of the game's (as with the shop's
//! item names), so the build writes each language's WHOLE file: the game's own
//! bytes with only the quoted values of the hero's renamed tags replaced. The
//! reader and writer are `item_names::NamesFile` (each value's byte span kept,
//! so the byte-order mark, line ends, comments and spacing stay).
//!
//! * The keys come from the game's hero definitions (`scripts/heroes.vdata`,
//!   the `m_vecHeroTags` of the enabled definitions that load the project's
//!   hero model, `#` dropped), never from a name table or the hero's name: the
//!   key's hero word is the game's internal one (`Citadel_Vindicta_HeroTag_1`
//!   for the definition `hero_hornet`). A hero without exactly three keys, a
//!   hero no enabled definition loads, or definitions naming different keys:
//!   the tags cannot be set (`tag_keys` says why), and a build with tag rows
//!   is refused.
//! * Every language file with tokens that holds at least one renamed tag's key
//!   is written; a tag key a language lacks keeps nothing there (noted), a
//!   language with none of them is left to the game (noted), stubs without
//!   tokens are left alone. The English file must hold every renamed tag's key
//!   (else the build is refused, naming the key); a language file the reader
//!   cannot carry exactly is skipped with a note, except the English file,
//!   which refuses the build.
//! * The install check reads the game's files and definitions again: a file
//!   whose digest changed since the build, or other keys, refuse the install
//!   (`GAME_TEXT_CHANGED`).
use crate::item_names::{LanguageFile, NamesFile, Skipped, MAX_FILE_BYTES};
use crate::{Result, fail, sha};
use deadlock_core::{safety, text::casefold};
use deadlock_project::hero_tags::HeroTagRow;
use deadlock_resource::Value;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The heroes text folder, under `resource/localization/` beside the archive and in a VPK.
pub const FOLDER: &str = "citadel_heroes";
/// Where the files go in a mod's VPK (with the trailing slash).
pub const PACKAGE_FOLDER: &str = "resource/localization/citadel_heroes/";
/// A language file is `<PREFIX><language>.txt`.
pub const PREFIX: &str = "citadel_heroes_";
pub const ENGLISH: &str = crate::item_names::ENGLISH;
/// The hero definitions' field that names the tags' text keys.
pub const TAG_FIELD: &str = "m_vecHeroTags";

pub const TEXT_MISSING: &str = "The game's hero text was not found beside the game archive (resource/localization/citadel_heroes, with an English file that holds the hero tags). Check the Deadlock folder in Settings.";
pub const NOT_CARRIED: &str = "The game's hero text file could not be read and written back exactly";
pub const TAGS_UNKNOWN: &str = "The tags of this project's hero cannot be renamed";
pub const TAG_MISSING: &str = "A hero tag is not in the game's English hero text now";
pub const GAME_TEXT_CHANGED: &str = "The game's hero text changed since this mod was built: build the mod again before installing.";
pub const HERO_TAGS_CHANGED: &str = "Hero tags changed since this mod was built: build the mod again before installing.";

/// Why a hero's tags cannot be set (also shown by the page).
pub const KEYS_NO_DEFINITIONS: &str = "The game's hero definitions could not be read, so this hero's tags are not known.";
pub const KEYS_NOT_LOADED: &str = "No hero of the installed game loads this project's hero model, so its tags are not known.";
pub const KEYS_DISABLED: &str = "The installed game has this hero switched off, so it shows no tags for it.";
pub const KEYS_NOT_THREE: &str = "The game's data does not give this hero three tags.";
pub const KEYS_DIFFERENT: &str = "The game's definitions for this hero name different tags.";

/// A tag's text key: letters, digits and `_` (the game's keys are `Citadel_<Hero>_HeroTag_<n>`).
fn plain_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 128 && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
/// The three text keys of the hero whose model is `model`, from the game's hero
/// definitions (see the module notes), or the sentence saying why there are none.
pub fn tag_keys(definitions: &Value, model: &str) -> std::result::Result<[String; 3], &'static str> {
    let game = crate::heroes::GameModels::from_definition(definitions).map_err(|_| KEYS_NO_DEFINITIONS)?;
    let heroes = match game.target(model).map_err(|_| KEYS_NO_DEFINITIONS)? {
        Some(crate::heroes::GameTarget::Active { heroes } | crate::heroes::GameTarget::PreRelease { heroes }) => heroes,
        Some(crate::heroes::GameTarget::Disabled { .. }) => return Err(KEYS_DISABLED),
        _ => return Err(KEYS_NOT_LOADED),
    };
    let mut found: Option<Vec<String>> = None;
    for hero in heroes {
        let keys: Vec<String> = definitions
            .get(&hero)
            .and_then(|h| h.get(TAG_FIELD))
            .and_then(|v| v.array().ok())
            .map(|list| list.iter().filter_map(|v| v.string().ok()).map(|s| s.strip_prefix('#').unwrap_or(s).to_owned()).collect())
            .unwrap_or_default();
        let distinct: std::collections::BTreeSet<String> = keys.iter().map(|k| casefold(k)).collect();
        if keys.len() != 3 || distinct.len() != 3 || !keys.iter().all(|k| plain_key(k)) {
            return Err(KEYS_NOT_THREE);
        }
        match &found {
            Some(earlier) if earlier.iter().map(|k| casefold(k)).ne(keys.iter().map(|k| casefold(k))) => return Err(KEYS_DIFFERENT),
            Some(_) => {}
            None => found = Some(keys),
        }
    }
    let keys = found.ok_or(KEYS_NOT_LOADED)?;
    Ok([keys[0].clone(), keys[1].clone(), keys[2].clone()])
}
/// `tag_keys` from a game archive's definitions (`KEYS_NO_DEFINITIONS` when it has none).
pub fn read_keys(archive: &deadlock_vpk::Vpk, model: &str) -> std::result::Result<[String; 3], &'static str> {
    let Some(key) = ["scripts/heroes.vdata_c", "scripts/heroes.vdata"].into_iter().find(|k| archive.entries.contains_key(*k)) else {
        return Err(KEYS_NO_DEFINITIONS);
    };
    let doc = crate::read(archive, key).and_then(|raw| crate::icon_catalog::definition(&raw)).map_err(|_| KEYS_NO_DEFINITIONS)?;
    tag_keys(&doc, model)
}

/// What a build wrote for the hero's tags (also the inspection's answer).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagsReceipt {
    /// The rows applied (enabled rows, in project order).
    pub rows: Vec<HeroTagRow>,
    /// The hero's three text keys, from the game's definitions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
    pub files: Vec<LanguageFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<Skipped>,
    /// Why the tags cannot be written (inspection only: a build refuses).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown: Option<String>,
}
impl TagsReceipt {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.files.is_empty()
    }
    /// Whether these are the rows the receipt applied.
    pub fn same_rows(&self, rows: &[HeroTagRow]) -> bool {
        self.rows == rows
    }
    /// The packaged paths.
    pub fn packaged(&self) -> Vec<String> {
        self.files.iter().map(|f| f.path.clone()).collect()
    }
    /// The notes Analyze shows.
    pub fn notes(&self) -> Vec<String> {
        let mut out: Vec<String> = self.unknown.iter().cloned().collect();
        for skipped in &self.skipped {
            out.push(format!("Hero tags: {} was not written ({}).", skipped.file, skipped.reason));
        }
        for file in &self.files {
            if !file.missing.is_empty() {
                out.push(format!("Hero tags: the {} file has no text for {}; it keeps the game's.", file.language, file.missing.join(", ")));
            }
        }
        out
    }
}
/// Whether a packaged path is a heroes text file.
pub fn is_text_file(path: &str) -> bool {
    let path = casefold(path);
    path.strip_prefix(PACKAGE_FOLDER).is_some_and(|name| name.starts_with(PREFIX) && name.ends_with(".txt") && !name.contains('/'))
}
/// The game's heroes text folder beside an archive (`<folder of pak01_dir.vpk>/resource/localization/citadel_heroes`).
pub fn folder(archive: &Path) -> PathBuf {
    archive.parent().unwrap_or(Path::new("")).join("resource").join("localization").join(FOLDER)
}
/// The language files of a heroes text folder (file name as the game spells
/// it, language), sorted by name; `None` when the folder cannot be listed.
pub fn language_files(folder: &Path) -> Option<Vec<(String, String)>> {
    let mut out = vec![];
    for entry in std::fs::read_dir(folder).ok()? {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        let key = casefold(&name);
        let Some(language) = key.strip_prefix(PREFIX).and_then(|rest| rest.strip_suffix(".txt")) else { continue };
        if !language.is_empty() && entry.path().is_file() {
            out.push((name.clone(), language.to_owned()));
        }
    }
    out.sort_by_key(|(name, _)| casefold(name));
    Some(out)
}
static FILE_READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// How many heroes text files this process has read (tests: a project without
/// hero tags never reads them).
pub fn file_reads() -> usize {
    FILE_READS.load(std::sync::atomic::Ordering::SeqCst)
}
fn read_text(path: &Path) -> Result<Vec<u8>> {
    FILE_READS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    deadlock_vpk::check_unlinked_path(path, false).map_err(fail)?;
    if std::fs::metadata(path).map_err(fail)?.len() > MAX_FILE_BYTES {
        return Err(fail(format!("{NOT_CARRIED}: {} is larger than 4 MiB.", path.display())));
    }
    std::fs::read(path).map_err(fail)
}
/// The game's English heroes text of a folder, read (`TEXT_MISSING` without one that holds tokens).
pub fn english(folder: &Path) -> Result<NamesFile> {
    let files = language_files(folder).ok_or_else(|| fail(TEXT_MISSING))?;
    let (name, _) = files.iter().find(|(_, language)| language == ENGLISH).ok_or_else(|| fail(TEXT_MISSING))?;
    let file = NamesFile::read(&read_text(&folder.join(name))?).map_err(|reason| fail(format!("{NOT_CARRIED}: {name} ({reason}).")))?;
    if !file.has_tokens() {
        return Err(fail(TEXT_MISSING));
    }
    Ok(file)
}
fn missing_key(key: &str) -> String {
    format!("{TAG_MISSING}: {key}. Remove the hero tags in Extras, or build again after the game's text has it.")
}
/// The (casefolded key, text) pairs the rows give.
fn wanted(keys: &[String; 3], rows: &[HeroTagRow]) -> Vec<(String, String)> {
    rows.iter().filter_map(|row| keys.get(usize::from(row.slot).checked_sub(1)?).map(|key| (casefold(key), row.text.clone()))).collect()
}

/// The files the rows give from a heroes text folder, and what was written.
#[derive(Debug, Clone, Default)]
pub struct Rendered {
    pub receipt: TagsReceipt,
    /// Package path → bytes, for every language file written.
    pub outputs: BTreeMap<String, Vec<u8>>,
}
/// The renamed tags applied to every language file with tokens in `folder`.
/// A key the English file lacks is named in `receipt.unknown` and nothing is written.
pub fn render(folder: &Path, keys: &[String; 3], rows: &[HeroTagRow]) -> Result<Rendered> {
    let files = language_files(folder).ok_or_else(|| fail(TEXT_MISSING))?;
    let english = english(folder)?;
    let mut receipt = TagsReceipt { rows: rows.to_vec(), keys: keys.to_vec(), ..Default::default() };
    let wanted = wanted(keys, rows);
    if let Some((key, _)) = wanted.iter().find(|(key, _)| english.raw(key).is_none()) {
        let key = keys.iter().find(|k| casefold(k) == *key).cloned().unwrap_or_default();
        receipt.unknown = Some(missing_key(&key));
        return Ok(Rendered { receipt, outputs: BTreeMap::new() });
    }
    let mut outputs = BTreeMap::new();
    for (name, language) in files {
        let raw = read_text(&folder.join(&name))?;
        let refuse = |reason: &str| fail(format!("{NOT_CARRIED}: {name} ({reason})."));
        let file = match NamesFile::read(&raw) {
            Ok(file) => file,
            Err(reason) if language == ENGLISH => return Err(refuse(&reason)),
            Err(reason) => {
                receipt.skipped.push(Skipped { file: name, reason });
                continue;
            }
        };
        if !file.has_tokens() {
            continue;
        }
        let mut changes = BTreeMap::new();
        let mut missing = vec![];
        for (key, text) in &wanted {
            if file.raw(key).is_some() {
                changes.insert(key.clone(), text.clone());
            } else {
                missing.push(keys.iter().find(|k| casefold(k) == *key).cloned().unwrap_or_else(|| key.clone()));
            }
        }
        if changes.is_empty() {
            receipt.skipped.push(Skipped { file: name, reason: "it has none of the hero's tags, so the game keeps its own".into() });
            continue;
        }
        let written = file.write(&changes);
        if !file.reads_back(&written, &changes) {
            let reason = "it does not read back as the game's file with only the new tags";
            if language == ENGLISH {
                return Err(refuse(reason));
            }
            receipt.skipped.push(Skipped { file: name, reason: reason.into() });
            continue;
        }
        let path = format!("{PACKAGE_FOLDER}{name}");
        receipt.files.push(LanguageFile {
            language,
            path: path.clone(),
            game_sha256: sha(&raw),
            sha256: sha(written.as_bytes()),
            changed: changes.len(),
            missing,
            notes: vec![],
        });
        outputs.insert(path, written.into_bytes());
    }
    Ok(Rendered { receipt, outputs })
}
/// Analyze: what a build would write, with the reason listed (not refused) when
/// the tags cannot be written.
pub fn inspect(archive: &deadlock_vpk::Vpk, model: &str, rows: &[HeroTagRow]) -> Result<TagsReceipt> {
    match read_keys(archive, model) {
        Ok(keys) => Ok(render(&folder(&archive.path), &keys, rows)?.receipt),
        Err(reason) => Ok(TagsReceipt { rows: rows.to_vec(), unknown: Some(format!("{TAGS_UNKNOWN}: {reason}")), ..Default::default() }),
    }
}
/// Build: writes every language file into `game` (by its package path) and
/// returns the receipt; refuses when the tags cannot be written.
pub fn stage(archive: &deadlock_vpk::Vpk, model: &str, rows: &[HeroTagRow], game: &Path) -> Result<TagsReceipt> {
    let keys = read_keys(archive, model).map_err(|reason| fail(format!("{TAGS_UNKNOWN}: {reason}")))?;
    let rendered = render(&folder(&archive.path), &keys, rows)?;
    if let Some(reason) = &rendered.receipt.unknown {
        return Err(fail(reason));
    }
    for (path, bytes) in &rendered.outputs {
        safety::atomic_write(&safety::inside(game, path)?, bytes.clone())?;
    }
    Ok(rendered.receipt)
}
/// Install and frozen-build check: the game's files and keys are the ones the
/// build read, and every packaged file (in `directory`, by package path) is
/// what the rows give from them now. Free without rows.
pub fn verify_entries(archive: &deadlock_vpk::Vpk, model: &str, receipt: &TagsReceipt, directory: &Path) -> Result<()> {
    if receipt.is_empty() {
        return Ok(());
    }
    if receipt.unknown.is_some() {
        return Err(fail(HERO_TAGS_CHANGED));
    }
    let folder = folder(&archive.path);
    for file in &receipt.files {
        let name = file.path.strip_prefix(PACKAGE_FOLDER).unwrap_or(&file.path);
        let now = read_text(&folder.join(name)).map(|raw| sha(&raw)).ok();
        if now.as_deref() != Some(file.game_sha256.as_str()) {
            return Err(fail(GAME_TEXT_CHANGED));
        }
    }
    let keys = read_keys(archive, model).map_err(|_| fail(GAME_TEXT_CHANGED))?;
    if keys.as_slice() != receipt.keys.as_slice() {
        return Err(fail(GAME_TEXT_CHANGED));
    }
    let rendered = render(&folder, &keys, &receipt.rows).map_err(|_| fail(GAME_TEXT_CHANGED))?;
    if rendered.receipt.unknown.is_some() || rendered.receipt.files.iter().map(|f| &f.path).ne(receipt.files.iter().map(|f| &f.path)) {
        return Err(fail(GAME_TEXT_CHANGED));
    }
    if rendered.receipt != *receipt {
        return Err(fail(HERO_TAGS_CHANGED));
    }
    for (path, bytes) in &rendered.outputs {
        let packaged = std::fs::read(safety::inside(directory, path)?).map_err(|_| fail(HERO_TAGS_CHANGED))?;
        if packaged != *bytes {
            return Err(fail(HERO_TAGS_CHANGED));
        }
    }
    Ok(())
}

/// What a page shows about the hero's tags: whether they can be set, the
/// game's current English tags (placeholders) and the languages a build writes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameTags {
    /// Whether the tags can be renamed for this hero now.
    pub settable: bool,
    /// Why not (absent when they can).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The hero's three text keys (empty when not known).
    pub keys: Vec<String>,
    /// The game's English text of each tag, in order (empty when not known).
    pub tags: Vec<String>,
    /// The languages that hold at least one of the keys (a build writes one file each), sorted.
    pub languages: Vec<String>,
}
/// The hero's tags beside an archive. Never an error: what is missing is the `reason`.
pub fn game_tags(archive: &deadlock_vpk::Vpk, model: &str) -> GameTags {
    let not = |reason: String| GameTags { reason: Some(reason), ..Default::default() };
    let keys = match read_keys(archive, model) {
        Ok(keys) => keys,
        Err(reason) => return not(reason.to_owned()),
    };
    let folder = folder(&archive.path);
    let english = match english(&folder) {
        Ok(english) => english,
        Err(_) => return GameTags { keys: keys.to_vec(), ..not(TEXT_MISSING.to_owned()) },
    };
    let Some(tags) = keys.iter().map(|k| english.raw(k).map(crate::item_names::unescape)).collect::<Option<Vec<_>>>() else {
        let key = keys.iter().find(|k| english.raw(k).is_none()).cloned().unwrap_or_default();
        return GameTags { keys: keys.to_vec(), ..not(format!("{TAG_MISSING}: {key}.")) };
    };
    let languages = language_files(&folder)
        .unwrap_or_default()
        .into_iter()
        .filter(|(name, _)| read_text(&folder.join(name)).ok().and_then(|raw| NamesFile::read(&raw).ok()).is_some_and(|f| keys.iter().any(|k| f.raw(k).is_some())))
        .map(|(_, language)| language)
        .collect();
    GameTags { settable: true, reason: None, keys: keys.to_vec(), tags, languages }
}
/// The stamp of a heroes text folder (each language file's name, size and
/// modified time), so a kept answer is reused only while the game's files are the same.
pub fn folder_stamp(archive: &Path) -> Vec<(String, u64, u128)> {
    let folder = folder(archive);
    language_files(&folder)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, _)| {
            let meta = std::fs::metadata(folder.join(&name)).ok();
            let modified = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
            (name, meta.map(|m| m.len()).unwrap_or(0), modified)
        })
        .collect()
}

/// Installed mods: the note on a package that carries heroes text files.
pub const ONE_COPY_NOTE: &str = "It carries the game's hero text file: the game uses only one mod's copy of that file, so with two such mods one mod's hero tags and texts are not shown.";
