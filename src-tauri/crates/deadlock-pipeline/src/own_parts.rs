//! The separate parts of the user's own model: pieces of a mesh that are not
//! connected to its main body (a back ornament, a cape, a hat), each with a Keep
//! switch on Mesh mapping. Analyze lists them from the prepared model (the file
//! the build compiles); a build leaves the switched-off ones out.
//!
//! THE RULE, from the mesh alone (never names):
//! - A mesh is cut into connected pieces: polygons that share a corner, with
//!   corners closer than 1/1000 in joined (the weld of `built_in`), across all
//!   of the mesh's materials.
//! - The piece with the most faces is the main body: it gets no row and is
//!   never cut.
//! - The other pieces are joined into parts: pieces held still by the same bone
//!   (at least `RIGID_SHARE` of their skin on it: the layers of an ornament on
//!   the back), and pieces that share a material the main body does not use
//!   when their boxes overlap or touch (the strands of a hairdo). A material
//!   used far apart (a trim on the back and on the legs) does not join them.
//! - A part of fewer than `MIN_VERTICES` vertices, or of less than
//!   `ROW_SHARE` of its mesh's faces, gets no row and is always kept.
//! - Rows are sorted largest first. A part's id is its materials' names
//!   (sorted, joined by `+`), with `#2`, `#3` … for parts that share them, in
//!   that order; its label is its materials, the most used first.
//!
//! The build cuts the switched-off parts' polygons out of the file (every
//! vertex stays, so shape keys stay aligned); a material left with no face goes
//! with them (`Dmx::only_faces`).
use crate::built_in::{join, read_meshes, root_of, stem, Mesh, PieceSet, WELD};
use deadlock_dmx::Dmx;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Parts with fewer vertices get no row (and are always kept).
pub const MIN_VERTICES: usize = crate::built_in::MIN_VERTICES;
/// A piece with this share of its skin on one bone is held still by it.
pub const RIGID_SHARE: f64 = 0.99;
/// A part with less than this share of its mesh's faces gets no row.
pub const ROW_SHARE: f64 = 0.01;
/// The note for saved part choices the prepared model no longer has.
pub const UNKNOWN_PARTS: &str = "Saved choices for separate parts your model no longer has were left out";

/// A separate part of one of the user's meshes, as the page lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnPart {
    pub id: String,
    /// Its materials, the most used first (as the prepared model names them).
    pub materials: Vec<String>,
    /// Connected pieces in it.
    pub pieces: usize,
    pub faces: usize,
    pub vertices: usize,
}

/// A part with its faces in the file.
#[derive(Debug, Clone)]
pub struct Found {
    pub part: OwnPart,
    /// Face-set element → the polygons (their place in the set) in this part.
    pub polys: BTreeMap<usize, BTreeSet<usize>>,
    /// The faces per face set, for drawing (positions and triangles).
    pub sets: Vec<PieceSet>,
}

/// The separate parts of every mesh of a prepared model, by mesh name.
#[derive(Debug, Clone, Default)]
pub struct OwnParts {
    pub meshes: BTreeMap<String, Vec<Found>>,
}
impl OwnParts {
    /// The rows for the report: mesh name → its parts (meshes without parts left out).
    pub fn rows(&self) -> BTreeMap<String, Vec<OwnPart>> {
        self.meshes.iter().filter(|(_, f)| !f.is_empty()).map(|(m, f)| (m.clone(), f.iter().map(|f| f.part.clone()).collect())).collect()
    }
}

