//! "Face follows the hero" (`face_follows_hero`, off unless the user asks for
//! it): the model's jaw, eye and upper eyelid bones drive the hero's own face
//! bones instead of following the head (`following.rs`), so the model's face
//! moves wherever the hero's own animations move the hero's face. The bones
//! are found by name under the head; `face_bones` holds the user's own choice
//! per part (an empty name leaves that part on the head). Off or absent,
//! nothing here runs and every answer is exactly as before.
use crate::algorithms::Bone;
use deadlock_project::PreparationOptions;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The preparation choice (a boolean; absent or false is off).
pub const SWITCH: &str = "face_follows_hero";
/// The user's own bone per part (`Part` keys; "" leaves the part out).
pub const CHOSEN: &str = "face_bones";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Part {
    #[serde(rename = "jaw")]
    Jaw,
    #[serde(rename = "eye_L")]
    EyeL,
    #[serde(rename = "eye_R")]
    EyeR,
    /// The upper eyelid.
    #[serde(rename = "lid_L")]
    LidL,
    #[serde(rename = "lid_R")]
    LidR,
}
impl Part {
    pub const ALL: [Part; 5] = [Part::Jaw, Part::EyeL, Part::EyeR, Part::LidL, Part::LidR];
    pub fn key(self) -> &'static str {
        match self {
            Part::Jaw => "jaw",
            Part::EyeL => "eye_L",
            Part::EyeR => "eye_R",
            Part::LidL => "lid_L",
            Part::LidR => "lid_R",
        }
    }
}

/// Why a part (or the whole face) does not follow the hero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    HeroHasNoFaceBones,
    ModelHasNoFaceBones,
    HeroHasNoBone,
    ModelHasNoBone,
    ChosenBoneMissing,
    LeftOut,
}
/// The English sentence of a reason (the page shows it translated).
pub fn sentence(reason: Reason) -> &'static str {
    match reason {
        Reason::HeroHasNoFaceBones => "This hero has no face bones of its own, so the face cannot move with the hero.",
        Reason::ModelHasNoFaceBones => "Your model has no jaw, eye or eyelid bones under its head, so its face cannot move with the hero.",
        Reason::HeroHasNoBone => "The hero has no bone for this part.",
        Reason::ModelHasNoBone => "No bone of your model was found for this part. Choose one if your model has it.",
        Reason::ChosenBoneMissing => "The bone chosen for this part is not in your model. Choose it again.",
        Reason::LeftOut => "Left out by your choice: this part follows the head.",
    }
}

/// One part: the model's bone, the hero's, and why it does not follow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FacePart {
    pub part: Part,
    pub model: Option<String>,
    pub hero: Option<String>,
    pub reason: Option<Reason>,
}
/// What the choice does for this model on this hero (absent while off).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaceReport {
    /// Why nothing follows at all, when nothing does.
    pub reason: Option<Reason>,
    pub parts: Vec<FacePart>,
}

/// Whether the choice is on.
pub fn on(options: &PreparationOptions) -> bool {
    options.values.get(SWITCH).and_then(|v| v.as_bool()) == Some(true)
}

fn words(name: &str) -> Vec<String> {
    let mut out = vec![];
    for piece in name.split(|c: char| !c.is_alphanumeric()) {
        let mut word = String::new();
        let mut last_lower = false;
        for c in piece.chars() {
            if c.is_uppercase() && last_lower && !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            last_lower = c.is_lowercase() || c.is_ascii_digit();
            word.extend(c.to_lowercase());
        }
        if !word.is_empty() {
            out.push(word);
        }
    }
    out
}

/// Which face part a bone of the user's model is, by its name.
pub fn model_part(name: &str) -> Option<Part> {
    let name = name.rsplit(':').next().unwrap_or(name);
    let lower = name.to_lowercase();
    let words = words(name);
    let has = |w: &[&str]| words.iter().any(|x| w.contains(&x.as_str()));
    if ["dummy", "shadow", "ctrl", "control", "target", "pupil", "iris", "highlight", "brow", "lash", "cheek", "眉", "睫", "両目", "脸", "頬"]
        .iter()
        .any(|w| lower.contains(w))
        || has(&["ik", "end", "tip", "nub", "both", "look"])
    {
        return None;
    }
    let left = name.starts_with('左') || has(&["l", "left", "lf"]);
    let right = name.starts_with('右') || has(&["r", "right", "rt"]);
    let side = |l: Part, r: Part| match (left, right) {
        (true, false) => Some(l),
        (false, true) => Some(r),
        _ => None,
    };
    if lower.contains("lid") || lower.contains('瞼') || lower.contains("まぶた") {
        let lower_lid = has(&["lower", "low", "bottom", "down", "dn"]) || lower.contains('下');
        return if lower_lid { None } else { side(Part::LidL, Part::LidR) };
    }
    if lower.contains("jaw") || lower.contains('顎') || lower.contains("あご") {
        return (!left && !right).then_some(Part::Jaw);
    }
    if has(&["eye", "eyeball"]) || lower.contains('目') || lower.contains("眼球") {
        return side(Part::EyeL, Part::EyeR);
    }
    None
}

