//! Clips taken from another hero (`ResourceReplacement.taken`): the one place
//! that turns such a row into the clip's bytes, used by the build
//! (`motion::stage_with`), the install check, the Motion page's report and
//! preview. From the game's files only (no Blender, no prepared model):
//!
//! 1. The other hero's compiled clip is decoded, and both heroes' clip
//!    skeletons (`.vnmskel_c`, the skeleton each clip names) are read.
//! 2. The body bones both heroes have by name (`BODY`) are driven "as they
//!    look": each takes the other hero's bone's orientation relative to the
//!    root, with a per-bone correction for how the two heroes' bones are
//!    rolled about their own axis (for the hands: the frame against the
//!    palm). Fingers are never driven; with `arms: own` neither are the arm
//!    and hand chains (`ARMS`), whose tracks stay this hero's. The pelvis
//!    takes the other hero's movement from its rest, scaled by leg length.
//! 3. The result is the packet the author of clips made from an animation
//!    takes (`clip_author::Export`), authored through `clip_making::author`
//!    with the app's `SWITCHES` and checked with the unchanged
//!    `motion::validate_clip`. This hero's clip is the template: its length,
//!    frames, events, root motion and every bone the packet does not drive
//!    stay the game's.
//! 4. Where the body stands: one lift per clip puts the feet on this hero's
//!    floor (`floor_lift`), except on the menu clips the game plays once and
//!    holds (`is_held_menu_clip`), where one move per clip puts the head at
//!    the height and the pelvis over the place this hero's own held pose has
//!    them (`clip_author::Options::held_pose`, `HELD_MENU_POLICY`): another
//!    hero's menu pose may hold its feet far off the floor (a seat or a ledge
//!    in its own scene).
//!
//! A pair of heroes whose bodies do not carry over (a hero without one of the
//! `BODY` bones, or a body bone that hangs from another body bone than in the
//! other hero) is refused from the bones, never from a hero's name.
use crate::{compiled, fail, made_clips, motion, sha, CancellationToken, Result};
use deadlock_core::text::casefold;
use deadlock_preparation::clip_author::{self, BoneRow, Export, Sample, SampleBone};
use deadlock_preparation::clip_decode::{normalize, product, Clip, Local, Skeleton};
use deadlock_preparation::clip_making::{self, MadeReport, Switches, SWITCHES};
use deadlock_project::customization::ResourceReplacement;
use deadlock_project::made_clip::MadeClip;
use deadlock_project::taken_clip::{TakenArms, TakenClip, TakenTurn, TakenWay};
use deadlock_vpk::Vpk;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The retarget's version (kept in the receipt; a change asks for a new build).
pub const POLICY: &str = "hero-clip-as-it-looks-v1";
/// The version for held menu clips (`is_held_menu_clip`): the same retarget,
/// placed where the hero's own held pose stands instead of on the floor
/// (`clip_author::Options::held_pose`). A receipt of such a clip made before
/// carries `POLICY`, so it reads as changed and needs a new build.
pub const HELD_MENU_POLICY: &str = "hero-clip-as-it-looks-held-menu-v1";

/// The menu clips the game plays once and then holds (main menu,
/// matchmaking, hero select, hero reveal, and the pose some heroes use for
/// them), by the clip's file name: how a taken row WITHOUT a `way` is placed
/// and which policy it carries (unchanged since it was made). The looping
/// menu clips (shop, hero info) are not in the list and stay on the floor.
/// A row WITH a way goes by the places the hero's menu graph plays the clip
/// on instead (`motion::ClipDetails::menu_places`, `way_places`).
pub const HELD_MENU_CLIPS: &[&str] = &["ui_hero_select", "ui_main_menu", "ui_matchmaking", "ui_hero_reveal", "ui_hero_pose"];

fn clip_stem(target: &str) -> String {
    let file = target.rsplit(['/', '\\']).next().unwrap_or(target).to_ascii_lowercase();
    file.trim_end_matches("_c").trim_end_matches(".vnmclip").to_string()
}
/// Whether this hero's clip `target` (a game path) is a held menu clip: the
/// one place that decides it.
pub fn is_held_menu_clip(target: &str) -> bool {
    HELD_MENU_CLIPS.contains(&clip_stem(target).as_str())
}

/// The retarget version a taken clip of this hero's clip `target` is built
/// with (what a receipt must carry), for a row without a `way` carried from
/// another skeleton.
pub fn policy_for(target: &str) -> &'static str {
    if is_held_menu_clip(target) { HELD_MENU_POLICY } else { POLICY }
}

/// A row of the same skeleton written bone for bone (`TakenSwitches::same_skeleton`).
pub const COPIED_POLICY: &str = "hero-clip-copied-v1";
/// The same, on a held menu clip (placed where the hero's own held pose stands).
pub const COPIED_HELD_MENU_POLICY: &str = "hero-clip-copied-held-menu-v1";
/// Rows with a `way` (carried from another skeleton / copied from the same):
/// one version per way, so changing only the way asks for a new build.
/// Version 2: the ways and the held move go by the places the hero's menu
/// graph plays the clip on, no longer by the clip's file name.
pub const WAY_POLICIES: [(TakenWay, &str, &str); 3] = [
    (TakenWay::Loop, "hero-clip-as-it-looks-menu-loop-v2", "hero-clip-copied-menu-loop-v2"),
    (TakenWay::Once, "hero-clip-as-it-looks-menu-once-v2", "hero-clip-copied-menu-once-v2"),
    (TakenWay::Hold, "hero-clip-as-it-looks-menu-hold-v2", "hero-clip-copied-menu-hold-v2"),
];
/// The same for a row turned towards the camera (`TakenClip::turn`): once
/// and hold, and a loop where the hero is hovered
/// (`TakenSwitches::hover_loop`).
pub const CAMERA_WAY_POLICIES: [(TakenWay, &str, &str); 3] = [
    (TakenWay::Once, "hero-clip-as-it-looks-menu-once-camera-v1", "hero-clip-copied-menu-once-camera-v1"),
    (TakenWay::Hold, "hero-clip-as-it-looks-menu-hold-camera-v1", "hero-clip-copied-menu-hold-camera-v1"),
    (TakenWay::Loop, "hero-clip-as-it-looks-menu-loop-camera-v1", "hero-clip-copied-menu-loop-camera-v1"),
];

/// The version a taken row is built with: `policy_for` for a row without a
/// way carried from another skeleton (exactly as before), else the policy of
/// its way, and of a copy when `copied` (both clips name the same skeleton and
/// `TakenSwitches::same_skeleton` is on).
pub fn policy_of(target: &str, taken: &TakenClip, copied: bool) -> &'static str {
    match (taken.way, copied) {
        (None, false) => policy_for(target),
        (None, true) => {
            if is_held_menu_clip(target) { COPIED_HELD_MENU_POLICY } else { COPIED_POLICY }
        }
        (Some(way), copied) => {
            let turned = taken.turn == Some(TakenTurn::Camera);
            let row = if turned { CAMERA_WAY_POLICIES.iter().find(|p| p.0 == way) } else { None }.or_else(|| WAY_POLICIES.iter().find(|p| p.0 == way)).expect("every way has a policy");
            if copied { row.2 } else { row.1 }
        }
    }
}
/// Whether a receipt's entry was written as a copy (the same skeleton file on
/// both sides, with the switch on and the whole body from the animation).
fn copied_entry(kept: &TakenEntry, opened: TakenSwitches) -> bool {
    opened.same_skeleton && kept.taken.arms == TakenArms::Source && casefold(&kept.source_skeleton) == casefold(&kept.target_skeleton) && kept.source_skeleton_sha256 == kept.target_skeleton_sha256
}

/// What taking a clip may do beyond the made-clip `Switches`. One place:
/// the build, the install check and the page use `TAKEN_SWITCHES`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TakenSwitches {
    /// A held menu clip the game stores as a single frame (a pose, not a
    /// motion) may be taken from another hero: it holds the other hero's
    /// last pose. Off: such a clip is refused (`TARGET_SINGLE_POSE`).
    pub one_frame_menu_poses: bool,
    /// How a held menu pose taken from another hero is turned about the
    /// vertical axis (`clip_author::Facing`). `AsMade`: not turned, the pose
    /// faces as the other hero's does in its own space. A set that turns
    /// needs its own `HELD_MENU_POLICY`, because the clips it gives differ.
    pub held_facing: clip_author::Facing,
    /// At what height a held menu pose taken from another hero stands
    /// (`clip_author::HeldHeight`). `Head`: the head where the hero's own
    /// pose has it. A set that goes by the feet needs its own
    /// `HELD_MENU_POLICY` (and way policies), because the clips it gives differ.
    pub held_height: clip_author::HeldHeight,
    /// A row may ask (`TakenClip::turn` camera) for its pose held while the
    /// hero is hovered (a `way` that plays on the hero selection screen) to
    /// be turned so its chest faces that screen's camera, read from the
    /// hero's selection map beside the game archive
    /// (`motion::selection_camera_of`; `clip_author::Facing::Toward`), in
    /// place of `held_facing`, under `CAMERA_WAY_POLICIES`. Without the map
    /// it is not turned and says why. Off: such a row is refused (`TURN_OFF`).
    pub held_toward_camera: bool,
    /// A taken animation on a menu screen may play as its row's `way` says
    /// (loop, once, or hold one moment). Off: a row with a way is refused
    /// (`WAYS_OFF`); rows without one are built as before either way.
    pub menu_ways: bool,
    /// Once or a loop may be played on a menu pose the game stores as a
    /// single frame (the written animation is longer than the game's).
    /// Off: refused (`WAY_ONE_FRAME`); holding one moment is not affected.
    pub ways_on_one_frame: bool,
    /// When the animation taken and this hero's clip name the SAME skeleton
    /// file (the hero's own animations), every bone is written as the
    /// animation has it (`clip_author::copy`: fingers, weapon and helper
    /// bones too; no body bones needed) instead of carrying the body. Off:
    /// the body is carried as from another hero. On, such rows have their
    /// own policies (`COPIED_POLICY`, …).
    pub same_skeleton: bool,
    /// A taken animation, or a clip made from an animation, may repeat while
    /// the hero is hovered on the hero selection screen (`way` loop on
    /// `motion::MenuPlace::Hover`). The game's menu graph plays that state
    /// once, so the build then carries the hero's menu graph with that one
    /// state set to repeat (`motion::hover_loop_graphs`), and the install
    /// check compares it with the game's current file
    /// (`motion::verify_graphs`). Off: a loop there is refused
    /// (`WAY_LOOP_HELD`). On, a clip that plays only at the moment the
    /// hero is picked still refuses a loop (`WAY_LOOP_PICKED`); a clip the
    /// game plays hovered AND at the pick (one file on both states) repeats
    /// while hovered and plays at the pick as "once" does, since only the
    /// hovered state is changed.
    pub hover_loop: bool,
    /// A build that keeps the hero's own model carries that model with its
    /// cloth set free on the game's menu scenes
    /// (`menu_cloth::model_with_live_cloth`), when it replaces an animation of
    /// a menu screen with one that moves the body: the game holds a hero's
    /// cloth still there, so cloth stays behind a body that such an animation
    /// moves. The project can switch it off (`Customization.menu_cloth_model`
    /// false, `menu_cloth::carry_wanted`). The install check writes the model
    /// again from the game's current file (`motion::verify_models`). Off: no
    /// build carries a model, and the page only says that the cloth can stay
    /// behind.
    pub menu_cloth_model: bool,
}
/// The app's set. Change it only together with the test below.
pub const TAKEN_SWITCHES: TakenSwitches = TakenSwitches { one_frame_menu_poses: true, held_facing: clip_author::Facing::AsMade, held_height: clip_author::HeldHeight::Head, held_toward_camera: true, menu_ways: true, ways_on_one_frame: true, same_skeleton: false, hover_loop: true, menu_cloth_model: true };
#[cfg(feature = "taken-clip-test-switches")]
static TEST_SWITCHES: std::sync::Mutex<Option<TakenSwitches>> = std::sync::Mutex::new(None);
/// Other taken-clip switches for a test or a local test package only
/// (feature `taken-clip-test-switches`, never enabled by the app's own build).
#[cfg(feature = "taken-clip-test-switches")]
pub fn open_for_test(switches: Option<TakenSwitches>) {
    *TEST_SWITCHES.lock().unwrap_or_else(|e| e.into_inner()) = switches;
}
/// The taken-clip switches in force: `TAKEN_SWITCHES` (or a test's own, see
/// `open_for_test`). The build, the install check and the page read this.
pub fn taken_switches() -> TakenSwitches {
    #[cfg(feature = "taken-clip-test-switches")]
    if let Some(test) = *TEST_SWITCHES.lock().unwrap_or_else(|e| e.into_inner()) {
        return test;
    }
    TAKEN_SWITCHES
}

