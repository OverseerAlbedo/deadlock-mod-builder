//! A clip made from an animation: the optional `made` object of an animation
//! row (`customization.animations`). The row's `source` is the animation file
//! (a Blender, FBX or glTF file);
//! this object says which action and how it fills the game's clip. Absent
//! unless set, so every other row saves exactly as before; refused on every
//! other kind of row and with unknown keys.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};

/// The longest action name kept (characters).
pub const MAX_ACTION_CHARS: usize = 256;
/// The latest start of the part that plays (seconds).
pub const MAX_PART_START: f64 = 3600.0;
/// The longest loop blend (seconds).
pub const MAX_LOOP_BLEND: f64 = 10.0;
/// The files a clip is made from (lower case, without the dot): Blender, FBX
/// and glTF (each FBX take or glTF animation is one action).
pub const SOURCE_SUFFIXES: [&str; 4] = ["blend", "fbx", "glb", "gltf"];
/// The refusal of `made` on another kind of row (then "<kind> rows cannot.").
pub const ONLY_ANIMATIONS: &str = "Only animations can be made from an animation;";
/// The refusal of a made clip whose file is not one of `SOURCE_SUFFIXES`.
pub const NEEDS_ANIMATION_FILE: &str = "A clip made from an animation needs a Blender, FBX or glTF file (.blend, .fbx, .glb or .gltf) as its source.";

/// Whether `source` is a file a clip can be made from.
pub fn is_animation_file(source: &str) -> bool {
    let lower = source.trim().to_lowercase();
    lower.rsplit_once('.').is_some_and(|(stem, suffix)| !stem.is_empty() && SOURCE_SUFFIXES.contains(&suffix))
}

/// How the pose is carried over.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipMode {
    /// Arms, legs and head point the way they do in Blender.
    #[default]
    AsItLooks,
    /// The change from the rig's own rest pose, added to the hero's.
    FromRest,
}
impl ClipMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::AsItLooks => "as_it_looks",
            Self::FromRest => "from_rest",
        }
    }
}
/// Which bones follow the animation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipBones {
    /// Every matched bone.
    #[default]
    All,
    /// Only the bones the action has keys for.
    Keyed,
}
/// A blink keyed into the made clip on the hero's own upper eyelid bones
/// (`deadlock_preparation::face::HERO_BONES`), off unless set. The game's
/// own animations never blink; only the clips the app makes can.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blink {
    /// Seconds from one blink to the next.
    #[serde(default = "blink_every")]
    pub every_seconds: f64,
    /// Seconds the eyes stay fully closed.
    #[serde(default = "blink_closed")]
    pub closed_seconds: f64,
    /// How far the upper lids turn down to close (degrees).
    #[serde(default = "blink_degrees")]
    pub closed_degrees: f64,
}
fn blink_every() -> f64 {
    4.0
}
fn blink_closed() -> f64 {
    0.12
}
fn blink_degrees() -> f64 {
    30.0
}
impl Default for Blink {
    fn default() -> Self {
        Self { every_seconds: blink_every(), closed_seconds: blink_closed(), closed_degrees: blink_degrees() }
    }
}
/// The blink's limits: every 1 to 30 seconds, closed 0.03 to 1 second, 5 to 60 degrees.
pub const BLINK_EVERY: (f64, f64) = (1.0, 30.0);
pub const BLINK_CLOSED: (f64, f64) = (0.03, 1.0);
pub const BLINK_DEGREES: (f64, f64) = (5.0, 60.0);
/// How far the lids close when the blink is made from the model's shape key
/// and no angle is saved: the hero's lid turns about its own pivot, below the
/// model's lid, so it needs the largest angle to close (`made_lids.py`).
pub const SHAPE_BLINK_DEGREES: f64 = 60.0;

