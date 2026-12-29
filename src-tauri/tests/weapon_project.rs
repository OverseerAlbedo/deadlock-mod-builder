//! The weapon project of a hero whose gun is a model of its own, from the path that the pages ask
//! for (`fixtures/weapon-model-paths.json`, which `src/components/weaponModelPath.test.tsx` holds
//! the pages to) to the saved project.
use deadlock_core::safety;
use deadlock_desktop::app::Application;
use deadlock_project::{ModelInputMode, Project, Settings};
use std::path::Path;

#[derive(serde::Deserialize)]
struct Paths {
    /// The hero's model as the game archive holds it.
    hero: String,
    /// The gun model as the game archive holds it.
    listed: String,
    /// The gun model as `discover_weapon_models` gives it to the pages.
    offered: String,
    /// The gun model as the pages ask `select_hero` for it.
    asked: String,
}
fn paths() -> Paths {
    serde_json::from_str(include_str!("fixtures/weapon-model-paths.json")).unwrap()
}
fn app(folder: &Path, models: &[&str]) -> Application {
    let app = Application::new(folder.join("state")).unwrap();
    let tree = folder.join("tree");
    for path in models {
        safety::atomic_write(&tree.join(path), b"sample").unwrap();
    }
    let pak = folder.join("pak18_dir.vpk");
    let names: Vec<String> = models.iter().map(|path| path.to_string()).collect();
    deadlock_vpk::write_vpk(&tree, &names, &pak, None, 2, &mut || Ok(())).unwrap();
    let mut settings = Settings::default();
    settings.pak = pak.display().to_string();
    app.save_settings(&settings).unwrap();
    app
}

#[test]
fn the_gun_model_that_the_pages_ask_for_is_one_of_the_game() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths();
    let app = app(temp.path(), &[&paths.hero, &paths.listed]);
    let mut parent = Project::default();
    parent.original_model = paths.hero.clone();
    let offered = app.discover_weapon_models(parent).unwrap();
    assert_eq!(offered.iter().map(|gun| gun.path.as_str()).collect::<Vec<_>>(), [paths.offered.as_str()]);
    // Whichever way it is written, the project holds the path of the game archive.
    for asked in [paths.asked.clone(), paths.listed.clone(), paths.asked.to_uppercase()] {
        let project = app.select_hero(Project::default(), &asked).unwrap_or_else(|error| panic!("{asked}: {} {}", error.message, error.details));
        assert_eq!(project.original_model, paths.listed, "{asked}");
    }
    for missing in ["", "models/heroes_wip/sample/other_gun.vmdl", "models/heroes_wip/sample/sample_gun", "../sample_gun.vmdl"] {
        assert_eq!(app.select_hero(Project::default(), missing).unwrap_err().message, "Select an existing game model", "{missing}");
    }
}

/// What the pages add to the chosen model (`WeaponModels.tsx`, `SeparateGun.tsx`) is in the saved
/// file and in the project opened from it, whose first check reads the turn from there.
#[test]
fn a_weapon_project_keeps_the_turn_of_the_character_it_was_made_for() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths();
    let app = app(temp.path(), &[&paths.hero, &paths.listed]);
    let mut project = app.select_hero(Project::default(), &paths.asked).unwrap();
    project.name = "sample_weapon".into();
    project.model_input_mode = ModelInputMode::Weapon;
    let source = temp.path().join("sample.blend");
    std::fs::write(&source, b"sample").unwrap();
    project.preparation_source = source.display().to_string();
    project.preparation_options.values.insert("source_rotation".into(), serde_json::json!([0, 0, 90]));
    let file = temp.path().join("sample_weapon.dmb.json");
    app.save_project(&file, project).unwrap();
    let opened = app.open_project(&file).unwrap().project;
    assert_eq!((opened.original_model.as_str(), opened.model_input_mode), (paths.listed.as_str(), ModelInputMode::Weapon));
    assert_eq!(opened.preparation_options.values.get("source_rotation"), Some(&serde_json::json!([0, 0, 90])));
    opened.validate_action().unwrap();
}

/// "Or enter a weapon model path": the link keeps the path as it was typed.
#[test]
fn a_gun_model_typed_in_other_letters_is_linked_and_saved() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths();
    let app = app(temp.path(), &[&paths.hero, &paths.listed]);
    let typed = paths.asked.to_uppercase();
    assert!(app.select_hero(Project::default(), &typed).is_ok());
    let mut parent = Project::default();
    parent.original_model = paths.hero.clone();
    let link = serde_json::json!({"enabled": true, "variants": [{"enabled": true, "model": typed, "project": "C:/files/gun.dmb.json"}]});
    parent.customization.equipment = Some(serde_json::from_value(link).unwrap());
    app.save_project(&temp.path().join("character.dmb.json"), parent.clone()).unwrap();
    // The same model in another spelling is still one model.
    let rows = parent.customization.equipment.as_mut().unwrap().variants.as_mut().unwrap();
    let mut second = rows[0].clone();
    second.model = Some(paths.listed.clone());
    rows.push(second);
    let refused = app.save_project(&temp.path().join("character.dmb.json"), parent).unwrap_err();
    assert!(refused.to_string().contains("Choose only one project for each alternate model.") || format!("{refused:?}").contains("Choose only one project"), "{refused:?}");
}

/// The hero of a project and the one asked for are the same one in any spelling that `select_hero` takes.
#[test]
fn a_copy_is_for_another_hero_however_the_model_is_written() {
    let temp = tempfile::tempdir().unwrap();
    let paths = paths();
    let other = "models/heroes_wip/other/other.vmdl_c";
    let app = app(temp.path(), &[&paths.hero, other]);
    let plain = |path: &str| path.strip_suffix("_c").unwrap().to_owned();
    let mut project = Project::default();
    project.name = "Sample".into();
    for held in [paths.hero.clone(), plain(&paths.hero), paths.hero.to_uppercase()] {
        project.original_model = held.clone();
        for asked in [paths.hero.clone(), plain(&paths.hero)] {
            let error = app.copy_for_hero(project.clone(), &asked).expect_err(&format!("{held} for {asked}"));
            assert_eq!(error.message, "Choose another hero", "{held} for {asked}");
        }
        for asked in [other.to_owned(), plain(other), other.to_uppercase()] {
            let copy = app.copy_for_hero(project.clone(), &asked).unwrap_or_else(|error| panic!("{asked}: {}", error.message));
            assert_eq!(copy.project.original_model, other, "{asked}");
        }
    }
}
