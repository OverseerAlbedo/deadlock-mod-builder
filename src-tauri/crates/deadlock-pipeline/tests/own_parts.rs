//! Your model's separate parts through Analyze and the build's preparation: a part
//! switched off leaves the model the build compiles, with the material only it used,
//! and a saved switch for a part the model no longer has is noted and dropped.
#![cfg(all(target_arch = "x86_64", any(target_os = "linux", target_os = "windows")))]
use deadlock_core::{
    process::{Runner, RunnerOptions},
    CancellationToken, TimingRecorder,
};
use deadlock_pipeline::inspect::ModelPipeline;
use deadlock_project::{MeshMapping, Project, Settings};
use deadlock_resource::container;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const MODEL: &str = "models/test/model.vmdl";
const CLOTH: &str = "models/test/cloth.vmat";
const HAT: &str = "models/test/hat.vmat";

fn fixture(name: &str) -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/model-compile").join(name)).unwrap()
}
fn write(path: &Path, bytes: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}
fn empty_resource() -> Vec<u8> {
    let mut b = Vec::new();
    for v in [36u32] { b.extend(v.to_le_bytes()); }
    b.extend(12u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(8u32.to_le_bytes());
    b.extend(1u32.to_le_bytes());
    b.extend(b"RERL");
    for v in [8u32, 8, 8, 0] { b.extend(v.to_le_bytes()); }
    b
}
fn original_archive(root: &Path, original: &[u8]) -> PathBuf {
    let source = root.join("game-fixture");
    write(&source.join(format!("{MODEL}_c")), original);
    let mut names = vec![format!("{MODEL}_c")];
    for r in deadlock_vpk::resource_references(original).unwrap() {
        let name = format!("{r}_c");
        write(&source.join(&name), empty_resource());
        names.push(name);
    }
    let archive = root.join("original_dir.vpk");
    deadlock_vpk::write_vpk(&source, &names, &archive, None, 2, &mut || Ok(())).unwrap();
    archive
}

/// A strip of `quads` quads along x from `at`: corners (x, 0) and (x, 1); each face has
/// corners of its own (`corners` counts them).
fn strip(name_material: &str, at: f64, quads: usize, faces: &mut Vec<serde_json::Value>, positions: &mut Vec<[f64; 3]>, corners: &mut usize) {
    let base = positions.len();
    for i in 0..=quads {
        positions.push([at + i as f64, 0., 0.]);
        positions.push([at + i as f64, 1., 0.]);
    }
    for i in 0..quads {
        let (a, b, c, d) = (base + 2 * i, base + 2 * i + 1, base + 2 * i + 2, base + 2 * i + 3);
        for tri in [[a, c, b], [b, c, d]] {
            let own = [*corners, *corners + 1, *corners + 2];
            *corners += 3;
            faces.push(serde_json::json!({"vertices": tri, "corners": own, "material": name_material}));
        }
    }
}

/// The hero fixture's two nodes; the user's `body` mesh is a body strip (80 triangles)
/// and, apart from it, a hat of its own material (40 triangles).
fn setup(root: &Path) -> (Settings, Project) {
    let mut s = Settings::default();
    s.workspace = root.join("workspace").display().to_string();
    s.deadlock = root.join("deadlock").display().to_string();
    let original = fixture("model.vmdl_c");
    let archive = original_archive(root, &original);
    let current = Path::new(&s.deadlock).join("game/citadel/pak01_dir.vpk");
    write(&current, fs::read(archive).unwrap());
    s.pak = current.display().to_string();
    let mut p = Project::default();
    p.original_model = format!("{MODEL}_c");
    p.imported_source = root.join("source").display().to_string();
    p.generate_materials = false;
    p.meshes = BTreeMap::from([("body".into(), MeshMapping::One("body".into())), ("cape".into(), MeshMapping::One("cape".into()))]);
    write(&Path::new(&p.imported_source).join(MODEL), fixture("model.vmdl"));
    for material in [CLOTH, HAT] {
        write(&Path::new(&p.imported_source).join(material), b"Layer0\n{\n shader \"citadel_character.vfx\"\n}\n");
    }
    let block = container::read_blocks(&original, "DATA").unwrap().remove(0);
    let skeleton = deadlock_skeleton::Skeleton::from_value(block.root.get("m_modelSkeleton").unwrap()).unwrap();
    let mesh = |name: &str, hat: bool| {
        let (mut faces, mut positions, mut corners) = (vec![], vec![], 0);
        strip(CLOTH, 0., 40, &mut faces, &mut positions, &mut corners);
        if hat { strip(HAT, 100., 20, &mut faces, &mut positions, &mut corners); }
        let n = positions.len();
        serde_json::json!({"name": name, "positions": positions, "normals": vec![[0., 0., 1.]; corners], "uvs": [vec![[0., 0.]; corners]], "colors": [],
            "weights": vec![serde_json::json!([["root", 1.]]); n], "faces": faces})
    };
    let report: deadlock_skeleton::export::PreparedReport = serde_json::from_value(serde_json::json!({"meshes": [mesh("body", true), mesh("cape", false)]})).unwrap();
    p.dmx = root.join("replacement.dmx").display().to_string();
    deadlock_skeleton::export::export_dmx(&report, &skeleton, Path::new(&p.dmx)).unwrap();
    (s, p)
}

/// The materials the report names for one of the user's meshes.
fn materials_of<'a>(report: &'a deadlock_pipeline::inspect::InspectionReport, mesh: &str) -> &'a [String] {
    &report.dmx.meshes.iter().find(|m| m.name == mesh).unwrap().materials
}

