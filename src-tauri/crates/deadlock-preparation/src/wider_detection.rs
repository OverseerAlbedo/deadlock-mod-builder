//! The wider moving-part detection for models without physics data (an FBX
//! or GLB file carries no rigid bodies, so its moving parts are found only by
//! name and shape). Behind a switch ([`SWITCH`]), on in this version: with it
//! off every detection, plan and prepared output is what it was without it.
//!
//! With it on, the three detectors (`secondary_bones.rs`, `secondary_bones.py`
//! and `src/preparation/secondary-bones.ts`) also find:
//! - unnamed pieces hanging from an arm or leg joint ([`LIMB_LINES`]), when
//!   they hang ([`LIMB_HANG_SHARE`]) and stand clear of the limb
//!   ([`LIMB_GAP`], [`LIMB_TIP_GAP`]; from a hand or foot also
//!   [`EXTREMITY_DEGREES`] off the limb's direction and no finger or toe by
//!   name, [`DIGIT_HINTS`], [`PINYIN_DIGIT_HINTS`], and the everyday words
//!   [`EVERYDAY_DIGIT_HINTS`], [`PINYIN_EVERYDAY_DIGIT_HINTS`] among fingers
//!   named the same way), so twist and helper bones, fingers and toes never
//!   count;
//! - unnamed pieces with short side pieces ([`SIDE_PIECE_BONES`],
//!   [`SIDE_PIECE_REACH`]) and several chains hanging from one shared joint;
//! - pieces named with the words [`HINTS`];
//! - breasts carried by a joint with several weighted bones, while bones named
//!   as collarbones ([`COLLARBONE_HINTS`]) and unnamed pairs above such a pair
//!   are never breasts.
//!
//! The switch and the numbers are mirrored in Python and TypeScript
//! (`WIDER_DETECTION` and the same names); `tests/wider_detection.rs` keeps
//! them equal. The worker is told the switch with every conversion
//! (`blender::Request::Prepare` `wider_detection`).

/// The switch of the app: the wider detection is on.
pub const SWITCH: bool = true;
#[cfg(feature = "wider-detection-test-switch")]
static TEST_SWITCH: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);
/// Another switch for an end-to-end test only (feature
/// `wider-detection-test-switch`, never enabled by the app's own build);
/// `None` puts the app's back.
#[cfg(feature = "wider-detection-test-switch")]
pub fn open_for_test(on: Option<bool>) {
    *TEST_SWITCH.lock().unwrap_or_else(|e| e.into_inner()) = on;
}
/// The switch in force: [`SWITCH`] (or a test's own, see `open_for_test`).
pub fn switched_on() -> bool {
    #[cfg(feature = "wider-detection-test-switch")]
    if let Some(test) = *TEST_SWITCH.lock().unwrap_or_else(|e| e.into_inner()) {
        return test;
    }
    SWITCH
}

/// Drape fans (`secondary_bones::drape_fans`), a switch of its own, on in this
/// version: a drape skinned to several single joints hung side by side under a
/// helper joint of an arm or leg (each joint a branch of one weighted bone, so
/// no moving part) is kept as one chain of those joints under the helper's other
/// weighted child above them, the joint that heads the drape. With it off every
/// detection, plan and prepared output is what it was. It changes a model only
/// where that other child is a kept moving part (on a model without physics
/// data, found only by the wider detection's words, [`SWITCH`]). The same values
/// are in Python and TypeScript (`DRAPE_FANS` and the same names), kept equal by
/// `tests/wider_detection.rs`; the worker is told the switch with every
/// conversion (`blender::Request::Prepare` `drape_fans`, written only when on).
pub const DRAPE_FANS: bool = true;
/// A fan has at least this many joints...
pub const FAN_JOINTS: usize = 3;
/// ...spanning at least this many torso lengths from the first head to the last...
pub const FAN_SPAN: f64 = 0.25;
/// ...every head within this share of that span from the line through them...
pub const FAN_LINE: f64 = 0.15;
/// ...and the last head at least this many limb lengths from the limb's line,
/// so twist joints along the limb are never a fan.
pub const FAN_OFF_LIMB: f64 = 0.5;

