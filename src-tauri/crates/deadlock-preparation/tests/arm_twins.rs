//! A rig whose arm skin sits on twins of the arm bones: bones that start where
//! the upper arm and the forearm start but hang beside them from the shoulder.
use deadlock_preparation::{algorithms::{self, Bone}, automap, leg_chains, page_names};
use deadlock_project::PreparationOptions;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn rig() -> (Vec<Bone>, Vec<String>, Vec<Bone>) {
    let v: Value = serde_json::from_str(include_str!("fixtures/parallel-leg-rig.json")).unwrap();
    (serde_json::from_value(v["source"].clone()).unwrap(),
     serde_json::from_value(v["weighted"].clone()).unwrap(),
     serde_json::from_value(v["target"].clone()).unwrap())
}
fn position(bones: &[Bone], name: &str) -> [f64; 3] { bones.iter().find(|b| b.name == name).unwrap().position }
fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
/// A made-up weighted bone at `at` under `parent`, its skin centred at `skin`.
fn bone(name: &str, parent: &str, at: [f64; 3], skin: [f64; 3]) -> Bone {
    serde_json::from_value(json!({"name": name, "parent": parent, "position": at, "deform": true,
        "skin": {"vertices": 500, "weight_sum": 400.0, "centroid": skin}})).unwrap()
}
/// The rig with twins of both arm bones on each side: `part_a` beside the upper
/// arm (hanging from the bone above it), `part_b` below `part_a` beside the
/// forearm. Their names say nothing. The arm bones' own skin moved to them.
fn with_twins() -> (Vec<Bone>, Vec<String>, Vec<Bone>) {
    let (mut source, mut weighted, target) = rig();
    for bone in source.iter_mut().filter(|b| ["腕.L", "腕.R", "ひじ.L", "ひじ.R"].contains(&b.name.as_str())) {
        bone.details.remove("skin");
    }
    weighted.retain(|n| !["腕.L", "腕.R", "ひじ.L", "ひじ.R"].contains(&n.as_str()));
    for side in ["L", "R"] {
        let (upper, lower, hand) = (format!("腕.{side}"), format!("ひじ.{side}"), format!("手首.{side}"));
        let (u, l, h) = (position(&source, &upper), position(&source, &lower), position(&source, &hand));
        let above = source.iter().find(|b| b.name == upper).unwrap().parent.clone().unwrap();
        source.push(bone(&format!("part_a.{side}"), &above, u, lerp(u, l, 0.45)));
        source.push(bone(&format!("part_b.{side}"), &format!("part_a.{side}"), l, lerp(l, h, 0.7)));
        weighted.extend([format!("part_a.{side}"), format!("part_b.{side}")]);
    }
    (source, weighted, target)
}
fn options(value: Value) -> PreparationOptions { serde_json::from_value(value).unwrap() }

#[test]
fn twins_of_the_arm_bones_take_the_arm_bones_hero_bones() {
    let (source, weighted, target) = with_twins();
    let result = automap::suggest(&source, &weighted, &target, &options(json!({"complete_mapping": true}))).unwrap();
    let anchors = &result.assistance.as_ref().unwrap().anchors;
    for side in ["L", "R"] {
        assert_eq!(result.mapping[&format!("part_a.{side}")], result.mapping[&format!("腕.{side}")]);
        assert_eq!(result.mapping[&format!("part_b.{side}")], result.mapping[&format!("ひじ.{side}")]);
        assert_eq!(result.mapping[&format!("part_a.{side}")], format!("arm_upper_{side}"));
        assert_eq!(result.mapping[&format!("part_b.{side}")], format!("arm_lower_{side}"));
        for part in ["part_a", "part_b"] { assert!(!anchors.contains_key(&format!("{part}.{side}")), "{part}.{side} follows {anchors:?}"); }
        // Each twin's row names its arm bone, so the page can say whether it is on that bone's hero bone.
        let entries = &result.assistance.as_ref().unwrap().entries;
        let twin = |name: String| entries.iter().find(|e| e.source == name).and_then(|e| e.twin.clone());
        assert_eq!(twin(format!("part_a.{side}")), Some(format!("腕.{side}")));
        assert_eq!(twin(format!("part_b.{side}")), Some(format!("ひじ.{side}")));
        assert_eq!(twin(format!("腕.{side}")), None);
    }
    // The suggestion passes its own review.
    let accepted = options(json!({"mapping": result.mapping, "mapping_anchors": anchors, "source_roles": result.source.as_ref().unwrap().roles,
        "target_roles": result.target.roles, "complete_mapping": true, "follow_motion_reviewed": true, "reviewed": true}));
    let issues = algorithms::review_issues(&target, &source, &weighted, "rigged_humanoid", "rigged_humanoid", &accepted);
    assert!(!issues.iter().any(|i| i.kind.as_deref() == Some(leg_chains::ARM_TWINS_KIND)), "{issues:?}");
}

