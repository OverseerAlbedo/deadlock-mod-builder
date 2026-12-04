//! Flat sheets through inspection and conversion (process double; no Blender):
//! switched off nothing asks for or carries a sheet, switched on the plan made
//! at inspection is repeated at conversion. One test, as the switch is shared.
//! Needs the test switch (feature `cloak-test-switches`, on in the workspace tests).
#![cfg(feature = "cloak-test-switches")]
use deadlock_core::{
    Result as CoreResult,
    process::{CommandSpec, ProcessResult, ToolExecutor},
};
use deadlock_preparation::{blender::BlenderBridge, service::PreparationService, sheets};
use deadlock_project::{ModelInputMode, PreparationOptions, Project};
use serde_json::{Value, json};
use std::{fs, sync::{Arc, Mutex}};

struct FixtureTool {
    data: Value,
    calls: Mutex<Vec<Value>>,
}
impl ToolExecutor for FixtureTool {
    fn run(&self, spec: &CommandSpec) -> CoreResult<ProcessResult> {
        let args: Vec<_> = spec.args.iter().map(|s| s.to_str().unwrap().to_string()).collect();
        let dir = spec.cwd.clone().unwrap_or_else(|| spec.program.parent().unwrap().to_owned());
        fs::create_dir_all(&dir).unwrap();
        let (stdout, stderr) = (dir.join("fixture-stdout.txt"), dir.join("fixture-stderr.txt"));
        fs::write(&stdout, "Blender 4.5.3\n").unwrap();
        fs::write(&stderr, "").unwrap();
        if args != ["--version"] {
            let job: Value = serde_json::from_slice(&fs::read(&args[8]).unwrap()).unwrap();
            self.calls.lock().unwrap().push(job.clone());
            let mut response = if job["operation"] == "inspect" {
                let mut inspection = self.data["inspection"].clone();
                // As worker.py: the graph only when asked for.
                if job["sheet_graph"] == true { inspection["sheet_graph"] = self.data["sheet_graph"].clone(); }
                inspection
            } else {
                let mut report = self.data["report"].clone();
                report["target"] = job["target"].clone();
                report["blend"] = json!(dir.join("prepared.blend").to_str().unwrap());
                fs::write(dir.join("prepared.blend"), b"fixture correction scene").unwrap();
                report
            };
            response["status"] = json!("ok");
            fs::write(job["result"].as_str().unwrap(), serde_json::to_vec(&response).unwrap()).unwrap();
        }
        Ok(ProcessResult {
            command_id: "fixture".into(), code: Some(0), success: true, stdout_path: stdout, stderr_path: stderr,
            receipt_path: dir.join("fixture-process.json"), elapsed_ns: 1, stdout_bytes: 14, stderr_bytes: 0, dropped_live_events: 0,
        })
    }
}

/// The reference fixture with a 4×4 grid of loose bones under the chest, tied
/// by joints along its rows and columns and pinned at its top row.
fn fixture() -> Value {
    let mut data: Value = serde_json::from_str(include_str!("fixtures/reference.json")).unwrap();
    let bones = data["inspection"]["bones"].as_array_mut().unwrap();
    bones.push(json!({"name": "Pin", "parent": "mixamorig:Spine2", "position": [0., 0., 120.]}));
    let mut bodies = vec![json!({"bone": "Pin", "dynamic": false})];
    let mut joints = vec![];
    let cell = |r: usize, c: usize| format!("S{r}_{c}");
    for r in 0..4 {
        for c in 0..4 {
            bones.push(json!({"name": cell(r, c), "parent": "mixamorig:Spine2", "position": [c as f64, 5., 118. - 2. * r as f64]}));
            bodies.push(json!({"bone": cell(r, c), "dynamic": true}));
            if c < 3 { joints.push(json!([cell(r, c), cell(r, c + 1)])); }
            if r < 3 { joints.push(json!([cell(r, c), cell(r + 1, c)])); }
        }
        joints.push(json!(["Pin", cell(0, r)]));
    }
    data["sheet_graph"] = json!({"bodies": bodies, "joints": joints});
    data
}

#[test]
fn sheets_are_planned_at_inspection_and_repeated_at_conversion_only_when_switched_on() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project"); fs::create_dir(&root).unwrap();
    let source = root.join("input.gltf"); fs::write(&source, b"{}").unwrap();
    let compiled = root.join("hero.vmdl_c"); fs::write(&compiled, b"original compiled fixture").unwrap();
    let executable = root.join("blender.exe"); fs::write(&executable, b"fixture").unwrap();
    let data = fixture();
    let tool = Arc::new(FixtureTool { data: data.clone(), calls: Mutex::new(vec![]) });
    let svc = PreparationService::new(root.clone(), BlenderBridge { executable, executor: tool.clone() });
    let mut project = Project::default();
    project.original_model = "models/test/hero.vmdl_c".into();
    project.model_input_mode = ModelInputMode::RiggedHumanoid;
    let skeleton = || serde_json::from_value(data["skeleton"].clone()).unwrap();
    let run = |label: &str| {
        tool.calls.lock().unwrap().clear();
        let analysis = svc.inspect(&project, source.to_str().unwrap(), [0.; 3], &compiled, skeleton()).unwrap();
        let options: PreparationOptions = serde_json::from_value(json!({"reviewed": true,
            "source_roles": analysis.suggestions.source.as_ref().unwrap().roles,
            "target_roles": analysis.suggestions.target.roles, "mapping": analysis.suggestions.mapping})).unwrap();
        svc.prepare(&project, &analysis, options, false, &compiled).unwrap_or_else(|e| panic!("{label}: {e}"));
        let saved = fs::read_to_string(std::path::Path::new(&analysis.root).join("analysis.json")).unwrap();
        (analysis, tool.calls.lock().unwrap().clone(), saved)
    };

    // Switched off (this version): no job asks for the graph or carries a plan.
    assert!(!sheets::automatic());
    let (analysis, calls, saved) = run("off");
    assert!(analysis.sheet_generation.is_none());
    assert_eq!(calls.iter().filter(|j| j["operation"] == "inspect").count(), 1);
    for job in &calls {
        assert!(job.get("sheet_graph").is_none() && job.get("sheets").is_none(), "{job}");
    }
    assert!(!saved.contains("\"sheet_") && !saved.contains("\"sheets\""), "the saved analysis has no sheet field");

    // Switched on: the first pass asks for the graph, a second re-hangs the
    // grid, conversion repeats the plan; the graph itself is never saved.
    sheets::open_for_test(Some(true));
    let (analysis, calls, saved) = run("on");
    sheets::open_for_test(None);
    let plan = analysis.sheet_generation.clone().expect("a sheet plan");
    assert_eq!(plan.sheets.len(), 1);
    assert_eq!(plan.sheets[0].bones.len(), 16);
    assert_eq!(plan.sheets[0].parents["S1_2"], "S0_2");
    let inspections: Vec<&Value> = calls.iter().filter(|j| j["operation"] == "inspect").collect();
    assert_eq!(inspections.len(), 2);
    assert_eq!(inspections[0]["sheet_graph"], true);
    assert!(inspections[0].get("sheets").is_none());
    assert!(inspections[1].get("sheet_graph").is_none());
    assert_eq!(inspections[1]["sheets"], serde_json::to_value(&plan).unwrap());
    let prepare = calls.iter().find(|j| j["operation"] == "prepare").unwrap();
    assert_eq!(prepare["sheets"], serde_json::to_value(&plan).unwrap());
    assert!(!saved.contains("\"sheet_graph\""));
    assert!(saved.contains("\"sheet_generation\""));
}
