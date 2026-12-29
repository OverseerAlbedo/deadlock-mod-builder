//! Where a name picture's file is saved: like every other file of the user's, relative to the project.
use deadlock_project::{name_pictures::NamePictureRow, Project};
use std::fs;

const TARGET: &str = "panorama/images/heroes/hero_names/sample.vsvg_c";
fn with(source: &str) -> Project {
    let mut project = Project::default();
    project.customization.name_pictures = Some(vec![NamePictureRow { target: TARGET.into(), enabled: true, source: source.into(), original_sha256: None, layout: None }]);
    project
}
fn source(project: &Project) -> String {
    project.customization.name_pictures.as_ref().unwrap()[0].source.clone()
}

#[test]
fn a_name_picture_moves_with_the_project_folder() {
    let temp = tempfile::tempdir().unwrap();
    let (first, second) = (temp.path().join("first"), temp.path().join("second"));
    fs::create_dir_all(first.join("art")).unwrap();
    fs::write(first.join("art/name.svg"), "<svg/>").unwrap();
    // The file as it is chosen: its full path, on Windows with the long-path prefix.
    let chosen = fs::canonicalize(first.join("art/name.svg")).unwrap();
    with(chosen.to_str().unwrap()).save(&first.join("a.dmb.json")).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(first.join("a.dmb.json")).unwrap()).unwrap();
    assert_eq!(saved["customization"]["name_pictures"][0]["source"].as_str().unwrap().replace('\\', "/"), "art/name.svg");
    fs::rename(&first, &second).unwrap();
    let moved = source(&Project::load(&second.join("a.dmb.json")).unwrap());
    assert!(!moved.starts_with(r"\\?\"), "{moved}");
    assert_eq!(fs::canonicalize(moved).unwrap(), fs::canonicalize(second.join("art/name.svg")).unwrap());
}

/// A project saved with the full path still loads, and the picture the app keeps for a traced PNG
/// stays where it is when the project moves.
#[test]
fn a_full_path_is_read_and_the_apps_own_picture_keeps_it() {
    let temp = tempfile::tempdir().unwrap();
    let kept = temp.path().join("state/name-pictures");
    fs::create_dir_all(&kept).unwrap();
    fs::create_dir_all(temp.path().join("work")).unwrap();
    fs::write(kept.join("logo-0123456789ab.svg"), "<svg/>").unwrap();
    let full = fs::canonicalize(kept.join("logo-0123456789ab.svg")).unwrap().to_str().unwrap().to_owned();
    let file = temp.path().join("work/a.dmb.json");
    with(&full).save(&file).unwrap();
    assert_eq!(source(&Project::load(&file).unwrap()), full);
    fs::create_dir_all(temp.path().join("other/deeper")).unwrap();
    let moved = temp.path().join("other/deeper/a.dmb.json");
    fs::rename(&file, &moved).unwrap();
    assert_eq!(source(&Project::load(&moved).unwrap()), full);
    // As an earlier version saved a file of the user's.
    let own = temp.path().join("work/name.svg");
    fs::write(&own, "<svg/>").unwrap();
    let own = fs::canonicalize(own).unwrap().to_str().unwrap().to_owned();
    let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&moved).unwrap()).unwrap();
    old["customization"]["name_pictures"][0]["source"] = own.clone().into();
    fs::write(&file, serde_json::to_vec(&old).unwrap()).unwrap();
    assert_eq!(source(&Project::load(&file).unwrap()), own);
}
