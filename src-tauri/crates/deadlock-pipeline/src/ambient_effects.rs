//! Effects that play on a hero all the time (ambient effects) and hang from a
//! part of the hero that a replacement model removes: a censer at the hip, a
//! cigar, keys on a belt. With the replacement in place the part is gone but
//! its effect still plays where the part was. Extras → Effects offers to hide
//! those effect parts. Decided only from the game's data and the project:
//!
//! - Ambient effects: the hero model's `particle_cfg` game data (each with the
//!   control-point configuration it names in its effect) and the hero
//!   definition's `m_hAmbientParticle` with `m_vecAmbientParticleSettings`.
//! - Where a part of the effect sits: the control point its particles are
//!   created at (the creating initializers and ring waves; no number means
//!   control point 0). A part placed by a skin
//!   snapshot is not placed by an attachment and is never listed.
//! - The attachment's bone, and what that bone carries: the skin of the bone
//!   and of the bones below it in each of the hero's render nodes (a bone that
//!   carries nothing moves with its parent, so the first bone up that carries
//!   something is used, never one the replacement's model is skinned to).
//! - Removed: every hero node carrying it is replaced or disabled by the
//!   project's mesh mapping (a node without a row: carried objects and gun
//!   parts are kept, as the suggested mapping keeps them), and the
//!   replacement's own model has no skin on those bones. The hero's own
//!   pieces a build keeps beside the replacement (a built-in weapon, or a
//!   piece switched on by hand) keep the skin of their own bones.
use crate::carried;
use deadlock_core::{text::casefold, CancellationToken, CoreError, Result};
use deadlock_resource::text::{Document, Node, NodeKind};
use deadlock_resource::{Kind, Value};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// One effect part that sits on a removed part of the hero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AmbientPart {
    /// The effect (its top file), as the Effects page names trees: a
    /// casefolded compiled path (`….vpcf_c`).
    pub tree: String,
    /// The part file.
    pub part: String,
    /// The model attachment the part sits on, and the bone it hangs from.
    pub attachment: String,
    pub bone: String,
}

/// What a render node of the hero becomes with the project's mesh mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeFate {
    /// The game's own geometry stays (`@keep`).
    Kept,
    /// Disabled, or its geometry replaced by the user's meshes.
    Removed,
}

fn scalar(node: &Node) -> Option<String> {
    match &node.kind {
        NodeKind::Scalar { value, .. } => Some(value.clone()),
        NodeKind::Typed { value, .. } => scalar(value),
        _ => None,
    }
}
fn compiled(path: &str) -> String {
    let p = casefold(path);
    if p.ends_with("_c") { p } else { format!("{p}_c") }
}
fn number(v: &Value) -> Option<i64> {
    match v.kind {
        Kind::I64(n) => Some(n),
        Kind::U64(n) => i64::try_from(n).ok(),
        _ => None,
    }
}
fn text<'a>(v: Option<&'a Value>) -> Option<&'a str> {
    v.and_then(|v| v.string().ok()).filter(|s| !s.is_empty())
}

/// An ambient effect and its control points held by attachments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ambient {
    pub effect: String,
    pub attachments: BTreeMap<i64, String>,
}

/// The attachments a control-point configuration of `top` (the effect's top
/// file) names, by control point.
pub fn configuration(top: &Value, name: &str) -> BTreeMap<i64, String> {
    let mut out = BTreeMap::new();
    for config in top.get("m_controlPointConfigurations").and_then(|c| c.array().ok()).unwrap_or_default() {
        if config.get("m_name").and_then(|n| n.string().ok()) != Some(name) {
            continue;
        }
        for driver in config.get("m_drivers").and_then(|d| d.array().ok()).unwrap_or_default() {
            if let Some(attachment) = text(driver.get("m_attachmentName")) {
                out.insert(driver.get("m_iControlPoint").and_then(number).unwrap_or(0), attachment.to_owned());
            }
        }
    }
    out
}

