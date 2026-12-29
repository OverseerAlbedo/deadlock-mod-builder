//! Per-source joint-frame proxies. Never edits rendered geometry or FE arrays.
use crate::{
    hash, invalid,
    motion::{self, MotionProfile},
    surface::{self, Editable},
    surface_geometry::{norm, sub, Surface},
    Result,
};
use deadlock_core::CancellationToken;
use deadlock_dmx::Dmx;
use deadlock_preparation::secondary_bones::{MAX_KEPT_BONES, MAX_KEPT_GROUPS};
use deadlock_project::Project;
use deadlock_project::customization::{is_reference_preset, REFERENCE_PRESET, TUNED_HAZE_PRESET};
use deadlock_skeleton::{extensions::SourceBinding, transforms};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const POLICY: &str = "automatic-part-motion-v9";
/// The source model the reference presets were made for (its prepared DMX's hash).
pub const REFERENCE_SOURCE_SHA256: &str = "5aea8de41d4e403c4b356527048ac81da240822785f0856ac826d706e3d47484";
/// The Tuned Haze conversion preset's proxy (`reference_assets::R2_PROXY`).
pub const TUNED_HAZE_PROXY_SHA256: &str = "1eebba6483d63387a060fd35331e90868397a835356a3ab8a77c65ac25e9c8b2";
/// The Reference hair and cloth preset's proxy (`reference_assets::REFERENCE_PROXY`).
pub const REFERENCE_PROXY_SHA256: &str =
    "8ef0c2fc7e3ae155d0fa8709a5d452953ff5ea2c494418cfb93963176316ce07";
