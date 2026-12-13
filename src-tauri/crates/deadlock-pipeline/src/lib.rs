//! Native transaction orchestration. Resource-specific checks are mandatory at
//! frozen-output and installation boundaries, including install-existing.
#![forbid(unsafe_code)]
pub mod ability_objects;
pub mod own_arms_build;
pub mod kept_parts_follow;
/// The cloth settings of the game’s menu scenes (the rule lives with the components, which also write it into a compiled model).
pub use deadlock_components::menu_cloth;
pub mod own_arms_poses;
pub mod ambient_effects;
pub mod built_in;
pub mod own_parts;
pub mod carried;
pub mod hero_meshes;
pub mod object_cloth;
pub mod object_frame;
pub mod object_glow_shells;
pub mod object_levels;
pub mod object_motion;
pub mod object_states;
pub mod reload_door_build;
pub mod compilation;
pub mod motion;
pub mod secondary_motion;
pub mod motion_preview;
pub mod preview_cloth;
pub mod clip_preview;
pub mod items_package;
pub mod map_package;
pub mod mod_fit;
pub mod mod_size;
pub mod own_file;
pub mod mod_update;
pub mod package;
pub mod shared_package;
pub mod sources;
pub mod storage;
pub mod workspace;
/// Whether this build carries the reference presets (optional data compiled in
/// by `deadlock-cloth-authoring/build.rs` when present).
pub const REFERENCE_PRESETS: bool = deadlock_cloth_authoring::reference_assets::AVAILABLE;
use deadlock_core::{CoreError, Result, TimingRecorder, TimingStatus};

pub(crate) fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::Integrity(message.into())
}
pub(crate) fn vpk_error(error: deadlock_vpk::Error) -> CoreError {
    match error {
        deadlock_vpk::Error::Cancelled => CoreError::Cancelled,
        other => invalid(other.to_string()),
    }
}
pub fn step<T>(
    clock: &TimingRecorder,
    name: &str,
    parent: Option<&str>,
    work: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let guard = clock.start_step(name, parent)?;
    match work() {
        Ok(value) => {
            guard.success()?;
            Ok(value)
        }
        Err(error) => {
            let _ = guard.finish(
                if matches!(error, CoreError::Cancelled) {
                    TimingStatus::Cancelled
                } else {
                    TimingStatus::Failed
                },
                Some(error.to_string()),
            );
            Err(error)
        }
    }
}

pub mod inspect;

pub mod model_compile;

pub mod build;
mod build_bundle;
pub mod bundle;
pub mod cloth_authoring;
pub mod prepare;
