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
/// Feet on the floor → Shorten the shins on a model whose knee (or ankle)
/// joints carry no skin of their own, its leg skin hanging from helper joints
/// beside them: the worker finds a knee only from a joint with skin, so it
/// leaves such a model's shins as they are and its note says why. With this
/// switch the worker takes that joint's own fitted place instead (the rest
/// maps of joints without skin, `floor_fit` `extra`), the place the helper
/// joints beside it have. Off in this version: with it off every preparation
/// is what it was. The worker is told the switch with every conversion
/// (`blender::Request::Prepare` `knees_from_joints`, written only when on);
/// a test build turns it on here.
pub const KNEES_FROM_JOINTS: bool = false;
/// Thigh twist skinning: the hero's thighs carry two twist joints that the
/// hero's own model turns back against the thigh's twist while the leg swings,
/// and the hero's skin near the hip sits mostly on the first of them. With
/// this switch a model's thigh skin is moved the same way
/// (`arm_skinning.py thigh_weights`): near the hip most of it onto the first
/// twist joint, then onto the second, back to the thigh at the knee, only
/// where the hero has exactly two twist joints along the thigh, never on kept
/// moving-part skin or past the influence limit. It cuts collapsed triangles
/// around the hip in runs and landings; it does not change the crease at the
/// top of a jump. Off in this version: with it off every preparation is what
/// it was. The worker is told the switch with every conversion
/// (`blender::Request::Prepare` `thigh_twist`, written only when on); a test
/// build turns it on here.
pub const THIGH_TWIST: bool = false;
/// Hip helper skinning. Some models carry helper joints by each hip, hung
/// from their own pelvis, that their own rig turns with the thigh; the hero
/// has none, so the mapping folds them into the pelvis and the skin they hold
/// at the top of the thigh stays with the pelvis when the thigh rises. With
/// this on, half of such a helper's skin follows its thigh, as a helper
/// turning halfway with it would (`arm_skinning.py hip_helper_plan` and
/// `hip_helper_rows`): a joint with no children hung straight from the
/// model's pelvis, mapped to the hero's pelvis, not a kept moving part,
/// within 0.35 of a thigh's length from that thigh's joint and on that
/// thigh's side of the body's middle. Weights only: the rest shape is made
/// from the model's own weights as before. A choice of each project
/// (Fit & review → Legs → Smoother hips → Hip details, `hip_helpers`), off
/// unless chosen; the worker is told it with each conversion that is not a
/// correction (`blender::Request::Prepare` `hip_helpers`, written only when
/// on).
pub const HIP_HELPERS: &str = "fit_hip_helpers";
/// Hip blend skinning. Where a model's own skin passes from the pelvis to the
/// thigh in a narrow band at the hip, the top of the thigh stays with the
/// pelvis when the thigh rises high and the hip dents. With this on, on a
/// vertex held by the pelvis and one thigh alone, near that thigh (within
/// 0.6 of its length of its line, not below its knee) and on its side of
/// the body's middle, the thigh's share is raised to at least a
/// share read from its height above the hip joint: 0.9 at 0.45 of the
/// thigh's length below it, 0.75 at 0.2 below, 0.45 at the joint, 0.15 at
/// 0.12 above and none from 0.2 above, faded out toward the body's middle, as
/// the hero's own skin shares the hip over a wider band (`arm_skinning.py
/// hip_blend_plan` and `hip_blend_rows`). A share is never lowered, kept
/// moving parts keep their weights, and it works with or without hip helper
/// joints (with `HIP_HELPERS` chosen as well, it raises what the helpers
/// leave). Weights only: the rest shape is made from the model's own weights
/// as before. A choice of each project (`hip_blend`), off unless chosen; the
/// worker is told it with each conversion that is not a correction
/// (`blender::Request::Prepare` `hip_blend`, written only when on).
pub const HIP_BLEND: &str = "fit_hip_blend";
/// Hip push-out helpers. When a thigh rises high, the skin at the front of
/// the hip that the pelvis holds stays behind and the hip dents. With this
/// on, a model given its own arm or ankle bones also gets, per side, a helper
/// joint under the pelvis and a marker joint under the thigh, both at a point
/// on the thigh's rest line 3 in below the hip joint, and one point
/// constraint that keeps the helper on the marker; up to 0.45 of the
/// pelvis's share of the skin at the front of the hip moves to the helper
/// (in full within 20 degrees of straight ahead, none past 50; in full from
/// 4 in to 3.5 in below the hip joint, fading smoothly to none at 8 in below
/// it and at 1.5 in above it, so the area has no sharp edge; faded out
/// toward the body's middle), so the deepest part of the dent, a few inches
/// down the thigh, is carried out a little with the rising thigh without
/// the crease at the joint standing out as a lump
/// (`own_arms::add_hip_push`). The helper turns with the pelvis, so a game
/// that does not apply the constraint shows the hip exactly as without the
/// helpers. Standing at rest nothing moves. A hero whose pelvis or leg bones
/// go by other names gets no helpers. A choice of each project
/// (`hip_push`), off unless chosen.
pub const HIP_PUSH: &str = "fit_hip_push";
/// The three hip fixes of Smoother hips, each a project's own choice stored
/// under its key (`HIP_HELPERS`, `HIP_BLEND`, `HIP_PUSH`): `true` is on;
/// `false` (the page's unticked box) and absent (every project and mapping
/// preset saved before a new model started with them ticked) are off, so such
/// a project prepares exactly as before. Any other value is read as off. The
/// page ticks all three for a model new to its project (`PreparationPage.tsx
/// newHipChoice`); nothing here sets them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HipFixes {
    pub helpers: bool,
    pub blend: bool,
    pub push: bool,
}
impl HipFixes {
    pub fn any(self) -> bool {
        self.helpers || self.blend || self.push
    }
}
/// The hip fixes a project chose (`HipFixes`).
pub fn hip_fixes(options: &PreparationOptions) -> HipFixes {
    let on = |key: &str| options.values.get(key).and_then(serde_json::Value::as_bool) == Some(true);
    HipFixes { helpers: on(HIP_HELPERS), blend: on(HIP_BLEND), push: on(HIP_PUSH) }
}
/// Leg joints choices (Preserve source proportions only); must equal
/// `retarget.py LEG_JOINT_MODES` and `models.ts LEG_JOINT_MODES`. "pelvis" is
/// the fit as before (the default and every older project).
pub const LEG_JOINT_MODES: [&str; 5] = ["pelvis", "hips", "scaled", "scaled_joints", "joints"];
/// Leg joints choices that put the legs on the hero's joints; Feet on the floor
/// accepts only `ON_JOINTS_FLOORS` with them (`retarget.py LEGS_ON_HERO_JOINTS`).
pub const LEGS_ON_HERO_JOINTS: [&str; 2] = ["scaled_joints", "joints"];
/// Model fitting -> Character size: a whole percent of the automatic size (the
/// one at which the model's head joint stands as high above its ankles as the
/// hero's), used with Preserve source proportions only. Absent is 100, the
/// automatic size and every older project.
pub const CHARACTER_SIZE: &str = "fit_character_size";
/// The smallest and the largest Character size; must equal
/// `retarget.py CHARACTER_SIZE_LIMITS`.
pub const CHARACTER_SIZE_LIMITS: (u64, u64) = (80, 125);
/// The refusal of any other value; must equal `retarget.py CHARACTER_SIZE_REFUSED`.
pub const CHARACTER_SIZE_REFUSED: &str = "Model fitting: Character size must be a whole number from 80 to 125 percent.";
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

