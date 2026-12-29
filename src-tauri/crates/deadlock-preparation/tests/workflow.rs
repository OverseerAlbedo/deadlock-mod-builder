//! Process-double orchestration evidence; these tests do not certify Blender/native tools.
use deadlock_core::{
    Result as CoreResult,
    process::{CommandSpec, ProcessResult, ToolExecutor},
};
use deadlock_preparation::{
    blender::BlenderBridge,
    provenance,
    service::{self, PreparationService},
    source,
};
use deadlock_project::{ModelInputMode, PreparationOptions, Project};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    sync::{Arc, Mutex},
};
struct FixtureTool {
    data: Value,
    calls: Mutex<Vec<Value>>,
    emit: bool,
}
/// The inspected bones as Blender gives them for a turned source (Euler XYZ, in degrees).
fn turn_bones(inspection: &mut Value, rotation: &Value) {
    let turn: [f64; 3] = serde_json::from_value(rotation.clone()).unwrap();
    for bone in inspection["bones"].as_array_mut().unwrap() {
        let mut at: [f64; 3] = serde_json::from_value(bone["position"].clone()).unwrap();
        for (axis, degrees) in turn.into_iter().enumerate() {
            let ((s, c), (a, b)) = (degrees.to_radians().sin_cos(), ((axis + 1) % 3, (axis + 2) % 3));
            (at[a], at[b]) = (at[a] * c - at[b] * s, at[a] * s + at[b] * c);
        }
        bone["position"] = json!(at);
    }
}
impl ToolExecutor for FixtureTool {
    fn run(&self, spec: &CommandSpec) -> CoreResult<ProcessResult> {
        let args: Vec<_> = spec
            .args
            .iter()
            .map(|s| s.to_str().unwrap().to_string())
            .collect();
        let dir = spec
            .cwd
            .clone()
            .unwrap_or_else(|| spec.program.parent().unwrap().to_owned());
        fs::create_dir_all(&dir).unwrap();
        let stdout = dir.join("fixture-stdout.txt");
        fs::write(&stdout, "Blender 4.5.3\n").unwrap();
        let stderr = dir.join("fixture-stderr.txt");
        fs::write(&stderr, "").unwrap();
        if args != ["--version"] {
            assert_eq!(
                &args[..6],
                [
                    "--background",
                    "--factory-startup",
                    "--disable-autoexec",
                    "--python-exit-code",
                    "23",
                    "--python"
                ]
            );
            assert!(args[6].ends_with("worker.py"));
            assert_eq!(args[7], "--");
            let job: Value = serde_json::from_slice(&fs::read(&args[8]).unwrap()).unwrap();
            self.calls.lock().unwrap().push(job.clone());
            if self.emit {
                let mut response = if job["operation"] == "inspect" {
                    let mut inspection = self.data["inspection"].clone();
                    if self.data["turns"] == true { turn_bones(&mut inspection, &job["rotation"]); }
                    // An attached prop is a file without a skeleton.
                    if self.data["rigid_props"] == true && Path::new(job["source"].as_str().unwrap()).components().any(|part| part.as_os_str() == "props") {
                        for key in ["bones", "morphs"] { inspection[key] = json!([]); }
                    }
                    inspection
                } else if job["operation"].as_str().unwrap().starts_with("stage_") {
                    // Blender saves its copy with other bytes each time.
                    fs::write(job["destination"].as_str().unwrap(), format!("BLENDER copy {}", self.calls.lock().unwrap().len())).unwrap();
                    json!({"packed_images": self.data["packed_images"].as_array().cloned().unwrap_or_default()})
                } else {
                    let mut report = self.data["report"].clone();
                    let extras: Vec<_> = report["target"].as_array().into_iter().flatten()
                        .filter(|b| b["name"].as_str().is_some_and(|n| n.starts_with("dmb_secondary_"))).cloned().collect();
                    report["target"] = job["target"].clone();
                    if job["correction"] != true && job["options"]["preserve_physics_bones"] == true {
                        report["target"].as_array_mut().unwrap().extend(extras);
                    }
                    report["status"] = json!("ok");
                    report["blend"] = json!(dir.join("prepared.blend").to_str().unwrap());
                    fs::write(dir.join("prepared.blend"), b"fixture correction scene").unwrap();
                    report
                };
                response["status"] = json!("ok");
                fs::write(
                    job["result"].as_str().unwrap(),
                    serde_json::to_vec(&response).unwrap(),
                )
                .unwrap();
            }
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
/// The base-color images a preparation found for one material (its pick and
/// candidates), as a kept hand pick is offered them.
fn corrected_color(result: &deadlock_preparation::service::PreparationResult, material: &str) -> Option<Vec<String>> {
    let report: Value = serde_json::from_slice(&fs::read(&result.report).unwrap()).unwrap();
    let found = &report["materials"][material];
    let mut paths: std::collections::BTreeSet<String> = found["candidates"]["color"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from)).collect();
    paths.extend(found["textures"]["color"].as_str().map(String::from));
    paths.retain(|p| !p.is_empty());
    (!paths.is_empty()).then(|| paths.into_iter().collect())
}
fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/reference.json")).unwrap()
}
/// Face in the game: whether the lips follow the jaw is measured only for a hero
/// whose face the app moves; every other inspection is asked what it was before.
#[test]
fn the_lips_are_measured_only_for_a_hero_whose_face_the_app_moves() {
    let asked = |hero: &str, mode: ModelInputMode| {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
        let source = root.join("source.gltf"); fs::write(&source, b"{}").unwrap();
        let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"target fixture").unwrap();
        let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
        let data = fixture();
        let tool = Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true});
        let svc = PreparationService::new(root, BlenderBridge {executable, executor: tool.clone()});
        let mut project = Project::default();
        project.original_model = hero.into();
        project.model_input_mode = mode;
        let _ = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled, serde_json::from_value(data["skeleton"].clone()).unwrap());
        let calls = tool.calls.lock().unwrap();
        let inspections: Vec<Option<Value>> = calls.iter().filter(|job| job["operation"] == "inspect").map(|job| job.get("face_lips").cloned()).collect();
        assert!(!inspections.is_empty(), "{hero}: no inspection ran");
        inspections
    };
    for hero in deadlock_preparation::face_track::HEROES {
        assert!(asked(hero, ModelInputMode::RiggedHumanoid).iter().all(|v| v == &Some(json!(true))), "{hero}");
        assert!(asked(&format!("{hero}_c"), ModelInputMode::RiggedHumanoid).iter().all(|v| v == &Some(json!(true))));
        assert!(asked(hero, ModelInputMode::Weapon).iter().all(Option::is_none), "a weapon model has no face");
    }
    for other in ["models/test/hero.vmdl_c", "models/heroes_staging/haze/haze.vmdl"] {
        assert!(asked(other, ModelInputMode::RiggedHumanoid).iter().all(Option::is_none), "{other}: not asked, not even as false");
    }
}
#[test]
fn proportion_choice_survives_presets_project_save_and_corrections_and_rejects_stale_outputs() {
    use deadlock_preparation::{fitting, mapping_presets};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("source.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"target fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let mut data = fixture();
    // This process double qualifies option/receipt transport only. Real geometry
    // and Blender correction round trips have separate algorithm/API tests.
    data["report"]["rest_alignment"]["policy"] = json!(fitting::PROPORTIONS_POLICY);
    data["report"]["rest_alignment"]["leg_joint_fit"] = json!({"policy": "leg-joint-fit-v1", "mode": "scaled_joints", "applied": true,
        "body_scale": 0.92, "joint_offsets_inches": {"knee_L": 0.0}, "fitted": {"shin_L": [0, 0, 1]}, "hero_joints": {"shin_L": [0, 0, 1]}});
    let tool = Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true});
    let svc = PreparationService::new(root, BlenderBridge {executable, executor: tool.clone()});
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled,
        serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
    let options: PreparationOptions = serde_json::from_value(json!({
        "reviewed": true, "fit_mode": "preserve_proportions", "fit_arm_joints": false, "arm_skinning": "smooth_twist", "fit_leg_joints": "scaled_joints",
        "source_roles": analysis.suggestions.source.as_ref().unwrap().roles,
        "target_roles": analysis.suggestions.target.roles, "mapping": analysis.suggestions.mapping
    })).unwrap();
    let before = tool.calls.lock().unwrap().len();
    for choice in [json!(""), json!("guess"), json!(true), json!(null), json!([])] {
        let mut invalid = options.clone(); invalid.values.insert("fit_mode".into(), choice);
        assert!(service::review_issues(&project, &analysis, &invalid).unwrap().iter().any(|i| i.tab == "model fitting"));
        assert!(svc.prepare(&project, &analysis, invalid, false, &compiled).unwrap_err().to_string().contains("Model fitting"));
    }
    assert_eq!(before, tool.calls.lock().unwrap().len());
    let mut invalid_arms=options.clone();invalid_arms.values.insert("fit_arm_joints".into(),json!("yes"));
    assert!(service::review_issues(&project,&analysis,&invalid_arms).unwrap().iter().any(|i|i.tab=="model fitting"));
    let mut invalid_legs=options.clone();invalid_legs.values.insert("fit_leg_joints".into(),json!("knees"));
    assert!(service::review_issues(&project,&analysis,&invalid_legs).unwrap().iter().any(|i|i.tab=="model fitting"));
    // Shortening the legs to the floor would take them off the hero's joints again.
    let mut floor_legs=options.clone();floor_legs.values.insert("fit_floor".into(),json!("legs"));
    assert!(service::review_issues(&project,&analysis,&floor_legs).unwrap().iter().any(|i|i.tab=="model fitting"&&i.message.contains("Leg joints")));
    // The own arms: a model without a skeleton is not refused, it is converted with
    // its arms fitted to the hero, and says why.
    use deadlock_preparation::own_arms::{Fallback, Use};
    let mut own=options.clone();own.values.insert("fit_own_arms".into(),json!(true));
    let mut unrigged=project.clone();unrigged.model_input_mode=ModelInputMode::UnriggedHumanoid;
    for (p, o) in [(&project, &own), (&unrigged, &own), (&unrigged, &options)] {
        assert!(!service::review_issues(p,&analysis,o).unwrap().iter().any(|i|i.tab=="model fitting"), "{:?}", service::review_issues(p,&analysis,o));
    }
    assert_eq!(service::own_arms_use(&unrigged,&analysis,&own,false).unwrap(), Use::Instead(Fallback::NoSkeleton));
    assert_eq!(service::own_arms_use(&unrigged,&analysis,&options,false).unwrap(), Use::Off);
    // Kept but not used with Match hero proportions or on a gun project.
    let mut matched=own.clone();matched.values.insert("fit_mode".into(),json!("match_target"));
    assert_eq!(service::own_arms_use(&project,&analysis,&matched,false).unwrap(), Use::Off);
    let mut gun=project.clone();gun.model_input_mode=ModelInputMode::Weapon;
    assert_eq!(service::own_arms_use(&gun,&analysis,&own,false).unwrap(), Use::Off);
    // A tested cloth setup takes no added arm bones.
    let mut cloth=project.clone();
    cloth.customization=serde_json::from_value(json!({"enabled":true,"physics":{"enabled":true,"hero_path":"models/test/hero.vmdl_c"}})).unwrap();
    assert_eq!(service::own_arms_use(&cloth,&analysis,&own,false).unwrap(), Use::Instead(Fallback::Cloth));
    // Shorten the shins takes the model's own ankles from its skeleton: refused by the check too.
    let mut shins=options.clone();shins.values.insert("fit_leg_joints".into(),json!("joints"));shins.values.insert("fit_floor".into(),json!("shins"));
    let no_rig=|p:&Project,o:&PreparationOptions|service::review_issues(p,&analysis,o).unwrap().iter().any(|i|i.tab=="model fitting"&&i.message==deadlock_preparation::fitting::SHINS_NEEDS_RIG);
    assert!(!no_rig(&project,&shins)&&no_rig(&unrigged,&shins)&&!no_rig(&unrigged,&options));
    assert!(svc.prepare(&project,&analysis,shins.clone(),true,&compiled).unwrap_err().to_string().contains(deadlock_preparation::fitting::SHINS_NO_CORRECTION));
    // A lift with the legs on the hero's joints is refused before Blender runs.
    let mut lift=shins.clone();lift.values.insert("fit_floor".into(),json!("lift"));
    assert!(service::review_issues(&project,&analysis,&lift).unwrap().iter().any(|i|i.tab=="model fitting"&&i.message==deadlock_preparation::fitting::LEG_FLOOR_REFUSED));
    assert_eq!(before, tool.calls.lock().unwrap().len());
    let preset = mapping_presets::capture(&analysis, &options).unwrap();
    let restored = mapping_presets::restore(preset, &mapping_presets::key(&analysis).unwrap()).unwrap();
    assert_eq!(restored.values["fit_mode"], "preserve_proportions");
    assert_eq!(restored.values["fit_arm_joints"], false);
    assert_eq!(restored.values["arm_skinning"], "smooth_twist");
    assert_eq!(restored.values["fit_leg_joints"], "scaled_joints");
    assert_eq!(restored.values["reviewed"], false);
    // Breast motion is the project's own choice: a preset saved with it on or off
    // never brings it into the project it is used in.
    for breasts in [true, false] {
        let mut chosen = options.clone();
        chosen.values.insert("breast_motion".into(), json!(breasts));
        let preset = mapping_presets::capture(&analysis, &chosen).unwrap();
        assert!(preset.options.values.get("breast_motion").is_none());
        let restored = mapping_presets::restore(preset, &mapping_presets::key(&analysis).unwrap()).unwrap();
        assert!(restored.values.get("breast_motion").is_none());
    }
    // Feet on the floor never chosen, legs on the hero's joints: Blender is told
    // Shorten the shins, but the project keeps no choice of its own (only a tested
    // cloth setup, which cannot take the own ankles, keeps Line up the ankles).
    let mut tested=project.clone();
    tested.customization=serde_json::from_value(json!({"enabled":true,"physics":{"enabled":true,"hero_path":"models/test/hero.vmdl_c"}})).unwrap();
    svc.prepare(&tested, &analysis, options.clone(), false, &compiled).unwrap();
    assert_eq!(tool.calls.lock().unwrap().last().unwrap()["options"]["fit_floor"], "ankles");
    let mut chosen=options.clone();chosen.values.insert("fit_floor".into(),json!("ankles"));
    svc.prepare(&project, &analysis, chosen, false, &compiled).unwrap();
    assert_eq!(tool.calls.lock().unwrap().last().unwrap()["options"]["fit_floor"], "ankles");
    let result = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    assert_eq!(tool.calls.lock().unwrap().last().unwrap()["options"]["fit_floor"], "shins");
    let receipt: Value = serde_json::from_slice(&fs::read(&result.report).unwrap()).unwrap();
    assert!(receipt["options"].get("fit_floor").is_none(), "{}", receipt["options"]);
    assert_eq!(tool.calls.lock().unwrap().last().unwrap()["options"]["fit_mode"], "preserve_proportions");
    assert_eq!(tool.calls.lock().unwrap().last().unwrap()["options"]["fit_arm_joints"], false);
    assert_eq!(tool.calls.lock().unwrap().last().unwrap()["options"]["fit_leg_joints"], "scaled_joints");
    // A project that never chose the own arms sends no own-arms choice to Blender.
    assert!(tool.calls.lock().unwrap().last().unwrap()["options"].get("fit_own_arms").is_none());
    assert!(result.own_arms_fallback.is_none());
    // Chosen own arms that cannot be made here (the hero's animations were not read):
    // the arms are fitted to the hero, the result and the receipt say why, the
    // receipt keeps the choice as given, and the prepared model is accepted.
    let fallback = svc.prepare(&project, &analysis, own.clone(), false, &compiled).unwrap();
    assert_eq!(tool.calls.lock().unwrap().last().unwrap()["options"]["fit_own_arms"], false);
    let reason = fallback.own_arms_fallback.as_ref().unwrap().reason;
    assert_eq!(reason, Fallback::Bones, "this hero has no clavicles");
    assert!(fallback.own_arms.is_none());
    let fallback_receipt: Value = serde_json::from_slice(&fs::read(&fallback.report).unwrap()).unwrap();
    assert_eq!(fallback_receipt["options"]["fit_own_arms"], true);
    assert_eq!(fallback_receipt[deadlock_preparation::own_arms::FALLBACK_AUDIT]["reason"], json!(reason));
    let kept = service::handoff(&project, &fallback).unwrap();
    assert_eq!(kept.preparation_options.values["fit_own_arms"], true);
    service::check_handoff(&kept).unwrap();
    // The page gets this conversion's Leg joints measurements, without the joint positions.
    let measured = result.leg_fit.as_ref().unwrap();
    assert_eq!(measured["mode"], "scaled_joints");
    assert!(measured.get("fitted").is_none() && measured.get("hero_joints").is_none());
    let accepted = service::handoff(&project, &result).unwrap();
    let saved: Project = serde_json::from_slice(&serde_json::to_vec(&accepted).unwrap()).unwrap();
    assert_eq!(saved.preparation_options.values["fit_mode"], "preserve_proportions");
    service::check_handoff(&saved).unwrap();
    let mut changed_skin=saved.clone();changed_skin.preparation_options.values.insert("arm_skinning".into(),json!("source"));
    assert!(service::check_handoff(&changed_skin).unwrap_err().to_string().contains("Model fitting changed"));
    let mut invalid_skin=options.clone();invalid_skin.values.insert("arm_skinning".into(),json!("guess"));
    assert!(fitting::mode(&invalid_skin).is_err());
    let mut changed_arms=saved.clone();changed_arms.preparation_options.values.insert("fit_arm_joints".into(),json!(true));
    assert!(service::check_handoff(&changed_arms).unwrap_err().to_string().contains("Model fitting changed"));
    for other in ["pelvis", "joints"] {
        let mut changed_legs=saved.clone();changed_legs.preparation_options.values.insert("fit_leg_joints".into(),json!(other));
        assert!(service::check_handoff(&changed_legs).unwrap_err().to_string().contains("Model fitting changed"));
    }
    let corrected = svc.prepare(&saved, &analysis, options.clone(), true, &compiled).unwrap();
    let corrected = service::handoff(&saved, &corrected).unwrap();
    assert_eq!(corrected.preparation_options, options);
    service::check_handoff(&corrected).unwrap();
    let mut changed = saved.clone(); changed.preparation_options.values.remove("fit_mode");
    assert!(service::check_handoff(&changed).unwrap_err().to_string().contains("Model fitting changed"));
    let before = tool.calls.lock().unwrap().len();
    assert!(svc.prepare(&changed, &analysis, changed.preparation_options.clone(), true, &compiled).unwrap_err().to_string().contains("Model fitting changed"));
    assert_eq!(before, tool.calls.lock().unwrap().len());
    let mut receipt: Value = serde_json::from_slice(&fs::read(&saved.preparation_report).unwrap()).unwrap();
    receipt["rest_alignment"]["policy"] = json!(service::REST_POLICY);
    fs::write(&saved.preparation_report, serde_json::to_vec(&receipt).unwrap()).unwrap();
    assert!(service::check_handoff(&saved).unwrap_err().to_string().contains("does not match"));
    assert_eq!(fs::read(source).unwrap(), b"{}");
}
#[test]
fn a_project_prepared_with_lift_and_legs_on_the_joints_by_an_earlier_version_still_builds() {
    use deadlock_preparation::fitting;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("source.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"target fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let mut data = fixture();
    data["report"]["rest_alignment"]["policy"] = json!(fitting::PROPORTIONS_POLICY);
    let tool = Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true});
    let svc = PreparationService::new(root, BlenderBridge {executable, executor: tool.clone()});
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled,
        serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
    let options: PreparationOptions = serde_json::from_value(json!({
        "reviewed": true, "fit_mode": "preserve_proportions", "fit_leg_joints": "joints", "fit_floor": "ankles",
        "source_roles": analysis.suggestions.source.as_ref().unwrap().roles,
        "target_roles": analysis.suggestions.target.roles, "mapping": analysis.suggestions.mapping
    })).unwrap();
    let result = svc.prepare(&project, &analysis, options, false, &compiled).unwrap();
    let mut saved = service::handoff(&project, &result).unwrap();
    // A corrected scene of a model prepared with Line up the ankles does not take
    // Move the whole character up or down chosen anew: refused before Blender runs.
    let mut chosen = saved.clone();
    chosen.preparation_options.values.insert("fit_floor".into(), json!("lift"));
    let before = tool.calls.lock().unwrap().len();
    let refused = svc.prepare(&chosen, &analysis, chosen.preparation_options.clone(), true, &compiled).unwrap_err();
    assert!(refused.to_string().contains("Model fitting changed"), "{refused}");
    assert_eq!(before, tool.calls.lock().unwrap().len());
    // Version 0.14.6 prepared Move the whole character up or down with the legs
    // on the hero's joints and stored it in the project and in its receipt.
    let mut receipt: Value = serde_json::from_slice(&fs::read(&saved.preparation_report).unwrap()).unwrap();
    receipt["options"]["fit_floor"] = json!("lift");
    fs::write(&saved.preparation_report, serde_json::to_vec(&receipt).unwrap()).unwrap();
    saved.preparation_options.values.insert("fit_floor".into(), json!("lift"));
    service::check_handoff(&saved).unwrap();
    // A changed choice still asks for a new preparation.
    let mut changed = saved.clone();
    changed.preparation_options.values.insert("fit_floor".into(), json!("ankles"));
    assert!(service::check_handoff(&changed).unwrap_err().to_string().contains("Model fitting changed"));
    // Preparing again with it is not offered.
    let before = tool.calls.lock().unwrap().len();
    let refused = svc.prepare(&saved, &analysis, saved.preparation_options.clone(), false, &compiled).unwrap_err();
    assert!(refused.to_string().contains("Leg joints"), "{refused}");
    assert_eq!(before, tool.calls.lock().unwrap().len());
    // A corrected scene keeps the choice the model was prepared with: its review
    // takes it, Blender is sent it as a correction, and the result builds.
    let floor_issue = |issues: Vec<deadlock_preparation::algorithms::ReviewIssue>| issues.iter().any(|i| i.message == fitting::LEG_FLOOR_REFUSED);
    assert!(floor_issue(service::review_issues(&saved, &analysis, &saved.preparation_options).unwrap()));
    assert!(!floor_issue(service::correction_review_issues(&saved, &analysis, &saved.preparation_options).unwrap()));
    let corrected = svc.prepare(&saved, &analysis, saved.preparation_options.clone(), true, &compiled).unwrap();
    let sent = tool.calls.lock().unwrap().last().unwrap().clone();
    assert_eq!((&sent["correction"], &sent["options"]["fit_floor"], &sent["options"]["fit_leg_joints"]), (&json!(true), &json!("lift"), &json!("joints")));
    let ready = service::handoff(&saved, &corrected).unwrap();
    assert_eq!(ready.preparation_options.values["fit_floor"], json!("lift"));
    service::check_handoff(&ready).unwrap();
    // Shorten or lengthen the legs was never prepared with the legs on the joints: refused in a correction too.
    let mut legs = saved.preparation_options.clone();
    legs.values.insert("fit_floor".into(), json!("legs"));
    assert!(floor_issue(service::correction_review_issues(&saved, &analysis, &legs).unwrap()));
    // A corrected scene of such a model with its own arms is refused as for any model with them.
    let mut own: Value = serde_json::from_slice(&fs::read(&saved.preparation_report).unwrap()).unwrap();
    own[deadlock_preparation::own_arms::AUDIT] = json!({"form": {"left": true}});
    fs::write(&saved.preparation_report, serde_json::to_vec(&own).unwrap()).unwrap();
    let mut arms = saved.preparation_options.clone();
    arms.values.insert("fit_own_arms".into(), json!(true));
    assert_eq!(service::own_arms_use(&saved, &analysis, &arms, true).unwrap_err().to_string(), deadlock_preparation::own_arms::NO_CORRECTION);
}
#[test]
fn a_mapping_preset_saved_with_lift_and_legs_on_the_joints_loads_its_matches_and_prepares() {
    use deadlock_preparation::{automap, fitting, mapping_presets};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("source.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"target fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let mut data = fixture();
    data["report"]["rest_alignment"]["policy"] = json!(fitting::PROPORTIONS_POLICY);
    let tool = Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true});
    let svc = PreparationService::new(root, BlenderBridge {executable, executor: tool.clone()});
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled,
        serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
    // A preset file as version 0.14.6 wrote it, with that pair of Fit choices.
    let key = mapping_presets::key(&analysis).unwrap();
    let file = serde_json::to_vec(&json!({"policy": mapping_presets::POLICY, "fingerprint": key, "options": {
        "fit_mode": "preserve_proportions", "fit_leg_joints": "joints", "fit_floor": "lift",
        "source_roles": analysis.suggestions.source.as_ref().unwrap().roles,
        "target_roles": analysis.suggestions.target.roles, "mapping": analysis.suggestions.mapping
    }})).unwrap();
    let restored = mapping_presets::restore_noted(serde_json::from_slice(&file).unwrap(), &key).unwrap();
    assert!(restored.feet_way_changed);
    assert!(mapping_presets::FEET_WAY_CHANGED.contains("Move the whole character up or down"));
    let mut options = restored.options;
    assert!(!options.values.contains_key("fit_floor"));
    assert_eq!(options.values["fit_leg_joints"], json!("joints"));
    // Its matches are suggested again.
    let target: Vec<_> = analysis.target.iter().map(deadlock_preparation::algorithms::Bone::from).collect();
    let suggested = automap::suggest(&analysis.analysis.bones, &analysis.analysis.weighted_bones, &target, &options).unwrap();
    assert!(!analysis.suggestions.mapping.is_empty());
    for (source, target) in &analysis.suggestions.mapping {
        assert_eq!(suggested.mapping.get(source), Some(target), "{source}");
    }
    // Reviewed, the choices have no Feet on the floor issue and prepare without stopping.
    options.values.insert("reviewed".into(), json!(true));
    let floor_issue = |issues: Vec<deadlock_preparation::algorithms::ReviewIssue>| issues.iter().any(|i| i.tab == "model fitting");
    assert!(!floor_issue(service::review_issues(&project, &analysis, &options).unwrap()));
    // Blender is told the default way for these choices; the project keeps no choice of its own.
    let result = svc.prepare(&project, &analysis, options, false, &compiled).unwrap();
    let sent = tool.calls.lock().unwrap().last().unwrap().clone();
    assert_eq!((&sent["options"]["fit_floor"], &sent["options"]["fit_leg_joints"]), (&json!("shins"), &json!("joints")));
    let receipt: Value = serde_json::from_slice(&fs::read(&result.report).unwrap()).unwrap();
    assert!(receipt["options"].get("fit_floor").is_none(), "{}", receipt["options"]);
    service::check_handoff(&service::handoff(&project, &result).unwrap()).unwrap();
}
#[test]
fn preserved_rig_survives_correction_presets_and_handoff_without_resetting_compatible_choices() {
    use deadlock_project::{MeshMapping, MaterialChoices};
    use deadlock_preparation::mapping_presets;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("input.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"original compiled fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let data: Value = serde_json::from_str(include_str!("fixtures/secondary-bones.json")).unwrap();
    let target: Vec<deadlock_skeleton::transforms::PreparedBone> = serde_json::from_value(data["target"].clone()).unwrap();
    let skeleton = deadlock_skeleton::Skeleton {
        names: target.iter().map(|b| b.name.clone()).collect(),
        parents: target.iter().map(|b| b.parent.as_ref().map_or(-1, |p| target.iter().position(|t| &t.name == p).unwrap() as i32)).collect(),
        positions: target.iter().map(|b| b.local_position).collect(), rotations: target.iter().map(|b| b.local_rotation).collect(),
        scales: target.iter().map(|b| b.local_scale).collect(), flags: vec![0x40;target.len()],
    };
    let tool = Arc::new(FixtureTool {data:data.clone(), calls:Mutex::new(vec![]), emit:true});
    let svc = PreparationService::new(root, BlenderBridge {executable,executor:tool.clone()});
    let mut project = Project::default(); project.original_model="models/test/hero.vmdl_c".into(); project.model_input_mode=ModelInputMode::RiggedHumanoid;
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.;3], &compiled, skeleton).unwrap();
    let mut options: PreparationOptions = serde_json::from_value(data["options"].clone()).unwrap();
    options.values.insert("automatic_secondary_motion".into(),json!(true));
    let preset = mapping_presets::capture(&analysis, &options).unwrap();
    let restored = mapping_presets::restore(preset, &mapping_presets::key(&analysis).unwrap()).unwrap();
    assert_eq!(restored.values["physics_roots"], json!(["appendage"]));
    assert_eq!(restored.values["automatic_secondary_motion"], true);
    assert_eq!(restored.values["reviewed"], false);
    let result = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    // A choice of the hero's own pieces made before the first preparation is this hero's: it stays.
    let mut chosen = project.clone();
    chosen.mesh_pieces.insert("body".into(), [("bag:bag".to_owned(), false)].into_iter().collect());
    assert_eq!(service::handoff(&chosen, &result).unwrap().mesh_pieces, chosen.mesh_pieces);
    let mut accepted = service::handoff(&project, &result).unwrap();
    assert_eq!(accepted.customization.secondary_motion.as_ref().unwrap().enabled,Some(true));
    assert_eq!(accepted.customization.secondary_motion.as_ref().unwrap().preset.as_deref(),Some("automatic"));
    assert!(accepted.customization.active());
    accepted.meshes.insert("body".into(),MeshMapping::One("appendage geometry".into()));
    accepted.meshes.insert("body_lod1".into(),MeshMapping::One("appendage geometry".into()));
    accepted.meshes.insert("gun".into(),MeshMapping::One("@keep".into()));
    accepted.meshes.insert("unused".into(),MeshMapping::One("@disable".into()));
    accepted.review_lods=true; accepted.textures="C:\\existing\\Heroine".into();
    let material = accepted.materials.keys().next().unwrap().clone();
    let choices: MaterialChoices = serde_json::from_value(json!({"confirmed":true,"textures":{"color":"chosen.png"},"mode":"generate"})).unwrap();
    accepted.materials.insert(material.clone(), choices.clone());
    service::check_handoff(&accepted).unwrap();
    let corrected=svc.prepare(&accepted,&analysis,options.clone(),true,&compiled).unwrap();
    let last=tool.calls.lock().unwrap().last().unwrap().clone();
    assert_eq!(last["target"].as_array().unwrap().len(), target.len()+3);
    assert_eq!(last["options"]["mapping"]["dmb_secondary_tip"],"dmb_secondary_tip");
    assert!(last["options"].get("mapping_anchors").is_none());
    let ready=service::handoff(&accepted,&corrected).unwrap();
    assert_eq!(ready.meshes,accepted.meshes); assert!(ready.review_lods);
    // The choice is kept; what the new preparation found is offered beside it.
    let mut kept=ready.materials[&material].clone();
    let offered=kept.candidates.take();
    assert_eq!(kept,choices,"offered: {offered:?}"); assert_eq!(ready.textures,accepted.textures);
    assert_eq!(offered.map(|c|c.get("color").cloned()), Some(corrected_color(&corrected, &material)));
    assert_eq!(ready.preparation_options,options); service::check_handoff(&ready).unwrap();
    // A gun part an earlier fitted gun disabled comes back unless this preparation's gun disables it too.
    let again = svc.prepare(&ready, &analysis, options.clone(), true, &compiled).unwrap();
    assert_ne!(again.report, ready.preparation_report);
    let (earlier_bytes, again_bytes) = (fs::read(&ready.preparation_report).unwrap(), fs::read(&again.report).unwrap());
    let with_disabled = |bytes: &[u8]| { let mut receipt: Value = serde_json::from_slice(bytes).unwrap();
        receipt["weapon"] = json!({"meshes": ["weapon_gun"], "replace": [], "disable": ["unused"]}); serde_json::to_vec(&receipt).unwrap() };
    fs::write(&ready.preparation_report, with_disabled(&earlier_bytes)).unwrap();
    let back = service::handoff(&ready, &again).unwrap();
    assert!(!back.meshes.contains_key("unused") && back.meshes["gun"] == MeshMapping::One("@keep".into()), "{:?}", back.meshes);
    fs::write(&again.report, with_disabled(&again_bytes)).unwrap();
    let still = service::handoff(&ready, &again).unwrap();
    assert_eq!(still.meshes, ready.meshes); assert!(still.review_lods);
    // Pieces kept for the same hero stay; after a preparation for another hero they go.
    let mut with_pieces = ready.clone();
    with_pieces.mesh_pieces.insert("body".into(), [("bag:bag".to_owned(), false)].into_iter().collect());
    fs::write(&ready.preparation_report, &earlier_bytes).unwrap();
    assert_eq!(service::handoff(&with_pieces, &again).unwrap().mesh_pieces, with_pieces.mesh_pieces);
    let mut other: Value = serde_json::from_slice(&earlier_bytes).unwrap();
    other["target_model"] = json!("models/other/hero.vmdl_c");
    fs::write(&ready.preparation_report, serde_json::to_vec(&other).unwrap()).unwrap();
    assert!(service::handoff(&with_pieces, &again).unwrap().mesh_pieces.is_empty());
    // A copy made for this hero from another hero's project, prepared for the first time: the copy
    // dropped the other hero's pieces when it was made, so a choice it holds now is this hero's.
    let original_report = ready.preparation_report.replace(".json", "-original.json");
    fs::write(&original_report, serde_json::to_vec(&other).unwrap()).unwrap();
    let mut copy = with_pieces.clone();
    copy.preparation_report.clear();
    copy.copied_report = original_report;
    assert_eq!(service::handoff(&copy, &again).unwrap().mesh_pieces, with_pieces.mesh_pieces);
    fs::write(&ready.preparation_report, earlier_bytes).unwrap(); fs::write(&again.report, again_bytes).unwrap();
    // Repeated corrections continue using the original source review choices.
    svc.prepare(&ready,&analysis,options.clone(),true,&compiled).unwrap();
    let mut changed=ready.clone(); changed.preparation_options.values.insert("physics_roots".into(),json!([]));
    assert!(service::check_handoff(&changed).unwrap_err().to_string().contains("The moving-part choices changed since this model was prepared"));
    let mut off=options; off.values.insert("preserve_physics_bones".into(),json!(false));
    assert!(svc.prepare(&ready,&analysis,off,true,&compiled).unwrap_err().to_string().contains("click Prepare model again before exporting a corrected scene"));
    accepted.meshes.insert("missing".into(),MeshMapping::One("removed mesh".into()));
    let filtered=service::handoff(&accepted,&corrected).unwrap();
    assert!(!filtered.meshes.contains_key("missing") && !filtered.review_lods);
    assert_eq!(fs::read(source).unwrap(),b"{}");
}
/// Automatic secondary motion is the physics mode a new model with kept moving parts gets
/// when its preparation is used; Automatic switched off for the same hero stays off while the
/// kept parts are the same; other kept parts or another hero start again from Automatic.
#[test]
fn automatic_motion_is_the_default_and_a_mode_switched_off_stays_with_the_same_parts() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("input.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"original compiled fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let data: Value = serde_json::from_str(include_str!("fixtures/secondary-bones.json")).unwrap();
    let target: Vec<deadlock_skeleton::transforms::PreparedBone> = serde_json::from_value(data["target"].clone()).unwrap();
    let skeleton = deadlock_skeleton::Skeleton {
        names: target.iter().map(|b| b.name.clone()).collect(),
        parents: target.iter().map(|b| b.parent.as_ref().map_or(-1, |p| target.iter().position(|t| &t.name == p).unwrap() as i32)).collect(),
        positions: target.iter().map(|b| b.local_position).collect(), rotations: target.iter().map(|b| b.local_rotation).collect(),
        scales: target.iter().map(|b| b.local_scale).collect(), flags: vec![0x40;target.len()],
    };
    let tool = Arc::new(FixtureTool {data:data.clone(), calls:Mutex::new(vec![]), emit:true});
    let svc = PreparationService::new(root, BlenderBridge {executable,executor:tool});
    let mut project = Project::default(); project.original_model="models/test/hero.vmdl_c".into(); project.model_input_mode=ModelInputMode::RiggedHumanoid;
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.;3], &compiled, skeleton).unwrap();
    let mut options: PreparationOptions = serde_json::from_value(data["options"].clone()).unwrap();
    // Without "Automatically add hair, cloth and tail motion" the project keeps no physics choice.
    options.values.remove("automatic_secondary_motion");
    let plain = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    let rig_only = service::handoff(&project, &plain).unwrap();
    assert_eq!(rig_only.customization.secondary_motion, None);
    assert!(!rig_only.customization.active());
    // A model without kept moving parts (Keep existing physics bones off): nothing either.
    // (The fixture tool always keeps its moving part, so the receipt's choices are written as such a run's.)
    let mut receipt: Value = serde_json::from_slice(&fs::read(&plain.report).unwrap()).unwrap();
    receipt["options"]["preserve_physics_bones"] = json!(false);
    receipt["options"]["automatic_secondary_motion"] = json!(true);
    fs::write(&plain.report, serde_json::to_vec(&receipt).unwrap()).unwrap();
    let still = plain.clone();
    let preserve_only = service::handoff(&project, &still).unwrap();
    assert_eq!(preserve_only.customization.secondary_motion, None);
    assert!(!preserve_only.customization.active());
    // A new project: Automatic.
    options.values.insert("automatic_secondary_motion".into(), json!(true));
    let result = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    let accepted = service::handoff(&project, &result).unwrap();
    let motion = |p: &Project| p.customization.secondary_motion.as_ref().and_then(|m| m.enabled);
    assert_eq!(motion(&accepted), Some(true));
    assert!(accepted.customization.active() && accepted.customization.model_enabled());
    // Preserve original physics chosen afterwards (Automatic off), then prepared again.
    let mut preserve = accepted.clone();
    preserve.customization.secondary_motion.as_mut().unwrap().enabled = Some(false);
    preserve.customization.secondary_motion.as_mut().unwrap().profiles = Some([("appendage".to_owned(), "soft".to_owned())].into_iter().collect());
    let again = svc.prepare(&preserve, &analysis, options.clone(), true, &compiled).unwrap();
    assert_eq!(motion(&service::handoff(&preserve, &again).unwrap()), Some(false), "same parts");
    // Other kept parts than the saved ones: the physics choice starts again, from Automatic.
    let mut other_parts = preserve.clone();
    other_parts.preparation_options.values.insert("physics_roots".into(), json!(["another_part"]));
    let moved = service::handoff(&other_parts, &again).unwrap();
    assert_eq!(motion(&moved), Some(true), "other parts");
    assert_eq!(moved.customization.secondary_motion.as_ref().unwrap().profiles, None);
    // Automatic kept on stays on with other parts.
    let mut automatic = accepted.clone();
    automatic.preparation_options.values.insert("physics_roots".into(), json!(["another_part"]));
    assert_eq!(motion(&service::handoff(&automatic, &again).unwrap()), Some(true));
    // A model prepared for another hero starts from Automatic.
    let earlier = fs::read(&preserve.preparation_report).unwrap();
    let mut other: Value = serde_json::from_slice(&earlier).unwrap();
    other["target_model"] = json!("models/other/hero.vmdl_c");
    fs::write(&preserve.preparation_report, serde_json::to_vec(&other).unwrap()).unwrap();
    assert_eq!(motion(&service::handoff(&preserve, &again).unwrap()), Some(true), "another hero");
    fs::write(&preserve.preparation_report, earlier).unwrap();
}
#[test]
fn shape_keys_require_an_explicit_choice_before_conversion_and_keep_it_in_the_receipt() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    fs::create_dir(&root).unwrap();
    let source = root.join("input.gltf");
    fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c");
    fs::write(&compiled, b"original compiled fixture").unwrap();
    let executable = root.join("blender.exe");
    fs::write(&executable, b"fixture").unwrap();
    let mut data = fixture();
    data["inspection"]["morphs"] = json!([{"name":"body/Smile","mesh":"body","shape":"Smile"}]);
    let tool = Arc::new(FixtureTool {data:data.clone(),calls:Mutex::new(vec![]),emit:true});
    let svc = PreparationService::new(root, BlenderBridge {executable, executor:tool.clone()});
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.;3], &compiled,
        serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
    let mut options:PreparationOptions=serde_json::from_value(json!({"reviewed":true,"source_roles":analysis.suggestions.source.as_ref().unwrap().roles,"target_roles":analysis.suggestions.target.roles,"mapping":analysis.suggestions.mapping})).unwrap();
    let issues = service::review_issues(&project,&analysis,&options).unwrap();
    assert_eq!(issues.len(),1);
    assert_eq!(issues[0].tab,"shape keys");
    assert!(issues[0].message.contains("Keep the saved shape"));
    let before=tool.calls.lock().unwrap().len();
    for choice in [json!(""),json!("discard"),json!(true)] {
        options.values.insert("shape_key_mode".into(),choice);
        let error=svc.prepare(&project,&analysis,options.clone(),false,&compiled).unwrap_err();
        assert!(error.to_string().contains("before Blender starts"));
        assert_eq!(tool.calls.lock().unwrap().len(),before);
    }
    for choice in ["current_static","basis_static"] {
        options.values.insert("shape_key_mode".into(),json!(choice));
        assert!(service::review_issues(&project,&analysis,&options).unwrap().is_empty());
        let result=svc.prepare(&project,&analysis,options.clone(),false,&compiled).unwrap();
        assert_eq!(tool.calls.lock().unwrap().last().unwrap()["options"]["shape_key_mode"],choice);
        let prepared=service::handoff(&project,&result).unwrap();
        assert_eq!(prepared.preparation_options.values["shape_key_mode"],choice);
        service::check_handoff(&prepared).unwrap();
    }
    // An expression chosen in the project is a valid choice, read from the project (not the inspection).
    let expression=with_face(&project,json!({"body/Smile":0.5}));
    options.values.remove("shape_key_mode");
    assert!(service::review_issues(&expression,&analysis,&options).unwrap().is_empty());
    // The review's issues name the Shape keys tab.
    assert_eq!(service::review_issues(&project,&analysis,&options).unwrap()[0].message, service::shape_key_choice_needed(1));
    options.values.insert("shape_key_mode".into(),json!("discard"));
    assert_eq!(service::review_issues(&project,&analysis,&options).unwrap()[0].message, "Choose a supported Shape key handling option on the Shape keys tab.");
    assert_eq!(fs::read(source).unwrap(),b"{}");
}
/// The project with an expression (Prepare model → Shape keys): customization on, the face on.
fn with_face(project: &Project, weights: Value) -> Project {
    let mut project = project.clone();
    project.customization = serde_json::from_value(json!({"enabled":true,"face":{"enabled":true,"mode":"static","weights":weights}})).unwrap();
    project
}
#[test]
fn an_expression_chosen_after_the_check_prepares_without_a_new_check_and_holds_the_handoff() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    fs::create_dir(&root).unwrap();
    let source = root.join("input.gltf");
    fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c");
    fs::write(&compiled, b"original compiled fixture").unwrap();
    let executable = root.join("blender.exe");
    fs::write(&executable, b"fixture").unwrap();
    let mut data = fixture();
    data["inspection"]["morphs"] = json!([{"name":"body/Smile","mesh":"body","shape":"Smile","own":true},{"name":"body/Blink","mesh":"body","shape":"Blink","own":true}]);
    let tool = Arc::new(FixtureTool {data:data.clone(),calls:Mutex::new(vec![]),emit:true});
    let svc = PreparationService::new(root, BlenderBridge {executable, executor:tool.clone()});
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    // The check is made without an expression.
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.;3], &compiled,
        serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
    assert!(analysis.geometry_customization.face.is_none());
    assert_eq!(analysis.analysis.morphs[0].own, Some(true));
    let inspections = || tool.calls.lock().unwrap().iter().filter(|job| job["operation"] == "inspect").count();
    assert_eq!(inspections(), 1);
    let options:PreparationOptions=serde_json::from_value(json!({"reviewed":true,"source_roles":analysis.suggestions.source.as_ref().unwrap().roles,"target_roles":analysis.suggestions.target.roles,"mapping":analysis.suggestions.mapping})).unwrap();
    // The expression is chosen afterwards: it prepares with the same check.
    let chosen = with_face(&project, json!({"body/Smile":0.5}));
    assert!(service::review_issues(&chosen,&analysis,&options).unwrap().is_empty());
    let result = svc.prepare(&chosen, &analysis, options.clone(), false, &compiled).unwrap();
    assert_eq!(inspections(), 1, "no new check");
    let job = tool.calls.lock().unwrap().last().unwrap().clone();
    assert_eq!(job["face"]["weights"], json!({"body/Smile":0.5}));
    assert_eq!(job["face"]["enabled"], true);
    let receipt: Value = serde_json::from_slice(&fs::read(&result.report).unwrap()).unwrap();
    assert_eq!(receipt["geometry_customization"]["face"]["weights"], json!({"body/Smile":0.5}));
    let prepared = service::handoff(&chosen, &result).unwrap();
    service::check_handoff(&prepared).unwrap();
    // The saved preparation says which expression it holds.
    let (inspected, _, record) = service::resume(&prepared).unwrap();
    assert_eq!(json!(service::MadeWith::of(&inspected, &record))["expression"], json!({"enabled":true,"mode":"static","weights":{"body/Smile":0.5}}));
    // Another model file chosen after the check is refused before Blender starts. The checked file
    // (also changed on disk since), a copy of it elsewhere, the app's own copies, one that is gone and none are not.
    let named = |file: &Path| { let mut project = chosen.clone(); project.preparation_source = file.to_str().unwrap().into(); project };
    let folder = source.parent().unwrap();
    let (other, moved) = (folder.join("other.gltf"), folder.join("moved.gltf"));
    fs::write(&other, b"{\"other\":1}").unwrap();
    fs::copy(&source, &moved).unwrap();
    let calls = tool.calls.lock().unwrap().len();
    let refusal = svc.prepare(&named(&other), &analysis, options.clone(), false, &compiled).unwrap_err().to_string();
    assert!(refusal.ends_with(provenance::MODEL_FILE_NOT_CHECKED), "{refusal}");
    assert_eq!(tool.calls.lock().unwrap().len(), calls, "refused before Blender starts");
    fs::write(&source, b"{ }").unwrap();
    fs::write(folder.join("humanoid_preparation").join("copy.gltf"), b"[]").unwrap();
    for file in [source.as_path(), &moved, Path::new(&analysis.source), &folder.join("humanoid_preparation").join("copy.gltf"), &temp.path().join("gone").join("input.gltf"), Path::new("")] {
        svc.prepare(&named(file), &analysis, options.clone(), false, &compiled).unwrap();
    }
    fs::write(&source, b"{}").unwrap();
    // A further change of the expression needs a new preparation before Analyze and Build.
    let mut changed = prepared.clone();
    changed.customization.face.as_mut().unwrap().weights = Some([("body/Smile".to_string(), 0.75)].into());
    let refusal = service::check_handoff(&changed).unwrap_err().to_string();
    assert!(refusal.ends_with(provenance::PROPS_OR_EXPRESSION_CHANGED), "{refusal}");
    let mut off = prepared.clone();
    off.customization.face.as_mut().unwrap().enabled = Some(false);
    assert!(service::check_handoff(&off).unwrap_err().to_string().contains(provenance::PROPS_OR_EXPRESSION_CHANGED));
    // A correction keeps the expression of the preparation it corrects, and refuses another one.
    let before = tool.calls.lock().unwrap().len();
    assert!(svc.prepare(&changed, &analysis, options.clone(), true, &compiled).unwrap_err().to_string().contains(provenance::PROPS_OR_EXPRESSION_CHANGED));
    assert_eq!(tool.calls.lock().unwrap().len(), before, "refused before Blender starts");
    let corrected = svc.prepare(&prepared, &analysis, options.clone(), true, &compiled).unwrap();
    assert!(tool.calls.lock().unwrap().last().unwrap()["face"].is_null(), "the corrected scene already holds the expression");
    let receipt: Value = serde_json::from_slice(&fs::read(&corrected.report).unwrap()).unwrap();
    assert_eq!(receipt["geometry_customization"]["face"]["weights"], json!({"body/Smile":0.5}));
    service::check_handoff(&service::handoff(&prepared, &corrected).unwrap()).unwrap();
    // An attached prop added after the check still needs a new check.
    let mut prop = chosen.clone();
    prop.customization.equipment = Some(serde_json::from_value(json!({"enabled":true,"props":[{"enabled":true,"source":source.to_str().unwrap(),"bone":"head"}]})).unwrap());
    let before = tool.calls.lock().unwrap().len();
    let refusal = svc.prepare(&prop, &analysis, options.clone(), false, &compiled).unwrap_err().to_string();
    assert!(refusal.ends_with(provenance::PROPS_CHANGED), "{refusal}");
    assert_eq!(tool.calls.lock().unwrap().len(), before);
    // So does a prop whose choices changed after the check (the same number of props), and
    // before Analyze and Build such a prop needs a new preparation.
    let mut checked = analysis.clone();
    checked.geometry_customization.props.push(provenance::PropRecord {
        selection: provenance::PropSelection {
            choice: provenance::customization_selection(&prop).unwrap().props.remove(0),
            mode: Some("rigid".into()),
            source_files: vec![provenance::SourceProof { relative: "input.gltf".into(), sha256: "0".repeat(64) }],
        },
        source: source.to_str().unwrap().into(),
        source_sha256: "0".repeat(64),
        analysis: analysis.analysis.clone(),
    });
    prop.customization.equipment = Some(serde_json::from_value(json!({"enabled":true,"props":[{"enabled":true,"source":source.to_str().unwrap(),"bone":"head","scale":2.0}]})).unwrap());
    let refusal = svc.prepare(&prop, &checked, options.clone(), false, &compiled).unwrap_err().to_string();
    assert!(refusal.ends_with(provenance::PROPS_CHANGED), "{refusal}");
    assert_eq!(tool.calls.lock().unwrap().len(), before);
    let refusal = provenance::check_customization_selection(&prop, &checked.geometry_customization).unwrap_err().to_string();
    assert!(refusal.ends_with(provenance::PROPS_OR_EXPRESSION_CHANGED), "{refusal}");
    assert_eq!(fs::read(source).unwrap(),b"{}");
}
#[test]
fn inspect_prepare_handoff_correction_relocation_and_revocation() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    fs::create_dir(&root).unwrap();
    let source = root.join("input.gltf");
    fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c");
    fs::write(&compiled, b"original compiled fixture").unwrap();
    let executable = root.join("blender.exe");
    fs::write(&executable, b"fixture").unwrap();
    let data = fixture();
    let tool = Arc::new(FixtureTool {
        data: data.clone(),
        calls: Mutex::new(vec![]),
        emit: true,
    });
    let timing = deadlock_core::TimingRecorder::new("Preparation qualification");
    let svc = PreparationService {
        project_root: root.clone(),
        cancel: deadlock_core::CancellationToken::new(),
        weapon_reference: None,
        arm_poses: None,
        no_arm_poses: deadlock_preparation::own_arms::Fallback::Poses,
        timing: Some(service::PreparationTimings {
            recorder: timing.clone(),
            parent_id: None,
        }),
        bridge: BlenderBridge {
            executable,
            executor: tool.clone(),
        },
    };
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let analysis = svc
        .inspect(
            &project,
            source.to_str().unwrap(),
            [0.; 3],
            &compiled,
            serde_json::from_value(data["skeleton"].clone()).unwrap(),
        )
        .unwrap();
    assert!(Path::new(&analysis.root).join("analysis.json").is_file());
    let options:PreparationOptions=serde_json::from_value(json!({"reviewed":true,"source_roles":analysis.suggestions.source.as_ref().unwrap().roles,"target_roles":analysis.suggestions.target.roles,"mapping":analysis.suggestions.mapping})).unwrap();
    assert!(
        svc.prepare(
            &project,
            &analysis,
            PreparationOptions::default(),
            false,
            &compiled
        )
        .is_err()
    );
    let result = svc
        .prepare(&project, &analysis, options.clone(), false, &compiled)
        .unwrap();
    let prepared = service::handoff(&project, &result).unwrap();
    assert!(prepared.meshes.is_empty());
    assert!(!prepared.review_lods);
    assert!(prepared.material_mapping.is_empty());
    service::check_handoff(&prepared).unwrap();
    let receipt: Value = serde_json::from_slice(&fs::read(&result.report).unwrap()).unwrap();
    assert_eq!(receipt["native_compiler_validated"], false);
    assert_eq!(
        receipt["export_validation"]["target_bones"]["required_names_and_parents_match"],
        true
    );
    assert!(Path::new(&prepared.mesh_template).is_file());
    let corrected = svc
        .prepare(&prepared, &analysis, options, true, &compiled)
        .unwrap();
    let calls = tool.calls.lock().unwrap();
    let job = calls.last().unwrap();
    assert_eq!(job["correction"], true);
    assert_eq!(job["rotation"], json!([0., 0., 0.]));
    assert!(job.get("garment_source").is_none());
    assert!(job.get("props").is_none());
    assert!(job.get("face").is_none());
    assert_eq!(job["options"]["mapping"]["pelvis"], "pelvis");
    drop(calls);
    let ready = service::handoff(&prepared, &corrected).unwrap();
    let report = timing.report();
    for name in [
        "Verify Blender launch",
        "Stage character source and dependencies",
        "Inspect source geometry in Blender",
        "Prepare geometry in Blender",
        "Export and validate prepared DMX",
        "Assemble and verify preparation handoff",
        "Re-export corrected Blender scene",
    ] {
        assert!(
            report
                .steps
                .iter()
                .any(|s| s.name == name && s.status == deadlock_core::TimingStatus::Succeeded),
            "{name}"
        );
    }
    assert!(
        report
            .steps
            .iter()
            .any(|s| s.name == "Validate humanoid review"
                && s.status == deadlock_core::TimingStatus::Failed)
    );

    let profile = root.join("project.json");
    let mut saved = ready.clone();
    saved.save(&profile).unwrap();
    let moved = temp.path().join("moved");
    fs::rename(&root, &moved).unwrap();
    let moved_project = Project::load(&moved.join("project.json")).unwrap();
    let (resumed, _, _) = service::resume(&moved_project).unwrap();
    assert!(Path::new(&resumed.source).is_file());
    assert!(resumed.root.starts_with(moved.to_str().unwrap()));
    service::check_handoff(&moved_project).unwrap();
    fs::write(&moved_project.dmx, b"changed").unwrap();
    assert!(service::check_handoff(&moved_project).is_err());
}
/// Load and check: a file that is gone is named with what it is and where it was, as the message itself.
#[test]
fn a_file_that_is_gone_is_named_when_the_model_is_checked() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    fs::create_dir(&root).unwrap();
    let (source, compiled, executable) = (root.join("source.gltf"), root.join("hero.vmdl_c"), root.join("blender.exe"));
    fs::write(&source, b"{}").unwrap();
    fs::write(&compiled, b"target fixture").unwrap();
    fs::write(&executable, b"fixture").unwrap();
    let data = fixture();
    let tool = Arc::new(FixtureTool { data: data.clone(), calls: Mutex::new(vec![]), emit: true });
    let svc = PreparationService::new(root.clone(), BlenderBridge { executable, executor: tool });
    let gone = temp.path().join("own").join("gone.glb");
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let mut with_gun = project.clone();
    with_gun.preparation_options.values.insert("weapon_source".into(), json!(gone));
    let mut with_garment = project.clone();
    with_garment.customization = serde_json::from_value(json!({"enabled": true, "clothing": {"enabled": true, "source": gone, "mode": "weighted"}})).unwrap();
    let mut with_props = project.clone();
    with_props.customization = serde_json::from_value(json!({"enabled": true, "equipment": {"enabled": true, "props": [
        {"enabled": false, "source": source, "bone": "head"}, {"enabled": true, "source": gone, "bone": "head"}]}})).unwrap();
    for (project, model, what) in [
        (&with_gun, &source, "The gun file"),
        (&with_garment, &source, "The garment file"),
        (&with_props, &source, "The file of attached prop 2"),
        (&project, &gone, "The model file"),
    ] {
        let error = svc.inspect(project, model.to_str().unwrap(), [0.; 3], &compiled, serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap_err();
        let deadlock_preparation::Error::Core(deadlock_core::CoreError::Integrity(message)) = &error else { panic!("{what}: {error:?}") };
        let first = message.lines().next().unwrap();
        assert!(first.starts_with(&format!("{what} cannot be opened: {}: ", gone.display())) && first.ends_with("(os error 3)"), "{message}");
    }
}
/// A garment, a prop or the model that is not chosen, or is a folder or a file of another kind, is named, and so is the gun file.
#[test]
fn a_chosen_file_that_is_no_model_is_named_for_what_it_is() {
    use deadlock_preparation::source::Chosen;
    let temp = tempfile::tempdir().unwrap();
    let root = deadlock_project::asset_paths::resolve(temp.path()).unwrap().join("project");
    fs::create_dir_all(root.join("folder.glb")).unwrap();
    let (source, picture, compiled, executable) = (root.join("source.gltf"), root.join("picture.png"), root.join("hero.vmdl_c"), root.join("blender.exe"));
    for (file, content) in [(&source, "{}"), (&picture, "png"), (&compiled, "target fixture"), (&executable, "fixture")] { fs::write(file, content).unwrap(); }
    let data = fixture();
    let svc = PreparationService::new(root.clone(), BlenderBridge { executable, executor: Arc::new(FixtureTool { data: data.clone(), calls: Mutex::new(vec![]), emit: true }) });
    let shown = |path: &Path| deadlock_core::safety::plain_path(path).display().to_string();
    for chosen in [Chosen::Model, Chosen::Gun, Chosen::Garment, Chosen::Prop(2)] {
        for (file, sentence) in [
            (String::new(), chosen.not_chosen()),
            (shown(&root.join("folder.glb")), format!("{}: {}", chosen.is_folder(), shown(&root.join("folder.glb")))),
            (shown(&picture), format!("{}: {}", chosen.other_kind(), shown(&picture))),
        ] {
            // Without a gun file the model's own gun is used.
            if chosen == Chosen::Gun && file.is_empty() { continue; }
            let mut project = Project::default();
            project.original_model = "models/test/hero.vmdl_c".into();
            project.model_input_mode = ModelInputMode::RiggedHumanoid;
            let mut model = source.to_str().unwrap().to_owned();
            match chosen {
                Chosen::Model => model = file,
                Chosen::Gun => { project.preparation_options.values.insert("weapon_source".into(), json!(file)); }
                Chosen::Garment => project.customization = serde_json::from_value(json!({"enabled": true, "clothing": {"enabled": true, "source": file, "mode": "weighted"}})).unwrap(),
                Chosen::Prop(_) => project.customization = serde_json::from_value(json!({"enabled": true, "equipment": {"enabled": true, "props": [
                    {"enabled": false, "source": source, "bone": "head"}, {"enabled": true, "source": file, "bone": "head"}]}})).unwrap(),
            }
            let error = svc.inspect(&project, &model, [0.; 3], &compiled, serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap_err();
            assert!(matches!(&error, deadlock_preparation::Error::Core(deadlock_core::CoreError::Integrity(message)) if *message == sentence), "{sentence}: {error:?}");
        }
    }
}
/// Blender stopped by an error of its worker, as `CommandSpec` runs end with one; the last field: the worker marks it as said for the user.
struct RefusingTool(FixtureTool, &'static str, bool);
impl ToolExecutor for RefusingTool {
    fn run(&self, spec: &CommandSpec) -> CoreResult<ProcessResult> {
        let result = self.0.run(spec)?;
        let Some(job) = self.0.calls.lock().unwrap().last().cloned() else { return Ok(result) };
        fs::write(job["result"].as_str().unwrap(), json!({"status": "error", "error": self.1, "refused": self.2}).to_string()).unwrap();
        Err(deadlock_core::CoreError::ToolFailed { program: "blender.exe".into(), code: Some(23), stdout: result.stdout_path, stderr: result.stderr_path, diagnostics: format!("ValueError: {}", self.1) })
    }
}
/// What the worker refuses: its sentence is the first line, which the app shows as the message, and what Blender
/// wrote follows. Any other failure of the worker stays the failure of a tool, whatever its words.
#[test]
fn what_blender_refuses_is_said_in_the_workers_words() {
    let check = |said: &'static str, refused: bool| {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        fs::create_dir(&root).unwrap();
        let (source, garment, compiled, executable) = (root.join("source.gltf"), root.join("coat.gltf"), root.join("hero.vmdl_c"), root.join("blender.exe"));
        for (file, content) in [(&source, "{}"), (&garment, "{ }"), (&compiled, "target fixture"), (&executable, "fixture")] { fs::write(file, content).unwrap(); }
        let data = fixture();
        let tool = Arc::new(RefusingTool(FixtureTool { data: data.clone(), calls: Mutex::new(vec![]), emit: true }, said, refused));
        let svc = PreparationService::new(root.clone(), BlenderBridge { executable, executor: tool });
        let mut project = Project::default();
        project.original_model = "models/test/hero.vmdl_c".into();
        project.model_input_mode = ModelInputMode::RiggedHumanoid;
        project.customization = serde_json::from_value(json!({"enabled": true, "clothing": {"enabled": true, "source": garment, "mode": "weighted"}})).unwrap();
        svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled, serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap_err()
    };
    for said in ["Clothing has unweighted vertices: Cone. Weight the fitted garment to the same source rig in Blender before importing.", "Weighted clothing needs a source character armature.", "No armature: switch to Unrigged Humanoid."] {
        let error = check(said, true);
        let deadlock_preparation::Error::Core(deadlock_core::CoreError::Integrity(message)) = &error else { panic!("{error:?}") };
        assert_eq!(message.lines().next(), Some(said));
        assert!(message.contains(deadlock_preparation::blender::REFUSED) && message.contains("exit code 23") && message.contains("ValueError"), "{message}");
    }
    for said in ["could not broadcast input array", "Clothing: list index out of range", "Non-finite deformation."] {
        let error = check(said, false);
        assert!(matches!(&error, deadlock_preparation::Error::Core(deadlock_core::CoreError::ToolFailed { .. })), "{error:?}");
    }
}
/// What the app itself refuses of the garment, the gun file and the props is the message, with the prop's number on the page.
#[test]
fn what_the_check_refuses_of_a_garment_a_gun_and_a_prop_is_the_message() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    fs::create_dir(&root).unwrap();
    let (source, other, compiled, executable) = (root.join("source.gltf"), root.join("other.gltf"), root.join("hero.vmdl_c"), root.join("blender.exe"));
    for (file, content) in [(&source, "{}"), (&other, "{ }"), (&compiled, "target fixture"), (&executable, "fixture")] { fs::write(file, content).unwrap(); }
    let data = fixture();
    let svc = PreparationService::new(root.clone(), BlenderBridge { executable, executor: Arc::new(FixtureTool { data: data.clone(), calls: Mutex::new(vec![]), emit: true }) });
    let bone = data["skeleton"]["m_boneName"][0].clone();
    let garment = |file: &Path, mode: &str| (json!({"enabled": true, "clothing": {"enabled": true, "source": file, "mode": mode}}), None);
    let prop = |file: &Path, bone: &Value| (json!({"enabled": true, "equipment": {"enabled": true, "props": [{"enabled": false, "source": other, "bone": bone}, {"enabled": true, "source": file, "bone": bone}]}}), None);
    for ((customization, gun), sentence) in [
        (garment(&other, "simulated"), service::GARMENT_SIMULATED.to_owned()),
        (garment(&source, "weighted"), service::GARMENT_IS_MODEL.to_owned()),
        ((json!({}), Some(&source)), service::GUN_IS_MODEL.to_owned()),
        (prop(&other, &json!("no_such_bone")), service::prop_without_bone(2)),
        (prop(&source, &bone), service::prop_is_model(2)),
        // The fixture's Blender finds a skeleton in every file.
        (prop(&other, &bone), service::prop_not_rigid(2)),
    ] {
        let mut project = Project::default();
        project.original_model = "models/test/hero.vmdl_c".into();
        project.model_input_mode = ModelInputMode::RiggedHumanoid;
        project.customization = serde_json::from_value(customization).unwrap();
        if let Some(gun) = gun { project.preparation_options.values.insert("weapon_source".into(), json!(gun)); }
        let error = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled, serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap_err();
        assert!(matches!(&error, deadlock_preparation::Error::Core(deadlock_core::CoreError::Integrity(message)) if *message == sentence), "{sentence}: {error:?}");
    }
}
/// A mesh mirrored by its transform is baked with its shape keys, whose positions Blender leaves alone otherwise.
#[test]
fn a_mirrored_mesh_is_baked_with_its_shape_keys() {
    assert!(include_str!("../resources/blender/scene_isolation.py").contains("obj.data.transform(matrix, shape_keys=True)"));
}
#[test]
fn no_fresh_receipt_cannot_reuse_prior_success() {
    let temp = tempfile::tempdir().unwrap();
    let tool = Arc::new(FixtureTool {
        data: fixture(),
        calls: Mutex::new(vec![]),
        emit: false,
    });
    let bridge = BlenderBridge {
        executable: temp.path().join("blender.exe"),
        executor: tool,
    };
    fs::write(
        temp.path().join("blender-result.json"),
        b"{\"status\":\"ok\"}",
    )
    .unwrap();
    let result: deadlock_preparation::Result<Value> =
        bridge.inspect(Path::new("input.gltf"), temp.path(), [0.; 3], None, None, None);
    assert!(result.is_err());
    assert!(!temp.path().join("blender-result.json").exists());
}
#[test]
fn garment_provenance_allows_identical_move_but_rejects_changed_dependency() {
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("input");
    fs::create_dir(&input).unwrap();
    fs::write(input.join("cloth.bin"), b"cloth vertices").unwrap();
    let source = input.join("cloth.gltf");
    fs::write(&source, b"{\"buffers\":[{\"uri\":\"cloth.bin\"}]}").unwrap();
    let staged =
        source::stage_source(source.to_str().unwrap(), &temp.path().join("stage"), None).unwrap();
    let mut project:Project=serde_json::from_value(json!({"customization":{"enabled":true,"clothing":{"enabled":true,"source":source.to_str().unwrap(),"mode":"weighted"}}})).unwrap();
    let mut record = provenance::clothing_selection(&project).unwrap().unwrap();
    record.source_files = provenance::source_proof(&source, &staged).unwrap();
    let moved = temp.path().join("moved");
    fs::rename(&input, &moved).unwrap();
    project.customization.clothing.as_mut().unwrap().source =
        Some(moved.join("cloth.gltf").to_str().unwrap().into());
    provenance::check_clothing_selection(&project, Some(&record)).unwrap();
    fs::write(moved.join("cloth.bin"), b"modified").unwrap();
    assert!(provenance::check_clothing_selection(&project, Some(&record)).is_err());
}
/// A project prepared with the gun choice `weapon` (none: Null) on a hero with one gun, or one in each hand.
struct WithGun {
    _temp: tempfile::TempDir,
    svc: PreparationService,
    tool: Arc<FixtureTool>,
    analysis: service::Analysis,
    compiled: std::path::PathBuf,
    project: Project,
}
impl WithGun {
    fn new(mode: ModelInputMode, dual: bool, weapon: Value) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
        let source = root.join("input.gltf"); fs::write(&source, b"{}").unwrap();
        let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"original compiled fixture").unwrap();
        let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
        let mut data = fixture();
        // A barrel of 21 rings with a handle below its rear end, from `at` along x.
        let gun = |at: [f64; 3]| {
            let mut points = vec![];
            for (rings, x0, dx, z0, dz) in [(21, -0.06, 0.012, 0.05, 0.), (11, 0., 0., -0.08, 0.01)] {
                for i in 0..rings {
                    for (a, b) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
                        let (along, up) = (f64::from(i) * dx, f64::from(i) * dz);
                        let side = if dx > 0. { [0., a * 0.02] } else { [a * 0.025, 0.] };
                        points.push([at[0] + x0 + along + side[0], at[1] + b * 0.015, at[2] + z0 + up + side[1]]);
                    }
                }
            }
            points
        };
        let candidate = |name: &str, bone: &str, at: [f64; 3]| json!({"id": name, "objects": [name], "vertices": 128, "bounds": [[-1., -1., 0.], [1., 1., 2.]],
            "sample": gun(at), "attach_bone": bone, "attach_kind": "bone_parent", "keywords": ["pistol"], "elongation": 3.});
        let original = |side: &str, at: [f64; 3]| json!({"side": side, "meshes": [format!("hero_gun_{side}")], "primary": [format!("hero_gun_{side}")],
            "points": gun(at), "weights": vec![vec![("hand_R", 1.0)]; 128], "bones": ["hand_R"]});
        let sides = if dual { vec![original("right", [-0.9, 0.3, 1.5]), original("left", [0.9, 0.3, 1.5])] } else { vec![] };
        let reference = json!({"policy": deadlock_preparation::weapon::POLICY, "source": "meshes", "meshes": ["hero_gun_right"], "primary": ["hero_gun_right"],
            "model_meshes": ["hero_body", "hero_gun_right"], "points": gun([-0.9, 0.3, 1.5]), "weights": vec![vec![("hand_R", 1.0)]; 128], "bones": ["hand_R"], "sides": sides});
        // What Blender reports of the fitted guns.
        if weapon["action"] == "replace" {
            data["report"]["weapon"] = json!({"policy": deadlock_preparation::weapon::POLICY, "meshes": ["weapon_gun"], "objects": ["Gun_A"], "action": "replace"});
            if dual && weapon["left"]["keep"] != true {
                data["report"]["weapon"]["hands"] = json!([{"side": "right", "meshes": ["weapon_gun"]}, {"side": "left", "meshes": ["weapon_l_gun"]}]);
            }
        }
        let tool = Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true});
        let svc = PreparationService::new(root, BlenderBridge {executable, executor: tool.clone()});
        let mut project = Project::default();
        project.original_model = "models/test/hero.vmdl_c".into();
        project.model_input_mode = ModelInputMode::RiggedHumanoid;
        let mut analysis = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled, serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
        analysis.analysis.weapons = serde_json::from_value(json!([candidate("Gun_A", "mixamorig:RightHand", [-0.9, 0., 1.5]), candidate("Gun_B", "mixamorig:LeftHand", [0.9, 0., 1.5])])).unwrap();
        analysis.weapon_reference = Some(serde_json::from_value(reference).unwrap());
        let mut options: PreparationOptions = serde_json::from_value(json!({"reviewed":true,"source_roles":analysis.suggestions.source.as_ref().unwrap().roles,"target_roles":analysis.suggestions.target.roles,"mapping":analysis.suggestions.mapping})).unwrap();
        if !weapon.is_null() { options.values.insert("weapon".into(), weapon); }
        let result = svc.prepare(&project, &analysis, options, false, &compiled).unwrap();
        let mut project = service::handoff(&project, &result).unwrap();
        project.model_input_mode = mode;
        // A weapon model's record says so.
        if mode == ModelInputMode::Weapon {
            let mut record: Value = serde_json::from_slice(&fs::read(&project.preparation_report).unwrap()).unwrap();
            record["rest_alignment"]["policy"] = json!(deadlock_preparation::weapon::POLICY);
            fs::write(&project.preparation_report, serde_json::to_vec(&record).unwrap()).unwrap();
        }
        // The saved inspection names the hero's guns, as one read from the game files does.
        let inspected = Path::new(&project.preparation_report).parent().unwrap().join("../analysis.json");
        let mut saved: Value = serde_json::from_slice(&fs::read(&inspected).unwrap()).unwrap();
        saved["weapon_reference"] = serde_json::to_value(&analysis.weapon_reference).unwrap();
        fs::write(&inspected, serde_json::to_vec(&saved).unwrap()).unwrap();
        Self {_temp: temp, svc, tool, analysis, compiled, project}
    }
    /// The project saved with another gun choice and opened again.
    fn saved_with(&self, weapon: Value) -> Project {
        let mut project = self.project.clone();
        project.preparation_options.values.insert("weapon".into(), weapon);
        serde_json::from_slice(&serde_json::to_vec(&project).unwrap()).unwrap()
    }
    fn passes(&self, weapon: Value) {
        service::check_handoff(&self.saved_with(weapon.clone())).unwrap_or_else(|e| panic!("{weapon}: {e}"));
    }
    fn refuses(&self, weapon: Value) {
        self.refuses_with(weapon, "The gun's placement changed since this model was prepared.");
    }
    fn refuses_choices(&self, weapon: Value) {
        self.refuses_with(weapon, "The gun choices changed since this model was prepared.");
    }
    fn refuses_with(&self, weapon: Value, sentence: &str) {
        let refusal = service::check_handoff(&self.saved_with(weapon.clone())).expect_err(&weapon.to_string());
        assert_eq!(refusal.to_string(), sentence, "{weapon}");
    }
    /// The preparation's record with other content.
    fn record(&self, change: impl FnOnce(&mut Value)) {
        let mut record: Value = serde_json::from_slice(&fs::read(&self.project.preparation_report).unwrap()).unwrap();
        change(&mut record);
        fs::write(&self.project.preparation_report, serde_json::to_vec(&record).unwrap()).unwrap();
    }
}
/// `base` with the keys of `more` (one level down for the left hand).
fn with(base: &Value, more: Value) -> Value {
    let mut out = base.clone();
    for (key, value) in more.as_object().unwrap() {
        if key == "left" && out["left"].is_object() { out["left"] = with(&out["left"], value.clone()); } else { out[key.as_str()] = value.clone(); }
    }
    out
}
fn moves() -> Vec<Value> {
    vec![json!({"offset": [1, 0, 0]}), json!({"offset": [0, 0.05, 0]}), json!({"offset": [0, 0, -0.25]}), json!({"roll": 90}), json!({"pitch": -1}), json!({"yaw": 0.5}), json!({"scale": 1.01}), json!({"flip": true})]
}