const PREFIX: &str = "dmb_secondary_";
/// A body attachment on an arm (upper arm, forearm or hand) of the hero
/// skeleton `sk`, or on the twin of one that the model's own arms add
/// (`deadlock_preparation::own_arms`). A hero whose arm bones carry other
/// names (behind one word) is read by its body roles (`own_arms::arm_names`).
pub(crate) fn arm_anchor(anchor: &str, sk: &deadlock_skeleton::Skeleton) -> bool {
    let anchor = anchor.strip_prefix(deadlock_preparation::own_arms::PREFIX).unwrap_or(anchor);
    ["arm_upper_", "arm_lower_", "hand_"].iter().any(|p| anchor.starts_with(p))
        || deadlock_preparation::own_arms::arm_names(sk).iter().any(|(name, bone)| bone != name && (anchor == bone || anchor.starts_with(&format!("{bone}_"))))
}
/// The twins of the model's own arms (`deadlock_preparation::own_arms`) of the
/// project's prepared model, by name: the added bones kept moving parts on an
/// arm hang from. Empty when it was prepared without them.
pub fn own_arm_twins(p: &Project) -> Result<BTreeSet<String>> {
    Ok(deadlock_preparation::service::own_arms_plan(p)
        .map_err(|e| invalid(e.to_string()))?
        .map(|plan| plan.twins.into_iter().map(|t| t.twin).collect())
        .unwrap_or_default())
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Group {
    pub source_root: String,
    pub root: String,
    pub anchor: String,
    pub bones: Vec<String>,
    pub weighted_bones: Vec<String>,
}
impl Group {
    /// The skeleton bone joint `i` of this group hangs from: its parent, or,
    /// past bones left out of the part (`reviewed_groups_leaving`), the
    /// nearest joint of the group above it. The root hangs from its parent (the
    /// anchor). With nothing left out it is always the parent.
    pub fn joint_parent(&self, sk: &deadlock_skeleton::Skeleton, i: usize) -> usize {
        let mut at = sk.parents[i];
        if sk.names[i] != self.root {
            while at >= 0 && !self.bones.contains(&sk.names[at as usize]) {
                at = sk.parents[at as usize];
            }
        }
        at as usize
    }
}
#[derive(Debug, Serialize)]
pub struct HairLengthAdjustment {
    pub root: String,
    pub strand_length_inches: f64,
    pub short_hair_limit_inches: f64,
    pub goal_strength_multiplier: f64,
    pub scale_reference: String,
}
#[derive(Debug, Serialize)]
pub struct HairMotion {
    pub policy: String,
    pub shared_profile_groups: Vec<String>,
    pub custom_profile_groups: Vec<String>,
    pub review_groups: Vec<String>,
    pub length_adjusted_groups: Vec<HairLengthAdjustment>,
    pub jump_protected_groups: Vec<crate::hair_limits::JumpProtection>,
}
/// One moving bone as the movement preview simulates it (automatic preset only).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PreviewNode {
    pub bone: String,
    /// The part's root bone and type (hair, tail, breast ...).
    pub root: String,
    pub kind: crate::parts::Kind,
    pub goal: f64,
    pub drag: f64,
    pub gravity: f64,
    /// Travel limit in inches; 0 swings freely.
    pub travel: f64,
    /// A hard maximum of the travel limit after Fine-tune (a breast whose
    /// partner hangs from the same anchor, `secondary_auto::cap_travel`; an
    /// a held root or a held hair strand's upper joints, `secondary_auto::TravelCap`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_travel: Option<f64>,
}
#[derive(Debug, Serialize)]
pub struct Setup {
    pub policy: String,
    pub preset: String,
    pub source_sha256: String,
    pub proxy_sha256: String,
    pub groups: Vec<Group>,
    pub profiles: BTreeMap<String, String>,
    pub parts: Vec<crate::parts::Part>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hair_motion: Option<HairMotion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub long_skirt: Option<crate::long_skirt::Plan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<crate::attachments::Report>,
    pub roll_lock_chains: Vec<deadlock_cloth::generated::roll_lock::Chain>,
    pub reused_accepted_reference: bool,
    pub proxy_positions: usize,
    pub dynamic_positions: usize,
    pub render_source_modified: bool,
    pub body_collisions_authored: bool,
    /// Thigh and shin colliders sized to the character (automatic motion only),
    /// written as `ClothShapeCapsule` nodes next to the proxy.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub body_colliders: Vec<crate::proxy_source::ColliderProposal>,
    /// Parts set to stay still (Rigid) in automatic motion: they get no
    /// simulated points and their bones simply follow the body, so they cannot
    /// bounce (the compiler turns a full pose pull into a spring, never a lock).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub still_roots: Vec<String>,
    /// Streamer chains (weighted joints, root first) that get bend limits
    /// after compile, so a long streamer cannot fold onto itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strand_bends: Vec<Vec<String>>,
    /// Weighted bones of neighbouring plain cloth columns whose mesh joins them
    /// (`fabric_cohesion::column_seams`, behind `cloth_switches` column_seams,
    /// on in this version): after compile their separation is bounded as a
    /// long skirt's seams are (`fabric_stability`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub column_seams: Vec<[String; 2]>,
    /// Frames of the joints of hanging sheets that column seams join
    /// (`roll_frames`, behind `cloth_switches` sheet_roll, on in this
    /// version): after compile each takes its turn from the columns beside it
    /// (`fabric_stability`, as seamed frames that never refuse the model).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roll_frames: Vec<deadlock_cloth::generated::sheet_frames::Frame>,
    /// Names of the replaced hero's own cloth vertex maps (from the game's
    /// compiled model). The proxy carries an empty map of each name, so the
    /// hero's animation events that stiffen cloth by name find nothing to
    /// stiffen (automatic motion only; see `secondary_auto::write_maps`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hero_vertex_sets: Vec<String>,
    /// Motion values of each moving bone before Fine-tune (pose pull, drag,
    /// gravity, travel), for the movement preview, which applies the tuning live.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preview_nodes: Vec<PreviewNode>,
    pub replaces_original_cloth_solver: bool,
    pub native_compiled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset_fit: Option<crate::reference_fit::FitReceipt>,
    #[serde(skip)]
    pub proxy: Vec<u8>,
    /// Each proxy point's motion values before Fine-tune and the caps applied
    /// after it, for the movement preview's cloth packet (`preview_cloth`).
    /// Never serialized: the setup's JSON is hashed for build freshness.
    #[serde(skip)]
    pub preview_points: Vec<crate::preview_cloth::PointMotion>,
    /// Each moving bone's travel before the body shortened it (a long skirt's
    /// fabric-to-body gap, a dense strand's clearance), only where it did: the
    /// Fine-tune page says when such a limit, not the pull, holds a part type.
    /// Never serialized: the setup's JSON is hashed for build freshness.
    #[serde(skip)]
    pub travel_before_body: BTreeMap<String, f64>,
    /// Bones left out on the Moving parts tab that are no longer in their part
    /// (part and bone), ignored; Analyze notes them (`left_out_bones_note`).
    /// Never serialized: the setup's JSON is hashed for build freshness.
    #[serde(skip)]
    pub left_out_missing: Vec<(String, String)>,
    /// Bones inside a part that sit on the joint above them and are carried by
    /// it (part and bone, `Reviewed::without_length`); Analyze notes them
    /// (`carried_note`). Never serialized: the setup's JSON is hashed for
    /// build freshness.
    #[serde(skip)]
    pub carried_without_length: Vec<(String, String)>,
}
impl Setup {
    /// The groups the cloth solver moves: every group except the parts set to
    /// stay still.
    pub fn simulated_groups(&self) -> impl Iterator<Item = &Group> {
        self.groups.iter().filter(|g| !self.still_roots.contains(&g.source_root))
    }
    pub fn fabric_stability(&self) -> deadlock_cloth::generated::sheet_stability::Plan {
        let mut plan=self.long_skirt.as_ref().map(|p|p.stability.clone()).unwrap_or_default();
        if let Some(attachments)=&self.attachments {plan.attachments=attachments.plan.clone();}
        plan.strands=self.strand_bends.clone();
        // Seams between plain cloth columns (empty with their switch off).
        if !self.column_seams.is_empty() {
            let mut bones:BTreeSet<String>=plan.bones.drain(..).collect();
            bones.extend(self.column_seams.iter().flatten().cloned());
            plan.bones=bones.into_iter().collect();
            plan.seams.extend(self.column_seams.iter().cloned());
            for pair in &mut plan.seams {pair.sort();}
            plan.seams.sort();plan.seams.dedup();
        }
        // Hanging sheets turned by the columns beside them (empty with
        // `cloth_switches` sheet_roll off).
        plan.seamed_frames=self.roll_frames.clone();
        plan
    }
    pub fn requires_animation_limits(&self) -> bool {
        self.preset == REFERENCE_PRESET || self.reused_accepted_reference
            || self.roll_lock_chains.iter().any(|c| !c.per_joint_reference)
            || self.hair_motion.as_ref().is_some_and(|h| !h.jump_protected_groups.is_empty())
            || self.long_skirt.is_some()
    }
}
pub fn active(p: &Project) -> bool {
    p.customization.active()
        && p.customization
            .secondary_motion
            .as_ref()
            .is_some_and(|v| v.enabled == Some(true))
}
pub fn profile(name: &str) -> Result<MotionProfile> {
    let (goal_at_anchor, goal_at_hem, drag) = match name {
        "balanced" => (0.65, 0.35, 0.15),
        "stiff" => (0.88, 0.65, 0.20),
        "soft" => (0.58, 0.27, 0.12),
        _ => {
            return Err(invalid(
                "Choose balanced, stiff or soft secondary movement.",
            ))
        }
    };
    Ok(MotionProfile {
        goal_at_anchor,
        goal_at_hem,
        drag,
        antishrink: 1.,
    })
}
/// A bone this close to its parent (model units) has no length to swing on.
const NO_LENGTH: f64 = 1e-5;
/// With `cloth_switches::Switches::scaled_no_length`: a bone closer to its parent
/// than this share of the model's size (its farthest joint from the origin)
/// has no length either. A position far from the origin carries float noise of
/// about a ten-millionth of its distance in each joint's place, so two joints
/// in one place on an 86-inch-tall model can come out 1e-5 apart or more and
/// count as a joint: a hair lock's last joint was made a joint of its own,
/// with a ring of almost no size.
pub(crate) const NO_LENGTH_SHARE: f64 = 1e-6;
/// The distance at or below which a bone has no length on the skeleton whose
/// joints are at `places` (model space): [`NO_LENGTH`], or with `scaled`
/// [`NO_LENGTH_SHARE`] of the farthest joint's distance from the origin where
/// that is more.
pub(crate) fn no_length(places: impl IntoIterator<Item = [f64; 3]>, scaled: bool) -> f64 {
    if !scaled {
        return NO_LENGTH;
    }
    let size = places.into_iter().map(norm).filter(|d| d.is_finite()).fold(0., f64::max);
    (size * NO_LENGTH_SHARE).max(NO_LENGTH)
}
/// The message for a joint that sits on its parent with other joints below it
/// (`group` is the moving part's root as Prepare model names it; the bones are
/// named as the Moving parts list names them, `as_in_model`). The groups
/// Analyze makes never hold such a joint: the joint above it carries it
/// (`reviewed_groups_leaving`), so this is a backstop for groups handed to
/// `generate` and for a bone whose place cannot be measured.
pub fn joint_without_length(group: &str, bone: &str, parent: &str) -> String {
    format!("The moving part {group} has a joint without length: the bone {} sits exactly on its parent {} and has other bones below it.", as_in_model(bone), as_in_model(parent))
}
/// Every joint without length of the model in one message (`faults`: the
/// moving part's root, the bone, its parent), so one look at the model finds
/// them all; one fault reads as `joint_without_length`.
pub fn joints_without_length(faults: &[(String, String, String)]) -> String {
    if let [(group, bone, parent)] = faults {
        return joint_without_length(group, bone, parent);
    }
    let each: Vec<String> = faults.iter().map(|(group, bone, parent)| format!("{} on {} (moving part {group})", as_in_model(bone), as_in_model(parent))).collect();
    format!("{} bones are joints without length: each sits exactly on its parent and has other bones below it. They are {}.{}", faults.len(), listed(&each), all_of(&each))
}
/// A bone as the user's model names it: without the prefix kept bones carry
/// in the prepared model.
fn shown(name: &str) -> String {
    name.strip_prefix(PREFIX).unwrap_or(name).to_string()
}
/// A prepared bone as the Moving parts list names it: the user's model's name, also
/// for a bone given a distinct name (`secondary_bones::distinct_name`).
fn as_in_model(name: &str) -> String {
    let plain = shown(name);
    match plain.rsplit_once('_') {
        Some((base, tail)) if tail.len() == 6 && tail.bytes().all(|b| b.is_ascii_hexdigit())
            && deadlock_preparation::secondary_bones::distinct_name(base) == name => base.to_string(),
        _ => plain,
    }
}
/// The long garment's refusal of a joint whose width runs too nearly along its length
/// (`sheet_frames::AXES_TOO_PARALLEL`, naming a prepared bone), with the joint and its
/// moving part named as Physics & preview → Moving parts names them:
/// `"… parallel: {joint} (moving part {part})"`. Anything before the words (the cloth
/// check's own heading) stays; None for every other message or a bone of no part.
pub fn named_fabric_failure(groups: &[Group], message: &str) -> Option<String> {
    let head = deadlock_cloth::generated::sheet_frames::AXES_TOO_PARALLEL;
    let at = message.find(head)?;
    let rest = message[at + head.len()..].strip_prefix(": ")?;
    let bone = rest.lines().next()?.trim();
    let group = groups.iter().find(|g| g.bones.iter().any(|b| b == bone))?;
    Some(format!("{}{head}: {} (moving part {})", &message[..at], as_in_model(bone), group.source_root))
}
/// A prepared joint as Physics & preview → Moving parts names it, with its
/// moving part: `"{joint} (moving part {part})"`; a bone of no part by its own name.
pub fn named_joint(groups: &[Group], bone: &str) -> String {
    match groups.iter().find(|g| g.bones.iter().any(|b| b == bone)) {
        Some(group) => format!("{} (moving part {})", as_in_model(bone), group.source_root),
        None => as_in_model(bone),
    }
}
/// How many names a message's first line lists before it says how many more
/// there are. The first line is the title of the error; `all_of` then gives
/// every name on a line of its own, which is shown with the error's details.
const LISTED: usize = 8;
fn listed(names: &[String]) -> String {
    let first = names.iter().take(LISTED).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > LISTED { format!("{first} and {} more (Technical details lists them all)", names.len() - LISTED) } else { first }
}
/// Every name on a line after the message, when its first line could not hold
/// them all; empty otherwise.
fn all_of(names: &[String]) -> String {
    if names.len() > LISTED { format!("\nAll {}: {}", names.len(), names.join(", ")) } else { String::new() }
}
/// What a refusal says to do when the prepared model must be made again.
fn prepare_again() -> String {
    use deadlock_preparation::page_names::PREPARE_MODEL;
    format!("open {PREPARE_MODEL} and click {PREPARE_MODEL} again")
}
/// What a refusal says to do about parts that do not fit the prepared model:
/// prepare again, and leave them out when that does not help.
fn prepare_or_untick(parts: usize) -> String {
    use deadlock_preparation::page_names::{MOVING_PARTS_TAB, PREPARE_MODEL};
    let them = if parts == 1 { "it" } else { "them" };
    format!("Open {PREPARE_MODEL} and click {PREPARE_MODEL} again; if this message comes back, untick {them} on its {MOVING_PARTS_TAB} tab and prepare the model once more.")
}
/// The most cloth points the automatic motion makes for one hero (each moving
/// bone takes three).
pub const MAX_CLOTH_POINTS: usize = 3840;
/// The first line of [`too_many_points`] (the title of the error).
pub const TOO_MANY_POINTS: &str = "Too many moving bones for the cloth";
/// The chosen moving parts need more cloth points than [`MAX_CLOTH_POINTS`]
/// (`points`: how many they need); how many bones must stop moving is
/// computed from it (three points each).
pub fn too_many_points(points: usize) -> String {
    let bones = match points.saturating_sub(MAX_CLOTH_POINTS).div_ceil(3) {
        1 => "1 bone has".to_string(),
        n => format!("{} bones have", thousands(n)),
    };
    let points = thousands(points);
    format!("{TOO_MANY_POINTS}\nYour moving parts need {points} cloth points; the cloth of a hero takes at most 3,840. Every moving bone takes 3 points, so about {bones} to stop moving.")
}
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 { out.push(','); }
        out.push(c);
    }
    out
}
/// Every chosen moving part stays still, so nothing is left to simulate.
pub const NOTHING_SIMULATED: &str = "Automatic motion has nothing to simulate: every chosen moving part has the Part type Rigid — follows its bone. On the Moving parts tab of Physics & preview, give at least one part another Part type, or choose Preserve original physics on the Physics mode tab.";
/// No moving part is kept for automatic motion (the page's own names:
/// `page_names::MOVING_PARTS_TAB`, `PREPARE_MODEL`).
pub const NO_PARTS_CHOSEN: &str = "Automatic secondary motion has nothing to move: no group is ticked under Detected groups on the Moving parts tab of Prepare model.";
/// `name` is in the project's list of moving parts twice.
pub fn part_chosen_twice(name: &str) -> String {
    use deadlock_preparation::page_names::{MOVING_PARTS_TAB, PREPARE_MODEL};
    format!("The moving part {name} is in this project's list of moving parts twice. On the {MOVING_PARTS_TAB} tab of {PREPARE_MODEL}, untick it and tick it again, then click {PREPARE_MODEL} again.")
}
/// Chosen moving parts (`roots`) the prepared model has no bones for.
pub fn no_bones_for(roots: &[String]) -> String {
    use deadlock_preparation::page_names::{KEEP_PHYSICS_BONES, MOVING_PARTS_TAB};
    let which = if let [one] = roots { one.clone() } else { format!("{} chosen moving parts ({})", roots.len(), listed(roots)) };
    format!("The prepared model has no moving-part bones for {which}. If you changed the moving parts or breast motion since the model was prepared, {}; otherwise turn on {KEEP_PHYSICS_BONES} on its {MOVING_PARTS_TAB} tab first.{}", prepare_again(), all_of(roots))
}
/// Chosen moving parts that do not hang from a bone of the hero's (`parts`:
/// the part and the bone it hangs from, empty when it hangs from nothing).
pub fn not_on_the_body(parts: &[(String, String)]) -> String {
    let each: Vec<String> = parts.iter().map(|(part, from)| if from.is_empty() { format!("{part} (hangs from no bone)") } else { format!("{part} (hangs from {from})") }).collect();
    let lead = if parts.len() == 1 { "A moving part does not hang from one of the hero's bones".to_string() } else { format!("{} moving parts do not hang from one of the hero's bones", parts.len()) };
    format!("{lead}: {}. A moving part must start at the body. {}{}", listed(&each), prepare_or_untick(parts.len()), all_of(&each))
}
/// Chosen moving parts that reach a bone of the hero's own skeleton (`parts`:
/// the part and that bone).
pub fn holds_a_body_bone(parts: &[(String, String)]) -> String {
    let each: Vec<String> = parts.iter().map(|(part, bone)| format!("{part} (reaches {bone})")).collect();
    let lead = if parts.len() == 1 { "A moving part reaches one of the hero's own bones".to_string() } else { format!("{} moving parts reach one of the hero's own bones", parts.len()) };
    format!("{lead}: {}. The hero's bones cannot be part of a moving part. {}{}", listed(&each), prepare_or_untick(parts.len()), all_of(&each))
}
/// Chosen moving parts no mesh is skinned to.
pub fn no_mesh_on(roots: &[String]) -> String {
    use deadlock_preparation::page_names::{MOVING_PARTS_TAB, PREPARE_MODEL};
    let lead = if let [one] = roots { format!("No mesh is skinned to the moving part {one}") } else { format!("No mesh is skinned to {} moving parts ({})", roots.len(), listed(roots)) };
    let them = if roots.len() == 1 { "it" } else { "them" };
    format!("{lead}, so automatic motion has nothing to move there. Untick {them} on the {MOVING_PARTS_TAB} tab of {PREPARE_MODEL}, then click {PREPARE_MODEL} again.{}", all_of(roots))
}
pub fn reviewed_groups(d: &Dmx, roots: &[String], source: &SourceBinding) -> Result<Vec<Group>> {
    reviewed_groups_with(d, roots, source, &BTreeSet::new())
}
/// [`reviewed_groups`] for a model prepared with its own arms: a group may hang
/// from exactly one of `twins` (the stored plan's twins, [`own_arm_twins`]),
/// which are added bones; no other added bone may be a group's anchor.
pub fn reviewed_groups_with(d: &Dmx, roots: &[String], source: &SourceBinding, twins: &BTreeSet<String>) -> Result<Vec<Group>> {
    reviewed_groups_leaving(d, roots, source, twins, &BTreeMap::new()).map(|reviewed| reviewed.groups)
}
/// [`reviewed_groups_with`] with bones left out of their parts (`left_out`: by
/// the part's root, the bones named as in the user's model; the Moving parts
/// tab's ticks, `customization.secondary_motion.left_out_bones`). A bone left
/// out is no joint: it stays in the skeleton as a plain child of its parent and
/// moves with the joint above it, which also carries the mesh skinned to it;
/// the joints below it hang from that joint (`Group::joint_parent`). A part's
/// first bone is never left out. Also returns each left-out bone that is not in
/// its part (part and bone), for example after the model was prepared again:
/// it is ignored and Analyze notes it (`left_out_bones_note`). A bone with joints
/// below it that sits on the joint above it is left out by itself, with a note
/// (`Reviewed::without_length`, `carried_note`).
pub fn reviewed_groups_leaving(d: &Dmx, roots: &[String], source: &SourceBinding, twins: &BTreeSet<String>, left_out: &BTreeMap<String, Vec<String>>) -> Result<Reviewed> {
    reviewed_groups_under(d, roots, source, twins, left_out, crate::cloth_switches::switches())
}
/// [`reviewed_groups_leaving`] with the cloth switches `on`.
fn reviewed_groups_under(d: &Dmx, roots: &[String], source: &SourceBinding, twins: &BTreeSet<String>, left_out: &BTreeMap<String, Vec<String>>, on: crate::cloth_switches::Switches) -> Result<Reviewed> {
    if roots.is_empty() {
        return Err(invalid(NO_PARTS_CHOSEN));
    }
    let mut once = BTreeSet::new();
    if let Some(twice) = roots.iter().find(|root| !once.insert(*root)) {
        return Err(invalid(part_chosen_twice(twice)));
    }
    let bind = surface::binds(d)?;
    let sk = &bind.skeleton;
    let allowed = source.extra_names.iter().collect::<BTreeSet<_>>();
    let lookup = sk.indices();
    let mut children = vec![vec![]; sk.names.len()];
    for (i, &parent) in sk.parents.iter().enumerate() {
        if parent >= 0 {
            children[parent as usize].push(i);
        }
    }
    let mut weighted = BTreeSet::new();
    for row in surface::mesh_data(d)?.values() {
        for (ids, weights) in row.joints.iter().zip(&row.weights) {
            for (&j, &w) in ids.iter().zip(weights) {
                if w > 0. {
                    let e = bind
                        .palette
                        .get(j)
                        .and_then(|i| d.elements.get(*i))
                        .ok_or_else(|| invalid("Secondary skin index is out of range."))?;
                    weighted.insert(e.name.clone());
                }
            }
        }
    }
    let state = transforms::bind_state(sk)?;
    let point = |i: usize| std::array::from_fn::<_, 3, _>(|r| state.world[i][r][3]);
    let no_length = no_length((0..sk.names.len()).map(point), on.scaled_no_length);
    // Every chosen part is looked at before anything is refused, so a refusal
    // names all the parts with the same fault at once. A part with a fault is
    // left out and the next one is still looked at.
    let mut owner = BTreeMap::<usize, &String>::new();
    let mut walked = vec![];
    let mut missing = vec![];
    let mut off_body = vec![];
    let mut body_bones = vec![];
    let mut shared: Option<(String, String)> = None;
    let mut meshless = vec![];
    let mut groups = vec![];
    let mut not_in_part = vec![];
    let mut left = BTreeMap::new();
    let mut without_length = vec![];
    for source_root in roots {
        // A root the compiler would have merged with another bone carries a suffix
        // (deadlock_preparation::secondary_bones::exported_names).
        let plain = format!("{PREFIX}{source_root}");
        let distinct = deadlock_preparation::secondary_bones::distinct_name(source_root);
        let name = if lookup.contains_key(plain.as_str()) { plain } else { distinct };
        let Some(&root) = lookup.get(name.as_str()) else {
            missing.push(source_root.clone());
            continue;
        };
        let parent = sk.parents[root];
        if parent < 0 || (allowed.contains(&sk.names[parent as usize]) && !twins.contains(&sk.names[parent as usize])) {
            off_body.push((source_root.clone(), if parent < 0 { String::new() } else { shown(&sk.names[parent as usize]) }));
            continue;
        }
        let mut pending = vec![root];
        let mut order = vec![];
        let mut sound = true;
        while let Some(at) = pending.pop() {
            if !allowed.contains(&sk.names[at]) {
                body_bones.push((source_root.clone(), sk.names[at].clone()));
                sound = false;
                break;
            }
            if let Some(first) = owner.get(&at) {
                shared.get_or_insert_with(|| ((*first).clone(), source_root.clone()));
                sound = false;
                break;
            }
            owner.insert(at, source_root);
            order.push(at);
            pending.extend(children[at].iter().rev());
        }
        walked.push((source_root.clone(), order.len()));
        if !sound {
            continue;
        }
        // A bone that sits on its parent has no length to swing on. At the end of a
        // chain (with nothing below it but bones of the same kind) it is no joint of
        // its own: it stays a plain child of its parent and moves with it.
        let mut carried = BTreeSet::new();
        for &at in order.iter().rev() {
            let length = norm(sub(point(at), point(sk.parents[at] as usize)));
            if at != root && length <= no_length && children[at].iter().all(|child| carried.contains(child)) {
                carried.insert(at);
            }
        }
        // Bones left out on the Moving parts tab (never the part's first bone).
        for bone in left_out.get(source_root).into_iter().flatten() {
            let names = [format!("{PREFIX}{bone}"), deadlock_preparation::secondary_bones::distinct_name(bone)];
            match order.iter().find(|&&at| names.contains(&sk.names[at])) {
                Some(&at) if at != root => { carried.insert(at); left.insert(sk.names[at].clone(), source_root.clone()); }
                Some(_) => {}
                None => not_in_part.push((source_root.clone(), bone.clone())),
            }
        }
        // A bone with no length to the joint above it (its parent, or past bones
        // left out, the nearest joint above, as `Group::joint_parent` finds it)
        // that still has joints below it has nothing to swing on either: it is
        // carried as a left-out bone is, and Analyze says so (`carried_note`).
        // Parent first, so a second such bone below it is measured from the
        // joint that carries the first.
        for &at in &order {
            if at == root || carried.contains(&at) {
                continue;
            }
            let mut above = sk.parents[at] as usize;
            while carried.contains(&above) {
                above = sk.parents[above] as usize;
            }
            if norm(sub(point(at), point(above))) <= no_length {
                carried.insert(at);
                left.insert(sk.names[at].clone(), source_root.clone());
                without_length.push((source_root.clone(), sk.names[at].clone()));
            }
        }
        // The mesh skinned to a carried bone moves with the joint that carries it.
        let mut holders = BTreeSet::new();
        for &at in &order {
            if weighted.contains(&sk.names[at]) {
                let mut holder = at;
                while carried.contains(&holder) {
                    holder = sk.parents[holder] as usize;
                }
                holders.insert(holder);
            }
        }
        let joints = order.iter().copied().filter(|at| !carried.contains(at)).collect::<Vec<_>>();
        let branch = joints.iter().map(|&at| sk.names[at].clone()).collect::<Vec<_>>();
        let used = joints
            .iter()
            .filter(|at| holders.contains(*at))
            .map(|&at| sk.names[at].clone())
            .collect::<Vec<_>>();
        if used.is_empty() {
            meshless.push(source_root.clone());
            continue;
        }
        groups.push(Group {
            source_root: source_root.clone(),
            root: name,
            anchor: sk.names[parent as usize].clone(),
            bones: branch,
            weighted_bones: used,
        });
    }
    // One kind of fault for each refusal (each has its own help), the first in this order.
    if !missing.is_empty() {
        return Err(invalid(no_bones_for(&missing)));
    }
    if !off_body.is_empty() {
        return Err(invalid(not_on_the_body(&off_body)));
    }
    if !body_bones.is_empty() {
        return Err(invalid(holds_a_body_bone(&body_bones)));
    }
    // Shared bones and too many bones in the words of Prepare model's review.
    if let Some((first, second)) = shared {
        return Err(invalid(deadlock_preparation::secondary_bones::shared_bones_message(&first, &second)));
    }
    if owner.len() > MAX_KEPT_BONES {
        return Err(invalid(deadlock_preparation::secondary_bones::too_many_bones_message_for(owner.len(), walked.iter().map(|(root, count)| (root.as_str(), *count)))));
    }
    if !meshless.is_empty() {
        return Err(invalid(no_mesh_on(&meshless)));
    }
    // The last line of defence behind Prepare model's review, with its message
    // (the anchors here are the hero bones the review names).
    if let Some(problem) = too_many_groups(&groups) { return Err(invalid(problem)); }
    Ok(Reviewed { groups, not_in_part, left_out: left, without_length })
}
/// What [`reviewed_groups_leaving`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Reviewed {
    pub groups: Vec<Group>,
    /// Left-out bones the part does not have (part and bone).
    pub not_in_part: Vec<(String, String)>,
    /// Each bone left out (its name in the prepared model) and its part's root,
    /// the bones carried for having no length among them.
    pub left_out: BTreeMap<String, String>,
    /// The bones inside a part, with joints below them, that sit on the joint
    /// above them and are carried by it (part root and the bone's name in the
    /// prepared model), in the order the parts were walked.
    pub without_length: Vec<(String, String)>,
}
/// The Analyze note for the bones carried for having no length
/// (`Reviewed::without_length`: part and bone; each bone named as the Moving
/// parts list names it, `as_in_model`).
pub fn carried_note(carried: &[(String, String)]) -> String {
    if let [(part, bone)] = carried {
        return format!("Automatic motion: the bone {} of the moving part {part} has no length, so it moves with the bone above it.", as_in_model(bone));
    }
    let each: Vec<String> = carried.iter().map(|(part, bone)| format!("{} ({part})", as_in_model(bone))).collect();
    format!("Automatic motion: {} bones have no length, so each moves with the bone above it: {}.", carried.len(), each.join(", "))
}
/// The Analyze note for the left-out bones `reviewed_groups_leaving` did not
/// find in their parts (part and bone).
pub fn left_out_bones_note(missing: &[(String, String)]) -> String {
    use deadlock_preparation::page_names::MOVING_PARTS_TAB;
    let each: Vec<String> = missing.iter().map(|(part, bone)| format!("{bone} ({part})")).collect();
    let lead = if missing.len() == 1 { format!("a bone left out on the {MOVING_PARTS_TAB} tab is no longer in its part and is ignored") } else { format!("{} bones left out on the {MOVING_PARTS_TAB} tab are no longer in their parts and are ignored", missing.len()) };
    format!("Automatic motion: {lead}: {}.{}", listed(&each), all_of(&each))
}
/// More groups than automatic motion moves, in the words of Prepare model's
/// review (`secondary_bones::kept_groups_problem`): each group's anchor is the
/// hero bone it hangs from in the prepared model, the review's target anchor.
pub fn too_many_groups(groups: &[Group]) -> Option<String> {
    (groups.len() > MAX_KEPT_GROUPS).then(|| deadlock_preparation::secondary_bones::too_many_groups_message(
        groups.iter().map(|g| (g.source_root.as_str(), g.anchor.as_str()))))
}
/// The cloth vertex map names of a compiled hero model (`m_VertexMaps` of its
/// cloth solver), usable as proxy vertex sets; empty when the model has no
/// cloth or cannot be read.
pub fn hero_vertex_sets(compiled: &[u8]) -> Vec<String> {
    let Ok(blocks) = deadlock_resource::container::read_blocks(compiled, "PHYS") else { return vec![] };
    let mut names: Vec<String> = blocks
        .iter()
        .filter_map(|b| b.root.get("m_pFeModel")?.get("m_VertexMaps")?.array().ok().map(|maps| maps.to_vec()))
        .flatten()
        .filter_map(|m| m.get("sName").and_then(|n| n.string().ok()).map(str::to_owned))
        .filter(|n| crate::secondary_auto::valid_set_name(n))
        .collect();
    names.sort();
    names.dedup();
    names.truncate(64);
    names
}
/// Automatic motion is on but Keep existing physics bones is off.
pub const PRESERVE_OFF: &str = "Automatic secondary motion moves the hair, cloth and tail bones kept from your model's rig, but Keep existing physics bones is off. On Prepare model, turn it on (Moving parts tab), click Prepare model again, then click Analyze project again.";
/// The model in use carries no kept rig bones in the meshes chosen for the
/// build. (Kept bones only in meshes left out of the build are reported by
/// Analyze as a Mesh mapping review instead.)
pub const NO_MOVING_PART_BONES: &str = "The model in use has no moving-part bones kept from your rig, so automatic secondary motion has nothing to move. If you turned on Keep existing physics bones after the model was prepared, open Prepare model and click Prepare model again, then click Analyze project again. Clothes weighted only to body bones have no bones of their own to move.";
/// Every part that would move is set to stay still (a part type, or a kept part
/// unticked on Physics & preview while the ticked ones stay still).
pub const ALL_SET_STILL: &str = "Every moving part is set to stay still. Turn Secondary motion off, or let at least one part move.";
/// Every moving part the project keeps is a chest part that stays still because
/// Breast motion is off or unset (`deadlock_preparation::service::held_breast_roots`,
/// `parts::still_breasts`): the same refusal before and after the model is
/// prepared again. Parts the user set to stay still keep the plainer refusal.
pub fn only_held_breasts() -> String {
    use deadlock_preparation::page_names::{MOVING_PARTS_TAB, PREPARE_MODEL};
    format!("Breast motion is off for this project, and every moving part it keeps is a chest part, which stays still while Breast motion is off, so automatic secondary motion has nothing to move. Turn on Breast motion on the {MOVING_PARTS_TAB} tab of {PREPARE_MODEL} and click {PREPARE_MODEL} again, or choose Preserve original physics on Physics & preview.")
}
/// Roots in the Physics page's choices (`customization.secondary_motion`: roots,
/// profiles, part types, left-out bones) that the preparation does not keep (`physics_roots`),
/// for example a part unticked on Prepare model after the Physics page saved its
/// list. Automatic motion leaves them out; Analyze names them in its notes.
/// Empty when automatic motion is off or a reference preset is chosen.
pub fn left_out_roots(p: &Project) -> Vec<String> {
    if !active(p) { return vec![]; }
    let Some(cfg) = p.customization.secondary_motion.as_ref() else { return vec![] };
    if is_reference_preset(cfg.preset.as_deref()) { return vec![]; }
    let reviewed: Vec<String> = p.preparation_options.values.get("physics_roots").cloned()
        .and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    let mut out: Vec<String> = vec![];
    let saved = cfg.roots.iter().flatten()
        .chain(cfg.profiles.iter().flat_map(|m| m.keys()))
        .chain(cfg.part_kinds.iter().flat_map(|m| m.keys()))
        .chain(cfg.left_out_bones.iter().flat_map(|m| m.keys()));
    for root in saved {
        if !reviewed.contains(root) && !out.contains(root) { out.push(root.clone()); }
    }
    out
}
/// The roots automatic motion moves, in order: the Physics page's saved selection
/// narrowed to the roots the preparation keeps (`physics_roots`) when any of it
/// is kept, else every kept root (always for a reference preset). Prepare model's
/// review counts the same groups (`secondary_bones::moving_groups`).
pub fn moving_roots(p: &Project) -> Vec<String> {
    let reviewed: Vec<String> = p.preparation_options.values.get("physics_roots").cloned()
        .and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    let Some(cfg) = p.customization.secondary_motion.as_ref() else { return reviewed };
    if is_reference_preset(cfg.preset.as_deref()) { return reviewed; }
    let chosen: Vec<String> = cfg.roots.iter().flatten().filter(|r| reviewed.contains(r)).cloned().collect();
    if chosen.is_empty() { reviewed } else { chosen }
}
/// The Analyze note for `left_out_roots`.
pub fn left_out_note(roots: &[String]) -> String {
    format!("Automatic motion: moving parts that are no longer kept on Prepare model are left out of the Physics & preview choices: {}. They follow the body and stay still.", roots.join(", "))
}
/// The cloth switches of the two reference presets, and of Automatic when it
/// reuses the reference: every one off. They stand for a result accepted as it
/// is, so no cloth switch may change what they make, show or hash: their
/// groups, parts and movement preview are made as before the switches.
pub const REFERENCE_SWITCHES: crate::cloth_switches::Switches = crate::cloth_switches::Switches::OFF;
/// The cloth switches a Setup is made with: [`REFERENCE_SWITCHES`] for a
/// reference preset (also Automatic reusing the reference), otherwise the
/// switches in force.
fn switches_for(reference: bool) -> crate::cloth_switches::Switches {
    if reference { REFERENCE_SWITCHES } else { crate::cloth_switches::switches() }
}
/// The movement preview's moving parts of a reference preset, made with
/// [`REFERENCE_SWITCHES`]; its proxy stays the reviewed one (the automatic
/// plan made here is thrown away). Empty when the model's body cannot be read.
#[allow(clippy::too_many_arguments)]
fn reference_preview(d: &Dmx, groups: &[Group], left_bones: &BTreeMap<String, String>, profiles: &BTreeMap<String, String>, tuning: &BTreeMap<String, deadlock_project::customization::MotionTuning>, springs: &BTreeMap<String, [f64; 3]>, parts: &[crate::parts::Part], cancel: &CancellationToken) -> Vec<PreviewNode> {
    let mut nodes = vec![];
    if let Ok(body) = body_points(d, groups, left_bones, cancel) {
        let _ = crate::hair_fork::held_back(|| generate_inner(d, groups, profiles, tuning, springs, Some(parts), Some(&body), None, &BTreeSet::new(), &[], &[], &mut nodes, &mut vec![], &mut BTreeMap::new(), REFERENCE_SWITCHES, cancel));
    }
    nodes
}
pub fn setup(
    p: &Project,
    d: &Dmx,
    source: Option<&SourceBinding>,
    cancel: &CancellationToken,
) -> Result<Option<Setup>> {
    setup_with(p, d, source, &[], cancel)
}
/// [`setup`] for a hero whose own cloth uses the vertex map names `hero_sets`
/// (see [`hero_vertex_sets`]).
pub fn setup_with(
    p: &Project,
    d: &Dmx,
    source: Option<&SourceBinding>,
    hero_sets: &[String],
    cancel: &CancellationToken,
) -> Result<Option<Setup>> {
    // Breast motion off or unset: the kept parts a breast rule holds on the
    // chest, read from the prepared model's saved inspection (none when it
    // cannot be read: parts typed Breast by name still stay still).
    let held: BTreeSet<String> = deadlock_preparation::service::held_breast_roots(p).unwrap_or_default().into_iter().collect();
    setup_held(p, d, source, hero_sets, &held, cancel)
}
/// [`setup_with`] with the kept parts `held` on the chest by Breast motion
/// being off or unset (automatic motion only; the reference presets, and
/// Automatic reusing the reference, keep their accepted parts). A held part
/// the prepared model has bones for stays still (`parts::still_breasts`); one
/// it has none for (prepared again since) is left out; when every part is
/// held, Analyze stops with [`only_held_breasts`].
pub fn setup_held(
    p: &Project,
    d: &Dmx,
    source: Option<&SourceBinding>,
    hero_sets: &[String],
    held: &BTreeSet<String>,
    cancel: &CancellationToken,
) -> Result<Option<Setup>> {
    if !active(p) {
        return Ok(None);
    }
    if !p.customization.model_enabled() {
        return Err(invalid("Secondary motion needs a replacement model."));
    }
    if p.customization
        .physics
        .as_ref()
        .is_some_and(|v| v.enabled == Some(true))
    {
        return Err(invalid("Choose one replacement physics mode."));
    }
    // The plainest cause first (issue #5): with Keep existing physics bones
    // off, the model has no rig bones to move, whatever the meshes.
    let opts = &p.preparation_options.values;
    if opts.get("preserve_physics_bones").and_then(|v| v.as_bool()) != Some(true) {
        return Err(invalid(PRESERVE_OFF));
    }
    let reference_preset = is_reference_preset(p.customization.secondary_motion.as_ref().and_then(|c| c.preset.as_deref()).or(Some("automatic")));
    let held: BTreeSet<String> = if reference_preset { BTreeSet::new() } else { held.clone() };
    let chosen = moving_roots(p);
    // The Breast motion message only when every part the preparation keeps is
    // one that moves here: a kept part unticked on Physics & preview was set to
    // stay still by the user, and the plainer message names that way out.
    let every_kept_chosen = {
        let kept: Vec<String> = opts.get("physics_roots").cloned().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        kept.iter().all(|r| chosen.contains(r))
    };
    if !chosen.is_empty() && chosen.iter().all(|r| held.contains(r)) {
        return Err(invalid(if every_kept_chosen { only_held_breasts() } else { ALL_SET_STILL.to_string() }));
    }
    let source = source.ok_or_else(|| invalid(NO_MOVING_PART_BONES))?;
    let sha = hash(d.bytes());
    if sha != source.source_sha256 {
        return Err(invalid("Secondary source changed after analysis."));
    }
    let cfg = p.customization.secondary_motion.as_ref().unwrap();
    let preset = cfg.preset.as_deref().unwrap_or("automatic");
    // A malformed list of kept roots is still an error (`moving_roots` reads it).
    let _reviewed: Vec<String> =
        serde_json::from_value(opts.get("physics_roots").cloned().unwrap_or_default())?;
    // Roots the Physics page chose that the preparation no longer keeps (a part
    // unticked on Prepare model afterwards) are left out, with their profiles and
    // part types; Analyze lists them as a note (`left_out_roots`).
    let mut left_out = left_out_roots(p);
    // A held part the prepared model has no bones for (prepared again with
    // Breast motion off) is left out, with its profiles and part types.
    let boneless = |root: &String| !source.extra_names.iter().any(|n| *n == format!("{PREFIX}{root}") || *n == deadlock_preparation::secondary_bones::distinct_name(root));
    let gone: Vec<String> = chosen.iter().filter(|r| held.contains(*r) && boneless(r)).cloned().collect();
    left_out.extend(gone.iter().cloned());
    let moving: Vec<String> = chosen.into_iter().filter(|r| !gone.contains(r)).collect();
    let roots = &moving;
    // Only a model prepared with its own arms has their bones; only then is the
    // stored plan read.
    let twins = if source.extra_names.iter().any(|n| n.starts_with(deadlock_preparation::own_arms::PREFIX)) {
        own_arm_twins(p)?
    } else {
        BTreeSet::new()
    };
    // Bones left out on the Moving parts tab (automatic preset only).
    let leave = if reference_preset { BTreeMap::new() } else { cfg.left_out_bones.clone().unwrap_or_default() };
    // The reference presets, and Automatic when it reuses the reference, make
    // their groups, parts and preview with every cloth switch off
    // ([`REFERENCE_SWITCHES`]); everything else with the switches in force.
    let first = switches_for(reference_preset);
    let mut reviewed = reviewed_groups_under(d, roots, source, &twins, &leave, first)?;
    let mut profiles = if reference_preset {
        BTreeMap::new()
    } else {
        cfg.profiles.clone().unwrap_or_default()
    };
    profiles.retain(|r,v|v!="automatic"&&!left_out.contains(r));
    if profiles.keys().any(|r| !roots.contains(r)) {
        return Err(invalid(
            "A saved motion profile refers to an unselected group.",
        ));
    }
    let mut part_choices=if reference_preset {BTreeMap::new()}else{cfg.part_kinds.clone().unwrap_or_default()};
    part_choices.retain(|r,_|!left_out.contains(r));
    // Part types chosen in model preparation (for example breast motion) apply
    // unless the part type was changed on the Motion page.
    if !reference_preset {
        for (root, kind) in opts.get("physics_kinds").and_then(|v| v.as_object()).into_iter().flatten() {
            if let Some(kind) = kind.as_str().filter(|_| roots.contains(root) && !part_choices.contains_key(root)) {
                part_choices.insert(root.clone(), kind.to_owned());
            }
        }
    }
    // The shoulder pieces are made still below, after Breast motion has held
    // the breasts still (`parts::analyze_unstilled`).
    let (mut parts,mut pieces)=crate::parts::analyze_unstilled(d,&reviewed.groups,&part_choices,cancel)?;
    // Recognize the complete accepted rig, never a partial name match. Rebind
    // its existing proxy for proportion changes using the existing strict fit.
    // (Only in builds that carry the reference data; see reference_assets.rs.)
    #[derive(Deserialize)] struct Reference { groups:Vec<Group> }
    let saved:Reference=match crate::reference_assets::GROUPS {Some(text)=>serde_json::from_str(text)?,None=>Reference{groups:vec![]}};
    let by_root=|g:&[Group]|g.iter().map(|v|(v.source_root.clone(),v.clone())).collect::<BTreeMap<_,_>>();
    // Fine-tuning per part type (Physics → Fine-tune movement); the reference presets keep their accepted tuning.
    let mut tuning=if reference_preset {BTreeMap::new()} else {cfg.tuning.clone().unwrap_or_default()};
    // The source rig's own MMD/VRM springs per part (preparation `physics_springs`),
    // as starting values when chosen on the Physics tab.
    let springs:BTreeMap<String,[f64;3]>=if reference_preset || cfg.use_source_springs!=Some(true) {BTreeMap::new()} else {
        opts.get("physics_springs").and_then(|v|v.as_object()).into_iter().flatten().filter(|(root,_)|roots.contains(*root)).filter_map(|(root,v)|{
            let n=|k:&str|v.get(k).and_then(|x|x.as_f64()).filter(|x|x.is_finite());
            Some((root.clone(),[n("goal")?.clamp(0.01,1.),n("drag")?.clamp(0.,1.),n("gravity")?.clamp(0.,2.)]))
        }).collect()
    };
    tuning.retain(|_,t|[t.stiffness,t.damping,t.gravity,t.swing].iter().any(|v|v.is_some_and(|v|v!=0.)));
    let could_reuse=crate::reference_assets::AVAILABLE && preset=="automatic" && profiles.is_empty() && tuning.is_empty() && springs.is_empty() && cfg.part_kinds.as_ref().is_none_or(|v|v.is_empty())
        && p.source_model()=="models/heroes_staging/haze/haze.vmdl";
    // Automatic reuses the reference when the groups made with every switch
    // off are the saved ones; it then keeps those groups and their parts.
    let off=if !could_reuse {None} else if first==REFERENCE_SWITCHES {Some(reviewed.clone())} else {reviewed_groups_under(d, roots, source, &twins, &leave, REFERENCE_SWITCHES).ok()};
    let off=off.filter(|off|by_root(&off.groups)==by_root(&saved.groups));
    let mut reuse=off.is_some();
    let mut automatic_fit=None;
    if reuse && sha!=REFERENCE_SOURCE_SHA256 {
        let bytes=crate::reference_assets::REFERENCE_PROXY.ok_or_else(||invalid(crate::reference_assets::NOT_INCLUDED))?;
        let reference=Dmx::parse(bytes.to_vec())?;
        match crate::reference_fit::rebind(d,&reference,cancel) {
            Ok(fitted)=>automatic_fit=Some(fitted),
            // A different model may coincidentally use the same rig names.
            // Automatic must then author from that model, not force a preset.
            Err(crate::Error::Invalid(_))=>reuse=false,
            Err(error)=>return Err(error),
        }
    }
    if let Some(off)=off.filter(|_|reuse && first!=REFERENCE_SWITCHES) {
        parts=crate::parts::analyze_with(d,&off.groups,&part_choices,REFERENCE_SWITCHES,cancel)?;
        pieces=vec![false;parts.len()];
        reviewed=off;
    }
    // Breast motion off or unset: nothing typed Breast moves (automatic motion
    // only; the reference presets keep their accepted parts).
    if !reference_preset && !reuse {
        crate::parts::still_breasts(&mut parts, opts.get("breast_motion").and_then(|v| v.as_bool()), &held);
    }
    // Then the stiff pieces standing out from a shoulder (`cloth_switches`
    // shoulder_still), so that its rule never to leave nothing moving counts
    // the breasts held still as well. Reusing the reference, its parts made
    // with every switch off have none.
    crate::parts::still_shoulder_pieces(&mut parts, first, |i| pieces[i]);
    let on=switches_for(reference_preset || reuse);
    let Reviewed { groups, not_in_part: left_out_missing, left_out: left_bones, without_length: carried_without_length } = reviewed;
    let effective=if reuse {REFERENCE_PRESET}else{preset};
    // Flat sheets the preparation re-hung (its report's plan) come first; a
    // part typed Sheet without one moves as cloth.
    let sheets = if effective == "automatic" { crate::sheets::from_report(&p.preparation_report) } else { None };
    let sheet_plan = if effective == "automatic" {
        crate::sheets::analyze(d, &groups, &mut parts, sheets.as_ref(), &part_choices, cancel)?
    } else { None };
    let long_skirt = if sheet_plan.is_some() { sheet_plan } else if effective == "automatic" {
        crate::long_skirt::analyze(d, &groups, &mut parts, &part_choices, cancel)?
    } else { None };
    let attachments=if effective=="automatic" {
        crate::attachments::analyze(d,&groups,&parts,&part_choices,&profiles,long_skirt.as_ref(),cancel)?
    } else {None};
    let hair_bind = surface::binds(d)?.skeleton;
    let hair_state = transforms::bind_state(&hair_bind)?;
    // A fork whose branches move as hair says so on the Moving parts list,
    // without the review flag (`hair_fork::describe`).
    if effective == "automatic" {
        for (part, group) in parts.iter_mut().zip(&groups).filter(|(p, _)| p.kind == crate::parts::Kind::Hair) {
            let choice = profiles.get(&part.root).cloned();
            crate::hair_fork::describe(&hair_bind, group, part, &hair_state, choice.as_deref());
        }
    }
    // The body beside the moving parts (automatic motion): the hair report
    // and the automatic proxy read the same one.
    let body = if effective == "automatic" { Some(body_points(d,&groups,&left_bones,cancel)?) } else { None };
    let hair_motion = if effective == "automatic" {
        let mut report = HairMotion {
            policy: crate::hair_motion::POLICY.into(),
            shared_profile_groups: vec![], custom_profile_groups: vec![], review_groups: vec![],
            length_adjusted_groups: vec![],
            jump_protected_groups: vec![],
        };
        for (part, group) in parts.iter().zip(&groups).filter(|(p,_)| p.kind == crate::parts::Kind::Hair) {
            // A forked strand (`hair_fork`, behind its switch): the shared
            // profile, its longest branch's softening, and one jump protection
            // with each bone's limit from the branch it moves with.
            let forks = crate::hair_fork::strands(&hair_bind, group, part, &hair_state, profiles.get(&part.root).map(String::as_str));
            if !forks.is_empty() {
                let owners = crate::hair_fork::owners(&hair_bind, group, &forks);
                let mut plans = vec![];
                for (k, strand) in forks.iter().enumerate() {
                    let Some(reference) = crate::hair_motion::reference(group, strand, &hair_bind, &hair_state, None) else { continue };
                    let released = crate::secondary_auto::hair_root_released(strand, reference.goal_strength_multiplier < 1., body.as_ref(), &group.root);
                    plans.push((k, crate::hair_limits::plan(group, strand, &hair_bind, &hair_state, &reference, released)?));
                    if k == 0 && reference.goal_strength_multiplier < 1. {
                        report.length_adjusted_groups.push(reference);
                    }
                }
                if plans.len() == forks.len() {
                    let mut merged = plans.remove(0).1;
                    for (name, travel) in merged.travel_radius_by_bone.iter_mut() {
                        if let Some((_, own)) = plans.iter().find(|(k, _)| Some(k) == owners.get(name)) {
                            *travel = own.travel_radius_by_bone[name];
                        }
                    }
                    report.jump_protected_groups.push(merged);
                }
                report.shared_profile_groups.push(part.root.clone());
            } else if part.weighted_chain.len() < 2 || part.chain_length_inches <= 1e-4 {
                report.review_groups.push(part.root.clone());
            } else if profiles.contains_key(&part.root) {
                report.custom_profile_groups.push(part.root.clone());
            } else {
                report.shared_profile_groups.push(part.root.clone());
                // Every strand gets jump protection; only long ones a lower pull.
                if let Some(reference) = crate::hair_motion::reference(group, part, &hair_bind, &hair_state, None) {
                    // A released root's limit as the proxy has it (`hair_root_released`).
                    let released = crate::secondary_auto::hair_root_released(part, reference.goal_strength_multiplier < 1., body.as_ref(), &group.root);
                    report.jump_protected_groups.push(crate::hair_limits::plan(group, part, &hair_bind, &hair_state, &reference, released)?);
                    if reference.goal_strength_multiplier < 1. {
                        report.length_adjusted_groups.push(reference);
                    }
                }
            }
        }
        Some(report)
    } else { None };
    if effective==REFERENCE_PRESET {
        for part in &mut parts {
            if ["spring_base_L_a_01_jnt","spring_base_R_a_01_jnt"].contains(&part.root.as_str()) {
                part.kind=crate::parts::Kind::Streamer;part.roll_locked=true;
                // Kept word for word: the motion plan a build checks holds it (the page shows plain words).
                part.reason="Complete accepted TangTang rig and streamer reference".into();part.review_recommended=false;
            } else { part.roll_locked=false; }
        }
    }
    if effective==TUNED_HAZE_PRESET {for part in &mut parts{part.roll_locked=false;}}
    // Parts set to stay still get no simulated points (automatic motion only;
    // the reference presets keep their accepted proxy). Each group is attached
    // to a body bone, so its bones then follow the body exactly.
    let still_roots:Vec<String>=if effective=="automatic" {
        parts.iter().filter(|p|p.kind==crate::parts::Kind::Rigid).map(|p|p.root.clone()).collect()
    } else {vec![]};
    if !still_roots.is_empty() && still_roots.len()==parts.len() {
        // Held still by Breast motion alone, with no kept part unticked on
        // Physics & preview: its own refusal, naming that cause.
        if every_kept_chosen && parts.iter().all(|p|p.reason==crate::parts::BREAST_MOTION_OFF) {return Err(invalid(only_held_breasts()));}
        return Err(invalid(ALL_SET_STILL));
    }
    let still:BTreeSet<String>=still_roots.iter().cloned().collect();
    // Neighbouring plain cloth columns the mesh joins (`cloth_switches`
    // column_seams, on in this version; a long skirt has its own seams). With
    // a long skirt only the pieces hung on an arm that hang are joined, to
    // each other (`cloth_switches` arm_seams, on in this version).
    let column_seams=if effective=="automatic" && on.column_seams {
        match &long_skirt {
            None => crate::fabric_cohesion::column_seams(d,&groups,&parts,&still,cancel)?,
            Some(plan) if on.arm_seams => {
                let arm=arm_hanging(&groups,&parts,&still,Some(plan),&hair_bind,&hair_state);
                crate::fabric_cohesion::arm_column_seams(d,&groups,&parts,&still,&arm,cancel)?
            }
            Some(_) => vec![],
        }
    } else {vec![]};
    let hero_vertex_sets:Vec<String>=if effective=="automatic" {hero_sets.to_vec()} else {vec![]};
    // Streamers get bend limits between every second joint after compile.
    // Long strips inside cloth parts (parts::Strip) get the same, each from the
    // part's root, so their tethers hang from its fixed point.
    let strip_parts=||parts.iter().zip(&groups).filter(|(p,_)|effective=="automatic" && p.kind==crate::parts::Kind::Cloth && !still.contains(&p.root));
    let mut strand_bends:Vec<Vec<String>>=if effective=="automatic" {
        parts.iter().filter(|p|p.kind==crate::parts::Kind::Streamer && p.weighted_chain.len()>=3 && !still.contains(&p.root))
            .map(|p|p.weighted_chain.clone())
            .chain(strip_parts().flat_map(|(p,_)|p.strips.iter().map(|s|s.path.clone())))
            .collect()
    } else {vec![]};
    // The columns of pieces hung on an arm that hang get the same
    // (`cloth_switches` hanging_bends, on in this version).
    if effective=="automatic" && on.hanging_bends {
        strand_bends.extend(hanging_columns(&groups,&parts,&still,long_skirt.as_ref(),&column_seams,&hair_bind,&hair_state));
    }
    let mut roll_lock_chains:Vec<deadlock_cloth::generated::roll_lock::Chain>=parts.iter().zip(&groups).filter(|(p,_)|p.roll_locked && !still.contains(&p.root)).map(|(p,g)|deadlock_cloth::generated::roll_lock::Chain{anchor:g.anchor.clone(),bones:p.weighted_chain.clone(),per_joint_reference:matches!(p.kind,crate::parts::Kind::Hair|crate::parts::Kind::Tail),optional:false}).collect();
    // Twist protection per strip: chains may not share joints, so the first
    // strip of a part takes the joints it shares with the others. Bones the
    // upper-garment rule restrains keep their own orientation fit, which that
    // restraint needs (a belt joint such as beltA__jnt1 at a cloak's root).
    let restrained:BTreeSet<String>=attachments.iter().flat_map(|a|a.plan.bones.iter().map(|b|b.bone.clone())).collect();
    for (part,group) in strip_parts() {
        let mut claimed=restrained.clone();
        for strip in &part.strips {
            let bones:Vec<String>=strip.path.iter().filter(|b|claimed.insert(b.to_string())).cloned().collect();
            if bones.len()>=2 {
                roll_lock_chains.push(deadlock_cloth::generated::roll_lock::Chain{anchor:group.anchor.clone(),bones,per_joint_reference:false,optional:true});
            }
        }
    }
    // Twist protection per branch of a forked strand (`hair_fork`, behind its
    // switch): chains may not share joints, so the longest branch takes the
    // joints the branches share. A chain without a well-conditioned
    // reference keeps its own ring orientation rather than stopping the build.
    if effective=="automatic" {
        for (part,group) in parts.iter().zip(&groups).filter(|(p,_)|p.kind==crate::parts::Kind::Hair && !still.contains(&p.root)) {
            let mut claimed=BTreeSet::new();
            for strand in crate::hair_fork::strands(&hair_bind,group,part,&hair_state,profiles.get(&part.root).map(String::as_str)) {
                let bones:Vec<String>=strand.weighted_chain.iter().filter(|b|claimed.insert(b.to_string())).cloned().collect();
                if bones.len()>=2 {
                    roll_lock_chains.push(deadlock_cloth::generated::roll_lock::Chain{anchor:group.anchor.clone(),bones,per_joint_reference:true,optional:true});
                }
            }
        }
    }
    // Hanging sheets that column seams join take each joint's turn from the
    // columns beside it (`cloth_switches` sheet_roll, on in this version);
    // single hanging columns and the hair joints no chain holds take their
    // roll from the body bone they hang from (strip_roll, on in this version).
    let mut roll_frames=if effective=="automatic" && on.sheet_roll {
        roll_frames(&groups,&parts,&still,long_skirt.as_ref(),&column_seams,&roll_lock_chains,&restrained,&hair_bind,&hair_state)
    } else {vec![]};
    if effective=="automatic" && on.strip_roll {
        let more=roll_chains(&groups,&parts,&still,long_skirt.as_ref(),&roll_frames,&roll_lock_chains,&restrained,&hair_bind,&hair_state);
        roll_lock_chains.extend(more);
    }
    // Every other piece built of columns gets the same on its joints nothing
    // holds yet (`cloth_switches` roll_everywhere, on in this version).
    if effective=="automatic" && on.roll_everywhere {
        let (frames,chains)=roll_everywhere(&groups,&parts,&still,long_skirt.as_ref(),&column_seams,&roll_frames,&roll_lock_chains,&restrained,&hair_bind,&hair_state);
        roll_frames.extend(frames);
        roll_lock_chains.extend(chains);
    }
    let mut preset_fit = None;
    let mut preview_nodes = vec![];
    let mut preview_points = vec![];
    let mut travel_before_body = BTreeMap::new();
    let (proxy, positions, dynamic) = match effective {
        TUNED_HAZE_PRESET | REFERENCE_PRESET => {
            // The data is optional (see reference_assets.rs); a public build has none of it.
            let (Some(groups_json), Some(reference_proxy), Some(r2_proxy)) = (
                crate::reference_assets::GROUPS,
                crate::reference_assets::REFERENCE_PROXY,
                crate::reference_assets::R2_PROXY,
            ) else {
                return Err(invalid(crate::reference_assets::NOT_INCLUDED));
            };
            if p.source_model() != "models/heroes_staging/haze/haze.vmdl" {
                return Err(invalid("The reference presets require the Haze conversion. Use Automatic for another hero."));
            }
            #[derive(Deserialize)]
            struct Saved {
                groups: Vec<Group>,
            }
            let saved: Saved = serde_json::from_str(groups_json)?;
            let by_root = |g: &[Group]| {
                g.iter()
                    .map(|v| (v.source_root.clone(), v.clone()))
                    .collect::<BTreeMap<_, _>>()
            };
            if by_root(&groups) != by_root(&saved.groups) || !profiles.is_empty() {
                return Err(invalid("The reference presets use all 38 saved groups and their saved tuning. Choose Automatic for custom group settings."));
            }
            let (bytes, expected): (&[u8], &str) = if effective == REFERENCE_PRESET {
                (reference_proxy, REFERENCE_PROXY_SHA256)
            } else {
                (r2_proxy, TUNED_HAZE_PROXY_SHA256)
            };
            let mut proxy = bytes.to_vec();
            if hash(&proxy) != expected {
                return Err(invalid("Bundled reference proxy changed."));
            }
            if sha != REFERENCE_SOURCE_SHA256 {
                let (fitted, receipt) = if let Some(fitted)=automatic_fit.take(){fitted}else{crate::reference_fit::rebind(d, &Dmx::parse(proxy)?, cancel)?};
                proxy = fitted;
                preset_fit = Some(receipt);
            }
            preview_nodes = reference_preview(d, &groups, &left_bones, &profiles, &tuning, &springs, &parts, cancel);
            (proxy, 900, 786)
        }
        "automatic" => generate_inner(d, &groups, &profiles, &tuning, &springs, Some(&parts), body.as_ref(), long_skirt.as_ref(), &still, &column_seams, &hero_vertex_sets, &mut preview_nodes, &mut preview_points, &mut travel_before_body, on, cancel)?,
        _ => return Err(invalid("Unknown secondary motion preset.")),
    };
    cancel.check()?;
    let checked = Dmx::parse(proxy.clone())?;
    let source_bind = surface::binds(d)?.skeleton;
    let proxy_bind = surface::binds(&checked)?.skeleton;
    if source_bind.names != proxy_bind.names
        || source_bind.parents != proxy_bind.parents
        || source_bind.positions != proxy_bind.positions
        || source_bind.rotations != proxy_bind.rotations
        || source_bind.scales != proxy_bind.scales
    {
        return Err(invalid("Secondary proxy changed the source skeleton."));
    }
    // Leg colliders so skirts and tails stop at the legs (automatic motion only;
    // the reference presets keep their accepted setup unchanged).
    let body_colliders = if effective == "automatic" {
        let clear = crate::body_colliders::Clearance::of(&Dmx::parse(proxy.clone())?)?;
        crate::body_colliders::leg_colliders_with(d, &clear, &twins, cancel)?
    } else {
        vec![]
    };
    // No point's collision radius (`cloth_switches` point_radius) reaches
    // into a capsule at rest.
    let proxy = if effective == "automatic" && on.point_radius {
        crate::body_colliders::fit_radii(proxy, &body_colliders)?
    } else {
        proxy
    };
    Ok(Some(Setup {
        policy: POLICY.into(),
        preset: preset.into(),
        source_sha256: sha,
        proxy_sha256: hash(&proxy),
        groups,
        profiles,
        parts,
        hair_motion,
        long_skirt,
        attachments,
        roll_lock_chains,
        reused_accepted_reference:reuse,
        proxy_positions: positions,
        dynamic_positions: dynamic,
        render_source_modified: false,
        body_collisions_authored: !body_colliders.is_empty(),
        body_colliders,
        still_roots,
        strand_bends,
        column_seams,
        roll_frames,
        hero_vertex_sets,
        preview_nodes,
        replaces_original_cloth_solver: true,
        native_compiled: false,
        preset_fit,
        proxy,
        preview_points,
        travel_before_body,
        left_out_missing,
        carried_without_length,
    }))
}
fn frame(
    surface: &mut Surface,
    center: [f64; 3],
    basis: [[f64; 3]; 3],
    radius: f64,
    bone: usize,
    dynamic: bool,
) -> [usize; 3] {
    let at = surface.points.len();
    for angle in [
        0.,
        std::f64::consts::TAU / 3.,
        std::f64::consts::TAU * 2. / 3.,
    ] {
        surface.points.push(std::array::from_fn(|r| {
            center[r] + radius * (angle.cos() * basis[r][0] + angle.sin() * basis[r][2])
        }));
        surface.influences.push(BTreeMap::from([(bone, 1.)]));
        surface.enabled.push(dynamic);
    }
    let ids = [at, at + 1, at + 2];
    surface.faces.push(ids);
    ids
}
fn connect(s: &mut Surface, a: [usize; 3], b: [usize; 3]) {
    let cost = |k: usize| {
        (0..3)
            .map(|i| norm(sub(s.points[a[i]], s.points[b[(i + k) % 3]])).powi(2))
            .sum::<f64>()
    };
    let shift = (0..3).min_by(|&a, &b| cost(a).total_cmp(&cost(b))).unwrap();
    let b = std::array::from_fn::<_, 3, _>(|i| b[(i + shift) % 3]);
    for i in 0..3 {
        let j = (i + 1) % 3;
        s.faces.extend([[a[i], b[i], b[j]], [a[i], b[j], a[j]]]);
    }
}
pub fn generate(
    d: &Dmx,
    groups: &[Group],
    profiles: &BTreeMap<String, String>,
    cancel: &CancellationToken,
) -> Result<(Vec<u8>, usize, usize)> {
    generate_inner(d,groups,profiles,&BTreeMap::new(),&BTreeMap::new(),None,None,None,&BTreeSet::new(),&[],&[],&mut vec![],&mut vec![],&mut BTreeMap::new(),crate::cloth_switches::switches(),cancel)
}
/// The body's vertices and the moving bones' skin, as `body_points` gathers
/// them one vertex at a time.
#[derive(Default)]
struct BodyVertices {
    points: Vec<[f64; 3]>,
    shared: Vec<Option<u32>>,
    skin: BTreeMap<usize, Vec<[f64; 3]>>,
}
impl BodyVertices {
    /// At most this many body points are kept (evenly taken).
    const POINTS: usize = 24_000;
    /// A vertex at `p` skinned to the palette joints `js` with the weights
    /// `ws`. `body_joint` says which joints lie outside every moving part;
    /// `joint_part` names the moving part of each of the others.
    fn add(&mut self, p: [f64; 3], js: &[usize], ws: &[f64], body_joint: &[bool], joint_part: &[Option<u32>]) {
        let share: f64 = js.iter().zip(ws).filter(|(j, _)| body_joint.get(**j).copied().unwrap_or(false)).map(|(_, w)| *w).sum();
        if share >= 0.5 {
            let mut by_part = BTreeMap::<u32, f64>::new();
            for (j, w) in js.iter().zip(ws) {
                if let Some(part) = joint_part.get(*j).copied().flatten() {
                    if *w > 0. {
                        *by_part.entry(part).or_default() += *w;
                    }
                }
            }
            self.points.push(p);
            self.shared.push(by_part.into_iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|(part, _)| part));
        } else if let Some((j, _)) = js.iter().zip(ws).max_by(|a, b| a.1.total_cmp(b.1)) {
            // The skin of a moving bone: the vertices it moves more than any other bone does.
            if joint_part.get(*j).copied().flatten().is_some() {
                self.skin.entry(*j).or_default().push(p);
            }
        }
    }
    /// The body for strand clearance: `parts` are the moving parts' root
    /// bones, `name` gives a palette joint's bone name.
    fn finish(self, parts: Vec<String>, name: impl Fn(usize) -> String) -> crate::secondary_auto::Body {
        let step = self.points.len().div_ceil(Self::POINTS).max(1);
        let skin = self.skin.into_iter().map(|(j, places)| {
            let step = places.len().div_ceil(crate::secondary_auto::Body::SKIN_SAMPLES).max(1);
            (name(j), places.into_iter().step_by(step).collect())
        }).collect();
        crate::secondary_auto::Body {
            points: self.points.into_iter().step_by(step).collect(),
            shared: self.shared.into_iter().step_by(step).collect(),
            parts,
            skin,
        }
    }
}
/// Body vertices for strand clearance: skinned at least half to bones outside
/// every moving part. At most 24,000 evenly sampled points. Each point also
/// names the moving part that holds most of the rest of its weight, where one
/// does (the skin a part shares with the body at its root). The other
/// vertices are the skin of the moving bone that moves them most.
/// `left_out`: bones left out of their parts (bone and part root); the mesh
/// skinned to them moves with their part, so it is not body.
fn body_points(d:&Dmx,groups:&[Group],left_out:&BTreeMap<String,String>,cancel:&CancellationToken)->Result<crate::secondary_auto::Body> {
    let bind=surface::binds(d)?;
    let moving:BTreeSet<&str>=groups.iter().flat_map(|g|g.bones.iter().map(String::as_str)).chain(left_out.keys().map(String::as_str)).collect();
    let body_joint:Vec<bool>=bind.palette.iter().map(|&i|!moving.contains(d.elements[i].name.as_str())).collect();
    // The moving part of each palette joint (the first group that lists the bone).
    let mut part_of=BTreeMap::<&str,u32>::new();
    for (ordinal,group) in groups.iter().enumerate() {
        for bone in &group.bones {part_of.entry(bone.as_str()).or_insert(ordinal as u32);}
        for (bone, _) in left_out.iter().filter(|(_, root)| **root == group.source_root) {part_of.entry(bone.as_str()).or_insert(ordinal as u32);}
    }
    let joint_part:Vec<Option<u32>>=bind.palette.iter().map(|&i|part_of.get(d.elements[i].name.as_str()).copied()).collect();
    let mut vertices=BodyVertices::default();
    for mesh in surface::mesh_data(d)?.values() {
        for (i,(p,(js,ws))) in mesh.positions.iter().zip(mesh.joints.iter().zip(&mesh.weights)).enumerate() {
            if i%4096==0 {cancel.check()?;}
            vertices.add(*p,js,ws,&body_joint,&joint_part);
        }
    }
    Ok(vertices.finish(groups.iter().map(|g|g.root.clone()).collect(),|j|d.elements[bind.palette[j]].name.clone()))
}
#[cfg(test)]
mod body_vertex_tests {
    use super::*;
    // Palette: joint 0 and 1 belong to the body, 2 and 3 to the first moving
    // part, 4 to the second.
    const BODY_JOINT: [bool; 5] = [true, true, false, false, false];
    const JOINT_PART: [Option<u32>; 5] = [None, None, Some(0), Some(0), Some(1)];
    fn gathered(vertices: &[([f64; 3], &[usize], &[f64])]) -> crate::secondary_auto::Body {
        let mut all = BodyVertices::default();
        for (p, js, ws) in vertices {
            all.add(*p, js, ws, &BODY_JOINT, &JOINT_PART);
        }
        all.finish(vec!["first".into(), "second".into()], |j| format!("joint{j}"))
    }
    #[test]
    fn a_vertex_is_a_body_point_or_the_skin_of_the_moving_bone_that_moves_it_most() {
        let body = gathered(&[
            // Wholly on the body.
            ([0., 0., 0.], &[0, 1], &[0.7, 0.3]),
            // Half on the body: a body point that shares its skin with the part holding most of the rest.
            ([1., 0., 0.], &[0, 2, 4], &[0.5, 0.2, 0.3]),
            ([2., 0., 0.], &[1, 2, 3, 4], &[0.6, 0.15, 0.15, 0.1]),
            // Mostly on moving bones: the skin of the strongest one.
            ([3., 0., 0.], &[0, 2, 3], &[0.3, 0.3, 0.4]),
            ([4., 0., 0.], &[4], &[1.]),
            // Under half on the body, yet a body bone moves it most: neither.
            ([5., 0., 0.], &[0, 2, 4], &[0.4, 0.3, 0.3]),
        ]);
        assert_eq!(body.points, vec![[0., 0., 0.], [1., 0., 0.], [2., 0., 0.]]);
        assert_eq!(body.shared, vec![None, Some(1), Some(0)]);
        assert_eq!(body.parts, vec!["first".to_string(), "second".to_string()]);
        assert_eq!(body.skin, BTreeMap::from([("joint3".to_string(), vec![[3., 0., 0.]]), ("joint4".to_string(), vec![[4., 0., 0.]])]));
        // The body's distance from a place leaves out the skin it shares with that part.
        assert_eq!(body.clearance_apart([2., 0., 0.], "first"), Some(1.));
        assert_eq!(body.clearance_apart([2., 0., 0.], "second"), Some(0.));
    }
    #[test]
    fn body_points_and_skin_are_thinned_evenly_and_stay_in_step() {
        let mut all = BodyVertices::default();
        let count = 2 * BodyVertices::POINTS + 1;
        for i in 0..count {
            // Every other run of three vertices shares its skin with the first part.
            let (js, ws): (&[usize], &[f64]) = if (i / 3) % 2 == 0 { (&[0, 2], &[0.6, 0.4]) } else { (&[0], &[1.]) };
            all.add([i as f64, 0., 0.], js, ws, &BODY_JOINT, &JOINT_PART);
        }
        for i in 0..200 {
            all.add([i as f64, 1., 0.], &[3], &[1.], &BODY_JOINT, &JOINT_PART);
        }
        let body = all.finish(vec!["first".into(), "second".into()], |j| format!("joint{j}"));
        assert_eq!(body.points.len(), count.div_ceil(3));
        assert_eq!(body.points.len(), body.shared.len());
        for (p, shared) in body.points.iter().zip(&body.shared) {
            let i = p[0] as usize;
            assert_eq!(i % 3, 0);
            assert_eq!(*shared, if (i / 3) % 2 == 0 { Some(0) } else { None }, "{i}");
        }
        let skin = &body.skin["joint3"];
        assert_eq!(skin.len(), 50);
        assert!(skin.len() <= crate::secondary_auto::Body::SKIN_SAMPLES);
        assert!(skin.iter().enumerate().all(|(k, p)| p[0] == 4. * k as f64));
    }
}
/// Pieces in a ring round a limb: each is at most this share of the limb's length.
const RING_LENGTH:f64=0.6;
/// Pieces in a ring round a limb: their roots lie within this share of the
/// limb's length of each other along it.
const RING_SPREAD:f64=0.15;
/// The hero limb segment a bone belongs to (itself or an ancestor within four
/// steps): the limb bone and the joint at its far end (an own-arm twin keeps
/// its prefix). Twist bones count as their limb.
fn limb_segment(sk:&deadlock_skeleton::Skeleton,lookup:&BTreeMap<&str,usize>,bone:usize)->Option<(usize,usize)> {
    // The arm bones by the app's names (also a hero's arms named behind one word).
    let arms=deadlock_preparation::own_arms::arm_names(sk);
    let named=|n:String|arms.get(&n).cloned().unwrap_or(n);
    let mut at=bone as i32;
    for _ in 0..5 {
        if at<0 {return None;}
        let name=sk.names[at as usize].as_str();
        let (prefix,rest)=name.strip_prefix("dmb_own_").map_or(("",name),|r|("dmb_own_",r));
        for (seg,next) in [("arm_upper","arm_lower"),("arm_lower","hand"),("leg_upper","leg_lower"),("leg_lower","ankle")] {
            for side in ["L","R"] {
                let limb=named(format!("{seg}_{side}"));
                if rest==limb || rest.strip_prefix(&limb).is_some_and(|t|t.starts_with("_TWIST")) {
                    let a=*lookup.get(format!("{prefix}{limb}").as_str())?;
                    let b=*lookup.get(format!("{prefix}{}",named(format!("{next}_{side}"))).as_str())?;
                    return Some((a,b));
                }
            }
        }
        at=sk.parents[at as usize];
    }
    None
}
/// The moving parts that sit in a ring round a limb: at least three cloth or
/// accessory parts hanging from one limb segment, each no longer than
/// `RING_LENGTH` of the segment, their roots within `RING_SPREAD` of it of each
/// other along it, spread round its axis with no empty sector over half a turn.
/// Each gets a tip travel of half the distance from its tip to the nearer tip
/// of its two neighbours round the limb (the pieces do not collide with each
/// other, so this keeps them from swinging through each other).
fn ring_pieces(groups:&[Group],parts:Option<&[crate::parts::Part]>,still:&BTreeSet<String>,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState,lookup:&BTreeMap<&str,usize>)->BTreeMap<String,f64> {
    let Some(parts)=parts else {return BTreeMap::new()};
    let pos=|i:usize|->[f64;3] {std::array::from_fn(|r|state.world[i][r][3])};
    let mut limbs:BTreeMap<(usize,usize),Vec<usize>>=BTreeMap::new();
    for (k,(g,p)) in groups.iter().zip(parts).enumerate() {
        if still.contains(&g.source_root) || !matches!(p.kind,crate::parts::Kind::Cloth|crate::parts::Kind::Accessory) {continue;}
        let Some(&anchor)=lookup.get(g.anchor.as_str()) else {continue};
        if let Some(limb)=limb_segment(sk,lookup,anchor) {limbs.entry(limb).or_default().push(k);}
    }
    let mut out=BTreeMap::new();
    for ((a,b),members) in limbs {
        if members.len()<3 {continue;}
        let (pa,pb)=(pos(a),pos(b));
        let length=norm(sub(pb,pa));
        if length<1e-6 {continue;}
        let axis=sub(pb,pa).map(|v|v/length);
        let dot=|u:[f64;3],v:[f64;3]|u[0]*v[0]+u[1]*v[1]+u[2]*v[2];
        let cross=|u:[f64;3],v:[f64;3]|[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];
        let mut reference=cross(axis,[0.,0.,1.]);
        if norm(reference)<1e-6 {reference=cross(axis,[1.,0.,0.]);}
        let reference=reference.map(|v|v/norm(reference));
        let second=cross(axis,reference);
        let tip=|k:usize|pos(lookup[parts[k].weighted_chain.last().unwrap_or(&groups[k].root).as_str()]);
        let along:Vec<f64>=members.iter().map(|&k|dot(sub(pos(lookup[groups[k].root.as_str()]),pa),axis)).collect();
        // One ring: the roots sit at about one place along the limb.
        if along.iter().cloned().fold(f64::MIN,f64::max)-along.iter().cloned().fold(f64::MAX,f64::min)>RING_SPREAD*length {continue;}
        let mut ring:Vec<(f64,usize)>=members.iter().map(|&k|{
            let w=sub(pos(lookup[groups[k].root.as_str()]),pa);
            let t=dot(w,axis);
            let r=sub(w,axis.map(|v|v*t));
            (dot(r,second).atan2(dot(r,reference)).to_degrees(),k)
        }).collect();
        ring.sort_by(|x,y|x.0.total_cmp(&y.0));
        let n=ring.len();
        let empty=(0..n).map(|i|if i+1<n {ring[i+1].0-ring[i].0} else {ring[0].0+360.-ring[i].0}).fold(0f64,f64::max);
        if empty>180. || members.iter().any(|&k|parts[k].chain_length_inches>RING_LENGTH*length) {continue;}
        for i in 0..n {
            let k=ring[i].1;
            let gap=norm(sub(tip(k),tip(ring[(i+1)%n].1))).min(norm(sub(tip(k),tip(ring[(i+n-1)%n].1))));
            out.insert(groups[k].source_root.clone(),gap*0.5);
        }
    }
    out
}
/// A ring piece's travel limits: its root held on the limb when the piece has
/// two weighted joints or more (`HELD_ROOT_TRAVEL`, kept after Fine-tune),
/// every other bone `tip_travel` scaled by its distance from the root against
/// the tip's, never below twice the held root's limit.
#[allow(clippy::too_many_arguments)]
fn ring_travel(group:&Group,part:&crate::parts::Part,lookup:&BTreeMap<&str,usize>,state:&transforms::BindState,slots:&BTreeMap<&str,usize>,s:&Surface,part_maps:&mut [crate::secondary_auto::Maps],before:usize,tip_travel:f64,caps:&mut BTreeMap<usize,crate::secondary_auto::TravelCap>) {
    let pos=|n:&str|->[f64;3] {std::array::from_fn(|r|state.world[lookup[n]][r][3])};
    let root=pos(&group.root);
    let held=part.weighted_chain.len()>=2;
    let reach=norm(sub(pos(part.weighted_chain.last().unwrap_or(&group.root)),root));
    let names:BTreeMap<usize,&str>=group.bones.iter().filter_map(|b|slots.get(b.as_str()).map(|&i|(i,b.as_str()))).collect();
    for i in before..part_maps.len() {
        if !s.enabled[i] {continue;}
        let Some((&slot,_))=s.influences[i].iter().next() else {continue};
        let Some(&bone)=names.get(&slot) else {continue};
        if bone==group.root && held {
            part_maps[i][4]=crate::secondary_auto::HELD_ROOT_TRAVEL;
            caps.insert(slot,crate::secondary_auto::TravelCap::Held);
        } else {
            let share=if reach>1e-6 {(norm(sub(pos(bone),root))/reach).clamp(0.,1.)} else {1.};
            part_maps[i][4]=(tip_travel*share).max(2.*crate::secondary_auto::HELD_ROOT_TRAVEL);
        }
    }
}
/// With `cloth_switches` hanging_pieces: the reach (inches from its root to
/// its farthest bone) of a long piece that moves as a hanging piece
/// ([`hang_loose`]), or `None`. Such a piece is plain cloth without strips of
/// its own, or an accessory typed only by the last fallback (nothing named or
/// shaped it; an ornament or board named so stays firm); it reaches at least
/// `parts::STRIP_REACH` torso lengths (head to pelvis), as a long strip does,
/// and its lowest bone hangs below its root by at least
/// `wider_detection::LIMB_HANG_SHARE` of that reach, so a piece modelled
/// standing out (a collar, a blade, a chain laid out level) keeps its values.
/// Below is along the model's up axis: the world axis its pelvis-to-head line
/// runs closest to (z for a prepared model, as gravity and the wider
/// detection's hang test), not that line itself, which leans with the pose.
/// With the plain cloth pose pull (0.75 to 0.5) or the accessory one (0.65 to
/// 0.35), drag 0.15 and no travel limit, such a piece follows its modelled
/// pose: two unnamed streamers hung on a model's forearms stood out from the
/// arm and barely swung, as did coat panels hung from a chest and long scarves
/// hung from the upper arms.
pub(crate) fn hanging_reach(group:&Group,part:&crate::parts::Part,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState,lookup:&BTreeMap<&str,usize>)->Option<f64> {
    let (reach,below,torso)=hang_measure(group,part,sk,state,lookup)?;
    (reach>=crate::parts::STRIP_REACH*torso&&below>=deadlock_preparation::wider_detection::LIMB_HANG_SHARE*reach).then_some(reach)
}
/// The places of the hero's head and pelvis on the skeleton `sk` (`lookup`:
/// its bones by name), found as the arms are (`hero_bones::HeroBones`: the
/// plain name, else the body role, else the one bone behind one word), or
/// `None` without either. The pelvis is the body role's, the bone Prepare
/// model puts the model's hips on: on a hero with a second pelvis behind a
/// word (Baba's `baba_pelvis`, under her bench) the plain one.
pub(crate) fn head_and_pelvis(sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState,lookup:&BTreeMap<&str,usize>)->Option<([f64;3],[f64;3])> {
    let hero=deadlock_preparation::hero_bones::HeroBones::new(sk);
    let at=|name:&str|->Option<[f64;3]> {let &i=lookup.get(hero.name(name)?)?;Some(std::array::from_fn(|r|state.world[i][r][3]))};
    Some((at("head")?,at("pelvis")?))
}
/// A plain piece's reach, how far its lowest bone hangs below its root (both
/// in inches, below along the model's up axis) and the torso length (head to
/// pelvis, [`head_and_pelvis`]), or `None` for any other piece or without a
/// torso to measure by.
fn hang_measure(group:&Group,part:&crate::parts::Part,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState,lookup:&BTreeMap<&str,usize>)->Option<(f64,f64,f64)> {
    use crate::parts::Kind;
    let plain=part.kind==Kind::Cloth||(part.kind==Kind::Accessory&&crate::parts::typed_by_fallback(false,part.kind,&part.reason));
    if !plain||!part.strips.is_empty() {return None;}
    let pos=|i:usize|->[f64;3] {std::array::from_fn(|r|state.world[i][r][3])};
    let (head,pelvis)=head_and_pelvis(sk,state,lookup)?;
    let spine=sub(head,pelvis);
    let torso=norm(spine);
    if torso<=1e-4 {return None;}
    let axis=(0..3).max_by(|&a,&b|spine[a].abs().total_cmp(&spine[b].abs())).unwrap_or(2);
    let up:[f64;3]=std::array::from_fn(|r|if r==axis {spine[r].signum()} else {0.});
    let root=pos(*lookup.get(group.root.as_str())?);
    let (mut reach,mut below)=(0f64,0f64);
    for bone in &group.bones {
        let p=pos(*lookup.get(bone.as_str())?);
        reach=reach.max(norm(sub(p,root)));
        below=below.max(crate::surface_geometry::dot(sub(root,p),up));
    }
    Some((reach,below,torso))
}
/// With `cloth_switches` hanging_pieces: a piece hung on an arm whose lowest
/// bone hangs below its root by at least this share of its reach is a piece
/// that hangs straight down ([`hanging_straight`])...
pub(crate) const STRAIGHT_HANG_SHARE: f64 = 0.9;
/// ...when it reaches at least this share of the torso (head to pelvis), so
/// short cuffs and tags round a forearm keep their values.
pub(crate) const STRAIGHT_HANG_REACH: f64 = 0.25;
/// With `cloth_switches` hanging_pieces: the reach of a piece hung on an arm
/// that hangs nearly straight down ([`STRAIGHT_HANG_SHARE`]) without being
/// long ([`STRAIGHT_HANG_REACH`] of the torso is enough), or `None`. It moves
/// as a hanging piece does ([`hang_loose`]), also when it hangs among the
/// short pieces of a ring round the limb. With the accessory pull of 0.65 to
/// 0.35 and the ring's flat travel limit of about an inch, a model's two long
/// sleeve drapes, a third of a torso long, kept the same angle to the arm in
/// every pose.
pub(crate) fn hanging_straight(group:&Group,part:&crate::parts::Part,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState,lookup:&BTreeMap<&str,usize>)->Option<f64> {
    if !arm_anchor(&group.anchor,sk) {return None;}
    let (reach,below,torso)=hang_measure(group,part,sk,state,lookup)?;
    (reach>=STRAIGHT_HANG_REACH*torso&&below>=STRAIGHT_HANG_SHARE*reach).then_some(reach)
}
/// With `cloth_switches` hanging_pieces: the reach of a piece that moves as a
/// hanging piece ([`hang_loose`]): a long one that hangs ([`hanging_reach`];
/// not a piece of a ring round a limb, `in_ring`), or one hung on an arm that
/// hangs straight down ([`hanging_straight`], also in a ring).
pub(crate) fn hanging_piece(group:&Group,part:&crate::parts::Part,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState,lookup:&BTreeMap<&str,usize>,in_ring:bool)->Option<f64> {
    let long=if in_ring {None} else {hanging_reach(group,part,sk,state,lookup)};
    long.or_else(||hanging_straight(group,part,sk,state,lookup))
}
/// The hanging pieces ([`hanging_piece`]) among `groups` with their reach, by
/// place: parts that move (not still, not a long skirt's), a piece of a ring
/// round a limb only when it hangs straight down from an arm.
#[allow(clippy::too_many_arguments)]
fn hanging_pieces(groups:&[Group],parts:&[crate::parts::Part],still:&BTreeSet<String>,long_skirt:Option<&crate::long_skirt::Plan>,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState,lookup:&BTreeMap<&str,usize>,rings:&BTreeMap<String,f64>)->BTreeMap<usize,f64> {
    groups.iter().enumerate()
        .filter(|(_,g)|!still.contains(&g.source_root)&&long_skirt.and_then(|plan|plan.group(&g.source_root)).is_none())
        .filter_map(|(o,g)|hanging_piece(g,&parts[o],sk,state,lookup,rings.contains_key(&g.source_root)).map(|r|(o,r)))
        .collect()
}
/// A piece's columns: each line of its weighted joints from its root joint to
/// a joint with none below it (a joint's parent is the nearest weighted joint
/// above it), root first. A piece that branches (a sleeve whose columns hang
/// side by side from one joint) has one column per branch. A piece whose root
/// joint carries no mesh, or whose weighted joints do not all hang from it, has
/// none: the compiler ties a column to the body at its root joint.
pub(crate) fn columns(sk:&deadlock_skeleton::Skeleton,group:&Group)->Vec<Vec<String>> {
    let lookup=sk.indices();
    let used:BTreeSet<&str>=group.weighted_bones.iter().map(String::as_str).collect();
    let mut children=BTreeMap::<&str,Vec<&str>>::new();
    let mut tops=vec![];
    for name in group.bones.iter().map(String::as_str).filter(|n|used.contains(n)) {
        let Some(&i)=lookup.get(name) else {return vec![]};
        let mut at=sk.parents[i];
        while at>=0&&!used.contains(sk.names[at as usize].as_str()) {at=sk.parents[at as usize];}
        if at>=0 {children.entry(sk.names[at as usize].as_str()).or_default().push(name);} else {tops.push(name);}
    }
    let [top]=tops[..] else {return vec![]};
    if top!=group.root {return vec![];}
    let mut out=vec![];
    let mut todo=vec![vec![top]];
    while let Some(path)=todo.pop() {
        match children.get(path[path.len()-1]) {
            Some(next) => for &c in next.iter().rev() {let mut p=path.clone();p.push(c);todo.push(p);},
            None => out.push(path.iter().map(|n|n.to_string()).collect()),
        }
    }
    out
}
/// With `cloth_switches` hanging_bends: the columns ([`columns`]) of every
/// piece hung on an arm that hangs ([`hanging_pieces`]), of at least three
/// joints, for bend limits after compile as a streamer has
/// (`sheet_stability`: each joint bends at most 35 degrees beyond its rest
/// bend, and a tether from the point it hangs from keeps each joint within the
/// column's own length). Such a piece's columns have only the links between
/// neighbouring joints; with a weak pull they crumple onto themselves when the
/// arm swings (the thin sheets on a model's upper arms, a model's forearm
/// sleeves). Pieces that seams tie to cloth that does not hang
/// ([`seam_held`]) are left out: those hold their shape through the seams,
/// and a cape's columns move no better with them than with its seams alone.
#[allow(clippy::too_many_arguments)]
fn hanging_columns(groups:&[Group],parts:&[crate::parts::Part],still:&BTreeSet<String>,long_skirt:Option<&crate::long_skirt::Plan>,seams:&[[String;2]],sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState)->Vec<Vec<String>> {
    let lookup=sk.indices();
    let rings=ring_pieces(groups,Some(parts),still,sk,state,&lookup);
    let hanging=hanging_pieces(groups,parts,still,long_skirt,sk,state,&lookup,&rings);
    let held=seam_held(groups,&hanging.keys().copied().collect(),seams);
    hanging.keys()
        .filter(|&&o|arm_anchor(&groups[o].anchor,sk)&&!held.contains(&o))
        .flat_map(|&o|columns(sk,&groups[o]))
        .filter(|c|c.len()>=3)
        .collect()
}
/// With `cloth_switches` arm_seams: the pieces hung on an arm that hang
/// ([`hanging_pieces`]; a long skirt's groups never), by place in `groups`.
fn arm_hanging(groups:&[Group],parts:&[crate::parts::Part],still:&BTreeSet<String>,long_skirt:Option<&crate::long_skirt::Plan>,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState)->BTreeSet<usize> {
    let lookup=sk.indices();
    let rings=ring_pieces(groups,Some(parts),still,sk,state,&lookup);
    hanging_pieces(groups,parts,still,long_skirt,sk,state,&lookup,&rings).into_keys().filter(|&o|arm_anchor(&groups[o].anchor,sk)).collect()
}
/// With `cloth_switches` sheet_roll or strip_roll: the hanging pieces
/// ([`hanging_pieces`]) by place in `groups`.
fn roll_pieces(groups:&[Group],parts:&[crate::parts::Part],still:&BTreeSet<String>,long_skirt:Option<&crate::long_skirt::Plan>,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState)->BTreeSet<usize> {
    let lookup=sk.indices();
    let rings=ring_pieces(groups,Some(parts),still,sk,state,&lookup);
    hanging_pieces(groups,parts,still,long_skirt,sk,state,&lookup,&rings).into_keys().collect()
}
/// With `cloth_switches` sheet_roll: a frame for each joint of a hanging piece
/// ([`roll_pieces`]) that a column seam joins to a joint of a hanging piece,
/// taken as a sheet's (`sheets::frames`): its length to its nearest seamed
/// child in its column (or from its parent), its width between the seamed
/// joints beside it. Each joint took its turn from its own ring of three
/// points a fraction of an inch wide, which nothing stops rolling about its
/// column; the columns beside it cannot roll with it. Joints a twist
/// protection chain holds (`chains`) keep it, and so do the joints the
/// upper-garment rule restrains (`restrained`), as the strips' chains leave
/// them: that restraint needs each such joint's own fit
/// (`attachment_limits`), so such a joint gets no frame. The build fits each
/// frame after the others and leaves a joint whose frame does not hold with
/// its own turn (`sheet_stability::Plan::seamed_frames`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn roll_frames(groups:&[Group],parts:&[crate::parts::Part],still:&BTreeSet<String>,long_skirt:Option<&crate::long_skirt::Plan>,seams:&[[String;2]],chains:&[deadlock_cloth::generated::roll_lock::Chain],restrained:&BTreeSet<String>,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState)->Vec<deadlock_cloth::generated::sheet_frames::Frame> {
    if seams.is_empty() {return vec![];}
    let hanging=roll_pieces(groups,parts,still,long_skirt,sk,state);
    let locked:BTreeSet<&str>=chains.iter().flat_map(|c|c.bones.iter().map(String::as_str)).collect();
    frames_among(groups,&hanging,seams,&locked,restrained,sk,state)
}
/// The frames ([`roll_frames`]) of the joints of `pieces` that a column seam
/// joins to a joint of `pieces`, neither of them `held`.
fn frames_among(groups:&[Group],pieces:&BTreeSet<usize>,seams:&[[String;2]],held:&BTreeSet<&str>,restrained:&BTreeSet<String>,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState)->Vec<deadlock_cloth::generated::sheet_frames::Frame> {
    let owner:BTreeMap<&str,usize>=groups.iter().enumerate().flat_map(|(o,g)|g.weighted_bones.iter().map(move|b|(b.as_str(),o))).collect();
    let links:Vec<crate::long_skirt::Link>=seams.iter()
        .filter(|s|s.iter().all(|b|owner.get(b.as_str()).is_some_and(|o|pieces.contains(o))&&!held.contains(b.as_str())))
        .map(|s|crate::long_skirt::Link{bones:s.clone(),supporting_render_triangles:0}).collect();
    let sheet:BTreeSet<String>=links.iter().flat_map(|l|l.bones.iter().cloned()).collect();
    let lookup=sk.indices();
    let pos=|i:usize|->[f64;3] {std::array::from_fn(|r|state.world[i][r][3])};
    crate::sheets::frames(&links,&sheet,&lookup,&sk.parents,&sk.names,&pos).into_iter().filter(|f|!restrained.contains(&f.bone)).collect()
}
/// With `cloth_switches` strip_roll: twist protection (`roll_lock`) for the
/// columns ([`columns`]) of the hanging pieces ([`roll_pieces`]) and of hair
/// parts, on their joints that no chain (`chains`) and no frame (`frames`,
/// [`roll_frames`]) holds yet: each unheld run of joints of a
/// column, from the body bone the piece hangs from. Such a joint swings with
/// the cloth but takes its roll from that bone, as a streamer's and a hair
/// strand's joints do; a lone unheld joint takes its line from the joint
/// above it. Each chain is optional: a column with no well-placed reference on
/// that bone keeps its own turn (`roll_lock::Proof::skipped`). The joints the
/// upper-garment rule restrains (`restrained`) are left out, as the strips'
/// chains leave them: that restraint needs each such joint's own fit.
#[allow(clippy::too_many_arguments)]
pub(crate) fn roll_chains(groups:&[Group],parts:&[crate::parts::Part],still:&BTreeSet<String>,long_skirt:Option<&crate::long_skirt::Plan>,frames:&[deadlock_cloth::generated::sheet_frames::Frame],chains:&[deadlock_cloth::generated::roll_lock::Chain],restrained:&BTreeSet<String>,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState)->Vec<deadlock_cloth::generated::roll_lock::Chain> {
    let hanging=roll_pieces(groups,parts,still,long_skirt,sk,state);
    let pieces:BTreeSet<usize>=(0..groups.len()).filter(|&o|!still.contains(&groups[o].source_root)&&(hanging.contains(&o)||parts[o].kind==crate::parts::Kind::Hair)).collect();
    chains_among(groups,&pieces,frames,chains,restrained,sk,columns)
}
/// Twist protection ([`roll_chains`]) for each unheld run of joints of the
/// columns (`columns_of`) of `pieces`.
fn chains_among(groups:&[Group],pieces:&BTreeSet<usize>,frames:&[deadlock_cloth::generated::sheet_frames::Frame],chains:&[deadlock_cloth::generated::roll_lock::Chain],restrained:&BTreeSet<String>,sk:&deadlock_skeleton::Skeleton,columns_of:fn(&deadlock_skeleton::Skeleton,&Group)->Vec<Vec<String>>)->Vec<deadlock_cloth::generated::roll_lock::Chain> {
    let held:BTreeSet<&str>=chains.iter().flat_map(|c|c.bones.iter().map(String::as_str)).chain(frames.iter().map(|f|f.bone.as_str())).chain(restrained.iter().map(String::as_str)).collect();
    let mut claimed=BTreeSet::new();
    let mut out=vec![];
    for (o,group) in groups.iter().enumerate() {
        if !pieces.contains(&o) {continue;}
        for column in columns_of(sk,group) {
            let mut run:Vec<String>=vec![];
            for bone in column.into_iter().chain([String::new()]) {
                if !bone.is_empty() && !held.contains(bone.as_str()) && claimed.insert(bone.clone()) {run.push(bone);continue;}
                if !run.is_empty() {
                    out.push(deadlock_cloth::generated::roll_lock::Chain{anchor:group.anchor.clone(),bones:std::mem::take(&mut run),per_joint_reference:true,optional:true});
                }
                run.clear();
            }
        }
    }
    out
}
/// With `cloth_switches` roll_everywhere: the pieces built of columns that
/// move (hair, streamers, tails, plain cloth, long skirts, sheets and
/// accessories; not ears, breasts, butts, charms or rigid pieces), by place in
/// `groups`, whether or not the hanging rules pick them
/// ([`hanging_pieces`]): a short skirt panel, a cape panel that hangs at a
/// slant or round the arm, a chain that lies along the body.
fn roll_everywhere_pieces(groups:&[Group],parts:&[crate::parts::Part],still:&BTreeSet<String>)->BTreeSet<usize> {
    use crate::parts::Kind;
    (0..groups.len()).filter(|&o|!still.contains(&groups[o].source_root)&&matches!(parts[o].kind,Kind::Hair|Kind::Streamer|Kind::Tail|Kind::Cloth|Kind::LongSkirt|Kind::Sheet|Kind::Accessory)).collect()
}
/// With `cloth_switches` roll_everywhere: a piece's columns for its roll, as
/// [`columns`] gives them, also when its root joint carries no mesh or its
/// weighted joints hang from it in several lines: each weighted joint whose
/// nearest weighted joint above it is outside the piece starts its own
/// columns, when it hangs from the piece's root joint. An unweighted joint
/// between two weighted ones is passed over, as twist protection allows.
pub(crate) fn roll_columns(sk:&deadlock_skeleton::Skeleton,group:&Group)->Vec<Vec<String>> {
    let lookup=sk.indices();
    let Some(&root)=lookup.get(group.root.as_str()) else {return vec![]};
    let used:BTreeSet<&str>=group.weighted_bones.iter().map(String::as_str).collect();
    let under_root=|mut at:i32|{while at>=0 {if at as usize==root {return true;} at=sk.parents[at as usize];} false};
    let mut children=BTreeMap::<&str,Vec<&str>>::new();
    let mut tops=vec![];
    for name in group.bones.iter().map(String::as_str).filter(|n|used.contains(n)) {
        let Some(&i)=lookup.get(name) else {continue};
        let mut at=sk.parents[i];
        while at>=0&&!used.contains(sk.names[at as usize].as_str()) {at=sk.parents[at as usize];}
        if at>=0 {children.entry(sk.names[at as usize].as_str()).or_default().push(name);}
        else if under_root(i as i32) {tops.push(name);}
    }
    let mut out=vec![];
    for top in tops {
        let mut todo=vec![vec![top]];
        while let Some(path)=todo.pop() {
            match children.get(path[path.len()-1]) {
                Some(next) => for &c in next.iter().rev() {let mut p=path.clone();p.push(c);todo.push(p);},
                None => out.push(path.iter().map(|n|n.to_string()).collect()),
            }
        }
    }
    out
}
/// With `cloth_switches` roll_everywhere: the frames and the twist protection
/// that `sheet_roll` and `strip_roll` give the hanging pieces, given to every
/// piece built of columns, the hanging ones included ([`roll_everywhere_pieces`],
/// [`roll_columns`]) on its joints that nothing holds yet: a frame where a
/// column seam joins a joint to the column beside it, a chain from the body
/// bone the piece hangs from elsewhere. The frames (`frames`) and chains
/// (`chains`) made before stay as they are; these come after them. A long
/// skirt's own frames keep their joints. As with the two switches, every
/// frame and chain is optional and the joints the upper-garment rule
/// restrains are left out.
#[allow(clippy::too_many_arguments)]
pub(crate) fn roll_everywhere(groups:&[Group],parts:&[crate::parts::Part],still:&BTreeSet<String>,long_skirt:Option<&crate::long_skirt::Plan>,seams:&[[String;2]],frames:&[deadlock_cloth::generated::sheet_frames::Frame],chains:&[deadlock_cloth::generated::roll_lock::Chain],restrained:&BTreeSet<String>,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState)->(Vec<deadlock_cloth::generated::sheet_frames::Frame>,Vec<deadlock_cloth::generated::roll_lock::Chain>) {
    let pieces=roll_everywhere_pieces(groups,parts,still);
    let own:BTreeSet<&str>=long_skirt.iter().flat_map(|p|p.stability.frames.iter().map(|f|f.bone.as_str())).collect();
    let framed:BTreeSet<&str>=frames.iter().map(|f|f.bone.as_str()).collect();
    let held:BTreeSet<&str>=chains.iter().flat_map(|c|c.bones.iter().map(String::as_str)).chain(own.iter().copied()).collect();
    let more:Vec<_>=if seams.is_empty() {vec![]} else {
        frames_among(groups,&pieces,seams,&held,restrained,sk,state).into_iter().filter(|f|!framed.contains(f.bone.as_str())).collect()
    };
    let all:Vec<_>=frames.iter().chain(&more).cloned().collect();
    let kept:BTreeSet<String>=restrained.iter().cloned().chain(own.iter().map(|b|b.to_string())).collect();
    let chains=chains_among(groups,&pieces,&all,chains,&kept,sk,roll_columns);
    (more,chains)
}
/// With `cloth_switches` hanging_pieces: a hanging piece's travel limit on an
/// arm or the torso, in distances of its bone from the piece's root (with a
/// pose pull fading toward the hem it reaches the hang from a piece modelled
/// hanging, and swings about 60 degrees from it).
pub(crate) const HANG_TRAVEL: f64 = 1.0;
/// With `cloth_switches` hanging_pieces: the drag of a hanging piece on an arm...
pub(crate) const HANG_ARM_DRAG: f64 = 0.15;
/// With `cloth_switches` hanging_bends: the least pose pull of a hanging
/// piece's point on an arm (Softer: 0.7 × this). With bend links alone such a
/// sheet stayed unfolded but trailed up above the arm in a fall, about 2 ft
/// at its hem, and took over 8 s to settle; with this floor it lifts about
/// 11 in and settles in about 2 s.
pub(crate) const HANG_ARM_BEND_FLOOR: f64 = 0.30;
/// ...and on the torso ([`torso_anchor`]).
pub(crate) const HANG_TORSO_DRAG: f64 = 0.2;
/// With `cloth_switches` hanging_pieces: the least pose pull of a hanging
/// piece on the torso, before its movement setting.
pub(crate) const HANG_PULL_FLOOR: f64 = 0.1;
/// A body attachment on the torso of the hero skeleton `sk`: the pelvis, a
/// spine bone or a collarbone. A hero whose torso bones carry other names
/// (behind one word) is read by `hero_bones::HeroBones` (the pelvis of its body
/// role, its spine bones, its collarbones); only a bone found there whose name
/// differs from the plain one is added, so a copy behind a word beside the
/// plain names (a second creature) is never a torso anchor.
pub(crate) fn torso_anchor(anchor: &str, sk: &deadlock_skeleton::Skeleton) -> bool {
    let plain = anchor.to_ascii_lowercase();
    if plain == "pelvis" || plain.starts_with("spine_") || plain.starts_with("clavicle_") {
        return true;
    }
    let hero = deadlock_preparation::hero_bones::HeroBones::new(sk);
    hero.name("pelvis").is_some_and(|bone| bone != "pelvis" && anchor == bone)
        || hero.spine().into_iter().map(|i| sk.names[i].as_str()).any(|bone| !bone.starts_with("spine_") && anchor == bone)
        || ["clavicle_L", "clavicle_R"].into_iter().filter_map(|name| hero.name(name).filter(|bone| bone != &name))
            .any(|bone| anchor == bone || anchor.starts_with(&format!("{bone}_")))
}
/// With `cloth_switches` split_pull: the position pull (the share of the way
/// to its pose a point moves each step, the compiled vertex attraction) and the
/// force pull (the compiled force attraction), each at the root and at the
/// hem, of a hanging piece on an arm, as the game's own heroes give their
/// sleeves (32 in, five joints)...
pub(crate) const HERO_ARM_PULLS: [[f64; 2]; 2] = [[0.52, 0.06], [0.51, 0.006]];
/// ...and of a hanging piece on the torso and a seam-held piece's tail, as a
/// hero's scarf.
pub(crate) const HERO_STRIP_PULLS: [[f64; 2]; 2] = [[0.22, 0.047], [0.216, 0.008]];
/// Both pulls fall from the root's value to the hem's as (1 − t) to this
/// power (t: 0 at the root, 1 at the hem); a hero's fall within the first
/// half of the piece.
pub(crate) const HERO_PULL_FALL: i32 = 4;
/// The highest pose pull the recipe writes: a pull of 1 or more is a fixed
/// point to the colliders' clearance and the source springs.
pub(crate) const HERO_GOAL_CAP: f64 = 0.95;
/// With `cloth_switches` point_radius: the collision radius in inches of a
/// point of a piece on an arm (a hero's sleeves: 0.5), on the torso (a coat's
/// panels: 1.0) and of a tail (a hero's scarf: 1.5 to 2.5), by [`HeroPiece`].
pub(crate) const HERO_RADIUS: [f64; 3] = [0.5, 1.0, 1.5];
/// With `cloth_switches` point_friction: friction against the capsules (the
/// heroes': 0.1 to 1).
pub(crate) const HERO_FRICTION: f64 = 0.1;
/// With `cloth_switches` strip_gravity: the gravity scale of a piece on an arm
/// and of a tail (the heroes' long hanging pieces: 3 to 6). The lowest: these
/// pieces are longer than a hero's sleeve and keep their travel limits.
pub(crate) const STRIP_GRAVITY: f64 = 3.;
/// With `cloth_switches` middle_recipe: the share of the way from the values
/// the hanging rules give a point to the hero recipe's that [`hero_recipe`]
/// goes. With the whole way the pieces swung too loosely and folded over
/// themselves; with none they stood stiff. Half: the compiled position and
/// force pulls each halfway ([`middle_pulls`]), half the drag, twice the
/// gravity where the recipe gives three times.
pub(crate) const MIDDLE_SHARE: f64 = 0.5;
/// [`MIDDLE_SHARE`] of the way from `from` to `to`.
pub(crate) fn middle(from: f64, to: f64) -> f64 {
    from + (to - from) * MIDDLE_SHARE
}
/// The pose pull and goal damping ([`split_pull`]) whose compiled position
/// and force pulls (`preview_cloth::pulls`) lie [`MIDDLE_SHARE`] of the way
/// from those of `from` to those of `to` (each a pull and its goal damping).
/// A row's own pull, without goal damping, compiles to one pull for both.
pub(crate) fn middle_pulls(from: (f64, f64), to: (f64, f64)) -> (f64, f64) {
    let (a, b) = (crate::preview_cloth::pulls(from.0, from.1), crate::preview_cloth::pulls(to.0, to.1));
    split_pull(middle(a.0, b.0), middle(a.1, b.1))
}
/// The pose pull (goal strength) and goal damping that compile to a position
/// pull `position` and a force pull `force` (at most `position`). The
/// compiler turns a pull g and a goal damping d into, with k = g² and
/// c = 2·g·d, a position pull (k + c) / (1 + k + c) and a force pull
/// k / (1 + k + c) (g 0.08 with d 0.36 compiles to 0.060 and 0.006; without
/// goal damping both are g² / (1 + g²)). The pull stays at most
/// [`HERO_GOAL_CAP`]; the goal damping then keeps the position pull.
pub(crate) fn split_pull(position: f64, force: f64) -> (f64, f64) {
    let position = position.clamp(0., 0.99);
    let s = 1. / (1. - position);
    let k = (force.clamp(0., position) * s).min(HERO_GOAL_CAP * HERO_GOAL_CAP);
    let g = k.sqrt();
    let c = (position * s - k).max(0.);
    (g, if g > 0. { c / (2. * g) } else { 0. })
}
/// The pieces the hero recipe ([`hero_recipe`]) builds, by where they hang.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeroPiece {
    /// A hanging piece on an arm (sleeves, arm sheets and scarves).
    Arm = 0,
    /// A hanging piece on the torso (a coat's panels).
    Torso = 1,
    /// The tail of a seam-held piece (a long cloth below a skirt).
    Tail = 2,
}
/// The hero recipe, with its switches (`cloth_switches` split_pull,
/// hero_damping, point_radius, point_friction, strip_gravity), on one moving
/// point (`point`, its row `row`) of a piece the hanging rules single out, at
/// its share `t` of the piece (0 at the root, 1 at the hem):
/// - split_pull: the pose pull and goal damping ([`split_pull`]) of the
///   heroes' position and force pulls at `t` ([`HERO_ARM_PULLS`] on an arm,
///   [`HERO_STRIP_PULLS`] elsewhere); Stiffer adds 0.25 to the pull, Softer
///   takes 70% of it, as on an arm strip;
/// - hero_damping: no drag (Stiffer keeps its 0.05);
/// - strip_gravity: [`STRIP_GRAVITY`] on an arm piece and a tail;
/// - point_radius and point_friction: [`HERO_RADIUS`] and [`HERO_FRICTION`]
///   in `extras`.
///
/// With `cloth_switches` middle_recipe the pull, drag and gravity go only
/// [`MIDDLE_SHARE`] of the way from the row's own values (the hanging rules')
/// to those ([`middle`]); the radius and friction are written whole.
///
/// Every other value of the row stays. The game's heroes build every such
/// piece so (damping 0, a force pull far below the position pull, a collision
/// radius on 90% of points, friction, heavier gravity on long strips); one
/// pull for both with damping leaves a piece either folded or stiff.
pub(crate) fn hero_recipe(row: &mut crate::secondary_auto::Maps, extras: &mut BTreeMap<usize, crate::secondary_auto::Extras>, point: usize, piece: HeroPiece, t: f64, choice: Option<&str>, on: crate::cloth_switches::Switches) {
    let mut extra = extras.get(&point).copied().unwrap_or_default();
    if on.split_pull {
        let [position, force] = if piece == HeroPiece::Arm { HERO_ARM_PULLS } else { HERO_STRIP_PULLS };
        let at = |v: [f64; 2]| v[1] + (v[0] - v[1]) * (1. - t.clamp(0., 1.)).powi(HERO_PULL_FALL);
        let (goal, damping) = split_pull(at(position), at(force));
        let goal = match choice {
            Some("stiff") => (goal + 0.25).min(HERO_GOAL_CAP),
            Some("soft") => (goal * 0.7).max(0.01),
            _ => goal,
        };
        (row[0], extra[0]) = if on.middle_recipe { middle_pulls((row[0], extra[0]), (goal, damping)) } else { (goal, damping) };
    }
    if on.hero_damping {
        let drag = if choice == Some("stiff") { 0.05 } else { 0. };
        row[1] = if on.middle_recipe { middle(row[1], drag) } else { drag };
    }
    if on.strip_gravity && piece != HeroPiece::Torso {
        row[3] = if on.middle_recipe { middle(row[3], STRIP_GRAVITY) } else { STRIP_GRAVITY };
    }
    if on.point_radius {
        extra[1] = HERO_RADIUS[piece as usize];
    }
    if on.point_friction {
        extra[2] = HERO_FRICTION;
    }
    if extra.iter().any(|v| *v > 0.) {
        extras.insert(point, extra);
    }
}
/// With `cloth_switches` hanging_pieces: the hanging pieces (`hanging`, by
/// place in `groups`) that seams between cloth columns
/// (`fabric_cohesion::column_seams`, by bone pairs) tie, directly or through
/// other hanging pieces, to a piece that does not hang. Such a piece keeps the
/// values of its part ([`hang_loose`] leaves it alone): a loosened piece swings
/// far from its firm neighbours while the seam links hold them together, so the
/// links stretch to several times their length and the cloth tears; loosening
/// only the rows below the seamed ones leaves those rows overstretched and the
/// weakly pulled piece swinging. Pieces seamed only to each other (a coat's
/// panels) hang together.
fn seam_held(groups:&[Group],hanging:&BTreeSet<usize>,seams:&[[String;2]])->BTreeSet<usize> {
    if hanging.is_empty()||seams.is_empty() {return BTreeSet::new();}
    let owner:BTreeMap<&str,usize>=groups.iter().enumerate().flat_map(|(o,g)|g.bones.iter().map(move|b|(b.as_str(),o))).collect();
    // Pieces joined by seams, as sets: each place points toward its set's first.
    let mut joined:Vec<usize>=(0..groups.len()).collect();
    fn first(joined:&mut [usize],mut at:usize)->usize {
        while joined[at]!=at {joined[at]=joined[joined[at]];at=joined[at];}
        at
    }
    for [a,b] in seams {
        let (Some(&x),Some(&y))=(owner.get(a.as_str()),owner.get(b.as_str())) else {continue};
        let (x,y)=(first(&mut joined,x),first(&mut joined,y));
        joined[x.max(y)]=x.min(y);
    }
    let seamed:BTreeSet<usize>=seams.iter().flatten().filter_map(|b|owner.get(b.as_str()).copied()).collect();
    let firm:BTreeSet<usize>=seamed.iter().filter(|o|!hanging.contains(o)).map(|&o|first(&mut joined,o)).collect();
    hanging.iter().copied().filter(|&o|seamed.contains(&o)&&firm.contains(&first(&mut joined,o))).collect()
}
/// With `cloth_switches` hanging_pieces: every moving point of a hanging piece
/// ([`hanging_piece`]) below its root joint (`before..` in `part_maps`) gets a
/// pose pull that fades toward its hem, drag, gravity, tethers and a travel
/// limit that grows with the distance from the root:
/// - on an arm, the arm strip's pull (`arm_strip`: firm below the root, as
///   Valve's own arm cloth), [`HANG_ARM_DRAG`] and [`HANG_TRAVEL`] × its bone's
///   distance from the root. It is not capped by the body: the arm's own skin
///   is body there, and strips held to about an inch on an arm stood still.
///   With `cloth_switches` hanging_bends the pull is at least
///   [`HANG_ARM_BEND_FLOOR`], unless split_pull splits it ([`hero_recipe`]);
///   with middle_recipe the floor stays in the pull the split goes halfway from.
/// - on the torso ([`torso_anchor`]), a long strip's pull (a streamer's,
///   `secondary_auto` `parameters`) at its share `t` of the reach, at least
///   [`HANG_PULL_FLOOR`], [`HANG_TORSO_DRAG`], and [`HANG_TRAVEL`] × the
///   distance capped by the bone's clearance to the body
///   (`body_capped_travel`; what it was before is kept in `body_capped`), so
///   a coat's panels cannot swing through the back and the hips;
/// - elsewhere (a head, a neck, a leg), a long strip's pull and drag (divided
///   out over a long piece, `streamer_drag_multiplier`) and a level tail's
///   travel limit (`LEVEL_TAIL_TRAVEL` × the distance), long enough to reach
///   the hang from any modelled pose.
///
/// Travel is at least `floor` everywhere. On an arm and the torso, the drag of
/// a streamer (0.18) or of the arm strip (0.03) with a travel limit of 1.5 ×
/// the distance swung far too much: a model's 28 in forearm streamers flew
/// out level and stretched, a coat's few-point panels overlapped, tore into
/// spikes and passed through the back. A movement setting acts as on a strip:
/// Stiffer pulls harder (on an arm and the torso it also adds 0.05 drag),
/// Softer pulls less. The root joint keeps its values. Fine-tune acts on the
/// result as on every part. `cloth_switches` pull_drag leaves these values
/// alone: with so few points such a piece needs its own drag to settle.
/// The points on an arm and the torso then take the hero recipe
/// ([`hero_recipe`], its own switches; its maps in `extras`).
#[allow(clippy::too_many_arguments)]
fn hang_loose(group:&Group,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState,lookup:&BTreeMap<&str,usize>,slots:&BTreeMap<&str,usize>,s:&Surface,part_maps:&mut [crate::secondary_auto::Maps],before:usize,reach:f64,floor:f64,choice:Option<&str>,body:Option<&crate::secondary_auto::Body>,body_capped:&mut BTreeMap<usize,f64>,extras:&mut BTreeMap<usize,crate::secondary_auto::Extras>,on:crate::cloth_switches::Switches)->Result<()> {
    use crate::secondary_auto::{arm_strip,body_capped_travel,parameters_with,streamer_drag_multiplier,LEVEL_TAIL_TRAVEL};
    let pos=|n:&str|->[f64;3] {std::array::from_fn(|r|state.world[lookup[n]][r][3])};
    let root=pos(&group.root);
    let (on_arm,on_torso)=(arm_anchor(&group.anchor,sk),torso_anchor(&group.anchor,sk));
    let names:BTreeMap<usize,&str>=group.bones.iter().filter_map(|b|slots.get(b.as_str()).map(|&i|(i,b.as_str()))).collect();
    let stiff=choice==Some("stiff");
    let drag=if choice.is_none_or(|c|c=="automatic") {streamer_drag_multiplier(group.weighted_bones.len())} else {1.};
    for i in before..part_maps.len() {
        if !s.enabled[i] {continue;}
        let Some((&slot,_))=s.influences[i].iter().next() else {continue};
        let Some(&bone)=names.get(&slot) else {continue};
        if bone==group.root {continue;}
        let along=norm(sub(pos(bone),root));
        let t=(along/reach).clamp(0.,1.);
        let row=&mut part_maps[i];
        let free=(HANG_TRAVEL*along).max(floor);
        if on_arm {
            arm_strip(row,t,choice);
            if on.hanging_bends&&(!on.split_pull||on.middle_recipe) {
                row[0]=row[0].max(if choice==Some("soft") {HANG_ARM_BEND_FLOOR*0.7} else {HANG_ARM_BEND_FLOOR});
            }
            row[1]=HANG_ARM_DRAG+if stiff {0.05} else {0.};
            row[4]=free;
        } else if on_torso {
            let goal=parameters_with(crate::parts::Kind::Streamer,t,false,reach,floor,None,on)?[0].max(HANG_PULL_FLOOR);
            row[0]=match choice {Some("stiff")=>(goal+0.25).min(1.),Some("soft")=>(goal*0.7).max(0.01),_=>goal};
            row[1]=HANG_TORSO_DRAG+if stiff {0.05} else {0.};
            row[4]=body_capped_travel(free,body.and_then(|b|b.clearance(pos(bone))),floor/2.);
        } else {
            let strip=parameters_with(crate::parts::Kind::Streamer,t,false,reach,floor,choice,on)?;
            row[0]=strip[0];
            row[1]=strip[1]*drag;
            row[4]=(LEVEL_TAIL_TRAVEL*along).max(floor);
        }
        row[3]=1.;
        row[6]=1.;
        if on_arm||on_torso {
            hero_recipe(row,extras,i,if on_arm {HeroPiece::Arm} else {HeroPiece::Torso},t,choice,on);
        }
        if on_torso&&row[4]<free {body_capped.insert(slot,free);} else {body_capped.remove(&slot);}
    }
    Ok(())
}
/// With `cloth_switches` seamed_tails: the pose pull of a seam-held piece's
/// tail ([`seamed_tail`]) at its first joint...
pub(crate) const TAIL_PULL_TOP: f64 = 0.65;
/// ...and at its hem.
pub(crate) const TAIL_PULL_HEM: f64 = 0.30;
/// With `cloth_switches` seamed_tails: the joints of a piece that hang below
/// its seamed rows (`seamed`: bones the column seams name), with
/// their share `t` of the tail's length from its first joint (0) to its hem
/// (1), measured along the piece, and how far the hem hangs below the last
/// seamed joint along the piece. A joint belongs to the tail when a joint of
/// the piece above it is seamed and neither it nor any joint below it is.
fn tail_joints(group:&Group,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState,lookup:&BTreeMap<&str,usize>,seamed:&BTreeSet<&str>)->(Vec<(String,f64)>,f64) {
    let pos=|i:usize|->[f64;3] {std::array::from_fn(|r|state.world[i][r][3])};
    let mine:BTreeSet<&str>=group.bones.iter().map(String::as_str).collect();
    // Each joint's parent within the piece, and how far along the piece it lies.
    let parent=|name:&str|->Option<&str> {
        if name==group.root {return None;}
        let at=group.joint_parent(sk,lookup[name]);
        (at<sk.names.len()).then(||sk.names[at].as_str()).filter(|n|mine.contains(n))
    };
    let mut along:BTreeMap<&str,f64>=BTreeMap::new();
    for name in group.bones.iter().map(String::as_str) {
        let up=parent(name);
        let d=up.map_or(0.,|p|along.get(p).copied().unwrap_or(0.)+norm(sub(pos(lookup[name]),pos(lookup[p]))));
        along.insert(name,d);
    }
    let above=|name:&str,hit:&dyn Fn(&str)->bool|->bool {
        let mut at=parent(name);
        while let Some(p)=at {if hit(p) {return true;} at=parent(p);}
        false
    };
    // A joint with a seamed joint below it is not in the tail.
    let seamed_below:BTreeSet<&str>=group.bones.iter().map(String::as_str).filter(|&n|group.bones.iter().any(|m|seamed.contains(m.as_str())&&(m==n||above(m,&|p|p==n)))).collect();
    let tail:Vec<&str>=group.bones.iter().map(String::as_str)
        .filter(|&n|n!=group.root&&!seamed_below.contains(n)&&above(n,&|p|seamed.contains(p))).collect();
    let (Some(first),Some(last))=(tail.iter().map(|n|along[n]).min_by(f64::total_cmp),tail.iter().map(|n|along[n]).max_by(f64::total_cmp)) else {return (vec![],0.)};
    let top=seamed.iter().map(|n|along.get(n).copied().unwrap_or(0.)).fold(0.,f64::max);
    (tail.iter().map(|&n|(n.to_string(),if last-first>1e-9 {(along[n]-first)/(last-first)} else {0.})).collect(),last-top)
}
/// With `cloth_switches` seamed_tails: the tail of a piece that column seams
/// hold ([`seam_held`]): the joints that hang below its seamed rows
/// ([`tail_joints`]) get a pose pull falling from [`TAIL_PULL_TOP`] to
/// [`TAIL_PULL_HEM`] along the tail and the drag of that pull
/// (`secondary_auto::pull_drag`, whatever `cloth_switches` pull_drag says).
/// The held piece keeps the plain cloth pull (0.75 to 0.5) over its whole
/// length, so a long tail that runs on below the skirt to the floor hangs
/// stiffly in its modelled pose; with a pull that fades further it swings, and
/// the seamed rows, which keep their values, are not torn. A weaker tail (0.6
/// to 0.2 or less) never settles after a fall and flips up. Only a long tail
/// changes: its hem hangs at least a strip's reach (`parts::STRIP_REACH` of
/// the torso, head to pelvis) below the last seamed joint; the few unseamed
/// rows at the hem of a cape keep their values. Stiffer adds 0.25
/// to the pull and 0.05 to the drag, Softer takes 70% of the pull; Balanced
/// keeps its profile's values. Only the moving points of the tail's joints
/// (`before..` in `part_maps`) change; they then take the hero recipe
/// ([`hero_recipe`], its own switches; its maps in `extras`).
#[allow(clippy::too_many_arguments)]
fn seamed_tail(group:&Group,sk:&deadlock_skeleton::Skeleton,state:&transforms::BindState,lookup:&BTreeMap<&str,usize>,slots:&BTreeMap<&str,usize>,s:&Surface,part_maps:&mut [crate::secondary_auto::Maps],before:usize,seams:&[[String;2]],choice:Option<&str>,extras:&mut BTreeMap<usize,crate::secondary_auto::Extras>,on:crate::cloth_switches::Switches) {
    if choice==Some("balanced") {return;}
    let seamed:BTreeSet<&str>=seams.iter().flatten().map(String::as_str).filter(|n|group.bones.iter().any(|b|b==n)).collect();
    if seamed.is_empty() {return;}
    let Some(torso)=head_and_pelvis(sk,state,lookup).map(|(h,p)|norm(sub(h,p))) else {return};
    let (joints,reach)=tail_joints(group,sk,state,lookup,&seamed);
    if reach<crate::parts::STRIP_REACH*torso {return;}
    let tail:BTreeMap<usize,f64>=joints.into_iter().filter_map(|(n,t)|slots.get(n.as_str()).map(|&i|(i,t))).collect();
    for i in before..part_maps.len() {
        if !s.enabled[i] {continue;}
        let Some((&slot,_))=s.influences[i].iter().next() else {continue};
        let Some(&t)=tail.get(&slot) else {continue};
        let pull=TAIL_PULL_TOP+(TAIL_PULL_HEM-TAIL_PULL_TOP)*t;
        let goal=match choice {Some("stiff")=>(pull+0.25).min(1.),Some("soft")=>(pull*0.7).max(0.01),_=>pull};
        let row=&mut part_maps[i];
        row[0]=goal;
        row[1]=crate::secondary_auto::pull_drag_with(goal,choice).unwrap_or(row[1]);
        hero_recipe(row,extras,i,HeroPiece::Tail,t,choice,on);
    }
}
/// With `cloth_switches` cloth_travel: a plain cloth point's travel limit, in
/// distances of its bone from the part's root (about 35 degrees of swing, as a
/// streamer's and a long tail's: `secondary_auto::parameters`, the dense-tail rule).
pub(crate) const CLOTH_TRAVEL: f64 = 0.6;
/// Plain cloth without a travel limit swings freely: a garment of many
/// separate columns (one model's skirt of 24, each 0.1 in wide at its rings)
/// was flung into long spikes by the first frame of the jump, whose pelvis
/// moves 15.7 in at once. Hair's jump protection is what holds hair there: a
/// limit growing along the strand and tethers (`hair_limits::plan`); its height
/// limit is for hair above the head and its parts are for strands, so cloth
/// gets the limit and tethers the long tails and streamers have. Each moving
/// point of the part (`before..` in `part_maps`) still without a limit gets
/// [`CLOTH_TRAVEL`] × its bone's distance from the part's root, at least
/// `floor`, and tethers; a limit another rule gave is kept. Swing range scales
/// it as every travel limit.
fn cloth_travel(group:&Group,lookup:&BTreeMap<&str,usize>,state:&transforms::BindState,slots:&BTreeMap<&str,usize>,s:&Surface,part_maps:&mut [crate::secondary_auto::Maps],before:usize,floor:f64) {
    let pos=|n:&str|->[f64;3] {std::array::from_fn(|r|state.world[lookup[n]][r][3])};
    let root=pos(&group.root);
    let names:BTreeMap<usize,&str>=group.bones.iter().filter_map(|b|slots.get(b.as_str()).map(|&i|(i,b.as_str()))).collect();
    for i in before..part_maps.len() {
        if !s.enabled[i] || part_maps[i][4]>0. {continue;}
        let Some((&slot,_))=s.influences[i].iter().next() else {continue};
        let Some(&bone)=names.get(&slot) else {continue};
        part_maps[i][4]=(CLOTH_TRAVEL*norm(sub(pos(bone),root))).max(floor);
        part_maps[i][6]=1.;
    }
}
#[cfg(test)]
mod cloth_travel_tests {
    use super::*;
    use crate::cloth_switches::{self, Switches};
    use deadlock_project::{customization::SecondaryMotion, Project};
    fn chain() -> Dmx {
        Dmx::parse(std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/secondary/chain.dmx")).unwrap()).unwrap()
    }
    fn binding(d: &Dmx) -> SourceBinding {
        let mut s = surface::binds(d).unwrap().skeleton;
        s.flags = vec![64; s.names.len()];
        let extra = s.names[1..].to_vec();
        SourceBinding { source_sha256: hash(d.bytes()), original_sha256: "a".repeat(64), skeleton: s, extra_names: extra.clone(), required_extra_names: extra }
    }
    fn project(kind: Option<&str>) -> Project {
        let mut p = Project::default();
        p.original_model = "models/heroes_staging/haze/haze.vmdl".into();
        p.customization.enabled = Some(true);
        p.customization.secondary_motion = Some(SecondaryMotion {
            enabled: Some(true),
            preset: Some("automatic".into()),
            part_kinds: kind.map(|k| BTreeMap::from([("garment_root".to_string(), k.to_string())])),
            ..Default::default()
        });
        p.preparation_options.values.insert("preserve_physics_bones".into(), true.into());
        p.preparation_options.values.insert("physics_roots".into(), serde_json::json!(["garment_root"]));
        p
    }
    fn stream(d: &Dmx, key: &str) -> Vec<f32> {
        let e = d.elements.iter().find(|e| e.kind == "DmeVertexData" && e.get(key).is_some()).unwrap();
        let a = e.attributes.iter().find(|a| a.name == key).unwrap();
        d.raw_attribute(a)[4..].chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect()
    }
    fn setup_on(kind: Option<&str>, on: bool) -> Setup {
        let d = chain();
        cloth_switches::with(Switches { cloth_travel: on, ..Switches::OFF }, || setup(&project(kind), &d, Some(&binding(&d)), &CancellationToken::new()).unwrap().unwrap())
    }
    #[test]
    fn with_the_switch_plain_cloth_gets_a_travel_limit_along_the_part_and_tethers() {
        let (off, on) = (setup_on(Some("cloth"), false), setup_on(Some("cloth"), true));
        assert_eq!(on.parts[0].kind, crate::parts::Kind::Cloth);
        let (off_proxy, on_proxy) = (Dmx::parse(off.proxy.clone()).unwrap(), Dmx::parse(on.proxy.clone()).unwrap());
        let enable = stream(&on_proxy, "cloth_enable$0");
        let (before, after) = (stream(&off_proxy, "cloth_stray_radius$0"), stream(&on_proxy, "cloth_stray_radius$0"));
        let tethers = stream(&on_proxy, "cloth_suspenders$0");
        // Switched off the cloth swings freely, as before (no tethers are written).
        assert!(before.iter().all(|t| *t == 0.));
        assert!(!off_proxy.elements.iter().any(|e| e.kind == "DmeVertexData" && e.get("cloth_suspenders$0").is_some()));
        // Switched on every moving point has a limit and tethers; the fixed ones none.
        for (k, e) in enable.iter().enumerate() {
            assert_eq!(after[k] > 0., *e > 0., "{k}");
            assert_eq!(tethers[k] > 0., *e > 0., "{k}");
        }
        // The limit grows along the part: CLOTH_TRAVEL × the distance from its root.
        let d = chain();
        let sk = surface::binds(&d).unwrap().skeleton;
        let state = transforms::bind_state(&sk).unwrap();
        let at = |n: &str| -> [f64; 3] { std::array::from_fn(|r| state.world[sk.indices()[n]][r][3]) };
        let travel = |bone: &str| on.preview_nodes.iter().find(|n| n.bone == bone).unwrap().travel;
        for bone in ["dmb_secondary_garment_mid", "dmb_secondary_garment_tip"] {
            let along = norm(sub(at(bone), at("dmb_secondary_garment_root")));
            assert!((travel(bone) - CLOTH_TRAVEL * along).abs() < 1e-9, "{bone}: {} vs {along}", travel(bone));
        }
        assert!(travel("dmb_secondary_garment_root") > 0.);
        // Everything else is as before.
        for key in ["position$0", "cloth_goal_strength$0", "cloth_drag$0", "cloth_gravity$0"] {
            assert_eq!(stream(&off_proxy, key), stream(&on_proxy, key), "{key}");
        }
    }
    #[test]
    fn with_the_switch_other_kinds_keep_their_own_travel() {
        for kind in ["tail", "streamer", "hair"] {
            let (off, on) = (setup_on(Some(kind), false), setup_on(Some(kind), true));
            assert_eq!(off.proxy, on.proxy, "{kind}");
        }
    }
}
#[cfg(test)]
mod column_seam_tests {
    use super::*;
    use crate::cloth_switches::{self, Switches};
    use deadlock_project::{customization::SecondaryMotion, Project};
    /// The long-skirt test model (`tests/fixtures/long_skirt`): four long panels
    /// hung from one bone, two pairs of them joined by their mesh, and other parts.
    fn panels() -> (Dmx, Vec<String>) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/long_skirt");
        let d = Dmx::parse(std::fs::read(dir.join("panels.dmx")).unwrap()).unwrap();
        let oracle: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("oracle.json")).unwrap()).unwrap();
        (d, serde_json::from_value(oracle["roots"].clone()).unwrap())
    }
    fn setup_on(cloth: bool, on: bool) -> Setup {
        setup_switched(cloth, Switches { column_seams: on, ..Switches::OFF })
    }
    fn setup_switched(cloth: bool, switches: Switches) -> Setup {
        let (d, roots) = panels();
        let mut skeleton = surface::binds(&d).unwrap().skeleton;
        skeleton.flags.fill(64);
        let extra: Vec<String> = skeleton.names.iter().filter(|n| n.starts_with(PREFIX)).cloned().collect();
        let source = SourceBinding { source_sha256: hash(d.bytes()), original_sha256: "0".repeat(64), skeleton, extra_names: extra.clone(), required_extra_names: extra };
        let mut p = Project::default();
        p.original_model = "models/heroes/independent_fixture/model.vmdl".into();
        p.customization.enabled = Some(true);
        // The panels chosen as plain cloth: no long skirt.
        let kinds = cloth.then(|| (0..4).map(|k| (format!("spring{k}"), "cloth".to_string())).collect());
        p.customization.secondary_motion = Some(SecondaryMotion { enabled: Some(true), preset: Some("automatic".into()), part_kinds: kinds, ..Default::default() });
        p.preparation_options.values.insert("preserve_physics_bones".into(), true.into());
        p.preparation_options.values.insert("physics_roots".into(), serde_json::json!(roots));
        cloth_switches::with(switches, || setup(&p, &d, Some(&source), &CancellationToken::new()).unwrap().unwrap())
    }
    #[test]
    fn with_the_switch_plain_cloth_columns_the_mesh_joins_are_linked_after_compile() {
        let (off, on) = (setup_on(true, false), setup_on(true, true));
        assert!(on.long_skirt.is_none());
        // Off: nothing is planned, as before.
        assert!(off.column_seams.is_empty());
        assert!(off.fabric_stability().bones.is_empty() && off.fabric_stability().seams.is_empty());
        // On: each link joins bones of two plain cloth parts hung from one bone,
        // only where their mesh joins them (never across the slit between the pairs).
        assert!(!on.column_seams.is_empty());
        let part = |bone: &str| on.groups.iter().position(|g| g.weighted_bones.iter().any(|b| b == bone)).unwrap();
        let mut joined = BTreeSet::new();
        for [a, b] in &on.column_seams {
            let (ga, gb) = (part(a), part(b));
            assert_ne!(ga, gb);
            assert_eq!(on.groups[ga].anchor, on.groups[gb].anchor);
            assert!([ga, gb].iter().all(|&g| on.parts[g].kind == crate::parts::Kind::Cloth));
            let mut pair = [on.groups[ga].source_root.as_str(), on.groups[gb].source_root.as_str()];
            pair.sort();
            joined.insert(pair.map(str::to_owned));
        }
        assert!(joined.contains(&["spring0".to_string(), "spring1".to_string()]), "{joined:?}");
        assert!(joined.contains(&["spring2".to_string(), "spring3".to_string()]), "{joined:?}");
        assert!(!joined.contains(&["spring1".to_string(), "spring2".to_string()]), "{joined:?}");
        // The links go into the build's fabric plan; the proxy is the same.
        let plan = on.fabric_stability();
        let mut seams = on.column_seams.clone();
        for pair in &mut seams { pair.sort(); }
        seams.sort();
        seams.dedup();
        assert_eq!(plan.seams, seams);
        assert_eq!(plan.bones, on.column_seams.iter().flatten().cloned().collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>());
        assert!(plan.hinges.is_empty() && plan.frames.is_empty());
        assert_eq!(on.proxy, off.proxy);
    }
    #[test]
    fn with_the_switch_a_long_skirt_keeps_its_own_seams_only() {
        let (off, on) = (setup_on(false, false), setup_on(false, true));
        assert!(on.long_skirt.is_some());
        assert!(on.column_seams.is_empty());
        assert_eq!(serde_json::to_value(on.fabric_stability()).unwrap(), serde_json::to_value(off.fabric_stability()).unwrap());
        assert_eq!(serde_json::to_vec(&on).unwrap(), serde_json::to_vec(&off).unwrap());
    }
    #[test]
    fn arm_column_seams_join_only_the_pieces_chosen() {
        let (d, _) = panels();
        let on = setup_on(true, true);
        let (still, cancel) = (BTreeSet::new(), CancellationToken::new());
        let place = |root: &str| on.groups.iter().position(|g| g.source_root == root).unwrap();
        let owner = |bone: &str| on.groups.iter().find(|g| g.weighted_bones.iter().any(|b| b == bone)).unwrap().source_root.clone();
        assert_eq!(crate::fabric_cohesion::column_seams(&d, &on.groups, &on.parts, &still, &cancel).unwrap(), on.column_seams);
        // Two neighbouring panels chosen: seams between them only.
        let pair = BTreeSet::from([place("spring0"), place("spring1")]);
        let some = crate::fabric_cohesion::arm_column_seams(&d, &on.groups, &on.parts, &still, &pair, &cancel).unwrap();
        assert!(!some.is_empty());
        for [a, b] in &some {
            let mut roots = [owner(a), owner(b)];
            roots.sort();
            assert_eq!(roots, ["spring0".to_string(), "spring1".to_string()]);
        }
        // One panel alone, or none, has no neighbour to be joined to.
        assert!(crate::fabric_cohesion::arm_column_seams(&d, &on.groups, &on.parts, &still, &BTreeSet::from([place("spring0")]), &cancel).unwrap().is_empty());
        assert!(crate::fabric_cohesion::arm_column_seams(&d, &on.groups, &on.parts, &still, &BTreeSet::new(), &cancel).unwrap().is_empty());
    }
    #[test]
    fn with_arm_seams_a_long_skirt_still_keeps_its_own_seams_and_other_cloth_none() {
        let arm = Switches { column_seams: true, arm_seams: true, hanging_pieces: true, ..Switches::OFF };
        // A long skirt and no piece hung on an arm: as without the switch.
        let (off, on) = (setup_switched(false, Switches { arm_seams: false, ..arm }), setup_switched(false, arm));
        assert!(on.long_skirt.is_some() && on.column_seams.is_empty());
        assert_eq!(serde_json::to_vec(&on).unwrap(), serde_json::to_vec(&off).unwrap());
        assert_eq!(serde_json::to_value(on.fabric_stability()).unwrap(), serde_json::to_value(off.fabric_stability()).unwrap());
        // Without a long skirt `column_seams` acts as before.
        let (plain, both) = (setup_switched(true, Switches { arm_seams: false, ..arm }), setup_switched(true, arm));
        assert!(!both.column_seams.is_empty());
        assert_eq!(serde_json::to_vec(&both).unwrap(), serde_json::to_vec(&plain).unwrap());
        // Without `column_seams` nothing is joined.
        let alone = setup_switched(false, Switches { arm_seams: true, ..Switches::OFF });
        assert_eq!(serde_json::to_vec(&alone).unwrap(), serde_json::to_vec(&setup_on(false, false)).unwrap());
    }
}
#[cfg(test)]
mod hanging_tests {
    use super::*;
    use crate::cloth_switches::{self, Switches};
    use deadlock_project::{customization::SecondaryMotion, Project};
    fn panels_setup(kinds: &[(&str, &str)], on: bool) -> Setup {
        panels_with(kinds, Switches { hanging_pieces: on, ..Switches::OFF })
    }
    pub(super) fn panels_with(kinds: &[(&str, &str)], switches: Switches) -> Setup {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/long_skirt");
        let d = Dmx::parse(std::fs::read(dir.join("panels.dmx")).unwrap()).unwrap();
        let oracle: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("oracle.json")).unwrap()).unwrap();
        let roots: Vec<String> = serde_json::from_value(oracle["roots"].clone()).unwrap();
        let mut skeleton = surface::binds(&d).unwrap().skeleton;
        skeleton.flags.fill(64);
        let extra: Vec<String> = skeleton.names.iter().filter(|n| n.starts_with(PREFIX)).cloned().collect();
        let source = SourceBinding { source_sha256: hash(d.bytes()), original_sha256: "0".repeat(64), skeleton, extra_names: extra.clone(), required_extra_names: extra };
        let mut p = Project::default();
        p.original_model = "models/heroes/independent_fixture/model.vmdl".into();
        p.customization.enabled = Some(true);
        let kinds = (!kinds.is_empty()).then(|| kinds.iter().map(|(r, k)| (r.to_string(), k.to_string())).collect());
        p.customization.secondary_motion = Some(SecondaryMotion { enabled: Some(true), preset: Some("automatic".into()), part_kinds: kinds, ..Default::default() });
        p.preparation_options.values.insert("preserve_physics_bones".into(), true.into());
        p.preparation_options.values.insert("physics_roots".into(), serde_json::json!(roots));
        cloth_switches::with(switches, || setup(&p, &d, Some(&source), &CancellationToken::new()).unwrap().unwrap())
    }
    #[test]
    fn with_the_switch_long_hanging_cloth_moves_as_a_long_strip() {
        // The four 24 in panels chosen as plain cloth (no long skirt); the torso
        // is 24 in (pelvis to head along +y), so they reach a whole torso and hang.
        let kinds = [("spring0", "cloth"), ("spring1", "cloth"), ("spring2", "cloth"), ("spring3", "cloth")];
        let (off, on) = (panels_setup(&kinds, false), panels_setup(&kinds, true));
        assert!(on.long_skirt.is_none());
        let panel = |root: &str| root.starts_with("spring");
        let mut changed = 0;
        for (a, b) in off.preview_nodes.iter().zip(&on.preview_nodes) {
            assert_eq!((&a.bone, &a.root, a.kind), (&b.bone, &b.root, b.kind));
            // Everything else, and each panel's root joint, is as before.
            if !panel(&a.root) || a.bone == format!("{PREFIX}{}", a.root) {
                assert_eq!(a, b, "{}", a.bone);
                continue;
            }
            // Off: the plain cloth pull that held the panels in their modelled pose.
            assert!(a.goal >= 0.5 && a.drag == 0.15 && a.travel == 0., "{a:?}");
            // On: a long strip's (a streamer's) pull fading along the panel, no
            // lower than the floor, the body's drag, gravity, and a travel limit
            // of the panel's distance from its root, capped by the body.
            let along: f64 = if a.bone.ends_with("side_branch") { (0.5f64 * 0.5 + 12. * 12. + 0.5 * 0.5).sqrt() } else { 6. * a.bone.rsplit('_').next().unwrap().parse::<f64>().unwrap() };
            let t = along / 24.;
            assert!((b.goal - (0.12 - 0.06 * t).max(HANG_PULL_FLOOR)).abs() < 1e-9, "{}: {}", b.bone, b.goal);
            assert!((b.drag - HANG_TORSO_DRAG).abs() < 1e-12 && b.gravity == 1., "{b:?}");
            let free = HANG_TRAVEL * along;
            assert!(b.travel > 0. && b.travel <= free + 1e-9, "{}: {}", b.bone, b.travel);
            if b.travel < free - 1e-9 {
                assert!((on.travel_before_body[&b.bone] - free).abs() < 1e-9, "{}: the body's cap is recorded", b.bone);
            } else {
                assert!(!on.travel_before_body.contains_key(&b.bone), "{}", b.bone);
            }
            changed += 1;
        }
        assert_eq!(changed, 4 * 4 + 1);
        // The proxy carries tethers for the panels now.
        let proxy = Dmx::parse(on.proxy.clone()).unwrap();
        assert!(proxy.elements.iter().any(|e| e.kind == "DmeVertexData" && e.get("cloth_suspenders$0").is_some()));
    }
    #[test]
    fn with_the_switch_short_named_and_other_parts_keep_their_values() {
        // Unchosen, the four panels are a long skirt; the short skirt pieces (8 in),
        // the capes and the detached skirt (long strips of their own), hair, tails
        // and ornaments keep every value.
        let (off, on) = (panels_setup(&[], false), panels_setup(&[], true));
        assert!(on.long_skirt.is_some());
        assert_eq!(serde_json::to_vec(&on).unwrap(), serde_json::to_vec(&off).unwrap());
    }
    /// A pelvis at 40 in, a head 24 in above it, the bone `anchor` at
    /// `anchor_at`, and one piece hung from it through `joints` (world places).
    fn rig(anchor: &str, anchor_at: [f64; 3], joints: &[[f64; 3]], head: bool) -> (deadlock_skeleton::Skeleton, Group) {
        let mut names = vec!["pelvis".to_string(), anchor.to_string()];
        let mut parents = vec![-1, 0];
        let mut positions = vec![[0., 0., 40.], sub(anchor_at, [0., 0., 40.])];
        if head {
            names.push("head".into());
            parents.push(0);
            positions.push([0., 0., 24.]);
        }
        for (k, j) in joints.iter().enumerate() {
            names.push(format!("piece{k}"));
            parents.push(if k == 0 { 1 } else { names.len() as i32 - 2 });
            positions.push(sub(*j, if k == 0 { anchor_at } else { joints[k - 1] }));
        }
        let n = names.len();
        let bones: Vec<String> = (0..joints.len()).map(|k| format!("piece{k}")).collect();
        let sk = deadlock_skeleton::Skeleton { names, parents, positions, rotations: vec![[0., 0., 0., 1.]; n], scales: vec![1.; n], flags: vec![0; n] };
        (sk, Group { source_root: "piece0".into(), root: "piece0".into(), anchor: anchor.into(), bones: bones.clone(), weighted_bones: bones })
    }
    fn part(kind: crate::parts::Kind, reason: &str, group: &Group) -> crate::parts::Part {
        crate::parts::Part { root: group.root.clone(), kind, reason: reason.into(), weighted_chain: group.bones.clone(), chain_length_inches: 0.,
            shape_radii_inches: [1., 1., 1.], roll_locked: false, review_recommended: false, strips: vec![], level_rest: None }
    }
    /// Joints from `start` every 4 in along `step` (a unit direction), `count` of them.
    fn line(start: [f64; 3], step: [f64; 3], count: usize) -> Vec<[f64; 3]> {
        (0..count).map(|k| std::array::from_fn(|r| start[r] + step[r] * 4. * k as f64)).collect()
    }
    fn reach_of(kind: crate::parts::Kind, reason: &str, joints: &[[f64; 3]], head: bool) -> Option<f64> {
        let (sk, group) = rig("chest", [0., 0., 55.], joints, head);
        let state = transforms::bind_state(&sk).unwrap();
        hanging_reach(&group, &part(kind, reason, &group), &sk, &state, &sk.indices())
    }
    #[test]
    fn a_long_piece_that_hangs_is_found_and_short_level_or_named_ones_are_not() {
        use crate::parts::{Kind, NO_IDENTITY};
        let down = line([0., 4., 55.], [0., 0., -1.], 5);
        // 16 in straight down: at least 0.6 of the 24 in torso, all of it below the root.
        assert_eq!(reach_of(Kind::Cloth, "", &down, true), Some(16.));
        assert_eq!(reach_of(Kind::Accessory, NO_IDENTITY, &down, true), Some(16.));
        // An accessory with a name or a shape of its own, and every other kind, keeps its values.
        assert_eq!(reach_of(Kind::Accessory, "Part name checked against its weighted mesh and attachment hierarchy", &down, true), None);
        for kind in [Kind::Hair, Kind::Streamer, Kind::Tail, Kind::Ear, Kind::LongSkirt, Kind::Sheet, Kind::Breast, Kind::Butt, Kind::Charm, Kind::Rigid] {
            assert_eq!(reach_of(kind, "", &down, true), None, "{kind:?}");
        }
        // Too short: 12 in is half a torso.
        assert_eq!(reach_of(Kind::Cloth, "", &line([0., 4., 55.], [0., 0., -1.], 4), true), None);
        // Modelled level, or standing out with less than 0.4 of its reach below the root.
        assert_eq!(reach_of(Kind::Cloth, "", &line([0., 4., 55.], [0., 1., 0.], 5), true), None);
        let slant = |down: f64| { let n = (1. + down * down).sqrt(); [0., 1. / n, -down / n] };
        assert!(reach_of(Kind::Cloth, "", &line([0., 4., 55.], slant(0.4), 5), true).is_none());
        assert!(reach_of(Kind::Cloth, "", &line([0., 4., 55.], slant(0.5), 5), true).is_some());
        // Without a head there is no torso to measure by.
        assert_eq!(reach_of(Kind::Cloth, "", &down, false), None);
        // Plain cloth that already has long strips keeps the strips' values.
        let (sk, group) = rig("chest", [0., 0., 55.], &down, true);
        let mut striped = part(Kind::Cloth, "", &group);
        striped.strips.push(crate::parts::Strip { path: group.bones.clone(), branch: 0 });
        assert_eq!(hanging_reach(&group, &striped, &sk, &transforms::bind_state(&sk).unwrap(), &sk.indices()), None);
    }
    /// The moving rows of a piece hung from `anchor` (16 in straight down),
    /// before and after `hang_loose` beside `body`, by bone, and the body-cap
    /// records after it (one stood on `piece3` before).
    fn rows_beside(anchor: &str, choice: Option<&str>, body: Option<&crate::secondary_auto::Body>) -> (Vec<(String, crate::secondary_auto::Maps, crate::secondary_auto::Maps)>, BTreeMap<String, f64>) {
        let (sk, group) = rig(anchor, [0., 0., 55.], &line([0., 4., 55.], [0., 0., -1.], 5), true);
        let lookup = sk.indices();
        let state = transforms::bind_state(&sk).unwrap();
        let p = part(crate::parts::Kind::Accessory, crate::parts::NO_IDENTITY, &group);
        let mut s = Surface { points: vec![], faces: vec![], influences: vec![], enabled: vec![], initial_proxy_positions: 0,
            fixed_positions_not_on_dynamic_faces: 0, components: 1, degenerate_triangles_excluded: 0, overlay_followers: serde_json::Value::Null };
        let mut maps = vec![];
        crate::secondary_auto::append_capped(&mut s, &group, &p, &lookup, &lookup, &sk, &state, choice, None, &mut maps, None, None, &mut BTreeMap::new(), &mut BTreeMap::new(), cloth_switches::switches()).unwrap();
        let before = maps.clone();
        let reach = hanging_reach(&group, &p, &sk, &state, &lookup).unwrap();
        let mut capped = BTreeMap::from([(lookup["piece3"], 2.)]);
        hang_loose(&group, &sk, &state, &lookup, &lookup, &s, &mut maps, 0, reach, 0.5, choice, body, &mut capped, &mut BTreeMap::new(), cloth_switches::switches()).unwrap();
        let rows = (0..maps.len()).filter(|&i| s.enabled[i]).map(|i| (sk.names[*s.influences[i].keys().next().unwrap()].clone(), before[i], maps[i])).collect();
        (rows, capped.into_iter().map(|(slot, v)| (sk.names[slot].clone(), v)).collect())
    }
    fn rows(anchor: &str, choice: Option<&str>) -> Vec<(String, crate::secondary_auto::Maps, crate::secondary_auto::Maps)> {
        let (rows, capped) = rows_beside(anchor, choice, None);
        assert!(capped.is_empty(), "a replaced limit leaves no body-cap record");
        rows
    }
    /// The hanging piece of the test below beside each anchor under the shipped
    /// cloth rules: it is authored, and every value is a number inside its
    /// range (pull and drag 0 to 1, gravity and travel not below 0). No preview
    /// prediction: the fixture is a skeleton and its maps, no set-up model.
    #[test]
    fn a_hanging_piece_beside_each_anchor_stays_inside_the_limits_under_the_shipped_cloth_rules() {
        crate::cloth_switches::with(crate::cloth_switches::SWITCHES, || {
            for anchor in ["spine_3", "clavicle_L", "spine_0", "arm_lower_L", "neck_0"] {
                let (got, _) = rows_beside(anchor, None, None);
                assert!(!got.is_empty(), "{anchor}");
                for (bone, _, now) in got {
                    assert!(now.iter().all(|v| v.is_finite()), "{anchor} {bone}: {now:?}");
                    assert!((0. ..=1.).contains(&now[0]) && (0. ..=1.).contains(&now[1]) && now[3] >= 0. && now[4] >= 0., "{anchor} {bone}: {now:?}");
                }
            }
        })
    }
    #[test]
    fn a_hanging_piece_takes_a_fading_pull_its_drag_and_a_travel_limit_of_its_distance_with_the_cloth_rules_off() {
        // The rules as they were before the cloth switches: every switch off.
        crate::cloth_switches::with(crate::cloth_switches::Switches::OFF, || {
            use crate::secondary_auto::{ARM_STRIP_GOAL, LEVEL_TAIL_TRAVEL};
            for anchor in ["spine_3", "clavicle_L", "spine_0", "arm_lower_L", "neck_0"] {
                let (arm, torso) = (anchor.starts_with("arm_"), anchor != "neck_0" && !anchor.starts_with("arm_"));
                let got = rows(anchor, None);
                assert!(!got.is_empty());
                for (bone, was, now) in got {
                    let k: f64 = bone.trim_start_matches("piece").parse().unwrap();
                    if k == 0. {
                        assert_eq!(was, now, "{anchor}: the root joint keeps its values");
                        continue;
                    }
                    let (along, t) = (4. * k, k / 4.);
                    // Before: the accessory's pull of 0.65 to 0.35, drag 0.15, free.
                    assert!(was[0] >= 0.35 && was[1] == 0.15 && was[4] == 0. && was[6] == 0., "{was:?}");
                    // On an arm the arm strip's pull, on the torso a long strip's with
                    // a floor, each with its own drag and a travel limit of the
                    // distance; elsewhere a long strip's pull and drag and a level
                    // tail's travel limit.
                    let (goal, drag, travel) = if arm {
                        let [root, hem] = ARM_STRIP_GOAL;
                        (hem + (root - hem) * (1. - t).powi(2), HANG_ARM_DRAG, HANG_TRAVEL * along)
                    } else if torso {
                        ((0.12 - 0.06 * t).max(HANG_PULL_FLOOR), HANG_TORSO_DRAG, HANG_TRAVEL * along)
                    } else {
                        (0.12 - 0.06 * t, 0.18, LEVEL_TAIL_TRAVEL * along)
                    };
                    assert!((now[0] - goal).abs() < 1e-12 && (now[1] - drag).abs() < 1e-12, "{anchor} {bone}: {now:?}");
                    assert_eq!(now[3], 1., "gravity");
                    assert!((now[4] - travel).abs() < 1e-12, "{anchor} {bone}: travel {}", now[4]);
                    assert_eq!(now[6], 1., "tethers");
                    assert_eq!([now[2], now[5], now[7]], [was[2], was[5], was[7]]);
                }
            }
            // The pull of a piece on the body never falls under the floor; on an arm
            // it fades further.
            assert!(rows("spine_3", None).iter().all(|(bone, _, now)| bone == "piece0" || now[0] >= HANG_PULL_FLOOR));
            assert!(rows("arm_lower_L", None).iter().any(|(_, _, now)| now[0] < HANG_PULL_FLOOR));
            // A movement setting still acts: Stiffer pulls harder and adds drag,
            // Softer pulls less.
            for anchor in ["spine_3", "arm_lower_L", "neck_0"] {
                let (auto, stiff, soft) = (rows(anchor, None), rows(anchor, Some("stiff")), rows(anchor, Some("soft")));
                for (((bone, _, a), (_, _, st)), (_, _, so)) in auto.iter().zip(&stiff).zip(&soft) {
                    if bone != "piece0" {
                        assert!(st[0] > a[0] && so[0] < a[0], "{anchor} {bone}");
                        assert!((st[1] - a[1] - 0.05).abs() < 1e-12 && so[1] == a[1], "{anchor} {bone}");
                    }
                }
            }
        })
    }
    #[test]
    fn a_hanging_piece_on_the_body_travels_no_further_than_the_body_allows() {
        use crate::secondary_auto::{body_capped_travel, Body};
        // Body points 2 in behind the whole piece (the piece hangs at y = 4).
        let body = Body { points: (0..=40).map(|k| [0., 2., 35. + 0.5 * k as f64]).collect(), ..Default::default() };
        let (chest, records) = rows_beside("spine_3", None, Some(&body));
        let mut capped = BTreeSet::new();
        for (bone, _, now) in &chest {
            if bone == "piece0" {
                continue;
            }
            let free = HANG_TRAVEL * 4. * bone.trim_start_matches("piece").parse::<f64>().unwrap();
            let limit = body_capped_travel(free, Some(2.), 0.25);
            assert!((now[4] - limit).abs() < 1e-12, "{bone}: travel {}", now[4]);
            if limit < free {
                assert_eq!(records.get(bone), Some(&free), "{bone}: what it was before is recorded");
                capped.insert(bone.clone());
            } else {
                assert!(!records.contains_key(bone), "{bone}");
            }
        }
        assert_eq!(capped.len(), 4, "every joint below the root rests 2 in from the body");
        // On an arm the arm's own skin is body: an arm piece keeps its whole
        // limit, as does a piece hung elsewhere (here from the neck).
        for anchor in ["arm_lower_L", "neck_0"] {
            let (got, records) = rows_beside(anchor, None, Some(&body));
            assert!(records.is_empty(), "{anchor}");
            assert_eq!(got.iter().map(|r| r.2).collect::<Vec<_>>(), rows(anchor, None).iter().map(|r| r.2).collect::<Vec<_>>(), "{anchor}");
        }
    }
    #[test]
    fn with_pull_drag_a_hanging_piece_keeps_its_drag() {
        // The rules as they were before the cloth switches: every switch off.
        crate::cloth_switches::with(crate::cloth_switches::Switches::OFF, || {
            let pull_drag = Switches { pull_drag: true, ..Switches::OFF };
            for anchor in ["spine_3", "arm_lower_L", "neck_0"] {
                for choice in [None, Some("soft"), Some("stiff")] {
                    // The accessory's own drag before goes (`parameters`); the hanging
                    // piece's values below its root stay.
                    let after = |rows: Vec<(String, crate::secondary_auto::Maps, crate::secondary_auto::Maps)>| {
                        rows.into_iter().filter(|(bone, _, _)| bone != "piece0").map(|(bone, _, now)| (bone, now)).collect::<Vec<_>>()
                    };
                    let off = after(rows(anchor, choice));
                    let on = after(cloth_switches::with(pull_drag, || rows(anchor, choice)));
                    assert!(!off.is_empty());
                    assert_eq!(off, on, "{anchor} {choice:?}");
                    assert!(off.iter().all(|(_, row)| row[1] >= HANG_ARM_DRAG), "{anchor} {choice:?}");
                }
            }
        })
    }
    fn piece_on(anchor: &str, kind: crate::parts::Kind, reason: &str, joints: &[[f64; 3]], in_ring: bool) -> Option<f64> {
        let (sk, group) = rig(anchor, [0., 0., 55.], joints, true);
        let state = transforms::bind_state(&sk).unwrap();
        hanging_piece(&group, &part(kind, reason, &group), &sk, &state, &sk.indices(), in_ring)
    }
    #[test]
    fn a_short_piece_on_an_arm_that_hangs_straight_down_is_found_also_in_a_ring() {
        use crate::parts::{Kind, NO_IDENTITY};
        let slant = |down: f64| [0., (1. - down * down).sqrt(), -down];
        // 8 in straight down from a forearm: a third of the 24 in torso, far
        // under a long strip's 0.6, but straight; also among a ring's pieces.
        let straight = line([0., 4., 55.], [0., 0., -1.], 3);
        for in_ring in [false, true] {
            assert_eq!(piece_on("arm_lower_L", Kind::Accessory, NO_IDENTITY, &straight, in_ring), Some(8.));
            assert_eq!(piece_on("arm_lower_L", Kind::Cloth, "", &straight, in_ring), Some(8.));
        }
        assert!(piece_on("arm_lower_L", Kind::Cloth, "", &line([0., 4., 55.], slant(0.95), 3), false).is_some());
        // Not straight enough, too short (a 4 in cuff), named, or not on an arm.
        assert_eq!(piece_on("arm_lower_L", Kind::Cloth, "", &line([0., 4., 55.], slant(0.85), 3), false), None);
        assert_eq!(piece_on("arm_lower_L", Kind::Cloth, "", &line([0., 4., 55.], [0., 0., -1.], 2), false), None);
        assert_eq!(piece_on("arm_lower_L", Kind::Accessory, "Part name checked against its weighted mesh and attachment hierarchy", &straight, false), None);
        assert_eq!(piece_on("arm_lower_L", Kind::Hair, "", &straight, false), None);
        assert_eq!(piece_on("chest", Kind::Cloth, "", &straight, false), None);
        // A long piece in a ring keeps the ring's values unless it hangs straight.
        let long_slant = line([0., 4., 55.], slant(0.5), 5);
        assert!(piece_on("chest", Kind::Cloth, "", &long_slant, false).is_some_and(|r| (r - 16.).abs() < 1e-9));
        assert_eq!(piece_on("chest", Kind::Cloth, "", &long_slant, true), None);
        assert_eq!(piece_on("arm_lower_L", Kind::Cloth, "", &long_slant, true), None);
        assert_eq!(piece_on("arm_lower_L", Kind::Cloth, "", &line([0., 4., 55.], [0., 0., -1.], 5), true), Some(16.));
    }
    fn panels_model() -> Dmx {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/long_skirt");
        Dmx::parse(std::fs::read(dir.join("panels.dmx")).unwrap()).unwrap()
    }
    /// The preview's bone values of `setup`'s parts, generated again with
    /// `switches` and `seams` in place of the column seams.
    fn nodes_with(d: &Dmx, setup: &Setup, switches: Switches, seams: &[[String; 2]]) -> Vec<PreviewNode> {
        cloth_switches::with(switches, || {
            let cancel = CancellationToken::new();
            let body = body_points(d, &setup.groups, &BTreeMap::new(), &cancel).unwrap();
            let mut nodes = vec![];
            generate_inner(d, &setup.groups, &setup.profiles, &BTreeMap::new(), &BTreeMap::new(), Some(&setup.parts), Some(&body), None, &BTreeSet::new(), seams, &[], &mut nodes, &mut vec![], &mut BTreeMap::new(), switches, &cancel).unwrap();
            nodes
        })
    }
    #[test]
    fn a_hanging_panel_seamed_to_a_short_piece_keeps_its_values_and_with_seamed_tails_its_tail_swings() {
        // The four 24 in panels as plain cloth hang; the 8 in short skirt piece does not.
        let kinds = [("spring0", "cloth"), ("spring1", "cloth"), ("spring2", "cloth"), ("spring3", "cloth")];
        let hanging = Switches { hanging_pieces: true, ..Switches::OFF };
        let setup = panels_with(&kinds, hanging);
        let d = panels_model();
        let group = |root: &str| setup.groups.iter().find(|g| g.source_root == root).unwrap();
        let (panel, short) = (group("spring0"), group("skirt_short_a"));
        // The panel's second joint seamed to the short piece's lowest one.
        let seam = [panel.weighted_bones[1].clone(), short.weighted_bones[short.weighted_bones.len() - 1].clone()];
        let (loose, held, plain) = (nodes_with(&d, &setup, hanging, &[]), nodes_with(&d, &setup, hanging, &[seam.clone()]), nodes_with(&d, &setup, Switches::OFF, &[seam.clone()]));
        assert_eq!(loose.len(), held.len());
        let mut kept = 0;
        for ((l, h), p) in loose.iter().zip(&held).zip(&plain) {
            assert_eq!(&l.bone, &h.bone);
            if h.root == "spring0" {
                // The held panel keeps the values it has without hanging pieces...
                assert_eq!(h, p, "{}", h.bone);
                kept += usize::from(h != l);
            } else {
                // ...and every other part moves as without the seam.
                assert_eq!(h, l, "{}", h.bone);
            }
        }
        assert!(kept > 0, "the panel hangs without the seam");
        // With seamed_tails, the joints below the seamed one pull from 0.65 to
        // 0.30 at the hem, with the drag of their pull; nothing else changes.
        let tails = nodes_with(&d, &setup, Switches { seamed_tails: true, ..hanging }, &[seam.clone()]);
        let tail: Vec<&PreviewNode> = tails.iter().zip(&held).filter(|(t, h)| t != h).map(|(t, _)| t).collect();
        assert!(tail.len() >= 2, "{tail:?}");
        let below: Vec<&String> = panel.weighted_bones.iter().skip(2).collect();
        for t in &tail {
            assert!(t.root == "spring0" && below.contains(&&t.bone), "{t:?}");
            assert!(t.goal <= TAIL_PULL_TOP + 1e-9 && t.goal >= TAIL_PULL_HEM - 1e-9, "{t:?}");
            assert!((t.drag - crate::secondary_auto::pull_drag_with(t.goal, None).unwrap()).abs() < 1e-9, "{t:?}");
        }
        // Down the panel's own column (a side branch takes its place by its distance).
        let column: Vec<&&PreviewNode> = tail.iter().filter(|t| t.bone.starts_with(panel.root.as_str())).collect();
        assert!(column.len() >= 2 && column.len() < tail.len(), "{tail:?}");
        assert!((column[0].goal - TAIL_PULL_TOP).abs() < 1e-9);
        assert!(column.windows(2).all(|w| w[1].goal < w[0].goal), "the pull falls toward the hem: {column:?}");
        assert!((column[column.len() - 1].goal - TAIL_PULL_HEM).abs() < 1e-9);
        // Without the seam nothing is held, and the switch changes nothing.
        assert_eq!(nodes_with(&d, &setup, Switches { seamed_tails: true, ..hanging }, &[]), loose);
        // With the hero recipe the same tail takes the strip's split pulls (the
        // hem's goal gives a position pull of 0.047), no drag and three times
        // the gravity; nothing else on the panel changes.
        let heroes = nodes_with(&d, &setup, Switches { seamed_tails: true, ..Switches { hanging_pieces: true, ..RECIPE } }, &[seam.clone()]);
        let changed: Vec<(&PreviewNode, &PreviewNode)> = heroes.iter().zip(&tails).filter(|(a, b)| a != b).collect();
        assert!(!changed.is_empty());
        // (The other hanging panels take the torso pieces' values: gravity as before.)
        for (hero, before) in &changed {
            let on_tail = tail.iter().any(|t| t.bone == hero.bone);
            assert!(on_tail || hero.root != "spring0", "{hero:?}");
            assert_eq!((hero.drag, hero.gravity), (0., if on_tail { STRIP_GRAVITY } else { before.gravity }), "{hero:?} was {before:?}");
        }
        let hem = changed.iter().filter(|(h, _)| h.bone.starts_with(panel.root.as_str())).last().unwrap().0;
        assert!((hem.goal - split_pull(HERO_STRIP_PULLS[0][1], HERO_STRIP_PULLS[1][1]).0).abs() < 1e-9, "{hem:?}");
        for t in &tail {
            assert!(changed.iter().any(|(h, _)| h.bone == t.bone), "{t:?}");
        }
        // With the middle recipe the tail goes halfway: half its drag, twice
        // its gravity, a pull between its own and the heroes'.
        let middle = nodes_with(&d, &setup, Switches { seamed_tails: true, ..Switches { hanging_pieces: true, ..MIDDLE } }, &[seam.clone()]);
        for t in &tail {
            let (m, h) = (middle.iter().find(|m| m.bone == t.bone).unwrap(), heroes.iter().find(|h| h.bone == t.bone).unwrap());
            assert!((m.drag - t.drag / 2.).abs() < 1e-9 && (m.gravity - (t.gravity + STRIP_GRAVITY) / 2.).abs() < 1e-9, "{m:?} from {t:?}");
            assert!(m.goal > t.goal.min(h.goal) - 1e-9 && m.goal < t.goal.max(h.goal) + 1e-9, "{m:?} from {t:?} and {h:?}");
        }
    }
    /// pelvis, a forearm, and a piece hung from it: `s0` down to `s3`, with
    /// `a1` and `a2` beside `s1` and `s2`, and `s4` below `s3` through a joint
    /// `x` without mesh.
    fn branching(weighted: &[&str]) -> (deadlock_skeleton::Skeleton, Group) {
        let bones: [(&str, i32, [f64; 3]); 10] = [
            ("pelvis", -1, [0., 0., 40.]), ("arm_lower_L", 0, [0., 10., 15.]), ("s0", 1, [0., 0., -1.]), ("s1", 2, [0., 0., -4.]),
            ("s2", 3, [0., 0., -4.]), ("s3", 4, [0., 0., -4.]), ("a1", 3, [1., 0., -4.]), ("a2", 4, [1., 0., -4.]), ("x", 5, [0., 0., -2.]), ("s4", 8, [0., 0., -2.]),
        ];
        let sk = deadlock_skeleton::Skeleton { names: bones.iter().map(|b| b.0.to_string()).collect(), parents: bones.iter().map(|b| b.1).collect(),
            positions: bones.iter().map(|b| b.2).collect(), rotations: vec![[0., 0., 0., 1.]; 10], scales: vec![1.; 10], flags: vec![0; 10] };
        let all: Vec<String> = bones[2..].iter().map(|b| b.0.to_string()).collect();
        (sk, Group { source_root: "s0".into(), root: "s0".into(), anchor: "arm_lower_L".into(), bones: all, weighted_bones: weighted.iter().map(|b| b.to_string()).collect() })
    }
    #[test]
    fn a_branching_piece_has_a_column_per_branch_and_one_without_mesh_at_its_root_has_none() {
        let (sk, group) = branching(&["s0", "s1", "s2", "s3", "a1", "a2", "s4"]);
        let mut got = columns(&sk, &group);
        got.sort();
        let want: Vec<Vec<String>> = [vec!["s0", "s1", "a1"], vec!["s0", "s1", "s2", "a2"], vec!["s0", "s1", "s2", "s3", "s4"]]
            .iter().map(|c| c.iter().map(|n| n.to_string()).collect()).collect();
        assert_eq!(got, want);
        // The root joint carries no mesh, or two joints hang from nothing in the piece.
        assert!(columns(&sk, &branching(&["s1", "s2", "s3"]).1).is_empty());
        assert!(columns(&sk, &branching(&["a1", "a2"]).1).is_empty());
    }
    #[test]
    fn with_hanging_bends_a_piece_hanging_from_an_arm_gets_bend_links_on_its_columns() {
        use crate::parts::{Kind, NO_IDENTITY};
        let down = line([0., 4., 55.], [0., 0., -1.], 5);
        let found = |anchor: &str, seams: &[[String; 2]]| {
            let (sk, group) = rig(anchor, [0., 0., 55.], &down, true);
            let state = transforms::bind_state(&sk).unwrap();
            let p = part(Kind::Accessory, NO_IDENTITY, &group);
            (hanging_columns(&[group.clone()], &[p], &BTreeSet::new(), None, seams, &sk, &state), group)
        };
        let (arm, group) = found("arm_lower_L", &[]);
        assert_eq!(arm, vec![group.bones.clone()]);
        // A piece on the body, or one seamed to a piece that does not hang, keeps its links.
        assert!(found("spine_3", &[]).0.is_empty());
        let (sk, group) = rig("arm_lower_L", [0., 0., 55.], &down, true);
        let state = transforms::bind_state(&sk).unwrap();
        let short = Group { source_root: "arm_lower_L".into(), root: "arm_lower_L".into(), anchor: "pelvis".into(), bones: vec!["arm_lower_L".into()], weighted_bones: vec!["arm_lower_L".into()] };
        let parts = [part(Kind::Accessory, NO_IDENTITY, &group), part(Kind::Accessory, NO_IDENTITY, &short)];
        let seam = [["piece2".to_string(), "arm_lower_L".to_string()]];
        assert_eq!(hanging_columns(&[group.clone(), short.clone()], &parts, &BTreeSet::new(), None, &[], &sk, &state), vec![group.bones.clone()]);
        assert!(hanging_columns(&[group, short], &parts, &BTreeSet::new(), None, &seam, &sk, &state).is_empty());
    }
    #[test]
    fn with_arm_seams_only_a_piece_hanging_from_an_arm_is_chosen() {
        use crate::parts::{Kind, NO_IDENTITY};
        let down = line([0., 4., 55.], [0., 0., -1.], 5);
        for (anchor, chosen) in [("arm_lower_L", true), ("spine_3", false), ("neck_0", false)] {
            let (sk, group) = rig(anchor, [0., 0., 55.], &down, true);
            let state = transforms::bind_state(&sk).unwrap();
            let p = part(Kind::Accessory, NO_IDENTITY, &group);
            let got = arm_hanging(&[group.clone()], &[p.clone()], &BTreeSet::new(), None, &sk, &state);
            assert_eq!(got, if chosen { BTreeSet::from([0]) } else { BTreeSet::new() }, "{anchor}");
            // A piece set to stay still is never chosen.
            assert!(arm_hanging(&[group.clone()], &[p], &BTreeSet::from([group.source_root.clone()]), None, &sk, &state).is_empty(), "{anchor}");
        }
    }
    #[test]
    fn with_hanging_bends_a_piece_on_an_arm_keeps_a_floor_of_pull() {
        // The rules as they were before the cloth switches: every switch off.
        crate::cloth_switches::with(crate::cloth_switches::Switches::OFF, || {
            let bends = Switches { hanging_bends: true, ..Switches::OFF };
            for (choice, floor) in [(None, HANG_ARM_BEND_FLOOR), (Some("soft"), HANG_ARM_BEND_FLOOR * 0.7), (Some("stiff"), HANG_ARM_BEND_FLOOR)] {
                let (off, on) = (rows("arm_lower_L", choice), cloth_switches::with(bends, || rows("arm_lower_L", choice)));
                // Without the switch an arm strip's pull fades under the floor toward its hem (Stiffer stays above it).
                assert_eq!(off.iter().any(|(bone, _, now)| bone != "piece0" && now[0] < floor), choice != Some("stiff"), "{choice:?}");
                for ((bone, _, a), (_, _, b)) in off.iter().zip(&on) {
                    if bone == "piece0" {
                        assert_eq!(a, b);
                        continue;
                    }
                    assert_eq!(b[0], a[0].max(floor), "{choice:?} {bone}");
                    assert_eq!([a[1], a[2], a[3], a[4], a[5], a[6], a[7]], [b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
                }
            }
            // Elsewhere the switch changes nothing.
            for anchor in ["spine_3", "neck_0"] {
                assert_eq!(rows(anchor, None), cloth_switches::with(bends, || rows(anchor, None)), "{anchor}");
            }
        })
    }
    /// The moving rows of a piece hung from `anchor` (16 in straight down) after
    /// `hang_loose`, by bone, each with the hero recipe's maps of its point.
    fn recipe_rows(anchor: &str, choice: Option<&str>) -> Vec<(String, crate::secondary_auto::Maps, crate::secondary_auto::Extras)> {
        let (sk, group) = rig(anchor, [0., 0., 55.], &line([0., 4., 55.], [0., 0., -1.], 5), true);
        let lookup = sk.indices();
        let state = transforms::bind_state(&sk).unwrap();
        let p = part(crate::parts::Kind::Accessory, crate::parts::NO_IDENTITY, &group);
        let mut s = Surface { points: vec![], faces: vec![], influences: vec![], enabled: vec![], initial_proxy_positions: 0,
            fixed_positions_not_on_dynamic_faces: 0, components: 1, degenerate_triangles_excluded: 0, overlay_followers: serde_json::Value::Null };
        let mut maps = vec![];
        crate::secondary_auto::append_capped(&mut s, &group, &p, &lookup, &lookup, &sk, &state, choice, None, &mut maps, None, None, &mut BTreeMap::new(), &mut BTreeMap::new(), cloth_switches::switches()).unwrap();
        let reach = hanging_reach(&group, &p, &sk, &state, &lookup).unwrap();
        let mut extras = BTreeMap::new();
        hang_loose(&group, &sk, &state, &lookup, &lookup, &s, &mut maps, 0, reach, 0.5, choice, None, &mut BTreeMap::new(), &mut extras, cloth_switches::switches()).unwrap();
        (0..maps.len()).filter(|&i| s.enabled[i]).map(|i| (sk.names[*s.influences[i].keys().next().unwrap()].clone(), maps[i], extras.get(&i).copied().unwrap_or_default())).collect()
    }
    const RECIPE: Switches = Switches { split_pull: true, hero_damping: true, point_radius: true, point_friction: true, strip_gravity: true, ..Switches::OFF };
    #[test]
    fn split_pull_gives_the_goal_and_goal_damping_of_the_compiled_pulls() {
        use crate::preview_cloth::pulls;
        // Goal 0.0799 with goal damping 0.3595 compiles to a position pull of
        // 0.060 and a force pull of 0.006, goal 0.0916 with 0.2233 to 0.047 and
        // 0.008.
        for ((position, force), (goal, damping)) in [((0.06, 0.006), (0.0799, 0.3595)), ((0.047, 0.008), (0.0916, 0.2233))] {
            let (g, d) = split_pull(position, force);
            assert!((g - goal).abs() < 2e-4 && (d - damping).abs() < 2e-3, "{g} {d}");
            let (p, f) = pulls(g, d);
            assert!((p - position).abs() < 1e-6 && (f - force).abs() < 1e-6, "{p} {f}");
        }
        // Without goal damping both pulls are the pull's own.
        let (p, f) = pulls(0.5, 0.);
        assert!((p - 0.2).abs() < 1e-7 && (f - 0.2).abs() < 1e-7);
        // A pull that would reach 1 stays at the cap; the goal damping keeps the position pull.
        let (g, d) = split_pull(0.52, 0.51);
        assert!((g - HERO_GOAL_CAP).abs() < 1e-12 && d > 0.);
        assert!((pulls(g, d).0 - 0.52).abs() < 1e-6 && pulls(g, d).1 < 0.51);
    }
    #[test]
    fn with_the_hero_recipe_a_hanging_piece_on_an_arm_or_the_torso_takes_the_heroes_values() {
        // The rules as they were before the cloth switches: every switch off.
        crate::cloth_switches::with(crate::cloth_switches::Switches::OFF, || {
            use crate::preview_cloth::pulls;
            for (anchor, piece) in [("arm_lower_L", HeroPiece::Arm), ("spine_3", HeroPiece::Torso)] {
                let off = recipe_rows(anchor, None);
                let on = cloth_switches::with(RECIPE, || recipe_rows(anchor, None));
                let [position, force] = if piece == HeroPiece::Arm { HERO_ARM_PULLS } else { HERO_STRIP_PULLS };
                let mut last = (1., 1.);
                for ((bone, a, none), (_, b, extra)) in off.iter().zip(&on) {
                    assert_eq!(none, &[0.; 3], "{anchor} {bone}: no maps without the switches");
                    if bone == "piece0" {
                        assert_eq!((a, extra), (b, &[0.; 3]), "{anchor}: the root joint keeps its values");
                        continue;
                    }
                    let t: f64 = bone.trim_start_matches("piece").parse::<f64>().unwrap() / 4.;
                    let at = |v: [f64; 2]| v[1] + (v[0] - v[1]) * (1. - t).powi(HERO_PULL_FALL);
                    // The compiled position and force pulls are the heroes' at t.
                    let (p, f) = pulls(b[0], extra[0]);
                    assert!((p - at(position)).abs() < 1e-6 && (f - at(force)).abs() < 1e-6, "{anchor} {bone}: {p} {f}");
                    assert!(f < p && p <= last.0 && f <= last.1, "{anchor} {bone}: both fall toward the hem, force below position");
                    last = (p, f);
                    // No drag; three times the gravity on an arm; the radius of its piece and friction.
                    assert_eq!(b[1], 0., "{anchor} {bone}");
                    assert_eq!(b[3], if piece == HeroPiece::Arm { STRIP_GRAVITY } else { 1. }, "{anchor} {bone}");
                    assert_eq!([extra[1], extra[2]], [HERO_RADIUS[piece as usize], HERO_FRICTION], "{anchor} {bone}");
                    // Travel limit and tethers stay.
                    assert_eq!([a[2], a[4], a[5], a[6], a[7]], [b[2], b[4], b[5], b[6], b[7]], "{anchor} {bone}");
                }
                // At the hem the heroes' hem values.
                let (p, f) = pulls(on[on.len() - 1].1[0], on[on.len() - 1].2[0]);
                assert!((p - position[1]).abs() < 1e-6 && (f - force[1]).abs() < 1e-6);
                // Each switch alone changes its own value only.
                let only = |s: Switches| cloth_switches::with(s, || recipe_rows(anchor, None));
                let changed = |s: Switches| -> Vec<&str> {
                    let got = only(s);
                    let mut names = vec![];
                    for ((_, a, x), (_, b, y)) in off.iter().zip(&got) {
                        for (k, name) in [(0, "pull"), (1, "drag"), (3, "gravity")] {
                            if a[k] != b[k] && !names.contains(&name) { names.push(name); }
                        }
                        for (k, name) in [(0, "goal damping"), (1, "radius"), (2, "friction")] {
                            if x[k] != y[k] && !names.contains(&name) { names.push(name); }
                        }
                    }
                    names
                };
                assert_eq!(changed(Switches { split_pull: true, ..Switches::OFF }), ["pull", "goal damping"], "{anchor}");
                assert_eq!(changed(Switches { hero_damping: true, ..Switches::OFF }), ["drag"], "{anchor}");
                assert_eq!(changed(Switches { point_radius: true, ..Switches::OFF }), ["radius"], "{anchor}");
                assert_eq!(changed(Switches { point_friction: true, ..Switches::OFF }), ["friction"], "{anchor}");
                assert_eq!(changed(Switches { strip_gravity: true, ..Switches::OFF }).len(), usize::from(piece == HeroPiece::Arm), "{anchor}: a torso piece keeps its gravity");
            }
            // A piece hung elsewhere (from the neck) keeps every value.
            assert_eq!(recipe_rows("neck_0", None), cloth_switches::with(RECIPE, || recipe_rows("neck_0", None)));
        })
    }
    #[test]
    fn with_split_pull_the_arm_pieces_pull_floor_gives_way_to_the_split_pulls() {
        use crate::preview_cloth::pulls;
        let bends = Switches { hanging_bends: true, ..Switches::OFF };
        let split = Switches { split_pull: true, ..bends };
        let (floor, heroes) = (cloth_switches::with(bends, || recipe_rows("arm_lower_L", None)), cloth_switches::with(split, || recipe_rows("arm_lower_L", None)));
        // The floor held both pulls at 0.083 or more; split, the hem's position
        // pull is the heroes' 0.06 and its force pull a tenth of that.
        let hem = |rows: &[(String, crate::secondary_auto::Maps, crate::secondary_auto::Extras)]| pulls(rows[rows.len() - 1].1[0], rows[rows.len() - 1].2[0]);
        let (p, f) = hem(&floor);
        assert!(p > 0.08 && (p - f).abs() < 1e-12, "{p} {f}");
        let (p, f) = hem(&heroes);
        assert!((p - 0.06).abs() < 1e-6 && (f - 0.006).abs() < 1e-6, "{p} {f}");
        assert!(heroes.iter().any(|(bone, row, _)| bone != "piece0" && row[0] < HANG_ARM_BEND_FLOOR));
    }
    const MIDDLE: Switches = Switches { middle_recipe: true, ..RECIPE };
    #[test]
    fn with_the_middle_recipe_the_pulls_drag_and_gravity_go_halfway_to_the_heroes() {
        // The rules as they were before the cloth switches: every switch off.
        crate::cloth_switches::with(crate::cloth_switches::Switches::OFF, || {
            use crate::preview_cloth::pulls;
            for (anchor, piece) in [("arm_lower_L", HeroPiece::Arm), ("spine_3", HeroPiece::Torso)] {
                for choice in [None, Some("stiff"), Some("soft")] {
                    let own = recipe_rows(anchor, choice);
                    let heroes = cloth_switches::with(RECIPE, || recipe_rows(anchor, choice));
                    let middle = cloth_switches::with(MIDDLE, || recipe_rows(anchor, choice));
                    for (((bone, a, _), (_, h, x)), (_, m, y)) in own.iter().zip(&heroes).zip(&middle) {
                        if bone == "piece0" {
                            assert_eq!((a, y), (m, &[0.; 3]), "{anchor} {choice:?}: the root joint keeps its values");
                            continue;
                        }
                        // The compiled position and force pulls lie halfway between
                        // the piece's own (one pull for both) and the heroes'.
                        let ((p0, f0), (p1, f1), (p, f)) = (pulls(a[0], 0.), pulls(h[0], x[0]), pulls(m[0], y[0]));
                        assert!((p - (p0 + p1) / 2.).abs() < 1e-6 && (f - (f0 + f1) / 2.).abs() < 1e-6, "{anchor} {choice:?} {bone}: {p} {f}");
                        assert!(f <= p + 1e-9, "{anchor} {choice:?} {bone}");
                        // Half the drag; twice the gravity on an arm, a torso piece's own.
                        assert!((m[1] - (a[1] + h[1]) / 2.).abs() < 1e-12, "{anchor} {choice:?} {bone}");
                        assert_eq!(m[3], if piece == HeroPiece::Arm { 2. } else { 1. }, "{anchor} {choice:?} {bone}");
                        // The radius and friction whole; travel limit and tethers stay.
                        assert_eq!([y[1], y[2]], [x[1], x[2]], "{anchor} {choice:?} {bone}");
                        assert_eq!([a[2], a[4], a[5], a[6], a[7]], [m[2], m[4], m[5], m[6], m[7]], "{anchor} {choice:?} {bone}");
                    }
                }
            }
            // Alone, or beside the hanging rules' own switches, it changes nothing,
            // and a piece hung elsewhere keeps every value.
            let bends = Switches { hanging_bends: true, ..Switches::OFF };
            for anchor in ["arm_lower_L", "spine_3", "neck_0"] {
                assert_eq!(recipe_rows(anchor, None), cloth_switches::with(Switches { middle_recipe: true, ..Switches::OFF }, || recipe_rows(anchor, None)), "{anchor}");
                assert_eq!(cloth_switches::with(bends, || recipe_rows(anchor, None)), cloth_switches::with(Switches { middle_recipe: true, ..bends }, || recipe_rows(anchor, None)), "{anchor}");
            }
            assert_eq!(recipe_rows("neck_0", None), cloth_switches::with(MIDDLE, || recipe_rows("neck_0", None)));
        })
    }
    #[test]
    fn with_the_middle_recipe_the_arm_pieces_pull_floor_stays_in_the_pull_it_goes_from() {
        use crate::preview_cloth::pulls;
        let bends = Switches { hanging_bends: true, ..Switches::OFF };
        let (floor, heroes, middle) = (
            cloth_switches::with(bends, || recipe_rows("arm_lower_L", None)),
            cloth_switches::with(Switches { hanging_bends: true, ..RECIPE }, || recipe_rows("arm_lower_L", None)),
            cloth_switches::with(Switches { hanging_bends: true, ..MIDDLE }, || recipe_rows("arm_lower_L", None)),
        );
        let hem = |rows: &[(String, crate::secondary_auto::Maps, crate::secondary_auto::Extras)]| pulls(rows[rows.len() - 1].1[0], rows[rows.len() - 1].2[0]);
        // The floor's 0.083 for both and the heroes' 0.06 and 0.006 meet at
        // about 0.071 and 0.044.
        let ((p0, f0), (p1, f1), (p, f)) = (hem(&floor), hem(&heroes), hem(&middle));
        assert!(p0 > 0.08 && (p0 - f0).abs() < 1e-12 && (p1 - 0.06).abs() < 1e-6, "{p0} {p1}");
        assert!((p - (p0 + p1) / 2.).abs() < 1e-6 && (f - (f0 + f1) / 2.).abs() < 1e-6, "{p} {f}");
        assert!((p - 0.0713).abs() < 1e-3 && (f - 0.0443).abs() < 1e-3, "{p} {f}");
    }
    #[test]
    fn a_movement_setting_still_acts_on_the_hero_recipe() {
        let (auto, stiff, soft) = cloth_switches::with(RECIPE, || (recipe_rows("arm_lower_L", None), recipe_rows("arm_lower_L", Some("stiff")), recipe_rows("arm_lower_L", Some("soft"))));
        for (((bone, a, x), (_, st, y)), (_, so, z)) in auto.iter().zip(&stiff).zip(&soft) {
            if bone == "piece0" {
                continue;
            }
            assert!((st[0] - (a[0] + 0.25).min(HERO_GOAL_CAP)).abs() < 1e-12 && (so[0] - (a[0] * 0.7).max(0.01)).abs() < 1e-12, "{bone}");
            assert_eq!((a[1], st[1], so[1]), (0., 0.05, 0.), "{bone}: Stiffer keeps its drag");
            assert_eq!((x, x), (y, z), "{bone}: the goal damping, radius and friction stay");
        }
    }
    /// Each proxy point's place, joint (its largest weight), pull and the hero
    /// recipe's maps (0 without them).
    fn proxy_points(proxy: &[u8]) -> Vec<([f64; 3], String, f64, [f64; 3])> {
        let d = Dmx::parse(proxy.to_vec()).unwrap();
        let bind = surface::binds(&d).unwrap();
        let vertex = d.elements.iter().find(|e| e.kind == "DmeVertexData" && e.get("cloth_enable$0").is_some()).unwrap();
        let raw = |name: &str| -> Option<Vec<[u8; 4]>> { Some(d.value_bytes(vertex.get(name)?)?.chunks_exact(4).map(|c| c.try_into().unwrap()).collect()) };
        let floats = |name: &str| raw(name).map(|v| v.into_iter().map(|b| f32::from_le_bytes(b) as f64).collect::<Vec<_>>());
        let positions = floats("position$0").unwrap();
        let weights = floats("blendweights$0").unwrap();
        let joints: Vec<i32> = raw("blendindices$0").unwrap().into_iter().map(i32::from_le_bytes).collect();
        let slots = match vertex.get("jointCount") { Some(deadlock_dmx::Value::Integer(n)) => *n as usize, other => panic!("jointCount {other:?}") };
        let n = positions.len() / 3;
        let goals = floats("cloth_goal_strength$0").unwrap();
        let map = |name: &str| floats(name).unwrap_or_else(|| vec![0.; n]);
        let (damping, radius, friction) = (map("cloth_goal_damping$0"), map("cloth_collision_radius$0"), map("cloth_friction$0"));
        (0..n).map(|i| {
            let best = (0..slots).max_by(|&a, &b| weights[i * slots + a].total_cmp(&weights[i * slots + b])).unwrap();
            let joint = d.elements[bind.palette[joints[i * slots + best] as usize]].name.clone();
            ([positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]], joint, goals[i], [damping[i], radius[i], friction[i]])
        }).collect()
    }
    #[test]
    fn through_setup_the_hero_recipe_changes_only_the_hanging_pieces_and_no_capsule() {
        let kinds = [("spring0", "cloth"), ("spring1", "cloth"), ("spring2", "cloth"), ("spring3", "cloth")];
        let hanging = Switches { hanging_pieces: true, ..Switches::OFF };
        let recipe = Switches { hanging_pieces: true, ..RECIPE };
        let (off, on) = (panels_with(&kinds, hanging), panels_with(&kinds, recipe));
        // Without hanging pieces the recipe's switches change nothing at all.
        let plain = panels_with(&kinds, Switches::OFF);
        let alone = panels_with(&kinds, RECIPE);
        assert_eq!(serde_json::to_vec(&alone).unwrap(), serde_json::to_vec(&plain).unwrap());
        assert_eq!(alone.proxy, plain.proxy);
        // The capsules (none on this model) stay as they are, and so do the groups and parts.
        assert_eq!(serde_json::to_value(&on.body_colliders).unwrap(), serde_json::to_value(&off.body_colliders).unwrap());
        assert_eq!(serde_json::to_value(&on.parts).unwrap(), serde_json::to_value(&off.parts).unwrap());
        // Only the hanging panels' joints below their roots carry the maps; the
        // proxy without the recipe has none of them.
        assert!(proxy_points(&off.proxy).iter().all(|p| p.3 == [0.; 3]));
        let panel_of = |bone: &str| on.groups.iter().find(|g| g.bones.iter().any(|b| b == bone) && kinds.iter().any(|(r, _)| *r == g.source_root));
        let points = proxy_points(&on.proxy);
        let sk = surface::binds(&panels_model()).unwrap().skeleton;
        let mut built = 0;
        for (k, (place, bone, goal, extra)) in points.iter().enumerate() {
            if extra == &[0.; 3] {
                continue;
            }
            built += 1;
            let group = panel_of(bone).unwrap_or_else(|| panic!("{bone} is not a hanging panel's"));
            assert_ne!(bone, &group.root, "the root joint keeps its values");
            assert!(torso_anchor(&group.anchor, &sk), "{}", group.anchor);
            assert!(extra[0] > 0. && (extra[2] - HERO_FRICTION).abs() < 1e-6 && *goal < HERO_GOAL_CAP + 1e-6, "{bone} {extra:?}");
            // The radius never reaches into a capsule at rest.
            assert!(extra[1] <= HERO_RADIUS[HeroPiece::Torso as usize] + 1e-6, "{bone}");
            for c in &on.body_colliders {
                let room = crate::body_colliders::segment_distance(*place, c.endpoints_world[0], c.endpoints_world[1]).0 - c.radius_world - crate::body_colliders::CLEARANCE;
                assert!(extra[1] <= room.max(0.) + 1e-5, "{bone} in {}: radius {} room {room}", c.bone, extra[1]);
            }
            // The preview's point has the same goal damping.
            assert!((on.preview_points[k].goal_damping - extra[0]).abs() < 1e-6, "{bone}");
        }
        assert!(built > 0);
        // Every point of the other parts is as without the recipe.
        let before = proxy_points(&off.proxy);
        assert_eq!(points.len(), before.len());
        for (k, (p, q)) in points.iter().zip(&before).enumerate() {
            if panel_of(&p.1).is_none() {
                assert_eq!((p.2, p.3), (q.2, q.3), "{}", p.1);
                assert_eq!(on.preview_points.get(k), off.preview_points.get(k), "{}", p.1);
            }
        }
        // The predicted compiled model splits the pulls of those points only.
        let predicted = crate::preview_cloth::predict(&on).unwrap().unwrap();
        let integrators = predicted.native.get("m_NodeIntegrator").unwrap().array().unwrap();
        let split = integrators.iter().filter(|v| {
            let n = |k: &str| v.get(k).and_then(|x| x.number().ok()).unwrap_or(0.);
            n("flAnimationVertexAttraction") > n("flAnimationForceAttraction") + 1e-6
        }).count();
        assert!(split > 0 && split <= built, "{split} of {built}");
        // The preview's packet carries the goal damping, and its nodes move by the position pull.
        let packet: Vec<_> = predicted.packet.motion.iter().filter(|m| m.motion.goal_damping > 0.).collect();
        assert!(!packet.is_empty() && packet.len() <= built);
        for m in packet {
            let v = crate::preview_cloth::node_values(&m.motion, None, None);
            assert!((v.attraction - crate::preview_cloth::pulls(m.motion.goal, m.motion.goal_damping).0).abs() < 1e-12);
            assert!(v.attraction > crate::preview_cloth::game_values(m.motion.goal, 0., 0., 0.).attraction);
        }
        // A capsule beside a point takes from its radius only what it needs.
        let (k, (place, _, _, extra)) = points.iter().enumerate().find(|(_, p)| p.3[1] > 0.5).unwrap();
        let near = crate::proxy_source::ColliderProposal { bone: "pelvis".into(), tip_bone: String::new(), endpoints_local: [[0.; 3]; 2],
            endpoints_world: [[place[0] + 1., place[1] - 5., place[2]], [place[0] + 1., place[1] + 5., place[2]]], radius_local: 0.5, radius_world: 0.5 };
        let fitted = proxy_points(&crate::body_colliders::fit_radii(on.proxy.clone(), &[near]).unwrap());
        assert!((fitted[k].3[1] - (1. - 0.5 - crate::body_colliders::CLEARANCE)).abs() < 1e-5, "{} was {}", fitted[k].3[1], extra[1]);
        assert!(fitted.iter().zip(&points).all(|(a, b)| a.3[1] <= b.3[1] + 1e-9 && (a.3[0], a.3[2]) == (b.3[0], b.3[2])));
    }
}
#[cfg(test)]
mod seam_held_tests {
    use super::*;
    use super::hanging_tests::panels_with;
    use crate::cloth_switches::Switches;
    fn piece(name: &str) -> Group {
        let bones: Vec<String> = (0..4).map(|k| format!("{name}{k}")).collect();
        Group { source_root: bones[0].clone(), root: bones[0].clone(), anchor: "pelvis".into(), bones: bones.clone(), weighted_bones: bones }
    }
    fn seam(a: &str, b: &str) -> [String; 2] {
        [a.to_string(), b.to_string()]
    }
    #[test]
    fn a_hanging_piece_seamed_to_cloth_that_does_not_hang_keeps_its_values() {
        // 0 hangs, seamed to 1 (firm); 2 and 3 hang, seamed only to each
        // other; 4 hangs seamed to 5 (hangs), which is seamed to 6 (firm);
        // 7 hangs without seams.
        let groups: Vec<Group> = ["a", "b", "c", "d", "e", "f", "g", "h"].iter().map(|n| piece(n)).collect();
        let hanging = BTreeSet::from([0, 2, 3, 4, 5, 7]);
        let seams = [seam("a1", "b1"), seam("a2", "b2"), seam("c1", "d1"), seam("c3", "d3"), seam("e2", "f2"), seam("f3", "g3")];
        assert_eq!(seam_held(&groups, &hanging, &seams), BTreeSet::from([0, 4, 5]));
        // Without seams, or with no piece hanging, nothing is held.
        assert!(seam_held(&groups, &hanging, &[]).is_empty());
        assert!(seam_held(&groups, &BTreeSet::new(), &seams).is_empty());
        // Every piece of a seamed set hangs: none is held.
        assert!(seam_held(&groups, &(0..8).collect(), &seams).is_empty());
        // A seam to a bone of no piece holds nothing.
        assert!(seam_held(&groups, &hanging, &[seam("h1", "elsewhere")]).is_empty());
    }
    #[test]
    fn panels_seamed_only_to_each_other_hang_together() {
        // The four panels as plain cloth, all hanging, joined in two pairs.
        let kinds = [("spring0", "cloth"), ("spring1", "cloth"), ("spring2", "cloth"), ("spring3", "cloth")];
        let hanging = Switches { hanging_pieces: true, ..Switches::OFF };
        let (loose, seamed) = (panels_with(&kinds, hanging), panels_with(&kinds, Switches { column_seams: true, ..hanging }));
        assert!(!seamed.column_seams.is_empty() && loose.column_seams.is_empty());
        assert_eq!(serde_json::to_value(&seamed.preview_nodes).unwrap(), serde_json::to_value(&loose.preview_nodes).unwrap());
        assert_eq!(serde_json::to_value(&seamed.preview_points).unwrap(), serde_json::to_value(&loose.preview_points).unwrap());
        assert_eq!(seamed.travel_before_body, loose.travel_before_body);
        // ...and they do move as hanging pieces.
        let plain = panels_with(&kinds, Switches { column_seams: true, ..Switches::OFF });
        assert_ne!(serde_json::to_value(&seamed.preview_nodes).unwrap(), serde_json::to_value(&plain.preview_nodes).unwrap());
    }
}
#[cfg(test)]
mod breast_motion_tests {
    use super::*;
    use crate::parts::{Kind, BREAST_MOTION_OFF};
    /// A part typed Breast (by the preparation's part type or on the Physics
    /// page) stays still while Breast motion is off or unset, and bounces with it on.
    #[test]
    fn a_part_typed_breast_moves_only_with_breast_motion_on() {
        use deadlock_project::customization::SecondaryMotion;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/long_skirt");
        let d = Dmx::parse(std::fs::read(dir.join("panels.dmx")).unwrap()).unwrap();
        let oracle: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("oracle.json")).unwrap()).unwrap();
        let mut skeleton = surface::binds(&d).unwrap().skeleton;
        skeleton.flags.fill(64);
        let extra: Vec<String> = skeleton.names.iter().filter(|n| n.starts_with(PREFIX)).cloned().collect();
        let source = SourceBinding { source_sha256: hash(d.bytes()), original_sha256: "0".repeat(64), skeleton, extra_names: extra.clone(), required_extra_names: extra };
        let mut p = Project::default();
        p.original_model = "models/heroes_staging/hornet_v3/hornet.vmdl".into();
        p.customization.enabled = Some(true);
        p.customization.secondary_motion = Some(SecondaryMotion { enabled: Some(true), preset: Some("automatic".into()), ..Default::default() });
        p.preparation_options.values.insert("preserve_physics_bones".into(), true.into());
        p.preparation_options.values.insert("physics_roots".into(), oracle["roots"].clone());
        p.preparation_options.values.insert("physics_kinds".into(), serde_json::json!({"spring0": "breast"}));
        let kind = |p: &Project| {
            let setup = setup(p, &d, Some(&source), &CancellationToken::new()).unwrap().unwrap();
            let part = setup.parts.iter().find(|part| part.root == "spring0").unwrap().clone();
            (part.kind, part.reason, setup.still_roots.contains(&"spring0".to_string()))
        };
        for breasts in [None, Some(false)] {
            let mut q = p.clone();
            if let Some(on) = breasts { q.preparation_options.values.insert("breast_motion".into(), on.into()); }
            assert_eq!(kind(&q), (Kind::Rigid, BREAST_MOTION_OFF.to_string(), true), "{breasts:?}");
            // Typed Breast on the Physics page: still too.
            q.customization.secondary_motion.as_mut().unwrap().part_kinds = Some(BTreeMap::from([("spring1".to_string(), "breast".to_string())]));
            let setup = setup(&q, &d, Some(&source), &CancellationToken::new()).unwrap().unwrap();
            assert!(setup.parts.iter().all(|part| part.kind != Kind::Breast), "{breasts:?}");
        }
        p.preparation_options.values.insert("breast_motion".into(), true.into());
        let (on, _, still) = kind(&p);
        assert_eq!((on, still), (Kind::Breast, false));
    }
}
#[cfg(test)]
mod reference_switch_tests {
    use super::*;
    use crate::cloth_switches::{self, Switches, SWITCHES};
    #[test]
    fn a_reference_preset_makes_its_groups_parts_and_preview_with_every_cloth_switch_off() {
        // The long-skirt test model's four panels as plain cloth, which the
        // switches in force move as hanging pieces.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/long_skirt");
        let d = Dmx::parse(std::fs::read(dir.join("panels.dmx")).unwrap()).unwrap();
        let oracle: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("oracle.json")).unwrap()).unwrap();
        let roots: Vec<String> = serde_json::from_value(oracle["roots"].clone()).unwrap();
        let mut skeleton = surface::binds(&d).unwrap().skeleton;
        skeleton.flags.fill(64);
        let extra: Vec<String> = skeleton.names.iter().filter(|n| n.starts_with(PREFIX)).cloned().collect();
        let source = SourceBinding { source_sha256: hash(d.bytes()), original_sha256: "0".repeat(64), skeleton, extra_names: extra.clone(), required_extra_names: extra };
        let kinds: BTreeMap<String, String> = (0..4).map(|k| (format!("spring{k}"), "cloth".to_string())).collect();
        let none = BTreeMap::new();
        let cancel = CancellationToken::new();
        let made = |on: Switches| {
            let reviewed = reviewed_groups_under(&d, &roots, &source, &BTreeSet::new(), &BTreeMap::new(), on).unwrap();
            let parts = crate::parts::analyze_with(&d, &reviewed.groups, &kinds, on, &cancel).unwrap();
            (reviewed, parts)
        };
        let preview = |reviewed: &Reviewed, parts: &[crate::parts::Part], on: Switches| {
            let body = body_points(&d, &reviewed.groups, &reviewed.left_out, &cancel).unwrap();
            let mut nodes = vec![];
            crate::hair_fork::held_back(|| generate_inner(&d, &reviewed.groups, &none, &BTreeMap::new(), &BTreeMap::new(), Some(parts), Some(&body), None, &BTreeSet::new(), &[], &[], &mut nodes, &mut vec![], &mut BTreeMap::new(), on, &cancel)).unwrap();
            nodes
        };
        fn json<T: Serialize + ?Sized>(value: &T) -> serde_json::Value {
            serde_json::to_value(value).unwrap()
        }
        // What a reference preset (and Automatic reusing the reference) makes...
        let (reviewed, parts) = made(switches_for(true));
        let nodes = reference_preview(&d, &reviewed.groups, &reviewed.left_out, &none, &BTreeMap::new(), &BTreeMap::new(), &parts, &cancel);
        assert!(!nodes.is_empty());
        // ...is what every switch off makes,
        let (off, off_parts) = made(Switches::OFF);
        let off_nodes = preview(&off, &off_parts, Switches::OFF);
        assert_eq!(reviewed, off);
        assert_eq!((json(&parts), json(&nodes)), (json(&off_parts), json(&off_nodes)));
        // also inside a test's own switches,
        let (inner, inner_parts) = cloth_switches::with(SWITCHES, || made(switches_for(true)));
        assert_eq!((inner, json(&inner_parts)), (off.clone(), json(&off_parts)));
        // while the switches in force move this model otherwise.
        let (on, on_parts) = made(SWITCHES);
        assert_ne!(json(&preview(&on, &on_parts, SWITCHES)), json(&off_nodes));
        // A joint within float noise of its parent: the switches in force make
        // no joint of it, a reference preset keeps it as before them.
        let d = super::no_length_tests::noisy("dmb_secondary_garment_tip");
        let garment = |on: Switches| reviewed_groups_under(&d, &["garment_root".to_string()], &super::no_length_tests::binding(&d), &BTreeSet::new(), &BTreeMap::new(), on).unwrap();
        assert_ne!(garment(SWITCHES), garment(Switches::OFF));
        assert_eq!(cloth_switches::with(SWITCHES, || garment(switches_for(true))), garment(Switches::OFF));
        // Automatic, not reusing the reference, takes the switches in force.
        assert_eq!(switches_for(false), SWITCHES);
        assert_eq!(cloth_switches::with(Switches::OFF, || switches_for(false)), Switches::OFF);
    }
}
#[cfg(test)]
mod drag_and_skirt_pull_setup_tests {
    use super::*;
    use super::hanging_tests::panels_with;
    use crate::cloth_switches::Switches;
    use crate::parts::Kind;
    /// The long-skirt test model's four panels as a long skirt, with every
    /// switch off and with `on`: the movement preview's points side by side.
    fn points(on: Switches) -> (Setup, Setup) {
        let (off, with) = (panels_with(&[], Switches::OFF), panels_with(&[], on));
        assert!(off.long_skirt.is_some() && with.long_skirt.is_some());
        assert_eq!(off.preview_points.len(), with.preview_points.len());
        (off, with)
    }
    #[test]
    fn with_pull_drag_the_build_and_the_preview_give_cloth_skirts_tails_and_accessories_the_drag_of_their_pull() {
        use crate::secondary_auto::{pull_drag, pull_drag_kind, CLOTH_DRAG, SKIRT_PULL_FLOOR};
        // Alone: a long skirt's firm root rows lose their drag, its weakly
        // pulled joints keep the whole drag.
        let (off, on) = points(Switches { pull_drag: true, ..Switches::OFF });
        let (mut roots, mut kept) = (0, 0);
        for (a, b) in off.preview_points.iter().zip(&on.preview_points) {
            assert_eq!((a.kind, a.goal, a.gravity, a.travel, &a.caps), (b.kind, b.goal, b.gravity, b.travel, &b.caps));
            if a.kind.is_some_and(pull_drag_kind) && a.drag == CLOTH_DRAG {
                assert_eq!(b.drag, pull_drag(b.goal), "{a:?} {b:?}");
                roots += usize::from(b.drag == 0.);
                kept += usize::from(b.drag == CLOTH_DRAG);
            } else {
                assert_eq!(a.drag, b.drag, "{a:?}");
            }
        }
        assert!(roots > 0 && kept > 0, "{roots} {kept}");
        assert_ne!(off.proxy, on.proxy, "the build writes the new drag");
        // With skirt_pull the skirt's joints have the floor's pull, and the
        // drag of that pull; the preview's bone values follow.
        let (pulled, both) = (panels_with(&[], Switches { skirt_pull: true, ..Switches::OFF }), panels_with(&[], Switches { pull_drag: true, skirt_pull: true, ..Switches::OFF }));
        let mut skirt = 0;
        for (a, b) in pulled.preview_nodes.iter().zip(&both.preview_nodes) {
            assert_eq!((&a.bone, a.goal, a.gravity, a.travel), (&b.bone, b.goal, b.gravity, b.travel));
            if a.kind == Kind::LongSkirt && a.goal == SKIRT_PULL_FLOOR {
                assert!(a.drag == CLOTH_DRAG && (b.drag - pull_drag(SKIRT_PULL_FLOOR)).abs() < 1e-12, "{a:?} {b:?}");
                skirt += 1;
            }
        }
        assert!(skirt > 0);
    }
    #[test]
    fn with_skirt_pull_a_long_skirt_s_joints_below_the_root_keep_the_floor() {
        let (off, on) = points(Switches { skirt_pull: true, ..Switches::OFF });
        let mut raised = 0;
        for (a, b) in off.preview_points.iter().zip(&on.preview_points) {
            assert_eq!((a.kind, a.drag, a.gravity, a.travel, &a.caps), (b.kind, b.drag, b.gravity, b.travel, &b.caps));
            // A moving point below the root (fixed points carry no values).
            if a.kind == Some(Kind::LongSkirt) && a.gravity > 0. && a.goal < 0.999 {
                assert!(a.goal <= 0.12 + 1e-9 && b.goal == crate::secondary_auto::SKIRT_PULL_FLOOR, "{a:?} {b:?}");
                raised += 1;
            } else {
                assert_eq!(a.goal, b.goal, "{a:?}");
            }
        }
        assert!(raised > 0);
        assert_ne!(off.proxy, on.proxy, "the build writes the new pull");
    }
}
#[cfg(test)]
mod no_length_tests {
    use super::*;
    use crate::cloth_switches::{self, Switches};
    #[test]
    fn with_the_switch_no_length_grows_with_the_model_s_size() {
        let tall = [[0., 0., 0.], [3., 4., 86.], [-1., 0., 40.]];
        assert_eq!(no_length(tall, false), NO_LENGTH);
        let size = norm([3., 4., 86.]);
        assert!((no_length(tall, true) - size * NO_LENGTH_SHARE).abs() < 1e-18);
        // A small model, no joints or no measurable size: the fixed distance.
        assert_eq!(no_length([[0., 2., 1.]], true), NO_LENGTH);
        assert_eq!(no_length([], true), NO_LENGTH);
        assert_eq!(no_length([[f64::NAN, 0., 0.]], true), NO_LENGTH);
    }
    /// The test chain (`tests/fixtures/secondary/chain.dmx`) with `bone`'s own
    /// position set to `own`.
    fn moved(bytes: Vec<u8>, bone: &str, own: [f32; 3]) -> Dmx {
        let sk = surface::binds(&Dmx::parse(bytes.clone()).unwrap()).unwrap().skeleton;
        let at = sk.names.iter().position(|n| n == bone).unwrap();
        let old: Vec<u8> = sk.positions[at].iter().flat_map(|v| (*v as f32).to_le_bytes()).collect();
        let found: Vec<usize> = bytes.windows(12).enumerate().filter(|(_, w)| *w == old.as_slice()).map(|(i, _)| i).collect();
        let same: Vec<usize> = (0..sk.names.len()).filter(|&i| sk.positions[i] == sk.positions[at]).collect();
        assert_eq!(found.len(), same.len(), "each bone's position is stored once");
        let rank = same.iter().position(|&i| i == at).unwrap();
        let mut bytes = bytes;
        bytes[found[rank]..found[rank] + 12].copy_from_slice(&own.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>());
        let d = Dmx::parse(bytes).unwrap();
        assert_eq!(surface::binds(&d).unwrap().skeleton.positions[at], own.map(f64::from));
        d
    }
    /// The test chain far from the origin (the garment 86 units out from the
    /// pelvis), with `bone` 1.5e-5 units from its parent: float noise on a
    /// tall model.
    pub(super) fn noisy(bone: &str) -> Dmx {
        let bytes = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/secondary/chain.dmx")).unwrap();
        let far = moved(bytes, "dmb_secondary_garment_root", [86., 0., 0.]);
        moved(far.bytes().to_vec(), bone, [1.5e-5, 0., 0.])
    }
    pub(super) fn binding(d: &Dmx) -> SourceBinding {
        let mut s = surface::binds(d).unwrap().skeleton;
        s.flags = vec![64; s.names.len()];
        let extra = s.names[1..].to_vec();
        SourceBinding { source_sha256: hash(d.bytes()), original_sha256: "a".repeat(64), skeleton: s, extra_names: extra.clone(), required_extra_names: extra }
    }
    #[test]
    fn with_the_switch_a_joint_within_float_noise_of_its_parent_has_no_length() {
        let roots = vec!["garment_root".to_string()];
        let c = CancellationToken::new();
        let groups = |d: &Dmx, on: bool| cloth_switches::with(Switches { scaled_no_length: on, ..Switches::OFF }, || reviewed_groups(d, &roots, &binding(d)).unwrap());
        let generated = |d: &Dmx, groups: &[Group], on: bool| cloth_switches::with(Switches { scaled_no_length: on, ..Switches::OFF }, || generate(d, groups, &BTreeMap::new(), &c).map(|_| ()));
        // At the end of the chain: a joint of its own switched off, carried by its parent switched on.
        let d = noisy("dmb_secondary_garment_tip");
        let off = groups(&d, false);
        assert_eq!(off[0].bones, ["dmb_secondary_garment_root", "dmb_secondary_garment_mid", "dmb_secondary_garment_tip"]);
        let on = groups(&d, true);
        assert_eq!(on[0].bones, ["dmb_secondary_garment_root", "dmb_secondary_garment_mid"]);
        assert_eq!(on[0].weighted_bones, on[0].bones);
        generated(&d, &on, true).unwrap();
        // Inside the chain: a joint of its own switched off, carried by its parent
        // switched on, as a joint on its parent is.
        let d = noisy("dmb_secondary_garment_mid");
        let off = groups(&d, false);
        assert_eq!(off[0].bones.len(), 3);
        generated(&d, &off, false).unwrap();
        let on = groups(&d, true);
        assert_eq!(on[0].bones, ["dmb_secondary_garment_root", "dmb_secondary_garment_tip"]);
        generated(&d, &on, true).unwrap();
        // `generate` handed it as a joint refuses it by name switched on.
        let error = generated(&d, &off, true).unwrap_err().to_string();
        assert!(error.contains(&joint_without_length("garment_root", "dmb_secondary_garment_mid", "dmb_secondary_garment_root")), "{error}");
    }
}
#[cfg(test)]
mod fabric_failure_tests {
    use super::*;
    fn part(source_root: &str, bones: &[&str]) -> Group {
        let bones: Vec<String> = bones.iter().map(|b| (*b).to_string()).collect();
        Group { source_root: source_root.into(), root: format!("{PREFIX}{source_root}"), anchor: "pelvis".into(), bones: bones.clone(), weighted_bones: bones }
    }
    #[test]
    fn a_too_flat_skirt_joint_is_named_with_its_part_as_the_moving_parts_list_names_them() {
        let distinct = deadlock_preparation::secondary_bones::distinct_name("飘带A_2_1");
        let parts = [part("衣角A_2", &["dmb_secondary_衣角A_2", "dmb_secondary_衣角A_2_0"]), part("飘带A_2", &["dmb_secondary_飘带A_2", "dmb_secondary_飘带A_2_0", &distinct])];
        let message = "Cloth validation: Fabric surface axes are too nearly parallel: dmb_secondary_飘带A_2_0";
        assert_eq!(named_fabric_failure(&parts, message).unwrap(), "Cloth validation: Fabric surface axes are too nearly parallel: 飘带A_2_0 (moving part 飘带A_2)");
        let message = format!("Fabric surface axes are too nearly parallel: {distinct}");
        assert_eq!(named_fabric_failure(&parts, &message).unwrap(), "Fabric surface axes are too nearly parallel: 飘带A_2_1 (moving part 飘带A_2)");
        // Another message, or a bone of no chosen part, is left as it is.
        assert_eq!(named_fabric_failure(&parts, "Cloth validation: Surface frame crosses disconnected native fabric."), None);
        assert_eq!(named_fabric_failure(&parts, "Fabric surface axes are too nearly parallel: dmb_secondary_other"), None);
        assert_eq!(as_in_model("dmb_secondary_hair_0a1b2c"), "hair_0a1b2c");
    }
    #[test]
    fn a_joint_is_named_with_its_part_as_the_moving_parts_list_names_them() {
        let distinct = deadlock_preparation::secondary_bones::distinct_name("飘带A_2_1");
        let parts = [part("飘带A_2", &["dmb_secondary_飘带A_2", "dmb_secondary_飘带A_2_0", &distinct])];
        assert_eq!(named_joint(&parts, "dmb_secondary_飘带A_2_0"), "飘带A_2_0 (moving part 飘带A_2)");
        assert_eq!(named_joint(&parts, &distinct), "飘带A_2_1 (moving part 飘带A_2)");
        assert_eq!(named_joint(&parts, "dmb_secondary_other"), "other");
    }
}
#[cfg(test)]
mod ring_tests {
    use super::*;
    use crate::parts::{Kind, Part};
    use crate::secondary_auto::{TravelCap, HELD_ROOT_TRAVEL};

