//! The hero's arms in its own animations, for the model's own arms
//! (`deadlock_preparation::own_arms`): read once at preparation from the game's
//! compiled clips, the ones the game plays.
//!
//! Which animations: every clip an animation graph of the hero names
//! (`deadlock_components::motion::catalog`, `graph_named`), except copies the
//! compiler derived from another clip, sampled at `own_arms::CLIP_TIMES` of its
//! length. An additive clip is played over the hero's standing clip at its
//! start (the first of `stance::CLIPS` the graphs name, else the best
//! `stance::rank`); one whose skeleton differs from the stand's is skipped, as
//! is a clip that cannot be read. Each pose places the hero's own skeleton
//! from the clip's bone values (a bone the clip does not hold keeps its rest).
use crate::invalid;
use deadlock_core::{CancellationToken, CoreError, Result};
use deadlock_preparation::clip_decode::{self, Clip, Local};
use deadlock_preparation::own_arms::{Fallback, HeroPoses, Pose, PoseFrame, CLIP_TIMES, POSES_POLICY};
use deadlock_skeleton::Skeleton;
use std::collections::{BTreeMap, BTreeSet};

type V = [f64; 3];
type Q = [f64; 4];
fn qmul(a: Q, b: Q) -> Q {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
fn qrot(q: Q, v: V) -> V {
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let t = [2. * (y * v[2] - z * v[1]), 2. * (z * v[0] - x * v[2]), 2. * (x * v[1] - y * v[0])];
    [v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0]]
}
fn norm(q: Q) -> Q {
    let n = q.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
    q.map(|v| v / n)
}
#[derive(Clone, Copy)]
struct T {
    p: V,
    q: Q,
    s: f64,
}
impl T {
    fn mul(&self, l: &T) -> T {
        T { p: { let o = qrot(self.q, l.p.map(|v| v * self.s)); [self.p[0] + o[0], self.p[1] + o[1], self.p[2] + o[2]] }, q: norm(qmul(self.q, l.q)), s: self.s * l.s }
    }
}

/// Model-space places of `wanted` bones of the hero skeleton for one set of clip values.
fn place(skeleton: &Skeleton, clip: &BTreeMap<&str, &Local>, wanted: &BTreeSet<String>) -> BTreeMap<String, Pose> {
    let mut world: Vec<T> = Vec::with_capacity(skeleton.names.len());
    for k in 0..skeleton.names.len() {
        let local = match clip.get(skeleton.names[k].as_str()) {
            Some(l) => T { p: l.position, q: norm(l.rotation), s: l.scale },
            None => T { p: skeleton.positions[k], q: norm(skeleton.rotations[k]), s: skeleton.scales[k] },
        };
        let p = skeleton.parents[k];
        world.push(if p < 0 { local } else { world[p as usize].mul(&local) });
    }
    skeleton.names.iter().zip(&world).filter(|(n, _)| wanted.contains(*n)).map(|(n, t)| (n.clone(), Pose { position: t.p, rotation: t.q })).collect()
}

fn stem(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).trim_end_matches("_c").trim_end_matches(".vnmclip").to_ascii_lowercase()
}

