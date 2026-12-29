//! New poses for one of the hero's compiled clips from an action that
//! `resources/blender/animation_export.py` retargeted onto the hero's bones
//! (the packet). The output is per frame, per track of the CLIP's skeleton
//! (`.vnmskel_c`, track order), parent-space values as `clip_decode` returns
//! them, ready for `clip_encode::reencode_with`.
//!
//! Time: the clip keeps its own frame count n and length L; frame f is at
//! t = f / (n − 1) × L. A clip of one frame (`Options::one_frame`) holds
//! the action's last pose (or its pose at `start`). `Timing::Stretch` plays the whole action over L;
//! `Timing::Part { start }` plays L seconds of it from `start` at its own
//! speed. Between the action's samples rotations are slerped and positions
//! interpolated linearly. `loop_blend` (seconds) eases the last part of the
//! clip into its first frame so the last frame equals the first.
//!
//! Bones, per clip track:
//! - root (`root_motion`): always the game's (root motion is never authored);
//! - a hero bone with a driver: rotation D · bind, where D is the anchor's
//!   actual world change (its new world rotation · its bind⁻¹) times the
//!   action's change relative to that anchor (`y`), or `y` alone without an
//!   anchor. Its translation is the game's local translation for that frame
//!   (the hero's bone lengths), except a bone without an anchor (the pelvis),
//!   which takes the action's position;
//! - `Bones::Keyed`: only bones whose source bone has keys in the action are
//!   driven; the others are treated as below;
//! - a bone between two driven bones that the source has no bone for (the
//!   hero's spine_0 when the source spine drives spine_1) takes the hero's
//!   rest rotation (the clip skeleton's reference pose), so a rest action
//!   gives the prepared rest exactly; its translation stays the game's;
//! - any other bone (fingers, weapon, hoses) keeps the game's local values
//!   under its (new) parent;
//! - a bone outside the driven chains that the game's clip holds rigidly to a
//!   driven bone or one of its descendants (hand IK targets to the hands, leg
//!   IK targets to the ankles in runs; decided by the clip's values, not by
//!   name) follows that bone rigidly: new = new(c) · game(c)⁻¹ · game(t); its
//!   children follow it.
//!
//! Still tracks (the game's clip stores a fixed rotation or translation):
//! - `hold_still_tracks` (the "make a still track moving" switch OFF): no
//!   still track moves. A driven bone whose rotation is still keeps one local
//!   rotation, the action's at the first frame, and the driven bones hanging
//!   from it take their own world rotation (the action's `delta`), so they
//!   still point where the action puts them; any other still rotation or
//!   translation that would move is held at its first frame's value.
//! - `keep_fixed_values` (the "give a still track a new fixed value" switch
//!   OFF): a still track that does not move keeps the game's value.
use crate::clip_decode::{normalize, product, Clip, Local, Skeleton};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type Result<T> = std::result::Result<T, String>;
type Q = [f64; 4];
type V = [f64; 3];

/// Must equal `animation_export.py POLICY`.
pub const POLICY: &str = "source-action-retarget-v2";
/// A bone counts as held rigidly to another when their relative transform
/// changes by at most this many degrees plus inches over the clip.
pub const RIGID: f64 = 0.1;

/// The packet `animation_export.py` writes for one action.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Export {
    pub policy: String,
    pub action: String,
    pub fps: f64,
    pub length: f64,
    pub bones: Vec<BoneRow>,
    pub samples: Vec<Sample>,
    #[serde(default)]
    pub unmatched_hero_bones: Vec<String>,
    /// "as_it_looks" or "from_rest"; both write the same fields, so
    /// authoring does not depend on it.
    #[serde(default)]
    pub mode: String,
    /// Bone names the action has keys for.
    #[serde(default)]
    pub keyed_source_bones: Vec<String>,
    /// The hero's foot bones (feet below or above the floor).
    #[serde(default)]
    pub feet: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoneRow {
    pub hero: String,
    pub source: String,
    pub anchor: Option<String>,
    pub keyed: bool,
    pub bind_rotation: Q,
    #[serde(default)]
    pub shoulder_bridge: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sample {
    pub time: f64,
    pub bones: BTreeMap<String, SampleBone>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SampleBone {
    pub y: Q,
    pub delta: Q,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<V>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Timing {
    Stretch,
    Part { start: f64 },
    /// Every frame holds the action's pose at `at` seconds (one still pose).
    Hold { at: f64 },
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bones {
    All,
    Keyed,
}
#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub timing: Timing,
    pub loop_blend: Option<f64>,
    pub bones: Bones,
    /// Keep the action in place: remove the straight-line horizontal drift of
    /// every bone that takes the action's position (the pelvis) over the part
    /// of the action the clip plays. At clip frame f (of n) the position moves
    /// back by f / (n − 1) × (its horizontal position at the last frame − at
    /// the first), in the hero's model space (x forward, y left); the height
    /// (z), the sway about that line and the first frame's place are kept,
    /// and the last frame ends over the first. Applied before `loop_blend`.
    pub in_place: bool,
    /// No still track of the game's clip moves (see the module notes).
    pub hold_still_tracks: bool,
    /// A still track that does not move keeps the game's value.
    pub keep_fixed_values: bool,
    /// Feet on the floor: one vertical lift for the whole clip, added to the
    /// bones that take the action's position (the pelvis) in model space, so
    /// that the made clip's lowest foot point over the clip is the game's
    /// lowest over the clip (`floor_lift`). Bones carried by the body move
    /// with it; root motion and every other track keep their values.
    pub floor_lift: bool,
    /// The off hand stays on the gun (`off_hand`): per frame the off hand
    /// takes the game's grip relative to the gun hand, and the off arm is
    /// solved to reach it.
    pub off_hand: bool,
    /// A held pose (a menu clip the game plays once and holds): instead of
    /// the floor lift, ONE move for the whole clip, measured on the last
    /// (held) frame, so that the head bone (`head_bone`) is at the height the
    /// game's clip gives it there and the pelvis stands over the game's
    /// pelvis. Without a pelvis or a single head bone the floor lift applies
    /// as usual and `Report::held_pose_skipped` says why.
    pub held_pose: bool,
    /// How a held pose is turned about the vertical axis (only with
    /// `held_pose`, and only when its move runs).
    pub facing: Facing,
    /// At what height a held pose stands (only with `held_pose`, and only
    /// when its move runs).
    pub held_height: HeldHeight,
    /// Inches the held pose is then moved up (negative: down), after the
    /// head or feet rule (only with `held_pose`, and only when its move
    /// runs). 0: as the rule places it.
    pub held_offset: f64,
    /// A clip the game stores as a single frame may be authored (it holds
    /// the action's last pose, or its pose at the part's start).
    pub one_frame: bool,
    /// When the game's clip holds every bone still over all its frames,
    /// every pair of bones counts as rigid, so rigidity cannot tell which
    /// changed bone a bone outside the driven chains follows: it then follows
    /// the nearest changed bone in the game's pose, as for a clip of one
    /// frame (a hand's IK target its hand, a foot's its foot). Off: the
    /// tie goes to a driven bone, then the deepest one.
    pub still_leaders: bool,
}

/// How a held pose is turned about the vertical axis through its pelvis: ONE
/// turn for the whole clip, measured on the last (held) frame like the move.
/// Each hero's menu camera stands where that hero's own pose faces it, so a
/// pose copied as it looks from another hero may show its side or back.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Facing {
    /// As the action has it: no turn.
    #[default]
    AsMade,
    /// Turned so that the chest faces where the chest of the game's own held
    /// pose faces. The chest's facing is read from where the two shoulder
    /// joints stand (`SHOULDERS`), never from a bone's own axes. Without both
    /// bones, or with the shoulders one above the other in either pose, there
    /// is no turn and `HeldPose::turn_skipped` says why.
    AsGame,
    /// Turned by this many degrees (positive: to the left, counter-clockwise
    /// seen from above).
    Turned(f64),
    /// Turned so that the chest (read as for `AsGame`) faces this point
    /// (model space, inches): the camera of the screen that shows the pose,
    /// seen from where the pelvis ends (over the game's pelvis). Only the
    /// direction about the vertical axis counts. Without a point, or with the
    /// point straight above the pelvis, there is no turn
    /// (`HeldPose::turn_skipped` says why).
    Toward(Option<[f64; 3]>),
    /// As `Toward`, for a hero whom that screen shows leaning: the second
    /// value turns the hero's own space (its turn about the vertical axis left
    /// out) into the leaning one the screen shows, where the point is given.
    /// The whole pose is stood upright there and then turned and placed as
    /// for any other hero (over the game's pelvis, at the game's height, both
    /// as they stand there). Where `Toward` gives no turn, there is none and
    /// the pose leans with the hero.
    TowardUpright([f64; 3], Q),
}
impl Facing {
    /// How the screen leans the hero (`TowardUpright`).
    fn lean(self) -> Option<Q> {
        if let Facing::TowardUpright(_, lean) = self { Some(lean) } else { None }
    }
}

/// At what height a held pose stands: ONE vertical move for the whole clip,
/// measured on the last (held) frame like the rest of the move.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum HeldHeight {
    /// The head bone at the height the game's own held pose has its head.
    #[default]
    Head,
    /// The lowest point of the feet (the foot bones and what hangs from
    /// them) on the game's own pose's lowest foot point: a crouch stays a
    /// crouch where the hero's own pose stands. Without foot bones the head
    /// rule applies and `HeldPose::height_skipped` says why.
    Feet,
}

/// `rise` moved up by `offset` inches (`Options::held_offset`); exactly
/// `rise` when there is no offset.
fn offset_by(rise: f64, offset: f64) -> f64 {
    if offset == 0. { rise } else { rise + offset }
}

/// The shoulder joints the chest's facing is read from (left, right).
pub const SHOULDERS: (&str, &str) = ("arm_upper_L", "arm_upper_R");
/// The shoulder line counts as level enough to give a facing when its
/// horizontal part is at least this share of its length.
pub const SHOULDER_LEVEL: f64 = 0.5;

/// What the held-pose move did (`Options::held_pose`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HeldPose {
    /// The move of the whole body the clip holds (inches, model space: x
    /// forward, y left, z up), measured on the last frame.
    pub moved_inches: [f64; 3],
    /// The bone whose height was matched.
    pub head_bone: String,
    /// The lowest point of the feet on the last frame against the game's
    /// clip there (inches; positive: above where the game's pose has them).
    pub feet_inches: f64,
    /// `Options::facing`: the turn about the vertical axis the clip holds
    /// (degrees, positive to the left); 0 without one.
    #[serde(default, skip_serializing_if = "no_turn")]
    pub turned_degrees: f64,
    /// `Facing::TowardUpright`: how far the hero leans on that screen, taken
    /// out of the pose (degrees); 0 for any other.
    #[serde(default, skip_serializing_if = "no_turn")]
    pub stood_degrees: f64,
    /// Why a turn that was asked for did not run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_skipped: Option<String>,
    /// `Options::held_height` `Feet`: the height went by the feet (absent
    /// from the JSON when it went by the head).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_feet: bool,
    /// Why the feet rule that was asked for did not run (the head rule ran).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_skipped: Option<String>,
}
fn no_turn(degrees: &f64) -> bool {
    *degrees == 0.
}

/// Why the held-pose move did not run although it was asked for.
pub const HELD_NO_PELVIS: &str = "No pelvis bone: the pose was put on the floor instead";
pub const HELD_NO_HEAD: &str = "No single head bone (named head, or one bone ending in _head): the pose was put on the floor instead";
/// Why a held pose was not turned although it was asked for.
pub const HELD_NO_SHOULDERS: &str = "No two shoulder bones (arm_upper_L and arm_upper_R)";
pub const HELD_SHOULDERS_NOT_LEVEL: &str = "The shoulders stand one above the other in this pose or in the hero's own";
pub const HELD_NO_CAMERA: &str = "The camera of this screen was not found in the game's files";
/// Why a held pose's height went by the head although the feet were asked for.
pub const HELD_NO_FEET: &str = "No foot bones: the head was put at the height of the hero's own pose instead";

/// Where a chest faces (radians about the vertical axis; 0 = forward, +x;
/// positive to the left), from the world places of the left and right
/// shoulder joints; None when the line between them is too steep to tell.
pub fn chest_facing(left: V, right: V) -> Option<f64> {
    let across = sub(left, right);
    let level = (across[0] * across[0] + across[1] * across[1]).sqrt();
    let whole = length(across);
    // Left is +y of a body that faces +x: forward = across × up.
    (whole > 1e-9 && level >= SHOULDER_LEVEL * whole).then(|| (-across[0]).atan2(across[1]))
}

/// The head bone of a held pose: `head`, else the one bone whose name ends
/// in `_head`; None when there is no such bone or more than one.
pub fn head_bone(names: &[String]) -> Option<usize> {
    if let Some(i) = names.iter().position(|n| n == "head") {
        return Some(i);
    }
    let ends: Vec<usize> = names.iter().enumerate().filter(|(_, n)| n.ends_with("_head")).map(|(i, _)| i).collect();
    (ends.len() == 1).then(|| ends[0])
}

/// What the off-hand pass did (`Options::off_hand`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OffHand {
    /// The hand that holds the gun (its bones hang from it) and the other.
    pub gun_hand: String,
    pub off_hand: String,
    /// Frames the off hand could not reach (the arm fully stretched, or the
    /// target closer than the bent arm allows) and the worst distance left.
    pub out_of_reach_frames: usize,
    pub worst_miss_inches: f64,
    /// How much the game's own grip (off hand relative to gun hand) changes
    /// over the clip: 0 when the game holds the gun the same way throughout.
    /// The pass copies the game's grip in every frame, also where the game's
    /// off hand lets go of the gun.
    pub game_grip_change_degrees: f64,
    pub game_grip_change_inches: f64,
}

/// Why the off-hand pass did not run although it was asked for.
pub const OFF_HAND_NO_GUN_HAND: &str = "No single gun hand: the gun's bones hang from both hands or from neither";
pub const OFF_HAND_NO_ARM: &str = "No off arm: the other hand, its forearm and upper arm are not all made from the animation";

#[derive(Debug, Clone, Default, Serialize)]
pub struct Report {
    /// Clip bones that take the action's rotation.
    pub driven: Vec<String>,
    /// Driven hero bones the clip skeleton does not have.
    pub not_in_clip: Vec<String>,
    /// (bone, the bone it follows, its rigidity in the game's clip).
    pub followers: Vec<(String, String, f64)>,
    /// Bones between driven bones the source has no bone for (rest rotation).
    pub between: Vec<String>,
    /// Bones that keep the game's motion (everything else but the root).
    pub kept: Vec<String>,
    /// Action seconds played at the first and last clip frame.
    pub source_span: (f64, f64),
    /// The action's length over the clip's when stretched (1 = same speed).
    pub stretch: f64,
    /// How far the last frame was from the first before `loop_blend`.
    pub loop_gap_degrees: f64,
    pub loop_gap_inches: f64,
    /// `in_place`: (bone, horizontal drift removed over the clip, inches x and y).
    pub drift_removed: Vec<(String, [f64; 2])>,
    /// Bones whose still rotation or translation was held at its first frame.
    pub held_still: Vec<String>,
    /// Bones whose still values were put back to the game's.
    pub kept_game_fixed: Vec<String>,
    /// Lowest and highest (new − game) height of the lowest foot per frame,
    /// inches (negative: below where the game's clip puts it).
    pub feet_offset_inches: Option<(f64, f64)>,
    /// `floor_lift`: the lift the made clip holds (inches, up positive), when
    /// it was applied.
    pub floor_lift_inches: Option<f64>,
    /// `off_hand`: what the pass did, or why it did not run.
    pub off_hand: Option<OffHand>,
    pub off_hand_skipped: Option<String>,
    /// `held_pose`: what the move did, or why it did not run.
    pub held_pose: Option<HeldPose>,
    pub held_pose_skipped: Option<String>,
}