/// The control points a part's particles are created at, or
/// `None` when a skin snapshot places them.
pub fn placed_at(part: &Value) -> Option<BTreeSet<i64>> {
    let functions = |key: &str| part.get(key).and_then(|v| v.array().ok()).unwrap_or_default();
    let class = |f: &Value| f.get("_class").and_then(|c| c.string().ok()).unwrap_or("").to_owned();
    if text(part.get("m_hSnapshot")).is_some() && functions("m_Initializers").iter().any(|f| class(f).contains("Snapshot")) {
        return None;
    }
    let mut out = BTreeSet::new();
    // A position lock only makes particles follow a control point after they are created (often
    // the hero's origin, control point 0, while the smoke is created at an attachment): not placing.
    let placing = functions("m_Initializers").iter().filter(|f| { let c = class(f); c.starts_with("C_INIT_Create") || c == "C_INIT_RingWave" });
    for f in placing {
        let at = f.get("m_nControlPointNumber").and_then(number)
            .or_else(|| f.get("m_TransformInput").map(|t| t.get("m_nControlPoint").and_then(number).unwrap_or(0)))
            .unwrap_or(0);
        out.insert(at);
    }
    Some(out)
}

/// The hero's ambient effects: from the model's game data (`model`, the
/// decompiled model text) and from the hero definition (`definition`, the
/// hero's record of `scripts/heroes.vdata`). `effect_top` reads an effect's
/// top file.
pub fn ambient(model: &Document, definition: Option<&Value>, effect_top: &dyn Fn(&str) -> Option<Value>) -> Vec<Ambient> {
    let mut out = vec![];
    for data in model.objects(Some("GenericGameData")) {
        if data.get("game_class").and_then(scalar).as_deref() != Some("particle_cfg") {
            continue;
        }
        let keys = data.get("game_keys");
        let Some(effect) = keys.and_then(|k| k.get("name")).and_then(scalar).filter(|p| !p.is_empty()) else { continue };
        let config = keys.and_then(|k| k.get("config")).and_then(scalar).unwrap_or_default();
        let attachments = effect_top(&compiled(&effect)).map(|top| configuration(&top, &config)).unwrap_or_default();
        out.push(Ambient { effect: compiled(&effect), attachments });
    }
    if let Some(record) = definition {
        if let Some(effect) = text(record.get("m_hAmbientParticle")) {
            let attachments = record.get("m_vecAmbientParticleSettings").and_then(|v| v.array().ok()).unwrap_or_default().iter()
                .filter_map(|s| Some((s.get("m_nCP").and_then(number).unwrap_or(0), text(s.get("m_strAttachmentName"))?.to_owned())))
                .collect();
            out.push(Ambient { effect: compiled(effect), attachments });
        }
    }
    out
}

/// The hero's skeleton as the decompiled meshes hold it: bone → parent.
pub type Parents = BTreeMap<String, Option<String>>;

fn below(parents: &Parents, bone: &str) -> BTreeSet<String> {
    let mut set = BTreeSet::from([bone.to_owned()]);
    loop {
        let more: Vec<String> = parents.iter().filter(|(b, p)| !set.contains(*b) && p.as_ref().is_some_and(|p| set.contains(p))).map(|(b, _)| b.clone()).collect();
        if more.is_empty() {
            return set;
        }
        set.extend(more);
    }
}

/// Whether the effect parts on `bone` lose what they decorate: see the module
/// comment. `weights` is the skin per bone of every base render node,
/// `fate` what the mapping does with a node, `covered` the bones the
/// replacement's own model is skinned to.
pub fn removed(bone: &str, parents: &Parents, weights: &BTreeMap<String, BTreeMap<String, f64>>, fate: &dyn Fn(&str) -> NodeFate, covered: &BTreeSet<String>) -> bool {
    let mut at = bone.to_owned();
    loop {
        let subtree = below(parents, &at);
        if subtree.iter().any(|b| covered.contains(b)) {
            return false;
        }
        let carriers: Vec<&String> = weights.iter().filter(|(_, w)| w.iter().any(|(b, v)| *v > 0. && subtree.contains(b))).map(|(n, _)| n).collect();
        if !carriers.is_empty() {
            return carriers.iter().all(|n| fate(n) == NodeFate::Removed);
        }
        match parents.get(&at).cloned().flatten() {
            Some(parent) => at = parent,
            None => return false,
        }
    }
}

/// The skin per node with the hero's own pieces kept beside the replacement
/// (`kept`: node → the pieces' own bones, `built_in::kept_piece_bones`) moved
/// out of their node into a node of their own; gives the new nodes' names,
/// which the mapping keeps.
pub fn keep_pieces(weights: BTreeMap<String, BTreeMap<String, f64>>, kept: &BTreeMap<String, BTreeSet<String>>) -> (BTreeMap<String, BTreeMap<String, f64>>, BTreeSet<String>) {
    let mut weights = weights;
    let mut names = BTreeSet::new();
    for (node, bones) in kept {
        let Some(skin) = weights.get_mut(node) else { continue };
        let moved: BTreeMap<String, f64> = bones.iter().filter_map(|b| skin.remove(b).map(|w| (b.clone(), w))).collect();
        if moved.is_empty() {
            continue;
        }
        let name = format!("{node}{}", crate::built_in::KEPT_SUFFIX);
        weights.insert(name.clone(), moved);
        names.insert(name);
    }
    (weights, names)
}