/// One connected piece of a mesh.
struct Piece {
    /// (set, polygon) of the mesh.
    polys: Vec<(usize, usize)>,
    positions: BTreeSet<usize>,
    /// Faces per material.
    materials: BTreeMap<String, usize>,
}
impl Piece {
    /// Its bounding box.
    fn bounds(&self, mesh: &Mesh) -> ([f64; 3], [f64; 3]) {
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for p in &self.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(mesh.positions[*p][k]);
                hi[k] = hi[k].max(mesh.positions[*p][k]);
            }
        }
        (lo, hi)
    }
    /// The bone that carries at least `RIGID_SHARE` of its skin, if one does.
    fn rigid(&self, mesh: &Mesh) -> Option<String> {
        let mut weights: BTreeMap<&str, f64> = BTreeMap::new();
        for p in &self.positions {
            for (bone, w) in mesh.skin.get(*p).map(Vec::as_slice).unwrap_or_default() {
                *weights.entry(bone.as_str()).or_default() += w;
            }
        }
        let all: f64 = weights.values().sum();
        weights.into_iter().find(|(_, w)| all > 0. && *w / all >= RIGID_SHARE).map(|(b, _)| b.to_owned())
    }
}
/// Whether two boxes overlap or touch.
fn touch(a: &([f64; 3], [f64; 3]), b: &([f64; 3], [f64; 3])) -> bool {
    (0..3).all(|k| a.0[k] <= b.1[k] && b.0[k] <= a.1[k])
}

fn pieces_of(mesh: &Mesh) -> Vec<Piece> {
    let mut parent: Vec<usize> = (0..mesh.positions.len()).collect();
    for set in &mesh.sets {
        for poly in &set.polys {
            for w in poly.windows(2) {
                if w[0] < parent.len() && w[1] < parent.len() {
                    join(&mut parent, w[0], w[1]);
                }
            }
        }
    }
    let used: BTreeSet<usize> = mesh.sets.iter().flat_map(|s| s.polys.iter().flatten().copied()).filter(|p| *p < parent.len()).collect();
    let mut weld: BTreeMap<[i64; 3], usize> = BTreeMap::new();
    for &p in &used {
        let key = mesh.positions[p].map(|c| (c * WELD).round() as i64);
        match weld.get(&key) {
            Some(&q) => join(&mut parent, p, q),
            None => {
                weld.insert(key, p);
            }
        }
    }
    let mut by_root: BTreeMap<usize, Piece> = BTreeMap::new();
    for (si, set) in mesh.sets.iter().enumerate() {
        for (pi, poly) in set.polys.iter().enumerate() {
            let Some(&first) = poly.iter().find(|p| **p < parent.len()) else { continue };
            let root = root_of(&mut parent, first);
            let piece = by_root.entry(root).or_insert_with(|| Piece { polys: vec![], positions: BTreeSet::new(), materials: BTreeMap::new() });
            piece.polys.push((si, pi));
            piece.positions.extend(poly.iter().copied().filter(|p| *p < parent.len()));
            *piece.materials.entry(set.material.replace('\\', "/")).or_default() += 1;
        }
    }
    by_root.into_values().collect()
}