#[test]
fn a_gun_moved_after_the_model_was_prepared_needs_a_new_conversion() {
    let base = json!({"enabled": true, "action": "replace", "objects": ["Gun_A"]});
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, base.clone());
    service::check_handoff(&gun.project).unwrap();
    for change in moves() { gun.refuses(with(&base, change)); }
    // Starting values written out, or stored as null, are the ones never set; rounding and a whole turn move nothing.
    let start = json!({"flip": false, "roll": 0, "pitch": 0.0, "yaw": 0, "scale": 1, "offset": [0, 0, 0]});
    gun.passes(with(&with(&base, start.clone()), json!({"left": start})));
    gun.passes(with(&base, json!({"flip": null, "roll": null, "scale": null, "offset": null, "left": null})));
    gun.passes(with(&base, json!({"scale": 1.0000000000000002, "offset": [1e-9, 0, -1e-9], "yaw": 360})));
    // A hero with one gun: the left hand's numbers move nothing.
    for change in moves() { gun.passes(with(&base, json!({"left": change}))); }

    // Prepared with a moved gun: the same numbers pass, moved back or further is refused.
    let moved = with(&base, json!({"roll": 180, "scale": 1.1, "offset": [1, 0, 0.3]}));
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, moved.clone());
    service::check_handoff(&gun.project).unwrap();
    gun.passes(with(&moved, json!({"roll": -180, "offset": [1, 0, 0.30000000000000004]})));
    gun.refuses(base);
    gun.refuses(with(&moved, json!({"offset": [2, 0, 0.3]})));
}

