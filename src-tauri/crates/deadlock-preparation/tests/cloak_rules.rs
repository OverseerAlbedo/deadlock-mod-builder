//! The two cloak rules: switched on in the app, the same switch and limits in
//! Rust, Python and TypeScript, and the chest anchor on the shared fixture.
use deadlock_preparation::{algorithms::Bone, cloak_rules::{self, Switches, CHEST_HANG_DEGREES, CHEST_SHOULDER_SHARE, SWITCHES}, secondary_bones as secondary};
use serde_json::Value;
use std::collections::BTreeMap;

/// Whether the file has exactly this line (either line ending).
fn has_line(file: &str, line: &str) -> bool { file.lines().any(|l| l.trim_end_matches('\r') == line) }
fn python(value: bool) -> &'static str { if value { "True" } else { "False" } }

/// What this version does with the two rules: both are on.
#[test]
fn the_app_s_switches_are_the_enabled_rules() {
    assert_eq!(SWITCHES, Switches { chest_gate: true, chest_anchor: true });
    assert_eq!(SWITCHES, Switches::ALL);
}

/// Switching the chest anchor is three constants; this test says when one was forgotten.
#[test]
fn the_chest_anchor_is_the_same_in_rust_python_and_typescript() {
    let script = include_str!("../resources/blender/secondary_bones.py");
    assert!(has_line(script, &format!("CHEST_ANCHOR = {}", python(SWITCHES.chest_anchor))), "secondary_bones.py has another CHEST_ANCHOR");
    assert!(has_line(script, &format!("CHEST_HANG_DEGREES = {CHEST_HANG_DEGREES:?}")));
    assert!(has_line(script, &format!("CHEST_SHOULDER_SHARE = {CHEST_SHOULDER_SHARE:?}")));
    let page = include_str!("../../../../src/preparation/secondary-bones.ts");
    assert!(has_line(page, &format!("export const CHEST_ANCHOR={};", SWITCHES.chest_anchor)), "secondary-bones.ts has another CHEST_ANCHOR");
    assert!(has_line(page, &format!("export const CHEST_HANG_DEGREES={CHEST_HANG_DEGREES};")));
    assert!(has_line(page, &format!("export const CHEST_SHOULDER_SHARE={CHEST_SHOULDER_SHARE};")));
}

/// The fixture's front panels hang from the chest only with the chest anchor
/// on and a chest role; every other group, and everything with it off, keeps
/// the arm (the same case runs in Python and TypeScript).
#[test]
fn long_pieces_hanging_from_the_shoulder_are_carried_by_the_chest_only_when_switched_on() {
    let data: Value = serde_json::from_str(include_str!("fixtures/hanging-chains.json")).unwrap();
    let case = &data["chest_anchor"];
    let source: Vec<Bone> = serde_json::from_value(case["bones"].clone()).unwrap();
    let weighted: Vec<String> = serde_json::from_value(case["weighted"].clone()).unwrap();
    let roles: BTreeMap<String, String> = serde_json::from_value(case["roles"].clone()).unwrap();
    let targets: BTreeMap<String, String> = serde_json::from_value(case["target_roles"].clone()).unwrap();
    let anchors = |key: &str| serde_json::from_value::<BTreeMap<String, String>>(case[key].clone()).unwrap();
    let target_of = |source_anchor: &str| roles.iter().find(|(_, n)| *n == source_anchor).map(|(r, _)| targets[r].clone()).unwrap();
    let found = |roles: &BTreeMap<String, String>, switches: Switches| {
        let groups = secondary::candidates_switched(&source, &weighted, roles, &targets, None, None, switches).unwrap();
        for g in &groups { assert_eq!(g.target_anchor, target_of(&g.source_anchor), "{g:?}"); }
        groups.into_iter().map(|g| (g.root, g.source_anchor)).collect::<BTreeMap<_, _>>()
    };
    let off = found(&roles, Switches::default());
    assert_eq!(off, anchors("source_anchors_off"));
    assert_eq!(found(&roles, Switches { chest_gate: true, chest_anchor: false }), off);
    assert_eq!(found(&roles, Switches::ALL), anchors("source_anchors_on"));
    assert_eq!(found(&roles, SWITCHES), anchors("source_anchors_on"));
    assert_eq!(secondary::candidates_motion(&source, &weighted, &roles, &targets, None, None).unwrap()
        .into_iter().map(|g| (g.root, g.source_anchor)).collect::<BTreeMap<_, _>>(), anchors("source_anchors_on"));
    let mut no_chest = roles.clone();
    no_chest.remove("chest");
    assert_eq!(found(&no_chest, Switches::ALL), off);
    assert_eq!(cloak_rules::switches(), SWITCHES);
}

