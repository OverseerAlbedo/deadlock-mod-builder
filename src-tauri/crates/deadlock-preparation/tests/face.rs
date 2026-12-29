//! "Face follows the hero" (a preparation choice, off unless asked for): the
//! model's jaw and eye bones (and upper eyelids, where the hero has its own)
//! drive the hero's face bones instead of following the head, so the face
//! moves wherever the hero's own animations move it. Off, every suggestion is
//! exactly as before.
use deadlock_preparation::{
    algorithms::Bone,
    automap,
    face::{self, Part, Reason},
};
use deadlock_project::PreparationOptions;
use serde_json::{json, Value};

fn bone(name: &str, parent: Option<&str>, position: [f64; 3], skin: f64) -> Bone {
    let mut details = std::collections::BTreeMap::new();
    details.insert("deform".into(), json!(true));
    if skin > 0. {
        details.insert("skin".into(), json!({"weight_sum": skin, "vertices": skin}));
    }
    Bone { name: name.into(), parent: parent.map(str::to_string), position, details }
}

/// A small rig (metres; x forward, y left, z up) with a jaw, two eyes, upper
/// eyelids and lower teeth under the jaw.
fn model() -> (Vec<Bone>, Vec<String>) {
    let mut bones = vec![
        bone("Hips", None, [0., 0., 0.95], 900.),
        bone("Spine", Some("Hips"), [0., 0., 1.05], 800.),
        bone("Spine2", Some("Spine"), [0., 0., 1.25], 800.),
        bone("Neck", Some("Spine2"), [0., 0., 1.45], 300.),
        bone("Head", Some("Neck"), [0., 0., 1.55], 900.),
        bone("Jaw", Some("Head"), [0.02, 0., 1.56], 200.),
        bone("TeethLower", Some("Jaw"), [0.07, 0., 1.55], 40.),
        bone("LeftEye", Some("Head"), [0.07, 0.03, 1.62], 30.),
        bone("RightEye", Some("Head"), [0.07, -0.03, 1.62], 30.),
        bone("EyelidUpper_L", Some("Head"), [0.075, 0.03, 1.63], 20.),
        bone("EyelidUpper_R", Some("Head"), [0.075, -0.03, 1.63], 20.),
    ];
    for (side, s) in [("Left", 1.), ("Right", -1.)] {
        let n = |b: &str| format!("{side}{b}");
        bones.push(bone(&n("Shoulder"), Some("Spine2"), [0., s * 0.05, 1.40], 200.));
        bones.push(bone(&n("Arm"), Some(&n("Shoulder")), [0., s * 0.15, 1.40], 500.));
        bones.push(bone(&n("ForeArm"), Some(&n("Arm")), [0., s * 0.40, 1.40], 400.));
        bones.push(bone(&n("Hand"), Some(&n("ForeArm")), [0., s * 0.62, 1.40], 200.));
        bones.push(bone(&n("UpLeg"), Some("Hips"), [0., s * 0.09, 0.90], 700.));
        bones.push(bone(&n("Leg"), Some(&n("UpLeg")), [0., s * 0.09, 0.50], 600.));
        bones.push(bone(&n("Foot"), Some(&n("Leg")), [0., s * 0.09, 0.08], 300.));
    }
    let weighted = bones.iter().filter(|b| b.details.contains_key("skin")).map(|b| b.name.clone()).collect();
    (bones, weighted)
}

