//! Native application services shared by the desktop commands and integration tests.
#![deny(unsafe_code)]

pub const APPLICATION_NAME: &str = "Deadlock Mod Builder";
pub mod app;
pub mod autosave;
pub mod blender_check;
pub mod catalogs;
pub mod clips;
pub mod cloth_authoring;
pub mod diagnostics;
pub mod effect_player;
pub mod hero_tags;
pub mod installed_mods;
pub mod intake;
pub mod items;
pub mod items_file;
pub mod made_clips;
pub mod map_pictures;
pub mod map_textures_file;
pub mod name_trace;
pub mod objects;
pub mod own_store;
pub mod preparation;
pub mod row_states;
pub mod setup;
pub mod shared_tags;
pub mod storage;
pub mod hero_fit;
// One of the two modules allowed unsafe code: it talks to Win32 directly.
#[allow(unsafe_code)]
pub mod helper_window;
// The other one: the app's allocator (`main.rs`), which passes every call on to the system's.
#[allow(unsafe_code)]
pub mod out_of_memory;
pub mod page_errors;
pub mod physics_presets;
pub mod privacy;
pub mod reset_questions;
pub mod setup_test;
pub mod sound_edit;
pub mod taken_clips;
pub mod timing_runs;
pub mod troubleshooting;
pub mod vpk_slots;
pub mod workflows;

#[cfg(feature = "desktop")]
mod desktop;
#[cfg(feature = "desktop")]
pub use desktop::run;
