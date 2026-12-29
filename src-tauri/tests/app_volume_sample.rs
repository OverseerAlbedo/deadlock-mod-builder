//! Settings → App volume's test sound: one of Mina's voice lines from the game archive set in
//! Settings, decoded as Extras → Sounds decodes a game sound. Read-only and lease-free; without a
//! game archive, or without the line, it is refused and nothing else changes.
use deadlock_components::audio;
use deadlock_core::{safety, CancellationToken};
use deadlock_desktop::app::Application;
use deadlock_desktop::catalogs::{app_volume_sample_target, APP_VOLUME_SAMPLE};
use deadlock_project::Settings;
use std::path::{Path, PathBuf};

fn sound() -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures");
    std::fs::read(root.join("sound-data.bin")).unwrap()
}
fn unpack(raw: Vec<u8>) -> (serde_json::Value, Vec<u8>) {
    let len = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
    (serde_json::from_slice(&raw[4..4 + len]).unwrap(), raw[4 + len..].to_vec())
}
/// A game archive holding `files` (each the same sound), set in the app's settings.
fn game(temp: &Path, name: &str, files: &[&str]) -> (Application, PathBuf) {
    let app = Application::new(temp.join(format!("state-{name}"))).unwrap();
    let tree = temp.join(format!("tree-{name}"));
    for file in files {
        safety::atomic_write(&tree.join(file), &sound()).unwrap();
    }
    let pak = temp.join(format!("{name}_dir.vpk"));
    let list: Vec<String> = files.iter().map(|f| f.to_string()).collect();
    deadlock_vpk::write_vpk(&tree, &list, &pak, None, 2, &mut || Ok(())).unwrap();
    app.save_settings(&Settings { pak: pak.display().to_string(), ..Default::default() }).unwrap();
    (app, pak)
}

#[test]
fn the_named_line_comes_first_else_the_first_line_in_minas_folder() {
    let named = APP_VOLUME_SAMPLE;
    assert_eq!(
        app_volume_sample_target(["sounds/vo/vampirebat/vampirebat_angry_01.vsnd_c", named, "sounds/vo/vampirebat/vampirebat_select_02.vsnd_c"]),
        Some(named.to_owned())
    );
    assert_eq!(
        app_volume_sample_target(["sounds/vo/haze/haze_select_01.vsnd_c", "sounds/vo/vampirebat/vampirebat_angry_01.vsnd_c", "sounds/vo/vampirebat/vampirebat_happy_01.vsnd_c"]),
        Some("sounds/vo/vampirebat/vampirebat_angry_01.vsnd_c".to_owned())
    );
    // Only sounds directly in her voice folder; another hero's line is never taken.
    assert_eq!(
        app_volume_sample_target(["sounds/vo/vampirebat/sub/vampirebat_x.vsnd_c", "sounds/vo/vampirebat/notes.txt", "sounds/vo/haze/haze_select_01.vsnd_c"]),
        None
    );
    assert_eq!(app_volume_sample_target(std::iter::empty::<&str>()), None);
}

#[test]
fn the_test_sound_is_the_game_line_decoded_as_extras_does_without_a_lease() {
    let temp = tempfile::tempdir().unwrap();
    let (app, pak) = game(temp.path(), "pak03", &["sounds/vo/haze/haze_select_01.vsnd_c", APP_VOLUME_SAMPLE]);
    let before = std::fs::read(&pak).unwrap();
    let timings = serde_json::to_value(app.get_timings()).unwrap();
    let (head, wave) = unpack(app.app_volume_sample().unwrap());
    assert_eq!(head["mime_type"], "audio/wav");
    assert_eq!(head["details"]["target"], APP_VOLUME_SAMPLE);
    assert_eq!(wave, audio::preview_audio(&sound(), &CancellationToken::new()).unwrap());
    // Read-only and lease-free; the archive is untouched and no project or Extras catalog is needed.
    assert!(!app.is_busy());
    assert_eq!(serde_json::to_value(app.get_timings()).unwrap(), timings);
    assert_eq!(std::fs::read(&pak).unwrap(), before);
}

#[test]
fn without_the_game_or_her_lines_the_test_sound_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let app = Application::new(temp.path().join("state")).unwrap();
    app.save_settings(&Settings::default()).unwrap();
    let error = app.app_volume_sample().unwrap_err();
    assert_eq!(error.message, "Choose the original game VPK in Settings");
    let (app, _) = game(temp.path(), "pak02", &["sounds/vo/haze/haze_select_01.vsnd_c"]);
    let error = app.app_volume_sample().unwrap_err();
    assert_eq!(error.message, "This game asset is missing");
    assert!(!app.is_busy());
}
