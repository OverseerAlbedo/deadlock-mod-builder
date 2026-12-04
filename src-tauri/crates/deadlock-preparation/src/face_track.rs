//! Face movement the app adds to a hero's own clips (Fit & review → Face in
//! the game, Beta; off unless chosen): the eyes glance around now and then,
//! the mouth opens a little now and then and the upper eyelids blink, on the
//! hero's own face bones (`face::HERO_BONES`), on top of whatever the clip
//! does. Every movement lies wholly inside the clip, away from its first and
//! last frame, so each clip starts and ends as the game made it and a switch
//! from one clip to another never jumps. Where the movements fall is fixed per
//! clip (`seed`): the same choices give the same bytes.
use crate::blink::{self, turn_about, turn_in_world};
use crate::clip_author::{conj, rotate, worlds};
use crate::clip_decode::{Local, Skeleton};
use crate::face::{hero_bone, Part};
use deadlock_project::made_clip::Blink;
use serde::{Deserialize, Serialize};

/// The name of this way of moving the face (recorded with every clip it made).
pub const POLICY: &str = "face-track-v1";
/// The eyes and the blink turn about the hero's own eye and eyelid bones: farther than this
/// (inches, the model's eye points from the hero's eye bones after the fit, made_lids.reach) the
/// page does not offer them and a build leaves them out. A face 3.8 in from them (the lids 4.5 in)
/// still closes 44 to 70 % and looks right; 6.7 in below them the lids cannot close at all.
pub const EYES_REACH_INCHES: f64 = 5.0;
/// The heroes whose own animations get the face movement (models, without `_c`).
pub const HEROES: [&str; 1] = ["models/heroes_wip/abrams/abrams.vmdl"];

/// Whether the app moves the face of the hero with this model (any case, with or without `_c`).
pub fn moves_hero(model: &str) -> bool {
    let key = deadlock_core::text::casefold(model.trim().trim_end_matches("_c").trim_end_matches("_C"));
    HEROES.iter().any(|h| deadlock_core::text::casefold(h) == key)
}
/// How far the eyes glance (degrees): limits and the value a new choice starts with.
pub const EYES: (f64, f64) = (2., 25.);
pub const EYES_DEFAULT: f64 = 10.;
/// How far the mouth opens (degrees of the jaw): limits and the starting value.
pub const JAW: (f64, f64) = (1., 20.);
pub const JAW_DEFAULT: f64 = 5.;
/// About one glance per this many seconds; each turns in `GLANCE_MOVE`, holds `GLANCE_HOLD`, turns back.
pub const GLANCE_EVERY: f64 = 2.5;
pub const GLANCE_MOVE: f64 = 0.09;
pub const GLANCE_HOLD: f64 = 0.8;
/// About one opening of the mouth per this many seconds; it opens in `JAW_MOVE`, stays `JAW_HOLD`, closes.
pub const JAW_EVERY: f64 = 5.;
pub const JAW_MOVE: f64 = 0.25;
pub const JAW_HOLD: f64 = 0.3;
/// Nothing moves closer than this to a clip's first or last frame (seconds).
pub const EDGE: f64 = 0.1;
/// The refusal of amounts outside the limits.
pub const BAD_AMOUNTS: &str = "Face in the game: the eyes move 2 to 25 degrees and the mouth opens 1 to 20 degrees.";

/// The saved amounts (`face_motion` of the preparation choices): absent
/// parts are not moved by the app.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Amounts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eyes_degrees: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jaw_degrees: Option<f64>,
}
impl Amounts {
    pub fn validate(&self) -> Result<(), &'static str> {
        let inside = |v: Option<f64>, (low, high): (f64, f64)| v.is_none_or(|v| v.is_finite() && (low..=high).contains(&v));
        if inside(self.eyes_degrees, EYES) && inside(self.jaw_degrees, JAW) {
            Ok(())
        } else {
            Err(BAD_AMOUNTS)
        }
    }
}

/// What one build adds to the hero's clips.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Moves {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eyes_degrees: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jaw_degrees: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blink: Option<Blink>,
    /// The jaw held at its reference pose (the model's closed mouth) on every
    /// frame where a clip holds it elsewhere (`JAW_REST_DEGREES`, `JAW_REST_DISTANCE`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub jaw_at_rest: bool,
}
impl Moves {
    pub fn any(&self) -> bool {
        self.eyes_degrees.is_some() || self.jaw_degrees.is_some() || self.blink.is_some() || self.jaw_at_rest
    }
}

