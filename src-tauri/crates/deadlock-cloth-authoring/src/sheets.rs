//! Flat sheets as one open fabric each (`deadlock-preparation` `sheets.rs`).
//!
//! The preparation re-hung each sheet's loose bones into columns along the
//! model's own physics joints and draped it at rest; its plan (bones, hops
//! from the pinned rows, the joints across the columns) is in the
//! preparation report. Every kept column of a sheet becomes a Sheet part:
//! four-point patches joined along those joints, shear cells, tethers and the
//! sheet's post-compile stability, as a long skirt is built, with the
//! coordinate along the sheet from the hop count instead of the height.
use crate::{
    long_skirt::{Link, Plan, SkirtGroup},
    parts::{Kind, Part},
    secondary::Group,
    surface,
    surface_geometry::{cross, dot, norm, sub, Surface},
    invalid, Result,
};
use deadlock_core::CancellationToken;
use deadlock_dmx::Dmx;
use deadlock_preparation::sheets::Plan as SheetPlan;
use deadlock_skeleton::transforms;
use std::collections::{BTreeMap, BTreeSet};

/// The proxy plan's policy (the build tells a sheet plan from a long skirt's by it).
pub const POLICY: &str = "flat-joint-sheets-fabric-v1";
/// Rows from the pinned bodies that keep the root's hold (goal 1).
pub const HELD_ROWS: f64 = 1.;
/// Below the held rows the hold fades along the sheet from the top to the hem.
pub const GOAL_TOP: f64 = 0.14;
pub const GOAL_HEM: f64 = 0.04;
/// Drag and gravity of every moving row.
pub const DRAG: f64 = 0.25;
pub const GRAVITY: f64 = 1.;
/// A sheet joint's travel, in torso lengths, at coordinate t along the sheet:
/// the long skirt's own reach `(0.02 + 0.30 t)` times this share, never capped
/// by the fabric's gap to the body (that cap holds a sleeve's upper rows to a
/// fraction of an inch of the arm). With a low hold, free travel explodes.
pub const TRAVEL_SHARE: f64 = 0.5;
/// A frame's width stands at least this sine off the bone's line...
pub const MIN_FRAME_SINE: f64 = 0.8;
/// ...or, where no width does (a folded corner), at least this one, as a
/// long skirt's hanging joints (the compiled check refuses below 0.5).
pub const MIN_CORNER_FRAME_SINE: f64 = 0.55;

fn pair(a: usize, b: usize) -> (usize, usize) {
    if a < b { (a, b) } else { (b, a) }
}

/// The sheet plan a preparation recorded (its report's `sheets`), if any.
pub(crate) fn from_report(report: &str) -> Option<SheetPlan> {
    if report.is_empty() { return None; }
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(report).ok()?).ok()?;
    let plan: SheetPlan = serde_json::from_value(value.get("sheets")?.clone()).ok()?;
    (plan.policy == deadlock_preparation::sheets::POLICY && !plan.sheets.is_empty()).then_some(plan)
}

/// Sheet values (goal, drag, gravity) of a column's bones, and the travel of
/// its moving rows.
fn values(bones: &[String], root: &str, coordinates: &BTreeMap<String, f64>, hops: &BTreeMap<String, f64>,
    travel: &mut BTreeMap<String, f64>, torso: f64) -> BTreeMap<String, [f64; 3]> {
    let mut out = BTreeMap::new();
    for name in bones {
        let held = name == root || hops.get(name).is_some_and(|h| *h <= HELD_ROWS);
        let t = coordinates.get(name).copied().unwrap_or(1.);
        let goal = if held { 1. } else { GOAL_HEM + (GOAL_TOP - GOAL_HEM) * (1. - t).max(0.) };
        out.insert(name.clone(), [goal, DRAG, GRAVITY]);
        if !held { travel.insert(name.clone(), torso * (0.02 + 0.30 * t) * TRAVEL_SHARE); }
    }
    out
}

