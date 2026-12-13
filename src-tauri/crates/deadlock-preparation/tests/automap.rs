use deadlock_preparation::{
    algorithms::{self, Bone},
    automap,
};
use deadlock_project::PreparationOptions;
use serde_json::{Value, json};
use std::collections::BTreeMap;
mod common;
/// The captured reference rig (optional data), or `None` when it is not checked out.
fn fixture() -> Option<(Vec<Bone>, Vec<String>, Vec<Bone>)> {
    let v: Value = serde_json::from_str(&common::private_text("fixtures/tangtang-rig.json")?).unwrap();
    Some((
        serde_json::from_value(v["source"].clone()).unwrap(),
        serde_json::from_value(v["weighted"].clone()).unwrap(),
        serde_json::from_value(v["target"].clone()).unwrap(),
    ))
}
#[test]
fn reference_rig_body_uses_weighted_d_chain_and_common_pelvis_control() {
    let Some((source, weighted, target)) = fixture() else { return };
    let result =
        automap::suggest(&source, &weighted, &target, &PreparationOptions::default()).unwrap();
    let sr = result.source.as_ref().unwrap();
    assert!(sr.errors.is_empty(), "{:?}", sr.errors);
    assert!(
        result.target.errors.is_empty(),
        "{:?}",
        result.target.errors
    );
    assert_eq!(sr.roles.len(), 17);
    assert_eq!(sr.roles["pelvis"], "腰");
    assert!(!weighted.contains(&"腰".into()));
    assert_eq!(result.mapping["腰"], "pelvis");
    for (role, name) in [
        ("head", "頭"),
        ("thigh_L", "足D.L"),
        ("shin_R", "ひざD.R"),
        ("foot_L", "足首D.L"),
    ] {
        assert_eq!(sr.roles[role], name);
    }
    assert_eq!(result.target.roles["chest"], "spine_3");
    assert_eq!(result.mapping["中指１.L"], "finger_middle_0_L");
    assert!(
        !result.mapping.contains_key("親指０.L"),
        "Unequal thumb chains cannot be collapsed automatically"
    );
    let assistance = result.assistance.unwrap();
    assert!(
        assistance
            .entries
            .iter()
            .any(|e| e.source == "下半身" && e.target.as_deref() == Some("pelvis") && e.automatic)
    );
    for entry in &assistance.entries {
        if entry.source.starts_with("HB_") || entry.source.starts_with("QB_") {
            assert!(
                !entry.automatic && entry.target.is_none(),
                "{}",
                entry.source
            );
        }
    }
    assert_eq!(assistance.anchors["下半身"], "腰");
    assert_eq!(assistance.anchors["手捩.L"], "ひじ.L");
    let options: PreparationOptions=serde_json::from_value(json!({"source_roles":sr.roles,"target_roles":result.target.roles,"mapping":result.mapping,"reviewed":true})).unwrap();
    assert!(
        !algorithms::review_issues(
            &target,
            &source,
            &weighted,
            "rigged_humanoid",
            "rigged_humanoid",
            &options
        )
        .is_empty(),
        "Partial auto-map must still block conversion"
    );
    eprintln!(
        "Reference rig: 17 roles, {} mapped weighted bones of {}",
        weighted
            .iter()
            .filter(|n| result.mapping.contains_key(*n))
            .count(),
        weighted.len()
    );
}
#[test]
fn wrong_head_or_pelvis_role_is_not_qualified() {
    let Some((source, weighted, target)) = fixture() else { return };
    for (role, name) in [("head", "腰"), ("pelvis", "頭")] {
        let options: PreparationOptions =
            serde_json::from_value(json!({"source_roles":{role:name}})).unwrap();
        let result = automap::suggest(&source, &weighted, &target, &options).unwrap();
        assert!(!result.source.unwrap().errors.is_empty());
        assert!(!result.assistance.unwrap().warnings.is_empty());
    }
}
#[test]
fn existing_extra_mapping_is_retained_and_invalid_target_removed() {
    let Some((source, weighted, target)) = fixture() else { return };
    let options: PreparationOptions =
        serde_json::from_value(json!({"mapping":{"下半身":"pelvis","手捩.L":"missing-target"}}))
            .unwrap();
    let result = automap::suggest(&source, &weighted, &target, &options).unwrap();
    assert_eq!(result.mapping["下半身"], "pelvis");
    assert_eq!(result.mapping["手捩.L"], "arm_lower_L");
    assert_eq!(result.assistance.unwrap().anchors["手捩.L"], "ひじ.L");
}
#[test]
fn ambiguous_unweighted_leg_and_broken_finger_hierarchy_need_review() {
    let Some((mut source, _, target)) = fixture() else { return };
    let roles = automap::roles(&source, &[], &BTreeMap::new()).unwrap();
    assert!(!roles.roles.contains_key("thigh_L"));
    source
        .iter_mut()
        .find(|b| b.name == "中指２.L")
        .unwrap()
        .parent = Some("腰".into());
    let result = automap::suggest(&source, &[], &target, &PreparationOptions::default()).unwrap();
    assert!(!result.mapping.contains_key("中指１.L"));
}

