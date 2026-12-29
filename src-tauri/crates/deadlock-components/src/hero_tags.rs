//! Extras: the hero's tags on the select screen (the three short words under
//! the hero's name in the hero grid). They are values of the game's heroes
//! text, loose text files beside the game archive, one per language:
//! `resource/localization/citadel_heroes/citadel_heroes_<language>.txt`. A
//! mod's file of that name is read INSTEAD of the game's, and the game uses only
//! one package's copy, so a mod never carries it: the build checks the rows and
//! keeps them with the hero's keys in its receipt, and the install hands them to
//! the app, which writes the whole text of every hero's values into its own
//! shared package (`deadlock_pipeline::shared_package`, through `render_many`:
//! the game's own bytes with only the quoted values of the renamed tags
//! replaced). The reader and writer are `item_names::NamesFile` (each value's
//! byte span kept, so the byte-order mark, line ends, comments and spacing stay).
//! A build of only tag words packages a small marker file (`project_marker`).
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
//! * The install check reads the game's definitions again: other keys refuse the
//!   install (`GAME_TEXT_CHANGED`); a build that still packages the heroes text
//!   is refused (`OLD_BUILD`).
use crate::item_names::{LanguageFile, NamesFile, Skipped, MAX_FILE_BYTES};
use crate::{Result, fail, sha};
use deadlock_core::{safety, text::casefold};
use deadlock_project::hero_colors::HeroColors;
use deadlock_project::name_area::NameArea;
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
/// An install of a build that still packages the heroes text (made before the
/// app applied the tags through its own shared package).
pub const OLD_BUILD: &str = "Build the mod again: this build still carries the hero text, which the app now applies through its own shared package.";
/// The folder of the app's own small files inside a package.
pub const MARKER_FOLDER: &str = "resource/deadlock_mod_builder/";
/// What a project's marker file says (a build of only tag words has nothing else to package).
pub const PROJECT_MARKER_TEXT: &str = "This mod sets hero tag words. The app that installs it applies them on that PC.\n";
pub const TAGS_UNKNOWN: &str = "The tags of this project's hero cannot be renamed";
pub const TAG_MISSING: &str = "A hero tag is not in the game's English hero text now";
pub const GAME_TEXT_CHANGED: &str = "The game's hero text changed since this mod was built: build the mod again before installing.";
pub const HERO_TAGS_CHANGED: &str = "Hero tags changed since this mod was built: build the mod again before installing.";
pub const HERO_COLORS_CHANGED: &str = "The tag or icon colors changed since this mod was built: build the mod again before installing.";
/// The hero's classes (for its colours) cannot be read from the game's definitions.
/// The name area changed between the build and the install.
pub const AREA_CHANGED: &str = "The name area changed since this mod was built: build the mod again before installing.";
/// The hero's classes (for its name area) cannot be read from the game's definitions.
pub const AREA_CLASSES_UNKNOWN: &str = "The name area of this project's hero cannot be set: no enabled hero of the installed game loads its model, or the game's hero definitions could not be read.";
pub const CLASSES_UNKNOWN: &str = "The colors of this project's hero cannot be set: no enabled hero of the installed game loads its model, or the game's hero definitions could not be read.";
pub const GAME_HEROES_CHANGED: &str = "The game's hero definitions changed since this mod was built: build the mod again before installing.";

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
/// The hero classes (the definitions' keys, `hero_<code>`) of every enabled
/// hero definition that loads `model`, sorted; `None` when there are none or
/// the definitions cannot be read.
pub fn hero_classes(definitions: &Value, model: &str) -> Option<Vec<String>> {
    let game = crate::heroes::GameModels::from_definition(definitions).ok()?;
    let mut heroes = match game.target(model).ok()? {
        Some(crate::heroes::GameTarget::Active { heroes } | crate::heroes::GameTarget::PreRelease { heroes }) => heroes,
        _ => return None,
    };
    heroes.sort();
    heroes.dedup();
    (!heroes.is_empty()).then_some(heroes)
}
fn definitions_of(archive: &deadlock_vpk::Vpk) -> Option<Value> {
    let key = ["scripts/heroes.vdata_c", "scripts/heroes.vdata"].into_iter().find(|k| archive.entries.contains_key(*k))?;
    crate::read(archive, key).and_then(|raw| crate::icon_catalog::definition(&raw)).ok()
}
/// `hero_classes` from a game archive's definitions.
pub fn read_classes(archive: &deadlock_vpk::Vpk, model: &str) -> Option<Vec<String>> {
    hero_classes(&definitions_of(archive)?, model)
}
/// Build: the hero's classes, and its colours written once into the game's
/// current stylesheets (nothing kept: the app writes them into its shared
/// package at install), set on the receipt. Refuses when the classes are not
/// known (`CLASSES_UNKNOWN`) or the stylesheets cannot take the colours.
pub fn stage_colors(archive: &deadlock_vpk::Vpk, model: &str, colors: &HeroColors, receipt: &mut TagsReceipt) -> Result<()> {
    let classes = read_classes(archive, model).ok_or_else(|| fail(CLASSES_UNKNOWN))?;
    let edits: Vec<(String, HeroColors)> = classes.iter().map(|c| (c.clone(), colors.clone())).collect();
    crate::hero_styles::restyle_archive(archive, &edits)?;
    receipt.classes = classes;
    receipt.colors = Some(colors.clone());
    Ok(())
}
/// Build: the hero's classes, and its name area written once into the game's
/// current stylesheets (nothing kept: the app writes it into its shared
/// package at install), set on the receipt. Refuses when the classes are not
/// known (`AREA_CLASSES_UNKNOWN`) or the stylesheets cannot take the area.
pub fn stage_area(archive: &deadlock_vpk::Vpk, model: &str, area: &NameArea, receipt: &mut TagsReceipt) -> Result<()> {
    let classes = read_classes(archive, model).ok_or_else(|| fail(AREA_CLASSES_UNKNOWN))?;
    let edits: Vec<(String, NameArea)> = classes.iter().map(|c| (c.clone(), *area)).collect();
    crate::name_area::restyle_archive(archive, &edits)?;
    receipt.classes = classes;
    receipt.name_area = Some(*area);
    Ok(())
}
/// Analyze: `stage_area`, with the reason in `unknown` (when there is none yet) instead of an error.
pub fn inspect_area(archive: &deadlock_vpk::Vpk, model: &str, area: &NameArea, receipt: &mut TagsReceipt) {
    if let Err(error) = stage_area(archive, model, area, receipt) {
        receipt.name_area = Some(*area);
        if receipt.unknown.is_none() {
            receipt.unknown = Some(error.to_string());
        }
    }
}/// Analyze: `stage_colors`, with the reason in `unknown` (when there is none yet) instead of an error.
pub fn inspect_colors(archive: &deadlock_vpk::Vpk, model: &str, colors: &HeroColors, receipt: &mut TagsReceipt) {
    if let Err(error) = stage_colors(archive, model, colors, receipt) {
        receipt.colors = Some(colors.clone());
        if receipt.unknown.is_none() {
            receipt.unknown = Some(error.to_string());
        }
    }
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
    /// A build of only tag words or colours: its small marker file (`project_marker`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<String>,
    /// The colours of the hero's tags and ability icons the build checked
    /// (`hero_styles`); the app writes them into its shared package at install.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<HeroColors>,
    /// The hero classes the colours apply to (`hero_<code>`, every enabled hero
    /// definition that loads the model), read by the build.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    /// The hero's name area the build checked (`name_area`); the app writes it
    /// into its shared package at install.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_area: Option<NameArea>,
}
impl TagsReceipt {
    pub fn is_empty(&self) -> bool {
        // A marker alone is a build of only item changes (`items_file`).
        self.rows.is_empty() && self.files.is_empty() && self.colors.is_none() && self.name_area.is_none() && self.marker.is_none()
    }
    /// Whether these are the rows the receipt applied.
    pub fn same_rows(&self, rows: &[HeroTagRow]) -> bool {
        self.rows == rows
    }
    /// Whether these are the colours the receipt applied.
    pub fn same_colors(&self, colors: Option<&HeroColors>) -> bool {
        self.colors.as_ref() == colors
    }
    /// Whether this is the name area the receipt applied.
    pub fn same_area(&self, area: Option<&NameArea>) -> bool {
        self.name_area.as_ref() == area
    }
    /// The packaged paths (heroes text files of an older build, or the marker).
    pub fn packaged(&self) -> Vec<String> {
        self.files.iter().map(|f| f.path.clone()).chain(self.marker.iter().cloned()).collect()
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
/// A project's marker file: `resource/deadlock_mod_builder/<project id>.txt`
/// (letters, digits, `-` and `_` of the id; `project` when none are left).
pub fn project_marker(id: &str) -> String {
    let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    format!("{MARKER_FOLDER}{}.txt", if id.is_empty() { "project" } else { &id })
}
/// Whether a packaged path is a project's marker file.
pub fn is_project_marker(path: &str) -> bool {
    let path = casefold(path);
    path.strip_prefix(MARKER_FOLDER).is_some_and(|name| name.len() > 4 && name.ends_with(".txt") && !name.contains('/'))
}
/// Whether a packaged path belongs to the hero tags (a heroes text file or a marker).
pub fn is_packaged_file(path: &str) -> bool {
    is_text_file(path) || is_project_marker(path)
}
/// A build of only tag words: writes the project's marker into `game` (by its
/// package path) and names it in the receipt.
pub fn mark(receipt: &mut TagsReceipt, id: &str, game: &Path) -> Result<()> {
    mark_with(receipt, id, game, PROJECT_MARKER_TEXT)
}
/// [`mark`] with other words in the marker (a build of only item changes,
/// `items_file::MARKER_TEXT`).
pub fn mark_with(receipt: &mut TagsReceipt, id: &str, game: &Path, text: &str) -> Result<()> {
    let marker = project_marker(id);
    safety::atomic_write(&safety::inside(game, &marker)?, text.as_bytes().to_vec())?;
    receipt.marker = Some(marker);
    Ok(())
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
    crate::unread::read(path).map_err(fail)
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
/// The (casefolded key, key as given, text) triples the rows give.
fn wanted(keys: &[String; 3], rows: &[HeroTagRow]) -> Vec<(String, String, String)> {
    rows.iter().filter_map(|row| keys.get(usize::from(row.slot).checked_sub(1)?).map(|key| (casefold(key), key.clone(), row.text.clone()))).collect()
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
    render_many(folder, &[(keys.clone(), rows.to_vec())])
}
/// `render` for several heroes at once, each with its three keys and rows: one
/// file per language holds every hero's values. The receipt lists the heroes'
/// rows and keys in the order given; a key given twice takes the later text.
/// A key of any hero that the English file lacks is named in
/// `receipt.unknown` and nothing is written.
pub fn render_many(folder: &Path, heroes: &[([String; 3], Vec<HeroTagRow>)]) -> Result<Rendered> {
    let files = language_files(folder).ok_or_else(|| fail(TEXT_MISSING))?;
    let english = english(folder)?;
    let mut receipt = TagsReceipt {
        rows: heroes.iter().flat_map(|(_, rows)| rows.iter().cloned()).collect(),
        keys: heroes.iter().flat_map(|(keys, _)| keys.iter().cloned()).collect(),
        ..Default::default()
    };
    let wanted: Vec<(String, String, String)> = heroes.iter().flat_map(|(keys, rows)| wanted(keys, rows)).collect();
    if let Some((_, key, _)) = wanted.iter().find(|(key, _, _)| english.raw(key).is_none()) {
        receipt.unknown = Some(missing_key(key));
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
        for (key, given, text) in &wanted {
            if file.raw(key).is_some() {
                changes.insert(key.clone(), text.clone());
            } else if !missing.contains(given) {
                missing.push(given.clone());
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
/// Build: checks that the tags can be written from the game's current text and
/// returns the receipt (rows and keys; no files: the app writes the text into
/// its own shared package at install); refuses when they cannot.
pub fn stage(archive: &deadlock_vpk::Vpk, model: &str, rows: &[HeroTagRow]) -> Result<TagsReceipt> {
    let keys = read_keys(archive, model).map_err(|reason| fail(format!("{TAGS_UNKNOWN}: {reason}")))?;
    let rendered = render(&folder(&archive.path), &keys, rows)?;
    if let Some(reason) = &rendered.receipt.unknown {
        return Err(fail(reason));
    }
    Ok(TagsReceipt { files: vec![], ..rendered.receipt })
}
/// Install and frozen-build check: the hero's keys are the ones the build read
/// and the marker (if any) is the app's. A build that still packages the
/// heroes text is refused (`OLD_BUILD`). Free without rows.
pub fn verify_entries(archive: &deadlock_vpk::Vpk, model: &str, receipt: &TagsReceipt, directory: &Path) -> Result<()> {
    if receipt.is_empty() {
        return Ok(());
    }
    if receipt.unknown.is_some() {
        return Err(fail(HERO_TAGS_CHANGED));
    }
    if !receipt.files.is_empty() {
        return Err(fail(OLD_BUILD));
    }
    if !receipt.rows.is_empty() {
        let keys = read_keys(archive, model).map_err(|_| fail(GAME_TEXT_CHANGED))?;
        if keys.as_slice() != receipt.keys.as_slice() {
            return Err(fail(GAME_TEXT_CHANGED));
        }
    }
    if receipt.colors.is_some() {
        if !crate::hero_styles::switches().colors {
            return Err(fail(crate::hero_styles::SWITCHED_OFF));
        }
        if read_classes(archive, model).as_deref() != Some(receipt.classes.as_slice()) {
            return Err(fail(GAME_HEROES_CHANGED));
        }
    }
    if receipt.name_area.is_some() {
        if !crate::name_area::switches().area {
            return Err(fail(crate::name_area::SWITCHED_OFF));
        }
        if read_classes(archive, model).as_deref() != Some(receipt.classes.as_slice()) {
            return Err(fail(GAME_HEROES_CHANGED));
        }
    }
    if let Some(marker) = &receipt.marker {
        let packaged = std::fs::read(safety::inside(directory, marker)?).ok();
        let known = packaged.as_deref().is_some_and(|text| text == PROJECT_MARKER_TEXT.as_bytes() || text == crate::items_file::MARKER_TEXT.as_bytes());
        if !is_project_marker(marker) || !known {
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
