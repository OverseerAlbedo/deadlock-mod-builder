//! Animation pose edits retain authoritative timing, skeletons, events and root motion.
use crate::{CancellationToken, CoreError, Result, compiled, fail, read, read_file, sha};
use deadlock_core::{safety, text::casefold};
use deadlock_project::customization::ResourceReplacement;
use deadlock_resource::{
    Kind, Value, binary,
    text::{Document, Edit, Node, NodeKind},
};
use deadlock_vpk::{ResourceLayout, Vpk, resource_blocks, resource_references};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
const POSE: [&str; 3] = [
    "m_compressedPoseData",
    "m_trackCompressionSettings",
    "m_compressedPoseOffsets",
];
const TRACK: [&str; 9] = [
    "m_translationRangeX",
    "m_translationRangeY",
    "m_translationRangeZ",
    "m_scaleRange",
    "m_constantRotation",
    "m_bIsRotationStatic",
    "m_bIsTranslationStatic",
    "m_bIsScaleStatic",
    "m_nTrackReadOffset",
];
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summary {
    pub skeleton: String,
    pub frames: u32,
    pub duration: f64,
    pub tracks: usize,
    pub events: usize,
    pub additive: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipVerification {
    #[serde(flatten)]
    pub summary: Summary,
    pub status: String,
    pub original_sha256: String,
    pub output_sha256: String,
    pub in_game_validated: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimationRow {
    pub target: String,
    pub label: String,
    #[serde(flatten)]
    pub summary: Summary,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimationEntry {
    pub target: String,
    pub source: PathBuf,
    pub source_sha256: String,
    pub original_sha256: String,
    pub output_sha256: Option<String>,
    pub status: String,
    /// A clip made from an animation (`source` is the Blender file): what it
    /// was made from. Absent for every other row, so their receipts stay
    /// byte for byte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<crate::made_clips::MadeEntry>,
    /// A clip taken from another hero (`source` is the other hero's clip):
    /// what it was taken from and the digests of the game files it was made
    /// of. Absent for every other row, so their receipts stay byte for byte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken: Option<crate::hero_clips::TakenEntry>,
    /// A hero clip with the face movement of Face in the game (`source` is
    /// the way it was made): what was added. Absent for every other row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<crate::face_clips::FaceEntry>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AnimationReceipt {
    pub files: Vec<String>,
    pub compile_sources: Vec<String>,
    pub replacements: Vec<AnimationEntry>,
    /// The hero's menu graph, carried so that an animation repeats while the
    /// hero is hovered (`hover_loop_graphs`). Absent for every build without
    /// such a row, so their receipts stay byte for byte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graphs: Vec<GraphEntry>,
    /// The build carries the hero's own model, with its cloth set free on
    /// the menu scenes, when it has reason to (`menu_cloth::carry_wanted`, as
    /// it was at the build). Absent for every other build, and for one
    /// without a replaced animation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub carry_model: bool,
    /// The hero's own model, carried for that (`stage_model`): none when no
    /// row replaces an animation of a menu screen with one that moves the
    /// body, when the game's model already keeps its cloth live there, or
    /// when it cannot take the settings. Absent for every other build.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<crate::menu_cloth::ModelEntry>,
    /// The clips asked to be turned towards the camera and written without that turn, each with why
    /// (`hero_clips::unturned`). For the notes of the check and the build; not kept in the file.
    #[serde(skip)]
    pub unturned: Vec<String>,
}
fn field<'a>(v: &'a Value, key: &str) -> Result<&'a Value> {
    v.get(key)
        .ok_or_else(|| fail(format!("Animation DATA lacks required clip field: {key}")))
}
fn number(v: &Value) -> Result<f64> {
    let value = match v.kind {
        Kind::I64(n) => n as f64,
        Kind::U64(n) => n as f64,
        _ => v.number().map_err(fail)?,
    };
    if !value.is_finite() {
        return Err(fail("Non-finite animation value"));
    }
    Ok(value)
}
fn boolean(v: &Value) -> Result<bool> {
    match v.kind {
        Kind::Bool(b) => Ok(b),
        _ => Err(fail("Animation flags must be booleans.")),
    }
}
fn validate_pose(v: &Value, cancel: &CancellationToken, depth: usize) -> Result<()> {
    cancel.check()?;
    if depth > 128 {
        return Err(fail(
            "Secondary animation nesting exceeds its supported bound.",
        ));
    }
    v.object().map_err(fail)?;
    for key in POSE.into_iter().chain([
        "m_skeleton",
        "m_nNumFrames",
        "m_flDuration",
        "m_bIsAdditive",
        "m_events",
        "m_syncTrack",
        "m_rootMotion",
    ]) {
        field(v, key)?;
    }
    let skeleton = safety::relative_asset(field(v, "m_skeleton")?.string().map_err(fail)?)?;
    if !skeleton.ends_with(".vnmskel") {
        return Err(fail("Animation has no valid VNMSKEL skeleton reference."));
    }
    field(v, "m_events")?.array().map_err(fail)?;
    field(v, "m_syncTrack")?.object().map_err(fail)?;
    field(v, "m_rootMotion")?.object().map_err(fail)?;
    let secondaries = v
        .get("m_secondaryAnimations")
        .map(|v| v.array())
        .transpose()
        .map_err(fail)?
        .unwrap_or_default();
    let frames = field(v, "m_nNumFrames")?.integer().map_err(fail)?;
    let duration = number(field(v, "m_flDuration")?)?;
    boolean(field(v, "m_bIsAdditive")?)?;
    if !(1..=1_000_000).contains(&frames) || duration < 0.0 || frames > 1 && duration <= 0.0 {
        return Err(fail(
            "Animation has invalid frame count, duration or additive flag.",
        ));
    }
    let frames = frames as usize;
    let tracks = field(v, "m_trackCompressionSettings")?
        .array()
        .map_err(fail)?;
    let offsets = field(v, "m_compressedPoseOffsets")?.array().map_err(fail)?;
    let Kind::Blob(data) = &field(v, "m_compressedPoseData")?.kind else {
        return Err(fail("Animation compressed pose layout is incomplete."));
    };
    if tracks.is_empty() || tracks.len() > 10000 || offsets.len() != frames || data.len() % 2 != 0 {
        return Err(fail("Animation compressed pose layout is incomplete."));
    }
    let mut words = 0usize;
    let mut rotations = vec![];
    for track in tracks {
        cancel.check()?;
        let keys: BTreeSet<_> = track
            .object()
            .map_err(fail)?
            .iter()
            .map(|(k, _)| k.as_str())
            .collect();
        if keys.iter().any(|key| !TRACK.contains(key))
            || TRACK[..8].iter().any(|key| !keys.contains(key))
        {
            return Err(fail(
                "Animation uses an unreviewed or incomplete track compression layout.",
            ));
        }
        for name in TRACK[..4].iter() {
            let range = field(track, name)?;
            let rows = range.object().map_err(fail)?;
            if rows.len() != 2 {
                return Err(fail("Animation has invalid compression ranges."));
            }
            let start = number(field(range, "m_flRangeStart")?)?;
            let length = number(field(range, "m_flRangeLength")?)?;
            let max = f32::MAX as f64;
            if length < 0.0 || start.abs() > max || length > max || (start + length).abs() > max {
                return Err(fail(
                    "Animation compression range overflows native float32 transforms.",
                ));
            }
        }
        let q = field(track, "m_constantRotation")?.array().map_err(fail)?;
        if q.len() != 4 {
            return Err(fail("Animation has an invalid constant rotation."));
        }
        let squared = q
            .iter()
            .map(|v| number(v).map(|n| n * n))
            .collect::<Result<Vec<_>>>()?
            .iter()
            .sum::<f64>();
        if (squared - 1.0).abs() > 0.02 {
            return Err(fail("Animation has an invalid constant rotation."));
        }
        let (rotation, translation, scale) = (
            boolean(field(track, "m_bIsRotationStatic")?)?,
            boolean(field(track, "m_bIsTranslationStatic")?)?,
            boolean(field(track, "m_bIsScaleStatic")?)?,
        );
        if track
            .get("m_nTrackReadOffset")
            .is_some_and(|v| v.integer().ok() != Some(words as i128))
        {
            return Err(fail("Animation has unsupported track read offsets."));
        }
        if !rotation {
            rotations.push(words);
            words += 3;
        }
        if !translation {
            words += 3;
        }
        if !scale {
            words += 1;
        }
    }
    if offsets
        .iter()
        .enumerate()
        .any(|(i, v)| v.integer().ok() != Some((i * words) as i128))
        || data.len() != 2 * frames * words
    {
        return Err(fail(
            "Animation has an unsupported noncontiguous pose sample layout.",
        ));
    }
    let step = 2f64.sqrt() / 32767.0;
    let tolerance = 4.0 * step;
    for frame in 0..frames {
        if frame % 256 == 0 {
            cancel.check()?;
        }
        for &rotation in &rotations {
            let p = 2 * (frame * words + rotation);
            let a = u16::from_le_bytes([data[p], data[p + 1]]);
            let b = u16::from_le_bytes([data[p + 2], data[p + 3]]);
            let c = u16::from_le_bytes([data[p + 4], data[p + 5]]);
            if c > 32767 {
                return Err(fail("Animation has invalid compressed quaternion bits."));
            }
            let components = [a, b, c].map(|word| (word & 32767) as f64 * step - 1.0 / 2f64.sqrt());
            let squared = components.iter().map(|v| v * v).sum::<f64>();
            let omitted = (1.0 - squared).max(0.0).sqrt();
            if squared > 1.0 + tolerance || components.iter().any(|v| v.abs() > omitted + tolerance)
            {
                return Err(fail(
                    "Animation has an invalid compressed quaternion: omitted component must be largest.",
                ));
            }
        }
    }
    for secondary in secondaries {
        validate_pose(secondary, cancel, depth + 1)?;
    }
    Ok(())
}
fn resource(raw: &[u8], cancel: &CancellationToken) -> Result<(ResourceLayout, Value)> {
    let layout = resource_blocks(raw).map_err(fail)?;
    if layout.declared_size != raw.len() {
        return Err(fail(
            "Animation clip has unsupported external/trailing payloads.",
        ));
    }
    let data: Vec<_> = layout.blocks.iter().filter(|b| b.name == "DATA").collect();
    if data.len() != 1 {
        return Err(fail("Animation clip requires exactly one DATA block."));
    }
    let b = data[0];
    let typed = binary::decode(&raw[b.offset..b.offset + b.size])
        .map_err(fail)?
        .root;
    validate_pose(&typed, cancel, 0)?;
    Ok((layout, typed))
}
fn summary(v: &Value) -> Result<Summary> {
    Ok(Summary {
        skeleton: field(v, "m_skeleton")?.string().map_err(fail)?.into(),
        frames: field(v, "m_nNumFrames")?.integer().map_err(fail)? as u32,
        duration: number(field(v, "m_flDuration")?)?,
        tracks: field(v, "m_trackCompressionSettings")?
            .array()
            .map_err(fail)?
            .len(),
        events: field(v, "m_events")?.array().map_err(fail)?.len(),
        additive: boolean(field(v, "m_bIsAdditive")?)?,
    })
}
/// One event of a clip as a mark on the Motion page's time bar: where it
/// starts (a fraction of the clip, as the clip stores it), its kind and a
/// word for it. Sound events are named by their tag (`footstep`), never by a
/// sound file; animation events by their class without the `AE_` prefix.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventMark {
    pub at: f64,
    /// sound, foot, effect, game (a legacy animation event), tag, transition or other.
    pub kind: String,
    pub word: String,
}
fn event_time(v: Option<&Value>) -> Option<f64> {
    let v = v?;
    match v.kind {
        Kind::Object(_) => event_time(v.get("m_flValue")),
        _ => number(v).ok(),
    }
}
fn spoken(raw: &str) -> String {
    let text = raw.replace(['_', '-'], " ").trim().to_ascii_lowercase();
    let text = match text.as_str() {
        "mvmt short" | "mvmt" => "movement".to_string(),
        "jumpland" => "landing".to_string(),
        other => other.to_string(),
    };
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}
/// The time-bar marks of a decoded clip's `m_events` (empty when it has none).
pub fn event_marks(clip: &Value) -> Vec<EventMark> {
    let Some(Ok(events)) = clip.get("m_events").map(|e| e.array()) else {
        return vec![];
    };
    let text = |e: &Value, key: &str| e.get(key).and_then(|v| v.string().ok()).unwrap_or_default().to_string();
    events
        .iter()
        .filter_map(|e| {
            let at = event_time(e.get("m_flStartTime"))?.clamp(0., 1.);
            let class = text(e, "_class");
            let (kind, word) = match class.as_str() {
                "CNmTaggedSoundEvent" => ("sound", spoken(&text(e, "m_name"))),
                "CNmSoundEvent" => ("sound", "Sound".into()),
                "CNmFootEvent" => ("foot", "Foot".into()),
                "CNmParticleEvent" => ("effect", "Effect".into()),
                "CNmLegacyEvent" => {
                    let name = text(e, "m_animEventClassName");
                    ("game", spoken(name.trim_start_matches("AE_CL_").trim_start_matches("AE_SV_").trim_start_matches("AE_")))
                }
                "CNmIDEvent" => ("tag", text(e, "m_ID")),
                "CNmTransitionEvent" => ("transition", spoken(&text(e, "m_rule"))),
                _ => ("other", spoken(class.trim_start_matches("CNm").trim_end_matches("Event"))),
            };
            Some(EventMark { at, kind: kind.into(), word: if word.is_empty() { "Event".into() } else { word } })
        })
        .collect()
}
pub fn validate_clip(
    original: &[u8],
    replacement: &[u8],
    cancel: &CancellationToken,
) -> Result<ClipVerification> {
    let comparison = compare(original, replacement, cancel)?;
    if let Some(error) = comparison.first_error() {
        return Err(fail(error));
    }
    Ok(ClipVerification {
        summary: comparison.new.clone(),
        status: "verified".into(),
        original_sha256: sha(original),
        output_sha256: sha(replacement),
        in_game_validated: false,
    })
}