/// The body bones a clip is carried on. Both heroes need every one of them.
pub const BODY: &[&str] = &[
    "pelvis", "spine_0", "spine_1", "spine_2", "spine_3", "neck_0", "head", "clavicle_L", "arm_upper_L", "arm_lower_L", "hand_L", "clavicle_R", "arm_upper_R", "arm_lower_R", "hand_R", "leg_upper_L", "leg_lower_L", "ankle_L", "ball_L",
    "leg_upper_R", "leg_lower_R", "ankle_R", "ball_R",
];
/// The arm and hand chains `arms: own` leaves to this hero's own motion.
pub const ARMS: &[&str] = &["clavicle_L", "arm_upper_L", "arm_lower_L", "hand_L", "clavicle_R", "arm_upper_R", "arm_lower_R", "hand_R"];

// Refusals (the page and troubleshooting compare them; TS `takenTypes.ts`).
/// This hero's clip is a layer: nothing can be taken onto it.
pub const TARGET_ADDITIVE: &str = "This clip cannot be taken from another hero. The game adds it on top of other clips (a lean or a layer, not a full pose), and only full poses can be taken. A compiled clip file can still replace it.";
/// This hero's clip holds a single pose (and is not a held menu pose).
pub const TARGET_SINGLE_POSE: &str = "This clip cannot be taken from another hero. It holds a single pose, not a motion. A compiled clip file can still replace it.";
/// This hero's clip samples bones in the model's space.
pub const TARGET_MODEL_SPACE: &str = "This clip cannot be taken from another hero. The game stores some of its bones measured from the model instead of from their parent bone, which the app does not write. A compiled clip file can still replace it.";
/// This hero's clip has a bone whose size changes over the clip, or a body
/// bone that is sized or hangs below a sized bone (`refused`).
pub const TARGET_SCALED: &str = "This clip cannot be taken from another hero. Some of its bones change size while it plays, or a bone of the body changes size or hangs below one that does, which the app does not write. A compiled clip file can still replace it.";
/// This hero's clip is refused for a reason without a sentence of its own
/// (none today: `target_sentence` names every reason `clip_making` gives).
pub const TARGET_NOT_FULL: &str = "This clip cannot be taken from another hero. The game stores it in a way the app does not write. A compiled clip file can still replace it.";
/// The other hero's clip is a layer.
pub const SOURCE_ADDITIVE: &str = "That clip of the other hero cannot be used. The game adds it on top of other clips (a lean or a layer, not a full pose): choose one of that hero's full-pose clips.";
/// The other hero's clip samples bones in the model's space.
pub const SOURCE_MODEL_SPACE: &str = "That clip of the other hero cannot be used. The game samples some of its bones in the model's space, which the app does not read: choose another of that hero's clips.";
/// Followed by ": " and the hero's model path.
pub const NO_SOURCE_HERO: &str = "The hero this clip is taken from is not in the game any more. Choose another hero for the clip where it is listed: on the Motion page, or on the Select screen page for an animation of a menu screen";
/// Followed by ": " and the clip's path.
pub const NO_SOURCE_CLIP: &str = "The other hero's clip this clip is taken from is not in the game any more. Choose another of that hero's clips where this clip is listed: on the Motion page, or on the Select screen page for an animation of a menu screen";
/// Followed by " (" the bones ")." (which hero lacks which bones, or which bone hangs differently).
pub const BODY_NOT_CARRIED: &str = "These two heroes do not share the body a clip is carried on";
/// The same for a hero's own animations: its skeleton lacks the body a clip is carried on.
pub const OWN_BODY_NOT_CARRIED: &str = "This hero's own animations cannot be carried onto its clips: its skeleton lacks the body a clip is carried on";
/// Followed by ": " and the decoder's words.
pub const SOURCE_UNREADABLE: &str = "The other hero's clip could not be read";
/// Followed by " (from X s this clip needs Y s, the other hero's clip has Z s)".
pub const PART_TOO_LONG: &str = "The part of the other hero's clip that plays does not fit: it starts too late for this clip's length";
/// The install check, when the other hero's clip or a skeleton changed in the game since the build.
pub const GAME_CHANGED: &str = "The other hero's clip or a hero's skeleton changed in the game since this build. Rebuild before installing.";
/// The install check, when a taken row differs from the build.
pub const CHANGED_SINCE_BUILD: &str = "A clip taken from another hero changed since this build. Rebuild before installing.";
// The ways to play a taken animation on a menu screen (`TakenClip::way`).
pub const WAYS_OFF: &str = "This version of the app cannot yet play a taken animation in a loop, once, or held at one moment. Remove that choice from the clip where it is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.";
pub const WAY_NOT_MENU: &str = "A taken animation can be played in a loop, once, or held at one moment only where the game shows the hero on the hero selection screen or in the shop during a match. This clip plays elsewhere, where the game moves on when an animation ends or nothing of it is seen, so it keeps the game's length.";
pub const WAY_LOOP_HELD: &str = "On the hero selection screen the game plays this animation once and keeps its last pose, so a taken animation cannot loop there. Choose to play it once.";
/// With `TakenSwitches::hover_loop` on: a loop is refused only at the pick.
pub const WAY_LOOP_PICKED: &str = "At the moment the hero is picked on the hero selection screen the app cannot make a taken animation repeat. Choose to play it once.";
pub const WAY_ONCE_LOOPING: &str = "In the shop during a match the game repeats this animation, so a taken animation cannot play once and stop there. Choose to play it in a loop.";
pub const WAY_HOLD_NOT_OFFERED: &str = "Holding one moment is offered only for the animation of the hero hovered on the hero selection screen, not for the moment the hero is picked or the shop during a match. Choose another way for this clip.";
pub const WAY_NO_SHARED: &str = "This animation plays in the shop during a match, where the game repeats it, and also on the hero selection screen, where the game plays it once, so no way of playing a taken animation suits every place it plays. It keeps the game's length.";

/// The ways a taken animation may play on `place`, from what the game does
/// there: the hovered hero's clip plays once and keeps its last pose (once,
/// or one moment held; with `hover_loop`, `TakenSwitches::hover_loop`,
/// also a loop, for which the build carries the hero's menu graph); the
/// moment of the pick plays once (a held moment there is not offered yet);
/// the shop repeats its clip (a loop).
pub fn ways_at(place: motion::MenuPlace, hover_loop: bool) -> &'static [TakenWay] {
    match place {
        motion::MenuPlace::Hover if hover_loop => &[TakenWay::Once, TakenWay::Hold, TakenWay::Loop],
        motion::MenuPlace::Hover => &[TakenWay::Once, TakenWay::Hold],
        motion::MenuPlace::Click => &[TakenWay::Once],
        motion::MenuPlace::Shop => &[TakenWay::Loop],
    }
}
/// Why `way` cannot play on a clip the game plays on `places` (the menu
/// graph's, `motion::ClipDetails::menu_places`), as the sentence, or None. A
/// file on several places allows only the ways every place allows; a file on
/// no place allows none. `hover_loop`: `TakenSwitches::hover_loop`.
pub fn way_refusal_at(places: &[motion::MenuPlace], way: TakenWay, hover_loop: bool) -> Option<&'static str> {
    if places.is_empty() {
        return Some(WAY_NOT_MENU);
    }
    let shop = places.contains(&motion::MenuPlace::Shop);
    if shop && places.iter().any(|&p| p != motion::MenuPlace::Shop) {
        // The shop repeats, the hero selection screen plays once: no shared way.
        return Some(WAY_NO_SHARED);
    }
    // With the loop open where the hero is hovered, one file hovered and
    // picked may loop: it repeats while hovered (the build sets only that
    // state to repeat) and plays at the pick as "once" does (the same clip).
    if hover_loop && way == TakenWay::Loop && places.contains(&motion::MenuPlace::Hover) && places.iter().all(|p| matches!(p, motion::MenuPlace::Hover | motion::MenuPlace::Click)) {
        return None;
    }
    // The place that refuses the way says why.
    let refusing = places.iter().find(|&&p| !ways_at(p, hover_loop).contains(&way))?;
    Some(match (refusing, way) {
        // With the loop open where the hero is hovered, only the pick refuses it.
        (_, TakenWay::Loop) if hover_loop => WAY_LOOP_PICKED,
        (_, TakenWay::Loop) => WAY_LOOP_HELD,
        (motion::MenuPlace::Shop, TakenWay::Once) => WAY_ONCE_LOOPING,
        _ => WAY_HOLD_NOT_OFFERED,
    })
}
pub const TURN_OFF: &str = "This version of the app cannot yet turn a taken animation towards the camera. Choose As the animation is made for this clip where it is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.";
pub const CAMERA_UNREAD: &str = "The camera of the hero selection screen could not be read, so the taken animation cannot be turned towards it";
pub const TURN_NOT_HOVERED: &str = "A taken animation is turned towards the camera only while the hero is hovered on the hero selection screen. This clip plays elsewhere, so choose As the animation is made for it.";

/// What the Motion page may offer for this hero's clip (`menu_offer`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct MenuOffer {
    /// The places the game plays the clip on (its menu graph's states).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<motion::MenuPlace>,
    /// The ways a taken animation may play there (`way_places`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ways: Vec<TakenWay>,
    /// Whether a row may ask for the turn towards the camera: its switch is
    /// on, the clip plays while the hero is hovered, and the camera is known.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub turn: bool,
    /// The map of the hero selection screen places the hero leaning, so the
    /// turn also stands the pose upright (only with `turn`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub leans: bool,
}
/// The ways and the turn the switches `opened` allow for this hero's clip
/// `target`, read as the build reads them; nothing while the ways are off.
pub fn menu_offer(archive: &Vpk, target_model: &str, target: &str, opened: TakenSwitches, cancel: &CancellationToken) -> Result<MenuOffer> {
    if !opened.menu_ways {
        return Ok(MenuOffer::default());
    }
    let frames = Clip::decode(&crate::read(archive, &compiled(target)?)?).map_err(fail)?.frames.len();
    let (mut offer, lists) = (MenuOffer::default(), Lists::default());
    for way in [TakenWay::Loop, TakenWay::Once, TakenWay::Hold] {
        if let Ok(places) = way_places(archive, target_model, target, way, frames, opened, &lists, cancel)? {
            offer.places = places;
            offer.ways.push(way);
        }
    }
    if opened.held_toward_camera && offer.places.contains(&motion::MenuPlace::Hover) && offer.ways.iter().any(|w| matches!(w, TakenWay::Once | TakenWay::Hold)) {
        let stand = motion::selection_stand_of(archive, target_model);
        offer.turn = stand.is_some();
        offer.leans = stand.is_some_and(|s| s.1.is_some());
    }
    Ok(offer)
}
pub const WAY_ONE_FRAME: &str = "This menu pose is a single frame in the game, so a taken animation cannot play on it once or in a loop yet. Hold one moment instead.";
pub const HOLD_PAST_END: &str = "The moment to hold is past the end of the taken animation. Choose a moment within its length.";

static OTHER_HERO_READS: AtomicUsize = AtomicUsize::new(0);
/// How many times another hero's files were read for a taken clip (tests:
/// a project without taken rows reads none).
pub fn other_hero_reads() -> usize {
    OTHER_HERO_READS.load(Ordering::SeqCst)
}
fn read_other(archive: &Vpk, path: &str) -> Result<Vec<u8>> {
    OTHER_HERO_READS.fetch_add(1, Ordering::SeqCst);
    crate::read(archive, path)
}

// ---------------------------------------------------------------- the retarget

type Q = [f64; 4];
type V = [f64; 3];

