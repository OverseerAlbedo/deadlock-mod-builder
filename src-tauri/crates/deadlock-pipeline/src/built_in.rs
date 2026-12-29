//! The hero's own pieces of its body mesh, and which of them are weapons
//! built into it. On some heroes the weapon is not a render node of its own
//! but faces of the body node's mesh (a crossbow on the back, a gun in the
//! hand), so a replacement of the body removes it. Analyze cuts each
//! default-shown node that holds body skin into separable pieces and calls a
//! piece a built-in weapon from the game's data only, never names:
//!
//! - (A) at least `OWN_SHARE` of its skin is on bones the body skin does not
//!   use, and
//! - (B) at least `WEAPON_SHARE` of its skin is on weapon bones, or a
//!   follow-bone node of the hero's animation graph moves a bone above it
//!   onto a weapon bone that is not also an IK effector.
//!
//! A piece that passes (A) but is no weapon is HELD (rule H) when a follow-bone
//! node moves a bone above it (not an IK effector) and a two-bone IK node puts
//! the end of a two-bone chain of the body skin on a bone that moves with it: a
//! bag carried in the hand. Weapons and held pieces are kept by default; a fitted gun stands
//! in for weapons only. The rule does not look at where the follow node moves
//! the piece, so a weapon that (B) misses and a hand reaches for would be held
//! too, kept beside a fitted gun.
//!
//! A build keeps the pieces that are on as an extra render mesh beside the
//! user's on that node, in every detail level that shows the user's meshes:
//! the hero's own geometry with only those faces, skinned to the hero's bones
//! as the game has it, drawing the game's own materials by reference.
use crate::carried::{body_groups, filter_keeps};
use crate::invalid;
use deadlock_core::{safety, text::casefold, CancellationToken, CoreError, Result};
use deadlock_components::unread;
use deadlock_dmx::{Dmx, Value as DValue};
use deadlock_model::{lod_base, Analysis, Piece};
use deadlock_resource::text::{field_edit, Document, Edit, Node};
use deadlock_resource::value::{Kind, Value};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Share of a piece's skin on bones the body skin does not use (rule A).
pub const OWN_SHARE: f64 = 0.85;
/// Share of a piece's skin on weapon bones (rule B; the gun share of `carried.rs`).
pub const WEAPON_SHARE: f64 = crate::carried::GUN_SHARE;
/// Pieces with fewer vertices are not listed.
pub const MIN_VERTICES: usize = 30;
/// Name of the render node that draws the kept pieces of a node (before its
/// detail-level suffix).
pub const KEPT_SUFFIX: &str = "_kept";
/// A connected part is body skin with this share of its weight on the body's
/// usual joints ...
const BODY_JOINT_SHARE: f64 = 0.25;
/// ... or this share on bones the body skin already uses.
const BODY_SKIN_SHARE: f64 = 0.5;
/// A skeleton with fewer of the usual joints seeds the body skin with its largest part.
const NAMED_BODY_JOINTS: usize = 15;
/// Corners closer than this many inches are one corner when parts are joined.
pub(crate) const WELD: f64 = 1000.;
/// The note when the hero's animation graphs could not be read.
pub const GRAPH_NOT_READ: &str = "The hero's animation graphs could not be read, so only the weapon bones decide which of its own pieces are weapons.";
/// The note for saved piece choices this analysis no longer finds.
pub const UNKNOWN_PIECES: &str = "Saved choices for pieces this hero's model no longer has were left out";

// ---------- reading the hero's meshes ----------

/// One face set of a mesh: its material and its polygons, as position indices
/// (for joining and weights) and as the file's corner indices (for the cut).
pub(crate) struct FaceSet {
    pub(crate) element: usize,
    pub(crate) material: String,
    pub(crate) polys: Vec<Vec<usize>>,
    pub(crate) corners: Vec<Vec<i32>>,
}
pub(crate) struct Mesh {
    pub(crate) name: String,
    pub(crate) positions: Vec<[f64; 3]>,
    /// Per position: (bone, weight) with weight above 0.
    pub(crate) skin: Vec<Vec<(String, f64)>>,
    pub(crate) sets: Vec<FaceSet>,
}

fn vec3(d: &Dmx, v: Option<&DValue>) -> Vec<[f64; 3]> {
    let Some(bytes) = v.and_then(|v| d.value_bytes(v)) else { return vec![] };
    bytes.chunks_exact(12).map(|c| [0, 4, 8].map(|o| f32::from_le_bytes(c[o..o + 4].try_into().expect("4 bytes")) as f64)).collect()
}
fn floats(d: &Dmx, v: Option<&DValue>) -> Vec<f64> {
    let Some(bytes) = v.and_then(|v| d.value_bytes(v)) else { return vec![] };
    bytes.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().expect("4 bytes")) as f64).collect()
}
fn ints(d: &Dmx, v: Option<&DValue>) -> Vec<i32> {
    v.map(|v| d.integer_values(v).unwrap_or_default()).unwrap_or_default()
}
fn element(d: &Dmx, v: Option<&DValue>) -> Option<usize> {
    v.and_then(DValue::as_ref_index).and_then(|i| usize::try_from(i).ok()).filter(|i| *i < d.elements.len())
}

/// Every mesh of a hero DMX file that the render node's `import_filter` keeps.
pub(crate) fn read_meshes(dmx: &Dmx, filter: Option<&Node>) -> Vec<Mesh> {
    let palette: Vec<String> = dmx
        .elements
        .iter()
        .find(|e| e.kind == "DmeModel" && e.get("jointList").is_some_and(|v| v.len() > 0))
        .map(|e| ints(dmx, e.get("jointList")))
        .unwrap_or_default()
        .into_iter()
        .map(|i| usize::try_from(i).ok().and_then(|i| dmx.elements.get(i)).map(|e| e.name.clone()).unwrap_or_default())
        .collect();
    let mut out = vec![];
    for mesh in dmx.elements.iter().filter(|e| e.kind == "DmeMesh") {
        if !filter_keeps(filter, &mesh.name) {
            continue;
        }
        // Decompiled game meshes leave the bind state empty: the current state holds the data.
        let Some(state) = ["bindState", "currentState"].iter().find_map(|k| element(dmx, mesh.get(k))).map(|i| &dmx.elements[i]) else { continue };
        let positions = vec3(dmx, state.get("position$0"));
        let corner_positions = ints(dmx, state.get("position$0Indices"));
        let weights = floats(dmx, state.get("blendweights$0"));
        let indices = ints(dmx, state.get("blendindices$0"));
        let slots = if positions.is_empty() { 0 } else { weights.len() / positions.len() };
        let skin = (0..positions.len())
            .map(|v| {
                (0..slots)
                    .filter_map(|s| {
                        let w = *weights.get(v * slots + s)?;
                        if w <= 0. {
                            return None;
                        }
                        let bone = usize::try_from(*indices.get(v * slots + s)?).ok().and_then(|i| palette.get(i))?;
                        Some((bone.clone(), w))
                    })
                    .collect()
            })
            .collect();
        let mut sets = vec![];
        for set in ints(dmx, mesh.get("faceSets")) {
            let Some(at) = usize::try_from(set).ok().filter(|i| *i < dmx.elements.len()) else { continue };
            let face_set = &dmx.elements[at];
            let material = element(dmx, face_set.get("material"))
                .and_then(|m| dmx.elements[m].get("mtlName"))
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            let (mut polys, mut corners) = (vec![], vec![]);
            let (mut poly, mut corner) = (vec![], vec![]);
            for f in ints(dmx, face_set.get("faces")) {
                if f < 0 {
                    if !corner.is_empty() {
                        polys.push(std::mem::take(&mut poly));
                        corners.push(std::mem::take(&mut corner));
                    }
                } else {
                    corner.push(f);
                    if let Some(p) = usize::try_from(f).ok().and_then(|f| corner_positions.get(f)).and_then(|p| usize::try_from(*p).ok()) {
                        poly.push(p);
                    }
                }
            }
            if !corner.is_empty() {
                polys.push(poly);
                corners.push(corner);
            }
            sets.push(FaceSet { element: at, material, polys, corners });
        }
        out.push(Mesh { name: mesh.name.clone(), positions, skin, sets });
    }
    out
}

pub(crate) fn root_of(parent: &mut [usize], x: usize) -> usize {
    let mut root = x;
    while parent[root] != root {
        root = parent[root];
    }
    let mut at = x;
    while parent[at] != root {
        let next = parent[at];
        parent[at] = root;
        at = next;
    }
    root
}
pub(crate) fn join(parent: &mut [usize], a: usize, b: usize) {
    let (a, b) = (root_of(parent, a), root_of(parent, b));
    parent[a] = b;
}

/// One connected part of a face set: polygons joined by shared corners, with
/// corners at the same place welded.
struct Part {
    node: usize,
    mesh: usize,
    set: usize,
    polys: Vec<usize>,
    vertices: usize,
    bones: BTreeMap<String, f64>,
}
fn parts_of(node: usize, meshes: &[Mesh]) -> Vec<Part> {
    let mut out = vec![];
    for (mi, m) in meshes.iter().enumerate() {
        for (si, s) in m.sets.iter().enumerate() {
            let verts: BTreeSet<usize> = s.polys.iter().flatten().copied().collect();
            let verts: Vec<usize> = verts.into_iter().collect();
            let at: BTreeMap<usize, usize> = verts.iter().enumerate().map(|(i, v)| (*v, i)).collect();
            let mut parent: Vec<usize> = (0..verts.len()).collect();
            for poly in &s.polys {
                let ids: Vec<usize> = poly.iter().filter_map(|v| at.get(v).copied()).collect();
                for w in ids.windows(2) {
                    join(&mut parent, w[0], w[1]);
                }
            }
            let mut weld: BTreeMap<[i64; 3], usize> = BTreeMap::new();
            for (i, v) in verts.iter().enumerate() {
                let Some(p) = m.positions.get(*v) else { continue };
                let key = p.map(|c| (c * WELD).round() as i64);
                match weld.get(&key) {
                    Some(&j) => join(&mut parent, i, j),
                    None => {
                        weld.insert(key, i);
                    }
                }
            }
            let mut groups: BTreeMap<usize, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
            for (i, v) in verts.iter().enumerate() {
                groups.entry(root_of(&mut parent, i)).or_default().0.push(*v);
            }
            for (pi, poly) in s.polys.iter().enumerate() {
                if let Some(&first) = poly.first().and_then(|v| at.get(v)) {
                    groups.entry(root_of(&mut parent, first)).or_default().1.push(pi);
                }
            }
            for (vs, polys) in groups.into_values() {
                let mut bones: BTreeMap<String, f64> = BTreeMap::new();
                for v in &vs {
                    for (b, w) in m.skin.get(*v).map(Vec::as_slice).unwrap_or_default() {
                        *bones.entry(b.clone()).or_default() += w;
                    }
                }
                out.push(Part { node, mesh: mi, set: si, polys, vertices: vs.len(), bones });
            }
        }
    }
    out
}
fn share(bones: &BTreeMap<String, f64>, wanted: &dyn Fn(&str) -> bool) -> f64 {
    let all: f64 = bones.values().sum();
    if all > 0. {
        bones.iter().filter(|(b, _)| wanted(b)).map(|(_, w)| w).sum::<f64>() / all
    } else {
        0.
    }
}

// ---------- the hero's animation graphs ----------