    /// One hanging piece of a test rig: its root's angle round the limb in
    /// degrees, its root's distance along the limb, its length, its kind.
    struct Piece {
        angle: f64,
        along: f64,
        length: f64,
        kind: Kind,
    }
    fn piece(angle: f64, along: f64) -> Piece {
        Piece { angle, along, length: 5f64.sqrt(), kind: Kind::Cloth }
    }
    /// A forearm 10 in long along +x (`<prefix>arm_lower_L` to `<prefix>hand_L`,
    /// a twist bone halfway) and one two-joint piece per entry, hung from the
    /// bone `anchor`. Each root sits 2 in off the limb's axis; each tip 1 in
    /// further out and toward the hand, so the piece is `length` long.
    struct Rig {
        sk: deadlock_skeleton::Skeleton,
        groups: Vec<Group>,
        parts: Vec<Part>,
    }
    fn rig(prefix: &str, anchor: &str, pieces: &[Piece]) -> Rig {
        let mut names: Vec<String> = ["chest".to_string(), format!("{prefix}arm_lower_L"), format!("{prefix}hand_L"), format!("{prefix}arm_lower_L_TWIST0")].to_vec();
        let mut parents = vec![-1, 0, 1, 1];
        let mut positions = vec![[0., 0., 40.], [0., 0., 0.], [10., 0., 0.], [5., 0., 0.]];
        let base = |n: &str| if n == "chest" { [0., 0., 40.] } else if n.ends_with("TWIST0") { [5., 0., 40.] } else { [0., 0., 40.] };
        let anchor_index = names.iter().position(|n| n == anchor).expect("anchor");
        let anchor_world = base(anchor);
        let mut groups = vec![];
        let mut parts = vec![];
        for (k, p) in pieces.iter().enumerate() {
            let (c, s) = (p.angle.to_radians().cos(), p.angle.to_radians().sin());
            let root = format!("piece{k}");
            let tip = format!("piece{k}_tip");
            names.extend([root.clone(), tip.clone()]);
            parents.extend([anchor_index as i32, names.len() as i32 - 2]);
            positions.push([p.along - anchor_world[0], 2. * c - anchor_world[1], 2. * s + 40. - anchor_world[2]]);
            positions.push([(p.length * p.length - 1.).sqrt(), c, s]);
            let bones = vec![root.clone(), tip.clone()];
            groups.push(Group { source_root: root.clone(), root: root.clone(), anchor: anchor.into(), bones: bones.clone(), weighted_bones: bones.clone() });
            parts.push(Part { root, kind: p.kind, reason: String::new(), weighted_chain: bones, chain_length_inches: p.length,
                shape_radii_inches: [1., 1., 1.], roll_locked: false, review_recommended: false, strips: vec![], level_rest: None });
        }
        let n = names.len();
        let sk = deadlock_skeleton::Skeleton { names, parents, positions, rotations: vec![[0., 0., 0., 1.]; n], scales: vec![1.; n], flags: vec![0; n] };
        Rig { sk, groups, parts }
    }
    fn limits(rig: &Rig, still: &[&str]) -> BTreeMap<String, f64> {
        let lookup = rig.sk.indices();
        let state = transforms::bind_state(&rig.sk).unwrap();
        let still = still.iter().map(|s| s.to_string()).collect();
        ring_pieces(&rig.groups, Some(&rig.parts), &still, &rig.sk, &state, &lookup)
    }
    fn forearm(pieces: &[Piece]) -> BTreeMap<String, f64> {
        limits(&rig("", "arm_lower_L", pieces), &[])
    }
    /// Where a piece's tip sits, from the rig's own numbers.
    fn tip(p: &Piece) -> [f64; 3] {
        let (c, s) = (p.angle.to_radians().cos(), p.angle.to_radians().sin());
        [p.along + (p.length * p.length - 1.).sqrt(), 3. * c, 3. * s + 40.]
    }