/// Model fitting -> Character size as stored (`CHARACTER_SIZE`): 100 when none
/// was ever chosen.
pub fn character_size(options: &PreparationOptions) -> Result<u32> {
    match options.values.get(CHARACTER_SIZE) {
        None => Ok(100),
        Some(value) => value
            .as_u64()
            .filter(|size| (CHARACTER_SIZE_LIMITS.0..=CHARACTER_SIZE_LIMITS.1).contains(size))
            .map(|size| size as u32)
            .ok_or_else(|| invalid(CHARACTER_SIZE_REFUSED)),
    }
}

/// The Character size a conversion uses: the stored one with Preserve source
/// proportions, 100 with Match hero proportions, whose height comes from the
/// hero's joints (a choice left from before changes nothing there). Must equal
/// `retarget.py character_size`.
pub fn character_size_in_use(options: &PreparationOptions) -> Result<u32> {
    let size = character_size(options)?;
    let preserving = options.values.get("fit_mode").and_then(|v| v.as_str()) == Some(PRESERVE_PROPORTIONS);
    Ok(if preserving { size } else { 100 })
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
/// building until it is prepared again. A new preparation does not offer it; a
/// corrected scene of such a model takes it (`correction_mode`).
fn prepared_mode(options: &PreparationOptions) -> Result<&str> {
    checked_mode(options, true)
}

/// The Model fitting way of a corrected scene's review (`service::correction_review_issues`):
/// as `prepared_mode`. A corrected scene keeps the exact bind of the model it corrects
/// and has no Feet on the floor step (`worker.py`), so the way that model was prepared
/// with is kept, not chosen again; `check_unchanged` against its receipt refuses any
/// other choice before Blender runs.
pub fn correction_mode(options: &PreparationOptions) -> Result<&str> {
    prepared_mode(options)
}

/// The Feet on the floor choice outside `ON_JOINTS_FLOORS` that version 0.14.6
/// prepared with the legs on the hero's joints (`prepared_mode`; `retarget.py`
/// `EARLIER_ON_JOINTS_FLOOR`, which the worker takes in a correction only).
pub const EARLIER_ON_JOINTS_FLOOR: &str = "lift";

/// Whether `mode` refuses these choices only because they hold
/// `EARLIER_ON_JOINTS_FLOOR` with the legs on the hero's joints, the pair
/// version 0.14.6 prepared and saved in mapping presets (`mapping_presets::restore_noted`).
pub fn earlier_on_joints_floor(options: &PreparationOptions) -> bool {
    matches!(floor(options), Ok(EARLIER_ON_JOINTS_FLOOR)) && mode(options).is_err() && prepared_mode(options).is_ok()
}

fn checked_mode(options: &PreparationOptions, prepared: bool) -> Result<&str> {
    arm_joints(options)?;
    finger_curl(options)?;
    finger_joints(options)?;
    foot_turn(options)?;
    character_size(options)?;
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
    if prepared_mode(previous)? != prepared_mode(current)? || arm_skinning(previous)? != arm_skinning(current)? || floor(previous)? != floor(current)? || hip_fixes(previous) != hip_fixes(current) || (prepared_mode(current)? == PRESERVE_PROPORTIONS && (arms_on_hero_joints(previous)? != arms_on_hero_joints(current)? || own_arms(previous)? != own_arms(current)? || leg_joints(previous)? != leg_joints(current)? || finger_joints_apply(previous)? != finger_joints_apply(current)? || foot_turn(previous)? != foot_turn(current)? || character_size(previous)? != character_size(current)?)) {
        return Err(invalid("Model fitting changed since this model was prepared. Open Prepare model and click Prepare model again before building or exporting a corrected scene."));
    }
    Ok(())
}