/// The effect parts of `ambient` that sit only on removed parts of the hero.
/// `parts` reads an effect's part files (top first, then every child).
pub fn removed_parts(
    ambient: &[Ambient],
    parts: &dyn Fn(&str) -> Vec<(String, Value)>,
    attachment_bones: &BTreeMap<String, String>,
    is_removed: &dyn Fn(&str) -> bool,
) -> Vec<AmbientPart> {
    let mut out = vec![];
    for effect in ambient {
        if effect.attachments.is_empty() {
            continue;
        }
        for (path, value) in parts(&effect.effect) {
            let Some(at) = placed_at(&value) else { continue };
            let on: Vec<(&String, &String)> = at.iter().filter_map(|cp| effect.attachments.get(cp)).filter_map(|a| attachment_bones.get(a).map(|b| (a, b))).collect();
            // Placed only on attachments, and every one of them removed.
            if on.is_empty() || on.len() != at.len() || !on.iter().all(|(_, bone)| is_removed(bone)) {
                continue;
            }
            for (attachment, bone) in on {
                out.push(AmbientPart { tree: effect.effect.clone(), part: compiled(&path), attachment: attachment.clone(), bone: bone.clone() });
            }
        }
    }
    out
}

/// The part files of an effect from the game archive: the top and every child, depth first.
pub fn effect_parts(archive: &deadlock_vpk::Vpk, top: &str) -> Vec<(String, Value)> {
    let read = |path: &str| archive.read(&compiled(path)).ok().and_then(|raw| deadlock_components::icon_catalog::definition(&raw).ok());
    let mut out = vec![];
    let mut pending = vec![compiled(top)];
    let mut seen = BTreeSet::new();
    while let Some(path) = pending.pop() {
        if !seen.insert(path.clone()) || seen.len() > 512 {
            continue;
        }
        let Some(value) = read(&path) else { continue };
        for child in value.get("m_Children").and_then(|c| c.array().ok()).unwrap_or_default().iter().rev() {
            if let Some(r) = text(child.get("m_ChildRef")) {
                pending.push(compiled(r));
            }
        }
        out.push((path, value));
    }
    out
}

/// The hero definition record whose model is `model` (`models/…/x.vmdl`).
pub fn hero_record(archive: &deadlock_vpk::Vpk, model: &str) -> Option<Value> {
    let raw = archive.read("scripts/heroes.vdata_c").ok()?;
    let doc = deadlock_components::icon_catalog::definition(&raw).ok()?;
    let rows = doc.object().ok()?;
    let want = casefold(model).trim_end_matches("_c").to_owned();
    rows.iter().find(|(_, r)| text(r.get("m_strModelName")).map(|m| casefold(m).trim_end_matches("_c").to_owned()) == Some(want.clone())).map(|(_, r)| r.clone())
}