#[test]
fn a_saved_project_with_the_twins_on_the_shoulder_is_one_issue_and_a_refresh_repairs_it() {
    let (source, weighted, target) = with_twins();
    let first = automap::suggest(&source, &weighted, &target, &options(json!({"complete_mapping": true}))).unwrap();
    let roles = first.source.clone().unwrap().roles;
    let mut mapping = first.mapping.clone();
    let mut anchors = first.assistance.clone().unwrap().anchors;
    // As an earlier suggestion saved them: following the shoulder above them.
    for side in ["L", "R"] {
        let shoulder = format!("肩.{side}");
        for part in ["part_a", "part_b"] {
            mapping.insert(format!("{part}.{side}"), mapping[&shoulder].clone());
            anchors.insert(format!("{part}.{side}"), shoulder.clone());
        }
    }
    let saved = options(json!({"mapping": mapping, "mapping_anchors": anchors, "source_roles": roles, "target_roles": first.target.roles,
        "complete_mapping": true, "follow_motion_reviewed": true, "reviewed": true}));
    let issues = algorithms::review_issues(&target, &source, &weighted, "rigged_humanoid", "rigged_humanoid", &saved);
    let twins: Vec<_> = issues.iter().filter(|i| i.kind.as_deref() == Some(leg_chains::ARM_TWINS_KIND)).collect();
    assert_eq!(twins.len(), 1, "{issues:?}");
    assert_eq!(twins[0].tab, "mapping");
    assert_eq!(twins[0].bones.len(), 4);
    assert!(twins[0].message.contains("carry the skin of the arms") && twins[0].message.contains("part_a.L → clavicle_L"), "{}", twins[0].message);
    assert!(twins[0].message.contains(page_names::REFRESH_MATCHES) && twins[0].message.contains(page_names::JOINT_MATCHES_TAB));
    // Refresh suggestions using my roles: the twins follow the arms again, nothing else moves.
    let refreshed = automap::suggest(&source, &weighted, &target, &saved).unwrap();
    let after = refreshed.assistance.clone().unwrap().anchors;
    for side in ["L", "R"] {
        assert_eq!(refreshed.mapping[&format!("part_a.{side}")], format!("arm_upper_{side}"));
        assert_eq!(refreshed.mapping[&format!("part_b.{side}")], format!("arm_lower_{side}"));
        assert!(!after.contains_key(&format!("part_a.{side}")));
    }
    for (name, target) in &first.mapping { assert_eq!(refreshed.mapping.get(name), Some(target), "{name}"); }
    let repaired = options(json!({"mapping": refreshed.mapping, "mapping_anchors": after, "source_roles": roles, "target_roles": first.target.roles,
        "complete_mapping": true, "follow_motion_reviewed": true, "reviewed": true}));
    let issues = algorithms::review_issues(&target, &source, &weighted, "rigged_humanoid", "rigged_humanoid", &repaired);
    assert!(!issues.iter().any(|i| i.kind.as_deref() == Some(leg_chains::ARM_TWINS_KIND)), "{issues:?}");
}

