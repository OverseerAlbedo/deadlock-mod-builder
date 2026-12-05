//! Opening a JSON file that is not a project: the reader refuses it instead of opening
//! it as an empty project (a Save would then write a project over that file).
use deadlock_project::{presets::OutfitPreset, Error, Project};
use std::fs;

fn open(name: &str, bytes: &[u8]) -> deadlock_project::Result<Project> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(name);
    fs::write(&path, bytes).unwrap();
    Project::load(&path)
}

#[test]
fn a_json_object_without_any_key_of_a_project_is_refused() {
    for (name, bytes) in [
        ("other.json", br#"{"hello": "not a project"}"#.as_slice()),
        // Nothing the app ever saved: a saved project always carries every key.
        ("empty.json", b"{}".as_slice()),
        // Another program's preset file.
        ("preset.json", br#"{"kind": "outfit-preset", "colors": [{"part": "body", "color": "ff0000"}]}"#.as_slice()),
        // A step timing report of the app.
        ("timing.json", br#"{"schema_version": 1, "operation": "Open project", "run_id": "x", "steps": [], "events": []}"#.as_slice()),
    ] {
        let error = open(name, bytes).expect_err(name);
        assert!(matches!(error, Error::Json(_)), "{name}: {error:?}");
    }
}

#[test]
fn an_outfit_preset_is_not_opened_as_a_project() {
    // A preset shares a few key names with a project (name, schema, hero): its format tells it apart.
    let mut project = Project::default();
    project.original_model = "models/heroes/example/example.vmdl".into();
    project.hero_name = "Example".into();
    let preset = OutfitPreset::capture(&project, "Outfit one").unwrap();
    let error = open("outfit.json", &serde_json::to_vec_pretty(&preset).unwrap()).expect_err("a preset is not a project");
    assert!(matches!(error, Error::Json(_)), "{error:?}");
}

#[test]
fn a_brand_new_project_saved_as_it_is_opens_again() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("new.dmb.json");
    let mut project = Project::default();
    project.save(&path).unwrap();
    let opened = Project::load(&path).unwrap();
    assert_eq!(opened.id, project.id);
}

#[test]
fn an_older_project_with_few_keys_still_opens() {
    // Files of earlier versions hold fewer keys; the ones they hold are a project's own.
    let opened = open("old.dmb.json", br#"{"id": "0123456789abcdef0123456789abcdef", "name": "old_project"}"#).unwrap();
    assert_eq!(opened.name, "old_project");
}

#[test]
fn the_separate_parts_switched_off_are_saved_only_when_there_are_some() {
    // An earlier version's file has no `own_parts`: it opens, and is saved again without it.
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("old.dmb.json");
    fs::write(&path, br#"{"id": "0123456789abcdef0123456789abcdef", "name": "old_project"}"#).unwrap();
    let mut project = Project::load(&path).unwrap();
    assert!(project.own_parts.is_empty());
    project.save(&path).unwrap();
    assert!(!fs::read_to_string(&path).unwrap().contains("own_parts"));
    // A switched-off part is saved and read back.
    project.own_parts.insert("model".into(), [("hat".to_owned(), false)].into());
    project.save(&path).unwrap();
    assert_eq!(Project::load(&path).unwrap().own_parts, project.own_parts);
    // A file holding only that key is a project's.
    assert!(open("parts.dmb.json", br#"{"own_parts": {"model": {"hat": false}}}"#).is_ok());
}