/// The parts of one mesh, largest first, with ids not yet made distinct.
fn parts_of_mesh(mesh: &Mesh) -> Vec<Found> {
    let pieces = pieces_of(mesh);
    if pieces.len() < 2 {
        return vec![];
    }
    let body = pieces.iter().enumerate().max_by(|a, b| a.1.polys.len().cmp(&b.1.polys.len()).then(b.0.cmp(&a.0))).map(|(i, _)| i).unwrap_or(0);
    let body_materials: BTreeSet<&String> = pieces[body].materials.keys().collect();
    let mut parent: Vec<usize> = (0..pieces.len()).collect();
    let bounds: Vec<_> = pieces.iter().map(|p| p.bounds(mesh)).collect();
    // Pieces held still by one bone: one part per bone.
    let mut by_bone: BTreeMap<String, usize> = BTreeMap::new();
    for (i, piece) in pieces.iter().enumerate().filter(|(i, _)| *i != body) {
        if let Some(bone) = piece.rigid(mesh) {
            match by_bone.get(&bone) {
                Some(&j) => join(&mut parent, i, j),
                None => {
                    by_bone.insert(bone, i);
                }
            }
        }
    }
    // Pieces of a material of their own whose boxes overlap or touch.
    let mut by_material: BTreeMap<&String, Vec<usize>> = BTreeMap::new();
    for (i, piece) in pieces.iter().enumerate().filter(|(i, _)| *i != body) {
        for m in piece.materials.keys().filter(|m| !body_materials.contains(m)) {
            by_material.entry(m).or_default().push(i);
        }
    }
    for list in by_material.values() {
        for (x, &i) in list.iter().enumerate() {
            for &j in &list[x + 1..] {
                if touch(&bounds[i], &bounds[j]) {
                    join(&mut parent, i, j);
                }
            }
        }
    }
    // Small parts get no row.
    let floor = (pieces.iter().map(|p| p.polys.len()).sum::<usize>() as f64 * ROW_SHARE).ceil() as usize;
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in (0..pieces.len()).filter(|i| *i != body) {
        groups.entry(root_of(&mut parent, i)).or_default().push(i);
    }
    let mut out = vec![];
    for members in groups.into_values() {
        let positions: BTreeSet<usize> = members.iter().flat_map(|i| pieces[*i].positions.iter().copied()).collect();
        let faces: usize = members.iter().map(|i| pieces[*i].polys.len()).sum();
        if positions.len() < MIN_VERTICES || faces < floor {
            continue;
        }
        let mut materials: BTreeMap<&String, usize> = BTreeMap::new();
        let mut polys: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        let mut sets: BTreeMap<usize, PieceSet> = BTreeMap::new();
        for &i in &members {
            for (m, n) in &pieces[i].materials {
                *materials.entry(m).or_default() += n;
            }
            for &(si, pi) in &pieces[i].polys {
                let set = &mesh.sets[si];
                polys.entry(set.element).or_default().insert(pi);
                let entry = sets.entry(si).or_insert_with(|| PieceSet { mesh: mesh.name.clone(), element: set.element, positions: BTreeSet::new(), triangles: 0 });
                entry.positions.extend(set.polys[pi].iter().copied());
                entry.triangles += set.corners[pi].len().saturating_sub(2);
            }
        }
        let mut ordered: Vec<(&String, usize)> = materials.into_iter().collect();
        ordered.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let mut names: Vec<String> = ordered.iter().map(|(m, _)| stem(m)).collect();
        names.sort();
        names.dedup();
        let faces = polys.values().map(BTreeSet::len).sum();
        out.push(Found {
            part: OwnPart { id: names.join("+"), materials: ordered.iter().map(|(m, _)| (*m).clone()).collect(), pieces: members.len(), faces, vertices: positions.len() },
            polys,
            sets: sets.into_values().collect(),
        });
    }
    out.sort_by(|a, b| b.part.faces.cmp(&a.part.faces).then(b.part.vertices.cmp(&a.part.vertices)).then(a.part.id.cmp(&b.part.id)));
    out
}

/// The separate parts of every mesh of a prepared model.
pub fn find(dmx: &Dmx) -> OwnParts {
    let mut out = OwnParts::default();
    for mesh in read_meshes(dmx, None) {
        let found = parts_of_mesh(&mesh);
        out.meshes.entry(mesh.name.clone()).or_default().extend(found);
    }
    for found in out.meshes.values_mut() {
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for f in found.iter_mut() {
            let n = seen.entry(f.part.id.clone()).or_default();
            *n += 1;
            if *n > 1 {
                f.part.id = format!("{}#{n}", f.part.id);
            }
        }
    }
    out.meshes.retain(|_, f| !f.is_empty());
    out
}

/// Whether a saved choice switches a part off.
fn off(choices: &BTreeMap<String, BTreeMap<String, bool>>, mesh: &str, id: &str) -> bool {
    choices.get(mesh).and_then(|c| c.get(id)) == Some(&false)
}

/// What a cut leaves out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cut {
    /// The file without the switched-off parts' polygons.
    pub bytes: Vec<u8>,
    /// "mesh: id" of every part left out.
    pub parts: Vec<String>,
    /// Materials (as the file names them) no face uses any more.
    pub materials: Vec<String>,
    /// Triangles left out.
    pub triangles: usize,
}