fn conj(q: Q) -> Q {
    [-q[0], -q[1], -q[2], q[3]]
}
fn rotate(q: Q, v: V) -> V {
    let p = product(product(q, [v[0], v[1], v[2], 0.]), conj(q));
    [p[0], p[1], p[2]]
}
fn mul(a: Q, b: Q) -> Q {
    normalize(product(a, b))
}
fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn len(a: V) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn dist(a: V, b: V) -> f64 {
    len(sub(a, b))
}
fn unit(a: V) -> V {
    let l = len(a).max(1e-12);
    scale(a, 1. / l)
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// The roll about the bone's own x axis that takes rest frame `a` onto rest
/// frame `b` once their x axes point the same way: a⁻¹ · swing(b x → a x) · b.
/// The identity when both heroes use the same frame for that bone.
fn frame_fix(a: Q, b: Q) -> Q {
    let x = [1., 0., 0.];
    mul(conj(a), mul(clip_author::swing(rotate(b, x), rotate(a, x)), b))
}
/// A rotation whose x axis is `x` and whose xz plane holds `z`.
fn frame(x: V, z: V) -> Q {
    let x = unit(x);
    let y = unit(cross(z, x));
    let z = cross(x, y);
    // Rotation matrix columns x, y, z to a quaternion.
    let m = [[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]];
    let t = m[0][0] + m[1][1] + m[2][2];
    let q = if t > 0. {
        let s = (t + 1.).sqrt() * 2.;
        [(m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s, s / 4.]
    } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
        let s = (1. + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.;
        [s / 4., (m[0][1] + m[1][0]) / s, (m[0][2] + m[2][0]) / s, (m[2][1] - m[1][2]) / s]
    } else if m[1][1] > m[2][2] {
        let s = (1. + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.;
        [(m[0][1] + m[1][0]) / s, s / 4., (m[1][2] + m[2][1]) / s, (m[0][2] - m[2][0]) / s]
    } else {
        let s = (1. + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.;
        [(m[0][2] + m[2][0]) / s, (m[1][2] + m[2][1]) / s, s / 4., (m[1][0] - m[0][1]) / s]
    };
    normalize(q)
}

/// Model-space (rotation, position) of every bone; scale is ignored (the
/// reference poses and the clips used here hold scale 1).
fn worlds(skel: &Skeleton, frame: &[Local]) -> Vec<(Q, V)> {
    let mut out: Vec<(Q, V)> = Vec::with_capacity(frame.len());
    for (i, l) in frame.iter().enumerate() {
        out.push(if skel.parents[i] < 0 {
            (l.rotation, l.position)
        } else {
            let (pq, pp) = out[skel.parents[i] as usize];
            (mul(pq, l.rotation), add(pp, rotate(pq, l.position)))
        });
    }
    out
}
/// The same, relative to the root bone (`root_motion`) of that frame.
fn rooted(skel: &Skeleton, frame: &[Local]) -> Vec<(Q, V)> {
    let w = worlds(skel, frame);
    let (rq, rp) = w[0];
    w.iter().map(|&(q, p)| (mul(conj(rq), q), rotate(conj(rq), sub(p, rp)))).collect()
}

/// One hero's clip skeleton with its rest pose in model space.
#[derive(Debug, Clone)]
pub struct Body {
    pub skeleton: Skeleton,
    /// The skeleton file's digest (the receipt keeps it).
    pub skeleton_sha256: String,
    index: BTreeMap<String, usize>,
    rest: Vec<(Q, V)>,
}
impl Body {
    pub fn new(skeleton: Skeleton, skeleton_sha256: String) -> Self {
        let index = skeleton.names.iter().enumerate().map(|(i, n)| (n.clone(), i)).collect();
        let rest = worlds(&skeleton, &skeleton.reference);
        Self { skeleton, skeleton_sha256, index, rest }
    }
    pub fn at(&self, name: &str) -> Option<usize> {
        self.index.get(name).copied()
    }
    fn p(&self, name: &str) -> Option<V> {
        self.at(name).map(|i| self.rest[i].1)
    }
    /// Hip to knee to ankle, both legs averaged.
    pub fn leg(&self) -> f64 {
        let side = |s: &str| -> f64 {
            match (self.p(&format!("leg_upper_{s}")), self.p(&format!("leg_lower_{s}")), self.p(&format!("ankle_{s}"))) {
                (Some(a), Some(b), Some(c)) => dist(a, b) + dist(b, c),
                _ => f64::NAN,
            }
        };
        (side("L") + side("R")) / 2.
    }
    fn has_ancestor(&self, i: usize, name: &str) -> bool {
        let mut q = self.skeleton.parents[i];
        while q >= 0 {
            if self.skeleton.names[q as usize] == name {
                return true;
            }
            q = self.skeleton.parents[q as usize];
        }
        false
    }
}

/// The hand's palm frame in model space at rest (x: wrist to the middle
/// finger's base; z: from the pinky's base to the index finger's), when the
/// hero has those bones.
fn palm(h: &Body, side: &str) -> Option<Q> {
    let p = |n: &str| h.p(&format!("{n}_{side}"));
    let (w, m, i) = (p("hand")?, p("finger_middle_0")?, p("finger_index_0")?);
    let o = p("finger_pinky_0").or_else(|| p("finger_ring_0"))?;
    Some(frame(sub(m, w), sub(i, o)))
}
/// The correction for bone `name` from A's rest frame to B's: the palm frame
/// for hands (the palm faces where A's palm faces), else the roll about x.
fn bone_fix(a: &Body, b: &Body, name: &str) -> Q {
    let (ia, ib) = (a.at(name).expect("a shared bone"), b.at(name).expect("a shared bone"));
    if let Some(side) = name.strip_prefix("hand_") {
        if let (Some(fa), Some(fb)) = (palm(a, side), palm(b, side)) {
            // A's local offset to its palm, then back out of B's: G_B = W_A · O_A · O_B⁻¹.
            let oa = mul(conj(a.rest[ia].0), fa);
            let ob = mul(conj(b.rest[ib].0), fb);
            return mul(oa, conj(ob));
        }
    }
    frame_fix(a.rest[ia].0, b.rest[ib].0)
}

/// Why a clip of `source` cannot be carried onto `target` (the words after
/// `BODY_NOT_CARRIED`), or None. `names` are the two heroes' names for the words;
/// a hero named on both sides (its own animations) is named once.
pub fn body_mismatch(source: &Body, target: &Body, names: (&str, &str)) -> Option<String> {
    let mut missing = vec![];
    for (body, name) in [(source, names.0), (target, names.1)] {
        let lacks: Vec<&str> = BODY.iter().copied().filter(|b| body.at(b).is_none()).collect();
        if !lacks.is_empty() {
            missing.push(format!("{name} has no {}", lacks.join(", ")));
        }
    }
    missing.dedup();
    if !missing.is_empty() {
        return Some(missing.join("; "));
    }
    // Every body bone but the pelvis hangs from a body bone, the same one in both.
    for name in BODY.iter().copied().filter(|b| *b != "pelvis") {
        let (s, t) = (source.at(name).expect("checked"), target.at(name).expect("checked"));
        let anchor = |body: &Body, i: usize| {
            let mut p = body.skeleton.parents[i];
            while p >= 0 && !BODY.contains(&body.skeleton.names[p as usize].as_str()) {
                p = body.skeleton.parents[p as usize];
            }
            (p >= 0).then(|| body.skeleton.names[p as usize].clone())
        };
        let (a, b) = (anchor(source, s), anchor(target, t));
        if a != b || a.is_none() {
            let hang = |n: &Option<String>| n.clone().unwrap_or_else(|| "no body bone".into());
            if a == b && names.0 == names.1 {
                return Some(format!("{name} hangs from {} on {}", hang(&a), names.0));
            }
            return Some(format!("{name} hangs from {} on {} and from {} on {}", hang(&a), names.0, hang(&b), names.1));
        }
    }
    None
}

/// The driven bones, in the target's order, each with its nearest driven
/// ancestor in the target's skeleton (None: under the root) that is also an
/// ancestor in the source (by name). Fingers are never driven; with
/// `TakenArms::Own` neither are `ARMS`.
pub fn driven_bones(a: &Body, b: &Body, arms: TakenArms) -> Vec<(usize, Option<usize>)> {
    let mut set = BTreeSet::new();
    for (i, n) in b.skeleton.names.iter().enumerate() {
        if i > 0 && BODY.contains(&n.as_str()) && a.at(n).is_some() && !(arms == TakenArms::Own && ARMS.contains(&n.as_str())) {
            set.insert(i);
        }
    }
    let mut out = vec![];
    for &i in &set {
        let mut p = b.skeleton.parents[i];
        while p >= 0 && !set.contains(&(p as usize)) {
            p = b.skeleton.parents[p as usize];
        }
        let anchor = (p >= 0).then_some(p as usize);
        // The anchor must also be an ancestor in the source (by name).
        let anchor = anchor.filter(|&an| a.has_ancestor(a.at(&b.skeleton.names[i]).expect("shared"), &b.skeleton.names[an]));
        out.push((i, anchor));
    }
    out
}

/// The packet the existing author takes, made from hero A's decoded clip
/// instead of a Blender action ("as it looks", with the frame correction).
/// Samples are A's stored frames. Returns the packet and the size (B's leg
/// length over A's).
pub fn export(a: &Body, b: &Body, src: &Clip, arms: TakenArms, label: &str) -> std::result::Result<(Export, f64), String> {
    let size = b.leg() / a.leg();
    if !size.is_finite() {
        return Err("both heroes need two legs".into());
    }
    if src.frames.first().map(Vec::len) != Some(a.skeleton.names.len()) {
        return Err("the clip's bone tracks do not match its skeleton".into());
    }
    let bones = driven_bones(a, b, arms);
    let name = |i: usize| b.skeleton.names[i].clone();
    let rows: Vec<BoneRow> = bones
        .iter()
        .map(|&(i, anchor)| BoneRow { hero: name(i), source: name(i), anchor: anchor.map(name), keyed: true, bind_rotation: b.rest[i].0, shoulder_bridge: false })
        .collect();
    // The bone's frame in B against A's (a roll about its axis; the identity
    // for heroes that share the convention), and its index in A.
    let fixes: Vec<(usize, Q)> = bones.iter().map(|&(i, _)| (a.at(&b.skeleton.names[i]).expect("shared"), bone_fix(a, b, &b.skeleton.names[i]))).collect();
    let mut samples = vec![];
    let dt = src.frame_time();
    for (k, frame) in src.frames.iter().enumerate() {
        let w = rooted(&a.skeleton, frame);
        // Target world rotation per driven bone, in the target's order (anchors first).
        let mut g: BTreeMap<usize, Q> = BTreeMap::new();
        let mut out = BTreeMap::new();
        for (&(i, anchor), &(s, fix)) in bones.iter().zip(&fixes) {
            let target = mul(w[s].0, fix);
            g.insert(i, target);
            let delta = mul(target, conj(b.rest[i].0));
            let y = match anchor {
                Some(an) => mul(conj(mul(g[&an], conj(b.rest[an].0))), delta),
                None => delta,
            };
            let position = anchor.is_none().then(|| add(b.rest[i].1, scale(sub(w[s].1, a.rest[s].1), size)));
            out.insert(name(i), SampleBone { y, delta, position });
        }
        samples.push(Sample { time: k as f64 * dt, bones: out });
    }
    let feet: Vec<String> = ["ankle_L", "ankle_R"].iter().filter(|n| b.at(n).is_some()).map(|n| n.to_string()).collect();
    Ok((
        Export {
            policy: clip_author::POLICY.into(),
            action: label.into(),
            fps: if dt > 0. { 1. / dt } else { 30. },
            length: src.duration,
            bones: rows,
            samples,
            unmatched_hero_bones: vec![],
            mode: "as_it_looks".into(),
            keyed_source_bones: vec![],
            feet,
        },
        size,
    ))
}

/// The row the author takes for a taken clip: the whole other clip stretched,
/// or its part from the start at its own speed; never in place (the target
/// clip's own root motion carries the travel), every driven bone.
pub fn made_for(taken: &TakenClip, label: &str) -> MadeClip {
    let mut made = MadeClip::new(label.chars().take(deadlock_project::made_clip::MAX_ACTION_CHARS).collect::<String>());
    made.in_place = false;
    made.part_start_seconds = taken.part_start();
    made
}

// ---------------------------------------------------------------- the build

/// What a receipt keeps about a taken clip (absent for every other row).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TakenEntry {
    pub taken: TakenClip,
    pub switches: Switches,
    pub policy: String,
    pub source_clip_sha256: String,
    /// The other hero's clip skeleton and this hero's (paths and digests).
    pub source_skeleton: String,
    pub source_skeleton_sha256: String,
    pub target_skeleton: String,
    pub target_skeleton_sha256: String,
}

/// One taken clip: its bytes (checked with `validate_clip`), the game's clip,
/// the author's report and what the receipt keeps.
pub struct Taken {
    pub bytes: Vec<u8>,
    /// The game's clip, as the game has it.
    pub original: Vec<u8>,
    /// The clip the new one was written over and checked against: the
    /// game's, or for a `way` the game's made as long as the animation
    /// (`once`, `loop`) or holding its last pose in every frame (`hold`).
    pub template: Vec<u8>,
    pub report: MadeReport,
    pub entry: TakenEntry,
    /// This hero's leg length over the other hero's.
    pub size: f64,
    /// Body bones both heroes have that follow the other hero.
    pub driven: Vec<String>,
    /// Body bones left to this hero's own motion by `arms: own`.
    pub own: Vec<String>,
}

fn skeleton_path(id: &str) -> String {
    if id.ends_with("_c") { id.to_string() } else { format!("{id}_c") }
}
/// The roster hero named by `model` (case-blind, `.vmdl` or `.vmdl_c`).
fn roster_hero(model: &str) -> Result<Option<crate::heroes::Hero>> {
    let wanted = casefold(&compiled(model)?);
    Ok(crate::heroes::roster()?.into_iter().find(|h| compiled(&h.path).map(|p| casefold(&p) == wanted).unwrap_or(false)))
}
/// A hero's name for the words (the roster's, else the model's file stem).
pub fn hero_name(model: &str) -> String {
    roster_hero(model).ok().flatten().map(|h| h.name).unwrap_or_else(|| model.rsplit('/').next().unwrap_or(model).trim_end_matches("_c").trim_end_matches(".vmdl").to_string())
}

/// The made clips' switches a taken clip is written with: `SWITCHES` less the
/// held menu pose, which places only a clip made from an animation (a taken
/// clip has its own placement), so a taken receipt keeps its switch set.
pub const TAKING: Switches = Switches { held_menu_pose: false, ..SWITCHES };

/// The clip `target` of `target_model` taken from `taken` with `TAKING`.
pub fn author_row(archive: &Vpk, target_model: &str, target: &str, taken: &TakenClip, cancel: &CancellationToken) -> Result<Taken> {
    author_with(archive, target_model, target, taken, TAKING, cancel)
}
/// `author_row` for several rows: `lists` keeps the lists of the heroes' clips between them.
pub fn author_listed(archive: &Vpk, target_model: &str, target: &str, taken: &TakenClip, lists: &Lists, cancel: &CancellationToken) -> Result<Taken> {
    author_from(archive, target_model, target, taken, TAKING, taken_switches(), lists, cancel)
}

/// The lists of heroes' clips (`motion::catalog`) of one archive, each read once: reading them
/// takes most of the time of a taken clip.
#[derive(Default)]
pub struct Lists(std::cell::RefCell<std::collections::BTreeMap<String, std::rc::Rc<Vec<motion::CatalogClip>>>>);
impl Lists {
    pub fn of(&self, archive: &Vpk, model: &str, cancel: &CancellationToken) -> Result<std::rc::Rc<Vec<motion::CatalogClip>>> {
        let key = casefold(&compiled(model)?);
        if let Some(kept) = self.0.borrow().get(&key) {
            return Ok(kept.clone());
        }
        let listed = std::rc::Rc::new(motion::catalog(archive, model, cancel, |_| {})?);
        self.0.borrow_mut().insert(key, listed.clone());
        Ok(listed)
    }
    /// `menu_places` from these lists.
    pub fn menu_places(&self, archive: &Vpk, target_model: &str, target: &str, cancel: &CancellationToken) -> Result<Vec<motion::MenuPlace>> {
        let wanted = casefold(&compiled(target)?);
        Ok(self.of(archive, target_model, cancel)?.iter().find(|c| casefold(&c.row.target) == wanted && c.details.menu_screen.is_some()).map(|c| c.details.menu_places.clone()).unwrap_or_default())
    }
}

/// Checks the source hero and its clip: in the roster, in the game, one of
/// that hero's clips (as the Motion page lists them), a full pose. The source
/// hero may be this hero itself (`target_model`): both clips then name the
/// same skeleton, so the carry has no correction and a size of 1.
/// Returns the clip's bytes and decode.
fn source_clip(archive: &Vpk, taken: &TakenClip, lists: &Lists, cancel: &CancellationToken) -> Result<(Vec<u8>, Clip)> {
    let hero = roster_hero(&taken.hero)?;
    let model = compiled(&taken.hero)?;
    if hero.is_none() || !archive.entries.contains_key(&casefold(&model)) {
        return Err(fail(format!("{NO_SOURCE_HERO}: {}", taken.hero)));
    }
    OTHER_HERO_READS.fetch_add(1, Ordering::SeqCst);
    let listed = lists.of(archive, &taken.hero, cancel)?;
    let wanted = casefold(&compiled(&taken.clip)?);
    let row = listed.iter().map(|c| &c.row).find(|r| casefold(&r.target) == wanted).ok_or_else(|| fail(format!("{NO_SOURCE_CLIP}: {}", taken.clip)))?;
    let raw = read_other(archive, &row.target)?;
    let clip = Clip::decode(&raw).map_err(|e| fail(format!("{SOURCE_UNREADABLE}: {e}")))?;
    if clip.additive {
        return Err(fail(SOURCE_ADDITIVE));
    }
    if clip.model_space_bones > 0 {
        return Err(fail(SOURCE_MODEL_SPACE));
    }
    Ok((raw, clip))
}

/// How this hero's clip `target` is placed with the taken-clip switches
/// `opened`: held menu clips stand where the hero's own held pose does, and
/// one of a single frame is accepted only while `one_frame_menu_poses` is on;
/// only a held menu clip is turned (`held_facing`).
fn placement(target: &str, opened: TakenSwitches) -> clip_making::Placement {
    let held = is_held_menu_clip(target);
    clip_making::Placement { held_pose: held, one_frame: held && opened.one_frame_menu_poses, facing: if held { opened.held_facing } else { clip_author::Facing::AsMade }, held_height: if held { opened.held_height } else { clip_author::HeldHeight::Head }, ..Default::default() }
}
/// `placement` for a row: a row without a way is placed exactly as before
/// (by the clip's name). With a `way` the clip is placed by the `places` the
/// game plays it on: where the hero is hovered (a clip played once and held)
/// it stands where the hero's own pose does and may be turned; at the moment
/// of the pick and in the shop it stands on the floor. `hold` holds its
/// moment in every frame, and a helper bone on a still template follows the
/// nearest changed bone (`clip_author::Options::still_leaders`).
fn placement_of(target: &str, taken: &TakenClip, opened: TakenSwitches, places: &[motion::MenuPlace]) -> clip_making::Placement {
    match taken.way {
        None => placement(target, opened),
        Some(_) => {
            let held = places.contains(&motion::MenuPlace::Hover);
            clip_making::Placement {
                held_pose: held,
                one_frame: held && opened.one_frame_menu_poses,
                facing: if held { opened.held_facing } else { clip_author::Facing::AsMade },
                held_height: if held { opened.held_height } else { clip_author::HeldHeight::Head },
                held_offset: 0.,
                hold_at: taken.held_at(),
                still_leaders: true,
            }
        }
    }
}

/// The places the game plays this hero's clip `target` on (its menu graph's
/// states, `motion::ClipDetails::menu_places`), when `way` may be played
/// there, or the sentence why not. Only a clip of the menu graph that no
/// other graph of the hero names (during play the game moves on when an
/// animation ends) and that plays on a place (`way_refusal_at`). `frames`:
/// the game clip's frame count (a single frame plays once or loops only with
/// `TakenSwitches::ways_on_one_frame`).
fn way_places(archive: &Vpk, target_model: &str, target: &str, way: TakenWay, frames: usize, opened: TakenSwitches, lists: &Lists, cancel: &CancellationToken) -> Result<std::result::Result<Vec<motion::MenuPlace>, &'static str>> {
    if !opened.menu_ways {
        return Ok(Err(WAYS_OFF));
    }
    let places = lists.menu_places(archive, target_model, target, cancel)?;
    if let Some(reason) = way_refusal_at(&places, way, opened.hover_loop) {
        return Ok(Err(reason));
    }
    if way != TakenWay::Hold && frames < 2 && !opened.ways_on_one_frame {
        return Ok(Err(WAY_ONE_FRAME));
    }
    Ok(Ok(places))
}
/// The places the game plays this hero's clip `target` on: its menu graph's
/// states (`motion::ClipDetails::menu_places`), none for a clip off the menu
/// screens. Shared with clips made from an animation (`made_clips`).
pub fn menu_places(archive: &Vpk, target_model: &str, target: &str, cancel: &CancellationToken) -> Result<Vec<motion::MenuPlace>> {
    Lists::default().menu_places(archive, target_model, target, cancel)
}

/// The frame count and length a `once` or `loop` row is written with: the
/// animation's own (at least two frames).
fn way_shape(src: &Clip) -> (usize, f64) {
    let n = src.frames.len().max(2);
    (n, if src.duration > 0. { src.duration } else { (n - 1) as f64 / 30. })
}

/// The clip a taken row is written over and checked against (`Taken::template`):
/// the game's clip `original` itself without a way; for `once` and `loop` the
/// game's clip made as long as the animation `src` (`clip_encode::retime`);
/// for `hold` the game's clip with its last (held) frame in every frame, so
/// that bones the take does not write hold still too.
fn template_for(original: &[u8], taken: &TakenClip, src: &Clip) -> Result<Vec<u8>> {
    match taken.way {
        None => Ok(original.to_vec()),
        Some(way) => way_template(original, way, way_shape(src)),
    }
}
/// `template_for` with a way: for `once` and `loop` the game's clip
/// `original` made `shape` long (frames, seconds); for `hold` its last frame
/// in every frame. Shared with clips made from an animation (`made_clips`).
pub fn way_template(original: &[u8], way: TakenWay, shape: (usize, f64)) -> Result<Vec<u8>> {
    match way {
        TakenWay::Once | TakenWay::Loop => deadlock_preparation::clip_encode::retime(original, shape.0, shape.1).map_err(fail),
        TakenWay::Hold => {
            let game = Clip::decode(original).map_err(fail)?;
            let last = game.frames.last().cloned().ok_or_else(|| fail("The game's clip has no frames."))?;
            let frames = vec![last; game.frames.len()];
            deadlock_preparation::clip_encode::reencode_with(original, &frames, deadlock_preparation::clip_encode::Ranges::Keep, deadlock_preparation::clip_encode::Statics::Rewrite).map(|r| r.0).map_err(fail)
        }
    }
}

/// The clip the install check compares a staged taken clip with: the game's
/// clip `original`, made as long as the animation the receipt's entry names
/// for `once` and `loop` (read from the game, never from the staged file).
pub fn compared_clip(archive: &Vpk, kept: &TakenEntry, original: &[u8]) -> Result<Vec<u8>> {
    match kept.taken.way {
        Some(TakenWay::Once | TakenWay::Loop) => {
            let src = Clip::decode(&read_other(archive, &kept.taken.clip)?).map_err(|e| fail(format!("{SOURCE_UNREADABLE}: {e}")))?;
            let (count, seconds) = way_shape(&src);
            deadlock_preparation::clip_encode::retime(original, count, seconds).map_err(fail)
        }
        _ => Ok(original.to_vec()),
    }
}

/// The taken-clip sentence for the one reason a clip cannot be written
/// (`clip_making::refusal_with`): the reason that applies, never a list.
fn target_sentence(reason: &str) -> &'static str {
    match reason {
        clip_making::ADDITIVE => TARGET_ADDITIVE,
        clip_making::SINGLE_POSE => TARGET_SINGLE_POSE,
        clip_making::MODEL_SPACE => TARGET_MODEL_SPACE,
        clip_making::SCALED => TARGET_SCALED,
        _ => TARGET_NOT_FULL,
    }
}

/// Why this hero's clip (its bytes) cannot be taken, as the taken-clip sentence.
/// A bone size the same in every frame is carried as the game's, unless a
/// `BODY` bone (the bones a taken clip writes) is sized or hangs below a sized
/// bone: then `TARGET_SCALED` (the author's world maths has no size). The
/// clip's skeleton is read only when the clip has a sized bone.
/// `one_frame`: a clip of a single frame may be taken (`Placement::one_frame`).
fn refused(archive: &Vpk, original: &[u8], one_frame: bool) -> Result<Option<&'static str>> {
    if let Some(reason) = clip_making::refusal_with(original, one_frame).map_err(fail)? {
        return Ok(Some(target_sentence(reason)));
    }
    let sized = clip_author::sized_tracks(&Clip::decode(original).map_err(fail)?);
    if sized.iter().any(|s| *s) {
        let skeleton = made_clips::clip_skeleton(archive, original)?;
        let at = |names: &[&str]| -> BTreeSet<usize> { (0..skeleton.names.len()).filter(|&i| names.contains(&skeleton.names[i].as_str())).collect() };
        let feet: Vec<usize> = at(&["ankle_L", "ankle_R"]).into_iter().collect();
        if clip_author::size_needed(&skeleton, &sized, &at(BODY), &feet).is_some() {
            return Ok(Some(TARGET_SCALED));
        }
    }
    Ok(None)
}