/// A build error as the app shows it (its message, without the kind).
pub fn said(error: &CoreError) -> String {
    match error {
        CoreError::Integrity(message) | CoreError::Unsupported(message) => message.clone(),
        other => other.to_string(),
    }
}

/// The build's messages for a compiled replacement that does not fit, in the
/// order `validate_clip` checks them.
pub const VERSION_DIFFERS: &str = "Animation resource version differs from the selected original clip.";
pub const TRACKS_DIFFER: &str = "Animation bone track count differs from the original skeleton.";
pub const METADATA_CHANGED: &str = "Animation replacement changes protected clip metadata. Keep the original skeleton, timing, events, root motion, curves and graph contract.";
pub const DEPENDENCIES_CHANGED: &str = "Animation replacement changes original resource dependencies.";
pub const BLOCKS_CHANGED: &str = "Animation replacement changes unsupported runtime blocks.";

/// Clip keys each fit check covers; every other key (and the version,
/// references and other blocks) belongs to "nothing else is changed".
const SKELETON_KEYS: [&str; 2] = ["m_skeleton", "m_modelSpaceBoneSamplingIndices"];
const LENGTH_KEYS: [&str; 2] = ["m_nNumFrames", "m_flDuration"];
const EVENT_KEYS: [&str; 3] = ["m_events", "m_rootMotion", "m_syncTrack"];

/// Everything `validate_clip` compares between the game's clip and a
/// compiled replacement, worked out once. Its verdict (`first_error`) is the
/// build's; the fit checks (`checks`) only present it.
struct Comparison {
    old: Summary,
    new: Summary,
    old_value: Value,
    new_value: Value,
    version: bool,
    /// Keys outside the pose data that differ (or are on one side only).
    differing: BTreeSet<String>,
    /// Whether the resource references match, or the reading error.
    references: std::result::Result<bool, String>,
    opaque: bool,
}
fn compare(original: &[u8], replacement: &[u8], cancel: &CancellationToken) -> Result<Comparison> {
    let (old_layout, old) = resource(original, cancel)?;
    let (new_layout, new) = resource(replacement, cancel)?;
    let contract = |v: &Value| -> Result<BTreeMap<String, Value>> {
        Ok(v.object()
            .map_err(fail)?
            .iter()
            .filter(|(key, _)| !POSE.contains(&key.as_str()))
            .cloned()
            .collect())
    };
    let (a, b) = (contract(&old)?, contract(&new)?);
    let differing = a
        .keys()
        .chain(b.keys())
        .filter(|key| match (a.get(*key), b.get(*key)) {
            (Some(x), Some(y)) => !x.canonical_eq(y),
            _ => true,
        })
        .cloned()
        .collect();
    let references = (|| -> std::result::Result<bool, String> {
        let mut a = resource_references(original).map_err(|e| e.to_string())?;
        let mut b = resource_references(replacement).map_err(|e| e.to_string())?;
        a.sort();
        b.sort();
        Ok(a == b)
    })();
    let opaque = |raw: &[u8], layout: &ResourceLayout| {
        layout
            .blocks
            .iter()
            .filter(|b| !["REDI", "RED2", "RERL", "DATA"].contains(&b.name.as_str()))
            .map(|b| (b.name.clone(), raw[b.offset..b.offset + b.size].to_vec()))
            .collect::<Vec<_>>()
    };
    Ok(Comparison {
        old: summary(&old)?,
        new: summary(&new)?,
        version: old_layout.resource_version == new_layout.resource_version,
        differing,
        references,
        opaque: opaque(original, &old_layout) == opaque(replacement, &new_layout),
        old_value: old,
        new_value: new,
    })
}
impl Comparison {
    /// The first rule the replacement breaks, as the build says it.
    fn first_error(&self) -> Option<String> {
        if !self.version {
            return Some(VERSION_DIFFERS.into());
        }
        if self.old.tracks != self.new.tracks {
            return Some(TRACKS_DIFFER.into());
        }
        if !self.differing.is_empty() {
            return Some(METADATA_CHANGED.into());
        }
        match &self.references {
            Err(error) => return Some(error.clone()),
            Ok(false) => return Some(DEPENDENCIES_CHANGED.into()),
            Ok(true) => {}
        }
        if !self.opaque {
            return Some(BLOCKS_CHANGED.into());
        }
        None
    }
    fn differs(&self, keys: &[&'static str]) -> Vec<&'static str> {
        keys.iter().copied().filter(|k| self.differing.contains(*k)).collect()
    }
    fn checks(&self) -> Vec<FitCheck> {
        let (old, new) = (&self.old, &self.new);
        let skeleton = self.differs(&SKELETON_KEYS);
        let skeleton_check = if old.tracks != new.tracks {
            FitCheck::fail("skeleton", format!("Bone tracks differ: {} here, {} in the game's clip", new.tracks, old.tracks))
        } else if skeleton.contains(&"m_skeleton") {
            FitCheck::fail("skeleton", format!("Made for another skeleton: {}", new.skeleton))
        } else if !skeleton.is_empty() {
            FitCheck::fail("skeleton", "The bones sampled in model space differ from the game's clip".into())
        } else {
            FitCheck::pass("skeleton", format!("Same skeleton and bone tracks ({})", new.tracks))
        };
        let length_check = if self.differs(&LENGTH_KEYS).is_empty() {
            FitCheck::pass("length", format!("Same length: {:.2} s, {} frames", new.duration, new.frames))
        } else {
            FitCheck::fail("length", format!("Length differs: {:.2} s, {} frames here; the game's clip is {:.2} s, {} frames", new.duration, new.frames, old.duration, old.frames))
        };
        let events = self.differs(&EVENT_KEYS);
        let events_check = if events.is_empty() {
            FitCheck::pass("events", "Same events, root motion and timing marks".into())
        } else {
            let mut parts = vec![];
            if events.contains(&"m_events") {
                let list = |v: &Value| v.get("m_events").and_then(|e| e.array().ok()).map(<[Value]>::to_vec).unwrap_or_default();
                let (a, b) = (list(&self.old_value), list(&self.new_value));
                let changed = (0..a.len().max(b.len())).filter(|&i| match (a.get(i), b.get(i)) {
                    (Some(x), Some(y)) => !x.canonical_eq(y),
                    _ => true,
                }).count();
                parts.push(format!("events differ from the original ({changed} of {})", a.len().max(b.len())));
            }
            if events.contains(&"m_rootMotion") {
                parts.push("root motion differs".into());
            }
            if events.contains(&"m_syncTrack") {
                parts.push("timing marks differ".into());
            }
            let text = parts.join(", ");
            FitCheck::fail("events", text[..1].to_uppercase() + &text[1..])
        };
        let mut other: Vec<String> = self
            .differing
            .iter()
            .filter(|k| !SKELETON_KEYS.contains(&k.as_str()) && !LENGTH_KEYS.contains(&k.as_str()) && !EVENT_KEYS.contains(&k.as_str()))
            .map(|k| k.trim_start_matches("m_").to_string())
            .collect();
        if !self.version {
            other.insert(0, "resource version".into());
        }
        match &self.references {
            Err(_) => other.push("its references could not be read".into()),
            Ok(false) => other.push("resource references".into()),
            Ok(true) => {}
        }
        if !self.opaque {
            other.push("other data blocks".into());
        }
        let other_check = if other.is_empty() {
            FitCheck::pass("unchanged", "Nothing else in the file is changed".into())
        } else {
            FitCheck::fail("unchanged", format!("Other parts of the file changed: {}", other.join(", ")))
        };
        vec![skeleton_check, length_check, events_check, other_check]
    }
}

/// One fit check of a replacement, as the Motion page lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FitCheck {
    pub id: String,
    pub label: String,
    /// "pass", "fail", "not_checked" (an earlier check stopped it) or
    /// "after_compile" (checked once compiled, at build).
    pub status: String,
}
impl FitCheck {
    fn pass(id: &str, label: String) -> Self {
        Self { id: id.into(), label, status: "pass".into() }
    }
    fn fail(id: &str, label: String) -> Self {
        Self { id: id.into(), label, status: "fail".into() }
    }
    fn with(id: &str, label: &str, status: &str) -> Self {
        Self { id: id.into(), label: label.into(), status: status.into() }
    }
}

/// Whether a replacement file fits the game's clip, as checks. A presentation
/// of what the build does: `fits` is false exactly when the build refuses the
/// file, and `reason` is then the build's own message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FitReport {
    /// "compiled" (a `.vnmclip_c`), "authored" (a `.vnmclip` and its DMX),
    /// "unreadable" (the file cannot be read as a clip) or "unsupported"
    /// (another kind of file).
    pub kind: String,
    pub fits: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub checks: Vec<FitCheck>,
    /// The replacement's own numbers (a compiled clip that could be read).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<Summary>,
}

