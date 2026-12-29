//! Body colliders for automatic motion (legs, arms, neck, hips and head).
//! Leg colliders: one capsule along each thigh and shin of
//! the hero skeleton, so long skirts, tails and coat tails stop at the legs
//! instead of passing through the body (a test model's skirt when walking
//! backwards). Valve's heroes protect their own cloth the same way
//! (`ClothShapeCapsule` on the legs), but those capsules are sized for the
//! hero's body; these are sized to the character's own leg: the 95th
//! percentile distance of the leg-dominant vertices from the bone, as the cloth
//! authoring flow measured them for the accepted Vindicta reference.
//!
//! Two hip capsules across the back of the hips keep a skirt's back panel out
//! of the butt when the hero walks backwards (Valve's heroes have one on the
//! pelvis as well): one at hip joint height and one lower, toward the bottom
//! of the butt. Each runs from hip to hip, as far back and as thick as the butt
//! allows (at most half its depth each) while every moving node stays clear,
//! so a back panel resting against the butt is stopped right where it rests.
//! With the `torso_collider` cloth switch (on in this version) a third one
//! lies lower on the butt and two capsules run along the back
//! ([`LOWER_HIP_LEVEL`], `torso_colliders`), after every other capsule.
//! With the `deep_hips` cloth switch (on in this version) the hip capsules
//! may reach the skin's full depth, and one more lies halfway down the thigh
//! ([`DEEP_HIP_LEVEL`]), last of all.
//!
//! A collider never starts with moving cloth inside it. The thigh capsule
//! begins a little below the hip joint (a skirt's waistband sits at the hip),
//! and every radius is reduced until each moving proxy node clears it at rest;
//! a collider that would become thinner than [`MIN_RADIUS`] is left out (an
//! arm collider, with the `arm_spans` cloth switch, covers the part of its
//! bone it can clear instead; see [`ARM_SPAN_STEP`]).
//!
//! Nor does it hold a fixed node deeper than the cloth around it can reach
//! (issue #4: a chibi's head capsule over the roots of its hair, another model's
//! shin capsules over its boot flaps). A rod from a fixed node to a cloth node
//! compiles with its rest length as its maximum, so when a fixed node sits
//! deeper inside a capsule than that length, the rod's cloth end has no place
//! outside it, and the compiled check refuses the model ("static-anchor rod
//! maxima and capsule exclusion cannot both be satisfied"). See [`Clearance`].
use crate::{proxy_source::ColliderProposal, surface, Result};
use deadlock_skeleton::transforms::BindState;
use deadlock_core::CancellationToken;
use deadlock_dmx::Dmx;
use deadlock_skeleton::transforms;

/// Thigh and shin of each leg: (bone, tip bone, where along the bone the
/// capsule starts).
pub const LEGS: [(&str, &str, f64); 4] = [
    ("leg_upper_L", "leg_lower_L", 0.2),
    ("leg_lower_L", "ankle_L", 0.0),
    ("leg_upper_R", "leg_lower_R", 0.2),
    ("leg_lower_R", "ankle_R", 0.0),
];
/// Upper arm and forearm of each arm, measured like the legs, so cloth hanging
/// from the shoulder stops at the arm instead of passing through it
/// (one model's shoulder capes R_capeC/D once they moved like streamers). Valve's Vindicta,
/// Violet, Haze, Lash, Werewolf and Wraith protect their own cloth with arm
/// capsules too. The upper arm starts a little below the shoulder joint,
/// where straps and capes are attached.
pub const ARMS: [(&str, &str, f64); 4] = [
    ("arm_upper_L", "arm_lower_L", 0.2),
    ("arm_lower_L", "hand_L", 0.0),
    ("arm_upper_R", "arm_lower_R", 0.2),
    ("arm_lower_R", "hand_R", 0.0),
];
/// The neck: (bone, tip bone, start), measured like the legs, so long hair
/// stops at the neck when the hero turns.
pub const NECK: (&str, &str, f64) = ("neck_0", "head", 0.0);
/// Inches between a moving proxy node at rest and a collider's surface.
pub const CLEARANCE: f64 = 0.25;
/// Thinner colliders than this (inches) are left out.
pub const MIN_RADIUS: f64 = 0.75;