/// This hero's clip, refused with the taken-clip sentences, placed as `place`.
fn target_clip(archive: &Vpk, target: &str, place: clip_making::Placement) -> Result<Vec<u8>> {
    let original = crate::read(archive, &compiled(target)?)?;
    match refused(archive, &original, place.one_frame)? {
        Some(reason) => Err(fail(reason)),
        None => Ok(original),
    }
}

/// Why this hero's clip `target` cannot be taken from another hero
/// (`TARGET_ADDITIVE`, `TARGET_SINGLE_POSE`, `TARGET_MODEL_SPACE` or
/// `TARGET_SCALED`, the sentences `author_row` refuses
/// it with), or None when it can: what the Motion page says before any row is
/// written.
pub fn target_refusal(archive: &Vpk, target: &str) -> Result<Option<&'static str>> {
    let original = crate::read(archive, &compiled(target)?)?;
    refused(archive, &original, placement(target, taken_switches()).one_frame)
}

/// What the project check and the build say of a clip saved with "Towards the camera" for a hero
/// for whose selection screen the build finds no camera (`service::ComponentService::check_extras`), after the clip's name.
pub const UNTURNED: &str = "is saved with Towards the camera, but the app finds no camera for this hero's selection screen in the game's files: it is built as the animation is made.";
/// The same where the camera is known and the held pose does not show which way its chest faces
/// (`clip_author::HELD_SHOULDERS_NOT_LEVEL`).
pub const UNTURNED_POSE: &str = "is saved with Towards the camera, but the shoulders of its pose do not show which way it faces: it is built as the animation is made.";
/// The note for a written clip (`report`) that was asked to turn towards the camera and was not
/// turned: `UNTURNED` or `UNTURNED_POSE`.
pub fn unturned(clip: &str, report: &MadeReport) -> Option<String> {
    let reason = report.held_pose.as_ref()?.turn_skipped.as_deref()?;
    let file = clip.rsplit('/').next().unwrap_or(clip);
    let name = file.split_once('.').map_or(file, |(name, _)| name);
    Some(format!("{name} {}", if reason == clip_author::HELD_NO_CAMERA { UNTURNED } else { UNTURNED_POSE }))
}
/// `author_row` with other switches (tests and comparisons only).
pub fn author_with(archive: &Vpk, target_model: &str, target: &str, taken: &TakenClip, switches: Switches, cancel: &CancellationToken) -> Result<Taken> {
    author_opened(archive, target_model, target, taken, switches, taken_switches(), cancel)
}

