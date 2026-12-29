//! Body-relative long garments, joined only where the rendered fabric joins.
//! Names, column numbering and proximity alone never authorize a seam.
use crate::{
    invalid, parts::{Kind, Part}, secondary::Group, surface,
    surface_geometry::{cross, dot, norm, sub, Surface}, Result,
};
use deadlock_core::CancellationToken;
use deadlock_dmx::Dmx;
use deadlock_skeleton::transforms;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub const POLICY: &str = "surface-fitted-long-skirt-v7";
/// A panel that is a long skirt on its own reaches at least this far below the
/// pelvis and spans at least this much (torso lengths, head to pelvis), in its
/// weighted joints and in its visible fabric. Until October 2026 it was 0.5 and
/// 0.65, which a skirt ending at mid-thigh (on one MMD model) just missed.
pub const SKIRT_REACH: f64 = 0.45;
pub const SKIRT_SPAN: f64 = 0.6;
/// A shorter panel joins the skirt when it reaches and spans this much and
/// shares mesh, panel by panel, with a panel that qualifies on its own.
pub const JOINED_REACH: f64 = 0.4;
pub const JOINED_SPAN: f64 = 0.5;
/// A panel's highest weighted joint lies within this many torso lengths of
/// the pelvis, above or below it: the waist band. 0.35 lets in a cape
/// modelled flared from the waist, whose panel tops sit 0.27–0.33 above the
/// pelvis; shoulder capes start far higher.
pub const WAIST_BAND: f64 = 0.35;
/// A panel whose weighted root-to-tip line is at least this many degrees from
/// straight down at rest is modelled flared (a cape spread out from the
/// waist); long skirts hanging as they are modelled stay well below it.
pub const FLARED_DEGREES: f64 = 30.;
/// A flared panel's joints may travel this share of their distance to where
/// they would hang straight down from the panel's root (measured along the
/// bones), so gravity can bring the panel down.
pub const FLARED_HANG_SHARE: f64 = 0.8;

#[derive(Debug, Serialize)]
pub struct SkirtGroup {
    pub root: String,
    pub weighted_height_inches: f64,
    pub torso_length_inches: f64,
    pub supporting_positions: usize,
    pub travel_radius_by_bone: BTreeMap<String, f64>,
    #[serde(skip)]
    pub(crate) coordinates: BTreeMap<String, f64>,
    #[serde(skip)]
    pub(crate) widths: BTreeMap<String, [f64;3]>,
    /// Each joint's travel before the body capped it, where the body did
    /// (for the Fine-tune page's note; never serialized: the plan is hashed).
    #[serde(skip)]
    pub(crate) travel_before_body: BTreeMap<String, f64>,
    /// A sheet column's own values (goal, drag, gravity) by bone (`sheets.rs`);
    /// `None` for a long skirt.
    #[serde(skip)]
    pub(crate) sheet_values: Option<BTreeMap<String, [f64; 3]>>,
}
#[derive(Debug, Serialize)]
pub struct Link {
    pub bones: [String; 2],
    pub supporting_render_triangles: usize,
}
#[derive(Debug, Serialize)]
pub struct Plan {
    pub policy: String,
    pub groups: Vec<SkirtGroup>,
    pub links: Vec<Link>,
    /// Four corners, in perimeter order. Both transverse edges have independent
    /// render evidence; both longitudinal edges are immediate skeleton links.
    pub shear_cells: Vec<[String; 4]>,
    pub stretch_tethers: bool,
    pub body_collisions_authored: bool,
    pub proxy_structure: String,
    pub stability: deadlock_cloth::generated::sheet_stability::Plan,
}
impl Plan {
    pub(crate) fn group(&self, root: &str) -> Option<&SkirtGroup> {
        self.groups.iter().find(|g| g.root == root)
    }
}
/// Degrees between the line from `top` to `tip` and straight down (the model's
/// z axis); 0 for a line of no length.
fn degrees_from_down(top: [f64; 3], tip: [f64; 3]) -> f64 {
    let d = sub(tip, top);
    let l = norm(d);
    if l > 1e-6 { (-d[2] / l).clamp(-1., 1.).acos().to_degrees() } else { 0. }
}
/// A joint's travel on a panel standing `flare` degrees from straight down,
/// `to_hang` inches from where it would hang: unchanged below
/// [`FLARED_DEGREES`], else at least [`FLARED_HANG_SHARE`] of that distance.
fn flared_travel(travel: f64, flare: f64, to_hang: f64) -> f64 {
    if flare >= FLARED_DEGREES { travel.max(FLARED_HANG_SHARE * to_hang) } else { travel }
}
/// A flared panel joint's travel: `flared` (toward its hang), except where
/// the way to the hang meets the body above the hip joints, where no collider
/// holds the cloth out of the waist (`contact`: how far along the way, and
/// whether that point is above the hips): then only up to that point less
/// [`crate::body_colliders::CLEARANCE`], never below the body-capped `capped`.
fn waist_held_travel(capped: f64, flared: f64, contact: Option<(f64, bool)>) -> f64 {
    match contact {
        Some((along, true)) => flared.min(along - crate::body_colliders::CLEARANCE).max(capped),
        _ => flared,
    }
}
/// The flare a panel's travel is measured with: its rest angle `rest`
/// (degrees from straight down), or at least [`FLARED_DEGREES`] when its
/// highest weighted joint `top` lies above the waist band of a body `torso`
/// long (only the chest gate lets such a panel in).
fn panel_flare(rest: f64, top: f64, torso: f64) -> f64 {
    if top > torso * WAIST_BAND { rest.max(FLARED_DEGREES) } else { rest }
}
/// Whether a panel whose highest weighted joint is `top` above the pelvis
/// (negative below) starts in the waist band of a body `torso` long.
fn in_waist_band(top: f64, torso: f64) -> bool {
    top.abs() <= torso * WAIST_BAND
}
/// The chest gate (`deadlock_preparation::cloak_rules`, switched on): the
/// highest top, in torso lengths above the pelvis, a group may start at and
/// still be a long skirt when it hangs from a body bone that carries the arms
/// (`carries_arms`; never the neck or head) standing `anchor_share` torso
/// lengths above the pelvis, above the waist band. Only cloth, or a group the
/// user chose as a long skirt; never an unidentified accessory. `None` keeps
/// the waist band.
fn chest_gate_top(open: bool, kind: Kind, carries_arms: bool, anchor_share: f64) -> Option<f64> {
    use deadlock_preparation::cloak_rules::CHEST_GATE_MARGIN;
    (open && matches!(kind, Kind::Cloth | Kind::LongSkirt) && carries_arms && anchor_share > WAIST_BAND)
        .then_some(anchor_share + CHEST_GATE_MARGIN)
}
/// Whether a top `top` above the pelvis starts where a long skirt may start:
/// in the waist band, or with a chest gate (`gate`, torso lengths) between the
/// band's lower edge and the gate.
fn starts_in_band(top: f64, torso: f64, gate: Option<f64>) -> bool {
    match gate {
        Some(bound) => top > -torso * WAIST_BAND && top <= torso * bound,
        None => in_waist_band(top, torso),
    }
}
fn pair(a: usize, b: usize) -> (usize, usize) {
    if a < b { (a, b) } else { (b, a) }
}