/// The fit checks of a compiled replacement against the game's clip. An
/// unreadable game clip is an error; an unreadable replacement is a report.
pub fn compiled_fit(original: &[u8], replacement: &[u8], cancel: &CancellationToken) -> Result<FitReport> {
    resource(original, cancel)?;
    match compare(original, replacement, cancel) {
        Ok(comparison) => {
            let reason = comparison.first_error();
            Ok(FitReport { kind: "compiled".into(), fits: reason.is_none(), reason, checks: comparison.checks(), summary: Some(comparison.new.clone()) })
        }
        Err(CoreError::Cancelled) => Err(CoreError::Cancelled),
        Err(error) => Ok(FitReport {
            kind: "unreadable".into(),
            fits: false,
            reason: Some(said(&error)),
            checks: vec![FitCheck::fail("readable", "The file could not be read as a compiled animation clip".into())],
            summary: None,
        }),
    }
}

const AFTER_COMPILE: [(&str, &str); 4] = [
    ("skeleton", "Same skeleton and bone tracks"),
    ("length", "Same length and frames"),
    ("events", "Same events, root motion and timing marks"),
    ("unchanged", "Nothing else in the file is changed"),
];
const AUTHORED_STEPS: [(&str, &str); 5] = [
    ("document", "A .vnmclip that names an animation DMX"),
    ("animation", "The DMX holds an animation"),
    ("skeleton_name", "Made for this clip's skeleton"),
    ("additive_base", "No separate additive base file"),
    ("skeletons_in_game", "Every skeleton it names is in the game"),
];

/// The fit checks of an authored `.vnmclip` (with the animation DMX it
/// names): the checks `stage` runs before compiling, in its order, then the
/// compiled checks marked "after_compile".
pub fn authored_fit(archive: &Vpk, skeleton: &str, source: &Path, cancel: &CancellationToken) -> Result<FitReport> {
    let mut statuses: Vec<(&str, std::result::Result<(), String>)> = vec![];
    let outcome = match read_file(source) {
        Ok(raw) => authored(archive, skeleton, source, &raw, cancel, |id, result| statuses.push((id, result.as_ref().map(|_| ()).map_err(|e| e.to_string())))),
        Err(error) => {
            statuses.push(("document", Err(error.to_string())));
            Err(error)
        }
    };
    if let Err(CoreError::Cancelled) = outcome {
        return Err(CoreError::Cancelled);
    }
    let reason = outcome.err().map(|e| said(&e));
    let mut checks: Vec<FitCheck> = AUTHORED_STEPS
        .iter()
        .map(|(id, label)| {
            let status = match statuses.iter().find(|(s, _)| s == id) {
                Some((_, Ok(()))) => "pass",
                Some((_, Err(_))) => "fail",
                None => "not_checked",
            };
            FitCheck::with(id, label, status)
        })
        .collect();
    checks.extend(AFTER_COMPILE.iter().map(|(id, label)| FitCheck::with(id, label, "after_compile")));
    Ok(FitReport { kind: "authored".into(), fits: reason.is_none(), reason, checks, summary: None })
}

/// What an authored `.vnmclip` stages: the document (its source field's
/// span) and the animation DMX bytes.
struct Authored {
    doc: Document,
    field: (usize, usize),
    animation: Vec<u8>,
}
/// The pre-compile checks of an authored `.vnmclip`, in `stage`'s order;
/// `step` hears each check's outcome (the first failure ends them).
fn authored(archive: &Vpk, expected: &str, source: &Path, raw: &[u8], cancel: &CancellationToken, mut step: impl FnMut(&'static str, &Result<()>)) -> Result<Authored> {
    fn record<T>(step: &mut impl FnMut(&'static str, &Result<()>), id: &'static str, result: Result<T>) -> Result<T> {
        match result {
            Ok(value) => {
                step(id, &Ok(()));
                Ok(value)
            }
            Err(error) => {
                let message = error.to_string();
                let cancelled = matches!(error, CoreError::Cancelled);
                step(id, &Err(fail(&message)));
                Err(if cancelled { CoreError::Cancelled } else { error })
            }
        }
    }
    let (doc, field, animation) = record(&mut step, "document", (|| {
        let doc = Document::parse(
            std::str::from_utf8(raw)
                .map_err(fail)?
                .trim_start_matches('\u{feff}'),
        )
        .map_err(fail)?;
        let field = doc
            .root
            .get("m_sourceFilename")
            .ok_or_else(|| fail("VNMCLIP must name an animation DMX."))?;
        let source_ref = safety::relative_asset(source_string(field)?)?;
        if !casefold(&source_ref).ends_with(".dmx") {
            return Err(fail(
                "VNMCLIP source must name an animation DMX relative to its document folder.",
            ));
        }
        let animation = read_file(&safety::inside(source.parent().unwrap(), &source_ref)?)?;
        let span = (field.start, field.end);
        Ok((doc, span, animation))
    })())?;
    record(&mut step, "animation", (|| {
        let dmx = deadlock_dmx::Dmx::parse_with_cancel(animation.clone(), cancel).map_err(|e| cancel.cancelled_or(fail(e)))?;
        if !dmx.elements.iter().any(|e| e.kind == "DmeChannelsClip") {
            return Err(fail(
                "The referenced DMX contains no animation clip; export an animation, not only a mesh.",
            ));
        }
        Ok(())
    })())?;
    record(&mut step, "skeleton_name", (|| {
        if doc
            .root
            .get("m_animationSkeletonName")
            .map(source_string)
            .transpose()?
            != Some(expected)
        {
            return Err(fail(format!(
                "VNMCLIP must use the selected clip's original animation skeleton: {expected}"
            )));
        }
        Ok(())
    })())?;
    record(&mut step, "additive_base", (|| {
        if doc
            .root
            .get("m_additiveBaseFilename")
            .map(source_string)
            .transpose()?
            .is_some_and(|s| !s.is_empty())
        {
            return Err(fail(
                "External additive-base authoring inputs require a separate reviewed import; use a compiled VNMCLIP replacement for now.",
            ));
        }
        Ok(())
    })())?;
    record(&mut step, "skeletons_in_game", (|| {
        let mut skeletons = vec![expected.to_string()];
        if let Some(secondary) = doc.root.get("m_secondaryAnimationSkeletonNames") {
            for node in secondary
                .array()
                .ok_or_else(|| fail("Secondary animation skeletons must be an array."))?
            {
                skeletons.push(source_string(node)?.into());
            }
        }
        for skeleton in skeletons {
            if !archive
                .entries
                .contains_key(&casefold(&compiled(&skeleton)?))
            {
                return Err(fail(format!(
                    "Animation skeleton is missing from the selected game: {skeleton}"
                )));
            }
        }
        Ok(())
    })())?;
    Ok(Authored { doc, field, animation })
}

/// The message the build gives for a replacement file that is neither a
/// compiled nor an authored clip.
pub const UNSUPPORTED_SOURCE: &str = "Animation replacement needs a compiled .vnmclip_c or authored .vnmclip with animation DMX; the file was not packaged. An animation in a Blender, FBX or glTF file is made into a clip with Make it from my animation where the clip is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.";

/// The skeletons the hero's model names (a clip of the hero uses one).
fn model_skeletons(archive: &Vpk, model: &str) -> Result<BTreeSet<String>> {
    let original = compiled(model)?;
    if !original.ends_with(".vmdl_c") {
        return Err(fail(
            "Select a hero model before choosing animation replacements.",
        ));
    }
    let refs = resource_references(&read(archive, &original)?).map_err(fail)?;
    let skeletons: BTreeSet<_> = refs
        .iter()
        .filter(|s| s.ends_with(".vnmskel") || s.ends_with(".vnmskel_c"))
        .map(|s| s.trim_end_matches("_c").to_owned())
        .collect();
    if skeletons.is_empty() {
        return Err(fail(
            "The selected model has no discoverable AnimGraph 2 skeleton reference.",
        ));
    }
    Ok(skeletons)
}

/// The Motion page's fit checks for one replacement file of one of the
/// hero's clips: the game's clip is read from the archive and must use one of
/// the hero model's skeletons. Read-only; it writes nothing.
pub fn fit(archive: &Vpk, model: &str, target: &str, source: &Path, cancel: &CancellationToken) -> Result<FitReport> {
    let skeletons = model_skeletons(archive, model)?;
    let target = compiled(target)?;
    if !casefold(&target).ends_with(".vnmclip_c") {
        return Err(fail(format!("Choose an animation belonging to the selected hero: {target}")));
    }
    let original = read(archive, &target)?;
    let (_, value) = resource(&original, cancel)?;
    let skeleton = summary(&value)?.skeleton;
    if !skeletons.contains(&skeleton) {
        return Err(fail(format!("Choose an animation belonging to the selected hero: {target}")));
    }
    let source = safety::resolve_path(source)?;
    let ext = source.extension().and_then(|v| v.to_str()).unwrap_or_default().to_ascii_lowercase();
    match ext.as_str() {
        "vnmclip_c" => match read_file(&source) {
            Ok(raw) => compiled_fit(&original, &raw, cancel),
            Err(error) => Ok(FitReport {
                kind: "unreadable".into(),
                fits: false,
                reason: Some(said(&error)),
                checks: vec![FitCheck::fail("readable", "The file could not be read".into())],
                summary: None,
            }),
        },
        "vnmclip" => authored_fit(archive, &skeleton, &source, cancel),
        _ => Ok(FitReport {
            kind: "unsupported".into(),
            fits: false,
            reason: Some(UNSUPPORTED_SOURCE.into()),
            checks: vec![FitCheck::fail("kind", "A compiled .vnmclip_c, or a .vnmclip that names an animation DMX".into())],
            summary: None,
        }),
    }
}
pub fn discover(
    archive: &Vpk,
    model: &str,
    cancel: &CancellationToken,
    log: impl FnMut(&str),
) -> Result<Vec<AnimationRow>> {
    Ok(catalog(archive, model, cancel, log)?.into_iter().map(|clip| clip.row).collect())
}

/// What the Motion page shows about one clip, beside its `AnimationRow`:
/// computed from the game's data at discovery, never in the page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipDetails {
    /// The readable name and list group (`clip_names`).
    pub name: String,
    pub group: crate::clip_names::Group,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<crate::clip_names::Direction>,
    /// An animation graph of the hero names this clip.
    #[serde(default)]
    pub graph_named: bool,
    /// A copy the compiler derived from another clip (`x.vnmclip+non_additive`):
    /// the clip it was made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_from: Option<String>,
    /// The last stored frame equals the first (within 0.5° and 0.05 in for
    /// every bone): the clip ends where it starts. Says nothing about whether
    /// the game loops it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ends_where_starts: bool,
    /// A clip of the hero's menu screens (`menu_only`): the Select screen
    /// page lists it, the Motion page does not. Absent for every other clip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_screen: Option<MenuScreen>,
    /// Where a player sees this menu clip play (`menu_places`), from the
    /// menu graph's states, never from the file's name. Empty (and absent)
    /// for every clip that is not a menu clip, and for a menu clip whose
    /// states are no place a player sees.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub menu_places: Vec<MenuPlace>,
}

/// A place a player sees a menu clip play, by the state of the menu graph
/// that plays it. The graph's other states (main menu, matchmaking, the
/// match's intro) are no place: changed clips there show nothing, or were
/// never tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuPlace {
    /// The hero under the mouse on the hero selection screen (`hero_select`).
    Hover,
    /// The moment the hero is picked on that screen (`hero_info`).
    Click,
    /// The hero in the shop during a match (`shop`).
    Shop,
}

