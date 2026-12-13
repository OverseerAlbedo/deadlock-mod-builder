//! Breast motion off or unset: no bone any breast rule takes is in a moving
//! group, also with the rig's own physics, and saved groups of such bones are
//! dropped rather than reported as stale. With it on, they move as before. The
//! fixture case `still_breasts` (and `wider_detection` with rigid bodies on
//! its pairs) runs the same in Python and TypeScript.
use deadlock_preparation::{algorithms::Bone, cloak_rules::SWITCHES, secondary_bones as secondary};
use serde_json::{json, Value};
use std::collections::BTreeMap;

struct Case { source: Vec<Bone>, weighted: Vec<String>, roles: BTreeMap<String, String> }
fn fixture() -> Value { serde_json::from_str(include_str!("fixtures/hanging-chains.json")).unwrap() }
fn strings(value: &Value) -> Vec<String> { serde_json::from_value(value.clone()).unwrap() }
fn bodies() -> Value { json!({"policy": secondary::BINDING_POLICY, "dynamic_bodies": ["body"], "kinematic_bodies": []}) }
/// The case with rigid bodies on `physical`.
fn case(data: &Value, physical: &[String]) -> Case {
    let mut source: Vec<Bone> = serde_json::from_value(data["bones"].clone()).unwrap();
    for bone in source.iter_mut().filter(|b| physical.contains(&b.name)) { bone.details.insert("physics".into(), bodies()); }
    Case { source, weighted: strings(&data["weighted"]), roles: serde_json::from_value(data["roles"].clone()).unwrap() }
}
fn groups(c: &Case, breasts: Option<bool>, wider: bool) -> Vec<secondary::PhysicsGroup> {
    secondary::candidates_wider(&c.source, &c.weighted, &c.roles, &c.roles, breasts, None, SWITCHES, wider).unwrap()
}
fn sorted_roots(groups: &[secondary::PhysicsGroup]) -> Vec<String> {
    let mut roots: Vec<String> = groups.iter().map(|g| g.root.clone()).collect();
    roots.sort();
    roots
}

/// A named pair with rigid bodies on a joint that is no torso bone, the joint
/// itself with rigid bodies, and a breast-named bone that carries a sash.
#[test]
fn a_breast_pair_with_the_rigs_own_physics_on_a_joint_of_its_own_moves_only_with_breast_motion_on() {
    let data = &fixture()["still_breasts"];
    let c = case(data, &strings(&data["physics"]));
    let still = strings(&data["still_bones"]);
    assert_eq!(secondary::still_breast_bones(&c.source, &c.weighted, &c.roles), still);
    assert_eq!(secondary::chest_pair_bones(&c.source, &c.weighted, &c.roles), strings(&data["chest_pair_bones"]));
    for wider in [false, true] {
        for breasts in [None, Some(false)] {
            let found = groups(&c, breasts, wider);
            assert_eq!(sorted_roots(&found), strings(&data["roots_off"]), "{breasts:?} {wider}");
            assert!(found.iter().all(|g| !g.source_bones.iter().any(|b| still.contains(b))), "{breasts:?} {wider}: {found:?}");
        }
        let on = groups(&c, Some(true), wider);
        assert_eq!(sorted_roots(&on), strings(&data["roots_on"]), "{wider}");
        let joint = on.iter().find(|g| g.root == "FrontJoint").unwrap();
        assert!(still.iter().all(|b| joint.source_bones.contains(b)), "{joint:?}");
    }
    // The sash's carrier keeps its own breast tip either way: it moves as the sash.
    let carrier = groups(&c, None, true).into_iter().find(|g| g.root == "胸布.L").unwrap();
    assert!(carrier.source_bones.contains(&"胸布先.L".to_string()), "{carrier:?}");
}

/// The same joint without rigid bodies of its own: the pair is the moving part
/// with breast motion on, and nothing moves with it off.
#[test]
fn a_named_pair_with_rigid_bodies_below_a_plain_joint_stays_on_the_chest_with_breast_motion_off() {
    let data = &fixture()["still_breasts"];
    let physical: Vec<String> = strings(&data["physics"]).into_iter().filter(|n| n != "FrontJoint").collect();
    let c = case(data, &physical);
    for breasts in [None, Some(false)] {
        assert_eq!(sorted_roots(&groups(&c, breasts, true)), strings(&data["roots_off"]), "{breasts:?}");
    }
    let on = sorted_roots(&groups(&c, Some(true), true));
    assert!(on.contains(&"左胸".to_string()) && on.contains(&"右胸".to_string()), "{on:?}");
}