type V = [f64; 3];
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn lerp(a: V, b: V, t: f64) -> V {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
/// Distance from `p` to the segment a-b, and where along it (0..1, clamped).
pub fn segment_distance(p: V, a: V, b: V) -> (f64, f64) {
    let ab = sub(b, a);
    let len2 = dot(ab, ab);
    let t = if len2 <= 1e-12 { 0. } else { (dot(sub(p, a), ab) / len2).clamp(0., 1.) };
    let q = lerp(a, b, t);
    let d = sub(p, q);
    (dot(d, d).sqrt(), t)
}
fn apply(m: &transforms::Matrix4, p: V) -> V {
    std::array::from_fn(|row| m[row][3] + (0..3).map(|k| m[row][k] * p[k]).sum::<f64>())
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V) -> f64 {
    dot(a, a).sqrt()
}
fn quantile95(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[((samples.len() - 1) as f64 * 0.95).round() as usize]
}
/// With `cloth_switches::Switches::arm_cap`: an arm capsule is no thicker than
/// this share of its bone's length. Wide sleeves without bones of their own
/// are skinned to the forearm, so the forearm's skin measured a capsule of
/// 7.5 in round a 12.4 in forearm on one model (its upper arm: 2.25 in round
/// 12.3 in), and hair beside the arm rested a quarter inch from it. Arms and
/// legs measured without such skin stay within about a fifth of their length.
pub const ARM_RADIUS_SHARE: f64 = 0.25;
/// An arm capsule's radius measured on its skin (`measured`), capped at
/// [`ARM_RADIUS_SHARE`] of the bone's length (`length`, joint to joint).
fn arm_capped(measured: f64, length: f64) -> f64 {
    if length.is_finite() && length > 0. { measured.min(length * ARM_RADIUS_SHARE) } else { measured }
}
/// With `cloth_switches::Switches::arm_spans`: an arm capsule that cannot
/// clear every moving node over its whole bone is not left out but covers the
/// part of the bone it can clear. A piece hung on the arm whose root joint
/// sits on the arm's joint (or with a joint on the arm's bone line) has its
/// ring of points inside the arm, a fraction of an inch from the bone, so no
/// capsule along the whole bone clears them: the upper arm (which ends at the
/// elbow) and the forearm both lost theirs. The capsule's ends are tried in
/// steps of this share of the bone, from the capsule's own start to its tip...
pub const ARM_SPAN_STEP: f64 = 0.05;
/// ...covering at least this share of the bone. Of the spans whose radius
/// (within [`Clearance`]) is at least [`MIN_RADIUS`], the one with the largest
/// length times radius is kept.
pub const ARM_SPAN_SHORTEST: f64 = 0.25;
/// The span of the bone from `top` to `bottom` (from `start` along it) an arm
/// capsule of at most `measured` radius keeps clear of `clear`: its two world
/// ends and its radius, or `None` when no span of [`ARM_SPAN_SHORTEST`] can be
/// at least [`MIN_RADIUS`] thick.
fn arm_span(clear: &Clearance, measured: f64, top: V, bottom: V, start: f64, cancel: &CancellationToken) -> Result<Option<([V; 2], f64)>> {
    let steps = ((1. - start) / ARM_SPAN_STEP).round().max(0.) as usize;
    let at = |i: usize| (start + i as f64 * ARM_SPAN_STEP).min(1.);
    let mut best: Option<(f64, [V; 2], f64)> = None;
    for i in 0..steps {
        cancel.check()?;
        for j in i + 1..=steps {
            let (from, to) = (at(i), at(j));
            if to - from < ARM_SPAN_SHORTEST - 1e-9 {
                continue;
            }
            let ends = [lerp(top, bottom, from), lerp(top, bottom, to)];
            let radius = clear.limit(measured, ends[0], ends[1]);
            if !radius.is_finite() || radius < MIN_RADIUS {
                continue;
            }
            let size = (to - from) * radius;
            if best.as_ref().is_none_or(|(b, _, _)| size > b + 1e-9) {
                best = Some((size, ends, radius));
            }
        }
    }
    Ok(best.map(|(_, ends, radius)| (ends, radius)))
}

/// The arm capsules (`ARMS`) on `skeleton`: each on the hero's arm bones, also
/// when the hero names them behind one word (`own_arms::arm_names`), or on the
/// own-arm twins of those bones (`twins`; a tip without a twin is left empty).
fn arm_capsules(skeleton: &deadlock_skeleton::Skeleton, twins: &std::collections::BTreeSet<String>) -> Vec<(String, String, f64)> {
    let names = deadlock_preparation::own_arms::arm_names(skeleton);
    let named = |n: &str| names.get(n).cloned().unwrap_or_else(|| n.to_string());
    let own = |name: &str| format!("{}{name}", deadlock_preparation::own_arms::PREFIX);
    ARMS.iter()
        .map(|&(bone, tip, start)| {
            let (bone, tip) = (named(bone), named(tip));
            if twins.contains(&own(&bone)) {
                (own(&bone), if twins.contains(&own(&tip)) { own(&tip) } else { String::new() }, start)
            } else {
                (bone, tip, start)
            }
        })
        .collect()
}
/// Leg colliders for the character in `d` (the prepared model, on the hero
/// skeleton), within the limits of `clear` (the automatic proxy at rest, in
/// model space). Legs the skeleton or the mesh does not have are skipped.
pub fn leg_colliders(d: &Dmx, clear: &Clearance, cancel: &CancellationToken) -> Result<Vec<ColliderProposal>> {
    leg_colliders_with(d, clear, &std::collections::BTreeSet::new(), cancel)
}
/// [`leg_colliders`] for a model prepared with its own arms: `twins` are the
/// stored plan's twins (`secondary::own_arm_twins`). The arm skin sits on them,
/// so each arm capsule is measured on and attached to the twins of its bone and
/// tip; the hero's own arm bones then get none.
pub fn leg_colliders_with(d: &Dmx, clear: &Clearance, twins: &std::collections::BTreeSet<String>, cancel: &CancellationToken) -> Result<Vec<ColliderProposal>> {
    let switches = crate::cloth_switches::switches();
    let arm_cap = switches.arm_cap;
    let bind = surface::binds(d)?;
    let skeleton = &bind.skeleton;
    let state = transforms::bind_state(skeleton)?;
    let lookup = skeleton.indices();
    let palette: Vec<Option<usize>> = bind.palette.iter().map(|&e| lookup.get(d.elements[e].name.as_str()).copied()).collect();
    let meshes = surface::mesh_data(d)?;
    let mut out = vec![];
    let arms = arm_capsules(skeleton, twins);
    // The neck on the hero's own bones too (`hero_bones::HeroBones`).
    let hero = deadlock_preparation::hero_bones::HeroBones::new(skeleton);
    let neck = (hero.name(NECK.0).unwrap_or(NECK.0), hero.name(NECK.1).unwrap_or(NECK.1), NECK.2);
    let named = |list: &[(&str, &str, f64)]| list.iter().map(|&(b, t, s)| (b.to_string(), t.to_string(), s, false)).collect::<Vec<_>>();
    let arms = arms.into_iter().map(|(b, t, s)| (b, t, s, true));
    for (bone, tip, start, arm) in named(&LEGS).into_iter().chain(named(&[neck])).chain(arms) {
        let (bone, tip) = (bone.as_str(), tip.as_str());
        let (Some(&index), Some(&tip_index)) = (lookup.get(bone), lookup.get(tip)) else { continue };
        let joint = |i: usize| -> V { std::array::from_fn(|row| state.world[i][row][3]) };
        let (top, bottom) = (joint(index), joint(tip_index));
        let a = lerp(top, bottom, start);
        // The leg's own surface: vertices mostly weighted to this bone, along its
        // middle (not the knee or hip, where neighboring bones share them).
        let mut samples = vec![];
        for mesh in meshes.values() {
            for (i, p) in mesh.positions.iter().enumerate() {
                if i % 4096 == 0 {
                    cancel.check()?;
                }
                if !mesh.drawn[i] {
                    continue;
                }
                let weight: f64 = mesh.joints[i]
                    .iter()
                    .zip(&mesh.weights[i])
                    .filter(|(slot, _)| palette.get(**slot).copied().flatten() == Some(index))
                    .map(|(_, w)| *w)
                    .sum();
                if weight < 0.5 {
                    continue;
                }
                let (distance, t) = segment_distance(*p, top, bottom);
                if (0.1..=0.9).contains(&t) {
                    samples.push(distance);
                }
            }
        }
        if samples.len() < 12 {
            continue;
        }
        let measured = quantile95(samples);
        let measured = if arm && arm_cap { arm_capped(measured, norm(sub(bottom, top))) } else { measured };
        let radius = clear.limit(measured, a, bottom);
        if !radius.is_finite() || radius < MIN_RADIUS {
            // An arm capsule keeps the part of its bone it can clear (`arm_spans`).
            if arm && switches.arm_spans {
                if let Some((ends, radius)) = arm_span(clear, measured, top, bottom, start, cancel)? {
                    out.push(proposal(&state, index, bone, tip, ends, radius));
                }
            }
            continue;
        }
        out.push(proposal(&state, index, bone, tip, [a, bottom], radius));
    }
    out.extend(hip_colliders(d, &state, &palette, &meshes, clear, &HIP_LEVELS, switches.deep_hips, cancel)?);
    out.extend(head_collider(d, &state, &palette, &meshes, clear, cancel)?);
    // The back and the lower butt (`torso_collider`), after every other
    // capsule, so those keep their places.
    if switches.torso_collider {
        out.extend(hip_colliders(d, &state, &palette, &meshes, clear, &[LOWER_HIP_LEVEL], switches.deep_hips, cancel)?);
        out.extend(torso_colliders(d, &state, &palette, &meshes, clear, cancel)?);
    }
    // The bottom of the butt, about halfway down the thigh (`deep_hips`), last.
    if switches.deep_hips {
        out.extend(hip_colliders(d, &state, &palette, &meshes, clear, &[DEEP_HIP_LEVEL], true, cancel)?);
    }
    Ok(out)
}

/// The head capsule (a test model's bangs and short hair swung into its face). A
/// short upright capsule (`HEAD_HALF_LENGTH` above and below its centre) as
/// large as the hair allows: its radius is the distance to the nearest moving
/// node less [`CLEARANCE`], at most the median distance of the head's own
/// vertices (those weighted at least 90% to the head, which includes hair that
/// does not move). The centre is the best of a grid around those vertices'
/// centre, up to 2 in up or down and 1.5 in forward or back, so a helper node
/// near the middle of the head (the weights of a strand such as `strandA`)
/// does not shrink it.
pub const HEAD_HALF_LENGTH: f64 = 1.0;
fn head_collider(
    d: &Dmx,
    state: &BindState,
    palette: &[Option<usize>],
    meshes: &std::collections::BTreeMap<String, surface::MeshData>,
    clear: &Clearance,
    cancel: &CancellationToken,
) -> Result<Option<ColliderProposal>> {
    let skeleton = &surface::binds(d)?.skeleton;
    let lookup = skeleton.indices();
    let Some(head) = deadlock_preparation::hero_bones::HeroBones::new(skeleton).bone("head") else { return Ok(None) };
    let joint = |i: usize| -> V { std::array::from_fn(|row| state.world[i][row][3]) };
    let up = match lookup.get("pelvis") {
        Some(&pelvis) if norm(sub(joint(head), joint(pelvis))) > 1e-3 => {
            let v = sub(joint(head), joint(pelvis));
            v.map(|x| x / norm(v))
        }
        _ => [0., 0., 1.],
    };
    let arms = deadlock_preparation::own_arms::arm_names(skeleton);
    let upper = |side: &str| arms.get(&format!("arm_upper_{side}")).and_then(|name| lookup.get(name.as_str()));
    let forward = match (upper("L"), upper("R")) {
        (Some(&l), Some(&r)) => {
            let lateral = sub(joint(l), joint(r));
            let side = sub(lateral, up.map(|x| x * dot(lateral, up)));
            if norm(side) < 1e-3 { return Ok(None); }
            cross(side.map(|x| x / norm(side)), up)
        }
        _ => return Ok(None),
    };
    let mut points = vec![];
    for mesh in meshes.values() {
        for (i, p) in mesh.positions.iter().enumerate() {
            if i % 4096 == 0 {
                cancel.check()?;
            }
            if !mesh.drawn[i] {
                continue;
            }
            let weight: f64 = mesh.joints[i]
                .iter()
                .zip(&mesh.weights[i])
                .filter(|(slot, _)| palette.get(**slot).copied().flatten() == Some(head))
                .map(|(_, w)| *w)
                .sum();
            if weight >= 0.9 {
                points.push(*p);
            }
        }
    }
    if points.len() < 12 {
        return Ok(None);
    }
    let middle: V = std::array::from_fn(|k| points.iter().map(|p| p[k]).sum::<f64>() / points.len() as f64);
    let step = points.len().div_ceil(4096).max(1);
    let mut best: Option<(f64, [V; 2])> = None;
    for a in -4..=4 {
        for b in -3..=3 {
            cancel.check()?;
            let centre: V = std::array::from_fn(|k| middle[k] + up[k] * (a as f64 * 0.5) + forward[k] * (b as f64 * 0.5));
            let ends = [-1., 1.].map(|s| -> V { std::array::from_fn(|k| centre[k] + up[k] * s * HEAD_HALF_LENGTH) });
            let mut distances: Vec<f64> = points.iter().step_by(step).map(|p| segment_distance(*p, ends[0], ends[1]).0).collect();
            distances.sort_by(f64::total_cmp);
            let radius = clear.limit(distances[distances.len() / 2], ends[0], ends[1]);
            if radius.is_finite() && radius >= MIN_RADIUS && best.as_ref().is_none_or(|(r, _)| radius > r + 1e-9) {
                best = Some((radius, ends));
            }
        }
    }
    Ok(best.map(|(radius, ends)| proposal(state, head, &skeleton.names[head], &skeleton.names[head], ends, radius)))
}

/// A capsule on `bone` between two model-space points, stored in the bone's
/// frame (the world points are recomputed from it exactly as the authoring
/// check does).
fn proposal(state: &BindState, index: usize, bone: &str, tip: &str, world: [V; 2], radius: f64) -> ColliderProposal {
    let local = world.map(|p| apply(&state.inverse[index], p));
    let radius_local = radius / state.accumulated[index];
    ColliderProposal {
        bone: bone.into(),
        tip_bone: tip.into(),
        endpoints_world: local.map(|p| apply(&state.world[index], p)),
        radius_world: radius_local * state.accumulated[index],
        endpoints_local: local,
        radius_local,
    }
}

/// Heights of the hip capsules below the hip joints, in thigh lengths.
pub const HIP_LEVELS: [f64; 2] = [0., 0.15];

/// The hip capsules on the pelvis, from hip joint to hip joint at each of
/// `levels` ([`HIP_LEVELS`], and with the `torso_collider` cloth switch
/// [`LOWER_HIP_LEVEL`]). The butt's depth is the 95th percentile of how far the hip
/// and thigh vertices around hip height reach behind the hip joints. Each
/// capsule is moved back and thickened (up to half that depth each) as far as
/// the moving nodes allow, keeping its back surface as far back as possible.
/// With `deep` (`cloth_switches::Switches::deep_hips`) a capsule may reach the
/// skin's full depth at its own height ([`deep_reach`]) instead of that
/// depth: it is moved further back, its radius unchanged.
#[allow(clippy::too_many_arguments)]
fn hip_colliders(
    d: &Dmx,
    state: &BindState,
    palette: &[Option<usize>],
    meshes: &std::collections::BTreeMap<String, surface::MeshData>,
    clear: &Clearance,
    levels: &[f64],
    deep: bool,
    cancel: &CancellationToken,
) -> Result<Vec<ColliderProposal>> {
    let skeleton = &surface::binds(d)?.skeleton;
    let lookup = skeleton.indices();
    let (Some(&pelvis), Some(&left), Some(&right), Some(&knee_l), Some(&knee_r)) = (
        lookup.get("pelvis"),
        lookup.get("leg_upper_L"),
        lookup.get("leg_upper_R"),
        lookup.get("leg_lower_L"),
        lookup.get("leg_lower_R"),
    ) else {
        return Ok(vec![]);
    };
    let joint = |i: usize| -> V { std::array::from_fn(|row| state.world[i][row][3]) };
    let (hip_l, hip_r) = (joint(left), joint(right));
    let thigh = (norm(sub(joint(knee_l), hip_l)) + norm(sub(joint(knee_r), hip_r))) / 2.;
    let up = match deadlock_preparation::hero_bones::HeroBones::new(skeleton).bone("head") {
        Some(head) if norm(sub(joint(head), joint(pelvis))) > 1e-3 => {
            let v = sub(joint(head), joint(pelvis));
            v.map(|x| x / norm(v))
        }
        _ => [0., 0., 1.],
    };
    let lateral = sub(hip_l, hip_r);
    let side = sub(lateral, up.map(|x| x * dot(lateral, up)));
    if norm(side) < 1e-3 || thigh < 1e-3 {
        return Ok(vec![]);
    }
    let side = side.map(|x| x / norm(side));
    // The hero faces forward along side x up (Source: +Y left, +Z up, +X forward).
    let back = cross(side, up).map(|x| -x);
    let middle = lerp(hip_l, hip_r, 0.5);
    let half_width = norm(sub(hip_l, hip_r)) / 2.;
    let hips = [pelvis, left, right];
    let mut samples = vec![];
    // Every such vertex down to below the lowest level (`deep`): height, depth.
    let mut deep_samples = vec![];
    let lowest = levels.iter().copied().fold(0., f64::max) + DEEP_BAND;
    for mesh in meshes.values() {
        for (i, p) in mesh.positions.iter().enumerate() {
            if i % 4096 == 0 {
                cancel.check()?;
            }
            if !mesh.drawn[i] {
                continue;
            }
            let weight: f64 = mesh.joints[i]
                .iter()
                .zip(&mesh.weights[i])
                .filter(|(slot, _)| palette.get(**slot).copied().flatten().is_some_and(|b| hips.contains(&b)))
                .map(|(_, w)| *w)
                .sum();
            let offset = sub(*p, middle);
            let behind = dot(offset, back);
            let height = dot(offset, up);
            if weight >= 0.5 && behind > 0. && (-thigh * 0.3..=thigh * 0.15).contains(&height) && dot(offset, side).abs() <= half_width {
                samples.push(behind);
            }
            if deep && weight >= 0.5 && behind > 0. && (-thigh * lowest..=thigh * 0.15).contains(&height) && dot(offset, side).abs() <= half_width {
                deep_samples.push((height, behind));
            }
        }
    }
    if samples.len() < 12 {
        return Ok(vec![]);
    }
    let half_depth = quantile95(samples) / 2.;
    let mut out = vec![];
    for &level in levels {
        // The best of 17 set-backs from the hip line to half the butt's depth
        // (with `deep`, also 17 to the skin's full depth at this height less
        // that). Keep the one whose back surface (set-back plus radius) reaches
        // furthest.
        let furthest = if deep { deep_reach(&deep_samples, -thigh * level, half_depth) - half_depth } else { 0. };
        let mut best: Option<(f64, [V; 2], f64)> = None;
        for (step, last) in (0..=16).map(|k| (k, half_depth)).chain((1..=16).filter(|_| furthest > half_depth).map(|k| (k, furthest))) {
            let set_back = last * step as f64 / 16.;
            let ends = [hip_l, hip_r].map(|p| -> V { std::array::from_fn(|k| p[k] - up[k] * thigh * level + back[k] * set_back) });
            let radius = clear.limit(half_depth, ends[0], ends[1]);
            let reach = set_back + radius;
            if radius.is_finite() && radius >= MIN_RADIUS && best.as_ref().is_none_or(|(r, _, _)| reach > r + 1e-9) {
                best = Some((reach, ends, radius));
            }
        }
        if let Some((_, ends, radius)) = best {
            out.push(proposal(state, pelvis, "pelvis", "pelvis", ends, radius));
        }
    }
    Ok(out)
}

/// With `cloth_switches::Switches::deep_hips`: a hip capsule this many thigh
/// lengths below the hip joints, about halfway down the thigh, where the
/// bottom of the butt lies below the other capsules and only the thigh
/// capsule, a little short of the skin, covers it.
pub const DEEP_HIP_LEVEL: f64 = 0.5;
/// With `cloth_switches::Switches::deep_hips`: the skin's depth behind the hip
/// line is also measured this many thigh lengths below the lowest capsule.
const DEEP_BAND: f64 = 0.15;
/// With `cloth_switches::Switches::deep_hips`: how far behind the hip line the
/// skin reaches at `height` (along the body's up axis, from the hip line):
/// the deepest of `samples` (height, depth behind the hip line) within
/// `half_depth` above or below it, 0 when there are fewer than 12. The hip
/// capsules otherwise reach the 95th percentile of the butt's depth over a band
/// of heights: their back surfaces lay 0.2 to 1.2 in inside a model's skin,
/// so a coat hung from the chest could pass into the butt in a stride.
fn deep_reach(samples: &[(f64, f64)], height: f64, half_depth: f64) -> f64 {
    let near: Vec<f64> = samples.iter().filter(|(h, _)| (h - height).abs() <= half_depth).map(|(_, b)| *b).collect();
    if near.len() < 12 {
        return 0.;
    }
    near.into_iter().fold(0., f64::max)
}

/// With `cloth_switches::Switches::torso_collider`: a third hip capsule this
/// many thigh lengths below the hip joints, at the bottom of the butt, where a
/// coat's back panel hangs past the two higher ones.
pub const LOWER_HIP_LEVEL: f64 = 0.3;

/// With `cloth_switches::Switches::torso_collider`: the back capsules, so a
/// coat hung from the chest cannot pass through the back when the hero turns
/// or runs (the hero skeleton has no back collider; Valve's heroes have a
/// spine capsule). They run along the spine in two pieces, from the pelvis
/// joint to the spine joint nearest the middle and from there to the highest
/// spine joint, so a cloth root fixed inside the chest (whose nearest cloth a
/// capsule must leave a way out to, see [`Clearance`]) thins only the upper
/// one. Each is measured as the hip capsules are: the back's depth is the 95th
/// percentile of how far the skin mostly weighted to the spine bones reaches
/// behind its line (along its middle, within the hips' width), and the capsule
/// is moved back and thickened (up to half that depth each) as far as the
/// moving nodes allow, keeping its back surface as far back as possible. Each
/// is held by the spine bone nearest its middle; one thinner than
/// [`MIN_RADIUS`] is left out.
fn torso_colliders(
    d: &Dmx,
    state: &BindState,
    palette: &[Option<usize>],
    meshes: &std::collections::BTreeMap<String, surface::MeshData>,
    clear: &Clearance,
    cancel: &CancellationToken,
) -> Result<Vec<ColliderProposal>> {
    let skeleton = &surface::binds(d)?.skeleton;
    // The hero's bones as the arms are found (`hero_bones::HeroBones`): the
    // plain name, else the body role, else the one bone behind one word, so a
    // hero whose upper body is named behind a word (Baba) gets the capsules
    // along her own spine. The pelvis is the body role's, where Prepare model
    // puts the model's hips.
    let hero = deadlock_preparation::hero_bones::HeroBones::new(skeleton);
    let (Some(pelvis), Some(left), Some(right)) = (hero.bone("pelvis"), hero.bone("leg_upper_L"), hero.bone("leg_upper_R")) else {
        return Ok(vec![]);
    };
    let joint = |i: usize| -> V { std::array::from_fn(|row| state.world[i][row][3]) };
    let up = match hero.bone("head") {
        Some(head) if norm(sub(joint(head), joint(pelvis))) > 1e-3 => {
            let v = sub(joint(head), joint(pelvis));
            v.map(|x| x / norm(v))
        }
        _ => [0., 0., 1.],
    };
    let spine: Vec<usize> = hero.spine();
    let height = |i: usize| dot(sub(joint(i), joint(pelvis)), up);
    let Some(&top) = spine.iter().max_by(|&&a, &&b| height(a).total_cmp(&height(b))) else { return Ok(vec![]) };
    let lateral = sub(joint(left), joint(right));
    let side = sub(lateral, up.map(|x| x * dot(lateral, up)));
    if norm(side) < 1e-3 || height(top) < 1e-3 {
        return Ok(vec![]);
    }
    let side = side.map(|x| x / norm(side));
    // The hero faces forward along side x up (Source: +Y left, +Z up, +X forward).
    let back = cross(side, up).map(|x| -x);
    let half_width = norm(lateral) / 2.;
    // The spine joint nearest the middle height, strictly between the ends.
    let middle = spine.iter().copied()
        .filter(|&i| height(i) > 1e-3 && height(i) < height(top) - 1e-3)
        .min_by(|&a, &b| (height(a) - height(top) / 2.).abs().total_cmp(&(height(b) - height(top) / 2.).abs()));
    let pieces = match middle {
        Some(m) => vec![(pelvis, m), (m, top)],
        None => vec![(pelvis, top)],
    };
    let mut out = vec![];
    for (from, to) in pieces {
        let (bottom, upper) = (joint(from), joint(to));
        let mut samples = vec![];
        for mesh in meshes.values() {
            for (i, p) in mesh.positions.iter().enumerate() {
                if i % 4096 == 0 {
                    cancel.check()?;
                }
                if !mesh.drawn[i] {
                    continue;
                }
                let weight: f64 = mesh.joints[i]
                    .iter()
                    .zip(&mesh.weights[i])
                    .filter(|(slot, _)| palette.get(**slot).copied().flatten().is_some_and(|b| spine.contains(&b)))
                    .map(|(_, w)| *w)
                    .sum();
                if weight < 0.5 {
                    continue;
                }
                let (_, t) = segment_distance(*p, bottom, upper);
                let offset = sub(*p, lerp(bottom, upper, t));
                let behind = dot(offset, back);
                if (0.1..=0.9).contains(&t) && behind > 0. && dot(offset, side).abs() <= half_width {
                    samples.push(behind);
                }
            }
        }
        if samples.len() < 12 {
            continue;
        }
        let half_depth = quantile95(samples) / 2.;
        // The best of 17 set-backs from the spine to half the back's depth: the
        // one whose back surface (set-back plus radius) reaches furthest.
        let mut best: Option<(f64, [V; 2], f64)> = None;
        for step in 0..=16 {
            let set_back = half_depth * step as f64 / 16.;
            let ends = [bottom, upper].map(|p| -> V { std::array::from_fn(|k| p[k] + back[k] * set_back) });
            let radius = clear.limit(half_depth, ends[0], ends[1]);
            let reach = set_back + radius;
            if radius.is_finite() && radius >= MIN_RADIUS && best.as_ref().is_none_or(|(r, _, _)| reach > r + 1e-9) {
                best = Some((reach, ends, radius));
            }
        }
        let Some((_, ends, radius)) = best else { continue };
        let centre = lerp(bottom, upper, 0.5);
        let holder = spine.iter().copied().min_by(|&a, &b| norm(sub(joint(a), centre)).total_cmp(&norm(sub(joint(b), centre)))).unwrap_or(to);
        out.push(proposal(state, holder, &skeleton.names[holder], &skeleton.names[to], ends, radius));
    }
    Ok(out)
}

/// The moving nodes of an automatic proxy at rest: points whose goal strength
/// is below 1 (fixed points follow their bone and never collide).
pub fn moving_points(proxy: &Dmx) -> Result<Vec<V>> {
    Ok(Clearance::of(proxy)?.moving)
}

/// What a collider must leave room for, from the automatic proxy at rest (in
/// model space): every moving node clears it by [`CLEARANCE`], and no fixed node
/// (cloth disabled) sits deeper inside it than its nearest cloth node is from
/// it, less [`CLEARANCE`]. The nearest cloth node (root rings included: a goal
/// of 1 is not a lock) is never farther than the end of any rod from that
/// fixed node, so every such rod keeps a way out of the capsule at rest.
#[derive(Debug, Clone, Default)]
pub struct Clearance {
    pub moving: Vec<V>,
    /// Fixed nodes and the distance to their nearest node with cloth enabled.
    pub anchors: Vec<(V, f64)>,
}
impl Clearance {
    pub fn of(proxy: &Dmx) -> Result<Self> {
        let vertex = proxy
            .elements
            .iter()
            .find(|e| e.kind == "DmeVertexData" && e.get("cloth_enable$0").is_some())
            .ok_or_else(|| crate::invalid("Automatic proxy needs one cloth state."))?;
        let positions = surface::floats(proxy, vertex, "position$0", 42, 3)?;
        let goals = surface::floats(proxy, vertex, "cloth_goal_strength$0", 35, 1)?;
        let enabled = surface::floats(proxy, vertex, "cloth_enable$0", 35, 1)?;
        let points: Vec<V> = positions.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect();
        let cloth = |i: usize| enabled.get(i).is_none_or(|e| *e > 0.);
        let moving = (0..points.len())
            .filter(|&i| goals.get(i).is_some_and(|g| *g < 0.999) && cloth(i))
            .map(|i| points[i])
            .collect();
        let anchors = (0..points.len())
            .filter(|&i| !cloth(i))
            .filter_map(|i| {
                let reach = (0..points.len()).filter(|&j| cloth(j)).map(|j| norm(sub(points[j], points[i]))).fold(f64::INFINITY, f64::min);
                reach.is_finite().then_some((points[i], reach))
            })
            .collect();
        Ok(Self { moving, anchors })
    }
    /// `radius`, reduced as far as the capsule from `a` to `b` needs.
    pub fn limit(&self, radius: f64, a: V, b: V) -> f64 {
        let moving = self.moving.iter().map(|p| segment_distance(*p, a, b).0 - CLEARANCE);
        let anchors = self.anchors.iter().map(|(p, reach)| segment_distance(*p, a, b).0 + reach - CLEARANCE);
        moving.chain(anchors).fold(radius, f64::min)
    }
}

/// With `cloth_switches` point_radius: the automatic proxy `proxy` with each
/// point's collision radius (its `cloth_collision_radius` map) at most the
/// room it has at rest to the nearest of `colliders`, less [`CLEARANCE`] (0
/// where it has none), so no point starts inside a capsule because of its
/// radius. The capsules stay as they are: growing their clearance by the
/// radius instead would thin or drop them (a back capsule is only about an
/// inch thick) for every other piece. A proxy without that map, or whose radii
/// all fit, is returned as it is.
pub fn fit_radii(proxy: Vec<u8>, colliders: &[ColliderProposal]) -> Result<Vec<u8>> {
    const NAME: &str = "cloth_collision_radius$0";
    let d = Dmx::parse(proxy.clone())?;
    let Some((state, vertex)) = d.elements.iter().enumerate().find(|(_, e)| e.kind == "DmeVertexData" && e.get("cloth_enable$0").is_some()) else {
        return Ok(proxy);
    };
    if vertex.get(NAME).is_none() {
        return Ok(proxy);
    }
    let positions = surface::floats(&d, vertex, "position$0", 42, 3)?;
    let radii = surface::floats(&d, vertex, NAME, 35, 1)?;
    if radii.len() * 3 != positions.len() {
        return Err(crate::invalid("Automatic proxy maps do not match its points."));
    }
    let fitted: Vec<f64> = radii
        .iter()
        .enumerate()
        .map(|(i, &r)| {
            if r <= 0. {
                return r;
            }
            let p = [positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]];
            let room = colliders
                .iter()
                .map(|c| segment_distance(p, c.endpoints_world[0], c.endpoints_world[1]).0 - c.radius_world - CLEARANCE)
                .fold(f64::INFINITY, f64::min);
            r.min(room).max(0.)
        })
        .collect();
    if fitted.iter().zip(&radii).all(|(a, b)| (*a as f32) == (*b as f32)) {
        return Ok(proxy);
    }
    let mut out = surface::Editable::new(&d);
    out.set(state, NAME, 35, surface::numeric_f32(fitted))?;
    out.bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn skeleton(names: &[&str]) -> deadlock_skeleton::Skeleton {
        let n = names.len();
        deadlock_skeleton::Skeleton { names: names.iter().map(|s| s.to_string()).collect(), parents: (-1..n as i32 - 1).collect(),
            positions: vec![[0., 0., 1.]; n], rotations: vec![[0., 0., 0., 1.]; n], scales: vec![1.; n], flags: vec![0; n] }
    }
    /// The arm capsules go on the hero's arm bones also when their names sit behind
    /// one word, and on the own-arm twins of those bones.
    #[test]
    fn the_arm_capsules_find_arms_named_behind_one_word() {
        let plain = skeleton(&["chest", "arm_upper_L", "arm_lower_L", "hand_L", "arm_upper_R", "arm_lower_R", "hand_R"]);
        let names = |list: Vec<(String, String, f64)>| list.into_iter().map(|(b, t, _)| format!("{b}>{t}")).collect::<Vec<_>>();
        assert_eq!(names(arm_capsules(&plain, &Default::default())), ["arm_upper_L>arm_lower_L", "arm_lower_L>hand_L", "arm_upper_R>arm_lower_R", "arm_lower_R>hand_R"]);
        let word = skeleton(&["chest", "pet_arm_upper_L", "pet_arm_lower_L", "hand_L", "pet_arm_upper_R", "pet_arm_lower_R", "hand_R"]);
        assert_eq!(names(arm_capsules(&word, &Default::default())), ["pet_arm_upper_L>pet_arm_lower_L", "pet_arm_lower_L>hand_L", "pet_arm_upper_R>pet_arm_lower_R", "pet_arm_lower_R>hand_R"]);
        let twins = ["dmb_own_pet_arm_upper_L", "dmb_own_pet_arm_lower_L"].map(String::from).into_iter().collect();
        assert_eq!(names(arm_capsules(&word, &twins))[..2], ["dmb_own_pet_arm_upper_L>dmb_own_pet_arm_lower_L", "dmb_own_pet_arm_lower_L>"]);
    }
    #[test]
    fn the_way_to_the_body_stops_where_it_first_comes_near_a_body_point() {
        // A wall of body points at x = 5 (y and z from -2 to 2).
        let wall: Vec<V> = (-8..=8).flat_map(|y| (-8..=8).map(move |z| [5., y as f64 * 0.25, z as f64 * 0.25])).collect();
        let grid = BodyGrid::new(&wall);
        let (s, at) = way_to_body(&grid, [0., 0., 0.], [10., 0., 0.], 20.).unwrap();
        assert!((s - (5. - WAY_CONTACT)).abs() <= 0.25, "{s}");
        assert!((at[0] - s).abs() < 1e-9 && at[1] == 0. && at[2] == 0.);
        // Not within the reach, or away from the wall: no contact.
        assert_eq!(way_to_body(&grid, [0., 0., 0.], [10., 0., 0.], 3.), None);
        assert_eq!(way_to_body(&grid, [0., 0., 0.], [-10., 0., 0.], 20.), None);
        // The way ends before the wall.
        assert_eq!(way_to_body(&grid, [0., 0., 0.], [2., 0., 0.], 20.), None);
    }
    #[test]
    fn a_fixed_node_never_sits_deeper_than_its_nearest_cloth_reaches() {
        // Issue #4: a hair's fixed ring deep in the head capsule, one short rod
        // from its root ring. The moving node alone allows 5.75 in; the fixed
        // node 1 in from the axis, its nearest cloth node 1 in away, allows
        // 1 + 1 - 0.25, which leaves it 0.75 in inside: less than its rod.
        let (a, b) = ([0., 0., 0.], [0., 0., -10.]);
        let clear = Clearance { moving: vec![[6., 0., -5.]], anchors: vec![([1., 0., -5.], 1.)] };
        assert_eq!(clear.limit(5., a, b), 1.75);
        assert_eq!(Clearance { anchors: vec![], ..clear.clone() }.limit(5., a, b), 5.);
        assert_eq!(Clearance::default().limit(5., a, b), 5.);
    }
    #[test]
    fn segment_distance_clamps_to_the_ends() {
        let (a, b) = ([0., 0., 0.], [0., 0., -10.]);
        assert_eq!(segment_distance([3., 0., -5.], a, b), (3., 0.5));
        assert_eq!(segment_distance([0., 4., 3.], a, b), (5., 0.));
        assert_eq!(segment_distance([0., 0., -13.], a, b), (3., 1.));
    }
    #[test]
    fn skirt_travel_stops_short_of_the_body() {
        // Fabric 1.45 in from the body may travel 1.2 in, not its free 2.5 in.
        assert!((body_capped_skirt_travel(2.5, Some(1.45)) - 1.2).abs() < 1e-12);
        // Far from the body, or with no body nearby, the free travel stays.
        assert_eq!(body_capped_skirt_travel(2.5, Some(6.)), 2.5);
        assert_eq!(body_capped_skirt_travel(2.5, None), 2.5);
        // Fabric touching the body keeps a small travel; 0 would mean unlimited.
        assert_eq!(body_capped_skirt_travel(2.5, Some(0.1)), BODY_TRAVEL_FLOOR);
    }
    #[test]
    fn the_body_grid_finds_the_nearest_point_within_its_limit() {
        let grid = BodyGrid::new(&[[0., 0., 0.], [5., 0., 0.], [0., 9., 0.]]);
        assert_eq!(grid.nearest([4., 0., 0.], 3.), Some(1.));
        assert_eq!(grid.nearest([0., 4.5, 0.], 3.), None);
        assert!((grid.nearest([0., 4.5, 0.], 5.).unwrap() - 4.5).abs() < 1e-12);
    }
    #[test]
    fn with_the_switch_a_sleeve_s_skin_does_not_swell_the_arm_capsule() {
        // A 12.4 in forearm whose skin is 1.8 in round the bone, with a wide
        // sleeve skinned to it 7.5 in out (a fifth of its skin).
        let mut sleeve: Vec<f64> = (0..80).map(|_| 1.8).collect();
        sleeve.extend((0..20).map(|_| 7.5));
        let measured = quantile95(sleeve);
        assert_eq!(measured, 7.5);
        assert!((arm_capped(measured, 12.4) - 3.1).abs() < 1e-12);
        // An ordinary arm keeps its measure; so does a bone without length.
        assert_eq!(arm_capped(2.25, 12.3), 2.25);
        assert_eq!(arm_capped(2.25, 0.), 2.25);
        assert!(crate::cloth_switches::SWITCHES.arm_cap, "on in this version");
    }
    /// A body with a left arm held out along +y (Z up): pelvis, chest, upper
    /// arm 12 in long from y 6, forearm 12 in long from y 18, hand at y 30.
    /// Each arm bone carries a tube of skin `skin` in round it; `sleeve` puts
    /// that many of each forearm ring's 12 vertices `sleeve.1` in out instead
    /// (a wide sleeve skinned to the forearm). With `piece`, a moving piece
    /// hangs from the forearm with its root joint on the elbow joint, a short
    /// side joint on the forearm's own line halfway to the hand, and three
    /// joints hanging down from the root, each carrying a ribbon of mesh.
    fn arm_model(skin: f64, sleeve: (usize, f64), piece: bool) -> Dmx {
        use deadlock_skeleton::export::{export_bytes, PreparedFace, PreparedMesh, PreparedReport};
        let mut bones: Vec<(&str, i32, V)> = vec![
            ("pelvis", -1, [0., 0., 40.]),
            ("chest", 0, [0., 0., 15.]),
            ("arm_upper_L", 1, [0., 6., 0.]),
            ("arm_lower_L", 2, [0., 12., 0.]),
            ("hand_L", 3, [0., 12., 0.]),
        ];
        if piece {
            bones.extend([
                ("dmb_secondary_piece_0", 3, [0., 0., 0.]),
                ("dmb_secondary_piece_side", 5, [0., 6., 0.]),
                ("dmb_secondary_piece_1", 5, [0., 3., -6.]),
                ("dmb_secondary_piece_2", 7, [0., 2., -7.]),
                ("dmb_secondary_piece_3", 8, [0., 2., -7.]),
            ]);
        }
        let n = bones.len();
        let skeleton = deadlock_skeleton::Skeleton {
            names: bones.iter().map(|b| b.0.to_string()).collect(),
            parents: bones.iter().map(|b| b.1).collect(),
            positions: bones.iter().map(|b| b.2).collect(),
            rotations: vec![[0., 0., 0., 1.]; n],
            scales: vec![1.; n],
            flags: vec![],
        };
        let mut mesh = PreparedMesh { name: "body".into(), positions: vec![], normals: vec![], uvs: vec![vec![]], colors: vec![], tangents: vec![], weights: vec![], faces: vec![], extra: Default::default() };
        let triangle = |mesh: &mut PreparedMesh, v: [usize; 3]| {
            let corner = mesh.normals.len();
            for _ in 0..3 {
                mesh.normals.push([0., 0., 1.]);
                mesh.uvs[0].push([0., 0.]);
            }
            mesh.faces.push(PreparedFace { vertices: v.to_vec(), corners: (corner..corner + 3).collect(), material: "models/sample/body.vmat".into() });
        };
        // Tubes of skin round the arm bones: rings 1 in apart, 12 vertices each.
        for (bone, from) in [("arm_upper_L", 6.), ("arm_lower_L", 18.)] {
            let first = mesh.positions.len();
            for ring in 0..12 {
                for k in 0..12 {
                    let angle = k as f64 * std::f64::consts::TAU / 12.;
                    let wide = bone == "arm_lower_L" && k < sleeve.0;
                    let r = if wide { sleeve.1 } else { skin };
                    mesh.positions.push([r * angle.cos(), from + 0.5 + ring as f64, 55. + r * angle.sin()]);
                    mesh.weights.push(vec![(bone.to_string(), 1.)]);
                }
            }
            for ring in 0..11 {
                for k in 0..12 {
                    let (a, b) = (first + ring * 12 + k, first + ring * 12 + (k + 1) % 12);
                    triangle(&mut mesh, [a, b, a + 12]);
                    triangle(&mut mesh, [b, b + 12, a + 12]);
                }
            }
        }
        // The piece's ribbons: two vertices 0.5 in either side of each joint
        // (forward and back), from the joint to the next one.
        if piece {
            let world: BTreeMap<&str, V> = [
                ("dmb_secondary_piece_0", [0., 18., 55.]),
                ("dmb_secondary_piece_side", [0., 24., 55.]),
                ("dmb_secondary_piece_1", [0., 21., 49.]),
                ("dmb_secondary_piece_2", [0., 23., 42.]),
                ("dmb_secondary_piece_3", [0., 25., 35.]),
            ]
            .into_iter()
            .collect();
            for (from, to) in [
                ("dmb_secondary_piece_0", "dmb_secondary_piece_side"),
                ("dmb_secondary_piece_0", "dmb_secondary_piece_1"),
                ("dmb_secondary_piece_1", "dmb_secondary_piece_2"),
                ("dmb_secondary_piece_2", "dmb_secondary_piece_3"),
            ] {
                let first = mesh.positions.len();
                for (end, bone) in [(world[from], from), (lerp(world[from], world[to], 0.5), from), (world[to], to)] {
                    for x in [-0.5, 0.5] {
                        mesh.positions.push([x, end[1], end[2]]);
                        mesh.weights.push(vec![(bone.to_string(), 1.)]);
                    }
                }
                for row in 0..2 {
                    let a = first + row * 2;
                    triangle(&mut mesh, [a, a + 1, a + 2]);
                    triangle(&mut mesh, [a + 1, a + 3, a + 2]);
                }
            }
        }
        Dmx::parse(export_bytes(&PreparedReport { meshes: vec![mesh], extra: Default::default() }, &skeleton).unwrap().0).unwrap()
    }
    use std::collections::{BTreeMap, BTreeSet};
    fn arm_colliders(d: &Dmx, clear: &Clearance, on: crate::cloth_switches::Switches) -> BTreeMap<String, ColliderProposal> {
        crate::cloth_switches::with(on, || leg_colliders_with(d, clear, &BTreeSet::new(), &CancellationToken::new()).unwrap())
            .into_iter()
            .filter(|c| c.bone.starts_with("arm_"))
            .map(|c| (c.bone.clone(), c))
            .collect()
    }
    #[test]
    fn with_the_switch_the_collider_pass_caps_a_forearm_swollen_by_a_wide_sleeve() {
        use crate::cloth_switches::Switches;
        // A quarter of each forearm ring is a wide sleeve 7.5 in out: the 95th
        // percentile of the forearm's skin is the sleeve.
        let d = arm_model(1.8, (3, 7.5), false);
        let off = arm_colliders(&d, &Clearance::default(), Switches::OFF);
        let on = arm_colliders(&d, &Clearance::default(), Switches { arm_cap: true, ..Switches::OFF });
        assert_eq!(off.keys().collect::<Vec<_>>(), ["arm_lower_L", "arm_upper_L"]);
        assert_eq!(on.keys().collect::<Vec<_>>(), ["arm_lower_L", "arm_upper_L"]);
        // Off: the sleeve's measure. On: a quarter of the 12 in forearm.
        assert!((off["arm_lower_L"].radius_world - 7.5).abs() < 1e-4, "{}", off["arm_lower_L"].radius_world);
        assert!((on["arm_lower_L"].radius_world - 12. * ARM_RADIUS_SHARE).abs() < 1e-4, "{}", on["arm_lower_L"].radius_world);
        // The upper arm (1.8 in round 12 in) is thinner than its cap either way.
        for c in [&off["arm_upper_L"], &on["arm_upper_L"]] {
            assert!((c.radius_world - 1.8).abs() < 1e-4, "{}", c.radius_world);
        }
        // Only the radius changes: the capsule runs from joint to tip as before.
        assert_eq!(on["arm_lower_L"].endpoints_world, off["arm_lower_L"].endpoints_world);
        assert_eq!(serde_json::to_value(&on["arm_upper_L"]).unwrap(), serde_json::to_value(&off["arm_upper_L"]).unwrap());
        // Still within the moving nodes: a node 2.5 in from the forearm leaves 2.25.
        let near = Clearance { moving: vec![[2.5, 24., 55.]], anchors: vec![] };
        let capped = arm_colliders(&d, &near, Switches { arm_cap: true, ..Switches::OFF });
        assert!((capped["arm_lower_L"].radius_world - (2.5 - CLEARANCE)).abs() < 1e-4, "{}", capped["arm_lower_L"].radius_world);
    }
    /// A piece hung from the forearm with its root on the elbow joint: through
    /// the whole automatic setup (proxy, clearance, colliders).
    fn piece_setup(on: crate::cloth_switches::Switches) -> crate::secondary::Setup {
        use deadlock_project::{customization::SecondaryMotion, Project};
        let d = arm_model(1.8, (0, 0.), true);
        let mut skeleton = surface::binds(&d).unwrap().skeleton;
        skeleton.flags = vec![64; skeleton.names.len()];
        let extra: Vec<String> = skeleton.names.iter().filter(|n| n.starts_with("dmb_secondary_")).cloned().collect();
        use sha2::Digest;
        let source = deadlock_skeleton::extensions::SourceBinding {
            source_sha256: format!("{:x}", sha2::Sha256::digest(d.bytes())),
            original_sha256: "0".repeat(64),
            skeleton,
            extra_names: extra.clone(),
            required_extra_names: extra,
        };
        let mut p = Project::default();
        p.original_model = "models/heroes/independent_fixture/model.vmdl".into();
        p.customization.enabled = Some(true);
        p.customization.secondary_motion = Some(SecondaryMotion {
            enabled: Some(true),
            preset: Some("automatic".into()),
            part_kinds: Some(BTreeMap::from([("piece_0".to_string(), "accessory".to_string())])),
            ..Default::default()
        });
        p.preparation_options.values.insert("preserve_physics_bones".into(), true.into());
        p.preparation_options.values.insert("physics_roots".into(), serde_json::json!(["piece_0"]));
        crate::cloth_switches::with(on, || crate::secondary::setup(&p, &d, Some(&source), &CancellationToken::new()).unwrap().unwrap())
    }
    #[test]
    fn with_the_switch_an_arm_keeps_capsules_clear_of_a_piece_hung_on_its_elbow() {
        use crate::cloth_switches::Switches;
        assert!(crate::cloth_switches::SWITCHES.arm_spans, "on in this version");
        let (off, on) = (piece_setup(Switches::OFF), piece_setup(Switches { arm_spans: true, ..Switches::OFF }));
        assert_eq!(on.proxy, off.proxy);
        let clear = Clearance::of(&Dmx::parse(on.proxy.clone()).unwrap()).unwrap();
        // The piece's rings at the elbow and on the forearm's line lie inside the arm.
        let (elbow, hand): (V, V) = ([0., 18., 55.], [0., 30., 55.]);
        assert!(clear.moving.iter().any(|p| norm(sub(*p, elbow)) < 1.), "a moving node at the elbow");
        assert!(clear.moving.iter().any(|p| segment_distance(*p, lerp(elbow, hand, 0.4), lerp(elbow, hand, 0.6)).0 < 1.), "a moving node on the forearm");
        let arms = |s: &crate::secondary::Setup| s.body_colliders.iter().filter(|c| c.bone.starts_with("arm_")).cloned().collect::<Vec<_>>();
        // Off: no arm capsule clears them, so both arm bones have none.
        assert!(arms(&off).is_empty(), "{:?}", arms(&off));
        // On: each arm bone keeps a capsule over the part of it that is clear,
        // every moving node at least CLEARANCE outside it.
        let kept = arms(&on);
        assert_eq!(kept.iter().map(|c| c.bone.as_str()).collect::<Vec<_>>(), ["arm_upper_L", "arm_lower_L"]);
        for c in &kept {
            assert!(c.radius_world >= MIN_RADIUS && c.radius_world <= 1.8 + 1e-6, "{}: {}", c.bone, c.radius_world);
            for p in &clear.moving {
                let (distance, _) = segment_distance(*p, c.endpoints_world[0], c.endpoints_world[1]);
                assert!(distance - c.radius_world >= CLEARANCE - 1e-6, "{} holds a moving node: {distance} vs {}", c.bone, c.radius_world);
            }
            for (p, reach) in &clear.anchors {
                assert!(c.radius_world - segment_distance(*p, c.endpoints_world[0], c.endpoints_world[1]).0 < *reach);
            }
            // Each covers at least ARM_SPAN_SHORTEST of its 12 in bone and stops short of the elbow.
            let length = norm(sub(c.endpoints_world[1], c.endpoints_world[0]));
            assert!(length >= 12. * ARM_SPAN_SHORTEST - 1e-6, "{}: {length}", c.bone);
            assert!(c.endpoints_world.iter().all(|e| norm(sub(*e, elbow)) > 1.), "{}: {:?}", c.bone, c.endpoints_world);
        }
        // The other colliders are the same either way.
        let others = |s: &crate::secondary::Setup| s.body_colliders.iter().filter(|c| !c.bone.starts_with("arm_")).cloned().collect::<Vec<_>>();
        assert_eq!(serde_json::to_value(others(&on)).unwrap(), serde_json::to_value(others(&off)).unwrap());
    }
    #[test]
    fn an_arm_span_is_the_largest_clear_part_of_the_bone() {
        let (top, bottom) = ([0., 0., 0.], [0., 12., 0.]);
        let c = CancellationToken::new();
        // Nothing in the way: the whole bone from its start.
        let (ends, radius) = arm_span(&Clearance::default(), 2., top, bottom, 0.2, &c).unwrap().unwrap();
        assert_eq!(radius, 2.);
        assert!(norm(sub(ends[0], [0., 2.4, 0.])) < 1e-9 && norm(sub(ends[1], bottom)) < 1e-9, "{ends:?}");
        // Moving nodes at the tip joint: the span stops where it clears them by CLEARANCE.
        let tip = Clearance { moving: vec![[0.45, 12., 0.], [-0.45, 12., 0.]], anchors: vec![] };
        let (ends, radius) = arm_span(&tip, 2., top, bottom, 0.2, &c).unwrap().unwrap();
        assert_eq!(radius, 2.);
        assert!(ends[1][1] <= 12. - 2.2 + 1e-9 && ends[1][1] > 12. - 2.2 - 12. * ARM_SPAN_STEP, "{ends:?}");
        // Nodes all along the bone: no span is left.
        let along = Clearance { moving: (0..=24).map(|k| [0.3, k as f64 * 0.5, 0.]).collect(), anchors: vec![] };
        assert_eq!(arm_span(&along, 2., top, bottom, 0., &c).unwrap(), None);
    }
    /// A torso on the hero skeleton: pelvis at 40 in, four spine joints 4 in
    /// apart above it, hips 4 in to each side and 2 in below, thighs 18 in.
    /// The back's skin lies 3 in behind the spine (an oval tube 8 in deep and
    /// 12 in wide, its front 5 in ahead), weighted to the spine bone at its
    /// height; the butt's skin, weighted to the pelvis, lies 4 in behind the
    /// hips.
    fn torso_model() -> Dmx {
        torso_model_with(false)
    }
    /// [`torso_model`]; with `low` the butt also reaches down to 26 in, 6 in
    /// behind the hips below 32 in.
    fn torso_model_with(low: bool) -> Dmx {
        use deadlock_skeleton::export::{export_bytes, PreparedFace, PreparedMesh, PreparedReport};
        let bones: [(&str, i32, V); 10] = [
            ("pelvis", -1, [0., 0., 40.]),
            ("spine_0", 0, [0., 0., 4.]),
            ("spine_1", 1, [0., 0., 4.]),
            ("spine_2", 2, [0., 0., 4.]),
            ("spine_3", 3, [0., 0., 4.]),
            ("head", 4, [0., 0., 10.]),
            ("leg_upper_L", 0, [0., 4., -2.]),
            ("leg_lower_L", 6, [0., 0., -18.]),
            ("leg_upper_R", 0, [0., -4., -2.]),
            ("leg_lower_R", 8, [0., 0., -18.]),
        ];
        let skeleton = deadlock_skeleton::Skeleton {
            names: bones.iter().map(|b| b.0.to_string()).collect(),
            parents: bones.iter().map(|b| b.1).collect(),
            positions: bones.iter().map(|b| b.2).collect(),
            rotations: vec![[0., 0., 0., 1.]; 10],
            scales: vec![1.; 10],
            flags: vec![],
        };
        let mut mesh = PreparedMesh { name: "body".into(), positions: vec![], normals: vec![], uvs: vec![vec![]], colors: vec![], tangents: vec![], weights: vec![], faces: vec![], extra: Default::default() };
        let triangle = |mesh: &mut PreparedMesh, v: [usize; 3]| {
            let corner = mesh.normals.len();
            for _ in 0..3 {
                mesh.normals.push([0., 0., 1.]);
                mesh.uvs[0].push([0., 0.]);
            }
            mesh.faces.push(PreparedFace { vertices: v.to_vec(), corners: (corner..corner + 3).collect(), material: "models/sample/body.vmat".into() });
        };
        // The torso: rings 1 in apart from 40.5 to 56.5 in, 16 vertices each.
        for ring in 0..17 {
            let z = 40.5 + ring as f64;
            let bone = ["spine_0", "spine_1", "spine_2", "spine_3"][((z - 40.) / 4.).floor().min(3.) as usize];
            for k in 0..16 {
                let angle = k as f64 * std::f64::consts::TAU / 16.;
                mesh.positions.push([1. + 4. * angle.cos(), 6. * angle.sin(), z]);
                mesh.weights.push(vec![(bone.to_string(), 1.)]);
            }
        }
        for ring in 0..16 {
            for k in 0..16 {
                let (a, b) = (ring * 16 + k, ring * 16 + (k + 1) % 16);
                triangle(&mut mesh, [a, b, a + 16]);
                triangle(&mut mesh, [b, b + 16, a + 16]);
            }
        }
        // The butt: a sheet 4 in behind the hips, 9 vertices across, from 33 to 40 in.
        let first = mesh.positions.len();
        let bottom = if low { 26 } else { 33 };
        for row in 0..41 - bottom {
            let z = (bottom + row) as f64;
            for k in 0..9 {
                mesh.positions.push([if z < 32. { -6. } else { -4. }, -4. + k as f64, z]);
                mesh.weights.push(vec![("pelvis".to_string(), 1.)]);
            }
        }
        for row in 0..40 - bottom as usize {
            for k in 0..8 {
                let a = first + row * 9 + k;
                triangle(&mut mesh, [a, a + 1, a + 9]);
                triangle(&mut mesh, [a + 1, a + 10, a + 9]);
            }
        }
        Dmx::parse(export_bytes(&PreparedReport { meshes: vec![mesh], extra: Default::default() }, &skeleton).unwrap().0).unwrap()
    }
    fn torso_colliders_with(clear: &Clearance, on: crate::cloth_switches::Switches) -> Vec<ColliderProposal> {
        crate::cloth_switches::with(on, || leg_colliders_with(&torso_model(), clear, &BTreeSet::new(), &CancellationToken::new()).unwrap())
    }
    #[test]
    fn with_the_switch_capsules_along_the_back_and_low_on_the_butt_are_added_after_the_others() {
        use crate::cloth_switches::Switches;
        let on = Switches { torso_collider: true, ..Switches::OFF };
        let (off, with) = (torso_colliders_with(&Clearance::default(), Switches::OFF), torso_colliders_with(&Clearance::default(), on));
        // Off: the two hip capsules only (no limb has skin of its own here).
        assert_eq!(off.iter().map(|c| c.bone.as_str()).collect::<Vec<_>>(), ["pelvis", "pelvis"]);
        // On: the same capsules first, then the lower hip and the two back capsules.
        assert_eq!(with.len(), off.len() + 3);
        assert_eq!(serde_json::to_value(&with[..off.len()]).unwrap(), serde_json::to_value(&off).unwrap());
        let (hip, lower, upper) = (&with[2], &with[3], &with[4]);
        // The third hip capsule: hip to hip, 0.3 of the 18 in thigh below the hips.
        assert_eq!((hip.bone.as_str(), hip.tip_bone.as_str()), ("pelvis", "pelvis"));
        for e in hip.endpoints_world {
            assert!((e[2] - (38. - LOWER_HIP_LEVEL * 18.)).abs() < 1e-6, "{e:?}");
            assert!((e[1].abs() - 4.).abs() < 1e-6 && e[0] <= 0., "{e:?}");
        }
        // The back: pelvis to the middle spine joint and on to the highest, each
        // held by the spine bone nearest its middle.
        assert_eq!((lower.bone.as_str(), lower.tip_bone.as_str()), ("spine_0", "spine_1"));
        assert_eq!((upper.bone.as_str(), upper.tip_bone.as_str()), ("spine_2", "spine_3"));
        for (c, [from, to]) in [(lower, [40., 48.]), (upper, [48., 56.])] {
            assert!((c.endpoints_world[0][2] - from).abs() < 1e-6 && (c.endpoints_world[1][2] - to).abs() < 1e-6, "{c:?}");
            // Moved back by half the back's depth and as thick: its back surface
            // on the skin, 3 in behind the spine (the 95th percentile of the
            // oval's back within the hips' width lies just inside it).
            let set_back = -c.endpoints_world[0][0];
            assert!((set_back - c.radius_world).abs() < 1e-6, "{c:?}");
            assert!((2.8..=3. + 1e-6).contains(&(set_back + c.radius_world)), "{c:?}");
            assert!(c.endpoints_world.iter().all(|e| e[1].abs() < 1e-9));
        }
    }
    #[test]
    fn with_the_switch_a_hip_capsule_lies_halfway_down_the_thigh_on_the_skin() {
        use crate::cloth_switches::Switches;
        let on = Switches { deep_hips: true, ..Switches::OFF };
        let model = torso_model_with(true);
        let at = |s: Switches| crate::cloth_switches::with(s, || leg_colliders_with(&model, &Clearance::default(), &BTreeSet::new(), &CancellationToken::new()).unwrap());
        let (off, with) = (at(Switches::OFF), at(on));
        // The skin below the hip capsules' band changes nothing with the switch off.
        assert_eq!(serde_json::to_value(&off).unwrap(), serde_json::to_value(torso_colliders_with(&Clearance::default(), Switches::OFF)).unwrap());
        // On: the two hip capsules as before (the skin there is as deep as
        // they reach), then one more, hip to hip, half the 18 in thigh below the hips.
        assert_eq!(with.len(), off.len() + 1);
        assert_eq!(serde_json::to_value(&with[..off.len()]).unwrap(), serde_json::to_value(&off).unwrap());
        let deep = &with[off.len()];
        assert_eq!((deep.bone.as_str(), deep.tip_bone.as_str()), ("pelvis", "pelvis"));
        for e in deep.endpoints_world {
            assert!((e[2] - (38. - DEEP_HIP_LEVEL * 18.)).abs() < 1e-6, "{e:?}");
            assert!((e[1].abs() - 4.).abs() < 1e-6, "{e:?}");
        }
        // Its back surface on the skin 6 in behind the hips there, where half
        // the butt's 4 in depth above would leave it 2 in inside.
        let set_back = -deep.endpoints_world[0][0];
        assert!((set_back + deep.radius_world - 6.).abs() < 1e-6, "{deep:?}");
        // With the lower butt capsule as well (`torso_collider`), the deep one still comes last.
        let both = at(Switches { deep_hips: true, torso_collider: true, ..Switches::OFF });
        assert_eq!(serde_json::to_value(both.last().unwrap()).unwrap(), serde_json::to_value(deep).unwrap());
        assert_eq!(both.len(), with.len() + 3);
    }
    #[test]
    fn the_skin_depth_at_a_height_is_the_deepest_nearby_and_needs_enough_samples() {
        let samples: Vec<(f64, f64)> = (0..20).map(|k| (-(k as f64) * 0.5, 3. + k as f64 * 0.1)).collect();
        // Within 1 in of -2 in: heights -1 to -3 (k 2 to 6), deepest 3.6.
        assert_eq!(deep_reach(&samples, -2., 1.), 0.);
        let many: Vec<(f64, f64)> = samples.iter().flat_map(|&s| [s, s, s]).collect();
        assert!((deep_reach(&many, -2., 1.) - 3.6).abs() < 1e-9);
        assert_eq!(deep_reach(&many, 20., 1.), 0.);
    }
    #[test]
    fn with_the_switch_the_back_capsules_clear_the_cloth_at_rest() {
        use crate::cloth_switches::Switches;
        let on = Switches { torso_collider: true, ..Switches::OFF };
        let free = torso_colliders_with(&Clearance::default(), on);
        // A coat's moving node 0.2 in off the lower back, and a cloth root fixed
        // 1 in behind the spine in the chest, its nearest cloth 1 in away.
        let node: V = [-3.2, 0., 44.];
        let root: V = [-1., 0., 54.];
        let clear = Clearance { moving: vec![node], anchors: vec![(root, 1.)] };
        let held = torso_colliders_with(&clear, on);
        let back = |list: &[ColliderProposal]| list.iter().filter(|c| c.bone.starts_with("spine_")).cloned().collect::<Vec<_>>();
        let (free, held) = (back(&free), back(&held));
        assert_eq!(held.len(), 2);
        // The lower capsule keeps the node outside it by the clearance.
        let lower = &held[0];
        let gap = segment_distance(node, lower.endpoints_world[0], lower.endpoints_world[1]).0 - lower.radius_world;
        assert!(gap >= CLEARANCE - 1e-9, "{gap}");
        assert!(lower.radius_world < free[0].radius_world - 1e-3, "{} {}", lower.radius_world, free[0].radius_world);
        // The upper one leaves the fixed root a way out to its cloth.
        let upper = &held[1];
        let depth = upper.radius_world - segment_distance(root, upper.endpoints_world[0], upper.endpoints_world[1]).0;
        assert!(depth <= 1. - CLEARANCE + 1e-9, "{depth}");
        assert!(upper.radius_world < free[1].radius_world);
    }
    #[test]
    fn the_95th_percentile_ignores_a_few_outliers() {
        let mut samples: Vec<f64> = (0..100).map(|_| 4.).collect();
        samples.extend([30., 40.]);
        assert_eq!(quantile95(samples), 4.);
    }
}

