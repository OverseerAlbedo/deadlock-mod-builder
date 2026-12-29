//! Fit & review → Face in the game (Beta): the face movement the app adds to
//! the hero's own animations (`face_track`), for the heroes in `HEROES` only
//! and only when chosen (`face_motion`, or the blink of `face_blink`, with the
//! face following the hero). Every clip the hero's animation graphs play is
//! rewritten with its face bones moving, except additive clips and clips the
//! graphs sample at one moment (`CNmAnimationPoseNode`, such as aim poses
//! picked by look pitch). With the jaw following the hero, every clip that
//! holds the jaw off its reference pose (some idles hold it 6.73 degrees to one
//! side, the select screen 4.61, some additive poses add 6.73) gets it back at
//! the reference, so lips that follow the jaw stay closed
//! (`face_track::Moves::jaw_at_rest`). A clip the user replaces on the Motion
//! page is left to that row. Off: nothing is read or written, receipts stay as before.
use crate::motion::AnimationEntry;
use crate::{compiled, fail, read, sha, CancellationToken, Result};
use deadlock_core::{safety, text::casefold};
use deadlock_preparation::clip_decode::Clip;
use deadlock_preparation::clip_encode::{self, Ranges, Statics};
use deadlock_preparation::face_track::{self, Amounts, Moves, Report};
use deadlock_project::PreparationOptions;
use deadlock_vpk::{resource_references, Vpk};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The heroes whose own animations get the face movement (`face_track::HEROES`).
pub use deadlock_preparation::face_track::{moves_hero, HEROES};
/// The preparation choice with the amounts (`face_track::Amounts`).
pub const CHOICE: &str = "face_motion";
/// The install check's refusal when the face choices changed after the build.
pub const CHANGED_SINCE_BUILD: &str = "Face in the game changed since this build. Rebuild before installing.";

/// What a receipt keeps about a clip with the face movement (absent for every other row).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaceEntry {
    pub policy: String,
    pub moves: Moves,
    pub report: Report,
}

/// What a build adds for this project: None unless the hero is one of
/// `HEROES`, the face follows the hero and some part is chosen. A part whose
/// row is off (its bone left out, `""`) is not moved.
pub fn moves(model: &str, options: &PreparationOptions) -> Result<Option<Moves>> {
    if !moves_hero(model) || options.values.get("face_follows_hero").and_then(|v| v.as_bool()) != Some(true) {
        return Ok(None);
    }
    let bones: BTreeMap<String, String> = options.values.get("face_bones").filter(|v| !v.is_null()).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    let kept = |part: &str| bones.get(part).is_none_or(|bone| !bone.is_empty());
    let amounts: Amounts = match options.values.get(CHOICE).filter(|v| !v.is_null()) {
        None => Amounts::default(),
        Some(value) => serde_json::from_value(value.clone()).map_err(|_| fail(face_track::BAD_AMOUNTS))?,
    };
    amounts.validate().map_err(fail)?;
    let moves = Moves {
        eyes_degrees: amounts.eyes_degrees.filter(|_| kept("eye_L") && kept("eye_R")),
        jaw_degrees: amounts.jaw_degrees.filter(|_| kept("jaw")),
        blink: crate::made_clips::project_blink(options).filter(|_| kept("lid_L") && kept("lid_R")),
        // Lips that follow the hero's jaw sit at the closed mouth only with the
        // jaw at its reference pose; some of the hero's clips hold it elsewhere.
        jaw_at_rest: kept("jaw"),
    };
    if let Some(blink) = moves.blink {
        let made = deadlock_project::made_clip::MadeClip { blink: Some(blink), ..deadlock_project::made_clip::MadeClip::new("blink") };
        made.validate().map_err(fail)?;
    }
    Ok(moves.any().then_some(moves))
}

/// What a build of `project` adds: `moves`, and nothing when the build leaves out the
/// replacement model (the face movement belongs to the model).
pub fn chosen(project: &deadlock_project::Project) -> Result<Option<Moves>> {
    if !project.customization.model_enabled() {
        return Ok(None);
    }
    moves(&project.original_model, &played_options(project))
}

/// The preparation choices a build plays: the project's, without the eyes the app moves and
/// without the blink when the accepted conversion put the model's eyes too far from the
/// hero's eye bones (`FaceReach::too_far`; they turn about those bones). The mouth stays.
pub fn played_options(project: &deadlock_project::Project) -> std::borrow::Cow<'_, PreparationOptions> {
    let options = &project.preparation_options;
    if !deadlock_preparation::service::prepared_face_reach(project).is_some_and(|reach| reach.too_far()) {
        return std::borrow::Cow::Borrowed(options);
    }
    let mut played = options.clone();
    if let Some(motion) = played.values.get_mut(CHOICE).and_then(|v| v.as_object_mut()) {
        motion.remove("eyes_degrees");
    }
    played.values.remove(crate::made_clips::BLINK_CHOICE);
    std::borrow::Cow::Owned(played)
}

