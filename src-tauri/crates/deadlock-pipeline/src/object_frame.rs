//! Building an ability object whose frame the user's model stands in for too
//! (`deadlock_components::object_parts::frame_parts`, `Switches::frame_parts`, a row's
//! `with_frame`): a door, whose leaves turn on two hinges while its frame stands on the root.
//!
//! The user's model is fitted to the replaced mesh and the frame together
//! (`ability_objects::fit_bounds_for`), and each of its parts follows one bone by the row's way
//! (`object_follow::binding`; the frame's surface votes, so the frame's bone is a carrier too).
//! The parts are then split by the bone they follow into one mesh file per game mesh: the parts
//! following the replaced mesh's bones into its node, the parts following a frame part's bones
//! into that frame part's node, each file written with the game's whole skeleton but weighted
//! only to its own bones (the vmdl's bones are released, so the compiler binds each mesh only to
//! the bones it uses, `object_states::released_bones`). The parts that stay the game's own (a
//! door's portal surface) keep their decompiled mesh files. Moving in one piece is refused: the
//! model could then not be split.
//!
//! `looks` points the looks that turn the whole object into one material (the placement preview's
//! green and red) at the user's materials as well; a look that only swaps a material for a variant
//! leaves them alone. The read-back is `ability_objects::carried_check_for`.
use crate::ability_objects::{body_dmx, fit_bounds_for, fitted_meshes, indent_at, kept_part_files_for, mesh_nodes, moving_meshes_for, part_name, CarriedFiles, Original};
use crate::invalid;
use deadlock_components::ability_objects::{self as objects, ModelFacts};
use deadlock_components::object_follow::{self, Binding};
use deadlock_components::object_parts::{self, FrameParts, FRAME_LEAVES_EMPTY, FRAME_MIXED, FRAME_NOT_FOLLOWED, FRAME_NOT_OFFERED, FRAME_ONE_PIECE};
use deadlock_core::{safety, text::casefold, CoreError, Result};
use deadlock_preparation::ability_object::Packet;
use deadlock_project::ability_objects::{Follow, FollowWay, ObjectFit};
use deadlock_resource::text::{Document, Edit};
use deadlock_skeleton::{export::PreparedMesh, Skeleton};
use std::collections::{BTreeMap, BTreeSet};

/// The frame parts of `original`, refused with `FRAME_NOT_OFFERED` when the rule does not find it.
pub fn parts(original: &Original) -> Result<FrameParts> {
    object_parts::frame_parts(&original.facts).ok_or_else(|| invalid(format!("{FRAME_NOT_OFFERED}: {}", original.target)))
}

/// The user's model as a frame build binds it: the game's skeleton, the fitted meshes weighted by
/// the row's way, which game mesh each of them goes into (in the order of `meshes`), and the binding.
pub struct FrameBound {
    pub skeleton: Skeleton,
    pub meshes: Vec<PreparedMesh>,
    /// For each mesh of `meshes`, the game mesh (by mesh index) it stands in for.
    pub into: Vec<usize>,
    pub binding: Binding,
}

/// Binds the user's `fitted` meshes for a frame build (see the module header): the ONE path for the
/// build (`carried_files`) and the fit view. Refused in one piece, when a part is weighted across
/// the bones of two game meshes, and when a game mesh would be left without any part.
pub fn bound(packet: &Packet, follow: Option<&Follow>, original: &Original, raw: &[u8], fitted: &[PreparedMesh]) -> Result<FrameBound> {
    let frame = parts(original)?;
    let way = follow.map_or_else(|| object_follow::default_way(packet.meshes.len()), |f| f.way);
    if way == FollowWay::OnePiece {
        return Err(invalid(FRAME_ONE_PIECE));
    }
    let (skeleton, meshes, binding) = moving_meshes_for(packet, follow, original, raw, fitted, true)?;
    // The game meshes the user's model stands in for, each with the bones the game binds it to.
    let mut groups: Vec<usize> = vec![frame.leaves];
    groups.extend(&frame.frame);
    let bones_of = |m: usize| -> BTreeSet<&String> { original.facts.mesh_bindings.get(m).map(|b| b.iter().collect()).unwrap_or_default() };
    let mut into = vec![];
    for (mesh, source) in meshes.iter().zip(&packet.meshes) {
        let used: BTreeSet<&String> = mesh.weights.iter().flatten().filter(|(_, w)| *w > 0.).map(|(b, _)| b).collect();
        let Some(group) = groups.iter().copied().find(|g| !used.is_empty() && used.iter().all(|b| bones_of(*g).contains(b))) else {
            return Err(invalid(format!("{FRAME_MIXED}: {} follows {:?}.", part_name(source), used)));
        };
        into.push(group);
    }
    if !into.contains(&frame.leaves) {
        return Err(invalid(format!("{FRAME_LEAVES_EMPTY} ({}).", bones_of(frame.leaves).into_iter().cloned().collect::<Vec<_>>().join(", "))));
    }
    for part in &frame.frame {
        if !into.contains(part) {
            return Err(invalid(format!("{FRAME_NOT_FOLLOWED}: {}.", bones_of(*part).into_iter().cloned().collect::<Vec<_>>().join(", "))));
        }
    }
    Ok(FrameBound { skeleton, meshes, into, binding })
}

