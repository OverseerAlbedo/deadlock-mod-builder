//! Two rules for a long cloak, and what this version does with them. In
//! [`SWITCHES`] both are on; with a rule off every detection, plan and
//! prepared output is what it was without it.
//!
//! - The chest gate (`deadlock-cloth-authoring long_skirt.rs`): a group anchored
//!   on a body bone that carries the arms (on the head-to-pelvis chain, below
//!   the neck) may start up to its anchor's height plus [`CHEST_GATE_MARGIN`]
//!   torso lengths and still be a long skirt, so a cloak hanging from the chest
//!   far below the hips gets a long skirt's values instead of plain cloth's;
//!   such a panel always gets a flared panel's travel.
//! - The chest anchor (the moving-part detectors, `secondary_bones.rs`,
//!   `secondary_bones.py` and `src/preparation/secondary-bones.ts`): a group
//!   whose root lies in the upper half of the upper arm, hangs within
//!   [`CHEST_HANG_DEGREES`] of straight down and reaches below that side's hand
//!   is carried by the chest instead of the arm; at preparation its rest keeps
//!   the model's own hanging direction (the chest's turn, with its root where
//!   the arm's fit puts it), so lowering the arms does not swing it across the
//!   body. The constant is mirrored in Python and TypeScript (`CHEST_ANCHOR`).
use crate::algorithms::Bone;
use std::collections::BTreeMap;

/// What this version does with the two rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Switches {
    /// The chest gate of the long-skirt rule.
    pub chest_gate: bool,
    /// The chest anchor of the moving-part detectors, with its rest turn.
    pub chest_anchor: bool,
}
impl Switches {
    pub const ALL: Switches = Switches { chest_gate: true, chest_anchor: true };
}
/// The switches of the app. Keep `chest_anchor` equal to `CHEST_ANCHOR` in
/// secondary_bones.py and src/preparation/secondary-bones.ts.
pub const SWITCHES: Switches = Switches { chest_gate: true, chest_anchor: true };
#[cfg(feature = "cloak-test-switches")]
static TEST_SWITCHES: std::sync::Mutex<Option<Switches>> = std::sync::Mutex::new(None);
/// Other switches for an end-to-end test only (feature `cloak-test-switches`,
/// never enabled by the app's own build).
#[cfg(feature = "cloak-test-switches")]
pub fn open_for_test(switches: Option<Switches>) {
    *TEST_SWITCHES.lock().unwrap_or_else(|e| e.into_inner()) = switches;
}
/// The switches in force: `SWITCHES` (or a test's own, see `open_for_test`).
pub fn switches() -> Switches {
    #[cfg(feature = "cloak-test-switches")]
    if let Some(test) = *TEST_SWITCHES.lock().unwrap_or_else(|e| e.into_inner()) {
        return test;
    }
    SWITCHES
}

/// Torso lengths above its anchor a chest-carried long skirt may start.
pub const CHEST_GATE_MARGIN: f64 = 0.1;
/// A group carried by the chest hangs within this many degrees of straight
/// down (root to its lowest weighted joint)...
pub const CHEST_HANG_DEGREES: f64 = 30.;
/// ...from a root that lies within this share of the upper arm, measured from
/// the shoulder joint toward the elbow.
pub const CHEST_SHOULDER_SHARE: f64 = 0.5;

/// The chest's source and hero bones when the group rooted at `root`, found
/// under the upper arm of `role`, is carried by the chest instead: its root
/// lies in the upper half of the upper arm, it hangs within
/// [`CHEST_HANG_DEGREES`] of straight down (the model's z axis) and its lowest
/// weighted joint (`used`) is below that side's hand. `None` keeps the arm.
pub fn chest_carrier<'a>(
    role: &str, root: &str, used: &[String], names: &BTreeMap<&str, &Bone>,
    source_roles: &'a BTreeMap<String, String>, target_roles: &'a BTreeMap<String, String>,
) -> Option<(&'a String, &'a String)> {
    let side = role.strip_prefix("upperarm_")?;
    let p = |n: &str| names.get(n).map(|b| b.position);
    let r = p(root)?;
    let shoulder = p(source_roles.get(&format!("upperarm_{side}"))?)?;
    let elbow = p(source_roles.get(&format!("forearm_{side}"))?)?;
    let hand = p(source_roles.get(&format!("hand_{side}"))?)?;
    let low = used.iter().filter_map(|n| p(n)).min_by(|a, b| a[2].total_cmp(&b[2])).unwrap_or(r);
    let d = [low[0] - r[0], low[1] - r[1], low[2] - r[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let down = if l > 1e-9 { (-d[2] / l).clamp(-1., 1.).acos().to_degrees() } else { 180. };
    let a = [elbow[0] - shoulder[0], elbow[1] - shoulder[1], elbow[2] - shoulder[2]];
    let along = ((r[0] - shoulder[0]) * a[0] + (r[1] - shoulder[1]) * a[1] + (r[2] - shoulder[2]) * a[2])
        / (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).max(1e-12);
    if !(down <= CHEST_HANG_DEGREES && low[2] < hand[2] && along < CHEST_SHOULDER_SHARE) { return None; }
    let chest = source_roles.get("chest").filter(|n| !n.is_empty())?;
    let target = target_roles.get("chest").filter(|n| !n.is_empty())?;
    Some((chest, target))
}