/// A model prepared before the chest anchor keeps its front panels on the
/// arm: comparing its stored groups with this version's names exactly those
/// panels (by root), and nothing for a model prepared with the same rules.
#[test]
fn groups_prepared_with_another_carrier_are_named() {
    let data: Value = serde_json::from_str(include_str!("fixtures/hanging-chains.json")).unwrap();
    let case = &data["chest_anchor"];
    let source: Vec<Bone> = serde_json::from_value(case["bones"].clone()).unwrap();
    let weighted: Vec<String> = serde_json::from_value(case["weighted"].clone()).unwrap();
    let roles: BTreeMap<String, String> = serde_json::from_value(case["roles"].clone()).unwrap();
    let targets: BTreeMap<String, String> = serde_json::from_value(case["target_roles"].clone()).unwrap();
    let anchors = |key: &str| serde_json::from_value::<BTreeMap<String, String>>(case[key].clone()).unwrap();
    let earlier = secondary::candidates_switched(&source, &weighted, &roles, &targets, None, None, Switches { chest_gate: true, chest_anchor: false }).unwrap();
    let now = secondary::candidates_switched(&source, &weighted, &roles, &targets, None, None, SWITCHES).unwrap();
    let (off, on) = (anchors("source_anchors_off"), anchors("source_anchors_on"));
    let moved: Vec<String> = on.iter().filter(|(root, anchor)| off.get(*root) != Some(*anchor)).map(|(root, _)| root.clone()).collect();
    assert!(!moved.is_empty());
    assert_eq!(secondary::carriers_changed(&earlier, &now), moved);
    assert!(secondary::carriers_changed(&now, &now).is_empty());
    // A group kept only in one of the two plans is another matter (the kept choices).
    assert!(secondary::carriers_changed(&now[..1], &now).is_empty());
    assert!(secondary::carriers_changed(&now, &now[..1]).is_empty());
}

/// The card's Moving parts line says "hang from the upper arm … now carried by
/// the chest": only such groups are named, never another change of carrier.
#[test]
fn only_panels_moved_from_the_upper_arm_to_the_chest_are_named_for_the_card() {
    let data: Value = serde_json::from_str(include_str!("fixtures/hanging-chains.json")).unwrap();
    let case = &data["chest_anchor"];
    let source: Vec<Bone> = serde_json::from_value(case["bones"].clone()).unwrap();
    let weighted: Vec<String> = serde_json::from_value(case["weighted"].clone()).unwrap();
    let roles: BTreeMap<String, String> = serde_json::from_value(case["roles"].clone()).unwrap();
    let targets: BTreeMap<String, String> = serde_json::from_value(case["target_roles"].clone()).unwrap();
    let earlier = secondary::candidates_switched(&source, &weighted, &roles, &targets, None, None, Switches { chest_gate: true, chest_anchor: false }).unwrap();
    let now = secondary::candidates_switched(&source, &weighted, &roles, &targets, None, None, SWITCHES).unwrap();
    let moved = secondary::carriers_changed(&earlier, &now);
    assert_eq!(secondary::arm_panels_moved_to_chest(&earlier, &now, &targets), moved);
    // A group that now hangs from the head (or came from anywhere but an upper arm) is not this line's case.
    let mut head = now.clone();
    for g in head.iter_mut().filter(|g| moved.contains(&g.root)) { g.target_anchor = targets["head"].clone(); }
    assert!(!secondary::carriers_changed(&earlier, &head).is_empty());
    assert!(secondary::arm_panels_moved_to_chest(&earlier, &head, &targets).is_empty());
    let mut from_head = earlier.clone();
    for g in from_head.iter_mut().filter(|g| moved.contains(&g.root)) { g.target_anchor = targets["head"].clone(); }
    assert!(secondary::arm_panels_moved_to_chest(&from_head, &now, &targets).is_empty());
    assert!(secondary::arm_panels_moved_to_chest(&now, &now, &targets).is_empty());
}