#[test]
fn both_guns_of_a_hero_with_two_have_a_placement() {
    let base = json!({"enabled": true, "action": "replace", "objects": ["Gun_A"], "left": {"objects": ["Gun_B"]}});
    let guns = WithGun::new(ModelInputMode::RiggedHumanoid, true, base.clone());
    service::check_handoff(&guns.project).unwrap();
    for change in moves() {
        guns.refuses(with(&base, change.clone()));
        guns.refuses(with(&base, json!({"left": change})));
    }
    guns.passes(with(&base, json!({"left": {"scale": 1, "offset": [0, 0, 0]}})));
    // The hero's own gun kept in the left hand: the left numbers move nothing, the right ones still do.
    let kept = json!({"enabled": true, "action": "replace", "objects": ["Gun_A"], "left": {"keep": true}});
    let guns = WithGun::new(ModelInputMode::RiggedHumanoid, true, kept.clone());
    for change in moves() {
        guns.passes(with(&kept, json!({"left": change.clone()})));
        guns.refuses(with(&kept, change));
    }
}

#[test]
fn a_preparation_without_a_fitted_gun_has_no_placement_to_compare() {
    let moved = json!({"enabled": true, "action": "replace", "objects": ["Gun_A"], "offset": [1, 0, 0], "left": {"offset": [1, 0, 0]}});
    let keep = json!({"enabled": true, "action": "keep", "objects": ["Gun_A"]});
    let remove = json!({"enabled": true, "action": "remove", "objects": ["Gun_A"]});
    // Null: a record that holds no gun choice at all.
    for weapon in [Value::Null, keep, remove] {
        let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, weapon.clone());
        service::check_handoff(&gun.project).unwrap();
        if weapon.is_null() { gun.passes(moved.clone()); } else { gun.passes(with(&weapon, json!({"offset": [1, 0, 0], "flip": true}))); }
    }
}

#[test]
fn a_gun_that_is_fitted_left_out_or_kept_after_the_model_was_prepared_needs_a_new_conversion() {
    let choice = |action: &str| json!({"enabled": true, "action": action, "objects": ["Gun_A"]});
    for did in ["replace", "remove", "keep"] {
        let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, choice(did));
        service::check_handoff(&gun.project).unwrap();
        for does in ["replace", "remove", "keep"] {
            if did == does { gun.passes(choice(does)); } else { gun.refuses_choices(choice(does)); }
        }
        // Not customized, never set and reset all leave the gun as it is, like Keep.
        let mut reset = gun.project.clone();
        reset.preparation_options.values.remove("weapon");
        let untouched = [json!({"enabled": false, "action": "replace", "objects": ["Gun_A"]}), json!({"enabled": true, "action": "", "objects": ["Gun_A"]}), json!({}), Value::Null];
        if did == "keep" {
            for weapon in untouched { gun.passes(weapon); }
            service::check_handoff(&reset).unwrap();
        } else {
            for weapon in untouched { gun.refuses_choices(weapon); }
            assert_eq!(service::check_handoff(&reset).unwrap_err().to_string(), "The gun choices changed since this model was prepared.");
        }
    }
    // Where the placement differs as well, this sentence comes first.
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, choice("replace"));
    gun.refuses_choices(with(&choice("replace"), json!({"offset": [1, 0, 0], "fit": "keep_size"})));
}

#[test]
fn each_choice_of_a_fitted_gun_is_compared_on_its_own() {
    let base = json!({"enabled": true, "action": "replace", "objects": ["Gun_A"]});
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, base.clone());
    for change in [json!({"objects": ["Gun_B"]}), json!({"objects": ["Gun_A", "Gun_B"]}), json!({"objects": []}), json!({"fit": "keep_size"}), json!({"skin": "rigid"}), json!({"bone": "hand_R"})] {
        gun.refuses_choices(with(&base, change));
    }
    // Starting values written out or stored as null are the ones never set.
    gun.passes(with(&base, json!({"fit": "match", "skin": "auto", "bone": "", "merge": true})));
    gun.passes(with(&base, json!({"fit": "", "skin": "", "bone": null, "merge": null, "left": null})));
    // A gun of one part has nothing to join, and a hero with one gun has no left hand.
    gun.passes(with(&base, json!({"merge": false})));
    for left in [json!({"keep": true}), json!({"objects": ["Gun_B"]}), json!({"bone": "hand_R"})] { gun.passes(with(&base, json!({"left": left}))); }
    // The original gun follows one bone already: Rigid is what Automatic did.
    gun.record(|record| record["weapon"]["skin"] = json!("rigid"));
    gun.passes(with(&base, json!({"skin": "rigid"})));
    gun.refuses_choices(with(&base, json!({"bone": "hand_R"})));

    // Prepared with the other values: the same pass, the starting ones are refused.
    let other = with(&base, json!({"fit": "keep_size", "skin": "rigid"}));
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, other.clone());
    service::check_handoff(&gun.project).unwrap();
    gun.refuses_choices(with(&other, json!({"fit": "match"})));
    gun.refuses_choices(with(&other, json!({"skin": "auto"})));
    // A chosen bone holds the whole gun, whatever the skinning says.
    let held = with(&base, json!({"bone": "hand_R"}));
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, held.clone());
    gun.passes(with(&held, json!({"skin": "rigid"})));
    gun.refuses_choices(with(&held, json!({"bone": "hand_L"})));
    gun.refuses_choices(base);
}

#[test]
fn joining_the_parts_of_a_gun_is_compared_when_it_has_several() {
    let base = json!({"enabled": true, "action": "replace", "objects": ["Gun_A"]});
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, base.clone());
    gun.record(|record| record["options"]["weapon"]["objects"] = json!(["Gun_A", "Gun_A_slide"]));
    // The parts in another order are the same gun.
    let parts = with(&base, json!({"objects": ["Gun_A_slide", "Gun_A"]}));
    gun.passes(parts.clone());
    gun.refuses_choices(with(&parts, json!({"merge": false})));
    gun.record(|record| record["options"]["weapon"]["merge"] = json!(false));
    gun.passes(with(&parts, json!({"merge": false})));
    gun.refuses_choices(parts);
}

#[test]
fn a_gun_left_out_compares_only_what_is_left_out() {
    let base = json!({"enabled": true, "action": "remove", "objects": ["Gun_A"]});
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, true, base.clone());
    for change in [json!({"fit": "keep_size"}), json!({"skin": "rigid"}), json!({"bone": "hand_R"}), json!({"merge": false}), json!({"left": {"keep": true, "bone": "hand_L", "objects": ["Gun_A"]}})] {
        gun.passes(with(&base, change));
    }
    gun.refuses_choices(with(&base, json!({"objects": ["Gun_B"]})));
    gun.refuses_choices(with(&base, json!({"left": {"objects": ["Gun_B"]}})));
    // The guns of a gun file are left out whichever of them is chosen.
    let from_file = |objects: Value| json!({"enabled": true, "action": "remove", "objects": objects});
    gun.record(|record| record["options"]["weapon"] = from_file(json!(["gun_file_A"])));
    gun.refuses_choices(from_file(json!(["gun_file_B"])));
    let options = |file: &str, objects: Value| -> PreparationOptions { serde_json::from_value(json!({"weapon_source": file, "weapon": from_file(objects)})).unwrap() };
    let changed = |was: &PreparationOptions, now: &PreparationOptions| deadlock_preparation::weapon::choices_changed(was, now, None, false, || false);
    assert!(!changed(&options("pistols.glb", json!(["gun_file_A"])), &options("pistols.glb", json!(["gun_file_B"]))));
    assert!(changed(&options("pistols.glb", json!(["gun_file_A"])), &options("pistols.glb", json!(["Gun_A"]))));
}