/// The lowest travel limit (inches) a body-capped skirt joint keeps; 0 would
/// mean unlimited.
pub const BODY_TRAVEL_FLOOR: f64 = 0.3;

/// Body vertices in a coarse grid, for "how close does this fabric come to
/// the body" queries.
pub(crate) struct BodyGrid {
    cell: f64,
    cells: std::collections::HashMap<[i64; 3], Vec<V>>,
}
impl BodyGrid {
    pub(crate) fn new(points: &[V]) -> Self {
        let cell = 1.5;
        let mut cells: std::collections::HashMap<[i64; 3], Vec<V>> = Default::default();
        for p in points {
            cells.entry(p.map(|v| (v / cell).floor() as i64)).or_default().push(*p);
        }
        Self { cell, cells }
    }
    /// Distance from `p` to the nearest body point, if one is within `limit`.
    pub(crate) fn nearest(&self, p: V, limit: f64) -> Option<f64> {
        let reach = (limit / self.cell).ceil() as i64 + 1;
        let home = p.map(|v| (v / self.cell).floor() as i64);
        let mut best = f64::INFINITY;
        for x in -reach..=reach {
            for y in -reach..=reach {
                for z in -reach..=reach {
                    for q in self.cells.get(&[home[0] + x, home[1] + y, home[2] + z]).into_iter().flatten() {
                        best = best.min(dot(sub(*q, p), sub(*q, p)).sqrt());
                    }
                }
            }
        }
        (best <= limit).then_some(best)
    }
}