/// What the hero's animation graphs say about bones: follow-bone nodes (a bone
/// moved onto another) and the bones named as IK effectors.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GraphBones {
    pub follows: BTreeSet<(String, String)>,
    pub effectors: BTreeSet<String>,
    /// Two-bone IK nodes whose target is a bone: (effector bone, target bone).
    pub ik_targets: BTreeSet<(String, String)>,
}
fn graph_bones_of(v: &Value, key: Option<&str>, out: &mut GraphBones) {
    match &v.kind {
        Kind::String(s) => {
            if key.is_some_and(|k| {
                let k = k.to_ascii_lowercase();
                k.contains("bone") && k.contains("effector")
            }) {
                out.effectors.insert(s.clone());
            }
        }
        Kind::Array(rows) => rows.iter().for_each(|r| graph_bones_of(r, key, out)),
        Kind::Object(rows) => {
            if let (Some(bone), Some(target)) = (v.get("m_bone").and_then(|x| x.string().ok()), v.get("m_followTargetBone").and_then(|x| x.string().ok())) {
                out.follows.insert((bone.to_owned(), target.to_owned()));
            }
            rows.iter().for_each(|(k, r)| graph_bones_of(r, Some(k), out))
        }
        _ => {}
    }
}
/// What one animation graph says about bones (`GraphBones`).
fn read_graph(graph: &Value, out: &mut GraphBones) {
    graph_bones_of(graph, None, out);
    // Two-bone IK nodes name their target by node index, within this graph.
    let mut targets: BTreeMap<i64, String> = BTreeMap::new();
    let mut iks: Vec<(String, i64)> = vec![];
    fn walk(v: &Value, targets: &mut BTreeMap<i64, String>, iks: &mut Vec<(String, i64)>) {
        match &v.kind {
            Kind::Array(rows) => rows.iter().for_each(|r| walk(r, targets, iks)),
            Kind::Object(rows) => {
                let index = v.get("m_nNodeIdx").and_then(|x| match x.kind {
                    Kind::I64(i) => Some(i),
                    Kind::U64(i) => i64::try_from(i).ok(),
                    _ => None,
                });
                let target = v.get("m_value").filter(|t| matches!(t.get("m_bIsBoneTarget").map(|b| &b.kind), Some(Kind::Bool(true)))).and_then(|t| t.get("m_boneID")).and_then(|b| b.string().ok());
                if let (Some(index), Some(bone)) = (index, target) {
                    targets.insert(index, bone.to_owned());
                }
                let effector_target = v.get("m_nEffectorTargetNodeIdx").and_then(|x| match x.kind {
                    Kind::I64(i) => Some(i),
                    Kind::U64(i) => i64::try_from(i).ok(),
                    _ => None,
                });
                if let (Some(effector), Some(at)) = (v.get("m_effectorBoneID").and_then(|x| x.string().ok()), effector_target) {
                    iks.push((effector.to_owned(), at));
                }
                rows.iter().for_each(|(_, r)| walk(r, targets, iks));
            }
            _ => {}
        }
    }
    walk(graph, &mut targets, &mut iks);
    for (effector, at) in iks {
        if let Some(bone) = targets.get(&at) {
            out.ik_targets.insert((effector, bone.clone()));
        }
    }
}
/// The follow-bone nodes and IK effectors of every animation graph the
/// compiled hero model names (and the graphs those name), read from the game
/// archive. Fails when a graph cannot be read.
pub fn graph_bones(archive: &deadlock_vpk::Vpk, compiled_model: &[u8], cancel: &CancellationToken) -> Result<GraphBones> {
    let graph = |r: &str| casefold(r).contains(".vnmgraph");
    let mut pending: Vec<String> = deadlock_vpk::resource_references(compiled_model).map_err(crate::vpk_error)?.into_iter().filter(|r| graph(r)).collect();
    let mut seen = BTreeSet::new();
    let mut out = GraphBones::default();
    while let Some(next) = pending.pop() {
        cancel.check()?;
        let path = casefold(&next);
        let path = if path.ends_with("_c") { path } else { format!("{path}_c") };
        if !seen.insert(path.clone()) {
            continue;
        }
        let raw = archive.read(&path).map_err(crate::vpk_error)?;
        let value = deadlock_components::icon_catalog::definition(&raw).map_err(|e| invalid(e.to_string()))?;
        read_graph(&value, &mut out);
        pending.extend(deadlock_vpk::resource_references(&raw).map_err(crate::vpk_error)?.into_iter().filter(|r| graph(r)));
    }
    if seen.is_empty() {
        return Err(invalid("The hero model names no animation graph."));
    }
    Ok(out)
}

// ---------- the pieces and the rule ----------

/// A piece the analysis found on a node, with what the build and the checks need.
#[derive(Debug, Clone, Serialize)]
pub struct Found {
    pub piece: Piece,
    /// Bones with skin weight that the body skin does not use (pieces never share one).
    pub own: BTreeSet<String>,
    /// Every bone with skin weight.
    pub bones: BTreeSet<String>,
    pub own_share: f64,
    pub weapon_share: f64,
    pub dominant: String,
    /// The follow-bone node that makes it a weapon, if one does: (bone, target).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follow: Option<(String, String)>,
    /// The hand that holds it, if one does: (IK effector, target bone).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hand: Option<(String, String)>,
}
/// The pieces of a hero model's default-shown nodes that hold body skin.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Pieces {
    /// Base render node → its pieces, in a stable order.
    pub nodes: BTreeMap<String, Vec<Found>>,
    /// Bones the body skin uses (every default-shown node).
    pub body_bones: BTreeSet<String>,
    /// The hero skeleton's parents.
    #[serde(skip)]
    pub parents: BTreeMap<String, Option<String>>,
    /// Whether the animation graphs were read (the follow clause had data).
    pub graph_read: bool,
}
impl Pieces {
    pub fn is_empty(&self) -> bool {
        self.nodes.values().all(Vec::is_empty)
    }
    /// Whether `bone` ends a two-bone chain of the body: the two joints above it,
    /// the ones a two-bone IK node bends, both carry body skin (the bone itself
    /// need not: a hand may have no skin of its own, its fingers being pieces).
    /// The skeleton alone does not tell an arm from a leg or the neck, so a foot
    /// or the head passes too; what makes it a hand in rule H is the piece it is
    /// put on.
    fn limb_end(&self, bone: &str) -> bool {
        let parent = |b: &str| self.parents.get(b).cloned().flatten();
        let Some(middle) = parent(bone) else { return false };
        let Some(top) = parent(&middle) else { return false };
        self.body_bones.contains(&middle) && self.body_bones.contains(&top)
    }
    fn ancestor_or_self(&self, a: &str, b: &str) -> bool {
        let mut at = Some(b.to_owned());
        let mut steps = 0;
        while let Some(n) = at {
            if n == a {
                return true;
            }
            steps += 1;
            if steps > 4096 {
                return false;
            }
            at = self.parents.get(&n).cloned().flatten();
        }
        false
    }
}

pub(crate) fn stem(material: &str) -> String {
    let path = material.replace('\\', "/");
    let name = path.rsplit('/').next().unwrap_or(&path);
    name.strip_suffix(".vmat").unwrap_or(name).to_owned()
}

/// The default-shown base render nodes of a hero model with their meshes:
/// nodes no body group shows only by a later choice.
fn default_nodes(base: &Path, document: &Document, cancel: &CancellationToken) -> Result<Vec<(String, String, Vec<Mesh>)>> {
    nodes_where(base, document, cancel, &|_| true)
}
/// `default_nodes` of the names `wanted` keeps (the others' files are not read).
fn nodes_where(base: &Path, document: &Document, cancel: &CancellationToken, wanted: &dyn Fn(&str) -> bool) -> Result<Vec<(String, String, Vec<Mesh>)>> {
    let groups = body_groups(document);
    let mut grouped = BTreeSet::new();
    let mut first = BTreeSet::new();
    for (_, shown, other) in &groups {
        grouped.extend(shown.iter().cloned());
        grouped.extend(other.keys().cloned());
        first.extend(shown.iter().cloned());
    }
    let mut files: BTreeMap<String, Dmx> = BTreeMap::new();
    let mut out = vec![];
    for node in document.objects(Some("RenderMeshFile")) {
        let (Some(name), Some(file)) = (node.get("name").and_then(|v| v.scalar()), node.get("filename").and_then(|v| v.scalar())) else { continue };
        if lod_base(name) != name || (grouped.contains(name) && !first.contains(name)) || !wanted(name) {
            continue;
        }
        cancel.check()?;
        if !files.contains_key(file) {
            let dmx = Dmx::load_with_cancel(&safety::inside(base, file)?, cancel).map_err(deadlock_dmx::DmxError::into_core)?;
            files.insert(file.to_owned(), dmx);
        }
        out.push((name.to_owned(), file.to_owned(), read_meshes(&files[file], node.get("import_filter"))));
    }
    Ok(out)
}