/// The prepared model without the parts `choices` switches off (mesh → part id
/// → kept; only `false` counts). None when no known part is off: the file is
/// used as it is.
pub fn cut(dmx: &Dmx, parts: &OwnParts, choices: &BTreeMap<String, BTreeMap<String, bool>>) -> deadlock_core::Result<Option<Cut>> {
    let mut removed: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let mut left_out = vec![];
    let mut triangles = 0;
    for (mesh, found) in &parts.meshes {
        for f in found.iter().filter(|f| off(choices, mesh, &f.part.id)) {
            left_out.push(format!("{mesh}: {}", f.part.id));
            triangles += f.sets.iter().map(|s| s.triangles).sum::<usize>();
            for (element, polys) in &f.polys {
                removed.entry(*element).or_default().extend(polys.iter().copied());
            }
        }
    }
    if removed.is_empty() {
        return Ok(None);
    }
    let material_of = |i: usize| -> Option<String> {
        let m = dmx.elements[i].get("material").and_then(deadlock_dmx::Value::as_ref_index).and_then(|m| usize::try_from(m).ok())?;
        dmx.elements.get(m)?.get("mtlName")?.as_str().map(str::to_owned)
    };
    let faces = faces_without(dmx, &removed)?;
    let mut gone: BTreeSet<String> = BTreeSet::new();
    let mut used: BTreeSet<String> = BTreeSet::new();
    for (i, list) in &faces {
        if list.iter().any(|c| *c >= 0) {
            used.extend(material_of(*i));
        } else if removed.contains_key(i) {
            gone.extend(material_of(*i));
        }
    }
    let bytes = dmx.only_faces(&faces).map_err(deadlock_dmx::DmxError::into_core)?;
    Ok(Some(Cut { bytes, parts: left_out, materials: gone.difference(&used).cloned().collect(), triangles }))
}

/// Every face set of `dmx` with its corner list (each polygon ended by -1), without the
/// polygons `removed` names (face-set element → polygon places, counted as
/// `built_in::read_meshes` counts them: corner runs ended by -1), for `Dmx::only_faces`.
pub(crate) fn faces_without(dmx: &Dmx, removed: &BTreeMap<usize, BTreeSet<usize>>) -> deadlock_core::Result<BTreeMap<usize, Vec<i32>>> {
    let mut faces: BTreeMap<usize, Vec<i32>> = BTreeMap::new();
    for (i, e) in dmx.elements.iter().enumerate().filter(|(_, e)| e.kind == "DmeFaceSet") {
        let list = e.get("faces").map(|v| dmx.integer_values(v)).transpose().map_err(deadlock_dmx::DmxError::into_core)?.unwrap_or_default();
        let Some(drop) = removed.get(&i) else {
            faces.insert(i, list);
            continue;
        };
        let mut kept = vec![];
        let (mut poly, mut at) = (vec![], 0usize);
        let flush = |poly: &mut Vec<i32>, at: &mut usize, kept: &mut Vec<i32>| {
            if !poly.is_empty() {
                if !drop.contains(at) {
                    kept.extend(poly.iter().copied());
                    kept.push(-1);
                }
                *at += 1;
                poly.clear();
            }
        };
        for &c in &list {
            if c < 0 {
                flush(&mut poly, &mut at, &mut kept);
            } else {
                poly.push(c);
            }
        }
        flush(&mut poly, &mut at, &mut kept);
        faces.insert(i, kept);
    }
    Ok(faces)
}

/// The model the build compiles: the prepared model without the parts `choices`
/// switches off (the file as it is when none is), and what was left out.
pub fn apply(full: Dmx, parts: &OwnParts, choices: &BTreeMap<String, BTreeMap<String, bool>>, cancel: &deadlock_core::CancellationToken) -> deadlock_core::Result<(Dmx, Option<Cut>)> {
    match cut(&full, parts, choices)? {
        None => Ok((full, None)),
        Some(cut) => {
            let dmx = Dmx::parse_with_cancel(cut.bytes.clone(), cancel).map_err(deadlock_dmx::DmxError::into_core)?;
            Ok((dmx, Some(cut)))
        }
    }
}

/// The SHA-256 of the model the build compiles from the prepared file at `path`: the file's own
/// when no part is switched off, the cut model's otherwise (what a custom-bone source contract
/// made at Analyze names).
pub fn source_digest(path: &std::path::Path, choices: &BTreeMap<String, BTreeMap<String, bool>>, cancel: &deadlock_core::CancellationToken) -> deadlock_core::Result<String> {
    if !choices.values().any(|c| c.values().any(|kept| !kept)) {
        return deadlock_core::safety::digest_with_cancel(path, cancel);
    }
    let full = Dmx::load_with_cancel(path, cancel).map_err(deadlock_dmx::DmxError::into_core)?;
    let parts = find(&full);
    let bytes = match cut(&full, &parts, choices)? { Some(cut) => cut.bytes, None => full.bytes().to_vec() };
    use sha2::Digest;
    Ok(format!("{:x}", sha2::Sha256::digest(&bytes)))
}