/// The mesh files of a frame row: one file per game mesh the user's model stands in for, the kept
/// parts' decompiled files, and each game mesh node's file (`CarriedFiles::nodes`).
pub fn carried_files(packet: &Packet, fit: &ObjectFit, original: &Original, raw: &[u8], follow: Option<&Follow>) -> Result<CarriedFiles> {
    let frame = parts(original)?;
    let (fitted, _) = fitted_meshes(packet, fit, &fit_bounds_for(original, true)?, &packet.meshes)?;
    let bound = bound(packet, follow, original, raw, &fitted)?;
    let text = crate::sources::read_text(&original.vmdl_path()?)?;
    let nodes = mesh_nodes(&text)?;
    if nodes.iter().map(|n| &n.name).collect::<Vec<_>>() != original.facts.mesh_names.iter().collect::<Vec<_>>() {
        return Err(invalid(format!("The game's ability object names its meshes {:?}, its decompiled model {:?}; its parts cannot be told apart: {}", original.facts.mesh_names, nodes.iter().map(|n| &n.name).collect::<Vec<_>>(), original.target)));
    }
    let root = objects::object_root(&original.target);
    let leaf = root.rsplit('/').next().unwrap_or("object").to_owned();
    let mut out = CarriedFiles { files: vec![], nodes: BTreeMap::new(), single: None, shell_material: None, shells: None, style: None, binding: Some(bound.binding.clone()), states: vec![] };
    let mut groups = vec![frame.leaves];
    groups.extend(&frame.frame);
    for group in groups {
        let meshes: Vec<PreparedMesh> = bound.meshes.iter().zip(&bound.into).filter(|(_, g)| **g == group).map(|(m, _)| m.clone()).collect();
        // The replaced mesh keeps the file name a build without the frame gives it.
        let path = if group == frame.leaves { format!("{root}/{leaf}.dmx") } else { format!("{root}/{leaf}_frame{group}.dmx") };
        out.files.push((path.clone(), body_dmx(&meshes, Some(&bound.skeleton), original.axis)?));
        out.nodes.insert(nodes[group].name.clone(), Some(path));
    }
    for (name, file) in kept_part_files_for(original, &nodes, true)? {
        let bytes = std::fs::read(safety::inside(&original.folder, &file)?).map_err(|e| CoreError::io("Read a decompiled mesh of the game's object", e))?;
        out.files.push((file.clone(), bytes));
        out.nodes.insert(name, Some(file));
    }
    if nodes.iter().any(|n| !out.nodes.contains_key(&n.name)) {
        return Err(invalid(format!("A mesh of the game's object is neither yours nor kept: {}", original.target)));
    }
    Ok(out)
}

/// One remap line of a look (`BaseMaterialRemap`): from, to, and its text.
struct Remap {
    from: String,
    to: String,
    start: usize,
    end: usize,
}