pub(crate) fn analyze(
    d: &Dmx, groups: &[Group], parts: &mut [Part],
    overrides: &BTreeMap<String, String>, cancel: &CancellationToken,
) -> Result<Option<Plan>> {
    let bind = surface::binds(d)?;
    let sk = &bind.skeleton;
    let state = transforms::bind_state(sk)?;
    let lookup = sk.indices();
    let hero = deadlock_preparation::hero_bones::HeroBones::new(sk);
    let named = |n: &str| hero.any_case(n);
    let explicit = overrides.values().any(|v| v == "long_skirt");
    let missing = || invalid("Long-skirt support needs a waist-height garment with connected weighted panels and head/pelvis landmarks. Choose Cloth for an independent piece.");
    let (Some(head), Some(pelvis)) = (named("head"), named("pelvis")) else {
        return if explicit { Err(missing()) } else { Ok(None) };
    };
    let pos = |i: usize| std::array::from_fn(|r| state.world[i][r][3]);
    let torso_vector = sub(pos(head), pos(pelvis));
    let torso = norm(torso_vector);
    if !torso.is_finite() || torso <= 1e-4 {
        return if explicit { Err(missing()) } else { Ok(None) };
    }
    let up = torso_vector.map(|v| v / torso);
    let height = |p| dot(sub(p, pos(pelvis)), up);
    let mut body = BTreeSet::new();
    let mut at = head as i32;
    while at >= 0 {
        body.insert(at as usize);
        if at as usize == pelvis { break; }
        at = sk.parents[at as usize];
    }
    if !body.contains(&pelvis) { return if explicit { Err(missing()) } else { Ok(None) }; }
    // The chest gate: the body bones that carry the arms are those from the
    // pelvis up to the lower of the two bones the upper arms hang from.
    let open = deadlock_preparation::cloak_rules::switches().chest_gate;
    let mut arm_carriers = BTreeSet::new();
    if open {
        let carrier = |arm: &str| {
            let mut at = hero.bone(arm)? as i32;
            while at >= 0 && !body.contains(&(at as usize)) { at = sk.parents[at as usize]; }
            (at >= 0).then_some(at as usize)
        };
        if let (Some(left), Some(right)) = (carrier("arm_upper_L"), carrier("arm_upper_R")) {
            let mut at = (if height(pos(left)) <= height(pos(right)) { left } else { right }) as i32;
            while at >= 0 {
                arm_carriers.insert(at as usize);
                if at as usize == pelvis { break; }
                at = sk.parents[at as usize];
            }
        }
    }
    let gate: Vec<Option<f64>> = groups.iter().zip(parts.iter()).map(|(group, part)| {
        let anchor = *lookup.get(group.anchor.as_str())?;
        chest_gate_top(open, part.kind, arm_carriers.contains(&anchor), height(pos(anchor)) / torso)
    }).collect();
    let mut candidates = BTreeSet::new();
    // Shorter panels (one model's back panel ends higher and starts lower than
    // its neighbors) join the skirt only when they share mesh, directly or
    // through other joining panels, with a panel that qualifies on its own;
    // alone they stay independent cloth.
    let mut shorter = BTreeSet::new();
    let mut extents = BTreeMap::new();
    for (g, (group, part)) in groups.iter().zip(parts.iter()).enumerate() {
        cancel.check()?;
        // A deliberate part choice remains authoritative. An explicit long
        // skirt still needs the same geometric evidence as automatic mode.
        if overrides.get(&group.source_root).is_some_and(|v| v != "long_skirt")
            || !matches!(part.kind, Kind::Cloth | Kind::LongSkirt | Kind::Accessory)
            || (part.kind == Kind::Accessory && !part.review_recommended)
            || !body.contains(&lookup[group.anchor.as_str()])
            || group.weighted_bones.len() < 3 { continue; }
        let heights: Vec<_> = group.weighted_bones.iter().map(|n| height(pos(lookup[n.as_str()]))).collect();
        let top = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let bottom = heights.iter().copied().fold(f64::INFINITY, f64::min);
        // Weighted joints must start near the waist and extend well down the
        // legs. This excludes shoulder capes and upper-body ribbons even when
        // an exporter leaves very long terminal/helper bones on them.
        if starts_in_band(top, torso, gate[g]) && bottom <= -torso * SKIRT_REACH && top - bottom >= torso * SKIRT_SPAN {
            candidates.insert(g);
            extents.insert(g, (top, bottom));
        } else if starts_in_band(top, torso, gate[g]) && bottom <= -torso * JOINED_REACH && top - bottom >= torso * JOINED_SPAN {
            shorter.insert(g);
            extents.insert(g, (top, bottom));
        }
    }
    let mut owner = BTreeMap::<usize,usize>::new();
    for &g in candidates.iter().chain(&shorter) {
        for name in &groups[g].weighted_bones { owner.insert(lookup[name.as_str()],g); }
    }
    let palette: Vec<_> = bind.palette.iter().map(|&e| lookup.get(d.elements[e].name.as_str()).copied()).collect();
    let meshes = surface::mesh_data(d)?;
    let mut samples = vec![vec![]; groups.len()];
    let mut group_faces = BTreeMap::<(usize, usize), usize>::new();
    let mut bone_faces = BTreeMap::<(usize, usize), usize>::new();
    for mesh in meshes.values() {
        let mut memberships = vec![BTreeSet::new(); mesh.positions.len()];
        let mut dominant = vec![None; mesh.positions.len()];
        for (i, point) in mesh.positions.iter().enumerate() {
            if i % 4096 == 0 { cancel.check()?; }
            if !mesh.drawn[i] { continue; }
            let mut totals = BTreeMap::<usize, f64>::new();
            for (&slot, &weight) in mesh.joints[i].iter().zip(&mesh.weights[i]) {
                let Some(bone) = palette.get(slot).copied().flatten() else { continue; };
                if let Some(&g) = owner.get(&bone) {
                    *totals.entry(g).or_default() += weight;
                    if weight >= 0.1 { memberships[i].insert(bone); }
                }
            }
            if let Some((&g, &weight)) = totals.iter().max_by(|a,b| a.1.total_cmp(b.1)) {
                if weight >= 0.5 { samples[g].push(height(*point)); dominant[i] = Some(g); }
            }
        }
        for face in surface::triangles(d, mesh, cancel, None)? {
            let owners: BTreeSet<_> = face.iter().filter_map(|&i| dominant[i]).collect();
            for &a in &owners { for &b in &owners { if a < b { *group_faces.entry((a,b)).or_default() += 1; } } }
            let bones: BTreeSet<_> = face.iter().flat_map(|&i| memberships[i].iter().copied()).collect();
            for &a in &bones { for &b in &bones {
                if a < b { *bone_faces.entry((a,b)).or_default() += 1; }
            } }
        }
    }
    // Require actual visible fabric, not only a misleading long rig. Trim
    // sparse outliers so a distant decoration cannot qualify a short garment.
    let visible = |points: &mut Vec<f64>, reach: f64, span: f64, g: usize| {
        points.sort_by(f64::total_cmp);
        if points.len() < 12 { return false; }
        let low = points[(points.len()-1)*5/100];
        let high = points[(points.len()-1)*95/100];
        high.abs() <= torso * gate[g].unwrap_or(0.35) && low <= -torso * reach && high-low >= torso*span
    };
    // A panel whose joints qualify but whose visible fabric falls short may
    // still join as a shorter panel.
    let joints_only: Vec<usize> = candidates.iter().copied().filter(|&g| !visible(&mut samples[g], SKIRT_REACH, SKIRT_SPAN, g)).collect();
    for g in joints_only { candidates.remove(&g); shorter.insert(g); }
    shorter.retain(|&g| visible(&mut samples[g], JOINED_REACH, JOINED_SPAN, g));
    // Join panel by panel through shared mesh on the same anchor, starting
    // from the panels that qualify on their own.
    loop {
        let joining: Vec<usize> = shorter.iter().copied().filter(|&g| candidates.iter().any(|&c|
            groups[c].anchor == groups[g].anchor && group_faces.get(&pair(c,g)).copied().unwrap_or(0) >= 3)).collect();
        if joining.is_empty() { break; }
        for g in joining { shorter.remove(&g); candidates.insert(g); }
    }
    // Mutual nearest-height matching prevents diagonal braces between every
    // neighboring skin influence. Only independently evidenced mesh neighbors
    // qualify, and no proximity-based connection closes a split or slit.
    let mut closest = BTreeMap::<(usize, usize), (f64, usize)>::new();
    let mut supported = vec![];
    for (&(a,b), &count) in &bone_faces {
        let (ga,gb) = (owner[&a], owner[&b]);
        let delta = (height(pos(a))-height(pos(b))).abs();
        if ga == gb || count < 2 || !candidates.contains(&ga) || !candidates.contains(&gb)
            || groups[ga].anchor != groups[gb].anchor
            || group_faces.get(&pair(ga,gb)).copied().unwrap_or(0) < 3
            || delta > torso * 0.08 || norm(sub(pos(a),pos(b))) < torso*1e-5 { continue; }
        supported.push((a,b,count));
        for (bone, other_group, other) in [(a,gb,b),(b,ga,a)] {
            let entry = closest.entry((bone,other_group)).or_insert((delta,other));
            if (delta,other) < *entry { *entry = (delta,other); }
        }
    }
    let mut links = vec![];
    let mut linked = BTreeSet::new();
    for (a,b,count) in supported {
        let (ga,gb) = (owner[&a],owner[&b]);
        if closest[&(a,gb)].1 != b || closest[&(b,ga)].1 != a { continue; }
        links.push(Link { bones: [sk.names[a].clone(),sk.names[b].clone()], supporting_render_triangles: count });
        linked.extend([ga,gb]);
    }
    for (g,group) in groups.iter().enumerate() {
        if overrides.get(&group.source_root).is_some_and(|v| v == "long_skirt") && !linked.contains(&g) {
            return Err(missing());
        }
    }
    if links.is_empty() { return Ok(None); }
    // How close each skirt joint's own fabric comes to the body: its travel
    // limit is capped so the fabric cannot reach the body (a test model's back
    // panel showed the underwear when walking backwards).
    let moving: BTreeSet<usize> = groups.iter().flat_map(|g| g.bones.iter().map(|n| lookup[n.as_str()])).collect();
    let skirt_joints: BTreeSet<usize> = linked.iter().flat_map(|&g| groups[g].bones.iter().map(|n| lookup[n.as_str()])).collect();
    let gaps = crate::body_colliders::fabric_gaps(d, &moving, &skirt_joints, torso * 0.35, cancel)?;
    // The lower hip joint: below it the hip and thigh colliders hold a
    // flared panel out of the body; above it nothing does.
    let hips = match (named("leg_upper_L"), named("leg_upper_R")) {
        (Some(l), Some(r)) => Some(height(pos(l)).min(height(pos(r)))),
        _ => None,
    };
    let mut body = None;
    let mut planned = vec![];
    for g in linked {
        let group = &groups[g];
        let (top,bottom) = extents[&g];
        let mut coordinates = BTreeMap::new();
        let mut travel = BTreeMap::new();
        let mut widths = BTreeMap::new();
        let group_names: BTreeSet<_> = group.bones.iter().map(String::as_str).collect();
        let mut evidence = Vec::new();
        for link in &links {
            for (a,b) in [(&link.bones[0],&link.bones[1]),(&link.bones[1],&link.bones[0])] {
                if group_names.contains(a.as_str()) {
                    let delta = sub(pos(lookup[b.as_str()]),pos(lookup[a.as_str()]));
                    evidence.push((pos(lookup[a.as_str()]),delta));
                }
            }
        }
        for name in &group.bones {
            let t = ((top-height(pos(lookup[name.as_str()])))/(top-bottom)).clamp(0.,1.);
            coordinates.insert(name.clone(),t);
            // Firm waist, progressively freer hem. Tethers limit accumulated
            // extension without raising the existing cloth attraction/drag.
            travel.insert(name.clone(), torso*(0.02+0.30*t));
            // The garment width follows evidenced adjacent fabric, independent
            // of imported bone roll. Branch/terminal joints use the nearest
            // supported row of their own group; they never create new seams.
            let p = pos(lookup[name.as_str()]);
            let (_,width) = evidence.iter().min_by(|a,b|norm(sub(p,a.0)).total_cmp(&norm(sub(p,b.0)))).unwrap();
            widths.insert(name.clone(),*width);
        }
        // A joint with no fabric of its own takes the gap of the nearest joint
        // of its panel that has some.
        let mut travel_before_body = BTreeMap::new();
        for name in &group.bones {
            let p = pos(lookup[name.as_str()]);
            let gap = gaps.get(&lookup[name.as_str()]).copied().or_else(|| group.bones.iter()
                .filter_map(|other| gaps.get(&lookup[other.as_str()]).map(|gap| (norm(sub(pos(lookup[other.as_str()]), p)), *gap)))
                .min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, gap)| gap));
            let limit = travel.get_mut(name).unwrap();
            let free = *limit;
            *limit = crate::body_colliders::body_capped_skirt_travel(free, gap);
            if *limit < free {
                travel_before_body.insert(name.clone(), free);
            }
        }
        // A panel modelled flared (a cape spread out from the waist) is held
        // in that shape by the travel above. Its joints may travel toward where
        // they would hang straight down from the panel's root, after the body
        // cap, so the hang is not cut back to the gap at the hips.
        let flare = match (parts[g].weighted_chain.first(), parts[g].weighted_chain.last()) {
            (Some(a), Some(b)) => degrees_from_down(pos(lookup[a.as_str()]), pos(lookup[b.as_str()])),
            _ => 0.,
        };
        // A panel hung from the chest tilts with the torso in the hero's
        // stance, so its rest angle understates how far it stands out.
        let flare = panel_flare(flare, top, torso);
        if flare >= FLARED_DEGREES {
            let root_bone = lookup[group.bones[0].as_str()];
            let root = pos(root_bone);
            for name in &group.bones {
                let p = pos(lookup[name.as_str()]);
                // Length along the hierarchy from the panel's root to this joint.
                let (mut along, mut at) = (0., lookup[name.as_str()]);
                while at != root_bone && sk.parents[at] >= 0 {
                    let up = sk.parents[at] as usize;
                    along += norm(sub(pos(at), pos(up)));
                    at = up;
                }
                let hang = [root[0], root[1], root[2] - along];
                let limit = travel.get_mut(name).unwrap();
                let flared = flared_travel(*limit, flare, norm(sub(p, hang)));
                // No collider stands at the waist: above the hip joints the
                // way to the hang stops where it meets the body.
                let contact = match hips {
                    Some(hips) if flared > *limit => {
                        if body.is_none() { body = Some(crate::body_colliders::body_grid(d, &moving, cancel)?); }
                        crate::body_colliders::way_to_body(body.as_ref().unwrap(), p, hang, flared)
                            .map(|(at, point)| (at, height(point) > hips))
                    }
                    _ => None,
                };
                *limit = waist_held_travel(*limit, flared, contact);
                if travel_before_body.get(name).is_some_and(|free| *limit >= *free) {
                    travel_before_body.remove(name);
                }
            }
        }
        parts[g].kind = Kind::LongSkirt;
        parts[g].reason = "Waist-height weighted fabric extends down the legs; source mesh verifies neighboring skirt panels".into();
        parts[g].review_recommended = false;
        parts[g].roll_locked = false;
        parts[g].strips.clear();
        planned.push(SkirtGroup { root: group.source_root.clone(), weighted_height_inches: top-bottom,
            torso_length_inches: torso, supporting_positions: samples[g].len(), travel_radius_by_bone: travel, coordinates, widths, travel_before_body, sheet_values: None });
    }
    let pairs: BTreeSet<_> = links.iter().map(|l| pair(lookup[l.bones[0].as_str()],lookup[l.bones[1].as_str()])).collect();
    let mut shear_cells = Vec::new();
    for link in &links {
        let [a,b] = link.bones.each_ref().map(|n| lookup[n.as_str()]);
        let (pa,pb) = (sk.parents[a],sk.parents[b]);
        if pa < 0 || pb < 0 || !pairs.contains(&pair(pa as usize,pb as usize)) { continue; }
        // A missing row, open slit or unrelated branch cannot be bridged by
        // proximity. The four existing edges must enclose this actual cell.
        if owner.get(&(pa as usize)) != owner.get(&a) || owner.get(&(pb as usize)) != owner.get(&b) { continue; }
        if bone_faces.get(&pair(pa as usize,a)).copied().unwrap_or(0) < 2
            || bone_faces.get(&pair(pb as usize,b)).copied().unwrap_or(0) < 2 { continue; }
        shear_cells.push([sk.names[pa as usize].clone(),sk.names[pb as usize].clone(),sk.names[b].clone(),sk.names[a].clone()]);
    }
    let garment_roots: BTreeSet<_> = planned.iter().map(|g|g.root.as_str()).collect();
    let mut bones: BTreeSet<String> = groups.iter().filter(|g|garment_roots.contains(g.source_root.as_str()))
        .flat_map(|g|g.weighted_bones.iter().cloned()).collect();
    let mut hinges=BTreeSet::new();
    for name in &bones {
        let b=lookup[name.as_str()];let p=sk.parents[b];
        if p<0 {continue;} let gp=sk.parents[p as usize];
        if gp>=0 && bones.contains(&sk.names[p as usize]) && bones.contains(&sk.names[gp as usize]) {
            hinges.insert([sk.names[gp as usize].clone(),sk.names[p as usize].clone(),name.clone()]);
        }
    }
    // Cross-panel folds also need limits, but only when two independently
    // evidenced neighbors continue in opposite directions across the cloth.
    let mut neighbors=BTreeMap::<&str,Vec<&str>>::new();
    for link in &links {
        neighbors.entry(&link.bones[0]).or_default().push(&link.bones[1]);
        neighbors.entry(&link.bones[1]).or_default().push(&link.bones[0]);
    }
    for (middle,adjacent) in &neighbors {
        for (at,&a) in adjacent.iter().enumerate(){for &b in &adjacent[at+1..]{
            let u=sub(pos(lookup[a]),pos(lookup[*middle]));let v=sub(pos(lookup[b]),pos(lookup[*middle]));
            if dot(u,v) < -0.5*norm(u)*norm(v) {
                hinges.insert([a.to_string(),(*middle).to_string(),b.to_string()]);
            }
        }}
    }
    // Wide garments must obtain their orientation from the moving sheet.
    // Local four-point proxies are narrow enough to roll sharply while their
    // position centers remain near the right place. Share transverse support
    // across evidenced columns, as native surface cloth does. Do not extend
    // this to independent streamers, ornaments, gaps or unsupported branches.
    let mut frames=Vec::new();
    for (&name,adjacent) in &neighbors {
        let bone=lookup[name];
        let child=neighbors.keys().copied().filter(|n|sk.parents[lookup[n]]==bone as i32)
            .min_by(|a,b|norm(sub(pos(lookup[a]),pos(bone))).total_cmp(&norm(sub(pos(lookup[b]),pos(bone)))));
        let along=if let Some(child)=child {[name,child]} else {
            let parent=sk.parents[bone];
            if parent<0 || !neighbors.contains_key(sk.names[parent as usize].as_str()){continue;}
            [sk.names[parent as usize].as_str(),name]
        };
        let tangent=sub(pos(lookup[along[1]]),pos(lookup[along[0]]));
        let mut across=[name,adjacent[0]];
        let mut span=0.;
        for (at,&a) in adjacent.iter().enumerate(){for &b in &adjacent[at+1..]{
            let u=sub(pos(lookup[a]),pos(bone));let v=sub(pos(lookup[b]),pos(bone));
            let distance=norm(sub(pos(lookup[a]),pos(lookup[b])));
            if dot(u,v)< -0.5*norm(u)*norm(v) && distance>span {across=[a,b];span=distance;}
        }}
        let width=sub(pos(lookup[across[1]]),pos(lookup[across[0]]));
        // Ambiguous geometry keeps its native fitting. No invented world axis.
        if norm(cross(width,tangent))<0.55*norm(width)*norm(tangent){continue;}
        frames.push(deadlock_cloth::generated::sheet_frames::Frame {bone:name.to_owned(),
            along:along.map(str::to_owned),across:across.map(str::to_owned),width_of:None});
    }
    hanging_frames(&mut frames, groups, &garment_roots, &neighbors, sk, &lookup, &pos);
    let mut seams=crate::fabric_cohesion::seams(d,groups,parts,overrides,&garment_roots,cancel)?;
    // Retain every transverse connection already verified by skirt detection,
    // even when Euclidean matching prefers a different row on a curved hem.
    seams.extend(links.iter().map(|l|l.bones.clone()));
    for pair in &mut seams {pair.sort();}
    seams.sort();seams.dedup();
    bones.extend(seams.iter().flatten().cloned());
    let stability=deadlock_cloth::generated::sheet_stability::Plan {bones:bones.into_iter().collect(),hinges:hinges.into_iter().collect(),seams,frames,..Default::default()};
    Ok(Some(Plan { policy: POLICY.into(), groups: planned, links, shear_cells, stability, stretch_tethers: true, body_collisions_authored: false,
        proxy_structure: "Continuous open fabric sheet with render-supported shear cells and shared surface orientation".into() }))
}

