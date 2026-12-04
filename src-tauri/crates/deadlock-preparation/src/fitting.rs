//! Explicit geometry fitting choices; original hero bind authority is unchanged.
use crate::{invalid, Result};
use deadlock_project::PreparationOptions;

pub const MATCH_TARGET: &str = "match_target";
pub const PRESERVE_PROPORTIONS: &str = "preserve_proportions";
pub const PROPORTIONS_POLICY: &str = "source-proportions-v1";
/// Feet on the floor choices; must equal `retarget.py FLOOR_MODES` and
/// `models.ts FLOOR_MODES`.
pub const FLOOR_MODES: [&str; 4] = ["ankles", "legs", "lift", "shins"];
/// The Feet on the floor choices a Leg joints choice in `LEGS_ON_HERO_JOINTS`
/// accepts (the others would take the legs off the hero's joints again); must
/// equal `retarget.py ON_JOINTS_FLOORS` and `models.ts ON_JOINTS_FLOORS`.
pub const ON_JOINTS_FLOORS: [&str; 2] = ["ankles", "shins"];
/// The Feet on the floor choice that shortens the shins only (hips and knees
/// stay on the hero's joints) and lets the feet turn about the model's own
/// ankles (`own_arms::add_own_ankles`). It needs a Leg joints choice in
/// `LEGS_ON_HERO_JOINTS` (Preserve source proportions).
pub const SHINS: &str = "shins";
/// Leg joints choices (Preserve source proportions only); must equal
/// `retarget.py LEG_JOINT_MODES` and `models.ts LEG_JOINT_MODES`. "pelvis" is
/// the fit as before (the default and every older project).
pub const LEG_JOINT_MODES: [&str; 5] = ["pelvis", "hips", "scaled", "scaled_joints", "joints"];
/// Leg joints choices that put the legs on the hero's joints; Feet on the floor
/// accepts only `ON_JOINTS_FLOORS` with them (`retarget.py LEGS_ON_HERO_JOINTS`).
pub const LEGS_ON_HERO_JOINTS: [&str; 2] = ["scaled_joints", "joints"];
/// The record of Put finger joints on the hero's (`rest_alignment.finger_joint_fit`);
/// must equal `retarget.py FINGER_JOINT_POLICY`.
pub const FINGER_JOINT_POLICY: &str = "finger-joint-fit-v1";
/// The record of Turn the feet toward the hero's (`rest_alignment.foot_turn`);
/// must equal `retarget.py FOOT_TURN_POLICY`.
pub const FOOT_TURN_POLICY: &str = "foot-turn-v1";
/// The share of the way each foot turns from its own toe direction to the
/// hero's; must equal `retarget.py FOOT_TURN_SHARE`.
pub const FOOT_TURN_SHARE: f64 = 2.0 / 3.0;

pub fn arm_skinning(options: &PreparationOptions) -> Result<&str> {
    match options.values.get("arm_skinning") {
        None => Ok("source"), // Existing projects keep their accepted skinning.
        Some(value) => match value.as_str() {
            Some("source") => Ok("source"),
            Some("smooth_twist") => Ok("smooth_twist"),
            _ => Err(invalid("Choose a supported Arm skinning option in Fit & review.")),
        },
    }
}

pub fn arm_joints(options: &PreparationOptions) -> Result<bool> {
    match options.values.get("fit_arm_joints") {
        None => Ok(true),
        Some(value) => value.as_bool().ok_or_else(|| invalid("Model fitting: Align arms to hero joints must be enabled or disabled.")),
    }
}

/// Bend the source fingers to the hero's resting curl (on unless turned off).
pub fn finger_curl(options: &PreparationOptions) -> Result<bool> {
    match options.values.get("fit_finger_curl") {
        None => Ok(true),
        Some(value) => value.as_bool().ok_or_else(|| invalid("Model fitting: Bend fingers like the hero must be enabled or disabled.")),
    }
}

/// Put each mapped finger joint on its hero finger joint (on unless turned
/// off). Preserve source proportions only: Match hero proportions always places
/// the joints on the hero's. Off keeps the model's own finger joints.
pub fn finger_joints(options: &PreparationOptions) -> Result<bool> {
    match options.values.get("fit_finger_joints") {
        None => Ok(true),
        Some(value) => value.as_bool().ok_or_else(|| invalid("Model fitting: Put finger joints on the hero's must be enabled or disabled.")),
    }
}

/// Whether Put finger joints on the hero's takes effect (with Preserve source
/// proportions): the choice is on AND the arms are aligned to the hero's joints,
/// the only fit that puts the hand on the hero's hand joint, AND the model's
/// own arms are off (they keep the model's own finger joints on their own
/// bones). Must equal `retarget.py finger_joints_apply`.
pub fn finger_joints_apply(options: &PreparationOptions) -> Result<bool> {
    Ok(finger_joints(options)? && arm_joints(options)? && !own_arms(options)?)
}