/// Words that name a moving part, anywhere in a bone's name.
pub const HINTS: [&str; 2] = ["coat", "sleeve"];
/// Words that name a collarbone: ASCII words as whole name parts (or anywhere
/// from six letters on), the others anywhere.
pub const COLLARBONE_HINTS: [&str; 6] = ["clavicle", "clav", "collarbone", "collar", "鎖骨", "锁骨"];
/// A short side piece has at most this many bones...
pub const SIDE_PIECE_BONES: usize = 3;
/// ...all within this many torso lengths of the bone it hangs from.
pub const SIDE_PIECE_REACH: f64 = 0.2;
/// A piece on a limb ends below its root by at least this share of its length.
pub const LIMB_HANG_SHARE: f64 = 0.4;
/// Every bone of its line after the root lies at least this many limb lengths
/// from the limb's line...
pub const LIMB_GAP: f64 = 0.1;
/// ...and its end at least this many.
pub const LIMB_TIP_GAP: f64 = 0.25;
/// A piece on a hand or foot leaves the limb's direction by at least this many degrees.
pub const EXTREMITY_DEGREES: f64 = 30.;
/// A piece on a hand or foot is no finger or toe (a thumb leaves the hand's
/// direction too). The rule reads names by their own parts: any character
/// other than an ASCII letter or digit separates them, as does camel case;
/// ASCII words count as whole name parts or, from five letters on, anywhere.
/// Words that always name a finger or toe (the others anywhere in the name):
pub const DIGIT_HINTS: [&str; 8] = ["thumb", "finger", "pinky", "pinkie", "toe", "toes", "指", "趾"];
/// Pinyin names of a finger or toe, ending name parts joined in a row
/// (MuZhi, Shi_Zhi, Wumingzhi, Jt_XiaoMuZhi, damuzhi).
pub const PINYIN_DIGIT_HINTS: [&str; 7] = ["muzhi", "shizhi", "zhongzhi", "wumingzhi", "xiaozhi", "shouzhi", "jiaozhi"];
/// Everyday words that also name fingers (a ring on a chain, a tie's middle
/// bone): they name one only when another bone below the same hand or foot,
/// off the piece's main line, carries a finger word of [`FINGER_NAME_HINTS`]
/// that the line does not carry (the hand's fingers are named that way), and
/// the line has no name of its own beside them (`own_piece_name`: a Ring_Chain
/// on a hand that has its ring finger, or beside a Middle_Tie on a hand
/// without fingers).
pub const EVERYDAY_DIGIT_HINTS: [&str; 5] = ["index", "middle", "mid", "ring", "little"];
/// The finger names of the schemes that name fingers by words.
pub const FINGER_NAME_HINTS: [&str; 8] = ["thumb", "index", "middle", "mid", "ring", "pinky", "pinkie", "little"];
/// The pinyin word for finger, toe and branch, ending a name part (ShuZhi):
/// it names a finger only when another bone below the same hand or foot,
/// outside the piece, has a name part ending in it too.
pub const PINYIN_EVERYDAY_DIGIT_HINTS: [&str; 1] = ["zhi"];
/// The limb roles a piece may hang from, each with the two role joints whose
/// line is that limb (a hand continues the forearm, a foot the shin).
pub const LIMB_LINES: [(&str, &str, &str); 12] = [
    ("upperarm_L", "upperarm_L", "forearm_L"), ("forearm_L", "forearm_L", "hand_L"), ("hand_L", "forearm_L", "hand_L"),
    ("thigh_L", "thigh_L", "shin_L"), ("shin_L", "shin_L", "foot_L"), ("foot_L", "shin_L", "foot_L"),
    ("upperarm_R", "upperarm_R", "forearm_R"), ("forearm_R", "forearm_R", "hand_R"), ("hand_R", "forearm_R", "hand_R"),
    ("thigh_R", "thigh_R", "shin_R"), ("shin_R", "shin_R", "foot_R"), ("foot_R", "shin_R", "foot_R"),
];