/// Every clip a menu graph's DATA plays on a place (`MenuPlace`), compiled
/// and casefolded, with its places. Read from the graph's state machines: a
/// state's condition IDs (its entry condition and every transition into it,
/// ID comparisons) give its place; the clip is the clip node under the state
/// (through single-child nodes such as follow-bone nodes), its file the
/// graph's resource at the node's data slot. Anything the reader does not
/// understand gives no place, never an error.
pub fn menu_places(graph_data: &Value) -> BTreeMap<String, BTreeSet<MenuPlace>> {
    let mut out: BTreeMap<String, BTreeSet<MenuPlace>> = BTreeMap::new();
    for state in menu_states(graph_data) {
        out.entry(state.clip).or_default().extend(state.places);
    }
    out
}

/// One state of a menu graph that plays a clip on a place (`menu_states`).
#[derive(Debug, Clone, PartialEq)]
pub struct MenuState {
    pub places: BTreeSet<MenuPlace>,
    /// Where the state's clip node sits in the graph's `m_nodes`.
    pub node: usize,
    /// The clip the node plays: compiled and casefolded.
    pub clip: String,
    /// Whether the game repeats the clip in this state (the clip node's
    /// `m_bAllowLooping`); None when the node does not say.
    pub looping: Option<bool>,
}

/// The states of a menu graph's DATA that play a clip on a place, in the
/// graph's order: what `menu_places` reads, with the clip node of each state.
pub fn menu_states(graph_data: &Value) -> Vec<MenuState> {
    let mut out = vec![];
    let int = |v: &Value, key: &str| v.get(key).and_then(|x| x.integer().ok());
    let class = |v: &Value| v.get("_class").and_then(|c| c.string().ok()).unwrap_or("").to_string();
    let (Some(nodes), Some(resources)) = (graph_data.get("m_nodes").and_then(|n| n.array().ok()), graph_data.get("m_resources").and_then(|r| r.array().ok())) else {
        return out;
    };
    let position: BTreeMap<i128, usize> = nodes.iter().enumerate().filter_map(|(at, n)| int(n, "m_nNodeIdx").map(|i| (i, at))).collect();
    let by_index: BTreeMap<i128, &Value> = nodes.iter().filter_map(|n| int(n, "m_nNodeIdx").map(|i| (i, n))).collect();
    let place_of = |id: &str| match id {
        "hero_select" => Some(MenuPlace::Hover),
        "hero_info" => Some(MenuPlace::Click),
        "shop" => Some(MenuPlace::Shop),
        _ => None,
    };
    // The places a condition node gives: an ID comparison that matches.
    let condition_places = |index: i128| -> BTreeSet<MenuPlace> {
        let Some(node) = by_index.get(&index) else { return BTreeSet::new() };
        let matches = node.get("m_comparison").and_then(|c| c.string().ok()).is_none_or(|c| c == "Matches");
        if !class(node).starts_with("CNmIDComparisonNode") || !matches {
            return BTreeSet::new();
        }
        node.get("m_comparisionIDs").and_then(|ids| ids.array().ok()).into_iter().flatten().filter_map(|id| id.string().ok()).filter_map(place_of).collect()
    };
    // The clip node under a state node, through single-child nodes: where it
    // sits, its file and whether it repeats.
    let clip_under = |state: i128| -> Option<(usize, String, Option<bool>)> {
        let mut at = by_index.get(&state)?.get("m_nChildNodeIdx").and_then(|c| c.integer().ok())?;
        for _ in 0..16 {
            let node = by_index.get(&at)?;
            if class(node).starts_with("CNmClipNode") {
                let slot = usize::try_from(int(node, "m_nDataSlotIdx")?).ok()?;
                let path = resources.get(slot)?.string().ok()?;
                let looping = node.get("m_bAllowLooping").and_then(|l| match l.kind {
                    Kind::Bool(on) => Some(on),
                    _ => None,
                });
                return compiled(path).ok().map(|p| (*position.get(&at).expect("indexed above"), casefold(&p), looping));
            }
            at = int(node, "m_nChildNodeIdx")?;
        }
        None
    };
    for machine in nodes.iter().filter(|n| class(n).starts_with("CNmStateMachineNode")) {
        let Some(states) = machine.get("m_stateDefinitions").and_then(|s| s.array().ok()) else { continue };
        for (k, state) in states.iter().enumerate() {
            let mut places = int(state, "m_nEntryConditionNodeIdx").map(condition_places).unwrap_or_default();
            for other in states {
                for transition in other.get("m_transitionDefinitions").and_then(|t| t.array().ok()).into_iter().flatten() {
                    if int(transition, "m_nTargetStateIdx") == Some(k as i128) {
                        places.extend(int(transition, "m_nConditionNodeIdx").map(condition_places).unwrap_or_default());
                    }
                }
            }
            if places.is_empty() {
                continue;
            }
            if let Some((node, clip, looping)) = int(state, "m_nStateNodeIdx").and_then(clip_under) {
                out.push(MenuState { places, node, clip, looping });
            }
        }
    }
    out
}

/// The refusal of a loop where the hero is hovered when the hero's menu graph
/// does not have the one state the app knows how to change.
pub const HOVER_LOOP_NO_STATE: &str = "The app cannot make this animation repeat while the hero is hovered: the hero's menu file in the game does not play it there in the one way the app knows how to change. Choose to play it once.";
/// The install check, when the hero's menu file in the build is not the
/// game's current one with only the repeat set.
pub const HOVER_LOOP_CHANGED: &str = "The hero's menu file changed in the game since this build, or the build's copy of it is not the one the app writes. Rebuild before installing.";

/// A menu graph (`raw`, the game's file) with the animation `clip` set to
/// repeat while the hero is hovered: ONE value of its DATA changes, the
/// `m_bAllowLooping` of the clip node under the state the hero selection
/// screen shows for the hovered hero (found from the state machine, as
/// `menu_states` reads it, never by a node's number or by the clip's slot,
/// which other states share). Every other block is the game's own bytes.
/// `None` when the game already repeats it there. Refused
/// (`HOVER_LOOP_NO_STATE`) unless exactly one state plays `clip` on that
/// place and on no other place.
pub fn looped_on_hover(raw: &[u8], clip: &str) -> Result<Option<Vec<u8>>> {
    use deadlock_resource::container;
    let layout = container::layout(raw).map_err(fail)?;
    let payload = |bytes: &[u8], name: &str| -> Result<Vec<u8>> {
        let layout = container::layout(bytes).map_err(fail)?;
        let block = container::unique(&layout.blocks, name).map_err(fail)?;
        Ok(container::payload(bytes, block).map_err(fail)?.to_vec())
    };
    let doc = binary::decode(&payload(raw, "DATA")?).map_err(fail)?;
    let wanted = casefold(&compiled(clip)?);
    let states: Vec<MenuState> = menu_states(&doc.root).into_iter().filter(|s| s.places.contains(&MenuPlace::Hover) && s.clip == wanted).collect();
    let [state] = states.as_slice() else { return Err(fail(HOVER_LOOP_NO_STATE)) };
    if state.places.len() != 1 {
        return Err(fail(HOVER_LOOP_NO_STATE));
    }
    match state.looping {
        Some(true) => return Ok(None),
        Some(false) => {}
        None => return Err(fail(HOVER_LOOP_NO_STATE)),
    }
    let mut root = doc.root.clone();
    let flag = match root.get_mut("m_nodes").map(|nodes| &mut nodes.kind) {
        Some(Kind::Array(nodes)) => nodes.get_mut(state.node).and_then(|node| node.get_mut("m_bAllowLooping")),
        _ => None,
    };
    let Some(flag) = flag else { return Err(fail(HOVER_LOOP_NO_STATE)) };
    flag.kind = Kind::Bool(true);
    let data = binary::encode(&root, doc.format_guid).map_err(fail)?;
    let bytes = container::rebuild(raw, &BTreeMap::from([("DATA".to_owned(), data)])).map_err(fail)?;
    // Read back: the data is the game's with that one value changed, and
    // every other block is the game's own bytes.
    if !binary::decode(&payload(&bytes, "DATA")?).map_err(fail)?.root.canonical_eq(&root) {
        return Err(fail("The hero's menu file did not read back as written."));
    }
    let written = container::layout(&bytes).map_err(fail)?;
    if written.blocks.len() != layout.blocks.len() {
        return Err(fail("The hero's menu file did not keep its blocks."));
    }
    for (before, after) in layout.blocks.iter().zip(&written.blocks) {
        if before.name != after.name || (before.name != "DATA" && container::payload(raw, before).map_err(fail)? != container::payload(&bytes, after).map_err(fail)?) {
            return Err(fail("The hero's menu file did not keep its blocks."));
        }
    }
    Ok(Some(bytes))
}

/// What a receipt keeps about the hero's menu graph a build carries so that
/// an animation repeats while the hero is hovered (`looped_on_hover`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphEntry {
    /// The graph's game path (compiled).
    pub target: String,
    /// The clip set to repeat (this hero's clip, a row's target).
    pub clip: String,
    pub original_sha256: String,
    pub output_sha256: String,
}

/// The menu graph of `model` whose hovered state plays this hero's clip
/// `clip`, with its bytes: the graphs the model lists for its menu screens
/// and the graphs they name. Refused (`HOVER_LOOP_NO_STATE`) unless exactly
/// one graph has such a state.
pub fn hover_graph(archive: &Vpk, model: &str, clip: &str, cancel: &CancellationToken) -> Result<(String, Vec<u8>)> {
    let model_raw = read(archive, &compiled(model)?)?;
    let tops = deadlock_resource::container::read_blocks(&model_raw, "DATA").ok().and_then(|blocks| blocks.into_iter().next()).map(|data| menu_graphs(&data.root)).unwrap_or_default();
    let wanted = casefold(&compiled(clip)?);
    let mut pending: Vec<String> = tops.into_iter().collect();
    let mut seen = BTreeSet::new();
    let mut found = vec![];
    while let Some(current) = pending.pop() {
        cancel.check()?;
        let current = compiled(&current)?;
        if !seen.insert(casefold(&current)) || seen.len() > 20000 {
            continue;
        }
        let Some(entry) = archive.entries.get(&casefold(&current)) else { continue };
        let raw = read(archive, &entry.path)?;
        let hovered = deadlock_resource::container::read_blocks(&raw, "DATA")
            .ok()
            .and_then(|blocks| blocks.into_iter().next())
            .is_some_and(|data| menu_states(&data.root).iter().any(|s| s.places.contains(&MenuPlace::Hover) && s.clip == wanted));
        pending.extend(resource_references(&raw).map_err(fail)?.into_iter().filter(|r| r.ends_with(".vnmgraph") || r.ends_with(".vnmgraph_c")));
        if hovered {
            found.push((entry.path.clone(), raw));
        }
    }
    let mut found = found.into_iter();
    match (found.next(), found.next()) {
        (Some(one), None) => Ok(one),
        _ => Err(fail(HOVER_LOOP_NO_STATE)),
    }
}