    #[test]
    fn pieces_round_a_limb_get_half_the_gap_to_the_nearer_neighbour_tip() {
        let pieces = [piece(10., 5.), piece(100., 5.5), piece(170., 6.2), piece(280., 5.)];
        let got = forearm(&pieces);
        assert_eq!(got.len(), 4, "{got:?}");
        for (k, p) in pieces.iter().enumerate() {
            // Round the limb the neighbours of piece k are k-1 and k+1.
            let gap = |j: usize| norm(sub(tip(p), tip(&pieces[j])));
            let expected = gap((k + 1) % 4).min(gap((k + 3) % 4)) * 0.5;
            assert!((got[&format!("piece{k}")] - expected).abs() < 1e-9, "piece{k}: {} against {expected}", got[&format!("piece{k}")]);
        }
        // Accessories count as well.
        let accessories: Vec<Piece> = [0., 120., 240.].map(|a| Piece { kind: Kind::Accessory, ..piece(a, 5.) }).into_iter().collect();
        assert_eq!(forearm(&accessories).len(), 3);
    }

    #[test]
    fn two_pieces_on_a_limb_are_no_ring() {
        assert!(forearm(&[piece(0., 5.), piece(180., 5.)]).is_empty());
        assert_eq!(forearm(&[piece(0., 5.), piece(180., 5.), piece(90., 5.)]).len(), 3);
    }