/// The pieces of the hero model `text` (decompiled sources in `base`) and the
/// rule's verdict on each. `graph`: what the hero's animation graphs say, or
/// None when they could not be read (then only the weapon share decides B).
pub fn find(base: &Path, text: &str, graph: Option<&GraphBones>, cancel: &CancellationToken) -> Result<Pieces> {
    let document = Document::parse(text).map_err(|e| CoreError::Integrity(e.to_string()))?;
    let nodes = default_nodes(base, &document, cancel)?;
    find_in(&document, &nodes, graph, cancel)
}
/// `find` over the default-shown nodes already read (`default_nodes`).
fn find_in(document: &Document, nodes: &[(String, String, Vec<Mesh>)], graph: Option<&GraphBones>, cancel: &CancellationToken) -> Result<Pieces> {
    let parents: BTreeMap<String, Option<String>> = deadlock_model::bone_hierarchy(document)
        .map(|h| h.into_iter().map(|(n, b)| (n, b.parent)).collect())
        .unwrap_or_default();
    let bones: Vec<deadlock_preparation::algorithms::Bone> = parents
        .iter()
        .map(|(name, parent)| deadlock_preparation::algorithms::Bone { name: name.clone(), parent: parent.clone(), position: [0.; 3], details: Default::default() })
        .collect();
    let weapon = deadlock_preparation::weapon::weapon_bones(&bones);
    let mut parts: Vec<Part> = vec![];
    for (i, (_, _, meshes)) in nodes.iter().enumerate() {
        cancel.check()?;
        parts.extend(parts_of(i, meshes));
    }
    // Body skin: parts with a quarter of their weight on the usual body joints;
    // on a skeleton without them, the largest part.
    let named: BTreeSet<&str> = deadlock_components::hero_clips::BODY.iter().copied().collect();
    let mut body: Vec<bool> = parts.iter().map(|p| p.bones.values().sum::<f64>() > 0. && share(&p.bones, &|b| named.contains(b)) >= BODY_JOINT_SHARE).collect();
    let named_present = parts.iter().flat_map(|p| p.bones.keys()).filter(|b| named.contains(b.as_str())).collect::<BTreeSet<_>>().len();
    if named_present < NAMED_BODY_JOINTS {
        if let Some((i, _)) = parts.iter().enumerate().max_by_key(|(_, p)| p.vertices) {
            body[i] = true;
        }
    }
    // Then, to a fixed point, parts mostly on the body skin's bones (forearms on
    // twist bones, fingers, hands).
    let mut body_bones: BTreeSet<String>;
    loop {
        body_bones = parts.iter().zip(&body).filter(|(_, b)| **b).flat_map(|(p, _)| p.bones.iter().filter(|(_, w)| **w > 0.).map(|(b, _)| b.clone())).collect();
        let mut changed = false;
        for (i, p) in parts.iter().enumerate() {
            if !body[i] && p.bones.values().sum::<f64>() > 0. && share(&p.bones, &|b| body_bones.contains(b)) >= BODY_SKIN_SHARE {
                body[i] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // Nodes that hold body skin: a face set mostly on the body's bones.
    let mut holds_body = BTreeSet::new();
    let mut per_set: BTreeMap<(usize, usize, usize), BTreeMap<String, f64>> = BTreeMap::new();
    for p in &parts {
        let total = per_set.entry((p.node, p.mesh, p.set)).or_default();
        for (b, w) in &p.bones {
            *total.entry(b.clone()).or_default() += w;
        }
    }
    for ((node, _, _), w) in &per_set {
        if share(w, &|b| !body_bones.contains(b)) < 0.5 {
            holds_body.insert(*node);
        }
    }
    // Pieces: the other parts, joined through bones the body skin does not use.
    let mut parent: Vec<usize> = (0..parts.len()).collect();
    let mut by_bone: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, p) in parts.iter().enumerate() {
        if body[i] {
            continue;
        }
        for (b, w) in &p.bones {
            if *w <= 0. || body_bones.contains(b) {
                continue;
            }
            match by_bone.get(b.as_str()) {
                Some(&j) => join(&mut parent, i, j),
                None => {
                    by_bone.insert(b, i);
                }
            }
        }
    }
    let mut pieces: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..parts.len() {
        if !body[i] {
            pieces.entry(root_of(&mut parent, i)).or_default().push(i);
        }
    }
    let children: BTreeMap<&str, Vec<&str>> = parents.iter().fold(BTreeMap::new(), |mut acc, (n, p)| {
        if let Some(p) = p {
            acc.entry(p.as_str()).or_insert_with(Vec::new).push(n.as_str());
        }
        acc
    });
    let body_below = |bone: &str| -> bool {
        let mut stack = vec![bone];
        let mut seen = BTreeSet::new();
        while let Some(b) = stack.pop() {
            if !seen.insert(b) {
                continue;
            }
            if body_bones.contains(b) {
                return true;
            }
            stack.extend(children.get(b).map(Vec::as_slice).unwrap_or_default().iter().copied());
        }
        false
    };
    let mut out = Pieces { body_bones: body_bones.clone(), parents: parents.clone(), graph_read: graph.is_some(), ..Pieces::default() };
    // Per node: the part of each piece on that node (a piece may span nodes).
    let mut rows: BTreeMap<usize, Vec<Found>> = BTreeMap::new();
    for members in pieces.into_values() {
        let mut by_node: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for i in members {
            by_node.entry(parts[i].node).or_default().push(i);
        }
        for (node, members) in by_node {
            if !holds_body.contains(&node) {
                continue;
            }
            let vertices: usize = members.iter().map(|i| parts[*i].vertices).sum();
            if vertices < MIN_VERTICES {
                continue;
            }
            let mut weights: BTreeMap<String, f64> = BTreeMap::new();
            let mut materials = BTreeSet::new();
            let mut faces = 0;
            for &i in &members {
                let p = &parts[i];
                faces += p.polys.len();
                materials.insert(nodes[node].2[p.mesh].sets[p.set].material.replace('\\', "/"));
                for (b, w) in &p.bones {
                    *weights.entry(b.clone()).or_default() += w;
                }
            }
            let own_share = share(&weights, &|b| !body_bones.contains(b));
            let weapon_share = share(&weights, &|b| weapon.contains(b));
            let mut sorted: Vec<(&String, &f64)> = weights.iter().collect();
            sorted.sort_by(|a, b| b.1.total_cmp(a.1).then(a.0.cmp(b.0)));
            let dominant = sorted.first().map(|x| x.0.clone()).unwrap_or_default();
            let own: BTreeSet<String> = weights.iter().filter(|(b, w)| **w > 0. && !body_bones.contains(*b)).map(|(b, _)| b.clone()).collect();
            // The piece's region: its own bones, their ancestors with no body
            // bone below them, and their descendants that are not body bones.
            let mut region: BTreeSet<String> = own.clone();
            for bone in &own {
                let mut at = parents.get(bone).cloned().flatten();
                while let Some(a) = at {
                    if body_below(&a) || !region.insert(a.clone()) {
                        break;
                    }
                    at = parents.get(&a).cloned().flatten();
                }
            }
            let mut stack: Vec<String> = region.iter().cloned().collect();
            while let Some(b) = stack.pop() {
                for c in children.get(b.as_str()).map(Vec::as_slice).unwrap_or_default() {
                    if !body_bones.contains(*c) && region.insert((*c).to_owned()) {
                        stack.push((*c).to_owned());
                    }
                }
            }
            let follow = graph.and_then(|g| {
                g.follows
                    .iter()
                    .find(|(bone, target)| region.contains(bone) && out.ancestor_or_self(bone, &dominant) && !g.effectors.contains(bone) && weapon.contains(target))
                    .cloned()
            });
            let is_weapon = own_share >= OWN_SHARE && (weapon_share >= WEAPON_SHARE || follow.is_some());
            // Rule H: not a weapon, on bones of its own, and held in a hand.
            let hand = if is_weapon || own_share < OWN_SHARE { None } else { graph.and_then(|g| holding_hand(g, &out, &region, &dominant)) };
            let materials: Vec<String> = materials.into_iter().collect();
            let stems: Vec<String> = materials.iter().map(|m| stem(m)).collect();
            let piece = Piece {
                id: format!("{}:{dominant}", stems.join("+")),
                label: format!("{dominant} ({})", stems.join(", ")),
                vertices,
                faces,
                materials,
                weapon: is_weapon,
                gun_replaced: false,
                held: hand.is_some(),
                on_body: false,
            };
            let bones = weights.iter().filter(|(_, w)| **w > 0.).map(|(b, _)| b.clone()).collect();
            rows.entry(node).or_default().push(Found { piece, own, bones, own_share, weapon_share, dominant, follow, hand });
        }
    }
    for (node, mut found) in rows {
        // A stable order (largest first) and ids made distinct by a number.
        found.sort_by(|a, b| b.piece.vertices.cmp(&a.piece.vertices).then(a.piece.id.cmp(&b.piece.id)).then(a.own.cmp(&b.own)));
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for f in &mut found {
            let n = seen.entry(f.piece.id.clone()).or_default();
            *n += 1;
            if *n > 1 {
                f.piece.id = format!("{}#{n}", f.piece.id);
                f.piece.label = format!("{} #{n}", f.piece.label);
            }
        }
        out.nodes.insert(nodes[node].0.clone(), found);
    }
    Ok(out)
}

/// Analyze's step: the pieces of the hero model `text` (decompiled sources in
/// `base`), with the follow clause read from the hero's animation graphs in
/// the game archive `pak` (named by the compiled model `compiled`) and the
/// fitted gun's bones applied, and the notes for the report. Never fails but
/// for a cancellation: unreadable graphs leave the follow clause without data
/// and unreadable meshes find no pieces, each with a note.
pub fn analyze(base: &Path, text: &str, pak: Option<&Path>, compiled: Option<&[u8]>, gun_bones: &BTreeSet<String>, cancel: &CancellationToken) -> Result<(Pieces, Vec<String>)> {
    let graph = match (pak, compiled) {
        (Some(pak), Some(compiled)) => match deadlock_vpk::Vpk::open(pak).inspect_err(|_| unread::note()).map_err(crate::vpk_error).and_then(|archive| {
            let graph = graph_bones(&archive, compiled, cancel);
            if archive.unread() > 0 {
                unread::note();
            }
            graph
        }) {
            Ok(graph) => Some(graph),
            Err(CoreError::Cancelled) => return Err(CoreError::Cancelled),
            Err(_) => None,
        },
        _ => None,
    };
    let mut notes = vec![];
    let mut pieces = match find(base, text, graph.as_ref(), cancel) {
        Ok(pieces) => pieces,
        Err(CoreError::Cancelled) => return Err(CoreError::Cancelled),
        Err(e) => {
            notes.push(format!("The hero's own pieces could not be read, so none is kept beside your meshes: {e}"));
            Pieces::default()
        }
    };
    if graph.is_none() && !pieces.is_empty() {
        notes.push(GRAPH_NOT_READ.into());
    }
    mark_fitted_gun(&mut pieces, gun_bones);
    Ok((pieces, notes))
}

/// The hand that holds a piece (rule H): a follow-bone node of the hero's
/// animation graph moves a bone of the piece's region at or above it (not an
/// IK effector), and a two-bone IK node puts the end of a two-bone chain of the
/// body (`Pieces::limb_end`) on a bone of that region. Gives (effector, target).
/// LIMIT: the follow node's target is not checked (the game's data gives no
/// sign that tells a carried bag from a weapon the weapon rule misses), so such
/// a weapon would be held: kept by default, also beside a fitted gun.
fn holding_hand(graph: &GraphBones, pieces: &Pieces, region: &BTreeSet<String>, dominant: &str) -> Option<(String, String)> {
    let carried = graph.follows.iter().any(|(bone, _)| region.contains(bone) && pieces.ancestor_or_self(bone, dominant) && !graph.effectors.contains(bone));
    if !carried {
        return None;
    }
    graph.ik_targets.iter().find(|(effector, target)| region.contains(target) && pieces.limb_end(effector)).cloned()
}

/// Marks the weapon pieces a fitted gun stands in for: those with a bone that
/// is, or is above or below, a bone the user's fitted gun follows (`gun_bones`).
pub fn mark_fitted_gun(pieces: &mut Pieces, gun_bones: &BTreeSet<String>) {
    if gun_bones.is_empty() {
        return;
    }
    let related = |piece_bone: &str| gun_bones.iter().any(|g| pieces.ancestor_or_self(g, piece_bone) || pieces.ancestor_or_self(piece_bone, g));
    let replaced: Vec<(String, usize)> = pieces
        .nodes
        .iter()
        .flat_map(|(node, found)| found.iter().enumerate().filter(|(_, f)| f.piece.weapon && f.bones.iter().any(|b| related(b))).map(move |(i, _)| (node.clone(), i)))
        .collect();
    for (node, i) in replaced {
        if let Some(f) = pieces.nodes.get_mut(&node).and_then(|v| v.get_mut(i)) {
            f.piece.gun_replaced = true;
        }
    }
}

/// Writes the pieces on the analysis' base nodes (detail levels carry none).
pub fn apply(analysis: &mut Analysis, pieces: &Pieces) {
    for mesh in &mut analysis.meshes {
        mesh.pieces = if mesh.lower_lod { vec![] } else { pieces.nodes.get(&mesh.name).map(|f| f.iter().map(|f| f.piece.clone()).collect()).unwrap_or_default() };
    }
}

/// The bones the user's fitted guns follow: the skin of the fitted gun meshes
/// the preparation recorded, read from the replacement model.
pub fn fitted_gun_bones(project: &deadlock_project::Project, dmx: &Dmx) -> BTreeSet<String> {
    let meshes = deadlock_preparation::service::fitted_gun_meshes_of(project);
    if meshes.is_empty() {
        return BTreeSet::new();
    }
    let Ok(weights) = deadlock_skeleton::skinning::bone_weights(dmx) else { return BTreeSet::new() };
    weights.meshes.iter().filter(|(m, _)| meshes.contains(*m)).flat_map(|(_, w)| w.iter().filter(|(_, v)| **v > 0.).map(|(b, _)| b.clone())).collect()
}

/// The pieces a build keeps per base node: the node shows the user's meshes,
/// and the piece is switched on, or has no saved choice and is kept by default.
pub fn kept_ids(analysis: &Analysis, mappings: &deadlock_model::Mappings, choices: &BTreeMap<String, BTreeMap<String, bool>>) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for mesh in analysis.meshes.iter().filter(|m| !m.lower_lod && !m.pieces.is_empty()) {
        if !shows_user_meshes(mappings, &mesh.name) {
            continue;
        }
        let saved = choices.get(&mesh.name);
        let ids: Vec<String> = mesh.pieces.iter().filter(|p| kept(p, saved)).map(|p| p.id.clone()).collect();
        if !ids.is_empty() {
            out.insert(mesh.name.clone(), ids);
        }
    }
    out
}

/// The bones the pieces of `kept_ids` carry skin on that the body skin does not
/// use, per base node, read from the pieces themselves (no analysis report).
pub fn kept_piece_bones(pieces: &Pieces, mappings: &deadlock_model::Mappings, choices: &BTreeMap<String, BTreeMap<String, bool>>) -> BTreeMap<String, BTreeSet<String>> {
    let mut out = BTreeMap::new();
    for (node, found) in &pieces.nodes {
        if !shows_user_meshes(mappings, node) {
            continue;
        }
        let saved = choices.get(node);
        let bones: BTreeSet<String> = found.iter().filter(|f| kept(&f.piece, saved)).flat_map(|f| f.own.iter().cloned()).collect();
        if !bones.is_empty() {
            out.insert(node.clone(), bones);
        }
    }
    out
}
/// Whether a node shows the user's meshes (its pieces can be kept beside them).
fn shows_user_meshes(mappings: &deadlock_model::Mappings, node: &str) -> bool {
    mappings.get(node).is_some_and(|m| m.targets().is_ok_and(|t| !t.is_empty()))
}
/// Whether a build keeps a piece: its saved switch, or else its default.
fn kept(piece: &Piece, saved: Option<&BTreeMap<String, bool>>) -> bool {
    saved.and_then(|s| s.get(&piece.id)).copied().unwrap_or_else(|| piece.kept_by_default())
}

/// Saved piece choices the analysis does not know (node or piece gone).
pub fn unknown_choices(analysis: &Analysis, choices: &BTreeMap<String, BTreeMap<String, bool>>) -> Vec<String> {
    let mut out = vec![];
    for (node, saved) in choices {
        let known: BTreeSet<&str> = analysis.meshes.iter().find(|m| &m.name == node && !m.lower_lod).map(|m| m.pieces.iter().chain(&m.gun_pieces).map(|p| p.id.as_str()).collect()).unwrap_or_default();
        out.extend(saved.keys().filter(|id| !known.contains(id.as_str())).map(|id| format!("{node}: {id}")));
    }
    out
}

/// Leaves out saved piece choices the analysis does not know.
pub fn drop_unknown_choices(analysis: &Analysis, choices: &mut BTreeMap<String, BTreeMap<String, bool>>) {
    for (node, saved) in choices.iter_mut() {
        let known: BTreeSet<&str> = analysis.meshes.iter().find(|m| &m.name == node && !m.lower_lod).map(|m| m.pieces.iter().chain(&m.gun_pieces).map(|p| p.id.as_str()).collect()).unwrap_or_default();
        saved.retain(|id, _| known.contains(id.as_str()));
    }
    choices.retain(|_, saved| !saved.is_empty());
}

// ---------- a part's piece: the one rule for the build and the 3D view ----------

/// The piece of the base node `base` that a connected part of one of that
/// node's meshes (any detail level) belongs to: the piece whose own bones
/// carry most of the part's skin weight. None for body skin and for a part
/// on no piece's bones.
fn piece_of<'a>(found: &'a Pieces, base: &str, part: &Part) -> Option<&'a Found> {
    if part.bones.values().sum::<f64>() <= 0. || share(&part.bones, &|b| found.body_bones.contains(b)) >= BODY_SKIN_SHARE {
        return None;
    }
    found
        .nodes
        .get(base)
        .into_iter()
        .flatten()
        .map(|f| (f, part.bones.iter().filter(|(b, _)| f.own.contains(*b)).map(|(_, w)| w).sum::<f64>()))
        .filter(|(_, w)| *w > 0.)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(f, _)| f)
}

