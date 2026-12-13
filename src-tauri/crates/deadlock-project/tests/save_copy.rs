//! "Save as…" to another file: the copy has its own id, keeps every choice of the project,
//! points at nothing in the first project's workspace folder but the report its first
//! preparation reads, and leaves the first project untouched.
use deadlock_project::save_copy::{copy_for_save_as, in_project_folder};
use deadlock_project::{MaterialChoices, MeshMapping, Project};
use serde_json::{json, Value};

const HERO: &str = "models/heroes_staging/haze/haze.vmdl";

/// Every string in `value` (keys too) that names `id`.
fn naming(value: &Value, id: &str, at: &str, found: &mut Vec<String>) {
    match value {
        Value::String(text) if text.contains(id) => found.push(at.to_owned()),
        Value::Array(items) => items.iter().enumerate().for_each(|(i, item)| naming(item, id, &format!("{at}/{i}"), found)),
        Value::Object(map) => map.iter().for_each(|(key, item)| {
            if key.contains(id) { found.push(format!("{at}/{key} (key)")); }
            naming(item, id, &format!("{at}/{key}"), found);
        }),
        _ => {}
    }
}

/// A project prepared in `workspace/<id>`, with its user's own model file beside it.
fn prepared(folder: &std::path::Path) -> (Project, String) {
    let mut project = Project::default();
    project.name = "Sample".into();
    project.hero_name = "Haze".into();
    project.original_model = HERO.into();
    let root = folder.join("workspace").join(&project.id);
    let run = root.join("humanoid_preparation").join("run");
    let out = run.join("prepared-1");
    let own = folder.join("model.fbx");
    std::fs::write(&own, b"model").unwrap();
    let at = |path: std::path::PathBuf| path.to_str().unwrap().to_owned();
    project.preparation_source = at(run.join("source").join("model.fbx"));
    project.preparation_blend = at(out.join("prepared.blend"));
    project.preparation_report = at(out.join("report.json"));
    project.dmx = at(out.join("model.dmx"));
    project.textures = at(out.join("textures"));
    project.source_root = at(out.clone());
    project.mesh_template = at(out.join("mesh_mapping.vmdl"));
    project.skeleton_reference = at(out.join("skeleton_reference.json"));
    project.imported_source = at(root.join("base").join("haze.vmdl"));
    project.original_compiled = at(root.join("original-compiled").join("haze.vmdl_c"));
    project.expected_dmx_sha256 = "a".repeat(64);
    project.meshes.insert("body".into(), MeshMapping::One("body".into()));
    project.mesh_pieces.insert("body".into(), [("gun:weapon".to_owned(), false)].into());
    project.review_lods = true;
    project.vpk_number = 23;
    project.preparation_options.values.insert("fit_mode".into(), json!("lift"));
    project.preparation_options.values.insert("mapping".into(), json!({"pelvis": "Hips"}));
    let auto: MaterialChoices = serde_json::from_value(json!({"textures": {"color": at(out.join("textures").join("body.png"))}})).unwrap();
    let mine: MaterialChoices = serde_json::from_value(json!({"confirmed": true, "textures": {"color": at(folder.join("chosen.png"))}})).unwrap();
    project.materials.insert("models/heroes_staging/haze/materials/prepared/body_0123abcd.vmat".into(), auto);
    project.materials.insert("models/heroes_staging/haze/materials/prepared/hair_89abcdef.vmat".into(), mine);
    project.customization = serde_json::from_value(json!({"audio": [{"target": "sounds/haze/a.vsnd_c", "source": at(folder.join("a.wav"))}]})).unwrap();
    (project, at(own))
}

