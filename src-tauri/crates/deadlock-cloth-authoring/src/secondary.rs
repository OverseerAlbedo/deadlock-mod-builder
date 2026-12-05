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
use deadlock_skeleton::{extensions::SourceBinding, transforms};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const POLICY: &str = "automatic-part-motion-v9";
pub const TANG_SOURCE: &str = "5aea8de41d4e403c4b356527048ac81da240822785f0856ac826d706e3d47484";
pub const TANG_PROXY: &str = "1eebba6483d63387a060fd35331e90868397a835356a3ab8a77c65ac25e9c8b2";
pub const TANG_REFERENCE_PROXY: &str =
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
    pub preset_fit: Option<crate::tangtang_fit::FitReceipt>,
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
        plan
    }
    pub fn requires_animation_limits(&self) -> bool {
        self.preset == "tangtang_reference" || self.reused_accepted_reference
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
/// The message for a joint that sits on its parent with other joints below it
/// (`group` is the moving part's root as Prepare model names it; the bones are
/// named as in the user's model, without the kept bones' prefix). A bone
/// without length at the end of a chain is no fault: its parent carries it
/// (`reviewed_groups_with`).
pub fn joint_without_length(group: &str, bone: &str, parent: &str) -> String {
    format!("The moving part {group} has a joint without length: the bone {} sits exactly on its parent {} and has other bones below it.", shown(bone), shown(parent))
}
/// Every joint without length of the model in one message (`faults`: the
/// moving part's root, the bone, its parent), so one look at the model finds
/// them all; one fault reads as `joint_without_length`.
pub fn joints_without_length(faults: &[(String, String, String)]) -> String {
    if let [(group, bone, parent)] = faults {
        return joint_without_length(group, bone, parent);
    }
    let each: Vec<String> = faults.iter().map(|(group, bone, parent)| format!("{} on {} (moving part {group})", shown(bone), shown(parent))).collect();
    format!("{} bones are joints without length: each sits exactly on its parent and has other bones below it. They are {}.{}", faults.len(), listed(&each), all_of(&each))
}
/// A bone as the user's model names it: without the prefix kept bones carry
/// in the prepared model.
fn shown(name: &str) -> String {
    name.strip_prefix(PREFIX).unwrap_or(name).to_string()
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
/// it is ignored and Analyze notes it (`left_out_bones_note`).
pub fn reviewed_groups_leaving(d: &Dmx, roots: &[String], source: &SourceBinding, twins: &BTreeSet<String>, left_out: &BTreeMap<String, Vec<String>>) -> Result<Reviewed> {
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
            if at != root && length <= NO_LENGTH && children[at].iter().all(|child| carried.contains(child)) {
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
    Ok(Reviewed { groups, not_in_part, left_out: left })
}
/// What [`reviewed_groups_leaving`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Reviewed {
    pub groups: Vec<Group>,
    /// Left-out bones the part does not have (part and bone).
    pub not_in_part: Vec<(String, String)>,
    /// Each bone left out (its name in the prepared model) and its part's root.
    pub left_out: BTreeMap<String, String>,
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
/// Roots in the Physics page's choices (`customization.secondary_motion`: roots,
/// profiles, part types, left-out bones) that the preparation does not keep (`physics_roots`),
/// for example a part unticked on Prepare model after the Physics page saved its
/// list. Automatic motion leaves them out; Analyze names them in its notes.
/// Empty when automatic motion is off or a TangTang preset is chosen.
pub fn left_out_roots(p: &Project) -> Vec<String> {
    if !active(p) { return vec![]; }
    let Some(cfg) = p.customization.secondary_motion.as_ref() else { return vec![] };
    if matches!(cfg.preset.as_deref(), Some("tangtang_r2" | "tangtang_reference")) { return vec![]; }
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
/// is kept, else every kept root (always for a TangTang preset). Prepare model's
/// review counts the same groups (`secondary_bones::moving_groups`).
pub fn moving_roots(p: &Project) -> Vec<String> {
    let reviewed: Vec<String> = p.preparation_options.values.get("physics_roots").cloned()
        .and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    let Some(cfg) = p.customization.secondary_motion.as_ref() else { return reviewed };
    if matches!(cfg.preset.as_deref(), Some("tangtang_r2" | "tangtang_reference")) { return reviewed; }
    let chosen: Vec<String> = cfg.roots.iter().flatten().filter(|r| reviewed.contains(r)).cloned().collect();
    if chosen.is_empty() { reviewed } else { chosen }
}
/// The Analyze note for `left_out_roots`.
pub fn left_out_note(roots: &[String]) -> String {
    format!("Automatic motion: moving parts that are no longer kept on Prepare model are left out of the Physics & preview choices: {}. They follow the body and stay still.", roots.join(", "))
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
    let source = source.ok_or_else(|| invalid(NO_MOVING_PART_BONES))?;
    let sha = hash(d.bytes());
    if sha != source.source_sha256 {
        return Err(invalid("Secondary source changed after analysis."));
    }
    let cfg = p.customization.secondary_motion.as_ref().unwrap();
    let preset = cfg.preset.as_deref().unwrap_or("automatic");
    let tang = matches!(preset, "tangtang_r2" | "tangtang_reference");
    // A malformed list of kept roots is still an error (`moving_roots` reads it).
    let _reviewed: Vec<String> =
        serde_json::from_value(opts.get("physics_roots").cloned().unwrap_or_default())?;
    // Roots the Physics page chose that the preparation no longer keeps (a part
    // unticked on Prepare model afterwards) are left out, with their profiles and
    // part types; Analyze lists them as a note (`left_out_roots`).
    let left_out = left_out_roots(p);
    let moving = moving_roots(p);
    let roots = &moving;
    // Only a model prepared with its own arms has their bones; only then is the
    // stored plan read.
    let twins = if source.extra_names.iter().any(|n| n.starts_with(deadlock_preparation::own_arms::PREFIX)) {
        own_arm_twins(p)?
    } else {
        BTreeSet::new()
    };
    // Bones left out on the Moving parts tab (automatic preset only).
    let leave = if tang { BTreeMap::new() } else { cfg.left_out_bones.clone().unwrap_or_default() };
    let Reviewed { groups, not_in_part: left_out_missing, left_out: left_bones } = reviewed_groups_leaving(d, roots, source, &twins, &leave)?;
    let mut profiles = if tang {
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
    let mut part_choices=if tang {BTreeMap::new()}else{cfg.part_kinds.clone().unwrap_or_default()};
    part_choices.retain(|r,_|!left_out.contains(r));
    // Part types chosen in model preparation (for example breast motion) apply
    // unless the part type was changed on the Motion page.
    if !tang {
        for (root, kind) in opts.get("physics_kinds").and_then(|v| v.as_object()).into_iter().flatten() {
            if let Some(kind) = kind.as_str().filter(|_| roots.contains(root) && !part_choices.contains_key(root)) {
                part_choices.insert(root.clone(), kind.to_owned());
            }
        }
    }
    let mut parts=crate::parts::analyze(d,&groups,&part_choices,cancel)?;
    // Recognize the complete accepted rig, never a partial name match. Rebind
    // its existing proxy for proportion changes using the existing strict fit.
    // (Only in builds that carry the TangTang data; see tangtang_assets.rs.)
    #[derive(Deserialize)] struct Reference { groups:Vec<Group> }
    let saved:Reference=match crate::tangtang_assets::GROUPS {Some(text)=>serde_json::from_str(text)?,None=>Reference{groups:vec![]}};
    let by_root=|g:&[Group]|g.iter().map(|v|(v.source_root.clone(),v.clone())).collect::<BTreeMap<_,_>>();
    // Fine-tuning per part type (Physics → Fine-tune movement); TangTang presets keep their accepted tuning.
    let mut tuning=if tang {BTreeMap::new()} else {cfg.tuning.clone().unwrap_or_default()};
    // The source rig's own MMD/VRM springs per part (preparation `physics_springs`),
    // as starting values when chosen on the Physics tab.
    let springs:BTreeMap<String,[f64;3]>=if tang || cfg.use_source_springs!=Some(true) {BTreeMap::new()} else {
        opts.get("physics_springs").and_then(|v|v.as_object()).into_iter().flatten().filter(|(root,_)|roots.contains(*root)).filter_map(|(root,v)|{
            let n=|k:&str|v.get(k).and_then(|x|x.as_f64()).filter(|x|x.is_finite());
            Some((root.clone(),[n("goal")?.clamp(0.01,1.),n("drag")?.clamp(0.,1.),n("gravity")?.clamp(0.,2.)]))
        }).collect()
    };
    tuning.retain(|_,t|[t.stiffness,t.damping,t.gravity,t.swing].iter().any(|v|v.is_some_and(|v|v!=0.)));
    let mut reuse=crate::tangtang_assets::AVAILABLE && preset=="automatic" && profiles.is_empty() && tuning.is_empty() && springs.is_empty() && cfg.part_kinds.as_ref().is_none_or(|v|v.is_empty())
        && p.source_model()=="models/heroes_staging/haze/haze.vmdl" && by_root(&groups)==by_root(&saved.groups);
    let mut automatic_fit=None;
    if reuse && sha!=TANG_SOURCE {
        let bytes=crate::tangtang_assets::REFERENCE_PROXY.ok_or_else(||invalid(crate::tangtang_assets::NOT_INCLUDED))?;
        let reference=Dmx::parse(bytes.to_vec())?;
        match crate::tangtang_fit::rebind(d,&reference,cancel) {
            Ok(fitted)=>automatic_fit=Some(fitted),
            // A different model may coincidentally use the same rig names.
            // Automatic must then author from that model, not force a preset.
            Err(crate::Error::Invalid(_))=>reuse=false,
            Err(error)=>return Err(error),
        }
    }
    let effective=if reuse {"tangtang_reference"}else{preset};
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
    if effective=="tangtang_reference" {
        for part in &mut parts {
            if ["spring_base_L_a_01_jnt","spring_base_R_a_01_jnt"].contains(&part.root.as_str()) {
                part.kind=crate::parts::Kind::Streamer;part.roll_locked=true;
                part.reason="Complete accepted TangTang rig and streamer reference".into();part.review_recommended=false;
            } else { part.roll_locked=false; }
        }
    }
    if effective=="tangtang_r2" {for part in &mut parts{part.roll_locked=false;}}
    // Parts set to stay still get no simulated points (automatic motion only;
    // the TangTang presets keep their accepted proxy). Each group is attached
    // to a body bone, so its bones then follow the body exactly.
    let still_roots:Vec<String>=if effective=="automatic" {
        parts.iter().filter(|p|p.kind==crate::parts::Kind::Rigid).map(|p|p.root.clone()).collect()
    } else {vec![]};
    if !still_roots.is_empty() && still_roots.len()==parts.len() {
        return Err(invalid("Every moving part is set to stay still. Turn Secondary motion off, or let at least one part move."));
    }
    let still:BTreeSet<String>=still_roots.iter().cloned().collect();
    let hero_vertex_sets:Vec<String>=if effective=="automatic" {hero_sets.to_vec()} else {vec![]};
    // Streamers get bend limits between every second joint after compile.
    // Long strips inside cloth parts (parts::Strip) get the same, each from the
    // part's root, so their tethers hang from its fixed point.
    let strip_parts=||parts.iter().zip(&groups).filter(|(p,_)|effective=="automatic" && p.kind==crate::parts::Kind::Cloth && !still.contains(&p.root));
    let strand_bends:Vec<Vec<String>>=if effective=="automatic" {
        parts.iter().filter(|p|p.kind==crate::parts::Kind::Streamer && p.weighted_chain.len()>=3 && !still.contains(&p.root))
            .map(|p|p.weighted_chain.clone())
            .chain(strip_parts().flat_map(|(p,_)|p.strips.iter().map(|s|s.path.clone())))
            .collect()
    } else {vec![]};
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
    let mut preset_fit = None;
    let mut preview_nodes = vec![];
    let mut preview_points = vec![];
    let mut travel_before_body = BTreeMap::new();
    let (proxy, positions, dynamic) = match effective {
        "tangtang_r2" | "tangtang_reference" => {
            // The data is private (see tangtang_assets.rs); a public build has none of it.
            let (Some(groups_json), Some(reference_proxy), Some(r2_proxy)) = (
                crate::tangtang_assets::GROUPS,
                crate::tangtang_assets::REFERENCE_PROXY,
                crate::tangtang_assets::R2_PROXY,
            ) else {
                return Err(invalid(crate::tangtang_assets::NOT_INCLUDED));
            };
            if p.source_model() != "models/heroes_staging/haze/haze.vmdl" {
                return Err(invalid("TangTang presets require the Haze conversion. Use Automatic for another hero."));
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
                return Err(invalid("TangTang presets use all 38 saved groups and their saved tuning. Choose Automatic for custom group settings."));
            }
            let (bytes, expected): (&[u8], &str) = if effective == "tangtang_reference" {
                (reference_proxy, TANG_REFERENCE_PROXY)
            } else {
                (r2_proxy, TANG_PROXY)
            };
            let mut proxy = bytes.to_vec();
            if hash(&proxy) != expected {
                return Err(invalid("Bundled TangTang proxy changed."));
            }
            if sha != TANG_SOURCE {
                let (fitted, receipt) = if let Some(fitted)=automatic_fit.take(){fitted}else{crate::tangtang_fit::rebind(d, &Dmx::parse(proxy)?, cancel)?};
                proxy = fitted;
                preset_fit = Some(receipt);
            }
            // The movement preview's moving parts for the bundled setup as well;
            // the proxy stays the reviewed one (the automatic plan is thrown away).
            if let Ok(body) = body_points(d, &groups, &left_bones, cancel) {
                let _ = crate::hair_fork::held_back(|| generate_inner(d, &groups, &profiles, &tuning, &springs, Some(&parts), Some(&body), long_skirt.as_ref(), &still, &hero_vertex_sets, &mut preview_nodes, &mut vec![], &mut BTreeMap::new(), cancel));
            }
            (proxy, 900, 786)
        }
        "automatic" => generate_inner(d, &groups, &profiles, &tuning, &springs, Some(&parts), body.as_ref(), long_skirt.as_ref(), &still, &hero_vertex_sets, &mut preview_nodes, &mut preview_points, &mut travel_before_body, cancel)?,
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
    // the TangTang presets keep their accepted setup unchanged).
    let body_colliders = if effective == "automatic" {
        let clear = crate::body_colliders::Clearance::of(&Dmx::parse(proxy.clone())?)?;
        crate::body_colliders::leg_colliders_with(d, &clear, &twins, cancel)?
    } else {
        vec![]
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
        hero_vertex_sets,
        preview_nodes,
        replaces_original_cloth_solver: true,
        native_compiled: false,
        preset_fit,
        proxy,
        preview_points,
        travel_before_body,
        left_out_missing,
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
    generate_inner(d,groups,profiles,&BTreeMap::new(),&BTreeMap::new(),None,None,None,&BTreeSet::new(),&[],&mut vec![],&mut vec![],&mut BTreeMap::new(),cancel)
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
        crate::secondary_auto::append_capped(&mut s, &group, &part, &lookup, &lookup, &sk, &state, None, None, &mut maps, None, None, &mut caps, &mut BTreeMap::new()).unwrap();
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
fn generate_inner(d:&Dmx,groups:&[Group],profiles:&BTreeMap<String,String>,tuning:&BTreeMap<String,deadlock_project::customization::MotionTuning>,springs:&BTreeMap<String,[f64;3]>,parts:Option<&[crate::parts::Part]>,body:Option<&crate::secondary_auto::Body>,long_skirt:Option<&crate::long_skirt::Plan>,still:&BTreeSet<String>,hero_sets:&[String],nodes:&mut Vec<PreviewNode>,points:&mut Vec<crate::preview_cloth::PointMotion>,before_body:&mut BTreeMap<String,f64>,cancel:&CancellationToken)->Result<(Vec<u8>,usize,usize)> {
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
    let mut breast_rings=vec![];
    let mut no_body_collision=BTreeSet::new();
    // Each breast (or butt) of a left/right pair on one anchor knows where the other is.
    let breasts:Vec<(usize,String,[f64;3])>=parts.map(|parts|groups.iter().zip(parts).enumerate()
        .filter(|(_,(_,p))|matches!(p.kind,crate::parts::Kind::Breast|crate::parts::Kind::Butt))
        .map(|(i,(g,p))|(i,format!("{}|{:?}",g.anchor,p.kind),position(lookup[p.weighted_chain.first().unwrap_or(&g.root).as_str()]))).collect()).unwrap_or_default();
    // Every joint without length is found before anything is made, so the refusal
    // names them all and the model is corrected in one go.
    let mut without_length = vec![];
    for group in groups.iter().filter(|group| !still.contains(&group.source_root)) {
        for name in group.bones.iter().skip(1) {
            let i = lookup[name.as_str()];
            let parent = group.joint_parent(sk, i);
            let length = norm(sub(position(i), position(parent)));
            if !length.is_finite() || length <= NO_LENGTH {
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
            if !length.is_finite() || length <= NO_LENGTH {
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
            let ring=crate::secondary_auto::append_capped(&mut s,group,part,&slots,&lookup,sk,&state,profiles.get(&group.source_root).map(String::as_str),skirt,&mut part_maps,partner,body,&mut caps,&mut body_capped)?;
            // A piece in a ring round a limb: its root held, its tip kept from
            // its neighbours'.
            if let Some(&tip_travel)=rings.get(&group.source_root) {
                ring_travel(group,part,&lookup,&state,&slots,&s,&mut part_maps,before,tip_travel,&mut caps);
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
                    if s.enabled[i] && row[0]<0.999 {row[0]=v[0];row[1]=v[1];row[3]=v[2];}
                }
            }
            // The movement preview's cloth packet: each point's own values
            // before Fine-tune (the preview applies the tuning itself).
            points.resize_with(before, Default::default);
            points.extend(part_maps[before..].iter().map(|row| crate::preview_cloth::PointMotion {
                kind: Some(part.kind), goal: row[0], drag: row[1], gravity: row[3], travel: row[4], caps: vec![],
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
    let raw=if parts.is_some(){crate::secondary_auto::write_maps(&raw,&part_maps,hero_sets,&no_body_collision)?}else{
        motion::author_motion_maps_by_group(&raw, &profile("balanced")?, &ranges, cancel)?.0
    };
    Ok((raw, positions, dynamic))
}
