//! Scale-aware source proxies and motion maps for independently identified parts.
use crate::{
    invalid,
    parts::{Kind, Part},
    secondary::Group,
    surface::{self, Editable},
    surface_geometry::{cross, dot, norm, sub, Surface},
    Result,
};
use deadlock_dmx::Dmx;
use deadlock_skeleton::{transforms::BindState, Skeleton};
use std::collections::{BTreeMap, BTreeSet};
pub(crate) type Maps = [f64; 8];
const MAPS: [&str; 8] = [
    "cloth_goal_strength$0",
    "cloth_drag$0",
    "cloth_antishrink$0",
    "cloth_gravity$0",
    "cloth_stray_radius$0",
    "cloth_stray_radius_stretchiness$0",
    "cloth_suspenders$0",
    "cloth_stretch$0",
];
/// A point's values of the maps the heroes' cloth carries and the plain maps
/// leave out (`cloth_switches` split_pull, point_radius, point_friction):
/// goal damping, collision radius (inches) and friction. Each map is written
/// only when a point has a value above 0, so a proxy without them is made as
/// before.
pub(crate) type Extras = [f64; 3];
const EXTRA_MAPS: [&str; 3] = ["cloth_goal_damping$0", "cloth_collision_radius$0", "cloth_friction$0"];
/// Node gravity in the game's unit. Valve's own cloth (ModelDoc ClothChain,
/// `gravity_z = 1`) compiles to 360 per node in every hero, while the compiler
/// copies proxy streams as they are. The gravity scale used for tuning and the
/// movement preview (0 to 1.5) is therefore written multiplied by this; written
/// as is, automatic parts would have almost no gravity in game.
pub const GAME_GRAVITY: f64 = 360.;
fn unit(v: [f64; 3]) -> Result<[f64; 3]> {
    let n = norm(v);
    if n <= 1e-6 || !n.is_finite() {
        return Err(invalid("Moving part has a collapsed direction."));
    }
    Ok(v.map(|v| v / n))
}
/// With `cloth_switches` skirt_pull: the least pose pull of a long skirt's
/// joints below its root: an attraction of about 0.06 (g²/(1 + g²)) where the
/// hem had about 0.001. The long-skirt pull (0.12 below the waist to 0.03 at
/// the hem) lies under it everywhere, so with the switch every such joint has
/// this pull, before the part's movement setting and Fine-tune.
pub(crate) const SKIRT_PULL_FLOOR: f64 = 0.25;
/// The drag of plain cloth, long skirts, tails and accessories (with
/// `cloth_switches` pull_drag: where the pose pull is weak).
pub(crate) const CLOTH_DRAG: f64 = 0.15;
/// With `cloth_switches` pull_drag: at or below this pose pull such a joint
/// keeps the whole [`CLOTH_DRAG`]...
pub(crate) const PULL_DRAG_WHOLE: f64 = 0.15;
/// ...at or above this one (a compiled attraction of about 0.1, g²/(1 + g²))
/// it has none; between them the drag falls along a straight line.
pub(crate) const PULL_DRAG_NONE: f64 = 0.33;
/// With `cloth_switches` pull_drag: the drag of a joint of plain cloth, a long
/// skirt, a tail or an accessory with pose pull `goal` (see
/// [`PULL_DRAG_WHOLE`]). The solver damps against world speed, so in a long
/// fall drag lifts a hem above its place, and the more so the weaker its pull:
/// a pull of 0.33 or more draws the cloth back within about a third of a
/// second on its own and needs no drag (the game's own heroes have none), while
/// a weakly pulled piece without drag (a long band on an arm, a hip chain)
/// swings on for many seconds, its pull its only brake.
pub(crate) fn pull_drag(goal: f64) -> f64 {
    CLOTH_DRAG * ((PULL_DRAG_NONE - goal) / (PULL_DRAG_NONE - PULL_DRAG_WHOLE)).clamp(0., 1.)
}
/// With `cloth_switches` pull_drag: the drag of such a joint under its movement
/// setting, from the pose pull it ends with ([`pull_drag`]): Stiffer adds 0.05
/// as it does to every drag; Balanced (`None`) keeps its profile's drag.
pub(crate) fn pull_drag_with(goal: f64, choice: Option<&str>) -> Option<f64> {
    match choice.unwrap_or("automatic") {
        "balanced" => None,
        "stiff" => Some((pull_drag(goal) + 0.05).min(1.)),
        _ => Some(pull_drag(goal)),
    }
}
/// The kinds whose drag `cloth_switches` pull_drag sets from the pose pull.
pub(crate) fn pull_drag_kind(kind: Kind) -> bool {
    matches!(kind, Kind::Cloth | Kind::LongSkirt | Kind::Tail | Kind::Accessory)
}
/// [`parameters_with`] with the cloth switches in force.
#[cfg(test)]
pub(crate) fn parameters(
    kind: Kind,
    t: f64,
    root: bool,
    length: f64,
    radius: f64,
    choice: Option<&str>,
) -> Result<Maps> {
    parameters_with(kind, t, root, length, radius, choice, crate::cloth_switches::switches())
}
/// A moving point's maps by part kind, with the cloth switches `switches`.
pub(crate) fn parameters_with(
    kind: Kind,
    t: f64,
    root: bool,
    length: f64,
    radius: f64,
    choice: Option<&str>,
    switches: crate::cloth_switches::Switches,
) -> Result<Maps> {
    if kind == Kind::Breast {
        return breast_parameters(length, choice);
    }
    if kind == Kind::Butt {
        return butt_parameters(length, choice);
    }
    if kind == Kind::Charm {
        return charm_parameters(t, root, length, choice);
    }
    let cloth_drag = CLOTH_DRAG;
    let (mut goal, mut drag, gravity) = match kind {
        Kind::Hair => (if root { 1. } else { 0.6 - 0.2 * t }, 0., 0.),
        Kind::Ear => (if root { 1. } else { 0.6 - 0.2 * t }, 0., 0.),
        Kind::Cloth => (if root { 1. } else { 0.75 - 0.25 * t }, cloth_drag, 1.),
        Kind::LongSkirt => (
            if root {
                1.
            } else if switches.skirt_pull {
                (0.12 - 0.09 * t).max(SKIRT_PULL_FLOOR)
            } else {
                0.12 - 0.09 * t
            },
            cloth_drag,
            1.,
        ),
        Kind::Sheet => (
            if root { 1. } else { crate::sheets::GOAL_HEM + (crate::sheets::GOAL_TOP - crate::sheets::GOAL_HEM) * (1. - t) },
            crate::sheets::DRAG,
            crate::sheets::GRAVITY,
        ),
        Kind::Streamer => (
            if root { 1. } else { 0.12 - 0.06 * t },
            if root { 0.38 } else { 0.18 },
            1.,
        ),
        Kind::Tail | Kind::Accessory => (0.65 - 0.30 * t, cloth_drag, 1.),
        Kind::Rigid | Kind::Breast | Kind::Butt | Kind::Charm => (1., 0., 0.),
    };
    match choice.unwrap_or("automatic") {
        "automatic" => {}
        "balanced" => {
            let p = crate::secondary::profile("balanced")?;
            goal = p.goal_at_hem + (p.goal_at_anchor - p.goal_at_hem) * (1. - t).powi(2);
            drag = p.drag;
        }
        "stiff" => {
            goal = (goal + 0.25).min(1.);
            drag = (drag + 0.05).min(1.);
        }
        "soft" => {
            goal = (goal * 0.7).max(0.01);
        }
        _ => return Err(invalid("Unknown part movement setting.")),
    }
    // `cloth_switches` pull_drag (on in this version): the drag follows the
    // pose pull, after the movement setting changed it.
    if switches.pull_drag && pull_drag_kind(kind) {
        if let Some(d) = pull_drag_with(goal, choice) {
            drag = d;
        }
    }
    let travel = if kind == Kind::Streamer {
        if root {
            radius * 0.22
        } else {
            length * t * 0.60 + radius
        }
    } else {
        0.
    };
    // Return strength controls settling, not fabric length. Use the native
    // inextensible tethers as well so stronger attraction does not merely hide
    // accumulated chain stretch. Accepted reference presets bypass this path.
    let tether = if kind == Kind::Streamer { 1. } else { 0. };
    Ok([goal, drag, 1., gravity, travel, 0., tether, 0.])
}
/// The user's fine-tuning of a part type (Physics → Fine-tune movement), on top
/// of the automatic values of one moving node. Each setting goes from -1 (much
/// less) through 0 (automatic) to 1 (much more): stiffness moves the pose pull
/// toward 1 or down to a quarter, damping toward 0.5 or to none, gravity toward
/// 1.5 or to none, and swing scales a travel limit between a quarter and two
/// and a half times. Parts without a travel limit (0, free) stay free.
pub(crate) fn tune(maps: &mut Maps, tuning: &deadlock_project::customization::MotionTuning) {
    let toward = |value: f64, k: f64, high: f64, low_share: f64| {
        if k >= 0. { value + (high - value).max(0.) * k } else { value * (1. + (1. - low_share) * k) }
    };
    let k = |v: Option<f64>| v.unwrap_or(0.).clamp(-1., 1.);
    maps[0] = toward(maps[0], k(tuning.stiffness), 1., 0.25).clamp(0.01, 1.);
    maps[1] = toward(maps[1], k(tuning.damping), 0.5, 0.).clamp(0., 1.);
    maps[3] = toward(maps[3], k(tuning.gravity), 1.5, 0.).max(0.);
    if maps[4] > 0. {
        let s = k(tuning.swing);
        maps[4] *= if s >= 0. { 1. + 1.5 * s } else { 1. + 0.75 * s };
    }
}
/// Breast motion: a slow, soft bounce that lags the body and settles, held only
/// by its pose pull, drag and travel limit (no links to the chest or the other
/// breast, no body collision, no gravity, so it never sags). The travel limit
/// (about half the breast radius, scaled by the setting) keeps the swing inside
/// the chest's reach. The automatic values are pull 0.1425, drag 0.236 and
/// travel × 0.945 after Fine-tune (rounded); Stiffer is close to a pull of 0.22,
/// with a shorter reach; More movement is looser and reaches further. The
/// earlier values (pull 0.45, 0.62 stiffer, 0.30 more movement) bounced fast
/// against the old rigid links; the first tuning (pull 0.8, damping 0.5, travel
/// 0.3 in) barely moved. `size` is the breast radius in inches.
fn breast_parameters(size: f64, choice: Option<&str>) -> Result<Maps> {
    let (goal, drag, travel_scale) = match choice.unwrap_or("automatic") {
        "automatic" | "balanced" => (0.14, 0.24, 0.95),
        "stiff" => (0.22, 0.24, 0.8),
        "soft" => (0.1, 0.18, 1.35),
        _ => return Err(invalid("Unknown part movement setting.")),
    };
    let travel = ((size * 0.45).clamp(0.4, 1.5) * travel_scale).min(2.);
    Ok([goal, drag, 1., 0., travel, 0., 0., 0.])
}
/// Butt motion: a small, quickly settling bounce, stiffer and shorter than the
/// breast bounce (a butt is held by the hips and moves less). No gravity, so it
/// never sags into the legs; the travel limit (about a quarter of its radius)
/// keeps it from sinking into the hips. `size` is the radius in inches. Needs an
/// in-game check.
fn butt_parameters(size: f64, choice: Option<&str>) -> Result<Maps> {
    let (goal, drag, travel_scale) = match choice.unwrap_or("automatic") {
        "automatic" | "balanced" => (0.6, 0.15, 1.),
        "stiff" => (0.75, 0.2, 0.7),
        "soft" => (0.45, 0.1, 1.3),
        _ => return Err(invalid("Unknown part movement setting.")),
    };
    let travel = ((size * 0.25).clamp(0.25, 0.8) * travel_scale).min(1.1);
    Ok([goal, drag, 1., 0., travel, 0., 0., 0.])
}
/// Strands with more weighted bones than this get their pose pull divided out:
/// every node is pulled back to its pose, so a 19-bone strand with the same
/// per-node pull is about four times stiffer than a 5-bone one (the
/// accepted long ponytails of one test model have 5). Shorter strands keep their tuning exactly.
pub(crate) const DENSE_CHAIN_NODES: usize = 6;
/// Pose pull of a strip hanging from an arm, below its root and at its hem
/// (`arm_strip`).
pub(crate) const ARM_STRIP_GOAL: [f64; 2] = [0.45, 0.06];
/// Drag of a strip hanging from an arm: Valve's arm cloth has none.
pub(crate) const ARM_STRIP_DRAG: f64 = 0.03;
/// A strip hanging from an arm lies on it (one model's shoulder capes
/// R_capeC/D, 0.2–1 in from the body). As a free streamer it lagged behind the
/// arm and the arm passed through it; held to a travel limit it stood still.
/// Valve's own arm cloth tracks the arm instead (Wraith's sleeves: attraction
/// 0.51, 0.13, 0.016, 0.008 down the sleeve, no damping; Violet's front tassel
/// 0.22 to 0.008): a firm pose pull just below the shoulder that fades toward
/// the hem, and little drag, so the arm cannot outrun the cloth while the hem
/// still swings. The arm colliders do the rest.
pub(crate) fn arm_strip(settings: &mut Maps, t: f64, choice: Option<&str>) {
    let [root, hem] = ARM_STRIP_GOAL;
    let mut goal = hem + (root - hem) * (1. - t).powi(2);
    match choice.unwrap_or("automatic") {
        "stiff" => goal = (goal + 0.25).min(1.),
        "soft" => goal = (goal * 0.7).max(0.01),
        _ => {}
    }
    settings[0] = goal;
    settings[1] = ARM_STRIP_DRAG;
}
/// Pose pull of a tail modelled straight and level (`Part::level_rest`): the
/// tail's own value at its root, fading to this at the tip.
pub(crate) const LEVEL_TAIL_GOAL: [f64; 2] = [0.65, 0.05];
/// Travel limit of a straight, level tail's joints, in rest distances from the
/// tail's base. A user's MMD tail (50 in, straight out behind the hips) kept
/// pointing out in game with the tail travel (0.6 of that distance, 0.90 to
/// 28.8 in) and pull (0.65 at the root, 0.26 at the tip): a chord of 2·d·sin(θ/2)
/// let it droop only about 30°, Fine-tune or not. Hanging straight down needs
/// about 1.41 times the distance; 1.5 allows it and leaves Swing range
/// something to scale (0 would mean free and stop the slider acting).
pub(crate) const LEVEL_TAIL_TRAVEL: f64 = 1.5;
/// A straight, level tail's pose pull at `t` along it (0 root, 1 tip), after
/// the part's movement setting as `arm_strip` applies it. Its rest pose is a
/// modelling pose, so the pull fades to almost nothing and gravity hangs it.
/// The fade starts from the root value divided out over a dense chain
/// (`dense`, `dense_chain_multiplier`), so no joint near the base pulls harder
/// than the tail's ordinary values: it must bend there to hang.
fn level_tail_goal(t: f64, dense: f64, choice: Option<&str>) -> f64 {
    let [root, tip] = LEVEL_TAIL_GOAL;
    let root = (root * dense).max(tip);
    let goal = tip + (root - tip) * (1. - t).powi(2);
    match choice.unwrap_or("automatic") {
        "stiff" => (goal + 0.25).min(1.),
        "soft" => (goal * 0.7).max(0.01),
        _ => goal,
    }
}
/// Travel limit (inches) of a held root (`held_root_ring`): the root joint of
/// a held ear or automatic hair strand stays on the head while it keeps
/// simulating (a long strand that hangs clear from its root may turn instead,
/// `hair_root_released`). A pull of 1 compiles to attraction 0.5, not a lock, and a fixed
/// node would leave the weighted bone without the cloth flags the compiled
/// check requires, so its nodes may not leave their place by more than
/// this (Valve's own hair roots: attraction 1 and 0.3 to 0.4 in).
/// - Ears: on a model with upright ears every open edge of each ear (59 per
///   ear; the ear shares no vertex with the head) sat on the first joint,
///   which moved freely: in game the base lifted off the head and the hollow
///   inside of the ear showed.
/// - Hair: what covers the back and sides of the head on a model is the
///   strands' root and second joint (0.6 to 1.3 in above the scalp; the hair
///   that does not move does not reach there). The root could slide 0.42 in on
///   a ring 0.14 to 0.18 in across, so it turned almost freely, and in game
///   the bare head showed when the hero walked backwards.
///
/// The compiler drops a limit of 0.005 or 0.01 in (no limit at all) and keeps
/// 0.03, so it is absolute (never scaled with the model) and Swing range never
/// scales it (`TravelCap::Held`).
pub(crate) const HELD_ROOT_TRAVEL: f64 = 0.03;
/// Share of the part's cross radius used as the radius of a held root's ring
/// and of the head ring it hangs from (at least the ordinary ring, at most an
/// inch): on an ordinary 0.15 in ring even 0.03 in of travel could turn the
/// root by over 10°. Ears use their smaller cross radius (0.58 in on one
/// model), hair its first (0.15 to 0.5 in on one model, from 0.1 to 0.2).
pub(crate) const HELD_ROOT_RING: f64 = 0.5;
/// Ears whose first joint is held to the head (`HELD_ROOT_TRAVEL`, wider
/// rings, `EAR_SHAFT_GOAL`): a chain of at least three weighted joints, so the
/// ear still moves from the second one. Shorter ears keep the ordinary values.
/// Held under every movement setting.
pub(crate) fn ear_base_held(part: &Part) -> bool {
    part.kind == Kind::Ear && part.weighted_chain.len() >= 3
}
/// The radius of a held root's rings, or `None` when the root is not held.
/// `automatic_hair` is whether the part is automatic hair with a measured
/// strand (`hair_motion::reference`, which needs two weighted joints and the
/// Automatic movement setting): its root is held, unless the strand hangs
/// clear from it (`hair_root_released`; the rings stay this size). Ears
/// follow `ear_base_held`.
pub(crate) fn held_root_ring(part: &Part, automatic_hair: bool, ordinary: f64) -> Option<f64> {
    let cross = if ear_base_held(part) {
        part.shape_radii_inches[1].min(part.shape_radii_inches[2])
    } else if automatic_hair && part.kind == Kind::Hair {
        part.shape_radii_inches[1]
    } else {
        return None;
    };
    Some((cross * HELD_ROOT_RING).clamp(ordinary, 1.))
}
/// Pose pull of the first joint below a held hair root (compiled about 0.45,
/// from 0.15 to 0.23): its skin lies on the scalp next to the root's. The next
/// joint gets `HAIR_UPPER_SHARE` of the way there (compiled 0.29 to 0.33) and
/// the rest of the strand keeps its own pull, so it swings as before.
/// Automatic hair only; Fine-tune's Stiffness acts on top.
pub(crate) const HAIR_UPPER_GOAL: f64 = 0.9;
/// How far the second and third joint of a held hair strand (weighted joints
/// 1 and 2 from the root) move toward `HAIR_UPPER_GOAL`.
pub(crate) const HAIR_UPPER_SHARE: [f64; 2] = [1., 0.5];
/// The share of `HAIR_UPPER_GOAL` for a held hair strand's bone and the joint
/// it is measured at, by the place in the weighted chain of the bone itself
/// or, for an export helper, of the nearest weighted joint above it (so a
/// helper moves like the joint it follows, as `hair_motion::coordinates` keeps
/// them); lower joints: no share.
pub(crate) fn hair_upper_share(part: &Part, sk: &Skeleton, lookup: &BTreeMap<&str, usize>, bone: &str) -> (f64, usize) {
    let mut at = lookup[bone] as i32;
    while at >= 0 {
        if let Some(k) = part.weighted_chain.iter().position(|b| *b == sk.names[at as usize]) {
            return (if (1..=2).contains(&k) { HAIR_UPPER_SHARE[k - 1] } else { 0. }, at as usize);
        }
        at = sk.parents[at as usize];
    }
    (0., lookup[bone])
}
/// Share of a joint's skin that must lie on the body for the joint to count
/// as lying on it (`HAIR_ON_BODY_GAP`).
pub(crate) const HAIR_ON_BODY_SHARE: f64 = 0.1;
/// Gaps to the body (inches) between which the firm pull of a long strand's
/// upper joints fades out (`HAIR_UPPER_GOAL`; strands longer than the
/// short-hair limit only). The pull keeps hair that lies on the head from
/// sliding over it. A joint whose skin hangs clear of the body has nothing to
/// uncover, and on a long strand the firm pull is several times the strand's
/// own (softened) pull: a long tail that leaves the head at its root stood
/// stiff for its first two joints while the rest swung. The gap is the
/// distance within which `HAIR_ON_BODY_SHARE` of the joint's skin lies
/// (`Body::skin_gap`): up to the first value the pull stays whole, from the
/// second on the joint keeps its own pull. Long hair that lies on the head or
/// the shoulders has skin within an inch of the body at these joints; a tail,
/// ponytail or braid that leaves the head at its root has none within 1.5 in.
/// A tenth rather than the nearest place, so a stray vertex does not decide.
///
/// The travel limits of the two joints stay (`TravelCap::AtMost`): they keep
/// the strand out of the head. Short hair keeps the firm pull everywhere: it
/// lies on the head, where that pull is what holds it. So the pull of a strand
/// that hangs clear steps down where its length passes the short-hair limit.
pub(crate) const HAIR_ON_BODY_GAP: [f64; 2] = [1., 1.5];
/// How much of the firm upper pull a joint keeps whose skin lies `gap` from
/// the body (`HAIR_ON_BODY_GAP`); all of it where the skin is not known.
pub(crate) fn hair_on_body(gap: Option<f64>) -> f64 {
    let [whole, none] = HAIR_ON_BODY_GAP;
    gap.map_or(1., |g| ((none - g) / (none - whole)).clamp(0., 1.))
}
/// The travel limit of a released hair root (`hair_root_released`), as a
/// share of the short-hair limit: the jump protection's own travel at the
/// root (`hair_limits::plan`), 0.37 in on a model whose limit is 12.4 in.
/// Swing range can shorten it, never lengthen it (`TravelCap::AtMost`); it
/// is never below `HELD_ROOT_TRAVEL` / 0.25, so even the shortest Swing
/// range (×0.25) leaves the compiler a limit it keeps.
///
/// A long tail whose root was held turned only below its second joint: the
/// first inch or two of its mesh follows the head and the held root, so all
/// of the swing began there in one sharp bend. With the root free to turn a
/// little the swing starts close to where the tail leaves the head.
pub(crate) const HAIR_TAIL_ROOT_TRAVEL: f64 = 0.03;
/// The gap to the body (inches, `Body::skin_gap`) from which a long strand's
/// root counts as hanging clear: the skin the root moves most lies clear of
/// the head, so the hair on the head is the head's and the next joint's, and
/// a root that turns does not lift it. Roots that carry the hair lying on the
/// head have that skin within about half an inch (0.15 to 0.6 in on the
/// measured models, 0.46 in at most on long strands), a ponytail whose root
/// alone moves the hair at its base within 0.95 in; long tails that leave the
/// head at their root, whose skin there is mostly the head's, have none
/// within 1.75 in. Skin not known: the root stays held.
pub(crate) const HAIR_ROOT_SKIN_GAP: f64 = 1.25;
/// The pull the joints just below a released root (`hair_root_released`)
/// move toward (`HAIR_TAIL_PULL_JOINTS`; Automatic only): the joint's own
/// pull × `HAIR_TAIL_PULL_RATIO`, at most this, never lower than before.
/// With its root turning, a tail curves into its swing instead of folding
/// below its top joints. On a tail whose own pull is about 0.11 the target is
/// this value; a strand with a much weaker own pull gets a target in
/// proportion, since a pull four times its own made bends lower down sharper.
/// Below a held root the joints keep their pull.
pub(crate) const HAIR_TAIL_PULL: f64 = 0.25;
/// The target pull of `HAIR_TAIL_PULL` relative to the joint's own pull.
pub(crate) const HAIR_TAIL_PULL_RATIO: f64 = 2.5;
/// How many weighted joints below the root move toward the target: the first
/// all the way, each next one a share less (1, 2/3, 1/3); helpers as the
/// joint they follow.
pub(crate) const HAIR_TAIL_PULL_JOINTS: usize = 3;
/// Whether a long hair strand hangs clear of the body below its root: the
/// skin of its second weighted joint lies at least `HAIR_ON_BODY_GAP[1]` from
/// the body (`hair_on_body` 0). `long` is whether the strand is longer than the
/// short-hair limit (`hair_motion::reference` with a multiplier below 1).
pub(crate) fn hair_hangs_clear(part: &Part, long: bool, body: Option<&Body>, root: &str) -> bool {
    part.kind == Kind::Hair && long && part.weighted_chain.len() >= 2
        && body.and_then(|b| b.skin_gap(&part.weighted_chain[1], root)).is_some_and(|g| hair_on_body(Some(g)) == 0.)
}
/// Whether the root of a long hair strand is released to
/// `HAIR_TAIL_ROOT_TRAVEL`, with the graded pull below it (`HAIR_TAIL_PULL`):
/// the strand hangs clear (`hair_hangs_clear`) and the root's own skin lies
/// at least `HAIR_ROOT_SKIN_GAP` from the body. Every other strand plans
/// as before: its root held, its joints their own pull.
pub(crate) fn hair_root_released(part: &Part, long: bool, body: Option<&Body>, root: &str) -> bool {
    hair_hangs_clear(part, long, body, root)
        && body.and_then(|b| b.skin_gap(&part.weighted_chain[0], root)).is_some_and(|g| g >= HAIR_ROOT_SKIN_GAP)
}
/// The place in the weighted chain of skeleton bone `bone` or, for an export
/// helper, of the nearest weighted joint above it.
fn weighted_place(part: &Part, sk: &Skeleton, bone: usize) -> Option<usize> {
    let mut at = bone as i32;
    while at >= 0 {
        if let Some(k) = part.weighted_chain.iter().position(|b| *b == sk.names[at as usize]) {
            return Some(k);
        }
        at = sk.parents[at as usize];
    }
    None
}
/// A travel limit `generate_inner` holds after Fine-tune (the movement preview
/// applies the same through `PreviewNode.max_travel`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TravelCap {
    /// A held root: exactly `HELD_ROOT_TRAVEL`, whatever Swing range says.
    Held,
    /// At most this (the automatic value): Swing range can shorten it, never
    /// lengthen it. The second and third joint of a held hair strand travel no
    /// further than their distance to the body (`body_capped_travel`, at least
    /// an inch): on one model 2.1 → 1.0 in and 3.9 → 1.0 in, and with the root
    /// held and the firmer pull the bare head no longer showed in game.
    AtMost(f64),
}
/// Pose pull of a held ear's joints after the first, from its base to its tip
/// (straight between, by distance; Automatic movement only): firmer than
/// hair's 0.6 to 0.4, so an upright ear wobbles and sways without flopping.
/// Compiled attraction about g²/(1+g²): 0.38 to 0.27 on that model (hair's 0.6
/// to 0.4 compiled 0.23 to 0.14 there; Valve's own ears on one hero are 0.61
/// and 0.42).
pub(crate) const EAR_SHAFT_GOAL: [f64; 2] = [0.85, 0.6];
/// Gravity scale of automatic short hair below its root: strands from
/// `HAIR_GRAVITY_FROM` of the short-hair limit up to the limit itself (half the
/// head-to-pelvis length; longer strands are the softened long hair). A third
/// of the game's gravity (compiled 120 of 360), so short hair settles downward
/// within its jump-protection travel instead of floating in its modelled pose.
/// Valve's own hair has full gravity with pulls of 0.06 to 0.34 and travel
/// limits of 1 to 3 in. Long hair keeps its own gravity: none below
/// `HANGING_HAIR`, the hang from there, as before. Fine-tune's Gravity acts
/// on top.
pub(crate) const HAIR_GRAVITY: f64 = 1. / 3.;
/// Share of the short-hair limit (half the head-to-pelvis length) below which
/// a strand keeps no gravity: tiny strands and tufts.
pub(crate) const HAIR_GRAVITY_FROM: f64 = 0.25;
/// Torso lengths (head to pelvis) from which a hair strand hangs under gravity
/// (past the knees; full gravity half a torso further).
pub(crate) const HANGING_HAIR: f64 = 2.5;
/// Pose-pull multiplier for a strand with `nodes` weighted bones.
pub(crate) fn dense_chain_multiplier(nodes: usize) -> f64 {
    if nodes > DENSE_CHAIN_NODES { DENSE_CHAIN_NODES as f64 / nodes as f64 } else { 1. }
}
/// Streamers with more weighted joints than this get their drag divided out.
/// Drag slows every node, so a long, finely jointed streamer (a model's
/// 30-joint sleeves) hung almost still for a second before it began to swing,
/// while another model's 7-joint streamers with the same drag swing freely. Valve's
/// own long cloth uses no drag at all.
pub(crate) const LONG_STREAMER_JOINTS: usize = 10;
/// Drag multiplier for a streamer with `joints` weighted joints.
pub(crate) fn streamer_drag_multiplier(joints: usize) -> f64 {
    if joints > LONG_STREAMER_JOINTS { LONG_STREAMER_JOINTS as f64 / joints as f64 } else { 1. }
}
/// Body vertices (skinned to bones outside every moving part), used to keep
/// long strands from swinging through the body: a node whose travel limit is
/// smaller than its distance to the body cannot reach the body.
#[derive(Default)]
pub(crate) struct Body {
    pub points: Vec<[f64; 3]>,
    /// For each point, the moving part that holds most of the rest of its
    /// vertex's weight, where one does (a place in `parts`): the skin a part
    /// shares with the body at its root. Empty when not recorded.
    pub shared: Vec<Option<u32>>,
    /// The root bone of each moving part `shared` names.
    pub parts: Vec<String>,
    /// For each moving bone, places on the skin that follows it more than any
    /// other bone (at most `Body::SKIN_SAMPLES`, evenly taken).
    pub skin: BTreeMap<String, Vec<[f64; 3]>>,
}
impl Body {
    /// How many places of a bone's skin are kept.
    pub(crate) const SKIN_SAMPLES: usize = 64;
    pub(crate) fn clearance(&self, p: [f64; 3]) -> Option<f64> {
        self.points.iter().map(|q| norm(sub(*q, p))).min_by(f64::total_cmp)
    }
    /// `clearance` without the body vertices that are also skinned to the
    /// moving part rooted at `root`: how far `p` is from the body the part
    /// hangs beside, not from the part's own skin.
    pub(crate) fn clearance_apart(&self, p: [f64; 3], root: &str) -> Option<f64> {
        let own = self.parts.iter().position(|n| n == root).map(|i| i as u32);
        self.points.iter().enumerate()
            .filter(|(i, _)| own.is_none() || self.shared.get(*i).copied().flatten() != own)
            .map(|(_, q)| norm(sub(*q, p)))
            .min_by(f64::total_cmp)
    }
    /// The distance from the body within which `HAIR_ON_BODY_SHARE` of the
    /// skin of `bone` lies (`clearance_apart` of its places, for the part
    /// rooted at `root`); `None` where no skin of the bone is known.
    pub(crate) fn skin_gap(&self, bone: &str, root: &str) -> Option<f64> {
        let mut gaps: Vec<f64> = self.skin.get(bone)?.iter().filter_map(|p| self.clearance_apart(*p, root)).collect();
        if gaps.is_empty() {
            return None;
        }
        gaps.sort_by(f64::total_cmp);
        let place = ((gaps.len() as f64 * HAIR_ON_BODY_SHARE).ceil() as usize).clamp(1, gaps.len());
        Some(gaps[place - 1])
    }
}
/// Travel limit for a long strand node, capped by its clearance to the body.
/// The floor (an inch, or 15% of the free travel) keeps tips that rest on the
/// body moving a little instead of pinning them.
pub(crate) fn body_capped_travel(free: f64, clearance: Option<f64>, radius: f64) -> f64 {
    match clearance {
        Some(c) if free > 0. => free.min((c - radius).max((free * 0.15).max(1.).min(free))),
        _ => free,
    }
}
/// A charm on a gun (keychain, pendant, strap): a light swing that lags the gun
/// and settles within a few swings. Its pivot stays on the gun, there is no
/// gravity, so it never sags into the gun when the gun is held sideways, and
/// the travel limit (about a third of the charm's reach) keeps the swing small.
/// `length` is the charm's reach from its pivot in inches. Needs an in-game check.
fn charm_parameters(t: f64, root: bool, length: f64, choice: Option<&str>) -> Result<Maps> {
    let (goal, drag, travel_scale) = match choice.unwrap_or("automatic") {
        "automatic" | "balanced" => (0.5 - 0.15 * t, 0.3, 1.),
        "stiff" => (0.7 - 0.15 * t, 0.4, 0.6),
        "soft" => (0.35 - 0.1 * t, 0.2, 1.4),
        _ => return Err(invalid("Unknown part movement setting.")),
    };
    let travel = ((length * 0.35).clamp(0.2, 1.2) * travel_scale).min(1.6);
    Ok([if root { 1. } else { goal }, drag, 1., 0., travel, 0., 0., 0.])
}
/// The bones of a part that get proxy points (the streamer and breast paths
/// choose their own). A part whose mesh hangs on one bone (a hair bun, a knot)
/// moves as that bone alone: the bones below it that carry no mesh (an MMD
/// helper chain such as a wingB chain under each bun) get no points. Swinging
/// freely, they twisted the bun's small ring and flung the right bun around.
/// Every other part keeps all its bones, mesh or not.
pub(crate) fn simulated_bones<'a>(group: &'a Group, lookup: &BTreeMap<&str, usize>, sk: &Skeleton) -> Vec<&'a String> {
    if group.weighted_bones.len() != 1 {
        return group.bones.iter().collect();
    }
    // The weighted bone and the group bones above it.
    let members: std::collections::BTreeSet<usize> = group.bones.iter().map(|n| lookup[n.as_str()]).collect();
    let mut keep = std::collections::BTreeSet::new();
    let mut at = lookup[group.weighted_bones[0].as_str()] as i32;
    while at >= 0 && members.contains(&(at as usize)) {
        keep.insert(at as usize);
        at = if sk.names[at as usize] == group.root { -1 } else { group.joint_parent(sk, at as usize) as i32 };
    }
    group.bones.iter().filter(|n| keep.contains(&lookup[n.as_str()])).collect()
}
pub(crate) fn point(
    s: &mut Surface,
    maps: &mut Vec<Maps>,
    p: [f64; 3],
    bone: usize,
    enabled: bool,
    settings: Maps,
) {
    s.points.push(p);
    s.influences.push(BTreeMap::from([(bone, 1.)]));
    s.enabled.push(enabled);
    maps.push(settings);
}
fn ring(
    s: &mut Surface,
    maps: &mut Vec<Maps>,
    center: [f64; 3],
    x: [f64; 3],
    z: [f64; 3],
    r: f64,
    bone: usize,
    dynamic: bool,
    settings: Maps,
) -> [usize; 3] {
    let start = s.points.len();
    for a in [
        0.,
        std::f64::consts::TAU / 3.,
        std::f64::consts::TAU * 2. / 3.,
    ] {
        point(
            s,
            maps,
            std::array::from_fn(|k| center[k] + r * (a.cos() * x[k] + a.sin() * z[k])),
            bone,
            dynamic,
            settings,
        );
    }
    let ids = [start, start + 1, start + 2];
    s.faces.push(ids);
    ids
}
/// A breast's travel limit when the other breast hangs from the same anchor:
/// never far enough to reach it. Breasts are not linked to each other (see
/// `append_breast`), so this also caps Fine-tune's Swing range (`cap_travel`).
pub(crate) fn breast_travel_cap(center: [f64; 3], partner: Option<[f64; 3]>) -> Option<f64> {
    let gap = norm(sub(partner?, center));
    (gap > 1e-3).then_some(gap * 0.3)
}
/// A travel limit after Fine-tune, held to `cap` (a hard maximum); a part
/// without a limit (0, free) stays free. The movement preview applies the
/// same cap after its `tune` (`PreviewNode.max_travel`).
pub(crate) fn cap_travel(travel: f64, cap: Option<f64>) -> f64 {
    match cap {
        Some(cap) if travel > 0. => travel.min(cap),
        _ => travel,
    }
}
#[cfg(test)]
pub(crate) fn append(
    s: &mut Surface,
    group: &Group,
    part: &Part,
    slots: &BTreeMap<&str, usize>,
    lookup: &BTreeMap<&str, usize>,
    sk: &Skeleton,
    state: &BindState,
    choice: Option<&str>,
    skirt: Option<&crate::long_skirt::SkirtGroup>,
    maps: &mut Vec<Maps>,
    partner: Option<[f64; 3]>,
    body: Option<&Body>,
) -> Result<Option<[usize; 3]>> {
    append_capped(s, group, part, slots, lookup, sk, state, choice, skirt, maps, partner, body, &mut BTreeMap::new(), &mut BTreeMap::new(), crate::cloth_switches::switches())
}
/// One strand's hair values in `append_capped`: its distance along the
/// strand by bone, its length against the body, its root, its jump
/// protection, and whether it is dense.
struct StrandPlan<'a> {
    part: &'a Part,
    coordinates: Option<BTreeMap<String, f64>>,
    reference: Option<crate::secondary::HairLengthAdjustment>,
    released: bool,
    limits: Option<crate::hair_limits::JumpProtection>,
    dense: bool,
}
/// The part's proxy points and maps. `caps` receives the travel limits that
/// must hold after Fine-tune, by bone slot (`TravelCap`); `body_capped` the
/// travel a dense strand's joint had before the body shortened it, by bone
/// slot (only where it did; for the Fine-tune page's note, never a value).
/// `on`: the cloth switches it is made with.
pub(crate) fn append_capped(
    s: &mut Surface,
    group: &Group,
    part: &Part,
    slots: &BTreeMap<&str, usize>,
    lookup: &BTreeMap<&str, usize>,
    sk: &Skeleton,
    state: &BindState,
    choice: Option<&str>,
    skirt: Option<&crate::long_skirt::SkirtGroup>,
    maps: &mut Vec<Maps>,
    partner: Option<[f64; 3]>,
    body: Option<&Body>,
    caps: &mut BTreeMap<usize, TravelCap>,
    body_capped: &mut BTreeMap<usize, f64>,
    on: crate::cloth_switches::Switches,
) -> Result<Option<[usize; 3]>> {
    if let Some(skirt) = skirt {
        return crate::skirt_surface::append(s,group,part,slots,lookup,sk,state,choice,skirt,maps,on).map(|_| None);
    }
    if matches!(part.kind, Kind::Breast | Kind::Butt) {
        return append_breast(s, group, part, slots, lookup, sk, state, choice, maps, partner, on).map(Some);
    }
    // A forked hair part (`hair_fork`, behind its switch): each long branch is
    // a strand of its own; the rings and the root take the longest one's
    // values. Every other part is its own single strand.
    let forks = crate::hair_fork::strands(sk, group, part, state, choice);
    let owners = crate::hair_fork::owners(sk, group, &forks);
    let part = forks.first().unwrap_or(part);
    let pos =|name: &str| std::array::from_fn::<_, 3, _>(|r| state.world[lookup[name]][r][3]);
    let axis = |name: &str, c: usize| {
        std::array::from_fn::<_, 3, _>(|r| {
            state.world[lookup[name]][r][c] / state.accumulated[lookup[name]]
        })
    };
    let center = pos(&group.root);
    let pitch = if part.weighted_chain.len() > 1 {
        part.chain_length_inches / (part.weighted_chain.len() - 1) as f64
    } else {
        group
            .bones
            .iter()
            .map(|n| norm(sub(pos(n), center)))
            .fold(0.0, f64::max)
            .max(part.shape_radii_inches[0])
            .max(0.1)
    };
    let radius = (pitch
        * if part.kind == Kind::Streamer {
            0.12
        } else {
            0.08
        })
    .clamp(0.05, 0.45);
    let offset = (radius * 3.).max((pitch * 0.25).min(1.));
    let static_maps = [0., 0., 1., 0., 0., 0., 0., 0.];
    if part.kind == Kind::Streamer {
        let chain = &part.weighted_chain;
        let tangent = unit(sub(pos(chain.last().unwrap()), pos(&chain[0])))?;
        let horizontal = cross(tangent, [0., 0., -1.]);
        let width = if norm(horizontal) > 1e-5 {
            unit(horizontal)?
        } else {
            let x = axis(&chain[0], 0);
            unit(sub(x, tangent.map(|v| v * dot(x, tangent))))?
        };
        let normal = unit(cross(width, tangent))?;
        let anchor_center =
            std::array::from_fn::<_, 3, _>(|r| pos(&chain[0])[r] - tangent[r] * offset);
        let start = s.points.len();
        for (x, z) in [(-1., 0.), (1., 0.), (0., 1.)] {
            point(
                s,
                maps,
                std::array::from_fn(|k| anchor_center[k] + radius * (x * width[k] + z * normal[k])),
                slots[group.anchor.as_str()],
                false,
                static_maps,
            );
        }
        s.faces.push([start, start + 1, start + 2]);
        let mut previous = None;
        let mut traveled = 0.;
        for (level, name) in chain.iter().enumerate() {
            let p = pos(name);
            if level > 0 {
                traveled += norm(sub(p, pos(&chain[level - 1])));
            }
            let delta = if level + 1 < chain.len() {
                sub(pos(&chain[level + 1]), p)
            } else {
                let last = sub(p, pos(&chain[level - 1]));
                unit(last)?.map(|v| v * pitch)
            };
            // Three non-collinear points per bone retain the native compact
            // fitting representation used by the accepted streamer. The flat
            // open strip can hinge at each width edge; no closed tube braces it.
            let at = s.points.len();
            let t = (traveled / part.chain_length_inches).clamp(0., 1.);
            let mut settings = parameters_with(
                part.kind,
                t,
                level == 0,
                part.chain_length_inches,
                radius,
                choice,
                on,
            )?;
            if choice.is_none_or(|c| c == "automatic") {
                settings[1] *= streamer_drag_multiplier(chain.len());
            }
            for (fraction, sign) in [(0., -1.), (0., 1.), (0.5, -1.)] {
                point(
                    s,
                    maps,
                    std::array::from_fn(|r| p[r] + fraction * delta[r] + sign * radius * width[r]),
                    slots[name.as_str()],
                    true,
                    settings,
                );
            }
            s.faces.push([at, at + 1, at + 2]);
            if let Some(a) = previous {
                s.faces
                    .extend([[a + 1, at + 1, a + 2], [a + 2, at + 1, at]]);
            } else {
                s.faces.extend([
                    [start, at, at + 1],
                    [start, at + 1, start + 1],
                    [start + 1, at + 1, start + 2],
                ]);
            }
            previous = Some(at);
        }
    } else {
        // Each strand's own hair values (one strand unless the part forks).
        let strands = if forks.is_empty() { vec![part] } else { forks.iter().collect() };
        let plans = strands.into_iter().map(|part| -> Result<StrandPlan> {
            let coordinates = crate::hair_motion::coordinates(group, part, sk, state)?;
            let reference = coordinates.as_ref().and_then(|_| {
                crate::hair_motion::reference(group, part, sk, state, choice)
            });
            // Strands longer than the short-hair limit (half the head-to-pelvis
            // length) get a lower pose pull; every automatic strand gets the jump
            // protection (height limit, travel limit, tethers).
            let long = reference.as_ref().is_some_and(|a| a.goal_strength_multiplier < 1.);
            // Long hair hanging clear of the body from its root: the root may turn
            // and the joints below it get the graded pull (`hair_root_released`).
            let released = hair_root_released(part, long, body, &group.root);
            let limits = reference.as_ref()
                .map(|length| crate::hair_limits::plan(group, part, sk, state, length, released))
                .transpose()?;
            let dense = part.weighted_chain.len() > DENSE_CHAIN_NODES && matches!(part.kind, Kind::Hair | Kind::Tail | Kind::Accessory);
            Ok(StrandPlan { part, coordinates, reference, released, limits, dense })
        }).collect::<Result<Vec<_>>>()?;
        let hair_reference = &plans[0].reference;
        let x =axis(&group.root, 0);
        let y = axis(&group.root, 1);
        let z = axis(&group.root, 2);
        let level_tail = part.kind == Kind::Tail && part.level_rest.is_some() && skirt.is_none();
        let fixed_center: [f64; 3] = std::array::from_fn(|r| center[r] - y[r] * offset);
        // A held root's ring (and the head ring it hangs from) spans the
        // part, so the small offsets its travel limit allows turn the root
        // very little (as the breast ring is sized to the breast).
        let held_ring = held_root_ring(part, hair_reference.is_some(), radius);
        let base_radius = held_ring.unwrap_or(radius);
        let fixed = ring(
            s,
            maps,
            fixed_center,
            x,
            z,
            base_radius,
            slots[group.anchor.as_str()],
            false,
            static_maps,
        );
        let max_distance = group
            .bones
            .iter()
            .map(|n| norm(sub(pos(n), center)))
            .fold(0f64, f64::max)
            .max(pitch);
        let mut frames = BTreeMap::new();
        // Long strips inside a cloth part move like streamers below the joints
        // they share with other strips (parts::Strip): each such bone, helpers
        // included, with its distance along the strip, the strip's length and
        // its weighted joints.
        let mut strip_bones = BTreeMap::<&str, (f64, f64, usize)>::new();
        if part.kind == Kind::Cloth && skirt.is_none() {
            for strip in &part.strips {
                let mut along = vec![0.];
                for w in strip.path.windows(2) {
                    along.push(along[along.len() - 1] + norm(sub(pos(&w[1]), pos(&w[0]))));
                }
                let total = along[along.len() - 1];
                for k in strip.branch.max(1)..strip.path.len() {
                    let previous = &strip.path[k - 1];
                    let mut at = lookup[strip.path[k].as_str()];
                    while at != lookup[previous.as_str()] && sk.parents[at] >= 0 {
                        let bone = sk.names[at].as_str();
                        strip_bones.entry(bone).or_insert((along[k - 1] + norm(sub(pos(bone), pos(previous))), total, strip.path.len()));
                        at = sk.parents[at] as usize;
                    }
                }
            }
        }
        // Hair reaching past the knees hangs: gravity and drag grow from none at
        // HANGING_HAIR torso lengths to a streamer's half a torso further, and
        // its travel lets it reach that hang. A test model's braid (3.1 torso
        // lengths) floated out sideways with neither; shorter hair (2.45 torso
        // lengths and less on the test projects) keeps hair's no-gravity motion
        // (`HAIR_GRAVITY` is for short hair only).
        let hang_of = |hair_length: Option<&crate::secondary::HairLengthAdjustment>| hair_length.filter(|a| a.scale_reference == "head_to_pelvis").map_or(0., |a| {
            let torsos = a.strand_length_inches / (2. * a.short_hair_limit_inches);
            ((torsos - HANGING_HAIR) / 0.5).clamp(0., 1.)
        });
        let hero = deadlock_preparation::hero_bones::HeroBones::new(sk);
        let up = match (hero.bone("head"), hero.bone("pelvis")) {
            (Some(h), Some(v)) => unit(sub(pos(&sk.names[h]), pos(&sk.names[v]))).unwrap_or([0., 0., 1.]),
            _ => [0., 0., 1.],
        };
        for name in simulated_bones(group, lookup, sk) {
            // The values of the strand this bone moves with (`hair_fork::owners`).
            let StrandPlan { part, coordinates: hair_coordinates, reference: hair_reference, released: root_released, limits: hair_limits, dense } =
                &plans[owners.get(name).copied().unwrap_or(0)];
            let (part, root_released, dense) = (*part, *root_released, *dense);
            let hair_length = hair_reference.as_ref().filter(|a| a.goal_strength_multiplier < 1.);
            let hang = hang_of(hair_length);
            let i = lookup[name.as_str()];
            let p = pos(name);
            let t = skirt.map_or_else(|| hair_coordinates.as_ref().map_or_else(
                || (norm(sub(p, center)) / max_distance).clamp(0., 1.),
                |coordinates| coordinates[name],
            ), |skirt| skirt.coordinates[name]);
            let root = hair_coordinates.as_ref().map_or(name == &group.root, |_| t == 0.);
            // The share of the upper-strand rules this bone gets below a held
            // hair root, and the joint it has it from (`hair_upper_share`).
            let (upper, upper_joint) = if held_ring.is_some() && part.kind == Kind::Hair {
                hair_upper_share(part, sk, lookup, name)
            } else {
                (0., i)
            };
            let mut settings = parameters_with(
                part.kind,
                t,
                root,
                max_distance,
                radius,
                choice,
                on,
            )?;
            if !root {
                if let Some(&(along, total, joints)) = strip_bones.get(name.as_str()) {
                    let t = (along / total).clamp(0., 1.);
                    settings = parameters_with(Kind::Streamer, t, false, total, radius, choice, on)?;
                    if choice.is_none_or(|c| c == "automatic") {
                        settings[1] *= streamer_drag_multiplier(joints);
                    }
                    if crate::secondary::arm_anchor(&group.anchor, sk) {
                        arm_strip(&mut settings, t, choice);
                    }
                }
                if let Some(adjustment) = hair_length {
                    settings[0] *= adjustment.goal_strength_multiplier;
                }
                // Automatic short hair settles under light gravity (the root
                // keeps none); longer hair keeps its own (`hang`).
                if hair_length.is_none() && hair_reference.as_ref().is_some_and(|r| r.strand_length_inches >= HAIR_GRAVITY_FROM * r.short_hair_limit_inches) {
                    settings[3] = settings[3].max(HAIR_GRAVITY);
                }
                // A held ear's shaft is firmer than hair (Automatic only).
                if ear_base_held(part) && choice.is_none_or(|c| c == "automatic") {
                    let [base, tip] = EAR_SHAFT_GOAL;
                    settings[0] = base + (tip - base) * t;
                }
                if dense && choice.is_none_or(|c| c == "automatic") {
                    settings[0] = (settings[0] * dense_chain_multiplier(part.weighted_chain.len())).max(0.03);
                }
                // Below a held hair root the upper strand stays on the head:
                // the next joint gets `HAIR_UPPER_GOAL`, the one after it part
                // of the way there; never a lower pull than before. On a long
                // strand only as far as the joint's skin lies on the body
                // (`HAIR_ON_BODY_GAP`): a joint that hangs clear of it keeps
                // its own pull.
                if upper > 0. {
                    let on_body = if hair_length.is_some() {
                        hair_on_body(body.and_then(|b| b.skin_gap(&sk.names[upper_joint], &group.root)))
                    } else {
                        1.
                    };
                    settings[0] += (HAIR_UPPER_GOAL - settings[0]).max(0.) * upper * on_body;
                }
            }
            // Long tails and accessory strands: tethers stop the chain from
            // stretching under gravity, and a travel limit along the strand
            // keeps a thin tail from flailing (zero would mean unbounded).
            if dense && matches!(part.kind, Kind::Tail | Kind::Accessory) && skirt.is_none() {
                settings[4] = (max_distance * t * 0.6).max(radius * 2.);
                settings[6] = 1.;
            }
            // A tail modelled straight and level hangs: its pull fades to the
            // tip and its travel lets it reach the hang. Short ones get the
            // tethers and limit too (they are free otherwise), so the weak pull
            // cannot let them stretch under gravity.
            if level_tail {
                if !root {
                    let divided = if dense && choice.is_none_or(|c| c == "automatic") { dense_chain_multiplier(part.weighted_chain.len()) } else { 1. };
                    settings[0] = level_tail_goal(t, divided, choice);
                }
                settings[4] = (norm(sub(p, center)) * LEVEL_TAIL_TRAVEL).max(radius * 2.);
                settings[6] = 1.;
            }
            if let Some(limits) = &hair_limits {
                settings[4] = limits.travel_radius_by_bone[name];
                // Native suspenders connect back to fixed supports, preventing
                // length error accumulating through a long chain on impulses.
                // Zero stretchiness retains firm boundaries without adding
                // goal attraction, gravity, damping, or bend stiffness.
                settings[6] = 1.;
            }
            if hang > 0. && !root {
                settings[3] = settings[3].max(hang);
                settings[1] = settings[1].max(0.18 * hang);
                if settings[4] > 0. {
                    let start = pos(&part.weighted_chain[0]);
                    let along = t * hair_length.map_or(0., |a| a.strand_length_inches);
                    let hanging = std::array::from_fn(|r| start[r] - up[r] * along);
                    settings[4] = settings[4].max(norm(sub(p, hanging)) * hang);
                }
            }
            // `cloth_switches` pull_drag (on in this version): the drag follows
            // the pull the joint ends with (a dense chain's divided pull, a
            // level tail's); a long strip inside a cloth part keeps a streamer's.
            if on.pull_drag && pull_drag_kind(part.kind) && (root || !strip_bones.contains_key(name.as_str())) {
                if let Some(drag) = pull_drag_with(settings[0], choice) {
                    settings[1] = drag;
                }
            }
            if let Some(skirt) = skirt {
                settings[4] = skirt.travel_radius_by_bone[name];
                settings[6] = 1.;
            }
            // Long, dense strands must not swing through the body. A hanging
            // tail is exempt: its clearance is about its distance from the
            // hips, which would hold it near 60° of droop; the leg and hip
            // colliders keep it out of the body.
            // Dense short hair keeps its jump-protection travel whole: it lies
            // on the head, where the body cap would leave about an inch. (Its
            // travel used to be free, which the cap leaves alone, so this keeps
            // the cap where it always acted.)
            let short_hair = part.kind == Kind::Hair && hair_length.is_none();
            if dense && !root && !level_tail && !short_hair && skirt.is_none() && matches!(part.kind, Kind::Hair | Kind::Tail | Kind::Accessory) {
                let free = settings[4];
                settings[4] = body_capped_travel(free, body.and_then(|b| b.clearance(p)), radius);
                if settings[4] < free {
                    body_capped.insert(slots[name.as_str()], free);
                }
            }
            // The two joints below a held hair root travel no further than
            // their distance to the body (at least an inch), and never further
            // after Fine-tune (`TravelCap::AtMost`).
            if upper > 0. {
                settings[4] = body_capped_travel(settings[4], body.and_then(|b| b.clearance(p)), radius);
                caps.insert(slots[name.as_str()], TravelCap::AtMost(settings[4]));
            }
            // Below a released root the joints move toward
            // `HAIR_TAIL_PULL_RATIO` × their own pull (at most
            // `HAIR_TAIL_PULL`), the first all the way, the next ones a share
            // less; never a lower pull than before.
            if root_released && !root {
                if let Some(k) = weighted_place(part, sk, i).filter(|k| (1..=HAIR_TAIL_PULL_JOINTS).contains(k)) {
                    let share = 1. - (k as f64 - 1.) / HAIR_TAIL_PULL_JOINTS as f64;
                    let target = (HAIR_TAIL_PULL_RATIO * settings[0]).min(HAIR_TAIL_PULL);
                    settings[0] += (target - settings[0]).max(0.) * share;
                }
            }
            // A held root stays on the head (`HELD_ROOT_TRAVEL`); the part
            // moves from its next joint. A released root keeps its jump
            // protection's travel (`HAIR_TAIL_ROOT_TRAVEL`), which Swing range
            // never lengthens.
            if held_ring.is_some() && root {
                if root_released {
                    caps.insert(slots[name.as_str()], TravelCap::AtMost(settings[4]));
                } else {
                    settings[4] = HELD_ROOT_TRAVEL;
                    caps.insert(slots[name.as_str()], TravelCap::Held);
                }
            }
            let from = if name == &group.root {
                fixed_center
            } else {
                pos(&sk.names[group.joint_parent(sk, i)])
            };
            let (ring_x, ring_z) = ring_axes(axis(name, 0), axis(name, 2), from, p);
            let ids = ring(
                s,
                maps,
                p,
                ring_x,
                ring_z,
                if root { base_radius } else { radius },
                slots[name.as_str()],
                true,
                settings,
            );
            let parent = if name == &group.root {
                fixed
            } else {
                *frames
                    .get(&sk.names[group.joint_parent(sk, i)])
                    .ok_or_else(|| invalid("Automatic secondary hierarchy is not parent-first."))?
            };
            connect(s, parent, ids);
            frames.insert(name.clone(), ids);
        }
    }
    Ok(None)
}
/// Breast proxy: a soft-body bounce rather than a dangling strand. The fixed
/// ring sits behind the breast toward the chest (not along the bone's own axis,
/// which points sideways on mirrored rigs and pulled both breasts inward). The
/// moving ring is sized to the breast so small node offsets do not become large
/// rotations. `partner` is the other breast on the same anchor, if any. Returns
/// the moving ring, so a left/right butt pair can be linked and a breast ring
/// kept out of the body colliders (`write_maps`).
fn append_breast(
    s: &mut Surface,
    group: &Group,
    part: &Part,
    slots: &BTreeMap<&str, usize>,
    lookup: &BTreeMap<&str, usize>,
    sk: &Skeleton,
    state: &BindState,
    choice: Option<&str>,
    maps: &mut Vec<Maps>,
    partner: Option<[f64; 3]>,
    on: crate::cloth_switches::Switches,
) -> Result<[usize; 3]> {
    let pos = |name: &str| std::array::from_fn::<_, 3, _>(|r| state.world[lookup[name]][r][3]);
    let bone = part.weighted_chain.first().unwrap_or(&group.root);
    let center = pos(bone);
    // Breast size from its weighted vertices; a sensible default otherwise.
    let size = if part.shape_radii_inches[0] > 0.3 { part.shape_radii_inches[0].clamp(0.8, 4.) } else { 1.5 };
    let anchor = pos(&group.anchor);
    let toward = sub(anchor, center);
    let up = [0., 0., 1.];
    let mut back = [toward[0], toward[1], 0.];
    // The chest anchor is on the midline; with the other breast known, keep only
    // the backward part so the spring does not lean toward the cleavage.
    if let Some(other) = partner {
        let lateral = [other[0] - center[0], other[1] - center[1], 0.];
        if norm(lateral) > size * 0.05 {
            let lateral = unit(lateral)?;
            back = sub(back, lateral.map(|v| v * dot(back, lateral)));
        }
    }
    if norm(back) < size * 0.05 {
        back = [0., 1., 0.];
    }
    let back = unit(back)?;
    let side = unit(cross(back, up))?;
    let lift = unit(cross(side, back))?;
    let radius = (size * 0.35).clamp(0.3, 1.2);
    let offset = (size * 0.6).clamp(0.5, 2.);
    let static_maps = [0., 0., 1., 0., 0., 0., 0., 0.];
    let fixed = ring(
        s,
        maps,
        std::array::from_fn(|k| center[k] + back[k] * offset),
        side,
        lift,
        radius,
        slots[group.anchor.as_str()],
        false,
        static_maps,
    );
    let mut settings = parameters_with(part.kind, 0., true, size, radius, choice, on)?;
    // Never swing far enough to reach the other breast (or cheek).
    if let Some(cap) = breast_travel_cap(center, partner) {
        settings[4] = settings[4].min(cap);
    }
    let moving = ring(s, maps, center, side, lift, radius, slots[bone.as_str()], true, settings);
    // A breast's moving ring keeps only its own rigid triangle, held by its
    // pose pull and travel limit: rigid links to the chest ring (and to the
    // other breast, `link_breast_pairs`) let it turn only about them, like a
    // door on its hinges, and it turned round and clipped at a large swing.
    // Butts keep their links. The fixed ring stays for the pieces below
    // (`unwrap_or(fixed)`) and so the colliders still measure the same
    // anchors (`body_colliders::Clearance`).
    if part.kind != Kind::Breast {
        connect(s, fixed, moving);
    }
    // Everything else in the group (ribbons or cape strips hanging from the
    // breast, an unweighted helper above it) still needs its own nodes, or it
    // would be frozen. It swings like a charm: a small bounded swing without
    // gravity, so a strip on the chest cannot sag or flap through the body.
    let mut frames = BTreeMap::from([(bone.clone(), moving)]);
    let others: Vec<&String> = group.bones.iter().filter(|n| *n != bone).collect();
    if !others.is_empty() {
        let parent_of = |name: &str| {
            let at = group.joint_parent(sk, lookup[name]) as i32;
            (at >= 0).then(|| sk.names[at as usize].clone())
        };
        let reach = others.iter().map(|n| norm(sub(pos(n), center))).fold(0f64, f64::max).max(1e-3);
        let pitch = others
            .iter()
            .filter_map(|n| parent_of(n).filter(|p| lookup.contains_key(p.as_str())).map(|p| norm(sub(pos(n), pos(&p)))))
            .fold(0f64, f64::max)
            .max(0.1);
        let small = (pitch * 0.08).clamp(0.05, 0.45);
        let axis = |name: &str, c: usize| {
            std::array::from_fn::<_, 3, _>(|r| state.world[lookup[name]][r][c] / state.accumulated[lookup[name]])
        };
        for name in others {
            let t = (norm(sub(pos(name), center)) / reach).clamp(0., 1.);
            let maps_for = parameters_with(Kind::Charm, t, false, reach, small, choice.filter(|c| *c != "automatic"), on)?;
            let from = parent_of(name).filter(|p| lookup.contains_key(p.as_str())).map_or(center, |p| pos(&p));
            let (ring_x, ring_z) = ring_axes(axis(name, 0), axis(name, 2), from, pos(name));
            let ids = ring(s, maps, pos(name), ring_x, ring_z, small, slots[name.as_str()], true, maps_for);
            let parent = parent_of(name).and_then(|p| frames.get(&p).copied()).unwrap_or(fixed);
            connect(s, parent, ids);
            frames.insert(name.clone(), ids);
        }
    }
    Ok(moving)
}
/// Link the moving rings of a left/right breast pair on the same anchor, so the
/// two move together and keep their spacing instead of swinging into each other.
pub(crate) fn link_breast_pairs(s: &mut Surface, rings: &[(String, [usize; 3])]) {
    let mut by_anchor: BTreeMap<&str, Vec<[usize; 3]>> = BTreeMap::new();
    for (anchor, ring) in rings {
        by_anchor.entry(anchor.as_str()).or_default().push(*ring);
    }
    for pair in by_anchor.values().filter(|v| v.len() == 2) {
        connect(s, pair[0], pair[1]);
    }
}
/// The plane a bone's ring lies in: the bone's own X/Z frame, unless the chain
/// runs within that plane (rigs whose bone Y is not along the bone, such as MMD
/// tip bones). Then the ring would lie flat against its neighbour and its
/// connecting faces would collapse, so it is drawn across the chain instead.
/// Ordinary rigs keep exactly their own frame.
pub(crate) fn ring_axes(x: [f64; 3], z: [f64; 3], from: [f64; 3], at: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let step = sub(at, from);
    let (length, normal) = (norm(step), cross(x, z));
    if length <= 1e-6 || norm(normal) <= 1e-9 {
        return (x, z);
    }
    let along = step.map(|v| v / length);
    if (dot(along, normal) / norm(normal)).abs() >= 0.5 {
        return (x, z);
    }
    let mut across = sub(x, along.map(|v| v * dot(x, along)));
    if norm(across) < 0.3 {
        across = sub(z, along.map(|v| v * dot(z, along)));
    }
    let across = across.map(|v| v / norm(across));
    (across, cross(along, across))
}
pub(crate) fn connect(s: &mut Surface, a: [usize; 3], b: [usize; 3]) {
    let cost = |k: usize| {
        (0..3)
            .map(|i| norm(sub(s.points[a[i]], s.points[b[(i + k) % 3]])).powi(2))
            .sum::<f64>()
    };
    // The closest pairing, but never one whose faces collapse to a line.
    let area = |p: usize, q: usize, r: usize| norm(cross(sub(s.points[q], s.points[p]), sub(s.points[r], s.points[p])));
    let flat = |k: usize| {
        let scale = cost(k).max(1e-12);
        (0..3).any(|i| {
            let j = (i + 1) % 3;
            area(a[i], b[(i + k) % 3], b[(j + k) % 3]) <= 1e-9 * scale || area(a[i], b[(j + k) % 3], a[j]) <= 1e-9 * scale
        })
    };
    let shift = (0..3)
        .filter(|&k| !flat(k))
        .min_by(|&p, &q| cost(p).total_cmp(&cost(q)))
        .unwrap_or_else(|| (0..3).min_by(|&p, &q| cost(p).total_cmp(&cost(q))).unwrap());
    let b: [usize; 3] = std::array::from_fn(|i| b[(i + shift) % 3]);
    for i in 0..3 {
        let j = (i + 1) % 3;
        s.faces.extend([[a[i], b[i], b[j]], [a[i], b[j], a[j]]]);
    }
}
/// Writes the motion streams of every proxy point, and one all-zero
/// `cloth_vertex_set_<name>` stream per name in `hero_sets`. The compiler turns
/// each into a named vertex map with no nodes in it. The replaced hero's own
/// animations stiffen cloth by those names (Violet's run start, jumps, dashes
/// and slides fire `AE_CL_CLOTH_STIFFEN` on `pony_tail_vm`, `apron_*_vm` and
/// more); without a map of that name the game stiffened the whole replacement
/// cloth, which then stood still for about two seconds whenever she started or
/// stopped running. An empty map of the same name gives those events nothing
/// to stiffen.
/// Collision layer maps of the proxy (the capsules the app authors are on
/// layers 0 to 3). A point with 0 on every layer collides with none of them.
const COLLISION_LAYERS: [&str; 4] = [
    "cloth_collision_layer_0$0",
    "cloth_collision_layer_1$0",
    "cloth_collision_layer_2$0",
    "cloth_collision_layer_3$0",
];
/// Writes the motion maps. `no_body_collision` lists the points kept out of
/// the body colliders (a breast's moving ring: the character's own arm pushed
/// it out and every shot's recoil threw it); every other point keeps 1 on
/// every layer. Without such points no layer map is written at all. `extras`
/// holds the [`Extras`] of the points that have them (by point); every other
/// point gets 0 in a map that is written.
pub(crate) fn write_maps(raw: &[u8], maps: &[Maps], extras: &BTreeMap<usize, Extras>, hero_sets: &[String], no_body_collision: &BTreeSet<usize>) -> Result<Vec<u8>> {
    let d = Dmx::parse(raw.to_vec())?;
    let mut out = Editable::new(&d);
    let states = d
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == "DmeVertexData" && e.get("cloth_enable$0").is_some())
        .collect::<Vec<_>>();
    if states.len() != 1 {
        return Err(invalid("Automatic proxy needs one cloth state."));
    }
    let (state, vertex) = states[0];
    let positions = surface::floats(&d, vertex, "position$0", 42, 3)?;
    let corners = surface::ints(&d, vertex, "position$0Indices", 34)?;
    if positions.len() != maps.len() * 3
        || corners.iter().any(|&i| i < 0 || i as usize >= maps.len())
        || maps.iter().flatten().any(|v| !v.is_finite() || *v < 0.)
    {
        return Err(invalid("Automatic proxy maps do not match its points."));
    }
    let mut formats = surface::strings(vertex, "vertexFormat")?;
    for (k, name) in MAPS.iter().enumerate() {
        // Preserve old proxy bytes when no bounded long part is present. Other parts
        // in a mixed proxy keep the compiler defaults: no tethers/stretch.
        if k >= 6 && !maps.iter().any(|m| m[6] > 0.) { continue; }
        out.set(
            state,
            name,
            35,
            surface::numeric_f32(maps.iter().map(|m| if k == 3 { m[k] * GAME_GRAVITY } else { m[k] })),
        )?;
        out.set(
            state,
            &format!("{name}Indices"),
            34,
            surface::numeric_i32(corners.iter().map(|&i| i as usize))?,
        )?;
        if !formats.iter().any(|s| s == name) {
            formats.push((*name).into());
        }
    }
    if extras.iter().any(|(&i, e)| i >= maps.len() || e.iter().any(|v| !v.is_finite() || *v < 0.)) {
        return Err(invalid("Automatic proxy maps do not match its points."));
    }
    for (k, name) in EXTRA_MAPS.iter().enumerate() {
        if !extras.values().any(|e| e[k] > 0.) { continue; }
        out.set(state, name, 35, surface::numeric_f32((0..maps.len()).map(|i| extras.get(&i).map_or(0., |e| e[k]))))?;
        out.set(state, &format!("{name}Indices"), 34, surface::numeric_i32(corners.iter().map(|&i| i as usize))?)?;
        if !formats.iter().any(|s| s == name) {
            formats.push((*name).into());
        }
    }
    if no_body_collision.iter().any(|&i| i >= maps.len()) {
        return Err(invalid("Automatic proxy collision points do not match its points."));
    }
    if !no_body_collision.is_empty() {
        for name in COLLISION_LAYERS {
            out.set(state, name, 35, surface::numeric_f32((0..maps.len()).map(|i| if no_body_collision.contains(&i) { 0. } else { 1. })))?;
            out.set(state, &format!("{name}Indices"), 34, surface::numeric_i32(corners.iter().map(|&i| i as usize))?)?;
            if !formats.iter().any(|s| s == name) {
                formats.push(name.into());
            }
        }
    }
    for set in hero_sets {
        if !valid_set_name(set) {
            return Err(invalid(format!("Unsupported cloth vertex set name: {set}")));
        }
        let name = format!("cloth_vertex_set_{set}$0");
        out.set(state, &name, 35, surface::numeric_f32(maps.iter().map(|_| 0.)))?;
        out.set(state, &format!("{name}Indices"), 34, surface::numeric_i32(corners.iter().map(|&i| i as usize))?)?;
        if !formats.contains(&name) {
            formats.push(name);
        }
    }
    out.set(state, "vertexFormat", 37, surface::string_array(&formats)?)?;
    let bytes = out.bytes()?;
    let checked = Dmx::parse(bytes.clone())?;
    if surface::binds(&checked)?.skeleton != surface::binds(&d)?.skeleton {
        return Err(invalid("Automatic maps changed the skeleton."));
    }
    Ok(bytes)
}

