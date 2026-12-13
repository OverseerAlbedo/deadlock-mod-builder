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
                    self.data["inspection"].clone()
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