/// Hem pieces. A weighted joint of a skirt panel with no transverse link of
/// its own, whose parent has a sheet frame (its own, or one borrowed in turn:
/// a short chain hanging below the last linked row), borrows the width of the
/// nearest ancestor with a frame of its own; its frame runs along [parent,
/// joint]. Without it the joint's bone took its roll from its own narrow
/// four-point patch, which nothing holds about the strand, and in game such a
/// piece spun round. A joint whose line runs nearly along that width keeps its
/// own fit, as in the frame test above. Its rest basis is taken where the cloth
/// hangs settled (`deadlock_cloth::generated::hang`). Positions, rods and every
/// value stay as they are.
pub(crate) fn hanging_frames(
    frames: &mut Vec<deadlock_cloth::generated::sheet_frames::Frame>, groups: &[Group],
    garment_roots: &BTreeSet<&str>, neighbors: &BTreeMap<&str, Vec<&str>>,
    sk: &deadlock_skeleton::Skeleton, lookup: &BTreeMap<&str, usize>, pos: &dyn Fn(usize) -> [f64; 3],
) {
    let skirt: BTreeSet<&str> = groups.iter().filter(|g| garment_roots.contains(g.source_root.as_str()))
        .flat_map(|g| g.weighted_bones.iter().map(String::as_str)).collect();
    loop {
        // Each framed joint's width and whose width it is.
        let framed: BTreeMap<String, ([String; 2], String)> = frames.iter()
            .map(|f| (f.bone.clone(), (f.across.clone(), f.width_of.clone().unwrap_or_else(|| f.bone.clone())))).collect();
        let mut added = false;
        for &name in &skirt {
            if neighbors.contains_key(name) || framed.contains_key(name) { continue; }
            let bone = lookup[name];
            let parent = sk.parents[bone];
            if parent < 0 { continue; }
            let parent_name = sk.names[parent as usize].as_str();
            let Some((across, owner)) = framed.get(parent_name) else { continue; };
            let tangent = sub(pos(bone), pos(parent as usize));
            let width = sub(pos(lookup[across[1].as_str()]), pos(lookup[across[0].as_str()]));
            if norm(cross(width, tangent)) < 0.55 * norm(width) * norm(tangent) { continue; }
            frames.push(deadlock_cloth::generated::sheet_frames::Frame { bone: name.to_owned(),
                along: [parent_name.to_owned(), name.to_owned()], across: across.clone(), width_of: Some(owner.clone()) });
            added = true;
        }
        if !added { break; }
    }
}