    #[test]
    fn a_piece_longer_than_six_tenths_of_the_limb_keeps_the_ring_free() {
        let with = |length: f64| forearm(&[piece(0., 5.), piece(120., 5.), Piece { length, ..piece(240., 5.) }]);
        assert!(with(6.1).is_empty());
        assert_eq!(with(5.9).len(), 3);
    }

    #[test]
    fn roots_spread_along_the_limb_are_no_ring() {
        let with = |along: f64| forearm(&[piece(0., 5.), piece(120., 5.), piece(240., along)]);
        assert!(with(6.6).is_empty());
        assert_eq!(with(6.4).len(), 3);
    }

    #[test]
    fn pieces_on_one_side_of_a_limb_are_no_ring() {
        // Largest empty sector 190 against 170 degrees.
        assert!(forearm(&[piece(0., 5.), piece(60., 5.), piece(170., 5.)]).is_empty());
        assert_eq!(forearm(&[piece(0., 5.), piece(100., 5.), piece(190., 5.)]).len(), 3);
    }

    #[test]
    fn still_pieces_and_other_kinds_do_not_make_a_ring() {
        let three = [piece(0., 5.), piece(120., 5.), piece(240., 5.)];
        let r = rig("", "arm_lower_L", &three);
        assert_eq!(limits(&r, &[]).len(), 3);
        assert!(limits(&r, &["piece1"]).is_empty());
        let hair = [piece(0., 5.), piece(120., 5.), Piece { kind: Kind::Hair, ..piece(240., 5.) }];
        assert!(forearm(&hair).is_empty());
    }