/// A point on its way toward the body counts as touching it within this many
/// inches of a body point.
pub const WAY_CONTACT: f64 = 0.5;
/// How far a joint may go from `from` straight toward `to`, at most `reach`
/// inches, before it comes within [`WAY_CONTACT`] of the body, with the point
/// where it does; `None` when it never does on that stretch.
pub(crate) fn way_to_body(grid: &BodyGrid, from: V, to: V, reach: f64) -> Option<(f64, V)> {
    const STEP: f64 = 0.25;
    let way = sub(to, from);
    let length = norm(way);
    if length <= 1e-9 { return None; }
    let end = reach.min(length);
    let mut s: f64 = 0.;
    loop {
        let at = [from[0] + way[0] / length * s, from[1] + way[1] / length * s, from[2] + way[2] / length * s];
        if grid.nearest(at, WAY_CONTACT).is_some() { return Some((s, at)); }
        if s >= end { return None; }
        s = (s + STEP).min(end);
    }
}
/// The body points of a model, as `fabric_gaps` measures to them: drawn
/// vertices that bones outside `moving` weight at least half.
pub(crate) fn body_grid(d: &Dmx, moving: &std::collections::BTreeSet<usize>, cancel: &CancellationToken) -> Result<BodyGrid> {
    let bind = surface::binds(d)?;
    let lookup = bind.skeleton.indices();
    let palette: Vec<Option<usize>> = bind.palette.iter().map(|&e| lookup.get(d.elements[e].name.as_str()).copied()).collect();
    let mut body = vec![];
    for mesh in surface::mesh_data(d)?.values() {
        for i in 0..mesh.positions.len() {
            if i % 4096 == 0 { cancel.check()?; }
            if !mesh.drawn[i] { continue; }
            let still: f64 = mesh.joints[i].iter().zip(&mesh.weights[i])
                .filter(|(slot, _)| !palette.get(**slot).copied().flatten().is_some_and(|bone| moving.contains(&bone)))
                .map(|(_, w)| w).sum();
            if still >= 0.5 { body.push(mesh.positions[i]); }
        }
    }
    Ok(BodyGrid::new(&body))
}