/// The line a build gives when `played_options` leaves out the eyes or the blink that were
/// chosen, or when the eyes were chosen to follow the hero (Eyes follow): a far fit is
/// converted without them (`PreparationService::prepare`).
pub fn left_out(project: &deadlock_project::Project) -> Option<String> {
    let reach = deadlock_preparation::service::prepared_face_reach(project).filter(|reach| reach.too_far())?;
    let options = &project.preparation_options;
    let eyes = moves_hero(&project.original_model) && options.values.get(CHOICE).and_then(|m| m.get("eyes_degrees")).is_some_and(|v| !v.is_null());
    let blink = crate::made_clips::project_blink(options).is_some();
    let chosen: BTreeMap<String, String> = options.values.get(deadlock_preparation::face::CHOSEN).filter(|v| !v.is_null()).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    let follow = deadlock_preparation::face::on(options) && ["eye_L", "eye_R"].iter().any(|part| chosen.get(*part).is_none_or(|bone| !bone.is_empty()));
    if !(eyes || blink || follow) || !project.customization.model_enabled() {
        return None;
    }
    let place = if reach.up_inches <= -0.7 * reach.eyes_inches { "below" } else if reach.up_inches >= 0.7 * reach.eyes_inches { "above" } else { "away from" };
    Some(format!("{}{:.0} in {place} the hero's{}", LEFT_OUT.0, reach.eyes_inches, LEFT_OUT.1))
}
/// `left_out`'s sentence around the distance and the place.
pub const LEFT_OUT: (&str, &str) = ("Face in the game: your character's eyes sit about ", ", so this build leaves out the eyes and the blink, which turn about the hero's eye bones. The mouth still moves.");

/// The clips the hero's graphs sample at one moment (compiled, casefolded).
pub fn pose_sampled(archive: &Vpk, model: &str, cancel: &CancellationToken) -> Result<BTreeSet<String>> {
    let raw = read(archive, &compiled(model)?)?;
    let mut pending: Vec<String> = resource_references(&raw).map_err(fail)?.into_iter().filter(|r| r.ends_with(".vnmgraph") || r.ends_with(".vnmgraph_c")).collect();
    let (mut seen, mut out) = (BTreeSet::new(), BTreeSet::new());
    while let Some(graph) = pending.pop() {
        cancel.check()?;
        let graph = compiled(&graph)?;
        if !seen.insert(casefold(&graph)) || seen.len() > 2000 || !archive.entries.contains_key(&casefold(&graph)) {
            continue;
        }
        let raw = read(archive, &graph)?;
        pending.extend(resource_references(&raw).map_err(fail)?.into_iter().filter(|r| r.ends_with(".vnmgraph") || r.ends_with(".vnmgraph_c")));
        let Some(data) = deadlock_resource::container::read_blocks(&raw, "DATA").ok().and_then(|b| b.into_iter().next()) else { continue };
        let (Some(nodes), Some(resources)) = (data.root.get("m_nodes").and_then(|n| n.array().ok()), data.root.get("m_resources").and_then(|r| r.array().ok())) else { continue };
        for node in nodes {
            let class = node.get("_class").and_then(|c| c.string().ok()).unwrap_or("");
            if !class.starts_with("CNmAnimationPoseNode") {
                continue;
            }
            let slot = node.get("m_nDataSlotIdx").and_then(|s| s.integer().ok()).and_then(|s| usize::try_from(s).ok());
            if let Some(path) = slot.and_then(|s| resources.get(s)).and_then(|p| p.string().ok()) {
                out.insert(casefold(&compiled(path)?));
            }
        }
    }
    Ok(out)
}

/// The clips that get the face movement: every clip the hero's graphs play,
/// except those they sample at one moment.
pub fn played(archive: &Vpk, model: &str, cancel: &CancellationToken) -> Result<Vec<String>> {
    let sampled = pose_sampled(archive, model, cancel)?;
    Ok(crate::motion::catalog(archive, model, cancel, |_| {})?
        .into_iter()
        .filter(|c| c.details.graph_named)
        .map(|c| c.row.target)
        .filter(|t| !sampled.contains(&casefold(t)))
        .collect())
}

