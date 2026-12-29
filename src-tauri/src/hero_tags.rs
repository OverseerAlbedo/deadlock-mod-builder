//! The hero's tags on the select screen (`deadlock-components hero_tags`): what
//! a page needs before any row exists. Read-only and lease-free; asked by the
//! page only, never at project open or by asset discovery.
use crate::app::{AppError, Application, Result};
use deadlock_components::hero_tags::{self, GameTags};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Message of the command (matched by `troubleshooting.rs`).
pub const TAGS_NO_GAME: &str = "Choose the current Deadlock pak01_dir.vpk in Settings to see the hero's tags";

/// The page's view of the hero's tags (`hero_tags_state`).
#[derive(Debug, Clone, serde::Serialize)]
pub struct HeroTagsState {
    /// Whether they can be set (with the reason when not), the keys, the game's
    /// English tags in order (placeholders) and the languages a build writes.
    #[serde(flatten)]
    pub game: GameTags,
    /// How many tags a hero has (`deadlock_project::hero_tags::MAX_HERO_TAGS`).
    pub max_tags: usize,
    /// The longest tag in characters (`deadlock_project::hero_tags::MAX_TAG_CHARS`).
    pub max_tag_chars: usize,
}

fn stamp(path: &Path) -> (u64, u128) {
    let meta = std::fs::metadata(path).ok();
    let modified = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    (meta.map(|m| m.len()).unwrap_or(0), modified)
}

impl Application {
    /// The tags of the hero whose model is `hero` (the project's `original_model`),
    /// kept per archive, hero and heroes text folder while their files keep their
    /// size and modified time. Never an error once a game archive is chosen:
    /// what is missing is the answer's `reason`.
    pub fn hero_tags_state(&self, hero: &str) -> Result<HeroTagsState> {
        let settings = self.settings()?;
        if settings.pak.is_empty() || !Path::new(&settings.pak).is_file() {
            return Err(AppError::validation(TAGS_NO_GAME, "No game archive is configured."));
        }
        let archive = Path::new(&settings.pak);
        type Key = (String, (u64, u128), String, Vec<(String, u64, u128)>);
        static KEPT: Mutex<Option<(Key, Arc<GameTags>)>> = Mutex::new(None);
        let key: Key = (settings.pak.clone(), stamp(archive), hero.to_owned(), hero_tags::folder_stamp(archive));
        let kept = KEPT.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|(k, _)| *k == key).map(|(_, g)| g.clone());
        let game = match kept {
            Some(game) => game,
            None => {
                let vpk = deadlock_vpk::Vpk::open(archive).map_err(|e| AppError::game_archive(archive, e))?;
                let since = deadlock_components::unread::Since::now(Some(&vpk));
                let game = Arc::new(hero_tags::game_tags(&vpk, hero));
                if since.count(Some(&vpk)) == 0 {
                    *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, game.clone()));
                }
                game
            }
        };
        Ok(HeroTagsState {
            game: (*game).clone(),
            max_tags: deadlock_project::hero_tags::MAX_HERO_TAGS,
            max_tag_chars: deadlock_project::hero_tags::MAX_TAG_CHARS,
        })
    }
}

/// The page's view of the colours of the hero's tags and ability icons (`hero_colors_state`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct HeroColorsState {
    /// Whether this version of the app applies them (`hero_styles::switches`); the
    /// rest is empty when it does not.
    pub open: bool,
    /// The hero classes the colours go to (empty when not known: see `reason`).
    pub classes: Vec<String>,
    /// The game's colours (`#rrggbb`), each absent when not known.
    pub game: deadlock_project::hero_colors::HeroColors,
    /// Why the colours cannot be set now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Another installed mod whose colours show for this hero now (installed
    /// later than this project's): its name as the app's record keeps it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<String>,
}

/// Held by the test that sets the colour switch of the whole program and by one that reads the colours beside it.
#[cfg(test)]
pub(crate) static COLOR_SWITCH: Mutex<()> = Mutex::new(());

/// `hero_colors_state` from the game archive and the app's state folder.
pub fn colors_state(archive: &Path, state: &Path, hero: &str, project_id: &str) -> HeroColorsState {
    use deadlock_components::hero_styles::{self, ABILITIES_STYLE, BASE_STYLE, TAGS_STYLE};
    if !hero_styles::switches().colors {
        return HeroColorsState::default();
    }
    let mut out = HeroColorsState { open: true, ..Default::default() };
    let Ok(vpk) = deadlock_vpk::Vpk::open(archive) else {
        out.reason = Some(deadlock_components::unread::GAME_ARCHIVE.to_owned());
        return out;
    };
    let Some(classes) = hero_tags::read_classes(&vpk, hero) else {
        out.reason = Some(hero_tags::CLASSES_UNKNOWN.to_owned());
        return out;
    };
    let read = |path: &str| vpk.entries.contains_key(path).then(|| vpk.read(path).ok()).flatten();
    let (tags, abilities, base) = (read(TAGS_STYLE).unwrap_or_default(), read(ABILITIES_STYLE).unwrap_or_default(), read(BASE_STYLE));
    out.game = hero_styles::game_colors(&tags, &abilities, base.as_deref(), &classes[0]);
    // The winners of the last reconcile: a colour of one of these classes from another project's values.
    let kept: Option<crate::shared_tags::SharedState> = std::fs::read(state.join(crate::shared_tags::STATE_FILE)).ok().and_then(|raw| serde_json::from_slice(&raw).ok());
    let values = crate::shared_tags::load(&state.join(crate::shared_tags::VALUES_FILE)).unwrap_or_default();
    let project_of = |source: &str, recorded: u64| values.values.values().find(|v| v.entry.source == source && v.entry.recorded == recorded).map(|v| v.project_id.clone());
    out.other = kept
        .map(|k| k.winners)
        .unwrap_or_default()
        .into_iter()
        .filter(|w| w.color.is_some() && classes.iter().any(|c| c.eq_ignore_ascii_case(&w.class)))
        .find(|w| project_of(&w.source, w.recorded).as_deref() != Some(project_id))
        .map(|w| w.source);
    out.classes = classes;
    out
}

