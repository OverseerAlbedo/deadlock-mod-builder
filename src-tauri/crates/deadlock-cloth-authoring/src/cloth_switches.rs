//! Twenty-three cloth rules of the automatic motion, each behind its own switch, all
//! ON in this version; each changes what a build writes. With every switch off
//! each plan, proxy and collider is made exactly as before them. A switch added
//! later starts off: [`SWITCHES`] names each one.
//!
//! - `cloth_travel`: plain cloth (`Kind::Cloth`) gets a travel limit growing
//!   along the part and tethers, as long tails and streamers have
//!   (`secondary::cloth_travel`); without them its columns swing freely, and
//!   the jump's first frame flings them.
//! - `column_seams`: neighbouring cloth columns whose mesh joins them get
//!   links between them after compile (`fabric_cohesion::column_seams`), as
//!   a long skirt's panels have.
//! - `arm_cap`: an arm collider is no thicker than `ARM_RADIUS_SHARE` of its
//!   bone's length (`body_colliders`), so the skin of wide sleeves does not
//!   swell it.
//! - `arm_spans`: an arm collider that cannot clear the moving points of a
//!   piece hung on the arm over its whole bone (the piece's root joint, or a
//!   joint of it, on the arm's bone line puts its ring of points inside the
//!   arm) keeps the part of the bone it can clear (`body_colliders`), instead
//!   of being left out.
//! - `scaled_no_length`: a joint has no length below a share of the model's
//!   size (`secondary::no_length`), not only below a fixed distance, so float
//!   noise far from the origin does not make a joint of it.
//! - `hanging_pieces`: a long piece of plain cloth, or an unnamed piece, that
//!   hangs (`secondary::hanging_reach`), and a piece hung on an arm that
//!   hangs straight down (`secondary::hanging_straight`), moves as a hanging
//!   piece (`secondary::hang_loose`): a pose pull that fades toward its hem
//!   (on an arm the arm strip's, on the torso at least a floor), drag,
//!   tethers, and a travel limit that grows with the distance from its root
//!   (on the torso capped by the body). With the plain cloth and accessory
//!   values such a piece holds its modelled pose and barely swings. A piece
//!   that `column_seams` ties to cloth that does not hang keeps its values
//!   (`secondary::seam_held`): loosened, it would tear the seams to its firm
//!   neighbours.
//! - `pull_drag`: the drag of plain cloth, long skirts, tails and accessories
//!   follows each joint's pose pull (`secondary_auto::pull_drag`): none where
//!   the pull alone settles the cloth quickly, the old 0.15 where the pull is
//!   weak, a straight line between. The solver damps against world speed, so
//!   in a long fall drag acts as air resistance growing with the speed and
//!   lifts a hem above its place; firmly pulled cloth (as every cloth point of
//!   the game's own heroes) needs none, while a weakly pulled piece without
//!   drag swings on for many seconds. Fine-tune's Damping and a part's
//!   movement setting still add drag. A hanging piece (`hanging_pieces`) keeps
//!   its own drag.
//! - `skirt_pull`: every joint of a long skirt below its root keeps a pose
//!   pull of at least `secondary_auto::SKIRT_PULL_FLOOR` (a compiled
//!   attraction of about 0.06). The long-skirt pull falls from 0.12 below the
//!   waist to 0.03 at the hem, which hardly draws a hem back to its place: it
//!   rises in a fall and the rows above it fold.
//! - `torso_collider`: two capsules along the back (`body_colliders`
//!   `torso_colliders`) and a third hip capsule lower on the butt
//!   (`LOWER_HIP_LEVEL`), so a coat hung from the chest cannot pass through
//!   the back and the butt. It acts on every model with automatic motion, so
//!   it has its own switch.
//! - `seamed_tails`: a hanging piece that `column_seams` holds
//!   (`secondary::seam_held`) swings below its seamed rows when that tail is
//!   long (`secondary::seamed_tail`): a pose pull falling from 0.65 to 0.30
//!   at the hem with the drag of that pull. Held whole, such a tail barely
//!   moved on a run. Only with `hanging_pieces` and `column_seams` on.
//! - `hanging_bends`: each column of a piece hung on an arm that hangs, and
//!   that no seam holds, gets bend limits and tethers after compile as a
//!   streamer has (`secondary::hanging_columns`, `sheet_stability`), also
//!   when the piece branches; with `hanging_pieces` its pull stays at least
//!   `secondary::HANG_ARM_BEND_FLOOR`. Such thin sheets and sleeves folded
//!   over on themselves when the arm swung, and trailed up in a fall.
//! - `deep_hips`: the hip capsules reach the skin's full depth at their own
//!   height, not half the butt's depth, and one more lies halfway down the
//!   thigh (`body_colliders` `DEEP_HIP_LEVEL`), last of all, so a coat
//!   hung from the chest stays off the butt. It acts on every model with
//!   automatic motion, so it has its own switch.
//!
//! The next five build the points of the pieces the rules above single out as
//! the game's own heroes build theirs (`secondary::hero_recipe`): the moving
//! points of a hanging piece on an arm or the torso (`hanging_pieces`) and of
//! a seam-held piece's tail (`seamed_tails`). No other point of any model
//! changes; without those switches they change nothing.
//! - `split_pull`: the force pull falls far below the position pull toward the
//!   hem (a `cloth_goal_damping` map; `secondary::split_pull`), on an arm as a
//!   hero's sleeves (position 0.52 to 0.06, force 0.51 to 0.006), on the torso
//!   and a tail as a hero's scarf (position 0.22 to 0.047, force 0.216 to
//!   0.008). With one pull for both, a weakly held hem is also weakly sprung
//!   and a firmly held one stiff. It replaces the arm
//!   pieces' pull floor of `hanging_bends`.
//! - `hero_damping`: no drag (point damping 0), as every hero's cloth point.
//! - `point_radius`: a collision radius per point (a `cloth_collision_radius`
//!   map, in inches): an arm piece 0.5, a torso piece 1.0, a tail 1.5, never
//!   more than the point's room to the body's capsules at rest
//!   (`body_colliders::fit_radii`), so no point starts inside one and the
//!   capsules stay as they are.
//! - `point_friction`: friction 0.1 against the capsules (a `cloth_friction` map).
//! - `strip_gravity`: three times the gravity on an arm piece and a tail, the
//!   long strips that hang; a torso piece (a coat's panels) keeps its own.
//! - `middle_recipe`: the pull, drag and gravity of the five above go only
//!   part of the way (`secondary::MIDDLE_SHARE`, half) from the values the
//!   hanging rules give a point to the heroes' (`secondary::hero_recipe`):
//!   the compiled position and force pulls halfway, the drag halfway to none,
//!   twice the gravity where the recipe gives three times; the radius and the
//!   friction stay whole. With the whole recipe such pieces swung too loosely
//!   and folded over themselves; with the hanging rules alone they stood
//!   stiff. Alone it changes nothing.
//! - `arm_seams`: on a model with a long skirt, `column_seams` still joins
//!   the columns of pieces hung on an arm that hang
//!   (`secondary::hanging_pieces`), only to each other
//!   (`fabric_cohesion::arm_column_seams`); the long skirt keeps its own seams
//!   and no other cloth gets any. Without a long skirt `column_seams` joins
//!   them already. Only with `column_seams` on.
//!
//! The last two change only how the game turns the joints of the hanging
//! pieces (`secondary::hanging_pieces`), never how their points move. Each
//! joint of such a piece took its turn from its own ring of three points a
//! fraction of an inch wide, and nothing stops that ring rolling about its
//! column: the joint twisted, the mesh on it twisted, flipped and folded.
//! - `sheet_roll`: a joint of a hanging piece that a column seam joins to the
//!   column beside it, also of a hanging piece (the sheets on a model's arms
//!   that `arm_seams` joins, any other joined hanging sheet), takes its turn
//!   from the columns beside it as a long skirt's joints do
//!   (`secondary::roll_frames`, `sheet_frames`): its length along its column,
//!   its width to the joints the seams join it to. A joint where that width
//!   runs too nearly along its length on the compiled model keeps its own
//!   turn, named in the build's record; it never stops a build. A long
//!   skirt's own joints keep theirs.
//! - `strip_roll`: each column of a hanging piece that no frame holds (a
//!   sleeve, a single strip, a drape; with `sheet_roll` off also the columns
//!   of a joined sheet), and the joints of a hair part that no twist protection
//!   holds yet (the short side pieces of a strand), keep their swing from the
//!   cloth but take their roll from the body bone they hang from, as a
//!   streamer's and a hair strand's twist protection does
//!   (`secondary::roll_chains`, `roll_lock`). A column with no well-placed
//!   reference on that bone keeps its own turn; it never stops a build.
//!
//! - `roll_everywhere`: every other piece built of columns that moves
//!   (a short skirt panel, a cape panel that hangs at a slant or round the
//!   arm, a ground-length strip whose root joint carries no mesh, a chain
//!   lying along the body, a collar piece; not ears, breasts, butts, charms or
//!   rigid pieces) gets the same on its joints that nothing holds yet
//!   (`secondary::roll_everywhere`): a frame where a column seam joins a
//!   joint to the column beside it, a chain from the body bone it hangs from
//!   elsewhere. The hanging rules pick only long pieces that hang, and only
//!   columns whose root joint carries mesh, so the rest of a model's cloth
//!   kept rolling on its rings. The frames and chains of the two switches
//!   above stay as they are; a long skirt's own frames keep their joints.
//!   It does not need them: it takes every such piece, the hanging pieces and
//!   hair included, so with `sheet_roll` or `strip_roll` off it also gives
//!   the joints those would have held their frames and chains (its frames
//!   need `column_seams`, as `sheet_roll`'s do).
//!
//! None of the three gives a frame or a chain to a joint the upper-garment
//! rule restrains: that restraint needs the joint's own fit.
//!
//! - `shoulder_still`: a short, solid piece standing out from a shoulder or
//!   an upper arm that nothing names and that does not hang (a spike, a
//!   crystal, a plate; `parts::shoulder_piece`) is typed Rigid
//!   (`parts::still_shoulder_pieces`): it gets no simulated points and its
//!   joints follow the bone it hangs from, so it turns with the arm and
//!   never swings, rolls or bounces on its own. A part the user typed keeps
//!   its type; it never leaves a model with nothing moving.