/// Whether a material choice belongs to a material only the switched-off parts
/// used (kept in the project so switching the part on again finds it).
pub fn left_out_material(cut: &Cut, material: &str) -> bool {
    let name = stem(material).to_lowercase();
    cut.materials.iter().any(|m| stem(m).to_lowercase() == name)
}

/// Tested cloth is fitted to the whole prepared model: with parts switched off
/// the build stops with this.
pub const TESTED_CLOTH: &str = "Separate parts of your model are switched off, and a tested cloth setup was made for your whole model, so the two cannot be used together. On step 4, Mesh mapping, switch the parts back on, or choose Automatic secondary motion or Preserve original physics on Physics & preview (Physics mode), then Analyze again.";

/// The build's refusal when the switches changed after Analyze (the cut differs from Analyze's).
pub const CHANGED_AFTER_ANALYSIS: &str = "Your model's separate parts changed after analysis. Analyze the current project before preparing output.";

/// Saved part choices the analysis does not know ("mesh: id"; mesh or part gone).
pub fn unknown_choices(parts: &OwnParts, choices: &BTreeMap<String, BTreeMap<String, bool>>) -> Vec<String> {
    let mut out = vec![];
    for (mesh, saved) in choices {
        let known: BTreeSet<&str> = parts.meshes.get(mesh).map(|f| f.iter().map(|f| f.part.id.as_str()).collect()).unwrap_or_default();
        out.extend(saved.keys().filter(|id| !known.contains(id.as_str())).map(|id| format!("{mesh}: {id}")));
    }
    out
}

