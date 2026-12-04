//! Per hero, whether the hero's own jaw, eyes and eyelids move in its clips
//! and how far: facts measured from the game (`hero_face_motion.json`, made
//! by the ignored test in `tests/face_motion.rs`), for the page to say what a
//! model's face will do on that hero. Nothing here is assumed per hero.
use crate::{fail, Result};
use serde::{Deserialize, Serialize};

/// How the numbers were measured (the data file says the same).
pub const MEASURE: &str = "Per clip of the hero, the widest turn of one of the part's bones between two of its frames, in degrees. Layered (additive), model-space and one-frame clips are left out. A part moves in a clip from 1 degree; typical is the middle value of the clips that move it. The bones are the ones the model's face drives (deadlock_preparation::face::hero_bone).";
/// A part moves in a clip from this turn (degrees).
pub const MOVES_FROM_DEGREES: f64 = 1.0;

/// One face part of a hero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// The hero's bones of this part.
    pub bones: Vec<String>,
    /// How many of the hero's clips move it (`MOVES_FROM_DEGREES` or more).
    pub clips: usize,
    /// The middle value of the clips that move it (degrees, one decimal; 0
    /// when none does).
    pub typical_degrees: f64,
    /// The widest turn in any clip (degrees, one decimal).
    pub widest_degrees: f64,
    /// The clip with that turn (empty when no clip moves it).
    pub widest_clip: String,
}
impl Part {
    /// Whether some clip of the hero moves this part.
    pub fn moves(&self) -> bool {
        self.clips > 0
    }
}

/// One hero's face facts. A part the hero has no bones for is absent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaceMotion {
    pub hero: String,
    pub model: String,
    /// How many clips of the hero were looked at.
    pub clips: usize,
    #[serde(default)]
    pub jaw: Option<Part>,
    #[serde(default)]
    pub eyes: Option<Part>,
    #[serde(default)]
    pub lids: Option<Part>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facts {
    pub measure: String,
    pub heroes: Vec<FaceMotion>,
}

/// The measured facts of every roster hero.
pub fn facts() -> Result<Facts> {
    serde_json::from_str(include_str!("../../../../resources/catalog/hero_face_motion.json")).map_err(fail)
}

/// One hero's facts, by its roster name or its model path (any case, with or
/// without `_c`).
pub fn hero(name_or_model: &str) -> Option<FaceMotion> {
    let key = deadlock_core::text::casefold(name_or_model.trim());
    let key = key.strip_suffix("_c").unwrap_or(&key).to_owned();
    facts().ok()?.heroes.into_iter().find(|h| deadlock_core::text::casefold(&h.hero) == key || deadlock_core::text::casefold(&h.model) == key)
}

/// The hero bones the model's face drives, per part ("jaw", "eyes", "lids"),
/// in a skeleton with these bone names.
pub fn route_bones(names: &[String]) -> Vec<(&'static str, Vec<String>)> {
    use deadlock_preparation::face::{hero_bone, Part};
    let bones: Vec<deadlock_preparation::algorithms::Bone> = names
        .iter()
        .map(|n| deadlock_preparation::algorithms::Bone { name: n.clone(), parent: None, position: [0.; 3], details: Default::default() })
        .collect();
    [("jaw", vec![Part::Jaw]), ("eyes", vec![Part::EyeL, Part::EyeR]), ("lids", vec![Part::LidL, Part::LidR])]
        .into_iter()
        .map(|(kind, parts)| (kind, parts.into_iter().filter_map(|p| hero_bone(&bones, p)).collect::<Vec<_>>()))
        .filter(|(_, bones)| !bones.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_route_bones_are_the_ones_the_face_drives() {
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let found = route_bones(&names(&["head", "jaw_0", "eye_0_L", "eye_0_R", "teapot_lid_0", "rack_slider"]));
        assert_eq!(found, vec![("jaw", names(&["jaw_0"])), ("eyes", names(&["eye_0_L", "eye_0_R"]))]);
        let found = route_bones(&names(&["jaw", "eye_0_L", "eye_L", "eye_0_R", "eye_R", "lid_upper_mid_pivot_L", "lid_upper_mid_L", "lid_upper_mid_pivot_R"]));
        assert_eq!(found, vec![("jaw", names(&["jaw"])), ("eyes", names(&["eye_L", "eye_R"])), ("lids", names(&["lid_upper_mid_pivot_L", "lid_upper_mid_pivot_R"]))]);
        assert!(route_bones(&names(&["head", "pelvis"])).is_empty());
    }
}