#[test]
fn biped_and_mixamo_fingers_require_matching_complete_chains() {
    let Some((original,weighted,target))=fixture() else { return };
    for names in [["Bip001_L_Finger2","Bip001_L_Finger21","Bip001_L_Finger22"],
                  ["mixamorig:LeftHandMiddle1","mixamorig:LeftHandMiddle2","mixamorig:LeftHandMiddle3"]] {
        let replacements: BTreeMap<_,_>=["中指１.L","中指２.L","中指３.L"].into_iter().zip(names).collect();
        let rename=|n:&str|replacements.get(n).copied().unwrap_or(n).to_string();
        let mut source=original.clone();
        for b in &mut source { b.name=rename(&b.name);b.parent=b.parent.as_deref().map(rename); }
        let weighted=weighted.iter().map(|n|rename(n)).collect::<Vec<_>>();
        let result=automap::suggest(&source,&weighted,&target,&Default::default()).unwrap();
        assert_eq!(result.mapping[names[0]],"finger_middle_0_L");
        assert_eq!(result.mapping[names[2]],"finger_middle_2_L");
        source.iter_mut().find(|b|b.name==names[1]).unwrap().parent=Some("腰".into());
        let result=automap::suggest(&source,&weighted,&target,&Default::default()).unwrap();
        assert!(!result.mapping.contains_key(names[0]));
    }
}

/// A model with five fingers per hand and a hero with all of them, from the
/// public arm fixture.
fn five_fingers() -> (Vec<Bone>, Vec<String>, Vec<Bone>) {
    let v: Value = serde_json::from_str(include_str!("fixtures/arm-deformation.json")).unwrap();
    (serde_json::from_value(v["source"].clone()).unwrap(), serde_json::from_value(v["weighted"].clone()).unwrap(), serde_json::from_value(v["target"].clone()).unwrap())
}
/// A hero whose hands have one finger chain (the middle finger's) besides a
/// thumb root and the index knuckle: its own skin puts every finger on the
/// middle chain. The model's other fingers follow the model's middle finger,
/// joint by joint, on the hero's middle chain; the thumb is left as before.
/// A hero with every chain keeps its own matches.
#[test]
fn fingers_the_hero_has_no_bones_for_follow_its_one_finger_chain() {
    let (source, weighted, full) = five_fingers();
    let result = automap::suggest(&source, &weighted, &full, &PreparationOptions::default()).unwrap();
    for (model, hero) in [("人指１.L", "finger_index_0_L"), ("薬指３.R", "finger_ring_2_R"), ("小指２.L", "finger_pinky_1_L"), ("中指１.L", "finger_middle_0_L")] {
        assert_eq!(result.mapping[model], hero);
    }
    let fingers = |names: &BTreeMap<String, String>| names.keys().filter(|n| n.contains('指')).cloned().collect::<Vec<_>>();
    assert!(fingers(&result.assistance.as_ref().unwrap().anchors).is_empty(), "every finger has its own chain");
    let thumb_before = result.mapping.get("親指１.L").cloned();
    // The hero without index, ring and pinky chains and with only a thumb root.
    let kept = |name: &str| !["finger_index_0", "finger_index_1", "finger_index_2", "finger_index_end", "finger_ring", "finger_pinky", "finger_thumb_1", "finger_thumb_2", "finger_thumb_end"].iter().any(|p| name.starts_with(p));
    let few: Vec<Bone> = full.iter().filter(|b| kept(&b.name)).cloned().collect();
    assert!(few.iter().any(|b| b.name == "finger_index_meta_L") && few.iter().any(|b| b.name == "finger_thumb_0_R"));
    let result = automap::suggest(&source, &weighted, &few, &PreparationOptions::default()).unwrap();
    let anchors = &result.assistance.as_ref().unwrap().anchors;
    for side in ["L", "R"] {
        for (level, digit) in ["１", "２", "３"].iter().enumerate() {
            let middle = format!("中指{digit}.{side}");
            assert_eq!(result.mapping[&middle], format!("finger_middle_{level}_{side}"));
            for finger in ["人指", "薬指", "小指"] {
                let name = format!("{finger}{digit}.{side}");
                assert_eq!(result.mapping[&name], format!("finger_middle_{level}_{side}"), "{name}");
                assert_eq!(anchors[&name], middle, "{name} keeps its place beside the middle finger");
            }
        }
    }
    assert_eq!(thumb_before.as_deref(), Some("finger_thumb_1_L"));
    assert!(["親指０", "親指１", "親指２"].iter().all(|t| !result.mapping.get(&format!("{t}.L")).is_some_and(|m| m.starts_with("finger_middle"))), "the thumb is not put on the middle finger");
    // These matches need no review of body-following motion: the hero's finger moves them.
    let options: PreparationOptions = serde_json::from_value(json!({"mapping": result.mapping, "mapping_anchors": anchors, "source_roles": result.source.as_ref().unwrap().roles})).unwrap();
    assert!(deadlock_preparation::following::stale(&source, &options).is_empty());
    let errors = deadlock_preparation::following::errors(&source, &options);
    let other = anchors.keys().filter(|n| !n.contains('指')).count();
    assert_eq!(errors.len(), usize::from(other > 0), "{errors:?}");
    // Saved and inspected again, the same matches come back.
    let again = automap::suggest(&source, &weighted, &few, &options).unwrap();
    assert_eq!(again.mapping, result.mapping);
    assert_eq!(&again.assistance.unwrap().anchors, anchors);
}