/// Where a clip holds the jaw farther than this from its reference pose
/// (degrees, or distance in the skeleton's units), `Moves::jaw_at_rest` puts it
/// back. Some of the hero's clips hold it 4.6 to 7 degrees and 0.1 to 0.16 off;
/// most hold it exactly at the reference.
pub const JAW_REST_DEGREES: f64 = 0.05;
pub const JAW_REST_DISTANCE: f64 = 0.005;

/// How many movements one clip got.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub glances: usize,
    pub mouth: usize,
    pub blinks: usize,
    /// The clip held the jaw away from its reference pose and now does not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub jaw_rested: bool,
}

/// The clip's own seed (from its path, any case).
pub fn seed(name: &str) -> u64 {
    name.to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

struct Draws(u64);
impl Draws {
    /// The next number in [0, 1).
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// When the movements of `length` seconds start in a clip of `duration`:
/// about one per `every` seconds (one in a clip at least half that long),
/// each in its own share of the clip and wholly inside [EDGE, duration − EDGE].
fn events(duration: f64, every: f64, length: f64, draws: &mut Draws) -> Vec<f64> {
    let count = (duration / every).round().max(if duration >= every / 2. { 1. } else { 0. }) as usize;
    let mut out = vec![];
    if count == 0 {
        return out;
    }
    let share = duration / count as f64;
    for i in 0..count {
        let low = (i as f64 * share).max(EDGE);
        let high = ((i + 1) as f64 * share).min(duration - EDGE) - length;
        let jitter = draws.next();
        if high >= low {
            out.push(low + (high - low) * jitter);
        }
    }
    out
}

/// 0 before `start`, rising over `rise`, 1 for `hold`, falling over `rise`.
fn envelope(t: f64, start: f64, rise: f64, hold: f64) -> f64 {
    let smooth = |x: f64| {
        let x = x.clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    let d = t - start;
    if d <= 0. || d >= 2. * rise + hold {
        0.
    } else if d < rise {
        smooth(d / rise)
    } else if d <= rise + hold {
        1.
    } else {
        1. - smooth((d - rise - hold) / rise)
    }
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (len > 1e-9).then(|| v.map(|x| x / len))
}

/// Adds `moves` to `frames` (a clip of `duration` seconds on `skel`, evenly
/// spaced frames). The eyes turn about the head's up line and the line
/// through both eyes; the jaw turns about that line, its front down; the
/// blink is `blink::apply_at`. With `jaw_at_rest` the jaw starts every frame
/// at its reference pose, so an opening turns from the closed mouth. A part
/// the hero lacks is left alone, except the blink (`blink::NO_LIDS`). A single
/// pose (one frame) only gets the jaw at rest.
pub fn apply(skel: &Skeleton, frames: &mut [Vec<Local>], duration: f64, moves: &Moves, seed: u64) -> Result<Report, &'static str> {
    let report = Report::default();
    let n = frames.len();
    if n == 0 || !moves.any() {
        return Ok(report);
    }
    if n == 1 {
        let moves = Moves { jaw_at_rest: moves.jaw_at_rest, ..Moves::default() };
        if !moves.any() {
            return Ok(report);
        }
        return apply_frames(skel, frames, 0., &moves, seed, report);
    }
    apply_frames(skel, frames, duration, moves, seed, report)
}

/// `frames` with the hero's jaw at its reference pose wherever it is held
/// farther from it than the jaw's limits (`Moves::jaw_at_rest`; the clips made
/// from an animation that leaves the jaw to the game's clip). Whether anything changed.
pub fn rest_jaw(skel: &Skeleton, frames: &mut [Vec<Local>]) -> bool {
    let bones: Vec<crate::algorithms::Bone> = skel.names.iter().map(|n| crate::algorithms::Bone { name: n.clone(), parent: None, position: [0.; 3], details: Default::default() }).collect();
    let Some(j) = hero_bone(&bones, Part::Jaw).and_then(|name| skel.names.iter().position(|n| *n == name)) else { return false };
    let mut changed = false;
    for frame in frames.iter_mut() {
        if frame.get(j).is_some_and(|held| off_rest(held, &skel.reference[j])) {
            frame[j] = skel.reference[j];
            changed = true;
        }
    }
    changed
}

/// An additive clip (`frames` are changes on top of another clip) with the
/// jaw's change taken out where it is larger than the jaw's limits, so the jaw
/// stays where the clip below holds it (`Moves::jaw_at_rest`). Some of the
/// hero's poses add 6.73 degrees to the jaw. Whether anything changed.
pub fn rest_jaw_additive(skel: &Skeleton, frames: &mut [Vec<Local>]) -> bool {
    let bones: Vec<crate::algorithms::Bone> = skel.names.iter().map(|n| crate::algorithms::Bone { name: n.clone(), parent: None, position: [0.; 3], details: Default::default() }).collect();
    let Some(j) = hero_bone(&bones, Part::Jaw).and_then(|name| skel.names.iter().position(|n| *n == name)) else { return false };
    let mut changed = false;
    for frame in frames.iter_mut() {
        let Some(held) = frame.get_mut(j) else { continue };
        // Its scale is the clip's own way of adding (kept).
        let none = Local { position: [0.; 3], rotation: [0., 0., 0., 1.], scale: held.scale };
        if off_rest(held, &none) {
            *held = none;
            changed = true;
        }
    }
    changed
}

/// Whether `local` is farther from `reference` than the jaw's limits.
fn off_rest(local: &Local, reference: &Local) -> bool {
    let distance = (0..3).map(|k| (local.position[k] - reference.position[k]).powi(2)).sum::<f64>().sqrt();
    crate::clip_encode::angle(local.rotation, reference.rotation).to_degrees() > JAW_REST_DEGREES || distance > JAW_REST_DISTANCE || (local.scale - reference.scale).abs() > 1e-4
}

fn apply_frames(skel: &Skeleton, frames: &mut [Vec<Local>], duration: f64, moves: &Moves, seed: u64, mut report: Report) -> Result<Report, &'static str> {
    let n = frames.len();
    let mut draws = Draws(seed | 1);
    let bones: Vec<crate::algorithms::Bone> = skel.names.iter().map(|n| crate::algorithms::Bone { name: n.clone(), parent: None, position: [0.; 3], details: Default::default() }).collect();
    let index = |part: Part| hero_bone(&bones, part).and_then(|name| skel.names.iter().position(|n| *n == name));
    let (eye_l, eye_r, jaw) = (index(Part::EyeL), index(Part::EyeR), index(Part::Jaw));
    // The head's lines at rest, in the head's own space: left (through both
    // eyes, or the hero's left when there are no eyes) and up.
    let rest = worlds(skel, &skel.reference).map_err(|_| blink::NO_LIDS)?;
    let head = skel.names.iter().position(|n| n == "head").or_else(|| eye_l.and_then(|i| usize::try_from(skel.parents[i]).ok()));
    let lines = head.map(|h| {
        let left = eye_l.zip(eye_r).and_then(|(l, r)| unit([0, 1, 2].map(|k| rest[l].1[k] - rest[r].1[k]))).unwrap_or([0., 1., 0.]);
        let up_model = [0., 0., 1.];
        let along: f64 = (0..3).map(|k| up_model[k] * left[k]).sum();
        let up = unit([0, 1, 2].map(|k| up_model[k] - along * left[k])).unwrap_or(up_model);
        let back = conj(rest[h].0);
        (h, rotate(back, left), rotate(back, up))
    });
    let glances: Vec<(f64, f64, f64)> = match (moves.eyes_degrees, eye_l.zip(eye_r), lines) {
        (Some(amount), Some(_), Some(_)) => events(duration, GLANCE_EVERY, 2. * GLANCE_MOVE + GLANCE_HOLD, &mut draws)
            .into_iter()
            .map(|start| {
                let side = if draws.next() < 0.5 { -1. } else { 1. };
                let yaw = side * amount * (0.5 + 0.5 * draws.next());
                let pitch = amount * 0.35 * (2. * draws.next() - 1.);
                (start, yaw, pitch)
            })
            .collect(),
        _ => vec![],
    };
    let openings: Vec<f64> = match (moves.jaw_degrees, jaw, lines) {
        (Some(_), Some(_), Some(_)) => events(duration, JAW_EVERY, 2. * JAW_MOVE + JAW_HOLD, &mut draws),
        _ => vec![],
    };
    report.glances = glances.len();
    report.mouth = openings.len();
    let rest_jaw = jaw.filter(|_| moves.jaw_at_rest);
    if let Some((h, left_h, up_h)) = lines {
        for (f, frame) in frames.iter_mut().enumerate() {
            if let Some(j) = rest_jaw {
                if off_rest(&frame[j], &skel.reference[j]) {
                    frame[j] = skel.reference[j];
                    report.jaw_rested = true;
                }
            }
            let t = if n > 1 { duration * f as f64 / (n - 1) as f64 } else { 0. };
            let glance = glances.iter().map(|&(s, yaw, pitch)| (envelope(t, s, GLANCE_MOVE, GLANCE_HOLD), yaw, pitch)).find(|g| g.0 > 0.);
            let open = openings.iter().map(|&s| envelope(t, s, JAW_MOVE, JAW_HOLD)).fold(0., f64::max);
            if glance.is_none() && open <= 0. {
                continue;
            }
            let world = worlds(skel, frame).map_err(|_| blink::NO_LIDS)?;
            let left = rotate(world[h].0, left_h);
            let up = rotate(world[h].0, up_h);
            if let (Some((w, yaw, pitch)), Some((l, r))) = (glance, eye_l.zip(eye_r)) {
                let q = crate::clip_decode::product(turn_about(up, w * yaw), turn_about(left, w * pitch));
                for i in [l, r] {
                    turn_in_world(skel, &world, frame, i, q);
                }
            }
            if let (Some(amount), Some(j)) = (moves.jaw_degrees, jaw) {
                if open > 0. {
                    turn_in_world(skel, &world, frame, j, turn_about(left, open * amount));
                }
            }
        }
    }
    if let (Some(b), true) = (&moves.blink, n >= 2) {
        let starts = events(duration, b.every_seconds, blink::CLOSING + b.closed_seconds + blink::OPENING, &mut draws);
        report.blinks = blink::apply_at(skel, frames, duration, b, &starts)?.blinks;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip_encode::angle;

    /// x forward, y left, z up; the head turned a quarter turn about z.
    fn skeleton() -> Skeleton {
        let at = |p: [f64; 3]| Local { position: p, rotation: [0., 0., 0., 1.], scale: 1. };
        let quarter = [0., 0., (std::f64::consts::FRAC_PI_4).sin(), (std::f64::consts::FRAC_PI_4).cos()];
        Skeleton {
            id: "s".into(),
            names: ["root", "head", "eye_L", "eye_R", "jaw", "lid_upper_mid_pivot_L", "lid_upper_mid_pivot_R"].map(String::from).to_vec(),
            parents: vec![-1, 0, 1, 1, 1, 1, 1],
            reference: vec![at([0.; 3]), Local { position: [0., 0., 60.], rotation: quarter, scale: 1. }, at([2., 1.2, 3.]), at([2., -1.2, 3.]), at([0.5, 0., -1.]), at([2., 1.2, 3.2]), at([2., -1.2, 3.2])],
        }
    }

    #[test]
    fn the_amounts_are_absent_unless_chosen_and_kept_within_their_limits() {
        assert_eq!(Amounts::default().validate(), Ok(()));
        assert_eq!(serde_json::to_string(&Amounts::default()).unwrap(), "{}");
        assert_eq!(Amounts { eyes_degrees: Some(EYES.1), jaw_degrees: Some(JAW.0) }.validate(), Ok(()));
        assert_eq!(Amounts { eyes_degrees: Some(EYES.1 + 1.), jaw_degrees: None }.validate(), Err(BAD_AMOUNTS));
        assert_eq!(Amounts { eyes_degrees: None, jaw_degrees: Some(f64::NAN) }.validate(), Err(BAD_AMOUNTS));
        assert!(serde_json::from_str::<Amounts>(r#"{"nose":1}"#).is_err());
        assert!((EYES.0..=EYES.1).contains(&EYES_DEFAULT) && (JAW.0..=JAW.1).contains(&JAW_DEFAULT));
    }

    #[test]
    fn movements_fit_inside_the_clip_away_from_its_ends() {
        let mut draws = Draws(7);
        let length = 2. * GLANCE_MOVE + GLANCE_HOLD;
        let starts = events(10., GLANCE_EVERY, length, &mut draws);
        assert_eq!(starts.len(), 4);
        assert!(starts.iter().all(|&s| s >= EDGE && s + length <= 10. - EDGE));
        assert!(starts.windows(2).all(|w| w[0] + length <= w[1]), "one at a time");
        assert_eq!(events(1.4, GLANCE_EVERY, length, &mut draws).len(), 1, "a clip half as long gets one");
        assert!(events(1.0, GLANCE_EVERY, length, &mut draws).is_empty(), "too short");
    }

    #[test]
    fn nothing_moves_when_nothing_is_chosen_and_each_clip_starts_and_ends_as_it_was() {
        let skel = skeleton();
        let mut frames = vec![skel.reference.clone(); 301];
        assert_eq!(apply(&skel, &mut frames, 10., &Moves::default(), 1), Ok(Report::default()));
        assert!(frames.iter().all(|f| *f == skel.reference));
        let moves = Moves { eyes_degrees: Some(12.), jaw_degrees: Some(6.), blink: Some(Blink::default()), ..Moves::default() };
        let report = apply(&skel, &mut frames, 10., &moves, seed("a/clip.vnmclip_c")).unwrap();
        assert_eq!(report, Report { glances: 4, mouth: 2, blinks: 3, ..Report::default() });
        assert_eq!(frames[0], skel.reference);
        assert_eq!(frames[300], skel.reference);
        assert!(frames.iter().all(|f| f[0] == skel.reference[0] && f[1] == skel.reference[1]), "the head and above never move");
        let mut again = vec![skel.reference.clone(); 301];
        apply(&skel, &mut again, 10., &moves, seed("A/CLIP.vnmclip_c")).unwrap();
        assert_eq!(again, frames, "the same clip, the same movement");
        let mut other = vec![skel.reference.clone(); 301];
        apply(&skel, &mut other, 10., &moves, seed("a/other.vnmclip_c")).unwrap();
        assert_ne!(other, frames, "another clip moves at other moments");
    }

    #[test]
    fn the_eyes_glance_up_to_their_amount_and_the_mouth_opens_front_down() {
        let skel = skeleton();
        let moves = Moves { eyes_degrees: Some(12.), jaw_degrees: Some(6.), blink: None, ..Moves::default() };
        let mut frames = vec![skel.reference.clone(); 301];
        apply(&skel, &mut frames, 10., &moves, 99).unwrap();
        let (mut widest_eye, mut widest_jaw) = (0f64, 0f64);
        for frame in &frames {
            let world = worlds(&skel, frame).unwrap();
            let rest = worlds(&skel, &skel.reference).unwrap();
            widest_eye = widest_eye.max(angle(world[2].0, rest[2].0).to_degrees());
            assert!((angle(world[2].0, rest[2].0) - angle(world[3].0, rest[3].0)).abs() < 1e-9, "both eyes together");
            let jaw = angle(world[4].0, rest[4].0).to_degrees();
            widest_jaw = widest_jaw.max(jaw);
            if jaw > 1e-6 {
                // The jaw's forward (the head's, turned about z) tips down.
                let forward = rotate(world[4].0, [1., 0., 0.]);
                assert!(forward[2] < 0., "{forward:?}");
            }
            assert_eq!(frame[4].position, skel.reference[4].position, "the jaw turns in place");
        }
        assert!(widest_eye > 6. && widest_eye <= 12. * 1.07 + 1e-6, "{widest_eye}");
        assert!((widest_jaw - 6.).abs() < 1e-6, "{widest_jaw}");
    }

    /// The hero's idles hold the jaw 6.73 degrees (a roll) and 0.154 off its
    /// reference on every frame; with the jaw at rest the mouth is closed
    /// between openings and an opening turns from there by its amount.
    #[test]
    fn the_jaw_rests_at_its_reference_pose_and_opens_from_there() {
        let skel = skeleton();
        let half = (6.73f64.to_radians()) / 2.;
        let held = Local {
            position: [skel.reference[4].position[0] - 0.083, skel.reference[4].position[1] + 0.070, skel.reference[4].position[2] + 0.108],
            rotation: crate::clip_decode::product(skel.reference[4].rotation, [0., half.sin(), 0., half.cos()]),
            scale: 1.,
        };
        let mut idle = vec![skel.reference.clone(); 91];
        for f in &mut idle {
            f[4] = held;
        }
        let off = |a: &Local, b: &Local| (angle(a.rotation, b.rotation).to_degrees(), (0..3).map(|k| (a.position[k] - b.position[k]).powi(2)).sum::<f64>().sqrt());
        assert!((off(&held, &skel.reference[4]).0 - 6.73).abs() < 1e-6 && (off(&held, &skel.reference[4]).1 - 0.154).abs() < 1e-3);
        // Today's choice without the rest: the jaw stays where the clip holds it between openings.
        let mut before = idle.clone();
        let report = apply(&skel, &mut before, 3., &Moves { jaw_degrees: Some(7.), ..Moves::default() }, 11).unwrap();
        assert_eq!((report.mouth, report.jaw_rested), (1, false));
        assert_eq!(before[0][4], held);
        // With the rest: every frame outside the opening is the reference pose exactly; the
        // opening turns 7 degrees from it, in place.
        let mut after = idle.clone();
        let report = apply(&skel, &mut after, 3., &Moves { jaw_degrees: Some(7.), jaw_at_rest: true, ..Moves::default() }, 11).unwrap();
        assert_eq!((report.mouth, report.jaw_rested), (1, true));
        let rest = worlds(&skel, &skel.reference).unwrap();
        let (mut closed, mut widest) = (0, 0f64);
        for frame in &after {
            let (degrees, distance) = off(&frame[4], &skel.reference[4]);
            assert!(distance < 1e-9, "the jaw turns in place at its reference ({distance})");
            if degrees < 1e-9 {
                closed += 1;
            }
            widest = widest.max(angle(worlds(&skel, frame).unwrap()[4].0, rest[4].0).to_degrees());
            assert!(frame.iter().enumerate().all(|(i, l)| i == 4 || *l == skel.reference[i]));
        }
        assert!(closed >= 91 - 25, "closed between openings ({closed} of 91 frames)");
        assert!((widest - 7.).abs() < 1e-6, "the opening is its amount from the closed mouth ({widest})");
        // A clip already at the reference is not changed by the rest (it is not rewritten).
        let mut still = vec![skel.reference.clone(); 91];
        assert_eq!(apply(&skel, &mut still, 3., &Moves { jaw_at_rest: true, ..Moves::default() }, 11), Ok(Report::default()));
        // Nearly at the reference (under the limits) counts as at rest.
        let mut near = idle.clone();
        let tiny = (0.02f64.to_radians()) / 2.;
        for f in &mut near {
            f[4] = Local { rotation: crate::clip_decode::product(skel.reference[4].rotation, [tiny.sin(), 0., 0., tiny.cos()]), ..skel.reference[4] };
        }
        let kept = near.clone();
        assert_eq!(apply(&skel, &mut near, 3., &Moves { jaw_at_rest: true, ..Moves::default() }, 11), Ok(Report::default()));
        assert_eq!(near, kept);
        // A single pose (the select screen, an aim pose) gets the jaw at rest and nothing else.
        let mut pose = vec![idle[0].clone()];
        let report = apply(&skel, &mut pose, 0., &Moves { eyes_degrees: Some(12.), jaw_degrees: Some(7.), blink: Some(Blink::default()), jaw_at_rest: true }, 11).unwrap();
        assert_eq!(report, Report { jaw_rested: true, ..Report::default() });
        assert_eq!(pose[0], skel.reference);
        let mut pose = vec![idle[0].clone()];
        assert_eq!(apply(&skel, &mut pose, 0., &Moves { jaw_degrees: Some(7.), ..Moves::default() }, 11), Ok(Report::default()));
        // An additive pose that adds the same 6.73 degrees to the jaw adds nothing to it after;
        // its other bones and its scale stay.
        let none = Local { position: [0.; 3], rotation: [0., 0., 0., 1.], scale: 0. };
        let mut lean = vec![vec![none; 7]; 2];
        lean[0][4] = Local { position: [-0.083, 0.070, 0.108], rotation: [0., half.sin(), 0., half.cos()], scale: 0. };
        lean[0][2] = Local { rotation: [0., half.sin(), 0., half.cos()], ..none };
        assert!(rest_jaw_additive(&skel, &mut lean));
        assert_eq!(lean[0][4], none);
        assert_eq!(lean[0][2].rotation, [0., half.sin(), 0., half.cos()]);
        assert!(!rest_jaw_additive(&skel, &mut lean), "nothing left to take out");
    }

    #[test]
    fn a_hero_without_eye_or_jaw_bones_is_left_alone_but_a_blink_needs_lids() {
        let mut skel = skeleton();
        for name in &mut skel.names[2..] {
            *name = format!("x_{name}");
        }
        let mut frames = vec![skel.reference.clone(); 301];
        let moves = Moves { eyes_degrees: Some(12.), jaw_degrees: Some(6.), blink: None, ..Moves::default() };
        assert_eq!(apply(&skel, &mut frames, 10., &moves, 3), Ok(Report::default()));
        assert!(frames.iter().all(|f| *f == skel.reference));
        assert_eq!(apply(&skel, &mut frames, 10., &Moves { blink: Some(Blink::default()), ..moves }, 3), Err(blink::NO_LIDS));
    }
}
