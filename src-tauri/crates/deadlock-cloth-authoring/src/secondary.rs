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
/// skeleton, or on the twin of one that the model's own arms add
/// (`deadlock_preparation::own_arms`).
pub(crate) fn arm_anchor(anchor: &str) -> bool {
    let anchor = anchor.strip_prefix(deadlock_preparation::own_arms::PREFIX).unwrap_or(anchor);
    ["arm_upper_", "arm_lower_", "hand_"].iter().any(|p| anchor.starts_with(p))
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
pub fn reviewed_groups(d: &Dmx, roots: &[String], source: &SourceBinding) -> Result<Vec<Group>> {
    reviewed_groups_with(d, roots, source, &BTreeSet::new())
}
/// [`reviewed_groups`] for a model prepared with its own arms: a group may hang
/// from exactly one of `twins` (the stored plan's twins, [`own_arm_twins`]),
/// which are added bones; no other added bone may be a group's anchor.
pub fn reviewed_groups_with(d: &Dmx, roots: &[String], source: &SourceBinding, twins: &BTreeSet<String>) -> Result<Vec<Group>> {
    if roots.is_empty() || roots.iter().collect::<BTreeSet<_>>().len() != roots.len() {
        return Err(invalid(format!("Select 1–{MAX_KEPT_GROUPS} unique reviewed secondary groups.")));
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
    let mut occupied = BTreeSet::new();
    let mut groups = vec![];
    for source_root in roots {
        // A root the compiler would have merged with another bone carries a suffix
        // (deadlock_preparation::secondary_bones::exported_names).
        let plain = format!("{PREFIX}{source_root}");
        let distinct = deadlock_preparation::secondary_bones::distinct_name(source_root);
        let name = if lookup.contains_key(plain.as_str()) { plain } else { distinct };
        let &root=lookup.get(name.as_str()).ok_or_else(||invalid(format!("The prepared model has no moving-part bones for {source_root}. If you changed moving parts or breast motion, convert again in Model preparation and click Use prepared model; otherwise enable Keep existing physics bones and convert.")))?;
        let parent = sk.parents[root];
        if parent < 0 || (allowed.contains(&sk.names[parent as usize]) && !twins.contains(&sk.names[parent as usize])) {
            return Err(invalid(
                "Secondary groups must attach directly to a verified original body anchor.",
            ));
        }
        let mut pending = vec![root];
        let mut branch = vec![];
        while let Some(at) = pending.pop() {
            if !allowed.contains(&sk.names[at]) || !occupied.insert(at) || occupied.len() > MAX_KEPT_BONES {
                return Err(invalid(format!(
                    "Secondary groups overlap, include a body bone or exceed {MAX_KEPT_BONES} bones."
                )));
            }
            branch.push(sk.names[at].clone());
            pending.extend(children[at].iter().rev());
        }
        let used = branch
            .iter()
            .filter(|n| weighted.contains(*n))
            .cloned()
            .collect::<Vec<_>>();
        if used.is_empty() {
            return Err(invalid(format!(
                "Secondary group has no weighted mesh: {source_root}"
            )));
        }
        groups.push(Group {
            source_root: source_root.clone(),
            root: name,
            anchor: sk.names[parent as usize].clone(),
            bones: branch,
            weighted_bones: used,
        });
    }
    // The last line of defence behind Prepare model's review, with its message
    // (the anchors here are the hero bones the review names).
    if let Some(problem) = too_many_groups(&groups) { return Err(invalid(problem)); }
    Ok(groups)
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
pub const PRESERVE_OFF: &str = "Automatic secondary motion moves the hair, cloth and tail bones kept from your model's rig, but Keep existing physics bones is off. In Model preparation, turn it on, click Convert, then Use prepared model, and Analyze again.";
/// The model in use carries no kept rig bones in the meshes chosen for the
/// build. (Kept bones only in meshes left out of the build are reported by
/// Analyze as a Mesh mapping review instead.)
pub const NO_MOVING_PART_BONES: &str = "The model in use has no moving-part bones kept from your rig, so automatic secondary motion has nothing to move. If you turned on Keep existing physics bones after converting, click Convert and then Use prepared model in Model preparation, and Analyze again. Clothes weighted only to body bones have no bones of their own to move.";
/// Roots in the Physics page's choices (`customization.secondary_motion`: roots,
/// profiles, part types) that the preparation does not keep (`physics_roots`),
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
        .chain(cfg.part_kinds.iter().flat_map(|m| m.keys()));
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
    let groups = reviewed_groups_with(d, roots, source, &twins)?;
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
    let long_skirt = if effective == "automatic" {
        crate::long_skirt::analyze(d, &groups, &mut parts, &part_choices, cancel)?
    } else { None };
    let attachments=if effective=="automatic" {
        crate::attachments::analyze(d,&groups,&parts,&part_choices,&profiles,long_skirt.as_ref(),cancel)?
    } else {None};
    let hair_bind = surface::binds(d)?.skeleton;
    let hair_state = transforms::bind_state(&hair_bind)?;
    let hair_motion = if effective == "automatic" {
        let mut report = HairMotion {
            policy: crate::hair_motion::POLICY.into(),
            shared_profile_groups: vec![], custom_profile_groups: vec![], review_groups: vec![],
            length_adjusted_groups: vec![],
            jump_protected_groups: vec![],
        };
        for (part, group) in parts.iter().zip(&groups).filter(|(p,_)| p.kind == crate::parts::Kind::Hair) {
            if part.weighted_chain.len() < 2 || part.chain_length_inches <= 1e-4 {
                report.review_groups.push(part.root.clone());
            } else if profiles.contains_key(&part.root) {
                report.custom_profile_groups.push(part.root.clone());
            } else {
                report.shared_profile_groups.push(part.root.clone());
                // Every strand gets jump protection; only long ones a lower pull.
                if let Some(reference) = crate::hair_motion::reference(group, part, &hair_bind, &hair_state, None) {
                    report.jump_protected_groups.push(crate::hair_limits::plan(group, part, &hair_bind, &hair_state, &reference)?);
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
            let _ = generate_inner(d, &groups, &profiles, &tuning, &springs, Some(&parts), long_skirt.as_ref(), &still, &hero_vertex_sets, &mut preview_nodes, &mut vec![], &mut BTreeMap::new(), cancel);
            (proxy, 900, 786)
        }
        "automatic" => generate_inner(d, &groups, &profiles, &tuning, &springs, Some(&parts), long_skirt.as_ref(), &still, &hero_vertex_sets, &mut preview_nodes, &mut preview_points, &mut travel_before_body, cancel)?,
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
    generate_inner(d,groups,profiles,&BTreeMap::new(),&BTreeMap::new(),None,None,&BTreeSet::new(),&[],&mut vec![],&mut vec![],&mut BTreeMap::new(),cancel)
}
/// Body vertices for strand clearance: skinned at least half to bones outside
/// every moving part. At most 24,000 evenly sampled points.
fn body_points(d:&Dmx,groups:&[Group],cancel:&CancellationToken)->Result<crate::secondary_auto::Body> {
    let bind=surface::binds(d)?;
    let moving:BTreeSet<&str>=groups.iter().flat_map(|g|g.bones.iter().map(String::as_str)).collect();
    let body_joint:Vec<bool>=bind.palette.iter().map(|&i|!moving.contains(d.elements[i].name.as_str())).collect();
    let mut points=vec![];
    for mesh in surface::mesh_data(d)?.values() {
        for (i,(p,(js,ws))) in mesh.positions.iter().zip(mesh.joints.iter().zip(&mesh.weights)).enumerate() {
            if i%4096==0 {cancel.check()?;}
            let share:f64=js.iter().zip(ws).filter(|(j,_)|body_joint.get(**j).copied().unwrap_or(false)).map(|(_,w)|*w).sum();
            if share>=0.5 {points.push(*p);}
        }
    }
    let step=points.len().div_ceil(24_000).max(1);
    Ok(crate::secondary_auto::Body{points:points.into_iter().step_by(step).collect()})
}
fn generate_inner(d:&Dmx,groups:&[Group],profiles:&BTreeMap<String,String>,tuning:&BTreeMap<String,deadlock_project::customization::MotionTuning>,springs:&BTreeMap<String,[f64;3]>,parts:Option<&[crate::parts::Part]>,long_skirt:Option<&crate::long_skirt::Plan>,still:&BTreeSet<String>,hero_sets:&[String],nodes:&mut Vec<PreviewNode>,points:&mut Vec<crate::preview_cloth::PointMotion>,before_body:&mut BTreeMap<String,f64>,cancel:&CancellationToken)->Result<(Vec<u8>,usize,usize)> {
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
    let body=parts.map(|_|body_points(d,groups,cancel)).transpose()?;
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
            let length = norm(sub(position(i), position(sk.parents[i] as usize)));
            if !length.is_finite() || length <= 1e-5 {
                return Err(invalid(format!("Secondary joints share a pivot: {name}")));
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
            let ring=crate::secondary_auto::append_capped(&mut s,group,part,&slots,&lookup,sk,&state,profiles.get(&group.source_root).map(String::as_str),skirt,&mut part_maps,partner,body.as_ref(),&mut caps,&mut body_capped)?;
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
                    .get(&sk.names[sk.parents[i] as usize])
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
    if let Some(plan) = long_skirt { crate::long_skirt::couple(&mut s, &slots, plan)?; }
    let positions = s.points.len();
    let dynamic = s.enabled.iter().filter(|v| **v).count();
    if groups.is_empty() || positions > 3840 || dynamic == 0 {
        return Err(invalid(
            "Secondary proxy is empty or exceeds its bounded capacity.",
        ));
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
