//! Settings → Appearance: Language, Default fit for new models and Load 3D previews automatically.
use deadlock_project::{Settings, DEFAULT_FIT_MODES};
use std::fs;

#[test]
fn a_settings_file_without_the_new_fields_means_preserve_source_proportions_and_no_automatic_previews() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    // A settings file from 0.13.0: none of the new fields.
    fs::write(&path, r#"{"workspace":"C:/Work","theme":"violet","keep_backups":2}"#).unwrap();
    let settings = Settings::load(&path).unwrap();
    assert_eq!(settings.default_fit_mode, "preserve_proportions");
    assert_eq!(settings.default_fit(), "preserve_proportions");
    assert!(!settings.auto_previews);
    // The other fields are read as before.
    assert_eq!((settings.workspace.as_str(), settings.theme.as_str(), settings.keep_backups), ("C:/Work", "violet", 2));
    let fresh = Settings::default();
    assert_eq!((fresh.default_fit_mode.as_str(), fresh.auto_previews), ("preserve_proportions", false));
}

#[test]
fn both_settings_survive_a_save_and_a_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let settings = Settings { default_fit_mode: "match_target".into(), auto_previews: true, ..Default::default() };
    settings.save(&path).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["default_fit_mode"], "match_target");
    assert_eq!(saved["auto_previews"], true);
    let loaded = Settings::load(&path).unwrap();
    assert_eq!(loaded, settings);
    assert_eq!(loaded.default_fit(), "match_target");
}

#[test]
fn an_unknown_default_fit_loads_and_falls_back_to_preserve_source_proportions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, r#"{"default_fit_mode":"something_else","auto_previews":true}"#).unwrap();
    let settings = Settings::load(&path).unwrap();
    assert_eq!(settings.default_fit(), "preserve_proportions");
    assert!(settings.auto_previews);
    assert_eq!(DEFAULT_FIT_MODES, ["preserve_proportions", "match_target"]);
}

#[test]
fn a_settings_file_without_a_language_means_not_chosen_yet() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    // A settings file written before the language field existed.
    fs::write(&path, r#"{"workspace":"C:/Work","theme":"mint","default_fit_mode":"match_target","auto_previews":true}"#).unwrap();
    let settings = Settings::load(&path).unwrap();
    assert_eq!(settings.language, "");
    assert_eq!((settings.workspace.as_str(), settings.theme.as_str(), settings.default_fit(), settings.auto_previews), ("C:/Work", "mint", "match_target", true));
    assert_eq!(Settings::default().language, "");
}

#[test]
fn the_language_survives_a_save_and_a_load_and_an_unknown_one_is_kept_as_written() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let settings = Settings { language: "zh-CN".into(), ..Default::default() };
    settings.save(&path).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["language"], "zh-CN");
    assert_eq!(Settings::load(&path).unwrap(), settings);
    // The page decides what an unknown tag means (English); loading never fails on it.
    fs::write(&path, r#"{"language":"xx-YY"}"#).unwrap();
    assert_eq!(Settings::load(&path).unwrap().language, "xx-YY");
}

/// Settings → Appearance → Arms for new models: the model's own arms unless
/// "fitted" is saved; an older settings file has none and means the own arms.
#[test]
fn arms_for_new_models_default_to_the_models_own_arms_and_survive_a_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, r#"{"workspace":"C:/Work","default_fit_mode":"match_target"}"#).unwrap();
    let settings = Settings::load(&path).unwrap();
    assert_eq!((settings.default_arms.as_str(), settings.default_arms()), ("own", "own"));
    assert_eq!(Settings::default().default_arms(), "own");
    let fitted = Settings { default_arms: "fitted".into(), ..Default::default() };
    fitted.save(&path).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["default_arms"], "fitted");
    assert_eq!(Settings::load(&path).unwrap().default_arms(), "fitted");
    fs::write(&path, r#"{"default_arms":"something_else"}"#).unwrap();
    assert_eq!(Settings::load(&path).unwrap().default_arms(), "own");
    assert_eq!(deadlock_project::DEFAULT_ARMS, ["own", "fitted"]);
}

/// Settings → General → Breast motion for new models: off unless on is saved; a
/// settings file from before the choice has none and means off.
#[test]
fn breast_motion_for_new_models_is_off_unless_saved_on_and_survives_a_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, r#"{"workspace":"C:/Work","default_arms":"fitted"}"#).unwrap();
    assert!(!Settings::load(&path).unwrap().default_breast_motion);
    assert!(!Settings::default().default_breast_motion);
    let on = Settings { default_breast_motion: true, ..Default::default() };
    on.save(&path).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["default_breast_motion"], true);
    assert!(Settings::load(&path).unwrap().default_breast_motion);
    let off = Settings { default_breast_motion: false, ..Default::default() };
    off.save(&path).unwrap();
    assert!(!Settings::load(&path).unwrap().default_breast_motion);
}