/// `author_with` with other taken-clip switches (tests and comparisons only).
pub fn author_opened(archive: &Vpk, target_model: &str, target: &str, taken: &TakenClip, switches: Switches, opened: TakenSwitches, cancel: &CancellationToken) -> Result<Taken> {
    author_from(archive, target_model, target, taken, switches, opened, &Lists::default(), cancel)
}
#[allow(clippy::too_many_arguments)]
fn author_from(archive: &Vpk, target_model: &str, target: &str, taken: &TakenClip, switches: Switches, opened: TakenSwitches, lists: &Lists, cancel: &CancellationToken) -> Result<Taken> {
    let ready = ready(archive, target_model, target, taken, opened, lists, cancel)?;
    cancel.check()?;
    let Ready { place, original, template, src, source_sha256, source_skeleton, target_skeleton, a, b, made, packet } = ready;
    let copied = packet.is_none();
    let (bytes, report, size, driven, own) = match packet {
        None => {
            let (bytes, report) = clip_making::author_copied(&template, &b.skeleton, &src, &made.action, &made, switches, place).map_err(fail)?;
            let driven = BODY.iter().filter(|n| b.at(n).is_some()).map(|n| n.to_string()).collect();
            (bytes, report, 1., driven, vec![])
        }
        Some((packet, size)) => {
            let (bytes, report) = clip_making::author_placed(&template, &b.skeleton, &packet, &made, switches, place).map_err(fail)?;
            let driven = packet.bones.iter().map(|r| r.hero.clone()).collect();
            let own = if taken.arms == TakenArms::Own { ARMS.iter().filter(|n| b.at(n).is_some() && a.at(n).is_some()).map(|n| n.to_string()).collect() } else { vec![] };
            (bytes, report, size, driven, own)
        }
    };
    motion::validate_clip(&template, &bytes, cancel)?;
    let entry = TakenEntry {
        taken: taken.clone(),
        switches,
        policy: policy_of(target, taken, copied).into(),
        source_clip_sha256: source_sha256,
        source_skeleton,
        source_skeleton_sha256: a.skeleton_sha256.clone(),
        target_skeleton,
        target_skeleton_sha256: b.skeleton_sha256.clone(),
    };
    Ok(Taken { bytes, original, template, report, entry, size, driven, own })
}

/// Everything a taken clip is written from.
struct Ready {
    place: clip_making::Placement,
    original: Vec<u8>,
    template: Vec<u8>,
    src: Clip,
    source_sha256: String,
    source_skeleton: String,
    target_skeleton: String,
    a: Body,
    b: Body,
    made: MadeClip,
    /// The packet and the size (`export`); none where both sides have the same skeleton file and
    /// every bone is as the animation has it.
    packet: Option<(Export, f64)>,
}

/// Reads what the clip `target` is written from, or says why it cannot be.
fn ready(archive: &Vpk, target_model: &str, target: &str, taken: &TakenClip, opened: TakenSwitches, lists: &Lists, cancel: &CancellationToken) -> Result<Ready> {
    taken.validate().map_err(fail)?;
    let places = match taken.way {
        Some(way) => {
            let raw = crate::read(archive, &compiled(target)?)?;
            let frames = Clip::decode(&raw).map_err(fail)?.frames.len();
            way_places(archive, target_model, target, way, frames, opened, lists, cancel)?.map_err(fail)?
        }
        None => vec![],
    };
    let mut place = placement_of(target, taken, opened, &places);
    if taken.turn == Some(TakenTurn::Camera) {
        if !opened.held_toward_camera {
            return Err(fail(TURN_OFF));
        }
        if !place.held_pose {
            return Err(fail(TURN_NOT_HOVERED));
        }
        let since = crate::unread::Since::now(Some(archive));
        let stand = motion::selection_stand_of(archive, target_model);
        // Not turned only where the game has no camera for the hero, never because its map could not be read.
        if stand.is_none() && since.count(Some(archive)) > 0 {
            return Err(fail(CAMERA_UNREAD));
        }
        place.facing = match stand {
            // A hero the map leans over: the pose stands upright there.
            Some((camera, Some(lean))) => clip_author::Facing::TowardUpright(camera, lean),
            _ => clip_author::Facing::Toward(stand.map(|s| s.0)),
        };
    }
    let original = target_clip(archive, target, place)?;
    let (source_raw, src) = source_clip(archive, taken, lists, cancel)?;
    cancel.check()?;
    if let Some(at) = taken.held_at() {
        if at > src.duration + 1e-6 {
            return Err(fail(format!("{HOLD_PAST_END} (at {at:.3} s, the animation has {:.3} s)", src.duration)));
        }
    }
    let template = template_for(&original, taken, &src)?;
    let source_skeleton = skeleton_path(&src.skeleton);
    let source_bytes = read_other(archive, &source_skeleton)?;
    let a = Body::new(Skeleton::decode(&source_bytes).map_err(|e| fail(format!("{SOURCE_UNREADABLE}: {e}")))?, sha(&source_bytes));
    let game = Clip::decode(&template).map_err(fail)?;
    if let Some(start) = taken.part_start() {
        if start + game.duration > src.duration + 1e-6 {
            return Err(fail(format!("{PART_TOO_LONG} (from {start:.3} s this clip needs {:.3} s, the other hero's clip has {:.3} s)", game.duration, src.duration)));
        }
    }
    let target_skeleton = skeleton_path(&game.skeleton);
    let target_bytes = crate::read(archive, &target_skeleton)?;
    let b = Body::new(Skeleton::decode(&target_bytes).map_err(fail)?, sha(&target_bytes));
    let names = (hero_name(&taken.hero), hero_name(target_model));
    let stem = taken.clip.rsplit('/').next().unwrap_or(&taken.clip).trim_end_matches(".vnmclip_c");
    let label = format!("{} {stem}", names.0);
    let made = made_for(taken, &label);
    // The same skeleton file on both sides: every bone as the animation has it.
    let copied = opened.same_skeleton && taken.arms == TakenArms::Source && casefold(&source_skeleton) == casefold(&target_skeleton) && a.skeleton_sha256 == b.skeleton_sha256;
    let packet = if copied {
        None
    } else {
        if let Some(why) = body_mismatch(&a, &b, (&names.0, &names.1)) {
            let own = casefold(&compiled(&taken.hero)?) == casefold(&compiled(target_model)?);
            return Err(fail(format!("{} ({why}).", if own { OWN_BODY_NOT_CARRIED } else { BODY_NOT_CARRIED })));
        }
        Some(export(&a, &b, &src, taken.arms, &label).map_err(|e| fail(format!("{SOURCE_UNREADABLE}: {e}")))?)
    };
    Ok(Ready { place, original, template, source_sha256: sha(&source_raw), src, source_skeleton, target_skeleton, a, b, made, packet })
}

/// Whether the rows' taken clips are the ones a receipt's entries were built
/// from (rows matched by target, case-blind): the same choice (way and held
/// moment included), switches and policy. Rows and entries without `taken`
/// always agree here.
pub fn same_rows(rows: &[ResourceReplacement], entries: &[motion::AnimationEntry]) -> bool {
    let opened = taken_switches();
    rows.iter().all(|row| {
        let target = casefold(row.target.as_deref().unwrap_or_default());
        let entry = entries.iter().find(|e| casefold(&e.target) == target || casefold(&e.target) == format!("{target}_c"));
        match (&row.taken, entry.and_then(|e| e.taken.as_ref())) {
            (None, None) => true,
            (Some(taken), Some(kept)) => *taken == kept.taken && kept.switches == TAKING && kept.policy == policy_of(&target, taken, copied_entry(kept, opened)),
            _ => false,
        }
    })
}

/// The install check: the other hero's clip and both skeletons are the ones
/// the build read (only read when there are taken entries), and the policy is
/// the one this version writes for the entry.
pub fn verify_entries(archive: &Vpk, entries: &[motion::AnimationEntry], cancel: &CancellationToken) -> Result<()> {
    let opened = taken_switches();
    for entry in entries {
        let Some(kept) = &entry.taken else { continue };
        cancel.check()?;
        let digest = |path: &str, other: bool| -> Option<String> {
            let raw = if other { read_other(archive, path) } else { crate::read(archive, path) };
            raw.ok().map(|r| sha(&r))
        };
        if kept.policy != policy_of(&entry.target, &kept.taken, copied_entry(kept, opened))
            || digest(&kept.taken.clip, true).as_deref() != Some(kept.source_clip_sha256.as_str())
            || digest(&kept.source_skeleton, true).as_deref() != Some(kept.source_skeleton_sha256.as_str())
            || digest(&kept.target_skeleton, false).as_deref() != Some(kept.target_skeleton_sha256.as_str())
        {
            return Err(fail(GAME_CHANGED));
        }
    }
    Ok(())
}

/// A short digest of the bytes (the preview's cache key).
pub fn digest(bytes: &[u8]) -> String {
    made_clips::digest(bytes)
}

// ---------------------------------------------------------------- for the page

/// A hero's clip skeleton as its model names it (the first `.vnmskel` of the
/// model's references): what the hero list compares, without reading clips.
pub fn model_body(archive: &Vpk, model: &str) -> Result<Body> {
    let path = compiled(model)?;
    let references = deadlock_vpk::resource_references(&crate::read(archive, &path)?).map_err(fail)?;
    let mut skeletons: Vec<String> = references.iter().filter(|s| s.ends_with(".vnmskel") || s.ends_with(".vnmskel_c")).map(|s| skeleton_path(s)).collect();
    skeletons.sort_by_key(|s| casefold(s));
    let first = skeletons.first().ok_or_else(|| fail("The hero's model names no animation skeleton."))?;
    let raw = crate::read(archive, first)?;
    Ok(Body::new(Skeleton::decode(&raw).map_err(fail)?, sha(&raw)))
}

/// One hero a clip can be taken from (the page's hero list).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceHero {
    /// The roster's model path (what a row's `taken.hero` holds).
    pub hero: String,
    pub name: String,
    /// Whether its body can be carried onto this hero.
    pub usable: bool,
    /// Why not (one sentence), when not usable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Every roster hero but `target_model`, each with whether its clips can be
/// carried onto it (decided from both skeletons' bones).
pub fn source_heroes(archive: &Vpk, target_model: &str, cancel: &CancellationToken) -> Result<Vec<SourceHero>> {
    let own = casefold(&compiled(target_model)?);
    let target_name = hero_name(target_model);
    let target = model_body(archive, target_model);
    let mut out = vec![];
    for hero in crate::heroes::roster()? {
        cancel.check()?;
        if casefold(&compiled(&hero.path)?) == own {
            continue;
        }
        let reason = if !archive.entries.contains_key(&casefold(&compiled(&hero.path)?)) {
            Some(format!("{NO_SOURCE_HERO}: {}", hero.path))
        } else {
            match (&target, &model_body(archive, &hero.path)) {
                (Err(e), _) | (_, Err(e)) => Some(crate::unread::note_of(&format!("{SOURCE_UNREADABLE}: {{}}"), e)),
                (Ok(t), Ok(s)) => body_mismatch(&s, t, (&hero.name, &target_name)).map(|why| format!("{BODY_NOT_CARRIED} ({why}).")),
            }
        };
        out.push(SourceHero { hero: hero.path.clone(), name: hero.name.clone(), usable: reason.is_none(), reason });
    }
    Ok(out)
}