    #[test]
    fn a_twist_bone_and_an_own_arm_count_as_their_limb_and_other_bones_do_not() {
        let three = || [piece(0., 5.), piece(120., 5.), piece(240., 5.)];
        assert_eq!(limits(&rig("", "arm_lower_L_TWIST0", &three()), &[]).len(), 3);
        assert_eq!(limits(&rig("dmb_own_", "dmb_own_arm_lower_L", &three()), &[]).len(), 3);
        assert_eq!(limits(&rig("dmb_own_", "dmb_own_arm_lower_L_TWIST0", &three()), &[]).len(), 3);
        // The same pieces hung from a bone that is no limb keep their own values.
        assert!(limits(&rig("", "chest", &three()), &[]).is_empty());
    }

    /// A hero whose arm bones carry their names behind one word: its forearm is
    /// a limb, and a part on it is an arm part, as on any hero.
    #[test]
    fn an_arm_named_behind_one_word_is_an_arm() {
        let three = || [piece(0., 5.), piece(120., 5.), piece(240., 5.)];
        assert_eq!(limits(&rig("pet_", "pet_arm_lower_L", &three()), &[]).len(), 3);
        assert_eq!(limits(&rig("pet_", "pet_arm_lower_L_TWIST0", &three()), &[]).len(), 3);
        let sk = rig("pet_", "pet_arm_lower_L", &three()).sk;
        assert!(arm_anchor("pet_arm_lower_L", &sk) && arm_anchor("pet_hand_L", &sk) && arm_anchor("arm_upper_R", &sk));
        assert!(!arm_anchor("chest", &sk) && !arm_anchor("piece0", &sk));
    }