#[test]
fn the_left_hands_gun_of_a_hero_with_two_is_compared() {
    let base = json!({"enabled": true, "action": "replace", "objects": ["Gun_A"], "left": {"objects": ["Gun_B"]}});
    let guns = WithGun::new(ModelInputMode::RiggedHumanoid, true, base.clone());
    service::check_handoff(&guns.project).unwrap();
    for left in [json!({"keep": true}), json!({"objects": []}), json!({"objects": ["Gun_A"]}), json!({"bone": "hand_L"})] {
        guns.refuses_choices(with(&base, json!({"left": left})));
    }
    guns.passes(with(&base, json!({"left": {"keep": false, "bone": ""}})));
    // The receipt names the right gun's skinning only: the left gun's may differ.
    guns.record(|record| record["weapon"]["skin"] = json!("rigid"));
    guns.refuses_choices(with(&base, json!({"skin": "rigid"})));
    // Without a gun of its own the left hand holds a copy of the right one.
    let copied = with(&base, json!({"left": {"objects": []}}));
    let guns = WithGun::new(ModelInputMode::RiggedHumanoid, true, copied.clone());
    guns.passes(with(&copied, json!({"left": {"objects": ["Gun_A"]}})));
    guns.refuses_choices(base);

    // The hero's own gun kept in the left hand: nothing else of that hand counts until it is replaced.
    let kept = json!({"enabled": true, "action": "replace", "objects": ["Gun_A"], "left": {"keep": true}});
    let guns = WithGun::new(ModelInputMode::RiggedHumanoid, true, kept.clone());
    service::check_handoff(&guns.project).unwrap();
    guns.passes(with(&kept, json!({"left": {"objects": ["Gun_B"], "bone": "hand_L"}})));
    guns.refuses_choices(with(&kept, json!({"left": {"keep": false}})));
    // With one gun there is no left hand to replace, and without the inspection nothing says there is.
    WithGun::new(ModelInputMode::RiggedHumanoid, false, kept.clone()).passes(with(&kept, json!({"left": {"keep": false}})));
    fs::remove_file(Path::new(&guns.project.preparation_report).parent().unwrap().join("../analysis.json")).unwrap();
    guns.passes(with(&kept, json!({"left": {"keep": false}})));
}

#[test]
fn gun_choices_that_cannot_be_compared_refuse_nothing() {
    let base = json!({"enabled": true, "action": "replace", "objects": ["Gun_A"]});
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, base.clone());
    gun.passes(json!("a gun"));
    gun.passes(with(&base, json!({"action": "another"})));
    for unread in [json!("a gun"), Value::Null, with(&base, json!({"action": "another"}))] {
        gun.record(|record| record["options"]["weapon"] = unread);
        gun.passes(with(&base, json!({"fit": "keep_size"})));
        gun.passes(with(&base, json!({"action": "keep"})));
    }
}

#[test]
fn a_weapon_model_has_a_placement_whatever_its_gun_choice_says() {
    let base = json!({"objects": ["Gun_A"]});
    let gun = WithGun::new(ModelInputMode::Weapon, false, base.clone());
    service::check_handoff(&gun.project).unwrap();
    for change in moves() { gun.refuses(with(&base, change)); }
    // It is always the fitted gun, so only the choices of the fit are compared.
    for same in [json!({"enabled": true}), json!({"action": "remove"}), json!({"left": {"keep": true, "objects": ["Gun_B"]}})] { gun.passes(with(&base, same)); }
    for change in [json!({"objects": ["Gun_B"]}), json!({"fit": "keep_size"}), json!({"skin": "rigid"}), json!({"bone": "hand_R"})] { gun.refuses_choices(with(&base, change)); }
}

/// A corrected scene keeps the gun the conversion made, so its receipt never names another place or choice.
#[test]
fn a_corrected_scene_is_refused_while_the_gun_is_moved_or_chosen_anew() {
    let base = json!({"enabled": true, "action": "replace", "objects": ["Gun_A"]});
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, base.clone());
    let correct = |project: &Project| gun.svc.prepare(project, &gun.analysis, project.preparation_options.clone(), true, &gun.compiled);
    let calls = gun.tool.calls.lock().unwrap().len();
    let refusal = correct(&gun.saved_with(with(&base, json!({"offset": [1, 0, 0]})))).unwrap_err().to_string();
    assert_eq!(refusal, "The gun's placement changed since this model was prepared.");
    let refusal = correct(&gun.saved_with(with(&base, json!({"fit": "keep_size"})))).unwrap_err().to_string();
    assert_eq!(refusal, "The gun choices changed since this model was prepared.");
    assert_eq!(gun.tool.calls.lock().unwrap().len(), calls, "Blender is not started");
    let corrected = service::handoff(&gun.project, &correct(&gun.project).unwrap()).unwrap();
    service::check_handoff(&corrected).unwrap();
}

#[test]
fn gun_file_is_added_at_inspect_and_convert_and_its_hash_binds_the_preparation() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("input.gltf"); fs::write(&source, b"{}").unwrap();
    let guns = temp.path().join("guns"); fs::create_dir(&guns).unwrap();
    let gun = guns.join("pistol.gltf"); fs::write(&gun, b"{\"buffers\":[{\"uri\":\"pistol.bin\"}]}").unwrap();
    fs::write(guns.join("pistol.bin"), b"pistol vertices").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"original compiled fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let data = fixture();
    let tool = Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true});
    let svc = PreparationService::new(root, BlenderBridge {executable, executor: tool.clone()});
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let skeleton = || serde_json::from_value(data["skeleton"].clone()).unwrap();
    // The character file itself is not a gun file.
    project.preparation_options.values.insert("weapon_source".into(), json!(source.to_str().unwrap()));
    assert!(svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled, skeleton()).unwrap_err().to_string().contains("character source itself"));
    project.preparation_options.values.insert("weapon_source".into(), json!(gun.to_str().unwrap()));
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled, skeleton()).unwrap();
    let record = analysis.weapon_file.clone().expect("gun file record");
    assert!(record.source.ends_with("pistol.gltf") && Path::new(&record.source).starts_with(&analysis.root));
    assert_eq!(record.hand.as_deref(), Some("mixamorig:RightHand"));
    assert_eq!(record.left_hand.as_deref(), Some("mixamorig:LeftHand"));
    assert_eq!(record.selection.source_files.len(), 2, "{:?}", record.selection.source_files);
    // Ordinary passes inspect the character alone; the last pass adds the gun.
    let inspections: Vec<Value> = tool.calls.lock().unwrap().iter().filter(|j| j["operation"] == "inspect").cloned().collect();
    assert!(inspections[..inspections.len() - 1].iter().all(|j| j.get("weapon_source").is_none()));
    assert_eq!(inspections.last().unwrap()["weapon_source"], json!({"source": record.source, "hand": "mixamorig:RightHand", "left_hand": "mixamorig:LeftHand"}));
    let mut options: PreparationOptions = serde_json::from_value(json!({"reviewed":true,"source_roles":analysis.suggestions.source.as_ref().unwrap().roles,"target_roles":analysis.suggestions.target.roles,"mapping":analysis.suggestions.mapping})).unwrap();
    options.values.insert("weapon_source".into(), json!(gun.to_str().unwrap()));
    assert!(service::review_issues(&project, &analysis, &options).unwrap().is_empty());
    let result = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    assert_eq!(tool.calls.lock().unwrap().last().unwrap()["weapon_source"], json!({"source": record.source, "hand": "mixamorig:RightHand", "left_hand": "mixamorig:LeftHand"}));
    let receipt: Value = serde_json::from_slice(&fs::read(&result.report).unwrap()).unwrap();
    assert_eq!(receipt["weapon_file_selection"], serde_json::to_value(&record.selection).unwrap());
    let accepted = service::handoff(&project, &result).unwrap();
    assert_eq!(accepted.preparation_options.values["weapon_source"], json!(gun.to_str().unwrap()));
    service::check_handoff(&accepted).unwrap();
    // Corrections reuse the prepared scene, which already holds the gun.
    svc.prepare(&accepted, &analysis, options.clone(), true, &compiled).unwrap();
    assert!(tool.calls.lock().unwrap().last().unwrap().get("weapon_source").is_none());
    // A moved but identical gun file is still the same gun.
    let moved = temp.path().join("moved"); fs::rename(&guns, &moved).unwrap();
    let mut relocated = accepted.clone();
    relocated.preparation_options.values.insert("weapon_source".into(), json!(moved.join("pistol.gltf").to_str().unwrap()));
    service::check_handoff(&relocated).unwrap();
    // A changed gun file (or one of its buffers) invalidates the preparation like a changed source.
    fs::write(moved.join("pistol.bin"), b"another gun").unwrap();
    assert!(service::check_handoff(&relocated).unwrap_err().to_string().contains("gun file changed"));
    let mut moved_options = options.clone();
    moved_options.values.insert("weapon_source".into(), relocated.preparation_options.values["weapon_source"].clone());
    assert!(service::review_issues(&relocated, &analysis, &moved_options).unwrap().iter().any(|i| i.tab == "weapon" && i.message.contains("gun file changed")));
    let before = tool.calls.lock().unwrap().len();
    assert!(svc.prepare(&relocated, &analysis, moved_options, false, &compiled).unwrap_err().to_string().contains("gun file changed"));
    assert_eq!(before, tool.calls.lock().unwrap().len());
    // Clearing or adding a gun file after the inspection also needs a new inspection.
    let mut cleared = accepted.clone(); cleared.preparation_options.values.remove("weapon_source");
    assert!(service::check_handoff(&cleared).unwrap_err().to_string().contains("gun file changed"));
    let mut without = options.clone(); without.values.remove("weapon_source");
    assert!(service::review_issues(&project, &analysis, &without).unwrap().iter().any(|i| i.tab == "weapon"));
    let mut plain = analysis.clone(); plain.weapon_file = None;
    assert!(service::review_issues(&project, &plain, &options).unwrap().iter().any(|i| i.message.contains("gun file changed")));
    assert!(service::review_issues(&project, &plain, &without).unwrap().is_empty());
    assert_eq!(fs::read(source).unwrap(), b"{}");
}
#[test]
fn a_copy_for_another_hero_keeps_material_and_motion_choices_through_its_first_preparation() {
    use deadlock_project::{hero_copy, MaterialChoices, MeshMapping};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("input.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"original compiled fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let data: Value = serde_json::from_str(include_str!("fixtures/secondary-bones.json")).unwrap();
    let target: Vec<deadlock_skeleton::transforms::PreparedBone> = serde_json::from_value(data["target"].clone()).unwrap();
    let skeleton = || deadlock_skeleton::Skeleton {
        names: target.iter().map(|b| b.name.clone()).collect(),
        parents: target.iter().map(|b| b.parent.as_ref().map_or(-1, |p| target.iter().position(|t| &t.name == p).unwrap() as i32)).collect(),
        positions: target.iter().map(|b| b.local_position).collect(), rotations: target.iter().map(|b| b.local_rotation).collect(),
        scales: target.iter().map(|b| b.local_scale).collect(), flags: vec![0x40;target.len()],
    };
    let tool = Arc::new(FixtureTool {data:data.clone(), calls:Mutex::new(vec![]), emit:true});
    let svc = PreparationService::new(root, BlenderBridge {executable,executor:tool.clone()});
    let mut project = Project::default(); project.original_model="models/test/hero.vmdl_c".into(); project.hero_name="First".into(); project.model_input_mode=ModelInputMode::RiggedHumanoid;
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.;3], &compiled, skeleton()).unwrap();
    let mut options: PreparationOptions = serde_json::from_value(data["options"].clone()).unwrap();
    options.values.insert("automatic_secondary_motion".into(),json!(true));
    let result = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    let mut accepted = service::handoff(&project, &result).unwrap();
    // The user's own choices on the first hero: a hand-picked image, fine-tuning, a mesh mapping.
    let material = accepted.materials.keys().next().unwrap().clone();
    let choices: MaterialChoices = serde_json::from_value(json!({"confirmed":true,"textures":{"color":"chosen.png"},"mode":"generate"})).unwrap();
    accepted.materials.insert(material.clone(), choices.clone());
    let motion = accepted.customization.secondary_motion.as_mut().unwrap();
    motion.tuning = Some(serde_json::from_value(json!({"hair": {"stiffness": 0.4}})).unwrap());
    let tuning = motion.tuning.clone();
    accepted.meshes.insert("body".into(), MeshMapping::One("appendage geometry".into()));
    let original = serde_json::to_string(&accepted).unwrap();

    let copy = hero_copy::copy_for_hero(&accepted, "Second", "models/test/hero2.vmdl_c", None).project;
    assert_eq!(copy.copied_report, accepted.preparation_report);
    let inspected = svc.inspect(&copy, source.to_str().unwrap(), [0.;3], &compiled, skeleton()).unwrap();
    // The page makes the joint matches again; the fixture's are the same for both heroes.
    let remade: PreparationOptions = PreparationOptions { values: copy.preparation_options.values.clone().into_iter()
        .chain(["mapping", "target_roles", "reviewed"].into_iter().filter_map(|k| options.values.get(k).map(|v| (k.to_owned(), v.clone())))).collect() };
    let result = svc.prepare(&copy, &inspected, remade.clone(), false, &compiled).unwrap();
    let ready = service::handoff(&copy, &result).unwrap();
    // The hand-picked image stays (what the preparation found is offered beside it).
    let mut kept = ready.materials[&material].clone();
    kept.candidates = None;
    assert_eq!(kept, choices);
    assert_eq!(ready.customization.secondary_motion.as_ref().unwrap().tuning, tuning);
    // The mesh mapping named the first hero's meshes: it is made again.
    assert!(!ready.meshes.contains_key("body"));
    assert!(ready.copied_report.is_empty() && !ready.preparation_report.is_empty() && ready.preparation_report != accepted.preparation_report);
    // The original project and its files are untouched.
    assert_eq!(serde_json::to_string(&accepted).unwrap(), original);
    assert!(Path::new(&accepted.preparation_report).is_file() && Path::new(&accepted.dmx).is_file());
}
#[test]
fn another_hero_keeps_material_motion_and_texture_choices_through_its_first_preparation() {
    use deadlock_project::MaterialChoices;
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("input.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = temp.path().join("hero.vmdl_c"); fs::write(&compiled, b"original compiled fixture").unwrap();
    let executable = temp.path().join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let data: Value = serde_json::from_str(include_str!("fixtures/secondary-bones.json")).unwrap();
    let target: Vec<deadlock_skeleton::transforms::PreparedBone> = serde_json::from_value(data["target"].clone()).unwrap();
    let skeleton = || deadlock_skeleton::Skeleton {
        names: target.iter().map(|b| b.name.clone()).collect(),
        parents: target.iter().map(|b| b.parent.as_ref().map_or(-1, |p| target.iter().position(|t| &t.name == p).unwrap() as i32)).collect(),
        positions: target.iter().map(|b| b.local_position).collect(), rotations: target.iter().map(|b| b.local_rotation).collect(),
        scales: target.iter().map(|b| b.local_scale).collect(), flags: vec![0x40;target.len()],
    };
    let tool = Arc::new(FixtureTool {data:data.clone(), calls:Mutex::new(vec![]), emit:true});
    let mut project = Project::default(); project.original_model="models/test/hero.vmdl_c".into(); project.hero_name="First".into(); project.model_input_mode=ModelInputMode::RiggedHumanoid;
    let root = temp.path().join("workspace").join(&project.id); fs::create_dir_all(&root).unwrap();
    let svc = PreparationService::new(root.clone(), BlenderBridge {executable,executor:tool.clone()});
    let mut options: PreparationOptions = serde_json::from_value(data["options"].clone()).unwrap();
    options.values.insert("automatic_secondary_motion".into(),json!(true));
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.;3], &compiled, skeleton()).unwrap();
    let result = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    let plain = service::handoff(&project, &result).unwrap();
    // Another hero, then its first preparation, as the page asks for it (the fixture's matches are the same for both).
    let changed = |mut project: Project| {
        service::change_hero(&mut project, "Second".into(), "models/other/hero2.vmdl_c".into());
        project.preparation_options = options.clone();
        project
    };
    let prepare = |project: &Project| {
        let inspected = svc.inspect(project, source.to_str().unwrap(), [0.;3], &compiled, skeleton()).unwrap();
        let result = svc.prepare(project, &inspected, options.clone(), false, &compiled).unwrap();
        let notes = result.warnings.iter().filter(|w| w.contains("could not be carried over")).cloned().collect::<Vec<_>>();
        (service::handoff(project, &result).unwrap(), notes)
    };
    let material = plain.materials.keys().next().unwrap().clone();
    let mut chosen = plain.clone();
    let choices: MaterialChoices = serde_json::from_value(json!({"confirmed":true,"textures":{"color":"chosen.png"},"mode":"generate"})).unwrap();
    chosen.materials.insert(material.clone(), choices.clone());
    chosen.customization.secondary_motion.as_mut().unwrap().tuning = Some(serde_json::from_value(json!({"hair": {"stiffness": 0.4}})).unwrap());
    chosen.textures = temp.path().join("my textures").to_str().unwrap().into();
    let motion = chosen.customization.secondary_motion.clone();
    let moved = changed(chosen.clone());
    let (ready, notes) = prepare(&moved);
    assert!(notes.is_empty(), "{notes:?}");
    // The fixture's prepared materials keep their names, so the choices are found by them.
    let mut kept = ready.materials[&material].clone();
    kept.candidates = None;
    assert_eq!(kept, choices);
    assert_eq!(ready.customization.secondary_motion, motion);
    assert_eq!(ready.textures, chosen.textures);
    assert!(ready.copied_report.is_empty() && !ready.preparation_report.is_empty());
    // A project without such choices gets what the preparation makes: its automatic images are not taken for the user's.
    let (ready, _) = prepare(&changed(plain.clone()));
    assert_eq!(ready.customization.secondary_motion, plain.customization.secondary_motion);
    assert!(Path::new(&ready.textures).starts_with(Path::new(&ready.preparation_report).parent().unwrap()));
    assert_ne!(ready.textures, plain.textures);
    // With the earlier report gone the preparation says so, in the words for another hero.
    fs::remove_file(&chosen.preparation_report).unwrap();
    let (ready, notes) = prepare(&moved);
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("before choosing another hero") && notes[0].contains(&moved.copied_report), "{notes:?}");
    assert_ne!(ready.customization.secondary_motion, motion);
}
/// Every place in `value` that names `id`.
fn naming_id(value: &Value, id: &str, at: &str, found: &mut Vec<String>) {
    match value {
        Value::String(text) if text.contains(id) => found.push(at.to_owned()),
        Value::Array(items) => items.iter().enumerate().for_each(|(i, item)| naming_id(item, id, &format!("{at}/{i}"), found)),
        Value::Object(map) => map.iter().for_each(|(key, item)| {
            if key.contains(id) { found.push(format!("{at}/{key} (key)")); }
            naming_id(item, id, &format!("{at}/{key}"), found);
        }),
        _ => {}
    }
}
#[test]
fn a_saved_as_copy_is_prepared_in_its_own_folder_and_keeps_the_projects_choices() {
    use deadlock_project::{save_copy, MaterialChoices, MeshMapping};
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("input.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = temp.path().join("hero.vmdl_c"); fs::write(&compiled, b"original compiled fixture").unwrap();
    let executable = temp.path().join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let data: Value = serde_json::from_str(include_str!("fixtures/secondary-bones.json")).unwrap();
    let target: Vec<deadlock_skeleton::transforms::PreparedBone> = serde_json::from_value(data["target"].clone()).unwrap();
    let skeleton = || deadlock_skeleton::Skeleton {
        names: target.iter().map(|b| b.name.clone()).collect(),
        parents: target.iter().map(|b| b.parent.as_ref().map_or(-1, |p| target.iter().position(|t| &t.name == p).unwrap() as i32)).collect(),
        positions: target.iter().map(|b| b.local_position).collect(), rotations: target.iter().map(|b| b.local_rotation).collect(),
        scales: target.iter().map(|b| b.local_scale).collect(), flags: vec![0x40;target.len()],
    };
    let tool = Arc::new(FixtureTool {data:data.clone(), calls:Mutex::new(vec![]), emit:true});
    let workspace = temp.path().join("workspace");
    let service_for = |project: &Project| {
        let root = workspace.join(&project.id); fs::create_dir_all(&root).unwrap();
        PreparationService::new(root, BlenderBridge {executable:executable.clone(),executor:tool.clone()})
    };
    let mut project = Project::default(); project.original_model="models/test/hero.vmdl_c".into(); project.hero_name="First".into(); project.model_input_mode=ModelInputMode::RiggedHumanoid;
    let first = service_for(&project);
    let analysis = first.inspect(&project, source.to_str().unwrap(), [0.;3], &compiled, skeleton()).unwrap();
    let mut options: PreparationOptions = serde_json::from_value(data["options"].clone()).unwrap();
    options.values.insert("automatic_secondary_motion".into(),json!(true));
    let result = first.prepare(&project, &analysis, options, false, &compiled).unwrap();
    let mut accepted = service::handoff(&project, &result).unwrap();
    // The user's own choices: a hand-picked image, fine-tuning, a mesh mapping.
    let material = accepted.materials.keys().next().unwrap().clone();
    let choices: MaterialChoices = serde_json::from_value(json!({"confirmed":true,"textures":{"color":"chosen.png"},"mode":"generate"})).unwrap();
    accepted.materials.insert(material.clone(), choices.clone());
    let motion = accepted.customization.secondary_motion.as_mut().unwrap();
    motion.tuning = Some(serde_json::from_value(json!({"hair": {"stiffness": 0.4}})).unwrap());
    let tuning = motion.tuning.clone();
    accepted.meshes.insert("body".into(), MeshMapping::One("appendage geometry".into()));
    let original = serde_json::to_string(&accepted).unwrap();
    let report = accepted.preparation_report.clone();
    // The prepared project points at its staged model and prepared files in its own folder.
    let mut named = Vec::new();
    naming_id(&serde_json::to_value(&accepted).unwrap(), &accepted.id, "", &mut named);
    assert!(named.iter().any(|at| at == "/preparation_source") && named.iter().any(|at| at == "/dmx"), "{named:?}");

    let saved = save_copy::copy_for_save_as(&accepted, service::original_source(&accepted));
    let copy = saved.project;
    assert!(saved.prepare_again);
    assert_ne!(copy.id, accepted.id);
    assert_eq!(copy.preparation_source, source.to_str().unwrap());
    assert!(copy.dmx.is_empty() && copy.preparation_report.is_empty() && copy.source_root.is_empty() && copy.textures.is_empty());
    // Before its first preparation the copy names the first's folder only in the report it reads
    // once and in images the first preparation picked by itself (that report tells them apart).
    let mut named = Vec::new();
    naming_id(&serde_json::to_value(&copy).unwrap(), &accepted.id, "", &mut named);
    let earlier: Option<Value> = fs::read(&report).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
    for at in &named {
        if at == "/copied_report" { continue; }
        let rest = at.strip_prefix("/materials/").expect(at);
        let (name, channel) = rest.rsplit_once("/textures/").expect(at);
        assert_ne!(name, material, "the user's own pick is not in the first's folder");
        let picked = &copy.materials[name].textures.as_ref().unwrap()[channel];
        let automatic = earlier.as_ref().and_then(|r| r["prepared"]["materials"][name]["textures"][channel].as_str());
        assert_eq!(Some(picked.as_str()), automatic, "{at}");
    }
    assert!(named.iter().any(|at| at == "/copied_report"));

    // Prepared in its own folder: nothing of the first's is named any more, the choices stay.
    let second = service_for(&copy);
    let inspected = second.inspect(&copy, &copy.preparation_source, [0.;3], &compiled, skeleton()).unwrap();
    let result = second.prepare(&copy, &inspected, copy.preparation_options.clone(), false, &compiled).unwrap();
    assert!(Path::new(&result.report).starts_with(workspace.join(&copy.id)));
    // The report was read: no note says the choices could not be carried over.
    assert!(!result.warnings.iter().any(|w| w.contains("could not be carried over")), "{:?}", result.warnings);
    let ready = service::handoff(&copy, &result).unwrap();
    let mut named = Vec::new();
    naming_id(&serde_json::to_value(&ready).unwrap(), &accepted.id, "", &mut named);
    assert!(named.is_empty(), "{named:?}");
    let mut kept = ready.materials[&material].clone();
    kept.candidates = None;
    assert_eq!(kept, choices);
    assert_eq!(ready.customization.secondary_motion.as_ref().unwrap().tuning, tuning);
    assert_eq!(ready.id, copy.id);
    // The first project and its files are untouched.
    assert_eq!(serde_json::to_string(&accepted).unwrap(), original);
    assert!(Path::new(&accepted.preparation_report).is_file() && Path::new(&accepted.dmx).is_file());

    // With the first project's folder gone, a copy made earlier still prepares.
    let late = save_copy::copy_for_save_as(&accepted, service::original_source(&accepted)).project;
    fs::remove_dir_all(workspace.join(&accepted.id)).unwrap();
    let third = service_for(&late);
    let inspected = third.inspect(&late, &late.preparation_source, [0.;3], &compiled, skeleton()).unwrap();
    let result = third.prepare(&late, &inspected, late.preparation_options.clone(), false, &compiled).unwrap();
    // The copy cannot keep its carried choices without that report, and the preparation's
    // notes say so, naming the report (Prepare model → Prepared output).
    let note = result.warnings.iter().find(|w| w.contains("could not be carried over")).expect("a note says the choices could not be kept");
    assert!(note.contains(&late.copied_report) && note.contains("Physics & preview"), "{note}");
    let ready = service::handoff(&late, &result).unwrap();
    let mut named = Vec::new();
    naming_id(&serde_json::to_value(&ready).unwrap(), &accepted.id, "", &mut named);
    assert!(named.is_empty(), "{named:?}");
}
#[test]
fn finger_joint_choice_reaches_the_worker_is_recorded_and_a_change_needs_a_new_conversion() {
    use deadlock_preparation::{fitting, mapping_presets};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("source.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"target fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let mut data = fixture();
    // The worker's record for a model whose palm is shorter than the hero's.
    data["report"]["rest_alignment"]["policy"] = json!(fitting::PROPORTIONS_POLICY);
    let record = json!({"policy": fitting::FINGER_JOINT_POLICY, "enabled": true,
        "hands": {"R": {"joints": 15, "largest_move_inches": 2.38, "model_palm_inches": 3.9, "hero_palm_inches": 5.62}}});
    data["report"]["rest_alignment"]["finger_joint_fit"] = record.clone();
    let tool = Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true});
    let svc = PreparationService::new(root, BlenderBridge {executable, executor: tool.clone()});
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled,
        serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
    let options: PreparationOptions = serde_json::from_value(json!({
        "reviewed": true, "fit_mode": "preserve_proportions", "fit_finger_joints": false,
        "source_roles": analysis.suggestions.source.as_ref().unwrap().roles,
        "target_roles": analysis.suggestions.target.roles, "mapping": analysis.suggestions.mapping
    })).unwrap();
    let before = tool.calls.lock().unwrap().len();
    let mut invalid = options.clone(); invalid.values.insert("fit_finger_joints".into(), json!("on"));
    assert!(service::review_issues(&project, &analysis, &invalid).unwrap().iter().any(|i| i.tab == "model fitting"));
    assert!(svc.prepare(&project, &analysis, invalid, false, &compiled).unwrap_err().to_string().contains("finger joints"));
    assert_eq!(before, tool.calls.lock().unwrap().len());
    let preset = mapping_presets::capture(&analysis, &options).unwrap();
    let restored = mapping_presets::restore(preset, &mapping_presets::key(&analysis).unwrap()).unwrap();
    assert_eq!(restored.values["fit_finger_joints"], false);
    let result = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    assert_eq!(tool.calls.lock().unwrap().last().unwrap()["options"]["fit_finger_joints"], false);
    // The worker's record stays in the preparation report beside the other fit records.
    let report: Value = serde_json::from_slice(&fs::read(&result.report).unwrap()).unwrap();
    assert_eq!(report["rest_alignment"]["finger_joint_fit"], record);
    let accepted = service::handoff(&project, &result).unwrap();
    let saved: Project = serde_json::from_slice(&serde_json::to_vec(&accepted).unwrap()).unwrap();
    service::check_handoff(&saved).unwrap();
    for other in [json!(true), Value::Null] {
        let mut changed = saved.clone();
        match other {
            Value::Null => { changed.preparation_options.values.remove("fit_finger_joints"); }
            value => { changed.preparation_options.values.insert("fit_finger_joints".into(), value); }
        }
        assert!(service::check_handoff(&changed).unwrap_err().to_string().contains("Model fitting changed"));
    }
}
#[test]
fn foot_turn_choice_reaches_the_worker_is_recorded_and_a_change_needs_a_new_conversion() {
    use deadlock_preparation::{fitting, mapping_presets};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("source.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"target fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let mut data = fixture();
    // The worker's record for a model whose feet point straight ahead on a hero whose feet toe out.
    data["report"]["rest_alignment"]["policy"] = json!(fitting::PROPORTIONS_POLICY);
    let side = |bone: &str| json!({"hero_bone": bone, "foot_vertices": 2600, "sole_vertices": 390, "turn_degrees": 17.807,
        "applied": true, "hero_toe_out_degrees": 27.193, "model_toe_out_degrees": 0.482});
    let record = json!({"policy": fitting::FOOT_TURN_POLICY, "enabled": true, "share": fitting::FOOT_TURN_SHARE,
        "max_turn_degrees": 45.0, "min_turn_degrees": 0.5, "sides": {"L": side("ball_L"), "R": side("ball_R")}});
    data["report"]["rest_alignment"]["foot_turn"] = record.clone();
    let tool = Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true});
    let svc = PreparationService::new(root, BlenderBridge {executable, executor: tool.clone()});
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled,
        serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
    let options: PreparationOptions = serde_json::from_value(json!({
        "reviewed": true, "fit_mode": "preserve_proportions", "fit_foot_turn": false,
        "source_roles": analysis.suggestions.source.as_ref().unwrap().roles,
        "target_roles": analysis.suggestions.target.roles, "mapping": analysis.suggestions.mapping
    })).unwrap();
    let before = tool.calls.lock().unwrap().len();
    let mut invalid = options.clone(); invalid.values.insert("fit_foot_turn".into(), json!("on"));
    assert!(service::review_issues(&project, &analysis, &invalid).unwrap().iter().any(|i| i.tab == "model fitting"));
    assert!(svc.prepare(&project, &analysis, invalid, false, &compiled).unwrap_err().to_string().contains("Turn the feet"));
    assert_eq!(before, tool.calls.lock().unwrap().len());
    let preset = mapping_presets::capture(&analysis, &options).unwrap();
    let restored = mapping_presets::restore(preset, &mapping_presets::key(&analysis).unwrap()).unwrap();
    assert_eq!(restored.values["fit_foot_turn"], false);
    let result = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    assert_eq!(tool.calls.lock().unwrap().last().unwrap()["options"]["fit_foot_turn"], false);
    // The worker's record stays in the preparation report beside the other fit records.
    let report: Value = serde_json::from_slice(&fs::read(&result.report).unwrap()).unwrap();
    assert_eq!(report["rest_alignment"]["foot_turn"], record);
    let accepted = service::handoff(&project, &result).unwrap();
    let saved: Project = serde_json::from_slice(&serde_json::to_vec(&accepted).unwrap()).unwrap();
    service::check_handoff(&saved).unwrap();
    for other in [json!(true), Value::Null] {
        let mut changed = saved.clone();
        match other {
            Value::Null => { changed.preparation_options.values.remove("fit_foot_turn"); }
            value => { changed.preparation_options.values.insert("fit_foot_turn".into(), value); }
        }
        assert!(service::check_handoff(&changed).unwrap_err().to_string().contains("Model fitting changed"));
    }
}
/// Chosen own arms on a hero they can be made for: without the hero's animations
/// the model is converted with its arms fitted to the hero (reason "poses"); when
/// making them after Blender fails (here no fit of the model's skeleton is
/// written), the model is converted once more without them (reason "failed").
#[test]
fn chosen_own_arms_fall_back_to_the_fitted_arms_when_the_animations_or_the_fit_are_missing() {
    use deadlock_preparation::own_arms::{Fallback, HeroPoses, Use};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("source.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"target fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let mut data = fixture();
    data["report"]["rest_alignment"]["policy"] = json!(deadlock_preparation::fitting::PROPORTIONS_POLICY);
    // The hero gets a clavicle above each upper arm (the own arms start there).
    let skeleton = data["skeleton"].as_object_mut().unwrap();
    let count = skeleton["m_boneName"].as_array().unwrap().len();
    for side in ["L", "R"] {
        let names: Vec<String> = skeleton["m_boneName"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_owned()).collect();
        let upper = names.iter().position(|n| n == &format!("upperarm_{side}")).unwrap();
        // Inserted before the upper arm (parents come first), with the upper arm's place and
        // turn; the upper arm then hangs from it where it was.
        let at = names.len();
        for (key, value) in skeleton.iter_mut() {
            let Some(values) = value.as_array_mut() else { continue };
            if values.len() != at { continue; }
            let copied = match key.as_str() {
                "m_boneName" => json!(format!("clavicle_{side}")),
                _ => values[upper].clone(),
            };
            values.insert(upper, copied);
        }
        let parents = skeleton.get_mut("m_nParent").unwrap().as_array_mut().unwrap();
        for (index, parent) in parents.iter_mut().enumerate() {
            let value = parent.as_i64().unwrap();
            if index != upper && value >= upper as i64 { *parent = json!(value + 1); }
        }
        parents[upper + 1] = json!(upper);
        skeleton.get_mut("m_bonePosParent").unwrap().as_array_mut().unwrap()[upper + 1] = json!([0.0, 0.0, 0.0]);
    }
    assert_eq!(skeleton["m_boneName"].as_array().unwrap().len(), count + 2);
    let tool = Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true});
    let service = || PreparationService::new(root.clone(), BlenderBridge {executable: executable.clone(), executor: tool.clone()});
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let analysis = service().inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled,
        serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
    let options: PreparationOptions = serde_json::from_value(json!({
        "reviewed": true, "fit_mode": "preserve_proportions", "fit_own_arms": true, "arm_skinning": "smooth_twist",
        "source_roles": analysis.suggestions.source.as_ref().unwrap().roles,
        "target_roles": analysis.suggestions.target.roles, "mapping": analysis.suggestions.mapping
    })).unwrap();
    assert_eq!(service::own_arms_use(&project, &analysis, &options, false).unwrap(), Use::On);
    // No animations read: one conversion, with the arms fitted to the hero.
    let before = tool.calls.lock().unwrap().len();
    let result = service().prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    assert_eq!(tool.calls.lock().unwrap().len(), before + 1);
    assert_eq!(tool.calls.lock().unwrap().last().unwrap()["options"]["fit_own_arms"], false);
    assert_eq!(result.own_arms_fallback.as_ref().unwrap().reason, Fallback::Poses);
    service::check_handoff(&service::handoff(&project, &result).unwrap()).unwrap();
    // The game's files could not be read at that moment: the same model, with a reason of its own.
    let unread = service().without_arm_poses(Fallback::GameUnread).prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    assert_eq!(serde_json::to_value(&unread.own_arms_fallback).unwrap(), json!({"reason": "game_unread", "detail": null}));
    service::check_handoff(&service::handoff(&project, &unread).unwrap()).unwrap();
    // Animations read, but the own arms cannot be made after Blender: a second
    // conversion without them, and the reason with what stopped them.
    let before = tool.calls.lock().unwrap().len();
    let clock = deadlock_core::TimingRecorder::new("prepare");
    let result = service().with_timing(clock.clone(), None).with_arm_poses(Some(HeroPoses::default())).prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    // The steps of the first conversion that stopped at the own arms are skipped, with
    // what stopped them, so the operation as a whole succeeds.
    let report = clock.finish(deadlock_core::TimingStatus::Succeeded, None).unwrap();
    let stopped: Vec<_> = report.steps.iter().filter(|s| s.name == "Add the model's own arm bones").collect();
    assert_eq!(stopped.len(), 1);
    assert_eq!(stopped[0].status, deadlock_core::TimingStatus::Skipped);
    assert!(stopped[0].error.as_deref().is_some_and(|e| e.contains(deadlock_preparation::own_arms::NO_FIT_FILE)), "{:?}", stopped[0]);
    assert_eq!(report.steps.iter().filter(|s| s.name == "Prepare geometry in Blender" && s.status == deadlock_core::TimingStatus::Succeeded).count(), 2);
    let calls = tool.calls.lock().unwrap();
    assert_eq!(calls.len(), before + 2);
    assert_eq!((calls[before]["options"]["fit_own_arms"].clone(), calls[before + 1]["options"]["fit_own_arms"].clone()), (json!(true), json!(false)));
    drop(calls);
    let fallback = result.own_arms_fallback.as_ref().unwrap();
    assert_eq!(fallback.reason, Fallback::Failed);
    assert!(fallback.detail.as_deref().is_some_and(|d| d.contains(deadlock_preparation::own_arms::NO_FIT_FILE)), "{fallback:?}");
    assert!(result.own_arms.is_none());
    let accepted = service::handoff(&project, &result).unwrap();
    service::check_handoff(&accepted).unwrap();
    // The arms were fitted to the hero, so the switches of the fitted arms count.
    for (key, value) in [("fit_arm_joints", json!(false)), ("fit_finger_joints", json!(false))] {
        let mut changed = accepted.clone();
        changed.preparation_options.values.insert(key.into(), value);
        assert!(service::check_handoff(&changed).unwrap_err().to_string().contains("Model fitting changed"), "{key}");
    }
}