/// One face set's share of a piece on its base node, for drawing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceSet {
    /// The mesh's name in the node's file (several meshes of a file can share one).
    pub mesh: String,
    /// The file's element that is the face set.
    pub element: usize,
    /// The mesh's positions (their indices) the piece's polygons use. A
    /// position of a face set belongs to one connected part, so to one piece.
    pub positions: BTreeSet<usize>,
    /// The triangles of those polygons.
    pub triangles: usize,
}
/// The faces of one piece on its base node: what a build keeps of that node
/// when the piece is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceFaces {
    pub id: String,
    pub sets: Vec<PieceSet>,
}

/// The faces of each of `node`'s pieces in the node's own meshes, in the
/// order of the node's pieces.
fn piece_sets(found: &Pieces, node: &str, meshes: &[Mesh]) -> Vec<PieceFaces> {
    let mut by_piece: BTreeMap<&str, BTreeMap<(usize, usize), PieceSet>> = BTreeMap::new();
    for part in parts_of(0, meshes) {
        let Some(piece) = piece_of(found, node, &part) else { continue };
        let mesh = &meshes[part.mesh];
        let set = &mesh.sets[part.set];
        let entry = by_piece.entry(piece.piece.id.as_str()).or_default().entry((part.mesh, part.set)).or_insert_with(|| PieceSet {
            mesh: mesh.name.clone(),
            element: set.element,
            positions: BTreeSet::new(),
            triangles: 0,
        });
        for &pi in &part.polys {
            entry.positions.extend(set.polys[pi].iter().copied());
            entry.triangles += set.corners[pi].len().saturating_sub(2);
        }
    }
    found
        .nodes
        .get(node)
        .into_iter()
        .flatten()
        .filter_map(|f| by_piece.remove(f.piece.id.as_str()).map(|sets| PieceFaces { id: f.piece.id.clone(), sets: sets.into_values().collect() }))
        .collect()
}

/// For the hero's 3D view: the faces of every piece of the hero model `text`
/// (decompiled sources in `base`), per base render node. The pieces and their
/// ids are the ones `find` gives (the animation graphs only decide which
/// pieces are weapons, not which pieces there are), and each part goes to its
/// piece by the rule the build cuts with (`piece_of`).
pub fn piece_faces(base: &Path, text: &str, cancel: &CancellationToken) -> Result<BTreeMap<String, Vec<PieceFaces>>> {
    let document = Document::parse(text).map_err(|e| CoreError::Integrity(e.to_string()))?;
    let nodes = default_nodes(base, &document, cancel)?;
    let found = find_in(&document, &nodes, None, cancel)?;
    Ok(nodes.iter().filter(|(name, _, _)| found.nodes.contains_key(name)).map(|(name, _, meshes)| (name.clone(), piece_sets(&found, name, meshes))).collect())
}

// ---------- the build ----------

/// What a kept render node draws, for the build and the compiled checks.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KeptMesh {
    /// The kept render node (`<base>_kept` plus the detail level's suffix).
    pub name: String,
    /// The hero's render node it is listed beside.
    pub beside: String,
    /// The DMX file it draws, relative to the content folder.
    pub file: String,
    pub pieces: Vec<String>,
    /// Triangles per game material.
    pub triangles: BTreeMap<String, usize>,
    /// Bones with skin weight on its faces.
    pub bones: BTreeSet<String>,
    #[serde(skip)]
    pub bytes: Vec<u8>,
}

fn kept_name(node: &str) -> String {
    let base = lod_base(node);
    format!("{base}{KEPT_SUFFIX}{}", &node[base.len()..])
}

/// The kept render nodes of a build: for every render node (base and detail
/// levels) that shows the user's meshes and whose base node keeps pieces
/// (`kept`, from `kept_ids`), the hero's own mesh file of that node cut to the
/// faces of those pieces. Detail levels find a piece's faces by its own bones.
pub fn plan(
    original_text: &str,
    sources: &Path,
    hero_root: &str,
    found: &Pieces,
    kept: &BTreeMap<String, Vec<String>>,
    mappings: &deadlock_model::Mappings,
    cancel: &CancellationToken,
) -> Result<Vec<KeptMesh>> {
    if kept.is_empty() {
        return Ok(vec![]);
    }
    let document = Document::parse(original_text).map_err(|e| CoreError::Integrity(e.to_string()))?;
    let names: BTreeSet<String> = document.objects(Some("RenderMeshFile")).iter().filter_map(|n| n.get("name").and_then(|v| v.scalar()).map(str::to_owned)).collect();
    let mut out = vec![];
    for node in document.objects(Some("RenderMeshFile")) {
        let (Some(name), Some(file)) = (node.get("name").and_then(|v| v.scalar()), node.get("filename").and_then(|v| v.scalar())) else { continue };
        let base = lod_base(name);
        let Some(ids) = kept.get(&base) else { continue };
        if !mappings.get(name).is_some_and(|m| m.targets().is_ok_and(|t| !t.is_empty())) {
            continue;
        }
        let pieces: Vec<&Found> = found.nodes.get(&base).map(|f| f.iter().filter(|f| ids.contains(&f.piece.id)).collect()).unwrap_or_default();
        if pieces.is_empty() {
            continue;
        }
        cancel.check()?;
        let dmx = Dmx::load_with_cancel(&safety::inside(sources, file)?, cancel).map_err(deadlock_dmx::DmxError::into_core)?;
        let meshes = read_meshes(&dmx, node.get("import_filter"));
        // Each part goes to the kept piece whose own bones carry most of its weight.
        let mut faces: BTreeMap<usize, Vec<i32>> = BTreeMap::new();
        let mut triangles: BTreeMap<String, usize> = BTreeMap::new();
        let mut bones = BTreeSet::new();
        for part in parts_of(0, &meshes) {
            if !piece_of(found, &base, &part).is_some_and(|f| ids.contains(&f.piece.id)) {
                continue;
            }
            let mesh = &meshes[part.mesh];
            let set = &mesh.sets[part.set];
            let list = faces.entry(set.element).or_default();
            for &pi in &part.polys {
                list.extend(&set.corners[pi]);
                list.push(-1);
                *triangles.entry(set.material.replace('\\', "/")).or_default() += set.corners[pi].len().saturating_sub(2);
                for v in &set.polys[pi] {
                    bones.extend(mesh.skin.get(*v).into_iter().flatten().map(|(b, _)| b.clone()));
                }
            }
        }
        if faces.is_empty() {
            continue;
        }
        // Polygons keep the file's own order within each face set.
        let ordered: BTreeMap<usize, Vec<i32>> = faces.into_iter().map(|(element, list)| (element, in_file_order(&meshes, element, &list))).collect();
        let bytes = dmx.only_faces(&ordered).map_err(deadlock_dmx::DmxError::into_core)?;
        let kept_node = kept_name(name);
        if names.contains(&kept_node) {
            return Err(invalid(format!("The hero already has a render node named {kept_node}, so its own pieces cannot be kept beside {name}.")));
        }
        let file = safety::relative_asset(&format!("{hero_root}/dmx/{}.dmx", kept_node))?;
        out.push(KeptMesh { name: kept_node, beside: name.to_owned(), file, pieces: pieces.iter().map(|f| f.piece.id.clone()).collect(), triangles, bones, bytes });
    }
    Ok(out)
}

/// The kept polygons of one face set in the order the file has them.
fn in_file_order(meshes: &[Mesh], element: usize, kept: &[i32]) -> Vec<i32> {
    let Some(set) = meshes.iter().flat_map(|m| &m.sets).find(|s| s.element == element) else { return kept.to_vec() };
    let mut chosen: BTreeSet<Vec<i32>> = BTreeSet::new();
    let mut poly = vec![];
    for &c in kept {
        if c < 0 {
            chosen.insert(std::mem::take(&mut poly));
        } else {
            poly.push(c);
        }
    }
    let mut out = vec![];
    for corners in &set.corners {
        if chosen.contains(corners) {
            out.extend(corners);
            out.push(-1);
        }
    }
    out
}

/// Writes the kept meshes' files into `content` and lists their render nodes
/// in the patched model source: each one right after the node it is kept
/// beside (after all of that node's parts when the node was split), in every
/// body-group choice and detail-level group that lists that node. The kept
/// node copies the hero's own node (its import filter included) with its
/// name and file changed.
pub fn add_to_model(original_text: &str, patched: &str, content: &Path, kept: &[KeptMesh]) -> Result<String> {
    if kept.is_empty() {
        return Ok(patched.to_owned());
    }
    let map_error = |e: deadlock_resource::Error| CoreError::Integrity(e.to_string());
    let original = Document::parse(original_text).map_err(map_error)?;
    let doc = Document::parse(patched).map_err(map_error)?;
    let originals: BTreeMap<&str, &Node> = original.objects(Some("RenderMeshFile")).into_iter().filter_map(|n| Some((n.get("name")?.scalar()?, n))).collect();
    // A node's representatives in the patched source: itself, or its parts.
    let represents = |name: &str, node: &str| name == node || name.strip_prefix(node).is_some_and(|rest| rest.starts_with("__part"));
    let mut edits: Vec<Edit> = vec![];
    for k in kept {
        safety::atomic_write(&safety::inside(content, &k.file)?, &k.bytes)?;
        let source = originals.get(k.beside.as_str()).ok_or_else(|| invalid(format!("Kept pieces: no render node {}", k.beside)))?;
        let fragment = Document::parse(&original_text[source.start..source.end]).map_err(map_error)?;
        let copy = fragment.apply(&[field_edit(&fragment.root, "name", &k.name).map_err(map_error)?, field_edit(&fragment.root, "filename", &k.file).map_err(map_error)?]).map_err(map_error)?;
        let last = doc
            .objects(Some("RenderMeshFile"))
            .into_iter()
            .filter(|n| n.get("name").and_then(|v| v.scalar()).is_some_and(|n| represents(n, &k.beside)))
            .map(|n| n.end)
            .max()
            .ok_or_else(|| invalid(format!("Kept pieces: {} is not in the model source", k.beside)))?;
        edits.push(Edit { start: last, end: last, replacement: format!(",\n{copy}") });
    }
    for node in doc.objects(None) {
        let Some(fields) = node.object() else { continue };
        let class = node.get("_class").and_then(|v| v.scalar());
        for (key, value) in fields {
            let Some(items) = value.array() else { continue };
            if class == Some("BodyGroupChoice") && key == "meshes" {
                for k in kept {
                    if let Some(last) = items.iter().filter(|i| i.scalar().is_some_and(|n| represents(n, &k.beside))).map(|i| i.end).max() {
                        edits.push(Edit { start: last, end: last, replacement: format!(", {}", serde_json::to_string(&k.name).expect("string")) });
                    }
                }
            } else if key == "mesh_references" {
                for k in kept {
                    let mine = |i: &&Node| i.get("mesh_name").and_then(|v| v.scalar()).is_some_and(|n| represents(n, &k.beside));
                    if let Some(last) = items.iter().filter(mine).map(|i| i.end).max() {
                        edits.push(Edit { start: last, end: last, replacement: format!(",\n{{ mesh_name = {} }}", serde_json::to_string(&k.name).expect("string")) });
                    }
                }
            }
        }
    }
    let out = doc.apply(&edits).map_err(map_error)?;
    let check = Document::parse(out.as_str()).map_err(map_error)?;
    for k in kept {
        if !check.objects(Some("RenderMeshFile")).iter().any(|n| n.get("name").and_then(|v| v.scalar()) == Some(k.name.as_str())) {
            return Err(invalid(format!("Kept pieces: {} was not written", k.name)));
        }
    }
    Ok(out)
}

