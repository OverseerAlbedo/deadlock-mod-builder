//! The saved-model check that Build & install's checklist asks for: it gives what a build
//! would say, and writes nothing. Process double: no Blender runs.
use deadlock_core::{
    process::{CommandSpec, ProcessResult, ToolExecutor},
    Result as CoreResult,
};
use deadlock_desktop::{app::Application, preparation::HandoffCheck};
use deadlock_preparation::{
    blender::BlenderBridge,
    service::{self, PreparationService},
};
use deadlock_project::{ModelInputMode, PreparationOptions, Project};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, sync::Arc};

/// Answers the inspection and the conversion with the preparation crate's moving-part fixture.
struct Worker(Value);
impl ToolExecutor for Worker {
    fn run(&self, spec: &CommandSpec) -> CoreResult<ProcessResult> {
        let args: Vec<String> = spec.args.iter().map(|s| s.to_string_lossy().into_owned()).collect();
        let dir = spec.cwd.clone().unwrap_or_else(|| spec.program.parent().unwrap().to_owned());
        fs::create_dir_all(&dir).unwrap();
        let (stdout, stderr) = (dir.join("fixture-stdout.txt"), dir.join("fixture-stderr.txt"));
        fs::write(&stdout, "Blender 4.5.3\n").unwrap();
        fs::write(&stderr, "").unwrap();
        if args != ["--version"] {
            let job: Value = serde_json::from_slice(&fs::read(&args[8]).unwrap()).unwrap();
            let mut response = if job["operation"] == "inspect" {
                self.0["inspection"].clone()
            } else {
                let mut report = self.0["report"].clone();
                let kept: Vec<Value> = report["target"].as_array().unwrap().iter()
                    .filter(|b| b["name"].as_str().is_some_and(|n| n.starts_with("dmb_secondary_"))).cloned().collect();
                report["target"] = job["target"].clone();
                report["target"].as_array_mut().unwrap().extend(kept);
                let blend = dir.join("prepared.blend");
                fs::write(&blend, b"fixture correction scene").unwrap();
                report["blend"] = json!(blend.to_str().unwrap());
                report
            };
            response["status"] = json!("ok");
            fs::write(job["result"].as_str().unwrap(), serde_json::to_vec(&response).unwrap()).unwrap();
        }
        Ok(ProcessResult {
            command_id: "fixture".into(),
            code: Some(0),
            success: true,
            stdout_path: stdout,
            stderr_path: stderr,
            receipt_path: dir.join("fixture-process.json"),
            elapsed_ns: 1,
            stdout_bytes: 14,
            stderr_bytes: 0,
            dropped_live_events: 0,
        })
    }
}

/// An application with its own state and workspace, and a project whose model was prepared and accepted.
fn prepared(temp: &Path) -> (Application, Project) {
    let app = Application::new(temp.join("state")).unwrap();
    let mut settings = app.settings().unwrap();
    settings.workspace = temp.join("work").to_str().unwrap().into();
    settings.deadlock = temp.join("game").to_str().unwrap().into();
    app.save_settings(&settings).unwrap();
    let root = temp.join("project");
    fs::create_dir(&root).unwrap();
    let (source, compiled, executable) = (root.join("input.gltf"), root.join("hero.vmdl_c"), root.join("blender.exe"));
    fs::write(&source, b"{}").unwrap();
    fs::write(&compiled, b"original compiled fixture").unwrap();
    fs::write(&executable, b"fixture").unwrap();
    let data: Value = serde_json::from_str(include_str!("../crates/deadlock-preparation/tests/fixtures/secondary-bones.json")).unwrap();
    let target: Vec<deadlock_skeleton::transforms::PreparedBone> = serde_json::from_value(data["target"].clone()).unwrap();
    let skeleton = deadlock_skeleton::Skeleton {
        names: target.iter().map(|b| b.name.clone()).collect(),
        parents: target.iter().map(|b| b.parent.as_ref().map_or(-1, |p| target.iter().position(|t| &t.name == p).unwrap() as i32)).collect(),
        positions: target.iter().map(|b| b.local_position).collect(),
        rotations: target.iter().map(|b| b.local_rotation).collect(),
        scales: target.iter().map(|b| b.local_scale).collect(),
        flags: vec![0x40; target.len()],
    };
    let service = PreparationService::new(root, BlenderBridge { executable, executor: Arc::new(Worker(data.clone())) });
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let analysis = service.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled, skeleton).unwrap();
    let options: PreparationOptions = serde_json::from_value(data["options"].clone()).unwrap();
    let result = service.prepare(&project, &analysis, options, false, &compiled).unwrap();
    let accepted = service::handoff(&project, &result).unwrap();
    (app, accepted)
}
/// Every file under `root` with its bytes.
fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            found.insert(path.clone(), fs::read(&path).unwrap());
        }
    }
    found
}
/// The refusal, which must be the error a build of the same project stops with.
fn refused(app: &Application, project: &Project) -> String {
    let HandoffCheck::Refused { error, .. } = app.preparation_handoff_check(project) else { panic!("the check did not refuse") };
    let built = app.build_project(project.clone(), true, false, None).unwrap_err();
    assert_eq!(serde_json::to_value(&error).unwrap(), serde_json::to_value(&built).unwrap());
    error.message
}