/// The triangles of the file the build compiles for a node (its one mesh).
fn triangles_of(path: &Path) -> u64 {
    let dmx = deadlock_dmx::Dmx::load(path).unwrap();
    dmx.geometry_counts_with_cancel(&CancellationToken::new()).unwrap().meshes.iter().map(|m| m.triangles).sum()
}

#[test]
fn a_part_switched_off_leaves_the_model_the_build_compiles_with_the_material_only_it_used() {
    let temp = tempfile::tempdir().unwrap();
    let (s, mut p) = setup(temp.path());
    let token = CancellationToken::new();
    let clock = TimingRecorder::new("own-parts");
    let runner = Runner::new(temp.path().join("logs"), token.clone(), RunnerOptions::default()).unwrap();
    let reader = PathBuf::from("__no_reader__");
    let pipe = ModelPipeline { settings: &s, runner: &runner, cancel: &token, clock: &clock, log: &|_| {}, reader_root: &reader };

    // Every part kept: the hat is listed (the body gets no row) and is built.
    let report = pipe.inspect(&mut p).unwrap();
    let rows = &report.own_parts["body"];
    assert_eq!(rows.iter().map(|r| (r.id.as_str(), r.faces)).collect::<Vec<_>>(), [("hat", 40)]);
    assert!(report.materials.contains_key(HAT), "{:?}", report.materials.keys());
    assert_eq!(report.geometry.meshes.iter().find(|m| m.name == "body").unwrap().triangles, 120);
    assert_eq!(materials_of(&report, "body"), [CLOTH, HAT]);
    assert_eq!(materials_of(&report, "cape"), [CLOTH], "a mesh names its own materials only");
    let original = fs::read(&p.dmx).unwrap();
    p.materials = report.materials.clone();

    // The hat switched off: Analyze reads the model without it.
    p.own_parts = BTreeMap::from([("body".into(), BTreeMap::from([("hat".into(), false)]))]);
    let report = pipe.inspect(&mut p).unwrap();
    assert_eq!(report.own_parts["body"].len(), 1, "the rows are found on the whole model");
    assert_eq!(materials_of(&report, "body"), [CLOTH], "a part switched off is not drawn");
    assert!(!report.materials.contains_key(HAT), "{:?}", report.materials.keys());
    assert_eq!(report.geometry.meshes.iter().find(|m| m.name == "body").unwrap().triangles, 80);
    assert_eq!(report.source_sha256, deadlock_core::safety::digest(Path::new(&p.dmx)).unwrap(), "the prepared file is the source");
    let prepared = pipe.prepare(&mut p, &report, true).unwrap();
    let written = prepared.content.join(&prepared.mesh_sources["body"]);
    assert_eq!(triangles_of(&written), 80);
    assert_eq!(triangles_of(&prepared.content.join(&prepared.mesh_sources["cape"])), 80);
    assert_eq!(fs::read(&p.dmx).unwrap(), original, "the prepared file is never changed");
    // The hat's material choice stays for when it is switched on again; the switch stays.
    assert!(p.materials.contains_key(HAT));
    assert_eq!(p.own_parts["body"]["hat"], false);

    // A switch for a part the model no longer has: noted, then dropped by the build.
    p.own_parts = BTreeMap::from([("body".into(), BTreeMap::from([("cape+cape_trim".into(), false)]))]);
    let report = pipe.inspect(&mut p).unwrap();
    assert!(report.warnings.iter().any(|w| w.starts_with(deadlock_pipeline::own_parts::UNKNOWN_PARTS) && w.contains("body: cape+cape_trim")), "{:?}", report.warnings);
    assert_eq!(report.geometry.meshes.iter().find(|m| m.name == "body").unwrap().triangles, 120);
    pipe.prepare(&mut p, &report, true).unwrap();
    assert!(p.own_parts.is_empty());
}

#[test]
fn a_picture_only_a_switched_off_part_used_is_no_changed_input_for_analyze() {
    let temp = tempfile::tempdir().unwrap();
    let (s, mut p) = setup(temp.path());
    let token = CancellationToken::new();
    let clock = TimingRecorder::new("own-parts-pictures");
    let runner = Runner::new(temp.path().join("logs"), token.clone(), RunnerOptions::default()).unwrap();
    let reader = PathBuf::from("__no_reader__");
    let pipe = ModelPipeline { settings: &s, runner: &runner, cancel: &token, clock: &clock, log: &|_| {}, reader_root: &reader };
    let report = pipe.inspect(&mut p).unwrap();
    p.materials = report.materials.clone();
    // The hat's material has a colour picture of its own.
    let picture = temp.path().join("pictures/hat_color.png");
    write(&picture, b"hat picture");
    p.materials.get_mut(HAT).unwrap().textures = Some(BTreeMap::from([("color".to_owned(), picture.display().to_string())]));
    pipe.inspect(&mut p).unwrap();
    // The hat switched off: its picture is read no more, and Analyze does not take it for a changed input.
    p.own_parts = BTreeMap::from([("body".into(), BTreeMap::from([("hat".into(), false)]))]);
    let report = pipe.inspect(&mut p).unwrap();
    assert!(!report.materials.contains_key(HAT));
}