/// The menu graphs a build carries for `loops` (this hero's clips whose rows
/// repeat while the hero is hovered): each graph with that state's animation
/// set to repeat, its receipt entry first. One graph per clip; two clips on
/// the same graph are refused (one state is hovered).
pub fn hover_loop_graphs(archive: &Vpk, model: &str, loops: &[String], cancel: &CancellationToken) -> Result<Vec<(GraphEntry, Vec<u8>)>> {
    let mut out: Vec<(GraphEntry, Vec<u8>)> = vec![];
    for clip in loops {
        let (target, raw) = hover_graph(archive, model, clip, cancel)?;
        if out.iter().any(|(entry, _)| casefold(&entry.target) == casefold(&target)) {
            return Err(fail(HOVER_LOOP_NO_STATE));
        }
        // A state the game already repeats needs no file.
        if let Some(bytes) = looped_on_hover(&raw, clip)? {
            out.push((GraphEntry { target, clip: clip.clone(), original_sha256: sha(&raw), output_sha256: sha(&bytes) }, bytes));
        }
    }
    Ok(out)
}

/// A hero's prop and the camera of a selection map, as its entity lump has them.
struct Placed {
    /// The prop's model, casefolded and without `_c`, its place, its angles (pitch, yaw, roll) and its size.
    model: String,
    origin: [f64; 3],
    angles: [f64; 3],
    size: [f64; 3],
    /// The camera's place, its angles, and its field of view, nearest and farthest distance.
    eye: [f64; 3],
    eye_angles: Option<[f64; 3]>,
    lens: [Option<f64>; 3],
}

/// The first hero prop (`prop_dynamic` of a `models/heroes…` model) whose casefolded model
/// `accept` takes and the first `point_camera` of a selection map's entity lump. None without
/// both, or for a lump the reader does not understand.
fn placed(ents_data: &Value, accept: impl Fn(&str) -> bool) -> Option<Placed> {
    let (mut prop, mut camera) = (None, None);
    for entity in ents_data.get("m_entityKeyValues")?.array().ok()? {
        let Some(values) = entity.get("keyValues3Data").and_then(|k| k.get("values")) else { continue };
        let text = |key: &str| values.get(key).and_then(|v| v.string().ok()).unwrap_or("");
        // Kept as text ("x y z") or as an array of numbers.
        let three = |key: &str| -> Option<[f64; 3]> {
            let parts: Vec<f64> = match values.get(key)?.array() {
                Ok(items) => items.iter().map(|x| x.number().ok()).collect::<Option<_>>()?,
                Err(_) => text(key).split_whitespace().map(|t| t.parse().ok()).collect::<Option<_>>()?,
            };
            parts.try_into().ok()
        };
        let one = |key: &str| -> Option<f64> {
            let value = values.get(key)?;
            value.number().ok().or_else(|| value.integer().ok().map(|i| i as f64)).or_else(|| value.string().ok()?.trim().parse().ok())
        };
        match text("classname") {
            "prop_dynamic" if prop.is_none() && casefold(text("model")).starts_with("models/heroes") => {
                let model = casefold(text("model").trim_end_matches("_c"));
                if accept(&model) {
                    let size = three("scales").filter(|s| s.iter().all(|x| x.is_finite() && *x > 1e-6)).unwrap_or([1.; 3]);
                    prop = Some((model, three("origin")?, three("angles")?, size));
                }
            }
            "point_camera" if camera.is_none() => camera = Some((three("origin")?, three("angles"), [one("FOV"), one("ZNear"), one("ZFar")])),
            _ => {}
        }
    }
    let ((model, origin, angles, size), (eye, eye_angles, lens)) = (prop?, camera?);
    Some(Placed { model, origin, angles, size, eye, eye_angles, lens })
}

/// `placed` in any selection map: its first hero prop, when that is `model` (case-blind, with or
/// without `_c`). None for another hero's map.
fn placed_first(ents_data: &Value, model: &str) -> Option<Placed> {
    let wanted = casefold(model.trim_end_matches("_c"));
    placed(ents_data, |_| true).filter(|p| p.model == wanted)
}

/// `placed` in the map the hero's own definition names (`portrait_map`), where the hero's prop need
/// not be the map's first: the first hero prop of `model` (case-blind, with or without `_c`), else
/// the first of the same file name in another folder (a versioned one).
fn placed_in_own(ents_data: &Value, model: &str) -> Option<Placed> {
    let wanted = casefold(model.trim_end_matches("_c"));
    let file = |m: &str| m.rsplit('/').next().unwrap_or(m).to_owned();
    placed(ents_data, |found| found == wanted).or_else(|| placed(ents_data, |found| file(found) == file(&wanted)))
}

/// The one way to a hero's prop and camera, for the turn towards the camera (`selection_camera_of`)
/// and for drawing the hero as the screen frames it (`selection_view_of`): the selection maps the
/// game keeps beside its archive (`maps/ui/hero_prefabs/<name>.vpk`), whatever the map's name
/// (`placed_first`); when none of them shows the model, the map the hero's own definition names
/// (`placed_in_own`): a hero whose map shows another prop first or a model in another folder. A map
/// that cannot be read is passed over and counted as unread, like the hero's own map when it is not
/// there (`own_map`).
fn placed_of(archive: &Vpk, model: &str) -> Option<Placed> {
    in_selection_maps(archive, |lump| placed_first(lump, model)).or_else(|| {
        let map = own_map(archive, model)?;
        in_selection_map(&map, |lump| placed_in_own(lump, model))
    })
}

/// Where the hero selection screen's camera stands in the hero's own space
/// (inches; x forward, y left, z up from the hero's origin). The prop's yaw
/// is undone; its small tilts are not.
fn camera_place(p: &Placed) -> [f64; 3] {
    let (dx, dy) = (p.eye[0] - p.origin[0], p.eye[1] - p.origin[1]);
    let (sin, cos) = (-p.angles[1]).to_radians().sin_cos();
    [cos * dx - sin * dy, sin * dx + cos * dy, p.eye[2] - p.origin[2]]
}

/// A hero whom the selection map tilts by no more than this many degrees counts as upright.
pub const UPRIGHT_LIMIT: f64 = 5.;
/// How the selection map leans the prop: its pitch and roll as one turn of the hero's own space
/// (its yaw left out, as in `camera_place`). None for a prop that stands upright or nearly so
/// (`UPRIGHT_LIMIT`).
fn prop_lean(p: &Placed) -> Option<[f64; 4]> {
    let [pitch, _, roll] = p.angles.map(f64::to_radians);
    if (pitch.cos() * roll.cos()).clamp(-1., 1.).acos().to_degrees() <= UPRIGHT_LIMIT {
        return None;
    }
    let ((sp, cp), (sr, cr)) = ((pitch / 2.).sin_cos(), (roll / 2.).sin_cos());
    // The roll about the hero's forward first, then the pitch.
    Some([cp * sr, sp * cr, -sp * sr, cp * cr])
}

/// The camera's place (`camera_place`) from the DATA of a selection map's
/// entity lump, when its first hero prop is `model` (`placed_first`).
pub fn selection_camera(ents_data: &Value, model: &str) -> Option<[f64; 3]> {
    placed_first(ents_data, model).as_ref().map(camera_place)
}

/// The place of the hero selection camera of `model`, found as `placed_of` finds it. None when the
/// game has none for this hero.
pub fn selection_camera_of(archive: &Vpk, model: &str) -> Option<[f64; 3]> {
    placed_of(archive, model).as_ref().map(camera_place)
}

/// `selection_camera_of` and how the map leans the hero (`prop_lean`).
pub fn selection_stand_of(archive: &Vpk, model: &str) -> Option<([f64; 3], Option<[f64; 4]>)> {
    placed_of(archive, model).as_ref().map(|p| (camera_place(p), prop_lean(p)))
}

/// The selection map the hero's own definition names (`portrait_map`). One that is not among the
/// maps beside the game archive is a game file that could not be read, and counted.
fn own_map(archive: &Vpk, model: &str) -> Option<PathBuf> {
    let key = ["scripts/heroes.vdata_c", "scripts/heroes.vdata"].into_iter().find(|k| archive.entries.contains_key(*k))?;
    let definitions = crate::icon_catalog::definition(&read(archive, key).ok()?).ok()?;
    let stem = casefold(&portrait_map(&definitions, model)?);
    let map = selection_maps(archive).unwrap_or_default().into_iter().find(|p| p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| casefold(s) == stem));
    if map.is_none() {
        crate::unread::note();
    }
    map
}

/// The first answer `read` gives for the entity lump of a selection map kept
/// beside the game archive, the maps taken in name order.
fn in_selection_maps<T>(archive: &Vpk, read: impl Fn(&Value) -> Option<T>) -> Option<T> {
    let mut maps = selection_maps(archive)?;
    maps.sort();
    maps.iter().find_map(|path| in_selection_map(path, &read))
}

/// The selection map archives kept beside the game archive (`maps/ui/hero_prefabs/*.vpk`).
fn selection_maps(archive: &Vpk) -> Option<Vec<PathBuf>> {
    let folder = archive.path.parent()?.join("maps").join("ui").join("hero_prefabs");
    Some(std::fs::read_dir(folder).map_err(crate::unread::noted).ok()?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("vpk"))).collect())
}

/// The first answer `read` gives for an entity lump of the selection map at `path`.
fn in_selection_map<T>(path: &Path, read: impl Fn(&Value) -> Option<T>) -> Option<T> {
    let map = crate::unread::open_beside(path)?;
    let found = map.entries.keys().filter(|k| casefold(k).ends_with("/entities/default_ents.vents_c")).find_map(|key| {
        let raw = map.read(key).ok()?;
        let layout = resource_blocks(&raw).ok()?;
        let data = layout.blocks.iter().find(|b| b.name == "DATA")?;
        let root = binary::decode(raw.get(data.offset..data.offset + data.size)?).ok()?.root;
        read(&root)
    });
    if map.unread() > 0 {
        crate::unread::note();
    }
    found
}

/// The selection map an enabled hero definition loading `model` names
/// (`m_strUIPortraitMap` in the game's hero definitions, for example
/// "maps/ui/hero_prefabs/inferno.vmap"): its file name without the extension.
/// None when no enabled definition loading the model names one.
pub fn portrait_map(definitions: &Value, model: &str) -> Option<String> {
    let key = casefold(model).trim_end_matches("_c").to_owned();
    definitions.object().ok()?.iter().map(|(_, hero)| hero).find_map(|hero| {
        let loads = hero.get("m_strModelName").and_then(|v| v.string().ok()).is_some_and(|m| casefold(m).trim_end_matches("_c") == key);
        if !loads || matches!(hero.get("m_bDisabled").map(|v| &v.kind), Some(Kind::Bool(true))) {
            return None;
        }
        let path = hero.get("m_strUIPortraitMap")?.string().ok()?;
        let file = path.rsplit(['/', '\\']).next()?;
        let stem = file.get(..file.len().checked_sub(5)?).filter(|_| file.get(file.len() - 5..).is_some_and(|x| x.eq_ignore_ascii_case(".vmap")))?;
        (!stem.is_empty() && !stem.contains("..")).then(|| stem.to_owned())
    })
}

