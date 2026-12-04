//! A project prepared before Shorten the shins became the default keeps its
//! prepared model until it is prepared again; `leg_way::earlier` tells it apart.
use deadlock_preparation::leg_way;
use deadlock_project::{ModelInputMode, Project};
use serde_json::{json, Value};

fn project(dir: &std::path::Path, receipt: Value, options: Value) -> Project {
    let path = dir.join("preparation-report.json");
    std::fs::write(&path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    project.preparation_report = path.display().to_string();
    project.preparation_options = serde_json::from_value(options).unwrap();
    project
}
fn receipt(floor: Option<&str>, options: Value) -> Value {
    let mut rest = json!({"policy": "test"});
    if let Some(mode) = floor {
        rest["floor"] = json!({"policy": "feet-on-floor-v1", "mode": mode, "applied": true});
    }
    json!({"rest_alignment": rest, "options": options})
}

#[test]
fn a_project_prepared_with_the_ankles_where_the_shins_are_now_the_default_is_marked() {
    let temp = tempfile::tempdir().unwrap();
    let joints = json!({"fit_mode": "preserve_proportions", "fit_leg_joints": "joints"});
    // Prepared with Line up the ankles while no way was chosen: the default is now Shorten the shins.
    let marked = project(temp.path(), receipt(Some("ankles"), joints.clone()), joints.clone());
    let earlier = leg_way::earlier(&marked).unwrap().unwrap();
    assert_eq!((earlier.prepared.as_str(), earlier.now.as_str()), ("ankles", "shins"));
    assert_eq!(serde_json::to_value(&earlier).unwrap(), json!({"prepared": "ankles", "now": "shins"}));
    // A receipt from before the floor record lined up the ankles too.
    let older = project(temp.path(), receipt(None, joints.clone()), joints.clone());
    assert_eq!(leg_way::earlier(&older).unwrap().unwrap().prepared, "ankles");
    // Prepared with the shins already: nothing to mark.
    let current = project(temp.path(), receipt(Some("shins"), joints.clone()), joints.clone());
    assert!(leg_way::earlier(&current).unwrap().is_none());
}

#[test]
fn chosen_ways_other_legs_and_other_models_are_not_marked() {
    let temp = tempfile::tempdir().unwrap();
    let joints = json!({"fit_mode": "preserve_proportions", "fit_leg_joints": "joints"});
    let ankles = json!({"fit_mode": "preserve_proportions", "fit_leg_joints": "joints", "fit_floor": "ankles"});
    // A way stored in the project (chosen, or set back by an earlier version) is kept as it is.
    assert!(leg_way::earlier(&project(temp.path(), receipt(Some("ankles"), ankles.clone()), ankles.clone())).unwrap().is_none());
    // Version 0.14.6 also prepared Move the whole character up or down with these legs: kept as it is.
    let lift = json!({"fit_mode": "preserve_proportions", "fit_leg_joints": "joints", "fit_floor": "lift"});
    assert!(leg_way::earlier(&project(temp.path(), receipt(Some("lift"), lift.clone()), lift)).unwrap().is_none());
    // A choice changed since preparing is the other check's ("Model fitting changed").
    assert!(leg_way::earlier(&project(temp.path(), receipt(Some("ankles"), ankles), joints.clone())).unwrap().is_none());
    // Legs not on the hero's joints, Match hero proportions: the default is still the ankles.
    for options in [json!({"fit_mode": "preserve_proportions"}), json!({"fit_mode": "match_target", "fit_leg_joints": "joints"})] {
        assert!(leg_way::earlier(&project(temp.path(), receipt(Some("ankles"), options.clone()), options)).unwrap().is_none());
    }
    // No own ankles possible: a model without a skeleton, a tested cloth setup for the hero.
    let mut unrigged = project(temp.path(), receipt(Some("ankles"), joints.clone()), joints.clone());
    unrigged.model_input_mode = ModelInputMode::UnriggedHumanoid;
    assert!(leg_way::earlier(&unrigged).unwrap().is_none());
    let mut tested = project(temp.path(), receipt(Some("ankles"), joints.clone()), joints.clone());
    tested.customization = serde_json::from_value(json!({"enabled": true, "physics": {"enabled": true, "hero_path": "models/test/hero.vmdl_c"}})).unwrap();
    assert!(leg_way::earlier(&tested).unwrap().is_none());
    // Never prepared: nothing to mark; a receipt that cannot be read is an error.
    let mut fresh = Project::default();
    fresh.model_input_mode = ModelInputMode::RiggedHumanoid;
    assert!(leg_way::earlier(&fresh).unwrap().is_none());
    let mut missing = project(temp.path(), receipt(Some("ankles"), joints.clone()), joints);
    missing.preparation_report = temp.path().join("gone.json").display().to_string();
    assert!(leg_way::earlier(&missing).is_err());
}

/// The mark speaks only of what the version changed: a Leg joints or
/// Proportions choice changed since preparing moves the default Feet way too,
/// and that is the "Model fitting changed" notice's, never "an earlier version".
#[test]
fn a_choice_changed_since_preparing_is_never_an_earlier_version() {
    let temp = tempfile::tempdir().unwrap();
    let pelvis = json!({"fit_mode": "preserve_proportions"});
    let joints = json!({"fit_mode": "preserve_proportions", "fit_leg_joints": "joints"});
    // Prepared by this version with the legs at the pelvis (ankles), then the
    // short-legs suggestion puts them on the hero's joints (default now shins).
    let suggestion = project(temp.path(), receipt(Some("ankles"), pelvis.clone()), joints.clone());
    assert!(leg_way::earlier(&suggestion).unwrap().is_none());
    // Leg joints changed by hand the other way: prepared with the shins, default now the ankles.
    let by_hand = project(temp.path(), receipt(Some("shins"), joints.clone()), pelvis.clone());
    assert!(leg_way::earlier(&by_hand).unwrap().is_none());
    let scaled = json!({"fit_mode": "preserve_proportions", "fit_leg_joints": "scaled"});
    assert!(leg_way::earlier(&project(temp.path(), receipt(Some("shins"), joints.clone()), scaled)).unwrap().is_none());
    // Proportions changed to Match hero proportions after preparing with the shins.
    let matched = json!({"fit_mode": "match_target", "fit_leg_joints": "joints"});
    assert!(leg_way::earlier(&project(temp.path(), receipt(Some("shins"), joints.clone()), matched)).unwrap().is_none());
    // The model's own arms changed since preparing: the Feet default stays, nothing to mark.
    let own_arms = json!({"fit_mode": "preserve_proportions", "fit_leg_joints": "joints", "fit_own_arms": true});
    assert!(leg_way::earlier(&project(temp.path(), receipt(Some("shins"), joints.clone()), own_arms.clone())).unwrap().is_none());
    // A tested cloth setup switched on since preparing with the shins: the model's
    // own ankles cannot be added now, so the default is the ankles; still the user's change.
    let mut tested = project(temp.path(), receipt(Some("shins"), joints.clone()), joints.clone());
    tested.customization = serde_json::from_value(json!({"enabled": true, "physics": {"enabled": true, "hero_path": "models/test/hero.vmdl_c"}})).unwrap();
    assert!(leg_way::earlier(&tested).unwrap().is_none());
    // A model truly prepared by an earlier version (the same choices, the ankles
    // where the shins are now the default) is still marked, own arms changed or not.
    let earlier = leg_way::earlier(&project(temp.path(), receipt(Some("ankles"), joints.clone()), joints.clone())).unwrap().unwrap();
    assert_eq!((earlier.prepared.as_str(), earlier.now.as_str()), ("ankles", "shins"));
    let earlier = leg_way::earlier(&project(temp.path(), receipt(None, joints.clone()), own_arms)).unwrap().unwrap();
    assert_eq!((earlier.prepared.as_str(), earlier.now.as_str()), ("ankles", "shins"));
}

#[test]
fn moving_parts_prepared_earlier_join_the_mark_with_or_without_a_leg_change() {
    let names = || vec!["front_L".to_string(), "front_R".to_string()];
    // A leg change and moving parts: one mark holding both.
    let both = leg_way::mark(Some(("ankles".into(), "shins".into())), names()).unwrap();
    assert_eq!(serde_json::to_value(&both).unwrap(), json!({"prepared": "ankles", "now": "shins", "moving_parts": ["front_L", "front_R"]}));
    // Moving parts alone (the leg way is unchanged, or stored, or not checked): still marked, with the same way twice.
    let parts = leg_way::mark(Some(("shins".into(), "shins".into())), names()).unwrap();
    assert_eq!((parts.prepared.as_str(), parts.now.as_str(), parts.moving_parts.len()), ("shins", "shins", 2));
    let stored = leg_way::mark(None, names()).unwrap();
    assert_eq!(stored.prepared, stored.now);
    assert_eq!(stored.moving_parts, names());
    // Neither: no mark; a leg change alone serializes as before.
    assert!(leg_way::mark(Some(("shins".into(), "shins".into())), vec![]).is_none());
    assert!(leg_way::mark(None, vec![]).is_none());
    assert_eq!(serde_json::to_value(leg_way::mark(Some(("ankles".into(), "shins".into())), vec![]).unwrap()).unwrap(), json!({"prepared": "ankles", "now": "shins"}));
}
