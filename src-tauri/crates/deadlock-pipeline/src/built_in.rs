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
//! A build keeps the pieces that are on as an extra render mesh beside the
//! user's on that node, in every detail level that shows the user's meshes:
//! the hero's own geometry with only those faces, skinned to the hero's bones
//! as the game has it, drawing the game's own materials by reference.
use crate::carried::{body_groups, filter_keeps};
use crate::invalid;
use deadlock_core::{safety, text::casefold, CancellationToken, CoreError, Result};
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
const WELD: f64 = 1000.;
/// The note when the hero's animation graphs could not be read.
pub const GRAPH_NOT_READ: &str = "The hero's animation graphs could not be read, so only the weapon bones decide which of its own pieces are weapons.";
/// The note for saved piece choices this analysis no longer finds.
pub const UNKNOWN_PIECES: &str = "Saved choices for pieces this hero's model no longer has were left out";

// ---------- reading the hero's meshes ----------

/// One face set of a mesh: its material and its polygons, as position indices
/// (for joining and weights) and as the file's corner indices (for the cut).
struct FaceSet {
    element: usize,
    material: String,
    polys: Vec<Vec<usize>>,
    corners: Vec<Vec<i32>>,
}
struct Mesh {
    positions: Vec<[f64; 3]>,
    /// Per position: (bone, weight) with weight above 0.
    skin: Vec<Vec<(String, f64)>>,
    sets: Vec<FaceSet>,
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
fn read_meshes(dmx: &Dmx, filter: Option<&Node>) -> Vec<Mesh> {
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
        out.push(Mesh { positions, skin, sets });
    }
    out
}

fn root_of(parent: &mut [usize], x: usize) -> usize {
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
fn join(parent: &mut [usize], a: usize, b: usize) {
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
        graph_bones_of(&value, None, &mut out);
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

fn stem(material: &str) -> String {
    let path = material.replace('\\', "/");
    let name = path.rsplit('/').next().unwrap_or(&path);
    name.strip_suffix(".vmat").unwrap_or(name).to_owned()
}

/// The default-shown base render nodes of a hero model with their meshes:
/// nodes no body group shows only by a later choice.
fn default_nodes(base: &Path, document: &Document, cancel: &CancellationToken) -> Result<Vec<(String, String, Vec<Mesh>)>> {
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
        if lod_base(name) != name || (grouped.contains(name) && !first.contains(name)) {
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
    let parents: BTreeMap<String, Option<String>> = deadlock_model::bone_hierarchy(&document)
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
            };
            let bones = weights.iter().filter(|(_, w)| **w > 0.).map(|(b, _)| b.clone()).collect();
            rows.entry(node).or_default().push(Found { piece, own, bones, own_share, weapon_share, dominant, follow });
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
        (Some(pak), Some(compiled)) => match deadlock_vpk::Vpk::open(pak).map_err(crate::vpk_error).and_then(|archive| graph_bones(&archive, compiled, cancel)) {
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
        if !mappings.get(&mesh.name).is_some_and(|m| m.targets().is_ok_and(|t| !t.is_empty())) {
            continue;
        }
        let saved = choices.get(&mesh.name);
        let ids: Vec<String> = mesh.pieces.iter().filter(|p| saved.and_then(|s| s.get(&p.id)).copied().unwrap_or_else(|| p.kept_by_default())).map(|p| p.id.clone()).collect();
        if !ids.is_empty() {
            out.insert(mesh.name.clone(), ids);
        }
    }
    out
}

/// Saved piece choices the analysis does not know (node or piece gone).
pub fn unknown_choices(analysis: &Analysis, choices: &BTreeMap<String, BTreeMap<String, bool>>) -> Vec<String> {
    let mut out = vec![];
    for (node, saved) in choices {
        let known: BTreeSet<&str> = analysis.meshes.iter().find(|m| &m.name == node && !m.lower_lod).map(|m| m.pieces.iter().map(|p| p.id.as_str()).collect()).unwrap_or_default();
        out.extend(saved.keys().filter(|id| !known.contains(id.as_str())).map(|id| format!("{node}: {id}")));
    }
    out
}

/// Leaves out saved piece choices the analysis does not know.
pub fn drop_unknown_choices(analysis: &Analysis, choices: &mut BTreeMap<String, BTreeMap<String, bool>>) {
    for (node, saved) in choices.iter_mut() {
        let known: BTreeSet<&str> = analysis.meshes.iter().find(|m| &m.name == node && !m.lower_lod).map(|m| m.pieces.iter().map(|p| p.id.as_str()).collect()).unwrap_or_default();
        saved.retain(|id, _| known.contains(id.as_str()));
    }
    choices.retain(|_, saved| !saved.is_empty());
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
            if part.bones.values().sum::<f64>() <= 0. || share(&part.bones, &|b| found.body_bones.contains(b)) >= BODY_SKIN_SHARE {
                continue;
            }
            let best = found
                .nodes
                .get(&base)
                .into_iter()
                .flatten()
                .map(|f| (f, part.bones.iter().filter(|(b, _)| f.own.contains(*b)).map(|(_, w)| w).sum::<f64>()))
                .filter(|(_, w)| *w > 0.)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if !best.is_some_and(|(f, _)| ids.contains(&f.piece.id)) {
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
    fn found(id: &str, own: &[&str], weapon: bool) -> Found {
        Found {
            piece: Piece { id: id.into(), label: id.into(), vertices: 40, faces: 30, materials: vec!["models/sample/gun.vmat".into()], weapon, gun_replaced: false },
            own: own.iter().map(|b| (*b).to_owned()).collect(),
            bones: own.iter().map(|b| (*b).to_owned()).collect(),
            own_share: 1.,
            weapon_share: if weapon { 1. } else { 0. },
            dominant: own[0].into(),
            follow: None,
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
}