/// The cloth switches (see the module).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switches {
    pub cloth_travel: bool,
    pub column_seams: bool,
    pub arm_cap: bool,
    pub arm_spans: bool,
    pub scaled_no_length: bool,
    pub hanging_pieces: bool,
    pub pull_drag: bool,
    pub skirt_pull: bool,
    pub torso_collider: bool,
    pub seamed_tails: bool,
    pub hanging_bends: bool,
    pub deep_hips: bool,
    pub split_pull: bool,
    pub hero_damping: bool,
    pub point_radius: bool,
    pub point_friction: bool,
    pub strip_gravity: bool,
    pub middle_recipe: bool,
    pub arm_seams: bool,
    pub sheet_roll: bool,
    pub strip_roll: bool,
    pub shoulder_still: bool,
    pub roll_everywhere: bool,
}
impl Switches {
    pub const OFF: Switches = Switches { cloth_travel: false, column_seams: false, arm_cap: false, arm_spans: false, scaled_no_length: false, hanging_pieces: false, pull_drag: false, skirt_pull: false, torso_collider: false, seamed_tails: false, hanging_bends: false, deep_hips: false, split_pull: false, hero_damping: false, point_radius: false, point_friction: false, strip_gravity: false, middle_recipe: false, arm_seams: false, sheet_roll: false, strip_roll: false, shoulder_still: false, roll_everywhere: false };
    pub const ALL: Switches = Switches { cloth_travel: true, column_seams: true, arm_cap: true, arm_spans: true, scaled_no_length: true, hanging_pieces: true, pull_drag: true, skirt_pull: true, torso_collider: true, seamed_tails: true, hanging_bends: true, deep_hips: true, split_pull: true, hero_damping: true, point_radius: true, point_friction: true, strip_gravity: true, middle_recipe: true, arm_seams: true, sheet_roll: true, strip_roll: true, shoulder_still: true, roll_everywhere: true };
}
/// The switches of the app: all twenty-three on, each named, so that a switch
/// added later does not come on with them.
pub const SWITCHES: Switches = Switches { cloth_travel: true, column_seams: true, arm_cap: true, arm_spans: true, scaled_no_length: true, hanging_pieces: true, pull_drag: true, skirt_pull: true, torso_collider: true, seamed_tails: true, hanging_bends: true, deep_hips: true, split_pull: true, hero_damping: true, point_radius: true, point_friction: true, strip_gravity: true, middle_recipe: true, arm_seams: true, sheet_roll: true, strip_roll: true, shoulder_still: true, roll_everywhere: true };
#[cfg(any(test, feature = "cloth-test-switches"))]
thread_local! {
    static UNIT_SWITCHES: std::cell::Cell<Option<Switches>> = const { std::cell::Cell::new(None) };
}
/// The switches in force: [`SWITCHES`] (or a test's own, see [`with`]).
pub fn switches() -> Switches {
    #[cfg(any(test, feature = "cloth-test-switches"))]
    if let Some(unit) = UNIT_SWITCHES.with(|s| s.get()) {
        return unit;
    }
    SWITCHES
}
/// `f` with a test's own switches on this thread, then the ones in force
/// before it (so one `with` may hold another). Unit tests, and tests built with
/// the feature `cloth-test-switches` (never in the app's own build; enabled
/// through the app crate's dev-dependencies by way of `deadlock-pipeline`).
#[cfg(any(test, feature = "cloth-test-switches"))]
pub fn with<T>(on: Switches, f: impl FnOnce() -> T) -> T {
    let before = UNIT_SWITCHES.with(|s| s.replace(Some(on)));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    UNIT_SWITCHES.with(|s| s.set(before));
    result.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_cloth_switch_is_on_in_this_version() {
        assert_eq!(SWITCHES, Switches::ALL);
        assert_eq!(switches(), Switches::ALL);
        assert_eq!(with(Switches::OFF, switches), Switches::OFF);
        assert_eq!(switches(), Switches::ALL);
        // One inside another: the outer one's come back.
        let cloth_travel = Switches { cloth_travel: true, ..Switches::OFF };
        assert_eq!(with(Switches::OFF, || (with(cloth_travel, switches), switches())), (cloth_travel, Switches::OFF));
        assert_eq!(switches(), Switches::ALL);
    }
}