/// Leaves out saved part choices the analysis does not know.
pub fn drop_unknown_choices(parts: &OwnParts, choices: &mut BTreeMap<String, BTreeMap<String, bool>>) {
    for (mesh, saved) in choices.iter_mut() {
        let known: BTreeSet<&str> = parts.meshes.get(mesh).map(|f| f.iter().map(|f| f.part.id.as_str()).collect()).unwrap_or_default();
        saved.retain(|id, _| known.contains(id.as_str()));
    }
    choices.retain(|_, saved| !saved.is_empty());
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadlock_skeleton::export::{export_bytes, PreparedFace, PreparedMesh, PreparedReport};
    use deadlock_skeleton::Skeleton;

    /// A mesh made of triangle strips: each strip is `triangles` triangles from `at` along x
    /// (two rows of corners 1 in apart in y), drawn with `material` and skinned to `bones`.
    /// Strips share corners only where the weld joins them.
    struct Model {
        mesh: PreparedMesh,
    }
    impl Model {
        fn new() -> Self {
            Model { mesh: PreparedMesh { name: "model".into(), positions: vec![], normals: vec![], uvs: vec![vec![]], colors: vec![], tangents: vec![], weights: vec![], faces: vec![], extra: BTreeMap::new() } }
        }
        fn strip(mut self, at: [f64; 3], triangles: usize, material: &str, bones: &[(&str, f64)]) -> Self {
            let first = self.mesh.positions.len();
            for i in 0..triangles + 2 {
                self.mesh.positions.push([at[0] + (i / 2) as f64, at[1] + (i % 2) as f64, at[2]]);
                self.mesh.weights.push(bones.iter().map(|(b, w)| ((*b).to_owned(), *w)).collect());
            }
            for t in 0..triangles {
                let corner = self.mesh.normals.len();
                for _ in 0..3 {
                    self.mesh.normals.push([0., 0., 1.]);
                    self.mesh.uvs[0].push([0., 0.]);
                }
                self.mesh.faces.push(PreparedFace { vertices: vec![first + t, first + t + 1, first + t + 2], corners: (corner..corner + 3).collect(), material: format!("models/sample/{material}.vmat") });
            }
            self
        }
        fn dmx(&self) -> Dmx {
            let skeleton = Skeleton { names: vec!["root".into(), "spine".into(), "leg".into()], parents: vec![-1, 0, 0], positions: vec![[0.; 3]; 3], rotations: vec![[0., 0., 0., 1.]; 3], scales: vec![1.; 3], flags: vec![] };
            let report = PreparedReport { meshes: vec![self.mesh.clone()], extra: BTreeMap::new() };
            Dmx::parse(export_bytes(&report, &skeleton).unwrap().0).unwrap()
        }
    }
    const ROOT: &[(&str, f64)] = &[("root", 1.)];
    const SPINE: &[(&str, f64)] = &[("spine", 1.)];
    const LOOSE: &[(&str, f64)] = &[("spine", 0.5), ("root", 0.5)];
    const LEG: &[(&str, f64)] = &[("leg", 0.5), ("root", 0.5)];
    /// A body of skin and cloth (one connected piece: the cloth strip starts where the skin
    /// strip ends); an ornament on the back: a piece of its own material held still by the
    /// spine, a second piece of that material whose box overlaps the first (not held still),
    /// and a ring of another material held still by the spine away from them; the
    /// ornament's material once more on the leg, far away; a plate of the body's cloth on
    /// the leg; and a bit too small for a row.
    fn sample() -> Model {
        Model::new()
            .strip([0., 0., 0.], 80, "skin", ROOT)
            .strip([40., 0., 0.], 60, "cloth", ROOT)
            .strip([0., 0., 50.], 40, "ornament", SPINE)
            .strip([10., 0.5, 50.], 40, "ornament", LOOSE)
            .strip([0., 0., 60.], 30, "ornament_ring", SPINE)
            .strip([0., 40., -30.], 30, "ornament", LEG)
            .strip([0., 10., -30.], 30, "cloth", LEG)
            .strip([0., 30., -30.], 4, "tiny", LEG)
    }
    fn rows(dmx: &Dmx) -> Vec<(String, usize, usize, Vec<String>)> {
        find(dmx).rows().remove("model").unwrap_or_default().into_iter().map(|p| (p.id, p.pieces, p.faces, p.materials.iter().map(|m| stem(m)).collect())).collect()
    }

    #[test]
    fn the_body_has_no_row_and_parts_join_by_their_bone_and_by_their_own_materials_nearby() {
        let dmx = sample().dmx();
        assert_eq!(
            rows(&dmx),
            vec![
                // The ornament: the two pieces of its material (boxes overlap) and the ring on the same bone.
                ("ornament+ornament_ring".into(), 3, 110, vec!["ornament".into(), "ornament_ring".into()]),
                // The body's material on the leg, and the ornament's material far from the ornament,
                // stand alone (same size: by id); the tiny bit gets no row.
                ("cloth".into(), 1, 30, vec!["cloth".into()]),
                ("ornament".into(), 1, 30, vec!["ornament".into()]),
            ]
        );
        // A model of one piece has no separate parts.
        assert!(find(&Model::new().strip([0., 0., 0.], 40, "skin", ROOT).dmx()).meshes.is_empty());
        // A part under 1 % of its mesh's faces gets no row (here 35 of 4,035 faces).
        let big = Model::new().strip([0., 0., 0.], 4000, "skin", ROOT).strip([0., 0., 50.], 35, "hat", SPINE).dmx();
        assert!(find(&big).meshes.is_empty());
    }

    #[test]
    fn ids_are_the_same_from_one_analysis_to_the_next_and_parts_of_the_same_materials_are_numbered() {
        let dmx = sample().strip([0., 50., -30.], 31, "cloth", LEG).dmx();
        let first = rows(&dmx);
        assert_eq!(first.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["ornament+ornament_ring", "cloth", "cloth#2", "ornament"]);
        assert_eq!(first[1].2, 31, "the larger one first");
        assert_eq!(rows(&Dmx::parse(dmx.bytes().to_vec()).unwrap()), first);
        // The same parts written in another order keep their ids.
        let mut other = Model::new();
        for (at, n, m, bones) in [
            ([0., 0., 60.], 30, "ornament_ring", SPINE),
            ([0., 50., -30.], 31, "cloth", LEG),
            ([0., 40., -30.], 30, "ornament", LEG),
            ([0., 0., 0.], 80, "skin", ROOT),
            ([10., 0.5, 50.], 40, "ornament", LOOSE),
            ([40., 0., 0.], 60, "cloth", ROOT),
            ([0., 10., -30.], 30, "cloth", LEG),
            ([0., 30., -30.], 4, "tiny", LEG),
            ([0., 0., 50.], 40, "ornament", SPINE),
        ] {
            other = other.strip(at, n, m, bones);
        }
        assert_eq!(rows(&other.dmx()), first);
    }

    #[test]
    fn a_cut_leaves_out_the_switched_off_part_and_the_materials_only_it_used() {
        let dmx = sample().dmx();
        let parts = find(&dmx);
        // Nothing switched off (or only switched on): no cut, the file is used as it is.
        assert_eq!(cut(&dmx, &parts, &BTreeMap::new()).unwrap(), None);
        let on = BTreeMap::from([("model".to_owned(), BTreeMap::from([("cloth".to_owned(), true)]))]);
        assert_eq!(cut(&dmx, &parts, &on).unwrap(), None);
        let choices = BTreeMap::from([("model".to_owned(), BTreeMap::from([("ornament+ornament_ring".to_owned(), false)]))]);
        let cut = cut(&dmx, &parts, &choices).unwrap().expect("a cut");
        assert_eq!(cut.parts, ["model: ornament+ornament_ring"]);
        assert_eq!(cut.triangles, 110);
        // The ornament's material stays: the leg still uses it.
        assert_eq!(cut.materials, ["models/sample/ornament_ring.vmat"]);
        let after = Dmx::parse(cut.bytes).unwrap();
        let before = dmx.geometry_counts().unwrap().meshes[0].clone();
        let counts = after.geometry_counts().unwrap().meshes[0].clone();
        assert_eq!(counts.triangles, before.triangles - 110);
        assert_eq!(counts.vertices, before.vertices, "every vertex stays (shape keys stay aligned)");
        let mut materials = after.summary().unwrap().materials;
        materials.sort();
        assert_eq!(materials, ["models/sample/cloth.vmat", "models/sample/ornament.vmat", "models/sample/skin.vmat", "models/sample/tiny.vmat"]);
        // The cut model lists the remaining parts with the same ids.
        assert_eq!(rows(&after).iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["cloth", "ornament"]);
        // Every part off: only the body and the tiny bit stay.
        let all = BTreeMap::from([("model".to_owned(), BTreeMap::from([("ornament+ornament_ring".to_owned(), false), ("cloth".to_owned(), false), ("ornament".to_owned(), false)]))]);
        let cut = super::cut(&dmx, &parts, &all).unwrap().expect("a cut");
        assert_eq!(cut.materials, ["models/sample/ornament.vmat", "models/sample/ornament_ring.vmat"]);
        assert_eq!(Dmx::parse(cut.bytes).unwrap().geometry_counts().unwrap().source_triangles, 80 + 60 + 4);
    }

    #[test]
    fn choices_for_parts_the_model_no_longer_has_are_noted_and_dropped() {
        let parts = find(&sample().dmx());
        let mut choices = BTreeMap::from([
            ("model".to_owned(), BTreeMap::from([("cloth".to_owned(), false), ("cape".to_owned(), false)])),
            ("gone".to_owned(), BTreeMap::from([("hat".to_owned(), false)])),
        ]);
        assert_eq!(unknown_choices(&parts, &choices), ["gone: hat", "model: cape"]);
        drop_unknown_choices(&parts, &mut choices);
        assert_eq!(choices, BTreeMap::from([("model".to_owned(), BTreeMap::from([("cloth".to_owned(), false)]))]));
        // A stored id the model no longer has cuts nothing.
        let only_unknown = BTreeMap::from([("model".to_owned(), BTreeMap::from([("cape".to_owned(), false)]))]);
        assert_eq!(cut(&sample().dmx(), &parts, &only_unknown).unwrap(), None);
    }
}