/// The model's own arms as chosen (`fit_own_arms`; see `own_arms`): off when
/// none was ever chosen (projects fitted before they were offered keep their
/// arms fitted to the hero); a new project gets the choice of Settings → Arms
/// for new models at its first check. Used with Preserve source proportions on
/// a model with its own skeleton, where they can be made: a conversion decides
/// with `service::own_arms_use`. The saved choice is what `check_unchanged` compares.
pub fn own_arms(options: &PreparationOptions) -> Result<bool> {
    match options.values.get("fit_own_arms") {
        None => Ok(false),
        Some(value) => value.as_bool().ok_or_else(|| invalid("Model fitting: the own-arms choice must be on or off.")),
    }
}

/// Whether the arms are put on the hero's shoulder, elbow and wrist: Align arms
/// to hero joints, which the model's own arms replace (the worker then fits
/// with the arms not aligned).
pub fn arms_on_hero_joints(options: &PreparationOptions) -> Result<bool> {
    Ok(arm_joints(options)? && !own_arms(options)?)
}

/// Turn the feet toward the hero's foot direction (on unless turned off).
/// Preserve source proportions on a rigged source only: Match hero proportions
/// and unrigged sources keep the model's own foot direction. Off keeps it too.
pub fn foot_turn(options: &PreparationOptions) -> Result<bool> {
    match options.values.get("fit_foot_turn") {
        None => Ok(true),
        Some(value) => value.as_bool().ok_or_else(|| invalid("Model fitting: Turn the feet toward the hero's must be enabled or disabled.")),
    }
}

/// Model fitting -> Feet on the floor (`retarget.py FLOOR_MODES`) as stored:
/// "ankles" when none was chosen. A conversion uses `floor_in_use`, which
/// takes Shorten the shins where it is the default.
pub fn floor(options: &PreparationOptions) -> Result<&str> {
    match options.values.get("fit_floor") {
        None => Ok(FLOOR_MODES[0]),
        Some(value) => value
            .as_str()
            .and_then(|mode| FLOOR_MODES.iter().copied().find(|known| *known == mode))
            .ok_or_else(|| invalid("Model fitting: choose a supported Feet on the floor option.")),
    }
}

/// Model fitting -> Leg joints (`retarget.py LEG_JOINT_MODES`), used with
/// Preserve source proportions only: "pelvis" keeps the fit as before.
pub fn leg_joints(options: &PreparationOptions) -> Result<&str> {
    match options.values.get("fit_leg_joints") {
        None => Ok(LEG_JOINT_MODES[0]),
        Some(value) => value
            .as_str()
            .and_then(|mode| LEG_JOINT_MODES.iter().copied().find(|known| *known == mode))
            .ok_or_else(|| invalid("Model fitting: choose a supported Leg joints option.")),
    }
}

/// Feet on the floor when none was ever chosen (no `fit_floor`): Shorten the
/// shins with Preserve source proportions and the legs on the hero's joints
/// when the model's own ankles can be added (`own_ankles`: a model with its own
/// skeleton, no tested cloth setup), because Line up the ankles would put taller
/// shoes through the floor there; Line up the ankles everywhere else. Must equal
/// `retarget.py default_floor` and `models.ts floorDefault`.
pub fn default_floor(options: &PreparationOptions, own_ankles: bool) -> &'static str {
    let preserving = options.values.get("fit_mode").and_then(|v| v.as_str()) == Some(PRESERVE_PROPORTIONS);
    let legs = options.values.get("fit_leg_joints").and_then(|v| v.as_str()).unwrap_or(LEG_JOINT_MODES[0]);
    if preserving && LEGS_ON_HERO_JOINTS.contains(&legs) && own_ankles { SHINS } else { FLOOR_MODES[0] }
}

/// The Feet on the floor way a conversion uses: the stored choice, or
/// `default_floor` when none was ever chosen.
pub fn floor_in_use(options: &PreparationOptions, own_ankles: bool) -> Result<&str> {
    match options.values.get("fit_floor") {
        None => Ok(default_floor(options, own_ankles)),
        Some(_) => floor(options),
    }
}

