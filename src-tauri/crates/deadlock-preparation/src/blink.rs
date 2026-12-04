//! A blink keyed into a clip the app makes (`MadeClip::blink`, off unless
//! set): the hero's own upper eyelid bones (`face::HERO_BONES`) turn down
//! about the line through both lids, on top of whatever the animation does,
//! every few seconds. The game's own animations never blink. Each blink
//! closes, holds and opens again inside the clip, away from its first and
//! last frame, so a looping clip has no blink cut at the seam.
use crate::clip_author::{conj, worlds};
use crate::clip_decode::{normalize, product, Local, Skeleton};
use crate::face::{hero_bone, Part};
use deadlock_project::made_clip::Blink;
use serde::{Deserialize, Serialize};

/// The refusal when the clip's hero has no upper eyelid bones of its own.
pub const NO_LIDS: &str = "A blink needs the hero's own upper eyelid bones, and this hero has none. Turn the blink off for this animation.";
/// Seconds the lids take to close and to open.
pub const CLOSING: f64 = 0.06;
pub const OPENING: f64 = 0.08;
/// No blink starts or ends closer than this to the clip's first or last frame.
pub const EDGE: f64 = 0.05;

/// What the blink did.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BlinkReport {
    /// The hero's lid bones it turned.
    pub lids: Vec<String>,
    /// How many blinks fit into the clip (0: the clip is too short for one).
    pub blinks: usize,
}

/// When the blinks start (seconds): the first after half the interval, then
/// one per interval, each wholly inside the clip.
pub fn starts(duration: f64, blink: &Blink) -> Vec<f64> {
    let length = CLOSING + blink.closed_seconds + OPENING;
    let mut out = vec![];
    let mut at = (blink.every_seconds / 2.).max(EDGE);
    while at + length <= duration - EDGE + 1e-9 {
        out.push(at);
        at += blink.every_seconds;
    }
    out
}

/// How closed the lids are at `t` (0 open, 1 closed).
pub fn closed(t: f64, starts: &[f64], blink: &Blink) -> f64 {
    let smooth = |x: f64| {
        let x = x.clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    starts
        .iter()
        .map(|&s| {
            let d = t - s;
            if d <= 0. {
                0.
            } else if d < CLOSING {
                smooth(d / CLOSING)
            } else if d <= CLOSING + blink.closed_seconds {
                1.
            } else {
                1. - smooth((d - CLOSING - blink.closed_seconds) / OPENING)
            }
        })
        .fold(0., f64::max)
}

fn turn(axis: [f64; 3], degrees: f64) -> [f64; 4] {
    let (s, c) = (degrees.to_radians() / 2.).sin_cos();
    [axis[0] * s, axis[1] * s, axis[2] * s, c]
}

/// Keys the blink into `frames` (the clip's frames over `duration` seconds,
/// evenly spaced) of a clip on `skel`.
pub fn apply(skel: &Skeleton, frames: &mut [Vec<Local>], duration: f64, blink: &Blink) -> Result<BlinkReport, &'static str> {
    apply_at(skel, frames, duration, blink, &starts(duration, blink))
}

/// `apply` with the blinks starting at `starts` (seconds).
pub fn apply_at(skel: &Skeleton, frames: &mut [Vec<Local>], duration: f64, blink: &Blink, starts: &[f64]) -> Result<BlinkReport, &'static str> {
    let bones: Vec<crate::algorithms::Bone> = skel
        .names
        .iter()
        .map(|n| crate::algorithms::Bone { name: n.clone(), parent: None, position: [0.; 3], details: Default::default() })
        .collect();
    let (Some(left), Some(right)) = (hero_bone(&bones, Part::LidL), hero_bone(&bones, Part::LidR)) else {
        return Err(NO_LIDS);
    };
    let index = |name: &str| skel.names.iter().position(|n| n == name);
    let (Some(l), Some(r)) = (index(&left), index(&right)) else { return Err(NO_LIDS) };
    let n = frames.len();
    if n >= 2 {
        for (f, frame) in frames.iter_mut().enumerate() {
            let w = closed(duration * f as f64 / (n - 1) as f64, starts, blink);
            if w <= 0. {
                continue;
            }
            let world = worlds(skel, frame).map_err(|_| NO_LIDS)?;
            // The line through both lids, pointing to the left one: turning
            // about it by a positive angle tips the front of the lids down.
            let d = [0, 1, 2].map(|k| world[l].1[k] - world[r].1[k]);
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if len < 1e-9 {
                continue;
            }
            let q = turn(d.map(|x| x / len), w * blink.closed_degrees);
            for i in [l, r] {
                turn_in_world(skel, &world, frame, i, q);
            }
        }
    }
    Ok(BlinkReport { lids: vec![left, right], blinks: starts.len() })
}

