//! The user's own object in the place of a hero's reload prop (the own choice of
//! `deadlock_components::reload_doors`, switch `RELOAD_DOOR_SWAP`).
//!
//! The prop is render nodes of the hero's own model, not a model of its own, so
//! the object is built INTO the hero's model: the project keeps every node of
//! the prop switched off (one state, the stored choice), and the build points
//! each node (every detail level) at a DMX of the user's object instead
//! (`mappings`). The object is prepared as an ability object is
//! (`deadlock_preparation::ability_object`, the Objects page), fitted into the
//! bounds of the game's own prop node (`object_fit`: the prop's own size, so a
//! parry door that the clips grow three times is fitted to the parry door's own
//! smaller mesh) and bound wholly to the prop's first bone (`door_scale`), which
//! the clips scale from nothing at a reload and back: the object appears and
//! goes as the game's door does. Its materials are generated in the hero's own
//! folder (`material_root`): they are part of the hero's model, never an extra.
use crate::invalid;
use deadlock_components::ability_objects::Bounds;
use deadlock_components::reload_doors::{self, ReloadDoor};
use deadlock_core::{safety, CancellationToken, Result};
use deadlock_model::Mappings;
use deadlock_project::MeshMapping;
use deadlock_preparation::ability_object::{self as preparation, Packet};
use deadlock_project::reload_door::ReloadDoorShow;
use deadlock_project::Project;
use deadlock_skeleton::export::{PreparedFace, PreparedMesh, PreparedReport};
use deadlock_skeleton::Skeleton;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn components_error(error: impl std::fmt::Display) -> deadlock_core::CoreError {
    invalid(error.to_string())
}

/// Said when the own object is chosen without a file.
pub const NO_FILE: &str = "Choose the file of your object for the reload door on Extras, Objects";

/// The prop whose place the user's own object takes in `p`'s build: the switches
/// on, a replacement model of a hero with a listed prop, and the own object chosen.
pub fn wanted(p: &Project) -> Option<&'static ReloadDoor> {
    if !reload_doors::on() || !p.customization.model_enabled() {
        return None;
    }
    let door = reload_doors::of(&p.original_model)?;
    (reload_doors::choice(p, reload_doors::swap_on()) == ReloadDoorShow::Own).then_some(door)
}

/// The object's id for its preparation folder and its material folder.
pub fn target(p: &Project) -> String {
    format!("{}#reload_door", deadlock_core::text::casefold(p.original_model.trim_end_matches("_c")))
}

/// The folder of the object's materials: inside the hero's model folder, so the
/// build packages them with the model (an ability object's folder is an extra's).
pub fn material_root(p: &Project) -> String {
    format!("{}/materials/dmb_reload_door", deadlock_core::text::casefold(&p.hero_root()))
}

/// The mappings as the build draws them: with the own object, every node of the
/// prop (each detail level) draws the own mesh of its base node.
pub fn mappings(p: &Project, mappings: &Mappings) -> Mappings {
    let Some(door) = wanted(p) else { return mappings.clone() };
    let mut out = mappings.clone();
    for (node, value) in out.iter_mut() {
        let base = deadlock_model::lod_base(node);
        if door.nodes.contains(&base) {
            *value = MeshMapping::One(reload_doors::own_mesh(&base));
        }
    }
    out
}

/// For a compile template: (the prop's nodes on the own mesh and every other node
/// kept, the mappings with the prop's nodes kept). The first pass points the
/// prop's nodes at the own files; the template merge then leaves them as they are.
pub fn split_mappings(p: &Project, mappings: &Mappings) -> (Mappings, Mappings) {
    split(mappings, &self::mappings(p, mappings))
}
fn split(mappings: &Mappings, own: &Mappings) -> (Mappings, Mappings) {
    let keep = || MeshMapping::One(deadlock_model::KEEP.into());
    let mut door_only = Mappings::new();
    let mut rest = Mappings::new();
    for (node, value) in own {
        let changed = mappings.get(node) != Some(value);
        door_only.insert(node.clone(), if changed { value.clone() } else { keep() });
        rest.insert(node.clone(), if changed { keep() } else { value.clone() });
    }
    (door_only, rest)
}