/// The vmdl with the object's looks (`MaterialGroup` remaps) for the user's `materials`, for an
/// object `object_parts::frame_parts` finds, with the frame chosen (`with_frame`) or not:
/// * a material only the meshes the user's model stands in for draw is gone from the model, so
///   every remap from it is left out;
/// * a look that sends every material the game's object draws to one and the same material (the
///   placement preview's green and red) sends each of the user's materials there too;
/// * any other look (one that swaps a material for a variant) leaves the user's materials alone.
///
/// Every other remap keeps its text. Unchanged when no look changes.
pub fn looks(text: &str, materials: &[String], facts: &ModelFacts, with_frame: bool) -> Result<String> {
    let parts = object_parts::parts_kept_for(facts, with_frame).ok_or_else(|| invalid(FRAME_NOT_OFFERED))?;
    let drawn_by = |meshes: &mut dyn Iterator<Item = usize>| -> BTreeSet<String> { meshes.filter_map(|m| facts.meshes.get(m)).flat_map(|m| m.materials.iter().cloned()).collect() };
    let every: BTreeSet<String> = drawn_by(&mut (0..facts.meshes.len()));
    let kept = drawn_by(&mut parts.kept.iter().map(|p| p.mesh));
    let gone: BTreeSet<String> = drawn_by(&mut parts.replaced.iter().copied()).into_iter().filter(|m| !kept.contains(m)).collect();
    let key = |s: &str| casefold(s).trim_end_matches("_c").to_owned();
    let document = Document::parse(text).map_err(|e| invalid(e.to_string()))?;
    let quote = |s: &str| serde_json::to_string(s).expect("string");
    let mut edits = vec![];
    for group in document.objects(Some("MaterialGroup")) {
        let Some(list) = group.get("remaps") else { continue };
        let lines: Vec<Remap> = list
            .array()
            .unwrap_or(&[])
            .iter()
            .filter_map(|r| Some(Remap { from: r.get("from")?.scalar()?.to_owned(), to: r.get("to")?.scalar()?.to_owned(), start: r.start, end: r.end }))
            .collect();
        if lines.len() != list.array().map_or(0, <[_]>::len) {
            return Err(invalid("A look of the game's ability object holds a remap without a material; its looks cannot be carried."));
        }
        let targets: BTreeSet<String> = lines.iter().map(|r| key(&r.to)).collect();
        let sent: BTreeSet<String> = lines.iter().map(|r| key(&r.from)).collect();
        let whole = targets.len() == 1 && !every.is_empty() && every.iter().all(|m| sent.contains(m));
        let left: Vec<&Remap> = lines.iter().filter(|r| !gone.contains(&key(&r.from))).collect();
        if left.len() == lines.len() && !whole {
            continue;
        }
        let tabs = indent_at(text, list.start);
        let mut body = String::new();
        for r in &left {
            body.push_str(&format!("{tabs}\t{},\n", &text[r.start..r.end]));
        }
        if whole {
            let to = &lines[0].to;
            for material in materials {
                body.push_str(&format!("{tabs}\t{{\n{tabs}\t\t_class = \"BaseMaterialRemap\"\n{tabs}\t\tfrom = {}\n{tabs}\t\tto = {}\n{tabs}\t}},\n", quote(material), quote(to)));
            }
        }
        edits.push(Edit { start: list.start, end: list.end, replacement: format!("[\n{body}{tabs}]") });
    }
    if edits.is_empty() {
        return Ok(text.to_owned());
    }
    document.apply(&edits).map_err(|e| invalid(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadlock_components::ability_objects::MeshFacts;

    /// The door's looks as its decompile writes them.
    const LOOKS: &str = "<!-- kv3 -->\n{\n\trootNode = \n\t{\n\t\t_class = \"RootNode\"\n\t\tchildren = \n\t\t[\n\t\t\t{\n\t\t\t\t_class = \"MaterialGroupList\"\n\t\t\t\tchildren = \n\t\t\t\t[\n\t\t\t\t\t{\n\t\t\t\t\t\t_class = \"DefaultMaterialGroup\"\n\t\t\t\t\t\tname = \"default\"\n\t\t\t\t\t\tremaps = [  ]\n\t\t\t\t\t},\n\t\t\t\t\t{\n\t\t\t\t\t\t_class = \"MaterialGroup\"\n\t\t\t\t\t\tname = \"preview_good\"\n\t\t\t\t\t\tremaps = \n\t\t\t\t\t\t[\n\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t_class = \"BaseMaterialRemap\"\n\t\t\t\t\t\t\t\tfrom = \"m/wood.vmat\"\n\t\t\t\t\t\t\t\tto = \"m/preview.vmat\"\n\t\t\t\t\t\t\t},\n\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t_class = \"BaseMaterialRemap\"\n\t\t\t\t\t\t\t\tfrom = \"m/portal.vmat\"\n\t\t\t\t\t\t\t\tto = \"m/preview.vmat\"\n\t\t\t\t\t\t\t},\n\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t_class = \"BaseMaterialRemap\"\n\t\t\t\t\t\t\t\tfrom = \"m/brick.vmat\"\n\t\t\t\t\t\t\t\tto = \"m/preview.vmat\"\n\t\t\t\t\t\t\t},\n\t\t\t\t\t\t]\n\t\t\t\t\t},\n\t\t\t\t\t{\n\t\t\t\t\t\t_class = \"MaterialGroup\"\n\t\t\t\t\t\tname = \"door_end\"\n\t\t\t\t\t\tremaps = \n\t\t\t\t\t\t[\n\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t_class = \"BaseMaterialRemap\"\n\t\t\t\t\t\t\t\tfrom = \"m/wood.vmat\"\n\t\t\t\t\t\t\t\tto = \"m/wood_b.vmat\"\n\t\t\t\t\t\t\t},\n\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t_class = \"BaseMaterialRemap\"\n\t\t\t\t\t\t\t\tfrom = \"m/portal.vmat\"\n\t\t\t\t\t\t\t\tto = \"m/portal_blue.vmat\"\n\t\t\t\t\t\t\t},\n\t\t\t\t\t\t]\n\t\t\t\t\t},\n\t\t\t\t]\n\t\t\t},\n\t\t]\n\t}\n}\n";

    fn door() -> ModelFacts {
        let mesh = |materials: &[&str]| MeshFacts { lod_mask: 255, materials: materials.iter().map(|m| (*m).to_owned()).collect(), bounds: None };
        ModelFacts {
            mesh_groups: vec!["default_@0_#&door_on".into(), "default_@1_#&door_off".into()],
            mesh_group_masks: vec![1, 3, 3],
            default_mesh_group_mask: Some(1),
            mesh_names: vec!["leaves".into(), "portal".into(), "frame".into()],
            mesh_bindings: vec![vec!["hinge_r".into(), "hinge_l".into()], vec!["root".into()], vec!["root".into()]],
            mixed_mesh_bindings: true,
            meshes: vec![mesh(&["m/wood.vmat"]), mesh(&["m/portal.vmat"]), mesh(&["m/brick.vmat", "m/wood.vmat"])],
            ..Default::default()
        }
    }
    /// Each look's remaps as (from, to).
    fn remaps(text: &str) -> Vec<(String, Vec<(String, String)>)> {
        let doc = Document::parse(text).unwrap();
        doc.objects(Some("MaterialGroup"))
            .iter()
            .map(|g| {
                let name = g.get("name").and_then(|n| n.scalar()).unwrap_or_default().to_owned();
                let lines = g.get("remaps").and_then(|r| r.array()).unwrap_or(&[]).iter().map(|r| (r.get("from").unwrap().scalar().unwrap().to_owned(), r.get("to").unwrap().scalar().unwrap().to_owned())).collect();
                (name, lines)
            })
            .collect()
    }
    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect()
    }

    #[test]
    fn with_the_frame_the_whole_object_looks_take_the_users_materials_and_the_variant_look_does_not() {
        let mine = ["o/one.vmat".to_owned(), "o/two.vmat".to_owned()];
        let out = looks(LOOKS, &mine, &door(), true).unwrap();
        // Wood and brick are drawn only where the user's model stands: their remaps go.
        assert_eq!(
            remaps(&out),
            vec![
                ("preview_good".to_owned(), pairs(&[("m/portal.vmat", "m/preview.vmat"), ("o/one.vmat", "m/preview.vmat"), ("o/two.vmat", "m/preview.vmat")])),
                ("door_end".to_owned(), pairs(&[("m/portal.vmat", "m/portal_blue.vmat")])),
            ]
        );
        // The default look is untouched, and the remaps kept keep their text.
        assert!(out.contains("remaps = [  ]"));
        assert!(Document::parse(&out).is_ok());
    }

    #[test]
    fn without_the_frame_the_whole_object_looks_add_the_users_materials_and_keep_the_games() {
        let mine = ["o/one.vmat".to_owned()];
        let out = looks(LOOKS, &mine, &door(), false).unwrap();
        // The frame's trim still draws the wood: every remap of the game's stays.
        assert_eq!(
            remaps(&out),
            vec![
                ("preview_good".to_owned(), pairs(&[("m/wood.vmat", "m/preview.vmat"), ("m/portal.vmat", "m/preview.vmat"), ("m/brick.vmat", "m/preview.vmat"), ("o/one.vmat", "m/preview.vmat")])),
                ("door_end".to_owned(), pairs(&[("m/wood.vmat", "m/wood_b.vmat"), ("m/portal.vmat", "m/portal_blue.vmat")])),
            ]
        );
        // The variant look is left byte for byte.
        let end = |t: &str| t[t.find("name = \"door_end\"").unwrap()..].to_owned();
        assert_eq!(end(&out), end(LOOKS));
    }

    #[test]
    fn a_look_that_misses_a_material_is_a_variant_and_an_object_without_a_frame_is_refused() {
        let mut facts = door();
        facts.meshes[1].materials = vec!["m/glass.vmat".into()];
        // The preview look no longer sends every drawn material to one material: no user line added.
        let out = looks(LOOKS, &["o/one.vmat".to_owned()], &facts, false).unwrap();
        assert_eq!(out, LOOKS);
        let mut plain = door();
        plain.meshes[2].materials = vec!["m/brick.vmat".into()];
        assert!(looks(LOOKS, &["o/one.vmat".to_owned()], &plain, true).is_err());
    }
}