/// A hero skeleton (inches), with or without its own face bones.
fn hero(face: &[&str]) -> Vec<Bone> {
    let mut bones = vec![
        bone("root_motion", None, [0., 0., 0.], 0.),
        bone("pelvis", Some("root_motion"), [0., 0., 38.], 0.),
        bone("spine_0", Some("pelvis"), [0., 0., 41.], 0.),
        bone("spine_1", Some("spine_0"), [0., 0., 46.], 0.),
        bone("spine_2", Some("spine_1"), [0., 0., 51.], 0.),
        bone("neck_0", Some("spine_2"), [0., 0., 57.], 0.),
        bone("head", Some("neck_0"), [0., 0., 61.], 0.),
    ];
    for (side, s) in [("L", 1.), ("R", -1.)] {
        let n = |b: &str| format!("{b}_{side}");
        bones.push(bone(&n("clavicle"), Some("spine_2"), [0., s * 2., 55.], 0.));
        bones.push(bone(&n("arm_upper"), Some(&n("clavicle")), [0., s * 6., 55.], 0.));
        bones.push(bone(&n("arm_lower"), Some(&n("arm_upper")), [0., s * 16., 55.], 0.));
        bones.push(bone(&n("hand"), Some(&n("arm_lower")), [0., s * 25., 55.], 0.));
        bones.push(bone(&n("leg_upper"), Some("pelvis"), [0., s * 3.5, 36.], 0.));
        bones.push(bone(&n("leg_lower"), Some(&n("leg_upper")), [0., s * 3.5, 20.], 0.));
        bones.push(bone(&n("ankle"), Some(&n("leg_lower")), [0., s * 3.5, 3.], 0.));
    }
    for name in face {
        let s = if name.ends_with("_L") { 1. } else if name.ends_with("_R") { -1. } else { 0. };
        let place = if name.starts_with("jaw") { [1., 0., 61.5] } else { [2.8, s * 1.2, 64.] };
        bones.push(bone(name, Some("head"), place, 0.));
    }
    bones
}

fn options(value: Value) -> PreparationOptions {
    serde_json::from_value(value).unwrap()
}
const BILLY: &[&str] = &["jaw_0", "eye_0_L", "eye_0_R"];
const FULL: &[&str] = &["jaw", "eye_L", "eye_R", "lid_upper_L", "lid_upper_R", "lid_lower_L"];

#[test]
fn off_or_absent_every_suggestion_is_exactly_as_before() {
    let (source, weighted) = model();
    let target = hero(BILLY);
    let plain = automap::suggest(&source, &weighted, &target, &options(json!({"complete_mapping": true}))).unwrap();
    let off = automap::suggest(&source, &weighted, &target, &options(json!({"complete_mapping": true, "face_follows_hero": false}))).unwrap();
    assert_eq!(serde_json::to_string(&plain).unwrap(), serde_json::to_string(&off).unwrap());
    // As today: the jaw and eyes follow the head, and the answer has no face report.
    assert_eq!(plain.mapping["Jaw"], "head");
    assert_eq!(plain.mapping["LeftEye"], "head");
    assert!(serde_json::to_value(&plain).unwrap()["assistance"].get("face").is_none());
}

#[test]
fn on_the_jaw_and_eyes_drive_the_hero_s_and_what_hangs_below_goes_with_them() {
    let (source, weighted) = model();
    let target = hero(BILLY);
    let result = automap::suggest(&source, &weighted, &target, &options(json!({"complete_mapping": true, "face_follows_hero": true}))).unwrap();
    assert_eq!(result.mapping["Jaw"], "jaw_0");
    assert_eq!(result.mapping["LeftEye"], "eye_0_L");
    assert_eq!(result.mapping["RightEye"], "eye_0_R");
    assert_eq!(result.mapping["TeethLower"], "jaw_0", "the teeth go with the jaw");
    let assistance = result.assistance.as_ref().unwrap();
    assert_eq!(assistance.anchors.get("TeethLower").map(String::as_str), Some("Jaw"));
    assert!(!assistance.anchors.contains_key("Jaw") && !assistance.anchors.contains_key("LeftEye"));
    // Billy has no eyelid bones: the lids still follow the head.
    assert_eq!(result.mapping["EyelidUpper_L"], "head");
    let report = assistance.face.as_ref().unwrap();
    assert_eq!(report.reason, None);
    let jaw = report.parts.iter().find(|p| p.part == Part::Jaw).unwrap();
    assert_eq!((jaw.model.as_deref(), jaw.hero.as_deref(), jaw.reason), (Some("Jaw"), Some("jaw_0"), None));
    let lid = report.parts.iter().find(|p| p.part == Part::LidL).unwrap();
    assert_eq!((lid.model.as_deref(), lid.hero.as_deref(), lid.reason), (Some("EyelidUpper_L"), None, Some(Reason::HeroHasNoBone)));
    let entry = assistance.entries.iter().find(|e| e.source == "Jaw").unwrap();
    assert!(entry.automatic && entry.reason.contains("face"), "{}", entry.reason);
}