/// A vertex set name the proxy can carry: 1 to 64 ASCII letters, digits or
/// underscores (Valve's are like `pony_tail_vm`).
pub(crate) fn valid_set_name(name: &str) -> bool {
    (1..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[cfg(test)]
mod breast_tests {
    use super::*;
    pub(super) fn surface() -> Surface {
        Surface {
            points: vec![],
            faces: vec![],
            influences: vec![],
            enabled: vec![],
            initial_proxy_positions: 0,
            fixed_positions_not_on_dynamic_faces: 0,
            components: 0,
            degenerate_triangles_excluded: 0,
            overlay_followers: serde_json::Value::Null,
        }
    }
    #[test]
    fn a_left_right_pair_on_one_anchor_is_linked_and_single_breasts_are_not() {
        let mut s = surface();
        let mut maps = vec![];
        let settings = breast_parameters(2., None).unwrap();
        let left = ring(&mut s, &mut maps, [2., -2., 50.], [1., 0., 0.], [0., 0., 1.], 0.5, 1, true, settings);
        let right = ring(&mut s, &mut maps, [-2., -2., 50.], [1., 0., 0.], [0., 0., 1.], 0.5, 2, true, settings);
        let lone = ring(&mut s, &mut maps, [0., -2., 40.], [1., 0., 0.], [0., 0., 1.], 0.5, 3, true, settings);
        let before = s.faces.len();
        link_breast_pairs(&mut s, &[("chest".into(), left), ("chest".into(), right), ("pelvis".into(), lone)]);
        let added = &s.faces[before..];
        assert_eq!(added.len(), 6);
        assert!(added.iter().all(|f| f.iter().all(|i| left.contains(i) || right.contains(i))));
    }
    #[test]
    fn chains_running_within_a_ring_plane_get_a_crossing_ring_and_no_collapsed_faces() {
        // MMD tip bones (尻2.L -> 尻2錘.L on one model): the tip lies along -Z,
        // inside the X/Z ring plane. The old rings were coplanar and one
        // connecting face collapsed to a line.
        let (x, z) = ([0., 1., 0.], [-0.764, 0., 0.645]);
        let from = [-1.123, 5.706, 59.3];
        let at = [-0.335, 5.706, 58.636];
        let (rx, rz) = ring_axes(x, z, from, at);
        let along = { let d = sub(at, from); d.map(|v| v / norm(d)) };
        assert!(dot(rx, along).abs() < 1e-9 && dot(rz, along).abs() < 1e-9 && (norm(rx) - 1.).abs() < 1e-9);
        // An ordinary chain along the ring normal keeps the bone's own frame.
        let normal = cross(x, z);
        assert_eq!(ring_axes(x, z, from, std::array::from_fn(|k| from[k] + normal[k])), (x, z));
        // Even coplanar rings connect without a collapsed face.
        let mut s = surface();
        let mut maps = vec![];
        let settings = breast_parameters(2., None).unwrap();
        let a = ring(&mut s, &mut maps, from, x, z, 0.2, 1, true, settings);
        let b = ring(&mut s, &mut maps, at, x, z, 0.2, 2, true, settings);
        connect(&mut s, a, b);
        for f in &s.faces[1..] {
            let area = norm(cross(sub(s.points[f[1]], s.points[f[0]]), sub(s.points[f[2]], s.points[f[0]])));
            assert!(area > 1e-6, "{f:?}");
        }
    }
    #[test]
    fn breast_settings_are_a_damped_bounce_without_sag() {
        for choice in [None, Some("balanced"), Some("stiff"), Some("soft")] {
            let [goal, drag, _, gravity, travel, _, tether, _] = breast_parameters(2.5, choice).unwrap();
            assert!((0.1..=0.22).contains(&goal) && (0.18..=0.24).contains(&drag) && gravity == 0. && tether == 0.);
            assert!(travel >= 0.4 && travel <= 2.);
        }
        // A 2.5 in breast: base travel 1.125 in, scaled 0.95 / 0.8 / 1.35.
        let row = |c: Option<&str>| { let m = breast_parameters(2.5, c).unwrap(); [m[0], m[1], m[4]] };
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12);
        assert!(near(row(None), [0.14, 0.24, 1.125 * 0.95]) && row(Some("balanced")) == row(None));
        assert!(near(row(Some("stiff")), [0.22, 0.24, 0.9]));
        assert!(near(row(Some("soft")), [0.1, 0.18, 1.125 * 1.35]));
        // The ceiling holds for the largest breasts.
        assert_eq!(breast_parameters(10., Some("soft")).unwrap()[4], 2.);
        assert!(breast_parameters(2.5, Some("soft")).unwrap()[4] > breast_parameters(2.5, Some("stiff")).unwrap()[4]);
        assert!(breast_parameters(2.5, Some("wild")).is_err());
    }
}
#[cfg(test)]
mod breast_link_tests {
    use super::*;
    use super::breast_tests::surface;
    #[test]
    fn a_breast_ring_has_no_chest_link_and_a_butt_keeps_its_own() {
        let sk = Skeleton {
            names: ["spine_3", "breast"].map(String::from).to_vec(), parents: vec![-1, 0],
            positions: vec![[0., 0., 50.], [2., -3., -2.]], rotations: vec![[0., 0., 0., 1.]; 2], scales: vec![1.; 2], flags: vec![0; 2],
        };
        let lookup: BTreeMap<&str, usize> = sk.names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        let state = deadlock_skeleton::transforms::bind_state(&sk).unwrap();
        let group = Group { source_root: "breast".into(), root: "breast".into(), anchor: "spine_3".into(), bones: vec!["breast".into()], weighted_bones: vec!["breast".into()] };
        for kind in [Kind::Breast, Kind::Butt] {
            let part = Part { root: "breast".into(), kind, reason: String::new(), weighted_chain: vec!["breast".into()], chain_length_inches: 0.,
                shape_radii_inches: [2.5, 2., 2.], roll_locked: false, review_recommended: false, strips: vec![], level_rest: None };
            let (mut s, mut maps) = (surface(), vec![]);
            let moving = append(&mut s, &group, &part, &lookup, &lookup, &sk, &state, None, None, &mut maps, Some([-2., -3., 48.]), None).unwrap().unwrap();
            assert_eq!(moving, [3, 4, 5]);
            let linked = s.faces.iter().any(|f| f.iter().any(|i| *i < 3) && f.iter().any(|i| *i >= 3));
            assert_eq!(linked, kind == Kind::Butt, "{kind:?}");
            // The fixed ring stays either way, and the cap toward the partner (4 in away) holds.
            assert_eq!(s.points.len(), 6);
            assert!(maps[3][4] <= 0.3 * 4. + 1e-12);
        }
    }
}
#[cfg(test)]
mod level_tail_tests {
    use super::*;
    use super::breast_tests::surface;
    /// A pelvis and an eight-joint tail of `pitch` inches per joint along `d`.
    fn tail_rig(d: [f64; 3], pitch: f64) -> (Skeleton, Group, Part) {
        let mut names = vec!["pelvis".to_string()];
        names.extend((1..=8).map(|k| format!("tail{k}")));
        let positions = (0..9).map(|k| match k { 0 => [0., 0., 38.], 1 => [0., 4., 0.], _ => d.map(|v| v * pitch) }).collect();
        let sk = Skeleton { names: names.clone(), parents: (-1..8).collect(), positions, rotations: vec![[0., 0., 0., 1.]; 9], scales: vec![1.; 9], flags: vec![0; 9] };
        let bones = names[1..].to_vec();
        let group = Group { source_root: "tail1".into(), root: "tail1".into(), anchor: "pelvis".into(), bones: bones.clone(), weighted_bones: bones.clone() };
        let part = Part { root: "tail1".into(), kind: Kind::Tail, reason: String::new(), weighted_chain: bones, chain_length_inches: 7. * pitch,
            shape_radii_inches: [20., 1., 1.], roll_locked: true, review_recommended: false, strips: vec![], level_rest: None };
        (sk, group, part)
    }
    /// Each moving bone's row (pose pull, drag, gravity, travel, tethers) after `append`.
    fn tail_rows(sk: &Skeleton, group: &Group, part: &Part, choice: Option<&str>, body: Option<&Body>) -> Vec<[f64; 5]> {
        let lookup: BTreeMap<&str, usize> = sk.names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        let state = deadlock_skeleton::transforms::bind_state(sk).unwrap();
        let mut s = surface();
        let mut maps = vec![];
        append(&mut s, group, part, &lookup, &lookup, sk, &state, choice, None, &mut maps, None, body).unwrap();
        maps[3..].chunks(3).map(|ring| { assert!(ring.iter().all(|m| *m == ring[0])); [ring[0][0], ring[0][1], ring[0][3], ring[0][4], ring[0][6]] }).collect()
    }
    #[test]
    fn a_straight_level_tail_hangs_and_every_other_tail_keeps_its_values() {
        // The rules as they were before the cloth switches: every switch off.
        crate::cloth_switches::with(crate::cloth_switches::Switches::OFF, || {
            // The MMD tail: straight back and almost level, 7.1 in per joint.
            let d = [0., 0.99, -0.11].map(|v: f64| v / (0.99f64 * 0.99 + 0.11 * 0.11).sqrt());
            let (sk, group, mut part) = tail_rig(d, 7.1);
            // Body vertices at the hips cap an ordinary dense tail's travel.
            let body = Body { points: vec![[0., 3., 37.], [0., 2., 30.]], ..Default::default() };
            let before = tail_rows(&sk, &group, &part, None, Some(&body));
            part.level_rest = crate::parts::level_rest(&(1..9).map(|k| [0., 4. + d[1] * 7.1 * (k - 1) as f64, 38. + d[2] * 7.1 * (k - 1) as f64]).collect::<Vec<_>>(), [0., 0., 1.]);
            assert!(part.level_rest.is_some());
            let after = tail_rows(&sk, &group, &part, None, Some(&body));
            assert_eq!(before.len(), 8);
            assert_eq!(after[0], before[0], "the root keeps the tail's pull and travel");
            assert!((after[0][0] - 0.65).abs() < 1e-12);
            for (k, (a, b)) in after.iter().zip(&before).enumerate().skip(1) {
                let distance = 7.1 * k as f64;
                let t = k as f64 / 7.;
                // Today: 0.65 - 0.30 t, divided out over eight joints; 0.6 of the distance at most.
                assert!((b[0] - (0.65 - 0.3 * t) * 0.75).abs() < 1e-9 && b[3] <= distance * 0.6 + 1e-9);
                assert!((a[0] - (0.05 + (0.65 * 0.75 - 0.05) * (1. - t).powi(2))).abs() < 1e-9, "{k}");
                assert!(a[0] < b[0], "{k}: no joint pulls harder than before");
                assert!((a[3] - distance * LEVEL_TAIL_TRAVEL).abs() < 1e-9, "{k}: not body capped");
                assert_eq!([a[1], a[2], a[4]], [b[1], b[2], b[4]], "drag, gravity and tethers as the tail has them");
            }
            assert!((after[7][0] - 0.05).abs() < 1e-12);
            // A movement setting moves the fade as it moves an arm strip's.
            let stiff = tail_rows(&sk, &group, &part, Some("stiff"), None);
            assert!((stiff[7][0] - 0.3).abs() < 1e-12 && (stiff[0][0] - 0.9).abs() < 1e-12);
            // A short tail (no tethers or limit of its own) gets them with the fade.
            let short = Part { weighted_chain: part.weighted_chain[..5].to_vec(), ..part.clone() };
            let rows = tail_rows(&sk, &group, &short, None, None);
            assert!(rows.iter().all(|r| r[3] > 0. && r[4] == 1.));
            assert_eq!(tail_rows(&sk, &group, &Part { level_rest: None, ..short }, None, None)[1][3..], [0., 0.]);
            // A tail hanging as modelled has no level rest and keeps today's rows.
            let hanging = [0., 0.6, -0.8];
            let (sk, group, part) = tail_rig(hanging, 7.1);
            assert_eq!(crate::parts::level_rest(&(1..9).map(|k| std::array::from_fn(|r| hanging[r] * 7.1 * k as f64)).collect::<Vec<_>>(), [0., 0., 1.]), None);
            let rows = tail_rows(&sk, &group, &part, None, Some(&body));
            assert!(rows.iter().enumerate().skip(1).all(|(k, r)| (r[0] - (0.65 - 0.3 * k as f64 / 7.) * 0.75).abs() < 1e-9));
        })
    }
}

#[cfg(test)]
mod new_motion_tests {
    use super::*;
    #[test]
    fn butt_bounce_is_its_own_smaller_stiffer_setting() {
        let [goal, drag, _, gravity, travel, ..] = butt_parameters(3., None).unwrap();
        let breast = breast_parameters(3., None).unwrap();
        assert!(goal > breast[0] && travel < breast[4] && gravity == 0. && drag > 0.);
        assert!(butt_parameters(3., Some("soft")).unwrap()[4] > butt_parameters(3., Some("stiff")).unwrap()[4]);
        assert_eq!(parameters(Kind::Butt, 0.5, false, 3., 0.3, None).unwrap(), butt_parameters(3., None).unwrap());
        assert!(butt_parameters(3., Some("wild")).is_err());
    }
    #[test]
    fn dense_strands_keep_the_pull_of_a_five_or_six_bone_strand() {
        for nodes in 0..=DENSE_CHAIN_NODES { assert_eq!(dense_chain_multiplier(nodes), 1.); }
        // The friend's 19-bone hair strand and 25-bone tail.
        assert!((dense_chain_multiplier(19) - 6. / 19.).abs() < 1e-12);
        assert!((dense_chain_multiplier(25) * 25. - 6.).abs() < 1e-12);
    }
    #[test]
    fn a_part_hanging_on_one_bone_leaves_its_helper_bones_still() {
        let sk = Skeleton {
            names: ["head", "bun", "wing1", "wing2", "strand1", "strand2", "strand3"].map(String::from).to_vec(),
            parents: vec![-1, 0, 1, 2, 0, 4, 5],
            positions: vec![[0.; 3]; 7],
            rotations: vec![[0., 0., 0., 1.]; 7],
            scales: vec![1.; 7],
            flags: vec![0; 7],
        };
        let lookup: BTreeMap<&str, usize> = sk.names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        let group = |bones: &[&str], weighted: &[&str]| Group {
            source_root: bones[0].into(), root: bones[0].into(), anchor: "head".into(),
            bones: bones.iter().map(|s| s.to_string()).collect(),
            weighted_bones: weighted.iter().map(|s| s.to_string()).collect(),
        };
        let names = |v: Vec<&String>| v.into_iter().cloned().collect::<Vec<_>>();
        // A bun: only the bun bone carries mesh; the wing helper chain stays still.
        assert_eq!(names(simulated_bones(&group(&["bun", "wing1", "wing2"], &["bun"]), &lookup, &sk)), ["bun"]);
        // Mesh on a lower bone keeps the bones above it.
        assert_eq!(names(simulated_bones(&group(&["strand1", "strand2", "strand3"], &["strand2"]), &lookup, &sk)), ["strand1", "strand2"]);
        // A strand with mesh on several bones keeps every bone, mesh or not.
        assert_eq!(names(simulated_bones(&group(&["strand1", "strand2", "strand3"], &["strand1", "strand2"]), &lookup, &sk)), ["strand1", "strand2", "strand3"]);
    }
    #[test]
    fn long_streamers_keep_the_drag_of_a_ten_joint_streamer() {
        // 7-joint streamers keep their drag exactly.
        for joints in 0..=LONG_STREAMER_JOINTS { assert_eq!(streamer_drag_multiplier(joints), 1.); }
        // 30-joint sleeves: a third of the drag.
        assert!((streamer_drag_multiplier(30) - 1. / 3.).abs() < 1e-12);
        let drag = parameters(Kind::Streamer, 0.5, false, 56., 0.2, None).unwrap()[1] * streamer_drag_multiplier(30);
        assert!((drag * 30. - 1.8).abs() < 1e-9, "{drag}");
    }
    #[test]
    fn fine_tuning_moves_each_setting_from_its_automatic_value() {
        let tuning = |stiffness: f64, damping: f64, gravity: f64, swing: f64| deadlock_project::customization::MotionTuning {
            stiffness: Some(stiffness), damping: Some(damping), gravity: Some(gravity), swing: Some(swing), ..Default::default()
        };
        let auto: Maps = [0.4, 0.1, 1., 0., 2., 0., 0., 0.];
        // Zero keeps the automatic values exactly.
        let mut same = auto;
        tune(&mut same, &tuning(0., 0., 0., 0.));
        assert_eq!(same, auto);
        // Full stiffness pulls to the pose; the least keeps a quarter.
        let mut stiff = auto;
        tune(&mut stiff, &tuning(1., 1., 1., 1.));
        assert_eq!([stiff[0], stiff[1], stiff[3], stiff[4]], [1., 0.5, 1.5, 5.]);
        let mut loose = auto;
        tune(&mut loose, &tuning(-1., -1., -1., -1.));
        assert!((loose[0] - 0.1).abs() < 1e-12 && loose[1] == 0. && loose[3] == 0. && (loose[4] - 0.5).abs() < 1e-12);
        // A part that swings freely (travel 0) stays free; the rest of the row is untouched.
        let mut free: Maps = [0.4, 0., 1., 1., 0., 0., 1., 0.];
        tune(&mut free, &tuning(0.5, 0., 0., -1.));
        assert_eq!(free[4], 0.);
        assert_eq!([free[2], free[5], free[6], free[7]], [1., 0., 1., 0.]);
        assert!((free[0] - 0.7).abs() < 1e-12);
        // A breast's travel cap holds after Fine-tune (same numbers as the
        // preview test): full swing would take 2 to 5, the cap keeps 3.
        let mut swung = auto;
        tune(&mut swung, &tuning(0., 0., 0., 1.));
        assert_eq!(cap_travel(swung[4], Some(3.)), 3.);
        assert_eq!(cap_travel(1., Some(3.)), 1.);
        assert_eq!(cap_travel(5., None), 5.);
        assert_eq!(cap_travel(0., Some(3.)), 0.);
        assert_eq!(breast_travel_cap([0., 0., 0.], Some([0., 10., 0.])), Some(3.));
        assert_eq!(breast_travel_cap([0., 0., 0.], None), None);
        assert_eq!(breast_travel_cap([0., 0., 0.], Some([0., 0., 0.0001])), None);
    }
    #[test]
    fn body_clearance_caps_long_strand_travel_but_never_pins_it() {
        let body = Body { points: vec![[0., 0., 0.], [10., 0., 0.]], ..Default::default() };
        assert_eq!(body.clearance([0., 3., 0.]), Some(3.));
        // Far from the body: unchanged. Near it: limited to the gap.
        assert_eq!(body_capped_travel(4., Some(20.), 0.2), 4.);
        assert!((body_capped_travel(24., Some(5.2), 0.2) - 5.).abs() < 1e-12);
        // Resting on the body: an inch or 15% of the free travel still moves.
        assert!((body_capped_travel(24., Some(0.3), 0.2) - 3.6).abs() < 1e-12);
        assert!((body_capped_travel(4., Some(0.3), 0.2) - 1.).abs() < 1e-12);
        assert_eq!(body_capped_travel(0.5, Some(0.1), 0.2), 0.5);
        // Unbounded (zero) travel and no body stay as they are.
        assert_eq!(body_capped_travel(0., Some(0.1), 0.2), 0.);
        assert_eq!(body_capped_travel(6., None, 0.2), 6.);
    }
}

#[cfg(test)]
mod hair_ear_tests {
    use super::*;
    use super::breast_tests::surface;
    use sha2::{Digest, Sha256};
    /// A pelvis, a head 24 in above it (so the short-hair limit is 12 in) and
    /// a chain of `n` joints `pitch` inches apart along `d`, hanging from the
    /// head 3 in behind it.
    pub(super) fn chain_rig(kind: Kind, n: usize, pitch: f64, d: [f64; 3]) -> (Skeleton, Group, Part) {
        let length = norm(d);
        let d = d.map(|v| v / length);
        let mut names = vec!["pelvis".to_string(), "head".to_string()];
        names.extend((1..=n).map(|k| format!("strand{k}")));
        let positions = (0..n + 2).map(|k| match k { 0 => [0., 0., 40.], 1 => [0., 0., 24.], 2 => [0., -3., 0.], _ => d.map(|v| v * pitch) }).collect();
        let sk = Skeleton { names: names.clone(), parents: (-1..n as i32 + 1).collect(), positions, rotations: vec![[0., 0., 0., 1.]; n + 2], scales: vec![1.; n + 2], flags: vec![0; n + 2] };
        let bones = names[2..].to_vec();
        let group = Group { source_root: "strand1".into(), root: "strand1".into(), anchor: "head".into(), bones: bones.clone(), weighted_bones: bones.clone() };
        let part = Part { root: "strand1".into(), kind, reason: String::new(), weighted_chain: bones, chain_length_inches: (n - 1) as f64 * pitch,
            shape_radii_inches: [(n - 1) as f64 * pitch, 1., 0.8], roll_locked: true, review_recommended: false, strips: vec![], level_rest: None };
        (sk, group, part)
    }
    /// The maps, points and faces `append` authors for the part.
    pub(super) fn run(sk: &Skeleton, group: &Group, part: &Part, choice: Option<&str>, body: Option<&Body>) -> (Vec<Maps>, Vec<[f64; 3]>, Vec<[usize; 3]>) {
        let lookup: BTreeMap<&str, usize> = sk.names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        let state = deadlock_skeleton::transforms::bind_state(sk).unwrap();
        let mut s = surface();
        let mut maps = vec![];
        append(&mut s, group, part, &lookup, &lookup, sk, &state, choice, None, &mut maps, None, body).unwrap();
        (maps, s.points, s.faces)
    }
    fn digest((maps, points, faces): &(Vec<Maps>, Vec<[f64; 3]>, Vec<[usize; 3]>)) -> String {
        let mut h = Sha256::new();
        for row in maps { for v in row { h.update(v.to_bits().to_le_bytes()); } }
        for p in points { for v in p { h.update(v.to_bits().to_le_bytes()); } }
        for f in faces { for v in f { h.update((*v as u64).to_le_bytes()); } }
        format!("{:x}", h.finalize())[..16].to_string()
    }
    const DOWN: [f64; 3] = [0., -0.2, -0.98];
    const UP: [f64; 3] = [0.3, 0., 0.95];
    fn body() -> Body { Body { points: vec![[0., -4., 55.], [0., -5., 45.], [0., -4., 35.]], ..Default::default() } }
    /// The travel a dense strand had before the body shortened it is handed
    /// out by bone slot, and only where the body did shorten it; the authored
    /// rows are the same as without asking for it.
    #[test]
    fn a_body_capped_strand_reports_its_travel_before_the_cap() {
        let (sk, group, part) = chain_rig(Kind::Accessory, 9, 2., DOWN);
        let lookup: BTreeMap<&str, usize> = sk.names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        let state = deadlock_skeleton::transforms::bind_state(&sk).unwrap();
        let (mut s, mut maps, mut caps, mut before) = (surface(), vec![], BTreeMap::new(), BTreeMap::new());
        append_capped(&mut s, &group, &part, &lookup, &lookup, &sk, &state, None, None, &mut maps, None, Some(&body()), &mut caps, &mut before, crate::cloth_switches::switches()).unwrap();
        assert_eq!(maps, run(&sk, &group, &part, None, Some(&body())).0);
        assert!(!before.is_empty());
        for (slot, free) in &before {
            let travel = maps.iter().zip(&s.influences).find(|(_, inf)| inf.contains_key(slot)).unwrap().0[4];
            assert!(*free > travel, "{}: {free} against {travel}", sk.names[*slot]);
        }
        // Far from the body nothing is shortened and nothing is reported.
        before.clear();
        let far = Body { points: vec![[0., 200., 0.]], ..Default::default() };
        append_capped(&mut surface(), &group, &part, &lookup, &lookup, &sk, &state, None, None, &mut vec![], None, Some(&far), &mut BTreeMap::new(), &mut before, crate::cloth_switches::switches()).unwrap();
        assert!(before.is_empty());
    }
    /// Parts the hair and ear rules must not touch, with the digest of what
    /// `append` authored for them before those rules (hair jump protection on
    /// short strands, hair gravity, the held ear base) were added. A deliberate
    /// change to one of these parts updates its digest here. The two hanging
    /// strands' digests were updated once for the held hair root and upper
    /// joints (`HELD_ROOT_TRAVEL`, `HAIR_UPPER_GOAL`); their gravity and their
    /// lower joints are as before (`lower_joints_of_a_held_strand_keep_their_values`).
    #[test]
    fn other_parts_author_exactly_what_they_did_before_the_hair_and_ear_rules() {
        // The rules as they were before the cloth switches: every switch off.
        crate::cloth_switches::with(crate::cloth_switches::Switches::OFF, || {
            let body = body();
            let cases: Vec<(&str, Kind, usize, f64, [f64; 3], Option<&str>)> = vec![
                ("tail", Kind::Tail, 4, 2., DOWN, None),
                ("streamer", Kind::Streamer, 4, 2., DOWN, None),
                ("cloth", Kind::Cloth, 4, 2., DOWN, None),
                ("accessory", Kind::Accessory, 8, 2., DOWN, None),
                ("breast", Kind::Breast, 2, 2., DOWN, None),
                ("butt", Kind::Butt, 2, 2., DOWN, None),
                ("charm", Kind::Charm, 3, 1., DOWN, None),
                ("rigid", Kind::Rigid, 3, 1., DOWN, None),
                ("ear with two joints", Kind::Ear, 2, 1.5, UP, None),
                ("hair, soft", Kind::Hair, 4, 1.5, DOWN, Some("soft")),
                ("hair, stiff", Kind::Hair, 4, 1.5, DOWN, Some("stiff")),
                ("hair, 3 torso lengths", Kind::Hair, 9, 9., DOWN, None),
                ("hair, 2.8 torso lengths", Kind::Hair, 9, 8.4, DOWN, None),
            ];
            let mut lines = vec![];
            for (name, kind, n, pitch, d, choice) in cases {
                let (sk, group, part) = chain_rig(kind, n, pitch, d);
                lines.push(format!("{name}: {}", digest(&run(&sk, &group, &part, choice, Some(&body)))));
            }
            let expected = [
                "tail: 35275ffe230a3df3",
                "streamer: 28942a3f52b41013",
                "cloth: 6156580a67d693a4",
                "accessory: 274f261da9ad972a",
                "breast: 042e777e9dbebaf9",
                "butt: 5f909d0e136cce03",
                "charm: d798425238390153",
                "rigid: 070c0b36f9b795ea",
                "ear with two joints: ddf1459f6dc4a8cd",
                "hair, soft: 2dc7dbaa09934f82",
                "hair, stiff: 39532d1d74d59343",
                "hair, 3 torso lengths: d555342004263226",
                "hair, 2.8 torso lengths: 63cfb7ff2d2a8f46",
            ];
            assert_eq!(lines, expected, "{}", lines.join("\n"));
        })
    }
    /// Each moving ring's row; every point of a ring has the same values.
    fn rows(maps: &[Maps]) -> Vec<Maps> {
        maps[3..].chunks(3).map(|ring| { assert!(ring.iter().all(|m| *m == ring[0])); ring[0] }).collect()
    }
    fn ring_radius(points: &[[f64; 3]], ring: usize) -> f64 {
        let p = &points[ring * 3..ring * 3 + 3];
        let c: [f64; 3] = std::array::from_fn(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.);
        norm(sub(p[0], c))
    }
    /// Body vertices on the scalp beside a strand's upper joints.
    fn scalp() -> Body { Body { points: vec![[0., -2.5, 62.4], [0., -2.5, 61.], [0., -4., 35.]], ..Default::default() } }
    #[test]
    fn short_hair_gets_jump_protection_a_held_root_a_firm_upper_strand_and_light_gravity() {
        // A 4.5 in strand, under the 12 in short-hair limit.
        let (sk, group, part) = chain_rig(Kind::Hair, 4, 1.5, DOWN);
        let state = deadlock_skeleton::transforms::bind_state(&sk).unwrap();
        let reference = crate::hair_motion::reference(&group, &part, &sk, &state, None).unwrap();
        assert_eq!(reference.goal_strength_multiplier, 1.);
        let limits = crate::hair_limits::plan(&group, &part, &sk, &state, &reference, false).unwrap();
        let body = scalp();
        let lookup: BTreeMap<&str, usize> = sk.names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        let (mut s, mut maps, mut caps) = (surface(), vec![], BTreeMap::new());
        append_capped(&mut s, &group, &part, &lookup, &lookup, &sk, &state, None, None, &mut maps, None, Some(&body), &mut caps, &mut BTreeMap::new(), crate::cloth_switches::switches()).unwrap();
        let rows = rows(&maps);
        assert_eq!(rows.len(), 4);
        let radius = (1.5f64 * 0.08).clamp(0.05, 0.45);
        // The head ring and the root ring are half the strand's cross radius
        // (1 in); the rings below keep the ordinary size.
        assert!((ring_radius(&s.points, 0) - 0.5).abs() < 1e-9 && (ring_radius(&s.points, 1) - 0.5).abs() < 1e-9);
        assert!((2..5).all(|r| (ring_radius(&s.points, r) - radius).abs() < 1e-9));
        for (k, row) in rows.iter().enumerate() {
            let name = format!("strand{}", k + 1);
            let t = k as f64 / 3.;
            let own = 0.6 - 0.2 * t;
            let goal = match k { 0 => 1., 1 => HAIR_UPPER_GOAL, 2 => own + (HAIR_UPPER_GOAL - own) * 0.5, _ => own };
            assert!((row[0] - goal).abs() < 1e-12, "{k}: pull {}", row[0]);
            assert_eq!(row[3], if k == 0 { 0. } else { HAIR_GRAVITY }, "{k}: gravity, none at the root");
            let p = s.points[3 + 3 * k..6 + 3 * k].iter().fold([0.; 3], |a, q| std::array::from_fn(|r| a[r] + q[r] / 3.));
            let travel = match k {
                0 => HELD_ROOT_TRAVEL,
                1 | 2 => body_capped_travel(limits.travel_radius_by_bone[&name], body.clearance(p), radius),
                _ => limits.travel_radius_by_bone[&name],
            };
            assert!((row[4] - travel).abs() < 1e-12, "{k}: travel {} against {travel}", row[4]);
            assert_eq!(caps.get(&lookup[name.as_str()]).copied(), match k { 0 => Some(TravelCap::Held), 1 | 2 => Some(TravelCap::AtMost(row[4])), _ => None }, "{k}");
            assert_eq!(row[6], 1., "{k}: tethers");
            assert_eq!([row[1], row[2], row[5], row[7]], [0., 1., 0., 0.]);
        }
        // The scalp right beside it holds the second joint closer (at least an inch).
        assert!(rows[1][4] < limits.travel_radius_by_bone["strand2"] && rows[1][4] >= 1.);
        // The report carries the held root's value.
        assert_eq!(limits.travel_radius_by_bone["strand1"], HELD_ROOT_TRAVEL);
        // An explicit movement setting keeps the old rows: no hold, no limit,
        // no gravity, ordinary rings.
        let (soft, points, _) = run(&sk, &group, &part, Some("soft"), Some(&body));
        let soft = rows_of(soft);
        assert!(soft.iter().all(|r| r[3] == 0. && r[4] == 0. && r[6] == 0.));
        assert!((soft[1][0] - (0.6 - 0.2 / 3.) * 0.7).abs() < 1e-12);
        assert!((0..5).all(|r| (ring_radius(&points, r) - radius).abs() < 1e-9));
    }
    #[test]
    fn a_two_joint_strand_holds_its_root_and_firms_its_tip() {
        // Two joints: the tip is the joint below the root, so it takes the
        // upper pull and the body-held travel.
        let (sk, group, part) = chain_rig(Kind::Hair, 2, 2., DOWN);
        let rows = rows(&run(&sk, &group, &part, None, Some(&scalp())).0);
        assert_eq!((rows[0][0], rows[0][4]), (1., HELD_ROOT_TRAVEL));
        assert!((rows[1][0] - HAIR_UPPER_GOAL).abs() < 1e-12);
        assert!(rows[1][4] > 0.);
    }
    #[test]
    fn lower_joints_of_a_held_strand_keep_their_values() {
        // Long hair (softened, 9 joints): only the root and the two joints
        // below it change; a strand without the rules (Stiff) gives the same
        // lower rows apart from the setting's own pull.
        let (sk, group, part) = chain_rig(Kind::Hair, 9, 2.5, DOWN);
        let body = scalp();
        let automatic = rows_of(run(&sk, &group, &part, None, Some(&body)).0);
        let state = deadlock_skeleton::transforms::bind_state(&sk).unwrap();
        let reference = crate::hair_motion::reference(&group, &part, &sk, &state, None).unwrap();
        assert!(reference.goal_strength_multiplier < 1.);
        let limits = crate::hair_limits::plan(&group, &part, &sk, &state, &reference, false).unwrap();
        for (k, row) in automatic.iter().enumerate().skip(3) {
            let t = k as f64 / 8.;
            let own = (0.6 - 0.2 * t) * reference.goal_strength_multiplier * dense_chain_multiplier(9);
            assert!((row[0] - own.max(0.03)).abs() < 1e-12, "{k}");
            assert!(row[4] <= limits.travel_radius_by_bone[&format!("strand{}", k + 1)] + 1e-12);
        }
    }
    #[test]
    fn hair_gravity_starts_at_a_quarter_of_the_short_hair_limit() {
        // The limit is 12 in, so gravity starts at 3 in.
        for (pitch, gravity) in [(2.999 / 3., 0.), (1., HAIR_GRAVITY), (0.5, 0.)] {
            let (sk, group, part) = chain_rig(Kind::Hair, 4, pitch, DOWN);
            let rows = rows(&run(&sk, &group, &part, None, None).0);
            assert_eq!(rows[0][3], 0., "the root never has gravity");
            assert!(rows[1..].iter().all(|r| r[3] == gravity), "{pitch}");
            // Short strands get the jump protection on either side of it.
            assert!(rows.iter().all(|r| r[4] > 0. && r[6] == 1.));
        }
    }
    #[test]
    fn only_short_hair_gets_the_light_gravity_and_long_hair_keeps_its_own() {
        // The short-hair limit is 12 in (a torso of 24 in). Just under it: the
        // light gravity. Just over it (softened long hair): none, as before.
        // From HANGING_HAIR (60 in) the hang ramps from 0 to 1 at 72 in.
        for (length, gravity) in [(11.99, HAIR_GRAVITY), (12., HAIR_GRAVITY), (12.01, 0.), (58.8, 0.), (60., 0.), (61.2, 0.1), (67.2, 0.6), (72., 1.), (84., 1.)] {
            let (sk, group, part) = chain_rig(Kind::Hair, 9, length / 8., DOWN);
            let rows = rows(&run(&sk, &group, &part, None, None).0);
            assert_eq!(rows[0][3], 0., "{length}: the root never has gravity");
            assert!(rows[1..].iter().all(|r| (r[3] - gravity).abs() < 1e-9), "{length}: {:?}", rows[1]);
        }
    }
    #[test]
    fn an_ear_of_three_or_more_joints_keeps_its_base_on_the_head() {
        let (sk, group, mut part) = chain_rig(Kind::Ear, 5, 0.75, UP);
        part.shape_radii_inches = [3., 1.2, 0.8];
        let ordinary = (0.75f64 * 0.08).clamp(0.05, 0.45);
        let (maps, points, _) = run(&sk, &group, &part, None, None);
        let rows = rows(&maps);
        // The head ring and the base ring span the ear's base (half its smaller
        // cross radius); the rings above keep the ordinary size.
        assert!((ring_radius(&points, 0) - 0.4).abs() < 1e-9);
        assert!((ring_radius(&points, 1) - 0.4).abs() < 1e-9);
        assert!((2..6).all(|r| (ring_radius(&points, r) - ordinary).abs() < 1e-9));
        assert_eq!((rows[0][0], rows[0][4]), (1., HELD_ROOT_TRAVEL));
        let [base, tip] = EAR_SHAFT_GOAL;
        for (k, row) in rows.iter().enumerate().skip(1) {
            let t = k as f64 / 4.;
            assert!((row[0] - (base + (tip - base) * t)).abs() < 1e-12, "{k}");
            assert_eq!([row[1], row[3], row[4], row[6]], [0., 0., 0., 0.], "{k}: no drag, gravity, limit or tethers");
        }
        // A movement setting keeps its own pull; the base stays held.
        let stiff = rows_of(run(&sk, &group, &part, Some("stiff"), None).0);
        assert_eq!(stiff[0][4], HELD_ROOT_TRAVEL);
        assert!(stiff.iter().enumerate().skip(1).all(|(k, r)| (r[0] - (0.85 - 0.2 * k as f64 / 4.)).abs() < 1e-12));
        // The smallest ear's rings never shrink below the ordinary size, the largest stop at an inch.
        part.shape_radii_inches = [3., 0.01, 0.01];
        assert!((ring_radius(&run(&sk, &group, &part, None, None).1, 1) - ordinary).abs() < 1e-9);
        part.shape_radii_inches = [3., 5., 5.];
        assert!((ring_radius(&run(&sk, &group, &part, None, None).1, 1) - 1.).abs() < 1e-9);
        // Two joints: nothing to hold (the digest above keeps its values).
        assert!(!ear_base_held(&Part { weighted_chain: part.weighted_chain[..2].to_vec(), ..part.clone() }));
        assert!(!ear_base_held(&Part { kind: Kind::Hair, ..part }));
    }
    fn rows_of(maps: Vec<Maps>) -> Vec<Maps> { rows(&maps) }
    /// The scalp, with the skin a strand's second and third joint move lying
    /// `gap` inches from it (ten places each, all at that distance).
    fn scalp_with_skin(gap: f64) -> Body {
        let places: Vec<[f64; 3]> = (0..10).map(|k| {
            let turn = k as f64 * std::f64::consts::TAU / 10.;
            [gap * turn.cos(), -2.5 + gap * turn.sin(), 62.4]
        }).collect();
        Body { skin: BTreeMap::from([("strand2".to_string(), places.clone()), ("strand3".to_string(), places)]), ..scalp() }
    }
    #[test]
    fn the_firm_upper_pull_fades_out_between_the_two_gaps() {
        let [whole, none] = HAIR_ON_BODY_GAP;
        assert_eq!(hair_on_body(None), 1., "skin not known: the whole pull");
        assert_eq!([hair_on_body(Some(0.)), hair_on_body(Some(whole))], [1., 1.]);
        assert!((hair_on_body(Some((whole + none) / 2.)) - 0.5).abs() < 1e-12);
        assert_eq!([hair_on_body(Some(none)), hair_on_body(Some(none * 4.))], [0., 0.]);
    }
    #[test]
    fn a_joints_gap_to_the_body_is_where_a_tenth_of_its_skin_lies() {
        // Twenty places: one stray place on the body, one more 0.9 in from it,
        // the rest 3 in away. A tenth of them lies within 0.9 in.
        let mut places = vec![[0.2, 0., 0.], [0.9, 0., 0.]];
        places.extend([[3., 0., 0.]; 18]);
        let mut body = Body { points: vec![[0.; 3]], skin: BTreeMap::from([("strand2".to_string(), places)]), ..Default::default() };
        assert_eq!(body.skin_gap("strand2", "strand1"), Some(0.9));
        assert_eq!(body.skin_gap("strand3", "strand1"), None, "no skin known for the bone");
        // A single place decides by itself.
        body.skin.insert("strand3".to_string(), vec![[0., 1.25, 0.]]);
        assert_eq!(body.skin_gap("strand3", "strand1"), Some(1.25));
        // The skin the body shares with the strand itself is not the body it
        // hangs beside: the next body vertex counts, 7 in from the nearest
        // places.
        body.points.push([10., 0., 0.]);
        body.shared = vec![Some(0), None];
        body.parts = vec!["strand1".to_string(), "other1".to_string()];
        assert_eq!(body.skin_gap("strand2", "strand1"), Some(7.));
        assert_eq!(body.skin_gap("strand2", "other1"), Some(0.9));
        assert_eq!(body.clearance([0.2, 0., 0.]), Some(0.2), "the travel limits keep measuring to every body vertex");
    }
    #[test]
    fn upper_joints_of_long_hair_keep_the_firm_pull_only_where_their_skin_lies_on_the_body() {
        // Long hair (softened, 9 joints, 20 in against the 12 in limit).
        let (sk, group, part) = chain_rig(Kind::Hair, 9, 2.5, DOWN);
        let state = deadlock_skeleton::transforms::bind_state(&sk).unwrap();
        let reference = crate::hair_motion::reference(&group, &part, &sk, &state, None).unwrap();
        assert!(reference.goal_strength_multiplier < 1.);
        let own = |k: usize| ((0.6 - 0.2 * k as f64 / 8.) * reference.goal_strength_multiplier * dense_chain_multiplier(9)).max(0.03);
        // Where the skin is not known the pull stays firm.
        let unknown = rows_of(run(&sk, &group, &part, None, Some(&scalp())).0);
        assert!((unknown[1][0] - HAIR_UPPER_GOAL).abs() < 1e-12);
        assert!((unknown[2][0] - (own(2) + (HAIR_UPPER_GOAL - own(2)) * 0.5)).abs() < 1e-12);
        for (gap, kept) in [(0.4, 1.), (1., 1.), (1.25, 0.5), (1.5, 0.), (4., 0.)] {
            let rows = rows_of(run(&sk, &group, &part, None, Some(&scalp_with_skin(gap))).0);
            for (k, share) in [(1, 1.), (2, 0.5)] {
                let pull = own(k) + (HAIR_UPPER_GOAL - own(k)) * share * kept;
                assert!((rows[k][0] - pull).abs() < 1e-12, "{gap} in, joint {}: pull {}", k + 1, rows[k][0]);
            }
            // Nothing else changes: the root, the lower joints and every other
            // value of the two joints, their travel limits among them.
            for (k, (row, before)) in rows.iter().zip(&unknown).enumerate() {
                assert_eq!(row[1..], before[1..], "{gap} in, joint {}", k + 1);
                assert!((1..=2).contains(&k) || row[0] == before[0], "{gap} in, joint {}", k + 1);
            }
        }
        // Clear of the body the two joints have the strand's own pull, several
        // times weaker than the firm one, and their travel limits still hold
        // after Fine-tune.
        assert!(own(1) < HAIR_UPPER_GOAL / 3.);
        let lookup: BTreeMap<&str, usize> = sk.names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        let (mut maps, mut caps) = (vec![], BTreeMap::new());
        append_capped(&mut surface(), &group, &part, &lookup, &lookup, &sk, &state, None, None, &mut maps, None, Some(&scalp_with_skin(4.)), &mut caps, &mut BTreeMap::new(), crate::cloth_switches::switches()).unwrap();
        let rows = rows(&maps);
        assert_eq!(caps.get(&lookup["strand1"]).copied(), Some(TravelCap::Held));
        for k in [1, 2] {
            assert_eq!(caps.get(&lookup[format!("strand{}", k + 1).as_str()]).copied(), Some(TravelCap::AtMost(rows[k][4])));
            assert!(rows[k][4] > 0.);
        }
    }
    #[test]
    fn short_hair_keeps_the_firm_upper_pull_wherever_its_skin_lies() {
        // 4.5 in and 11.2 in strands, under the 12 in short-hair limit.
        for (joints, pitch) in [(4, 1.5), (9, 1.4)] {
            let (sk, group, part) = chain_rig(Kind::Hair, joints, pitch, DOWN);
            let on_the_head = run(&sk, &group, &part, None, Some(&scalp())).0;
            assert_eq!(run(&sk, &group, &part, None, Some(&scalp_with_skin(4.))).0, on_the_head);
            assert!((rows(&on_the_head)[1][0] - HAIR_UPPER_GOAL).abs() < 1e-12);
        }
    }
    /// `body` with the skin the strand's root moves most lying `gap` inches
    /// from the scalp (ten places, as `scalp_with_skin`).
    fn with_root_skin(mut body: Body, gap: f64) -> Body {
        body.skin.insert("strand1".to_string(), scalp_with_skin(gap).skin["strand2"].clone());
        body
    }
    /// A 28 in strand of 14 joints (2.3 × the 12 in short-hair limit), its
    /// rows and its travel caps by bone, with `body`.
    fn long_tail(body: &Body) -> (Vec<Maps>, Vec<[f64; 3]>, BTreeMap<String, TravelCap>) {
        let (sk, group, part) = chain_rig(Kind::Hair, 14, 28. / 13., DOWN);
        let state = deadlock_skeleton::transforms::bind_state(&sk).unwrap();
        let lookup: BTreeMap<&str, usize> = sk.names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        let (mut s, mut maps, mut caps) = (surface(), vec![], BTreeMap::new());
        append_capped(&mut s, &group, &part, &lookup, &lookup, &sk, &state, None, None, &mut maps, None, Some(body), &mut caps, &mut BTreeMap::new(), crate::cloth_switches::switches()).unwrap();
        let caps = caps.into_iter().map(|(slot, cap)| (sk.names[slot].clone(), cap)).collect();
        (rows(&maps), s.points, caps)
    }
    #[test]
    fn a_long_strand_hanging_clear_from_a_clear_root_lets_its_root_turn() {
        let (sk, group, part) = chain_rig(Kind::Hair, 14, 28. / 13., DOWN);
        let state = deadlock_skeleton::transforms::bind_state(&sk).unwrap();
        let reference = crate::hair_motion::reference(&group, &part, &sk, &state, None).unwrap();
        assert!(reference.goal_strength_multiplier < 1.);
        let travel = HAIR_TAIL_ROOT_TRAVEL * reference.short_hair_limit_inches;
        assert!((travel - 0.36).abs() < 1e-12);
        // Root skin not known: held, as before.
        let (held, held_points, held_caps) = long_tail(&scalp_with_skin(4.));
        assert_eq!((held[0][4], held_caps.get("strand1")), (HELD_ROOT_TRAVEL, Some(&TravelCap::Held)));
        let (rows, points, caps) = long_tail(&with_root_skin(scalp_with_skin(4.), 4.));
        assert!((rows[0][4] - travel).abs() < 1e-12, "root travel {}", rows[0][4]);
        // Swing range can shorten it, never lengthen it.
        assert_eq!(caps.get("strand1"), Some(&TravelCap::AtMost(rows[0][4])));
        // The jump-protection report carries the released root's limit.
        let limits = crate::hair_limits::plan(&group, &part, &sk, &state, &reference, true).unwrap();
        assert_eq!(limits.travel_radius_by_bone["strand1"], rows[0][4]);
        // Nothing else changes but the pull of joints 2 to 4 (the next test):
        // the root's other values, its ring, every other joint and cap.
        assert_eq!((&rows[0][..4], &rows[0][5..]), (&held[0][..4], &held[0][5..]));
        assert_eq!((&rows[4..], &points), (&held[4..], &held_points));
        assert!((1..4).all(|k| rows[k][1..] == held[k][1..] && rows[k][0] > held[k][0]));
        assert_eq!(caps.iter().filter(|(b, _)| *b != "strand1").collect::<Vec<_>>(), held_caps.iter().filter(|(b, _)| *b != "strand1").collect::<Vec<_>>());
    }
    #[test]
    fn a_long_strand_whose_root_carries_the_hair_on_the_head_keeps_its_root_held() {
        let (unknown, _, _) = long_tail(&scalp_with_skin(4.));
        for gap in [0., 0.4, HAIR_ROOT_SKIN_GAP - 0.01] {
            let (rows, _, caps) = long_tail(&with_root_skin(scalp_with_skin(4.), gap));
            assert_eq!(rows, unknown, "root skin {gap} in from the body");
            assert_eq!(caps.get("strand1"), Some(&TravelCap::Held));
        }
        // Hanging clear below a held root, joints 2 to 4 keep their own pull
        // (the firmer pull comes with a root that turns, never alone).
        let (sk, group, part) = chain_rig(Kind::Hair, 14, 28. / 13., DOWN);
        let state = deadlock_skeleton::transforms::bind_state(&sk).unwrap();
        let m = crate::hair_motion::reference(&group, &part, &sk, &state, None).unwrap().goal_strength_multiplier;
        for k in 1..=3 {
            let own = (0.6 - 0.2 * k as f64 / 13.) * m * dense_chain_multiplier(14);
            assert!((unknown[k][0] - own).abs() < 1e-12, "joint {}: pull {} against its own {own}", k + 1, unknown[k][0]);
        }
        let (rows, _, caps) = long_tail(&with_root_skin(scalp_with_skin(4.), HAIR_ROOT_SKIN_GAP + 0.01));
        assert!(rows[0][4] > HELD_ROOT_TRAVEL && matches!(caps.get("strand1"), Some(TravelCap::AtMost(_))));
        // A strand that lies on the body below its root keeps it held, however
        // clear the root's own skin.
        for gap in [0.4, 1.25] {
            let (rows, _, caps) = long_tail(&with_root_skin(scalp_with_skin(gap), 4.));
            assert_eq!(rows, long_tail(&scalp_with_skin(gap)).0, "joint 2 {gap} in from the body");
            assert_eq!(caps.get("strand1"), Some(&TravelCap::Held));
        }
    }
    #[test]
    fn joints_below_the_root_of_long_hair_hanging_clear_move_toward_a_pull_relative_to_their_own() {
        // A tail whose own pull is under half the target (14 joints, 28 in)
        // and one whose own pull is about a quarter of it (30 joints, 23.4 in).
        for (n, length, binds) in [(14, 28., true), (30, 23.4, false)] {
            let (sk, group, part) = chain_rig(Kind::Hair, n, length / (n - 1) as f64, DOWN);
            let state = deadlock_skeleton::transforms::bind_state(&sk).unwrap();
            let reference = crate::hair_motion::reference(&group, &part, &sk, &state, None).unwrap();
            let own = |k: usize| ((0.6 - 0.2 * k as f64 / (n - 1) as f64) * reference.goal_strength_multiplier * dense_chain_multiplier(n)).max(0.03);
            for body in [with_root_skin(scalp_with_skin(4.), 4.)] {
                let rows = rows_of(run(&sk, &group, &part, None, Some(&body)).0);
                for (k, row) in rows.iter().enumerate().skip(1) {
                    let target = (HAIR_TAIL_PULL_RATIO * own(k)).min(HAIR_TAIL_PULL);
                    let share = if k <= HAIR_TAIL_PULL_JOINTS { 1. - (k as f64 - 1.) / HAIR_TAIL_PULL_JOINTS as f64 } else { 0. };
                    let pull = own(k) + (target - own(k)).max(0.) * share;
                    assert!((row[0] - pull).abs() < 1e-12, "{n} joints, joint {}: pull {} against {pull}", k + 1, row[0]);
                    if (1..=3).contains(&k) {
                        assert!(row[0] > own(k) + 1e-3, "{n} joints, joint {}: firmer than its own pull", k + 1);
                        assert_eq!(target == HAIR_TAIL_PULL, binds, "{n} joints, joint {}: target {target}", k + 1);
                    }
                }
            }
        }
        // The graded shares: all the way, two thirds, one third.
        let (rows, _, _) = long_tail(&with_root_skin(scalp_with_skin(4.), 4.));
        for (k, share) in [(1, 1.), (2, 2. / 3.), (3, 1. / 3.)] {
            let (sk, group, part) = chain_rig(Kind::Hair, 14, 28. / 13., DOWN);
            let state = deadlock_skeleton::transforms::bind_state(&sk).unwrap();
            let m = crate::hair_motion::reference(&group, &part, &sk, &state, None).unwrap().goal_strength_multiplier;
            let own = (0.6 - 0.2 * k as f64 / 13.) * m * dense_chain_multiplier(14);
            assert!((rows[k][0] - (own + (HAIR_TAIL_PULL - own) * share)).abs() < 1e-12, "joint {}", k + 1);
        }
    }
    #[test]
    fn a_released_roots_travel_never_falls_under_the_held_roots_at_the_shortest_swing() {
        // A model a fifth of the size: the short-hair limit is 2.4 in, so
        // 0.03 × the limit (0.072 in) would leave 0.018 in at Swing range -1.
        let (mut sk, group, part) = chain_rig(Kind::Hair, 14, 28. / 13. / 5., DOWN);
        for p in &mut sk.positions { *p = p.map(|v| v / 5.); }
        let state = deadlock_skeleton::transforms::bind_state(&sk).unwrap();
        let reference = crate::hair_motion::reference(&group, &part, &sk, &state, None).unwrap();
        assert!((reference.short_hair_limit_inches - 2.4).abs() < 1e-9 && reference.goal_strength_multiplier < 1.);
        let travel = crate::hair_limits::plan(&group, &part, &sk, &state, &reference, true).unwrap().travel_radius_by_bone["strand1"];
        assert_eq!(travel, HELD_ROOT_TRAVEL / 0.25);
        let mut row: Maps = [1., 0., 1., 0., travel, 0., 1., 0.];
        tune(&mut row, &deadlock_project::customization::MotionTuning { swing: Some(-1.), ..Default::default() });
        assert!((row[4] - HELD_ROOT_TRAVEL).abs() < 1e-12, "{}", row[4]);
        // On a full-size model the share decides (0.36 in).
        let (sk, group, part) = chain_rig(Kind::Hair, 14, 28. / 13., DOWN);
        let state = deadlock_skeleton::transforms::bind_state(&sk).unwrap();
        let reference = crate::hair_motion::reference(&group, &part, &sk, &state, None).unwrap();
        assert_eq!(crate::hair_limits::plan(&group, &part, &sk, &state, &reference, true).unwrap().travel_radius_by_bone["strand1"], HAIR_TAIL_ROOT_TRAVEL * 12.);
    }
    #[test]
    fn short_hair_ears_hair_on_the_body_and_explicit_settings_ignore_a_clear_root() {
        let clear = |gap: f64| with_root_skin(scalp_with_skin(gap), 4.);
        // Short hair: 4.5 in and 11.2 in.
        for (joints, pitch) in [(4, 1.5), (9, 1.4)] {
            let (sk, group, part) = chain_rig(Kind::Hair, joints, pitch, DOWN);
            assert_eq!(run(&sk, &group, &part, None, Some(&clear(4.))).0, run(&sk, &group, &part, None, Some(&scalp())).0);
        }
        // Long hair lying on the body below its root.
        let (sk, group, part) = chain_rig(Kind::Hair, 14, 28. / 13., DOWN);
        for gap in [0.4, 1.] {
            assert_eq!(run(&sk, &group, &part, None, Some(&clear(gap))).0, run(&sk, &group, &part, None, Some(&scalp_with_skin(gap))).0);
        }
        // Soft and Stiff long hair.
        for choice in ["soft", "stiff"] {
            assert_eq!(run(&sk, &group, &part, Some(choice), Some(&clear(4.))).0, run(&sk, &group, &part, Some(choice), Some(&scalp())).0, "{choice}");
        }
        // A long ear.
        let (sk, group, mut part) = chain_rig(Kind::Ear, 9, 3.5, UP);
        part.shape_radii_inches = [3., 1.2, 0.8];
        assert_eq!(run(&sk, &group, &part, None, Some(&clear(4.))).0, run(&sk, &group, &part, None, Some(&scalp())).0);
    }
}

#[cfg(test)]
mod drag_and_skirt_pull_tests {
    use super::*;
    use crate::cloth_switches::{self, Switches};
    const KINDS: [Kind; 12] = [
        Kind::Hair, Kind::Streamer, Kind::Tail, Kind::Ear, Kind::Cloth, Kind::LongSkirt,
        Kind::Sheet, Kind::Accessory, Kind::Breast, Kind::Butt, Kind::Charm, Kind::Rigid,
    ];
    const CHOICES: [Option<&str>; 5] = [None, Some("automatic"), Some("balanced"), Some("stiff"), Some("soft")];
    /// Every kind, root or not, along the part, under every movement setting:
    /// the values with `on` and with every switch off.
    fn each(on: Switches, check: impl Fn(Kind, bool, f64, Option<&str>, Maps, Maps)) {
        for kind in KINDS {
            for root in [true, false] {
                for t in [0., 0.25, 0.5, 0.75, 1.] {
                    for choice in CHOICES {
                        let off = cloth_switches::with(Switches::OFF, || parameters(kind, t, root, 20., 0.5, choice).unwrap());
                        let with = cloth_switches::with(on, || parameters(kind, t, root, 20., 0.5, choice).unwrap());
                        check(kind, root, t, choice, off, with);
                    }
                }
            }
        }
    }
    #[test]
    fn the_pull_drag_falls_from_the_whole_drag_at_a_weak_pull_to_none_at_a_firm_one() {
        for goal in [0., 0.01, 0.06, 0.1, PULL_DRAG_WHOLE] {
            assert_eq!(pull_drag(goal), CLOTH_DRAG, "{goal}");
        }
        for goal in [PULL_DRAG_NONE, 0.35, 0.5, 0.75, 1.] {
            assert_eq!(pull_drag(goal), 0., "{goal}");
        }
        // A straight line between: half way, half the drag.
        let middle = (PULL_DRAG_WHOLE + PULL_DRAG_NONE) / 2.;
        assert!((pull_drag(middle) - CLOTH_DRAG / 2.).abs() < 1e-12);
        assert!((pull_drag(SKIRT_PULL_FLOOR) - CLOTH_DRAG * (PULL_DRAG_NONE - SKIRT_PULL_FLOOR) / (PULL_DRAG_NONE - PULL_DRAG_WHOLE)).abs() < 1e-12);
        let mut last = f64::INFINITY;
        for k in 0..=100 {
            let d = pull_drag(k as f64 / 100.);
            assert!(d <= last && (0. ..=CLOTH_DRAG).contains(&d), "{k}");
            last = d;
        }
        // A pull of 0.33 is a compiled attraction of about 0.1.
        assert!((PULL_DRAG_NONE * PULL_DRAG_NONE / (1. + PULL_DRAG_NONE * PULL_DRAG_NONE) - 0.098).abs() < 1e-3);
        assert_eq!(pull_drag_with(0.2, Some("balanced")), None);
        assert_eq!(pull_drag_with(0.2, None), Some(pull_drag(0.2)));
        assert_eq!(pull_drag_with(0.2, Some("soft")), Some(pull_drag(0.2)));
        assert!((pull_drag_with(0.2, Some("stiff")).unwrap() - pull_drag(0.2) - 0.05).abs() < 1e-12);
    }
    #[test]
    fn with_pull_drag_cloth_long_skirts_tails_and_accessories_have_the_drag_of_their_pull() {
        each(Switches { pull_drag: true, ..Switches::OFF }, |kind, root, t, choice, off, on| {
            let at = format!("{kind:?} root {root} t {t} {choice:?}");
            if !pull_drag_kind(kind) {
                assert_eq!(off, on, "{at}: every other kind keeps every value");
                return;
            }
            // Only the drag changes: the drag of the pull the joint has after
            // its movement setting, plus what Stiffer adds.
            assert_eq!([off[0], off[2], off[3], off[4], off[5], off[6], off[7]], [on[0], on[2], on[3], on[4], on[5], on[6], on[7]], "{at}");
            let expected = match choice.unwrap_or("automatic") {
                "automatic" | "soft" => pull_drag(on[0]),
                "stiff" => pull_drag(on[0]) + 0.05,
                _ => crate::secondary::profile("balanced").unwrap().drag,
            };
            assert!((on[1] - expected).abs() < 1e-12, "{at}: drag {}", on[1]);
            if choice.unwrap_or("automatic") == "automatic" {
                assert_eq!(off[1], CLOTH_DRAG, "{at}: the drag before");
                // Plain cloth, tails and accessories are pulled firmly here
                // (their dense-chain division comes later); a long skirt is
                // pulled weakly below its root.
                let firm = kind != Kind::LongSkirt || root;
                assert_eq!(on[1], if firm { 0. } else { CLOTH_DRAG }, "{at}");
            }
        });
        // With skirt_pull a long skirt's joints have the floor's pull, so part of the drag.
        let both = Switches { pull_drag: true, skirt_pull: true, ..Switches::OFF };
        let hem = cloth_switches::with(both, || parameters(Kind::LongSkirt, 1., false, 20., 0.5, None).unwrap());
        assert_eq!(hem[0], SKIRT_PULL_FLOOR);
        assert!((hem[1] - pull_drag(SKIRT_PULL_FLOOR)).abs() < 1e-12 && hem[1] > 0.06 && hem[1] < 0.07, "{}", hem[1]);
    }
    #[test]
    fn with_the_switches_off_the_values_are_as_before() {
        // The rules as they were before the cloth switches: every switch off.
        crate::cloth_switches::with(crate::cloth_switches::Switches::OFF, || {
            assert!(cloth_switches::SWITCHES.pull_drag && cloth_switches::SWITCHES.skirt_pull, "on in this version");
            for t in [0., 0.5, 1.] {
                for kind in [Kind::Cloth, Kind::LongSkirt, Kind::Tail, Kind::Accessory] {
                    for root in [true, false] {
                        assert_eq!(parameters(kind, t, root, 20., 0.5, None).unwrap()[1], 0.15, "{kind:?} {t} {root}");
                    }
                }
                assert_eq!(parameters(Kind::LongSkirt, t, false, 20., 0.5, None).unwrap()[0], 0.12 - 0.09 * t);
                assert_eq!(parameters(Kind::LongSkirt, t, true, 20., 0.5, None).unwrap()[0], 1.);
            }
        })
    }
    /// The chains of the test below under the shipped cloth rules: authored,
    /// and every value is a number inside its range (pull and drag 0 to 1,
    /// gravity and travel not below 0). No preview prediction: the fixture is a
    /// skeleton and its maps, no set-up model.
    #[test]
    fn a_long_dense_chain_stays_inside_the_limits_under_the_shipped_cloth_rules() {
        use super::hair_ear_tests::{chain_rig, run};
        for (joints, choice) in [(16, None), (16, Some("soft")), (16, Some("stiff")), (16, Some("balanced")), (4, None)] {
            let (sk, group, part) = chain_rig(Kind::Accessory, joints, 2., [0., 0., -1.]);
            let (maps, ..) = cloth_switches::with(cloth_switches::SWITCHES, || run(&sk, &group, &part, choice, None));
            assert!(!maps.is_empty());
            for m in maps {
                assert!(m.iter().all(|v| v.is_finite()) && (0. ..=1.).contains(&m[0]) && (0. ..=1.).contains(&m[1]) && m[3] >= 0. && m[4] >= 0., "{joints} {choice:?} {m:?}");
            }
        }
    }
    #[test]
    fn with_pull_drag_a_long_dense_chain_has_the_drag_of_its_divided_pull_with_the_other_cloth_rules_off() {
        use super::hair_ear_tests::{chain_rig, run};
        // A 16-joint accessory chain: its pull is divided over the joints
        // (`dense_chain_multiplier`), so it ends weak and keeps drag; a short
        // one keeps the accessory's firm pull and has none.
        for (joints, choice) in [(16, None), (16, Some("soft")), (16, Some("stiff")), (16, Some("balanced")), (4, None)] {
            let (sk, group, part) = chain_rig(Kind::Accessory, joints, 2., [0., 0., -1.]);
            let (off, ..) = cloth_switches::with(Switches::OFF, || run(&sk, &group, &part, choice, None));
            let (on, ..) = cloth_switches::with(Switches { pull_drag: true, ..Switches::OFF }, || run(&sk, &group, &part, choice, None));
            assert_eq!(off.len(), on.len());
            let mut weak = 0;
            for (a, b) in off.iter().zip(&on) {
                let at = format!("{joints} {choice:?} {a:?} {b:?}");
                assert_eq!([a[0], a[2], a[3], a[4], a[5], a[6], a[7]], [b[0], b[2], b[3], b[4], b[5], b[6], b[7]], "{at}");
                if a[3] == 0. {
                    assert_eq!(a, b, "{at}: the fixed ring");
                    continue;
                }
                let expected = pull_drag_with(b[0], choice).unwrap_or(a[1]);
                assert!((b[1] - expected).abs() < 1e-12, "{at}");
                weak += usize::from(b[0] < PULL_DRAG_NONE);
            }
            if choice.is_none() {
                assert_eq!(weak > 0, joints == 16, "{joints}: {weak} weak points");
            }
        }
        // Automatic, the divided pull of the lower joints is under the whole-drag line.
        let (sk, group, part) = chain_rig(Kind::Accessory, 16, 2., [0., 0., -1.]);
        let (on, ..) = cloth_switches::with(Switches { pull_drag: true, ..Switches::OFF }, || run(&sk, &group, &part, None, None));
        assert!(on.iter().any(|row| row[0] < 1. && row[1] == CLOTH_DRAG));
    }
    #[test]
    fn with_pull_drag_fine_tune_damping_still_adds_drag() {
        let maps = cloth_switches::with(Switches { pull_drag: true, ..Switches::OFF }, || parameters(Kind::Cloth, 0.5, false, 20., 0.5, None).unwrap());
        assert_eq!(maps[1], 0.);
        let mut more = maps;
        tune(&mut more, &deadlock_project::customization::MotionTuning { damping: Some(1.), ..Default::default() });
        assert!((more[1] - 0.5).abs() < 1e-12, "{}", more[1]);
        let mut half = maps;
        tune(&mut half, &deadlock_project::customization::MotionTuning { damping: Some(0.5), ..Default::default() });
        assert!((half[1] - 0.25).abs() < 1e-12, "{}", half[1]);
    }
    #[test]
    fn with_skirt_pull_a_long_skirt_keeps_a_pull_of_at_least_the_floor() {
        each(Switches { skirt_pull: true, ..Switches::OFF }, |kind, root, t, choice, off, on| {
            let at = format!("{kind:?} root {root} t {t} {choice:?}");
            if kind != Kind::LongSkirt || root {
                assert_eq!(off, on, "{at}: other kinds and the skirt's root keep every value");
                return;
            }
            assert_eq!(off[1..], on[1..], "{at}: only the pull changes");
            // The floor lies above the whole long-skirt pull (0.12 to 0.03), so
            // every joint below the root has it; the movement setting acts on top.
            let expected = match choice.unwrap_or("automatic") {
                "automatic" => SKIRT_PULL_FLOOR,
                "stiff" => SKIRT_PULL_FLOOR + 0.25,
                "soft" => SKIRT_PULL_FLOOR * 0.7,
                // Balanced replaces the pull with its own profile.
                _ => off[0],
            };
            assert!((on[0] - expected).abs() < 1e-12, "{at}: pull {}", on[0]);
        });
        // At the hem the compiled attraction goes from about 0.001 to about 0.06.
        let attraction = |g: f64| g * g / (1. + g * g);
        let hem = |on: bool| cloth_switches::with(Switches { skirt_pull: on, ..Switches::OFF }, || parameters(Kind::LongSkirt, 1., false, 20., 0.5, None).unwrap()[0]);
        assert!(attraction(hem(false)) < 0.001);
        assert!((attraction(hem(true)) - 0.0588).abs() < 1e-3, "{}", attraction(hem(true)));
    }
}
