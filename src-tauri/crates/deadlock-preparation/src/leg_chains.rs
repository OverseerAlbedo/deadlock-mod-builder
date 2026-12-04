//! Recognize whole deform chains, including parallel skin-bearing leg rigs.
//! A name alone never authorizes merging an unrelated helper into a limb.
use crate::algorithms::{self, Bone};
use crate::following::ancestor;
use std::collections::BTreeMap;

pub const POLICY: &str = "parallel-leg-skin-chains-v1";
const PARTS: [&str; 3] = ["thigh", "shin", "foot"];

pub fn role(name: &str) -> Option<String> {
    let name = name.rsplit(':').next().unwrap_or(name);
    let name = name.strip_prefix("DEF-").unwrap_or(name);
    if let Some(role) = algorithms::name_role(name) {
        if PARTS.iter().any(|p| role.starts_with(&format!("{p}_"))) {
            return Some(role.into());
        }
    }
    let compact: String = name.chars().filter(|c| c.is_alphanumeric())
        .map(|c| c.to_ascii_lowercase()).collect();
    for side in ["L", "R"] {
        for (part, base) in PARTS.into_iter().zip(["足", "ひざ", "足首"]) {
            for suffix in ["", "d"] {
                if compact == format!("{base}{suffix}{}", side.to_lowercase())
                    || compact == format!("{}{base}{suffix}", if side == "L" { "左" } else { "右" }) {
                    return Some(format!("{part}_{side}"));
                }
            }
        }
    }
    None
}
fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a-b).powi(2)).sum::<f64>().sqrt()
}
fn chains<'a>(bones: &'a [Bone], side: &str, pelvis: &str) -> Vec<[&'a Bone; 3]> {
    let candidates: Vec<Vec<_>> = PARTS.iter().map(|part| bones.iter().filter(|b| {
        b.details.get("deform").and_then(|v| v.as_bool()) != Some(false)
            && role(&b.name).as_deref() == Some(format!("{part}_{side}").as_str())
            && b.position.iter().all(|v| v.is_finite())
            && ancestor(bones, pelvis, &b.name)
    }).collect()).collect();
    if candidates.iter().any(|v| v.len() > 16) { return vec![]; }
    let mut result = vec![];
    for a in &candidates[0] { for b in &candidates[1] { for c in &candidates[2] {
        if ancestor(bones, &a.name, &b.name) && ancestor(bones, &b.name, &c.name)
            && distance(a.position, b.position) > 1e-7 && distance(b.position, c.position) > 1e-7 {
            result.push([*a, *b, *c]);
        }
    } } }
    result
}

/// Resolve all three joints together; per-joint weight selection can mix rigs.
pub fn detect(bones: &[Bone], weighted: &[String], roles: &mut BTreeMap<String, String>) {
    let Some(pelvis) = roles.get("pelvis").cloned() else { return; };
    for side in ["L", "R"] {
        let candidates = chains(bones, side, &pelvis);
        let score = |c: &[&Bone; 3]| {
            let used = c.iter().filter(|b| weighted.contains(&b.name)).count();
            let deform_chain = usize::from(used > 0 && c.iter().all(|b| {
                let n = b.name.to_ascii_lowercase();
                n.ends_with("d.l") || n.ends_with("d.r") || n.ends_with('d')
            }));
            (used, deform_chain)
        };
        let Some(best) = candidates.iter().map(score).max() else { continue; };
        let winners: Vec<_> = candidates.iter().filter(|c| score(c) == best).collect();
        for part in PARTS { roles.remove(&format!("{part}_{side}")); }
        if winners.len() == 1 {
            for (part, bone) in PARTS.into_iter().zip(winners[0]) {
                roles.insert(format!("{part}_{side}"), bone.name.clone());
            }
        }
    }
}

/// How far from 1 the ratio of a whole-rotation copy may be.
pub const WHOLE_COPY: f64 = 1e-3;

/// The bone whose rotation `bone` takes in the source rig and the ratio, from the
/// inspection's `append` record (an MMD "append rotation" link, rotation only).
fn copied(bone: &Bone) -> Option<(&str, f64)> {
    let link = bone.details.get("append")?;
    let ratio = link.get("ratio")?.as_f64()?;
    Some((link.get("from")?.as_str()?, ratio)).filter(|_| ratio.is_finite())
}