// ---------- the pieces of a gun node the hero keeps whole ----------

/// Whether a render node is one of the hero's gun nodes: a base node named for a
/// gun or a weapon, or a part of the hero's gun (`MeshInfo::gun_part`). The page's
/// `weaponNode` reads the same names.
pub fn gun_node(mesh: &deadlock_model::MeshInfo) -> bool {
    let name = deadlock_model::canonical(&mesh.name);
    !mesh.lower_lod && (name.contains("gun") || name.contains("weapon") || mesh.gun_part)
}

/// The pieces of each gun node of the hero model `text` (decompiled sources in
/// `base`), by node: the cut of `find` run on the node alone, where the gun's
/// frame stands for the body (its largest connected part, and the parts mostly
/// on the frame's bones). The other parts, joined through bones the frame does
/// not use, are its pieces (a hose, a magazine). Each is kept by default; a
/// switch leaves one out of the node while the node is kept whole ("Keep
/// original"). Weapon and held marks do not apply to them. A piece is marked
/// `on_body` when one of its own bones hangs under a bone of the hero's body
/// skin (`body`: the hero's pieces as `find` gives them), not through a weapon
/// bone: up from the bone, a body bone comes before any weapon bone.
pub fn gun_pieces(base: &Path, text: &str, guns: &BTreeSet<String>, body: &Pieces, cancel: &CancellationToken) -> Result<BTreeMap<String, Pieces>> {
    let document = Document::parse(text).map_err(|e| CoreError::Integrity(e.to_string()))?;
    let bones: Vec<deadlock_preparation::algorithms::Bone> = body.parents.iter().map(|(name, parent)| deadlock_preparation::algorithms::Bone { name: name.clone(), parent: parent.clone(), position: [0.; 3], details: Default::default() }).collect();
    let weapon = deadlock_preparation::weapon::weapon_bones(&bones);
    let hangs_on_body = |bone: &str| {
        let mut at = body.parents.get(bone).cloned().flatten();
        for _ in 0..4096 {
            let Some(p) = at else { return false };
            if weapon.contains(&p) {
                return false;
            }
            if body.body_bones.contains(&p) {
                return true;
            }
            at = body.parents.get(&p).cloned().flatten();
        }
        false
    };
    let mut out = BTreeMap::new();
    for node in nodes_where(base, &document, cancel, &|name| guns.contains(name))? {
        let mut found = find_in(&document, std::slice::from_ref(&node), None, cancel)?;
        for f in found.nodes.values_mut().flatten() {
            f.piece.weapon = false;
            f.piece.held = false;
            f.piece.gun_replaced = false;
            f.piece.on_body = f.own.iter().any(|b| hangs_on_body(b));
            f.follow = None;
            f.hand = None;
        }
        found.graph_read = false;
        if found.nodes.get(&node.0).is_some_and(|f| !f.is_empty()) {
            out.insert(node.0.clone(), found);
        }
    }
    Ok(out)
}

/// Writes the gun pieces on the analysis' base nodes (detail levels carry none).
pub fn apply_gun(analysis: &mut Analysis, guns: &BTreeMap<String, Pieces>) {
    for mesh in &mut analysis.meshes {
        mesh.gun_pieces = if mesh.lower_lod { vec![] } else { guns.get(&mesh.name).and_then(|p| p.nodes.get(&mesh.name)).map(|f| f.iter().map(|f| f.piece.clone()).collect()).unwrap_or_default() };
    }
}

/// Whether a node is kept whole ("Keep original").
fn kept_whole(mappings: &deadlock_model::Mappings, node: &str) -> bool {
    matches!(mappings.get(node), Some(deadlock_project::MeshMapping::One(v)) if v == "@keep")
}

/// The gun pieces a build leaves out, per base gun node kept whole: those
/// switched off (a gun piece is kept unless its switch is off).
pub fn gun_off_ids(analysis: &Analysis, mappings: &deadlock_model::Mappings, choices: &BTreeMap<String, BTreeMap<String, bool>>) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for mesh in analysis.meshes.iter().filter(|m| !m.lower_lod && !m.gun_pieces.is_empty() && kept_whole(mappings, &m.name)) {
        let saved = choices.get(&mesh.name);
        let ids: Vec<String> = mesh.gun_pieces.iter().filter(|p| saved.and_then(|s| s.get(&p.id)) == Some(&false)).map(|p| p.id.clone()).collect();
        if !ids.is_empty() {
            out.insert(mesh.name.clone(), ids);
        }
    }
    out
}

/// The gun nodes a build cuts: for every render node (base and detail levels)
/// kept whole whose base node has pieces switched off (`off`, from
/// `gun_off_ids`), the hero's own mesh file of that node without those
/// pieces' faces, to draw in its place. Detail levels find a piece's faces by
/// its own bones. `name` and `beside` are the node itself.
pub fn plan_gun_cuts(
    original_text: &str,
    sources: &Path,
    hero_root: &str,
    found: &BTreeMap<String, Pieces>,
    off: &BTreeMap<String, Vec<String>>,
    mappings: &deadlock_model::Mappings,
    cancel: &CancellationToken,
) -> Result<Vec<KeptMesh>> {
    if off.is_empty() {
        return Ok(vec![]);
    }
    let document = Document::parse(original_text).map_err(|e| CoreError::Integrity(e.to_string()))?;
    let mut out = vec![];
    for node in document.objects(Some("RenderMeshFile")) {
        let (Some(name), Some(file)) = (node.get("name").and_then(|v| v.scalar()), node.get("filename").and_then(|v| v.scalar())) else { continue };
        let base = lod_base(name);
        let (Some(ids), Some(pieces)) = (off.get(&base), found.get(&base)) else { continue };
        if !kept_whole(mappings, name) {
            continue;
        }
        cancel.check()?;
        let dmx = Dmx::load_with_cancel(&safety::inside(sources, file)?, cancel).map_err(deadlock_dmx::DmxError::into_core)?;
        let meshes = read_meshes(&dmx, node.get("import_filter"));
        let mut removed: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for part in parts_of(0, &meshes) {
            if piece_of(pieces, &base, &part).is_some_and(|f| ids.contains(&f.piece.id)) {
                removed.entry(meshes[part.mesh].sets[part.set].element).or_default().extend(part.polys.iter().copied());
            }
        }
        if removed.is_empty() {
            continue;
        }
        // What the node still draws: triangles per material and the bones of its kept faces.
        let mut triangles: BTreeMap<String, usize> = BTreeMap::new();
        let mut bones = BTreeSet::new();
        for mesh in &meshes {
            for set in &mesh.sets {
                let gone = removed.get(&set.element);
                for (pi, poly) in set.polys.iter().enumerate() {
                    if gone.is_some_and(|g| g.contains(&pi)) {
                        continue;
                    }
                    *triangles.entry(set.material.replace('\\', "/")).or_default() += set.corners[pi].len().saturating_sub(2);
                    for v in poly {
                        bones.extend(mesh.skin.get(*v).into_iter().flatten().map(|(b, _)| b.clone()));
                    }
                }
            }
        }
        let bytes = dmx.only_faces(&crate::own_parts::faces_without(&dmx, &removed)?).map_err(deadlock_dmx::DmxError::into_core)?;
        let file = safety::relative_asset(&format!("{hero_root}/dmx/{name}{GUN_CUT_SUFFIX}.dmx"))?;
        out.push(KeptMesh { name: name.to_owned(), beside: name.to_owned(), file, pieces: ids.clone(), triangles, bones, bytes });
    }
    Ok(out)
}
/// The file of a gun node drawn without some of its pieces (after the node's name).
pub const GUN_CUT_SUFFIX: &str = "_without_pieces";

/// Writes the cut gun nodes' files into `content` and points each node of the
/// patched model source at its file (`plan_gun_cuts`). Nothing to cut: the
/// source as it is.
pub fn cut_kept_guns(patched: &str, content: &Path, cuts: &[KeptMesh]) -> Result<String> {
    if cuts.is_empty() {
        return Ok(patched.to_owned());
    }
    let map_error = |e: deadlock_resource::Error| CoreError::Integrity(e.to_string());
    let doc = Document::parse(patched).map_err(map_error)?;
    let mut edits = vec![];
    for cut in cuts {
        safety::atomic_write(&safety::inside(content, &cut.file)?, &cut.bytes)?;
        let node = doc
            .objects(Some("RenderMeshFile"))
            .into_iter()
            .find(|n| n.get("name").and_then(|v| v.scalar()) == Some(cut.name.as_str()))
            .ok_or_else(|| invalid(format!("Gun pieces: {} is not in the model source", cut.name)))?;
        edits.push(field_edit(node, "filename", &cut.file).map_err(map_error)?);
    }
    doc.apply(&edits).map_err(map_error)
}

// ---------- the compiled model ----------

/// A compiled mesh as the checks see it: triangles per material, the bones it binds.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CompiledMesh {
    pub triangles: BTreeMap<String, usize>,
    pub bones: BTreeSet<String>,
}
fn number(v: &Value) -> Option<i64> {
    match v.kind {
        Kind::I64(n) => Some(n),
        Kind::U64(n) => i64::try_from(n).ok(),
        _ => None,
    }
}
/// A material path as the game names it, for comparing a mesh source with a compiled model.
pub fn material_key(path: &str) -> String {
    let path = casefold(&path.replace('\\', "/"));
    let path = path.strip_suffix("_c").unwrap_or(&path).to_owned();
    if path.ends_with(".vmat") { path } else { format!("{path}.vmat") }
}
/// The named meshes of a compiled model.
pub fn compiled_meshes(raw: &[u8]) -> Result<BTreeMap<String, CompiledMesh>> {
    use deadlock_resource::container;
    let read = |name: &str| container::read_blocks(raw, name).map(|v| v.into_iter().map(|d| d.root).collect::<Vec<_>>()).map_err(|e| invalid(e.to_string()));
    let layout = container::layout(raw).map_err(|e| invalid(e.to_string()))?;
    let ctrl = read("CTRL")?;
    let mdats = read("MDAT")?;
    let ordinals: Vec<usize> = layout.blocks.iter().enumerate().filter(|(_, b)| b.name == "MDAT").map(|(i, _)| i).collect();
    let by_block: BTreeMap<usize, &Value> = ordinals.into_iter().zip(&mdats).collect();
    let entries = ctrl.first().and_then(|c| c.get("embedded_meshes")).and_then(|v| v.array().ok()).unwrap_or_default();
    let mut out = BTreeMap::new();
    for item in entries {
        let Some(name) = item.get("m_Name").or_else(|| item.get("name")).and_then(|v| v.string().ok()) else { continue };
        let Some(block) = item.get("m_nDataBlock").or_else(|| item.get("data_block")).and_then(number).and_then(|b| usize::try_from(b).ok()) else { continue };
        let Some(mesh) = by_block.get(&block) else { continue };
        let mut found = CompiledMesh::default();
        for object in mesh.get("m_sceneObjects").and_then(|v| v.array().ok()).unwrap_or_default() {
            for call in object.get("m_drawCalls").and_then(|v| v.array().ok()).unwrap_or_default() {
                let material = call.get("m_material").and_then(|v| v.string().ok()).unwrap_or_default();
                let indices = call.get("m_nIndexCount").and_then(number).unwrap_or(0);
                *found.triangles.entry(material_key(material)).or_default() += usize::try_from(indices / 3).unwrap_or(0);
            }
        }
        found.bones = mesh
            .get("m_skeleton")
            .and_then(|s| s.get("m_bones"))
            .and_then(|b| b.array().ok())
            .unwrap_or_default()
            .iter()
            .filter_map(|b| b.get("m_boneName").and_then(|n| n.string().ok()).map(str::to_owned))
            .collect();
        out.insert(name.to_owned(), found);
    }
    Ok(out)
}