/// Everything above for one project: the hero's decompiled sources `base`
/// with its model `model`, the game archive, the project's mesh mapping and
/// the bones the replacement model is skinned to (`covered`) and the own bones
/// of the hero's pieces the build keeps beside it per node (`kept`, see
/// `kept_bones`), both read only when the hero has an ambient effect on an
/// attachment. Empty when the hero has no ambient effect on a removed part.
pub fn for_hero(
    archive: &deadlock_vpk::Vpk,
    base: &Path,
    model: &str,
    mapping: &BTreeMap<String, deadlock_project::MeshMapping>,
    covered: impl FnOnce() -> Result<BTreeSet<String>>,
    kept: impl FnOnce(&str) -> Result<BTreeMap<String, BTreeSet<String>>>,
    cancel: &CancellationToken,
) -> Result<Vec<AmbientPart>> {
    let text = std::fs::read_to_string(deadlock_core::safety::inside(base, model)?).map_err(|e| CoreError::io("Read the hero's model source", e))?;
    let document = Document::parse(text.as_str()).map_err(|e| CoreError::Integrity(e.to_string()))?;
    let read_top = |path: &str| archive.read(path).ok().and_then(|raw| deadlock_components::icon_catalog::definition(&raw).ok());
    let found = ambient(&document, hero_record(archive, model).as_ref(), &read_top);
    if found.iter().all(|a| a.attachments.is_empty()) {
        return Ok(vec![]);
    }
    let mut attachment_bones = BTreeMap::new();
    for a in document.objects(Some("Attachment")) {
        if let (Some(name), Some(bone)) = (a.get("name").and_then(scalar), a.get("parent_bone").and_then(scalar)) {
            attachment_bones.insert(name, bone);
        }
    }
    cancel.check()?;
    let (weights, weapon) = carried::node_weights(base, &document, cancel)?;
    let kept_by_default: BTreeSet<String> = carried::classify(&carried::switched(&document), &weights, &weapon)
        .into_iter().filter(|p| p.verdict == carried::Verdict::Carried).map(|p| p.node)
        .chain(carried::gun_parts(&weights, &weapon)).collect();
    // The hero's own pieces kept beside the replacement keep what hangs from their bones.
    let (weights, kept_nodes) = keep_pieces(weights, &kept(&text)?);
    let fate = |node: &str| -> NodeFate {
        if kept_nodes.contains(node) {
            return NodeFate::Kept;
        }
        match mapping.get(node) {
            Some(deadlock_project::MeshMapping::One(v)) if v == deadlock_model::KEEP => NodeFate::Kept,
            Some(_) => NodeFate::Removed,
            None if kept_by_default.contains(node) => NodeFate::Kept,
            None => NodeFate::Removed,
        }
    };
    let parents = skeleton(base, &document, cancel)?;
    let covered = covered()?;
    let is_removed = |bone: &str| removed(bone, &parents, &weights, &fate, &covered);
    Ok(removed_parts(&found, &|top| effect_parts(archive, top), &attachment_bones, &is_removed))
}

/// The own bones of the hero's pieces a build of `project` keeps beside its
/// meshes, per base node: the pieces of the hero model `text` (decompiled
/// sources in `base`) as Analyze finds them, with the animation graphs of the
/// game archive `pak` and the project's fitted gun (prepared model `dmx`), and
/// the project's piece choices.
pub fn kept_bones(base: &Path, text: &str, pak: &Path, compiled: Option<&[u8]>, project: &deadlock_project::Project, dmx: &Path, cancel: &CancellationToken) -> Result<BTreeMap<String, BTreeSet<String>>> {
    let dmx = deadlock_dmx::Dmx::load_with_cancel(dmx, cancel).map_err(deadlock_dmx::DmxError::into_core)?;
    let (pieces, _) = crate::built_in::analyze(base, text, Some(pak), compiled, &crate::built_in::fitted_gun_bones(project, &dmx), cancel)?;
    Ok(crate::built_in::kept_piece_bones(&pieces, &project.meshes, &project.mesh_pieces))
}

/// Bone → parent from the hero's first readable render mesh file.
fn skeleton(base: &Path, document: &Document, cancel: &CancellationToken) -> Result<Parents> {
    for node in document.objects(Some("RenderMeshFile")) {
        let Some(file) = node.get("filename").and_then(scalar) else { continue };
        cancel.check()?;
        let Ok(path) = deadlock_core::safety::inside(base, &file) else { continue };
        let Ok(dmx) = deadlock_dmx::Dmx::load_with_cancel(&path, cancel) else { continue };
        if let Ok(read) = deadlock_skeleton::skinning::bone_weights(&dmx) {
            return Ok(read.parents);
        }
    }
    Ok(Parents::new())
}