pub fn conj(q: Q) -> Q {
    [-q[0], -q[1], -q[2], q[3]]
}
pub fn rotate(q: Q, v: V) -> V {
    let p = product(product(q, [v[0], v[1], v[2], 0.]), conj(q));
    [p[0], p[1], p[2]]
}
fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn length(a: V) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
pub fn slerp(a: Q, b: Q, t: f64) -> Q {
    let mut b = b;
    let mut d: f64 = (0..4).map(|k| a[k] * b[k]).sum();
    if d < 0. {
        b = b.map(|x| -x);
        d = -d;
    }
    if d > 0.9995 {
        return normalize(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t));
    }
    let theta = d.min(1.).acos();
    let (s, sa, sb) = (theta.sin(), ((1. - t) * theta).sin(), (t * theta).sin());
    normalize(std::array::from_fn(|k| (a[k] * sa + b[k] * sb) / s))
}
fn lerp(a: V, b: V, t: f64) -> V {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
/// Degrees between two rotations (normalised first: near 1 the arc cosine
/// turns a 1e-7 length error into hundredths of a degree).
pub fn degrees(a: Q, b: Q) -> f64 {
    crate::clip_encode::angle(normalize(a), normalize(b)).to_degrees()
}

/// Model-space (rotation, position) of every bone of one frame, without the
/// bones' sizes: right for every bone with no sized bone above it. `author`
/// refuses a clip where a bone it places sits below a sized bone
/// (`sized_above`), and the sizes themselves are written as the game's.
pub fn worlds(skel: &Skeleton, frame: &[Local]) -> Result<Vec<(Q, V)>> {
    let mut out: Vec<(Q, V)> = Vec::with_capacity(frame.len());
    for (i, l) in frame.iter().enumerate() {
        out.push(compose(if skel.parents[i] < 0 { None } else { Some(out[skel.parents[i] as usize]) }, l));
    }
    Ok(out)
}

/// Per track, whether the clip gives the bone a size other than 1 in any frame.
pub fn sized_tracks(clip: &Clip) -> Vec<bool> {
    let tracks = clip.frames.first().map_or(0, Vec::len);
    (0..tracks).map(|i| clip.frames.iter().any(|f| (f[i].scale - 1.).abs() > SIZE_TOLERANCE)).collect()
}
/// Whether some bone's size changes over the clip (not the same in every frame).
pub fn size_changes(clip: &Clip) -> bool {
    clip.frames.iter().any(|f| f.iter().zip(&clip.frames[0]).any(|(a, b)| (a.scale - b.scale).abs() > SIZE_TOLERANCE))
}
/// The sized bone (`sized_tracks`) that bone `i` is, or hangs below, if any.
pub fn sized_above(skel: &Skeleton, sized: &[bool], i: usize) -> Option<usize> {
    let mut at = i as i32;
    while at >= 0 {
        if sized.get(at as usize).copied().unwrap_or(false) {
            return Some(at as usize);
        }
        at = skel.parents[at as usize];
    }
    None
}
/// Where the world maths would need a size: the first bone of `written` (bones
/// placed from it) that is sized or hangs below a sized bone, or a bone at or
/// below one of `feet` (measured for the floor) that hangs below one, with
/// that sized bone. None for a clip without sized bones.
pub fn size_needed(skel: &Skeleton, sized: &[bool], written: &BTreeSet<usize>, feet: &[usize]) -> Option<(usize, usize)> {
    if !sized.iter().any(|s| *s) {
        return None;
    }
    let below = |i: usize| if skel.parents[i] < 0 { None } else { sized_above(skel, sized, skel.parents[i] as usize) };
    written
        .iter()
        .find_map(|&i| sized_above(skel, sized, i).map(|s| (i, s)))
        .or_else(|| feet.iter().flat_map(|&f| subtree(skel, f)).find_map(|i| below(i).map(|s| (i, s))))
}
/// A size within this of another counts as the same (the reader's precision).
pub const SIZE_TOLERANCE: f64 = 1e-6;
fn compose(parent: Option<(Q, V)>, l: &Local) -> (Q, V) {
    match parent {
        None => (l.rotation, l.position),
        Some((pq, pp)) => (normalize(product(pq, l.rotation)), add(pp, rotate(pq, l.position))),
    }
}
fn relative(a: (Q, V), b: (Q, V)) -> (Q, V) {
    (normalize(product(conj(a.0), b.0)), rotate(conj(a.0), sub(b.1, a.1)))
}

/// The world places `w` as a screen that leans the hero by `lean` shows them.
fn leaning(w: &[(Q, V)], lean: Option<Q>) -> Vec<(Q, V)> {
    w.iter().map(|&(q, p)| lean.map_or((q, p), |l| (normalize(product(l, q)), rotate(l, p)))).collect()
}
/// The move and the turn of a held pose about `pivot` as they are in the
/// hero's own space, from what they are to be on a screen that leans the hero
/// by `lean`: the pose, upright there, leans back against it. Without a lean
/// they are the same.
fn stood(lean: Option<Q>, lift: V, turn: Option<(Q, V)>, pivot: V) -> (V, Option<(Q, V)>) {
    let Some(lean) = lean else { return (lift, turn) };
    let back = conj(lean);
    let whole = turn.map_or(back, |(t, _)| normalize(product(back, t)));
    (sub(rotate(back, add(pivot, lift)), pivot), Some((whole, pivot)))
}
fn lean_degrees(lean: Option<Q>) -> f64 {
    lean.map_or(0., |l| rotate(l, [0., 0., 1.])[2].clamp(-1., 1.).acos().to_degrees())
}

/// The held pose's turn in radians (−π to π) from the made pose's world
/// places `mine` and the game's `theirs` on the held frame, or 0 with the
/// reason it was not turned.
fn held_turn(facing: Facing, names: &[String], mine: &[(Q, V)], theirs: &[(Q, V)]) -> (f64, Option<String>) {
    let at = |name: &str| names.iter().position(|n| n == name);
    let mut turn_skipped = None;
    let angle = match facing {
        Facing::AsMade => 0.,
        Facing::Turned(degrees) => degrees.to_radians(),
        Facing::Toward(_) | Facing::TowardUpright(..) => {
            let camera = match facing {
                Facing::Toward(camera) => camera,
                Facing::TowardUpright(camera, _) => Some(camera),
                _ => None,
            };
            let from = at("pelvis").map(|p| theirs[p].1);
            let toward = camera.zip(from).map(|(c, p)| [c[0] - p[0], c[1] - p[1]]).filter(|d| d[0].hypot(d[1]) > 1e-6);
            match (toward, at(SHOULDERS.0), at(SHOULDERS.1)) {
                (None, _, _) => {
                    turn_skipped = Some(HELD_NO_CAMERA.to_string());
                    0.
                }
                (Some(d), Some(l), Some(r)) => match chest_facing(mine[l].1, mine[r].1) {
                    Some(now) => d[1].atan2(d[0]) - now,
                    None => {
                        turn_skipped = Some(HELD_SHOULDERS_NOT_LEVEL.to_string());
                        0.
                    }
                },
                _ => {
                    turn_skipped = Some(HELD_NO_SHOULDERS.to_string());
                    0.
                }
            }
        }
        Facing::AsGame => match (at(SHOULDERS.0), at(SHOULDERS.1)) {
            (Some(l), Some(r)) => match (chest_facing(mine[l].1, mine[r].1), chest_facing(theirs[l].1, theirs[r].1)) {
                (Some(now), Some(game)) => game - now,
                _ => {
                    turn_skipped = Some(HELD_SHOULDERS_NOT_LEVEL.to_string());
                    0.
                }
            },
            _ => {
                turn_skipped = Some(HELD_NO_SHOULDERS.to_string());
                0.
            }
        },
    };
    (angle.sin().atan2(angle.cos()), turn_skipped)
}

/// The action at `s` seconds (held at its ends).
pub fn sample_at(export: &Export, s: f64) -> BTreeMap<String, SampleBone> {
    let samples = &export.samples;
    let last = samples.len() - 1;
    let s = s.clamp(samples[0].time, samples[last].time);
    let k = samples.partition_point(|x| x.time <= s).saturating_sub(1).min(last.saturating_sub(1));
    let (a, b) = (&samples[k], &samples[(k + 1).min(last)]);
    let span = b.time - a.time;
    let u = if span > 0. { ((s - a.time) / span).clamp(0., 1.) } else { 0. };
    a.bones
        .iter()
        .map(|(name, x)| {
            let y = b.bones.get(name).copied().unwrap_or(*x);
            let position = match (x.position, y.position) {
                (Some(p), Some(q)) => Some(lerp(p, q, u)),
                (p, _) => p,
            };
            (name.clone(), SampleBone { y: slerp(x.y, y.y, u), delta: slerp(x.delta, y.delta, u), position })
        })
        .collect()
}

fn subtree(skel: &Skeleton, root: usize) -> BTreeSet<usize> {
    let mut set = BTreeSet::from([root]);
    for i in root + 1..skel.names.len() {
        if skel.parents[i] >= 0 && set.contains(&(skel.parents[i] as usize)) {
            set.insert(i);
        }
    }
    set
}
fn depth(skel: &Skeleton, mut i: usize) -> usize {
    let mut d = 0;
    while skel.parents[i] >= 0 {
        i = skel.parents[i] as usize;
        d += 1;
    }
    d
}

/// The new frames (and what was done) for `clip` from `export`. `still`: per
/// track, whether the game's clip stores its rotation and its translation as
/// fixed values (`clip_encode::static_tracks`).
pub fn author(skel: &Skeleton, clip: &Clip, export: &Export, still: &[(bool, bool)], options: Options) -> Result<(Vec<Vec<Local>>, Report)> {
    if export.policy != POLICY {
        return Err(format!("the action packet has policy {}, expected {POLICY}", export.policy));
    }
    if clip.additive {
        return Err("additive clips are not covered".into());
    }
    if clip.model_space_bones > 0 {
        return Err("clips with model-space sampled bones are not covered".into());
    }
    let n = clip.frames.len();
    if (n < 2 && !(options.one_frame && n == 1)) || export.samples.is_empty() {
        return Err("needs a clip with at least two frames and an action with samples".into());
    }
    if still.len() != skel.names.len() || clip.frames.iter().any(|f| f.len() != skel.names.len()) {
        return Err("the clip's tracks do not match its skeleton".into());
    }
    let rotation_static: Vec<bool> = still.iter().map(|s| s.0).collect();
    let index: BTreeMap<&str, usize> = skel.names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
    let rows: BTreeMap<&str, &BoneRow> = export.bones.iter().map(|r| (r.hero.as_str(), r)).collect();
    let mut report = Report::default();
    let mut driven: Vec<Option<(&BoneRow, Option<usize>)>> = vec![None; skel.names.len()];
    let mut held = vec![false; skel.names.len()];
    for row in &export.bones {
        let Some(&i) = index.get(row.hero.as_str()) else {
            report.not_in_clip.push(row.hero.clone());
            continue;
        };
        if i == 0 || skel.parents[i] < 0 {
            continue; // the root is never authored
        }
        if options.bones == Bones::Keyed && !row.keyed {
            continue;
        }
        let anchor = match &row.anchor {
            None => None,
            Some(a) => {
                let &ai = index.get(a.as_str()).ok_or_else(|| format!("anchor {a} of {} is not in the clip skeleton", row.hero))?;
                let mut p = skel.parents[i];
                while p >= 0 && p as usize != ai {
                    p = skel.parents[p as usize];
                }
                if p < 0 {
                    return Err(format!("anchor {a} is not an ancestor of {} in the clip skeleton", row.hero));
                }
                if !rows.contains_key(a.as_str()) {
                    return Err(format!("anchor {a} of {} has no row", row.hero));
                }
                Some(ai)
            }
        };
        driven[i] = Some((row, anchor));
        if options.hold_still_tracks && rotation_static[i] {
            held[i] = true;
        }
        report.driven.push(row.hero.clone());
    }
    // In Keyed mode an anchor may not be driven: its child then turns
    // relative to the game's pose of it, as the action turns it relative to
    // its own anchor (a wave over the game's stance).
    // Sizes: every bone keeps the game's own size, which must be the same in
    // every frame; the bones placed from the world maths (the action's bones,
    // the feet and what hangs from them, the held pose's bones) must have no
    // sized bone at or above them, because that maths has no size.
    let sized = sized_tracks(clip);
    if size_changes(clip) {
        return Err(crate::clip_making::SCALED.into());
    }
    let under_sized: Vec<bool> = (0..skel.names.len()).map(|i| skel.parents[i] >= 0 && sized_above(skel, &sized, skel.parents[i] as usize).is_some()).collect();
    if sized.iter().any(|s| *s) {
        let mut placed: BTreeSet<usize> = rows.keys().filter_map(|n| index.get(*n).copied()).collect();
        if options.held_pose {
            placed.extend([index.get("pelvis").copied(), head_bone(&skel.names), index.get(SHOULDERS.0).copied(), index.get(SHOULDERS.1).copied()].into_iter().flatten());
        }
        let feet: Vec<usize> = export.feet.iter().filter_map(|n| index.get(n.as_str()).copied()).collect();
        if let Some((i, s)) = size_needed(skel, &sized, &placed, &feet) {
            let bone = if i == s { skel.names[i].clone() } else { format!("{} hangs below {}", skel.names[i], skel.names[s]) };
            return Err(format!("{} ({bone}).", crate::clip_making::SCALED_BONE));
        }
    }
    let clip_length = clip.duration;
    let times: Vec<f64> = if n == 1 { vec![0.] } else { (0..n).map(|f| f as f64 / (n - 1) as f64 * clip_length).collect() };
    let source: Vec<f64> = match options.timing {
        Timing::Stretch => {
            report.stretch = if clip_length > 0. { export.length / clip_length } else { 1. };
            if n == 1 {
                // One held frame: the action's last pose.
                vec![export.length]
            } else {
                times.iter().map(|t| if clip_length > 0. { t / clip_length * export.length } else { 0. }).collect()
            }
        }
        Timing::Part { start } => {
            if !start.is_finite() || start < 0. || start + clip_length > export.length + 1e-6 {
                return Err(format!("{PART_TOO_LONG} (from {start:.3} s the clip needs {clip_length:.3} s, the action has {:.3} s)", export.length));
            }
            report.stretch = 1.;
            times.iter().map(|t| start + t).collect()
        }
        Timing::Hold { at } => {
            if !at.is_finite() || at < 0. || at > export.length + 1e-6 {
                return Err(format!("{HOLD_PAST_END} (at {at:.3} s, the action has {:.3} s)", export.length));
            }
            report.stretch = 1.;
            vec![at; n]
        }
    };
    report.source_span = (source[0], source[n - 1]);
    let mut sampled: Vec<BTreeMap<String, SampleBone>> = source.iter().map(|&s| sample_at(export, s)).collect();
    if options.in_place && n > 1 {
        let names: Vec<String> = sampled[0].iter().filter(|(_, b)| b.position.is_some()).map(|(k, _)| k.clone()).collect();
        for name in names {
            let (Some(a), Some(b)) = (sampled[0][&name].position, sampled[n - 1].get(&name).and_then(|x| x.position)) else { continue };
            let drift = [b[0] - a[0], b[1] - a[1]];
            for (f, frame) in sampled.iter_mut().enumerate() {
                let u = f as f64 / (n - 1) as f64;
                if let Some(p) = frame.get_mut(&name).and_then(|x| x.position.as_mut()) {
                    p[0] -= u * drift[0];
                    p[1] -= u * drift[1];
                }
            }
            report.drift_removed.push((name, drift));
        }
    }
    let first = sampled[0].clone();
    for (name, a) in &first {
        if let Some(b) = sampled[n - 1].get(name) {
            report.loop_gap_degrees = report.loop_gap_degrees.max(degrees(a.delta, b.delta));
            if let (Some(p), Some(q)) = (a.position, b.position) {
                report.loop_gap_inches = report.loop_gap_inches.max(length(sub(p, q)));
            }
        }
    }
    if let Some(window) = options.loop_blend.filter(|w| *w > 0.) {
        for f in 0..n {
            let u = smooth((times[f] - (clip_length - window)) / window);
            if u <= 0. {
                continue;
            }
            for (name, bone) in sampled[f].iter_mut() {
                if let Some(target) = first.get(name) {
                    bone.y = slerp(bone.y, target.y, u);
                    bone.delta = slerp(bone.delta, target.delta, u);
                    if let (Some(p), Some(q)) = (bone.position, target.position) {
                        bone.position = Some(lerp(p, q, u));
                    }
                }
            }
        }
    }
    let game: Vec<Vec<(Q, V)>> = clip.frames.iter().map(|f| worlds(skel, f)).collect::<Result<_>>()?;
    // Followers: bones outside the driven chains held rigidly to a changed bone.
    let mut changed = BTreeSet::new();
    for i in 0..skel.names.len() {
        if driven[i].is_some() {
            changed.extend(subtree(skel, i));
        }
    }
    let mut followers: Vec<(usize, usize)> = vec![];
    // One frame, or (when asked) a clip that holds every bone still: rigidity
    // tells nothing, so the nearest changed bone leads.
    let still_clip = options.still_leaders && clip.frames.iter().all(|f| f.iter().zip(&clip.frames[0]).all(|(a, b)| crate::clip_encode::angle(a.rotation, b.rotation) <= crate::clip_encode::STATIC_ROTATION && (0..3).all(|k| (a.position[k] - b.position[k]).abs() <= crate::clip_encode::STATIC_POSITION)));
    let nearest_leads = n == 1 || still_clip;
    // A bone below a sized bone neither follows nor leads (its world place
    // needs the size); it keeps the game's own local values.
    for t in 1..skel.names.len() {
        if changed.contains(&t) || under_sized[t] {
            continue;
        }
        let own = subtree(skel, t);
        let mut best_unchanged = f64::INFINITY;
        let mut candidates: Vec<(f64, usize, usize)> = vec![];
        for c in 0..skel.names.len() {
            if own.contains(&c) || under_sized[c] {
                continue;
            }
            let r0 = relative(game[0][c], game[0][t]);
            let dev = (0..n)
                .map(|f| {
                    let r = relative(game[f][c], game[f][t]);
                    degrees(r.0, r0.0) + length(sub(r.1, r0.1))
                })
                .fold(0f64, f64::max);
            if changed.contains(&c) {
                // Ties go to a driven bone, then to the deepest one.
                let rank = (if driven[c].is_some() { 0 } else { 1 }) * 1000 + (999 - depth(skel, c).min(999));
                candidates.push((dev, rank, c));
            } else {
                best_unchanged = best_unchanged.min(dev);
            }
        }
        let best = candidates.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
        if best <= RIGID && best <= best_unchanged {
            let tied = candidates.iter().filter(|c| c.0 <= best + 0.005);
            let &(dev, _, c) = if nearest_leads {
                // One frame: every pair of bones holds still against each
                // other, so rigidity tells nothing; the nearest changed bone
                // in the game's pose leads (a hand's IK target its hand).
                let near = |c: &&(f64, usize, usize)| length(sub(game[0][c.2].1, game[0][t].1));
                tied.min_by(|a, b| near(a).total_cmp(&near(b)).then(a.1.cmp(&b.1))).unwrap()
            } else {
                tied.min_by_key(|c| c.1).unwrap()
            };
            followers.push((t, c));
            report.followers.push((skel.names[t].clone(), skel.names[c].clone(), dev));
        }
    }
    let follower_set: BTreeSet<usize> = followers.iter().map(|f| f.0).collect();
    followers.retain(|&(t, _)| {
        let mut p = skel.parents[t];
        while p >= 0 {
            if follower_set.contains(&(p as usize)) {
                return false;
            }
            p = skel.parents[p as usize];
        }
        true
    });
    report.followers.retain(|(name, _, _)| followers.iter().any(|&(t, _)| skel.names[t] == *name));
    let between: Vec<bool> = (0..skel.names.len())
        .map(|i| {
            if driven[i].is_some() || skel.parents[i] < 0 {
                return false;
            }
            let mut p = skel.parents[i];
            let mut above = false;
            while p >= 0 {
                above |= driven[p as usize].is_some();
                p = skel.parents[p as usize];
            }
            above && subtree(skel, i).into_iter().any(|d| d != i && driven[d].is_some())
        })
        .collect();
    report.between = (0..skel.names.len()).filter(|&i| between[i]).map(|i| skel.names[i].clone()).collect();
    let arm = if options.off_hand {
        // Bones with a row in the action (made from it, or able to be: in
        // `Bones::Keyed` the gun arm may keep the game's motion).
        let flags: Vec<bool> = (0..skel.names.len()).map(|i| skel.parents[i] >= 0 && rows.contains_key(skel.names[i].as_str())).collect();
        match off_arm(skel, &flags) {
            Ok(arm) => Some(arm),
            Err(reason) => {
                report.off_hand_skipped = Some(reason.to_string());
                None
            }
        }
    } else {
        None
    };
    // Everything from here to the still tracks runs once, or twice for the
    // floor lift or the held-pose move (once to measure, once moved). The
    // move is added only on its non-zero axes, so the floor lift (z alone)
    // keeps exactly the values it always gave. `turn` (a rotation and its
    // pivot) turns the whole pose before the move: every rotation and place
    // the action gives in the model's own space; anchored bones follow.
    let build = |lift: V, turn: Option<(Q, V)>, report: &mut Report| -> Result<(Vec<Vec<Local>>, Option<OffHand>)> {
    let whole = |q: Q| turn.map_or(q, |(t, _)| product(t, q));
    report.kept_game_fixed.clear();
    // The off arm's joints keep what the pass gave them.
    let solved = |i: usize| arm.as_ref().is_some_and(|a| [a.shoulder, a.elbow, a.hand].contains(&i));
    let mut frames = Vec::with_capacity(n);
    let mut held_local: Vec<Q> = vec![[0., 0., 0., 1.]; skel.names.len()];
    let mut grip = arm.as_ref().map(|a| OffHand { gun_hand: skel.names[a.gun].clone(), off_hand: skel.names[a.hand].clone(), ..OffHand::default() });
    for f in 0..n {
        let local = &clip.frames[f];
        let mut new: Vec<(Q, V)> = Vec::with_capacity(skel.names.len());
        for i in 0..skel.names.len() {
            let parent = if skel.parents[i] < 0 { None } else { Some(new[skel.parents[i] as usize]) };
            let world = match driven[i] {
                Some((row, anchor)) => {
                    let bone = sampled[f].get(&row.hero).ok_or_else(|| format!("the action has no sample for {}", row.hero))?;
                    let change = match anchor {
                        Some(a) if held[a] => whole(bone.delta),
                        Some(a) => {
                            let bind = rows[skel.names[a].as_str()].bind_rotation;
                            product(product(new[a].0, conj(bind)), bone.y)
                        }
                        None => whole(bone.y),
                    };
                    let mut q = normalize(product(change, row.bind_rotation));
                    if held[i] {
                        let parent_rotation = parent.map(|p| p.0).unwrap_or([0., 0., 0., 1.]);
                        if f == 0 {
                            held_local[i] = normalize(product(conj(parent_rotation), q));
                        }
                        q = normalize(product(parent_rotation, held_local[i]));
                    }
                    let p = match (anchor, bone.position) {
                        (None, Some(p)) => {
                            let mut w = add(new[0].1, rotate(new[0].0, p));
                            if let Some((t, pivot)) = turn {
                                w = add(pivot, rotate(t, sub(w, pivot)));
                            }
                            for k in 0..3 {
                                if lift[k] != 0. {
                                    w[k] += lift[k];
                                }
                            }
                            w
                        }
                        _ => compose(parent, &local[i]).1,
                    };
                    (q, p)
                }
                None if between[i] => compose(parent, &Local { rotation: skel.reference[i].rotation, ..local[i] }),
                None => compose(parent, &local[i]),
            };
            new.push(world);
        }
        if let (Some(a), Some(grip)) = (&arm, grip.as_mut()) {
            // The game's grip placed on the made gun hand; the off arm reaches for it.
            let now = relative(game[f][a.gun], game[f][a.hand]);
            let target = (normalize(product(new[a.gun].0, now.0)), add(new[a.gun].1, rotate(new[a.gun].0, now.1)));
            let fallback = sub(game[f][a.elbow].1, game[f][a.shoulder].1);
            let solved = reach(new[a.shoulder].1, new[a.elbow].1, new[a.hand].1, target.1, fallback);
            let s = new[a.shoulder].1;
            let up = swing(sub(new[a.elbow].1, s), sub(solved.elbow, s));
            turn_about(&mut new, &a.shoulder_tree, s, up);
            let e = new[a.elbow].1;
            let fore = swing(sub(new[a.hand].1, e), sub(solved.hand, e));
            turn_about(&mut new, &a.elbow_tree, e, fore);
            let h = new[a.hand].1;
            let turn = normalize(product(target.0, conj(new[a.hand].0)));
            turn_about(&mut new, &a.hand_tree, h, turn);
            if solved.miss > 1e-6 {
                grip.out_of_reach_frames += 1;
                grip.worst_miss_inches = grip.worst_miss_inches.max(solved.miss);
            }
            let first = relative(game[0][a.gun], game[0][a.hand]);
            grip.game_grip_change_degrees = grip.game_grip_change_degrees.max(degrees(now.0, first.0));
            grip.game_grip_change_inches = grip.game_grip_change_inches.max(length(sub(now.1, first.1)));
        }
        for &(t, c) in &followers {
            let rel = relative(game[f][c], game[f][t]);
            new[t] = (normalize(product(new[c].0, rel.0)), add(new[c].1, rotate(new[c].0, rel.1)));
            for d in subtree(skel, t).into_iter().skip(1) {
                new[d] = compose(Some(new[skel.parents[d] as usize]), &local[d]);
            }
        }
        let locals: Vec<Local> = (0..skel.names.len())
            .map(|i| {
                let (rotation, position) = if skel.parents[i] < 0 { new[i] } else { relative(new[skel.parents[i] as usize], new[i]) };
                Local { position, rotation, scale: local[i].scale }
            })
            .collect();
        frames.push(locals);
    }
    // Untouched tracks keep the game's exact values (no float noise from the
    // world round trip), so still tracks stay still.
    for i in 0..skel.names.len() {
        if let Some((row, anchor)) = driven[i] {
            let own_position = anchor.is_none() && export.samples[0].bones.get(&row.hero).is_some_and(|b| b.position.is_some());
            if !own_position {
                for f in 0..n {
                    frames[f][i].position = clip.frames[f][i].position;
                }
            }
        }
        if held[i] {
            for frame in frames.iter_mut() {
                frame[i].rotation = held_local[i];
            }
        }
        if driven[i].is_none() && !followers.iter().any(|&(t, _)| t == i) && !solved(i) {
            for f in 0..n {
                frames[f][i] = if between[i] { Local { rotation: skel.reference[i].rotation, ..clip.frames[f][i] } } else { clip.frames[f][i] };
            }
        }
    }
    report.kept = (1..skel.names.len())
        .filter(|&i| driven[i].is_none() && !between[i] && !followers.iter().any(|&(t, _)| t == i) && !solved(i))
        .map(|i| skel.names[i].clone())
        .collect();
    // Still tracks.
    let still_rot = |frames: &[Vec<Local>], i: usize| frames.iter().all(|f| crate::clip_encode::angle(f[i].rotation, frames[0][i].rotation) <= crate::clip_encode::STATIC_ROTATION);
    let still_pos = |frames: &[Vec<Local>], i: usize| frames.iter().all(|f| (0..3).all(|k| (f[i].position[k] - frames[0][i].position[k]).abs() <= crate::clip_encode::STATIC_POSITION));
    let mut held_names = BTreeSet::new();
    for i in 0..skel.names.len() {
        if held[i] {
            held_names.insert(i);
        }
        if options.hold_still_tracks {
            if still[i].0 && !still_rot(&frames, i) {
                let q = frames[0][i].rotation;
                frames.iter_mut().for_each(|f| f[i].rotation = q);
                held_names.insert(i);
            }
            if still[i].1 && !still_pos(&frames, i) {
                let p = frames[0][i].position;
                frames.iter_mut().for_each(|f| f[i].position = p);
                held_names.insert(i);
            }
        }
        if options.keep_fixed_values {
            let mut kept = false;
            if still[i].0 && still_rot(&frames, i) && crate::clip_encode::angle(frames[0][i].rotation, clip.frames[0][i].rotation) > crate::clip_encode::STATIC_ROTATION {
                for (f, frame) in frames.iter_mut().enumerate() {
                    frame[i].rotation = clip.frames[f][i].rotation;
                }
                kept = true;
            }
            if still[i].1 && still_pos(&frames, i) && (0..3).any(|k| (frames[0][i].position[k] - clip.frames[0][i].position[k]).abs() > crate::clip_encode::STATIC_POSITION) {
                for (f, frame) in frames.iter_mut().enumerate() {
                    frame[i].position = clip.frames[f][i].position;
                }
                kept = true;
            }
            if kept {
                report.kept_game_fixed.push(skel.names[i].clone());
            }
        }
    }
    report.held_still = held_names.into_iter().map(|i| skel.names[i].clone()).collect();
    Ok((frames, grip))
    };
    let feet: Vec<usize> = export.feet.iter().filter_map(|n| index.get(n.as_str()).copied()).collect();
    let (mut frames, grip) = build([0.; 3], None, &mut report)?;
    // The held pose's bones (the pelvis and the head), when it was asked for.
    let held = if options.held_pose {
        match (index.get("pelvis").copied(), head_bone(&skel.names)) {
            (None, _) => {
                report.held_pose_skipped = Some(HELD_NO_PELVIS.into());
                None
            }
            (_, None) => {
                report.held_pose_skipped = Some(HELD_NO_HEAD.into());
                None
            }
            (Some(pelvis), Some(head)) => Some((pelvis, head)),
        }
    } else {
        None
    };
    if let Some((pelvis, head)) = held {
        // Where the game's own held pose puts the body, on the last frame:
        // the pelvis over the game's pelvis, the head at the game's head
        // height. One move for the whole clip; no floor lift.
        let mine = worlds(skel, &frames[n - 1])?;
        // The turn: about the vertical axis through the pelvis as it stands
        // on this frame, so it changes neither the pelvis's place nor any
        // height, and the move below is the same with or without it.
        let lean = options.facing.lean();
        let (angle, turn_skipped) = held_turn(options.facing, &skel.names, &mine, &leaning(&game[n - 1], lean));
        // Everything below is measured as the screen shows it (`Facing::TowardUpright`);
        // without a lean that is the hero's own space.
        let lean = lean.filter(|_| turn_skipped.is_none());
        let theirs = &leaning(&game[n - 1], lean);
        let turn = (angle != 0.).then(|| ([0., 0., (angle / 2.).sin(), (angle / 2.).cos()], mine[pelvis].1));
        // The height: the head at the game's head height, or the lowest foot
        // point on the game's (`HeldHeight`); a vertical turn keeps heights.
        let points: BTreeSet<usize> = feet.iter().flat_map(|&i| subtree(skel, i)).collect();
        let low = |w: &[(Q, V)]| points.iter().map(|&i| w[i].1[2]).fold(f64::INFINITY, f64::min);
        let feet_asked = options.held_height == HeldHeight::Feet;
        let by_feet = feet_asked && !points.is_empty();
        let height_skipped = (feet_asked && !by_feet).then(|| HELD_NO_FEET.to_string());
        let rise = offset_by(if by_feet { low(theirs) - low(&mine) } else { theirs[head].1[2] - mine[head].1[2] }, options.held_offset);
        let lift = [theirs[pelvis].1[0] - mine[pelvis].1[0], theirs[pelvis].1[1] - mine[pelvis].1[1], rise];
        let (lift, turn) = stood(lean, lift, turn, mine[pelvis].1);
        let (moved, moved_grip) = build(lift, turn, &mut report)?;
        let after = worlds(skel, &moved[n - 1])?;
        let feet_inches = if points.is_empty() { 0. } else { low(&leaning(&after, lean)) - low(theirs) };
        report.held_pose = Some(HeldPose { moved_inches: sub(after[pelvis].1, mine[pelvis].1), head_bone: skel.names[head].clone(), feet_inches, turned_degrees: angle.to_degrees(), stood_degrees: lean_degrees(lean), turn_skipped, by_feet, height_skipped });
        frames = moved;
        report.off_hand = moved_grip;
    } else if options.floor_lift && !feet.is_empty() && export.bones.iter().any(|r| r.anchor.is_none() && driven[index.get(r.hero.as_str()).copied().unwrap_or(0)].is_some()) {
        // The feet and everything below them (toes): the lowest point over the
        // whole clip, the made clip's against the game's.
        let points: BTreeSet<usize> = feet.iter().flat_map(|&i| subtree(skel, i)).collect();
        let lowest = |frames: &[Vec<Local>]| -> Result<f64> {
            let mut low = f64::INFINITY;
            for frame in frames {
                let w = worlds(skel, frame)?;
                low = points.iter().map(|&i| w[i].1[2]).fold(low, f64::min);
            }
            Ok(low)
        };
        let theirs = game.iter().flat_map(|w| points.iter().map(move |&i| w[i].1[2])).fold(f64::INFINITY, f64::min);
        let before = lowest(&frames)?;
        let lift = theirs - before;
        if lift.is_finite() && lift != 0. {
            let (lifted, lifted_grip) = build([0., 0., lift], None, &mut report)?;
            // What the final frames hold (a fixed value put back to the
            // game's, for example, undoes it).
            let achieved = lowest(&lifted)? - before;
            if achieved.abs() > 1e-6 {
                report.floor_lift_inches = Some(achieved);
                frames = lifted;
                report.off_hand = lifted_grip;
            } else {
                build([0.; 3], None, &mut report)?;
                report.off_hand = grip;
            }
        } else {
            report.off_hand = grip;
        }
    } else {
        report.off_hand = grip;
    }
    // Feet: the lowest foot per frame against the game's.
    if !feet.is_empty() {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for f in 0..n {
            let w = worlds(skel, &frames[f])?;
            let mine = feet.iter().map(|&i| w[i].1[2]).fold(f64::INFINITY, f64::min);
            let theirs = feet.iter().map(|&i| game[f][i].1[2]).fold(f64::INFINITY, f64::min);
            low = low.min(mine - theirs);
            high = high.max(mine - theirs);
        }
        report.feet_offset_inches = Some((low, high));
    }
    Ok((frames, report))
}

/// The new frames for `clip` from `source`, another clip of the SAME
/// skeleton (the same tracks in the same order): every bone but the root
/// takes the source's own local values at the time `options.timing` gives
/// (fingers, weapon and helper bones as the source has them, by
/// construction), with the game clip's own size per bone; the root (root
/// motion) stays the game's. The placement is ONE rigid move of everything
/// that hangs from the root, the same for every frame: the held pose's move
/// and turn (`held_pose`, measured on the last frame, as `author` does) or
/// the floor lift (`floor_lift`). `loop_blend`, `in_place`, `Bones::Keyed`,
/// the off hand and the still-track switches are not used here: a still
/// track that moves is left to the encoder's switches.
pub fn copy(skel: &Skeleton, clip: &Clip, source: &Clip, options: Options) -> Result<(Vec<Vec<Local>>, Report)> {
    if clip.additive || source.additive {
        return Err("additive clips are not covered".into());
    }
    if clip.model_space_bones > 0 || source.model_space_bones > 0 {
        return Err("clips with model-space sampled bones are not covered".into());
    }
    let n = clip.frames.len();
    if (n < 2 && !(options.one_frame && n == 1)) || source.frames.is_empty() {
        return Err("needs a clip with at least two frames and a source with frames".into());
    }
    let tracks = skel.names.len();
    if clip.frames.iter().chain(&source.frames).any(|f| f.len() != tracks) {
        return Err("the clips' tracks do not match their skeleton".into());
    }
    if size_changes(clip) {
        return Err(crate::clip_making::SCALED.into());
    }
    let index: BTreeMap<&str, usize> = skel.names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
    let feet: Vec<usize> = ["ankle_L", "ankle_R"].iter().filter_map(|n| index.get(n).copied()).collect();
    let sized = sized_tracks(clip);
    if sized.iter().any(|s| *s) {
        // Only the places the move is measured on need the world maths.
        let placed: BTreeSet<usize> = [index.get("pelvis").copied(), head_bone(&skel.names)].into_iter().flatten().collect();
        if let Some((i, s)) = size_needed(skel, &sized, &placed, &feet) {
            let bone = if i == s { skel.names[i].clone() } else { format!("{} hangs below {}", skel.names[i], skel.names[s]) };
            return Err(format!("{} ({bone}).", crate::clip_making::SCALED_BONE));
        }
    }
    let mut report = Report::default();
    let clip_length = clip.duration;
    let length = source.duration;
    let times: Vec<f64> = if n == 1 { vec![0.] } else { (0..n).map(|f| f as f64 / (n - 1) as f64 * clip_length).collect() };
    let at: Vec<f64> = match options.timing {
        Timing::Stretch => {
            report.stretch = if clip_length > 0. { length / clip_length } else { 1. };
            if n == 1 { vec![length] } else { times.iter().map(|t| if clip_length > 0. { t / clip_length * length } else { 0. }).collect() }
        }
        Timing::Part { start } => {
            if !start.is_finite() || start < 0. || start + clip_length > length + 1e-6 {
                return Err(format!("{PART_TOO_LONG} (from {start:.3} s the clip needs {clip_length:.3} s, the action has {length:.3} s)"));
            }
            report.stretch = 1.;
            times.iter().map(|t| start + t).collect()
        }
        Timing::Hold { at } => {
            if !at.is_finite() || at < 0. || at > length + 1e-6 {
                return Err(format!("{HOLD_PAST_END} (at {at:.3} s, the action has {length:.3} s)"));
            }
            report.stretch = 1.;
            vec![at; n]
        }
    };
    report.source_span = (at[0], at[n - 1]);
    report.driven = skel.names.iter().enumerate().filter(|(i, _)| skel.parents[*i] >= 0).map(|(_, n)| n.clone()).collect();
    let mut frames: Vec<Vec<Local>> = (0..n)
        .map(|f| {
            let theirs = source.locals_at(at[f]);
            (0..tracks).map(|i| if skel.parents[i] < 0 { clip.frames[f][i] } else { Local { scale: clip.frames[f][i].scale, ..theirs[i] } }).collect()
        })
        .collect();
    let game: Vec<Vec<(Q, V)>> = clip.frames.iter().map(|f| worlds(skel, f)).collect::<Result<_>>()?;
    // ONE rigid move (and turn about `pivot`) of everything that hangs from a root.
    let place = |frames: &mut [Vec<Local>], lift: V, turn: Option<(Q, V)>| {
        for frame in frames.iter_mut() {
            for i in 0..tracks {
                let p = skel.parents[i];
                if p < 0 || skel.parents[p as usize] >= 0 {
                    continue;
                }
                let root = compose(None, &frame[p as usize]);
                let (mut q, mut w) = compose(Some(root), &frame[i]);
                if let Some((t, pivot)) = turn {
                    q = normalize(product(t, q));
                    w = add(pivot, rotate(t, sub(w, pivot)));
                }
                let (rotation, position) = relative(root, (q, add(w, lift)));
                frame[i] = Local { rotation, position, scale: frame[i].scale };
            }
        }
    };
    let held = if options.held_pose {
        match (index.get("pelvis").copied(), head_bone(&skel.names)) {
            (None, _) => {
                report.held_pose_skipped = Some(HELD_NO_PELVIS.into());
                None
            }
            (_, None) => {
                report.held_pose_skipped = Some(HELD_NO_HEAD.into());
                None
            }
            (Some(pelvis), Some(head)) => Some((pelvis, head)),
        }
    } else {
        None
    };
    if let Some((pelvis, head)) = held {
        let mine = worlds(skel, &frames[n - 1])?;
        let lean = options.facing.lean();
        let (angle, turn_skipped) = held_turn(options.facing, &skel.names, &mine, &leaning(&game[n - 1], lean));
        // Everything below is measured as the screen shows it (`Facing::TowardUpright`);
        // without a lean that is the hero's own space.
        let lean = lean.filter(|_| turn_skipped.is_none());
        let theirs = &leaning(&game[n - 1], lean);
        let turn = (angle != 0.).then(|| ([0., 0., (angle / 2.).sin(), (angle / 2.).cos()], mine[pelvis].1));
        // The height: the head at the game's head height, or the lowest foot
        // point on the game's (`HeldHeight`); a vertical turn keeps heights.
        let points: BTreeSet<usize> = feet.iter().flat_map(|&i| subtree(skel, i)).collect();
        let low = |w: &[(Q, V)]| points.iter().map(|&i| w[i].1[2]).fold(f64::INFINITY, f64::min);
        let feet_asked = options.held_height == HeldHeight::Feet;
        let by_feet = feet_asked && !points.is_empty();
        let height_skipped = (feet_asked && !by_feet).then(|| HELD_NO_FEET.to_string());
        let rise = offset_by(if by_feet { low(theirs) - low(&mine) } else { theirs[head].1[2] - mine[head].1[2] }, options.held_offset);
        let lift = [theirs[pelvis].1[0] - mine[pelvis].1[0], theirs[pelvis].1[1] - mine[pelvis].1[1], rise];
        let (lift, turn) = stood(lean, lift, turn, mine[pelvis].1);
        place(&mut frames, lift, turn);
        let after = worlds(skel, &frames[n - 1])?;
        let feet_inches = if points.is_empty() { 0. } else { low(&leaning(&after, lean)) - low(theirs) };
        report.held_pose = Some(HeldPose { moved_inches: sub(after[pelvis].1, mine[pelvis].1), head_bone: skel.names[head].clone(), feet_inches, turned_degrees: angle.to_degrees(), stood_degrees: lean_degrees(lean), turn_skipped, by_feet, height_skipped });
    } else if options.floor_lift && !feet.is_empty() {
        let points: BTreeSet<usize> = feet.iter().flat_map(|&i| subtree(skel, i)).collect();
        let lowest = |frames: &[Vec<Local>]| -> Result<f64> {
            let mut low = f64::INFINITY;
            for frame in frames {
                let w = worlds(skel, frame)?;
                low = points.iter().map(|&i| w[i].1[2]).fold(low, f64::min);
            }
            Ok(low)
        };
        let theirs = game.iter().flat_map(|w| points.iter().map(move |&i| w[i].1[2])).fold(f64::INFINITY, f64::min);
        let before = lowest(&frames)?;
        let lift = theirs - before;
        if lift.is_finite() && lift != 0. {
            place(&mut frames, [0., 0., lift], None);
            report.floor_lift_inches = Some(lowest(&frames)? - before);
        }
    }
    if !feet.is_empty() {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for f in 0..n {
            let w = worlds(skel, &frames[f])?;
            let mine = feet.iter().map(|&i| w[i].1[2]).fold(f64::INFINITY, f64::min);
            let theirs = feet.iter().map(|&i| game[f][i].1[2]).fold(f64::INFINITY, f64::min);
            low = low.min(mine - theirs);
            high = high.max(mine - theirs);
        }
        report.feet_offset_inches = Some((low, high));
    }
    Ok((frames, report))
}

/// The off arm the off-hand pass solves: the gun hand, the other hand, its
/// forearm and upper arm (each the nearest made bone above the one before),
/// and the bones that turn with each joint.
#[derive(Debug, Clone, PartialEq)]
pub struct Arm {
    pub gun: usize,
    pub hand: usize,
    pub elbow: usize,
    pub shoulder: usize,
    pub shoulder_tree: Vec<usize>,
    pub elbow_tree: Vec<usize>,
    pub hand_tree: Vec<usize>,
}

fn nearest(skel: &Skeleton, driven: &[bool], i: usize) -> Option<usize> {
    let mut p = skel.parents[i];
    while p >= 0 {
        if driven[p as usize] {
            return Some(p as usize);
        }
        p = skel.parents[p as usize];
    }
    None
}
fn ancestors(skel: &Skeleton, mut i: usize) -> Vec<usize> {
    let mut out = vec![i];
    while skel.parents[i] >= 0 {
        i = skel.parents[i] as usize;
        out.push(i);
    }
    out
}

/// The off arm from the hero's skeleton: the gun hand is the one made bone
/// that the gun's bones (names with "weapon") hang from; a gun that hangs
/// from both hands (two guns) or from neither (from the root) has none. The
/// off hand is the other made bone at the gun hand's depth whose forearm and
/// upper arm are made bones too, on another branch (the other arm, not a
/// leg: the deepest branch point wins, and a tie is no answer).
pub fn off_arm(skel: &Skeleton, driven: &[bool]) -> std::result::Result<Arm, &'static str> {
    let hands: BTreeSet<usize> = (0..skel.names.len()).filter(|&i| skel.names[i].to_ascii_lowercase().contains("weapon")).filter_map(|i| nearest(skel, driven, i)).collect();
    if hands.len() != 1 {
        return Err(OFF_HAND_NO_GUN_HAND);
    }
    let gun = *hands.iter().next().unwrap();
    // A hand ends its chain of made bones (the chest above an unmade arm is not one).
    if subtree(skel, gun).into_iter().any(|d| d != gun && driven[d]) {
        return Err(OFF_HAND_NO_GUN_HAND);
    }
    let Some(gun_elbow) = nearest(skel, driven, gun) else { return Err(OFF_HAND_NO_ARM) };
    let Some(gun_shoulder) = nearest(skel, driven, gun_elbow) else { return Err(OFF_HAND_NO_ARM) };
    let gun_line = ancestors(skel, gun);
    let mut best: Vec<(usize, usize, usize, usize)> = vec![];
    for h in 0..skel.names.len() {
        if !driven[h] || h == gun || depth(skel, h) != depth(skel, gun) || gun_line.contains(&h) || ancestors(skel, h).contains(&gun) {
            continue;
        }
        let Some(e) = nearest(skel, driven, h) else { continue };
        let Some(s) = nearest(skel, driven, e) else { continue };
        if e == gun_elbow || s == gun_shoulder || gun_line.contains(&s) {
            continue;
        }
        let Some(&branch) = ancestors(skel, s).iter().find(|a| gun_line.contains(a)) else { continue };
        best.push((depth(skel, branch), h, e, s));
    }
    let top = best.iter().map(|b| b.0).max().ok_or(OFF_HAND_NO_ARM)?;
    let chosen: Vec<_> = best.iter().filter(|b| b.0 == top).collect();
    if chosen.len() != 1 {
        return Err(OFF_HAND_NO_ARM);
    }
    let (_, hand, elbow, shoulder) = *chosen[0];
    let tree = |i: usize| subtree(skel, i).into_iter().collect::<Vec<_>>();
    Ok(Arm { gun, hand, elbow, shoulder, shoulder_tree: tree(shoulder), elbow_tree: tree(elbow), hand_tree: tree(hand) })
}