/// The hero's arm poses (`HeroPoses`) for the model's own arms; `roles` are
/// the hero's body roles its arm bones are found by (`own_arms::hero_roles`).
/// Refused when one of the game's files could not be read: poses of only some
/// of the clips would set the arms another way.
pub fn sample(archive: &deadlock_vpk::Vpk, hero_model: &str, skeleton: &Skeleton, roles: &BTreeMap<String, String>, cancel: &CancellationToken) -> Result<HeroPoses> {
    deadlock_components::unread::whole(archive, || sample_clips(archive, hero_model, skeleton, roles, cancel))
}
/// `sample` from the game's package `pak`; without them, what the preparation says of it and the error.
pub fn from_game(pak: &std::path::Path, hero_model: &str, skeleton: &Skeleton, roles: &BTreeMap<String, String>, cancel: &CancellationToken) -> std::result::Result<HeroPoses, (Fallback, CoreError)> {
    let archive = deadlock_vpk::Vpk::open(pak).map_err(|error| {
        let reason = if deadlock_components::unread::held(&error) { Fallback::GameUnread } else { Fallback::Poses };
        (reason, deadlock_components::unread::game_archive(pak, error))
    })?;
    sample(&archive, hero_model, skeleton, roles, cancel).map_err(|error| {
        let unread = matches!(&error, CoreError::Integrity(text) if text.starts_with(deadlock_components::unread::UNREAD));
        (if unread { Fallback::GameUnread } else { Fallback::Poses }, error)
    })
}
fn sample_clips(archive: &deadlock_vpk::Vpk, hero_model: &str, skeleton: &Skeleton, roles: &BTreeMap<String, String>, cancel: &CancellationToken) -> Result<HeroPoses> {
    let wanted: BTreeSet<String> = deadlock_preparation::own_arms::pose_bones(skeleton, roles).into_iter().collect();
    let catalog = deadlock_components::motion::catalog(archive, hero_model, cancel, |_| {})?;
    let mut clips: Vec<String> = catalog.iter().filter(|c| c.details.graph_named && c.details.derived_from.is_none()).map(|c| c.row.target.clone()).collect();
    clips.sort();
    clips.dedup();
    let read = |path: &str| -> Option<Clip> { archive.read(path).ok().and_then(|raw| Clip::decode(&raw).ok()) };
    // The standing clip additive clips are played over.
    let stems: BTreeMap<String, &String> = clips.iter().map(|c| (stem(c), c)).collect();
    let stand = deadlock_preparation::stance::CLIPS
        .iter()
        .find_map(|name| stems.get(*name).map(|c| (*c).clone()))
        .or_else(|| {
            let mut ranked: Vec<_> = clips.iter().filter_map(|c| Some((deadlock_preparation::stance::rank(&stem(c))?, c.clone()))).collect();
            ranked.sort();
            ranked.into_iter().next().map(|(_, c)| c)
        });
    let stand_clip = stand.as_deref().and_then(read);
    let mut skeletons: BTreeMap<String, Option<clip_decode::Skeleton>> = BTreeMap::new();
    let mut out = HeroPoses { policy: POSES_POLICY.into(), stand: stand.clone(), ..Default::default() };
    for path in clips {
        cancel.check()?;
        let Some(clip) = read(&path) else {
            out.skipped.push(path);
            continue;
        };
        let skel = skeletons
            .entry(clip.skeleton.clone())
            .or_insert_with(|| archive.read(&format!("{}_c", clip.skeleton)).ok().and_then(|raw| clip_decode::Skeleton::decode(&raw).ok()))
            .clone();
        let Some(skel) = skel else {
            out.skipped.push(path);
            continue;
        };
        if clip.frames.first().map(Vec::len) != Some(skel.names.len()) {
            out.skipped.push(path);
            continue;
        }
        let base = if clip.additive {
            match stand_clip.as_ref().filter(|s| s.skeleton == clip.skeleton && s.frames.first().map(Vec::len) == Some(skel.names.len())) {
                Some(s) => Some(s.locals_at(0.)),
                None => {
                    out.skipped.push(path);
                    continue;
                }
            }
        } else {
            None
        };
        for share in CLIP_TIMES {
            let at = share * clip.duration;
            let mut locals = clip.locals_at(at);
            if let Some(base) = &base {
                locals = clip_decode::layer(base, &locals);
            }
            let values: BTreeMap<&str, &Local> = skel.names.iter().map(String::as_str).zip(&locals).collect();
            out.frames.push(PoseFrame { clip: path.clone(), at, bones: place(skeleton, &values, &wanted) });
        }
        out.clips.push(path);
    }
    if out.frames.is_empty() {
        return Err(invalid(deadlock_preparation::own_arms::NO_POSES));
    }
    Ok(out)
}