#[test]
fn a_saved_head_match_or_anchor_does_not_hold_the_face_back() {
    let (source, weighted) = model();
    let target = hero(BILLY);
    let saved = json!({"complete_mapping": true, "face_follows_hero": true,
        "mapping": {"Jaw": "head", "TeethLower": "head", "LeftEye": "head"},
        "mapping_anchors": {"Jaw": "Head", "TeethLower": "Head", "LeftEye": "Head"}});
    let result = automap::suggest(&source, &weighted, &target, &options(saved)).unwrap();
    assert_eq!(result.mapping["Jaw"], "jaw_0");
    assert_eq!(result.mapping["LeftEye"], "eye_0_L");
    assert_eq!(result.mapping["TeethLower"], "jaw_0");
    let anchors = &result.assistance.as_ref().unwrap().anchors;
    assert!(!anchors.contains_key("Jaw") && !anchors.contains_key("LeftEye"));
    assert_eq!(anchors.get("TeethLower").map(String::as_str), Some("Jaw"));
}

#[test]
fn the_user_s_choice_of_bone_wins_and_an_empty_choice_leaves_that_part_on_the_head() {
    let (source, weighted) = model();
    let target = hero(BILLY);
    let chosen = json!({"complete_mapping": true, "face_follows_hero": true, "face_bones": {"jaw": "TeethLower", "eye_R": ""}});
    let result = automap::suggest(&source, &weighted, &target, &options(chosen)).unwrap();
    assert_eq!(result.mapping["TeethLower"], "jaw_0");
    assert_eq!(result.mapping["Jaw"], "head", "the guessed jaw is not used");
    assert_eq!(result.mapping["RightEye"], "head", "switched off for this part");
    assert_eq!(result.mapping["LeftEye"], "eye_0_L");
    let report = result.assistance.unwrap().face.unwrap();
    let right = report.parts.iter().find(|p| p.part == Part::EyeR).unwrap();
    assert_eq!(right.reason, Some(Reason::LeftOut));
    // A chosen bone the model does not have is said, not guessed around.
    let missing = json!({"complete_mapping": true, "face_follows_hero": true, "face_bones": {"jaw": "NoSuchBone"}});
    let result = automap::suggest(&source, &weighted, &target, &options(missing)).unwrap();
    assert_eq!(result.mapping["Jaw"], "head");
    let report = result.assistance.unwrap().face.unwrap();
    assert_eq!(report.parts.iter().find(|p| p.part == Part::Jaw).unwrap().reason, Some(Reason::ChosenBoneMissing));
}

#[test]
fn a_hero_without_face_bones_or_a_model_without_them_is_refused_with_a_plain_reason() {
    let (source, weighted) = model();
    let plain = automap::suggest(&source, &weighted, &hero(&[]), &options(json!({"complete_mapping": true}))).unwrap();
    let result = automap::suggest(&source, &weighted, &hero(&[]), &options(json!({"complete_mapping": true, "face_follows_hero": true}))).unwrap();
    assert_eq!(result.mapping, plain.mapping, "nothing changes");
    let report = result.assistance.unwrap().face.unwrap();
    assert_eq!(report.reason, Some(Reason::HeroHasNoFaceBones));
    assert_eq!(face::sentence(Reason::HeroHasNoFaceBones), "This hero has no face bones of its own, so the face cannot move with the hero.");

    let faceless: Vec<Bone> = source.iter().filter(|b| !["Jaw", "TeethLower", "LeftEye", "RightEye", "EyelidUpper_L", "EyelidUpper_R"].contains(&b.name.as_str())).cloned().collect();
    let weighted: Vec<String> = weighted.into_iter().filter(|n| faceless.iter().any(|b| &b.name == n)).collect();
    let result = automap::suggest(&faceless, &weighted, &hero(BILLY), &options(json!({"complete_mapping": true, "face_follows_hero": true}))).unwrap();
    let report = result.assistance.unwrap().face.unwrap();
    assert_eq!(report.reason, Some(Reason::ModelHasNoFaceBones));
    assert!(!result.mapping.values().any(|t| t.starts_with("jaw") || t.starts_with("eye")));
}

