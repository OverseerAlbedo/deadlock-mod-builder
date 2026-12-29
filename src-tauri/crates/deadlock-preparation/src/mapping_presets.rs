//! Reviewed choices only. Presets never grant conversion/build approval.
use crate::{
    Result,
    algorithms::{self, Bone},
    invalid,
    service::Analysis,
};
use deadlock_project::PreparationOptions;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const POLICY: &str = "rig-mapping-preset-v1";
#[derive(Debug, Serialize, Deserialize)]
pub struct Preset {
    pub policy: String,
    pub fingerprint: String,
    pub options: PreparationOptions,
}

pub fn fingerprint(
    source: &[Bone],
    weighted: &[String],
    target: &impl Serialize,
    rotation: [f64; 3],
) -> Result<String> {
    let mut source = source.to_vec();
    source.sort_by(|a, b| a.name.cmp(&b.name));
    // Mesh statistics may change while the exact rig remains the same. They are
    // recalculated on every inspection and are not conversion authority.
    for bone in &mut source {
        bone.details.remove("skin");
        // Read from the rig since presets were first saved; leaving it out keeps
        // every saved preset's key.
        bone.details.remove("append");
    }
    let mut weighted = weighted.to_vec();
    weighted.sort();
    let bytes = serde_json::to_vec(&(
        POLICY,
        crate::automap::POLICY,
        source,
        weighted,
        target,
        rotation,
    ))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}
pub fn key(analysis: &Analysis) -> Result<String> {
    fingerprint(
        &analysis.analysis.bones,
        &analysis.analysis.weighted_bones,
        &analysis.target,
        analysis.rotation,
    )
}
pub fn capture(analysis: &Analysis, options: &PreparationOptions) -> Result<Preset> {
    let target = analysis.target.iter().map(Bone::from).collect::<Vec<_>>();
    crate::fitting::mode(options)?;
    let errors = algorithms::review_issues(
        &target,
        &analysis.analysis.bones,
        &analysis.analysis.weighted_bones,
        "rigged_humanoid",
        "rigged_humanoid",
        options,
    );
    if !errors.is_empty() || options.values.get("reviewed").and_then(|v| v.as_bool()) != Some(true)
    {
        return Err(invalid(
            "Complete the mapping review before saving a reusable preset.",
        ));
    }
    let mut choices = PreparationOptions::default();
    for name in [
        "source_roles",
        "target_roles",
        "mapping",
        "mapping_anchors",
        "preserve_physics_bones",
        "physics_roots",
        "automatic_secondary_motion",
        "influence_limit",
        "fit_mode",
        "fit_arm_joints",
        "fit_finger_curl",
        "fit_finger_joints",
        "fit_foot_turn",
        "fit_own_arms",
        "face_follows_hero",
        "face_bones",
        "fit_floor",
        "fit_leg_joints",
        "fit_character_size",
        "fit_hip_helpers",
        "fit_hip_blend",
        "fit_hip_push",
        "arm_skinning",
    ] {
        if let Some(value) = options.values.get(name) {
            choices.values.insert(name.into(), value.clone());
        }
    }
    Ok(Preset {
        policy: POLICY.into(),
        fingerprint: key(analysis)?,
        options: choices,
    })
}
/// The line shown when a preset that held a Feet on the floor way which can
/// no longer be chosen is loaded; the project keeps its own way
/// (`Restored::feet_way_changed`).
pub const FEET_WAY_CHANGED: &str = "Saved mapping for this rig pair loaded. It was saved with Move the whole character up or down and the legs on the hero's joints, which can no longer be chosen; this project keeps its own Feet on the floor choice. Review the model before conversion.";

/// A preset's choices as `restore` gives them, and whether its Feet on the
/// floor way was left out.
#[derive(Debug)]
pub struct Restored {
    pub options: PreparationOptions,
    /// The preset held Move the whole character up or down with the legs on
    /// the hero's joints (`fitting::earlier_on_joints_floor`), which version
    /// 0.14.6 saved and `fitting::mode` no longer takes: its `fit_floor` is
    /// left out, so the default Feet on the floor way is used
    /// (`fitting::floor_in_use`), and every other choice is loaded as saved.
    pub feet_way_changed: bool,
}

pub fn restore(preset: Preset, fingerprint: &str) -> Result<PreparationOptions> {
    restore_noted(preset, fingerprint).map(|restored| restored.options)
}

/// As `restore`, and says whether the Feet on the floor way was changed.
pub fn restore_noted(preset: Preset, fingerprint: &str) -> Result<Restored> {
    if preset.policy != POLICY || preset.fingerprint != fingerprint {
        return Err(invalid(
            "Saved mapping belongs to a different rig or mapping version.",
        ));
    }
    let mut options = PreparationOptions::default();
    for name in [
        "source_roles",
        "target_roles",
        "mapping",
        "mapping_anchors",
        "preserve_physics_bones",
        "physics_roots",
        "influence_limit",
        "automatic_secondary_motion",
        "fit_mode",
        "fit_arm_joints",
        "fit_finger_curl",
        "fit_finger_joints",
        "fit_foot_turn",
        "fit_own_arms",
        "face_follows_hero",
        "face_bones",
        "fit_floor",
        "fit_leg_joints",
        "fit_character_size",
        "fit_hip_helpers",
        "fit_hip_blend",
        "fit_hip_push",
        "arm_skinning",
    ] {
        if let Some(value) = preset.options.values.get(name) {
            options.values.insert(name.into(), value.clone());
        }
    }
    let feet_way_changed = crate::fitting::earlier_on_joints_floor(&options);
    if feet_way_changed {
        options.values.remove("fit_floor");
    }
    crate::fitting::mode(&options)?;
    options.values.insert("reviewed".into(), false.into());
    options
        .values
        .insert("follow_motion_reviewed".into(), false.into());
    Ok(Restored {
        options,
        feet_way_changed,
    })
}