/// The page's view of the hero's name area (`name_area_state`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NameAreaState {
    /// Whether this version of the app applies it (`name_area::switches`); the
    /// rest is the usual area when it does not.
    pub open: bool,
    /// The hero classes the area goes to (empty when not known: see `reason`).
    pub classes: Vec<String>,
    /// The hero's area in the game.
    pub game: deadlock_components::name_area::GameArea,
    /// The ends of each value the page offers.
    pub limits: deadlock_project::name_area::Limits,
    /// Why the area cannot be set now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Another installed mod whose area shows for this hero now (installed
    /// later than this project's): its name as the app's record keeps it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<String>,
}

/// `name_area_state` from the game archive and the app's state folder.
pub fn name_area_state(archive: &Path, state: &Path, hero: &str, project_id: &str) -> NameAreaState {
    use deadlock_components::name_area;
    let mut out = NameAreaState {
        open: false,
        classes: vec![],
        game: name_area::game_area(&[], &[], ""),
        limits: deadlock_project::name_area::LIMITS,
        reason: None,
        other: None,
    };
    if !name_area::switches().area {
        return out;
    }
    out.open = true;
    let Ok(vpk) = deadlock_vpk::Vpk::open(archive) else {
        out.reason = Some(deadlock_components::unread::GAME_ARCHIVE.to_owned());
        return out;
    };
    let Some(classes) = hero_tags::read_classes(&vpk, hero) else {
        out.reason = Some(hero_tags::AREA_CLASSES_UNKNOWN.to_owned());
        return out;
    };
    out.game = name_area::game_area_in(&vpk, &classes[0]);
    // The winners of the last reconcile: an area of one of these classes from another project's values.
    let kept: Option<crate::shared_tags::SharedState> = std::fs::read(state.join(crate::shared_tags::STATE_FILE)).ok().and_then(|raw| serde_json::from_slice(&raw).ok());
    let values = crate::shared_tags::load(&state.join(crate::shared_tags::VALUES_FILE)).unwrap_or_default();
    let project_of = |source: &str, recorded: u64| values.values.values().find(|v| v.entry.source == source && v.entry.recorded == recorded).map(|v| v.project_id.clone());
    out.other = kept
        .map(|k| k.winners)
        .unwrap_or_default()
        .into_iter()
        .filter(|w| w.area.is_some() && classes.iter().any(|c| c.eq_ignore_ascii_case(&w.class)))
        .find(|w| project_of(&w.source, w.recorded).as_deref() != Some(project_id))
        .map(|w| w.source);
    out.classes = classes;
    out
}

impl Application {
    /// The name area of the hero whose model is `hero`, for project `project`.
    /// Never an error once a game archive is chosen.
    pub fn name_area_state(&self, hero: &str, project: &str) -> Result<NameAreaState> {
        let settings = self.settings()?;
        if settings.pak.is_empty() || !Path::new(&settings.pak).is_file() {
            return Err(AppError::validation(TAGS_NO_GAME, "No game archive is configured."));
        }
        Ok(name_area_state(Path::new(&settings.pak), &self.state_directory, hero, project))
    }
    /// The colours of the hero whose model is `hero`, for project `project`.
    /// Never an error once a game archive is chosen.
    pub fn hero_colors_state(&self, hero: &str, project: &str) -> Result<HeroColorsState> {
        let settings = self.settings()?;
        if settings.pak.is_empty() || !Path::new(&settings.pak).is_file() {
            return Err(AppError::validation(TAGS_NO_GAME, "No game archive is configured."));
        }
        Ok(colors_state(Path::new(&settings.pak), &self.state_directory, hero, project))
    }
}

#[cfg(feature = "desktop")]
pub mod commands {
    use super::*;
    type State<'a> = tauri::State<'a, Arc<Application>>;
    #[tauri::command]
    pub async fn hero_tags_state(state: State<'_>, hero: String) -> Result<HeroTagsState> {
        let app = state.inner().clone();
        tauri::async_runtime::spawn_blocking(move || app.hero_tags_state(&hero))
            .await
            .map_err(|e| AppError::new("internal", "The native catalog worker stopped", e))?
    }
    #[tauri::command]
    pub async fn hero_colors_state(state: State<'_>, hero: String, project: String) -> Result<HeroColorsState> {
        let app = state.inner().clone();
        tauri::async_runtime::spawn_blocking(move || app.hero_colors_state(&hero, &project))
            .await
            .map_err(|e| AppError::new("internal", "The native catalog worker stopped", e))?
    }
    #[tauri::command]
    pub async fn name_area_state(state: State<'_>, hero: String, project: String) -> Result<NameAreaState> {
        let app = state.inner().clone();
        tauri::async_runtime::spawn_blocking(move || app.name_area_state(&hero, &project))
            .await
            .map_err(|e| AppError::new("internal", "The native catalog worker stopped", e))?
    }
}
