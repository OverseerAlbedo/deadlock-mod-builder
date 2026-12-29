//! Own arms (Model fitting option `fit_own_arms`, Preserve source proportions
//! on a rigged source only): the model's arms keep their own shoulders and
//! lengths on added bones of their own, while every hero bone stays where the
//! game puts it (guns, gun bones, targets and attachments included).
//!
//! The plan is made once, here, at preparation, and stored beside the prepared
//! model (`own-arms.json`, its digest in the receipt's `own_arms` audit). The
//! build only writes the stored constraints into the hero's model source; it
//! never fits again, so a game update cannot silently change a prepared
//! project's arms.
//!
//! - Every hero bone from a clavicle down that carries prepared skin (and the
//!   bones between it and the clavicle) gets a twin `dmb_own_<hero name>`,
//!   parented like its hero bone (the clavicle's twin under the clavicle's hero
//!   parent), with the hero bone's model-space rest rotation and the model's
//!   own joint after the fit as its place (`animation-fit.json`). A twin no
//!   source bone is matched to keeps its hero local offset scaled by its
//!   parent's segment ratio. The skin on a twinned hero bone moves to the twin,
//!   weights unchanged.
//! - The own hand follows the hero's hand at one fixed offset in the hero hand's
//!   frame, (1 − palm ratio) × the carried point: the place of the first bone
//!   held in the hero's hand whose name says it carries something (a weapon or
//!   attach bone within reach), else the palm centre (half way to the middle
//!   finger's base), so a held thing sits in the model's own (smaller or larger)
//!   palm. The own fingers copy the hero's finger turns.
//! - The upper arm aims at an elbow point fixed in the hero forearm's frame,
//!   fitted per arm as the mean of the exact two-bone elbow (own lengths, bend
//!   on the hero elbow's side) over the hero's own animations (`HeroPoses`);
//!   the forearm aims at the hand point. Their roll comes from up points fixed
//!   on the hero's own arm bones.
//! - Two forms. `Plain`: the hand and elbow points hang directly from the hero's
//!   hand and forearm, and each up point from its hero bone. `Carried`: each of
//!   those hero bones gets a carrier under the clavicle twin that copies it
//!   (orient and point), the points hang from the carriers, and each aimed twin
//!   gets a roll bone that copies its hero bone's turn with the up point two
//!   inches out, so no added bone hangs from a hero bone whose compiled place
//!   can drift from the prepared one.
//! - Kept moving parts that hang from a twinned hero arm bone hang from its twin
//!   instead (`rehang`), at the same place, so they sit on the model's own arm
//!   and move with it; parts on a fitted gun stay on the hero's gun bones. The
//!   arm colliders of automatic motion are measured on and attached to the
//!   twins (`deadlock_cloth_authoring::body_colliders::leg_colliders_with`).
use crate::{hero_bones::by_name, invalid, Result};
use deadlock_skeleton::{export::PreparedMesh, Skeleton};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The record's policy (`own-arms.json` `policy`).
pub const POLICY: &str = "own-arms-v1";
/// The record beside the prepared model.
pub const FILE: &str = "own-arms.json";
/// The receipt's audit key (`algorithm_audits.own_arms`: policy, file digest, form).
pub const AUDIT: &str = "own_arms";
/// Added bones are named with this prefix.
pub const PREFIX: &str = "dmb_own_";
/// The hero poses the elbow points are fitted on (`HeroPoses::policy`).
pub const POSES_POLICY: &str = "own-arms-poses-v1";
/// Where in each animation the hero's arms are sampled, as shares of its length.
pub const CLIP_TIMES: [f64; 4] = [0., 0.25, 0.5, 0.75];
/// Fitted elbow points are stored to this step (inches).
pub const ELBOW_STEP: f64 = 0.01;
/// The form every new plan is made in.
pub const FORM: Form = Form::Carried;

// The refusals of the model's own arms. A conversion whose own arms cannot be
// made fits the arms to the hero instead (`Use::Instead`, `service::own_arms_use`);
// the first three are the worker's own checks of the job it is given, the
// corrected scene and the tested cloth setup stop a step.
pub const NEEDS_PRESERVE: &str = "Model fitting: the model's own arms are made with Preserve source proportions only. In Fit & review → Proportions → Model fitting, choose Preserve source proportions to keep them, or choose Arms fitted to the hero.";
pub const NEEDS_RIG: &str = "Model fitting: your model's own arms need a model with its own skeleton. In Fit & review → Proportions → Model fitting → Arms, choose Arms fitted to the hero for a model without a skeleton.";
pub const EXTREME_HERO: &str = "Model fitting: your model's own arms are not available on a hero with a long or uneven arm yet. In Fit & review → Proportions → Model fitting → Arms, choose Arms fitted to the hero for this hero.";
pub const NO_CORRECTION: &str = "Model fitting: a corrected scene cannot be re-exported while the model keeps its own arms. Prepare the model again from its source instead.";
pub const NO_POSES: &str = "Model fitting: your model's own arms need the hero's animations, and they could not be read. Check that the game is chosen in Settings, then prepare the model again.";
pub const NO_FIT_FILE: &str = "Model fitting: your model's own arms need the fit of the model's skeleton, which the preparation did not write. Prepare the model again.";
pub const OUT_OF_REACH: &str = "Model fitting: your model's own arms cannot reach the hero's hands in its animations, so the hands would stay away from the gun. Choose Arms fitted to the hero on Prepare model (Fit & review → Proportions → Model fitting → Arms) for this hero.";
pub const TESTED_CLOTH: &str = "Model fitting: your model's own arms add arm bones that a tested cloth setup was not made with, so the two cannot be used together. Choose Automatic secondary motion or Preserve original physics, or choose Arms fitted to the hero on Prepare model (Fit & review → Proportions → Model fitting → Arms) and prepare the model again.";
pub const TESTED_CLOTH_ANKLES: &str = "Model fitting: Feet on the floor → Shorten the shins adds ankle bones that a tested cloth setup was not made with, so the two cannot be used together. Choose Automatic secondary motion or Preserve original physics, or choose another Feet on the floor option on Prepare model (Fit & review → Feet) and prepare the model again.";
pub const STALE: &str ="The own arms or own ankles of this prepared model are missing or changed since it was prepared. Open Prepare model and click Prepare model again, then click Analyze project.";

/// The receipt's audit of a conversion that fitted the arms to the hero although
/// the model's own arms were chosen: `{"reason": Fallback, "detail": text or null}`.
pub const FALLBACK_AUDIT: &str = "own_arms_fallback";

/// Why a conversion fitted the arms to the hero (the earlier way) although the
/// model's own arms were chosen; the page says it in words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fallback {
    /// The model has no skeleton of its own.
    NoSkeleton,
    /// The hero has a long or uneven arm (`extreme_hero`).
    Hero,
    /// The hero's arm bones were not found (`arm_bones`).
    Bones,
    /// A tested cloth setup for this hero (it was not made with the added bones).
    Cloth,
    /// The hero's animations could not be read.
    Poses,
    /// Some of the game's files with the hero's animations could not be read at that moment, for example while the game is being updated.
    GameUnread,
    /// The own arms could not be made from the fitted model (the audit's detail says why).
    Failed,
    /// The own hands could not reach the hero's hands in its poses (`check_reach`; the detail says how far).
    Reach,
}

/// Whether a conversion makes the model's own arms (`service::own_arms_use`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// Not chosen, or not used by the conversion (Match hero proportions, a gun, a corrected scene without them).
    Off,
    On,
    /// Chosen, but the arms are fitted to the hero for this reason.
    Instead(Fallback),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    /// Points hang directly from hero bones.
    Plain,
    /// Points hang from carriers that copy hero bones.
    Carried,
}