#[test]
fn the_copy_has_its_own_id_and_points_at_no_prepared_file_of_the_first() {
    let folder = tempfile::tempdir().unwrap();
    let (first, own) = prepared(folder.path());
    let before = serde_json::to_string(&first).unwrap();
    let saved = copy_for_save_as(&first, Some(own.clone()));
    let copy = saved.project;
    assert!(saved.prepare_again);
    assert_ne!(copy.id, first.id);
    copy.validate_draft().unwrap();
    first.validate_draft().unwrap();
    // Nothing prepared is kept; the model is the user's own file again.
    for (name, value) in [("dmx", &copy.dmx), ("blend", &copy.preparation_blend), ("report", &copy.preparation_report),
        ("textures", &copy.textures), ("source_root", &copy.source_root), ("mesh_template", &copy.mesh_template),
        ("skeleton_reference", &copy.skeleton_reference), ("imported_source", &copy.imported_source),
        ("original_compiled", &copy.original_compiled), ("expected_dmx_sha256", &copy.expected_dmx_sha256)] {
        assert!(value.is_empty(), "{name}: {value}");
    }
    assert_eq!(copy.preparation_source, own);
    assert!(copy.meshes.is_empty() && !copy.review_lods);
    // The report is only read, once, by the copy's first preparation (material choices carry over).
    assert_eq!(copy.copied_report, first.preparation_report);
    // Every other path into the first project's folder is gone: what still names it is the report
    // and the image the first preparation picked by itself (the copy's preparation replaces it).
    let mut found = Vec::new();
    naming(&serde_json::to_value(&copy).unwrap(), &first.id, "", &mut found);
    found.sort();
    assert_eq!(found, ["/copied_report", "/materials/models/heroes_staging/haze/materials/prepared/body_0123abcd.vmat/textures/color"]);
    // The project's own choices for this hero stay.
    assert_eq!((copy.name.as_str(), copy.hero_name.as_str(), copy.original_model.as_str()), ("Sample", "Haze", HERO));
    assert_eq!(copy.preparation_options, first.preparation_options);
    assert_eq!(copy.customization, first.customization);
    assert_eq!(copy.materials.len(), 2);
    assert_eq!(copy.mesh_pieces, first.mesh_pieces);
    assert_eq!(copy.vpk_number, 23);
    // The first project is not changed.
    assert_eq!(serde_json::to_string(&first).unwrap(), before);
}

#[test]
fn the_copy_points_at_the_staged_model_only_when_the_users_own_file_is_gone() {
    let folder = tempfile::tempdir().unwrap();
    let (first, _) = prepared(folder.path());
    let gone = folder.path().join("moved.fbx").to_str().unwrap().to_owned();
    assert_eq!(copy_for_save_as(&first, Some(gone)).project.preparation_source, first.preparation_source);
    assert_eq!(copy_for_save_as(&first, None).project.preparation_source, first.preparation_source);
}

#[test]
fn a_project_never_prepared_or_with_a_ready_made_model_keeps_its_files() {
    let folder = tempfile::tempdir().unwrap();
    let mut plain = Project::default();
    plain.preparation_source = folder.path().join("model.fbx").to_str().unwrap().into();
    let saved = copy_for_save_as(&plain, None);
    assert!(!saved.prepare_again);
    assert_ne!(saved.project.id, plain.id);
    assert_eq!(saved.project.preparation_source, plain.preparation_source);
    assert!(saved.project.copied_report.is_empty());

    // A DMX the user chose lives outside the workspace: it, its hash and the mesh mapping stay.
    let mut ready = Project::default();
    ready.dmx = folder.path().join("mine").join("model.dmx").to_str().unwrap().into();
    ready.textures = folder.path().join("mine").join("textures").to_str().unwrap().into();
    ready.expected_dmx_sha256 = "b".repeat(64);
    ready.meshes.insert("body".into(), MeshMapping::One("body".into()));
    let saved = copy_for_save_as(&ready, None);
    assert!(!saved.prepare_again);
    assert_eq!((saved.project.dmx.as_str(), saved.project.textures.as_str()), (ready.dmx.as_str(), ready.textures.as_str()));
    assert_eq!(saved.project.expected_dmx_sha256, ready.expected_dmx_sha256);
    assert_eq!(saved.project.meshes, ready.meshes);
}

#[test]
fn a_path_is_in_the_folder_named_by_the_id_in_any_letter_case() {
    let id = "0123456789abcdef0123456789abcdef";
    assert!(in_project_folder(&format!("C:\\work\\{id}\\humanoid_preparation\\x.dmx"), id));
    assert!(in_project_folder(&format!("C:/work/{}/output", id.to_uppercase()), id));
    assert!(!in_project_folder(&format!("C:\\work\\{id}x\\a.dmx"), id));
    assert!(!in_project_folder("", id));
}