/// The hero's own bones per part, the first the hero has is used (a hero
/// with both eye_L and eye_0_L moves eye_L and keeps eye_0_L still). The
/// worker keeps the same names (`HERO_FACE_BONES`, kept equal by a test).
pub const HERO_BONES: [(Part, &[&str]); 5] = [
    (Part::Jaw, &["jaw_0", "jaw"]),
    (Part::EyeL, &["eye_L", "eye_0_L"]),
    (Part::EyeR, &["eye_R", "eye_0_R"]),
    (Part::LidL, &["lid_upper_mid_pivot_L", "lid_upper_mid_L", "lid_upper_L"]),
    (Part::LidR, &["lid_upper_mid_pivot_R", "lid_upper_mid_R", "lid_upper_R"]),
];

/// The hero's own bone for a part.
pub fn hero_bone(target: &[Bone], part: Part) -> Option<String> {
    let names = HERO_BONES.iter().find(|(p, _)| *p == part).map(|(_, n)| *n)?;
    names.iter().find(|n| target.iter().any(|b| b.name == **n)).map(|n| n.to_string())
}

fn depth_below(bones: &BTreeMap<&str, &Bone>, top: &str, name: &str) -> Option<usize> {
    let mut at = bones.get(name)?.parent.as_deref();
    let mut steps = 1;
    while let Some(n) = at {
        if n == top {
            return Some(steps);
        }
        if steps > bones.len() {
            return None;
        }
        steps += 1;
        at = bones.get(n)?.parent.as_deref();
    }
    None
}
fn skin(bone: &Bone) -> f64 {
    let s = bone.details.get("skin");
    s.and_then(|s| s.get("weight_sum")).and_then(|v| v.as_f64()).or_else(|| s.and_then(|s| s.get("vertices")).and_then(|v| v.as_f64())).unwrap_or(0.)
}

/// The face plan while the choice is on (None while off): the report and the
/// model bones that drive a hero face bone.
pub fn plan(source: &[Bone], weighted: &[String], roles: &BTreeMap<String, String>, target: &[Bone], options: &PreparationOptions) -> Option<(FaceReport, BTreeMap<String, String>)> {
    if !on(options) {
        return None;
    }
    let by_name: BTreeMap<&str, &Bone> = source.iter().map(|b| (b.name.as_str(), b)).collect();
    let head = roles.get("head").cloned();
    let chosen: BTreeMap<String, String> = options.values.get(CHOSEN).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    // A bone carries skin itself or has skin below it.
    let carries = |name: &str| -> bool {
        weighted.iter().any(|w| w == name || depth_below(&by_name, name, w).is_some())
    };
    let mut parts = vec![];
    let mut map = BTreeMap::new();
    for part in Part::ALL {
        let hero = hero_bone(target, part);
        let (model, reason) = match chosen.get(part.key()) {
            Some(name) if name.is_empty() => (None, Some(Reason::LeftOut)),
            Some(name) if !by_name.contains_key(name.as_str()) => (None, Some(Reason::ChosenBoneMissing)),
            Some(name) => (Some(name.clone()), None),
            None => {
                let found = head.as_deref().and_then(|head| {
                    source
                        .iter()
                        .filter(|b| model_part(&b.name) == Some(part) && carries(&b.name))
                        .filter_map(|b| depth_below(&by_name, head, &b.name).map(|d| (d, b)))
                        .min_by(|a, b| a.0.cmp(&b.0).then(skin(b.1).total_cmp(&skin(a.1))).then(a.1.name.cmp(&b.1.name)))
                        .map(|(_, b)| b.name.clone())
                });
                let reason = found.is_none().then_some(Reason::ModelHasNoBone);
                (found, reason)
            }
        };
        let reason = reason.or(hero.is_none().then_some(Reason::HeroHasNoBone));
        if let (Some(m), Some(h), None) = (&model, &hero, reason) {
            map.insert(m.clone(), h.clone());
        }
        parts.push(FacePart { part, model, hero, reason });
    }
    let reason = if parts.iter().all(|p| p.hero.is_none()) {
        Some(Reason::HeroHasNoFaceBones)
    } else if parts.iter().all(|p| p.model.is_none() && p.reason == Some(Reason::ModelHasNoBone)) {
        Some(Reason::ModelHasNoFaceBones)
    } else {
        None
    };
    if reason.is_some() {
        map.clear();
    }
    Some((FaceReport { reason, parts }, map))
}