fn yes() -> bool {
    true
}
fn is_true(v: &bool) -> bool {
    *v
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MadeClip {
    /// The action's name in the file (an FBX take, a glTF animation).
    pub action: String,
    #[serde(default)]
    pub mode: ClipMode,
    /// None: the whole action stretched to the clip's length. A number: the
    /// part of the action from this second, at its own speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_start_seconds: Option<f64>,
    /// The last seconds of the clip ease into its first frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_blend_seconds: Option<f64>,
    /// The straight-line travel across the floor is removed (on by default).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub in_place: bool,
    #[serde(default)]
    pub bones: ClipBones,
    /// How the clip plays on a menu screen (as `TakenClip::way`): the whole
    /// action at its own speed and length in a loop or once (then its last
    /// pose stays), or one moment held. Absent: it fills the game's clip as
    /// the other choices say, at the game's length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<crate::taken_clip::TakenWay>,
    /// With `way` hold only: the second of the action held (absent is 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_seconds: Option<f64>,
    /// A blink on the hero's eyelids (absent: none, the clip as before).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blink: Option<Blink>,
    /// On a held menu pose: what stands where the hero's own pose has it,
    /// the head (absent) or the lowest foot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pose_height: Option<PoseHeight>,
    /// On a held menu pose: inches it is then moved up (negative: down),
    /// at most `MAX_HEIGHT_OFFSET` either way (absent: 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_offset_inches: Option<f64>,
    /// The hero's jaw at its reference pose (the closed mouth) where the
    /// game's clip holds it elsewhere and the action leaves it to that clip.
    /// Set by the build when the face follows the hero; never saved with a row.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub jaw_at_rest: bool,
}
/// What of a held menu pose stands where the hero's own pose has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PoseHeight {
    /// The lowest foot point on the hero's own lowest foot point.
    Feet,
    /// The head at the hero's own head height.
    Head,
}
/// The most a held menu pose is moved higher or lower (inches).
pub const MAX_HEIGHT_OFFSET: f64 = 48.0;
/// The refusal of a `way` that does not fit the row's other choices.
pub const BAD_WAY: &str = "How a clip made from an animation plays on a menu screen does not fit its other choices: playing once or in a loop plays the whole animation at its own speed, only a loop eases into its start, and only holding one moment has a moment, within the animation. Choose again how it plays where the clip is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.";
fn error(text: impl Into<String>) -> Error {
    Error::Validation(text.into())
}
impl MadeClip {
    pub fn new(action: impl Into<String>) -> Self {
        Self { action: action.into(), mode: ClipMode::AsItLooks, part_start_seconds: None, loop_blend_seconds: None, in_place: true, bones: ClipBones::All, way: None, hold_seconds: None, blink: None, pose_height: None, height_offset_inches: None, jaw_at_rest: false }
    }
    /// The second held, for `way` hold only.
    pub fn held_at(&self) -> Option<f64> {
        (self.way == Some(crate::taken_clip::TakenWay::Hold)).then(|| self.hold_seconds.unwrap_or(0.))
    }
    /// The saved format's limits.
    pub fn validate(&self) -> Result<()> {
        if self.action.trim().is_empty() || self.action.chars().count() > MAX_ACTION_CHARS || self.action.contains('\0') {
            return Err(error(format!("Choose the animation (action) the clip is made from: a name of 1 to {MAX_ACTION_CHARS} characters.")));
        }
        if let Some(offset) = self.height_offset_inches {
            if !offset.is_finite() || offset.abs() > MAX_HEIGHT_OFFSET {
                return Err(error(format!("Your pose can be moved at most {MAX_HEIGHT_OFFSET} in higher or lower.")));
            }
        }
        if let Some(start) = self.part_start_seconds {
            if !start.is_finite() || !(0. ..=MAX_PART_START).contains(&start) {
                return Err(error(format!("The part that plays must start from 0 to {MAX_PART_START} seconds into the animation.")));
            }
        }
        if let Some(blend) = self.loop_blend_seconds {
            if !blend.is_finite() || blend <= 0. || blend > MAX_LOOP_BLEND {
                return Err(error(format!("The loop blend must be longer than 0 and at most {MAX_LOOP_BLEND} seconds.")));
            }
        }
        use crate::taken_clip::TakenWay;
        let fits = match self.way {
            None => self.hold_seconds.is_none(),
            Some(way) => {
                self.part_start_seconds.is_none()
                    && (way == TakenWay::Loop || self.loop_blend_seconds.is_none())
                    && (way == TakenWay::Hold || self.hold_seconds.is_none())
                    && self.hold_seconds.is_none_or(|at| at.is_finite() && (0. ..=MAX_PART_START).contains(&at))
            }
        };
        if !fits {
            return Err(error(BAD_WAY));
        }
        if let Some(blink) = self.blink {
            let inside = |v: f64, (low, high): (f64, f64)| v.is_finite() && (low..=high).contains(&v);
            if !inside(blink.every_seconds, BLINK_EVERY) || !inside(blink.closed_seconds, BLINK_CLOSED) || !inside(blink.closed_degrees, BLINK_DEGREES) {
                return Err(error(format!(
                    "The blink must come every {} to {} seconds, stay closed {} to {} seconds and close the lids {} to {} degrees.",
                    BLINK_EVERY.0, BLINK_EVERY.1, BLINK_CLOSED.0, BLINK_CLOSED.1, BLINK_DEGREES.0, BLINK_DEGREES.1
                )));
            }
            if blink.closed_seconds >= blink.every_seconds {
                return Err(error("The blink must stay closed for less time than it takes to come again."));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_written_only_when_they_differ() {
        let made: MadeClip = serde_json::from_value(serde_json::json!({"action": "Wave"})).unwrap();
        assert_eq!(made, MadeClip::new("Wave"));
        assert_eq!(serde_json::to_value(&made).unwrap(), serde_json::json!({"action": "Wave", "mode": "as_it_looks", "bones": "all"}));
        let full = serde_json::json!({"action": "Wave", "mode": "from_rest", "part_start_seconds": 0.5, "loop_blend_seconds": 0.25, "in_place": false, "bones": "keyed"});
        let made: MadeClip = serde_json::from_value(full.clone()).unwrap();
        assert_eq!(serde_json::to_value(&made).unwrap(), full);
        made.validate().unwrap();
    }

    #[test]
    fn a_blink_is_absent_unless_set_and_kept_within_its_limits() {
        let made: MadeClip = serde_json::from_value(serde_json::json!({"action": "Idle"})).unwrap();
        assert_eq!(made.blink, None);
        assert!(serde_json::to_value(&made).unwrap().get("blink").is_none(), "absent, the row saves as before");
        let made: MadeClip = serde_json::from_value(serde_json::json!({"action": "Idle", "blink": {}})).unwrap();
        assert_eq!(made.blink, Some(Blink { every_seconds: 4.0, closed_seconds: 0.12, closed_degrees: 30.0 }));
        made.validate().unwrap();
        for bad in [
            serde_json::json!({"every_seconds": 0.5}),
            serde_json::json!({"every_seconds": 31.0}),
            serde_json::json!({"closed_seconds": 0.0}),
            serde_json::json!({"closed_seconds": 1.5}),
            serde_json::json!({"closed_degrees": 2.0}),
            serde_json::json!({"closed_degrees": 61.0}),
            serde_json::json!({"every_seconds": 1.0, "closed_seconds": 1.0}),
        ] {
            let made: MadeClip = serde_json::from_value(serde_json::json!({"action": "Idle", "blink": bad})).unwrap();
            assert!(made.validate().is_err(), "{bad}");
        }
        assert!(serde_json::from_value::<MadeClip>(serde_json::json!({"action": "Idle", "blink": {"often": 2}})).is_err());
    }

    #[test]
    fn limits_and_unknown_keys_are_refused() {
        assert!(serde_json::from_value::<MadeClip>(serde_json::json!({"action": "Wave", "speed": 2})).is_err());
        assert!(serde_json::from_value::<MadeClip>(serde_json::json!({"action": "Wave", "mode": "other"})).is_err());
        for bad in [
            serde_json::json!({"action": ""}),
            serde_json::json!({"action": "x".repeat(257)}),
            serde_json::json!({"action": "Wave", "part_start_seconds": -0.1}),
            serde_json::json!({"action": "Wave", "part_start_seconds": 3600.5}),
            serde_json::json!({"action": "Wave", "loop_blend_seconds": 0.0}),
            serde_json::json!({"action": "Wave", "loop_blend_seconds": 10.5}),
        ] {
            assert!(serde_json::from_value::<MadeClip>(bad.clone()).unwrap().validate().is_err(), "{bad}");
        }
        for good in [serde_json::json!({"action": "x".repeat(256), "part_start_seconds": 3600.0, "loop_blend_seconds": 10.0})] {
            serde_json::from_value::<MadeClip>(good).unwrap().validate().unwrap();
        }
    }

    #[test]
    fn the_height_of_a_menu_pose_is_absent_unless_set_and_within_its_limit() {
        assert!(!serde_json::to_string(&MadeClip::new("Wave")).unwrap().contains("height"));
        let good = serde_json::json!({"action": "Wave", "mode": "as_it_looks", "bones": "all", "pose_height": "feet", "height_offset_inches": -12.5});
        let made: MadeClip = serde_json::from_value(good.clone()).unwrap();
        made.validate().unwrap();
        assert_eq!((made.pose_height, made.height_offset_inches), (Some(PoseHeight::Feet), Some(-12.5)));
        assert_eq!(serde_json::to_value(&made).unwrap(), good);
        assert!(serde_json::from_value::<MadeClip>(serde_json::json!({"action": "Wave", "pose_height": "knees"})).is_err());
        for at in [MAX_HEIGHT_OFFSET + 0.5, -MAX_HEIGHT_OFFSET - 0.5, f64::NAN] {
            let error = MadeClip { height_offset_inches: Some(at), ..MadeClip::new("Wave") }.validate().unwrap_err().to_string();
            assert!(error.contains("higher or lower"), "{error}");
        }
        serde_json::from_value::<MadeClip>(serde_json::json!({"action": "Wave", "pose_height": "head", "height_offset_inches": MAX_HEIGHT_OFFSET})).unwrap().validate().unwrap();
    }

    #[test]
    fn a_way_on_a_menu_screen_is_absent_unless_set_and_fits_the_other_choices() {
        assert!(!serde_json::to_string(&MadeClip::new("Wave")).unwrap().contains("way"));
        for good in [
            serde_json::json!({"action": "Wave", "mode": "as_it_looks", "bones": "all", "way": "once"}),
            serde_json::json!({"action": "Wave", "mode": "as_it_looks", "bones": "all", "way": "loop", "loop_blend_seconds": 0.25}),
            serde_json::json!({"action": "Wave", "mode": "as_it_looks", "bones": "all", "way": "hold", "hold_seconds": 0.5}),
        ] {
            let made: MadeClip = serde_json::from_value(good.clone()).unwrap();
            made.validate().unwrap();
            assert_eq!(serde_json::to_value(&made).unwrap(), good);
        }
        assert_eq!(serde_json::from_value::<MadeClip>(serde_json::json!({"action": "Wave", "way": "hold", "hold_seconds": 0.5})).unwrap().held_at(), Some(0.5));
        assert_eq!(serde_json::from_value::<MadeClip>(serde_json::json!({"action": "Wave", "way": "hold"})).unwrap().held_at(), Some(0.), "hold without a moment: the first");
        assert!(serde_json::from_value::<MadeClip>(serde_json::json!({"action": "Wave", "way": "sometimes"})).is_err());
        for bad in [
            serde_json::json!({"action": "Wave", "hold_seconds": 0.5}),
            serde_json::json!({"action": "Wave", "way": "once", "hold_seconds": 0.5}),
            serde_json::json!({"action": "Wave", "way": "once", "part_start_seconds": 0.5}),
            serde_json::json!({"action": "Wave", "way": "hold", "part_start_seconds": 0.5}),
            serde_json::json!({"action": "Wave", "way": "once", "loop_blend_seconds": 0.25}),
            serde_json::json!({"action": "Wave", "way": "hold", "hold_seconds": -0.1}),
            serde_json::json!({"action": "Wave", "way": "hold", "hold_seconds": 3600.5}),
        ] {
            let error = serde_json::from_value::<MadeClip>(bad.clone()).unwrap().validate().unwrap_err().to_string();
            assert!(error.contains(BAD_WAY), "{bad}: {error}");
        }
    }
}