/// The pairs that only one setting of the wider detection takes as breasts:
/// the collarbones and the pair above the breasts (breasts with it off), here
/// with rigid bodies, which with it on would be ordinary groups, and the pair
/// it finds with it on (joints without skin, so without rigid bodies). None of
/// them moves with breast motion off or unset, whichever way it is switched.
#[test]
fn breast_pairs_with_rigid_bodies_that_either_detection_takes_stay_still_with_breast_motion_off() {
    let data = &fixture()["wider_detection"];
    let off = strings(&data["breast_bones_off"]);
    let c = case(data, &off);
    let mut pairs = off.clone();
    pairs.extend(strings(&data["breast_bones_on"]));
    let still = secondary::still_breast_bones(&c.source, &c.weighted, &c.roles);
    assert!(pairs.iter().all(|n| still.contains(n)), "{still:?}");
    // With Breast motion on and the detection on, the pairs it does not take move as the rig's own physics.
    let on = groups(&c, Some(true), true);
    assert!(off.iter().all(|n| on.iter().any(|g| &g.root == n)), "{on:?}");
    for wider in [false, true] {
        for breasts in [None, Some(false)] {
            let found = groups(&c, breasts, wider);
            assert!(found.iter().all(|g| !g.source_bones.iter().any(|b| pairs.contains(b))), "{breasts:?} {wider}: {found:?}");
        }
    }
}

/// A project saved with the joint's group (before Breast motion was asked, or
/// with it on): unset and off drop it at preparation, never as stale; on keeps it.
#[test]
fn saved_breast_groups_stay_on_the_chest_while_breast_motion_is_off_or_unset() {
    let data = &fixture()["still_breasts"];
    let c = case(data, &strings(&data["physics"]));
    let roles = data["roles"].clone();
    let role_names: Vec<String> = c.roles.values().cloned().collect();
    let target: Vec<Bone> = c.source.iter().filter(|b| role_names.contains(&b.name)).cloned().collect();
    let mut options = deadlock_project::PreparationOptions::default();
    options.values.insert("preserve_physics_bones".into(), true.into());
    options.values.insert("physics_roots".into(), data["roots_on"].clone());
    options.values.insert("source_roles".into(), roles.clone());
    options.values.insert("target_roles".into(), roles);
    let kept = |options: &deadlock_project::PreparationOptions| sorted_roots(&secondary::selection(&c.source, &c.weighted, &target, options).unwrap().unwrap().groups);
    assert_eq!(kept(&options), strings(&data["roots_off"]));
    options.values.insert("breast_motion".into(), false.into());
    assert_eq!(kept(&options), strings(&data["roots_off"]));
    options.values.insert("breast_motion".into(), true.into());
    assert_eq!(kept(&options), strings(&data["roots_on"]));
    // Only the breasts saved, with Breast motion off: nothing is kept.
    options.values.insert("breast_motion".into(), false.into());
    options.values.insert("physics_roots".into(), json!(["FrontJoint"]));
    assert!(secondary::selection(&c.source, &c.weighted, &target, &options).unwrap().is_none());
}

/// The notice beside Breast motion on the Physics & preview page reads the
/// check of the prepared model (`service::chest_pair_found`), not the kept
/// groups: found with Breast motion off too, not found without a pair, unknown
/// without a preparation.
#[test]
fn the_physics_page_reads_whether_the_check_found_a_chest_pair() {
    let data = &fixture()["still_breasts"];
    let dir = tempfile::tempdir().unwrap();
    let prepared = |bones: Vec<Value>, breasts: Option<bool>| {
        std::fs::write(dir.path().join("analysis.json"), json!({"analysis": {"bones": bones, "weighted_bones": data["weighted"]}}).to_string()).unwrap();
        std::fs::write(dir.path().join("receipt.json"), json!({"analysis_path": "analysis.json"}).to_string()).unwrap();
        let mut p = deadlock_project::Project::default();
        p.preparation_report = dir.path().join("receipt.json").to_string_lossy().into_owned();
        p.preparation_options.values.insert("source_roles".into(), data["roles"].clone());
        if let Some(on) = breasts { p.preparation_options.values.insert("breast_motion".into(), on.into()); }
        p
    };
    let all: Vec<Value> = data["bones"].as_array().unwrap().clone();
    for breasts in [None, Some(false), Some(true)] {
        assert_eq!(deadlock_preparation::service::chest_pair_found(&prepared(all.clone(), breasts)), Some(true), "{breasts:?}");
    }
    let still = strings(&data["still_bones"]);
    let without: Vec<Value> = all.into_iter().filter(|b| !still.iter().any(|n| b["name"] == n.as_str())).collect();
    assert_eq!(deadlock_preparation::service::chest_pair_found(&prepared(without, Some(false))), Some(false));
    assert_eq!(deadlock_preparation::service::chest_pair_found(&deadlock_project::Project::default()), None);
}