/// How close each moving joint's own fabric comes to the body, for the joints
/// in `joints` (skeleton indices). A drawn vertex is fabric of the moving bone
/// that weights it most, when moving bones weight it at least half; it is body
/// when bones outside `moving` weight it at least half. Gaps beyond `limit`
/// are left out, and so are joints with no fabric of their own.
pub(crate) fn fabric_gaps(
    d: &Dmx,
    moving: &std::collections::BTreeSet<usize>,
    joints: &std::collections::BTreeSet<usize>,
    limit: f64,
    cancel: &CancellationToken,
) -> Result<std::collections::BTreeMap<usize, f64>> {
    let bind = surface::binds(d)?;
    let lookup = bind.skeleton.indices();
    let palette: Vec<Option<usize>> = bind.palette.iter().map(|&e| lookup.get(d.elements[e].name.as_str()).copied()).collect();
    let mut body = vec![];
    let mut fabric: std::collections::BTreeMap<usize, Vec<V>> = Default::default();
    for mesh in surface::mesh_data(d)?.values() {
        for i in 0..mesh.positions.len() {
            if i % 4096 == 0 {
                cancel.check()?;
            }
            if !mesh.drawn[i] {
                continue;
            }
            let (mut still, mut moved) = (0., 0.);
            let mut weights: std::collections::BTreeMap<usize, f64> = Default::default();
            for (slot, w) in mesh.joints[i].iter().zip(&mesh.weights[i]) {
                match palette.get(*slot).copied().flatten() {
                    Some(bone) if moving.contains(&bone) => {
                        moved += w;
                        *weights.entry(bone).or_default() += w;
                    }
                    _ => still += w,
                }
            }
            if still >= 0.5 {
                body.push(mesh.positions[i]);
            } else if moved >= 0.5 {
                if let Some((&bone, _)) = weights.iter().max_by(|a, b| a.1.total_cmp(b.1)) {
                    if joints.contains(&bone) {
                        fabric.entry(bone).or_default().push(mesh.positions[i]);
                    }
                }
            }
        }
    }
    let grid = BodyGrid::new(&body);
    let mut gaps = std::collections::BTreeMap::new();
    for (bone, points) in fabric {
        cancel.check()?;
        let step = points.len().div_ceil(256).max(1);
        let gap = points.iter().step_by(step).filter_map(|p| grid.nearest(*p, limit)).fold(f64::INFINITY, f64::min);
        if gap.is_finite() {
            gaps.insert(bone, gap);
        }
    }
    Ok(gaps)
}

/// A skirt joint's travel limit, capped so its fabric cannot reach the body:
/// at most the fabric's gap to the body less [`CLEARANCE`], never below
/// [`BODY_TRAVEL_FLOOR`].
pub fn body_capped_skirt_travel(travel: f64, gap: Option<f64>) -> f64 {
    match gap {
        Some(gap) => travel.min((gap - CLEARANCE).max(BODY_TRAVEL_FLOOR)),
        None => travel,
    }
}
