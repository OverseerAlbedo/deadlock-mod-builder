//! Choosing another hero on the same project: a model prepared for the old hero's skeleton is
//! not kept as the model of the new one. The user's own file stays the model and is prepared
//! again; a ready-made DMX the user chose stays as it was.
use deadlock_project::Project;
use std::path::Path;

const OLD: &str = "models/heroes_wip/geist/geist.vmdl";
const NEW: &str = "models/heroes_staging/haze/haze.vmdl";

fn folder() -> &'static Path {
    Path::new("D:/Workspace/prepared-1")
}
fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A project prepared for `OLD`: the prepared outputs as the preparation hands them over.
fn prepared() -> Project {
    let mut project = Project::default();
    project.hero_name = "Lady Geist".into();
    project.original_model = OLD.into();
    project.preparation_source = text(&folder().join("source").join("character.blend"));
    project.preparation_report = text(&folder().join("preparation-report.json"));
    project.preparation_blend = text(&folder().join("prepared.blend"));
    project.dmx = text(&folder().join("prepared.dmx"));
    project.textures = text(&folder().join("textures"));
    project.source_root = text(folder());
    project.mesh_template = text(&folder().join("mesh_mapping.vmdl"));
    project.skeleton_reference = text(&folder().join("skeleton_reference.json"));
    project.expected_dmx_sha256 = "a".repeat(64);
    project
}

#[test]
fn a_prepared_model_is_not_kept_for_another_hero() {
    let mut project = prepared();
    project.change_hero("Haze".into(), NEW.into(), Some("C:/Characters/character.blend".into()));
    assert_eq!((project.hero_name.as_str(), project.original_model.as_str()), ("Haze", NEW));
    // The user's own file is the model again, waiting to be prepared for the new hero.
    assert_eq!(project.preparation_source, "C:/Characters/character.blend");
    for (name, value) in [
        ("dmx", &project.dmx), ("preparation_report", &project.preparation_report), ("preparation_blend", &project.preparation_blend),
        ("textures", &project.textures), ("source_root", &project.source_root), ("mesh_template", &project.mesh_template),
        ("skeleton_reference", &project.skeleton_reference), ("expected_dmx_sha256", &project.expected_dmx_sha256),
    ] {
        assert!(value.is_empty(), "{name} still points at the old hero's preparation: {value}");
    }
    project.validate_draft().unwrap();
}

#[test]
fn the_smoother_hips_choice_stays_as_stored_and_the_other_choices_go() {
    for value in [Some(true), Some(false), None] {
        let mut project = prepared();
        project.preparation_options.values.insert("fit_mode".into(), serde_json::json!("preserve_proportions"));
        for key in ["fit_hip_helpers", "fit_hip_blend", "fit_hip_push"] {
            if let Some(on) = value { project.preparation_options.values.insert(key.into(), serde_json::json!(on)); }
        }
        project.change_hero("Haze".into(), NEW.into(), None);
        assert!(!project.preparation_options.values.contains_key("fit_mode"));
        for key in ["fit_hip_helpers", "fit_hip_blend", "fit_hip_push"] {
            assert_eq!(project.preparation_options.values.get(key), value.map(|on| serde_json::json!(on)).as_ref(), "{key}");
        }
    }
}

#[test]
fn without_the_users_own_file_the_staged_copy_stays_the_model() {
    let mut project = prepared();
    let staged = project.preparation_source.clone();
    project.change_hero("Haze".into(), NEW.into(), None);
    assert_eq!(project.preparation_source, staged);
    assert!(project.dmx.is_empty());
}

#[test]
fn a_texture_folder_the_user_chose_is_kept() {
    let mut project = prepared();
    project.textures = "C:/Characters/textures".into();
    project.change_hero("Haze".into(), NEW.into(), None);
    assert_eq!(project.textures, "C:/Characters/textures");
}

#[test]
fn a_ready_made_dmx_the_user_chose_is_kept() {
    let mut project = Project::default();
    project.original_model = OLD.into();
    project.dmx = "C:/Characters/character.dmx".into();
    project.change_hero("Haze".into(), NEW.into(), None);
    assert_eq!(project.dmx, "C:/Characters/character.dmx");
    // Also after a preparation: a DMX chosen later is not the prepared output.
    let mut project = prepared();
    project.dmx = "C:/Characters/character.dmx".into();
    project.change_hero("Haze".into(), NEW.into(), None);
    assert_eq!(project.dmx, "C:/Characters/character.dmx");
}

#[test]
fn choosing_the_same_hero_again_changes_nothing() {
    let mut project = prepared();
    let before = project.clone();
    project.change_hero("Lady Geist".into(), OLD.into(), Some("C:/Characters/character.blend".into()));
    assert_eq!(serde_json::to_value(&project).unwrap(), serde_json::to_value(&before).unwrap());
}