/// The worker double with eyes: it measures the model's eyes (`face_reach`, `reach` inches
/// from the hero's) whenever a conversion maps a bone onto the hero's eye bones, or on
/// every conversion with `always`.
struct EyesTool {
    inner: FixtureTool,
    reach: f64,
    always: bool,
}
impl ToolExecutor for EyesTool {
    fn run(&self, spec: &CommandSpec) -> CoreResult<ProcessResult> {
        let result = self.inner.run(spec)?;
        let job = self.inner.calls.lock().unwrap().last().cloned();
        if let Some(job) = job.filter(|job| job["operation"] == "prepare" && job["correction"] != true) {
            let eyes = job["options"]["mapping"].as_object().is_some_and(|m| m.values().any(|hero| hero == "eye_L" || hero == "eye_R"));
            if eyes || self.always {
                let path = job["result"].as_str().unwrap().to_owned();
                let mut response: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
                response["face_reach"] = json!({"policy": "face-reach-v1", "eyes_inches": self.reach, "up_inches": -self.reach, "side": "eye_L", "points": 40});
                fs::write(&path, serde_json::to_vec(&response).unwrap()).unwrap();
            }
        }
        Ok(result)
    }
}

/// Face in the game: a fit that puts the model's eyes too far from the hero's eye bones
/// is converted once more (never more than once) with the eyes and lids not following
/// and the blink off; the receipt keeps the user's choices and the first measure, so
/// nothing calls the result out of date, and a correction keeps the measure. A near fit
/// is converted once, with the eyes following.
#[test]
fn a_far_fit_is_converted_once_more_without_the_eyes_and_keeps_the_users_choices() {
    use deadlock_preparation::algorithms::Bone;
    let run = |reach: f64, always: bool| {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
        let source = root.join("source.gltf"); fs::write(&source, b"{}").unwrap();
        let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"target fixture").unwrap();
        let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
        let mut data = fixture();
        // The hero's eye bones and the model's eyes, both under the head.
        let skeleton = data["skeleton"].as_object_mut().unwrap();
        let head = skeleton["m_boneName"].as_array().unwrap().iter().position(|n| n == "head").unwrap();
        for side in ["L", "R"] {
            for (key, values) in skeleton.iter_mut() {
                let values = values.as_array_mut().unwrap();
                let added = match key.as_str() { "m_boneName" => json!(format!("eye_{side}")), "m_nParent" => json!(head), _ => values[head].clone() };
                values.push(added);
            }
        }
        for (name, x) in [("mixamorig:LeftEye", 0.03), ("mixamorig:RightEye", -0.03)] {
            data["inspection"]["bones"].as_array_mut().unwrap().push(json!({"name": name, "parent": "mixamorig:Head", "position": [x, -0.08, 1.95],
                "matrix": [[1, 0, 0, x], [0, 1, 0, -0.08], [0, 0, 1, 1.95], [0, 0, 0, 1]]}));
            data["inspection"]["weighted_bones"].as_array_mut().unwrap().push(json!(name));
        }
        let tool = Arc::new(EyesTool { inner: FixtureTool { data: data.clone(), calls: Mutex::new(vec![]), emit: true }, reach, always });
        let clock = deadlock_core::TimingRecorder::new("prepare");
        let svc = PreparationService::new(root.clone(), BlenderBridge { executable: executable.clone(), executor: tool.clone() }).with_timing(clock.clone(), None);
        let mut project = Project::default();
        project.original_model = "models/test/hero.vmdl_c".into();
        project.model_input_mode = ModelInputMode::RiggedHumanoid;
        let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled, serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
        // As Fit & review makes them with the face following, the blink and the eyes moving.
        let mut options: PreparationOptions = serde_json::from_value(json!({
            "reviewed": true, "complete_mapping": true, "face_follows_hero": true, "face_blink": {"closed_degrees": 30.0}, "face_motion": {"eyes_degrees": 10.0, "jaw_degrees": 7.0},
            "source_roles": analysis.suggestions.source.as_ref().unwrap().roles, "target_roles": analysis.suggestions.target.roles,
            "mapping": analysis.suggestions.mapping, "mapping_anchors": analysis.suggestions.assistance.as_ref().unwrap().anchors,
        })).unwrap();
        let target: Vec<Bone> = analysis.target.iter().map(Bone::from).collect();
        let suggested = deadlock_preparation::automap::suggest(&analysis.analysis.bones, &analysis.analysis.weighted_bones, &target, &options).unwrap();
        options.values.insert("mapping".into(), json!(suggested.mapping));
        options.values.insert("mapping_anchors".into(), json!(suggested.assistance.unwrap().anchors));
        assert_eq!(options.values["mapping"]["mixamorig:LeftEye"], "eye_L", "the eyes follow the hero");
        let before = tool.inner.calls.lock().unwrap().len();
        let result = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
        let jobs: Vec<Value> = tool.inner.calls.lock().unwrap()[before..].to_vec();
        let steps = clock.finish(deadlock_core::TimingStatus::Succeeded, None).unwrap().steps;
        let again = steps.iter().filter(|s| s.name == service::PREPARE_AGAIN_STEP).count();
        let receipt: Value = serde_json::from_slice(&fs::read(&result.report).unwrap()).unwrap();
        let accepted = service::handoff(&project, &result).unwrap();
        // Corrections later, without the finished clock.
        let svc = PreparationService::new(root.clone(), BlenderBridge { executable: executable.clone(), executor: tool.clone() });
        (temp, svc, analysis, compiled, options, result, jobs, again, receipt, accepted, tool)
    };
    // Near: one conversion, the eyes following.
    let (_temp, _, _, _, options, result, jobs, again, receipt, accepted, _) = run(3.8, false);
    assert_eq!((jobs.len(), again), (1, 0));
    assert_eq!(jobs[0]["options"]["mapping"]["mixamorig:LeftEye"], "eye_L");
    assert!(result.face_reach.is_some_and(|r| !r.too_far()));
    assert_eq!(receipt["options"], json!(options.values));
    assert!(receipt["face_reach"].get("eyes_left_out").is_none());
    service::check_handoff(&accepted).unwrap();
    // Far: once more, with the eye rows left out, the blink and the eyes the app moves off;
    // nothing else changed, and the other bones keep their matches.
    let (_temp, svc, analysis, compiled, options, result, jobs, again, receipt, accepted, tool) = run(6.7, false);
    assert_eq!((jobs.len(), again), (2, 1));
    let (first, second) = (&jobs[0]["options"], &jobs[1]["options"]);
    assert_eq!(first["mapping"]["mixamorig:LeftEye"], "eye_L");
    assert_eq!(second["face_bones"], json!({"eye_L": "", "eye_R": "", "lid_L": "", "lid_R": ""}));
    assert!(second.get("face_blink").is_none() && second.get("face_blink_shape").is_none());
    assert_eq!(second["face_motion"], json!({"jaw_degrees": 7.0}));
    assert!(second["mapping"].as_object().unwrap().values().all(|hero| hero != "eye_L" && hero != "eye_R"), "{}", second["mapping"]);
    assert_eq!(second["mapping"]["mixamorig:LeftEye"], "head", "the eyes follow the head");
    assert_eq!(second["mapping_anchors"]["mixamorig:LeftEye"], "mixamorig:Head");
    assert_eq!(second["follow_motion_reviewed"], true, "the matches it adds are not shown for review");
    for (name, hero) in first["mapping"].as_object().unwrap() {
        if !name.ends_with("Eye") {
            assert_eq!(&second["mapping"][name], hero, "{name}");
        }
    }
    for key in ["reviewed", "source_roles", "target_roles", "face_follows_hero", "fit_floor"] {
        assert_eq!(first.get(key), second.get(key), "{key}");
    }
    // Whether the project's suggestions are complete ones makes no difference, also for an
    // eye bone that only the user's own choice tells apart.
    let mut renamed = analysis.clone();
    renamed.analysis.bones.iter_mut().filter(|b| b.name == "mixamorig:LeftEye").for_each(|b| b.name = "Ball".into());
    renamed.analysis.weighted_bones.iter_mut().filter(|n| *n == "mixamorig:LeftEye").for_each(|n| *n = "Ball".into());
    let left_out = |complete: Option<bool>| {
        let mut chosen = json!(options.values);
        chosen["mapping"].as_object_mut().unwrap().remove("mixamorig:LeftEye");
        chosen["mapping"]["Ball"] = json!("eye_L");
        chosen["face_bones"] = json!({"eye_L": "Ball"});
        chosen["complete_mapping"] = json!(complete);
        if complete.is_none() { chosen.as_object_mut().unwrap().remove("complete_mapping"); }
        let mut off = json!(service::eyes_left_out(&renamed, &serde_json::from_value(chosen).unwrap()).unwrap());
        off.as_object_mut().unwrap().remove("complete_mapping");
        off
    };
    assert_eq!(left_out(Some(true))["mapping"]["Ball"], "head");
    assert_eq!(left_out(None), left_out(Some(true)));
    assert_eq!(left_out(Some(false)), left_out(Some(true)));
    // The receipt: the user's own choices and the first measure; the model the second made.
    assert_eq!(receipt["options"], json!(options.values));
    assert_eq!(receipt["face_reach"]["eyes_inches"], 6.7);
    assert_eq!(receipt["face_reach"]["eyes_left_out"], true);
    assert!(result.face_reach.is_some_and(|r| r.too_far() && r.eyes_inches == 6.7));
    assert!(Path::new(&result.dmx).starts_with(Path::new(&result.report).parent().unwrap()));
    let folders = fs::read_dir(Path::new(&result.report).parent().unwrap().parent().unwrap()).unwrap()
        .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().starts_with("prepared-")).count();
    assert_eq!(folders, 1, "the first conversion's folder is removed");
    // Nothing calls it out of date: the hand-off, the moving parts, the leg way.
    assert_eq!(accepted.preparation_options, options);
    service::check_handoff(&accepted).unwrap();
    assert!(service::moving_parts_prepared_earlier(&accepted).is_empty());
    assert_eq!(deadlock_preparation::leg_way::earlier(&accepted).unwrap(), None);
    assert!(service::prepared_face_reach(&accepted).is_some_and(|r| r.too_far()));
    service::check_shape_amounts(&accepted, &[30.0], Some(7.0)).unwrap();
    // A correction has no eye points to measure and keeps the far measure.
    let before = tool.inner.calls.lock().unwrap().len();
    let corrected = svc.prepare(&accepted, &analysis, options.clone(), true, &compiled).unwrap();
    assert_eq!(tool.inner.calls.lock().unwrap().len(), before + 1, "a correction is converted once");
    assert!(corrected.face_reach.is_some_and(|r| r.too_far()));
    // Never more than one more: still far the second time, two conversions.
    let (_temp, _, _, _, _, result, jobs, again, _, _, _) = run(6.7, true);
    assert_eq!((jobs.len(), again), (2, 1));
    assert!(result.face_reach.is_some_and(|r| r.eyes_inches == 6.7));
}
/// Smoother hips: each hip fix is the project's own choice. None chosen, the job and
/// the receipt carry nothing of them; each chosen one reaches the worker under its own
/// key only (the push-out helpers are made after Blender, with the model's own bones),
/// a correction is told none, the prepared notes say in one line what each did, a
/// saved preset keeps them and a change needs a new conversion.
#[test]
fn hip_fixes_reach_the_worker_only_as_chosen_and_a_change_needs_a_new_conversion() {
    use deadlock_preparation::{fitting, mapping_presets};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("source.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"target fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let mut data = fixture();
    data["report"]["rest_alignment"]["policy"] = json!(fitting::PROPORTIONS_POLICY);
    // The worker's record of a model whose hip helper joints passed skin to the thighs.
    data["report"]["hip_helper_skinning"] = json!({"policy": "hip-helper-skinning-v1", "helpers": {"hip_helper_L": "thigh_L"}, "meshes": [{"mesh": "body", "adjusted_vertices": 12}]});
    let tool = Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true});
    let svc = PreparationService::new(root, BlenderBridge {executable, executor: tool.clone()});
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled,
        serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
    let options: PreparationOptions = serde_json::from_value(json!({
        "reviewed": true, "fit_mode": "preserve_proportions",
        "source_roles": analysis.suggestions.source.as_ref().unwrap().roles,
        "target_roles": analysis.suggestions.target.roles, "mapping": analysis.suggestions.mapping
    })).unwrap();
    let chosen = |keys: &[&str]| { let mut o = options.clone(); for key in keys { o.values.insert((*key).into(), json!(true)); } o };
    let note = |result: &service::PreparationResult| result.warnings.iter().find(|w| w.starts_with("Smoother hips")).cloned();
    // None chosen: no job key, no choice in the options, no note.
    let result = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    let job = tool.calls.lock().unwrap().last().unwrap().clone();
    for key in ["hip_helpers", "hip_blend"] { assert!(job.get(key).is_none(), "{key}"); }
    for key in [fitting::HIP_HELPERS, fitting::HIP_BLEND, fitting::HIP_PUSH] { assert!(job["options"].get(key).is_none(), "{key}"); }
    assert_eq!(note(&result), None);
    let receipt: Value = serde_json::from_slice(&fs::read(&result.report).unwrap()).unwrap();
    assert!(!receipt["warnings"].to_string().contains("Smoother hips"));
    // Each one alone reaches only its own key.
    for (key, job_key, line) in [
        (fitting::HIP_HELPERS, Some("hip_helpers"), "Smoother hips: hip helper joints follow the thighs (1 found)."),
        (fitting::HIP_BLEND, Some("hip_blend"), "Smoother hips: wider skin hand-over found no skin to change."),
        (fitting::HIP_PUSH, None, "Smoother hips: no push-out helpers (they need your model's own arm or ankle bones)."),
    ] {
        let result = svc.prepare(&project, &analysis, chosen(&[key]), false, &compiled).unwrap();
        let job = tool.calls.lock().unwrap().last().unwrap().clone();
        for other in ["hip_helpers", "hip_blend"] {
            assert_eq!(job.get(other).cloned(), (Some(other) == job_key).then_some(json!(true)), "{key}: {other}");
        }
        assert_eq!(job["options"][key], true);
        assert_eq!(note(&result).as_deref(), Some(line), "{key}");
    }
    // All three: one line, in the order of the page.
    let all = chosen(&[fitting::HIP_HELPERS, fitting::HIP_BLEND, fitting::HIP_PUSH]);
    let result = svc.prepare(&project, &analysis, all.clone(), false, &compiled).unwrap();
    assert_eq!(note(&result).as_deref(), Some("Smoother hips: hip helper joints follow the thighs (1 found); wider skin hand-over found no skin to change; no push-out helpers (they need your model's own arm or ankle bones)."));
    assert_eq!(result.warnings.iter().filter(|w| w.starts_with("Smoother hips")).count(), 1);
    // Saved in a preset like the other Fit choices.
    let preset = mapping_presets::capture(&analysis, &all).unwrap();
    let restored = mapping_presets::restore(preset, &mapping_presets::key(&analysis).unwrap()).unwrap();
    for key in [fitting::HIP_HELPERS, fitting::HIP_BLEND, fitting::HIP_PUSH] { assert_eq!(restored.values[key], true, "{key}"); }
    // A correction keeps the corrected scene's weights: no job key, no note.
    let accepted = service::handoff(&project, &result).unwrap();
    service::check_handoff(&accepted).unwrap();
    let corrected = svc.prepare(&accepted, &analysis, all.clone(), true, &compiled).unwrap();
    let job = tool.calls.lock().unwrap().last().unwrap().clone();
    assert_eq!(job["correction"], true);
    for key in ["hip_helpers", "hip_blend"] { assert!(job.get(key).is_none(), "{key}"); }
    assert_eq!(note(&corrected), None);
    // Changing any of them needs a new conversion; false is read as not chosen.
    for key in [fitting::HIP_HELPERS, fitting::HIP_BLEND, fitting::HIP_PUSH] {
        let mut changed = accepted.clone();
        changed.preparation_options.values.remove(key);
        assert!(service::check_handoff(&changed).unwrap_err().to_string().contains("Model fitting changed"), "{key}");
        changed.preparation_options.values.insert(key.into(), json!(false));
        assert!(service::check_handoff(&changed).unwrap_err().to_string().contains("Model fitting changed"), "{key}");
    }
    let plain = service::handoff(&project, &svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap()).unwrap();
    let mut unticked = plain.clone();
    for key in [fitting::HIP_HELPERS, fitting::HIP_BLEND, fitting::HIP_PUSH] { unticked.preparation_options.values.insert(key.into(), json!(false)); }
    service::check_handoff(&unticked).unwrap();
}

/// A project whose model was prepared before Character size existed: the report and the
/// prepared model as that version wrote them, for each Model fitting way.
#[test]
fn a_model_prepared_before_character_size_passes_the_saved_model_check() {
    let temp = tempfile::tempdir().unwrap();
    let dmx = temp.path().join("prepared.dmx");
    fs::write(&dmx, include_bytes!("fixtures/prepared-before-character-size/prepared.dmx")).unwrap();
    for (mode, raw) in [
        ("preserve_proportions", &include_bytes!("fixtures/prepared-before-character-size/preserve-report.json")[..]),
        ("match_target", &include_bytes!("fixtures/prepared-before-character-size/match-report.json")[..]),
    ] {
        assert!(!String::from_utf8_lossy(raw).contains("character_size"));
        let report = temp.path().join(format!("{mode}-report.json"));
        fs::write(&report, raw).unwrap();
        let receipt: Value = serde_json::from_slice(raw).unwrap();
        assert_eq!(receipt["options"]["fit_mode"], mode);
        let mut project = Project::default();
        project.original_model = receipt["target_model"].as_str().unwrap().into();
        project.model_input_mode = ModelInputMode::RiggedHumanoid;
        project.preparation_report = report.to_str().unwrap().into();
        project.dmx = dmx.to_str().unwrap().into();
        project.preparation_options = serde_json::from_value(receipt["options"].clone()).unwrap();
        service::check_handoff(&project).unwrap();
        let mut sized = |size: u32| {
            project.preparation_options.values.insert("fit_character_size".into(), json!(size));
            service::check_handoff(&project)
        };
        sized(100).unwrap();
        let other = sized(110);
        if mode == "match_target" {
            other.unwrap(); // Not used there.
        } else {
            assert!(other.unwrap_err().to_string().contains("Model fitting changed"));
        }
    }
}