/// The refusal when a kept mesh is not in the compiled model.
pub const KEPT_MISSING: &str = "The compiled model is missing the hero's own pieces kept beside your meshes";
/// The refusal when a kept mesh does not draw what the hero's own mesh does.
pub const KEPT_CHANGED: &str = "The compiled model draws the hero's own kept pieces differently from the hero's model";

/// Checks that every kept mesh is in the compiled model and draws exactly the
/// hero's faces: the same triangles per game material, bound to a skeleton
/// that holds every bone their skin is on.
pub fn check_kept(compiled: &BTreeMap<String, CompiledMesh>, kept: &[KeptMesh]) -> Result<()> {
    for k in kept {
        let Some(mesh) = compiled.get(&k.name) else {
            return Err(invalid(format!("{KEPT_MISSING}: {}.", k.name)));
        };
        let expected: BTreeMap<String, usize> = k.triangles.iter().fold(BTreeMap::new(), |mut acc, (m, n)| {
            *acc.entry(material_key(m)).or_default() += n;
            acc
        });
        if mesh.triangles != expected {
            let show = |t: &BTreeMap<String, usize>| t.iter().map(|(m, n)| format!("{} {n}", stem(m))).collect::<Vec<_>>().join(", ");
            return Err(invalid(format!("{KEPT_CHANGED}: {} has triangles {} where the hero's model has {}.", k.name, show(&mesh.triangles), show(&expected))));
        }
        if let Some(bone) = k.bones.iter().find(|b| !mesh.bones.contains(*b)) {
            return Err(invalid(format!("{KEPT_CHANGED}: {} is not bound to the bone {bone}.", k.name)));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const HEADER: &str = "<!-- kv3 encoding:text:version{e21c7f3c-8a33-41c5-9977-a76d3a32aa0d} format:modeldoc29:version{3cec427c-1b0e-4d48-a90a-0436f33a6041} -->\n";
    /// The game's package held by another program: no pieces are refused, and the read is counted.
    #[cfg(windows)]
    #[test]
    fn a_package_that_cannot_be_opened_is_counted_as_unread() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let pak = dir.path().join("pak01_dir.vpk");
        std::fs::write(&pak, b"").unwrap();
        let _held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&pak).unwrap();
        let since = unread::Since::now(None);
        analyze(dir.path(), "", Some(&pak), Some(&[]), &BTreeSet::new(), &CancellationToken::new()).unwrap();
        assert_eq!(since.count(None), 1);
    }
    fn found(id: &str, own: &[&str], weapon: bool) -> Found {
        Found {
            piece: Piece { id: id.into(), label: id.into(), vertices: 40, faces: 30, materials: vec!["models/sample/gun.vmat".into()], weapon, gun_replaced: false, held: false, on_body: false },
            own: own.iter().map(|b| (*b).to_owned()).collect(),
            bones: own.iter().map(|b| (*b).to_owned()).collect(),
            own_share: 1.,
            weapon_share: if weapon { 1. } else { 0. },
            dominant: own[0].into(),
            follow: None,
            hand: None,
        }
    }
    fn pieces() -> Pieces {
        let parents = [("root", None), ("pelvis", Some("root")), ("hand_r", Some("pelvis")), ("weapon", Some("hand_r")), ("weapon_slide", Some("weapon")), ("crossbow", Some("pelvis")), ("bag", Some("pelvis"))];
        Pieces {
            nodes: BTreeMap::from([("body".to_owned(), vec![found("gun:weapon_slide", &["weapon_slide"], true), found("crossbow:crossbow", &["crossbow"], true), found("bag:bag", &["bag"], false)])]),
            body_bones: BTreeSet::from(["pelvis".to_owned(), "hand_r".to_owned()]),
            parents: parents.iter().map(|(n, p)| ((*n).to_owned(), p.map(str::to_owned))).collect(),
            graph_read: true,
        }
    }
    fn analysis(pieces: &Pieces) -> Analysis {
        let text = format!("{HEADER}{{ rootNode = {{ _class = \"RootNode\" children = [ {{ _class = \"RenderMeshFile\" name = \"body\" filename = \"a.dmx\" }}, {{ _class = \"RenderMeshFile\" name = \"body_lod1\" filename = \"b.dmx\" }}, {{ _class = \"RenderMeshFile\" name = \"head\" filename = \"c.dmx\" }} ] }} }}");
        let mut analysis = deadlock_model::analyze(&text).unwrap();
        apply(&mut analysis, pieces);
        analysis
    }
    fn replaced(nodes: &[&str]) -> deadlock_model::Mappings {
        nodes.iter().map(|n| ((*n).to_owned(), deadlock_project::MeshMapping::One("Character".into()))).collect()
    }
    /// Adds a strip of `triangles` triangles from `x` along the x axis, skinned to `bone`, to the
    /// face set `set` of `mesh`; gives the positions it added.
    fn add_strip(mesh: &mut Mesh, set: usize, x: f64, triangles: usize, bone: &str) -> BTreeSet<usize> {
        let first = mesh.positions.len();
        for i in 0..triangles + 2 {
            mesh.positions.push([x + (i / 2) as f64, (i % 2) as f64, 0.]);
            mesh.skin.push(vec![(bone.to_owned(), 1.)]);
        }
        for i in first..first + triangles {
            mesh.sets[set].corners.push(vec![i as i32, i as i32 + 1, i as i32 + 2]);
            mesh.sets[set].polys.push(vec![i, i + 1, i + 2]);
        }
        (first..first + triangles + 2).collect()
    }
    #[test]
    fn a_piece_s_faces_are_the_parts_on_its_own_bones() {
        let set = |element| FaceSet { element, material: "models/sample/gun.vmat".into(), polys: vec![], corners: vec![] };
        let mut mesh = Mesh { name: "body_mesh".into(), positions: vec![], skin: vec![], sets: vec![set(1), set(2)] };
        let body = add_strip(&mut mesh, 0, 0., 40, "pelvis");
        let gun = add_strip(&mut mesh, 0, 100., 6, "weapon_slide");
        let bag = add_strip(&mut mesh, 0, 200., 4, "bag");
        let crossbow = add_strip(&mut mesh, 1, 300., 5, "crossbow");
        let faces = piece_sets(&pieces(), "body", &[mesh]);
        let one = |id: &str, element, positions: &BTreeSet<usize>, triangles| PieceFaces { id: id.into(), sets: vec![PieceSet { mesh: "body_mesh".into(), element, positions: positions.clone(), triangles }] };
        // In the order of the node's pieces, each with the positions and triangles of its own strip.
        assert_eq!(faces, vec![one("gun:weapon_slide", 1, &gun, 6), one("crossbow:crossbow", 2, &crossbow, 5), one("bag:bag", 1, &bag, 4)]);
        assert!(faces.iter().flat_map(|f| &f.sets).all(|s| s.positions.is_disjoint(&body)), "body skin is in no piece");
        assert!(piece_sets(&pieces(), "head", &[]).is_empty(), "a node without pieces");
    }
    #[test]
    fn weapons_are_kept_by_default_and_a_saved_switch_wins() {
        let pieces = pieces();
        let analysis = analysis(&pieces);
        assert_eq!(analysis.meshes[0].pieces.len(), 3);
        assert!(analysis.meshes[1].pieces.is_empty(), "detail levels carry no pieces");
        let none = BTreeMap::new();
        assert_eq!(kept_ids(&analysis, &replaced(&["body"]), &none), BTreeMap::from([("body".to_owned(), vec!["gun:weapon_slide".to_owned(), "crossbow:crossbow".to_owned()])]));
        // A node that keeps the hero's own geometry (or is switched off) keeps no pieces beside it.
        let mut kept_original = replaced(&[]);
        kept_original.insert("body".into(), deadlock_project::MeshMapping::One("@keep".into()));
        assert!(kept_ids(&analysis, &kept_original, &none).is_empty());
        let choices = BTreeMap::from([("body".to_owned(), BTreeMap::from([("crossbow:crossbow".to_owned(), false), ("bag:bag".to_owned(), true)]))]);
        assert_eq!(kept_ids(&analysis, &replaced(&["body"]), &choices)["body"], vec!["gun:weapon_slide".to_owned(), "bag:bag".to_owned()]);
    }
    #[test]
    fn the_kept_pieces_name_their_own_bones_per_node() {
        let pieces = pieces();
        let none = BTreeMap::new();
        let bones = |b: &[&str]| b.iter().map(|b| (*b).to_owned()).collect::<BTreeSet<_>>();
        assert_eq!(kept_piece_bones(&pieces, &replaced(&["body"]), &none), BTreeMap::from([("body".to_owned(), bones(&["weapon_slide", "crossbow"]))]));
        let choices = BTreeMap::from([("body".to_owned(), BTreeMap::from([("crossbow:crossbow".to_owned(), false), ("bag:bag".to_owned(), true)]))]);
        assert_eq!(kept_piece_bones(&pieces, &replaced(&["body"]), &choices)["body"], bones(&["weapon_slide", "bag"]));
        // A node that keeps the hero's own geometry, or has no row, keeps no pieces beside it.
        assert!(kept_piece_bones(&pieces, &replaced(&[]), &none).is_empty());
    }
    #[test]
    fn a_fitted_gun_on_the_same_bones_switches_the_built_in_gun_off_by_default() {
        let mut gun = pieces();
        mark_fitted_gun(&mut gun, &BTreeSet::from(["weapon".to_owned()]));
        let flags: Vec<(&str, bool)> = gun.nodes["body"].iter().map(|f| (f.piece.id.as_str(), f.piece.gun_replaced)).collect();
        // The crossbow an ability shows is on bones of its own; the bag is not a weapon.
        assert_eq!(flags, vec![("gun:weapon_slide", true), ("crossbow:crossbow", false), ("bag:bag", false)]);
        let analysis = analysis(&gun);
        assert_eq!(kept_ids(&analysis, &replaced(&["body"]), &BTreeMap::new())["body"], vec!["crossbow:crossbow".to_owned()]);
        // No fitted gun changes nothing.
        let mut plain = pieces();
        mark_fitted_gun(&mut plain, &BTreeSet::new());
        assert!(plain.nodes["body"].iter().all(|f| !f.piece.gun_replaced));
    }
    #[test]
    fn choices_for_pieces_the_model_no_longer_has_are_noted_and_dropped() {
        let analysis = analysis(&pieces());
        let mut choices = BTreeMap::from([
            ("body".to_owned(), BTreeMap::from([("gun:weapon_slide".to_owned(), false), ("old:gone".to_owned(), true)])),
            ("cape".to_owned(), BTreeMap::from([("cape:cape".to_owned(), true)])),
        ]);
        assert_eq!(unknown_choices(&analysis, &choices), vec!["body: old:gone".to_owned(), "cape: cape:cape".to_owned()]);
        drop_unknown_choices(&analysis, &mut choices);
        assert_eq!(choices, BTreeMap::from([("body".to_owned(), BTreeMap::from([("gun:weapon_slide".to_owned(), false)]))]));
    }
    #[test]
    fn the_graphs_name_follow_nodes_and_effectors() {
        let s = |v: &str| Value::new(Kind::String(v.into()));
        let o = |rows: Vec<(&str, Value)>| Value::new(Kind::Object(rows.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()));
        let graph = o(vec![("m_nodes", Value::new(Kind::Array(vec![
            o(vec![("m_bone", s("crossbow")), ("m_followTargetBone", s("crossbow_follow"))]),
            o(vec![("m_effectorBoneID", s("weapon_hand")), ("m_bone", s("hand_r"))]),
        ])))]);
        let mut out = GraphBones::default();
        graph_bones_of(&graph, None, &mut out);
        assert_eq!(out.follows, BTreeSet::from([("crossbow".to_owned(), "crossbow_follow".to_owned())]));
        assert_eq!(out.effectors, BTreeSet::from(["weapon_hand".to_owned()]));
    }
    #[test]
    fn the_graphs_name_the_bone_a_two_bone_ik_node_puts_a_hand_on() {
        let s = |v: &str| Value::new(Kind::String(v.into()));
        let i = |v: i64| Value::new(Kind::I64(v));
        let b = |v: bool| Value::new(Kind::Bool(v));
        let o = |rows: Vec<(&str, Value)>| Value::new(Kind::Object(rows.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()));
        let target = |idx: i64, bone: &str, is_bone: bool| o(vec![("_class", s("CNmConstTargetNode::CDefinition")), ("m_nNodeIdx", i(idx)), ("m_value", o(vec![("m_boneID", s(bone)), ("m_bIsBoneTarget", b(is_bone))]))]);
        let graph = o(vec![("m_nodes", Value::new(Kind::Array(vec![
            o(vec![("_class", s("CNmTwoBoneIKNode::CDefinition")), ("m_nNodeIdx", i(3)), ("m_effectorBoneID", s("hand_r")), ("m_nEffectorTargetNodeIdx", i(7))]),
            o(vec![("_class", s("CNmTwoBoneIKNode::CDefinition")), ("m_nNodeIdx", i(4)), ("m_effectorBoneID", s("hand_l")), ("m_nEffectorTargetNodeIdx", i(8))]),
            target(7, "grip", true),
            // A target that is a place, not a bone, holds nothing.
            target(8, "ignored", false),
        ])))]);
        let mut out = GraphBones::default();
        read_graph(&graph, &mut out);
        assert_eq!(out.ik_targets, BTreeSet::from([("hand_r".to_owned(), "grip".to_owned())]));
        assert_eq!(out.effectors, BTreeSet::from(["hand_r".to_owned(), "hand_l".to_owned()]));
    }
    /// A bag on bones of its own: `bag_root` (moved by a follow node) above `bag` and
    /// `grip`, the bone the right hand's IK node reaches for. The hand ends the body's
    /// two-bone chain `pelvis > forearm_r > hand_r`.
    fn held_graph() -> (Pieces, GraphBones, BTreeSet<String>) {
        let mut pieces = pieces();
        for (bone, parent) in [("bag_root", "root"), ("bag", "bag_root"), ("grip", "bag_root"), ("forearm_r", "pelvis"), ("hand_r", "forearm_r")] {
            pieces.parents.insert(bone.into(), Some(parent.into()));
        }
        pieces.body_bones.insert("forearm_r".into());
        let graph = GraphBones {
            follows: BTreeSet::from([("bag_root".to_owned(), "hand_target".to_owned())]),
            effectors: BTreeSet::from(["hand_r".to_owned()]),
            ik_targets: BTreeSet::from([("hand_r".to_owned(), "grip".to_owned())]),
        };
        let region = BTreeSet::from(["bag_root".to_owned(), "bag".to_owned(), "grip".to_owned()]);
        (pieces, graph, region)
    }
    #[test]
    fn a_piece_a_hand_reaches_for_while_the_graph_moves_it_is_held() {
        let (pieces, graph, region) = held_graph();
        assert_eq!(holding_hand(&graph, &pieces, &region, "bag"), Some(("hand_r".to_owned(), "grip".to_owned())));
        // Without the follow node the hand only reaches for a place.
        let mut still = graph.clone();
        still.follows.clear();
        assert_eq!(holding_hand(&still, &pieces, &region, "bag"), None);
        // A follow node below the piece's own bone does not carry it.
        let mut below = graph.clone();
        below.follows = BTreeSet::from([("grip".to_owned(), "hand_target".to_owned())]);
        assert_eq!(holding_hand(&below, &pieces, &region, "bag"), None);
        // A followed bone that is itself an IK effector is a limb, not a carried piece.
        let mut limb = graph.clone();
        limb.effectors.insert("bag_root".into());
        assert_eq!(holding_hand(&limb, &pieces, &region, "bag"), None);
        // The hand reaches for a bone outside the piece.
        let mut elsewhere = graph.clone();
        elsewhere.ik_targets = BTreeSet::from([("hand_r".to_owned(), "weapon".to_owned())]);
        assert_eq!(holding_hand(&elsewhere, &pieces, &region, "bag"), None);
        // A hand without skin of its own (its fingers are pieces) on a forearm of the body.
        let mut bare = pieces.clone();
        for (bone, parent) in [("forearm_l", "pelvis"), ("wrist_l", "forearm_l"), ("finger_l", "wrist_l")] {
            bare.parents.insert(bone.into(), Some(parent.into()));
        }
        bare.body_bones.insert("forearm_l".into());
        let mut left = graph.clone();
        left.ik_targets = BTreeSet::from([("wrist_l".to_owned(), "grip".to_owned())]);
        assert_eq!(holding_hand(&left, &bare, &region, "bag"), Some(("wrist_l".to_owned(), "grip".to_owned())));
        // The joints above the effector carry no body skin.
        let mut tool = graph.clone();
        tool.ik_targets = BTreeSet::from([("weapon_slide".to_owned(), "grip".to_owned())]);
        assert_eq!(holding_hand(&tool, &pieces, &region, "bag"), None);
        // A body bone right under the skeleton's root ends no two-bone chain of the body.
        let mut short = pieces.clone();
        short.parents.insert("hand_r".into(), Some("pelvis".into()));
        assert_eq!(holding_hand(&graph, &short, &region, "bag"), None);
    }
    #[test]
    fn find_marks_a_carried_piece_the_hand_reaches_for_as_held_and_nothing_else() {
        let bone = |name: &str, children: &str| format!("{{ _class = \"Bone\" name = \"{name}\" children = [ {children} ] }}");
        let arm = bone("pelvis", &bone("arm_upper_r", &bone("arm_lower_r", &bone("hand_r", ""))));
        let bag = bone("bag_root", &format!("{}, {}", bone("bag", ""), bone("bag_grip", "")));
        let weapon = bone("weapon", &format!("{}, {}", bone("weapon_blade", ""), bone("weapon_grip", "")));
        let satchel = bone("satchel_root", &format!("{}, {}", bone("satchel", ""), bone("satchel_grip", "")));
        let skeleton = bone("root", &[arm, bag, weapon, satchel].join(", "));
        let text = format!("{HEADER}{{ rootNode = {{ _class = \"RootNode\" children = [ {{ _class = \"Skeleton\" children = [ {skeleton} ] }} ] }} }}");
        let document = Document::parse(&text).unwrap();
        let mut mesh = Mesh { name: "body_mesh".into(), positions: vec![], skin: vec![], sets: vec![FaceSet { element: 1, material: "models/sample/body.vmat".into(), polys: vec![], corners: vec![] }] };
        // The body, skinned to the pelvis and the arm; the hand has no skin of its own.
        for at in add_strip(&mut mesh, 0, 0., 80, "pelvis") {
            mesh.skin[at] = vec![("pelvis".into(), 0.4), ("arm_upper_r".into(), 0.3), ("arm_lower_r".into(), 0.3)];
        }
        add_strip(&mut mesh, 0, 200., 30, "bag");
        add_strip(&mut mesh, 0, 300., 30, "weapon_blade");
        // Below the share of its own bones a piece needs (60 % here).
        for at in add_strip(&mut mesh, 0, 400., 30, "satchel") {
            mesh.skin[at] = vec![("satchel".into(), 0.6), ("arm_lower_r".into(), 0.4)];
        }
        // The graph carries all three pieces and puts the right hand on each of them.
        let graph = GraphBones {
            follows: ["bag_root", "weapon", "satchel_root"].iter().map(|b| ((*b).to_owned(), "hand_slot".to_owned())).collect(),
            effectors: BTreeSet::from(["hand_r".to_owned()]),
            ik_targets: ["bag_grip", "weapon_grip", "satchel_grip"].iter().map(|t| ("hand_r".to_owned(), (*t).to_owned())).collect(),
        };
        let found = find_in(&document, &[("body".into(), "body.dmx".into(), vec![mesh])], Some(&graph), &CancellationToken::new()).unwrap();
        let flags: BTreeMap<&str, (bool, bool)> = found.nodes["body"].iter().map(|f| (f.dominant.as_str(), (f.piece.weapon, f.piece.held))).collect();
        assert_eq!(flags, BTreeMap::from([("bag", (false, true)), ("weapon_blade", (true, false)), ("satchel", (false, false))]));
        assert_eq!(found.nodes["body"].iter().find(|f| f.dominant == "bag").unwrap().hand, Some(("hand_r".to_owned(), "bag_grip".to_owned())));
    }
    #[test]
    fn a_held_piece_is_kept_by_default_with_or_without_a_fitted_gun_and_a_saved_switch_wins() {
        let mut held = pieces();
        held.nodes.get_mut("body").unwrap()[2].piece.held = true;
        let kept = |pieces: &Pieces, choices: &BTreeMap<String, BTreeMap<String, bool>>| kept_ids(&analysis(pieces), &replaced(&["body"]), choices)["body"].clone();
        assert_eq!(kept(&held, &BTreeMap::new()), vec!["gun:weapon_slide".to_owned(), "crossbow:crossbow".to_owned(), "bag:bag".to_owned()]);
        // A fitted gun on the bag's own bone stands in for the built-in gun only.
        mark_fitted_gun(&mut held, &BTreeSet::from(["weapon".to_owned(), "bag".to_owned()]));
        assert!(!held.nodes["body"][2].piece.gun_replaced);
        assert_eq!(kept(&held, &BTreeMap::new()), vec!["crossbow:crossbow".to_owned(), "bag:bag".to_owned()]);
        // A project that saved the bag off keeps it off.
        let off = BTreeMap::from([("body".to_owned(), BTreeMap::from([("bag:bag".to_owned(), false)]))]);
        assert_eq!(kept(&held, &off), vec!["crossbow:crossbow".to_owned()]);
        // An analysis written before the flag reads as not held.
        let old: Piece = serde_json::from_str(r#"{"id":"bag:bag","label":"bag","vertices":40,"faces":30,"materials":[]}"#).unwrap();
        assert!(!old.held && !old.kept_by_default());
        assert!(!serde_json::to_string(&old).unwrap().contains("held"), "the flag is written only when set");
    }
    #[test]
    fn kept_meshes_are_listed_after_their_node_its_parts_and_in_every_group() {
        let original = format!("{HEADER}{{ rootNode = {{ _class = \"RootNode\" children = [
            {{ _class = \"RenderMeshList\" children = [
                {{ _class = \"RenderMeshFile\" name = \"body\" filename = \"models/sample/body.dmx\" import_filter = {{ exclude_by_default = true exception_list = [ \"body_mesh\" ] }} }},
                {{ _class = \"RenderMeshFile\" name = \"body_lod1\" filename = \"models/sample/body_lod1.dmx\" }},
                {{ _class = \"RenderMeshFile\" name = \"head\" filename = \"models/sample/head.dmx\" }},
            ] }},
            {{ _class = \"BodyGroupList\" children = [ {{ _class = \"BodyGroup\" name = \"default\" children = [ {{ _class = \"BodyGroupChoice\" name = \"all\" meshes = [ \"body\", \"body_lod1\", \"head\" ] }} ] }} ] }},
            {{ _class = \"LODGroupList\" children = [
                {{ _class = \"LODGroup\" switch_threshold = 0.0 mesh_references = [ {{ mesh_name = \"body\" }}, {{ mesh_name = \"head\" }} ] }},
                {{ _class = \"LODGroup\" switch_threshold = 10.0 mesh_references = [ {{ mesh_name = \"body_lod1\" }} ] }},
            ] }},
        ] }} }}");
        // The body shows two meshes, so the rewrite made it two parts.
        let patched = original
            .replace("name = \"body\" filename", "name = \"body__part01\" filename")
            .replace("\"body\", \"body_lod1\"", "\"body__part01\", \"body__part02\", \"body_lod1\"")
            .replace("{ mesh_name = \"body\" }", "{ mesh_name = \"body__part01\" }, { mesh_name = \"body__part02\" }")
            .replace("{ _class = \"RenderMeshFile\" name = \"body_lod1\"", "{ _class = \"RenderMeshFile\" name = \"body__part02\" filename = \"models/sample/x.dmx\" },\n{ _class = \"RenderMeshFile\" name = \"body_lod1\"");
        let dir = tempfile::tempdir().unwrap();
        let kept = |name: &str, beside: &str| KeptMesh { name: name.into(), beside: beside.into(), file: format!("models/sample/dmx/{name}.dmx"), pieces: vec!["gun:weapon".into()], triangles: BTreeMap::new(), bones: BTreeSet::new(), bytes: b"cut".to_vec() };
        let out = add_to_model(&original, &patched, dir.path(), &[kept("body_kept", "body"), kept("body_kept_lod1", "body_lod1")]).unwrap();
        let doc = Document::parse(out.as_str()).unwrap();
        let names: Vec<&str> = doc.objects(Some("RenderMeshFile")).iter().filter_map(|n| n.get("name")?.scalar()).collect();
        assert_eq!(names, ["body__part01", "body__part02", "body_kept", "body_lod1", "body_kept_lod1", "head"]);
        let copy = doc.objects(Some("RenderMeshFile")).into_iter().find(|n| n.get("name").and_then(|v| v.scalar()) == Some("body_kept")).unwrap();
        assert_eq!(copy.get("filename").and_then(|v| v.scalar()), Some("models/sample/dmx/body_kept.dmx"));
        assert!(copy.get("import_filter").is_some(), "the hero's own import filter stays");
        let choice: Vec<&str> = doc.objects(Some("BodyGroupChoice"))[0].get("meshes").unwrap().array().unwrap().iter().filter_map(|n| n.scalar()).collect();
        assert_eq!(choice, ["body__part01", "body__part02", "body_kept", "body_lod1", "body_kept_lod1", "head"]);
        let levels: Vec<Vec<&str>> = doc.objects(Some("LODGroup")).iter().map(|g| g.get("mesh_references").unwrap().array().unwrap().iter().filter_map(|r| r.get("mesh_name")?.scalar()).collect()).collect();
        assert_eq!(levels, vec![vec!["body__part01", "body__part02", "body_kept", "head"], vec!["body_lod1", "body_kept_lod1"]]);
        assert_eq!(std::fs::read(dir.path().join("models/sample/dmx/body_kept.dmx")).unwrap(), b"cut");
        // Nothing kept: the source is unchanged.
        assert_eq!(add_to_model(&original, &patched, dir.path(), &[]).unwrap(), patched);
    }
    #[test]
    fn kept_nodes_take_the_detail_level_suffix_after_the_word() {
        assert_eq!(kept_name("priest"), "priest_kept");
        assert_eq!(kept_name("priest_lod2"), "priest_kept_lod2");
        assert_eq!(lod_base(&kept_name("body_lod1")), "body_kept");
    }
    /// A gun node's mesh file: the frame, a strip of 60 triangles on `weapon`; a hose of its
    /// own material apart from it, 30 triangles on `weapon_hose`; a trigger too small for a row.
    fn gun_file(dir: &Path) -> String {
        use deadlock_skeleton::export::{export_bytes, PreparedFace, PreparedMesh, PreparedReport};
        let mut mesh = PreparedMesh { name: "gun_mesh".into(), positions: vec![], normals: vec![], uvs: vec![vec![]], colors: vec![], tangents: vec![], weights: vec![], faces: vec![], extra: BTreeMap::new() };
        for (x, triangles, material, bone) in [(0., 60, "gun", "weapon"), (100., 30, "hose", "weapon_hose"), (200., 2, "gun", "weapon_trigger")] {
            let first = mesh.positions.len();
            for i in 0..triangles + 2 {
                mesh.positions.push([x + (i / 2) as f64, (i % 2) as f64, 0.]);
                mesh.weights.push(vec![(bone.to_owned(), 1.)]);
            }
            for t in 0..triangles {
                let corner = mesh.normals.len();
                for _ in 0..3 {
                    mesh.normals.push([0., 0., 1.]);
                    mesh.uvs[0].push([0., 0.]);
                }
                mesh.faces.push(PreparedFace { vertices: vec![first + t, first + t + 1, first + t + 2], corners: (corner..corner + 3).collect(), material: format!("models/sample/{material}.vmat") });
            }
        }
        let names = ["root", "weapon", "weapon_hose", "weapon_trigger"];
        let skeleton = deadlock_skeleton::Skeleton { names: names.iter().map(|n| (*n).to_owned()).collect(), parents: vec![-1, 0, 1, 1], positions: vec![[0.; 3]; 4], rotations: vec![[0., 0., 0., 1.]; 4], scales: vec![1.; 4], flags: vec![] };
        let bytes = export_bytes(&PreparedReport { meshes: vec![mesh], extra: BTreeMap::new() }, &skeleton).unwrap().0;
        std::fs::create_dir_all(dir.join("models/sample")).unwrap();
        std::fs::write(dir.join("models/sample/gun.dmx"), bytes).unwrap();
        format!("{HEADER}{{ rootNode = {{ _class = \"RootNode\" children = [ {{ _class = \"RenderMeshList\" children = [
            {{ _class = \"RenderMeshFile\" name = \"gun\" filename = \"models/sample/gun.dmx\" }},
            {{ _class = \"RenderMeshFile\" name = \"gun_lod1\" filename = \"models/sample/gun.dmx\" }},
            {{ _class = \"RenderMeshFile\" name = \"body\" filename = \"models/sample/body.dmx\" }},
        ] }} ] }} }}")
    }
    #[test]
    fn a_gun_node_kept_whole_leaves_out_only_the_pieces_switched_off() {
        let dir = tempfile::tempdir().unwrap();
        let text = gun_file(dir.path());
        let cancel = CancellationToken::new();
        let mut analysis = deadlock_model::analyze(&text).unwrap();
        let guns: BTreeSet<String> = analysis.meshes.iter().filter(|m| gun_node(m)).map(|m| m.name.clone()).collect();
        assert_eq!(guns, BTreeSet::from(["gun".to_owned()]), "a gun node by its name; detail levels follow it");
        // The frame gets no row; the hose is the one piece, kept by default; the trigger is too small.
        // The hose's bone hangs under the spine, a bone of the body skin, not under the gun.
        let body = Pieces { body_bones: BTreeSet::from(["spine".to_owned()]), parents: [("root", None), ("spine", Some("root")), ("weapon", Some("root")), ("weapon_hose", Some("spine"))].iter().map(|(n, p)| ((*n).to_owned(), p.map(str::to_owned))).collect(), ..Pieces::default() };
        let found = gun_pieces(dir.path(), &text, &guns, &body, &cancel).unwrap();
        apply_gun(&mut analysis, &found);
        let rows: Vec<(&str, usize)> = analysis.meshes[0].gun_pieces.iter().map(|p| (p.id.as_str(), p.faces)).collect();
        assert_eq!(rows, [("hose:weapon_hose", 30)]);
        assert!(!analysis.meshes[0].gun_pieces[0].weapon && analysis.meshes[0].pieces.is_empty(), "no piece of the body's rule");
        assert!(analysis.meshes[0].gun_pieces[0].on_body, "it hangs on the body");
        let under_gun = Pieces { parents: [("weapon_hose", Some("weapon")), ("weapon", Some("spine"))].iter().map(|(n, p)| ((*n).to_owned(), p.map(str::to_owned))).collect(), ..body.clone() };
        assert!(!gun_pieces(dir.path(), &text, &guns, &under_gun, &cancel).unwrap()["gun"].nodes["gun"][0].piece.on_body, "through the gun it does not");
        assert!(analysis.meshes[1].gun_pieces.is_empty(), "detail levels carry none");
        let keep = |nodes: &[&str]| -> deadlock_model::Mappings { nodes.iter().map(|n| ((*n).to_owned(), deadlock_project::MeshMapping::One("@keep".into()))).collect() };
        let off = BTreeMap::from([("gun".to_owned(), BTreeMap::from([("hose:weapon_hose".to_owned(), false)]))]);
        // Nothing switched off, or the gun showing your meshes: nothing is cut.
        assert!(gun_off_ids(&analysis, &keep(&["gun", "gun_lod1"]), &BTreeMap::new()).is_empty());
        assert!(gun_off_ids(&analysis, &replaced(&["gun", "gun_lod1"]), &off).is_empty());
        assert!(kept_ids(&analysis, &replaced(&["gun", "gun_lod1"]), &BTreeMap::new()).is_empty(), "a gun piece is never kept beside your meshes");
        // The hose switched off: both levels of the gun drop its faces and keep the frame's.
        let ids = gun_off_ids(&analysis, &keep(&["gun", "gun_lod1"]), &off);
        assert_eq!(ids, BTreeMap::from([("gun".to_owned(), vec!["hose:weapon_hose".to_owned()])]));
        let cuts = plan_gun_cuts(&text, dir.path(), "models/sample", &found, &ids, &keep(&["gun", "gun_lod1"]), &cancel).unwrap();
        assert_eq!(cuts.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["gun", "gun_lod1"]);
        assert_eq!(cuts[0].triangles, BTreeMap::from([("models/sample/gun.vmat".to_owned(), 62)]));
        assert!(!cuts[0].bones.contains("weapon_hose"));
        let cut = Dmx::parse(cuts[0].bytes.clone()).unwrap();
        assert_eq!(cut.geometry_counts().unwrap().source_triangles, 62);
        assert_eq!(cuts[1].file, "models/sample/dmx/gun_lod1_without_pieces.dmx");
        // A detail level shown by your meshes is not cut.
        let mut lod_mapped = keep(&["gun"]);
        lod_mapped.extend(replaced(&["gun_lod1"]));
        assert_eq!(plan_gun_cuts(&text, dir.path(), "models/sample", &found, &ids, &lod_mapped, &cancel).unwrap().len(), 1);
        // The model source points each cut node at its file; nothing else changes.
        let content = tempfile::tempdir().unwrap();
        let out = cut_kept_guns(&text, content.path(), &cuts).unwrap();
        let doc = Document::parse(out.as_str()).unwrap();
        let files: Vec<(&str, &str)> = doc.objects(Some("RenderMeshFile")).iter().filter_map(|n| Some((n.get("name")?.scalar()?, n.get("filename")?.scalar()?))).collect();
        assert_eq!(files, [("gun", "models/sample/dmx/gun_without_pieces.dmx"), ("gun_lod1", "models/sample/dmx/gun_lod1_without_pieces.dmx"), ("body", "models/sample/body.dmx")]);
        assert_eq!(std::fs::read(content.path().join("models/sample/dmx/gun_without_pieces.dmx")).unwrap(), cuts[0].bytes);
        assert_eq!(cut_kept_guns(&text, content.path(), &[]).unwrap(), text, "nothing cut: the source as it is");
        // A saved switch for a gun piece is a known choice.
        assert!(unknown_choices(&analysis, &off).is_empty());
        let mut saved = off.clone();
        drop_unknown_choices(&analysis, &mut saved);
        assert_eq!(saved, off);
    }
}