/// Where a two-bone arm reaches: the elbow and the hand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    pub elbow: V,
    pub hand: V,
    /// How far the hand stays from the target (0 when reached).
    pub miss: f64,
}

fn unit(v: V) -> Option<V> {
    let l = length(v);
    (l > 1e-12).then(|| [v[0] / l, v[1] / l, v[2] / l])
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn scale(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// The part of `v` across the unit axis `u`, as a unit vector, if any.
fn across(v: V, u: V) -> Option<V> {
    let w = sub(v, scale(u, dot(v, u)));
    (length(w) > 1e-6 * length(v).max(1.)).then(|| unit(w)).flatten()
}

/// Two-bone reach: shoulder `s`, elbow `e`, hand `h` (their distances are
/// the arm's lengths) towards `target`. The elbow stays on the side of the
/// line from the shoulder to the target that it has now; for an arm with no
/// side (straight, or bent exactly along that line) it takes the side of
/// `fallback` (the game's elbow offset from its shoulder in that frame).
/// Out of reach, the arm reaches as far as it goes along the same line.
pub fn reach(s: V, e: V, h: V, target: V, fallback: V) -> Reach {
    let (a, b) = (length(sub(e, s)), length(sub(h, e)));
    let to = sub(target, s);
    let d = length(to);
    let u = unit(to).or_else(|| unit(sub(h, s))).unwrap_or([1., 0., 0.]);
    let reach = d.clamp((a - b).abs(), a + b);
    let x = if reach > 1e-12 { (a * a - b * b + reach * reach) / (2. * reach) } else { 0. };
    let height = (a * a - x * x).max(0.).sqrt();
    let side = across(sub(e, s), u)
        .or_else(|| across(fallback, u))
        .or_else(|| across([0., 0., -1.], u))
        .or_else(|| across([1., 0., 0.], u))
        .unwrap_or([0., 1., 0.]);
    let elbow = add(add(s, scale(u, x)), scale(side, height));
    Reach { elbow, hand: add(s, scale(u, reach)), miss: (d - reach).abs() }
}

/// The smallest rotation taking the direction `from` onto `to`.
pub fn swing(from: V, to: V) -> Q {
    let (Some(a), Some(b)) = (unit(from), unit(to)) else { return [0., 0., 0., 1.] };
    let c = dot(a, b);
    if c < -1. + 1e-12 {
        let axis = unit(cross(a, [1., 0., 0.])).or_else(|| unit(cross(a, [0., 1., 0.]))).unwrap();
        return [axis[0], axis[1], axis[2], 0.];
    }
    let v = cross(a, b);
    normalize([v[0], v[1], v[2], 1. + c])
}

/// Turns the bones `tree` rigidly by `q` about the point `pivot`.
fn turn_about(new: &mut [(Q, V)], tree: &[usize], pivot: V, q: Q) {
    for &i in tree {
        new[i] = (normalize(product(q, new[i].0)), add(pivot, rotate(q, sub(new[i].1, pivot))));
    }
}

/// The start of the error when a part of the action is too short for the clip.
pub const PART_TOO_LONG: &str = "The part of the animation that plays does not fit: it starts too late for the clip's length";
/// `Timing::Hold` at a moment outside the action.
pub const HOLD_PAST_END: &str = "The moment to hold is past the end of the animation";

#[cfg(test)]
mod tests {
    use super::*;

    fn skel() -> Skeleton {
        Skeleton {
            id: "t".into(),
            names: ["root", "pelvis", "arm", "hand", "ik"].map(String::from).to_vec(),
            parents: vec![-1, 0, 1, 2, 0],
            reference: vec![Local::IDENTITY; 5],
        }
    }
    fn local(p: V) -> Local {
        Local { position: p, rotation: [0., 0., 0., 1.], scale: 1. }
    }
    fn row(hero: &str, anchor: Option<&str>) -> BoneRow {
        BoneRow { hero: hero.into(), source: hero.into(), anchor: anchor.map(String::from), keyed: true, bind_rotation: [0., 0., 0., 1.], shoulder_bridge: false }
    }
    fn export(name: &str, bones: Vec<BoneRow>, samples: Vec<Sample>) -> Export {
        Export { policy: POLICY.into(), action: name.into(), fps: 4., length: 1., bones, samples, unmatched_hero_bones: vec![], mode: "as_it_looks".into(), keyed_source_bones: vec![], feet: vec![] }
    }
    fn options() -> Options {
        Options { timing: Timing::Stretch, loop_blend: None, bones: Bones::All, in_place: false, hold_still_tracks: false, keep_fixed_values: false, floor_lift: false, off_hand: false, held_pose: false, facing: Facing::AsMade, held_height: HeldHeight::Head, held_offset: 0., one_frame: false, still_leaders: false }
    }
    fn turn(z: f64) -> Q {
        [0., 0., (z / 2.).sin(), (z / 2.).cos()]
    }

    #[test]
    fn a_rest_action_gives_the_bind_pose_and_ik_targets_follow_their_hand() {
        let s = skel();
        let mut frames = vec![];
        for f in 0..3 {
            let a = (f as f64 * 15f64).to_radians();
            let arm = Local { position: [0., 0., 10.], rotation: turn(a), scale: 1. };
            let b = (f as f64 * 10f64).to_radians();
            let hand = Local { position: [5., 0., 0.], rotation: [(b / 2.).sin(), 0., 0., (b / 2.).cos()], scale: 1. };
            let mut pose = vec![local([0.; 3]), local([0., 0., 40.]), arm, hand, Local::IDENTITY];
            let w = worlds(&s, &pose).unwrap();
            pose[4] = Local { position: w[3].1, rotation: w[3].0, scale: 1. };
            frames.push(pose);
        }
        let clip = Clip { skeleton: "t".into(), duration: 1., additive: false, frames, root_motion: vec![], model_space_bones: 0 };
        let still = SampleBone { y: [0., 0., 0., 1.], delta: [0., 0., 0., 1.], position: None };
        let mut bones = BTreeMap::new();
        bones.insert("pelvis".to_string(), SampleBone { position: Some([0., 0., 40.]), ..still });
        bones.insert("arm".to_string(), still);
        let e = export("rest", vec![row("pelvis", None), row("arm", Some("pelvis"))], vec![Sample { time: 0., bones: bones.clone() }, Sample { time: 1., bones }]);
        let (out, report) = author(&s, &clip, &e, &[(false, false); 5], options()).unwrap();
        assert_eq!(report.followers.len(), 1, "{report:?}");
        assert_eq!(report.followers[0].1, "hand");
        assert_eq!(report.kept, vec!["hand".to_string()]);
        for f in 0..3 {
            let w = worlds(&s, &out[f]).unwrap();
            assert!(degrees(w[2].0, [0., 0., 0., 1.]) < 1e-9, "the arm is at its bind rotation");
            assert!(length(sub(w[4].1, w[3].1)) < 1e-9 && degrees(w[4].0, w[3].0) < 1e-9, "the IK target is on the hand");
        }
    }

    /// The skeleton of `skel` with a prop on the root (sized `size(frame)`)
    /// and a tip on the prop held on the hand, and a rest action of pelvis and arm.
    fn propped(size: &dyn Fn(usize) -> f64) -> (Skeleton, Clip, Export) {
        let mut s = skel();
        s.names.extend(["prop", "tip"].map(String::from));
        s.parents.extend([0, 5]);
        s.reference = vec![Local::IDENTITY; 7];
        let mut frames = vec![];
        for f in 0..3 {
            let a = (f as f64 * 15f64).to_radians();
            let arm = Local { position: [0., 0., 10.], rotation: turn(a), scale: 1. };
            let hand = local([5., 0., 0.]);
            // The pelvis bobs, so the prop holds still only against the root.
            let mut pose = vec![local([0.; 3]), local([0., 0., 40. + 2. * f as f64]), arm, hand, Local::IDENTITY, Local { scale: size(f), ..Local::IDENTITY }, Local::IDENTITY];
            let w = worlds(&s, &pose).unwrap();
            pose[4] = Local { position: w[3].1, rotation: w[3].0, scale: 1. };
            pose[6] = Local { position: w[3].1, rotation: w[3].0, scale: 1. };
            frames.push(pose);
        }
        let clip = Clip { skeleton: "t".into(), duration: 1., additive: false, frames, root_motion: vec![], model_space_bones: 0 };
        let still = SampleBone { y: [0., 0., 0., 1.], delta: [0., 0., 0., 1.], position: None };
        let mut bones = BTreeMap::new();
        bones.insert("pelvis".to_string(), SampleBone { position: Some([0., 0., 40.]), ..still });
        bones.insert("arm".to_string(), still);
        let e = export("rest", vec![row("pelvis", None), row("arm", Some("pelvis"))], vec![Sample { time: 0., bones: bones.clone() }, Sample { time: 1., bones }]);
        (s, clip, e)
    }

    #[test]
    fn a_steady_size_is_kept_and_a_bone_below_a_sized_bone_never_follows() {
        let (s, clip, e) = propped(&|_| 0.5);
        let (out, report) = author(&s, &clip, &e, &[(false, false); 7], options()).unwrap();
        let followers: Vec<&str> = report.followers.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(followers, ["ik"], "the tip hangs below the sized prop: {report:?}");
        for f in 0..3 {
            assert_eq!(out[f][5], clip.frames[f][5], "the prop keeps the game's values and size");
            assert_eq!(out[f][6], clip.frames[f][6], "the tip keeps the game's local values");
            assert!(out[f].iter().enumerate().all(|(i, l)| l.scale == clip.frames[f][i].scale));
        }
        // Without a size the tip follows the hand like the IK target.
        let (s, clip, e) = propped(&|_| 1.);
        let (_, report) = author(&s, &clip, &e, &[(false, false); 7], options()).unwrap();
        assert_eq!(report.followers.len(), 2, "{report:?}");
    }

    #[test]
    fn a_placed_bone_at_or_below_a_sized_bone_or_a_changing_size_is_refused() {
        let error = |bone: usize, size: f64| {
            let (s, mut clip, e) = propped(&|_| 1.);
            clip.frames.iter_mut().for_each(|f| f[bone].scale = size);
            author(&s, &clip, &e, &[(false, false); 7], options()).unwrap_err()
        };
        assert_eq!(error(2, 0.5), format!("{} (arm).", crate::clip_making::SCALED_BONE));
        assert_eq!(error(0, 0.5), format!("{} (pelvis hangs below root).", crate::clip_making::SCALED_BONE));
        let (s, clip, e) = propped(&|f| 0.5 + 0.1 * f as f64);
        assert_eq!(author(&s, &clip, &e, &[(false, false); 7], options()).unwrap_err(), crate::clip_making::SCALED);
        assert!(size_changes(&clip) && !size_changes(&propped(&|_| 0.5).1));
    }

    #[test]
    fn in_place_removes_the_straight_line_drift_and_keeps_height_and_sway() {
        let s = skel();
        let frames: Vec<Vec<Local>> = (0..5).map(|_| vec![local([0.; 3]), local([0., 0., 40.]), local([0., 0., 10.]), local([5., 0., 0.]), Local::IDENTITY]).collect();
        let clip = Clip { skeleton: "t".into(), duration: 1., additive: false, frames, root_motion: vec![], model_space_bones: 0 };
        let still = SampleBone { y: [0., 0., 0., 1.], delta: [0., 0., 0., 1.], position: None };
        let samples: Vec<Sample> = (0..5)
            .map(|k| {
                let t = k as f64 / 4.;
                let sway = 2. * (std::f64::consts::PI * 2. * t).sin();
                let mut bones = BTreeMap::new();
                bones.insert("pelvis".to_string(), SampleBone { position: Some([3. + 40. * t, sway, 40. + (std::f64::consts::PI * 4. * t).cos()]), ..still });
                Sample { time: t, bones }
            })
            .collect();
        let e = export("walk", vec![row("pelvis", None)], samples);
        let (out, report) = author(&s, &clip, &e, &[(false, false); 5], Options { in_place: true, ..options() }).unwrap();
        assert_eq!(report.drift_removed.len(), 1);
        assert!((report.drift_removed[0].1[0] - 40.).abs() < 1e-9);
        for (k, f) in out.iter().enumerate() {
            let t = k as f64 / 4.;
            let p = f[1].position;
            assert!((p[0] - 3.).abs() < 1e-9, "forward travel removed, the first frame's place kept: {p:?}");
            assert!((p[1] - 2. * (std::f64::consts::PI * 2. * t).sin()).abs() < 1e-9, "sway kept");
            assert!((p[2] - 40. - (std::f64::consts::PI * 4. * t).cos()).abs() < 1e-9, "height kept");
        }
    }

    /// The game holds the pelvis rotation still; the action turns it.
    fn turning() -> (Skeleton, Clip, Export) {
        let s = skel();
        let frames: Vec<Vec<Local>> = (0..5).map(|_| vec![local([0.; 3]), local([0., 0., 40.]), local([0., 0., 10.]), local([5., 0., 0.]), local([5., 0., 50.])]).collect();
        let clip = Clip { skeleton: "t".into(), duration: 1., additive: false, frames, root_motion: vec![], model_space_bones: 0 };
        let samples: Vec<Sample> = (0..5)
            .map(|k| {
                let t = k as f64 / 4.;
                let q = turn(0.2 + 0.3 * t);
                let mut bones = BTreeMap::new();
                bones.insert("pelvis".to_string(), SampleBone { y: q, delta: q, position: Some([0., 0., 40.]) });
                bones.insert("arm".to_string(), SampleBone { y: [0., 0., 0., 1.], delta: q, position: None });
                Sample { time: t, bones }
            })
            .collect();
        (s, clip, export("turn", vec![row("pelvis", None), row("arm", Some("pelvis"))], samples))
    }

    #[test]
    fn still_tracks_move_when_allowed_and_are_held_otherwise() {
        let (s, clip, e) = turning();
        let still = [(false, false), (true, true), (false, false), (false, false), (false, false)];
        // Allowed: the pelvis turns over the clip.
        let (out, report) = author(&s, &clip, &e, &still, options()).unwrap();
        assert!(degrees(out[4][1].rotation, out[0][1].rotation) > 10.);
        assert!(report.held_still.is_empty());
        // Held: one rotation, the first frame's; the arm still points where the action puts it.
        let (out, report) = author(&s, &clip, &e, &still, Options { hold_still_tracks: true, ..options() }).unwrap();
        assert!(out.iter().all(|f| degrees(f[1].rotation, out[0][1].rotation) < 1e-9));
        assert!((degrees(out[0][1].rotation, turn(0.2))) < 1e-9, "the first frame's rotation");
        let w = worlds(&s, &out[4]).unwrap();
        assert!(degrees(w[2].0, turn(0.5)) < 1e-9, "the arm takes its own world rotation");
        assert_eq!(report.held_still, vec!["pelvis".to_string()]);
    }

    #[test]
    fn still_tracks_that_do_not_move_take_a_new_value_or_keep_the_games() {
        let (s, clip, mut e) = turning();
        for sample in &mut e.samples {
            let q = turn(0.4);
            sample.bones.insert("pelvis".into(), SampleBone { y: q, delta: q, position: Some([0., 0., 40.]) });
        }
        let still = [(false, false), (true, true), (false, false), (false, false), (false, false)];
        let (out, report) = author(&s, &clip, &e, &still, options()).unwrap();
        assert!(degrees(out[2][1].rotation, turn(0.4)) < 1e-9, "a new fixed value");
        assert!(report.kept_game_fixed.is_empty());
        let (out, report) = author(&s, &clip, &e, &still, Options { keep_fixed_values: true, ..options() }).unwrap();
        assert!(degrees(out[2][1].rotation, [0., 0., 0., 1.]) < 1e-9, "the game's value");
        assert_eq!(report.kept_game_fixed, vec!["pelvis".to_string()]);
    }

    #[test]
    fn timing_stretches_or_plays_a_part_at_its_own_speed() {
        let (s, clip, mut e) = turning();
        e.length = 2.;
        for (k, sample) in e.samples.iter_mut().enumerate() {
            sample.time = k as f64 / 2.;
        }
        let (_, report) = author(&s, &clip, &e, &[(false, false); 5], options()).unwrap();
        assert!((report.stretch - 2.).abs() < 1e-12 && report.source_span == (0., 2.));
        let (_, report) = author(&s, &clip, &e, &[(false, false); 5], Options { timing: Timing::Part { start: 0.5 }, ..options() }).unwrap();
        assert_eq!((report.stretch, report.source_span), (1., (0.5, 1.5)));
        let error = author(&s, &clip, &e, &[(false, false); 5], Options { timing: Timing::Part { start: 1.5 }, ..options() }).unwrap_err();
        assert!(error.starts_with(PART_TOO_LONG), "{error}");
    }

    #[test]
    fn a_loop_blend_closes_the_gap() {
        let (s, clip, e) = turning();
        let (out, report) = author(&s, &clip, &e, &[(false, false); 5], Options { loop_blend: Some(0.5), ..options() }).unwrap();
        assert!((report.loop_gap_degrees - 0.3f64.to_degrees()).abs() < 1e-6);
        assert!(degrees(out[4][1].rotation, out[0][1].rotation) < 1e-9);
    }

    fn close(a: V, b: V) -> bool {
        length(sub(a, b)) < 1e-9
    }

    /// root, pelvis, leg, foot (ankle) and a toe below it. The game stands the
    /// foot at 0 and the toe at -1; the action bobs the pelvis at 37..38.5,
    /// under a root that turns and moves forward.
    fn standing() -> (Skeleton, Clip, Export) {
        let s = Skeleton { id: "t".into(), names: ["root", "pelvis", "leg", "foot", "toe"].map(String::from).to_vec(), parents: vec![-1, 0, 1, 2, 3], reference: vec![Local::IDENTITY; 5] };
        let frames: Vec<Vec<Local>> = (0..5)
            .map(|f| {
                let root = Local { position: [f as f64 * 3., 0., 0.], rotation: turn(f as f64 * 0.1), scale: 1. };
                vec![root, local([0., 0., 40.]), local([0., 0., -20.]), local([0., 0., -20.]), local([5., 0., -1.])]
            })
            .collect();
        let clip = Clip { skeleton: "t".into(), duration: 1., additive: false, frames, root_motion: vec![], model_space_bones: 0 };
        let heights = [38., 37., 38.5, 37.5, 38.];
        let still = SampleBone { y: [0., 0., 0., 1.], delta: [0., 0., 0., 1.], position: None };
        let samples = (0..5)
            .map(|k| {
                let mut bones = BTreeMap::new();
                bones.insert("pelvis".to_string(), SampleBone { position: Some([0., 0., heights[k]]), ..still });
                Sample { time: k as f64 / 4., bones }
            })
            .collect();
        let mut e = export("stand", vec![row("pelvis", None)], samples);
        e.feet = vec!["foot".into()];
        (s, clip, e)
    }

    #[test]
    fn the_floor_lift_is_one_lift_for_the_whole_clip_from_the_lowest_points() {
        let (s, clip, e) = standing();
        let still = [(false, false); 5];
        let (plain, report) = author(&s, &clip, &e, &still, options()).unwrap();
        assert_eq!(report.floor_lift_inches, None, "off: nothing lifted");
        let (lifted, report) = author(&s, &clip, &e, &still, Options { floor_lift: true, ..options() }).unwrap();
        // The made toe's lowest is 37 - 41 = -4, the game's -1: a lift of 3.
        assert!((report.floor_lift_inches.unwrap() - 3.).abs() < 1e-9, "{report:?}");
        for f in 0..5 {
            let (a, b) = (worlds(&s, &plain[f]).unwrap(), worlds(&s, &lifted[f]).unwrap());
            assert!(close(b[1].1, add(a[1].1, [0., 0., 3.])), "the body is lifted by 3 in model space in every frame");
            assert_eq!(plain[f][0], lifted[f][0], "root motion untouched");
            assert_eq!(&plain[f][2..], &lifted[f][2..], "the tracks below keep their values");
        }
        let lowest = (0..5).map(|f| worlds(&s, &lifted[f]).unwrap()[4].1[2]).fold(f64::INFINITY, f64::min);
        assert!((lowest + 1.).abs() < 1e-9, "the lowest toe is the game's lowest");
        // The user's own bobbing stays: the height changes keep their size.
        let z = |f: usize| worlds(&s, &lifted[f]).unwrap()[1].1[2];
        assert!((z(1) - z(0) + 1.).abs() < 1e-9 && (z(2) - z(1) - 1.5).abs() < 1e-9);
        // A still pelvis position the game's value is kept for (the fixed-value
        // switch off) gives no lift at all.
        let mut flat = e.clone();
        for sample in &mut flat.samples {
            sample.bones.get_mut("pelvis").unwrap().position = Some([0., 0., 38.]);
        }
        let held = [(false, false), (false, true), (false, false), (false, false), (false, false)];
        let (_, report) = author(&s, &clip, &flat, &held, Options { floor_lift: true, keep_fixed_values: true, ..options() }).unwrap();
        assert_eq!(report.floor_lift_inches, None, "{report:?}");
    }

    /// `standing` with a head on the pelvis (30 above it in the game's clip)
    /// and an action that holds the pelvis low and to the side, as a seated
    /// pose would.
    fn seated(frames: usize) -> (Skeleton, Clip, Export) {
        let (mut s, mut clip, mut e) = standing();
        s.names.push("head".into());
        s.parents.push(1);
        s.reference.push(Local::IDENTITY);
        clip.frames.truncate(frames);
        for frame in &mut clip.frames {
            frame[0] = Local::IDENTITY;
            frame.push(local([0., 0., 30.]));
        }
        for (k, sample) in e.samples.iter_mut().enumerate() {
            sample.bones.get_mut("pelvis").unwrap().position = Some([10., 5., 20. + k as f64]);
        }
        (s, clip, e)
    }

    #[test]
    fn a_held_pose_is_moved_once_so_the_head_and_pelvis_stand_where_the_games_do() {
        let (s, clip, e) = seated(5);
        let still = [(false, false); 6];
        let (plain, _) = author(&s, &clip, &e, &still, options()).unwrap();
        let (held, report) = author(&s, &clip, &e, &still, Options { floor_lift: true, held_pose: true, ..options() }).unwrap();
        assert_eq!(report.floor_lift_inches, None, "no floor lift for a held pose");
        let moved = report.held_pose.clone().unwrap();
        assert_eq!(moved.head_bone, "head");
        // The last frame's pelvis is at (10, 5, 24): over the game's (0, 0) and the head at 70.
        assert!(close(moved.moved_inches, [-10., -5., 16.]), "{moved:?}");
        assert!(moved.feet_inches.abs() < 1e-9, "the feet end where the game's do here: {moved:?}");
        let last = worlds(&s, &held[4]).unwrap();
        assert!(close(last[1].1, [0., 0., 40.]) && (last[5].1[2] - 70.).abs() < 1e-9);
        for f in 0..5 {
            let (a, b) = (worlds(&s, &plain[f]).unwrap(), worlds(&s, &held[f]).unwrap());
            assert!(close(b[1].1, add(a[1].1, [-10., -5., 16.])), "one move for every frame");
            assert_eq!(plain[f][0], held[f][0], "root motion untouched");
        }
        // Without a head bone the floor lift applies, with the reason.
        let (mut headless, clip, e) = seated(5);
        headless.names[5] = "helmet".into();
        let (_, report) = author(&headless, &clip, &e, &still, Options { floor_lift: true, held_pose: true, ..options() }).unwrap();
        assert_eq!((report.held_pose.is_none(), report.held_pose_skipped.as_deref()), (true, Some(HELD_NO_HEAD)));
        assert!(report.floor_lift_inches.is_some());
        // The head rule: `head`, else exactly one bone ending in `_head`.
        let names = |v: &[&str]| v.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(head_bone(&names(&["root", "x_head", "head"])), Some(2));
        assert_eq!(head_bone(&names(&["root", "x_head"])), Some(1));
        assert_eq!(head_bone(&names(&["root", "x_head", "y_head"])), None);
    }

    /// `seated` with the leg driven level (a crouch: the foot at the pelvis's
    /// height), onto a game pose whose pelvis stands at `pelvis` inches (40:
    /// standing, the feet on the floor; higher: a leap).
    fn crouched_onto(pelvis: f64) -> (Skeleton, Clip, Export) {
        let (s, mut clip, mut e) = seated(5);
        for frame in &mut clip.frames {
            frame[1] = local([0., 0., pelvis]);
        }
        e.bones.push(row("leg", None));
        e.feet = vec!["foot".into()];
        let level = [std::f64::consts::FRAC_PI_4.sin(), 0., 0., std::f64::consts::FRAC_PI_4.cos()];
        for sample in &mut e.samples {
            sample.bones.insert("leg".into(), SampleBone { y: level, delta: level, position: None });
        }
        (s, clip, e)
    }
    fn lowest_foot(w: &[(Q, V)]) -> f64 {
        [3, 4].iter().map(|&i| w[i].1[2]).fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn a_held_pose_can_stand_with_its_feet_where_the_games_feet_are() {
        let still = [(false, false); 6];
        for pelvis in [40., 60.] {
            let (s, clip, e) = crouched_onto(pelvis);
            let game_low = lowest_foot(&worlds(&s, &clip.frames[4]).unwrap());
            let held = Options { floor_lift: true, held_pose: true, ..options() };
            // Today's head rule: the default, its numbers unchanged by the new option.
            let (head, report) = author(&s, &clip, &e, &still, held).unwrap();
            let (same, again) = author(&s, &clip, &e, &still, Options { held_height: HeldHeight::Head, ..held }).unwrap();
            assert_eq!((head.clone(), report.held_pose.clone()), (same, again.held_pose.clone()));
            let by_head = report.held_pose.unwrap();
            assert!(!by_head.by_feet && by_head.height_skipped.is_none());
            let json = serde_json::to_string(&by_head).unwrap();
            assert!(!json.contains("by_feet") && !json.contains("height_skipped"), "the head rule reports as before: {json}");
            assert!(by_head.feet_inches > 5., "a crouch held at the head's height leaves its feet above the game's: {by_head:?}");
            // The feet rule: the lowest foot point on the game's lowest, the pelvis over the game's.
            let (feet, report) = author(&s, &clip, &e, &still, Options { held_height: HeldHeight::Feet, ..held }).unwrap();
            let by_feet = report.held_pose.unwrap();
            assert!(by_feet.by_feet && by_feet.feet_inches.abs() < 1e-9, "{by_feet:?}");
            let last = worlds(&s, &feet[4]).unwrap();
            assert!((lowest_foot(&last) - game_low).abs() < 1e-9, "on the game's lowest foot ({pelvis} in)");
            assert!(close([last[1].1[0], last[1].1[1], 0.], [0., 0., 0.]), "the pelvis over the game's");
            assert!((by_feet.moved_inches[2] - (by_head.moved_inches[2] - by_head.feet_inches)).abs() < 1e-9, "only the height differs");
            assert_eq!((by_feet.moved_inches[0], by_feet.moved_inches[1]), (by_head.moved_inches[0], by_head.moved_inches[1]));
            for f in 0..5 {
                assert_eq!(feet[f][0], head[f][0], "root motion untouched");
            }
        }
        // Without foot bones the head rule applies, with the reason.
        let (s, clip, mut e) = crouched_onto(40.);
        e.feet.clear();
        let (_, report) = author(&s, &clip, &e, &still, Options { floor_lift: true, held_pose: true, held_height: HeldHeight::Feet, ..options() }).unwrap();
        let moved = report.held_pose.unwrap();
        assert_eq!((moved.by_feet, moved.height_skipped.as_deref()), (false, Some(HELD_NO_FEET)));
    }

    /// Only the bones the animation moves (`Bones::Keyed`), with an animation that does not move the
    /// pelvis or the legs: they keep the hero's own held pose, so neither height rule nor the offset
    /// moves anything, the feet end where the hero's do and the report says so (no feet line).
    #[test]
    fn a_held_pose_of_only_the_bones_the_animation_moves_keeps_the_heros_feet() {
        let still = [(false, false); 6];
        let (s, mut clip, mut e) = seated(5);
        // The game's head turns on its own, so nothing of the body follows it rigidly.
        for (f, frame) in clip.frames.iter_mut().enumerate() {
            frame[5].rotation = turn(f as f64 * 0.2);
        }
        e.feet = vec!["foot".into()];
        e.bones[0].keyed = false;
        e.bones.push(row("head", Some("pelvis")));
        let nod = turn(0.3);
        for sample in &mut e.samples {
            sample.bones.insert("head".into(), SampleBone { y: nod, delta: nod, position: None });
        }
        let game: Vec<Vec<(Q, V)>> = clip.frames.iter().map(|f| worlds(&s, f).unwrap()).collect();
        for rule in [HeldHeight::Head, HeldHeight::Feet] {
            for offset in [0., 11., -11.] {
                let (out, report) = author(&s, &clip, &e, &still, Options { bones: Bones::Keyed, floor_lift: true, held_pose: true, held_height: rule, held_offset: offset, ..options() }).unwrap();
                assert_eq!(report.driven, vec!["head".to_string()]);
                let held = report.held_pose.unwrap();
                assert!(held.feet_inches.abs() < 1e-9 && close(held.moved_inches, [0.; 3]), "{rule:?} {offset}: {held:?}");
                for f in 0..5 {
                    let w = worlds(&s, &out[f]).unwrap();
                    for bone in [1, 2, 3, 4] {
                        assert!(close(w[bone].1, game[f][bone].1), "{rule:?} {offset}: {} stays the hero's", s.names[bone]);
                    }
                    assert!(degrees(w[5].0, game[f][5].0) > 1., "the head is the animation's");
                }
            }
        }
    }

    #[test]
    fn a_held_pose_moves_higher_or_lower_by_its_offset_after_either_rule() {
        let still = [(false, false); 6];
        let (s, clip, e) = crouched_onto(40.);
        for rule in [HeldHeight::Head, HeldHeight::Feet] {
            let held = Options { floor_lift: true, held_pose: true, held_height: rule, ..options() };
            assert_eq!(held.held_offset, 0., "no offset unless set");
            let (plain, report) = author(&s, &clip, &e, &still, held).unwrap();
            let (raised, raised_report) = author(&s, &clip, &e, &still, Options { held_offset: 3.5, ..held }).unwrap();
            let (a, b) = (report.held_pose.unwrap(), raised_report.held_pose.unwrap());
            assert!((b.moved_inches[2] - a.moved_inches[2] - 3.5).abs() < 1e-9, "{rule:?}: {a:?} {b:?}");
            assert_eq!((b.moved_inches[0], b.moved_inches[1]), (a.moved_inches[0], a.moved_inches[1]));
            assert!((b.feet_inches - a.feet_inches - 3.5).abs() < 1e-9, "the feet go up with it");
            for f in 0..5 {
                let (p, r) = (worlds(&s, &plain[f]).unwrap(), worlds(&s, &raised[f]).unwrap());
                assert!((r[1].1[2] - p[1].1[2] - 3.5).abs() < 1e-9, "every frame 3.5 in higher");
            }
            let (lowered, _) = author(&s, &clip, &e, &still, Options { held_offset: -2., ..held }).unwrap();
            assert!((worlds(&s, &lowered[4]).unwrap()[1].1[2] - worlds(&s, &plain[4]).unwrap()[1].1[2] + 2.).abs() < 1e-9);
        }
        // Without the held move the offset does nothing.
        let (floor, _) = author(&s, &clip, &e, &still, Options { floor_lift: true, ..options() }).unwrap();
        let (same, _) = author(&s, &clip, &e, &still, Options { floor_lift: true, held_offset: 3.5, ..options() }).unwrap();
        assert_eq!(floor, same);
    }

    /// One moment held (a menu clip's Hold): the feet the report measures follow
    /// the height rule and the offset, like the held move itself.
    #[test]
    fn a_held_moment_reports_its_feet_where_the_height_choice_puts_them() {
        let still = [(false, false); 6];
        let (s, clip, e) = crouched_onto(40.);
        let held = Options { floor_lift: true, held_pose: true, timing: Timing::Hold { at: 0.5 }, ..options() };
        let feet = |o: Options| author(&s, &clip, &e, &still, o).unwrap().1.feet_offset_inches.unwrap();
        let head = feet(held);
        let by_feet = feet(Options { held_height: HeldHeight::Feet, ..held });
        let raised = feet(Options { held_height: HeldHeight::Feet, held_offset: 11., ..held });
        assert!((head.0 - by_feet.0).abs() > 1., "{head:?} {by_feet:?}");
        assert!((raised.0 - by_feet.0 - 11.).abs() < 1e-6, "{raised:?} {by_feet:?}");
    }

    #[test]
    fn a_turned_held_pose_on_its_feet_keeps_its_heights_and_its_place() {
        let (s, clip, mut e) = shouldered(5);
        let still = [(false, false); 9];
        e.feet = vec!["foot".into()];
        let held = Options { floor_lift: true, held_pose: true, held_height: HeldHeight::Feet, ..options() };
        let (_, report) = author(&s, &clip, &e, &still, held).unwrap();
        let plain = report.held_pose.unwrap();
        let (turned, report) = author(&s, &clip, &e, &still, Options { facing: Facing::Turned(174.), ..held }).unwrap();
        let moved = report.held_pose.unwrap();
        assert!(moved.by_feet && (moved.turned_degrees - 174.).abs() < 1e-9);
        assert!(close(moved.moved_inches, plain.moved_inches) && moved.feet_inches.abs() < 1e-9, "{moved:?} {plain:?}");
        let last = worlds(&s, &turned[4]).unwrap();
        assert!(close([last[1].1[0], last[1].1[1], 0.], [0., 0., 0.]));
    }

    /// `seated` with a chest on the pelvis and the two shoulder joints on the
    /// chest. The game's own pose faces 0.3 rad to the left; the action turns
    /// the body 2 rad to the left and walks the pelvis forward.
    fn shouldered(frames: usize) -> (Skeleton, Clip, Export) {
        let (mut s, mut clip, mut e) = seated(frames);
        for (name, parent) in [("chest", 1), (SHOULDERS.0, 6), (SHOULDERS.1, 6)] {
            s.names.push(name.into());
            s.parents.push(parent);
            s.reference.push(Local::IDENTITY);
        }
        for frame in &mut clip.frames {
            frame[1].rotation = turn(0.3);
            frame.extend([local([0., 0., 10.]), local([0., 6., 0.]), local([0., -6., 0.])]);
        }
        e.bones.push(row("chest", Some("pelvis")));
        for (k, sample) in e.samples.iter_mut().enumerate() {
            let pelvis = sample.bones.get_mut("pelvis").unwrap();
            pelvis.y = turn(2.);
            pelvis.delta = turn(2.);
            pelvis.position = Some([10. + k as f64, 5., 20. + k as f64]);
            sample.bones.insert("chest".into(), SampleBone { y: [0., 0., 0., 1.], delta: turn(2.), position: None });
        }
        (s, clip, e)
    }
    fn faces(w: &[(Q, V)]) -> f64 {
        chest_facing(w[7].1, w[8].1).unwrap()
    }

    #[test]
    fn a_held_pose_is_turned_once_so_its_chest_faces_where_the_games_does() {
        let (s, clip, e) = shouldered(5);
        let still = [(false, false); 9];
        let held = Options { floor_lift: true, held_pose: true, ..options() };
        let (plain, report) = author(&s, &clip, &e, &still, held).unwrap();
        let unturned = report.held_pose.unwrap();
        assert_eq!((unturned.turned_degrees, unturned.turn_skipped.clone()), (0., None));
        assert!(!serde_json::to_string(&unturned).unwrap().contains("turn"), "a pose that is not turned reports as before");
        assert!((faces(&worlds(&s, &plain[4]).unwrap()) - 2.).abs() < 1e-9, "as the action has it");
        let (turned, report) = author(&s, &clip, &e, &still, Options { facing: Facing::AsGame, ..held }).unwrap();
        let moved = report.held_pose.unwrap();
        assert!((moved.turned_degrees - (0.3f64 - 2.).to_degrees()).abs() < 1e-9 && moved.turn_skipped.is_none(), "{moved:?}");
        assert!(close(moved.moved_inches, unturned.moved_inches), "the move is the same with the turn");
        // One turn about the pelvis of the last frame: every frame is the unturned one turned about that point.
        let pivot = worlds(&s, &plain[4]).unwrap()[1].1;
        let by = turn(0.3 - 2.);
        for f in 0..5 {
            let (a, b) = (worlds(&s, &plain[f]).unwrap(), worlds(&s, &turned[f]).unwrap());
            for i in 1..9 {
                assert!(close(b[i].1, add(pivot, rotate(by, sub(a[i].1, pivot)))), "frame {f} {}", s.names[i]);
                assert!(degrees(b[i].0, product(by, a[i].0)) < 1e-6, "frame {f} {}", s.names[i]);
            }
            assert!((faces(&b) - 0.3).abs() < 1e-9, "frame {f}");
            assert_eq!(plain[f][0], turned[f][0], "root motion untouched");
        }
        let last = worlds(&s, &turned[4]).unwrap();
        assert!(close(last[1].1, [0., 0., 40.]) && (last[5].1[2] - 70.).abs() < 1e-9, "the pelvis and the head stand where the game's do");
        // A given angle turns by that much.
        let (given, report) = author(&s, &clip, &e, &still, Options { facing: Facing::Turned(90.), ..held }).unwrap();
        assert!((report.held_pose.unwrap().turned_degrees - 90.).abs() < 1e-9);
        assert!((faces(&worlds(&s, &given[4]).unwrap()) - (2. + std::f64::consts::FRAC_PI_2 - std::f64::consts::TAU)).abs() < 1e-9);
        // A pelvis whose rotation the game holds still: the bones that take their own world rotation turn too.
        let mut fixed = still;
        fixed[1].0 = true;
        let (rigid, report) = author(&s, &clip, &e, &fixed, Options { facing: Facing::AsGame, hold_still_tracks: true, ..held }).unwrap();
        assert!(report.held_still.contains(&"pelvis".to_string()), "{report:?}");
        assert!((faces(&worlds(&s, &rigid[4]).unwrap()) - 0.3).abs() < 1e-9);
        // A clip of one frame.
        let (s1, clip1, e1) = shouldered(1);
        let (one, report) = author(&s1, &clip1, &e1, &still, Options { facing: Facing::AsGame, one_frame: true, ..held }).unwrap();
        assert!((report.held_pose.unwrap().turned_degrees - (0.3f64 - 2.).to_degrees()).abs() < 1e-9);
        assert!((faces(&worlds(&s1, &one[0]).unwrap()) - 0.3).abs() < 1e-9);
    }

    #[test]
    fn a_held_pose_turned_toward_a_camera_shows_its_chest_to_it_from_where_the_pelvis_stands() {
        let (s, clip, e) = shouldered(5);
        let still = [(false, false); 9];
        let held = Options { floor_lift: true, held_pose: true, ..options() };
        let (plain, report) = author(&s, &clip, &e, &still, held).unwrap();
        let unturned = report.held_pose.unwrap();
        // The pelvis ends on the game's at (0, 0): a camera at (-10, 10) is
        // 135° to the left of forward, seen from there; its height plays no part.
        let (toward, report) = author(&s, &clip, &e, &still, Options { facing: Facing::Toward(Some([-10., 10., 90.])), ..held }).unwrap();
        let moved = report.held_pose.unwrap();
        let want = 0.75 * std::f64::consts::PI;
        let last = worlds(&s, &toward[4]).unwrap();
        assert!((faces(&last) - want).abs() < 1e-9, "the chest faces the camera: {}", faces(&last));
        assert!((moved.turned_degrees - (want - 2.).to_degrees()).abs() < 1e-9 && moved.turn_skipped.is_none(), "{moved:?}");
        assert!(close(moved.moved_inches, unturned.moved_inches), "the move is the same with the turn");
        assert!(close(last[1].1, [0., 0., 40.]) && (last[5].1[2] - 70.).abs() < 1e-9, "the pelvis and the head stand where the game's do");
        // Without a camera, or with the camera straight above the pelvis: no turn, and why.
        for camera in [None, Some([0., 0., 90.])] {
            let (asked, report) = author(&s, &clip, &e, &still, Options { facing: Facing::Toward(camera), ..held }).unwrap();
            let moved = report.held_pose.unwrap();
            assert_eq!((moved.turned_degrees, moved.turn_skipped.as_deref()), (0., Some(HELD_NO_CAMERA)), "{camera:?}");
            assert_eq!(plain, asked);
        }
        // Without shoulders: no turn, the shoulders' reason.
        let (s0, clip0, e0) = seated(5);
        let (_, report) = author(&s0, &clip0, &e0, &[(false, false); 6], Options { facing: Facing::Toward(Some([-10., 10., 90.])), ..held }).unwrap();
        assert_eq!(report.held_pose.unwrap().turn_skipped.as_deref(), Some(HELD_NO_SHOULDERS));
    }

    #[test]
    fn a_held_pose_is_not_turned_without_level_shoulders_and_says_why() {
        // Without the shoulder bones.
        let (s, clip, e) = seated(5);
        let still = [(false, false); 6];
        let held = Options { floor_lift: true, held_pose: true, ..options() };
        let (plain, _) = author(&s, &clip, &e, &still, held).unwrap();
        let (asked, report) = author(&s, &clip, &e, &still, Options { facing: Facing::AsGame, ..held }).unwrap();
        let moved = report.held_pose.unwrap();
        assert_eq!((moved.turned_degrees, moved.turn_skipped.as_deref()), (0., Some(HELD_NO_SHOULDERS)));
        assert_eq!(plain, asked);
        // The game's own pose holds one shoulder above the other.
        let (s, mut clip, e) = shouldered(5);
        for frame in &mut clip.frames {
            frame[7].position = [0., 1., 6.];
            frame[8].position = [0., -1., -6.];
        }
        let still = [(false, false); 9];
        let (plain, _) = author(&s, &clip, &e, &still, held).unwrap();
        let (asked, report) = author(&s, &clip, &e, &still, Options { facing: Facing::AsGame, ..held }).unwrap();
        let moved = report.held_pose.unwrap();
        assert_eq!((moved.turned_degrees, moved.turn_skipped.as_deref()), (0., Some(HELD_SHOULDERS_NOT_LEVEL)));
        assert_eq!(plain, asked);
        // Left is +y of a body that faces +x; a steep line gives no facing.
        assert!((chest_facing([0., 6., 0.], [0., -6., 0.]).unwrap()).abs() < 1e-12);
        assert!((chest_facing([-6., 0., 0.], [6., 0., 0.]).unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert_eq!(chest_facing([0., 1., 6.], [0., -1., -6.]), None);
    }

    #[test]
    fn a_clip_of_one_frame_is_refused_unless_asked_and_then_holds_the_last_pose() {
        let (s, clip, e) = seated(1);
        let still = [(false, false); 6];
        assert!(author(&s, &clip, &e, &still, options()).is_err());
        let (out, report) = author(&s, &clip, &e, &still, Options { one_frame: true, ..options() }).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(report.source_span, (1., 1.), "the action's last pose");
        assert!(close(worlds(&s, &out[0]).unwrap()[1].1, [10., 5., 24.]));
        let (out, report) = author(&s, &clip, &e, &still, Options { one_frame: true, held_pose: true, ..options() }).unwrap();
        assert!(report.held_pose.is_some());
        assert!(close(worlds(&s, &out[0]).unwrap()[1].1, [0., 0., 40.]));
        // One frame: the IK target follows the nearest changed bone (its hand), not the deepest.
        let s = skel();
        let mut pose = vec![local([0.; 3]), local([0., 0., 40.]), local([0., 0., 10.]), local([5., 0., 0.]), Local::IDENTITY];
        let w = worlds(&s, &pose).unwrap();
        pose[4] = Local { position: add(w[3].1, [0.5, 0., 0.]), rotation: w[3].0, scale: 1. };
        let clip = Clip { skeleton: "t".into(), duration: 0., additive: false, frames: vec![pose], root_motion: vec![], model_space_bones: 0 };
        let turned = SampleBone { y: turn(0.5), delta: turn(0.5), position: None };
        let mut bones = BTreeMap::new();
        bones.insert("pelvis".to_string(), SampleBone { y: [0., 0., 0., 1.], delta: [0., 0., 0., 1.], position: Some([0., 0., 40.]) });
        bones.insert("arm".to_string(), turned);
        let e = export("one", vec![row("pelvis", None), row("arm", Some("pelvis"))], vec![Sample { time: 0., bones: bones.clone() }, Sample { time: 1., bones }]);
        let (_, report) = author(&s, &clip, &e, &[(false, false); 5], Options { one_frame: true, ..options() }).unwrap();
        assert_eq!(report.followers.iter().map(|f| (f.0.as_str(), f.1.as_str())).collect::<Vec<_>>(), [("ik", "hand")]);
    }

    #[test]
    fn a_clip_of_the_same_skeleton_is_copied_bone_for_bone_and_moved_once() {
        // The source turns the arm; its IK target (on the root) rides on the hand.
        let s = skel();
        let pose = |a: f64, ik: V| vec![local([0.; 3]), local([0., 0., 40.]), Local { position: [0., 0., 10.], rotation: turn(a), scale: 1. }, local([5., 0., 0.]), local(ik)];
        let src_frames: Vec<Vec<Local>> = (0..4)
            .map(|k| {
                let mut p = pose(0.3 * k as f64, [0.; 3]);
                let w = worlds(&s, &p).unwrap();
                p[4] = Local { position: w[3].1, rotation: w[3].0, scale: 1. };
                p
            })
            .collect();
        let source = Clip { skeleton: "t".into(), duration: 1., additive: false, frames: src_frames, root_motion: vec![], model_space_bones: 0 };
        // The game's clip: one still pose over three frames, its IK target elsewhere, a prop size on the hand.
        let mut still = pose(0., [30., 0., 0.]);
        still[3].scale = 0.5;
        let game = Clip { skeleton: "t".into(), duration: 0.2, additive: false, frames: vec![still; 3], root_motion: vec![], model_space_bones: 0 };
        let (out, report) = copy(&s, &game, &source, options()).unwrap();
        assert_eq!(report.driven, ["pelvis", "arm", "hand", "ik"].map(String::from));
        for (f, frame) in out.iter().enumerate() {
            let want = source.locals_at(f as f64 / 2.);
            assert_eq!(frame[0], game.frames[f][0], "the root is the game's");
            for i in 1..5 {
                assert_eq!((frame[i].position, frame[i].rotation), (want[i].position, want[i].rotation), "frame {f} {}", s.names[i]);
            }
            assert_eq!((frame[3].scale, frame[2].scale), (0.5, 1.), "the game's own sizes");
        }
        // Hold: every frame is the source's pose at that moment.
        let (held, report) = copy(&s, &game, &source, Options { timing: Timing::Hold { at: 0.5 }, ..options() }).unwrap();
        assert_eq!(report.source_span, (0.5, 0.5));
        assert!(held.iter().all(|f| *f == held[0]));
        assert_eq!(held[0][2].rotation, source.locals_at(0.5)[2].rotation);
        assert!(copy(&s, &game, &source, Options { timing: Timing::Hold { at: 1.5 }, ..options() }).unwrap_err().starts_with(HOLD_PAST_END));
        // A held pose: one move of everything on the root, measured on the last frame.
        let (s2, game2, _) = seated(3);
        let mut src2 = game2.clone();
        src2.duration = 1.;
        for (k, frame) in src2.frames.iter_mut().enumerate() {
            frame[1] = local([10., 5., 20. + k as f64]);
        }
        let (placed, report) = copy(&s2, &game2, &src2, Options { held_pose: true, floor_lift: true, ..options() }).unwrap();
        let moved = report.held_pose.unwrap();
        assert!(close(moved.moved_inches, [-10., -5., 18.]), "{moved:?}");
        let last = worlds(&s2, &placed[2]).unwrap();
        assert!(close(last[1].1, [0., 0., 40.]) && (last[5].1[2] - 70.).abs() < 1e-9);
        assert_eq!(report.floor_lift_inches, None);
        // A crouch (a shorter leg) by the feet (a copy reads the ankles): the toe on the game's lowest (-1), the head lower.
        let mut s3 = s2.clone();
        s3.names[3] = "ankle_L".into();
        for frame in src2.frames.iter_mut() {
            frame[2] = local([0., 0., -10.]);
        }
        let (_, report) = copy(&s3, &game2, &src2, Options { held_pose: true, floor_lift: true, ..options() }).unwrap();
        assert!((report.held_pose.unwrap().feet_inches - 10.).abs() < 1e-9, "by the head the feet stay 10 in up");
        let (placed, report) = copy(&s3, &game2, &src2, Options { held_pose: true, floor_lift: true, held_height: HeldHeight::Feet, ..options() }).unwrap();
        let moved = report.held_pose.unwrap();
        assert!(moved.by_feet && moved.feet_inches.abs() < 1e-9, "{moved:?}");
        let last = worlds(&s3, &placed[2]).unwrap();
        assert!(close(last[1].1, [0., 0., 30.]) && (last[4].1[2] + 1.).abs() < 1e-9 && (last[5].1[2] - 60.).abs() < 1e-9);
    }

    #[test]
    fn on_a_still_clip_a_helper_bone_follows_the_nearest_changed_bone_when_asked() {
        // The game's clip holds one pose over three frames (a menu pose made
        // longer); the action turns the arm. The IK target sits on the hand.
        let s = skel();
        let mut pose = vec![local([0.; 3]), local([0., 0., 40.]), local([0., 0., 10.]), local([5., 0., 0.]), Local::IDENTITY];
        let w = worlds(&s, &pose).unwrap();
        pose[4] = Local { position: add(w[3].1, [0.5, 0., 0.]), rotation: w[3].0, scale: 1. };
        let clip = Clip { skeleton: "t".into(), duration: 1., additive: false, frames: vec![pose; 3], root_motion: vec![], model_space_bones: 0 };
        let mut bones = BTreeMap::new();
        bones.insert("pelvis".to_string(), SampleBone { y: [0., 0., 0., 1.], delta: [0., 0., 0., 1.], position: Some([0., 0., 40.]) });
        let start = bones.clone();
        bones.insert("arm".to_string(), SampleBone { y: turn(1.2), delta: turn(1.2), position: None });
        let mut first = start;
        first.insert("arm".to_string(), SampleBone { y: [0., 0., 0., 1.], delta: [0., 0., 0., 1.], position: None });
        let e = export("wave", vec![row("pelvis", None), row("arm", Some("pelvis"))], vec![Sample { time: 0., bones: first }, Sample { time: 1., bones }]);
        let followers = |options: Options| {
            let (out, report) = author(&s, &clip, &e, &[(false, false); 5], options).unwrap();
            (report.followers.iter().map(|f| (f.0.clone(), f.1.clone())).collect::<Vec<_>>(), out)
        };
        // Off: as before, the tie goes to the driven arm.
        assert_eq!(followers(options()).0, [("ik".to_string(), "arm".to_string())]);
        // Asked: the hand leads, and the target stays on the hand in every frame.
        let (lead, out) = followers(Options { still_leaders: true, ..options() });
        assert_eq!(lead, [("ik".to_string(), "hand".to_string())]);
        for frame in &out {
            let w = worlds(&s, frame).unwrap();
            assert!(length(sub(w[4].1, add(w[3].1, rotate(w[3].0, [0.5, 0., 0.])))) < 1e-9);
        }
        // A moving clip keeps the rigidity rule (asked or not).
        let mut moving = clip.clone();
        moving.frames[2][3].rotation = turn(0.4);
        let (a, _) = author(&s, &moving, &e, &[(false, false); 5], options()).unwrap();
        let (b, _) = author(&s, &moving, &e, &[(false, false); 5], Options { still_leaders: true, ..options() }).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn the_arm_reaches_with_the_elbow_on_its_side_or_stretches_towards_the_target() {
        let (s, h) = ([0., 0., 0.], [10., 0., 0.]);
        let down = [5., 0., -75f64.sqrt()];
        // Reachable: lengths 10 and 10, target 12 away; the elbow stays below.
        let r = reach(s, down, h, [12., 0., 0.], [0., 3., 0.]);
        assert!(close(r.elbow, [6., 0., -8.]) && close(r.hand, [12., 0., 0.]) && r.miss < 1e-12, "{r:?}");
        // The same with the elbow above the line: it stays above.
        let r = reach(s, [5., 0., 75f64.sqrt()], h, [12., 0., 0.], [0., 3., 0.]);
        assert!(close(r.elbow, [6., 0., 8.]), "{r:?}");
        // Out of reach: fully stretched towards the target, 10 short.
        let r = reach(s, down, h, [30., 0., 0.], [0., 3., 0.]);
        assert!(close(r.elbow, [10., 0., 0.]) && close(r.hand, [20., 0., 0.]) && (r.miss - 10.).abs() < 1e-12, "{r:?}");
        // Too close for the bent arm (lengths 10 and 4, target 2 away).
        let r = reach(s, [10., 0., 0.], [10., 0., -4.], [2., 0., 0.], [0., 3., 0.]);
        assert!((r.miss - 4.).abs() < 1e-12 && close(r.hand, [6., 0., 0.]), "{r:?}");
        // A straight arm has no side: the fallback (the game's elbow) decides.
        let r = reach(s, [10., 0., 0.], [20., 0., 0.], [12., 0., 0.], [0., 3., 0.]);
        assert!(close(r.elbow, [6., 8., 0.]) && close(r.hand, [12., 0., 0.]), "{r:?}");
    }

    /// root, pelvis, spine, both arms (clavicle, upper, lower, hand), a gun
    /// bone under the right hand and a finger under the left. Arms straight
    /// out to the sides at rest.
    fn armed(gun_on_both: bool) -> Skeleton {
        let mut names: Vec<String> = ["root", "pelvis", "spine", "clav_L", "upper_L", "lower_L", "hand_L", "clav_R", "upper_R", "lower_R", "hand_R", "weapon_R", "finger_L"].map(String::from).to_vec();
        let mut parents = vec![-1, 0, 1, 2, 3, 4, 5, 2, 7, 8, 9, 10, 6];
        if gun_on_both {
            names.push("weapon_L".into());
            parents.push(6);
        }
        let n = names.len();
        Skeleton { id: "t".into(), names, parents, reference: vec![Local::IDENTITY; n] }
    }
    fn armed_pose(s: &Skeleton) -> Vec<Local> {
        let mut pose = vec![local([0.; 3]), local([0., 0., 40.]), local([0., 0., 10.]), local([0., 5., 0.]), local([0., 5., 0.]), local([0., 10., 0.]), local([0., 10., 0.]), local([0., -5., 0.]), local([0., -5., 0.]), local([0., -10., 0.]), local([0., -10., 0.]), local([2., 0., 0.]), local([0., 2., 0.])];
        pose.truncate(s.names.len());
        while pose.len() < s.names.len() {
            pose.push(local([2., 0., 0.]));
        }
        pose
    }
    fn arm_export(left_up: f64, right_turn: f64) -> Export {
        let id = SampleBone { y: [0., 0., 0., 1.], delta: [0., 0., 0., 1.], position: None };
        let lift = [(left_up / 2.).sin(), 0., 0., (left_up / 2.).cos()];
        let swing = turn(right_turn);
        let names = [("pelvis", None), ("spine", Some("pelvis")), ("clav_L", Some("spine")), ("upper_L", Some("clav_L")), ("lower_L", Some("upper_L")), ("hand_L", Some("lower_L")), ("clav_R", Some("spine")), ("upper_R", Some("clav_R")), ("lower_R", Some("upper_R")), ("hand_R", Some("lower_R"))];
        let samples = (0..2)
            .map(|k| {
                let mut bones = BTreeMap::new();
                for (name, _) in names {
                    let b = match name {
                        "pelvis" => SampleBone { position: Some([0., 0., 40.]), ..id },
                        "upper_L" => SampleBone { y: lift, delta: lift, position: None },
                        "upper_R" => SampleBone { y: swing, delta: swing, position: None },
                        _ => id,
                    };
                    bones.insert(name.to_string(), b);
                }
                Sample { time: k as f64, bones }
            })
            .collect();
        export("arms", names.iter().map(|(n, a)| row(n, *a)).collect(), samples)
    }

    #[test]
    fn the_off_arm_is_found_from_the_guns_bones_and_never_guessed() {
        let s = armed(false);
        let driven: Vec<bool> = (0..s.names.len()).map(|i| (1..=10).contains(&i)).collect();
        let arm = off_arm(&s, &driven).unwrap();
        assert_eq!((arm.gun, arm.hand, arm.elbow, arm.shoulder), (10, 6, 5, 4));
        assert_eq!(arm.hand_tree, vec![6, 12], "the finger turns with the hand");
        assert_eq!(off_arm(&armed(true), &[driven.clone(), vec![false]].concat()), Err(OFF_HAND_NO_GUN_HAND), "a gun in each hand");
        let mut no_left = driven.clone();
        no_left[5] = false;
        no_left[4] = false;
        assert_eq!(off_arm(&s, &no_left), Err(OFF_HAND_NO_ARM));
    }

    #[test]
    fn the_off_hand_takes_the_games_grip_on_the_made_gun_hand() {
        let s = armed(false);
        // The game holds the hands 60 apart (arms straight out): the grip is
        // the left hand 60 to the left of the right one.
        let frames: Vec<Vec<Local>> = (0..3).map(|_| armed_pose(&s)).collect();
        let clip = Clip { skeleton: "t".into(), duration: 1., additive: false, frames, root_motion: vec![], model_space_bones: 0 };
        let still = vec![(false, false); s.names.len()];
        // The action lifts the left arm 40 degrees; the right stays.
        let e = arm_export(40f64.to_radians(), 0.);
        let (plain, report) = author(&s, &clip, &e, &still, options()).unwrap();
        assert!(report.off_hand.is_none() && report.off_hand_skipped.is_none());
        let (held, report) = author(&s, &clip, &e, &still, Options { off_hand: true, ..options() }).unwrap();
        let grip = report.off_hand.clone().unwrap();
        assert_eq!((grip.gun_hand.as_str(), grip.off_hand.as_str(), grip.out_of_reach_frames), ("hand_R", "hand_L", 0), "{grip:?}");
        assert!(grip.game_grip_change_degrees < 1e-9 && grip.game_grip_change_inches < 1e-9);
        for f in 0..3 {
            let w = worlds(&s, &held[f]).unwrap();
            let g = worlds(&s, &clip.frames[f]).unwrap();
            let (mine, theirs) = (relative(w[10], w[6]), relative(g[10], g[6]));
            assert!(degrees(mine.0, theirs.0) < 1e-7 && length(sub(mine.1, theirs.1)) < 1e-7, "the game's grip");
            for i in [0, 1, 2, 3, 7, 8, 9, 10, 11] {
                assert_eq!(held[f][i], plain[f][i], "{} is outside the off arm", s.names[i]);
            }
            assert_eq!(held[f][12], plain[f][12], "the finger keeps its local values");
        }
        // The right arm swings forward 90 degrees: the grip is now out of reach.
        let e = arm_export(0., 90f64.to_radians());
        let (_, report) = author(&s, &clip, &e, &still, Options { off_hand: true, ..options() }).unwrap();
        let grip = report.off_hand.unwrap();
        assert_eq!(grip.out_of_reach_frames, 3);
        assert!(grip.worst_miss_inches > 1., "{grip:?}");
        // Two guns: asked for, not run, and said why.
        let two = armed(true);
        let frames: Vec<Vec<Local>> = (0..3).map(|_| armed_pose(&two)).collect();
        let clip = Clip { skeleton: "t".into(), duration: 1., additive: false, frames, root_motion: vec![], model_space_bones: 0 };
        let (_, report) = author(&two, &clip, &arm_export(0.3, 0.), &vec![(false, false); two.names.len()], Options { off_hand: true, ..options() }).unwrap();
        assert_eq!((report.off_hand, report.off_hand_skipped.as_deref()), (None, Some(OFF_HAND_NO_GUN_HAND)));
    }
}