/// A settings file as 0.14.6 wrote it (every field it had, a custom theme and
/// a chosen language): every value loads, and a save writes the same values
/// back, so nothing chosen there is lost or changed by the update. 0.14.6 had
/// no Arms for new models: it reads as the model's own arms ("own", the new
/// default); it had no theme layer, 3D view backdrop or Breast motion for new
/// models (off) either. Those are the
/// fields a save adds, each with its default.
#[test]
fn a_settings_file_of_0_14_6_loads_and_saves_back_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let earlier = serde_json::json!({
        "steam": "D:/Steam", "deadlock": "D:/Steam/steamapps/common/Deadlock",
        "pak": "D:/Steam/steamapps/common/Deadlock/game/citadel/pak01_dir.vpk",
        "csdk": "D:/Tools/CSDK", "resourcecompiler": "D:/Tools/CSDK/game/bin/win64/resourcecompiler.exe",
        "cswin": "", "cswin_resourcecompiler": "", "model_backend": "auto", "model_game": "", "model_format": "auto",
        "optional_cs2": "", "source2viewer": "D:/Tools/Source2Viewer-CLI.exe", "vpk_tool": "", "vpk_backend": "builtin",
        "ag2_adapter": "", "workspace": "D:/Mods/Workspace", "last_project": "D:/Mods/sample.dmb.json",
        "blender": "D:/Tools/Blender/blender.exe", "keep_backups": 3, "keep_previous_preparation": false,
        "clear_build_data_after_build": true, "theme": "custom-1700000000000",
        "custom_themes": [{"id": "custom-1700000000000", "name": "Sample", "icon": "mint",
            "base": {"accent": "#c08040", "background": "#101418", "text": "#e8e8e8"},
            "tokens": {"accent": "#c08040", "background": "#101418", "text": "#e8e8e8", "hue": "30"}}],
        "default_fit_mode": "match_target", "auto_previews": true, "language": "zh-CN"
    });
    fs::write(&path, serde_json::to_vec_pretty(&earlier).unwrap()).unwrap();
    let settings = Settings::load(&path).unwrap();
    assert_eq!((settings.theme.as_str(), settings.language.as_str(), settings.workspace.as_str()), ("custom-1700000000000", "zh-CN", "D:/Mods/Workspace"));
    assert_eq!((settings.keep_backups, settings.keep_previous_preparation, settings.clear_build_data_after_build), (3, false, true));
    assert_eq!((settings.default_arms.as_str(), settings.default_arms()), ("own", "own"));
    settings.save(&path).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let mut expected = earlier.clone();
    expected["default_arms"] = serde_json::json!("own");
    // The layer behind the pages, the 3D view backdrop and Breast motion for new models came later as well: their defaults are added.
    for (key, value) in [("default_breast_motion", serde_json::json!(false)), ("theme_effect", serde_json::json!(true)), ("theme_effect_strength", serde_json::json!("quiet")), ("theme_effect_motion", serde_json::json!(true)), ("theme_gradient", serde_json::json!(true)), ("view_backdrop", serde_json::json!(""))] {
        expected[key] = value;
    }
    assert_eq!(saved, expected, "the same fields with the same values, and the own arms and the theme layer defaults added");
}

#[test]
fn the_layer_behind_the_pages_and_the_3d_view_backdrop_start_on_quiet_moving_and_following_the_theme() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    // A settings file from before these choices: the defaults of a new user.
    fs::write(&path, r#"{"theme":"indigo-hour"}"#).unwrap();
    let settings = Settings::load(&path).unwrap();
    assert!(settings.theme_effect && settings.theme_effect_motion && settings.theme_gradient);
    assert_eq!((settings.theme_effect_strength.as_str(), settings.view_backdrop.as_str()), ("quiet", ""));
    assert_eq!(Settings::default(), Settings { theme: "original".into(), ..settings.clone() });
    // Saved and read back.
    let changed = Settings { theme_effect: false, theme_effect_strength: "clear".into(), theme_effect_motion: false, theme_gradient: false, view_backdrop: "light".into(), ..settings };
    changed.save(&path).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!((saved["theme_effect"].clone(), saved["theme_effect_strength"].clone(), saved["view_backdrop"].clone()), (false.into(), "clear".into(), "light".into()));
    assert_eq!(Settings::load(&path).unwrap(), changed);
}