#[test]
fn an_unchanged_project_passes_and_the_check_writes_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let (app, project) = prepared(temp.path());
    let before = files(temp.path());
    assert!(matches!(app.preparation_handoff_check(&project), HandoffCheck::Passes { own_model_file_changed: None, own_images_changed: None, asked_turn: None }));
    let mut changed = project.clone();
    changed.preparation_options.values.insert("arm_skinning".into(), json!("smooth_twist"));
    assert!(matches!(app.preparation_handoff_check(&changed), HandoffCheck::Refused { .. }));
    assert_eq!(files(temp.path()), before);
}
#[test]
fn a_changed_fit_choice_is_refused_with_the_error_of_a_build() {
    let temp = tempfile::tempdir().unwrap();
    let (app, mut project) = prepared(temp.path());
    project.preparation_options.values.insert("arm_skinning".into(), json!("smooth_twist"));
    assert_eq!(refused(&app, &project), "Model fitting changed since this model was prepared. Open Prepare model and click Prepare model again before building or exporting a corrected scene.");
    let HandoffCheck::Refused { error, .. } = app.preparation_handoff_check(&project) else { panic!() };
    assert_eq!(error.help.unwrap().action.unwrap().page, "prepare");
    assert!(error.translations.contains_key("zh-CN"));
}
#[test]
fn changed_moving_parts_are_refused_with_the_error_of_a_build() {
    let temp = tempfile::tempdir().unwrap();
    let (app, mut project) = prepared(temp.path());
    project.preparation_options.values.insert("physics_roots".into(), json!([]));
    assert_eq!(refused(&app, &project), "The moving-part choices changed since this model was prepared. Open Prepare model and click Prepare model again before building.");
}
#[test]
fn a_changed_prepared_file_and_a_model_never_prepared_are_refused_with_the_error_of_a_build() {
    let temp = tempfile::tempdir().unwrap();
    let (app, project) = prepared(temp.path());
    let mut unprepared = project.clone();
    unprepared.preparation_report.clear();
    assert_eq!(refused(&app, &unprepared), "Prepare this humanoid and accept its review before Analyze / Build.");
    fs::write(&project.dmx, b"other bytes").unwrap();
    assert_eq!(refused(&app, &project), service::PREPARED_CHANGED);
}
#[test]
fn a_record_or_a_prepared_file_that_cannot_be_read_is_refused_in_words() {
    let temp = tempfile::tempdir().unwrap();
    let (app, project) = prepared(temp.path());
    let record = fs::read(&project.preparation_report).unwrap();
    let model = fs::read(&project.dmx).unwrap();
    fs::remove_file(&project.dmx).unwrap();
    assert_eq!(refused(&app, &project), service::PREPARED_MISSING);
    fs::write(&project.dmx, &model).unwrap();
    fs::write(&project.preparation_report, b"{").unwrap();
    assert_eq!(refused(&app, &project), service::RECORD_DAMAGED);
    fs::remove_file(&project.preparation_report).unwrap();
    assert_eq!(refused(&app, &project), service::RECORD_MISSING);
    // The file and what stopped the read stay in the details; the help is the sentence's own.
    let HandoffCheck::Refused { error, .. } = app.preparation_handoff_check(&project) else { panic!() };
    assert!(error.details.contains(&project.preparation_report), "{}", error.details);
    assert_eq!(error.help.unwrap().action.unwrap().page, "prepare");
    fs::write(&project.preparation_report, record).unwrap();
    assert!(matches!(app.preparation_handoff_check(&project), HandoffCheck::Passes { own_model_file_changed: None, own_images_changed: None, asked_turn: None }));
}
#[test]
fn a_blink_made_for_another_angle_is_refused_where_a_build_compares_it() {
    let temp = tempfile::tempdir().unwrap();
    let (app, mut project) = prepared(temp.path());
    // The record keeps the angle the lids were made for; a clip made from an animation closes them by its own.
    let mut record: Value = serde_json::from_slice(&fs::read(&project.preparation_report).unwrap()).unwrap();
    record["blink_from_shape_key"] = json!({"policy": "lids-from-shape-key-v1", "closed_degrees": 60.0});
    fs::write(&project.preparation_report, serde_json::to_vec(&record).unwrap()).unwrap();
    let row = |degrees: f64| json!([{"target": "models/test/idle.vnmclip_c", "source": "C:/idle.fbx", "enabled": true,
        "made": {"action": "idle", "blink": {"closed_degrees": degrees}}}]);
    project.customization.enabled = Some(true);
    project.customization.animations = serde_json::from_value(row(60.0)).unwrap();
    assert!(matches!(app.preparation_handoff_check(&project), HandoffCheck::Passes { own_model_file_changed: None, own_images_changed: None, asked_turn: None }));
    project.customization.animations = serde_json::from_value(row(35.0)).unwrap();
    project.validate_action().unwrap();
    let HandoffCheck::Refused { error, .. } = app.preparation_handoff_check(&project) else { panic!("the check did not refuse") };
    assert_eq!(error.message, service::SHAPE_AMOUNT_CHANGED);
    assert_eq!(error.help.unwrap().action.unwrap().page, "prepare");
    // Not compared where a build does not come to it: the row off, the extras off, no compile.
    let answers = |project: &Project| matches!(app.preparation_handoff_check(project), HandoffCheck::Passes { own_model_file_changed: None, own_images_changed: None, asked_turn: None });
    let mut other = project.clone();
    other.customization.animations.as_mut().unwrap()[0].enabled = Some(false);
    assert!(answers(&other));
    other = project.clone();
    other.customization.enabled = Some(false);
    assert!(answers(&other));
    other = project.clone();
    other.compile_model = false;
    assert!(answers(&other));
    // The project's own angle is a choice of the preparation: compared without a compile and with the extras off too.
    let mut record: Value = serde_json::from_slice(&fs::read(&project.preparation_report).unwrap()).unwrap();
    for (degrees, passes) in [(60.0, true), (40.0, false)] {
        let mut face = json!({"face_follows_hero": true, "face_blink": {"closed_degrees": 60.0}, "face_blink_shape": "Face/blink"}).as_object().unwrap().clone();
        for (key, value) in face.clone() { record["options"][key] = value; }
        fs::write(&project.preparation_report, serde_json::to_vec(&record).unwrap()).unwrap();
        face["face_blink"]["closed_degrees"] = json!(degrees);
        other.preparation_options.values.extend(face);
        for enabled in [true, false] {
            other.customization.enabled = Some(enabled);
            if passes { assert!(answers(&other)); } else { assert_eq!(refused(&app, &other), service::SHAPE_AMOUNT_CHANGED); }
        }
    }
}
#[test]
fn a_project_without_a_replacement_model_or_without_its_file_has_nothing_to_say() {
    let temp = tempfile::tempdir().unwrap();
    let (app, mut project) = prepared(temp.path());
    project.preparation_options.values.insert("arm_skinning".into(), json!("smooth_twist"));
    let mut extras = project.clone();
    extras.customization.enabled = Some(true);
    extras.customization.model_enabled = Some(false);
    assert!(matches!(app.preparation_handoff_check(&extras), HandoffCheck::Nothing));
    project.dmx.clear();
    assert!(matches!(app.preparation_handoff_check(&project), HandoffCheck::Nothing));
    assert!(matches!(app.preparation_handoff_check(&Project::default()), HandoffCheck::Nothing));
}
#[test]
fn a_build_without_the_replacement_model_is_not_stopped_by_the_prepared_one() {
    let temp = tempfile::tempdir().unwrap();
    let (app, mut project) = prepared(temp.path());
    let built = |project: &Project| app.build_project(project.clone(), true, false, None).unwrap_err().message;
    project.preparation_options.values.insert("arm_skinning".into(), json!("smooth_twist"));
    project.customization.enabled = Some(true);
    assert!(built(&project).starts_with("Model fitting changed since this model was prepared."), "with the model");
    // Without it the build gets as far as asking for something to build.
    project.customization.model_enabled = Some(false);
    assert_eq!(built(&project), deadlock_components::service::NOTHING_TO_BUILD);
    project.preparation_report.clear();
    assert_eq!(built(&project), deadlock_components::service::NOTHING_TO_BUILD);
}
#[test]
fn a_project_a_build_refuses_before_the_check_has_nothing_to_say() {
    let temp = tempfile::tempdir().unwrap();
    let (app, mut project) = prepared(temp.path());
    let row = json!({"target": "sounds/test/one.vsnd_c", "source": "C:/one.wav", "audio_fit": "guess", "enabled": true});
    project.customization.enabled = Some(true);
    project.customization.audio = serde_json::from_value(json!([row])).unwrap();
    assert!(project.validate_action().is_err() && service::check_handoff(&project).is_err());
    assert!(matches!(app.preparation_handoff_check(&project), HandoffCheck::Nothing));
}
#[test]
fn the_page_reads_the_answer_by_its_state() {
    assert_eq!(serde_json::to_value(HandoffCheck::Nothing).unwrap(), json!({"state": "nothing"}));
    assert_eq!(serde_json::to_value(HandoffCheck::Passes { own_model_file_changed: None, own_images_changed: None, asked_turn: None }).unwrap(), json!({"state": "passes"}));
}
#[test]
fn a_reopened_preparation_tells_the_choices_it_was_made_with() {
    let temp = tempfile::tempdir().unwrap();
    let (app, project) = prepared(temp.path());
    let mut changed = project.clone();
    changed.preparation_options.values.insert("scene".into(), json!({"exclude": ["Hat"]}));
    let reopened = serde_json::to_value(app.preparation_resume(changed).unwrap()).unwrap();
    assert_eq!(reopened["made_with"]["options"], serde_json::to_value(&project.preparation_options).unwrap());
    assert_eq!(reopened["made_with"]["mode"], "rigged_humanoid");
    assert_eq!(reopened["made_with"]["source"], reopened["analysis"]["source_original"]);
    assert_eq!(reopened["made_with"]["checked_with"], json!({"scene": null, "breast_motion": null, "mode": "rigged_humanoid", "rotation": [0., 0., 0.]}));
}
#[test]
fn the_users_own_model_file_with_other_content_is_named_and_refuses_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let (app, mut project) = prepared(temp.path());
    let answer = |project: &Project| serde_json::to_value(app.preparation_handoff_check(project)).unwrap();
    assert_eq!(answer(&project), json!({"state": "passes"}));
    let source = temp.path().join("project").join("input.gltf");
    fs::write(&source, b"{ \"a\": 1 }").unwrap();
    let named = json!({"state": "passes", "own_model_file_changed": source});
    assert_eq!(answer(&project), named);
    // A build with and without the compiler gives the same answer.
    project.compile_model = !project.compile_model;
    assert_eq!(answer(&project), named);
    // A refusal is told alone.
    project.preparation_options.values.insert("arm_skinning".into(), json!("smooth_twist"));
    let refusal = answer(&project);
    assert_eq!((&refusal["state"], refusal.get("own_model_file_changed")), (&json!("refused"), None));
    // An image outside the model file that a material uses, by the check's record of it.
    project.preparation_options.values.remove("arm_skinning");
    let image = source.with_file_name("skin.png");
    fs::write(&image, b"edited").unwrap();
    let record = Path::new(&project.preparation_report).parent().unwrap().join("../analysis.json");
    let mut saved: Value = serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
    saved["source_files"].as_array_mut().unwrap().push(json!({"relative": "skin.png", "sha256": "0123456789abcdef"}));
    fs::write(&record, saved.to_string()).unwrap();
    let used = Path::new(&project.textures).join("mi_skin_color_0123456789ab.png");
    project.materials.insert("materials/skin.vmat".into(), serde_json::from_value(json!({"textures": {"color": used}})).unwrap());
    assert_eq!(answer(&project), json!({"state": "passes", "own_model_file_changed": source, "own_images_changed": {"files": [image], "count": 1}}));
    // A file that is gone proves nothing.
    project.preparation_options.values.remove("arm_skinning");
    fs::remove_file(&source).unwrap();
    assert_eq!(answer(&project), json!({"state": "passes"}));
}
/// `prepared` with a model file at another place, a gun file, a garment and a prop, each beside the others in a folder of
/// its own, as a preparation with them records them. The first prop is switched off. Also gives the saved check.
fn prepared_with_own_files(temp: &Path) -> (Application, Project, [PathBuf; 4], Value) {
    use deadlock_preparation::{digest, provenance};
    let (app, mut project) = prepared(temp);
    let own = temp.join("own");
    fs::create_dir(&own).unwrap();
    let [model, gun, garment, prop] = ["figure.gltf", "gun.glb", "coat.glb", "hat.glb"].map(|name| own.join(name));
    // The content the model was prepared from, at another place.
    fs::write(&model, b"{}").unwrap();
    for file in [&gun, &garment, &prop] { fs::write(file, file.to_str().unwrap()).unwrap(); }
    project.preparation_source = model.to_str().unwrap().into();
    project.preparation_options.values.insert("weapon_source".into(), json!(gun));
    project.customization = serde_json::from_value(json!({"enabled": true, "clothing": {"enabled": true, "source": garment, "mode": "weighted"},
        "equipment": {"enabled": true, "props": [{"enabled": false, "source": prop, "bone": "head"}, {"enabled": true, "source": prop, "bone": "head"}]}})).unwrap();
    // What a preparation with these files records of them.
    let proof = |path: &Path| json!([{"relative": "", "sha256": digest(path).unwrap()}]);
    let report = Path::new(&project.preparation_report);
    let mut receipt: Value = serde_json::from_slice(&fs::read(report).unwrap()).unwrap();
    let inspected: Value = serde_json::from_slice(&fs::read(report.parent().unwrap().join("../analysis.json")).unwrap()).unwrap();
    receipt["options"]["weapon_source"] = json!(gun);
    receipt["weapon_file_selection"] = json!({"source": gun, "source_files": proof(&gun)});
    receipt["clothing_selection"] = json!({"source": garment, "mode": "weighted", "source_files": proof(&garment)});
    let mut selection = serde_json::to_value(&provenance::customization_selection(&project).unwrap().props[0]).unwrap();
    selection["source_files"] = proof(&prop);
    receipt["geometry_customization"]["props"] = json!([{"selection": selection, "source": prop, "source_sha256": "", "analysis": inspected["analysis"]}]);
    fs::write(report, receipt.to_string()).unwrap();
    (app, project, [model, gun, garment, prop], inspected)
}
/// A garment, a prop and the gun file are named with what they are and where they are; the prop by its number on the page.
/// The model file itself, gone, stops nothing: the app has its own copy.
#[test]
fn a_file_of_the_garment_a_prop_or_the_gun_that_changed_or_is_gone_is_named() {
    let temp = tempfile::tempdir().unwrap();
    let (app, project, [model, gun, garment, prop], _) = prepared_with_own_files(temp.path());
    let passes = |project: &Project| serde_json::to_value(app.preparation_handoff_check(project)).unwrap() == json!({"state": "passes"});
    let (ways, back) = ("On Prepare model, click Load and check only (under Model file & orientation), then", "Put it back, or choose it again. If you choose it again, click Load and check only on Prepare model (under Model file & orientation), then");
    for (file, gone, changed) in [
        (&garment, format!("A file the model was prepared from is not where it was when the model was checked: {} (a file of the added garment). {back} click Prepare model.", garment.display()),
            format!("A file the model was prepared from changed since the model was checked: {} (a file of the added garment). {ways} click Prepare model.", garment.display())),
        (&prop, format!("A file the model was prepared from is not where it was when the model was checked: {} (a file of attached prop 2). {back} click Prepare model.", prop.display()),
            format!("A file the model was prepared from changed since the model was checked: {} (a file of attached prop 2). {ways} click Prepare model.", prop.display())),
        (&gun, format!("The gun file is not where it was when the model was checked: {}. {back} prepare the model again.", gun.display()),
            format!("The gun file changed since the model was checked: {}. {ways} prepare the model again.", gun.display())),
    ] {
        assert!(passes(&project));
        let kept = fs::read(file).unwrap();
        fs::remove_file(file).unwrap();
        assert_eq!(refused(&app, &project), gone);
        fs::write(file, "another file under the same name").unwrap();
        assert_eq!(refused(&app, &project), changed);
        fs::write(file, kept).unwrap();
    }
    // Not chosen any more, or another kind of file: whose it was.
    for (of, sources) in [("the added garment", ["", "C:\\other\\coat.fbx"]), ("attached prop 2", ["", "C:\\other\\hat.fbx"])] {
        for source in sources {
            let mut other = project.clone();
            let customization = &mut other.customization;
            if of == "the added garment" { customization.clothing.as_mut().unwrap().source = Some(source.into()); }
            else { customization.equipment.as_mut().unwrap().props.as_mut().unwrap()[1].source = Some(source.into()); }
            assert_eq!(refused(&app, &other), format!("A file the model was prepared from is no longer chosen, or is now another kind of file (the file of {of}). {ways} click Prepare model."));
        }
    }
    // Under another name than the file that was checked nothing tells that it is that one: the sentence says the model file.
    fs::remove_file(&model).unwrap();
    assert_eq!(refused(&app, &project), deadlock_preparation::choices::MODEL_FILE_CHANGED);
    let mut moved = project.clone();
    moved.preparation_source = model.with_file_name("input.gltf").to_str().unwrap().into();
    assert!(passes(&moved));
}
/// A texture chosen for a material: the check of a build says for which one, and where it was.
#[test]
fn a_texture_that_is_gone_is_named_with_its_material() {
    let temp = tempfile::tempdir().unwrap();
    let (app, mut project) = prepared(temp.path());
    let gone = temp.path().join("gone").join("skin.png");
    project.materials.insert("materials/skin.vmat".into(), serde_json::from_value(json!({"confirmed": true, "textures": {"color": gone}})).unwrap());
    let error = app.build_project(project, true, false, None).unwrap_err();
    assert!(error.message.starts_with(&format!("The texture chosen for materials/skin.vmat (color) cannot be opened: {}: ", gone.display())), "{error:?}");
}
/// The check is asked by the page itself, so a file that is only online is not downloaded for it: it names
/// the file as unread, and a build, which reads it, refuses it when it changed. Every other change is still refused.
#[cfg(windows)]
#[test]
fn a_file_that_is_only_online_is_left_to_the_build() {
    let temp = tempfile::tempdir().unwrap();
    let (app, project, [model, gun, garment, prop], inspected) = prepared_with_own_files(temp.path());
    let report = Path::new(&project.preparation_report);

    let answer = |project: &Project| serde_json::to_value(app.preparation_handoff_check(project)).unwrap();
    assert_eq!(answer(&project), json!({"state": "passes"}));
    let mut fitted = project.clone();
    fitted.preparation_options.values.insert("arm_skinning".into(), json!("smooth_twist"));
    let dmx = PathBuf::from(&project.dmx);
    let unread = |files: &[&PathBuf]| json!({"state": "unread", "files": files, "count": files.len()});
    for file in [&model, &gun, &garment, &prop, &dmx] {
        let offline = |change: &str| assert!(std::process::Command::new("attrib").arg(change).arg(file).status().unwrap().success());
        let content = fs::read(file).unwrap();
        // Unchanged: neither up to date nor changed, and a build may read it.
        offline("+o");
        assert_eq!(answer(&project), unread(&[file]));
        service::check_handoff(&project).unwrap();
        // Another choice needs no file.
        refused(&app, &fitted);
        offline("-o");
        assert_eq!(answer(&project), json!({"state": "passes"}));
        // Changed: the build stops with the refusal that the check gives once the file is on the disk.
        fs::write(file, b"changed").unwrap();
        offline("+o");
        assert_eq!(answer(&project), unread(&[file]));
        let built = app.build_project(project.clone(), true, false, None).unwrap_err();
        // A file on the disk is still compared beside one that is not.
        let other = if file == &gun { &garment } else { &gun };
        let kept = fs::read(other).unwrap();
        fs::write(other, b"changed as well").unwrap();
        assert_eq!(answer(&project)["state"], "refused");
        fs::write(other, kept).unwrap();
        offline("-o");
        assert_eq!(refused(&app, &project), built.message);
        fs::write(file, content).unwrap();
        assert_eq!(answer(&project), json!({"state": "passes"}));
    }
    // Two together, sorted by path, with what is known of the user's model file and its images beside them.
    let offline = |change: &str| for file in [&gun, &garment] { assert!(std::process::Command::new("attrib").arg(change).arg(file).status().unwrap().success()); };
    offline("+o");
    assert_eq!(answer(&project), unread(&[&garment, &gun]));
    let (source, image) = (temp.path().join("project").join("input.gltf"), temp.path().join("project").join("skin.png"));
    let record = report.parent().unwrap().join("../analysis.json");
    let mut saved = inspected.clone();
    saved["source_files"].as_array_mut().unwrap().push(json!({"relative": "skin.png", "sha256": "0123456789abcdef"}));
    fs::write(&record, saved.to_string()).unwrap();
    let mut told = project.clone();
    told.preparation_source = inspected["source"].as_str().unwrap().into();
    told.materials.insert("materials/skin.vmat".into(), serde_json::from_value(json!({"textures": {"color": Path::new(&project.textures).join("mi_skin_color_0123456789ab.png")}})).unwrap());
    fs::write(&source, b"{ \"a\": 1 }").unwrap();
    fs::write(&image, b"edited").unwrap();
    let mut expected = unread(&[&garment, &gun]);
    expected["own_model_file_changed"] = json!(source);
    expected["own_images_changed"] = json!({"files": [image], "count": 1});
    assert_eq!(answer(&told), expected);
    offline("-o");
    // The check remembers a file by its size and time; a build reads it each time.
    let time = fs::metadata(&gun).unwrap().modified().unwrap();
    let kept = fs::read(&gun).unwrap();
    assert_eq!(answer(&project), json!({"state": "passes"}));
    fs::write(&gun, vec![b'x'; kept.len()]).unwrap();
    fs::File::options().write(true).open(&gun).unwrap().set_modified(time).unwrap();
    assert_eq!(answer(&project), json!({"state": "passes"}));
    assert!(app.build_project(project.clone(), true, false, None).unwrap_err().message.starts_with("The gun file changed"));
    fs::File::options().write(true).open(&gun).unwrap().set_modified(time + std::time::Duration::from_secs(2)).unwrap();
    refused(&app, &project);
    fs::write(&gun, kept).unwrap();
    // A missing file is no file that is only online.
    fs::remove_file(&gun).unwrap();
    refused(&app, &project);
}
#[cfg(windows)]
#[test]
fn many_files_that_are_only_online_are_counted_and_the_first_are_named() {
    use deadlock_preparation::{digest, own_file::MOST_UNREAD};
    let temp = tempfile::tempdir().unwrap();
    let (app, mut project) = prepared(temp.path());
    let own = temp.path().join("own");
    fs::create_dir(&own).unwrap();
    let files: Vec<_> = (0..MOST_UNREAD + 3).map(|i| own.join(format!("coat{i:02}.png"))).collect();
    let coat = own.join("coat.glb");
    for file in files.iter().chain([&coat]) { fs::write(file, b"coat").unwrap(); }
    project.customization = serde_json::from_value(json!({"enabled": true, "clothing": {"enabled": true, "source": coat, "mode": "weighted"}})).unwrap();
    let report = Path::new(&project.preparation_report);
    let mut receipt: Value = serde_json::from_slice(&fs::read(report).unwrap()).unwrap();
    let proof: Vec<_> = files.iter().rev().map(|file| json!({"relative": file.file_name().unwrap().to_str().unwrap(), "sha256": digest(file).unwrap()})).collect();
    receipt["clothing_selection"] = json!({"source": coat, "mode": "weighted", "source_files": proof});
    fs::write(report, receipt.to_string()).unwrap();
    assert!(std::process::Command::new("attrib").arg("+o").arg(own.join("*.png")).status().unwrap().success());
    assert_eq!(serde_json::to_value(app.preparation_handoff_check(&project)).unwrap(), json!({"state": "unread", "files": files[..MOST_UNREAD], "count": files.len()}));
}
/// A build needs only the prepared model, so it goes on without the check of the model file, also when the model file is
/// gone too. Opening the saved preparation and accepting a new one read it, and say in words that it is missing.
#[test]
fn a_missing_or_damaged_check_of_the_model_file_stops_only_what_reads_it() {
    let temp = tempfile::tempdir().unwrap();
    let (app, mut project) = prepared(temp.path());
    let path = Path::new(&project.preparation_report).parent().unwrap().join("../analysis.json");
    let result = service::resume(&project).unwrap().1;
    let saved = fs::read(&path).unwrap();
    project.preparation_source = temp.path().join("gone.gltf").to_str().unwrap().into();
    for damaged in [true, false] {
        if damaged { fs::write(&path, &saved[..saved.len() / 2]).unwrap(); } else { fs::remove_file(&path).unwrap(); }
        service::check_handoff(&project).unwrap();
        assert!(matches!(app.preparation_handoff_check(&project), HandoffCheck::Passes { .. }));
        let told: deadlock_desktop::app::AppError = app.preparation_resume(project.clone()).unwrap_err();
        assert_eq!((told.kind.as_str(), told.message.as_str()), ("validation", service::CHECK_MISSING));
        assert!(told.details.contains("analysis.json"), "{}", told.details);
        assert_eq!(told.help.unwrap().action.unwrap().page, "prepare");
        assert!(service::handoff(&project, &result).unwrap_err().to_string().contains(service::CHECK_MISSING));
    }
    fs::write(&path, saved).unwrap();
    service::resume(&project).unwrap();
}
/// The orientation of a model that was prepared before the project itself held it.
#[test]
fn the_turn_the_prepared_model_was_checked_with_is_told_where_the_project_has_none() {
    let temp = tempfile::tempdir().unwrap();
    let (app, mut project) = prepared(temp.path());
    let path = Path::new(&project.preparation_report).parent().unwrap().join("../analysis.json");
    let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let told = |project: &Project| serde_json::to_value(app.preparation_handoff_check(project)).unwrap();
    let write = |used: Value, asked: Value, notes: Value| {
        let mut saved = saved.clone();
        saved["rotation"] = used;
        if asked.is_null() { saved.as_object_mut().unwrap().remove("checked_with"); } else { saved["checked_with"]["rotation"] = asked; }
        saved["analysis"]["warnings"] = notes;
        fs::write(&path, saved.to_string()).unwrap();
    };
    let (turn, upright) = (json!([0.0, 0.0, 90.0]), json!([-90.0, 0.0, 90.0]));
    let by_itself = "The source was not standing upright, so it was rotated";
    assert!(include_str!("../crates/deadlock-preparation/src/service.rs").matches(by_itself).count() == 2, "the note of the check reads otherwise");
    let note = json!([format!("{by_itself} -90, 0, 90° (X, Y, Z) before inspection.")]);
    // The one asked for, not the one used.
    write(upright.clone(), turn.clone(), note.clone());
    assert_eq!(told(&project), json!({"state": "passes", "asked_turn": turn}));
    write(upright.clone(), json!([0.0, 0.0, 0.0]), note.clone());
    assert_eq!(told(&project), json!({"state": "passes"}));
    // A check of an earlier version has it in its first job.
    let job = path.with_file_name("analysis").join("job.json");
    let mut asked: Value = serde_json::from_slice(&fs::read(&job).unwrap()).unwrap();
    assert_eq!(asked["rotation"], json!([0.0, 0.0, 0.0]));
    let resumed = |project: &Project| serde_json::to_value(app.preparation_resume(project.clone()).unwrap()).unwrap()["made_with"]["asked_turn"].clone();
    write(upright.clone(), Value::Null, json!([]));
    assert_eq!((told(&project), resumed(&project)), (json!({"state": "passes"}), json!([0.0, 0.0, 0.0])));
    asked["rotation"] = turn.clone();
    fs::write(&job, asked.to_string()).unwrap();
    write(upright.clone(), Value::Null, note.clone());
    assert_eq!((told(&project), resumed(&project)), (json!({"state": "passes", "asked_turn": turn}), turn.clone()));
    // Where that is gone it holds only the one used, and says when it was not the user's.
    fs::remove_file(&job).unwrap();
    write(upright.clone(), Value::Null, note);
    assert_eq!((told(&project), resumed(&project)), (json!({"state": "passes"}), json!([0.0, 0.0, 0.0])));
    write(turn.clone(), Value::Null, json!([]));
    assert_eq!(told(&project), json!({"state": "passes", "asked_turn": turn}));
    // Also beside a refusal, except where the project names another model file.
    let mut fitted = project.clone();
    fitted.preparation_options.values.insert("arm_skinning".into(), json!("smooth_twist"));
    let refusal = told(&fitted);
    assert_eq!((&refusal["state"], &refusal["asked_turn"]), (&json!("refused"), &turn));
    let other = temp.path().join("other.gltf");
    fs::write(&other, b"another model").unwrap();
    fitted.preparation_source = other.to_str().unwrap().into();
    let refusal = told(&fitted);
    assert_eq!((&refusal["state"], refusal.get("asked_turn")), (&json!("refused"), None));
    // The project's own turn is not told again.
    project.preparation_options.values.insert("source_rotation".into(), json!([0.0, 0.0, 0.0]));
    assert_eq!(told(&project).get("asked_turn"), None);
}
/// Where the check of the model file is missing or damaged, the records beside it still tell the turn it was asked for: the
/// error that stops reopening and accepting carries it, and the check of the saved model tells it as before.
#[test]
fn a_missing_or_damaged_check_still_tells_the_turn_it_was_asked_for() {
    let temp = tempfile::tempdir().unwrap();
    let (app, mut project) = prepared(temp.path());
    // Accepting takes only what stands in the project's own workspace.
    let (made, own) = (temp.path().join("project"), deadlock_pipeline::workspace::root(&app.settings().unwrap(), &project).unwrap());
    fs::create_dir_all(own.parent().unwrap()).unwrap();
    fs::rename(&made, &own).unwrap();
    for text in [&mut project.preparation_report, &mut project.preparation_blend, &mut project.dmx, &mut project.textures, &mut project.preparation_source] {
        *text = text.replace(made.to_str().unwrap(), own.to_str().unwrap());
    }
    let path = Path::new(&project.preparation_report).parent().unwrap().join("../analysis.json");
    let result = service::resume(&project).unwrap().1;
    let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let job = path.with_file_name("analysis").join("job.json");
    let mut first: Value = serde_json::from_slice(&fs::read(&job).unwrap()).unwrap();
    let mut ask = |turn: Value| { first["rotation"] = turn; fs::write(&job, first.to_string()).unwrap(); };
    let told = |project: &Project| serde_json::to_value(app.preparation_handoff_check(project)).unwrap();
    // The same field of both errors, which stay as they are otherwise.
    let carried = |project: &Project| {
        let [opened, taken] = [app.preparation_resume(project.clone()).unwrap_err(), app.preparation_accept(project.clone(), result.clone()).unwrap_err()].map(|error| {
            assert_eq!(error.message, service::CHECK_MISSING);
            let error = serde_json::to_value(error).unwrap();
            assert!(error["details"].as_str().unwrap().contains("analysis.json"), "{error}");
            error.get("asked_turn").cloned()
        });
        assert_eq!(opened, taken);
        opened
    };
    let (turn, upright, zeros) = (json!([0.0, 0.0, 90.0]), json!([-90.0, 0.0, 90.0]), json!([0.0, 0.0, 0.0]));
    let whole = saved.to_string();
    for damaged in [true, false] {
        if damaged { fs::write(&path, &whole[..whole.len() / 2]).unwrap(); } else { fs::remove_file(&path).unwrap(); }
        for turn in [&turn, &upright] {
            ask(turn.clone());
            assert_eq!((told(&project), carried(&project)), (json!({"state": "passes", "asked_turn": turn}), Some(turn.clone())));
        }
        // Zeros are an answer too; the check of the saved model names only a turn.
        ask(zeros.clone());
        assert_eq!((told(&project), carried(&project)), (json!({"state": "passes"}), Some(zeros.clone())));
        fs::write(&job, "{").unwrap();
        assert_eq!((told(&project), carried(&project)), (json!({"state": "passes"}), None));
    }
    // A damaged check that still holds what it was asked for comes before the job.
    ask(zeros);
    let mut part = saved.clone();
    part["checked_with"]["rotation"] = turn.clone();
    part.as_object_mut().unwrap().remove("analysis");
    fs::write(&path, part.to_string()).unwrap();
    assert_eq!((told(&project), carried(&project)), (json!({"state": "passes", "asked_turn": turn}), Some(turn.clone())));
    // The project's own turn is not told again by the check of the saved model; no other error has the field.
    project.preparation_options.values.insert("source_rotation".into(), json!([0.0, 0.0, 0.0]));
    assert_eq!(told(&project), json!({"state": "passes"}));
    fs::write(&path, whole).unwrap();
    project.preparation_report = temp.path().join("none.json").to_str().unwrap().into();
    assert_eq!(serde_json::to_value(app.preparation_resume(project).unwrap_err()).unwrap().get("asked_turn"), None);
}
/// The turn that only the record of the preparation holds goes with the model file to another hero.
#[test]
fn another_hero_keeps_the_turn_that_only_the_record_holds() {
    const NEW: &str = "models/test/another.vmdl_c";
    let temp = tempfile::tempdir().unwrap();
    let (_, project) = prepared(temp.path());
    let path = Path::new(&project.preparation_report).parent().unwrap().join("../analysis.json");
    let mut saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    saved.as_object_mut().unwrap().remove("checked_with");
    saved["rotation"] = json!([0.0, 0.0, 90.0]);
    fs::write(&path, saved.to_string()).unwrap();
    fs::write(path.with_file_name("analysis").join("job.json"), json!({"rotation": [0.0, 0.0, 90.0]}).to_string()).unwrap();
    let kept = |mut project: Project, hero: &str| { service::change_hero(&mut project, "Another".into(), hero.into()); project };
    let turn = |project: &Project| project.preparation_options.values.get("source_rotation").cloned();
    let changed = kept(project.clone(), NEW);
    assert_eq!(changed.preparation_source, saved["source_original"].as_str().unwrap());
    assert!(changed.preparation_report.is_empty());
    assert_eq!(turn(&changed), Some(json!([0.0, 0.0, 90.0])));
    // The project's own turn goes before the record's.
    let mut own = project.clone();
    own.preparation_options.values.insert("source_rotation".into(), json!([0.0, 0.0, 0.0]));
    assert_eq!(turn(&kept(own, NEW)), Some(json!([0.0, 0.0, 0.0])));
    // The same hero again changes nothing but the name given.
    let mut named = project.clone();
    named.hero_name = "Another".into();
    assert_eq!(serde_json::to_value(kept(project.clone(), &project.original_model)).unwrap(), serde_json::to_value(named).unwrap());
    // Another model file that stays chosen does not get the turn of the prepared one.
    fs::remove_file(saved["source_original"].as_str().unwrap()).unwrap();
    let other = temp.path().join("other.gltf");
    fs::write(&other, b"another model").unwrap();
    let mut named = project.clone();
    named.preparation_source = other.to_str().unwrap().into();
    let named = kept(named, NEW);
    assert_eq!((named.preparation_source.as_str(), turn(&named)), (other.to_str().unwrap(), None));
    // The app's copy, where the user's file is gone, is the same model.
    assert_eq!(turn(&kept(project, NEW)), Some(json!([0.0, 0.0, 90.0])));
}
/// A record of an earlier version has the turn asked for in its first job, or only the turn it used. A project that holds none itself was at most opened since, so its
/// model stays in use; zeros that the project holds were typed over that turn, except where the app had turned the model itself.
#[test]
fn a_project_without_a_turn_stays_in_use_and_typed_zeros_are_a_change() {
    use deadlock_preparation::choices::ORIENTATION_CHANGED;
    let temp = tempfile::tempdir().unwrap();
    let (app, project) = prepared(temp.path());
    let path = Path::new(&project.preparation_report).parent().unwrap().join("../analysis.json");
    let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let zeros = |zero: Value| { let mut project = project.clone(); project.preparation_options.values.insert("source_rotation".into(), zero); project };
    let job = path.with_file_name("analysis").join("job.json");
    let note = json!(["The source was not standing upright, so it was rotated 90, 0, 0\u{b0} (X, Y, Z) before inspection."]);
    for (used, notes, by_itself, in_job) in [
        ([0.0, 0.0, 90.0], json!([]), false, true),
        ([90.0, 0.0, 0.0], note.clone(), true, true),
        ([0.0, 0.0, 90.0], json!([]), false, false),
        ([90.0, 0.0, 0.0], note, true, false),
    ] {
        if in_job { fs::write(&job, json!({"rotation": if by_itself { [0.0; 3] } else { used }}).to_string()).unwrap(); } else { let _ = fs::remove_file(&job); }
        let mut record = saved.clone();
        record.as_object_mut().unwrap().remove("checked_with");
        record["rotation"] = json!(used);
        record["analysis"]["warnings"] = notes;
        fs::write(&path, record.to_string()).unwrap();
        // No turn in the project, also written as null: both checks pass.
        for project in [project.clone(), zeros(Value::Null)] {
            service::check_handoff(&project).unwrap();
            let HandoffCheck::Passes { asked_turn, .. } = app.preparation_handoff_check(&project) else { panic!("{used:?}") };
            assert_eq!(asked_turn, (!by_itself).then_some(used));
        }
        for zero in [json!([0, 0, 0]), json!([0.0, 0.0, 0.0])] {
            let typed = zeros(zero);
            // Saved and opened again, the zeros are still there.
            let file = temp.path().join("typed.dmb.json");
            typed.clone().save(&file).unwrap();
            let opened = Project::load(&file).unwrap();
            assert_eq!(opened.preparation_options.values.get("source_rotation"), typed.preparation_options.values.get("source_rotation"));
            for project in [typed, opened] {
                if by_itself {
                    service::check_handoff(&project).unwrap();
                    assert!(matches!(app.preparation_handoff_check(&project), HandoffCheck::Passes { asked_turn: None, .. }));
                } else {
                    assert!(service::check_handoff(&project).unwrap_err().to_string().contains(ORIENTATION_CHANGED));
                    assert!(refused(&app, &project).contains(ORIENTATION_CHANGED));
                }
            }
        }
    }
}