/// The hero selection screen's camera in the hero's own space (inches; x
/// forward, y left, z up from the hero's origin), for drawing the hero as
/// that screen frames it. The prop's whole placement is undone: its place,
/// its three angles and its size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SelectionView {
    /// Where the camera stands.
    pub position: [f64; 3],
    /// The direction it looks along (unit length).
    pub forward: [f64; 3],
    /// Its up direction (unit length).
    pub up: [f64; 3],
    /// The map's field of view, in degrees.
    pub fov: f64,
    /// The nearest and the farthest distance it draws.
    pub near: f64,
    pub far: f64,
}

/// Forward, left and up of a placement's angles (pitch, yaw, roll; degrees).
fn placement_axes(angles: [f64; 3]) -> [[f64; 3]; 3] {
    let (sp, cp) = angles[0].to_radians().sin_cos();
    let (sy, cy) = angles[1].to_radians().sin_cos();
    let (sr, cr) = angles[2].to_radians().sin_cos();
    [[cp * cy, cp * sy, -sp], [sr * sp * cy - cr * sy, sr * sp * sy + cr * cy, sr * cp], [cr * sp * cy + sr * sy, cr * sp * sy - sr * cy, cr * cp]]
}

/// The whole camera (`SelectionView`) seen from the prop's own space, with its angles, field of view
/// and drawing distances. None for a camera without a usable field of view.
fn whole_view(p: &Placed) -> Option<SelectionView> {
    let [fov, near, far] = p.lens;
    let fov = fov.filter(|f| f.is_finite() && *f > 1. && *f < 170.)?;
    let axes = placement_axes(p.angles);
    // A world direction in the prop's own axes, its size taken out.
    let own = |v: [f64; 3]| -> [f64; 3] { std::array::from_fn(|i| (0..3).map(|k| v[k] * axes[i][k]).sum::<f64>() / p.size[i]) };
    let unit = |v: [f64; 3]| -> Option<[f64; 3]> {
        let length = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        (length > 1e-9).then(|| v.map(|x| x / length))
    };
    let eye_axes = placement_axes(p.eye_angles?);
    let near = near.filter(|n| n.is_finite() && *n > 0.).unwrap_or(4.) / p.size[0];
    let far = far.filter(|f| f.is_finite() && *f > 0.).unwrap_or(10_000.) / p.size[0];
    Some(SelectionView { position: own(std::array::from_fn(|i| p.eye[i] - p.origin[i])), forward: unit(own(eye_axes[0]))?, up: unit(own(eye_axes[2]))?, fov, near, far: far.max(near + 1.) })
}

/// The whole camera (`whole_view`) of the prop and camera `selection_camera` takes.
pub fn selection_view(ents_data: &Value, model: &str) -> Option<SelectionView> {
    whole_view(&placed_first(ents_data, model)?)
}

/// `selection_view` in the map the hero's own definition names (`placed_in_own`).
pub fn portrait_view(ents_data: &Value, model: &str) -> Option<SelectionView> {
    whole_view(&placed_in_own(ents_data, model)?)
}

/// The hero selection view of `model`, of the prop and camera `selection_camera_of` takes
/// (`placed_of`).
pub fn selection_view_of(archive: &Vpk, model: &str) -> Option<SelectionView> {
    whole_view(&placed_of(archive, model)?)
}

/// How the game plays a menu-screen clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuScreen {
    /// Played once and held (`hero_clips::is_held_menu_clip`).
    Held,
    /// Every other clip of the menu graph (the shop and hero info loops).
    Moving,
}

/// The model's animation graph for its menu screens: the graphs its DATA
/// lists under the identifier "ui" (`m_animGraph2Refs`), compiled and
/// casefolded. Empty when the DATA cannot be read.
pub fn menu_graphs(model_data: &Value) -> BTreeSet<String> {
    model_data
        .get("m_animGraph2Refs")
        .and_then(|v| v.array().ok())
        .into_iter()
        .flatten()
        .filter(|g| g.get("m_sIdentifier").and_then(|s| s.string().ok()).is_some_and(|s| s.trim().eq_ignore_ascii_case("ui")))
        .filter_map(|g| g.get("m_hGraph").and_then(|h| h.string().ok()).and_then(|h| compiled(h).ok()))
        .map(|h| casefold(&h))
        .collect()
}