type V = [f64; 3];
type Q = [f64; 4];
fn qmul(a: Q, b: Q) -> Q {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
fn qinv(q: Q) -> Q {
    let n = q.iter().map(|v| v * v).sum::<f64>();
    [-q[0] / n, -q[1] / n, -q[2] / n, q[3] / n]
}
fn conj(q: Q) -> Q {
    [-q[0], -q[1], -q[2], q[3]]
}
fn qnorm(q: Q) -> Q {
    let n = q.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
    q.map(|v| v / n)
}
fn qrot(q: Q, v: V) -> V {
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let t = [2. * (y * v[2] - z * v[1]), 2. * (z * v[0] - x * v[2]), 2. * (x * v[1] - y * v[0])];
    [v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn len(a: V) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn scale(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V) -> V {
    scale(a, 1. / len(a).max(1e-12))
}
/// The rotation whose columns are x, y, z (orthonormal, right-handed).
pub(crate) fn from_axes(x: V, y: V, z: V) -> Q {
    let (m00, m01, m02, m10, m11, m12, m20, m21, m22) = (x[0], y[0], z[0], x[1], y[1], z[1], x[2], y[2], z[2]);
    let tr = m00 + m11 + m22;
    let q = if tr > 0. {
        let s = (tr + 1.).sqrt() * 2.;
        [(m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s]
    } else if m00 > m11 && m00 > m22 {
        let s = (1. + m00 - m11 - m22).sqrt() * 2.;
        [0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s]
    } else if m11 > m22 {
        let s = (1. + m11 - m00 - m22).sqrt() * 2.;
        [(m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s]
    } else {
        let s = (1. + m22 - m00 - m11).sqrt() * 2.;
        [(m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s]
    };
    let n = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    q.map(|v| v / n)
}
/// The frame the game's compiled aim constraints are satisfied with at rest
/// (read from the game's own models): its y axis points at the target, its z
/// axis toward the up object (made perpendicular), x = y × z; the slave's
/// rotation is this frame times the aim offset.
pub fn aim_frame(from: V, target: V, up: V) -> Q {
    let y = unit(sub(target, from));
    let u = sub(up, from);
    let z = unit(sub(u, scale(y, dot(u, y))));
    from_axes(cross(y, z), y, z)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Constraint {
    /// "orient", "point" or "aim".
    pub kind: String,
    pub slave: String,
    pub target: String,
    /// The slave's model-space rest position and rotation (x, y, z, w).
    pub slave_position: V,
    pub slave_rotation: Q,
    /// Aim constraints only: the up object (a zero-weight second input) and the aim offset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub up: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim_offset: Option<Q>,
}
impl Constraint {
    fn plain(kind: &str, slave: String, target: String, slave_position: V, slave_rotation: Q) -> Self {
        Constraint { kind: kind.into(), slave, target, slave_position, slave_rotation, up: None, aim_offset: None }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Twin {
    pub hero: String,
    pub twin: String,
    pub parent: String,
    pub source: Option<String>,
    pub own_position: V,
    pub hero_position: V,
    pub moved_inches: f64,
}
/// One side's hand: where the own hand follows the hero's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hand {
    pub side: String,
    /// The hero bone whose place is carried in the palm, or empty for the palm centre.
    pub carried: String,
    /// That place in the hero hand's frame (inches).
    pub point: V,
    /// The own hand's offset from the hero hand in the hero hand's frame (inches).
    pub offset: V,
    /// The elbow point in the hero forearm's frame (inches).
    pub elbow: V,
    /// The wrist gap this elbow point leaves over the hero's poses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<WristGap>,
}
/// A bone the plan adds besides the twins (carriers, points, roll bones).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Added {
    pub name: String,
    pub parent: String,
    /// Local rest place and rotation under its parent.
    pub position: V,
    pub rotation: Q,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub policy: String,
    pub form: Option<Form>,
    pub twins: Vec<Twin>,
    pub palm_ratio: BTreeMap<String, f64>,
    pub hands: Vec<Hand>,
    pub added: Vec<Added>,
    pub constraints: Vec<Constraint>,
    /// The hero animations the elbow points were fitted on, and the number of poses.
    pub clips: Vec<String>,
    pub poses: usize,
    pub moved_skin_weight: f64,
    pub total_skin_weight: f64,
    pub notes: Vec<String>,
}
impl Plan {
    /// Every bone the plan adds (twins first).
    pub fn bones(&self) -> BTreeSet<String> {
        self.twins.iter().map(|t| t.twin.clone()).chain(self.added.iter().map(|a| a.name.clone())).collect()
    }
    /// The bones the plan's constraints move (their slaves).
    pub fn slaves(&self) -> BTreeSet<String> {
        self.constraints.iter().map(|c| c.slave.clone()).collect()
    }
}

/// One hero bone's model-space place and turn.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub position: V,
    pub rotation: Q,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PoseFrame {
    pub clip: String,
    /// Seconds into the animation.
    pub at: f64,
    pub bones: BTreeMap<String, Pose>,
}
/// The hero's arms in its own animations, read by the application from the
/// game's compiled clips (`deadlock_pipeline::own_arms_poses`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HeroPoses {
    pub policy: String,
    /// The standing animation additive animations are played over.
    pub stand: Option<String>,
    /// The animations sampled, in order.
    pub clips: Vec<String>,
    /// Animations that could not be read or played.
    pub skipped: Vec<String>,
    pub frames: Vec<PoseFrame>,
}

/// The hero's arm bones of one side (indices into its skeleton).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmBones {
    pub clavicle: usize,
    pub upper: usize,
    pub lower: usize,
    pub hand: usize,
    /// The middle finger's base (the palm's length), when the hero has one.
    pub middle: Option<usize>,
}

/// The hero's arm bones by the names the app gives them (`arm_upper_<s>`,
/// `arm_lower_<s>`, `hand_<s>`), found as `arm_bones` finds them: the bone of
/// that name, else the bone of its body role (`automap::hero_roles`, which also
/// reads names behind one word), else the one bone `<word>_<name>`
/// (`hero_bones::HeroBones`, the lookup of the torso rules too). Keyed by the
/// app's name; a name not found is left out. For the parts of the app that know
/// the arms by these names (the arm colliders and arm parts of automatic motion).
pub fn arm_names(skeleton: &Skeleton) -> BTreeMap<String, String> {
    let hero = crate::hero_bones::HeroBones::new(skeleton);
    let mut out = BTreeMap::new();
    for side in ["L", "R"] {
        for name in ["arm_upper", "arm_lower", "hand"] {
            let name = format!("{name}_{side}");
            if let Some(bone) = hero.name(&name) {
                out.insert(name, bone.to_string());
            }
        }
    }
    out
}

/// The hero's arm bones of one side, found by the hero's body roles (`roles`:
/// role → bone, as `automap::hero_roles` gives them): the upper arm, forearm
/// and hand of the roles `upperarm_<side>`, `forearm_<side>` and
/// `hand_<side>`; without such a role, the bone of the usual name
/// (`arm_upper_<side>`, `arm_lower_<side>`, `hand_<side>`). The clavicle and the
/// middle finger have no role: `clavicle_<side>` and `finger_middle_0_<side>`,
/// each also behind one word (`<word>_clavicle_<side>`). The upper arm must hang
/// below the clavicle.
pub fn arm_bones(skeleton: &Skeleton, roles: &BTreeMap<String, String>, side: &str) -> Result<ArmBones> {
    let find = |role: &str, name: &str| -> Result<usize> {
        roles
            .get(&format!("{role}_{side}"))
            .and_then(|bone| skeleton.names.iter().position(|n| n == bone))
            .or_else(|| by_name(skeleton, &format!("{name}_{side}")))
            .ok_or_else(|| invalid(format!("own arms: no {name}_{side}")))
    };
    let (upper, lower, hand) = (find("upperarm", "arm_upper")?, find("forearm", "arm_lower")?, find("hand", "hand")?);
    let clavicle = by_name(skeleton, &format!("clavicle_{side}")).ok_or_else(|| invalid(format!("own arms: no clavicle_{side}")))?;
    if skeleton.parents[clavicle] < 0 {
        return Err(invalid(format!("own arms: clavicle_{side} has no parent")));
    }
    let mut x = skeleton.parents[upper];
    while x >= 0 && x as usize != clavicle {
        x = skeleton.parents[x as usize];
    }
    if x < 0 {
        return Err(invalid(format!("own arms: arm_upper_{side} does not hang from clavicle_{side}")));
    }
    Ok(ArmBones { clavicle, upper, lower, hand, middle: by_name(skeleton, &format!("finger_middle_0_{side}")) })
}

/// The hero's body roles (role → bone) the own arms find the arm bones by: the
/// roles chosen in `options` (`target_roles`) completed by the usual guess
/// (`automap::hero_roles`, also for names behind one word); empty when the
/// guess fails (the usual names are used then).
pub fn hero_roles(target: &[deadlock_skeleton::transforms::PreparedBone], options: &deadlock_project::PreparationOptions) -> BTreeMap<String, String> {
    let chosen: BTreeMap<String, String> = options.values.get("target_roles").cloned().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    let bones: Vec<crate::algorithms::Bone> = target.iter().map(crate::algorithms::Bone::from).collect();
    crate::automap::hero_roles(&bones, &chosen).map(|found| found.roles).unwrap_or_default()
}

/// The hero bones the elbow fit reads in each pose: per side the clavicle's
/// parent, the bones from the clavicle down to the upper arm, the forearm and
/// the hand (`arm_bones`; a side whose bones are not found reads none).
pub fn pose_bones(skeleton: &Skeleton, roles: &BTreeMap<String, String>) -> Vec<String> {
    let mut out = BTreeSet::new();
    for side in ["L", "R"] {
        let Ok(arm) = arm_bones(skeleton, roles, side) else { continue };
        out.insert(skeleton.names[skeleton.parents[arm.clavicle] as usize].clone());
        let mut x = arm.upper as i32;
        while x >= 0 {
            out.insert(skeleton.names[x as usize].clone());
            if x as usize == arm.clavicle {
                break;
            }
            x = skeleton.parents[x as usize];
        }
        out.insert(skeleton.names[arm.lower].clone());
        out.insert(skeleton.names[arm.hand].clone());
    }
    out.into_iter().collect()
}

/// Test builds only (`own-arms-test-overrides`): a form and elbow points given
/// by the harness, to rebuild a plan made with other choices.
#[cfg(feature = "own-arms-test-overrides")]
fn overrides() -> (Option<Form>, BTreeMap<String, V>) {
    let form = match std::env::var("DMB_OWN_ARMS_TEST_FORM").as_deref() {
        Ok("plain") => Some(Form::Plain),
        Ok("carried") => Some(Form::Carried),
        _ => None,
    };
    let mut elbows = BTreeMap::new();
    for part in std::env::var("DMB_OWN_ARMS_TEST_ELBOWS").unwrap_or_default().split(';') {
        if let Some((side, v)) = part.split_once(':') {
            let n: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if n.len() == 3 {
                elbows.insert(side.trim().to_string(), [n[0], n[1], n[2]]);
            }
        }
    }
    (form, elbows)
}
#[cfg(not(feature = "own-arms-test-overrides"))]
fn overrides() -> (Option<Form>, BTreeMap<String, V>) {
    (None, BTreeMap::new())
}

fn world(sk: &Skeleton) -> Vec<(V, Q)> {
    let mut out: Vec<(V, Q)> = Vec::with_capacity(sk.names.len());
    for i in 0..sk.names.len() {
        let local = (sk.positions[i], sk.rotations[i]);
        let p = sk.parents[i];
        out.push(if p < 0 { local } else {
            let (pp, pq) = out[p as usize];
            (add(pp, qrot(pq, scale(local.0, 1.))), qmul(pq, local.1))
        });
    }
    out
}
fn mat_point(m: &Value, p: V) -> Option<V> {
    let r = |i: usize| m.get(i)?.as_array().map(|row| row.iter().filter_map(Value::as_f64).collect::<Vec<_>>());
    let (a, b, c) = (r(0)?, r(1)?, r(2)?);
    if [&a, &b, &c].iter().any(|row| row.len() < 4) {
        return None;
    }
    Some([0, 1, 2].map(|k| { let row = [&a, &b, &c][k]; row[0] * p[0] + row[1] * p[1] + row[2] * p[2] + row[3] }))
}
fn translation(m: &Value) -> Option<V> {
    let t = |i: usize| m.get(i)?.get(3)?.as_f64();
    Some([t(0)?, t(1)?, t(2)?])
}
fn rounded(v: V) -> V {
    v.map(|x| {
        let r = (x / ELBOW_STEP).round() * ELBOW_STEP;
        // Two decimals exactly as written (no binary tail beyond them).
        format!("{r:.2}").parse::<f64>().unwrap_or(r)
    })
}

/// The exact two-bone elbow for a shoulder `s`, a hand point `t`, own lengths
/// `u` (upper arm) and `f` (forearm), bent on the side of `hint`.
fn two_bone(s: V, t: V, u: f64, f: f64, hint: V) -> V {
    let d = sub(t, s);
    let l = len(d);
    let lc = l.clamp((u - f).abs() + 1e-6, u + f - 1e-6);
    let dir = unit(d);
    let a = (u * u + lc * lc - f * f) / (2. * lc);
    let h = (u * u - a * a).max(0.).sqrt();
    let pole = {
        let p = sub(hint, s);
        let along = dot(p, dir);
        unit(sub(p, scale(dir, along)))
    };
    add(s, add(scale(dir, a), scale(pole, h)))
}

/// One pose of one arm: the own shoulder (each twin copies its hero bone's turn
/// and keeps its own offset), the hand point, the hero's elbow and forearm.
struct ArmPose {
    shoulder: V,
    target: V,
    hint: V,
    forearm: (V, Q),
}
#[allow(clippy::too_many_arguments)]
fn arm_poses(side: &str, skeleton: &Skeleton, arm: ArmBones, twin_of: &BTreeMap<usize, usize>,
             own_world: &BTreeMap<usize, (V, Q)>, off: V, poses: &HeroPoses) -> Result<(Vec<ArmPose>, f64, f64)> {
    let ArmBones { clavicle: clav, upper, lower, hand, .. } = arm;
    let u = len(sub(own_world[&lower].0, own_world[&upper].0));
    let f = len(sub(own_world[&hand].0, own_world[&lower].0));
    // The chain of hero bones from the clavicle down to the upper arm.
    let mut chain = vec![];
    let mut x = upper as i32;
    while x >= 0 {
        chain.push(x as usize);
        if x as usize == clav {
            break;
        }
        x = skeleton.parents[x as usize];
    }
    chain.reverse();
    if chain.first() != Some(&clav) || skeleton.parents[clav] < 0 {
        return Err(invalid(format!("own arms: arm_upper_{side} does not hang from clavicle_{side}")));
    }
    let parent = skeleton.names[skeleton.parents[clav] as usize].clone();
    let mut out = vec![];
    for frame in &poses.frames {
        let get = |name: &str| frame.bones.get(name).map(|p| (p.position, qnorm(p.rotation)));
        let (Some(p), Some(lw), Some(hw)) = (get(&parent), get(&skeleton.names[lower]), get(&skeleton.names[hand])) else { continue };
        let mut place = p;
        let mut ok = true;
        for &k in &chain {
            let local = skeleton.positions[twin_of[&k]];
            let Some(hero) = get(&skeleton.names[k]) else { ok = false; break };
            place = (add(place.0, qrot(place.1, local)), hero.1);
        }
        if ok {
            out.push(ArmPose { shoulder: place.0, target: add(hw.0, qrot(hw.1, off)), hint: lw.0, forearm: lw });
        }
    }
    Ok((out, u, f))
}
/// The elbow point of one side in the hero forearm's frame: the mean of the
/// exact two-bone elbow over the poses, rounded to `ELBOW_STEP`.
fn fit_elbow(arms: &[ArmPose], u: f64, f: f64) -> Result<V> {
    if arms.is_empty() {
        return Err(invalid(NO_POSES));
    }
    let mut sum = [0f64; 3];
    for a in arms {
        let elbow = two_bone(a.shoulder, a.target, u, f, a.hint);
        sum = add(sum, qrot(conj(a.forearm.1), sub(elbow, a.forearm.0)));
    }
    Ok(rounded(sum.map(|x| x / arms.len() as f64)))
}
/// How far the own hand point is from the end of the own forearm in the
/// poses, with the upper arm aimed at `elbow` (+ the hand is past the forearm's
/// reach, − short of it; the gap shows at the wrist).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WristGap {
    pub poses: usize,
    /// Median and 95th percentile of the gap's size (inches).
    pub median: f64,
    pub p95: f64,
    pub largest: f64,
    /// Share of the poses with a gap over 1 and over 2 inches.
    pub over_1: f64,
    pub over_2: f64,
}
/// The largest median wrist gap the own arms are made with (inches): a hand
/// further from the end of its own forearm in half of the hero's poses would
/// hold the gun that far from the hand, so the arms are fitted to the hero instead.
pub const REACH_LIMIT_INCHES: f64 = 4.;
/// Refuses own arms whose median wrist gap is over `REACH_LIMIT_INCHES` on
/// either side; the error says both sides' medians. Hands without poses pass.
pub fn check_reach(hands: &[Hand]) -> Result<()> {
    let medians: Vec<(String, f64)> = hands.iter().filter_map(|h| h.gap.as_ref().map(|g| (if h.side == "L" { "left" } else { "right" }.to_string(), g.median))).collect();
    if medians.iter().all(|(_, m)| *m <= REACH_LIMIT_INCHES) {
        return Ok(());
    }
    let sides: Vec<String> = medians.iter().map(|(side, m)| format!("{side} {m:.1} in")).collect();
    Err(invalid(format!("{OUT_OF_REACH} Median distance from the hero's hand: {}.", sides.join(", "))))
}
/// The meshes as `apply` reads them to place the arms: the names and the bones that
/// carry skin, without the geometry.
pub fn skin_only(meshes: &[PreparedMesh]) -> Vec<PreparedMesh> {
    meshes
        .iter()
        .map(|mesh| {
            let bones: BTreeSet<&String> = mesh.weights.iter().flatten().filter(|(_, w)| *w > 0.).map(|(name, _)| name).collect();
            PreparedMesh {
                name: mesh.name.clone(),
                positions: vec![],
                normals: vec![],
                uvs: vec![],
                colors: vec![],
                tangents: vec![],
                weights: vec![bones.into_iter().map(|name| (name.clone(), 1.)).collect()],
                faces: vec![],
                extra: BTreeMap::new(),
            }
        })
        .collect()
}
/// `fit` with every rest map as at the automatic size, from its record of the
/// Character size (`worker.py sized_record`: above the hips a point's place is its
/// place here / size + offset); None without that record.
fn at_automatic_size(fit: &Value) -> Option<Value> {
    let record = fit.get("character_size")?;
    let size = record.get("percent")?.as_f64()? / 100.;
    let offset: V = serde_json::from_value(record.get("offset_inches")?.clone()).ok()?;
    let mut fit = fit.clone();
    for map in fit.get_mut("maps")?.as_object_mut()?.values_mut() {
        for (r, shift) in offset.iter().enumerate() {
            for (c, cell) in map.get_mut(r)?.as_array_mut()?.iter_mut().enumerate() {
                *cell = (cell.as_f64()? / size + if c == 3 { *shift } else { 0. }).into();
            }
        }
    }
    Some(fit)
}
/// Whether own arms that could not reach (`check_reach`) at the chosen Character
/// size would be made at the automatic size. The arguments are `apply`'s, before it ran.
pub fn reaches_at_automatic_size(mut skeleton: Skeleton, mut meshes: Vec<PreparedMesh>, fit: &Value, poses: &HeroPoses, guns: &BTreeSet<String>, anchors: &BTreeSet<String>, roles: &BTreeMap<String, String>) -> bool {
    at_automatic_size(fit).is_some_and(|fit| apply(&mut skeleton, &mut meshes, &fit, poses, guns, anchors, roles).is_ok())
}
/// Why making the own arms after Blender failed: `Reach` for `check_reach`'s
/// refusal, `Failed` for every other error.
pub fn failure_reason(error: &str) -> Fallback {
    if error.contains(OUT_OF_REACH) { Fallback::Reach } else { Fallback::Failed }
}
fn wrist_gap(arms: &[ArmPose], u: f64, f: f64, elbow: V) -> WristGap {
    let mut gaps: Vec<f64> = arms
        .iter()
        .map(|a| {
            let e = add(a.forearm.0, qrot(a.forearm.1, elbow));
            let own_elbow = add(a.shoulder, scale(unit(sub(e, a.shoulder)), u));
            (len(sub(a.target, own_elbow)) - f).abs()
        })
        .collect();
    gaps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = gaps.len();
    if n == 0 {
        return WristGap::default();
    }
    let at = |q: f64| gaps[((q * (n - 1) as f64).round() as usize).min(n - 1)];
    let share = |limit: f64| gaps.iter().filter(|g| **g > limit).count() as f64 / n as f64;
    let r = |x: f64| (x * 1000.).round() / 1000.;
    WristGap { poses: n, median: r(at(0.5)), p95: r(at(0.95)), largest: r(gaps[n - 1]), over_1: r(share(1.)), over_2: r(share(2.)) }
}
/// Adds the twins and the plan's other bones to `skeleton`, moves the arm skin
/// in `meshes` to the twins and returns the plan. `fit` is
/// `animation-fit.json`; `poses` the hero's arms in its animations; `guns`
/// the meshes of the model's own fitted guns, which keep following the hero's
/// gun bones (their skin neither makes a twin nor moves); `anchors` the hero
/// bones kept moving parts hang from (not those on a fitted gun): one inside an
/// arm gets a twin even without skin of its own, so the part can hang from it
/// (`rehang`). `roles` are the hero's body roles the arm bones are found by
/// (`arm_bones`).
pub fn apply(skeleton: &mut Skeleton, meshes: &mut [PreparedMesh], fit: &Value, poses: &HeroPoses, guns: &BTreeSet<String>, anchors: &BTreeSet<String>, roles: &BTreeMap<String, String>) -> Result<Plan> {
    let (form_override, elbow_override) = overrides();
    let form = form_override.unwrap_or(FORM);
    if poses.policy != POSES_POLICY && elbow_override.is_empty() {
        return Err(invalid(NO_POSES));
    }
    let mut plan = Plan { policy: POLICY.into(), form: Some(form), clips: poses.clips.clone(), poses: poses.frames.len(), ..Default::default() };
    let hero_count = skeleton.names.len();
    let hero_world = world(skeleton);
    let index: BTreeMap<String, usize> = skeleton.names.iter().enumerate().map(|(i, n)| (n.clone(), i)).collect();
    let hero_parents = skeleton.parents.clone();
    let children = |i: usize| -> Vec<usize> { (0..hero_count).filter(|&k| hero_parents[k] == i as i32).collect() };
    let weighted: BTreeSet<String> = meshes.iter().filter(|m| !guns.contains(&m.name)).flat_map(|m| m.weights.iter().flatten().filter(|(_, w)| *w > 0.).map(|(n, _)| n.clone())).collect();
    let maps = fit.get("maps").and_then(Value::as_object).ok_or_else(|| invalid(NO_FIT_FILE))?;
    let source = fit.get("source").and_then(Value::as_object).ok_or_else(|| invalid(NO_FIT_FILE))?;
    let mapping = fit.get("mapping").and_then(Value::as_object).ok_or_else(|| invalid(NO_FIT_FILE))?;
    let parents = fit.get("parents").and_then(Value::as_object).ok_or_else(|| invalid(NO_FIT_FILE))?;
    // Source bones matched to each hero bone, the one highest in the source hierarchy first.
    let mut matched: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (src, hero) in mapping {
        if let Some(h) = hero.as_str() {
            if maps.contains_key(src) && source.contains_key(src) {
                matched.entry(h.to_string()).or_default().push(src.clone());
            }
        }
    }
    let depth = |s: &str| {
        let mut d = 0;
        let mut x = parents.get(s).and_then(Value::as_str);
        while let Some(p) = x {
            d += 1;
            if d > 4096 {
                break;
            }
            x = parents.get(p).and_then(Value::as_str);
        }
        d
    };
    let primary = |hero: &str| -> Option<String> {
        let list = matched.get(hero)?;
        list.iter().min_by(|a, b| depth(a).cmp(&depth(b)).then(a.cmp(b))).cloned()
    };
    let own_place = |src: &str| -> Option<V> { mat_point(maps.get(src)?, translation(source.get(src)?)?) };

    let mut twin_of: BTreeMap<usize, usize> = BTreeMap::new(); // hero index -> new index
    let mut own_world: BTreeMap<usize, (V, Q)> = BTreeMap::new(); // twin's model-space rest, by hero index
    let push = |skeleton: &mut Skeleton, plan: &mut Plan, name: String, parent: usize, position: V, rotation: Q, twin: bool| -> usize {
        skeleton.names.push(name.clone());
        skeleton.parents.push(parent as i32);
        skeleton.positions.push(position);
        skeleton.rotations.push(rotation);
        skeleton.scales.push(1.);
        skeleton.flags.push(0x40);
        if !twin {
            plan.added.push(Added { name, parent: skeleton.names[parent].clone(), position, rotation });
        }
        skeleton.names.len() - 1
    };
    for side in ["L", "R"] {
        let arm = arm_bones(skeleton, roles, side)?;
        let clav = arm.clavicle;
        // The clavicle's subtree of hero bones, parents first (skeleton order);
        // kept moving-part bones hanging in it stay as they are (`rehang`).
        let mut inside = BTreeSet::from([clav]);
        for k in 0..hero_count {
            let p = skeleton.parents[k];
            if p >= 0 && inside.contains(&(p as usize)) && !skeleton.names[k].starts_with(crate::secondary_bones::PREFIX) {
                inside.insert(k);
            }
        }
        // Bones below the hand without skin are what the hand holds (gun seats,
        // attachments): they stay the hero's, whatever hangs from them.
        let below_hand = |k: usize| {
            let hand = arm.hand;
            let mut p = skeleton.parents[k];
            while p >= 0 {
                if p as usize == hand {
                    return true;
                }
                p = skeleton.parents[p as usize];
            }
            false
        };
        let mut keep: BTreeSet<usize> = inside
            .iter()
            .copied()
            .filter(|&k| weighted.contains(&skeleton.names[k]) || (anchors.contains(&skeleton.names[k]) && !below_hand(k)))
            .collect();
        for k in keep.clone() {
            let mut x = k;
            while x != clav {
                x = skeleton.parents[x] as usize;
                keep.insert(x);
            }
        }
        // Own places of matched bones first.
        let mut own_pos: BTreeMap<usize, V> = BTreeMap::new();
        for &k in &keep {
            if let Some(src) = primary(&skeleton.names[k]) {
                if let Some(p) = own_place(&src) {
                    own_pos.insert(k, p);
                }
            }
        }
        // Segment ratio of a parent: own / hero distance to its first matched child in the chain.
        let ratio = |y: usize, own_pos: &BTreeMap<usize, V>| -> f64 {
            let Some(&py) = own_pos.get(&y) else { return 1. };
            for c in children(y) {
                if let (true, Some(&pc)) = (keep.contains(&c), own_pos.get(&c)) {
                    let hero = len(sub(hero_world[c].0, hero_world[y].0));
                    if hero > 1e-6 {
                        return len(sub(pc, py)) / hero;
                    }
                }
            }
            1.
        };
        for &k in &keep {
            let name = skeleton.names[k].clone();
            let hero_rot = hero_world[k].1;
            let parent_hero = skeleton.parents[k] as usize;
            let (parent_index, parent_world, parent_name) = if k == clav {
                (parent_hero, hero_world[parent_hero], skeleton.names[parent_hero].clone())
            } else {
                let t = twin_of[&parent_hero];
                (t, own_world[&parent_hero], format!("{PREFIX}{}", skeleton.names[parent_hero]))
            };
            let src = primary(&name);
            let position = match own_pos.get(&k) {
                Some(&p) => p,
                None => {
                    let k_ratio = if k == clav { 1. } else { ratio(parent_hero, &own_pos) };
                    let p = add(parent_world.0, qrot(parent_world.1, scale(skeleton.positions[k], k_ratio)));
                    own_pos.insert(k, p);
                    p
                }
            };
            let local_rot = qmul(qinv(parent_world.1), hero_rot);
            let local_pos = qrot(qinv(parent_world.1), sub(position, parent_world.0));
            let new = push(skeleton, &mut plan, format!("{PREFIX}{name}"), parent_index, local_pos, local_rot, true);
            twin_of.insert(k, new);
            own_world.insert(k, (position, hero_rot));
            plan.twins.push(Twin {
                hero: name.clone(),
                twin: format!("{PREFIX}{name}"),
                parent: parent_name,
                source: src,
                own_position: position,
                hero_position: hero_world[k].0,
                moved_inches: len(sub(position, hero_world[k].0)),
            });
            plan.constraints.push(Constraint::plain("orient", format!("{PREFIX}{name}"), name.clone(), position, hero_rot));
        }
        let mut side_start = plan.constraints.len() - keep.len();
        let (hand, upper, lower) = (arm.hand, arm.upper, arm.lower);
        for k in [upper, lower, hand] {
            if !twin_of.contains_key(&k) {
                return Err(invalid(format!("own arms: {} carries none of the model's skin", skeleton.names[k])));
            }
        }
        let palm = arm.middle;
        let palm_ratio = match palm.and_then(|f| own_pos.get(&f).map(|&p| (f, p))) {
            Some((f, p)) => len(sub(p, own_world[&hand].0)) / len(sub(hero_world[f].0, hero_world[hand].0)),
            None => {
                plan.notes.push(format!("palm ratio {side}: no matched middle finger, 1 used"));
                1.
            }
        };
        plan.palm_ratio.insert(side.into(), palm_ratio);
        // The carried point: the first bone held in the hero's hand (closer to it
        // than twice the hero's palm length, so not a target the hero parks far
        // away), not twinned and not an end marker, whose name says it carries
        // something.
        let reach = palm.map_or(f64::INFINITY, |f| 2. * len(sub(hero_world[f].0, hero_world[hand].0)));
        let mut carried: Option<(String, V)> = None;
        for c in children(hand) {
            let name = skeleton.names[c].clone();
            if twin_of.contains_key(&c) || name.contains("_end") || name.starts_with(crate::secondary_bones::PREFIX) {
                continue;
            }
            if len(skeleton.positions[c]) > reach {
                plan.notes.push(format!("{name}: {:.2} in from hand_{side}, beyond {reach:.2}: not carried", len(skeleton.positions[c])));
                continue;
            }
            let lower_name = name.to_lowercase();
            if carried.is_none() && (lower_name.contains("weapon") || lower_name.contains("attach")) {
                carried = Some((name, skeleton.positions[c]));
            }
        }
        let (o, from, carried_name) = match carried {
            Some((name, local)) => (local, format!("the gun seat of {name}"), name),
            None => {
                let mid = palm.ok_or_else(|| invalid(format!("own arms: no finger_middle_0_{side}")))?;
                let (hp, hq) = hero_world[hand];
                (scale(qrot(qinv(hq), sub(hero_world[mid].0, hp)), 0.5), "the palm centre".to_string(), String::new())
            }
        };
        let off = scale(o, 1. - palm_ratio);
        plan.notes.push(format!("hands follow {side}: hand target {:.2} in from hand_{side} ({from} at {:.2} in x (1 - palm ratio {palm_ratio:.3}))", len(off), len(o)));
        let (arms, u, f) = arm_poses(side, skeleton, arm, &twin_of, &own_world, off, poses)?;
        let elbow = match elbow_override.get(side) {
            Some(&e) => e,
            None => fit_elbow(&arms, u, f)?,
        };
        let gap = (!arms.is_empty()).then(|| wrist_gap(&arms, u, f, elbow));
        plan.hands.push(Hand { side: side.into(), carried: carried_name, point: o, offset: off, elbow, gap });
        let under = |k: usize, a: usize| {
            let mut p = hero_parents[k];
            while p >= 0 {
                if p as usize == a {
                    return true;
                }
                p = hero_parents[p as usize];
            }
            false
        };
        // CARRIERS: a carrier per hero bone the points hang from, hung from the
        // clavicle twin, copies that hero bone's place and turn (orient and point,
        // listed right after the clavicle twin's own rule).
        let mut carrier_of: BTreeMap<usize, usize> = BTreeMap::new();
        if form == Form::Carried {
            let (cp, cq) = own_world[&clav];
            let mut wanted = vec![hand, lower];
            for c in &plan.constraints[side_start..] {
                let k = index[&c.target];
                if k == upper || k == lower || (under(k, upper) && !under(k, hand) && k != hand) {
                    wanted.push(k);
                }
            }
            wanted.sort();
            wanted.dedup();
            let mut rules = vec![];
            for k in wanted {
                let name = format!("{PREFIX}hf_at_{}", skeleton.names[k]);
                let (hp, hq) = hero_world[k];
                let at = push(skeleton, &mut plan, name.clone(), twin_of[&clav], qrot(qinv(cq), sub(hp, cp)), qmul(qinv(cq), hq), false);
                carrier_of.insert(k, at);
                rules.push(Constraint::plain("orient", name.clone(), skeleton.names[k].clone(), hp, hq));
                rules.push(Constraint::plain("point", name, skeleton.names[k].clone(), hp, hq));
            }
            let n = rules.len();
            plan.constraints.splice(side_start + 1..side_start + 1, rules);
            side_start += n + 1; // past the clavicle twin and the carriers: neither is aimed
        }
        let helper = |skeleton: &mut Skeleton, plan: &mut Plan, name: String, parent: usize, local: V| {
            push(skeleton, plan, name, *carrier_of.get(&parent).unwrap_or(&parent), local, [0., 0., 0., 1.], false);
            let (pp, pq) = hero_world[parent];
            add(pp, qrot(pq, local))
        };
        let hand_target = format!("{PREFIX}hf_hand_{side}");
        helper(skeleton, &mut plan, hand_target.clone(), hand, off);
        let elbow_target = format!("{PREFIX}hf_elbow_{side}");
        helper(skeleton, &mut plan, elbow_target.clone(), lower, elbow);
        let (own_elbow, own_hand) = (own_world[&lower].0, own_world[&hand].0);
        let mut roll_rules: Vec<(String, Constraint)> = vec![];
        let mut aimed: Vec<(usize, Constraint)> = vec![];
        let rules: Vec<(usize, Constraint)> = plan.constraints.iter().cloned().enumerate().skip(side_start).collect();
        for (at, c) in rules {
            let k = index[&c.target];
            let segment = if k == upper || (under(k, upper) && k != lower && !under(k, lower)) {
                Some((elbow_target.clone(), own_elbow))
            } else if k == lower || (under(k, lower) && k != hand && !under(k, hand)) {
                Some((hand_target.clone(), own_hand))
            } else {
                None
            };
            let Some((target, toward)) = segment else { continue };
            let (p_s, q_s) = (c.slave_position, c.slave_rotation);
            let dir = sub(toward, p_s);
            let axis_l = unit(qrot(qinv(q_s), dir));
            let pick = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]
                .into_iter()
                .min_by(|a: &V, b: &V| dot(*a, axis_l).abs().partial_cmp(&dot(*b, axis_l).abs()).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap_or([1., 0., 0.]);
            let up_l = unit(sub(pick, scale(axis_l, dot(pick, axis_l))));
            let up_name = format!("{PREFIX}hf_up_{}", c.target);
            let up_rest = if form == Form::Plain {
                // the twin's rest rotation is its hero bone's, so the up point sits the same way in both
                helper(skeleton, &mut plan, up_name.clone(), k, scale(up_l, 100.))
            } else {
                // ROLL BONE: hangs where the twin hangs (same parent, same rest), takes the hero bone's
                // turn (orient, listed right before the twin's aim); the up point 2 in out from it, so the
                // direction is the hero bone's own however far the twin sits from the hero bone.
                let twin = twin_of[&k];
                let roll = format!("{PREFIX}hf_roll_{}", c.target);
                let (parent, lp, lq) = (skeleton.parents[twin] as usize, skeleton.positions[twin], skeleton.rotations[twin]);
                let roll_index = push(skeleton, &mut plan, roll.clone(), parent, lp, lq, false);
                push(skeleton, &mut plan, up_name.clone(), roll_index, scale(up_l, 2.), [0., 0., 0., 1.], false);
                roll_rules.push((c.slave.clone(), Constraint::plain("orient", roll, c.target.clone(), p_s, q_s)));
                add(p_s, qrot(q_s, scale(up_l, 2.)))
            };
            let frame = aim_frame(p_s, add(p_s, dir), up_rest);
            let mut aim = c.clone();
            aim.kind = "aim".into();
            aim.target = target;
            aim.up = Some(up_name);
            aim.aim_offset = Some(qmul(qinv(frame), q_s));
            aimed.push((at, aim));
        }
        for (at, aim) in aimed {
            plan.constraints[at] = aim;
        }
        // each roll bone's rule right before the aim that uses it
        for (slave, rule) in roll_rules {
            let at = plan.constraints[side_start..]
                .iter()
                .position(|c| c.slave == slave)
                .map(|i| side_start + i)
                .ok_or_else(|| invalid("own arms: aim rule lost"))?;
            plan.constraints.insert(at, rule);
        }
        // right after the hand's own orient constraint, before the fingers hanging from the hand
        let at = plan.constraints[side_start..]
            .iter()
            .position(|c| c.slave == format!("{PREFIX}hand_{side}"))
            .map_or(plan.constraints.len(), |i| side_start + i + 1);
        plan.constraints.insert(at, Constraint::plain("point", format!("{PREFIX}hand_{side}"), hand_target, own_hand, hero_world[hand].1));
    }
    check_reach(&plan.hands)?;
    // The skin of twinned hero bones moves to the twins.
    let renamed: BTreeMap<String, String> = twin_of.keys().map(|&k| (skeleton.names[k].clone(), format!("{PREFIX}{}", skeleton.names[k]))).collect();
    for mesh in meshes.iter_mut().filter(|m| !guns.contains(&m.name)) {
        for vertex in mesh.weights.iter_mut() {
            for (name, w) in vertex.iter_mut() {
                plan.total_skin_weight += *w;
                if let Some(new) = renamed.get(name) {
                    plan.moved_skin_weight += *w;
                    *name = new.clone();
                }
            }
        }
    }
    let left: f64 = meshes.iter().filter(|m| !guns.contains(&m.name)).flat_map(|m| m.weights.iter().flatten()).filter(|(n, _)| renamed.contains_key(n)).map(|(_, w)| w).sum();
    if left > 0. {
        return Err(invalid("own arms: skin left on twinned hero bones"));
    }
    Ok(plan)
}

/// The limits of a hero with extreme proportions; must equal `retarget.py
/// LONG_ARM, ARM_ASYMMETRY, SHORT_LEGS`.
pub const EXTREME_LIMITS: (f64, f64, f64) = (1.05, 0.10, 1.45);
/// Whether the hero has an arm far outside ordinary humans (a long or uneven
/// arm), as `retarget.py hero_extremes` decides it from the hero's joints
/// (`target`) and its body roles (role → bone), so the model's own arms are
/// known before Blender runs not to be made for it. Short legs do not count:
/// with the own arms such a hero is fitted as an ordinary one and the model
/// keeps its own lengths (`retarget.py proportion_maps own_arms`). False when a
/// role is missing (the worker then decides, with the same refusal).
pub fn extreme_hero(target: &[deadlock_skeleton::transforms::PreparedBone], roles: &BTreeMap<String, String>) -> bool {
    let at: BTreeMap<&str, V> = target.iter().map(|b| (b.name.as_str(), b.position)).collect();
    let p = |role: &str| roles.get(role).and_then(|name| at.get(name.as_str()).copied());
    let length = |a: &str, b: &str| -> Option<f64> { Some(len(sub(p(a)?, p(b)?))) };
    let measure = || -> Option<bool> {
        let torso = length("pelvis", "head")?;
        if torso < 1e-6 {
            return None;
        }
        let arm = |s: &str| -> Option<f64> { Some((length(&format!("upperarm_{s}"), &format!("forearm_{s}"))? + length(&format!("forearm_{s}"), &format!("hand_{s}"))?) / torso) };
        let leg = |s: &str| -> Option<f64> { Some(length(&format!("thigh_{s}"), &format!("shin_{s}"))? + length(&format!("shin_{s}"), &format!("foot_{s}"))?) };
        let (left, right) = (arm("L")?, arm("R")?);
        // The legs are measured as the worker measures them (every role needed), not judged.
        let _legs = (leg("L")? + leg("R")?) / (2. * torso);
        let (long_arm, asymmetry, _) = EXTREME_LIMITS;
        Some(left.max(right) > long_arm || (left - right).abs() / left.min(right).max(1e-6) > asymmetry)
    };
    measure().unwrap_or(false)
}

/// The hero bones the plan twins, by name: the arm bones whose skin moved.
pub fn twinned(plan: &Plan) -> BTreeSet<String> {
    plan.twins.iter().map(|t| t.hero.clone()).collect()
}

/// An empty plan for a model prepared without its own arms that gets its own
/// ankles (`add_own_ankles`): no form, no hands.
pub fn ankles_only() -> Plan {
    Plan { policy: POLICY.into(), ..Default::default() }
}

/// The model's own ankles (Feet on the floor → Shorten the shins,
/// `fitting::SHINS`): the shins were shortened so the soles stand on the
/// floor, and the feet moved up with them, so the model's ankle no longer sits
/// on the hero's ankle joint. Per side, a twin of `ankle_<side>` hangs from the
/// hero's `leg_lower_<side>` at the model's own ankle after the fit (the fit
/// file's place of the source bone matched to the ankle), and the bones below
/// the ankle that carry skin or a kept moving part are twinned at the same
/// shift; each twin takes its hero bone's turn (orient), so the foot turns
/// about the model's own ankle while the shin and the clips stay the hero's.
/// The skin on the twinned hero bones moves to the twins, weights unchanged.
/// Added to `plan` after anything already in it (the own arms).
pub fn add_own_ankles(skeleton: &mut Skeleton, meshes: &mut [PreparedMesh], fit: &Value, guns: &BTreeSet<String>, anchors: &BTreeSet<String>, plan: &mut Plan) -> Result<()> {
    let no_fit = || invalid(crate::fitting::SHINS_NO_FIT_FILE);
    let maps = fit.get("maps").and_then(Value::as_object).ok_or_else(no_fit)?;
    let source = fit.get("source").and_then(Value::as_object).ok_or_else(no_fit)?;
    let mapping = fit.get("mapping").and_then(Value::as_object).ok_or_else(no_fit)?;
    let parents = fit.get("parents").and_then(Value::as_object).ok_or_else(no_fit)?;
    // The source bone matched to a hero bone that sits highest in the source hierarchy (as `apply`).
    let depth = |s: &str| {
        let mut d = 0;
        let mut x = parents.get(s).and_then(Value::as_str);
        while let Some(p) = x {
            d += 1;
            if d > 4096 {
                break;
            }
            x = parents.get(p).and_then(Value::as_str);
        }
        d
    };
    let primary = |hero: &str| -> Option<String> {
        mapping
            .iter()
            .filter(|(src, h)| h.as_str() == Some(hero) && maps.contains_key(*src) && source.contains_key(*src))
            .map(|(src, _)| src.clone())
            .min_by(|a, b| depth(a).cmp(&depth(b)).then(a.cmp(b)))
    };
    let own_place = |src: &str| -> Option<V> { mat_point(maps.get(src)?, translation(source.get(src)?)?) };
    let hero_count = skeleton.names.len();
    let hero_world = world(skeleton);
    let index: BTreeMap<String, usize> = skeleton.names.iter().enumerate().map(|(i, n)| (n.clone(), i)).collect();
    let weighted: BTreeSet<String> = meshes.iter().filter(|m| !guns.contains(&m.name)).flat_map(|m| m.weights.iter().flatten().filter(|(_, w)| *w > 0.).map(|(n, _)| n.clone())).collect();
    let mut sides = vec![];
    for side in ["L", "R"] {
        let ankle_name = format!("ankle_{side}");
        let (Some(&ankle), Some(&lower)) = (index.get(&ankle_name), index.get(&format!("leg_lower_{side}"))) else {
            return Err(invalid(format!("own ankles: the hero has no {ankle_name} under leg_lower_{side}")));
        };
        if skeleton.parents[ankle] != lower as i32 {
            return Err(invalid(format!("own ankles: {ankle_name} does not hang from leg_lower_{side}")));
        }
        let src = primary(&ankle_name).ok_or_else(|| invalid(format!("own ankles: no bone of the model is matched to {ankle_name}")))?;
        let own = own_place(&src).ok_or_else(no_fit)?;
        sides.push((side, ankle, lower, src, own));
    }
    let mut twin_of: BTreeMap<usize, usize> = BTreeMap::new();
    let mut own_world: BTreeMap<usize, (V, Q)> = BTreeMap::new();
    for (side, ankle, lower, src, own) in sides {
        let shift = sub(own, hero_world[ankle].0);
        // The ankle's subtree of hero bones; kept moving-part bones in it stay as they are (`rehang`).
        let mut inside = BTreeSet::from([ankle]);
        for k in 0..hero_count {
            let p = skeleton.parents[k];
            if p >= 0 && inside.contains(&(p as usize)) && !skeleton.names[k].starts_with(crate::secondary_bones::PREFIX) {
                inside.insert(k);
            }
        }
        let mut keep: BTreeSet<usize> = inside.iter().copied().filter(|&k| weighted.contains(&skeleton.names[k]) || anchors.contains(&skeleton.names[k])).collect();
        for k in keep.clone() {
            let mut x = k;
            while x != ankle {
                x = skeleton.parents[x] as usize;
                keep.insert(x);
            }
        }
        keep.insert(ankle);
        for &k in &keep {
            let name = skeleton.names[k].clone();
            let (hero_pos, hero_rot) = hero_world[k];
            let position = add(hero_pos, shift);
            let (parent_index, parent_world, parent_name) = if k == ankle {
                (lower, hero_world[lower], skeleton.names[lower].clone())
            } else {
                let p = skeleton.parents[k] as usize;
                (twin_of[&p], own_world[&p], format!("{PREFIX}{}", skeleton.names[p]))
            };
            let twin = format!("{PREFIX}{name}");
            skeleton.names.push(twin.clone());
            skeleton.parents.push(parent_index as i32);
            skeleton.positions.push(qrot(qinv(parent_world.1), sub(position, parent_world.0)));
            skeleton.rotations.push(qmul(qinv(parent_world.1), hero_rot));
            skeleton.scales.push(1.);
            skeleton.flags.push(0x40);
            twin_of.insert(k, skeleton.names.len() - 1);
            own_world.insert(k, (position, hero_rot));
            let matched = if k == ankle { Some(src.clone()) } else { primary(&name) };
            plan.twins.push(Twin { hero: name.clone(), twin: twin.clone(), parent: parent_name, source: matched, own_position: position, hero_position: hero_pos, moved_inches: len(shift) });
            plan.constraints.push(Constraint::plain("orient", twin, name, position, hero_rot));
        }
        plan.notes.push(format!("own ankle {side}: the foot turns about the model's ankle, {:.2} in from ankle_{side}", len(shift)));
    }
    // The skin of the twinned hero bones moves to the twins (the own arms, when
    // made first, already counted every weight).
    let count_all = plan.total_skin_weight == 0.;
    let renamed: BTreeMap<String, String> = twin_of.keys().map(|&k| (skeleton.names[k].clone(), format!("{PREFIX}{}", skeleton.names[k]))).collect();
    for mesh in meshes.iter_mut().filter(|m| !guns.contains(&m.name)) {
        for vertex in mesh.weights.iter_mut() {
            for (name, w) in vertex.iter_mut() {
                if count_all {
                    plan.total_skin_weight += *w;
                }
                if let Some(new) = renamed.get(name) {
                    plan.moved_skin_weight += *w;
                    *name = new.clone();
                }
            }
        }
    }
    Ok(())
}

/// How far down the thigh's rest line, in inches, the push-out helper and its
/// marker sit (`add_hip_push`). The skin on the helper moves out by about
/// its share times this depth times the thigh's turn, so a deeper helper
/// pushes the crease at the front of the hip out into a lump.
pub const HIP_PUSH_DEPTH: f64 = 3.;
/// The share of the pelvis's skin weight that moves to the push-out helper
/// where the skin area is in full (`add_hip_push`).
pub const HIP_PUSH_SHARE: f64 = 0.45;

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// The share of a vertex's pelvis weight that moves to one side's push-out
/// helper, from its place against that hip joint: `up` inches above it,
/// `ahead` inches in front of it, `out` inches out from it toward that side
/// (negative toward the body's middle), `off_line` inches from the thigh's
/// rest line.
pub fn hip_push_share(up: f64, ahead: f64, out: f64, off_line: f64) -> f64 {
    if !(up > -9. && up < 12. && off_line < 9. && out > -4.) {
        return 0.;
    }
    let turn = ahead.atan2(out).to_degrees();
    let around = 1. - smooth(((turn - 90.).abs() - 20.) / 30.);
    // In full from 4 in to 3.5 in below the joint, where the dent is deepest,
    // fading smoothly to none at 8 in below it and at 1.5 in above it: no
    // sharp edge along the thigh, and the crease at the joint keeps most of
    // its pelvis weight.
    let height = smooth((up + 8.) / 4.) * (1. - smooth((up + 3.5) / 5.));
    let middle = smooth((out + 3.5) / 2.);
    HIP_PUSH_SHARE * around * height * middle
}

/// Push-out helpers at the front of each hip (`fitting::HIP_PUSH`): per side
/// a helper `dmb_own_hip_push_<side>` under the pelvis (turned as the pelvis)
/// and a marker `dmb_own_hip_push_at_<side>` under `leg_upper_<side>`, both at
/// the point `HIP_PUSH_DEPTH` in down the thigh's rest line, and a point
/// constraint that keeps the helper on the marker, so the helper moves out
/// with the rising thigh while it turns with the pelvis. The share
/// `hip_push_share` of the pelvis's weight on the body skin at the front of
/// the hip moves to the helper (both sides' shares are of the row's own pelvis
/// weight, so close hips get mirror rows); a row that then holds more than
/// `limit` bones drops its smallest weights and keeps its total, and a row
/// that would drop a helper keeps its own weights instead. Rest places do not
/// move. A hero without a bone named `pelvis`, `ankle_L`, `ball_L`,
/// `leg_upper_<side>` or `leg_lower_<side>` gets no helpers and its skin is
/// left as it was (a note says which bone). Added to `plan` after anything
/// already in it. Returns whether the helpers were added.
pub fn add_hip_push(skeleton: &mut Skeleton, meshes: &mut [PreparedMesh], guns: &BTreeSet<String>, limit: usize, plan: &mut Plan) -> Result<HipPush> {
    let mut found = BTreeMap::new();
    for name in ["pelvis", "ankle_L", "ball_L", "leg_upper_L", "leg_lower_L", "leg_upper_R", "leg_lower_R"] {
        let Some(i) = skeleton.names.iter().position(|b| b == name) else {
            plan.notes.push(format!("hip push: the hero has no {name}, so no helpers are added"));
            return Ok(HipPush::NoHeroBone);
        };
        found.insert(name, i);
    }
    let pelvis = found["pelvis"];
    let (ankle, ball) = (found["ankle_L"], found["ball_L"]);
    let legs: Vec<(&str, usize, usize)> = ["L", "R"].into_iter().map(|side| (side, found[format!("leg_upper_{side}").as_str()], found[format!("leg_lower_{side}").as_str()])).collect();
    let places = world(skeleton);
    let up = [0., 0., 1.];
    let across = sub(places[legs[0].1].0, places[legs[1].1].0);
    let side_axis = unit([across[0], across[1], 0.]);
    let mut ahead_axis = cross(up, side_axis);
    if dot(sub(places[ball].0, places[ankle].0), ahead_axis) < 0. {
        ahead_axis = scale(ahead_axis, -1.);
    }
    let (pelvis_place, pelvis_turn) = places[pelvis];
    let mut sides = vec![];
    for (side, thigh, knee) in legs {
        let (hip, thigh_turn) = places[thigh];
        let line = unit(sub(places[knee].0, hip));
        let at = add(hip, scale(line, HIP_PUSH_DEPTH));
        let (helper, marker) = (format!("{PREFIX}hip_push_{side}"), format!("{PREFIX}hip_push_at_{side}"));
        for (name, parent, (parent_place, parent_turn)) in [(&helper, pelvis, (pelvis_place, pelvis_turn)), (&marker, thigh, (hip, thigh_turn))] {
            let position = qrot(qinv(parent_turn), sub(at, parent_place));
            plan.added.push(Added { name: name.clone(), parent: skeleton.names[parent].clone(), position, rotation: [0., 0., 0., 1.] });
            skeleton.names.push(name.clone());
            skeleton.parents.push(parent as i32);
            skeleton.positions.push(position);
            skeleton.rotations.push([0., 0., 0., 1.]);
            skeleton.scales.push(1.);
            skeleton.flags.push(0x40);
        }
        plan.constraints.push(Constraint::plain("point", helper.clone(), marker, at, pelvis_turn));
        sides.push((side, hip, line, if side == "L" { 1. } else { -1. }, helper));
    }
    let mut moved = BTreeMap::<&str, (usize, f64)>::new();
    let mut trimmed = 0;
    for mesh in meshes.iter_mut().filter(|m| !guns.contains(&m.name)) {
        for (row, point) in mesh.weights.iter_mut().zip(&mesh.positions) {
            let total: f64 = row.iter().map(|(_, w)| *w).sum();
            // Body skin only: at least 0.9 of the row on hero bones (or their own twins).
            let body: f64 = row.iter().filter(|(n, _)| !n.starts_with("dmb_") || n.starts_with(PREFIX)).map(|(_, w)| *w).sum();
            if total <= 0. || body < 0.9 * total {
                continue;
            }
            let Some(at) = row.iter().position(|(n, _)| n == "pelvis") else { continue };
            let own = row.clone();
            let mut gave = vec![];
            for (side, hip, line, sign, helper) in &sides {
                let rel = sub(*point, *hip);
                let along = dot(rel, *line);
                let share = hip_push_share(dot(rel, up), dot(rel, ahead_axis), sign * dot(rel, side_axis), len(sub(rel, scale(*line, along))));
                let weight = own[at].1 * share;
                if weight <= 1e-9 {
                    continue;
                }
                row[at].1 -= weight;
                row.push((helper.clone(), weight));
                gave.push((*side, helper));
            }
            if gave.is_empty() {
                continue;
            }
            if row.len() > limit {
                let total: f64 = row.iter().map(|(_, w)| *w).sum();
                row.sort_by(|a, b| b.1.total_cmp(&a.1));
                row.truncate(limit);
                if gave.iter().any(|(_, helper)| !row.iter().any(|(n, _)| n == *helper)) {
                    // The helper would go: the pelvis's share would only be spread over the other bones.
                    *row = own;
                    continue;
                }
                let kept: f64 = row.iter().map(|(_, w)| *w).sum();
                if kept > 0. {
                    row.iter_mut().for_each(|(_, w)| *w *= total / kept);
                }
                trimmed += 1;
            }
            for (side, helper) in gave {
                let m = moved.entry(side).or_default();
                m.0 += 1;
                m.1 += row.iter().filter(|(n, _)| n == helper).map(|(_, w)| *w).sum::<f64>();
            }
        }
    }
    for (side, (vertices, weight)) in moved {
        plan.notes.push(format!("hip push {side}: {vertices} vertices give {weight:.1} of pelvis weight to the helper"));
    }
    if trimmed > 0 {
        plan.notes.push(format!("hip push: {trimmed} vertices dropped their smallest weights to stay within {limit} bones"));
    }
    Ok(HipPush::Added)
}

/// What `add_hip_push` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HipPush {
    /// The helpers, their markers and constraints were added.
    Added,
    /// The hero has no bone named as the helpers need: nothing was added.
    NoHeroBone,
}

/// One kept moving part that hangs from a twin instead of its hero arm bone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rehung {
    /// The part's root bone (its prepared name).
    pub root: String,
    /// The hero bone it hung from, and the twin it hangs from now.
    pub hero: String,
    pub twin: String,
}

/// Kept moving parts whose root hangs from a hero bone the plan twins (`parts`:
/// prepared root name and hero anchor) hang from that bone's twin instead, at
/// the same model-space place and turn, so they sit on the model's own arm and
/// follow it. Their bones then come last in the skeleton (parents first), in
/// their own order; nothing else moves. Without such a part the skeleton is
/// left exactly as it is.
pub fn rehang(skeleton: &mut Skeleton, plan: &Plan, parts: &[(String, String)]) -> Result<Vec<Rehung>> {
    let twins: BTreeMap<&str, &str> = plan.twins.iter().map(|t| (t.hero.as_str(), t.twin.as_str())).collect();
    let index: BTreeMap<String, usize> = skeleton.names.iter().enumerate().map(|(i, n)| (n.clone(), i)).collect();
    let state = deadlock_skeleton::transforms::bind_state(skeleton).map_err(|e| invalid(e.to_string()))?;
    let bind = |s: &Skeleton| -> Result<BTreeMap<String, deadlock_skeleton::transforms::Matrix4>> {
        let state = deadlock_skeleton::transforms::bind_state(s).map_err(|e| invalid(e.to_string()))?;
        Ok(s.names.iter().cloned().zip(state.world).collect())
    };
    let before = bind(skeleton)?;
    let mut out = vec![];
    for (root, hero) in parts {
        let Some(&twin) = twins.get(hero.as_str()) else { continue };
        let at = |name: &str| index.get(name).copied().ok_or_else(|| invalid(format!("own arms: no {name}")));
        let (r, h, t) = (at(root)?, at(hero)?, at(twin)?);
        if skeleton.parents[r] != h as i32 {
            return Err(invalid(format!("own arms: {root} does not hang from {hero}")));
        }
        // The root's model-space matrix in the twin's frame (scale included).
        let m = (0..4).map(|i| (0..4).map(|j| (0..4).map(|k| state.inverse[t][i][k] * state.world[r][k][j]).sum::<f64>()).collect::<Vec<_>>()).collect::<Vec<_>>();
        let size = ((0..3).map(|c| (0..3).map(|row| m[row][c] * m[row][c]).sum::<f64>()).sum::<f64>() / 3.).sqrt();
        let column = |c: usize| -> V { [m[0][c] / size, m[1][c] / size, m[2][c] / size] };
        skeleton.parents[r] = t as i32;
        skeleton.positions[r] = [m[0][3], m[1][3], m[2][3]];
        skeleton.rotations[r] = from_axes(column(0), column(1), column(2));
        skeleton.scales[r] = size;
        out.push(Rehung { root: root.clone(), hero: hero.clone(), twin: twin.to_string() });
    }
    if out.is_empty() {
        return Ok(out);
    }
    // The moved parts' bones (each root and everything below it), last.
    let n = skeleton.names.len();
    let mut moved = vec![false; n];
    for part in &out {
        moved[index[&part.root]] = true;
    }
    for i in 0..n {
        let mut p = skeleton.parents[i];
        let mut steps = 0;
        while p >= 0 && !moved[i] && steps <= n {
            if moved[p as usize] {
                moved[i] = true;
            }
            p = skeleton.parents[p as usize];
            steps += 1;
        }
    }
    let order: Vec<usize> = (0..n).filter(|&i| !moved[i]).chain((0..n).filter(|&i| moved[i])).collect();
    let mut new_index = vec![0usize; n];
    for (new, &old) in order.iter().enumerate() {
        new_index[old] = new;
    }
    let old = skeleton.clone();
    for (new, &i) in order.iter().enumerate() {
        skeleton.names[new] = old.names[i].clone();
        skeleton.parents[new] = if old.parents[i] < 0 { -1 } else { new_index[old.parents[i] as usize] as i32 };
        skeleton.positions[new] = old.positions[i];
        skeleton.rotations[new] = old.rotations[i];
        skeleton.scales[new] = old.scales[i];
        if !old.flags.is_empty() {
            skeleton.flags[new] = old.flags[i];
        }
    }
    if (0..n).any(|i| skeleton.parents[i] >= i as i32) {
        return Err(invalid("own arms: kept moving parts are not parent-first after hanging them from the own arms"));
    }
    // Every bone keeps its model-space place and turn, by name.
    let after = bind(skeleton)?;
    for (name, m) in &before {
        let worst = after.get(name).map_or(f64::INFINITY, |a| a.iter().flatten().zip(m.iter().flatten()).map(|(x, y)| (x - y).abs() / y.abs().max(1.)).fold(0., f64::max));
        if worst > 1e-8 {
            return Err(invalid(format!("own arms: {name} moved when the kept moving parts were hung from the own arms ({worst:e})")));
        }
    }
    Ok(out)
}
