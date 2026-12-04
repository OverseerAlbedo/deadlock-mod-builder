//! Flat sheets: cloth an MMD model builds from many LOOSE single bones (each
//! hangs straight from an arm or the chest) that only its rigid-body joints
//! tie together, such as a sleeve or a poncho of a few hundred bones. Read as
//! one-bone parts they cannot move as cloth (and pass the moving-part limit);
//! re-hung along their joints they become ordinary column chains that move as
//! one fabric.
//!
//! The inspection asks Blender for the joint graph ([`Graph`], only while
//! [`automatic`] is on), [`plan`] finds the flat sheets and the parent each of
//! their bones gets, and Blender re-hangs the bones in memory (inspection and
//! preparation repeat the same plan; the user's file is never changed).
//! Positions, rolls and weights stay as they are.
use crate::algorithms::Bone;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Whether the inspection looks for flat sheets. Off in this version: no
/// project prepares, analyses or builds differently, and no sheet is found.
pub const AUTOMATIC: bool = false;
/// The plan's policy name (the preparation report and Analyze read it).
pub const POLICY: &str = "flat-joint-sheets-v1";
/// A flat sheet has at least this many dynamic bodies (a breast trio has 3)...
pub const MIN_BONES: usize = 12;
/// ...at most this share of its joints along a parent link (chains with cross
/// joints have about half)...
pub const MAX_PARENT_LINK_SHARE: f64 = 0.1;
/// ...and at least this share of its bones with their parent outside it.
pub const MIN_OWN_ROOT_SHARE: f64 = 0.8;

#[cfg(feature = "cloak-test-switches")]
static TEST_SWITCH: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);
/// Another switch for a test only (feature `cloak-test-switches`, never
/// enabled by the app's own build).
#[cfg(feature = "cloak-test-switches")]
pub fn open_for_test(on: Option<bool>) {
    *TEST_SWITCH.lock().unwrap_or_else(|e| e.into_inner()) = on;
}
/// The switch in force: [`AUTOMATIC`] (or a test's own, see `open_for_test`).
pub fn automatic() -> bool {
    #[cfg(feature = "cloak-test-switches")]
    if let Some(test) = *TEST_SWITCH.lock().unwrap_or_else(|e| e.into_inner()) {
        return test;
    }
    AUTOMATIC
}

/// A rigid body and the bone it is bound to: dynamic (moved by the physics)
/// or pinned (kinematic, follows its bone).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Body {
    pub bone: String,
    pub dynamic: bool,
}
/// The model's physics as bones: its bodies and its joints (each joint ties
/// the bones of its two bodies).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graph {
    #[serde(default)]
    pub bodies: Vec<Body>,
    #[serde(default)]
    pub joints: Vec<[String; 2]>,
}
/// One flat sheet and its re-hang.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sheet {
    /// Its bones (released pins included), in name order.
    pub bones: Vec<String>,
    /// The new parent of each reached bone: a pin for the first row, else the
    /// joint neighbour one hop nearer the pins.
    pub parents: BTreeMap<String, String>,
    /// Each bone's parent in the model.
    pub old_parents: BTreeMap<String, Option<String>>,
    /// Hops from the pinned bodies (1 for the first row).
    pub hops: BTreeMap<String, u32>,
    /// Joints between sheet bones that are not a new parent link.
    pub cross_links: Vec<[String; 2]>,
    /// Joints from a sheet bone to a pinned bone (sheet bone first).
    pub pin_links: Vec<[String; 2]>,
    /// Bones no pin reaches through the joints: left as they are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreached: Vec<String>,
}
/// The flat sheets of a model, as inspection and preparation apply them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub policy: String,
    pub sheets: Vec<Sheet>,
    /// Pins on a second body bone (an upper arm under a chest-pinned panel)
    /// that became sheet bones: a sheet pinned to two bones tears in motion.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub released_pins: Vec<String>,
}
impl Plan {
    /// Every re-hung bone with its new parent.
    pub fn parents(&self) -> BTreeMap<&str, &str> {
        self.sheets.iter().flat_map(|s| s.parents.iter().map(|(b, p)| (b.as_str(), p.as_str()))).collect()
    }
}