pub(crate) fn couple(s: &mut Surface, slots: &BTreeMap<&str, usize>, plan: &Plan) -> Result<()> {
    let mut frames = BTreeMap::<usize,Vec<usize>>::new();
    for (i,weights) in s.influences.iter().enumerate() {
        if s.enabled[i] && weights.len() == 1 {
            frames.entry(*weights.keys().next().unwrap()).or_default().push(i);
        }
    }
    let get = |name: &str| -> Result<[usize;4]> {
            frames.get(&slots[name]).and_then(|v| v.as_slice().try_into().ok())
                .ok_or_else(|| invalid("Long-skirt seam requires one verified four-point fabric patch."))
    };
    let mut edges = BTreeMap::new();
    for link in &plan.links {
        let a = get(&link.bones[0])?;
        let b = get(&link.bones[1])?;
        let start = s.faces.len();
        // Join the nearest free longitudinal edges of the two open patches.
        // Two faces form a sheet. Joining every edge would recreate the rigid
        // tube lattice that suppressed the skirt's bending in the v1 proxy.
        let mut choices = Vec::new();
        for side_a in 0..2 { for side_b in 0..2 {
            let cost = norm(sub(s.points[a[side_a]],s.points[b[side_b]]))
                + norm(sub(s.points[a[side_a+2]],s.points[b[side_b+2]]));
            choices.push((cost,side_a,side_b));
        } }
        let &(_,i,j) = choices.iter().min_by(|a,b|a.0.total_cmp(&b.0)).unwrap();
        edges.insert((link.bones[0].as_str(),link.bones[1].as_str()),(i,j));
        edges.insert((link.bones[1].as_str(),link.bones[0].as_str()),(j,i));
        s.faces.extend([[a[i],b[j],a[i+2]],[a[i+2],b[j],b[j+2]]]);
        if s.faces[start..].iter().any(|f| {
            let u = sub(s.points[f[1]],s.points[f[0]]);
            let v = sub(s.points[f[2]],s.points[f[0]]);
            norm(cross(u,v)) <= norm(u)*norm(v)*1e-8
        }) { return Err(invalid("Long-skirt seam has a collapsed support triangle.")); }
    }
    // The previous narrow strips left a four-sided hole between each pair of
    // rows. Fill it with two triangles: a fabric shear constraint, not a rigid
    // cage or a change to point attraction. Reuse existing points/maps exactly.
    for cell in &plan.shear_cells {
        let [pa,pb,b,a] = cell.each_ref().map(String::as_str);
        let (pi,pj) = edges[&(pa,pb)];
        let (i,j) = edges[&(a,b)];
        let corners = [get(pa)?[pi+2],get(pb)?[pj+2],get(b)?[j],get(a)?[i]];
        let triangles = [[corners[0],corners[1],corners[3]],[corners[3],corners[1],corners[2]]];
        for f in triangles {
            let u=sub(s.points[f[1]],s.points[f[0]]);let v=sub(s.points[f[2]],s.points[f[0]]);
            if norm(cross(u,v)) <= norm(u)*norm(v)*1e-8 { return Err(invalid("Long-skirt shear cell has a collapsed support triangle.")); }
            s.faces.push(f);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_waist_band_takes_panels_starting_a_third_of_a_torso_from_the_pelvis() {
        let torso = 27.29;
        // Panel tops of a cape modelled flared from the waist: 0.27 to 0.33 torso.
        for share in [0.27, 0.30, 0.33, 0.35] {
            assert!(in_waist_band(share * torso, torso), "{share}");
        }
        // Above or below the pelvis alike.
        assert!(in_waist_band(-0.34 * torso, torso));
        // A shoulder cape starts far higher.
        assert!(!in_waist_band(0.36 * torso, torso) && !in_waist_band(-0.36 * torso, torso) && !in_waist_band(0.6 * torso, torso));
    }
    #[test]
    fn the_chest_gate_lets_in_only_cloth_hanging_from_a_bone_that_carries_the_arms() {
        let torso = 27.29;
        // Switched off, nothing gets a gate, so the waist band decides as before.
        assert_eq!(chest_gate_top(false, Kind::Cloth, true, 0.55), None);
        assert!(!starts_in_band(0.62 * torso, torso, chest_gate_top(false, Kind::Cloth, true, 0.55)));
        // Open: cloth hanging from the chest may start up to its anchor plus 0.1 torso.
        let gate = chest_gate_top(true, Kind::Cloth, true, 0.55);
        assert_eq!(gate, Some(0.55 + deadlock_preparation::cloak_rules::CHEST_GATE_MARGIN));
        assert!(starts_in_band(0.62 * torso, torso, gate) && starts_in_band(0.2 * torso, torso, gate));
        assert!(!starts_in_band(0.66 * torso, torso, gate) && !starts_in_band(-0.36 * torso, torso, gate));
        assert_eq!(chest_gate_top(true, Kind::LongSkirt, true, 0.55), gate);
        // Never from the neck or head (bones that do not carry the arms), an
        // accessory or another part type, or an anchor inside the waist band.
        assert_eq!(chest_gate_top(true, Kind::Cloth, false, 0.8), None);
        assert_eq!(chest_gate_top(true, Kind::Accessory, true, 0.55), None);
        assert_eq!(chest_gate_top(true, Kind::Streamer, true, 0.55), None);
        assert_eq!(chest_gate_top(true, Kind::Cloth, true, 0.3), None);
    }
    #[test]
    fn only_panels_flared_at_least_thirty_degrees_get_the_travel_to_hang() {
        // A panel's weighted line measured from straight down.
        assert!((degrees_from_down([0., 0., 60.], [0., 0., 20.]) - 0.).abs() < 1e-9);
        assert!((degrees_from_down([0., 0., 60.], [10., 0., 50.]) - 45.).abs() < 1e-9);
        assert_eq!(degrees_from_down([1., 2., 3.], [1., 2., 3.]), 0.);
        let at = |degrees: f64| {
            let r = degrees.to_radians();
            degrees_from_down([0., 0., 60.], [30. * r.sin(), 0., 60. - 30. * r.cos()])
        };
        // At 29 degrees the joint keeps today's travel, even far from its hang.
        assert_eq!(flared_travel(1.2, at(29.), 20.), 1.2);
        // From 30 degrees on it may travel 0.8 of its distance to the hang,
        // never less than it had.
        assert!((flared_travel(1.2, at(30.0001), 20.) - 16.).abs() < 1e-9);
        assert!((flared_travel(1.2, 37., 6.1) - 4.88).abs() < 1e-9);
        assert_eq!(flared_travel(8.5, 37., 2.), 8.5);
    }
    #[test]
    fn a_flared_panel_does_not_travel_into_the_waist_above_the_hips() {
        // The way to the hang meets the body 3 in along, above the hip joints:
        // the joint may go up to that point less the clearance.
        assert!((waist_held_travel(1.0, 6.0, Some((3.0, true))) - 2.75).abs() < 1e-12);
        // Never less than the body allowed before the flare.
        assert_eq!(waist_held_travel(1.0, 6.0, Some((0.5, true))), 1.0);
        // Never more than the flared travel.
        assert_eq!(waist_held_travel(1.0, 2.0, Some((3.0, true))), 2.0);
        // Below the hip joints the hip and thigh colliders hold the cloth out.
        assert_eq!(waist_held_travel(1.0, 6.0, Some((3.0, false))), 6.0);
        // A way that never meets the body keeps the flared travel.
        assert_eq!(waist_held_travel(1.0, 6.0, None), 6.0);
    }
    #[test]
    fn a_panel_hanging_from_above_the_waist_band_gets_the_flared_travel() {
        let torso = 20.;
        // Hung from the chest, 0.6 torso lengths above the pelvis, with a
        // small rest angle: measured as flared, so it may travel toward its hang.
        assert_eq!(panel_flare(22., 0.6 * torso, torso), FLARED_DEGREES);
        assert!((flared_travel(1.2, panel_flare(22., 0.6 * torso, torso), 20.) - 16.).abs() < 1e-9);
        // A steeper panel up there keeps its own angle.
        assert_eq!(panel_flare(40., 0.6 * torso, torso), 40.);
        // A skirt hung at the waist keeps its rest angle and its travel.
        assert_eq!(panel_flare(22., 0.3 * torso, torso), 22.);
        assert_eq!(flared_travel(1.2, panel_flare(22., 0.3 * torso, torso), 20.), 1.2);
        assert_eq!(panel_flare(22., -0.2 * torso, torso), 22.);
        // Exactly on the band's upper edge is still the waist.
        assert_eq!(panel_flare(22., WAIST_BAND * torso, torso), 22.);
        // A cape flared from the waist keeps its own angle.
        assert_eq!(panel_flare(37., 0.3 * torso, torso), 37.);
        assert!((flared_travel(1.2, panel_flare(37., 0.3 * torso, torso), 6.1) - 4.88).abs() < 1e-9);
    }
    /// Two linked panels (a, b), each three joints straight down; below the
    /// first panel's last row a hem joint hangs out diagonally with a second
    /// joint below it; a joint sticks out sideways along the row; the second
    /// panel has a hem joint of its own, linked to nothing; an ornament of
    /// another part hangs from the same row; and a joint hangs from a panel's
    /// first row, whose own frame was left out.
    #[test]
    fn hem_joints_below_a_framed_row_borrow_its_width() {
        use deadlock_cloth::generated::sheet_frames::Frame;
        let joints: [(&str, i32, [f64; 3]); 12] = [
            ("a0", -1, [0., 0., 0.]), ("a1", 0, [0., 0., -1.]), ("a2", 1, [0., 0., -2.]),
            ("b0", -1, [2., 0., 0.]), ("b1", 3, [2., 0., -1.]), ("b2", 4, [2., 0., -2.]),
            ("hem", 2, [-0.8, 0.3, -2.8]), ("hem_tip", 6, [-1.4, 0.5, -3.4]), ("sideways", 2, [-1., 0., -2.05]),
            ("b_hem", 5, [2.6, 0.2, -2.9]), ("ornament", 2, [0.1, 0.4, -2.6]), ("first_row", 0, [0.2, 0.3, -0.6]),
        ];
        let sk = deadlock_skeleton::Skeleton {
            names: joints.iter().map(|j| j.0.to_owned()).collect(), parents: joints.iter().map(|j| j.1).collect(),
            positions: vec![[0.; 3]; 12], rotations: vec![[0., 0., 0., 1.]; 12], scales: vec![1.; 12], flags: vec![0; 12],
        };
        let lookup = sk.indices();
        let pos = |i: usize| joints[i].2;
        let group = |root: &str, weighted: &[&str]| Group { source_root: root.into(), root: root.into(), anchor: "pelvis".into(),
            bones: weighted.iter().map(|n| n.to_string()).collect(), weighted_bones: weighted.iter().map(|n| n.to_string()).collect() };
        let groups = [group("a0", &["a0", "a1", "a2", "hem", "hem_tip", "sideways", "first_row"]), group("b0", &["b0", "b1", "b2", "b_hem"]), group("ornament", &["ornament"])];
        let roots = BTreeSet::from(["a0", "b0"]);
        let neighbors: BTreeMap<&str, Vec<&str>> = [("a0", vec!["b0"]), ("b0", vec!["a0"]), ("a1", vec!["b1"]), ("b1", vec!["a1"]), ("a2", vec!["b2"]), ("b2", vec!["a2"])].into_iter().collect();
        let s = |v: &str| v.to_owned();
        // The sheet's own frames (a0's left out, as for ambiguous geometry).
        let mut frames: Vec<Frame> = ["a1", "a2", "b0", "b1", "b2"].iter().map(|&n| {
            let col = &n[..1];
            let along = if n.ends_with('2') { [format!("{col}1"), s(n)] } else { [s(n), format!("{col}{}", n[1..].parse::<u8>().unwrap() + 1)] };
            Frame { bone: s(n), along, across: [format!("a{}", &n[1..]), format!("b{}", &n[1..])], width_of: None }
        }).collect();
        hanging_frames(&mut frames, &groups, &roots, &neighbors, &sk, &lookup, &pos);
        let hanging: Vec<_> = frames.iter().filter(|f| f.width_of.is_some()).map(|f| (f.bone.as_str(), f.along.clone(), f.across.clone(), f.width_of.as_deref().unwrap())).collect();
        assert_eq!(hanging, [
            ("b_hem", [s("b2"), s("b_hem")], [s("a2"), s("b2")], "b2"),
            ("hem", [s("a2"), s("hem")], [s("a2"), s("b2")], "a2"),
            // A chain keeps the width of the row above it.
            ("hem_tip", [s("hem"), s("hem_tip")], [s("a2"), s("b2")], "a2"),
        ]);
        // Left out: the joint along the row's width, the other part's
        // ornament, the joint below a row without a frame, and the rows.
    }
}