/// Parts typed Sheet outside a sheet (a hand choice where the preparation
/// found none) move as cloth.
fn without_plan(parts: &mut [Part], members: &BTreeSet<usize>) {
    for (g, part) in parts.iter_mut().enumerate() {
        if part.kind == Kind::Sheet && !members.contains(&g) { part.kind = Kind::Cloth; }
    }
}

/// The fabric plan of the sheets in `sheets` (`None` without a sheet column
/// joined to another: the long skirt rules apply then). A column whose root
/// was given another part type by hand is left to that type.
pub(crate) fn analyze(
    d: &Dmx, groups: &[Group], parts: &mut [Part], sheets: Option<&SheetPlan>,
    overrides: &BTreeMap<String, String>, cancel: &CancellationToken,
) -> Result<Option<Plan>> {
    let Some(plan) = sheets else { without_plan(parts, &BTreeSet::new()); return Ok(None) };
    let bind = surface::binds(d)?;
    let sk = &bind.skeleton;
    let state = transforms::bind_state(sk)?;
    let lookup = sk.indices();
    let hero = deadlock_preparation::hero_bones::HeroBones::new(sk);
    let named = |n: &str| hero.any_case(n);
    let (Some(head), Some(pelvis)) = (named("head"), named("pelvis")) else { without_plan(parts, &BTreeSet::new()); return Ok(None) };
    let pos = |i: usize| -> [f64; 3] { std::array::from_fn(|r| state.world[i][r][3]) };
    let torso = norm(sub(pos(head), pos(pelvis)));
    let prepared = |source: &str| -> Option<String> {
        let plain = format!("dmb_secondary_{source}");
        if lookup.contains_key(plain.as_str()) { return Some(plain); }
        let distinct = deadlock_preparation::secondary_bones::distinct_name(source);
        lookup.contains_key(distinct.as_str()).then_some(distinct)
    };
    let chosen = |g: &Group| overrides.get(&g.source_root).is_some_and(|k| k != "sheet");
    let group_of: BTreeMap<&str, usize> = groups.iter().enumerate().filter(|(_, g)| !chosen(g))
        .flat_map(|(g, x)| x.bones.iter().map(move |n| (n.as_str(), g))).collect();
    let mut members = BTreeSet::new();
    let mut hops = BTreeMap::<String, f64>::new();
    let mut raw_hops = BTreeMap::<String, f64>::new();
    let mut links = vec![];
    for sheet in &plan.sheets {
        let most = sheet.hops.values().copied().max().unwrap_or(1) as f64;
        for (bone, &hop) in &sheet.hops {
            let Some(name) = prepared(bone) else { continue };
            if let Some(&g) = group_of.get(name.as_str()) { members.insert(g); }
            raw_hops.insert(name.clone(), hop as f64);
            hops.insert(name, ((hop as f64 - 1.) / (most - 1.).max(1.)).clamp(0., 1.));
        }
        for [a, b] in &sheet.cross_links {
            let (Some(a), Some(b)) = (prepared(a), prepared(b)) else { continue };
            if !group_of.contains_key(a.as_str()) || !group_of.contains_key(b.as_str()) { continue; }
            let (ia, ib) = (lookup[a.as_str()], lookup[b.as_str()]);
            // A cross joint that is a parent link of the prepared skeleton is already a rod.
            if sk.parents[ia] == ib as i32 || sk.parents[ib] == ia as i32 { continue; }
            links.push(Link { bones: [a, b], supporting_render_triangles: 0 });
        }
    }
    links.sort_by(|a, b| a.bones.cmp(&b.bones));
    links.dedup_by(|a, b| a.bones == b.bones);
    leave_out_diagonals(&mut links, &raw_hops, &lookup, &sk.parents, &pos);
    if members.is_empty() || links.is_empty() { without_plan(parts, &BTreeSet::new()); return Ok(None); }
    let moving: BTreeSet<usize> = groups.iter().flat_map(|g| g.bones.iter().map(|n| lookup[n.as_str()])).collect();
    let joints: BTreeSet<usize> = members.iter().flat_map(|&g| groups[g].bones.iter().map(|n| lookup[n.as_str()])).collect();
    let gaps = crate::body_colliders::fabric_gaps(d, &moving, &joints, torso * 0.35, cancel)?;
    let mut planned = vec![];
    let mut kept = BTreeSet::new();
    for &g in &members {
        cancel.check()?;
        let group = &groups[g];
        let names: BTreeSet<&str> = group.bones.iter().map(String::as_str).collect();
        let mut evidence = vec![];
        for link in &links {
            for (a, b) in [(&link.bones[0], &link.bones[1]), (&link.bones[1], &link.bones[0])] {
                if names.contains(a.as_str()) { evidence.push((pos(lookup[a.as_str()]), sub(pos(lookup[b.as_str()]), pos(lookup[a.as_str()])))); }
            }
        }
        if evidence.is_empty() { continue; }
        let mut coordinates = BTreeMap::new();
        let mut travel = BTreeMap::new();
        let mut widths = BTreeMap::new();
        let mut length = 0.;
        for name in &group.bones {
            let i = lookup[name.as_str()];
            let t = hops.get(name).copied().unwrap_or(1.);
            coordinates.insert(name.clone(), t);
            travel.insert(name.clone(), torso * (0.02 + 0.30 * t));
            let p = pos(i);
            let (_, width) = evidence.iter().min_by(|a, b| norm(sub(p, a.0)).total_cmp(&norm(sub(p, b.0)))).unwrap();
            widths.insert(name.clone(), *width);
            if name != &group.root && sk.parents[i] >= 0 { length += norm(sub(p, pos(sk.parents[i] as usize))); }
        }
        for name in &group.bones {
            let p = pos(lookup[name.as_str()]);
            let gap = gaps.get(&lookup[name.as_str()]).copied().or_else(|| group.bones.iter()
                .filter_map(|other| gaps.get(&lookup[other.as_str()]).map(|gap| (norm(sub(pos(lookup[other.as_str()]), p)), *gap)))
                .min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, gap)| gap));
            let limit = travel.get_mut(name).unwrap();
            *limit = crate::body_colliders::body_capped_skirt_travel(*limit, gap);
        }
        parts[g].kind = Kind::Sheet;
        parts[g].reason = "One column of a cloth sheet, joined to its neighbours along the model's own physics joints".into();
        parts[g].review_recommended = false;
        parts[g].roll_locked = false;
        parts[g].strips.clear();
        let sheet_values = values(&group.bones, &group.root, &coordinates, &raw_hops, &mut travel, torso);
        planned.push(SkirtGroup { root: group.source_root.clone(), weighted_height_inches: length.max(torso * 0.1),
            torso_length_inches: torso, supporting_positions: 0, travel_radius_by_bone: travel, coordinates, widths,
            travel_before_body: BTreeMap::new(), sheet_values: Some(sheet_values) });
        kept.insert(g);
    }
    without_plan(parts, &kept);
    if planned.is_empty() { return Ok(None); }
    let planned_roots: BTreeSet<&str> = planned.iter().map(|g| g.root.as_str()).collect();
    let in_plan = |n: &str| group_of.get(n).is_some_and(|&g| planned_roots.contains(groups[g].source_root.as_str()));
    links.retain(|l| in_plan(&l.bones[0]) && in_plan(&l.bones[1]));
    let pairs: BTreeSet<_> = links.iter().map(|l| pair(lookup[l.bones[0].as_str()], lookup[l.bones[1].as_str()])).collect();
    let mut shear_cells = vec![];
    for link in &links {
        let [a, b] = link.bones.each_ref().map(|n| lookup[n.as_str()]);
        let (pa, pb) = (sk.parents[a], sk.parents[b]);
        if pa < 0 || pb < 0 || !pairs.contains(&pair(pa as usize, pb as usize)) { continue; }
        if !in_plan(&sk.names[pa as usize]) || !in_plan(&sk.names[pb as usize]) { continue; }
        shear_cells.push([sk.names[pa as usize].clone(), sk.names[pb as usize].clone(), sk.names[b].clone(), sk.names[a].clone()]);
    }
    let bones: BTreeSet<String> = groups.iter().filter(|g| planned_roots.contains(g.source_root.as_str()))
        .flat_map(|g| g.weighted_bones.iter().cloned()).collect();
    let mut hinges = BTreeSet::new();
    for name in &bones {
        let b = lookup[name.as_str()]; let p = sk.parents[b];
        if p < 0 { continue; }
        let gp = sk.parents[p as usize];
        if gp >= 0 && bones.contains(&sk.names[p as usize]) && bones.contains(&sk.names[gp as usize]) {
            hinges.insert([sk.names[gp as usize].clone(), sk.names[p as usize].clone(), name.clone()]);
        }
    }
    let mut frames = frames(&links, &bones, &lookup, &sk.parents, &sk.names, &pos);
    // A joint with no link of its own (a piece hanging below a linked row) borrows
    // the width of its nearest framed ancestor, as a long skirt's hanging joints do.
    let neighbors: BTreeMap<&str, Vec<&str>> = links.iter()
        .flat_map(|l| [(l.bones[0].as_str(), l.bones[1].as_str()), (l.bones[1].as_str(), l.bones[0].as_str())])
        .fold(BTreeMap::new(), |mut m, (a, b)| { m.entry(a).or_insert_with(Vec::new).push(b); m });
    crate::long_skirt::hanging_frames(&mut frames, groups, &planned_roots, &neighbors, sk, &lookup, &pos);
    frames.sort_by(|a, b| a.bone.cmp(&b.bone));
    let mut seams: Vec<[String; 2]> = links.iter().map(|l| { let mut s = l.bones.clone(); s.sort(); s }).collect();
    seams.sort();
    seams.dedup();
    let stability = deadlock_cloth::generated::sheet_stability::Plan { bones: bones.into_iter().collect(), hinges: hinges.into_iter().collect(), seams, frames, ..Default::default() };
    Ok(Some(Plan { policy: POLICY.into(), groups: planned, links, shear_cells, stability, stretch_tethers: true,
        body_collisions_authored: false, proxy_structure: "Flat sheets as continuous open fabric along the model's own joints".into() }))
}