/// The prepared object for `p` (its stamp must be current: the Objects page prepares it).
pub fn packet(p: &Project, root: &Path, cancel: &CancellationToken) -> Result<Packet> {
    let source = p.customization.reload_door.as_ref().map(|d| d.source.clone()).unwrap_or_default();
    if source.trim().is_empty() {
        return Err(invalid(NO_FILE));
    }
    let target = target(p);
    let (_, packet) = preparation::load(&preparation::folder(root, &target), Path::new(&source), &material_root(p), cancel).map_err(|e| cancel.cancelled_or(invalid(e.to_string())))?;
    Ok(packet)
}

/// The packet's meshes as one mesh named `name` (faces keep their materials;
/// texture layers all meshes have are kept).
pub fn merged(meshes: &[PreparedMesh], name: &str) -> Result<PreparedMesh> {
    let layers = meshes.iter().map(|m| m.uvs.len()).min().unwrap_or(0);
    let mut out = PreparedMesh { name: name.into(), positions: vec![], normals: vec![], uvs: vec![vec![]; layers], colors: vec![], tangents: vec![], weights: vec![], faces: vec![], extra: BTreeMap::new() };
    for mesh in meshes {
        let loops: usize = mesh.faces.iter().map(|f| f.corners.len()).sum();
        if mesh.normals.len() != loops || mesh.uvs.iter().take(layers).any(|uv| uv.len() != loops) {
            return Err(invalid("The prepared object's mesh has corners without normals or texture places. Prepare it again."));
        }
        let (vertices, corners) = (out.positions.len(), out.normals.len());
        out.positions.extend(&mesh.positions);
        out.normals.extend(&mesh.normals);
        for (layer, uv) in out.uvs.iter_mut().zip(&mesh.uvs) {
            layer.extend(uv);
        }
        out.faces.extend(mesh.faces.iter().map(|f| PreparedFace { vertices: f.vertices.iter().map(|v| v + vertices).collect(), corners: f.corners.iter().map(|c| c + corners).collect(), material: f.material.clone() }));
    }
    if out.faces.is_empty() {
        return Err(invalid("The prepared object has no faces."));
    }
    Ok(out)
}

/// `bone` and every bone above it in `skeleton`.
pub fn chain(skeleton: &Skeleton, bone: &str) -> Result<Vec<String>> {
    let mut at = skeleton.names.iter().position(|n| n == bone).ok_or_else(|| invalid(format!("The hero's skeleton has no bone {bone} for the reload door.")))?;
    let mut out = vec![];
    loop {
        out.push(skeleton.names[at].clone());
        let parent = skeleton.parents[at];
        if parent < 0 {
            break;
        }
        at = parent as usize;
    }
    Ok(out)
}

/// One written DMX of the own object, for one base node of the prop.
pub struct OwnNode {
    /// The base node (`reload_door`).
    pub node: String,
    /// The mesh name inside the DMX (`reload_doors::own_mesh`).
    pub mesh: String,
    pub dmx: Vec<u8>,
    /// The game's prop node's bounds (model space, inches) the object was fitted to.
    pub game_bounds: Bounds,
    pub fitted_bounds: Bounds,
}

/// The own object's DMX for each base node of the prop that the hero's model
/// source `text` lists (its game mesh read from `tree`), fitted to that node and
/// bound wholly to the prop's first bone of `skeleton` (the game's compiled one).
pub fn own_nodes(p: &Project, door: &ReloadDoor, packet: &Packet, text: &str, tree: &Path, skeleton: &Skeleton) -> Result<Vec<OwnNode>> {
    let fit = p.customization.reload_door.as_ref().map(|d| d.fit).unwrap_or_default();
    let bone = door.piece_bones.first().ok_or_else(|| invalid("The reload door lists no bone."))?;
    let bound = crate::object_states::state_skeleton(skeleton, &chain(skeleton, bone)?)?;
    let nodes = crate::ability_objects::mesh_nodes(text)?;
    let mut out = vec![];
    for base in &door.nodes {
        let Some(node) = nodes.iter().find(|n| &n.name == base) else { continue };
        let game = deadlock_dmx::Dmx::load(&safety::inside(tree, &node.filename)?).map_err(|e| invalid(format!("The game's reload door could not be read ({}): {e}", node.filename)))?;
        let game_bounds = deadlock_components::object_fit::bounds_of(crate::ability_objects::dmx_points(&game)?).ok_or_else(|| invalid("The game's reload door has no points."))?;
        let (fitted, _) = crate::ability_objects::fitted_meshes(packet, &fit, &game_bounds, &packet.meshes)?;
        let mesh = reload_doors::own_mesh(base);
        let mut one = merged(&fitted, &mesh)?;
        one.weights = vec![vec![(bone.clone(), 1.)]; one.positions.len()];
        let fitted_bounds = deadlock_components::object_fit::bounds_of(one.positions.iter().copied()).ok_or_else(|| invalid("The prepared object has no points."))?;
        let report = PreparedReport { meshes: vec![one], extra: BTreeMap::new() };
        let dmx = deadlock_skeleton::export::export_bytes_with_axis(&report, &bound, deadlock_skeleton::export::axis_system(&game)).map_err(components_error)?.0;
        out.push(OwnNode { node: base.clone(), mesh, dmx, game_bounds, fitted_bounds });
    }
    if out.is_empty() {
        return Err(invalid("The hero's model lists none of the reload door's meshes."));
    }
    Ok(out)
}