/// The bones a model file (the prepared replacement DMX) carries skin on.
pub fn skinned_bones(dmx: &Path, cancel: &CancellationToken) -> Result<BTreeSet<String>> {
    let dmx = deadlock_dmx::Dmx::load_with_cancel(dmx, cancel).map_err(deadlock_dmx::DmxError::into_core)?;
    let read = deadlock_skeleton::skinning::bone_weights(&dmx).map_err(|e| CoreError::Integrity(e.to_string()))?;
    Ok(read.meshes.values().flat_map(|w| w.iter().filter(|(_, v)| **v > 0.).map(|(b, _)| b.clone())).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadlock_resource::Value;
    fn v(kind: Kind) -> Value { Value::new(kind) }
    fn s(text: &str) -> Value { v(Kind::String(text.into())) }
    fn n(value: i64) -> Value { v(Kind::I64(value)) }
    fn obj(rows: Vec<(&str, Value)>) -> Value { v(Kind::Object(rows.into_iter().map(|(k, x)| (k.to_owned(), x)).collect())) }
    fn arr(rows: Vec<Value>) -> Value { v(Kind::Array(rows)) }
    /// A part created in a sphere around a transform's control point and held there.
    fn part_at(cp: Option<i64>) -> Value {
        let input = match cp { Some(c) => obj(vec![("m_nControlPoint", n(c))]), None => obj(vec![]) };
        obj(vec![
            ("m_Initializers", arr(vec![obj(vec![("_class", s("C_INIT_CreateWithinSphereTransform")), ("m_TransformInput", input)]), obj(vec![("_class", s("C_INIT_InitFloat")), ("m_InputValue", obj(vec![("m_nControlPoint", n(3))]))])])),
            ("m_Operators", arr(vec![obj(vec![("_class", s("C_OP_AttractToControlPoint")), ("m_nControlPoint", n(3))])])),
        ])
    }
    #[test]
    fn a_part_is_placed_by_the_control_points_that_create_it() {
        assert_eq!(placed_at(&part_at(Some(2))), Some(BTreeSet::from([2])));
        // No number: control point 0. Inputs that only read a control point do not place it.
        assert_eq!(placed_at(&part_at(None)), Some(BTreeSet::from([0])));
        let boxed = obj(vec![("m_Initializers", arr(vec![obj(vec![("_class", s("C_INIT_CreateWithinBox")), ("m_nControlPointNumber", n(1))])])),
            ("m_Operators", arr(vec![obj(vec![("_class", s("C_OP_PositionLock"))])]))]);
        // A position lock (here on control point 0) only makes particles follow after they are created.
        assert_eq!(placed_at(&boxed), Some(BTreeSet::from([1])));
        // A skin snapshot places it: not an attachment.
        let snap = obj(vec![("m_hSnapshot", s("particles/x.vsnap")), ("m_Initializers", arr(vec![obj(vec![("_class", s("C_INIT_InitSkinnedPositionFromCPSnapshot"))])]))]);
        assert_eq!(placed_at(&snap), None);
        // Nothing that places particles (a part that only moves control points).
        assert_eq!(placed_at(&obj(vec![])), Some(BTreeSet::new()));
    }
    #[test]
    fn a_configuration_names_its_attachments_by_control_point() {
        let top = obj(vec![("m_controlPointConfigurations", arr(vec![
            obj(vec![("m_name", s("other")), ("m_drivers", arr(vec![obj(vec![("m_iControlPoint", n(1)), ("m_attachmentName", s("wrong"))])]))]),
            obj(vec![("m_name", s("preview")), ("m_drivers", arr(vec![obj(vec![("m_entityName", s("self"))]), obj(vec![("m_iControlPoint", n(1)), ("m_attachmentName", s("lamp_fx"))]), obj(vec![("m_iControlPoint", n(2)), ("m_attachmentName", s("mouth_fx"))])]))]),
        ]))]);
        assert_eq!(configuration(&top, "preview"), BTreeMap::from([(1, "lamp_fx".to_owned()), (2, "mouth_fx".to_owned())]));
    }
    fn rig() -> (Parents, BTreeMap<String, BTreeMap<String, f64>>) {
        let parents: Parents = [("pelvis", None), ("spine", Some("pelvis")), ("head", Some("spine")), ("lamp", Some("pelvis")), ("lamp_tip", Some("lamp")), ("pipe", Some("head")), ("weapon", Some("spine"))]
            .into_iter().map(|(b, p)| (b.to_owned(), p.map(str::to_owned))).collect();
        let w = |rows: &[(&str, f64)]| rows.iter().map(|(b, x)| ((*b).to_owned(), *x)).collect::<BTreeMap<_, _>>();
        let weights = BTreeMap::from([
            ("body".to_owned(), w(&[("pelvis", 9.), ("spine", 9.), ("head", 9.), ("lamp", 3.)])),
            ("pipe".to_owned(), w(&[("pipe", 2.)])),
            ("gun".to_owned(), w(&[("weapon", 5.)])),
        ]);
        (parents, weights)
    }
    #[test]
    fn a_bone_is_removed_when_every_part_carrying_it_goes_and_the_replacement_has_nothing_there() {
        let (parents, weights) = rig();
        let covered = BTreeSet::from(["pelvis".to_owned(), "spine".to_owned(), "head".to_owned()]);
        let default = |node: &str| if node == "gun" { NodeFate::Kept } else { NodeFate::Removed };
        // A prop in the body mesh, and its tip that carries nothing itself.
        assert!(removed("lamp", &parents, &weights, &default, &covered));
        assert!(removed("lamp_tip", &parents, &weights, &default, &covered));
        // A prop of its own, disabled.
        assert!(removed("pipe", &parents, &weights, &default, &covered));
        // The replacement's own model is there.
        assert!(!removed("head", &parents, &weights, &default, &covered));
        // A kept part.
        assert!(!removed("weapon", &parents, &weights, &default, &covered));
        let keep_pipe = |node: &str| if node == "pipe" || node == "gun" { NodeFate::Kept } else { NodeFate::Removed };
        assert!(!removed("pipe", &parents, &weights, &keep_pipe, &covered));
        // A replacement skinned to the prop's bone keeps it.
        let lamp = BTreeSet::from(["lamp_tip".to_owned()]);
        assert!(!removed("lamp", &parents, &weights, &default, &lamp));
    }
    #[test]
    fn a_kept_piece_of_a_replaced_part_keeps_the_effects_on_its_bones() {
        let (parents, weights) = rig();
        let covered = BTreeSet::from(["pelvis".to_owned(), "spine".to_owned(), "head".to_owned()]);
        let default = |node: &str| if node == "gun" { NodeFate::Kept } else { NodeFate::Removed };
        // The lamp is a piece of the body's mesh kept beside the replacement.
        let kept = BTreeMap::from([("body".to_owned(), BTreeSet::from(["lamp".to_owned()]))]);
        let (split, kept_nodes) = keep_pieces(weights.clone(), &kept);
        let fate = |node: &str| if kept_nodes.contains(node) { NodeFate::Kept } else { default(node) };
        assert!(!removed("lamp", &parents, &split, &fate, &covered));
        assert!(!removed("lamp_tip", &parents, &split, &fate, &covered));
        assert!(removed("pipe", &parents, &split, &fate, &covered));
        // The rest of the body's skin is still the replaced body's.
        assert_eq!(split["body"].get("lamp"), None);
        assert_eq!(split["body"]["pelvis"], 9.);
        // Nothing kept: as before.
        let (same, none) = keep_pieces(weights.clone(), &BTreeMap::new());
        assert_eq!(same, weights);
        assert!(none.is_empty());
        assert!(removed("lamp", &parents, &same, &default, &covered));
    }
    #[test]
    fn a_prepared_model_names_the_skeleton_bones_it_carries_skin_on() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../deadlock-cloth-authoring/tests/fixtures/long_skirt/panels.dmx");
        let bones = skinned_bones(&path, &CancellationToken::new()).unwrap();
        let dmx = deadlock_dmx::Dmx::load_with_cancel(&path, &CancellationToken::new()).unwrap();
        let skeleton = deadlock_skeleton::skinning::bone_weights(&dmx).unwrap().parents;
        assert!(!bones.is_empty());
        assert!(bones.iter().all(|b| skeleton.contains_key(b)), "{bones:?}");
    }
    #[test]
    fn only_parts_placed_on_removed_attachments_alone_are_listed() {
        let ambient = vec![Ambient { effect: "particles/a.vpcf_c".into(), attachments: BTreeMap::from([(1, "lamp_fx".to_owned()), (2, "head_fx".to_owned())]) }];
        let parts = |_: &str| vec![
            ("particles/a.vpcf".to_owned(), obj(vec![])),
            ("particles/a_lamp.vpcf".to_owned(), part_at(Some(1))),
            ("particles/a_head.vpcf".to_owned(), part_at(Some(2))),
            ("particles/a_origin.vpcf".to_owned(), part_at(None)),
        ];
        let bones = BTreeMap::from([("lamp_fx".to_owned(), "lamp".to_owned()), ("head_fx".to_owned(), "head".to_owned())]);
        let found = removed_parts(&ambient, &parts, &bones, &|b| b == "lamp");
        assert_eq!(found, vec![AmbientPart { tree: "particles/a.vpcf_c".into(), part: "particles/a_lamp.vpcf_c".into(), attachment: "lamp_fx".into(), bone: "lamp".into() }]);
        assert!(removed_parts(&ambient, &parts, &bones, &|_| false).is_empty());
    }
}