pub const LEG_FLOOR_REFUSED: &str = "Model fitting: Feet on the floor \u{2192} Shorten or lengthen the legs and Move the whole character up or down cannot be used with a Leg joints choice that puts the legs on the hero's joints; they would take them off the joints again. In Fit & review \u{2192} Feet, choose Line up the ankles or Shorten the shins, then prepare the model again.";
pub const SHINS_NEEDS_JOINTS: &str = "Model fitting: Feet on the floor \u{2192} Shorten the shins works only with Preserve source proportions and a Leg joints choice that puts the legs on the hero's joints. In Fit & review \u{2192} Legs, choose Hip joints, and legs on the hero's joints, or choose another Feet on the floor option, then prepare the model again.";
pub const SHINS_NEEDS_RIG: &str = "Model fitting: Feet on the floor \u{2192} Shorten the shins needs a model with its own skeleton, because the feet then turn about the model's own ankles. In Fit & review \u{2192} Feet, choose another Feet on the floor option.";
pub const SHINS_NO_FIT_FILE: &str = "Model fitting: Feet on the floor \u{2192} Shorten the shins needs the fit of the model's skeleton, which the preparation did not write. Prepare the model again.";
pub const SHINS_NO_CORRECTION: &str = "Model fitting: a corrected scene cannot be re-exported with Feet on the floor \u{2192} Shorten the shins. Prepare the model again from its source instead.";
/// Whether the conversion shortens the shins and adds the model's own ankles
/// (`SHINS`, accepted by `mode`).
pub fn shins(options: &PreparationOptions) -> Result<bool> {
    Ok(floor(options)? == SHINS)
}

/// The Model fitting way of a new preparation (and of the check and the page):
/// every choice valid and the combination one a preparation offers today.
pub fn mode(options: &PreparationOptions) -> Result<&str> {
    checked_mode(options, false)
}

/// The Model fitting way of a prepared model's choices, for the checks of its
/// receipt before Analyze and Build (`check_unchanged`, `check_policy`): as
/// `mode`, but it also takes Move the whole character up or down with the legs
/// on the hero's joints, which version 0.14.6 prepared, so such a project keeps
/// building until it is prepared again. A new preparation (and a corrected
/// scene, which runs the review and the worker's own check) does not offer it.
fn prepared_mode(options: &PreparationOptions) -> Result<&str> {
    checked_mode(options, true)
}

/// The Feet on the floor choice outside `ON_JOINTS_FLOORS` that version 0.14.6
/// prepared with the legs on the hero's joints (`prepared_mode`).
const EARLIER_ON_JOINTS_FLOOR: &str = "lift";

fn checked_mode(options: &PreparationOptions, prepared: bool) -> Result<&str> {
    arm_joints(options)?;
    finger_curl(options)?;
    finger_joints(options)?;
    foot_turn(options)?;
    let floor = floor(options)?;
    let legs = leg_joints(options)?;
    arm_skinning(options)?;
    let mode = match options.values.get("fit_mode") {
        None => MATCH_TARGET,
        Some(value) => match value.as_str() {
            Some(MATCH_TARGET) => MATCH_TARGET,
            Some(PRESERVE_PROPORTIONS) => PRESERVE_PROPORTIONS,
            _ => return Err(invalid("Choose a supported Model fitting option in Fit & review.")),
        },
    };
    // Match hero proportions ignores Leg joints, so a leftover choice never stops it
    // (the shortened shins need it, though).
    let on_joints = mode == PRESERVE_PROPORTIONS && LEGS_ON_HERO_JOINTS.contains(&legs);
    if on_joints && !ON_JOINTS_FLOORS.contains(&floor) && !(prepared && floor == EARLIER_ON_JOINTS_FLOOR) {
        return Err(invalid(LEG_FLOOR_REFUSED));
    }
    if floor == SHINS && !on_joints {
        return Err(invalid(SHINS_NEEDS_JOINTS));
    }
    // The model's own arms are a choice of Preserve source proportions: Match hero
    // proportions keeps a saved choice and does not use it.
    own_arms(options)?;
    Ok(mode)
}

pub fn check_policy(options: &PreparationOptions, policy: &str) -> Result<()> {
    let valid = match prepared_mode(options)? {
        PRESERVE_PROPORTIONS => policy == PROPORTIONS_POLICY,
        _ => [crate::service::REST_POLICY, crate::following::POLICY].contains(&policy),
    };
    if !valid {
        return Err(invalid("The prepared model does not match the Model fitting choice of this project. Open Prepare model and click Prepare model again."));
    }
    Ok(())
}

pub fn check_unchanged(previous: &PreparationOptions, current: &PreparationOptions) -> Result<()> {
    if prepared_mode(previous)? != prepared_mode(current)? || arm_skinning(previous)? != arm_skinning(current)? || floor(previous)? != floor(current)? || (prepared_mode(current)? == PRESERVE_PROPORTIONS && (arms_on_hero_joints(previous)? != arms_on_hero_joints(current)? || own_arms(previous)? != own_arms(current)? || leg_joints(previous)? != leg_joints(current)? || finger_joints_apply(previous)? != finger_joints_apply(current)? || foot_turn(previous)? != foot_turn(current)?)) {
        return Err(invalid("Model fitting changed since this model was prepared. Open Prepare model and click Prepare model again before building or exporting a corrected scene."));
    }
    Ok(())
}
