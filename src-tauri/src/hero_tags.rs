//! The hero's tags on the select screen (`deadlock-components hero_tags`): what
//! a page needs before any row exists. Read-only and lease-free; asked by the
//! page only, never at project open or by asset discovery.
use crate::app::{AppError, Application, Result};
use deadlock_components::hero_tags::{self, GameTags};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Message of the command (matched by `troubleshooting.rs`).
pub const TAGS_NO_GAME: &str = "Choose the current Deadlock pak01_dir.vpk in Setup to see the hero's tags";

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
                let vpk = deadlock_vpk::Vpk::open(archive).map_err(|e| AppError::validation("Could not read the game archive", e))?;
                let game = Arc::new(hero_tags::game_tags(&vpk, hero));
                *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, game.clone()));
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
}
