//! The physics mode a project holds (`customization.secondary_motion.enabled`,
//! `customization.physics.enabled`): nothing saved stays nothing saved through
//! Open and Save, and Save as, Make a copy for another hero and a customization
//! preset keep the mode that was chosen.
use deadlock_project::hero_copy::copy_for_hero;
use deadlock_project::presets::OutfitPreset;
use deadlock_project::save_copy::copy_for_save_as;
use deadlock_project::Project;
use serde_json::{json, Value};

const HERO: &str = "models/heroes_staging/sample/sample.vmdl";

fn project(customization: Value) -> Project {
    serde_json::from_value(json!({"name": "Sample", "original_model": HERO, "customization": customization})).unwrap()
}
fn automatic(p: &Project) -> Option<bool> {
    p.customization.secondary_motion.as_ref().and_then(|m| m.enabled)
}

/// A project with no physics choice saved: Open and Save add none.
#[test]
fn a_project_with_nothing_saved_keeps_nothing_through_open_and_save() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("sample.dmb.json");
    let mut first = project(json!({}));
    first.save(&path).unwrap();
    let saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let mut opened = Project::load(&path).unwrap();
    assert_eq!(automatic(&opened), None);
    assert!(opened.customization.physics.as_ref().and_then(|p| p.enabled).is_none());
    opened.save(&path).unwrap();
    let again: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(again, saved);
    let customization = again.get("customization").cloned().unwrap_or(Value::Null);
    assert!(customization.get("secondary_motion").is_none() && customization.get("physics").is_none(), "{customization}");
}

/// Each mode as it was chosen, through Save as, Make a copy and a preset.
#[test]
fn save_as_a_copy_for_another_hero_and_a_preset_keep_the_chosen_mode() {
    let folder = tempfile::tempdir().unwrap();
    for (name, customization, expected) in [
        ("automatic", json!({"enabled": true, "model_enabled": true, "secondary_motion": {"enabled": true, "preset": "automatic"}}), Some(true)),
        ("preserve", json!({"enabled": true, "model_enabled": true, "secondary_motion": {"enabled": false}, "physics": {"enabled": false}}), Some(false)),
        ("nothing saved", json!({}), None),
    ] {
        let source = project(customization);
        assert_eq!(automatic(&copy_for_save_as(&source, None).project), expected, "Save as, {name}");
        assert_eq!(automatic(&copy_for_hero(&source, "Other", "models/heroes_staging/other/other.vmdl", None).project), expected, "copy for another hero, {name}");
        let preset = folder.path().join(format!("{}.json", name.replace(' ', "-")));
        OutfitPreset::save(&source, &preset, name).unwrap();
        let applied = OutfitPreset::load(&preset).unwrap().apply(&project(json!({}))).unwrap();
        assert_eq!(automatic(&applied), expected, "preset, {name}");
    }
}
