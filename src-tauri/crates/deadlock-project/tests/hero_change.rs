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
fn the_turn_given_to_the_model_file_stays_as_stored() {
    for turn in [Some(serde_json::json!([0.0, 0.0, 90.0])), Some(serde_json::json!([0.0, 0.0, 0.0])), None] {
        let mut project = prepared();
        if let Some(turn) = &turn { project.preparation_options.values.insert("source_rotation".into(), turn.clone()); }
        project.change_hero("Haze".into(), NEW.into(), Some("C:/Characters/character.blend".into()));
        assert_eq!(project.preparation_options.values.get("source_rotation"), turn.as_ref());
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

const SKIN: &str = "models/heroes_wip/geist/materials/prepared/skin_0ae57f18.vmat";
const MOVED: &str = "models/heroes_staging/haze/materials/prepared/skin_0ae57f18.vmat";
const GAMES: &str = "models/heroes_wip/geist/materials/geist_body.vmat";

/// `prepared` with material choices, changes on top of them and Physics & preview choices.
fn with_choices() -> Project {
    let mut project = prepared();
    project.materials.insert(SKIN.into(), serde_json::from_value(serde_json::json!({"confirmed": true, "textures": {"color": "C:/Characters/chosen.png"}})).unwrap());
    project.customization = serde_json::from_value(serde_json::json!({
        "enabled": true, "model_enabled": true,
        "appearance": {"materials": [{"target": SKIN, "hue": 20.0, "roughness": 0.4}, {"target": GAMES, "hue": 5.0}]},
        "secondary_motion": {"enabled": true, "preset": "automatic", "part_kinds": {"Hair": "hair"}, "tuning": {"hair": {"stiffness": 0.4}}}
    })).unwrap();
    project
}
fn targets(project: &Project) -> Vec<Option<String>> {
    project.customization.appearance.iter().flat_map(|a| a.materials.iter().flatten()).map(|row| row.target.clone()).collect()
}

#[test]
fn the_material_choices_go_to_the_new_heros_folder() {
    let mut project = with_choices();
    let before = project.clone();
    project.change_hero("Haze".into(), NEW.into(), None);
    assert_eq!(project.materials.keys().collect::<Vec<_>>(), [MOVED]);
    assert_eq!(project.materials[MOVED], before.materials[SKIN]);
    // A row on one of the old hero's own materials has no target any more.
    assert_eq!(targets(&project), [Some(MOVED.to_owned()), Some(String::new())]);
    let rows = |p: &Project| p.customization.appearance.as_ref().unwrap().materials.as_ref().unwrap()[0].clone();
    assert_eq!((rows(&project).hue, rows(&project).roughness), (rows(&before).hue, rows(&before).roughness));
    // The first preparation for the new hero reads the report of the one before.
    assert_eq!(project.copied_report, before.preparation_report);
    assert!(project.preparation_report.is_empty());
    project.validate_draft().unwrap();
}

#[test]
fn the_physics_choices_stay_and_a_tested_cloth_setup_goes() {
    for (enabled, tested, after) in [(true, false, Some(true)), (false, false, Some(false)), (false, true, None)] {
        let mut project = with_choices();
        project.customization.secondary_motion.as_mut().unwrap().enabled = Some(enabled);
        project.customization.physics = Some(serde_json::from_value(serde_json::json!({"enabled": tested, "source": "C:/Cloth/tested.vmdl_c", "hero_path": OLD})).unwrap());
        let before = project.customization.secondary_motion.clone().unwrap();
        project.change_hero("Haze".into(), NEW.into(), None);
        let motion = project.customization.secondary_motion.clone().unwrap();
        assert_eq!(motion.enabled, after, "{enabled} {tested}");
        assert_eq!((&motion.tuning, &motion.part_kinds, &motion.preset), (&before.tuning, &before.part_kinds, &before.preset));
        assert_eq!(project.customization.physics.as_ref().unwrap().enabled, Some(false));
        project.validate_draft().unwrap();
    }
}

#[test]
fn a_project_without_such_choices_stays_without() {
    let mut project = prepared();
    project.change_hero("Haze".into(), NEW.into(), None);
    assert!(project.materials.is_empty() && project.textures.is_empty());
    assert!(project.customization.appearance.is_none() && project.customization.secondary_motion.is_none());
    // Never prepared: there is no report to read.
    let mut project = Project::default();
    project.original_model = OLD.into();
    project.change_hero("Haze".into(), NEW.into(), None);
    assert!(project.copied_report.is_empty() && project.materials.is_empty());
}

#[test]
fn a_ready_made_dmx_does_not_carry_the_prepared_models_choices() {
    let mut project = with_choices();
    project.dmx = "C:/Characters/character.dmx".into();
    project.change_hero("Haze".into(), NEW.into(), None);
    assert!(project.materials.is_empty() && project.copied_report.is_empty());
    assert_eq!(targets(&project), [Some(String::new()), Some(String::new())]);
    assert_eq!(project.customization.secondary_motion.unwrap().enabled, Some(false));
}

#[test]
fn a_second_change_before_preparing_still_carries_them_also_into_a_copy() {
    const THIRD: &str = "models/heroes_staging/ivy/ivy.vmdl";
    let first = with_choices();
    let mut project = first.clone();
    project.change_hero("Haze".into(), NEW.into(), None);
    let copy = deadlock_project::hero_copy::copy_for_hero(&project, "Ivy", THIRD, None).project;
    project.change_hero("Ivy".into(), THIRD.into(), None);
    for carried in [&project, &copy] {
        assert_eq!(carried.copied_report, first.preparation_report);
        assert_eq!(carried.materials.keys().collect::<Vec<_>>(), ["models/heroes_staging/ivy/materials/prepared/skin_0ae57f18.vmat"]);
    }
    // Back to the first hero: its material names again.
    project.change_hero("Lady Geist".into(), OLD.into(), None);
    assert_eq!(project.materials, first.materials);
}