/// Character size: the size in use reaches Blender and the receipt keeps the choice as
/// given; another size needs a new conversion, the same size again brings the prepared
/// model back; a correction is told no size and keeps the measured fit it corrects.
#[test]
fn character_size_reaches_the_worker_once_and_a_change_needs_a_new_conversion() {
    use deadlock_preparation::{fitting, mapping_presets};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("source.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"target fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let mut data = fixture();
    data["report"]["rest_alignment"]["policy"] = json!(fitting::PROPORTIONS_POLICY);
    let measured = json!({"policy": "leg-joint-fit-v1", "mode": "scaled", "applied": true, "body_scale": 0.92, "character_size": 110,
        "joint_offsets_inches": {"knee_L": 1.5}});
    data["report"]["rest_alignment"]["leg_joint_fit"] = measured.clone();
    let mut matched = data.clone();
    matched["report"]["rest_alignment"] = json!({"policy": service::REST_POLICY});
    let tool = Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true});
    let match_tool = Arc::new(FixtureTool {data: matched, calls: Mutex::new(vec![]), emit: true});
    let svc = PreparationService::new(root.clone(), BlenderBridge {executable: executable.clone(), executor: tool.clone()});
    let match_svc = PreparationService::new(root, BlenderBridge {executable, executor: match_tool.clone()});
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled,
        serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
    let with = |mode: &str, size: Option<Value>| {
        let mut options: PreparationOptions = serde_json::from_value(json!({
            "reviewed": true, "fit_mode": mode, "fit_leg_joints": "scaled",
            "source_roles": analysis.suggestions.source.as_ref().unwrap().roles,
            "target_roles": analysis.suggestions.target.roles, "mapping": analysis.suggestions.mapping
        })).unwrap();
        if let Some(size) = size { options.values.insert("fit_character_size".into(), size); }
        options
    };
    let preserve = fitting::PRESERVE_PROPORTIONS;
    let last = |tool: &FixtureTool| tool.calls.lock().unwrap().last().unwrap().clone();
    // Out of range: a review issue, and refused before Blender runs.
    let before = tool.calls.lock().unwrap().len();
    for wrong in [json!(79), json!(126), json!(110.5), json!("110")] {
        let wrong = with(preserve, Some(wrong));
        assert!(service::review_issues(&project, &analysis, &wrong).unwrap().iter().any(|i| i.tab == "model fitting" && i.message == fitting::CHARACTER_SIZE_REFUSED));
        assert!(svc.prepare(&project, &analysis, wrong, false, &compiled).unwrap_err().to_string().contains(fitting::CHARACTER_SIZE_REFUSED));
    }
    assert_eq!(before, tool.calls.lock().unwrap().len());
    // Never chosen and 100: Blender is given the same choices.
    let plain = svc.prepare(&project, &analysis, with(preserve, None), false, &compiled).unwrap();
    let job = last(&tool);
    assert!(job["options"].get("fit_character_size").is_none() && job.get("corrected_leg_fit").is_none());
    let full = svc.prepare(&project, &analysis, with(preserve, Some(json!(100))), false, &compiled).unwrap();
    assert_eq!(last(&tool)["options"], job["options"]);
    let check = |accepted: &Project, mode: &str, size: Option<u32>| {
        let mut project = accepted.clone();
        project.preparation_options = with(mode, size.map(|s| json!(s)));
        service::check_handoff(&project)
    };
    for result in [&plain, &full] {
        let accepted = service::handoff(&project, result).unwrap();
        check(&accepted, preserve, None).unwrap();
        check(&accepted, preserve, Some(100)).unwrap();
        assert!(check(&accepted, preserve, Some(110)).unwrap_err().to_string().contains("Model fitting changed"));
    }
    // 110: sent, kept in the receipt, and any other size refused until it is 110 again.
    let options = with(preserve, Some(json!(110)));
    let result = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
    assert_eq!(last(&tool)["options"]["fit_character_size"], 110);
    let receipt: Value = serde_json::from_slice(&fs::read(&result.report).unwrap()).unwrap();
    assert_eq!(receipt["options"]["fit_character_size"], 110);
    let shown = result.leg_fit.as_ref().unwrap();
    assert_eq!((shown["character_size"].clone(), shown["body_scale"].clone()), (json!(110), json!(0.92)));
    let accepted = service::handoff(&project, &result).unwrap();
    check(&accepted, preserve, Some(110)).unwrap();
    for other in [None, Some(100), Some(109)] {
        let error = check(&accepted, preserve, other).unwrap_err().to_string();
        assert_eq!(error, "Model fitting changed since this model was prepared. Open Prepare model and click Prepare model again before building or exporting a corrected scene.");
    }
    check(&accepted, preserve, Some(110)).unwrap();
    // A mapping preset keeps it.
    let preset = mapping_presets::capture(&analysis, &options).unwrap();
    let restored = mapping_presets::restore(preset, &mapping_presets::key(&analysis).unwrap()).unwrap();
    assert_eq!(restored.values["fit_character_size"], 110);
    // A correction is not sized a second time, and keeps the measurements of the fit it corrects.
    let corrected = svc.prepare(&accepted, &analysis, options.clone(), true, &compiled).unwrap();
    let job = last(&tool);
    assert!(job["correction"] == true && job["options"].get("fit_character_size").is_none(), "{}", job["options"]);
    assert_eq!(job["corrected_leg_fit"], measured);
    let corrected = service::handoff(&accepted, &corrected).unwrap();
    assert_eq!(corrected.preparation_options, options);
    service::check_handoff(&corrected).unwrap();
    let before = tool.calls.lock().unwrap().len();
    assert!(svc.prepare(&accepted, &analysis, with(preserve, Some(json!(120))), true, &compiled).unwrap_err().to_string().contains("Model fitting changed"));
    assert_eq!(before, tool.calls.lock().unwrap().len());
    // Match hero proportions does not use a size left from before: 110 and 100 are the same model.
    let target = fitting::MATCH_TARGET;
    for prepared in [Some(110), Some(100), None] {
        let result = match_svc.prepare(&project, &analysis, with(target, prepared.map(|s| json!(s))), false, &compiled).unwrap();
        assert!(last(&match_tool)["options"].get("fit_character_size").is_none());
        let accepted = service::handoff(&project, &result).unwrap();
        for now in [Some(110), Some(100), None] {
            check(&accepted, target, now).unwrap();
        }
    }
}

/// The Character size is named as what put the eyes too far only when they would sit
/// near enough at the automatic size.
#[test]
fn eyes_too_far_name_the_character_size_only_when_it_is_the_cause() {
    let reach = |eyes: f64, size: Option<u32>, at_100: Option<f64>| service::FaceReach { eyes_inches: eyes, up_inches: eyes, character_size: size, eyes_inches_at_100: at_100 };
    assert_eq!(reach(6.7, Some(115), Some(2.1)).too_far_by_size(), Some(115));
    assert_eq!(reach(6.7, Some(115), Some(5.4)).too_far_by_size(), None);
    assert_eq!(reach(6.7, Some(115), None).too_far_by_size(), None);
    assert_eq!(reach(6.7, None, None).too_far_by_size(), None);
    assert_eq!(reach(3., Some(105), Some(0.5)).too_far_by_size(), None);
    // A receipt without the size reads as before, and is written as before.
    let earlier = json!({"eyes_inches": 6.7, "up_inches": -6.7});
    let read: service::FaceReach = serde_json::from_value(earlier.clone()).unwrap();
    assert_eq!((read.character_size, serde_json::to_value(read).unwrap()), (None, earlier));
}

/// A prepared project whose options hold every choice, as its record does.
/// `rigged`: a model with its own skeleton, else one skinned from landmarks.
struct Prepared {
    gun: WithGun,
    options: Value,
}
impl Prepared {
    fn new(rigged: bool) -> Self {
        let gun = WithGun::new(ModelInputMode::RiggedHumanoid, true, json!({"enabled": true, "action": "replace", "objects": ["Gun_A"], "left": {"objects": ["Gun_B"]}}));
        let pistols = gun.compiled.parent().unwrap().join("pistols.glb");
        fs::write(&pistols, b"two pistols").unwrap();
        let given = &gun.project.preparation_options.values;
        let mut mapping = given["mapping"].clone();
        for (bone, hero) in [("Jaw", "jaw_0"), ("Eye.L", "eye_L"), ("Eye.R", "eye_R"), ("Lid.L", "lid_upper_L"), ("Lid.R", "lid_upper_R"), ("Index.L", "finger_index_0_L"), ("Bracelet", "hand_R")] {
            mapping[bone] = json!(hero);
        }
        let mut options = json!({
            "source_roles": given["source_roles"], "target_roles": given["target_roles"], "mapping": mapping,
            "mapping_anchors": {"Bracelet": "mixamorig:RightHand"}, "landmarks": {"head": [0, 0.1, 1.7], "hand_L": [0.8, 0, 1.4]},
            "reviewed": true, "follow_motion_reviewed": true, "complete_mapping": true,
            "scene": {"exclude": ["Stand"], "include": ["Hat"], "character": "Armature"},
            "weapon_source": pistols.to_str().unwrap(),
            "weapon": {"enabled": true, "action": "replace", "objects": ["Gun_A", "Gun_A_slide"], "fit": "match", "flip": false, "roll": 1, "pitch": 2, "yaw": 3, "scale": 1.1, "offset": [1, 2, 3], "skin": "auto", "bone": "", "merge": true,
                "left": {"objects": ["Gun_B"], "keep": false, "flip": false, "roll": 1, "pitch": 2, "yaw": 3, "scale": 1.1, "offset": [1, 2, 3], "bone": ""}},
            "preserve_physics_bones": true, "physics_roots": ["Hair", "Breast_L", "Breast_R", "Butt_L", "Butt_R"], "physics_offered": ["Hair"],
            "physics_kinds": {"Hair": "hair"}, "physics_springs": {"Hair": {"source": "vrm", "stiffness": 0.5}},
            "automatic_secondary_motion": true, "breast_motion": true, "butt_motion": true, "shape_key_mode": "current_static",
            "fit_mode": "preserve_proportions", "fit_arm_joints": true, "fit_finger_curl": true, "fit_finger_joints": true, "fit_foot_turn": true, "fit_own_arms": false,
            "fit_floor": "ankles", "fit_leg_joints": "joints", "fit_character_size": 110, "fit_hip_helpers": true, "fit_hip_blend": true, "fit_hip_push": true,
            "arm_skinning": "smooth_twist", "influence_limit": 3,
            "face_follows_hero": true, "face_bones": {"jaw": "Jaw", "eye_L": "Eye.L", "eye_R": "Eye.R", "lid_L": "Lid.L", "lid_R": "Lid.R"},
            "face_blink": {"every_seconds": 4, "closed_seconds": 0.1, "closed_degrees": 60}, "face_motion": {"eyes_degrees": 5, "jaw_degrees": 12},
            "face_blink_shape": "Face/blink", "face_mouth_shape": "Face/open"});
        options["source_rotation"] = json!([0, 0, 0]);
        let sha256 = deadlock_preparation::digest(&pistols).unwrap();
        gun.record(|record| {
            record["options"] = options.clone();
            record["weapon_file_selection"] = json!({"source": pistols.to_str().unwrap(), "source_files": [{"relative": "", "sha256": sha256}]});
            record["rest_alignment"]["policy"] = json!(deadlock_preparation::fitting::PROPORTIONS_POLICY);
            let group = |root: &str| json!({"root": root, "source_anchor": "mixamorig:Hips", "target_anchor": "pelvis", "source_bones": [root], "weighted_bones": [root]});
            let groups: Vec<Value> = ["Hair", "Breast_L", "Breast_R", "Butt_L", "Butt_R"].into_iter().map(group).collect();
            record["preserved_physics_bones"] = json!({"policy": "preserve-source-physics-bones-v1", "groups": groups,
                "exported_bones": {"Hair": "dmb_secondary_Hair"}, "new_physics": false, "in_game_motion_tested": false});
            record["blink_from_shape_key"] = json!({"policy": "lids-from-shape-key-v1", "closed_degrees": 60.0});
            record["mouth_from_shape_key"] = json!({"policy": "mouth-from-shape-key-v1", "jaw_degrees": 12.0, "kept": false});
            let head = record["target"].as_array().unwrap().iter().find(|b| b["name"] == "head").unwrap().clone();
            for name in ["jaw_0", "eye_L", "eye_R", "lid_upper_L", "lid_upper_R"] { record["target"].as_array_mut().unwrap().push(with(&head, json!({"name": name, "parent": "head"}))); }
        });
        let mut prepared = Self {gun, options};
        prepared.inspection(|saved| {
            saved["analysis"]["morphs"] = json!([{"name": "Face/blink", "mesh": "Face", "shape": "blink"}]);
            let bones = saved["analysis"]["bones"].as_array_mut().unwrap();
            let near = |name: &str, side: f64, forward: f64| {
                let parent = bones.iter().find(|b| b["name"] == name).unwrap();
                let at: Vec<f64> = serde_json::from_value(parent["position"].clone()).unwrap();
                (name.to_owned(), json!([at[0] + side, at[1] + forward, at[2]]))
            };
            let added = [("Breast_L", near("mixamorig:Spine2", 0.1, -0.1)), ("Breast_R", near("mixamorig:Spine2", -0.1, -0.1)), ("Butt_L", near("mixamorig:Hips", 0.1, 0.1)), ("Butt_R", near("mixamorig:Hips", -0.1, 0.1))];
            for (name, (parent, position)) in added {
                bones.push(json!({"name": name, "parent": parent, "position": position}));
            }
            saved["analysis"]["weighted_bones"].as_array_mut().unwrap().extend(["Breast_L", "Breast_R", "Butt_L", "Butt_R"].map(Value::from));
            if !rigged { saved["analysis"]["suggested_mode"] = json!("unrigged_humanoid"); }
        });
        if !rigged { prepared.gun.project.model_input_mode = ModelInputMode::UnriggedHumanoid; }
        prepared.gun.project.preparation_options = serde_json::from_value(prepared.options.clone()).unwrap();
        prepared
    }
    /// The saved inspection with other content.
    fn inspection(&self, change: impl FnOnce(&mut Value)) {
        let path = Path::new(&self.gun.project.preparation_report).parent().unwrap().join("../analysis.json");
        let mut saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        change(&mut saved);
        fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
    }
    /// What the check says when the project holds `options`.
    fn answer(&self, options: &Value) -> Option<String> {
        let mut project = self.gun.project.clone();
        project.preparation_options = serde_json::from_value(options.clone()).unwrap();
        service::check_handoff(&project).err().map(|e| e.to_string())
    }
    /// What the check says when `change` was made to the project's options after preparing.
    fn changed(&self, change: impl FnOnce(&mut Value)) -> Option<String> {
        let mut options = self.options.clone();
        change(&mut options);
        self.answer(&options)
    }
    /// `change` made to the project's options and to the record.
    fn both(&mut self, change: impl Fn(&mut Value)) {
        change(&mut self.options);
        self.gun.record(|record| change(&mut record["options"]));
    }
}
fn unset(options: &mut Value, key: &str) {
    options.as_object_mut().unwrap().remove(key);
}

/// Every choice a preparation knows is compared with the prepared model's own, or named in
/// `choices::NOT_COMPARED`: a new choice fails here until it is on one of the two sides.
#[test]
fn every_choice_of_a_preparation_is_compared_or_named_as_not_compared() {
    use deadlock_preparation::choices::{COMPARED_VALUES, NOT_COMPARED, SENTENCES};
    /// (path, the options with that leaf alone changed) for each leaf below `at`.
    fn leaves(all: &Value, at: &str, out: &mut Vec<(String, Value)>) {
        let value = all.pointer(at).unwrap();
        let other = match value {
            Value::Object(map) => return map.keys().for_each(|key| leaves(all, &format!("{at}/{key}"), out)),
            Value::Array(items) => return (0..items.len()).for_each(|i| leaves(all, &format!("{at}/{i}"), out)),
            Value::Bool(on) => json!(!on),
            Value::Number(n) => json!(n.as_f64().unwrap() + 1.),
            // A choice between fixed values gets another one of them.
            Value::String(text) => json!(match at {
                "/fit_mode" => "match_target", "/fit_floor" => "shins", "/fit_leg_joints" => "scaled_joints", "/arm_skinning" => "source",
                "/shape_key_mode" => "basis_static", "/weapon/action" => "keep", "/weapon/fit" => "keep_size", "/weapon/skin" => "rigid",
                "/weapon/bone" | "/weapon/left/bone" => "hand_R",
                _ => return out.push((at.into(), { let mut all = all.clone(); *all.pointer_mut(at).unwrap() = json!(format!("{text} 2")); all })),
            }),
            Value::Null => unreachable!("{at} has no value"),
        };
        let mut all = all.clone();
        // A size is a whole number.
        *all.pointer_mut(at).unwrap() = if at == "/fit_character_size" { json!(111) } else { other };
        out.push((at.into(), all));
    }
    let not_compared = |path: &str| NOT_COMPARED.iter().any(|(key, _)| path.split('/').nth(1) == Some(key)) && !COMPARED_VALUES.contains(&&path[1..]);
    let mut open: std::collections::BTreeSet<String> = Default::default();
    let mut seen: std::collections::BTreeSet<String> = Default::default();
    // Some choices count for a model with its own skeleton only, the landmarks for one without.
    for rigged in [true, false] {
        let prepared = Prepared::new(rigged);
        assert_eq!(prepared.answer(&prepared.options), None, "rigged {rigged}: nothing changed");
        // The filled options hold every choice, by the list a copy for another hero is made with and by the page's.
        let filled: std::collections::BTreeSet<&str> = prepared.options.as_object().unwrap().keys().map(String::as_str).collect();
        let known: std::collections::BTreeSet<&str> = deadlock_project::hero_copy::PREPARATION_KEYS.iter().map(|(key, _)| *key).collect();
        assert_eq!(filled, known, "fill the choice in `Prepared::new`");
        let page = page_choices();
        assert!(page.len() > 30 && page.iter().all(|key| filled.contains(key.as_str())), "{:?}", page.iter().filter(|key| !filled.contains(key.as_str())).collect::<Vec<_>>());
        let mut all = vec![];
        leaves(&prepared.options, "", &mut all);
        for (path, options) in all {
            seen.insert(path.clone());
            match prepared.answer(&options) {
                None => {}
                Some(refusal) => {
                    assert!(!not_compared(&path), "{path} is named as not compared: {refusal}");
                    let own = ["The gun's placement changed since", "The gun choices changed since", "The gun file changed since", "Model fitting changed since", "The moving-part choices changed since"];
                    assert!(SENTENCES.contains(&refusal.as_str()) || own.iter().any(|start| refusal.starts_with(start)), "{path}: {refusal}");
                    open.insert(path);
                }
            }
        }
    }
    let silent: Vec<_> = seen.iter().filter(|path| !open.contains(*path) && !not_compared(path)).collect();
    assert!(silent.is_empty(), "changed after preparing and not noticed; compare them in choices.rs or name them in NOT_COMPARED: {silent:?}");
    for (key, reason) in NOT_COMPARED { assert!(seen.iter().any(|p| p.split('/').nth(1) == Some(key)) && !reason.is_empty(), "{key}"); }
    for value in COMPARED_VALUES { assert!(open.contains(&format!("/{value}")), "{value}"); }
}
/// The keys of `PreparationOptions` in src/preparation/models.ts.
fn page_choices() -> Vec<String> {
    let text = include_str!("../../../../src/preparation/models.ts").split("export interface PreparationOptions").nth(1).unwrap();
    let (mut keys, mut depth, mut word, mut rest) = (vec![], 0, String::new(), text);
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("/*") { rest = rest.split_once("*/").unwrap().1; continue; }
        if depth == 1 && rest.starts_with("?:") { keys.push(std::mem::take(&mut word)); }
        match c { '{' | '[' | '(' | '<' => depth += 1, '}' | ']' | ')' | '>' => { depth -= 1; if depth == 0 { break; } } _ => {} }
        if c.is_ascii_alphanumeric() || c == '_' { word.push(c); } else { word.clear(); }
        rest = &rest[c.len_utf8()..];
    }
    keys
}

#[test]
fn each_group_of_choices_changed_after_preparing_is_refused_with_its_own_sentence() {
    use deadlock_preparation::choices::*;
    let prepared = Prepared::new(true);
    let says = |sentence: &str, change: &dyn Fn(&mut Value)| assert_eq!(prepared.changed(change).as_deref(), Some(sentence));
    says(SCENE_CHANGED, &|o| o["scene"]["exclude"] = json!(["Stand", "Hair"]));
    says(SCENE_CHANGED, &|o| unset(o, "scene"));
    says(SHAPE_KEYS_CHANGED, &|o| o["shape_key_mode"] = json!("basis_static"));
    says(FACE_CHANGED, &|o| o["face_follows_hero"] = json!(false));
    says(FACE_CHANGED, &|o| o["face_bones"]["jaw"] = json!(""));
    says(FACE_CHANGED, &|o| unset(o, "face_blink_shape"));
    says(FACE_CHANGED, &|o| o["face_mouth_shape"] = json!("Face/smile"));
    says(service::SHAPE_AMOUNT_CHANGED, &|o| o["face_blink"]["closed_degrees"] = json!(40));
    says(service::SHAPE_AMOUNT_CHANGED, &|o| o["face_motion"]["jaw_degrees"] = json!(20));
    says(MOTION_CHANGED, &|o| o["automatic_secondary_motion"] = json!(false));
    says(MOTION_CHANGED, &|o| o["breast_motion"] = json!(false));
    says(MOTION_CHANGED, &|o| o["butt_motion"] = json!(false));
    says(MATCHES_CHANGED, &|o| o["mapping"]["Bracelet"] = json!("hand_L"));
    says(MATCHES_CHANGED, &|o| unset(o, "mapping_anchors"));
    says(MATCHES_CHANGED, &|o| o["source_roles"]["neck"] = json!("mixamorig:Head"));
    says(FIT_DETAILS_CHANGED, &|o| o["fit_finger_curl"] = json!(false));
    says(FIT_DETAILS_CHANGED, &|o| unset(o, "influence_limit"));
    let unrigged = Prepared::new(false);
    assert_eq!(unrigged.changed(|o| o["landmarks"]["head"][2] = json!(1.8)).as_deref(), Some(LANDMARKS_CHANGED));
    // A corrected scene keeps the prepared model's choices, so it is not exported with others.
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null);
    let mut project = gun.project.clone();
    project.preparation_options.values.insert("influence_limit".into(), json!(2));
    let calls = gun.tool.calls.lock().unwrap().len();
    let refusal = gun.svc.prepare(&project, &gun.analysis, project.preparation_options.clone(), true, &gun.compiled).unwrap_err();
    assert_eq!(refusal.to_string(), FIT_DETAILS_CHANGED);
    assert_eq!(gun.tool.calls.lock().unwrap().len(), calls, "Blender is not started");
}

#[test]
fn a_default_left_out_when_written_is_the_default() {
    let mut prepared = Prepared::new(true);
    prepared.both(|o| for key in ["scene", "face_follows_hero", "breast_motion", "automatic_secondary_motion", "influence_limit", "mapping_anchors", "fit_finger_curl", "shape_key_mode"] { unset(o, key); });
    // The record of a version that bends the fingers, and a model without breast parts.
    prepared.gun.record(|record| {
        record["rest_alignment"]["finger_curl"] = json!({"policy": "finger-curl-v1", "segments": [], "skipped": []});
        record["preserved_physics_bones"]["groups"].as_array_mut().unwrap().retain(|g| !g["root"].as_str().unwrap().starts_with("Breast"));
    });
    assert_eq!(prepared.answer(&prepared.options), None);
    let defaults = [("scene", json!({"exclude": [], "include": []})), ("face_follows_hero", json!(false)), ("breast_motion", json!(false)), ("automatic_secondary_motion", json!(false)),
        ("influence_limit", json!(4)), ("mapping_anchors", json!({})), ("fit_finger_curl", json!(true)), ("shape_key_mode", json!(""))];
    for (key, value) in defaults {
        assert_eq!(prepared.changed(|o| o[key] = value), None, "{key} written out");
        // Model fitting takes no null at all.
        if key != "fit_finger_curl" { assert_eq!(prepared.changed(|o| o[key] = Value::Null), None, "{key} as null"); }
    }
    let changed = [("scene", json!({"exclude": ["Hair"]})), ("face_follows_hero", json!(true)), ("breast_motion", json!(true)), ("automatic_secondary_motion", json!(true)),
        ("influence_limit", json!(2)), ("mapping_anchors", json!({"Bracelet": "mixamorig:RightHand"})), ("fit_finger_curl", json!(false)), ("shape_key_mode", json!("basis_static"))];
    for (key, value) in changed { assert!(prepared.changed(|o| o[key] = value).is_some(), "{key}"); }
}

#[test]
fn a_record_from_before_a_choice_refuses_nothing_for_it() {
    let mut prepared = Prepared::new(true);
    // Before the finger bend, the face, the part types and the newer fit choices.
    prepared.both(|o| for key in ["fit_finger_curl", "fit_finger_joints", "fit_foot_turn", "fit_own_arms", "fit_character_size", "fit_hip_helpers", "fit_hip_blend", "fit_hip_push", "face_follows_hero", "face_bones", "face_blink", "face_motion", "face_blink_shape",
        "face_mouth_shape", "butt_motion", "breast_motion", "physics_kinds", "physics_springs", "physics_offered", "scene"] { unset(o, key); });
    assert_eq!(prepared.answer(&prepared.options), None);
    // Nothing tells whether that version bent the fingers.
    for on in [true, false] { assert_eq!(prepared.changed(|o| o["fit_finger_curl"] = json!(on)), None); }
    // Without the inspection what needs it is not compared, the rest is.
    fs::remove_file(Path::new(&prepared.gun.project.preparation_report).parent().unwrap().join("../analysis.json")).unwrap();
    prepared.gun.project.preparation_source = "D:/Models/another.fbx".into();
    assert_eq!(prepared.answer(&prepared.options), None);
    assert_eq!(prepared.changed(|o| o["breast_motion"] = json!(true)), None);
    assert!(prepared.changed(|o| o["influence_limit"] = json!(2)).is_some());
}

#[test]
fn a_choice_without_effect_is_not_compared() {
    let landmarks = |o: &mut Value| o["landmarks"]["head"] = json!([9, 9, 9]);
    let prepared = Prepared::new(true);
    assert_eq!(prepared.changed(landmarks), None, "a model with its own skeleton");
    // Kept as moving parts, the bones' own matches are not used.
    assert_eq!(prepared.changed(|o| o["mapping"]["Hair"] = json!("chest")), None);
    // The blink off: a build plays none, whatever its weights.
    assert_eq!(prepared.changed(|o| { unset(o, "face_blink"); unset(o, "face_blink_shape"); }), None);
    assert_eq!(prepared.changed(|o| { unset(&mut o["face_motion"], "jaw_degrees"); unset(o, "face_mouth_shape"); }), None);
    // Without an angle the blink from a shape key closes by the one its weights were made for.
    assert_eq!(prepared.changed(|o| unset(&mut o["face_blink"], "closed_degrees")), None);
    // Lips that already followed the jaw kept their weights, and a record without the angle says nothing.
    let kept = Prepared::new(true);
    let mouth_kept = |prepared: &Prepared| {
        let (analysis, result, receipt) = service::resume(&prepared.gun.project).unwrap();
        let told = |value: Value| value.get("mouth_kept").cloned();
        assert_eq!(told(json!(result)), told(json!(service::MadeWith::of(&analysis, &receipt))));
        told(json!(result))
    };
    assert_eq!(mouth_kept(&kept), None);
    kept.gun.record(|record| record["mouth_from_shape_key"]["kept"] = json!(true));
    assert_eq!(mouth_kept(&kept), Some(json!(true)));
    assert_eq!(kept.changed(|o| o["face_motion"]["jaw_degrees"] = json!(20)), None);
    kept.gun.record(|record| { record.as_object_mut().unwrap().remove("blink_from_shape_key"); });
    assert_eq!(kept.changed(|o| o["face_blink"]["closed_degrees"] = json!(40)), None);
    // A part chosen by hand that was found by name before is the same bone.
    assert_eq!(prepared.changed(|o| unset(&mut o["face_bones"], "jaw")), None);
    // Names without a value are choices not made.
    assert_eq!(prepared.changed(|o| { o["mapping"]["Loose"] = json!(""); o["mapping_anchors"]["Loose"] = json!(""); }), None);
    assert_eq!(prepared.changed(|o| o["scene"]["exclude"] = json!(["Stand", "Stand"])), None);

    let unrigged = Prepared::new(false);
    assert_eq!(unrigged.changed(|o| { o["mapping"] = json!({}); o["source_roles"] = json!({}); o["mapping_anchors"] = json!({}); o["face_follows_hero"] = json!(false); }), None);
    // Written as text the points are the same.
    assert_eq!(unrigged.changed(|o| o["landmarks"]["head"] = json!(["0", "0.1", "1.70"])), None);

    // The face off: its bones and shape keys wait for the switch.
    let mut off = Prepared::new(true);
    off.both(|o| o["face_follows_hero"] = json!(false));
    assert_eq!(off.changed(|o| { o["face_bones"]["eye_L"] = json!("Other"); o["face_blink_shape"] = json!("Face/other"); }), None);
    // A hero without face bones moves none.
    let bare = Prepared::new(true);
    bare.gun.record(|record| record["target"].as_array_mut().unwrap().retain(|b| b["name"] == "head" || b["parent"] != "head"));
    assert_eq!(bare.changed(|o| o["face_follows_hero"] = json!(false)), None);
    // A model without shape keys.
    let plain = Prepared::new(true);
    plain.inspection(|saved| saved["analysis"]["morphs"] = json!([]));
    assert_eq!(plain.changed(|o| o["shape_key_mode"] = json!("basis_static")), None);
    // No moving parts kept: nothing to move by itself.
    let mut still = Prepared::new(true);
    still.both(|o| o["preserve_physics_bones"] = json!(false));
    assert_eq!(still.changed(|o| o["automatic_secondary_motion"] = json!(false)), None);
    // No finger of the model is matched to a finger of the hero.
    let mut mitten = Prepared::new(true);
    mitten.both(|o| unset(&mut o["mapping"], "Index.L"));
    assert_eq!(mitten.changed(|o| o["fit_finger_curl"] = json!(false)), None);
}