    /// Each moving bone's travel and cap after `append_capped` and `ring_travel`
    /// for one piece of the given joints (positions in the limb's frame).
    fn piece_rows(joints: &[[f64; 3]], tip_travel: f64) -> (BTreeMap<String, f64>, BTreeMap<String, TravelCap>) {
        let mut names = vec!["arm_lower_L".to_string()];
        names.extend((0..joints.len()).map(|k| format!("joint{k}")));
        let mut positions = vec![[0., 0., 40.]];
        positions.extend(joints.iter().enumerate().map(|(k, j)| sub(*j, if k == 0 { [0., 0., 40.] } else { joints[k - 1] })));
        let n = names.len();
        let sk = deadlock_skeleton::Skeleton { names: names.clone(), parents: (-1..n as i32 - 1).collect(), positions, rotations: vec![[0., 0., 0., 1.]; n], scales: vec![1.; n], flags: vec![0; n] };
        let lookup = sk.indices();
        let state = transforms::bind_state(&sk).unwrap();
        let bones = names[1..].to_vec();
        let group = Group { source_root: "joint0".into(), root: "joint0".into(), anchor: "arm_lower_L".into(), bones: bones.clone(), weighted_bones: bones.clone() };
        let length = joints.windows(2).map(|w| norm(sub(w[1], w[0]))).sum();
        let part = Part { root: "joint0".into(), kind: Kind::Cloth, reason: String::new(), weighted_chain: bones, chain_length_inches: length,
            shape_radii_inches: [1., 1., 1.], roll_locked: false, review_recommended: false, strips: vec![], level_rest: None };
        let mut s = Surface { points: vec![], faces: vec![], influences: vec![], enabled: vec![], initial_proxy_positions: 0,
            fixed_positions_not_on_dynamic_faces: 0, components: 1, degenerate_triangles_excluded: 0, overlay_followers: serde_json::Value::Null };
        let (mut maps, mut caps) = (vec![], BTreeMap::new());
        crate::secondary_auto::append_capped(&mut s, &group, &part, &lookup, &lookup, &sk, &state, None, None, &mut maps, None, None, &mut caps, &mut BTreeMap::new(), crate::cloth_switches::switches()).unwrap();
        ring_travel(&group, &part, &lookup, &state, &lookup, &s, &mut maps, 0, tip_travel, &mut caps);
        let mut travel = BTreeMap::new();
        for i in 0..maps.len() {
            if !s.enabled[i] {
                continue;
            }
            let slot = *s.influences[i].keys().next().unwrap();
            let previous = travel.insert(names[slot].clone(), maps[i][4]);
            assert!(previous.is_none_or(|p| p == maps[i][4]), "one travel per bone");
        }
        (travel, caps.into_iter().map(|(slot, cap)| (names[slot].clone(), cap)).collect())
    }