/// Turns bone `i` of `frame` by the model-space rotation `q` about its own
/// place (`world`: the frame's model-space transforms before the turn).
pub fn turn_in_world(skel: &Skeleton, world: &[([f64; 4], [f64; 3])], frame: &mut [Local], i: usize, q: [f64; 4]) {
    let parent = if skel.parents[i] < 0 { [0., 0., 0., 1.] } else { world[skel.parents[i] as usize].0 };
    let local = frame[i].rotation;
    frame[i].rotation = normalize(product(product(conj(parent), product(q, parent)), local));
}

/// A turn of `degrees` about the unit `axis`.
pub fn turn_about(axis: [f64; 3], degrees: f64) -> [f64; 4] {
    turn(axis, degrees)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip_author::rotate;

    /// x forward, y left, z up: a head with both upper lids at the eyes, the
    /// head turned a quarter turn about z (lids still turn about their line).
    fn skeleton() -> Skeleton {
        let at = |p: [f64; 3], q: [f64; 4]| Local { position: p, rotation: q, scale: 1. };
        let quarter = [0., 0., (std::f64::consts::FRAC_PI_4).sin(), (std::f64::consts::FRAC_PI_4).cos()];
        Skeleton {
            id: "s".into(),
            names: vec!["root".into(), "head".into(), "lid_upper_mid_pivot_L".into(), "lid_upper_mid_pivot_R".into()],
            parents: vec![-1, 0, 1, 1],
            reference: vec![at([0.; 3], [0., 0., 0., 1.]), at([0., 0., 60.], quarter), at([2., 1.2, 3.], [0., 0., 0., 1.]), at([2., -1.2, 3.], [0., 0., 0., 1.])],
        }
    }

    #[test]
    fn blinks_fit_inside_the_clip_away_from_its_ends() {
        let blink = Blink::default();
        assert_eq!(starts(10., &blink), vec![2., 6.]);
        assert!(starts(0.2, &blink).is_empty(), "too short for one blink");
        let s = starts(10., &blink);
        assert_eq!(closed(0., &s, &blink), 0.);
        assert_eq!(closed(10., &s, &blink), 0.);
        assert_eq!(closed(2. + CLOSING + 0.05, &s, &blink), 1.);
        let half = closed(2. + CLOSING / 2., &s, &blink);
        assert!(half > 0.4 && half < 0.6, "{half}");
        assert_eq!(closed(2. + CLOSING + blink.closed_seconds + OPENING + 0.01, &s, &blink), 0.);
    }

    #[test]
    fn a_closed_lid_tips_its_front_down_and_open_frames_are_untouched() {
        let skel = skeleton();
        let blink = Blink { every_seconds: 2., closed_seconds: 0.5, closed_degrees: 30. };
        let mut frames = vec![skel.reference.clone(); 41];
        let report = apply(&skel, &mut frames, 2., &blink).unwrap();
        assert_eq!(report, BlinkReport { lids: vec!["lid_upper_mid_pivot_L".into(), "lid_upper_mid_pivot_R".into()], blinks: 1 });
        assert_eq!(frames[0], skel.reference, "the first frame is open");
        assert_eq!(frames[40], skel.reference, "the last frame is open");
        // At 1.3 s the lids are closed: the lid's forward direction (the
        // head's, turned a quarter about z) now points 30 degrees down.
        let world = worlds(&skel, &frames[26]).unwrap();
        for lid in [2, 3] {
            let forward = rotate(world[lid].0, [1., 0., 0.]);
            let head_forward = rotate(world[1].0, [1., 0., 0.]);
            let down = -forward[2];
            assert!((down - 30f64.to_radians().sin()).abs() < 1e-9, "{forward:?}");
            let level: f64 = (0..2).map(|k| forward[k] * head_forward[k]).sum();
            assert!((level - 30f64.to_radians().cos()).abs() < 1e-9);
            assert_eq!(frames[26][lid].position, skel.reference[lid].position, "the lid turns in place");
        }
        assert_eq!(frames[26][1], skel.reference[1], "nothing but the lids moves");
    }

    #[test]
    fn a_hero_without_upper_lids_is_refused() {
        let mut skel = skeleton();
        skel.names[3] = "lid_lower_mid_pivot_R".into();
        let mut frames = vec![skel.reference.clone(); 3];
        assert_eq!(apply(&skel, &mut frames, 1., &Blink::default()), Err(NO_LIDS));
    }
}