/// Return alternative joint -> reviewed joint only when all three landmarks
/// and their actual ancestry agree. No model names, nearest-bone guesses or IK.
///
/// A weighted deforming bone that is not a role itself and takes the whole
/// rotation of a leg joint (or of a joint already parallel to one) is parallel
/// to that joint too, when its parent moves like the copied joint's parent (the
/// same bone, a bone parallel to it, or a whole-rotation copy of it). Such a
/// bone can sit anywhere along the leg, so its place is not compared.
/// Keep in sync with leg_chains.py equivalents.
pub fn equivalents(bones: &[Bone], weighted: &[String], roles: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut result = equivalent_chains(bones, roles);
    if !roles.contains_key("pelvis") { return result; }
    let by_name: BTreeMap<&str, &Bone> = bones.iter().map(|b| (b.name.as_str(), b)).collect();
    let legs: Vec<&String> = ["L", "R"].iter().flat_map(|side| PARTS.iter().filter_map(move |p| roles.get(&format!("{p}_{side}")))).collect();
    fn whole(b: &Bone) -> Option<&str> {
        copied(b).filter(|(_, ratio)| (ratio - 1.).abs() <= WHOLE_COPY).map(|(from, _)| from)
    }
    // The bone a bone moves like: through parallel joints and whole-rotation copies.
    let moves_like = |result: &BTreeMap<String, String>, name: Option<&str>| -> Option<String> {
        let mut current = name?.to_owned();
        for _ in 0..=bones.len() {
            if let Some(primary) = result.get(&current) { return Some(primary.clone()); }
            match by_name.get(current.as_str()).and_then(|b| whole(b)) {
                Some(from) if by_name.contains_key(from) => current = from.to_owned(),
                _ => break,
            }
        }
        Some(current)
    };
    loop {
        let mut changed = false;
        for bone in bones {
            if result.contains_key(&bone.name) || roles.values().any(|r| r == &bone.name)
                || bone.details.get("deform").and_then(|v| v.as_bool()) == Some(false)
                || !weighted.contains(&bone.name) { continue; }
            let Some(from) = whole(bone) else { continue; };
            let Some(copied_bone) = by_name.get(from) else { continue; };
            let primary = if legs.iter().any(|l| l.as_str() == from) { from.to_owned() }
                else if let Some(p) = result.get(from).filter(|p| legs.iter().any(|l| l == p)) { p.clone() }
                else { continue; };
            if moves_like(&result, bone.parent.as_deref()) != moves_like(&result, copied_bone.parent.as_deref()) { continue; }
            result.insert(bone.name.clone(), primary);
            changed = true;
        }
        if !changed { break; }
    }
    result
}

/// Where along its segment a twin's skin centre must sit (shares of the segment's length).
pub const ARM_TWIN_ALONG: (f64, f64) = (0.1, 0.9);
/// How far from its segment a twin's skin centre may sit (share of the segment's length).
pub const ARM_TWIN_OFF: f64 = 0.25;

/// Twins of the arm bones: a weighted deforming bone that is no role itself,
/// starts where the upper arm (or forearm) starts (within 0.5% of the arm's
/// length), hangs BESIDE that arm bone rather than below it (its parent is
/// above the arm bone, or is itself a twin of a bone above it), and whose skin
/// centre lies along that arm segment, and that carries more skin (weight sum)
/// than the arm bone itself. Some rigs carry all of the arm's skin on
/// such twins and drive them by IK, which is not exported: without this the
/// twin follows the shoulder above it while the hand goes with the hero's hand.
/// Twin -> the arm bone it stands for. A shoulder pad (it starts at the
/// shoulder, or its skin sits around the joint, not along the arm), a loose
/// sleeve beside an arm bone that carries more of the skin, a bone below the
/// arm bone (it already follows it) and a bone with moving physics bodies are
/// never twins. Keep in sync with leg_chains.py arm_twins.
pub fn arm_twins(bones: &[Bone], weighted: &[String], roles: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let by_name: BTreeMap<&str, &Bone> = bones.iter().map(|b| (b.name.as_str(), b)).collect();
    let mut result = BTreeMap::new();
    for side in ["L", "R"] {
        let joints: Vec<&Bone> = ["upperarm", "forearm", "hand"].iter()
            .filter_map(|p| roles.get(&format!("{p}_{side}")).and_then(|n| by_name.get(n.as_str()).copied())).collect();
        let [upper, lower, hand] = joints[..] else { continue };
        if !ancestor(bones, &upper.name, &lower.name) || !ancestor(bones, &lower.name, &hand.name) { continue; }
        let length = distance(upper.position, lower.position) + distance(lower.position, hand.position);
        if !length.is_finite() || length < 1e-7 { continue; }
        for (joint, next) in [(upper, lower), (lower, hand)] {
            let found: Vec<&Bone> = bones.iter().filter(|b| {
                b.name != joint.name && weighted.contains(&b.name) && !roles.values().any(|r| *r == b.name)
                    && b.details.get("deform").and_then(|v| v.as_bool()) != Some(false)
                    && !b.details.get("physics").and_then(|p| p.get("dynamic_bodies")).and_then(|v| v.as_array()).is_some_and(|v| !v.is_empty())
                    && b.position.iter().all(|v| v.is_finite())
                    && distance(b.position, joint.position) <= length * 0.005
                    && !ancestor(bones, &joint.name, &b.name)
                    && b.parent.as_deref().is_some_and(|p| ancestor(bones, p, &joint.name)
                        || result.get(p).is_some_and(|primary: &String| ancestor(bones, primary, &joint.name)))
                    && skin_along(b, joint.position, next.position)
                    && skin_weight(b) > skin_weight(joint)
            }).collect();
            for bone in found { result.insert(bone.name.clone(), joint.name.clone()); }
        }
    }
    result
}
fn skin_weight(bone: &Bone) -> f64 {
    bone.details.get("skin").and_then(|s| s.get("weight_sum")).and_then(|v| v.as_f64()).filter(|v| v.is_finite()).unwrap_or(0.)
}
fn skin_along(bone: &Bone, start: [f64; 3], end: [f64; 3]) -> bool {
    let Some(centre) = bone.details.get("skin").and_then(|s| s.get("centroid"))
        .and_then(|v| serde_json::from_value::<[f64; 3]>(v.clone()).ok()) else { return false };
    let axis: [f64; 3] = std::array::from_fn(|i| end[i] - start[i]);
    let length2: f64 = axis.iter().map(|v| v * v).sum();
    if !length2.is_finite() || length2 < 1e-12 { return false; }
    let t = (0..3).map(|i| (centre[i] - start[i]) * axis[i]).sum::<f64>() / length2;
    let off = (0..3).map(|i| (centre[i] - start[i] - axis[i] * t).powi(2)).sum::<f64>().sqrt() / length2.sqrt();
    t.is_finite() && (ARM_TWIN_ALONG.0..=ARM_TWIN_ALONG.1).contains(&t) && off <= ARM_TWIN_OFF
}