fn link(a: &str, b: &str) -> (String, String) {
    if a <= b { (a.into(), b.into()) } else { (b.into(), a.into()) }
}
type Adjacency = BTreeMap<String, BTreeSet<String>>;
/// The joints between dynamic bones, and each dynamic bone's pins.
fn split(joints: &[(String, String)], dynamic: &BTreeSet<String>) -> (Adjacency, Adjacency) {
    let (mut adj, mut pins) = (Adjacency::new(), Adjacency::new());
    for (a, b) in joints {
        match (dynamic.contains(a), dynamic.contains(b)) {
            (true, true) => {
                adj.entry(a.clone()).or_default().insert(b.clone());
                adj.entry(b.clone()).or_default().insert(a.clone());
            }
            (true, false) => { pins.entry(a.clone()).or_default().insert(b.clone()); }
            (false, true) => { pins.entry(b.clone()).or_default().insert(a.clone()); }
            _ => {}
        }
    }
    (adj, pins)
}

/// The flat sheets of `graph` on the skeleton `bones`: a connected set of
/// dynamic bodies of at least [`MIN_BONES`] bones, at most
/// [`MAX_PARENT_LINK_SHARE`] of its joints along a parent link, at least
/// [`MIN_OWN_ROOT_SHARE`] of its bones with their parent outside it, joined
/// to a pinned body. `None` when there is none (every other model).
pub fn plan(graph: &Graph, bones: &[Bone]) -> Option<Plan> {
    let by_name: BTreeMap<&str, &Bone> = bones.iter().map(|b| (b.name.as_str(), b)).collect();
    let parent = |n: &str| by_name.get(n).and_then(|b| b.parent.clone());
    let position = |n: &str| by_name.get(n).map_or([0.; 3], |b| b.position);
    let distance = |a: &str, b: &str| {
        let (p, q) = (position(a), position(b));
        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
    };
    let mut dynamic: BTreeSet<String> = graph.bodies.iter()
        .filter(|b| b.dynamic && by_name.contains_key(b.bone.as_str())).map(|b| b.bone.clone()).collect();
    let joints: Vec<(String, String)> = graph.joints.iter()
        .filter(|[a, b]| a != b && by_name.contains_key(a.as_str()) && by_name.contains_key(b.as_str()))
        .map(|[a, b]| (a.clone(), b.clone())).collect();
    let (adj, pins_of) = split(&joints, &dynamic);
    let pins_of_set = |set: &[String], pins_of: &Adjacency| -> BTreeSet<String> {
        set.iter().flat_map(|x| pins_of.get(x).into_iter().flatten().cloned()).collect()
    };
    let mut seen = BTreeSet::new();
    let mut found: Vec<Vec<String>> = vec![];
    for start in &dynamic {
        if seen.contains(start) { continue; }
        let (mut comp, mut stack) = (vec![], vec![start.clone()]);
        while let Some(x) = stack.pop() {
            if !seen.insert(x.clone()) { continue; }
            stack.extend(adj.get(&x).into_iter().flatten().cloned());
            comp.push(x);
        }
        comp.sort();
        let set: BTreeSet<&str> = comp.iter().map(String::as_str).collect();
        let edges: BTreeSet<(String, String)> = comp.iter()
            .flat_map(|a| adj.get(a).into_iter().flatten().map(move |b| link(a, b))).collect();
        let along = edges.iter().filter(|(a, b)| parent(a).as_deref() == Some(b) || parent(b).as_deref() == Some(a)).count();
        let roots = comp.iter().filter(|x| !parent(x).is_some_and(|p| set.contains(p.as_str()))).count();
        if comp.len() >= MIN_BONES && along as f64 <= MAX_PARENT_LINK_SHARE * edges.len() as f64
            && roots as f64 >= MIN_OWN_ROOT_SHARE * comp.len() as f64 && !pins_of_set(&comp, &pins_of).is_empty()
        {
            found.push(comp);
        }
    }
    if found.is_empty() { return None; }
    // Release: a sheet pinned on more than one body bone keeps the pins of the
    // body bone nearest the skeleton's root; its other pins become sheet bones.
    let depth = |n: &str| {
        let (mut d, mut at, mut guard) = (0, parent(n), 0);
        while let Some(p) = at { d += 1; guard += 1; if guard > bones.len() { break; } at = parent(&p); }
        d
    };
    let mut released = vec![];
    for comp in &mut found {
        let pins = pins_of_set(comp, &pins_of);
        let holders: BTreeSet<Option<String>> = pins.iter().map(|p| parent(p)).collect();
        if holders.len() < 2 { continue; }
        let top = holders.iter().map(|h| h.as_deref().map_or(0, |h| depth(h) + 1)).min().unwrap_or(0);
        let freed: Vec<String> = pins.into_iter().filter(|p| parent(p).as_deref().map_or(0, |h| depth(h) + 1) > top).collect();
        for p in &freed { dynamic.insert(p.clone()); }
        comp.extend(freed.iter().cloned());
        comp.sort();
        comp.dedup();
        released.extend(freed);
    }
    released.sort();
    let (adj, pins_of) = split(&joints, &dynamic);
    let mut sheets = vec![];
    for comp in found {
        let set: BTreeSet<&str> = comp.iter().map(String::as_str).collect();
        let mut parents = BTreeMap::new();
        let mut hops = BTreeMap::<String, u32>::new();
        let mut frontier = vec![];
        for x in &comp {
            if let Some(pins) = pins_of.get(x) {
                hops.insert(x.clone(), 1);
                frontier.push(x.clone());
                let pin = pins.iter().min_by(|a, b| distance(a, x).total_cmp(&distance(b, x)).then(a.cmp(b))).unwrap();
                parents.insert(x.clone(), pin.clone());
            }
        }
        while !frontier.is_empty() {
            frontier.sort();
            let mut next = vec![];
            for x in &frontier {
                for y in adj.get(x).into_iter().flatten() {
                    if !hops.contains_key(y) { hops.insert(y.clone(), hops[x] + 1); next.push(y.clone()); }
                }
            }
            frontier = next;
        }
        let mut unreached = vec![];
        for x in &comp {
            if parents.contains_key(x) { continue; }
            let Some(&h) = hops.get(x) else { unreached.push(x.clone()); continue };
            let up = adj[x].iter().filter(|y| hops.get(*y) == Some(&(h - 1)))
                .min_by(|a, b| distance(a, x).total_cmp(&distance(b, x)).then(a.cmp(b))).unwrap();
            parents.insert(x.clone(), up.clone());
        }
        let tree: BTreeSet<(String, String)> = parents.iter().filter(|(_, p)| set.contains(p.as_str())).map(|(x, p)| link(x, p)).collect();
        let cross_links = comp.iter()
            .flat_map(|a| adj.get(a).into_iter().flatten().map(move |b| link(a, b)))
            .collect::<BTreeSet<_>>().into_iter().filter(|e| !tree.contains(e)).map(|(a, b)| [a, b]).collect();
        let pin_links = comp.iter()
            .flat_map(|x| pins_of.get(x).into_iter().flatten().map(move |p| [x.clone(), p.clone()]))
            .collect::<BTreeSet<_>>().into_iter().collect();
        let old_parents = comp.iter().map(|x| (x.clone(), parent(x))).collect();
        sheets.push(Sheet { bones: comp, parents, old_parents, hops, cross_links, pin_links, unreached });
    }
    Some(Plan { policy: POLICY.into(), sheets, released_pins: released })
}