    #[test]
    fn a_ring_piece_root_is_held_and_its_other_joints_share_the_tip_travel_by_distance() {
        // Two joints: the root held, the tip at the ring's tip travel.
        let (travel, caps) = piece_rows(&[[5., 2., 40.], [7., 3., 40.]], 1.5);
        assert_eq!(travel["joint0"], HELD_ROOT_TRAVEL);
        assert!(matches!(caps.get("joint0"), Some(TravelCap::Held)));
        assert_eq!(travel["joint1"], 1.5);
        assert!(!caps.contains_key("joint1"));
        // Three joints: the middle joint by its distance from the root, never
        // below twice the held root's limit.
        let (travel, _) = piece_rows(&[[5., 2., 40.], [5., 2.1, 40.], [5., 6., 40.]], 1.);
        assert_eq!(travel["joint0"], HELD_ROOT_TRAVEL);
        assert!((travel["joint1"] - 2. * HELD_ROOT_TRAVEL).abs() < 1e-12, "{}", travel["joint1"]);
        assert_eq!(travel["joint2"], 1.);
        let (travel, _) = piece_rows(&[[5., 2., 40.], [5., 4., 40.], [5., 6., 40.]], 1.);
        assert!((travel["joint1"] - 0.5).abs() < 1e-12, "{}", travel["joint1"]);
        // One joint: nothing is held, the joint gets the tip travel.
        let (travel, caps) = piece_rows(&[[5., 2., 40.]], 1.5);
        assert_eq!(travel["joint0"], 1.5);
        assert!(caps.is_empty());
    }
}
fn generate_inner(d:&Dmx,groups:&[Group],profiles:&BTreeMap<String,String>,tuning:&BTreeMap<String,deadlock_project::customization::MotionTuning>,springs:&BTreeMap<String,[f64;3]>,parts:Option<&[crate::parts::Part]>,body:Option<&crate::secondary_auto::Body>,long_skirt:Option<&crate::long_skirt::Plan>,still:&BTreeSet<String>,seams:&[[String;2]],hero_sets:&[String],nodes:&mut Vec<PreviewNode>,points:&mut Vec<crate::preview_cloth::PointMotion>,before_body:&mut BTreeMap<String,f64>,on:crate::cloth_switches::Switches,cancel:&CancellationToken)->Result<(Vec<u8>,usize,usize)> {
    let bind = surface::binds(d)?;
    let sk = &bind.skeleton;
    let state = transforms::bind_state(sk)?;
    let lookup = sk.indices();
    let slots = bind
        .palette
        .iter()
        .enumerate()
        .map(|(i, &e)| (d.elements[e].name.as_str(), i))
        .collect::<BTreeMap<_, _>>();
    let mut s = Surface {
        points: vec![],
        faces: vec![],
        influences: vec![],
        enabled: vec![],
        initial_proxy_positions: 0,
        fixed_positions_not_on_dynamic_faces: 0,
        components: groups.len(),
        degenerate_triangles_excluded: 0,
        overlay_followers: serde_json::Value::Null,
    };
    let position = |i: usize| std::array::from_fn::<_, 3, _>(|r| state.world[i][r][3]);
    let basis = |i: usize| {
        std::array::from_fn::<_, 3, _>(|r| {
            std::array::from_fn::<_, 3, _>(|c| state.world[i][r][c] / state.accumulated[i])
        })
    };
    let mut ranges = vec![];
    let mut frames = BTreeMap::new();
    let mut part_maps=vec![];
    // The hero recipe's maps by point (`hero_recipe`; none with its switches off).
    let mut extras=BTreeMap::new();
    let mut breast_rings=vec![];
    let mut no_body_collision=BTreeSet::new();
    // Each breast (or butt) of a left/right pair on one anchor knows where the other is.
    let breasts:Vec<(usize,String,[f64;3])>=parts.map(|parts|groups.iter().zip(parts).enumerate()
        .filter(|(_,(_,p))|matches!(p.kind,crate::parts::Kind::Breast|crate::parts::Kind::Butt))
        .map(|(i,(g,p))|(i,format!("{}|{:?}",g.anchor,p.kind),position(lookup[p.weighted_chain.first().unwrap_or(&g.root).as_str()]))).collect()).unwrap_or_default();
    // Every joint without length is found before anything is made, so the refusal
    // names them all and the model is corrected in one go. (A backstop: the groups
    // `reviewed_groups_leaving` makes carry such a bone by the joint above it.)
    let mut without_length = vec![];
    let no_length = no_length((0..sk.names.len()).map(position), on.scaled_no_length);
    for group in groups.iter().filter(|group| !still.contains(&group.source_root)) {
        for name in group.bones.iter().skip(1) {
            let i = lookup[name.as_str()];
            let parent = group.joint_parent(sk, i);
            let length = norm(sub(position(i), position(parent)));
            if !length.is_finite() || length <= no_length {
                without_length.push((group.source_root.clone(), name.clone(), sk.names[parent].clone()));
            }
        }
    }
    if !without_length.is_empty() {
        return Err(invalid(joints_without_length(&without_length)));
    }
    // The body beside the parts (`body_points`; read with the parts only).
    let body=parts.and(body);
    // Short pieces in a ring round a limb, with their tip travel.
    let rings=ring_pieces(groups,parts,still,sk,&state,&lookup);
    // The hanging pieces (`cloth_switches` hanging_pieces, on in this
    // version) with their reach, by place, and those of them that seams tie
    // to cloth that does not hang (`seam_held`).
    let hanging:BTreeMap<usize,f64>=match parts {
        Some(parts) if on.hanging_pieces => hanging_pieces(groups,parts,still,long_skirt,sk,&state,&lookup,&rings),
        _ => BTreeMap::new(),
    };
    let held=seam_held(groups,&hanging.keys().copied().collect(),seams);
    for (ordinal,group) in groups.iter().enumerate() {
        cancel.check()?;
        // A part set to stay still gets no proxy points: its bones follow the body.
        if still.contains(&group.source_root) {
            continue;
        }
        let root = lookup[group.root.as_str()];
        let b = basis(root);
        let center = position(root);
        let mut lengths = vec![];
        for name in group.bones.iter().skip(1) {
            let i = lookup[name.as_str()];
            let parent = group.joint_parent(sk, i);
            let length = norm(sub(position(i), position(parent)));
            if !length.is_finite() || length <= no_length {
                return Err(invalid(joint_without_length(&group.source_root, name, &sk.names[parent])));
            }
            lengths.push(length);
        }
        lengths.sort_by(f64::total_cmp);
        let n = lengths.len();
        let pitch = if n == 0 {
            1.
        } else if n % 2 == 0 {
            (lengths[n / 2 - 1] + lengths[n / 2]) / 2.
        } else {
            lengths[n / 2]
        };
        let radius = (pitch * 0.08).clamp(0.05, 0.30);
        let offset = (radius * 3.).max((pitch * 0.25).min(1.));
        let first = s.points.len();
        if let Some(part)=parts.map(|p|&p[ordinal]) {
            let key=format!("{}|{:?}",group.anchor,part.kind);
            let pair:Vec<_>=breasts.iter().filter(|b|b.1==key).collect();
            let partner=if pair.len()==2 {pair.iter().find(|b|b.0!=ordinal).map(|b|b.2)} else {None};
            let before=part_maps.len();
            // Travel limits that hold after Fine-tune (a held root, a held hair
            // strand's upper joints), by bone slot.
            let mut caps=BTreeMap::new();
            let mut body_capped=BTreeMap::new();
            let skirt=long_skirt.and_then(|plan| plan.group(&group.source_root));
            let ring=crate::secondary_auto::append_capped(&mut s,group,part,&slots,&lookup,sk,&state,profiles.get(&group.source_root).map(String::as_str),skirt,&mut part_maps,partner,body,&mut caps,&mut body_capped,on)?;
            // A piece in a ring round a limb: its root held, its tip kept from
            // its neighbours'.
            if let Some(&tip_travel)=rings.get(&group.source_root) {
                ring_travel(group,part,&lookup,&state,&slots,&s,&mut part_maps,before,tip_travel,&mut caps);
            }
            // Plain cloth (`cloth_switches` cloth_travel, on in this version): a
            // travel limit along the part and tethers where no rule gave one.
            else if on.cloth_travel && skirt.is_none() && part.kind==crate::parts::Kind::Cloth && part.strips.is_empty() {
                cloth_travel(group,&lookup,&state,&slots,&s,&mut part_maps,before,2.*radius);
            }
            // A long piece that hangs, or a piece hung on an arm that hangs
            // straight down (`cloth_switches` hanging_pieces, on in this
            // version), moves as a hanging piece; long skirts and the other
            // pieces of a ring keep their own rules.
            // A piece that seams tie to cloth that does not hang keeps its
            // part's values (`seam_held`).
            if let Some(&reach)=hanging.get(&ordinal).filter(|_|!held.contains(&ordinal)) {
                hang_loose(group,sk,&state,&lookup,&slots,&s,&mut part_maps,before,reach,2.*radius,profiles.get(&group.source_root).map(String::as_str),body,&mut body_capped,&mut extras,on)?;
            }
            // Its tail below the seamed rows swings (`cloth_switches`
            // seamed_tails, on in this version).
            else if held.contains(&ordinal)&&on.seamed_tails {
                seamed_tail(group,sk,&state,&lookup,&slots,&s,&mut part_maps,before,seams,profiles.get(&group.source_root).map(String::as_str),&mut extras,on);
            }
            // A breast's moving ring: kept out of the body colliders, and its
            // travel limit stays a hard maximum after Fine-tune (no pair link
            // keeps the two apart).
            let breast=ring.filter(|_|part.kind==crate::parts::Kind::Breast);
            let cap=breast.and(breasts.iter().find(|b|b.0==ordinal)).and_then(|b|crate::secondary_auto::breast_travel_cap(b.2,partner));
            let capped_slot=breast.and(cap).and_then(|_|breast.and_then(|r|s.influences[r[0]].keys().next().copied()));
            if let Some(r)=breast {no_body_collision.extend(r);}
            // Source rig springs replace the automatic pose pull, drag and gravity of
            // the part's moving points (pinned points stay pinned).
            if let Some(v)=springs.get(&group.source_root) {
                for (i,row) in part_maps.iter_mut().enumerate().skip(before) {
                    if s.enabled[i] && row[0]<0.999 {
                        row[0]=v[0];row[1]=v[1];row[3]=v[2];
                        // A spring's pull is not split.
                        if let Some(e)=extras.get_mut(&i) {e[0]=0.;}
                    }
                }
            }
            // The movement preview's cloth packet: each point's own values
            // before Fine-tune (the preview applies the tuning itself).
            points.resize_with(before, Default::default);
            points.extend(part_maps[before..].iter().enumerate().map(|(k,row)| crate::preview_cloth::PointMotion {
                kind: Some(part.kind), goal: row[0], drag: row[1], gravity: row[3], travel: row[4], caps: vec![],
                goal_damping: extras.get(&(before+k)).map_or(0.,|e|e[0]),
            }));
            // Each moving bone's values before Fine-tune: the average of its proxy points.
            let mut sums:BTreeMap<usize,([f64;4],usize)>=BTreeMap::new();
            for (i,row) in part_maps.iter().enumerate().skip(before) {
                if !s.enabled[i] {continue;}
                for (&slot,_) in &s.influences[i] {
                    let entry=sums.entry(slot).or_default();
                    for (k,m) in [0,1,3,4].into_iter().enumerate() {entry.0[k]+=row[m];}
                    entry.1+=1;
                }
            }
            for (slot,(sum,count)) in sums {
                let Some((&name,_))=slots.iter().find(|(_,&i)|i==slot) else {continue};
                let n=count as f64;
                // The preview holds these caps through `max_travel` and
                // `capTravel`: exactly for `AtMost`; a held root can only
                // shrink there, by less than its limit, under a negative Swing
                // range (the build keeps it exact).
                use crate::secondary_auto::TravelCap;
                let max_travel=if Some(slot)==capped_slot {cap} else {match caps.get(&slot) {
                    Some(TravelCap::Held)=>Some(crate::secondary_auto::HELD_ROOT_TRAVEL),
                    Some(TravelCap::AtMost(v))=>Some(*v),
                    None=>None,
                }};
                nodes.push(PreviewNode{bone:name.to_string(),root:group.source_root.clone(),kind:part.kind,goal:sum[0]/n,drag:sum[1]/n,gravity:sum[2]/n,travel:sum[3]/n,max_travel});
                // Where the body shortened this bone's travel, what it was before.
                if let Some(&free)=skirt.and_then(|g|g.travel_before_body.get(name)).or_else(||body_capped.get(&slot)) {
                    before_body.insert(name.to_string(),free);
                }
            }
            if let Some(t)=serde_json::to_value(part.kind).ok().and_then(|k|k.as_str().and_then(|k|tuning.get(k))) {
                for (i,row) in part_maps.iter_mut().enumerate().skip(before) {
                    if s.enabled[i] {crate::secondary_auto::tune(row,t);}
                }
            }
            if let (Some(r),Some(c))=(breast,cap) {
                for i in r {
                    part_maps[i][4]=crate::secondary_auto::cap_travel(part_maps[i][4],cap);
                    points[i].caps.push(crate::preview_cloth::Cap::AtMost(c));
                }
            }
            // A held root keeps its limit whatever Swing range says; a held
            // hair strand's upper joints never travel further than automatic.
            for i in before..part_maps.len() {
                if !s.enabled[i] {continue;}
                for slot in s.influences[i].keys() {
                    match caps.get(slot) {
                        Some(crate::secondary_auto::TravelCap::Held)=>{
                            part_maps[i][4]=crate::secondary_auto::HELD_ROOT_TRAVEL;
                            points[i].caps.push(crate::preview_cloth::Cap::Held);
                        }
                        Some(&crate::secondary_auto::TravelCap::AtMost(v))=>{
                            part_maps[i][4]=crate::secondary_auto::cap_travel(part_maps[i][4],Some(v));
                            points[i].caps.push(crate::preview_cloth::Cap::AtMost(v));
                        }
                        None=>{}
                    }
                }
            }
            // Breasts are not linked to each other (see `append_breast`); butts are.
            if let Some(ring)=ring.filter(|_|part.kind!=crate::parts::Kind::Breast) {
                breast_rings.push((key,ring));
            }
            continue;
        }
        let fixed = frame(
            &mut s,
            std::array::from_fn(|r| center[r] - b[r][1] * offset),
            b,
            radius,
            slots[group.anchor.as_str()],
            false,
        );
        for name in &group.bones {
            let i = lookup[name.as_str()];
            let ring = frame(
                &mut s,
                position(i),
                basis(i),
                radius,
                slots[name.as_str()],
                true,
            );
            let parent = if name == &group.root {
                fixed
            } else {
                *frames
                    .get(&sk.names[group.joint_parent(sk, i)])
                    .ok_or_else(|| invalid("Secondary hierarchy is not parent-first."))?
            };
            connect(&mut s, parent, ring);
            frames.insert(name.clone(), ring);
        }
        ranges.push((
            first..s.points.len(),
            profile(
                profiles
                    .get(&group.source_root)
                    .map(String::as_str)
                    .unwrap_or("balanced"),
            )?,
        ));
    }
    crate::secondary_auto::link_breast_pairs(&mut s, &breast_rings);
    if let Some(plan) = long_skirt {
        if plan.policy == crate::sheets::POLICY { crate::sheets::couple(&mut s, &slots, plan)?; }
        else { crate::long_skirt::couple(&mut s, &slots, plan)?; }
    }
    let positions = s.points.len();
    let dynamic = s.enabled.iter().filter(|v| **v).count();
    if groups.is_empty() {
        return Err(deadlock_core::CoreError::inner("making the automatic motion", "Secondary proxy is empty.").into());
    }
    if positions > MAX_CLOTH_POINTS {
        return Err(invalid(too_many_points(positions)));
    }
    if dynamic == 0 {
        return Err(invalid(NOTHING_SIMULATED));
    }
    let row = surface::mesh_data(d)?
        .into_values()
        .next()
        .ok_or_else(|| invalid("Secondary source contains no mesh."))?;
    let mut edited = Editable::new(d);
    surface::write_surface(&mut edited, &row, &s)?;
    let raw = surface::prune_proxy(edited, &BTreeSet::from([row.mesh]))?;
    let raw=if parts.is_some(){crate::secondary_auto::write_maps(&raw,&part_maps,&extras,hero_sets,&no_body_collision)?}else{
        motion::author_motion_maps_by_group(&raw, &profile("balanced")?, &ranges, cancel)?.0
    };
    Ok((raw, positions, dynamic))
}
#[cfg(test)]
mod roll_tests {
    use super::*;
    use crate::cloth_switches::Switches;
    const PANELS: [(&str, &str); 4] = [("spring0", "cloth"), ("spring1", "cloth"), ("spring2", "cloth"), ("spring3", "cloth")];
    /// The four long panels chosen as plain cloth, joined by column seams and
    /// hanging (`hanging_pieces`), with `more` on.
    fn joined(more: Switches) -> Setup {
        let base = Switches { column_seams: true, hanging_pieces: true, ..Switches::OFF };
        super::hanging_tests::panels_with(&PANELS, Switches { sheet_roll: more.sheet_roll, strip_roll: more.strip_roll, ..base })
    }
    fn owner(setup: &Setup, bone: &str) -> String {
        setup.groups.iter().find(|g| g.weighted_bones.iter().any(|b| b == bone)).unwrap().source_root.clone()
    }
    /// The plan with the roll frames and the chains after `chains` left out.
    fn without_rolls(setup: &Setup, chains: usize) -> serde_json::Value {
        let mut s = serde_json::to_value(setup).unwrap();
        let o = s.as_object_mut().unwrap();
        o.remove("roll_frames");
        o.get_mut("roll_lock_chains").unwrap().as_array_mut().unwrap().truncate(chains);
        s
    }
    #[test]
    fn with_sheet_roll_joined_hanging_columns_turn_by_the_columns_beside_them() {
        let (off, on) = (joined(Switches::OFF), joined(Switches { sheet_roll: true, ..Switches::OFF }));
        assert!(off.roll_frames.is_empty() && !serde_json::to_string(&off).unwrap().contains("roll_frames"));
        assert!(off.fabric_stability().seamed_frames.is_empty());
        // Each frame is a joint of a joined panel whose width runs to the joints
        // the seams join it to, its length along its own column.
        assert!(!on.roll_frames.is_empty());
        let seams: BTreeSet<[String; 2]> = on.column_seams.iter().map(|s| { let mut s = s.clone(); s.sort(); s }).collect();
        for f in &on.roll_frames {
            assert!(owner(&on, &f.bone).starts_with("spring"), "{}", f.bone);
            assert!(f.along.contains(&f.bone) && f.along.iter().all(|b| owner(&on, b) == owner(&on, &f.bone)), "{f:?}");
            let width = f.width_of.as_ref().unwrap_or(&f.bone);
            for b in f.across.iter().filter(|b| *b != width) {
                let mut pair = [width.clone(), b.clone()];
                pair.sort();
                assert!(seams.contains(&pair), "{f:?}");
            }
        }
        // The build gets them as seamed frames; nothing else changes.
        assert_eq!(on.fabric_stability().seamed_frames.len(), on.roll_frames.len());
        let (mut a, mut b) = (serde_json::to_value(on.fabric_stability()).unwrap(), serde_json::to_value(off.fabric_stability()).unwrap());
        a.as_object_mut().unwrap().remove("seamed_frames");
        b.as_object_mut().unwrap().remove("seamed_frames");
        assert_eq!(a, b);
        assert_eq!(without_rolls(&on, on.roll_lock_chains.len()), serde_json::to_value(&off).unwrap());
    }
    #[test]
    fn with_strip_roll_hanging_columns_take_their_roll_from_the_bone_they_hang_from() {
        let off = joined(Switches::OFF);
        let on = joined(Switches { strip_roll: true, ..Switches::OFF });
        let kept = off.roll_lock_chains.len();
        assert_eq!(on.roll_lock_chains[..kept], off.roll_lock_chains[..]);
        let added = &on.roll_lock_chains[kept..];
        assert!(!added.is_empty());
        let mut seen = BTreeSet::new();
        for c in added {
            // Optional and per joint: a column with no good reference keeps its own turn.
            assert!(c.optional && c.per_joint_reference, "{c:?}");
            let root = owner(&on, &c.bones[0]);
            let group = on.groups.iter().find(|g| g.source_root == root).unwrap();
            assert_eq!(c.anchor, group.anchor);
            assert!(c.bones.iter().all(|b| owner(&on, b) == root && seen.insert(b.clone())), "{c:?}");
        }
        // Each panel's joints are all held now, and no joint twice.
        for g in on.groups.iter().filter(|g| g.source_root.starts_with("spring")) {
            assert!(g.weighted_bones.iter().all(|b| seen.contains(b)), "{}", g.source_root);
        }
        assert!(off.roll_lock_chains.iter().flat_map(|c| &c.bones).all(|b| !seen.contains(b)));
        assert_eq!(on.proxy, off.proxy);
        assert_eq!(without_rolls(&on, kept), serde_json::to_value(&off).unwrap());
    }
    #[test]
    fn with_both_a_joint_is_held_by_a_frame_or_a_chain_never_both() {
        let both = joined(Switches { sheet_roll: true, strip_roll: true, ..Switches::OFF });
        let sheet = joined(Switches { sheet_roll: true, ..Switches::OFF });
        assert_eq!(both.roll_frames, sheet.roll_frames);
        let framed: BTreeSet<&str> = both.roll_frames.iter().map(|f| f.bone.as_str()).collect();
        assert!(both.roll_lock_chains.iter().flat_map(|c| &c.bones).all(|b| !framed.contains(b.as_str())));
    }
    #[test]
    fn the_roll_switches_leave_a_long_skirt_and_every_value_off_alone() {
        // Unchosen, the panels are a long skirt: its own frames and seams stay.
        let off = super::hanging_tests::panels_with(&[], Switches { column_seams: true, hanging_pieces: true, ..Switches::OFF });
        let on = super::hanging_tests::panels_with(&[], Switches { column_seams: true, hanging_pieces: true, sheet_roll: true, strip_roll: true, ..Switches::OFF });
        assert!(on.long_skirt.is_some() && on.roll_frames.is_empty());
        let skirt = on.long_skirt.as_ref().unwrap();
        assert!(on.roll_lock_chains.iter().flat_map(|c| &c.bones).all(|b| skirt.group(&owner(&on, b)).is_none()));
        assert_eq!(serde_json::to_value(on.fabric_stability()).unwrap(), serde_json::to_value(off.fabric_stability()).unwrap());
        // Without the cloth switches the panels hang as before and the roll switches alone change no value.
        let plain = super::hanging_tests::panels_with(&PANELS, Switches::OFF);
        let alone = super::hanging_tests::panels_with(&PANELS, Switches { sheet_roll: true, ..Switches::OFF });
        assert_eq!(serde_json::to_vec(&alone).unwrap(), serde_json::to_vec(&plain).unwrap());
    }
    #[test]
    fn a_joint_the_upper_garment_rule_restrains_gets_no_roll_frame_or_chain() {
        // The restraint needs the joint's own fit (`attachment_limits`), so
        // neither switch may take it, as the strips' chains leave it out.
        let both = Switches { sheet_roll: true, strip_roll: true, ..Switches::OFF };
        let on = joined(both);
        let kept = joined(Switches::OFF).roll_lock_chains;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/long_skirt");
        let d = Dmx::parse(std::fs::read(dir.join("panels.dmx")).unwrap()).unwrap();
        let sk = surface::binds(&d).unwrap().skeleton;
        let state = transforms::bind_state(&sk).unwrap();
        let still: BTreeSet<String> = on.still_roots.iter().cloned().collect();
        let switches = Switches { column_seams: true, hanging_pieces: true, ..both };
        let frames_with = |restrained: &BTreeSet<String>| crate::cloth_switches::with(switches, || roll_frames(&on.groups, &on.parts, &still, None, &on.column_seams, &kept, restrained, &sk, &state));
        let chains_with = |frames: &[deadlock_cloth::generated::sheet_frames::Frame], restrained: &BTreeSet<String>| crate::cloth_switches::with(switches, || roll_chains(&on.groups, &on.parts, &still, None, frames, &kept, restrained, &sk, &state));
        let none = BTreeSet::new();
        let frames = frames_with(&none);
        assert_eq!(frames, on.roll_frames);
        let chains = chains_with(&frames, &none);
        assert_eq!(chains[..], on.roll_lock_chains[kept.len()..]);
        // A framed joint and a joint a chain takes: restrained, neither gets one.
        let restrained: BTreeSet<String> = [frames[0].bone.clone(), chains[0].bones[0].clone()].into();
        let fewer = frames_with(&restrained);
        let others: Vec<_> = frames.iter().filter(|f| !restrained.contains(&f.bone)).cloned().collect();
        assert_eq!(fewer, others);
        let held = chains_with(&fewer, &restrained);
        assert!(!held.is_empty() && held.iter().all(|c| c.optional && c.per_joint_reference));
        // Every other joint is held by a frame or a chain as before.
        let before: BTreeSet<&String> = frames.iter().map(|f| &f.bone).chain(chains.iter().flat_map(|c| &c.bones)).filter(|b| !restrained.contains(*b)).collect();
        let after: BTreeSet<&String> = fewer.iter().map(|f| &f.bone).chain(held.iter().flat_map(|c| &c.bones)).collect();
        assert!(after.iter().all(|b| !restrained.contains(*b)));
        assert_eq!(before, after);
    }
    /// Two panels typed as cloth hang; the two typed as accessories are not
    /// hanging pieces, so the hanging rules' roll leaves them on their rings.
    const MIXED: [(&str, &str); 4] = [("spring0", "cloth"), ("spring1", "cloth"), ("spring2", "accessory"), ("spring3", "accessory")];
    fn mixed(more: Switches) -> Setup {
        let base = Switches { column_seams: true, hanging_pieces: true, sheet_roll: true, strip_roll: true, ..Switches::OFF };
        super::hanging_tests::panels_with(&MIXED, Switches { roll_everywhere: more.roll_everywhere, ..base })
    }
    fn held(setup: &Setup) -> BTreeSet<String> {
        setup.roll_frames.iter().map(|f| f.bone.clone()).chain(setup.roll_lock_chains.iter().flat_map(|c| c.bones.iter().cloned())).collect()
    }
    #[test]
    fn with_roll_everywhere_the_pieces_the_hanging_rules_leave_out_take_their_roll_too() {
        let (off, on) = (mixed(Switches::OFF), mixed(Switches { roll_everywhere: true, ..Switches::OFF }));
        let left_out = |s: &Setup| -> Vec<String> { s.groups.iter().filter(|g| g.source_root == "spring2" || g.source_root == "spring3").flat_map(|g| g.weighted_bones.iter().cloned()).collect() };
        let before = held(&off);
        assert!(!left_out(&off).is_empty() && left_out(&off).iter().all(|b| !before.contains(b)));
        // Every joint of every panel is held now, by a frame or a chain, never both.
        let after = held(&on);
        for g in on.groups.iter().filter(|g| g.source_root.starts_with("spring")) {
            assert!(g.weighted_bones.iter().all(|b| after.contains(b)), "{}", g.source_root);
        }
        let framed: BTreeSet<&str> = on.roll_frames.iter().map(|f| f.bone.as_str()).collect();
        assert!(on.roll_lock_chains.iter().flat_map(|c| &c.bones).all(|b| !framed.contains(b.as_str())));
        assert!(on.roll_lock_chains[off.roll_lock_chains.len()..].iter().all(|c| c.optional && c.per_joint_reference));
        // The frames and chains made before come first and are unchanged; nothing else changes.
        assert_eq!(on.roll_frames[..off.roll_frames.len()], off.roll_frames[..]);
        assert_eq!(on.roll_lock_chains[..off.roll_lock_chains.len()], off.roll_lock_chains[..]);
        assert!(on.roll_frames.len() + on.roll_lock_chains.len() > off.roll_frames.len() + off.roll_lock_chains.len());
        assert_eq!(on.proxy, off.proxy);
        let plain = |s: &Setup| { let mut v = serde_json::to_value(s).unwrap(); let o = v.as_object_mut().unwrap(); o.remove("roll_frames"); o.remove("roll_lock_chains"); v };
        assert_eq!(plain(&on), plain(&off));
        // Alone, with no column seams, it gives chains only and changes no value.
        let alone = super::hanging_tests::panels_with(&MIXED, Switches::OFF);
        let with = super::hanging_tests::panels_with(&MIXED, Switches { roll_everywhere: true, ..Switches::OFF });
        assert!(alone.roll_frames.is_empty() && with.roll_frames.is_empty());
        assert_eq!(with.roll_lock_chains[..alone.roll_lock_chains.len()], alone.roll_lock_chains[..]);
        assert!(with.roll_lock_chains.len() > alone.roll_lock_chains.len());
        assert_eq!(with.proxy, alone.proxy);
        assert_eq!(plain(&with), plain(&alone));
    }
    #[test]
    fn with_roll_everywhere_a_long_skirt_keeps_its_own_frames() {
        let base = Switches { column_seams: true, hanging_pieces: true, sheet_roll: true, strip_roll: true, ..Switches::OFF };
        let off = super::hanging_tests::panels_with(&[], base);
        let on = super::hanging_tests::panels_with(&[], Switches { roll_everywhere: true, ..base });
        let skirt = on.long_skirt.as_ref().unwrap();
        let own: BTreeSet<&str> = skirt.stability.frames.iter().map(|f| f.bone.as_str()).collect();
        assert!(!own.is_empty());
        assert!(held(&on).iter().all(|b| !own.contains(b.as_str())));
        assert_eq!(serde_json::to_value(&on.long_skirt).unwrap(), serde_json::to_value(&off.long_skirt).unwrap());
        assert_eq!(on.proxy, off.proxy);
    }
    #[test]
    fn a_piece_whose_root_joint_carries_no_mesh_still_has_columns_for_its_roll() {
        let setup = joined(Switches::OFF);
        let d = Dmx::parse(std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/long_skirt/panels.dmx")).unwrap()).unwrap();
        let sk = surface::binds(&d).unwrap().skeleton;
        let group = setup.groups.iter().find(|g| g.source_root == "spring0").unwrap();
        let whole = columns(&sk, group);
        assert!(!whole.is_empty());
        assert_eq!(roll_columns(&sk, group), whole);
        // Without the root joint's weight the hanging rules find no column;
        // the roll's columns start at the joints below it.
        let mut bare = group.clone();
        bare.weighted_bones.retain(|b| *b != group.root);
        assert!(columns(&sk, &bare).is_empty());
        let below: Vec<Vec<String>> = whole.iter().map(|c| c[1..].to_vec()).filter(|c| !c.is_empty()).collect();
        let mut found = roll_columns(&sk, &bare);
        found.sort();
        let mut want = below.clone();
        want.sort();
        want.dedup();
        assert_eq!(found, want);
        // A joint that hangs from no joint of the piece's root starts nothing.
        let mut other = bare.clone();
        other.root = "no such joint".into();
        assert!(roll_columns(&sk, &other).is_empty());
    }
}