#[test]
fn bringing_in_a_scene_object_counts_only_when_the_check_sets_it_aside() {
    use deadlock_preparation::choices::SCENE_CHANGED;
    let row = |name: &str, kind: &str, status: &str, reason: &str| json!({"name": name, "type": kind, "status": status, "reason": reason});
    let objects = json!([row("Rig", "ARMATURE", "character", "character rig"), row("Old_rig", "ARMATURE", "ignored", "unused rig (no meshes bound)"),
        row("Hair", "MESH", "included", "character geometry"), row("Hat", "MESH", "bound", "unweighted accessory; weights copied from the nearest body surface"),
        row("DMB_Gun:Rig", "ARMATURE", "excluded", "rig of the gun file gun.blend (the gun is used at its rest shape)"),
        json!({"name": "DMB_Gun:Slide", "type": "MESH", "status": "bound", "reason": "from the gun file gun.blend; already in the hand; attached to Hand", "gun_file": true}),
        row("Lamp", "MESH", "excluded", "not attached to the character (outside the character)"), row("Cap", "MESH", "excluded", "hidden from rendering (include it to keep it)")]);
    // Prepared without a scene choice; the file was checked with `checked` (None: an earlier version's check).
    let prepared = |objects: &Value, checked: Option<Value>| {
        let mut prepared = Prepared::new(true);
        prepared.both(|o| unset(o, "scene"));
        prepared.inspection(|saved| {
            saved["analysis"]["scene"] = json!({"policy": "character-scene-isolation-v1", "character_rig": "Rig", "objects": objects, "notes": [], "warning": ""});
            match checked { Some(scene) => saved["checked_with"]["scene"] = scene, None => { saved.as_object_mut().unwrap().remove("checked_with"); } }
        });
        prepared
    };
    let says = |prepared: &Prepared, scene: Value| prepared.changed(|o| o["scene"] = scene);
    let refused = Some(SCENE_CHANGED.to_owned());
    for checked in [Some(Value::Null), Some(json!({"exclude": [], "include": []})), None] {
        let prepared = prepared(&objects, checked);
        // Set aside and brought back: kept anyway.
        assert_eq!(says(&prepared, json!({"exclude": [], "include": ["Hair"]})), None);
        assert_eq!(says(&prepared, json!({"include": ["Hat", "Hair"]})), None);
        // Set aside by the check itself, or not in its list.
        for name in ["Lamp", "Cap", "DMB_Gun:Slide", "Unknown"] { assert_eq!(says(&prepared, json!({"include": ["Hair", name]})), refused, "{name}"); }
        assert_eq!(says(&prepared, json!({"exclude": ["Hair"], "include": ["Hat"]})), refused);
        assert_eq!(says(&prepared, json!({"include": ["Hair"], "character": "Old_rig"})), refused);
    }
    // The list of a check with other scene objects than the conversion's tells nothing.
    assert_eq!(says(&prepared(&objects, Some(json!({"include": ["Hair"]}))), json!({"include": ["Hair"]})), refused);
    // A list that cannot be read, a second rig with meshes, and a file whose meshes are all hidden.
    let with_row = |new: Value| { let mut objects = objects.clone(); objects.as_array_mut().unwrap().push(new); objects };
    for objects in [Value::Null, with_row(row("Rig_2", "ARMATURE", "included", "part rig combined into the character rig (its bones and weights are kept)")),
        with_row(row("Rig_2", "ARMATURE", "excluded", "another rig (its meshes were set aside or attached)")), with_row(row("Body", "MESH", "included", "hidden from rendering, but no visible character mesh exists"))] {
        assert_eq!(says(&prepared(&objects, Some(Value::Null)), json!({"include": ["Hair"]})), refused, "{objects}");
    }
    let combined = prepared(&objects, Some(Value::Null));
    combined.inspection(|saved| saved["analysis"]["source_helpers"] = json!([{"policy": "render-bound-source-rig-v1", "equivalent_armatures": ["Old_rig"]}]));
    assert_eq!(says(&combined, json!({"include": ["Hair"]})), refused);
    // Brought in by the conversion: its own list does not tell whether it needed to be.
    let mut brought_in = prepared(&objects, Some(json!({"include": ["Hair"]})));
    brought_in.both(|o| o["scene"] = json!({"include": ["Hair"]}));
    assert_eq!(brought_in.answer(&brought_in.options), None);
    assert_eq!(says(&brought_in, json!({})), refused);
    // The reason the comparison knows is the one the worker writes.
    let script = include_str!("../resources/blender/scene_isolation.py");
    assert!(script.contains("'hidden from rendering, but no visible character mesh exists'"));
    let script = include_str!("../resources/blender/weapon_source.py");
    assert!(script.contains("'rig of the gun file ' + label") && script.contains("gun_file=True"));
}

#[test]
fn breast_and_butt_motion_follow_the_bones_the_model_has() {
    use deadlock_preparation::choices::MOTION_CHANGED;
    let moved = |prepared: &Prepared, key: &str, now: Value| prepared.changed(|o| o[key] = now);
    // The model already moves such bones: turned on later it needs no conversion.
    let mut has = Prepared::new(true);
    has.both(|o| { o["breast_motion"] = json!(false); unset(o, "butt_motion"); });
    assert_eq!(moved(&has, "breast_motion", json!(true)), None);
    assert_eq!(moved(&has, "breast_motion", Value::Null), None);
    assert_eq!(moved(&has, "butt_motion", json!(true)), None);
    assert_eq!(moved(&has, "butt_motion", json!(false)).as_deref(), Some(MOTION_CHANGED));
    // It has none: turned on needs a conversion, turned off again changes nothing.
    for (was, now, refused) in [(false, true, true), (true, false, false)] {
        let mut none = Prepared::new(true);
        none.gun.record(|record| record["preserved_physics_bones"]["groups"].as_array_mut().unwrap().truncate(1));
        none.both(|o| { o["breast_motion"] = json!(was); o["butt_motion"] = json!(was); });
        for key in ["breast_motion", "butt_motion"] { assert_eq!(moved(&none, key, json!(now)).is_some(), refused, "{key} {was} to {now}"); }
        // A model without any such bones: a check can add breast bones, never butt bones.
        none.inspection(|saved| saved["analysis"]["bones"].as_array_mut().unwrap().retain(|b| !["Breast_L", "Breast_R", "Butt_L", "Butt_R"].iter().any(|n| b["name"] == *n)));
        assert_eq!(moved(&none, "breast_motion", json!(now)).is_some(), refused);
        assert_eq!(moved(&none, "butt_motion", json!(now)), None);
    }
}

#[test]
fn another_model_file_is_refused_and_a_moved_one_is_not() {
    use deadlock_preparation::choices::MODEL_FILE_CHANGED;
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null);
    let answer = |source: &Path| {
        let mut project = gun.project.clone();
        project.preparation_source = source.to_str().unwrap().into();
        service::check_handoff(&project).err().map(|e| e.to_string())
    };
    let folder = gun.compiled.parent().unwrap();
    let original = folder.join("input.gltf");
    assert_eq!(answer(Path::new(&gun.project.preparation_source)), None, "the copy in the workspace");
    assert_eq!(answer(&original), None, "the user's own file");
    assert_eq!(answer(Path::new("")), None);
    let renamed = folder.join("renamed.gltf"); fs::copy(&original, &renamed).unwrap();
    assert_eq!(answer(&renamed), None, "the same content under another name");
    let other = folder.join("other.gltf"); fs::write(&other, b"{ }").unwrap();
    assert_eq!(answer(&other).as_deref(), Some(MODEL_FILE_CHANGED));
    // It is the reason given, whatever else no longer fits the prepared model.
    for changed in [json!({"preserve_physics_bones": true, "physics_roots": ["Tail"]}), json!({"fit_mode": "preserve_proportions"}), json!({"weapon_source": "D:/Models/gun.glb"})] {
        let mut project = gun.project.clone();
        for (key, value) in changed.as_object().unwrap() { project.preparation_options.values.insert(key.clone(), value.clone()); }
        let own = service::check_handoff(&project).unwrap_err().to_string();
        assert_ne!(own, MODEL_FILE_CHANGED, "{changed}");
        project.preparation_source = other.to_str().unwrap().into();
        assert_eq!(service::check_handoff(&project).unwrap_err().to_string(), MODEL_FILE_CHANGED, "{changed}");
        project.preparation_source = renamed.to_str().unwrap().into();
        assert_eq!(service::check_handoff(&project).unwrap_err().to_string(), own, "{changed}");
    }
    // Chosen again after it was edited it is another model; the workspace copy stays the one converted.
    fs::write(&original, b"{\"edited\": true}").unwrap();
    assert_eq!(answer(&original).as_deref(), Some(MODEL_FILE_CHANGED));
    assert_eq!(answer(Path::new(&gun.project.preparation_source)), None);
    // Files that are gone are told by their name.
    fs::remove_file(&original).unwrap();
    assert_eq!(answer(&original), None);
    assert_eq!(answer(&folder.join("moved").join("input.gltf")), None);
    assert_eq!(answer(&folder.join("gone.gltf")).as_deref(), Some(MODEL_FILE_CHANGED));
    // Another preparation mode is another conversion; a ready-made model is none.
    for (mode, refused) in [(ModelInputMode::UnriggedHumanoid, true), (ModelInputMode::Weapon, true), (ModelInputMode::Prepared, false)] {
        let mut project = gun.project.clone();
        project.model_input_mode = mode;
        assert_eq!(service::check_handoff(&project).err().map(|e| e.to_string()).as_deref(), refused.then_some(MODEL_FILE_CHANGED), "{mode:?}");
    }
}

/// The turn the user gave the model file, against what its check was asked for and used.
#[test]
fn another_orientation_is_refused_and_the_one_that_was_checked_is_not() {
    use deadlock_preparation::choices::ORIENTATION_CHANGED;
    let prepared = Prepared::new(true);
    let turned = |turn: Value| prepared.changed(|o| o["source_rotation"] = turn);
    let refused = Some(ORIENTATION_CHANGED.to_owned());
    // Asked for none, turned upright by itself.
    prepared.inspection(|saved| { saved["rotation"] = json!([90.0, 0.0, 0.0]); saved["checked_with"]["rotation"] = json!([0.0, 0.0, 0.0]); });
    assert_eq!([turned(json!([0, 0, 0])), turned(json!([90, 0, 0]))], [None, None]);
    assert_eq!([turned(json!([0, 0, 90])), turned(json!([90, 0, 0.5]))], [refused.clone(), refused.clone()]);
    // No turn, and one that cannot be read, say nothing.
    assert_eq!([prepared.changed(|o| unset(o, "source_rotation")), turned(Value::Null), turned(json!("90"))], [None, None, None]);
    // Asked for one: taken back is another.
    prepared.inspection(|saved| saved["checked_with"]["rotation"] = json!([90.0, 0.0, 0.0]));
    assert_eq!(turned(json!([0, 0, 0])), refused);
    // A check of an earlier version has what it was asked for in its first job. Without that: the turn it used, unless it
    // says that the app turned the model by itself.
    prepared.inspection(|saved| { saved.as_object_mut().unwrap().remove("checked_with"); });
    prepared.gun.record(|record| unset(&mut record["options"], "source_rotation"));
    let answers = || [turned(json!([0, 0, 0])), turned(json!([90, 0, 0])), turned(json!([0, 0, 90]))];
    let job = Path::new(&prepared.gun.project.preparation_report).parent().unwrap().join("../analysis/job.json");
    assert_eq!(answers(), [None, None, refused.clone()], "asked for none");
    let mut asked: Value = serde_json::from_slice(&fs::read(&job).unwrap()).unwrap();
    asked["rotation"] = json!([90.0, 0.0, 0.0]);
    fs::write(&job, asked.to_string()).unwrap();
    assert_eq!(answers(), [refused.clone(), None, refused.clone()]);
    fs::remove_file(&job).unwrap();
    assert_eq!(answers(), [refused.clone(), None, refused.clone()]);
    prepared.inspection(|saved| saved["analysis"]["warnings"] = json!(["The source was not standing upright, so it was rotated 90, 0, 0° (X, Y, Z) before inspection."]));
    assert_eq!(answers(), [None, None, refused.clone()]);
    // Without a turn in the project neither is another one.
    assert_eq!(prepared.changed(|o| unset(o, "source_rotation")), None);
    // The record holds the project's turn, which that version kept without reading it.
    prepared.gun.record(|record| record["options"]["source_rotation"] = json!([0, 0, 90]));
    assert_eq!(turned(json!([0, 0, 90])), None);
}

/// Blender's copy of an MMD model has another name and content than the user's file.
#[test]
fn a_moved_or_renamed_mmd_model_is_the_same_and_an_edited_one_is_not() {
    use deadlock_preparation::choices::MODEL_FILE_CHANGED;
    for suffix in ["pmx", "pmd"] {
        let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null);
        let folder = gun.compiled.parent().unwrap();
        let model = folder.join(format!("figure.{suffix}")); fs::write(&model, b"the model").unwrap();
        let path = Path::new(&gun.project.preparation_report).parent().unwrap().join("../analysis.json");
        let staged = path.parent().unwrap().join("source");
        let copy = staged.join("figure.blend"); fs::write(&copy, b"BLENDER").unwrap();
        fs::write(staged.join("source-manifest.json"), json!([{
            "relative": format!("figure.{suffix}"), "sha256": deadlock_preparation::digest(&copy).unwrap(), "original_sha256": deadlock_preparation::digest(&model).unwrap(),
            "transform": deadlock_preparation::source::MMD_TRANSFORM, "packed_images": [],
        }]).to_string()).unwrap();
        let mut saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        saved["source"] = json!(copy); saved["source_original"] = json!(model); saved["source_sha256"] = json!(deadlock_preparation::digest(&copy).unwrap());
        fs::write(&path, saved.to_string()).unwrap();
        let answer = |source: &Path| {
            let mut project = gun.project.clone();
            project.preparation_source = source.to_str().unwrap().into();
            service::check_handoff(&project).err().map(|e| e.to_string())
        };
        assert_eq!([answer(&copy), answer(&model)], [None, None], "{suffix}");
        let moved = folder.join("moved"); fs::create_dir(&moved).unwrap();
        for other in [moved.join(format!("figure.{suffix}")), moved.join(format!("renamed.{suffix}"))] {
            fs::copy(&model, &other).unwrap();
            assert_eq!(answer(&other), None, "{}", other.display());
            fs::write(&other, b"the modem").unwrap();
            assert_eq!(answer(&other).as_deref(), Some(MODEL_FILE_CHANGED), "{}", other.display());
        }
        fs::write(&model, b"the modem").unwrap();
        assert_eq!(answer(&model).as_deref(), Some(MODEL_FILE_CHANGED), "edited in place, {suffix}");
        assert_eq!(answer(&copy), None);
    }
}

/// A check names the user's own files; opened again, one that did not write them down has them from its staging record.
#[test]
fn a_check_names_the_files_the_model_was_read_from() {
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null);
    let original = gun.compiled.parent().unwrap().join("input.gltf");
    let path = Path::new(&gun.project.preparation_report).parent().unwrap().join("../analysis.json");
    let written: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let model: Vec<_> = written["source_files"].as_array().unwrap().iter().filter(|f| f["relative"] == "").collect();
    assert_eq!(model, [&json!({"relative": "", "sha256": deadlock_preparation::digest(&original).unwrap()})]);
    let resumed = || serde_json::to_value(service::resume(&gun.project).unwrap().0).unwrap();
    assert_eq!(resumed()["source_files"], written["source_files"]);
    let mut earlier = written.clone();
    earlier.as_object_mut().unwrap().remove("source_files").unwrap();
    fs::write(&path, earlier.to_string()).unwrap();
    // From the record alone: the user's file is not read again.
    fs::remove_file(&original).unwrap();
    assert_eq!(resumed()["source_files"], written["source_files"]);
    fs::remove_file(path.parent().unwrap().join("source/source-manifest.json")).unwrap();
    assert!(resumed().get("source_files").is_none());
}

/// The user's own model file is told once it has other content than the prepared one, also
/// through checks made from the app's copy; what cannot be proven is not told.
#[test]
fn the_users_own_model_file_is_told_once_it_has_other_content() {
    use deadlock_preparation::own_file;
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null);
    let source = gun.compiled.parent().unwrap().join("input.gltf");
    let (first, name) = (fs::read(&source).unwrap(), Some(source.to_str().unwrap().to_string()));
    let skeleton = || serde_json::from_value(fixture()["skeleton"].clone()).unwrap();
    // The next check and preparation, made from the file the project names: the app's copy.
    let again = |project: &Project| {
        let analysis = gun.svc.inspect(project, &project.preparation_source, [0.; 3], &gun.compiled, skeleton()).unwrap();
        let result = gun.svc.prepare(project, &analysis, project.preparation_options.clone(), false, &gun.compiled).unwrap();
        (analysis, service::handoff(project, &result).unwrap())
    };
    assert!(gun.analysis.own_model_file.is_none(), "the check read the user's file itself");
    let (second_check, second) = again(&gun.project);
    let own = second_check.own_model_file.clone().unwrap();
    assert_eq!((Some(own.path), own.sha256, own.files), (name.clone(), deadlock_preparation::digest(&source).unwrap(), Some(vec![])));
    let (third_check, third) = again(&second);
    assert_eq!(third_check.own_model_file, second_check.own_model_file);
    let all = [&gun.project, &second, &third];
    let told = |project: &Project| { service::check_handoff(project).unwrap(); own_file::changed(project) };
    for project in all {
        assert_eq!(told(project), None);
    }
    // Other content of the same size, then another size, then the first content again.
    for (content, expected) in [(&b"[]"[..], &name), (b"{ \"a\": 1 }", &name), (&first, &None)] {
        fs::write(&source, content).unwrap();
        fs::File::options().write(true).open(&source).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(content.len() as u64)).unwrap();
        for project in all {
            assert_eq!(&told(project), expected);
        }
    }
    // The checksum is kept while size and modified time stay the same.
    let time = fs::metadata(&source).unwrap().modified().unwrap();
    fs::write(&source, b"[]").unwrap();
    fs::File::options().write(true).open(&source).unwrap().set_modified(time).unwrap();
    assert_eq!(told(&second), None);
    fs::write(&source, b"[1]").unwrap();
    assert_eq!(told(&second), name);
    // The same model at another place, chosen since then, is the user's file now.
    let moved = source.with_file_name("moved.gltf");
    fs::write(&moved, &first).unwrap();
    let mut chosen = second.clone();
    chosen.preparation_source = moved.to_str().unwrap().into();
    assert_eq!(told(&chosen), None);
    // A check that did not write the user's file down: its earlier check tells it, while that is there and made this copy.
    let inspected = |project: &Project| Path::new(&project.preparation_report).parent().unwrap().join("../analysis.json");
    let edit = |path: &Path, change: &dyn Fn(&mut serde_json::Map<String, Value>)| {
        let mut saved: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        change(saved.as_object_mut().unwrap());
        fs::write(path, saved.to_string()).unwrap();
    };
    for project in [&second, &third] {
        edit(&inspected(project), &|saved| { saved.remove("own_model_file").unwrap(); saved.remove("source_files").unwrap(); });
        assert_eq!(told(project), name);
    }
    edit(&inspected(&gun.project), &|saved| { saved.insert("source_sha256".into(), json!("another copy")); });
    assert_eq!(told(&third), None);
    assert!(again(&second).0.own_model_file.is_none());
    fs::remove_file(inspected(&gun.project)).unwrap();
    assert_eq!(told(&third), None);
    // A file that is gone, a folder in its place, and a model that was never prepared here.
    let mut other = third.clone();
    edit(&inspected(&third), &|saved| { saved.insert("own_model_file".into(), json!({"path": source, "sha256": "of before"})); });
    assert_eq!(told(&other), name);
    fs::remove_file(&source).unwrap();
    assert_eq!(told(&other), None);
    fs::create_dir(&source).unwrap();
    assert_eq!(told(&other), None);
    other.preparation_report.clear();
    assert_eq!(own_file::changed(&other), None);
}

/// A file whose data is not on the disk would be downloaded by reading it: nothing is said of it.
#[cfg(windows)]
#[test]
fn a_model_file_that_is_only_online_is_not_read_for_the_notice() {
    use deadlock_preparation::own_file;
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null);
    let source = gun.compiled.parent().unwrap().join("input.gltf");
    let name = Some(source.to_str().unwrap().to_string());
    let offline = |change: &str| assert!(std::process::Command::new("attrib").arg(change).arg(&source).status().unwrap().success());
    fs::write(&source, b"[]").unwrap();
    offline("+o");
    assert_eq!(own_file::changed(&gun.project), None);
    offline("-o");
    assert_eq!(own_file::changed(&gun.project), name);
    // Also not told from what was read while it was on the disk.
    offline("+o");
    assert_eq!(own_file::changed(&gun.project), None);
}

/// A .gltf keeps its shapes in the .bin beside it: other content there is told as a changed model file.
#[test]
fn the_users_own_gltf_is_told_once_its_buffer_has_other_content() {
    use deadlock_preparation::own_file;
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null);
    let folder = gun.compiled.parent().unwrap().join("figure");
    fs::create_dir_all(folder.join("data")).unwrap();
    let (model, buffer) = (folder.join("figure.gltf"), folder.join("data").join("figure 1.bin"));
    fs::write(&model, json!({"buffers": [{"uri": "data/figure%201.bin"}]}).to_string()).unwrap();
    fs::write(&buffer, b"shapes").unwrap();
    let prepare = |project: &Project, file: &str| {
        let analysis = gun.svc.inspect(project, file, [0.; 3], &gun.compiled, serde_json::from_value(fixture()["skeleton"].clone()).unwrap()).unwrap();
        let result = gun.svc.prepare(project, &analysis, project.preparation_options.clone(), false, &gun.compiled).unwrap();
        service::handoff(project, &result).unwrap()
    };
    let first = prepare(&gun.project, model.to_str().unwrap());
    let second = prepare(&first, &first.preparation_source);
    let told = |expected: Option<&str>| for project in [&first, &second] {
        service::check_handoff(project).unwrap();
        assert_eq!(own_file::changes(project), own_file::Changes { model: expected.map(Into::into), images: None });
    };
    told(None);
    fs::write(&buffer, b"other shapes").unwrap();
    told(model.to_str());
    // Gone, it proves nothing; put back as it was, nothing changed.
    fs::remove_file(&buffer).unwrap();
    told(None);
    fs::write(&buffer, b"shapes").unwrap();
    told(None);
}