/// MMD grids carry DIAGONAL joints. A link that closes a triangle with
/// another link and a parent link (or two other links) gives one quad of the
/// proxy both diagonals; the compiler then writes a bend rod on a pair that is
/// already an edge rod, one float32 step apart, which the post-compile check
/// refuses as incompatible limits. The cell's own shear triangles already tie
/// the diagonal's bones. In each such triangle the link whose bones lie at
/// different hops from the pinned rows goes (between equals, the longer);
/// repeated until no link closes such a triangle.
fn leave_out_diagonals(links: &mut Vec<Link>, hops: &BTreeMap<String, f64>, lookup: &BTreeMap<&str, usize>,
    parents: &[i32], pos: &dyn Fn(usize) -> [f64; 3]) {
    let hop = |n: &str| hops.get(n).copied().unwrap_or(f64::NAN);
    let rest = |a: &str, b: &str| norm(sub(pos(lookup[a]), pos(lookup[b])));
    loop {
        let tied: BTreeSet<(usize, usize)> = links.iter().map(|l| pair(lookup[l.bones[0].as_str()], lookup[l.bones[1].as_str()])).collect();
        let parent_edge = |a: usize, b: usize| parents[a] == b as i32 || parents[b] == a as i32;
        let mut near = BTreeMap::<usize, BTreeSet<usize>>::new();
        for &(a, b) in &tied {
            near.entry(a).or_default().insert(b);
            near.entry(b).or_default().insert(a);
            for x in [a, b] { if parents[x] >= 0 { near.entry(x).or_default().insert(parents[x] as usize); } }
        }
        for (i, &p) in parents.iter().enumerate() {
            if p >= 0 && near.contains_key(&(p as usize)) { near.entry(p as usize).or_default().insert(i); }
        }
        let mut worst: Option<(f64, f64, usize)> = None;
        for (k, l) in links.iter().enumerate() {
            let (a, b) = (lookup[l.bones[0].as_str()], lookup[l.bones[1].as_str()]);
            let closes = near.get(&a).into_iter().flatten().copied().filter(|&t| t != a && t != b).any(|t| {
                let (la, lb) = (tied.contains(&pair(a, t)), tied.contains(&pair(b, t)));
                let (pa, pb) = (parent_edge(a, t), parent_edge(b, t));
                (la || pa) && (lb || pb) && (la || lb)
            });
            if !closes { continue; }
            let step = (hop(&l.bones[0]) - hop(&l.bones[1])).abs();
            let score = (if step.is_finite() { step } else { 0. }, rest(&l.bones[0], &l.bones[1]), k);
            if worst.is_none_or(|w| score.0 > w.0 || (score.0 == w.0 && score.1 > w.1)) { worst = Some(score); }
        }
        let Some((_, _, k)) = worst else { break };
        links.remove(k);
    }
}

