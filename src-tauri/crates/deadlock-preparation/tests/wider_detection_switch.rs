//! The wider moving-part detection's test switch reaches the detection the app
//! uses. Its own test binary: the switch is shared by every test of a binary.
//! Needs the test switch (feature `wider-detection-test-switch`, on in the workspace tests).
#![cfg(feature = "wider-detection-test-switch")]
use deadlock_preparation::{algorithms::Bone, secondary_bones as secondary, wider_detection::{open_for_test, switched_on}};
use serde_json::Value;
use std::collections::BTreeMap;

/// `candidates_motion` and `breast_bones` follow the switch in force, and the
/// app's own (on) comes back.
#[test]
fn the_test_switch_turns_the_app_s_detection_off() {
    let data: Value = serde_json::from_str(include_str!("fixtures/hanging-chains.json")).unwrap();
    let w = &data["wider_detection"];
    let source: Vec<Bone> = serde_json::from_value(w["bones"].clone()).unwrap();
    let weighted: Vec<String> = serde_json::from_value(w["weighted"].clone()).unwrap();
    let roles: BTreeMap<String, String> = serde_json::from_value(w["roles"].clone()).unwrap();
    let strings = |key: &str| serde_json::from_value::<Vec<String>>(w[key].clone()).unwrap();
    let motion = || secondary::candidates_motion(&source, &weighted, &roles, &roles, None, None).unwrap().into_iter().map(|g| g.root).collect::<Vec<_>>();
    assert!(switched_on());
    assert_eq!(motion(), strings("roots_on"));
    assert_eq!(secondary::breast_bones(&source, &weighted, &roles), strings("breast_bones_on"));
    open_for_test(Some(false));
    let (off, breasts) = (motion(), secondary::breast_bones(&source, &weighted, &roles));
    open_for_test(None);
    assert_eq!(off, strings("roots_off"));
    assert_eq!(breasts, strings("breast_bones_off"));
    assert!(switched_on());
    assert_eq!(motion(), strings("roots_on"));
}