/// The menu-screen clips: named by a menu graph and by no other graph of the
/// model (a clip the gameplay graph also names, such as a standing idle the
/// shop borrows, stays a gameplay clip). `reach` = for each graph the model
/// names, whether it is a menu graph and the clips it names (casefolded).
/// The one rule that moves clips from the Motion page to the Select screen page.
pub fn menu_only(reach: &[(bool, BTreeSet<String>)]) -> BTreeSet<String> {
    let other: BTreeSet<&String> = reach.iter().filter(|(menu, _)| !menu).flat_map(|(_, clips)| clips).collect();
    reach.iter().filter(|(menu, _)| *menu).flat_map(|(_, clips)| clips).filter(|c| !other.contains(c)).cloned().collect()
}
/// The skeletons a model names (casefolded, without `_c`) and its graphs; `None` when it cannot be read.
fn skeletons_and_graphs(archive: &Vpk, model: &str) -> Option<(BTreeSet<String>, Vec<String>)> {
    let refs = resource_references(&read(archive, model).ok()?).ok()?;
    let skeletons = refs
        .iter()
        .filter(|s| s.ends_with(".vnmskel") || s.ends_with(".vnmskel_c"))
        .map(|s| casefold(s.trim_end_matches("_c")))
        .collect();
    let graphs = refs.into_iter().filter(|s| s.ends_with(".vnmgraph") || s.ends_with(".vnmgraph_c")).collect();
    Some((skeletons, graphs))
}
/// Every clip the graphs (and the graphs they name) name, casefolded; a graph that cannot be read is passed over.
fn graph_clips(archive: &Vpk, graphs: Vec<String>, cancel: &CancellationToken) -> BTreeSet<String> {
    let mut clips = BTreeSet::new();
    let mut pending = graphs;
    let mut seen = BTreeSet::new();
    while let Some(current) = pending.pop() {
        if cancel.check().is_err() || seen.len() > 20000 {
            break;
        }
        let Ok(current) = compiled(&current) else { continue };
        if !seen.insert(casefold(&current)) {
            continue;
        }
        let Some(refs) = read(archive, &current).ok().and_then(|raw| resource_references(&raw).ok()) else { continue };
        for reference in refs {
            if reference.ends_with(".vnmclip") || reference.ends_with(".vnmclip_c") {
                if let Ok(clip) = compiled(&reference) {
                    clips.insert(casefold(&clip));
                }
            } else if reference.ends_with(".vnmgraph") || reference.ends_with(".vnmgraph_c") {
                pending.push(reference);
            }
        }
    }
    clips
}
/// Which of `wanted` (casefolded clip paths) each other hero plays: a hero whose skeletons
/// share none with `own` cannot play them and is passed over. Per clip, the heroes in order.
pub fn users_of<'a>(
    own: &BTreeSet<String>,
    wanted: &BTreeSet<String>,
    others: impl IntoIterator<Item = (&'a str, BTreeSet<String>, BTreeSet<String>)>,
) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (hero, skeletons, clips) in others {
        if skeletons.is_disjoint(own) {
            continue;
        }
        for clip in clips.intersection(wanted) {
            let users = out.entry(clip.clone()).or_default();
            if !users.iter().any(|u| u == hero) {
                users.push(hero.to_owned());
            }
        }
    }
    out
}
/// The other heroes whose own animation graphs play the hero's clips, read from the game:
/// the game uses one clip file for all of them, so a replacement shows on them too. Per
/// casefolded clip target, the heroes' roster names. Only heroes that share a skeleton with
/// `model` are followed; the hero's own extra models are not other heroes. Never an error:
/// what cannot be read names no one.
pub fn clip_users(archive: &Vpk, model: &str, clips: &[CatalogClip], cancel: &CancellationToken) -> BTreeMap<String, Vec<String>> {
    let (Ok(original), Ok(roster)) = (compiled(model), crate::heroes::roster()) else { return BTreeMap::new() };
    let Some((own, _)) = skeletons_and_graphs(archive, &original) else { return BTreeMap::new() };
    let wanted: BTreeSet<String> = clips.iter().map(|c| casefold(&c.row.target)).collect();
    let same = |path: &str| compiled(path).is_ok_and(|p| casefold(&p) == casefold(&original));
    let mut others = vec![];
    for hero in &roster {
        if cancel.check().is_err() {
            break;
        }
        if same(&hero.path) || hero.extras.iter().any(|m| same(&m.path)) {
            continue;
        }
        let Ok(path) = compiled(&hero.path) else { continue };
        let Some((skeletons, graphs)) = skeletons_and_graphs(archive, &path) else { continue };
        if skeletons.is_disjoint(&own) {
            continue;
        }
        others.push((hero.name.as_str(), skeletons, graph_clips(archive, graphs, cancel)));
    }
    users_of(&own, &wanted, others)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogClip {
    #[serde(flatten)]
    pub row: AnimationRow,
    #[serde(flatten)]
    pub details: ClipDetails,
}

/// The root motion displacement of a decoded clip (x forward, y left).
fn root_travel(value: &Value) -> Option<(f64, f64)> {
    let total = value.get("m_rootMotion")?.get("m_totalDelta")?.array().ok()?;
    Some((total.first()?.number().ok()?, total.get(1)?.number().ok()?))
}

fn ends_where_starts(value: &Value) -> bool {
    let Ok(clip) = deadlock_preparation::clip_decode::Clip::from_value(value) else {
        return false;
    };
    if clip.frames.len() < 2 {
        return false;
    }
    let (first, last) = (&clip.frames[0], &clip.frames[clip.frames.len() - 1]);
    first.iter().zip(last).all(|(a, b)| {
        let dot = (0..4).map(|k| a.rotation[k] * b.rotation[k]).sum::<f64>().abs().min(1.);
        let degrees = 2. * dot.acos().to_degrees();
        let inches = (0..3).map(|k| (a.position[k] - b.position[k]).powi(2)).sum::<f64>().sqrt();
        degrees < 0.5 && inches < 0.05 && (a.scale - b.scale).abs() < 1e-3
    })
}

/// Every clip of the hero `discover` lists, with what the Motion page shows
/// about it (`ClipDetails`). The rows are exactly `discover`'s.
pub fn catalog(
    archive: &Vpk,
    model: &str,
    cancel: &CancellationToken,
    mut log: impl FnMut(&str),
) -> Result<Vec<CatalogClip>> {
    let original = compiled(model)?;
    if !original.ends_with(".vmdl_c") {
        return Err(fail(
            "Select a hero model before choosing animation replacements.",
        ));
    }
    let model_raw = read(archive, &original)?;
    let refs = resource_references(&model_raw).map_err(fail)?;
    // The menu graph, from the model's own list of graphs (not by a name).
    let menu_graph_set = deadlock_resource::container::read_blocks(&model_raw, "DATA")
        .ok()
        .and_then(|blocks| blocks.into_iter().next())
        .map(|data| menu_graphs(&data.root))
        .unwrap_or_default();
    let skeletons: BTreeSet<_> = refs
        .iter()
        .filter(|s| s.ends_with(".vnmskel") || s.ends_with(".vnmskel_c"))
        .map(|s| s.trim_end_matches("_c").to_owned())
        .collect();
    if skeletons.is_empty() {
        return Err(fail(
            "The selected model has no discoverable AnimGraph 2 skeleton reference.",
        ));
    }
    let prefix = original
        .rsplit_once('/')
        .map(|(parent, _)| format!("{parent}/"))
        .unwrap_or_default();
    let mut candidates: BTreeSet<_> = archive
        .entries
        .values()
        .filter(|e| e.path.starts_with(&prefix) && e.path.ends_with(".vnmclip_c"))
        .map(|e| e.path.clone())
        .collect();
    // Clips an animation graph of the hero names (casefolded): each graph the
    // model names is followed on its own, so the menu graph's clips are known.
    let mut named = BTreeSet::new();
    let tops: Vec<_> = refs
        .into_iter()
        .filter(|s| s.ends_with(".vnmgraph") || s.ends_with(".vnmgraph_c"))
        .collect();
    let mut reach = Vec::with_capacity(tops.len());
    let mut places: BTreeMap<String, BTreeSet<MenuPlace>> = BTreeMap::new();
    let mut visited = 0usize;
    for top in tops {
        let top = compiled(&top)?;
        let menu = menu_graph_set.contains(&casefold(&top));
        let mut clips = BTreeSet::new();
        let mut pending = vec![top];
        let mut seen = BTreeSet::new();
        while let Some(current) = pending.pop() {
            cancel.check()?;
            let current = compiled(&current)?;
            if !seen.insert(current.clone()) {
                continue;
            }
            visited += 1;
            if visited > 20000 {
                return Err(fail(
                    "Animation dependency discovery exceeded its bounded resource limit.",
                ));
            }
            if !archive.entries.contains_key(&casefold(&current)) {
                continue;
            }
            let raw = read(archive, &current)?;
            if menu {
                // Where the menu graph's states play its clips (never an error).
                if let Some(data) = deadlock_resource::container::read_blocks(&raw, "DATA").ok().and_then(|blocks| blocks.into_iter().next()) {
                    for (clip, at) in menu_places(&data.root) {
                        places.entry(clip).or_default().extend(at);
                    }
                }
            }
            for reference in resource_references(&raw).map_err(fail)? {
                if reference.ends_with(".vnmclip") || reference.ends_with(".vnmclip_c") {
                    let clip = compiled(&reference)?;
                    clips.insert(casefold(&clip));
                    candidates.insert(clip);
                } else if reference.ends_with(".vnmgraph") || reference.ends_with(".vnmgraph_c") {
                    pending.push(reference);
                }
            }
        }
        named.extend(clips.iter().cloned());
        reach.push((menu, clips));
    }
    let menu_clips = menu_only(&reach);
    let mut rows = vec![];
    for target in candidates {
        cancel.check()?;
        let Some(entry) = archive.entries.get(&casefold(&target)) else {
            continue;
        };
        match resource(&read(archive, &target)?, cancel) {
            Ok((_, value)) => {
                let summary = summary(&value)?;
                if skeletons.contains(&summary.skeleton) {
                    let label: String = target
                        .rsplit('/')
                        .next()
                        .unwrap()
                        .trim_end_matches(".vnmclip_c")
                        .into();
                    let described = crate::clip_names::describe_moving(&label, root_travel(&value));
                    let derived_from = label
                        .split_once(".vnmclip+")
                        .map(|(stem, _)| format!("{}{stem}.vnmclip_c", &entry.path[..entry.path.len() - entry.path.rsplit('/').next().unwrap_or("").len()]));
                    rows.push(CatalogClip {
                        details: ClipDetails {
                            name: described.name,
                            group: described.group,
                            direction: described.direction,
                            graph_named: named.contains(&casefold(&target)),
                            derived_from,
                            ends_where_starts: ends_where_starts(&value),
                            menu_screen: menu_clips.contains(&casefold(&target)).then(|| {
                                if crate::hero_clips::is_held_menu_clip(&target) { MenuScreen::Held } else { MenuScreen::Moving }
                            }),
                            menu_places: if menu_clips.contains(&casefold(&target)) { places.get(&casefold(&target)).map(|at| at.iter().copied().collect()).unwrap_or_default() } else { vec![] },
                        },
                        row: AnimationRow {
                            target: entry.path.clone(),
                            label,
                            summary,
                        },
                    });
                }
            }
            Err(error) => {
                cancel.check()?;
                log(&format!(
                    "Animation unavailable for replacement: {target}: {error}"
                ));
            }
        }
    }
    Ok(rows)
}
fn source_string(node: &Node) -> Result<&str> {
    match &node.kind {
        NodeKind::Scalar {
            value,
            quoted: true,
        } => Ok(value),
        NodeKind::Typed { name, value } if name == "resource" => source_string(value),
        _ => Err(fail(
            "Animation source filename must be a relative path string.",
        )),
    }
}
pub fn source_dependency(source: &Path) -> Result<Option<PathBuf>> {
    if source
        .extension()
        .is_none_or(|v| !v.eq_ignore_ascii_case("vnmclip"))
        || !source.is_file()
    {
        return Ok(None);
    }
    let raw = read_file(source)?;
    let text = std::str::from_utf8(&raw)
        .map_err(fail)?
        .trim_start_matches('\u{feff}');
    let doc = Document::parse(text).map_err(fail)?;
    let Some(field) = doc.root.get("m_sourceFilename") else {
        return Ok(None);
    };
    let reference = source_string(field)?;
    if reference.is_empty() {
        Ok(None)
    } else {
        Ok(Some(safety::inside(
            source.parent().unwrap_or(Path::new(".")),
            reference,
        )?))
    }
}
pub fn stage(
    archive: &Vpk,
    model: &str,
    replacements: &[ResourceReplacement],
    content: &Path,
    game: &Path,
    cancel: &CancellationToken,
    dry_run: bool,
) -> Result<AnimationReceipt> {
    stage_with(archive, model, replacements, content, game, cancel, dry_run, None)
}
/// `stage`, with where clips made from an animation find their packets and
/// the prepared model's fit (`made`); a made row without it is refused.
#[allow(clippy::too_many_arguments)]
pub fn stage_with(
    archive: &Vpk,
    model: &str,
    replacements: &[ResourceReplacement],
    content: &Path,
    game: &Path,
    cancel: &CancellationToken,
    dry_run: bool,
    made: Option<&crate::made_clips::MadeInputs>,
) -> Result<AnimationReceipt> {
    let mut receipt = AnimationReceipt::default();
    let selected: Vec<_> = replacements
        .iter()
        .filter(|r| r.enabled.unwrap_or(true))
        .collect();
    if selected.is_empty() {
        return Ok(receipt);
    }
    let lists = crate::hero_clips::Lists::default();
    let own = lists.of(archive, model, cancel)?;
    let candidates: BTreeMap<_, _> = own.iter().map(|clip| (casefold(&clip.row.target), &clip.row)).collect();
    let mut seen = BTreeSet::new();
    let mut prepared = vec![];
    for item in selected {
        cancel.check()?;
        let requested = safety::relative_asset(item.target.as_deref().unwrap_or_default())?;
        let mut one = || -> Result<()> {
            let row = candidates.get(&casefold(&requested)).ok_or_else(|| {
                fail(format!(
                    "Choose an animation belonging to the selected hero: {requested}"
                ))
            })?;
            let target = row.target.clone();
            if !seen.insert(casefold(&target)) {
                return Err(fail("Two animation replacements target the same clip."));
            }
            if let Some(taken) = &item.taken {
                // Taken from another hero: authored from the game's files, no Blender.
                let authored = crate::hero_clips::author_listed(archive, model, &target, taken, &lists, cancel)?;
                receipt.unturned.extend(crate::hero_clips::unturned(&target, &authored.report));
                let entry = AnimationEntry {
                    target: target.clone(),
                    source: PathBuf::from(&taken.clip),
                    source_sha256: authored.entry.source_clip_sha256.clone(),
                    original_sha256: sha(&authored.original),
                    output_sha256: Some(sha(&authored.bytes)),
                    status: "verified".into(),
                    made: None,
                    taken: Some(authored.entry),
                    face: None,
                };
                prepared.push((entry, authored.bytes, None));
                return Ok(());
            }
            if item.made.is_some() {
                // Made from an animation: authored from its packet, no Blender.
                let inputs = made.ok_or_else(|| fail(deadlock_preparation::clip_making::NOT_MADE))?;
                let authored = crate::made_clips::author_row(archive, model, &target, item, inputs, cancel)?;
                let entry = AnimationEntry {
                    target: target.clone(),
                    source: PathBuf::from(&authored.stamp.source),
                    source_sha256: authored.stamp.source_sha256.clone(),
                    original_sha256: sha(&authored.original),
                    output_sha256: Some(sha(&authored.bytes)),
                    status: "verified".into(),
                    made: Some(crate::made_clips::entry(&authored, deadlock_preparation::clip_making::SWITCHES)),
                    taken: None,
                    face: None,
                };
                prepared.push((entry, authored.bytes, None));
                return Ok(());
            }
            let source = safety::resolve_path(Path::new(item.source.as_deref().unwrap_or_default()))?;
            let raw = read_file(&source)?;
            let original = read(archive, &target)?;
            let mut entry = AnimationEntry {
                target: target.clone(),
                source: source.clone(),
                source_sha256: sha(&raw),
                original_sha256: sha(&original),
                output_sha256: None,
                status: "awaiting_native_compile".into(),
                made: None,
                taken: None,
                face: None,
            };
            let ext = source
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if ext == "vnmclip_c" {
                let audit = validate_clip(&original, &raw, cancel)?;
                entry.output_sha256 = Some(audit.output_sha256);
                entry.status = "verified".into();
                prepared.push((entry, raw, None));
            } else if ext == "vnmclip" {
                let Authored { doc, field, animation } = authored(archive, &row.summary.skeleton, &source, &raw, cancel, |_, _| {})?;
                let target = format!(
                    "models/_dmb_custom/animations/{}.dmx",
                    &sha(&animation)[..24]
                );
                let text = doc
                    .apply(&[Edit {
                        start: field.0,
                        end: field.1,
                        replacement: serde_json::to_string(&target).map_err(fail)?,
                    }])
                    .map_err(fail)?;
                prepared.push((entry, text.into_bytes(), Some((target, animation))));
            } else {
                return Err(fail(UNSUPPORTED_SOURCE));
            }
            Ok(())
        };
        one().map_err(|e| crate::row_names::of_row(crate::row_names::ANIMATION, &requested, e))?;
    }
    for (entry, raw, dependency) in prepared {
        cancel.check()?;
        if let Some((dmx, animation)) = dependency {
            let source = entry.target.trim_end_matches("_c").to_owned();
            if !dry_run {
                safety::atomic_write(&safety::inside(content, &dmx)?, animation)?;
                safety::atomic_write(&safety::inside(content, &source)?, raw)?;
            }
            receipt.compile_sources.push(source);
        } else {
            if !dry_run {
                safety::atomic_write(&safety::inside(game, &entry.target)?, raw)?;
            }
            receipt.files.push(entry.target.clone());
        }
        receipt.replacements.push(entry);
    }
    // Rows that repeat while the hero is hovered: the hero's menu graph with
    // that state's animation set to repeat goes into the build with them.
    let loops = hover_loops(archive, model, &receipt.replacements, cancel)?;
    for (entry, bytes) in hover_loop_graphs(archive, model, &loops, cancel)? {
        cancel.check()?;
        if !dry_run {
            safety::atomic_write(&safety::inside(game, &entry.target)?, bytes)?;
        }
        receipt.files.push(entry.target.clone());
        receipt.graphs.push(entry);
    }
    Ok(receipt)
}

/// This hero's clips among `entries` whose row repeats (`way` loop, taken or
/// made) and that the game plays while the hero is hovered: the clips whose
/// menu graph a build carries (`hover_loop_graphs`). The catalog is read only
/// when a row repeats.
pub fn hover_loops(archive: &Vpk, model: &str, entries: &[AnimationEntry], cancel: &CancellationToken) -> Result<Vec<String>> {
    use deadlock_project::taken_clip::TakenWay;
    let (mut out, lists) = (vec![], crate::hero_clips::Lists::default());
    for entry in entries {
        let way = entry.taken.as_ref().and_then(|kept| kept.taken.way).or_else(|| entry.made.as_ref().and_then(|kept| kept.made.way));
        if way == Some(TakenWay::Loop) && lists.menu_places(archive, model, &entry.target, cancel)?.contains(&MenuPlace::Hover) {
            out.push(entry.target.clone());
        }
    }
    Ok(out)
}

/// The install check for the menu graphs of a receipt (`AnimationReceipt::graphs`):
/// they are exactly the ones this version writes for the receipt's rows from
/// the game's current files, and each staged file under `game` is that file.
/// Reads nothing when no row repeats and the receipt has no graph.
pub fn verify_graphs(archive: &Vpk, model: &str, receipt: &AnimationReceipt, game: &Path, cancel: &CancellationToken) -> Result<()> {
    use deadlock_project::taken_clip::TakenWay;
    let repeats = receipt.replacements.iter().any(|e| e.taken.as_ref().and_then(|k| k.taken.way).or_else(|| e.made.as_ref().and_then(|k| k.made.way)) == Some(TakenWay::Loop));
    if !repeats && receipt.graphs.is_empty() {
        return Ok(());
    }
    let changed = || cancel.cancelled_or(fail(HOVER_LOOP_CHANGED));
    let loops = hover_loops(archive, model, &receipt.replacements, cancel)?;
    let expected = hover_loop_graphs(archive, model, &loops, cancel).map_err(|_| changed())?;
    if expected.len() != receipt.graphs.len() {
        return Err(changed());
    }
    for ((entry, bytes), kept) in expected.iter().zip(&receipt.graphs) {
        cancel.check()?;
        if entry != kept || read_file(&safety::inside(game, &kept.target)?)? != *bytes {
            return Err(fail(HOVER_LOOP_CHANGED));
        }
    }
    Ok(())
}
/// What the page knows of a hero's cloth on the game's menu scenes
/// ([`menu_cloth_facts`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MenuCloth {
    /// The game holds the hero's cloth still there: the hero's own model has
    /// cloth and does not set it free on every menu scene.
    pub held: bool,
    /// A build that keeps the hero's own model carries that model with its
    /// cloth set free, unless the project switched it off: the app's switch
    /// is on and the model takes the settings.
    pub carry: bool,
    /// The app's switch is on, and the settings cannot be written into the
    /// hero's model as the game stores it now: a build leaves the model as
    /// the game's file, and the page says that the cloth can stay behind.
    pub refused: bool,
}
/// For the page: the hero's cloth on the menu scenes. Nothing for a hero
/// without a menu animation in `clips`, whose model is then not read, and
/// for a model that does not read or has no cloth.
pub fn menu_cloth_facts(archive: &Vpk, model: &str, clips: &[CatalogClip]) -> MenuCloth {
    if !clips.iter().any(|clip| clip.details.menu_screen.is_some()) {
        return MenuCloth::default();
    }
    let Ok(raw) = compiled(model).and_then(|path| read(archive, &path)) else { return MenuCloth::default() };
    if !crate::menu_cloth::has_cloth(&raw) {
        return MenuCloth::default();
    }
    let switch = crate::hero_clips::taken_switches().menu_cloth_model;
    match crate::menu_cloth::model_with_live_cloth(&raw) {
        Ok(None) => MenuCloth::default(),
        Ok(Some(_)) => MenuCloth { held: true, carry: switch, refused: false },
        Err(_) => MenuCloth { held: true, carry: false, refused: switch },
    }
}
/// Whether the replacement `entry` of a game clip of `frames` frames plays
/// more than one pose, so that it moves the body. By its way on a menu
/// screen: any but one held moment. Without a way by the game's clip, whose
/// length the replacement keeps (a made or taken clip fills it, and a clip
/// file must have its frames, `validate_clip`). Never a clip that only got
/// the face movement: its body is the game's own animation.
///
/// The page reads the same rule from the project's row and the catalog
/// (`replacementMoves` in `src/motion/menuCloth.tsx`), so the note there
/// shows exactly for the builds that carry the hero's model.
pub fn replacement_moves(entry: &AnimationEntry, frames: u32) -> bool {
    use deadlock_project::taken_clip::TakenWay;
    if entry.face.is_some() {
        return false;
    }
    let way = entry.taken.as_ref().and_then(|kept| kept.taken.way).or_else(|| entry.made.as_ref().and_then(|kept| kept.made.way));
    way.map_or(frames > 1, |way| way != TakenWay::Hold)
}
/// Whether one of `entries` replaces an animation the game plays on a menu
/// screen of this hero (the catalog's `menu_screen`) with one that moves the
/// body (`replacement_moves`). The catalog is read only for a row that can.
fn moves_a_menu_animation(archive: &Vpk, model: &str, entries: &[AnimationEntry], cancel: &CancellationToken) -> Result<bool> {
    if !entries.iter().any(|entry| replacement_moves(entry, u32::MAX)) {
        return Ok(false);
    }
    let listed = catalog(archive, model, cancel, |_| {})?;
    Ok(entries.iter().any(|entry| listed.iter().any(|clip| casefold(&clip.row.target) == casefold(&entry.target) && clip.details.menu_screen.is_some() && replacement_moves(entry, clip.row.summary.frames))))
}
/// The hero's own model a build of `entries` carries (`wanted`:
/// `menu_cloth::carry_wanted`): only with a row that replaces an animation of
/// a menu screen with one that moves the body, and only when the game's model
/// has cloth it does not already keep live there and can take the settings.
fn carried_model(archive: &Vpk, model: &str, entries: &[AnimationEntry], wanted: bool, cancel: &CancellationToken) -> Result<Option<(crate::menu_cloth::ModelEntry, Vec<u8>)>> {
    if !wanted || !moves_a_menu_animation(archive, model, entries, cancel)? {
        return Ok(None);
    }
    crate::menu_cloth::carried(archive, model)
}
/// Whether a build of `entries` carries the hero's own model as the project
/// and the game are now (`wanted`: `menu_cloth::carry_wanted`). The install
/// check compares this with what the receipt names and not a flag with a
/// choice, so a package from a version that carried no model, or from before
/// the choice changed, installs whenever a build would hold the same today.
pub fn carries_model(archive: &Vpk, model: &str, entries: &[AnimationEntry], wanted: bool, cancel: &CancellationToken) -> Result<bool> {
    Ok(carried_model(archive, model, entries, wanted, cancel)?.is_some())
}
/// The hero's own model with its cloth set free on the menu scenes, staged
/// with the animations of `receipt` when the build carries it (`wanted`).
/// The receipt keeps the choice and names the file.
pub fn stage_model(archive: &Vpk, model: &str, receipt: &mut AnimationReceipt, wanted: bool, game: &Path, cancel: &CancellationToken, dry_run: bool) -> Result<()> {
    receipt.carry_model = wanted;
    if let Some((entry, bytes)) = carried_model(archive, model, &receipt.replacements, wanted, cancel)? {
        cancel.check()?;
        if !dry_run {
            safety::atomic_write(&safety::inside(game, &entry.target)?, bytes)?;
        }
        receipt.files.push(entry.target.clone());
        receipt.models.push(entry);
    }
    Ok(())
}
/// The install check for the hero's own model of a receipt
/// (`AnimationReceipt::models`): it is exactly the one this version writes
/// for the receipt's rows and choice from the game's current model, and the
/// staged file under `game` is that file. `keeps_model`: the build keeps the
/// hero's own model (a build with a model of its own never carries one).
/// Reads nothing when the choice is off and the receipt names no model.
pub fn verify_models(archive: &Vpk, model: &str, receipt: &AnimationReceipt, keeps_model: bool, game: &Path, cancel: &CancellationToken) -> Result<()> {
    use crate::menu_cloth::MODEL_CHANGED;
    if !receipt.carry_model && receipt.models.is_empty() {
        return Ok(());
    }
    let wanted = receipt.carry_model && keeps_model && crate::hero_clips::taken_switches().menu_cloth_model;
    let expected = carried_model(archive, model, &receipt.replacements, wanted, cancel).map_err(|_| cancel.cancelled_or(fail(MODEL_CHANGED)))?;
    match (expected, receipt.models.as_slice()) {
        (None, []) if wanted => Ok(()),
        (Some((entry, bytes)), [kept]) if entry == *kept && read_file(&safety::inside(game, &kept.target)?)? == bytes => Ok(()),
        _ => Err(fail(MODEL_CHANGED)),
    }
}
/// The game files a receipt carries a changed copy of whose game original is
/// no longer the one the build was made from (a game update): the hero's menu
/// graphs (`graphs`) and the hero's own model kept for its cloth (`models`),
/// by target. The originals [`verify_graphs`] and [`verify_models`] compare at
/// an install, read the same way; a target the game no longer has counts as
/// changed. Reads only; the build's own output is not compared.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangedOriginals {
    pub graphs: Vec<String>,
    pub models: Vec<String>,
}
pub fn changed_originals(archive: &Vpk, receipt: &AnimationReceipt) -> ChangedOriginals {
    let changed = |target: &str, original: &str| read(archive, target).map_or(true, |raw| sha(&raw) != original);
    ChangedOriginals {
        graphs: receipt.graphs.iter().filter(|g| changed(&g.target, &g.original_sha256)).map(|g| g.target.clone()).collect(),
        models: receipt.models.iter().filter(|m| changed(&m.target, &m.original_sha256)).map(|m| m.target.clone()).collect(),
    }
}
pub fn verify_compiled(
    archive: &Vpk,
    receipt: &AnimationReceipt,
    game: &Path,
    cancel: &CancellationToken,
) -> Result<Vec<ClipVerification>> {
    let mut results = vec![];
    let mut seen = BTreeSet::new();
    for item in &receipt.replacements {
        cancel.check()?;
        let target = safety::relative_asset(&item.target)?;
        if !seen.insert(casefold(&target)) {
            return Err(fail("Duplicate animation target."));
        }
        let original = read(archive, &target)?;
        if sha(&original) != item.original_sha256 {
            return Err(fail(
                "Original animation changed since staging; analyze replacements again.",
            ));
        }
        let raw = read_file(&safety::inside(game, &target)?)?;
        if item.status == "verified" && item.output_sha256.as_ref() != Some(&sha(&raw)) {
            return Err(fail("Staged animation changed after verification."));
        }
        // A taken animation played at its own length on a menu screen is
        // checked against the game's clip made as long as that animation; so
        // is a made one (the length its receipt entry records).
        let compared = match (&item.taken, &item.made) {
            (Some(kept), _) => crate::hero_clips::compared_clip(archive, kept, &original)?,
            (None, Some(kept)) => crate::made_clips::compared_clip(kept, &original)?,
            (None, None) => original,
        };
        results.push(validate_clip(&compared, &raw, cancel)?);
    }
    Ok(results)
}