/// The review issue kind of `arm_twins_message` (the page offers its one-click fix).
pub const ARM_TWINS_KIND: &str = "arm_twins";
/// Saved matches that keep a twin of an arm bone (`arm_twins`) off its arm:
/// (twin, what it follows now), from `mapping` and `mapping_anchors`.
pub fn arm_twins_off(bones: &[Bone], weighted: &[String], options: &deadlock_project::PreparationOptions) -> Vec<(String, String)> {
    let map = |key: &str| crate::following::map(options, key);
    let (roles, mapping, anchors) = (map("source_roles"), map("mapping"), map("mapping_anchors"));
    arm_twins(bones, weighted, &roles).into_iter()
        .filter_map(|(twin, primary)| {
            let now = mapping.get(&twin)?;
            (Some(now) != mapping.get(&primary) || anchors.contains_key(&twin)).then(|| (twin, now.clone()))
        })
        .collect()
}
/// One message for every twin of an arm bone that does not follow its arm (`arm_twins_off`).
pub fn arm_twins_message(rows: &[(String, String)]) -> String {
    use crate::page_names::{JOINT_MATCHES_TAB, REFRESH_MATCHES};
    const SHOWN: usize = 4;
    let mut list = rows.iter().take(SHOWN).map(|(twin, now)| format!("{twin} → {now}")).collect::<Vec<_>>().join(", ");
    if rows.len() > SHOWN {
        list.push_str(&format!(" and {} more", rows.len() - SHOWN));
    }
    format!("These bones carry the skin of the arms but follow another joint, so the arms would stay behind while the hands go with the hero's: {list}. Each starts at an arm joint beside the arm bone. On the {JOINT_MATCHES_TAB} tab, press {REFRESH_MATCHES} so they follow the arms.")
}

/// The parallel joints of whole chains alone (all three joints within 0.5% of
/// the leg length of the reviewed chain).
pub fn equivalent_chains(bones: &[Bone], roles: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    let Some(pelvis) = roles.get("pelvis") else { return result; };
    for side in ["L", "R"] {
        let selected: Vec<_> = PARTS.iter().filter_map(|p| roles.get(&format!("{p}_{side}")))
            .filter_map(|n| bones.iter().find(|b| b.name == *n)).collect();
        if selected.len() != 3 || !ancestor(bones, &selected[0].name, &selected[1].name)
            || !ancestor(bones, &selected[1].name, &selected[2].name) { continue; }
        let length = distance(selected[0].position, selected[1].position)
            + distance(selected[1].position, selected[2].position);
        if !length.is_finite() || length < 1e-7 { continue; }
        for chain in chains(bones, side, pelvis) {
            if chain.iter().zip(&selected).all(|(a,b)| distance(a.position,b.position) <= length * 0.005) {
                for (a,b) in chain.iter().zip(&selected) {
                    if a.name != b.name { result.insert(a.name.clone(), b.name.clone()); }
                }
            }
        }
    }
    result
}