/// Why this hero's own animations cannot be carried onto its clips
/// (`OWN_BODY_NOT_CARRIED` with what its skeleton lacks, decided as
/// `source_heroes` decides for another hero), or None when they can or the
/// skeleton cannot be read (the row's report then says why).
pub fn own_refusal(archive: &Vpk, target_model: &str) -> Option<String> {
    let body = model_body(archive, target_model).ok()?;
    let name = hero_name(target_model);
    body_mismatch(&body, &body, (&name, &name)).map(|why| format!("{OWN_BODY_NOT_CARRIED} ({why})."))
}

/// One clip of the other hero, for a chosen clip of this hero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceClip {
    /// Its game path (what a row's `taken.clip` holds).
    pub clip: String,
    pub label: String,
    pub name: String,
    pub group: crate::clip_names::Group,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<crate::clip_names::Direction>,
    pub seconds: f64,
    pub frames: u32,
    /// 0: the same name; 1: the same group and direction; 2: the same group; 3: the rest.
    pub rank: u8,
    pub usable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// A clip of the hero's menu screens (the catalog's `menu_screen`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_screen: Option<motion::MenuScreen>,
}

/// The other hero's clips for this hero's clip `target`, the same name first,
/// then the same group and direction, then the same group, then the rest (by
/// name within each). Copies the compiler derived (`x.vnmclip+…`) are left
/// out; layers are listed but not usable.
pub fn source_clips(target: &motion::CatalogClip, other: &[motion::CatalogClip]) -> Vec<SourceClip> {
    let mut out: Vec<SourceClip> = other
        .iter()
        .filter(|c| c.details.derived_from.is_none())
        .map(|c| {
            let rank = if c.row.label.eq_ignore_ascii_case(&target.row.label) {
                0
            } else if c.details.group == target.details.group && c.details.direction == target.details.direction {
                1
            } else if c.details.group == target.details.group {
                2
            } else {
                3
            };
            let reason = c.row.summary.additive.then(|| SOURCE_ADDITIVE.to_string());
            SourceClip {
                clip: c.row.target.clone(),
                label: c.row.label.clone(),
                name: c.details.name.clone(),
                group: c.details.group,
                direction: c.details.direction,
                seconds: c.row.summary.duration,
                frames: c.row.summary.frames,
                rank,
                usable: reason.is_none(),
                reason,
                menu_screen: c.details.menu_screen,
            }
        })
        .collect();
    out.sort_by(|a, b| (a.rank, casefold(&a.label)).cmp(&(b.rank, casefold(&b.label))));
    out
}

/// The clips offered for this hero's clip `target` and its set: another
/// hero's clips (`other`) as `source_clips` and `clip_set` give them, or with
/// `other` None this hero's own clips (`own`): every full pose but `target`
/// itself (layers and derived copies left out), and no set (each member
/// would be taken from itself).
pub fn sources_for(target: &motion::CatalogClip, own: &[motion::CatalogClip], other: Option<&[motion::CatalogClip]>) -> (Vec<SourceClip>, Option<ClipSet>) {
    match other {
        Some(other) => (source_clips(target, other), clip_set(&target.row.label, own, other)),
        None => {
            let replaced = casefold(&target.row.target);
            let clips = source_clips(target, own).into_iter().filter(|c| c.usable && casefold(&c.clip) != replaced).collect();
            (clips, None)
        }
    }
}

/// Clips that belong together: taking one of them from another hero usually
/// means taking all of them (each is still its own row).
pub const SETS: &[(&str, &[&str])] = &[
    ("dash", &["dash_ground", "dash_air_forward", "dash_air_back", "dash_air_left", "dash_air_right"]),
    ("slide", &["slide_start", "slide_loop", "slide_getup"]),
];
/// One clip of a set: this hero's clip and the other hero's clip of the same name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetMember {
    pub label: String,
    /// This hero's clip (its game path), when the hero has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// The other hero's clip of the same name, when that hero has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<String>,
    /// Both clips are there and both are full poses.
    pub usable: bool,
}
/// The set this hero's clip `label` belongs to, with every member matched by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipSet {
    pub name: String,
    pub members: Vec<SetMember>,
}
/// The set `label` belongs to (case-blind), its members found in this hero's
/// clips (`own`) and the other hero's (`other`) by name; None when the clip
/// is in no set.
pub fn clip_set(label: &str, own: &[motion::CatalogClip], other: &[motion::CatalogClip]) -> Option<ClipSet> {
    let (name, labels) = SETS.iter().find(|(_, labels)| labels.iter().any(|l| l.eq_ignore_ascii_case(label)))?;
    let find = |clips: &[motion::CatalogClip], l: &str| clips.iter().find(|c| c.row.label.eq_ignore_ascii_case(l) && c.details.derived_from.is_none()).map(|c| (c.row.target.clone(), c.row.summary.additive));
    let members = labels
        .iter()
        .map(|l| {
            let (target, clip) = (find(own, l), find(other, l));
            let usable = matches!((&target, &clip), (Some((_, false)), Some((_, false))));
            SetMember { label: (*l).to_string(), target: target.map(|t| t.0), clip: clip.map(|c| c.0), usable }
        })
        .collect();
    Some(ClipSet { name: (*name).to_string(), members })
}