/// A binary FBX (7.4) that names each of `pictures` by its whole path.
fn fbx_naming(pictures: &[&std::path::PathBuf]) -> Vec<u8> {
    fn node(at: usize, name: &str, text: Option<&str>, children: &dyn Fn(usize) -> Vec<u8>) -> Vec<u8> {
        let props = text.map(|text| [&b"S"[..], &(text.len() as u32).to_le_bytes(), text.as_bytes()].concat()).unwrap_or_default();
        let head = 13 + name.len() + props.len();
        let inside = children(at + head);
        let end = [(at + head + inside.len()) as u32, text.is_some() as u32, props.len() as u32].map(u32::to_le_bytes).concat();
        [&end[..], &[name.len() as u8], name.as_bytes(), &props, &inside].concat()
    }
    let textures = |at: usize| {
        let mut out = vec![];
        for picture in pictures {
            out.extend(node(at + out.len(), "Texture", Some("Skin"), &|at| [node(at, "RelativeFilename", picture.to_str(), &|_| vec![]), vec![0; 13]].concat()));
        }
        out.extend([0; 13]);
        out
    };
    let mut file = b"Kaydara FBX Binary  \x00\x1a\x00".to_vec();
    file.extend(7400u32.to_le_bytes());
    let objects = node(file.len(), "Objects", None, &textures);
    [file, objects, vec![0; 13]].concat()
}
/// A picture beside an FBX that the FBX names by its whole path, in whatever letter case, is written down once.
#[cfg(windows)]
#[test]
fn a_picture_beside_an_fbx_named_by_its_whole_path_is_written_down_once() {
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null);
    let folder = gun.compiled.parent().unwrap().join("figure");
    let (model, beside, away) = (folder.join("figure.fbx"), folder.join("skin.png"), folder.with_file_name("away.png"));
    fs::create_dir_all(&folder).unwrap();
    for image in [&beside, &away] { fs::write(image, image.to_str().unwrap()).unwrap(); }
    let in_capitals = std::path::PathBuf::from(beside.to_str().unwrap().to_uppercase());
    fs::write(&model, fbx_naming(&[&beside, &in_capitals, &away])).unwrap();
    let tool = Arc::new(FixtureTool { data: fixture(), calls: Mutex::new(vec![]), emit: true });
    let svc = PreparationService::new(gun.compiled.parent().unwrap().to_owned(), BlenderBridge { executable: gun.compiled.with_file_name("blender.exe"), executor: tool });
    let check = svc.inspect(&gun.project, model.to_str().unwrap(), [0.; 3], &gun.compiled, serde_json::from_value(fixture()["skeleton"].clone()).unwrap()).unwrap();
    let mut told: Vec<_> = check.source_files.unwrap().into_iter().map(|file| file.relative).collect();
    told.sort();
    assert_eq!(told, ["", away.to_str().unwrap(), "skin.png"]);
}
/// A picture that the .fbx of a garment, a gun or a prop names by its whole path is compared as one beside that file is.
#[test]
fn a_picture_named_by_its_whole_path_is_compared_for_a_garment_a_gun_and_a_prop() {
    use provenance::{CHECK_AGAIN, GUN_FILE_CHANGED, GUN_FILE_GONE, PUT_BACK, SOURCE_FILE_CHANGED, SOURCE_FILE_GONE};
    let mut data = fixture();
    data["rigid_props"] = json!(true);
    let bone = data["skeleton"]["m_boneName"][0].clone();
    for (kind, whose) in [("garment", "a file of the added garment"), ("gun", ""), ("prop", "a file of attached prop 2")] {
        let temp = tempfile::tempdir().unwrap();
        let home = deadlock_project::asset_paths::resolve(temp.path()).unwrap();
        let (root, folder, pictures) = (home.join("project"), home.join("chosen"), home.join("pictures"));
        for folder in [&root, &folder, &pictures] { fs::create_dir(folder).unwrap(); }
        let (source, compiled, executable, file) = (root.join("input.gltf"), root.join("hero.vmdl_c"), root.join("blender.exe"), folder.join("chosen.fbx"));
        let (beside, away, closed) = (folder.join("skin.png"), pictures.join("away.png"), pictures.join("closed.png"));
        for (file, content) in [(&source, "{}"), (&compiled, "target fixture"), (&executable, "fixture"), (&beside, "beside"), (&away, "away"), (&closed, "closed")] { fs::write(file, content).unwrap(); }
        fs::write(&file, fbx_naming(&[&beside, &away, &closed])).unwrap();
        let mut project = Project::default();
        project.original_model = "models/test/hero.vmdl_c".into();
        project.model_input_mode = ModelInputMode::RiggedHumanoid;
        match kind {
            "garment" => project.customization = serde_json::from_value(json!({"enabled": true, "clothing": {"enabled": true, "source": file, "mode": "weighted"}})).unwrap(),
            "gun" => { project.preparation_options.values.insert("weapon_source".into(), json!(file)); }
            _ => project.customization = serde_json::from_value(json!({"enabled": true, "equipment": {"enabled": true, "props": [
                {"enabled": false, "source": source, "bone": bone}, {"enabled": true, "source": file, "bone": bone}]}})).unwrap(),
        }
        let svc = PreparationService::new(root, BlenderBridge { executable, executor: Arc::new(FixtureTool { data: data.clone(), calls: Mutex::new(vec![]), emit: true }) });
        // Another program has one of the pictures open and lets nobody read it.
        #[cfg(windows)]
        let held = std::os::windows::fs::OpenOptionsExt::share_mode(fs::OpenOptions::new().read(true), 0).open(&closed).unwrap();
        let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled, serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
        #[cfg(windows)]
        drop(held);
        let mut options: PreparationOptions = serde_json::from_value(json!({"reviewed": true, "source_roles": analysis.suggestions.source.as_ref().unwrap().roles, "target_roles": analysis.suggestions.target.roles, "mapping": analysis.suggestions.mapping})).unwrap();
        if kind == "gun" { options.values.insert("weapon_source".into(), json!(file)); }
        let result = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap();
        let prepared = service::handoff(&project, &result).unwrap();
        let refusal = || service::check_handoff(&prepared).err().map(|e| e.to_string());
        assert_eq!(refusal(), None, "{kind}");
        for picture in [&beside, &away] {
            let was = fs::read(picture).unwrap();
            let shown = picture.display();
            let told = |state: &str, sentence: String| {
                let found = refusal().unwrap_or_else(|| panic!("{kind}, {shown} {state}: nothing told"));
                assert!(found.contains(&sentence), "{kind}, {shown} {state}: {found}");
            };
            fs::write(picture, "painted over").unwrap();
            if kind == "gun" { told("changed", format!("{GUN_FILE_CHANGED}: {shown}. ")) } else { told("changed", format!("{SOURCE_FILE_CHANGED}: {shown} ({whose}). {CHECK_AGAIN}")) }
            // Nor is the model prepared again from the check that read the other picture.
            let again = svc.prepare(&project, &analysis, options.clone(), false, &compiled).unwrap_err().to_string();
            assert!(again.contains(&refusal().unwrap()), "{kind}: {again}");
            fs::remove_file(picture).unwrap();
            if kind == "gun" { told("gone", format!("{GUN_FILE_GONE}: {shown}. ")) } else { told("gone", format!("{SOURCE_FILE_GONE}: {shown} ({whose}). {PUT_BACK}")) }
            fs::write(picture, was).unwrap();
            assert_eq!(refusal(), None, "{kind}, {shown} back");
        }
        #[cfg(windows)]
        {
            fs::write(&closed, "painted over").unwrap();
            assert_eq!(refusal(), None, "{kind}, a picture that could not be read");
        }
        // A model prepared by an earlier version, whose record does not tell the picture.
        let mut saved: Value = serde_json::from_slice(&fs::read(&prepared.preparation_report).unwrap()).unwrap();
        let record = match kind { "garment" => &mut saved["clothing_selection"], "gun" => &mut saved["weapon_file_selection"], _ => &mut saved["geometry_customization"]["props"][0]["selection"] };
        let files = record["source_files"].as_array_mut().unwrap();
        let before = files.len();
        files.retain(|entry| !Path::new(entry["relative"].as_str().unwrap()).is_absolute());
        assert_eq!((before, files.len()), (if cfg!(windows) { 3 } else { 4 }, 2), "{kind}");
        fs::write(&prepared.preparation_report, serde_json::to_vec(&saved).unwrap()).unwrap();
        fs::write(&away, "painted over").unwrap();
        assert_eq!(refusal(), None, "{kind}, prepared before");
    }
}
/// An image outside the model file that a material uses is told once it has other content, also through
/// checks made from the app's copy. One that no material uses, one chosen by hand, one that is gone and
/// one the records do not tell are not.
#[test]
fn the_users_images_beside_the_model_are_told_once_they_have_other_content() {
    use deadlock_preparation::{digest, own_file::{self, ChangedImages, Changes, MOST_IMAGES}};
    for kind in ["gltf", "blend", "fbx"] {
        let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null);
        let folder = gun.compiled.parent().unwrap().join("figure");
        // An FBX names those of another folder by their whole path, and Blender opens them there.
        let tex = if kind == "fbx" { folder.with_file_name("pictures") } else { folder.join("tex") };
        for folder in [&folder, &tex] { fs::create_dir_all(folder).unwrap(); }
        let (model, unused) = (folder.join(format!("figure.{kind}")), tex.join("unused.png"));
        let images: Vec<_> = (0..MOST_IMAGES + 3).map(|i| tex.join(format!("skin{i:02}.png"))).collect();
        for image in images.iter().chain([&unused]) { fs::write(image, image.to_str().unwrap()).unwrap(); }
        let all: Vec<_> = images.iter().chain([&unused]).collect();
        fs::write(&model, json!({"images": all.iter().map(|p| json!({"uri": format!("tex/{}", p.file_name().unwrap().to_str().unwrap())})).collect::<Vec<_>>()}).to_string()).unwrap();
        if kind == "fbx" { fs::write(&model, fbx_naming(&all)).unwrap(); }
        // Blender packs the images of a .blend into the app's copy, and says so once.
        let packed = || all.iter().map(|p| json!({"image": "Skin", "origin": p, "sha256": digest(p).unwrap()})).collect::<Vec<_>>();
        let mut data = fixture();
        if kind == "blend" { data["packed_images"] = json!(packed()); }
        let tool = |data: &Value| Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true});
        let service_of = |data: &Value| PreparationService::new(gun.compiled.parent().unwrap().to_owned(), BlenderBridge {executable: gun.compiled.with_file_name("blender.exe"), executor: tool(data)});
        let prepare = |svc: &PreparationService, project: &Project, file: &str| {
            let analysis = svc.inspect(project, file, [0.; 3], &gun.compiled, serde_json::from_value(fixture()["skeleton"].clone()).unwrap()).unwrap();
            let result = svc.prepare(project, &analysis, project.preparation_options.clone(), false, &gun.compiled).unwrap();
            let mut project = service::handoff(project, &result).unwrap();
            // The images in use, as a preparation names its copies.
            for (i, image) in images.iter().enumerate() {
                let copy = Path::new(&result.textures).join(format!("mi_skin_{i}_color_{}.png", &digest(image).unwrap()[..12]));
                project.materials.insert(format!("materials/skin_{i}.vmat"), serde_json::from_value(json!({"textures": {"color": copy}})).unwrap());
            }
            (analysis, project)
        };
        let (_, first) = prepare(&service_of(&data), &gun.project, model.to_str().unwrap());
        data["packed_images"] = json!([{"image": "Skin", "origin": "already-packed", "sha256": "as before"}]);
        let again = service_of(&data);
        let (second_check, second) = prepare(&again, &first, &first.preparation_source);
        let (_, third) = prepare(&again, &second, &second.preparation_source);
        assert_eq!(second_check.own_model_file.as_ref().unwrap().files.as_ref().unwrap().len(), all.len(), "{kind}");
        let told = |project: &Project| {
            service::check_handoff(project).unwrap();
            let Changes { model, images } = own_file::changes(project);
            assert_eq!(model, None, "{kind}");
            images
        };
        let named = |paths: &[&std::path::PathBuf]| Some(ChangedImages { files: paths.iter().take(MOST_IMAGES).map(|p| p.to_str().unwrap().into()).collect(), count: paths.len() });
        let projects = [&first, &second, &third];
        for project in projects { assert_eq!(told(project), None, "{kind}"); }
        fs::write(&unused, b"edited").unwrap();
        for project in projects { assert_eq!(told(project), None, "{kind}, unused"); }
        fs::write(&images[3], b"edited").unwrap();
        fs::write(&images[1], b"edited too").unwrap();
        for project in projects { assert_eq!(told(project), named(&[&images[1], &images[3]]), "{kind}"); }
        // Chosen by hand since then: a build reads that file itself.
        let mut chosen = second.clone();
        chosen.materials.insert("materials/skin_3.vmat".into(), serde_json::from_value(json!({"textures": {"color": images[3]}})).unwrap());
        assert_eq!(told(&chosen), named(&[&images[1]]), "{kind}");
        // Gone, and put back as it was.
        fs::remove_file(&images[1]).unwrap();
        assert_eq!(told(&second), named(&[&images[3]]), "{kind}");
        fs::write(&images[1], images[1].to_str().unwrap()).unwrap();
        assert_eq!(told(&second), named(&[&images[3]]), "{kind}");
        let away = model.with_extension("away");
        fs::rename(&model, &away).unwrap();
        assert_eq!(told(&second), None, "{kind}, without the model file");
        fs::rename(&away, &model).unwrap();
        #[cfg(windows)]
        {
            let offline = |change: &str| assert!(std::process::Command::new("attrib").arg(change).arg(&images[3]).status().unwrap().success());
            offline("+o");
            assert_eq!(told(&second), None, "{kind}, only online");
            offline("-o");
        }
        // Very many: the first of them by name, and how many there are.
        for image in &images { fs::write(image, b"all edited").unwrap(); }
        assert_eq!(told(&third), named(&images.iter().collect::<Vec<_>>()), "{kind}");
        assert_eq!(told(&third).unwrap().files.len(), MOST_IMAGES);
        // A check of the user's own files, and a preparation from it, take the edited ones in.
        if kind == "blend" { data["packed_images"] = json!(packed()); }
        let (_, taken) = prepare(&service_of(&data), &third, model.to_str().unwrap());
        assert_eq!(told(&taken), None, "{kind}");
        fs::write(&images[0], b"edited again").unwrap();
        assert_eq!(told(&taken), named(&[&images[0]]), "{kind}");
        // A check that wrote the user's file down without the images: the earlier check has them, while it is there.
        let record = Path::new(&third.preparation_report).parent().unwrap().join("../analysis.json");
        let mut saved: Value = serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
        saved["own_model_file"].as_object_mut().unwrap().remove("files").unwrap();
        fs::write(&record, saved.to_string()).unwrap();
        assert_eq!(told(&third).unwrap().count, images.len(), "{kind}");
        fs::remove_dir_all(Path::new(&second_check.root)).unwrap();
        assert_eq!(told(&third), None, "{kind}");
        fs::write(&model, b"{}").unwrap();
        assert_eq!(own_file::changes(&third).model.as_deref(), model.to_str(), "{kind}: the model file is still known");
    }
}

/// The user's file is moved away, the model checked and prepared from the app's copy, the file
/// put back, the project saved, opened and checked again: every record still names the file.
#[test]
fn the_users_own_model_file_stays_known_while_it_is_moved_away_and_put_back() {
    use deadlock_preparation::own_file;
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null);
    let source = gun.compiled.parent().unwrap().join("input.gltf");
    let own = json!({"path": source, "sha256": deadlock_preparation::digest(&source).unwrap(), "files": []});
    let check = |project: &Project| gun.svc.inspect(project, &project.preparation_source, [0.; 3], &gun.compiled,
        serde_json::from_value(fixture()["skeleton"].clone()).unwrap()).unwrap();
    let away = source.with_file_name("away.gltf");
    fs::rename(&source, &away).unwrap();
    let checked = check(&gun.project);
    assert_eq!(json!(checked.own_model_file), own);
    let result = gun.svc.prepare(&gun.project, &checked, gun.project.preparation_options.clone(), false, &gun.compiled).unwrap();
    let prepared = service::handoff(&gun.project, &result).unwrap();
    assert_eq!(own_file::changed(&prepared), None);
    fs::rename(&away, &source).unwrap();
    let opened: Project = serde_json::from_slice(&serde_json::to_vec(&prepared).unwrap()).unwrap();
    let resumed = || json!(service::resume(&opened).unwrap().0.own_model_file);
    assert_eq!((resumed(), json!(check(&opened).own_model_file)), (own.clone(), own.clone()));
    // A check that did not write the file down has it from the earlier check, when opened again.
    let record = Path::new(&opened.preparation_report).parent().unwrap().join("../analysis.json");
    let written = fs::read(&record).unwrap();
    let mut without: Value = serde_json::from_slice(&written).unwrap();
    without.as_object_mut().unwrap().remove("own_model_file").unwrap();
    fs::write(&record, without.to_string()).unwrap();
    assert_eq!(resumed(), own);
    // One that did needs the earlier check no longer.
    fs::remove_dir_all(&gun.analysis.root).unwrap();
    assert_eq!(resumed(), Value::Null);
    fs::write(&record, written).unwrap();
    assert_eq!((resumed(), json!(check(&opened).own_model_file)), (own.clone(), own));
    fs::write(&source, b"[]").unwrap();
    assert_eq!(own_file::changed(&opened).as_deref(), source.to_str());
}

/// A model prepared from the app's copy, whose project names the user's file again: the same file
/// passes the saved-model check, also where Blender made the copy; an edited one does not.
#[test]
fn the_users_file_behind_the_apps_copy_is_the_model_that_was_prepared() {
    use deadlock_preparation::choices::MODEL_FILE_CHANGED;
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null);
    let folder = gun.compiled.parent().unwrap();
    let check = |project: &Project, file: &str| gun.svc.inspect(project, file, [0.; 3], &gun.compiled,
        serde_json::from_value(fixture()["skeleton"].clone()).unwrap()).unwrap();
    let prepare = |project: &Project, file: &str| {
        let analysis = check(project, file);
        let result = gun.svc.prepare(project, &analysis, project.preparation_options.clone(), false, &gun.compiled).unwrap();
        (analysis, service::handoff(project, &result).unwrap())
    };
    let answer = |project: &Project, file: &Path| {
        let mut project = project.clone();
        project.preparation_source = file.to_str().unwrap().into();
        service::check_handoff(&project).err().map(|e| e.to_string())
    };
    let mut answers = vec![];
    for kind in ["fbx", "gltf", "blend", "pmx", "pmd"] {
        let file = folder.join(format!("figure-{kind}.{kind}"));
        fs::write(&file, b"{}").unwrap();
        let (first_check, first) = prepare(&gun.project, file.to_str().unwrap());
        let (second_check, second) = prepare(&first, &first.preparation_source);
        let (third_check, third) = prepare(&second, &second.preparation_source);
        let same_bytes = deadlock_preparation::digest(Path::new(&second_check.source)).unwrap() == deadlock_preparation::digest(&file).unwrap();
        assert_eq!(same_bytes, ["fbx", "gltf"].contains(&kind), "{kind}");
        // The page's check of the user's file, then the same file at another place under another name.
        assert_eq!(check(&second, file.to_str().unwrap()).source_original, file.to_str().unwrap());
        let moved = folder.join(format!("moved.{kind}"));
        fs::copy(&file, &moved).unwrap();
        for (made, project) in [("the file", &first), ("its copy", &second), ("the copy's copy", &third)] {
            for named in [&file, &moved] {
                answers.push((kind, made, named == &moved, answer(project, named)));
            }
        }
        // A check that did not write the user's file down, too.
        let record = Path::new(&second_check.root).join("analysis.json");
        let written = fs::read(&record).unwrap();
        let mut without: Value = serde_json::from_slice(&written).unwrap();
        without.as_object_mut().unwrap().remove("own_model_file").unwrap();
        fs::write(&record, without.to_string()).unwrap();
        answers.push((kind, "no file written down", false, answer(&second, &file)));
        fs::write(&record, written).unwrap();
        // Edited, at its place and elsewhere.
        for named in [&file, &moved] {
            fs::write(named, b"[]").unwrap();
            for project in [&first, &second, &third] {
                assert_eq!(answer(project, named).as_deref(), Some(MODEL_FILE_CHANGED), "{kind}, edited");
            }
        }
        // Gone: told by its name.
        fs::remove_file(&file).unwrap();
        answers.push((kind, "gone", false, answer(&third, &file)));
        assert_eq!(answer(&third, &folder.join("other").join(format!("another.{kind}"))).as_deref(), Some(MODEL_FILE_CHANGED), "{kind}, another one");
        assert!(first_check.own_model_file.is_none() && third_check.own_model_file == second_check.own_model_file);
    }
    let refused: Vec<_> = answers.into_iter().filter(|(.., answer)| answer.is_some()).collect();
    assert!(refused.is_empty(), "{refused:#?}");
}

/// A turn typed and taken back leaves 0, 0, 0 in the project: the model that was turned upright by
/// itself was prepared with it, one prepared with another turn was not.
#[test]
fn a_turn_taken_back_is_that_of_a_model_turned_upright_by_itself_only() {
    use deadlock_preparation::choices::ORIENTATION_CHANGED;
    let upright = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null).analysis.suggestions;
    let prepare = |lying: bool, asked: [f64; 3]| {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
        let source = root.join("source.gltf"); fs::write(&source, b"{}").unwrap();
        let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"target fixture").unwrap();
        let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
        let mut data = fixture();
        if lying {
            for bone in data["inspection"]["bones"].as_array_mut().unwrap() {
                let [x, y, z]: [f64; 3] = serde_json::from_value(bone["position"].clone()).unwrap();
                bone["position"] = json!([x, z, -y]);
            }
        }
        let svc = PreparationService::new(root, BlenderBridge {executable, executor: Arc::new(FixtureTool {data: data.clone(), calls: Mutex::new(vec![]), emit: true})});
        let mut project = Project::default();
        project.original_model = "models/test/hero.vmdl_c".into();
        project.model_input_mode = ModelInputMode::RiggedHumanoid;
        let mut analysis = svc.inspect(&project, source.to_str().unwrap(), asked, &compiled, serde_json::from_value(data["skeleton"].clone()).unwrap()).unwrap();
        // The fixture answers with the lying bones for the turned file as well.
        analysis.analysis.bones = serde_json::from_value(fixture()["inspection"]["bones"].clone()).unwrap();
        let mut options: PreparationOptions = serde_json::from_value(json!({"reviewed": true, "source_roles": upright.source.as_ref().unwrap().roles, "target_roles": upright.target.roles, "mapping": upright.mapping})).unwrap();
        if asked != [0.; 3] { options.values.insert("source_rotation".into(), json!(asked)); }
        let result = svc.prepare(&project, &analysis, options, false, &compiled).unwrap();
        let project = service::handoff(&project, &result).unwrap();
        let saved = service::resume(&project).unwrap().0;
        let answer = |turn: Value| {
            let mut project = project.clone();
            project.preparation_options.values.insert("source_rotation".into(), turn);
            service::check_handoff(&project).err().map(|e| e.to_string())
        };
        assert_eq!(service::check_handoff(&project).err().map(|e| e.to_string()), None);
        (saved.rotation, saved.checked_with.unwrap().rotation, [answer(json!([0, 0, 0])), answer(json!([0, 0, 90]))])
    };
    let refused = Some(ORIENTATION_CHANGED.to_owned());
    let (used, asked, answers) = prepare(true, [0.; 3]);
    assert_ne!(used, [0.; 3], "turned upright by itself");
    assert_eq!((asked, answers), ([0.; 3], [None, refused.clone()]));
    assert_eq!(prepare(false, [0., 0., 90.]), ([0., 0., 90.], [0., 0., 90.], [refused, None]));
}

/// A model lying down is stood upright before the turn the user typed, and the check says both.
/// A turn that stands it up itself is used as it is.
#[test]
fn a_typed_turn_goes_on_top_of_the_one_that_stands_a_lying_model_up() {
    use deadlock_preparation::choices::ORIENTATION_CHANGED;
    let start = |lying: bool| {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
        let source = root.join("source.gltf"); fs::write(&source, b"{}").unwrap();
        let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"target fixture").unwrap();
        let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
        let mut data = fixture();
        data["turns"] = json!(true);
        if lying { turn_bones(&mut data["inspection"], &json!([-90., 0., 0.])); }
        let tool = Arc::new(FixtureTool {data, calls: Mutex::new(vec![]), emit: true});
        let svc = PreparationService::new(root, BlenderBridge {executable, executor: tool.clone()});
        let mut project = Project::default();
        project.original_model = "models/test/hero.vmdl_c".into();
        project.model_input_mode = ModelInputMode::RiggedHumanoid;
        project.preparation_source = source.to_str().unwrap().into();
        (temp, tool, svc, compiled, project)
    };
    let (_temp, tool, svc, compiled, project) = start(true);
    // A check of the file the project names; its turn, what it asked Blender and whether it says that the model was stood up.
    let check = |project: &Project, asked: [f64; 3]| {
        let before = tool.calls.lock().unwrap().len();
        let analysis = svc.inspect(project, &project.preparation_source, asked, &compiled, serde_json::from_value(fixture()["skeleton"].clone()).unwrap()).unwrap();
        assert_eq!(analysis.checked_with.as_ref().unwrap().rotation, asked);
        let turns: Vec<Value> = tool.calls.lock().unwrap()[before..].iter().map(|job| job["rotation"].clone()).collect();
        let note = analysis.analysis.warnings.iter().find(|w| w.starts_with("The source was not standing upright")).cloned();
        (analysis, turns, note)
    };
    let prepare = |project: &Project, analysis: &service::Analysis, typed: Option<[f64; 3]>| {
        let found = &analysis.suggestions;
        let mut options: PreparationOptions = serde_json::from_value(json!({"reviewed": true, "source_roles": found.source.as_ref().unwrap().roles, "target_roles": found.target.roles, "mapping": found.mapping})).unwrap();
        if let Some(turn) = typed { options.values.insert("source_rotation".into(), json!(turn)); }
        let result = svc.prepare(project, analysis, options, false, &compiled).unwrap();
        assert_eq!(tool.calls.lock().unwrap().last().unwrap()["rotation"], json!(analysis.rotation));
        let accepted = service::handoff(project, &result).unwrap();
        serde_json::from_slice::<Project>(&serde_json::to_vec(&accepted).unwrap()).unwrap()
    };
    let answer = |project: &Project, turn: [f64; 3]| {
        let mut project = project.clone();
        project.preparation_options.values.insert("source_rotation".into(), json!(turn));
        service::check_handoff(&project).err().map(|e| e.to_string())
    };
    let refused = Some(ORIENTATION_CHANGED.to_owned());
    let (none, side, up, both) = ([0.; 3], [0., 0., 90.], [90., 0., 0.], [90., 0., 90.]);

    // Checked and prepared twice without a turn: one typed is another, taken back it is not.
    let (first, turns, note) = check(&project, none);
    assert_eq!((first.rotation, turns), (up, vec![json!(none), json!(up)]));
    assert!(note.unwrap().contains("rotated 90, 0, 0°"));
    let once = prepare(&project, &first, None);
    let (second, ..) = check(&once, none);
    assert_eq!(second.rotation, up);
    let twice = prepare(&once, &second, None);
    for made in [&once, &twice] {
        assert_eq!([answer(made, side), answer(made, none), answer(made, up)], [refused.clone(), None, None]);
    }
    // Checked with the typed turn: first upright, then the turn, with one more inspection.
    let (typed, turns, note) = check(&twice, side);
    assert_eq!((typed.rotation, turns), (both, vec![json!(side), json!(both)]));
    assert!(note.unwrap().contains("rotated 90, 0, 90°"));
    let made = prepare(&twice, &typed, Some(side));
    assert_eq!([answer(&made, side), answer(&made, both), answer(&made, none), answer(&made, up)], [None, None, refused.clone(), refused.clone()]);
    // Checked again with the same turn, from the app's copy: the same result.
    let (again, ..) = check(&made, side);
    assert_eq!(again.rotation, both);
    assert_eq!(answer(&prepare(&made, &again, Some(side)), side), None);
    // A turn that stands the model up itself, and one that leaves it lying either way, are used as they are.
    for asked in [up, both, [-90., 0., 0.]] {
        let (analysis, turns, note) = check(&project, asked);
        assert_eq!((analysis.rotation, turns, note), (asked, vec![json!(asked)], None));
    }
    let (_temp, tool, svc, compiled, project) = start(false);
    for asked in [side, [90., 0., 0.]] {
        let analysis = svc.inspect(&project, &project.preparation_source, asked, &compiled, serde_json::from_value(fixture()["skeleton"].clone()).unwrap()).unwrap();
        assert_eq!(analysis.rotation, asked, "an upright model");
    }
    assert_eq!(tool.calls.lock().unwrap().len(), 2);
}

/// A preparation opened again says what it was made with, whatever the project holds by now.
#[test]
fn a_saved_preparation_says_which_choices_it_was_made_with() {
    let gun = WithGun::new(ModelInputMode::RiggedHumanoid, false, Value::Null);
    let source = gun.compiled.parent().unwrap().join("input.gltf");
    let mut checked = gun.project.clone();
    checked.preparation_options.values.insert("scene".into(), json!({"exclude": ["Stand"]}));
    checked.preparation_options.values.insert("breast_motion".into(), json!(false));
    let skeleton = serde_json::from_value(fixture()["skeleton"].clone()).unwrap();
    let analysis = gun.svc.inspect(&checked, source.to_str().unwrap(), [90., 0., 0.], &gun.compiled, skeleton).unwrap();
    // Converted with other scene objects than it was checked with: both are told.
    let mut options = checked.preparation_options.clone();
    options.values.insert("scene".into(), json!({"exclude": ["Stand", "Hat"]}));
    let result = gun.svc.prepare(&checked, &analysis, options.clone(), false, &gun.compiled).unwrap();
    let mut project = service::handoff(&checked, &result).unwrap();
    project.preparation_options.values.insert("scene".into(), json!({}));
    project.preparation_source = "D:/Models/another.fbx".into();
    project.model_input_mode = ModelInputMode::UnriggedHumanoid;
    let made_with = |project: &Project| {
        let (analysis, _, receipt) = service::resume(project).unwrap();
        serde_json::to_value(service::MadeWith::of(&analysis, &receipt)).unwrap()
    };
    assert_eq!(made_with(&project), json!({
        "options": options, "mode": "rigged_humanoid", "source": analysis.source_original, "rotation": [90., 0., 0.], "asked_turn": [90., 0., 0.],
        "checked_with": {"scene": {"exclude": ["Stand"]}, "breast_motion": false, "mode": "rigged_humanoid", "rotation": [90., 0., 0.]},
    }));
    // A choice never made is null; a check of an earlier version tells none of them.
    let mut never = made_with(&gun.project);
    assert_eq!([&never["checked_with"]["scene"], &never["checked_with"]["breast_motion"]], [&Value::Null; 2]);
    let path = Path::new(&gun.project.preparation_report).parent().unwrap().join("../analysis.json");
    let mut saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    saved.as_object_mut().unwrap().remove("checked_with").unwrap();
    fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
    never.as_object_mut().unwrap().remove("checked_with").unwrap();
    assert_eq!(made_with(&gun.project), never);
    // A weapon model's record says its mode.
    let weapon = WithGun::new(ModelInputMode::Weapon, false, json!({"enabled": true, "action": "replace", "objects": ["Gun_A"]}));
    assert_eq!(made_with(&weapon.project)["mode"], "weapon");
}
