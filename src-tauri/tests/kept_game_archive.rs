//! The game archive the app keeps between calls (the clip list, the ability
//! objects) is not held open: while it is kept, another program can open the
//! archive's file for writing, so an update of the game is not refused
//! because the app is running. One test, because the kept archives are shared
//! by the whole process.
use deadlock_desktop::app::Application;
use deadlock_project::{Project, Settings};
use std::path::Path;

const HERO: &str = "models/heroes_wip/test/test.vmdl_c";

fn a_writer_can_open(path: &Path) -> bool {
    std::fs::OpenOptions::new().write(true).open(path).is_ok()
}

#[test]
fn a_kept_game_archive_does_not_hold_the_game_s_file() {
    let temp = tempfile::tempdir().unwrap();
    let app = Application::new(temp.path().join("state")).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures/components_dir.vpk");
    let pak = temp.path().join("pak01_dir.vpk");
    std::fs::copy(&fixture, &pak).unwrap();
    let mut settings = Settings::default();
    settings.pak = pak.display().to_string();
    app.save_settings(&settings).unwrap();
    let mut project = Project::default();
    project.original_model = HERO.into();

    // The clip list is read and kept, with its archive.
    let list = app.motion_catalog(project.clone(), false).unwrap();
    assert!(!list.animations.is_empty());
    assert!(a_writer_can_open(&pak), "the kept clip archive holds the game's file");
    // The kept archive still reads: a new read of the list gives the same rows.
    let again = app.motion_catalog(project.clone(), true).unwrap();
    assert_eq!(serde_json::to_value(&again).unwrap(), serde_json::to_value(&list).unwrap());

    // The ability objects keep an archive of their own, whatever the hero has.
    let _ = app.ability_object_catalog(project.clone(), false);
    assert!(a_writer_can_open(&pak), "the kept object archive holds the game's file");

    // The file is replaced by a changed one (an update of the game): the next call reads the new file.
    let mut changed = std::fs::read(&pak).unwrap();
    changed.extend_from_slice(b"changed");
    let replacement = temp.path().join("replacement");
    std::fs::write(&replacement, changed).unwrap();
    std::fs::rename(&replacement, &pak).unwrap();
    let after = app.motion_catalog(project, false).unwrap();
    assert_eq!(serde_json::to_value(&after).unwrap(), serde_json::to_value(&list).unwrap());
    assert!(a_writer_can_open(&pak));
}
