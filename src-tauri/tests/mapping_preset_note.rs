//! A saved mapping preset as the app's suggestion step loads it: the note it
//! carries on Prepare model. Process double: no Blender runs.
use deadlock_core::{
    process::{CommandSpec, ProcessResult, ToolExecutor},
    Result as CoreResult,
};
use deadlock_desktop::app::Application;
use deadlock_preparation::{blender::BlenderBridge, mapping_presets, service::PreparationService};
use deadlock_project::{ModelInputMode, PreparationOptions, Project};
use serde_json::{json, Value};
use std::{fs, sync::Arc};

/// Answers the inspection with the preparation crate's reference fixture.
struct Inspection(Value);
impl ToolExecutor for Inspection {
    fn run(&self, spec: &CommandSpec) -> CoreResult<ProcessResult> {
        let args: Vec<String> = spec.args.iter().map(|s| s.to_string_lossy().into_owned()).collect();
        let dir = spec.cwd.clone().unwrap_or_else(|| spec.program.parent().unwrap().to_owned());
        fs::create_dir_all(&dir).unwrap();
        let (stdout, stderr) = (dir.join("fixture-stdout.txt"), dir.join("fixture-stderr.txt"));
        fs::write(&stdout, "Blender 4.5.3\n").unwrap();
        fs::write(&stderr, "").unwrap();
        if args != ["--version"] {
            assert!(args[6].ends_with("worker.py"));
            let job: Value = serde_json::from_slice(&fs::read(&args[8]).unwrap()).unwrap();
            assert_eq!(job["operation"], "inspect");
            let mut response = self.0["inspection"].clone();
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

/// A preset file as version 0.14.6 wrote it, with Move the whole character up
/// or down and the legs on the hero's joints, loads its matches through
/// `Application::preparation_suggest` with the Feet on the floor note; the same
/// preset without that pair of Fit choices loads with the plain note.
#[test]
fn a_mapping_preset_saved_by_0_14_6_with_lift_and_legs_on_the_joints_loads_with_the_feet_note() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    fs::create_dir(&root).unwrap();
    let source = root.join("source.gltf");
    fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c");
    fs::write(&compiled, b"target fixture").unwrap();
    let executable = root.join("blender.exe");
    fs::write(&executable, b"fixture").unwrap();
    let data: Value = serde_json::from_str(include_str!("../crates/deadlock-preparation/tests/fixtures/reference.json")).unwrap();
    let svc = PreparationService::new(root, BlenderBridge { executable, executor: Arc::new(Inspection(data.clone())) });
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let analysis = svc
        .inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled, serde_json::from_value(data["skeleton"].clone()).unwrap())
        .unwrap();
    let state = temp.path().join("state");
    let app = Application::new(state.clone()).unwrap();
    let key = mapping_presets::key(&analysis).unwrap();
    let presets = state.join("mapping-presets");
    fs::create_dir_all(&presets).unwrap();
    let preset = |floor: Option<(&str, &str)>| {
        let mut options = json!({
            "fit_mode": "preserve_proportions",
            "source_roles": analysis.suggestions.source.as_ref().unwrap().roles,
            "target_roles": analysis.suggestions.target.roles,
            "mapping": analysis.suggestions.mapping,
        });
        if let Some((way, joints)) = floor {
            options["fit_floor"] = json!(way);
            options["fit_leg_joints"] = json!(joints);
        }
        let file = json!({"policy": mapping_presets::POLICY, "fingerprint": key, "options": options});
        fs::write(presets.join(format!("{key}.json")), serde_json::to_vec(&file).unwrap()).unwrap();
    };
    let note = || {
        let suggested = app.preparation_suggest(&analysis, &PreparationOptions::default()).unwrap();
        assert!(!analysis.suggestions.mapping.is_empty());
        for (source, target) in &analysis.suggestions.mapping {
            assert_eq!(suggested.mapping.get(source), Some(target), "{source}");
        }
        suggested.assistance.and_then(|a| a.preset)
    };
    preset(Some(("lift", "joints")));
    assert_eq!(note().as_deref(), Some(mapping_presets::FEET_WAY_CHANGED));
    preset(None);
    assert_eq!(note().as_deref(), Some("Saved mapping for this rig pair loaded. Review the model before conversion."));
}