#[test]
fn a_hero_with_its_own_eyelids_gets_the_model_s_upper_lids() {
    let (source, weighted) = model();
    let result = automap::suggest(&source, &weighted, &hero(FULL), &options(json!({"complete_mapping": true, "face_follows_hero": true}))).unwrap();
    assert_eq!(result.mapping["Jaw"], "jaw");
    assert_eq!(result.mapping["LeftEye"], "eye_L");
    assert_eq!(result.mapping["EyelidUpper_L"], "lid_upper_L");
    assert_eq!(result.mapping["EyelidUpper_R"], "lid_upper_R");
}

#[test]
fn model_face_bones_are_found_by_their_names_in_several_naming_styles() {
    use face::model_part;
    assert_eq!(model_part("Jaw"), Some(Part::Jaw));
    assert_eq!(model_part("mixamorig:LeftEye"), Some(Part::EyeL));
    assert_eq!(model_part("eye.R"), Some(Part::EyeR));
    assert_eq!(model_part("Eye_L"), Some(Part::EyeL));
    assert_eq!(model_part("J_Adj_R_FaceEye"), Some(Part::EyeR));
    assert_eq!(model_part("目.L"), Some(Part::EyeL));
    assert_eq!(model_part("右目"), Some(Part::EyeR));
    assert_eq!(model_part("顎"), Some(Part::Jaw));
    assert_eq!(model_part("EyelidUpper_L"), Some(Part::LidL));
    assert_eq!(model_part("upper_lid.R"), Some(Part::LidR));
    for other in ["両目", "_dummy_目.L", "_shadow_目.R", "faceLfPupilJoint", "Eyebrow_L", "eyelash_R", "EyelidLower_L", "JawEnd", "脸颊jawJoint", "Eye_IK_target_L", "Head", "Eye"] {
        assert_eq!(model_part(other), None, "{other}");
    }
}

#[test]
fn the_worker_knows_the_same_hero_face_bones() {
    let worker = include_str!("../resources/blender/worker.py");
    let names: Vec<String> = face::HERO_BONES.iter().flat_map(|(_, n)| n.iter().map(|n| format!("'{n}'"))).collect();
    assert!(worker.contains(&format!("
HERO_FACE_BONES=({})
", names.join(","))), "worker.py HERO_FACE_BONES differs from face::HERO_BONES");
    let retarget = include_str!("../resources/blender/retarget.py");
    assert!(retarget.contains("face_bones=None, character_size=1.):") && retarget.contains("if face_bones and geometry_anchor in face_bones"));
}

#[test]
fn the_page_knows_the_same_reasons_and_hero_face_bones() {
    let page = include_str!("../../../../src/preparation/faceInGame.ts");
    for (reason, key) in [
        (Reason::HeroHasNoFaceBones, "hero_has_no_face_bones"),
        (Reason::ModelHasNoFaceBones, "model_has_no_face_bones"),
        (Reason::HeroHasNoBone, "hero_has_no_bone"),
        (Reason::ModelHasNoBone, "model_has_no_bone"),
        (Reason::ChosenBoneMissing, "chosen_bone_missing"),
        (Reason::LeftOut, "left_out"),
    ] {
        assert_eq!(serde_json::to_value(reason).unwrap(), json!(key));
        assert!(page.contains(&format!("  {key}:m('{}'),", face::sentence(reason))), "{key}");
    }
    for (part, names) in face::HERO_BONES {
        let list: Vec<String> = names.iter().map(|n| format!("'{n}'")).collect();
        assert!(page.contains(&format!("  {}:[{}],", part.key(), list.join(","))), "{}", part.key());
    }
}