/// Orientation from the moving sheet (as the long skirt's frames): along =
/// the bone to its nearest linked child (or from its parent), across = the
/// two linked neighbours furthest apart on opposite sides. Where that width
/// runs nearly along the bone (a folded corner), the widest other choice
/// that does not, two-sided or one-sided at an edge; where no linked child or
/// parent exists, the bone's own child or parent in the sheet. A frame only
/// where the width stands at least [`MIN_FRAME_SINE`] off the bone's line
/// ([`MIN_CORNER_FRAME_SINE`] for the other choices).
pub(crate) fn frames<'a>(links: &'a [Link], sheet: &'a BTreeSet<String>, lookup: &BTreeMap<&str, usize>, parents: &[i32], names: &'a [String],
    pos: &dyn Fn(usize) -> [f64; 3]) -> Vec<deadlock_cloth::generated::sheet_frames::Frame> {
    let mut neighbors = BTreeMap::<&str, Vec<&str>>::new();
    for link in links {
        neighbors.entry(&link.bones[0]).or_default().push(&link.bones[1]);
        neighbors.entry(&link.bones[1]).or_default().push(&link.bones[0]);
    }
    let mut frames = Vec::new();
    for (&name, adjacent) in &neighbors {
        let bone = lookup[name];
        let nearest = |set: Vec<&'a str>| set.into_iter().filter(|n| parents[lookup[n]] == bone as i32)
            .min_by(|a, b| norm(sub(pos(lookup[a]), pos(bone))).total_cmp(&norm(sub(pos(lookup[b]), pos(bone)))));
        let parent = (parents[bone] >= 0).then(|| names[parents[bone] as usize].as_str());
        let along = if let Some(child) = nearest(neighbors.keys().copied().collect()) { [name, child] }
            else if let Some(parent) = parent.filter(|p| neighbors.contains_key(p)) { [parent, name] }
            else if let Some(child) = nearest(sheet.iter().map(String::as_str).collect()) { [name, child] }
            else if let Some(parent) = parent.filter(|p| sheet.contains(*p)) { [parent, name] }
            else { continue };
        let tangent = sub(pos(lookup[along[1]]), pos(lookup[along[0]]));
        let mut across = [name, adjacent[0]];
        let mut span = 0.;
        for (at, &a) in adjacent.iter().enumerate() {
            for &b in &adjacent[at + 1..] {
                let u = sub(pos(lookup[a]), pos(bone));
                let v = sub(pos(lookup[b]), pos(bone));
                let distance = norm(sub(pos(lookup[a]), pos(lookup[b])));
                if dot(u, v) < -0.5 * norm(u) * norm(v) && distance > span { across = [a, b]; span = distance; }
            }
        }
        let sine = |pair: [&str; 2]| {
            let width = sub(pos(lookup[pair[1]]), pos(lookup[pair[0]]));
            norm(cross(width, tangent)) / (norm(width) * norm(tangent)).max(1e-12)
        };
        if sine(across) < MIN_FRAME_SINE {
            let mut choices: Vec<[&str; 2]> = adjacent.iter().map(|&a| [name, a]).collect();
            for (at, &a) in adjacent.iter().enumerate() { for &b in &adjacent[at + 1..] { choices.push([a, b]); } }
            let widest = choices.into_iter().filter(|c| sine(*c) >= MIN_CORNER_FRAME_SINE)
                .max_by(|a, b| norm(sub(pos(lookup[a[1]]), pos(lookup[a[0]]))).total_cmp(&norm(sub(pos(lookup[b[1]]), pos(lookup[b[0]])))).then(b.cmp(a)));
            let Some(widest) = widest else { continue };
            across = widest;
        }
        frames.push(deadlock_cloth::generated::sheet_frames::Frame { bone: name.to_owned(), along: along.map(str::to_owned), across: across.map(str::to_owned), width_of: None });
    }
    frames
}