/// What a taken clip makes, for the page ("What the app makes").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TakenReport {
    /// The author's own report (the same one a made clip has).
    pub made: MadeReport,
    /// The other hero's name.
    pub source_name: String,
    /// Body bones that follow the other hero.
    pub driven: Vec<String>,
    /// Body bones left to this hero's own motion by `arms: own`.
    pub own: Vec<String>,
    /// This hero's bones the other hero has no bone of that name for (they
    /// keep this hero's own motion).
    pub not_matched: Vec<String>,
    /// How much faster (positive) or slower (negative) the other hero's clip
    /// plays, in percent (0 at its own speed).
    pub speed_percent: f64,
    /// The one lift of the whole clip that puts the feet on this hero's floor (inches).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor_lift_inches: Option<f64>,
    /// This hero's leg length over the other hero's.
    pub size: f64,
}
/// The report of `author_row`'s clip.
pub fn report(archive: &Vpk, taken: &TakenClip, made: &Taken) -> Result<TakenReport> {
    let source = Skeleton::decode(&crate::read(archive, &made.entry.source_skeleton)?).map_err(fail)?;
    let target = Skeleton::decode(&crate::read(archive, &made.entry.target_skeleton)?).map_err(fail)?;
    let theirs: BTreeSet<&str> = source.names.iter().map(String::as_str).collect();
    let not_matched = target.names.iter().skip(1).filter(|n| !theirs.contains(n.as_str())).cloned().collect();
    let r = &made.report;
    Ok(TakenReport {
        made: r.clone(),
        source_name: hero_name(&taken.hero),
        driven: made.driven.clone(),
        own: made.own.clone(),
        not_matched,
        speed_percent: if taken.part_start().is_some() || !(r.stretch > 0.) { 0. } else { (r.stretch - 1.) * 100. },
        floor_lift_inches: r.floor_lift_inches,
        size: made.size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::MenuPlace::{self, Click, Hover, Shop};

    fn turn(axis: usize, angle: f64) -> Q {
        let mut q = [0., 0., 0., (angle / 2.).cos()];
        q[axis] = (angle / 2.).sin();
        q
    }
    /// A made-up humanoid: root, the body bones, three finger bases on the left
    /// hand for a palm, and a weapon under the root, without the `drop` bones.
    /// `roll` turns the left upper arm's rest frame about its own axis.
    fn humanoid(drop: &[&str], roll: f64) -> Skeleton {
        let mut names = vec!["root_motion".to_string()];
        let mut parents = vec![-1];
        let mut reference = vec![Local::IDENTITY];
        let add = |name: &str, parent: &str, position: V, rotation: Q, names: &mut Vec<String>, parents: &mut Vec<i32>, reference: &mut Vec<Local>| {
            let p = names.iter().position(|n| n == parent).map_or(0, |p| p as i32);
            names.push(name.into());
            parents.push(p);
            reference.push(Local { position, rotation, scale: 1. });
        };
        let chain: &[(&str, &str, V, Q)] = &[
            ("pelvis", "root_motion", [0., 0., 40.], [0., 0., 0., 1.]),
            ("spine_0", "pelvis", [5., 0., 0.], turn(1, -std::f64::consts::FRAC_PI_2)),
            ("spine_1", "spine_0", [5., 0., 0.], [0., 0., 0., 1.]),
            ("spine_2", "spine_1", [5., 0., 0.], [0., 0., 0., 1.]),
            ("spine_3", "spine_2", [5., 0., 0.], [0., 0., 0., 1.]),
            ("neck_0", "spine_3", [5., 0., 0.], [0., 0., 0., 1.]),
            ("head", "neck_0", [4., 0., 0.], [0., 0., 0., 1.]),
            ("clavicle_L", "spine_3", [3., 2., 0.], turn(2, 1.2)),
            ("arm_upper_L", "clavicle_L", [4., 0., 0.], turn(0, roll)),
            ("arm_lower_L", "arm_upper_L", [10., 0., 0.], [0., 0., 0., 1.]),
            ("hand_L", "arm_lower_L", [10., 0., 0.], [0., 0., 0., 1.]),
            ("finger_middle_0_L", "hand_L", [3., 0., 0.], [0., 0., 0., 1.]),
            ("finger_index_0_L", "hand_L", [3., 1., 0.], [0., 0., 0., 1.]),
            ("finger_pinky_0_L", "hand_L", [3., -1., 0.], [0., 0., 0., 1.]),
            ("clavicle_R", "spine_3", [3., -2., 0.], turn(2, -1.2)),
            ("arm_upper_R", "clavicle_R", [-4., 0., 0.], [0., 0., 0., 1.]),
            ("arm_lower_R", "arm_upper_R", [-10., 0., 0.], [0., 0., 0., 1.]),
            ("hand_R", "arm_lower_R", [-10., 0., 0.], [0., 0., 0., 1.]),
            ("leg_upper_L", "pelvis", [0., 4., -2.], turn(1, std::f64::consts::FRAC_PI_2)),
            ("leg_lower_L", "leg_upper_L", [18., 0., 0.], [0., 0., 0., 1.]),
            ("ankle_L", "leg_lower_L", [18., 0., 0.], [0., 0., 0., 1.]),
            ("ball_L", "ankle_L", [3., 0., 3.], [0., 0., 0., 1.]),
            ("leg_upper_R", "pelvis", [0., -4., -2.], turn(1, std::f64::consts::FRAC_PI_2)),
            ("leg_lower_R", "leg_upper_R", [-18., 0., 0.], [0., 0., 0., 1.]),
            ("ankle_R", "leg_lower_R", [-18., 0., 0.], [0., 0., 0., 1.]),
            ("ball_R", "ankle_R", [-3., 0., 3.], [0., 0., 0., 1.]),
            ("weapon", "root_motion", [10., 0., 40.], [0., 0., 0., 1.]),
        ];
        for (name, parent, position, rotation) in chain {
            if !drop.contains(name) {
                add(name, parent, *position, *rotation, &mut names, &mut parents, &mut reference);
            }
        }
        Skeleton { id: "models/test/test.vnmskel".into(), names, parents, reference }
    }
    fn body(drop: &[&str], roll: f64) -> Body {
        Body::new(humanoid(drop, roll), String::new())
    }
    /// A clip of `skel`'s rest pose with the left upper arm turned by `angle` about z.
    fn clip(skel: &Skeleton, angle: f64, frames: usize) -> Clip {
        let arm = skel.names.iter().position(|n| n == "arm_upper_L").unwrap();
        let frames = (0..frames)
            .map(|k| {
                let mut f = skel.reference.clone();
                f[arm].rotation = mul(f[arm].rotation, turn(2, angle * k as f64 / (frames.max(2) - 1) as f64));
                f
            })
            .collect();
        Clip { skeleton: skel.id.clone(), duration: 1., additive: false, frames, root_motion: vec![], model_space_bones: 0 }
    }

    #[test]
    fn the_body_bones_both_heroes_have_are_driven_and_fingers_never() {
        let (a, b) = (body(&[], 0.), body(&[], 0.));
        assert_eq!(body_mismatch(&a, &b, ("A", "B")), None);
        let driven: Vec<&str> = driven_bones(&a, &b, TakenArms::Source).iter().map(|&(i, _)| b.skeleton.names[i].as_str()).collect();
        let mut expected: Vec<&str> = BODY.to_vec();
        expected.sort_by_key(|n| b.at(n).unwrap());
        assert_eq!(driven, expected);
        assert!(!driven.iter().any(|n| n.starts_with("finger_") || *n == "weapon" || *n == "root_motion"));
        // Each bone's anchor is its nearest driven ancestor; the pelvis hangs from the root.
        for (i, anchor) in driven_bones(&a, &b, TakenArms::Source) {
            let name = &b.skeleton.names[i];
            assert_eq!(anchor.is_none(), name == "pelvis", "{name}");
        }
        // Own arms: the arm and hand chains are not driven, everything else is.
        let own: Vec<&str> = driven_bones(&a, &b, TakenArms::Own).iter().map(|&(i, _)| b.skeleton.names[i].as_str()).collect();
        assert_eq!(own.len(), BODY.len() - ARMS.len());
        assert!(own.iter().all(|n| !ARMS.contains(n)));
    }

    #[test]
    fn heroes_without_the_body_are_refused_from_their_bones() {
        let full = body(&[], 0.);
        let short_spine = body(&["spine_1", "spine_2"], 0.);
        assert_eq!(body_mismatch(&full, &short_spine, ("Haze", "Other")).unwrap(), "Other has no spine_1, spine_2");
        let both = body_mismatch(&body(&["head"], 0.), &body(&["ball_L"], 0.), ("A", "B")).unwrap();
        assert_eq!(both, "A has no head; B has no ball_L");
        // A body bone that hangs from another body bone than in the other hero.
        let mut moved = humanoid(&[], 0.);
        let neck = moved.names.iter().position(|n| n == "neck_0").unwrap();
        moved.parents[neck] = moved.names.iter().position(|n| n == "spine_1").unwrap() as i32;
        let reason = body_mismatch(&full, &Body::new(moved, String::new()), ("A", "B")).unwrap();
        assert_eq!(reason, "neck_0 hangs from spine_3 on A and from spine_1 on B");
    }

    #[test]
    fn a_hero_s_own_body_is_named_once() {
        let short_spine = body(&["pelvis", "spine_1", "spine_2"], 0.);
        assert_eq!(body_mismatch(&short_spine, &short_spine, ("Sample", "Sample")).unwrap(), "Sample has no pelvis, spine_1, spine_2");
        // A body bone under no body bone, on the hero's own body.
        let mut loose = humanoid(&[], 0.);
        let neck = loose.names.iter().position(|n| n == "neck_0").unwrap();
        loose.parents[neck] = -1;
        let loose = Body::new(loose, String::new());
        assert_eq!(body_mismatch(&loose, &loose, ("Sample", "Sample")).unwrap(), "neck_0 hangs from no body bone on Sample");
        // Two heroes still name both.
        assert_eq!(body_mismatch(&short_spine, &short_spine, ("A", "B")).unwrap(), "A has no pelvis, spine_1, spine_2; B has no pelvis, spine_1, spine_2");
    }

    #[test]
    fn as_it_looks_copies_the_pose_and_corrects_the_roll_of_a_bone() {
        // B's left upper arm is rolled half a turn about its own axis at rest: the
        // made arm still points and turns where A's does, rolled as B's own.
        let (a, b) = (body(&[], 0.), body(&[], std::f64::consts::PI));
        let src = clip(&a.skeleton, 0.8, 5);
        let (export, size) = export(&a, &b, &src, TakenArms::Source, "A clip").unwrap();
        assert!((size - 1.).abs() < 1e-12);
        assert_eq!(export.samples.len(), 5);
        assert_eq!(export.mode, "as_it_looks");
        let arm_a = a.at("arm_upper_L").unwrap();
        let arm_b = b.at("arm_upper_L").unwrap();
        for (k, sample) in export.samples.iter().enumerate() {
            let w = rooted(&a.skeleton, &src.frames[k]);
            let made = sample.bones["arm_upper_L"].delta;
            // The made world rotation is delta · rest(B); its x axis is A's.
            let world = mul(made, b.rest[arm_b].0);
            let (xa, xb) = (rotate(w[arm_a].0, [1., 0., 0.]), rotate(world, [1., 0., 0.]));
            assert!(dist(xa, xb) < 1e-9, "frame {k}");
            // And B's own rest roll is kept: y axes are opposite.
            let (ya, yb) = (rotate(w[arm_a].0, [0., 1., 0.]), rotate(world, [0., 1., 0.]));
            assert!(dist(ya, scale(yb, -1.)) < 1e-9, "frame {k}");
        }
        // Only the pelvis carries a position.
        assert!(export.samples[0].bones.iter().all(|(n, s)| s.position.is_some() == (n == "pelvis")));
        // With own arms the arm is not in the packet.
        let (own, _) = super::export(&a, &b, &src, TakenArms::Own, "A clip").unwrap();
        assert!(!own.bones.iter().any(|r| ARMS.contains(&r.hero.as_str())));
        assert!(!own.samples[0].bones.contains_key("arm_upper_L"));
    }

    fn listed(label: &str, group: crate::clip_names::Group, direction: Option<crate::clip_names::Direction>, additive: bool) -> motion::CatalogClip {
        motion::CatalogClip {
            row: motion::AnimationRow {
                target: format!("models/heroes/a/clips/{label}.vnmclip_c"),
                label: label.into(),
                summary: motion::Summary { skeleton: "s".into(), frames: 31, duration: 1., tracks: 3, events: 0, additive },
            },
            details: motion::ClipDetails { name: label.into(), group, direction, graph_named: true, derived_from: None, ends_where_starts: false, menu_screen: None, menu_places: vec![] },
        }
    }

    #[test]
    fn the_other_heros_clips_come_same_name_first_then_group_and_direction() {
        use crate::clip_names::{Direction::*, Group::*};
        let target = listed("dash_ground", Movement, Some(Forward), false);
        let mut derived = listed("dash_ground.vnmclip+non_additive", Movement, Some(Forward), false);
        derived.details.derived_from = Some("x".into());
        let other = vec![
            listed("zz_emote", Other, None, false),
            listed("run_back", Movement, Some(Backward), false),
            listed("weapon_run_n", Movement, Some(Forward), false),
            listed("lean_forward", Movement, Some(Forward), true),
            listed("Dash_Ground", Movement, None, false),
            derived,
        ];
        let clips = source_clips(&target, &other);
        let order: Vec<(&str, u8, bool)> = clips.iter().map(|c| (c.label.as_str(), c.rank, c.usable)).collect();
        assert_eq!(order, [("Dash_Ground", 0, true), ("lean_forward", 1, false), ("weapon_run_n", 1, true), ("run_back", 2, true), ("zz_emote", 3, true)]);
        assert_eq!(clips[1].reason.as_deref(), Some(SOURCE_ADDITIVE));
        assert_eq!((clips[0].seconds, clips[0].frames), (1., 31));
    }

    #[test]
    fn the_hero_s_own_list_leaves_out_the_replaced_clip_layers_and_copies_and_has_no_set() {
        use crate::clip_names::{Direction::*, Group::*};
        let target = listed("dash_ground", Movement, Some(Forward), false);
        let mut derived = listed("melee.vnmclip+non_additive", Weapon, None, false);
        derived.details.derived_from = Some("x".into());
        let mut menu = listed("ui_hero_select", Other, None, false);
        menu.details.menu_screen = Some(motion::MenuScreen::Held);
        let mut upper = listed("DASH_GROUND", Movement, Some(Forward), false);
        upper.row.target = target.row.target.to_uppercase();
        let own = vec![upper, listed("dash_air_back", Movement, Some(Backward), false), listed("lean_forward", Movement, Some(Forward), true), listed("melee", Weapon, None, false), derived, menu];
        let (clips, set) = sources_for(&target, &own, None);
        let shown: Vec<(&str, bool)> = clips.iter().map(|c| (c.label.as_str(), c.usable)).collect();
        assert_eq!(shown, [("dash_air_back", true), ("melee", true), ("ui_hero_select", true)]);
        assert_eq!(clips[2].menu_screen, Some(motion::MenuScreen::Held));
        assert_eq!(clips[0].menu_screen, None);
        assert!(set.is_none(), "a set taken from itself changes nothing");
        // Another hero: the list and the set as before.
        let other: Vec<_> = ["dash_ground", "dash_air_back"].iter().map(|l| listed(l, Movement, None, false)).collect();
        let (clips, set) = sources_for(&target, &own, Some(&other));
        assert_eq!(clips, source_clips(&target, &other));
        assert_eq!(set, clip_set("dash_ground", &own, &other));
        assert!(set.is_some());
    }

    #[test]
    fn a_dash_is_a_set_of_five_matched_by_name() {
        use crate::clip_names::Group::*;
        let own: Vec<_> = ["dash_ground", "dash_air_forward", "dash_air_back", "dash_air_left", "dash_air_right", "jump"].iter().map(|l| listed(l, Movement, None, false)).collect();
        let mut other: Vec<_> = ["dash_ground", "dash_air_forward", "dash_air_back", "dash_air_left"].iter().map(|l| listed(l, Movement, None, false)).collect();
        other[3].row.summary.additive = true;
        let set = clip_set("DASH_AIR_BACK", &own, &other).unwrap();
        assert_eq!(set.name, "dash");
        let shown: Vec<(&str, bool, bool, bool)> = set.members.iter().map(|m| (m.label.as_str(), m.target.is_some(), m.clip.is_some(), m.usable)).collect();
        assert_eq!(shown, [("dash_ground", true, true, true), ("dash_air_forward", true, true, true), ("dash_air_back", true, true, true), ("dash_air_left", true, true, false), ("dash_air_right", true, false, false)]);
        assert!(clip_set("jump", &own, &other).is_none());
        assert_eq!(clip_set("slide_loop", &own, &other).unwrap().members.len(), 3);
    }

    #[test]
    fn held_menu_clips_are_decided_by_name_in_one_place_with_their_own_policy() {
        for target in ["models/heroes/a/clips/ui_hero_select.vnmclip_c", "models/heroes/a/clips/UI_Main_Menu.vnmclip_c", "models/heroes/a/clips/ui_matchmaking.vnmclip", "models/heroes/a/clips/ui_hero_reveal.vnmclip_c", "models/heroes/a/clips/ui_hero_pose.vnmclip_c"] {
            assert!(is_held_menu_clip(target), "{target}");
            assert_eq!(policy_for(target), HELD_MENU_POLICY);
            assert!(placement(target, TAKEN_SWITCHES).held_pose);
        }
        for target in ["models/heroes/a/clips/ui_shop.vnmclip_c", "models/heroes/a/clips/ui_hero_info.vnmclip_c", "models/heroes/a/clips/ui_pose.vnmclip_c", "models/heroes/a/clips/ui_hero_select_alt1.vnmclip_c", "models/heroes/a/clips/weapon_run_n.vnmclip_c"] {
            assert!(!is_held_menu_clip(target), "{target}");
            assert_eq!(policy_for(target), POLICY, "gameplay clips keep their version");
            assert_eq!(placement(target, TakenSwitches { one_frame_menu_poses: true, held_facing: clip_author::Facing::AsGame, ..TAKEN_SWITCHES }), clip_making::Placement::default());
        }
        assert_ne!(POLICY, HELD_MENU_POLICY);
    }

    #[test]
    fn a_menu_clip_built_with_the_earlier_version_reads_as_changed_and_gameplay_clips_do_not() {
        let entry = |target: &str, policy: &str| motion::AnimationEntry {
            target: target.into(),
            source: "x".into(),
            source_sha256: String::new(),
            original_sha256: String::new(),
            output_sha256: None,
            status: "verified".into(),
            made: None,
            taken: Some(TakenEntry {
                taken: TakenClip::new("models/heroes/b/b.vmdl", "models/heroes/b/clips/ui_hero_select.vnmclip_c"),
                switches: TAKING,
                policy: policy.into(),
                source_clip_sha256: String::new(),
                source_skeleton: String::new(),
                source_skeleton_sha256: String::new(),
                target_skeleton: String::new(),
                target_skeleton_sha256: String::new(),
            }),
            face: None,
        };
        let row = |target: &str| ResourceReplacement { enabled: Some(true), target: Some(target.into()), taken: Some(TakenClip::new("models/heroes/b/b.vmdl", "models/heroes/b/clips/ui_hero_select.vnmclip_c")), ..Default::default() };
        let (menu, run) = ("models/heroes/a/clips/ui_hero_select.vnmclip_c", "models/heroes/a/clips/weapon_run_n.vnmclip_c");
        assert!(!same_rows(&[row(menu)], &[entry(menu, POLICY)]), "built before: a new build is needed");
        assert!(same_rows(&[row(menu)], &[entry(menu, HELD_MENU_POLICY)]));
        assert!(same_rows(&[row(run)], &[entry(run, POLICY)]), "gameplay rows built before stay current");
        assert!(!same_rows(&[row(run)], &[entry(run, HELD_MENU_POLICY)]));
    }

    /// A refused clip is told the one reason that applies: every reason the
    /// clip writer gives has its own sentence, and none of them is a list.
    #[test]
    fn a_clip_that_cannot_be_taken_is_told_the_one_reason_that_applies() {
        let told = [
            (clip_making::ADDITIVE, TARGET_ADDITIVE, "on top of other clips"),
            (clip_making::SINGLE_POSE, TARGET_SINGLE_POSE, "a single pose"),
            (clip_making::MODEL_SPACE, TARGET_MODEL_SPACE, "measured from the model"),
            (clip_making::SCALED, TARGET_SCALED, "change size"),
        ];
        for (reason, sentence, words) in told {
            assert_eq!(target_sentence(reason), sentence);
            assert!(sentence.starts_with("This clip cannot be taken from another hero. ") && sentence.contains(words), "{sentence}");
            assert_ne!(sentence, TARGET_NOT_FULL);
            // No other reason's words in this reason's sentence.
            for (_, _, other) in told.iter().filter(|(r, _, _)| *r != reason) {
                assert!(!sentence.contains(other), "{sentence} also says {other}");
            }
        }
        assert_eq!(target_sentence("a reason added later"), TARGET_NOT_FULL);
    }

    #[test]
    fn a_way_has_its_own_policy_and_a_row_without_one_keeps_its_own() {
        let select = "models/heroes/a/clips/ui_hero_select.vnmclip_c";
        let info = "models/heroes/a/clips/UI_Hero_Info.vnmclip_c";
        let run = "models/heroes/a/clips/weapon_run_n.vnmclip_c";
        let mut taken = TakenClip::new("models/heroes/b/b.vmdl", "models/heroes/b/clips/melee.vnmclip_c");
        // Without a way and carried: exactly the policies before.
        assert_eq!((policy_of(select, &taken, false), policy_of(run, &taken, false)), (HELD_MENU_POLICY, POLICY));
        // The same skeleton written bone for bone: its own policies.
        assert_eq!((policy_of(select, &taken, true), policy_of(run, &taken, true)), (COPIED_HELD_MENU_POLICY, COPIED_POLICY));
        let mut seen = BTreeSet::from([POLICY, HELD_MENU_POLICY, COPIED_POLICY, COPIED_HELD_MENU_POLICY]);
        for way in [TakenWay::Loop, TakenWay::Once, TakenWay::Hold] {
            taken.way = Some(way);
            for copied in [false, true] {
                let p = policy_of(select, &taken, copied);
                assert!(p.contains(way.name()) && seen.insert(p), "{p}");
                assert!(p.ends_with("-v2"), "{p}: the ways go by the place since v2");
                assert_eq!(policy_of(info, &taken, copied), p, "the screen does not change a way's policy");
            }
        }
        // A row with a way: hold holds its moment, and helper bones on a still clip follow the nearest bone.
        taken.way = Some(TakenWay::Hold);
        taken.hold_seconds = Some(0.4);
        let held = placement_of(select, &taken, TAKEN_SWITCHES, &[Hover]);
        assert_eq!((held.hold_at, held.still_leaders, held.held_pose), (Some(0.4), true, true));
        taken.way = None;
        taken.hold_seconds = None;
        assert_eq!(placement_of(select, &taken, TAKEN_SWITCHES, &[]), placement(select, TAKEN_SWITCHES), "a row without a way is placed as before");
    }

    /// The ways each place allows, from what the game does there: the
    /// hovered hero plays once and holds (played once or held), the moment
    /// of the pick plays once, the shop repeats.
    #[test]
    fn each_place_allows_its_own_ways_and_a_file_on_several_only_the_ways_all_allow() {
        use TakenWay::{Hold, Loop, Once};
        assert_eq!(ways_at(Hover, false), [Once, Hold]);
        assert_eq!(ways_at(Click, false), [Once]);
        assert_eq!(ways_at(Shop, false), [Loop]);
        let table: [(&[MenuPlace], TakenWay, Option<&str>); 15] = [
            (&[Hover], Once, None),
            (&[Hover], Hold, None),
            (&[Hover], Loop, Some(WAY_LOOP_HELD)),
            (&[Click], Once, None),
            (&[Click], Loop, Some(WAY_LOOP_HELD)),
            (&[Click], Hold, Some(WAY_HOLD_NOT_OFFERED)),
            (&[Shop], Loop, None),
            (&[Shop], Once, Some(WAY_ONCE_LOOPING)),
            (&[Shop], Hold, Some(WAY_HOLD_NOT_OFFERED)),
            // One file hovered and picked: once only.
            (&[Hover, Click], Once, None),
            (&[Hover, Click], Hold, Some(WAY_HOLD_NOT_OFFERED)),
            (&[Hover, Click], Loop, Some(WAY_LOOP_HELD)),
            // One file in the shop and on the selection screen: no way suits both.
            (&[Click, Shop], Loop, Some(WAY_NO_SHARED)),
            (&[Hover, Shop], Once, Some(WAY_NO_SHARED)),
            // No place a player sees.
            (&[], Once, Some(WAY_NOT_MENU)),
        ];
        for (places, way, refusal) in table {
            assert_eq!(way_refusal_at(places, way, false), refusal, "{places:?} {way:?}");
        }
    }

    /// With the loop open where the hero is hovered (`TakenSwitches::hover_loop`):
    /// the hovered place allows a loop too, nothing else changes, and a loop
    /// is refused only by the moment of the pick, in its own words.
    #[test]
    fn with_the_hover_loop_open_only_the_hovered_place_gains_a_loop() {
        use TakenWay::{Hold, Loop, Once};
        assert_eq!(ways_at(Hover, true), [Once, Hold, Loop]);
        assert_eq!(ways_at(Click, true), ways_at(Click, false));
        assert_eq!(ways_at(Shop, true), ways_at(Shop, false));
        let table: [(&[MenuPlace], TakenWay, Option<&str>); 10] = [
            (&[Hover], Loop, None),
            (&[Hover], Once, None),
            (&[Hover], Hold, None),
            // Only at the pick: no loop. Hovered and picked: it repeats while hovered.
            (&[Click], Loop, Some(WAY_LOOP_PICKED)),
            (&[Hover, Click], Loop, None),
            (&[Hover, Click], Once, None),
            (&[Hover, Click], Hold, Some(WAY_HOLD_NOT_OFFERED)),
            // One file in the shop and on the selection screen stays without a way.
            (&[Hover, Shop], Loop, Some(WAY_NO_SHARED)),
            (&[Shop], Loop, None),
            (&[], Loop, Some(WAY_NOT_MENU)),
        ];
        for (places, way, refusal) in table {
            assert_eq!(way_refusal_at(places, way, true), refusal, "{places:?} {way:?}");
        }
        // Every other answer is the one the app gives today.
        for places in [&[Hover][..], &[Click], &[Shop], &[Hover, Click], &[Click, Shop], &[Hover, Shop], &[]] {
            for way in [Once, Hold] {
                assert_eq!(way_refusal_at(places, way, true), way_refusal_at(places, way, false), "{places:?} {way:?}");
            }
        }
        // A turned loop has a version of its own, as once and hold have.
        let mut taken = TakenClip::new("models/heroes/a/a.vmdl", "models/heroes/a/clips/run.vnmclip_c");
        taken.way = Some(Loop);
        let plain = policy_of("models/heroes/b/clips/ui_hero_select.vnmclip_c", &taken, false);
        taken.turn = Some(TakenTurn::Camera);
        let turned = policy_of("models/heroes/b/clips/ui_hero_select.vnmclip_c", &taken, false);
        assert_eq!((plain, turned), ("hero-clip-as-it-looks-menu-loop-v2", "hero-clip-as-it-looks-menu-loop-camera-v1"));
    }

    /// With a way, the held move (and its turn) goes by the place: only the
    /// hovered hero's clip, which the game plays once and holds, stands where
    /// the hero's own pose does; the moment of the pick and the shop stand on
    /// the floor, whatever the file's name.
    #[test]
    fn with_a_way_the_held_move_goes_by_the_place_not_the_name() {
        let mut taken = TakenClip::new("models/heroes/a/a.vmdl", "models/heroes/a/clips/run.vnmclip_c");
        taken.way = Some(TakenWay::Once);
        let turned = TakenSwitches { held_facing: clip_author::Facing::AsGame, ..TAKEN_SWITCHES };
        let select = "models/heroes/a/clips/ui_hero_select.vnmclip_c";
        let shop = "models/heroes/a/clips/ui_shop_idle.vnmclip_c";
        let on = |target: &str, places: &[MenuPlace]| placement_of(target, &taken, turned, places);
        assert!(on(shop, &[Hover]).held_pose && on(shop, &[Hover]).facing == clip_author::Facing::AsGame, "a shop idle the hovered state plays");
        assert!(on(select, &[Hover, Click]).held_pose);
        for places in [&[Click][..], &[Shop], &[Click, Shop]] {
            let p = on(select, places);
            assert!(!p.held_pose && p.facing == clip_author::Facing::AsMade, "{places:?}: on the floor, not turned");
        }
    }

    #[test]
    fn the_app_s_taken_switches_are_the_enabled_kinds() {
        assert_eq!(TAKEN_SWITCHES, TakenSwitches { one_frame_menu_poses: true, held_facing: clip_author::Facing::AsMade, held_height: clip_author::HeldHeight::Head, held_toward_camera: true, menu_ways: true, ways_on_one_frame: true, same_skeleton: false, hover_loop: true, menu_cloth_model: true });
        // A taken clip is made with the made clips' switches less the held menu pose, which places only a
        // clip made from an animation: a taken receipt keeps its switch set.
        assert_eq!(TAKING, clip_making::Switches { held_menu_pose: false, ..SWITCHES });
        assert!(!serde_json::to_string(&TAKING).unwrap().contains("held_menu_pose"));
        // The app's set keeps a held pose's head at the hero's own head height; a set that goes by the feet does so for held menu clips only.
        let feet = TakenSwitches { held_height: clip_author::HeldHeight::Feet, ..TAKEN_SWITCHES };
        assert_eq!(placement("models/heroes/a/clips/ui_hero_pose.vnmclip_c", TAKEN_SWITCHES).held_height, clip_author::HeldHeight::Head);
        assert_eq!(placement("models/heroes/a/clips/ui_hero_pose.vnmclip_c", feet).held_height, clip_author::HeldHeight::Feet);
        assert_eq!(placement("models/heroes/a/clips/weapon_stand_idle.vnmclip_c", feet).held_height, clip_author::HeldHeight::Head);
        let mut hovered = TakenClip::new("models/heroes/a/a.vmdl", "models/heroes/a/clips/run.vnmclip_c");
        hovered.way = Some(TakenWay::Hold);
        hovered.hold_seconds = Some(0.);
        assert_eq!(placement_of("models/heroes/a/clips/x.vnmclip_c", &hovered, feet, &[Hover]).held_height, clip_author::HeldHeight::Feet);
        assert_eq!(placement_of("models/heroes/a/clips/ui_hero_select.vnmclip_c", &hovered, feet, &[Click]).held_height, clip_author::HeldHeight::Head);
        let menu = "models/heroes/a/clips/ui_hero_pose.vnmclip_c";
        assert!(placement(menu, TAKEN_SWITCHES).one_frame);
        assert!(!placement(menu, TakenSwitches { one_frame_menu_poses: false, ..TAKEN_SWITCHES }).one_frame);
        // The app's set does not turn a held pose; a set that does turns held menu clips only.
        assert_eq!(placement(menu, TAKEN_SWITCHES).facing, clip_author::Facing::AsMade);
        assert_eq!(placement(menu, TakenSwitches { held_facing: clip_author::Facing::AsGame, ..TAKEN_SWITCHES }).facing, clip_author::Facing::AsGame);
        // Only held menu clips: a one-frame gameplay clip stays refused.
        assert!(!placement("models/heroes/a/clips/weapon_stand_idle.vnmclip_c", TAKEN_SWITCHES).one_frame);
    }

    #[test]
    fn a_taken_clip_maps_onto_the_made_clip_options() {
        let mut taken = TakenClip::new("models/heroes/a/a.vmdl", "models/heroes/a/clips/run.vnmclip_c");
        let made = made_for(&taken, "Other run");
        assert_eq!((made.part_start_seconds, made.in_place, made.mode, made.bones), (None, false, deadlock_project::made_clip::ClipMode::AsItLooks, deadlock_project::made_clip::ClipBones::All));
        taken.timing = deadlock_project::taken_clip::TakenTiming::OwnSpeed;
        assert_eq!(made_for(&taken, "x").part_start_seconds, Some(0.));
        taken.start_seconds = Some(0.4);
        assert_eq!(made_for(&taken, "x").part_start_seconds, Some(0.4));
        assert_eq!(made_for(&taken, &"y".repeat(400)).action.chars().count(), 256);
    }
}