/// The game's clip `raw` (at `target`) with the face movement, or None when
/// nothing moves in it (a clip too short, or an additive clip that adds
/// nothing to the jaw or with the jaw not put at rest).
pub fn author(archive: &Vpk, target: &str, raw: &[u8], moves: &Moves) -> Result<Option<(Vec<u8>, Report)>> {
    let clip = Clip::decode(raw).map_err(fail)?;
    if clip.model_space_bones > 0 || clip.frames.is_empty() || (clip.additive && !moves.jaw_at_rest) {
        return Ok(None);
    }
    let skeleton = crate::made_clips::clip_skeleton(archive, raw)?;
    let mut frames = clip.frames.clone();
    if clip.additive {
        // An additive clip only loses what it adds to the jaw (`rest_jaw_additive`).
        if !face_track::rest_jaw_additive(&skeleton, &mut frames) {
            return Ok(None);
        }
        let (bytes, _) = clip_encode::reencode_with(raw, &frames, Ranges::Keep, Statics::Promote).map_err(fail)?;
        return Ok(Some((bytes, Report { jaw_rested: true, ..Report::default() })));
    }
    let report = face_track::apply(&skeleton, &mut frames, clip.duration, moves, face_track::seed(target)).map_err(fail)?;
    if report == Report::default() {
        return Ok(None);
    }
    let (bytes, _) = clip_encode::reencode_with(raw, &frames, Ranges::Keep, Statics::Promote).map_err(fail)?;
    Ok(Some((bytes, report)))
}

/// Writes the hero's clips with the face movement into `game` (nothing with
/// `dry_run`), leaving out `skip` (casefolded targets other rows replace).
/// Each is checked against the game's clip (`motion::validate_clip`).
pub fn stage(archive: &Vpk, model: &str, moves: &Moves, skip: &BTreeSet<String>, game: &Path, cancel: &CancellationToken, dry_run: bool) -> Result<Vec<AnimationEntry>> {
    let mut out = vec![];
    // The poses the graphs sample at one moment (such as the aim poses) get
    // only the jaw at rest: nothing moves over time in them.
    let resting = Moves { jaw_at_rest: true, ..Moves::default() };
    let poses: Vec<(String, &Moves)> = if moves.jaw_at_rest {
        pose_sampled(archive, model, cancel)?.into_iter().filter(|t| archive.entries.contains_key(t)).map(|t| (t, &resting)).collect()
    } else {
        vec![]
    };
    for (target, applied) in played(archive, model, cancel)?.into_iter().map(|t| (t, moves)).chain(poses) {
        cancel.check()?;
        if skip.contains(&casefold(&target)) {
            continue;
        }
        let raw = read(archive, &target)?;
        let Some((bytes, report)) = author(archive, &target, &raw, applied)? else { continue };
        crate::motion::validate_clip(&raw, &bytes, cancel)?;
        if !dry_run {
            safety::atomic_write(&safety::inside(game, &target)?, &bytes)?;
        }
        out.push(AnimationEntry {
            target,
            source: PathBuf::from(face_track::POLICY),
            source_sha256: sha(&raw),
            original_sha256: sha(&raw),
            output_sha256: Some(sha(&bytes)),
            status: "verified".into(),
            made: None,
            taken: None,
            face: Some(FaceEntry { policy: face_track::POLICY.into(), moves: *moves, report }),
        });
    }
    Ok(out)
}

/// A build plays the lids and the jaw of the prepared model by the angles of
/// `chosen` and of the blink of each clip made from an animation (`rows`):
/// refused when the weights made from a shape key were made for another angle
/// (`deadlock_preparation::service::check_shape_amounts`).
pub fn check_made_for(project: &deadlock_project::Project, rows: &[deadlock_project::customization::ResourceReplacement]) -> Result<()> {
    if !project.customization.model_enabled() {
        return Ok(());
    }
    let moves = chosen(project)?;
    let project_blink = crate::made_clips::project_blink(&played_options(project));
    let blinks: Vec<f64> = moves.and_then(|m| m.blink).into_iter()
        .chain(rows.iter().filter_map(|row| row.made.as_ref()).filter_map(|made| crate::made_clips::effective(made, project_blink).blink))
        .map(|blink| blink.closed_degrees).collect();
    deadlock_preparation::service::check_shape_amounts(project, &blinks, moves.and_then(|m| m.jaw_degrees)).map_err(fail)
}

/// `check_made_for` with the animation rows a build of `project` takes. A build adds no face
/// movement and no rows while the extras are off, so nothing is compared then. It reads the
/// project and its preparation receipt only.
pub fn check_project(project: &deadlock_project::Project) -> Result<()> {
    if !project.customization.active() {
        return Ok(());
    }
    let rows: Vec<_> = project.customization.animations.iter().flatten().filter(|row| row.enabled.unwrap_or(true)).cloned().collect();
    check_made_for(project, &rows)
}

/// Whether the face clips of a receipt match the current choice (`moves`).
pub fn same_choice(current: Option<&Moves>, entries: &[AnimationEntry]) -> bool {
    let kept: Vec<&FaceEntry> = entries.iter().filter_map(|e| e.face.as_ref()).collect();
    match current {
        None => kept.is_empty(),
        Some(moves) => !kept.is_empty() && kept.iter().all(|e| e.moves == *moves && e.policy == face_track::POLICY),
    }
}