#[test]
fn shoulder_pads_loose_parts_and_bones_below_the_arm_are_not_twins() {
    let (source, weighted, _) = rig();
    let roles = automap::roles(&source, &weighted, &BTreeMap::new()).unwrap().roles;
    let (u, l, h) = (position(&source, "腕.L"), position(&source, "ひじ.L"), position(&source, "手首.L"));
    let shoulder = position(&source, "肩.L");
    let above = source.iter().find(|b| b.name == "腕.L").unwrap().parent.clone().unwrap();
    let length = (0..3).map(|i| (l[i] - u[i]).powi(2)).sum::<f64>().sqrt() + (0..3).map(|i| (h[i] - l[i]).powi(2)).sum::<f64>().sqrt();
    let cases: Vec<(&str, Bone)> = vec![
        ("a pad starting at the shoulder", bone("pad", &above, shoulder, lerp(shoulder, u, 0.5))),
        ("a pad on the arm joint with its skin around the joint", bone("pad", &above, u, lerp(u, l, 0.03))),
        ("a loose part on the arm joint with its skin hanging away", bone("pad", &above, u, [u[0], u[1], u[2] - length * 0.4])),
        ("a part away from the joint", bone("pad", &above, [u[0], u[1], u[2] + length * 0.02], lerp(u, l, 0.5))),
        ("a part below the arm bone", bone("pad", "腕.L", u, lerp(u, l, 0.5))),
        ("a part on the joint hanging from the chest", bone("pad", &roles["chest"], u, lerp(u, l, 0.5))),
    ];
    for (case, extra) in cases {
        let mut bones = source.clone();
        bones.push(extra);
        let mut weighted = weighted.clone();
        weighted.push("pad".into());
        let found = leg_chains::arm_twins(&bones, &weighted, &roles);
        let expected = case == "a part on the joint hanging from the chest";
        assert_eq!(found.contains_key("pad"), expected, "{case}: {found:?}");
    }
    // A loose sleeve on the joint with less skin than the arm bone beside it: the arm
    // bone carries the arm, the sleeve stays with what it hangs from.
    let mut bones = source.clone();
    let mut sleeve = bone("pad", &above, u, lerp(u, l, 0.5));
    let arm_skin = source.iter().find(|b| b.name == "腕.L").unwrap().details["skin"]["weight_sum"].as_f64().unwrap();
    sleeve.details.insert("skin".into(), json!({"vertices": 200, "weight_sum": arm_skin * 0.5, "centroid": lerp(u, l, 0.5)}));
    bones.push(sleeve);
    let mut with_sleeve = weighted.clone();
    with_sleeve.push("pad".into());
    assert!(leg_chains::arm_twins(&bones, &with_sleeve, &roles).is_empty(), "a sleeve beside an arm bone that carries more skin");
    // A twin with moving physics bodies, or without skin, is not one.
    let mut bones = source.clone();
    let mut moving = bone("pad", &above, u, lerp(u, l, 0.5));
    moving.details.insert("physics".into(), json!({"dynamic_bodies": ["sleeve"], "kinematic_bodies": []}));
    bones.push(moving);
    let mut with_pad = weighted.clone();
    with_pad.push("pad".into());
    assert!(leg_chains::arm_twins(&bones, &with_pad, &roles).is_empty());
    let mut bones = source.clone();
    bones.push(bone("pad", &above, u, lerp(u, l, 0.5)));
    assert!(leg_chains::arm_twins(&bones, &weighted, &roles).is_empty(), "a bone without skin");
}

/// The suggestions of the existing fixtures do not change: none of them has a twin.
#[test]
fn no_existing_fixture_rig_has_arm_twins() {
    let parse = |text: &str| -> Value { serde_json::from_str(text).unwrap() };
    let bones = |v: &Value| -> Vec<Bone> { serde_json::from_value(v.clone()).unwrap() };
    let names = |v: &Value| -> Vec<String> { serde_json::from_value(v.clone()).unwrap() };
    let leg = parse(include_str!("fixtures/parallel-leg-rig.json"));
    let arm = parse(include_str!("fixtures/arm-deformation.json"));
    let secondary = parse(include_str!("fixtures/secondary-bones.json"));
    let reference = parse(include_str!("fixtures/reference.json"));
    let rigs = [
        ("parallel-leg-rig", bones(&leg["source"]), names(&leg["weighted"])),
        ("arm-deformation", bones(&arm["source"]), names(&arm["weighted"])),
        ("secondary-bones", bones(&secondary["inspection"]["bones"]), names(&secondary["inspection"]["weighted_bones"])),
        ("reference", bones(&reference["inspection"]["bones"]), names(&reference["inspection"]["weighted_bones"])),
    ];
    for (name, source, weighted) in rigs {
        let roles = automap::roles(&source, &weighted, &BTreeMap::new()).unwrap().roles;
        assert!(leg_chains::arm_twins(&source, &weighted, &roles).is_empty(), "{name}");
    }
    let hanging = parse(include_str!("fixtures/hanging-chains.json"));
    let roles: BTreeMap<String, String> = serde_json::from_value(hanging["roles"].clone()).unwrap();
    assert!(leg_chains::arm_twins(&bones(&hanging["bones"]), &names(&hanging["weighted"]), &roles).is_empty(), "hanging-chains");
}

/// The Blender copy (`leg_chains.py arm_twins`) uses the same limits and refuses a twin on another joint.
#[test]
fn the_blender_copy_uses_the_same_limits() {
    let script = include_str!("../resources/blender/leg_chains.py");
    assert!(script.contains(&format!("\nARM_TWIN_ALONG = ({}, {})\n", leg_chains::ARM_TWIN_ALONG.0, leg_chains::ARM_TWIN_ALONG.1)));
    assert!(script.contains(&format!("\nARM_TWIN_OFF = {}\n", leg_chains::ARM_TWIN_OFF)));
    assert!(script.contains("<= length * .005"));
    let retarget = include_str!("../resources/blender/retarget.py");
    assert!(retarget.contains("arm_twins(bones, source_roles,"));
    assert!(retarget.contains("These bones carry the skin of the arms but follow another joint"));
}