/// A joint with skin of its own and rigid bodies is a moving part of its own:
/// the pair below it moves with it, also with Breast motion off.
#[test]
fn a_pair_inside_a_moving_joint_with_skin_of_its_own_moves_with_that_joint() {
    let mut data = fixture()["still_breasts"].clone();
    data["weighted"].as_array_mut().unwrap().push("FrontJoint".into());
    let c = case(&data, &strings(&data["physics"]));
    assert!(!secondary::still_breast_bones(&c.source, &c.weighted, &c.roles).contains(&"FrontJoint".to_string()));
    let joint = groups(&c, None, true).into_iter().find(|g| g.root == "FrontJoint").unwrap();
    assert!(joint.source_bones.contains(&"左胸".to_string()), "{joint:?}");
}

/// Analyze holds still the kept parts a breast rule takes on the prepared
/// model's saved inspection (`service::held_breast_roots`) while Breast motion
/// is off or unset; and the Physics & preview hint asks whether the pair found
/// would move with it on (`service::chest_pair_moves`).
#[test]
fn analyze_and_the_physics_page_read_the_held_pair_from_the_saved_inspection() {
    let data = &fixture()["still_breasts"];
    let dir = tempfile::tempdir().unwrap();
    let prepared = |bones: &[Bone], roots: Value, breasts: Option<bool>| {
        std::fs::write(dir.path().join("analysis.json"), json!({"analysis": {"bones": bones, "weighted_bones": data["weighted"]}}).to_string()).unwrap();
        std::fs::write(dir.path().join("receipt.json"), json!({"analysis_path": "analysis.json"}).to_string()).unwrap();
        let mut p = deadlock_project::Project::default();
        p.preparation_report = dir.path().join("receipt.json").to_string_lossy().into_owned();
        p.preparation_options.values.insert("source_roles".into(), data["roles"].clone());
        p.preparation_options.values.insert("target_roles".into(), data["roles"].clone());
        p.preparation_options.values.insert("physics_roots".into(), roots);
        if let Some(on) = breasts { p.preparation_options.values.insert("breast_motion".into(), on.into()); }
        p
    };
    let with_physics = case(data, &strings(&data["physics"])).source;
    for breasts in [None, Some(false)] {
        let p = prepared(&with_physics, data["roots_on"].clone(), breasts);
        assert_eq!(deadlock_preparation::service::held_breast_roots(&p), Some(vec!["FrontJoint".to_string()]), "{breasts:?}");
    }
    let p = prepared(&with_physics, data["roots_on"].clone(), Some(true));
    assert_eq!(deadlock_preparation::service::held_breast_roots(&p), Some(vec![]));
    // Nothing kept: nothing held; kept parts without a readable preparation: not known.
    assert_eq!(deadlock_preparation::service::held_breast_roots(&deadlock_project::Project::default()), Some(vec![]));
    let mut unprepared = deadlock_project::Project::default();
    unprepared.preparation_options.values.insert("physics_roots".into(), data["roots_on"].clone());
    assert_eq!(deadlock_preparation::service::held_breast_roots(&unprepared), None);
    // The pair with rigid bodies moves with Breast motion on; without any, no rule makes it a moving part.
    assert_eq!(deadlock_preparation::service::chest_pair_moves(&p), Some(true));
    let plain = case(data, &[]).source;
    let p = prepared(&plain, json!([]), Some(true));
    assert_eq!(deadlock_preparation::service::chest_pair_found(&p), Some(true));
    assert_eq!(deadlock_preparation::service::chest_pair_moves(&p), Some(false));
}
