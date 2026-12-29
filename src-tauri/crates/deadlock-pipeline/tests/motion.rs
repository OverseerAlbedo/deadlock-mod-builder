//! Real bundled reader integration on typed synthetic resources and the accepted
//! native cloth reference. These tests do not run Valve's compiler or a game.
#![cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "windows")
))]
use deadlock_core::{
    process::{CommandSpec, ProcessResult, Runner, RunnerOptions, ToolExecutor},
    safety, CancellationToken, CoreError, Result, TimingRecorder,
};
use deadlock_pipeline::motion::{selection, MotionService, Restoration, ValidatedMotion};
use deadlock_project::{Customization, Project};
use deadlock_resource::{binary, cloth, container, Kind};
use deadlock_skeleton::extensions::SourceBinding;
mod common;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
};
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}
fn fixture(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../deadlock-cloth/tests/fixtures")
            .join(name),
    )
    .unwrap()
}
fn reader() -> PathBuf {
    root().join("resources/native/cloth-reader")
}
fn project(temp: &Path, reference: &Path) -> Project {
    let dmx = temp.join("replacement.dmx");
    fs::write(
        &dmx,
        b"motion boundary source identity only; no compiler exercised",
    )
    .unwrap();
    let mut p = Project::default();
    p.dmx = dmx.display().to_string();
    p.original_model = "models/heroes/test/test.vmdl_c".into();
    p.customization=serde_json::from_value::<Customization>(serde_json::json!({"enabled":true,"physics":{"enabled":true,"source":reference.display().to_string(),"hero_path":p.original_model}})).unwrap();
    p
}
// Fault injection is confined to this test's temporary raw-log files. Production
// Runner deliberately seals completed logs read-only.
fn corrupt_test_log(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(0o600);
    }
    #[cfg(windows)]
    permissions.set_readonly(false);
    fs::set_permissions(path, permissions)?;
    fs::write(path, bytes)
}
struct ObservedRunner {
    inner: Runner,
    calls: AtomicUsize,
    corrupt: bool,
    mutate: Option<PathBuf>,
    outputs: Mutex<Vec<PathBuf>>,
}
impl ObservedRunner {
    fn new(path: &Path, cancel: CancellationToken) -> Self {
        Self {
            inner: Runner::new(path, cancel, RunnerOptions::default()).unwrap(),
            calls: AtomicUsize::new(0),
            corrupt: false,
            mutate: None,
            outputs: Mutex::new(vec![]),
        }
    }
}
impl ToolExecutor for ObservedRunner {
    fn run(&self, spec: &CommandSpec) -> Result<ProcessResult> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let mut result = self.inner.run(spec)?;
        self.outputs
            .lock()
            .unwrap()
            .push(result.stdout_path.clone());
        if self.corrupt {
            let text = result.read_stdout_utf8(512 * 1024 * 1024)?;
            let corrupt = text.replace("0.123456789", "0.123456788");
            corrupt_test_log(&result.stdout_path, corrupt.as_bytes())
                .map_err(|e| CoreError::io("Inject reader fixture fault", e))?;
            result.stdout_bytes = corrupt.len() as u64;
        }
        if let Some(path) = &self.mutate {
            fs::write(path, b"simulated external writer")
                .map_err(|e| CoreError::io("Inject concurrent compiler-output change", e))?;
        }
        Ok(result)
    }
    fn quiescent(&self) -> Result<Box<dyn Send>> {
        self.inner.quiescent().map(|v| Box::new(v) as Box<dyn Send>)
    }
}
#[test]
fn accepted_native_transfer_matches_python_and_actual_reader_cache_rechecks_raw_evidence() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path().join("motion");
    let token = CancellationToken::new();
    let clock = TimingRecorder::new("native-cloth-boundary");
    let runner = ObservedRunner::new(&temp.path().join("logs"), token.clone());
    let reader = reader();
    let service = MotionService {
        directory: &directory,
        reader_root: &reader,
        runner: &runner,
        cancel: &token,
        clock: &clock,
        log: &|_| {},
    };
    // The compiled Vindicta references are private assets; the test skips with a note without them.
    let (Some(original_path), Some(reference_path)) = (
        common::private_path("physics-references/Vindicta-R12/cloth_supported_hair.vmdl_c"),
        common::private_path("physics-references/Vindicta-R12-Balanced/cloth_supported_hair_balanced.vmdl_c"),
    ) else { return };
    let original = fs::read(&original_path).unwrap();
    let reference = fs::read(&reference_path).unwrap();
    assert_eq!(
        safety::digest(&reference_path).unwrap(),
        cloth::BALANCED_REFERENCE_SHA256
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&fixture("native-transfer.json")).unwrap();
    let layout = container::layout(&reference).unwrap();
    let read = |name| {
        binary::decode(
            container::payload(&reference, container::unique(&layout.blocks, name).unwrap())
                .unwrap(),
        )
        .unwrap()
    };
    let mut data = read("DATA");
    let mut physics = read("PHYS");
    physics.root.get_mut("m_pFeModel").unwrap().kind = Kind::Null;
    let flags = data
        .root
        .get_mut("m_modelSkeleton")
        .unwrap()
        .get_mut("m_nFlag")
        .unwrap();
    if let Kind::Array(flags) = &mut flags.kind {
        for flag in flags {
            flag.kind = Kind::I64((flag.integer().unwrap() & !0x400008) as i64);
        }
    } else {
        panic!("flags");
    }
    let candidate = container::rebuild(
        &reference,
        &BTreeMap::from([
            (
                "DATA".into(),
                binary::encode(&data.root, data.format_guid).unwrap(),
            ),
            (
                "PHYS".into(),
                binary::encode(&physics.root, physics.format_guid).unwrap(),
            ),
        ]),
    )
    .unwrap();
    let output = temp.path().join("compiled.vmdl_c");
    fs::write(&output, &candidate).unwrap();
    assert_eq!(
        safety::digest(&output).unwrap(),
        manifest["candidate_sha256"].as_str().unwrap()
    );
    let project = project(temp.path(), &reference_path);
    let contract = service
        .inspect_tested(&project, &original, None)
        .unwrap()
        .unwrap();
    assert_eq!(contract.independent_reference.blocks.len(), 2);
    assert!(!contract.independent_reference.numeric_tolerance_applied);
    let (receipt, audit) = service
        .restore(&project, &original, &output, Some(&contract), None)
        .unwrap();
    let Restoration::Tested {
        receipt,
        native_model_backup,
    } = receipt
    else {
        panic!("mode")
    };
    assert_eq!(fs::read(native_model_backup).unwrap(), candidate);
    assert!(receipt.audit.motion.passed);
    assert_eq!(
        safety::digest(&output).unwrap(),
        manifest["output_sha256"].as_str().unwrap()
    );
    let ValidatedMotion::Tested { audit, independent } = audit else {
        panic!("mode")
    };
    assert!(audit.all_tested_solver_fields_preserved);
    assert!(independent
        .blocks
        .values()
        .all(|v| v.values_checked > 1000 && !v.numeric_tolerance_applied));
    let before = runner.calls.load(Ordering::SeqCst);
    let built = fs::read(&output).unwrap();
    service.independent(&built).unwrap();
    assert_eq!(runner.calls.load(Ordering::SeqCst), before);
    assert!(clock
        .report()
        .steps
        .iter()
        .any(|s| s.name == "Reuse full-precision audit"));
    // A lost or modified raw log invalidates the cache and executes the pinned
    // reader again; a cached success flag cannot authorize missing evidence.
    corrupt_test_log(
        &independent.processes[0].stdout_path,
        b"modified cached log",
    )
    .unwrap();
    service.independent(&built).unwrap();
    assert_eq!(runner.calls.load(Ordering::SeqCst), before + 2);
    assert_eq!(
        safety::digest(&original_path).unwrap(),
        manifest["original_sha256"].as_str().unwrap()
    );
    assert_eq!(
        safety::digest(&reference_path).unwrap(),
        cloth::BALANCED_REFERENCE_SHA256
    );
}
#[test]
fn rejected_independent_numeric_output_keeps_compiler_bytes_and_failure_logs() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path().join("motion");
    let reader = reader();
    let token = CancellationToken::new();
    let clock = TimingRecorder::new("reader-failure");
    let mut runner = ObservedRunner::new(&temp.path().join("logs"), token.clone());
    runner.corrupt = true;
    let service = MotionService {
        directory: &directory,
        reader_root: &reader,
        runner: &runner,
        cancel: &token,
        clock: &clock,
        log: &|_| {},
    };
    let original = fixture("tested-original.vmdl_c");
    let reference = temp.path().join("reference.vmdl_c");
    fs::write(&reference, fixture("tested-reference.vmdl_c")).unwrap();
    let project = project(temp.path(), &reference);
    let mut source: SourceBinding = serde_json::from_slice(&fixture("tested-source.json")).unwrap();
    source.source_sha256 = safety::digest(Path::new(&project.dmx)).unwrap();
    // Establish the contract through the actual uncompromised reader first.
    let clean = ObservedRunner::new(&temp.path().join("clean-logs"), token.clone());
    let clean_dir = temp.path().join("clean-motion");
    let clean_service = MotionService {
        directory: &clean_dir,
        reader_root: &reader,
        runner: &clean,
        cancel: &token,
        clock: &clock,
        log: &|_| {},
    };
    let contract = clean_service
        .inspect_tested(&project, &original, Some(&source))
        .unwrap()
        .unwrap();
    let candidate = fixture("tested-candidate.vmdl_c");
    let output = temp.path().join("compiled.vmdl_c");
    fs::write(&output, &candidate).unwrap();
    let error = service
        .restore(&project, &original, &output, Some(&contract), Some(&source))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("round-trip")
            || error.contains("precision")
            || error.contains("mismatch")
            || error.contains("no tolerance"),
        "{error}"
    );
    assert_eq!(fs::read(&output).unwrap(), candidate);
    assert!(fs::read_dir(&directory).unwrap().any(|e| e
        .unwrap()
        .path()
        .to_string_lossy()
        .ends_with("failure.json")));
    assert!(runner
        .outputs
        .lock()
        .unwrap()
        .iter()
        .any(|p| fs::read_to_string(p).unwrap().contains("0.123456788")));
    assert_eq!(
        fs::read_dir(directory.join("native-model"))
            .unwrap()
            .count(),
        1
    );
}
#[test]
fn changed_output_and_cancelled_work_never_commit_a_cloth_replacement() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path().join("motion");
    let reader = reader();
    let token = CancellationToken::new();
    let clock = TimingRecorder::new("motion-race");
    let output = temp.path().join("compiled.vmdl_c");
    let mut runner = ObservedRunner::new(&temp.path().join("logs"), token.clone());
    runner.mutate = Some(output.clone());
    let service = MotionService {
        directory: &directory,
        reader_root: &reader,
        runner: &runner,
        cancel: &token,
        clock: &clock,
        log: &|_| {},
    };
    let original = fixture("simple-original.vmdl_c");
    let candidate = fixture("simple-candidate.vmdl_c");
    fs::write(&output, &candidate).unwrap();
    let project = Project::default();
    let error = service
        .restore(&project, &original, &output, None, None)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("changed during motion validation"),
        "{error}"
    );
    assert_eq!(fs::read(&output).unwrap(), b"simulated external writer");
    fs::write(&output, &candidate).unwrap();
    token.cancel();
    assert!(matches!(
        service.restore(&project, &original, &output, None, None),
        Err(CoreError::Cancelled)
    ));
    assert_eq!(fs::read(&output).unwrap(), candidate);
}
#[test]
fn selection_requires_matching_hero_and_replacement_model() {
    let temp = tempfile::tempdir().unwrap();
    let reference = temp.path().join("reference.vmdl_c");
    fs::write(&reference, fixture("tested-reference.vmdl_c")).unwrap();
    let mut project = project(temp.path(), &reference);
    assert_eq!(
        selection(&project).unwrap().unwrap(),
        reference.canonicalize().unwrap()
    );
    fs::remove_file(&reference).unwrap();
    let error = selection(&project).unwrap_err().to_string();
    assert!(error.contains(&format!("The tested cloth model cannot be opened: {}: ", reference.display())) && error.ends_with("(os error 2)"), "{error}");
    project.original_model = "models/other.vmdl_c".into();
    assert!(selection(&project).is_err());
    project.customization.enabled = Some(false);
    assert!(selection(&project).unwrap().is_none());
}
/// Current game models through the whole independent check (bundled reader plus
/// typed comparison). Game models are Valve's and never fixtures: set
/// DMB_GAME_MODELS to a folder of extracted hero .vmdl_c files to run it. Since
/// the October 16, 2026 game update their PHYS and DATA hold KV3 types 26/27
/// (UINT32_ZERO/ONE), which reader 1.0.1 (ValveResourceFormat 20.0) rejected
/// whenever a build kept the hero's own cloth (issue #3, Silver).
#[test]
fn current_game_models_pass_the_independent_reader() {
    let Some(folder) = std::env::var_os("DMB_GAME_MODELS") else { return };
    let models: Vec<PathBuf> = fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "vmdl_c"))
        .collect();
    assert!(!models.is_empty(), "no .vmdl_c in DMB_GAME_MODELS");
    for model in models {
        let temp = tempfile::tempdir().unwrap();
        let token = CancellationToken::new();
        let clock = TimingRecorder::new("game-model-reader");
        let runner = ObservedRunner::new(&temp.path().join("logs"), token.clone());
        let reader = reader();
        let directory = temp.path().join("motion");
        let service = MotionService { directory: &directory, reader_root: &reader, runner: &runner, cancel: &token, clock: &clock, log: &|_| {} };
        let audit = service.independent(&fs::read(&model).unwrap());
        assert!(audit.is_ok(), "{}: {:?}", model.display(), audit.err());
        assert_eq!(runner.calls.load(Ordering::SeqCst), 2, "{}", model.display());
    }
}
/// A build manifest keeps the generated motion audit, whose mesh remap records
/// hold 128-bit whole numbers, inside the `mode`-tagged motion records. A tagged
/// record is read through a buffer, so every such number must read back from
/// there: installing a package built earlier reads the manifest again.
#[test]
fn generated_motion_audit_with_meshes_reads_back_from_the_manifest() {
    let secondary = |name: &str| fixture(&format!("secondary/{name}"));
    let source: SourceBinding = serde_json::from_slice(&secondary("source.json")).unwrap();
    let selected: std::collections::BTreeSet<String> = serde_json::from_slice(&secondary("groups.json")).unwrap();
    let (_, mut audit) =
        deadlock_cloth::generated::apply(&secondary("original.vmdl_c"), &secondary("native.vmdl_c"), &source, &selected, &selected).unwrap();
    let evidence = &mut audit.capacity.mesh_remapping.evidence;
    assert!(!evidence.meshes.is_empty(), "the audit lists meshes");
    assert!(evidence.maximum_stored_start.is_some());
    // A mismatch record too, so all three 128-bit fields are written.
    evidence.meshes[0].mismatch_examples.push(deadlock_cloth::capacity::Mismatch {
        mesh_bone_index: 0,
        expected_name: "bone_a".into(),
        stored_model_index: Some(7),
        actual_name: Some("bone_b".into()),
    });
    let independent = deadlock_pipeline::motion::IndependentAudit {
        schema: 1,
        resource_sha256: audit.resource_sha256.clone(),
        reader: deadlock_tools::cloth_reader::ReaderIdentity {
            executable: "reader.exe".into(),
            version: "1".into(),
            format: "f".into(),
            platform: "windows-x64".into(),
            manifest_sha256: "m".into(),
            executable_sha256: "e".into(),
        },
        blocks: BTreeMap::new(),
        processes: Vec::new(),
        stdout_sha256: BTreeMap::new(),
        numeric_tolerance_applied: false,
        in_game_motion_tested: false,
    };
    let motion = ValidatedMotion::Generated { audit: audit.clone(), independent };
    let restoration = Restoration::Generated { audit, native_model_backup: "backup.vmdl_c".into() };
    // What is written: plain JSON whole numbers, as earlier versions wrote them.
    let written = serde_json::to_string(&motion).unwrap();
    let value: serde_json::Value = serde_json::from_str(&written).unwrap();
    let evidence = &value["audit"]["capacity"]["mesh_remapping"]["evidence"];
    assert!(evidence["maximum_stored_start"].is_i64());
    assert!(evidence["meshes"][0]["stored_start"].is_i64());
    assert_eq!(evidence["meshes"][0]["mismatch_examples"][0]["stored_model_index"], 7);
    // Read back, as the manifest's optional fields.
    let read: Option<ValidatedMotion> = serde_json::from_str(&written).unwrap();
    let ValidatedMotion::Generated { audit, .. } = read.unwrap() else { panic!("generated") };
    let back = &audit.capacity.mesh_remapping.evidence;
    assert_eq!(back.meshes[0].mismatch_examples[0].stored_model_index, Some(7));
    assert_eq!(back.maximum_stored_start, motion_evidence(&value).0);
    assert_eq!(back.meshes[0].stored_start, motion_evidence(&value).1);
    let read: Option<Restoration> = serde_json::from_str(&serde_json::to_string(&restoration).unwrap()).unwrap();
    assert!(matches!(read, Some(Restoration::Generated { .. })));
}
fn motion_evidence(value: &serde_json::Value) -> (Option<i128>, i128) {
    let evidence = &value["audit"]["capacity"]["mesh_remapping"]["evidence"];
    (evidence["maximum_stored_start"].as_i64().map(i128::from), evidence["meshes"][0]["stored_start"].as_i64().unwrap().into())
}
/// A mesh remap record without a mismatch number and without a largest start
/// reads through a tagged record, and with them through a flattened one.
#[test]
fn mesh_remap_record_reads_through_a_tagged_or_flattened_record() {
    #[derive(serde::Deserialize)]
    #[serde(tag = "mode")]
    enum Tagged {
        Generated { evidence: deadlock_cloth::capacity::RemapEvidence },
    }
    let raw = r#"{"mode":"Generated","evidence":{"compiler_arrays_modified":false,"start_offset_storage":"uint16","maximum_representable_start":65535,"aggregate_table_length_alone_is_not_a_failure":true,"padding_length_assumed":false,"model_bone_count":3,"aggregate_remapping_entries":2,"mesh_count":1,"maximum_stored_start":null,"slice_boundaries_valid":true,"out_of_range_remap_index_count":0,"misbound_mesh_count":0,"meshes_with_uint16_wrap_evidence":0,"meshes":[{"name":null,"mesh_index":0,"stored_start":0,"mesh_bone_count":2,"stored_slice_long_enough":true,"identity_mismatch_count":1,"mismatch_examples":[{"mesh_bone_index":1,"expected_name":"a","stored_model_index":null,"actual_name":null}],"matching_larger_offsets_modulo_uint16":[]}]}}"#;
    let Tagged::Generated { evidence } = serde_json::from_str(raw).unwrap();
    assert_eq!(evidence.maximum_stored_start, None);
    assert_eq!(evidence.meshes[0].stored_start, 0);
    assert_eq!(evidence.meshes[0].mismatch_examples[0].stored_model_index, None);
    // A flattened record (the tested contract's selection flattens the record that holds it) reads the same way.
    #[derive(serde::Deserialize)]
    struct Inner {
        evidence: deadlock_cloth::capacity::RemapEvidence,
    }
    #[derive(serde::Deserialize)]
    struct Flat {
        #[serde(flatten)]
        inner: Inner,
    }
    let flat: Flat = serde_json::from_str(&raw.replace(r#""mode":"Generated","#, "").replace(r#""maximum_stored_start":null"#, r#""maximum_stored_start":40"#)).unwrap();
    assert_eq!(flat.inner.evidence.maximum_stored_start, Some(40));
    assert_eq!(flat.inner.evidence.meshes[0].stored_start, 0);
}