/// The sheet plan's seams on the surface (as `long_skirt::couple`), built
/// again without a link while the compiler's face pairing would still find a
/// quad with both diagonals; a shear cell whose two sides are not already
/// surface edges (link sides chosen differently along a twisted column) is
/// left out.
pub(crate) fn couple(s: &mut Surface, slots: &BTreeMap<&str, usize>, plan: &Plan) -> Result<()> {
    let mut frames = BTreeMap::<usize, Vec<usize>>::new();
    for (i, weights) in s.influences.iter().enumerate() {
        if s.enabled[i] && weights.len() == 1 {
            frames.entry(*weights.keys().next().unwrap()).or_default().push(i);
        }
    }
    let get = |name: &str| -> Result<[usize; 4]> {
        frames.get(&slots[name]).and_then(|v| v.as_slice().try_into().ok())
            .ok_or_else(|| invalid("Long-skirt seam requires one verified four-point fabric patch."))
    };
    let base = s.faces.len();
    let mut skip = BTreeSet::<usize>::new();
    loop {
        s.faces.truncate(base);
        let mut owner = Vec::<Option<usize>>::new();
        let mut edges = BTreeMap::new();
        for (link_index, link) in plan.links.iter().enumerate() {
            if skip.contains(&link_index) { continue; }
            let a = get(&link.bones[0])?;
            let b = get(&link.bones[1])?;
            let start = s.faces.len();
            let mut choices = Vec::new();
            for side_a in 0..2 {
                for side_b in 0..2 {
                    let cost = norm(sub(s.points[a[side_a]], s.points[b[side_b]])) + norm(sub(s.points[a[side_a + 2]], s.points[b[side_b + 2]]));
                    choices.push((cost, side_a, side_b));
                }
            }
            let &(_, i, j) = choices.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            edges.insert((link.bones[0].as_str(), link.bones[1].as_str()), (i, j));
            edges.insert((link.bones[1].as_str(), link.bones[0].as_str()), (j, i));
            s.faces.extend([[a[i], b[j], a[i + 2]], [a[i + 2], b[j], b[j + 2]]]);
            owner.extend([Some(link_index), Some(link_index)]);
            if s.faces[start..].iter().any(|f| {
                let u = sub(s.points[f[1]], s.points[f[0]]);
                let v = sub(s.points[f[2]], s.points[f[0]]);
                norm(cross(u, v)) <= norm(u) * norm(v) * 1e-8
            }) { return Err(invalid("Long-skirt seam has a collapsed support triangle.")); }
        }
        let mut existing = BTreeSet::new();
        for f in &s.faces { for (x, y) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] { existing.insert(pair(x, y)); } }
        for cell in &plan.shear_cells {
            let [pa, pb, b, a] = cell.each_ref().map(String::as_str);
            let (Some(&(pi, pj)), Some(&(i, j))) = (edges.get(&(pa, pb)), edges.get(&(a, b))) else { continue };
            let corners = [get(pa)?[pi + 2], get(pb)?[pj + 2], get(b)?[j], get(a)?[i]];
            if !existing.contains(&pair(corners[0], corners[3])) || !existing.contains(&pair(corners[1], corners[2])) { continue; }
            for f in [[corners[0], corners[1], corners[3]], [corners[3], corners[1], corners[2]]] {
                let u = sub(s.points[f[1]], s.points[f[0]]);
                let v = sub(s.points[f[2]], s.points[f[0]]);
                if norm(cross(u, v)) <= norm(u) * norm(v) * 1e-8 { return Err(invalid("Long-skirt shear cell has a collapsed support triangle.")); }
                s.faces.push(f);
                owner.push(None);
            }
        }
        // The compiler's pairing: per edge, its faces in face order, first with
        // second, third with fourth; a pair whose opposite corners already share
        // an edge is a double diagonal. The link most across the rows goes.
        let mut on_edge = BTreeMap::<(usize, usize), Vec<usize>>::new();
        for (fi, f) in s.faces.iter().enumerate() {
            for (x, y) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] { on_edge.entry(pair(x, y)).or_default().push(fi); }
        }
        let coordinate = |n: &str| plan.groups.iter().find_map(|g| g.coordinates.get(n).copied()).unwrap_or(0.);
        let mut culprit: Option<(f64, f64, usize)> = None;
        for (&(x, y), faces) in &on_edge {
            for two in faces.chunks(2) {
                if two.len() != 2 { continue; }
                let opposite = |f: usize| s.faces[f].into_iter().find(|&v| v != x && v != y);
                let (Some(a), Some(b)) = (opposite(two[0]), opposite(two[1])) else { continue };
                if a == b || !on_edge.contains_key(&pair(a, b)) { continue; }
                let involved = two.iter().chain(&on_edge[&pair(a, b)]).filter_map(|&f| owner.get(f.wrapping_sub(base)).copied().flatten());
                for l in involved {
                    let [p, q] = plan.links[l].bones.each_ref().map(String::as_str);
                    let (gp, gq) = (get(p)?, get(q)?);
                    let score = ((coordinate(p) - coordinate(q)).abs(), norm(sub(s.points[gp[0]], s.points[gq[0]])), l);
                    if culprit.is_none_or(|c| score.0 > c.0 || (score.0 == c.0 && score.1 > c.1)) { culprit = Some(score); }
                }
            }
        }
        match culprit {
            Some((_, _, l)) => { skip.insert(l); }
            None => break,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A joint at a folded corner: its two row neighbours lie on opposite
    /// sides but slant along its line (width at 0.6 of square). It still gets
    /// a frame, from the widest choice that stands off its line enough.
    #[test]
    fn a_joint_at_a_folded_corner_still_gets_a_frame() {
        let names: Vec<String> = ["top", "b", "c", "a", "d"].map(String::from).to_vec();
        let parents = [-1, 0, 1, 0, 0];
        let at = [[0., 0., 1.], [0., 0., 0.], [0., 0., -1.], [-1., 0., -1.2], [1., 0., 1.5]];
        let pos = |i: usize| at[i];
        let lookup: BTreeMap<&str, usize> = names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        let link = |a: &str, b: &str| Link { bones: [a.into(), b.into()], supporting_render_triangles: 0 };
        let links = [link("a", "b"), link("b", "d"), link("c", "a")];
        let sheet: BTreeSet<String> = names.iter().cloned().collect();
        let frames = frames(&links, &sheet, &lookup, &parents, &names, &pos);
        let b = frames.iter().find(|f| f.bone == "b").expect("a frame for the corner joint");
        assert_eq!(b.along, ["b".to_string(), "c".to_string()]);
        assert_eq!(b.across, ["a".to_string(), "d".to_string()]);
    }
}