/// Writes the own object's DMX files and generated materials into `content`
/// (the hero's model source tree) and returns each own mesh's file there, for
/// the model's mesh paths, and the generated material files.
pub fn write(p: &Project, door: &ReloadDoor, root: &Path, content: &Path, text: &str, skeleton: &Skeleton, cancel: &CancellationToken, log: &dyn Fn(&str)) -> Result<(BTreeMap<String, String>, Vec<String>)> {
    let packet = packet(p, root, cancel)?;
    let object_root = material_root(p);
    let mut paths = BTreeMap::new();
    for own in own_nodes(p, door, &packet, text, content, skeleton)? {
        let path = deadlock_model::isolated_filename(&p.hero_root(), &own.mesh).map_err(|e| invalid(e.to_string()))?;
        safety::atomic_write(&safety::inside(content, &path)?, &own.dmx)?;
        let size = |b: &Bounds| b.size().map(|v| format!("{v:.1}")).join(" x ");
        log(&format!("Reload door: your object on {} ({} in, the game's {} in), bound to {}.", own.node, size(&own.fitted_bounds), size(&own.game_bounds), door.piece_bones[0]));
        paths.insert(own.mesh, path);
    }
    let plans = crate::ability_objects::material_plans(&packet);
    if plans.keys().any(|m| !deadlock_core::text::casefold(m).starts_with(&format!("{object_root}/"))) {
        return Err(invalid("A prepared object's material is outside its folder. Prepare it again."));
    }
    let inward: BTreeSet<String> = crate::ability_objects::inward_materials(&packet);
    let materials = deadlock_materials::generate_with(&plans, content, &object_root, &inward, cancel).map_err(components_error)?;
    Ok((paths, materials))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(name: &str, material: &str, at: f64) -> PreparedMesh {
        PreparedMesh {
            name: name.into(),
            positions: vec![[at, 0., 0.], [at + 1., 0., 0.], [at + 1., 1., 0.], [at, 1., 0.]],
            normals: vec![[0., 0., 1.]; 4],
            uvs: vec![vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]]],
            faces: vec![PreparedFace { vertices: vec![0, 1, 2, 3], corners: vec![0, 1, 2, 3], material: material.into() }],
            colors: vec![],
            tangents: vec![],
            weights: vec![],
            extra: BTreeMap::new(),
        }
    }

    #[test]
    fn with_a_template_the_door_nodes_are_patched_first_and_kept_by_the_merge() {
        let one = |v: &str| MeshMapping::One(v.into());
        let before = Mappings::from([("doorman".into(), one("body")), ("hat".into(), one("@disable")), ("reload_door".into(), one("@disable")), ("reload_door_lod1".into(), one("@disable"))]);
        let mut own = before.clone();
        for node in ["reload_door", "reload_door_lod1"] {
            own.insert(node.into(), one("dmb_own_reload_door"));
        }
        let (door_only, rest) = split(&before, &own);
        assert_eq!(door_only["doorman"], one("@keep"));
        assert_eq!(door_only["hat"], one("@keep"), "the merge removes it, not the first pass");
        assert_eq!(door_only["reload_door_lod1"], one("dmb_own_reload_door"));
        assert_eq!(rest["doorman"], one("body"));
        assert_eq!(rest["hat"], one("@disable"));
        assert_eq!(rest["reload_door"], one("@keep"));
        assert_eq!(rest.len(), before.len());
    }

    #[test]
    fn the_objects_meshes_become_one_mesh_with_their_materials() {
        let one = merged(&[square("a", "m/a.vmat", 0.), square("b", "m/b.vmat", 5.)], "dmb_own_reload_door").unwrap();
        assert_eq!(one.name, "dmb_own_reload_door");
        assert_eq!(one.positions.len(), 8);
        assert_eq!(one.faces[1].vertices, [4, 5, 6, 7]);
        assert_eq!(one.faces[1].corners, [4, 5, 6, 7]);
        assert_eq!(one.faces.iter().map(|f| f.material.as_str()).collect::<Vec<_>>(), ["m/a.vmat", "m/b.vmat"]);
        assert_eq!(one.uvs[0].len(), 8);
        let mut bare = square("c", "m/c.vmat", 0.);
        bare.uvs.clear();
        assert!(merged(&[square("a", "m/a.vmat", 0.), bare], "x").unwrap().uvs.is_empty(), "only layers every mesh has");
    }

    #[test]
    fn the_bone_comes_with_every_bone_above_it() {
        let skeleton = Skeleton {
            names: vec!["root".into(), "door_root".into(), "door_scale".into(), "pelvis".into()],
            parents: vec![-1, 0, 1, 0],
            positions: vec![[0.; 3]; 4],
            rotations: vec![[0., 0., 0., 1.]; 4],
            scales: vec![1.; 4],
            flags: vec![],
        };
        assert_eq!(chain(&skeleton, "door_scale").unwrap(), ["door_scale", "door_root", "root"]);
        assert!(chain(&skeleton, "door_hinge").is_err());
    }

    /// An object prepared from `source` in `folder`, as a preparation leaves it.
    fn prepared_object(folder: &Path, source: &Path, root: &str) {
        use deadlock_preparation::ability_object as preparation;
        let cancel = CancellationToken::new();
        let sha = |path: &Path| deadlock_core::safety::digest_with_cancel(path, &cancel).unwrap();
        let packet = folder.join("packet.json");
        deadlock_core::safety::write_json(&packet, &serde_json::json!({
            "version": preparation::PACKET_VERSION, "unit_metres": 1.,
            "meshes": [{"name": "m", "positions": [[0, 0, 0], [1, 0, 0], [0, 1, 0]], "normals": [[0, 0, 1], [0, 0, 1], [0, 0, 1]], "faces": [{"vertices": [0, 1, 2], "corners": [0, 1, 2], "material": format!("{root}/m.vmat")}]}],
            "materials": {}, "warnings": [], "preview": [], "armature": []
        })).unwrap();
        let resolved = deadlock_preparation::source::resolve_source(source.to_str().unwrap()).unwrap();
        deadlock_core::safety::write_json(&folder.join("prepared.json"), &preparation::Prepared {
            version: preparation::PACKET_VERSION.into(),
            source: resolved.to_str().unwrap().into(),
            source_size: 0,
            source_modified: 0,
            source_sha256: sha(source),
            outside_files: None,
            scripts_sha256: String::new(),
            root: root.into(),
            packet_sha256: sha(&packet),
            counts: Default::default(),
            warnings: vec![],
            bounds_min: [0.; 3],
            bounds_max: [1., 1., 0.],
            unit_metres: 1.,
            color_images: Default::default(),
        }).unwrap();
    }

    /// Reading the prepared object of the reload prop: stopped, it says so and
    /// not that the object has to be prepared.
    #[test]
    fn the_prepared_object_stopped_while_it_is_read_is_cancelled() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("shape.fbx");
        std::fs::write(&source, b"a file").unwrap();
        let mut p = Project::default();
        p.customization.reload_door = Some(deadlock_project::reload_door::ReloadDoor { source: source.to_string_lossy().into(), ..Default::default() });
        let folder = preparation::folder(dir.path(), &target(&p));
        prepared_object(&folder, &source, &material_root(&p));
        let cancel = CancellationToken::new();
        assert_eq!(packet(&p, dir.path(), &cancel).unwrap().meshes.len(), 1);
        cancel.cancel();
        let stopped = packet(&p, dir.path(), &cancel).unwrap_err();
        assert!(matches!(stopped, deadlock_core::CoreError::Cancelled), "{stopped:?}");
        // The object's file changed: still the sentence that says what to do.
        std::fs::write(&source, b"another file").unwrap();
        let changed = packet(&p, dir.path(), &CancellationToken::new()).unwrap_err().to_string();
        assert!(changed.contains(preparation::NOT_PREPARED), "{changed}");
    }
}
