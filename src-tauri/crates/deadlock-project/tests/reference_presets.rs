//! The two reference presets of Physics & preview (shown as Reference hair and cloth and Tuned Haze
//! conversion) keep the keys projects have always saved: a project saved with either one loads, passes
//! the checks and is saved again with the same key.
use deadlock_project::customization::{is_reference_preset, REFERENCE_PRESET, TUNED_HAZE_PRESET};
use deadlock_project::Project;
use serde_json::{json, Value};

/// A saved project whose automatic motion uses the preset `key`, written as earlier versions wrote it.
fn saved_with(folder: &std::path::Path, key: &str) -> std::path::PathBuf {
    let mut project = Project::default();
    project.name = "Sample".into();
    project.hero_name = "Haze".into();
    project.original_model = "models/heroes_staging/haze/haze.vmdl".into();
    let mut value = serde_json::to_value(&project).unwrap();
    value["customization"]["enabled"] = json!(true);
    value["customization"]["secondary_motion"] = json!({ "enabled": true, "preset": key });
    let path = folder.join("saved.dmb.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    path
}

#[test]
fn the_saved_keys_are_the_ones_earlier_versions_wrote() {
    assert_eq!(REFERENCE_PRESET, "tangtang_reference");
    assert_eq!(TUNED_HAZE_PRESET, "tangtang_r2");
    assert!(is_reference_preset(Some("tangtang_reference")) && is_reference_preset(Some("tangtang_r2")));
    assert!(!is_reference_preset(Some("automatic")) && !is_reference_preset(None));
}

#[test]
fn a_project_saved_with_either_reference_preset_loads_and_saves_it_unchanged() {
    for key in ["tangtang_reference", "tangtang_r2"] {
        let folder = tempfile::tempdir().unwrap();
        let mut project = Project::load(&saved_with(folder.path(), key)).unwrap();
        let motion = project.customization.secondary_motion.as_ref().unwrap();
        assert_eq!(motion.preset.as_deref(), Some(key));
        project.customization.validate().unwrap();
        let again = folder.path().join("again.dmb.json");
        project.save(&again).unwrap();
        let saved: Value = serde_json::from_slice(&std::fs::read(&again).unwrap()).unwrap();
        assert_eq!(saved["customization"]["secondary_motion"]["preset"], json!(key), "{key}");
        assert_eq!(Project::load(&again).unwrap().customization.secondary_motion.unwrap().preset.as_deref(), Some(key));
    }
}

#[test]
fn another_preset_word_is_still_refused() {
    let folder = tempfile::tempdir().unwrap();
    let project = Project::load(&saved_with(folder.path(), "reference_hair_and_cloth"));
    let refused = match project {
        Err(error) => error.to_string(),
        Ok(project) => project.customization.validate().unwrap_err().to_string(),
    };
    assert!(refused.contains("Unknown secondary motion preset"), "{refused}");
}
