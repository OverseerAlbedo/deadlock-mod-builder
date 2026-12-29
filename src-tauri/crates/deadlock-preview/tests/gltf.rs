#[path = "../../deadlock-preparation/tests/staged_imports/mod.rs"]
mod staged_imports;
use deadlock_core::process::{CommandSpec, ProcessResult, ToolExecutor};
use deadlock_core::{CancellationToken, CoreError, TimingRecorder};
use deadlock_preview::gltf::{load_packet, load_source_packet};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gltf")
}
fn packet(path: &Path) -> Vec<u8> {
    load_packet(
        path,
        &CancellationToken::default(),
        &TimingRecorder::new("preview"),
    )
    .unwrap()
}
fn parts(bytes: &[u8]) -> (Value, &[u8]) {
    assert_eq!(&bytes[..4], b"DMBG");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 1);
    let n = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let meta = serde_json::from_slice(&bytes[16..16 + n]).unwrap();
    (meta, &bytes[16 + ((n + 3) & !3)..])
}
fn glb_json(raw: &[u8]) -> Value {
    assert_eq!(&raw[..4], b"glTF");
    assert_eq!(
        raw.len(),
        u32::from_le_bytes(raw[8..12].try_into().unwrap()) as usize
    );
    let len = u32::from_le_bytes(raw[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&raw[20..20 + len]).unwrap()
}
fn original() -> Value {
    serde_json::from_slice(&fs::read(root().join("basic.gltf")).unwrap()).unwrap()
}
fn rejects(value: &Value) -> String {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("bad.gltf");
    fs::write(&path, serde_json::to_vec(value).unwrap()).unwrap();
    load_packet(
        &path,
        &CancellationToken::default(),
        &TimingRecorder::new("invalid"),
    )
    .unwrap_err()
    .to_string()
}
#[test]
fn python_oracle_catalogs_and_embedded_reparse() {
    let expected: Value =
        serde_json::from_slice(&fs::read(root().join("oracle.json")).unwrap()).unwrap();
    for (name, want) in expected.as_object().unwrap() {
        let source = root().join(name);
        let before = fs::read(&source).unwrap();
        let bytes = packet(&source);
        let (meta, glb) = parts(&bytes);
        assert_eq!(meta["source_sha256"], want["sha256"], "{name}");
        for key in [
            "mesh_count",
            "vertex_count",
            "triangle_count",
            "bone_count",
            "animations",
        ] {
            assert_eq!(meta[key], want[key], "{name}:{key}");
        }
        assert_eq!(before, fs::read(&source).unwrap());
        let temp = tempfile::tempdir().unwrap();
        let copy = temp.path().join("embedded.glb");
        fs::write(&copy, glb).unwrap();
        let reparsed = packet(&copy);
        let (meta2, _) = parts(&reparsed);
        assert_eq!(meta2["animations"], meta["animations"]);
        assert_eq!(meta2["vertex_count"], meta["vertex_count"]);
        let doc = glb_json(glb);
        assert_eq!(doc["buffers"].as_array().unwrap().len(), 1);
        assert!(doc["buffers"][0].get("uri").is_none());
    }
}
#[test]
fn external_images_buffers_are_hashed_embedded_and_change_identity() {
    let temp = tempfile::tempdir().unwrap();
    for name in ["external.gltf", "mesh.bin", "cloth.png"] {
        fs::copy(root().join(name), temp.path().join(name)).unwrap();
    }
    let a = packet(&temp.path().join("external.gltf"));
    let (meta, glb) = parts(&a);
    assert_eq!(meta["dependencies"].as_object().unwrap().len(), 3);
    let doc = glb_json(glb);
    assert!(doc["images"][0].get("uri").is_none());
    assert_eq!(doc["images"][0]["mimeType"], "image/png");
    // Dependencies are keyed by the canonical path (\\?\C:\... on Windows).
    let key = temp
        .path()
        .join("cloth.png")
        .canonicalize()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let before = meta["dependencies"][&key].clone();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 0, 0, 255]))
        .save(temp.path().join("cloth.png"))
        .unwrap();
    let b = packet(&temp.path().join("external.gltf"));
    assert_ne!(parts(&b).0["dependencies"][key], before);
}
/// A staged glTF whose image was copied beside it under a short name (its
/// workspace path would have been too long for Blender): the staging manifest
/// names the copy, and the source preview of the staged model reads it.
#[test]
fn a_staged_image_under_a_short_name_is_read_through_the_staging_manifest() {
    let temp = tempfile::tempdir().unwrap();
    let mut doc: Value = serde_json::from_slice(&fs::read(root().join("external.gltf")).unwrap()).unwrap();
    doc["images"][0]["uri"] = json!("./Long%20Folder/cloth.png");
    fs::write(temp.path().join("external.gltf"), serde_json::to_vec(&doc).unwrap()).unwrap();
    fs::copy(root().join("mesh.bin"), temp.path().join("mesh.bin")).unwrap();
    fs::copy(root().join("cloth.png"), temp.path().join("0123456789abcdef.png")).unwrap();
    // Without the manifest the image is missing.
    let gltf = temp.path().join("external.gltf");
    assert!(load_packet(&gltf, &CancellationToken::default(), &TimingRecorder::new("missing")).is_err());
    let manifest = |model: &str| json!([
        {"relative": "0123456789abcdef.png", "sha256": "0", "origin": "long folder/Cloth.png"},
        {"relative": "external.gltf", "sha256": "0"},
        {"relative": "mesh.bin", "sha256": "0"},
    ]).to_string().replace("external.gltf", model);
    // A manifest of another staged model is not used.
    fs::write(temp.path().join("source-manifest.json"), manifest("other.gltf")).unwrap();
    assert!(load_packet(&gltf, &CancellationToken::default(), &TimingRecorder::new("other")).is_err());
    fs::write(temp.path().join("source-manifest.json"), manifest("external.gltf")).unwrap();
    let bytes = packet(&gltf);
    let (meta, glb) = parts(&bytes);
    let doc = glb_json(glb);
    assert_eq!(doc["images"][0]["mimeType"], "image/png");
    let copy = temp.path().join("0123456789abcdef.png").canonicalize().unwrap();
    assert!(meta["dependencies"].get(copy.to_string_lossy().as_ref()).is_some(), "{meta}");
}
/// A staged glTF that names `cloth.tga` where only `cloth.png` existed: the
/// staged copy stands in for it (another extension), and the preview reads
/// it; two copies for one path are never a guess.
#[test]
fn an_image_staged_under_another_extension_is_read_and_two_copies_are_not() {
    let temp = tempfile::tempdir().unwrap();
    let mut doc: Value = serde_json::from_slice(&fs::read(root().join("external.gltf")).unwrap()).unwrap();
    doc["images"][0]["uri"] = json!("tex/cloth.tga");
    fs::write(temp.path().join("external.gltf"), serde_json::to_vec(&doc).unwrap()).unwrap();
    fs::copy(root().join("mesh.bin"), temp.path().join("mesh.bin")).unwrap();
    fs::copy(root().join("cloth.png"), temp.path().join("cloth.png")).unwrap();
    fs::copy(root().join("cloth.png"), temp.path().join("cloth.jpg")).unwrap();
    let gltf = temp.path().join("external.gltf");
    let mut entries = vec![
        json!({"relative": "cloth.png", "sha256": "0", "origin": "tex/cloth.tga", "found": "tex/cloth.png"}),
        json!({"relative": "external.gltf", "sha256": "0"}),
        json!({"relative": "mesh.bin", "sha256": "0"}),
    ];
    fs::write(temp.path().join("source-manifest.json"), json!(entries).to_string()).unwrap();
    let bytes = packet(&gltf);
    let (meta, glb) = parts(&bytes);
    // The pixels decide the type, not the name the model asks for.
    assert_eq!(glb_json(glb)["images"][0]["mimeType"], "image/png");
    let copy = temp.path().join("cloth.png").canonicalize().unwrap();
    assert!(meta["dependencies"].get(copy.to_string_lossy().as_ref()).is_some(), "{meta}");
    entries.push(json!({"relative": "cloth.jpg", "sha256": "0", "origin": "tex/cloth.tga", "found": "tex/cloth.jpg"}));
    fs::write(temp.path().join("source-manifest.json"), json!(entries).to_string()).unwrap();
    assert!(load_packet(&gltf, &CancellationToken::default(), &TimingRecorder::new("two")).is_err());
}
#[test]
fn path_uri_and_reference_rejections() {
    for uri in [
        "https://example.org/x",
        "../x",
        "%2e%2e/x",
        "C:/x",
        "\\server\\x",
        "//server/x",
        "x?foo",
        "x#frag",
        "%00.bin",
        "%3A.bin",
        "data:;base64,!!!!",
    ] {
        let mut d = original();
        d["buffers"][0]["uri"] = json!(uri);
        assert!(!rejects(&d).is_empty(), "{uri}");
    }
    for (pointer, value) in [
        ("/nodes/0/mesh", json!(-1)),
        ("/meshes/0/primitives/0/material", json!(-1)),
        ("/animations/0/channels/0/sampler", json!(false)),
        ("/accessors/0/count", json!(99999999)),
        ("/accessors/0/byteOffset", json!(u64::MAX)),
        ("/bufferViews/0/byteLength", json!(u64::MAX)),
        ("/accessors/0/componentType", json!(5124)),
        ("/accessors/0/normalized", json!(true)),
    ] {
        let mut d = original();
        if let Some(v) = d.pointer_mut(pointer) {
            *v = value;
        } else {
            let (path, key) = pointer.rsplit_once('/').unwrap();
            d.pointer_mut(path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .insert(key.into(), value);
        }
        assert!(!rejects(&d).is_empty(), "{pointer}");
    }
}
#[test]
fn hierarchy_skin_animation_and_extension_gates() {
    let edits: Vec<Box<dyn Fn(&mut Value)>> = vec![
        Box::new(|d| d["nodes"][2]["children"] = json!([1])),
        Box::new(|d| d["nodes"][0]["children"] = json!([2])),
        Box::new(|d| d["nodes"][0]["rotation"] = json!([0, 0, 0, 0])),
        Box::new(|d| d["nodes"][0]["matrix"] = json!(vec![0; 16])),
        Box::new(|d| d["skins"][0]["joints"] = json!([1, 1])),
        Box::new(|d| d["meshes"][0]["primitives"][0]["mode"] = json!(1)),
        Box::new(|d| {
            d["meshes"][0]["primitives"][0]["attributes"]
                .as_object_mut()
                .unwrap()
                .remove("POSITION")
                .map(|_| ())
                .unwrap()
        }),
        Box::new(|d| d["meshes"][0]["primitives"][0]["attributes"]["WEIGHTS_2"] = json!(4)),
        Box::new(|d| d["meshes"][0]["weights"] = json!([0, 1])),
        Box::new(|d| d["animations"][0]["samplers"][0]["interpolation"] = json!("CATMULLROM")),
        Box::new(|d| {
            let c = d["animations"][0]["channels"][0].clone();
            d["animations"][0]["channels"]
                .as_array_mut()
                .unwrap()
                .push(c);
        }),
        Box::new(|d| d["extensionsRequired"] = json!(["KHR_draco_mesh_compression"])),
    ];
    for (edit_index, edit) in edits.iter().enumerate() {
        let mut d = original();
        edit(&mut d);
        assert!(!rejects(&d).is_empty(), "{edit_index}");
    }
}
#[test]
fn optional_extensions_stripped_and_inactive_ancestors_preserved() {
    let mut d = original();
    d["extensionsUsed"] = json!(["KHR_materials_unlit", "KHR_mesh_quantization"]);
    d["meshes"][0]["primitives"][0]["extensions"] =
        json!({"KHR_draco_mesh_compression":{"bufferView":999}});
    d["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"Ancestor","translation":[5,0,0],"children":[0]}));
    d["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"Invisible","mesh":0}));
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("optional.gltf");
    fs::write(&path, serde_json::to_vec(&d).unwrap()).unwrap();
    let p = packet(&path);
    let (meta, glb) = parts(&p);
    assert_eq!(meta["mesh_count"], 1);
    let bundled = glb_json(glb);
    assert!(bundled["meshes"][0]["primitives"][0]
        .get("extensions")
        .is_none());
    assert!(bundled["nodes"][4].get("mesh").is_none());
    assert!(bundled["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .contains(&json!(3)));
}
#[test]
fn malformed_glb_chunks_are_rejected() {
    let source = fs::read(root().join("basic.glb")).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("bad.glb");
    for mode in 0..6 {
        let mut raw = source.clone();
        match mode {
            0 => raw.truncate(15),
            1 => raw[4..8].copy_from_slice(&1u32.to_le_bytes()),
            2 => raw[8..12].copy_from_slice(&4u32.to_le_bytes()),
            3 => raw[12..16].copy_from_slice(&u32::MAX.to_le_bytes()),
            4 => raw[16..20].copy_from_slice(&0x004e4942u32.to_le_bytes()),
            _ => {
                raw.extend_from_slice(&[0; 4]);
                let len = raw.len() as u32;
                raw[8..12].copy_from_slice(&len.to_le_bytes());
            }
        }
        fs::write(&path, raw).unwrap();
        assert!(
            load_packet(
                &path,
                &CancellationToken::default(),
                &TimingRecorder::new("invalid")
            )
            .is_err(),
            "{mode}"
        );
    }
}
#[cfg(unix)]
#[test]
fn source_and_dependency_symlinks_are_rejected_before_resolution() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    symlink(root().join("basic.gltf"), temp.path().join("linked.gltf")).unwrap();
    assert!(load_packet(
        &temp.path().join("linked.gltf"),
        &CancellationToken::default(),
        &TimingRecorder::new("link")
    )
    .is_err());
    let mut d = original();
    d["buffers"][0]["uri"] = json!("linked.bin");
    symlink(root().join("mesh.bin"), temp.path().join("linked.bin")).unwrap();
    fs::write(
        temp.path().join("model.gltf"),
        serde_json::to_vec(&d).unwrap(),
    )
    .unwrap();
    assert!(load_packet(
        &temp.path().join("model.gltf"),
        &CancellationToken::default(),
        &TimingRecorder::new("link")
    )
    .is_err());
}
#[test]
fn cancellation_is_typed() {
    let token = CancellationToken::default();
    token.cancel();
    assert!(matches!(
        load_packet(
            Path::new("missing.gltf"),
            &token,
            &TimingRecorder::new("cancel")
        ),
        Err(CoreError::Cancelled)
    ));
}
struct FixtureBlender {
    calls: AtomicUsize,
    tamper: &'static str,
}
impl ToolExecutor for FixtureBlender {
    fn run(&self, spec: &CommandSpec) -> deadlock_core::Result<ProcessResult> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        for flag in [
            "--factory-startup",
            "--disable-autoexec",
            "--background",
            "--python-exit-code",
        ] {
            assert!(spec.args.iter().any(|a| a == flag));
        }
        // Every module of ours that the exporter and its helpers import is staged with them.
        let script = Path::new(spec.args.iter().find(|a| a.to_string_lossy().ends_with(".py")).unwrap());
        let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../deadlock-preparation/resources/blender");
        assert_eq!(staged_imports::missing(&staged_imports::staged(script.parent().unwrap()), &modules), [""; 0]);
        let job: Value =
            serde_json::from_slice(&fs::read(Path::new(spec.args.last().unwrap())).unwrap())
                .unwrap();
        let source = Path::new(job["source"].as_str().unwrap());
        let output = Path::new(job["output"].as_str().unwrap());
        let hash = |p: &Path| format!("{:x}", Sha256::digest(fs::read(p).unwrap()));
        let before = hash(source);
        fs::copy(root().join("eight.glb"), output).unwrap();
        let mut receipt = json!({"status":"ok","source_sha256":before,"output_sha256":hash(output),"dependencies":{source.to_string_lossy().to_string():before},"warnings":["Fixture only"]});
        match self.tamper {
            "source" => {
                fs::write(source, b"changed").unwrap();
            }
            "hash" => receipt["output_sha256"] = json!("bad"),
            "dependency" => {
                receipt["dependencies"][source.to_string_lossy().to_string()] = json!("bad")
            }
            _ => {}
        }
        fs::write(
            job["receipt"].as_str().unwrap(),
            serde_json::to_vec(&receipt).unwrap(),
        )
        .unwrap();
        Ok(ProcessResult {
            command_id: "fixture".into(),
            code: Some(0),
            success: true,
            stdout_path: PathBuf::new(),
            stderr_path: PathBuf::new(),
            receipt_path: PathBuf::new(),
            elapsed_ns: 1,
            stdout_bytes: 0,
            stderr_bytes: 0,
            dropped_live_events: 0,
        })
    }
}
#[test]
fn blender_snapshot_receipts_hashes_flags_and_cleanup() {
    for tamper in ["", "source", "hash", "dependency"] {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("model.blend");
        let blender = temp.path().join("blender");
        fs::write(&source, b"BLENDER-fixture").unwrap();
        fs::write(&blender, b"fixture").unwrap();
        let runner = FixtureBlender {
            calls: AtomicUsize::new(0),
            tamper,
        };
        let clock = TimingRecorder::new("blender");
        let result = load_source_packet(
            &source,
            &blender,
            temp.path(),
            &runner,
            &CancellationToken::default(),
            &clock,
        );
        assert_eq!(runner.calls.load(Ordering::SeqCst), 1);
        if tamper.is_empty() {
            let bytes = result.unwrap();
            let (meta, _) = parts(&bytes);
            // The snapshot reports the canonical source path (\\?\C:\... on Windows).
            assert_eq!(
                meta["source"],
                source.canonicalize().unwrap().to_string_lossy().as_ref()
            );
            assert!(meta["warnings"]
                .as_array()
                .unwrap()
                .contains(&json!("Fixture only")));
        } else {
            assert!(result.is_err(), "{tamper}");
        }
        assert_eq!(
            fs::read_dir(temp.path().join("preview")).unwrap().count(),
            0
        );
    }
}

fn change_f32(d: &mut Value, accessor: usize, component: usize, value: f32) {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let source = d["buffers"][0]["uri"].as_str().unwrap();
    let mut raw = STANDARD.decode(source.split_once(',').unwrap().1).unwrap();
    let view = d["accessors"][accessor]["bufferView"].as_u64().unwrap() as usize;
    let offset = d["bufferViews"][view]["byteOffset"].as_u64().unwrap() as usize + component * 4;
    raw[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    d["buffers"][0]["uri"] = json!(format!(
        "data:application/octet-stream;base64,{}",
        STANDARD.encode(raw)
    ));
}
#[test]
fn numeric_data_and_rest_pose_overflow_are_rejected() {
    for (accessor, component, value) in [
        (0, 0, f32::NAN),
        (0, 0, f32::INFINITY),
        (4, 0, 0.),
        (4, 0, -1.),
        (5, 3, 1.),
        (7, 1, 0.),
    ] {
        let mut d = original();
        change_f32(&mut d, accessor, component, value);
        assert!(!rejects(&d).is_empty(), "{accessor}:{component}");
    }
    let mut d = original();
    d["nodes"][1]["scale"] = json!([1e300, 1e300, 1e300]);
    assert!(rejects(&d).contains("float32"));
    let mut d = original();
    let attrs = d["meshes"][0]["primitives"][0]["attributes"]
        .as_object_mut()
        .unwrap();
    let j = attrs.remove("JOINTS_0").unwrap();
    attrs.insert("JOINTS_00".into(), j);
    assert!(rejects(&d).contains("consecutive"));
}
/// One triangle whose material names an image while the mesh has no UV map,
/// written the way Blender's glTF exporter writes it: `texCoord` -1.
fn untextured_triangle(tex_coord: i64) -> (tempfile::TempDir, PathBuf) {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let temp = tempfile::tempdir().unwrap();
    let points: Vec<u8> = [0f32, 0., 0., 1., 0., 0., 0., 1., 0.]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([200, 120, 90, 255]))
        .save(temp.path().join("skin.png"))
        .unwrap();
    let doc = json!({
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "Body", "mesh": 0}],
        "meshes": [{"name": "Body", "primitives": [{"attributes": {"POSITION": 0}, "material": 0}]}],
        "materials": [{"name": "Skin", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0, "texCoord": tex_coord}, "metallicFactor": 0, "roughnessFactor": 0.5}}],
        "textures": [{"source": 0}],
        "images": [{"uri": "skin.png"}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}],
        "bufferViews": [{"buffer": 0, "byteLength": 36}],
        "buffers": [{"byteLength": 36, "uri": format!("data:application/octet-stream;base64,{}", STANDARD.encode(&points))}],
    });
    let path = temp.path().join("model.gltf");
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    (temp, path)
}
#[test]
fn an_image_on_a_mesh_without_a_uv_map_is_left_out_with_a_warning() {
    let (_temp, path) = untextured_triangle(-1);
    let bytes = packet(&path);
    let (meta, glb) = parts(&bytes);
    assert_eq!(meta["mesh_count"], 1);
    let warnings = meta["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|w| w.as_str().unwrap().starts_with("Shown without its image: Skin.")),
        "{meta}"
    );
    let doc = glb_json(glb);
    let material = &doc["materials"][0]["pbrMetallicRoughness"];
    assert!(material.get("baseColorTexture").is_none(), "{material}");
    assert_eq!(material["roughnessFactor"], 0.5);
    // Any other negative index stays outside the specification and refused.
    let (_temp, path) = untextured_triangle(-2);
    let error = load_packet(&path, &CancellationToken::default(), &TimingRecorder::new("negative"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("nonnegative glTF integer"), "{error}");
    // A valid index on a mesh without UVs is refused as before.
    let (_temp, path) = untextured_triangle(0);
    let error = load_packet(&path, &CancellationToken::default(), &TimingRecorder::new("no uv"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("no UV0"), "{error}");
}
/// One triangle with a UV map whose material shows `color.png`, a picture
/// beside the model.
fn textured_triangle(folder: &Path) -> PathBuf {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let buffer: Vec<u8> = [0f32, 0., 0., 1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 1.]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let doc = json!({
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "Body", "mesh": 0}],
        "meshes": [{"name": "Body", "primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 1}, "material": 0}]}],
        "materials": [{"name": "Skin", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 0.5}}],
        "textures": [{"source": 0}],
        "images": [{"uri": "color.png"}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"},
            {"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC2"},
        ],
        "bufferViews": [{"buffer": 0, "byteLength": 36}, {"buffer": 0, "byteOffset": 36, "byteLength": 24}],
        "buffers": [{"byteLength": 60, "uri": format!("data:application/octet-stream;base64,{}", STANDARD.encode(&buffer))}],
    });
    let path = folder.join("model.gltf");
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    path
}
/// The most pixels a preview texture may have is the build's own limit for
/// material textures, 64 × 1024 × 1024: a texture of 8192 × 8192.
#[test]
fn a_texture_of_8192_by_8192_is_shown_and_a_larger_one_is_refused() {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::ImageEncoder;
    let temp = tempfile::tempdir().unwrap();
    let path = textured_triangle(temp.path());
    let picture = temp.path().join("color.png");
    // Flat grey: a small file that decodes to 8192 × 8192 pixels.
    let file = std::io::BufWriter::new(fs::File::create(&picture).unwrap());
    PngEncoder::new_with_quality(file, CompressionType::Fast, FilterType::Up)
        .write_image(&vec![128u8; 8192 * 8192], 8192, 8192, image::ExtendedColorType::L8)
        .unwrap();
    let bytes = packet(&path);
    let (meta, glb) = parts(&bytes);
    assert_eq!(meta["mesh_count"], 1);
    let doc = glb_json(glb);
    assert_eq!(doc["images"].as_array().unwrap().len(), 1, "{doc}");
    assert!(doc["materials"][0]["pbrMetallicRoughness"].get("baseColorTexture").is_some(), "{doc}");
    // One row more is over the limit. A small PNG whose header claims
    // 8192 × 8193 is refused from the header, before anything is decoded.
    let mut raw = Vec::new();
    image::GrayImage::from_pixel(2, 2, image::Luma([128]))
        .write_to(&mut std::io::Cursor::new(&mut raw), image::ImageFormat::Png)
        .unwrap();
    raw[16..20].copy_from_slice(&8192u32.to_be_bytes());
    raw[20..24].copy_from_slice(&8193u32.to_be_bytes());
    let mut crc = !0u32;
    for &byte in &raw[12..29] {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    raw[29..33].copy_from_slice(&(!crc).to_be_bytes());
    fs::write(&picture, raw).unwrap();
    let error = load_packet(&path, &CancellationToken::default(), &TimingRecorder::new("too large"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("Preview texture exceeds 64 megapixels"), "{error}");
}
/// Blender itself runs the exporter and writes the scene of a .blend and an
/// .fbx that it makes here.
#[test]
#[ignore = "needs DMB_BLENDER (blender.exe)"]
fn blender_previews_a_blend_and_an_fbx() {
    let blender = PathBuf::from(std::env::var("DMB_BLENDER").expect("DMB_BLENDER"));
    struct Run;
    impl ToolExecutor for Run {
        fn run(&self, spec: &CommandSpec) -> deadlock_core::Result<ProcessResult> {
            let done = std::process::Command::new(&spec.program).args(&spec.args).output().unwrap();
            assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
            let none = PathBuf::new();
            Ok(ProcessResult {
                command_id: "real".into(),
                code: Some(0),
                success: true,
                stdout_path: none.clone(),
                stderr_path: none.clone(),
                receipt_path: none,
                elapsed_ns: 1,
                stdout_bytes: 0,
                stderr_bytes: 0,
                dropped_live_events: 0,
            })
        }
    }
    let temp = tempfile::tempdir().unwrap();
    let make = temp.path().join("make.py");
    fs::write(&make, "import bpy, sys\nblend, fbx = sys.argv[-2:]\nbpy.ops.wm.save_as_mainfile(filepath=blend)\nbpy.ops.export_scene.fbx(filepath=fbx)\n").unwrap();
    let models = [temp.path().join("cube.blend"), temp.path().join("cube.fbx")];
    let made = std::process::Command::new(&blender)
        .args(["--background", "--factory-startup", "--python-exit-code", "1", "--python"])
        .arg(&make).arg("--").args(&models).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    for model in models {
        let bytes = load_source_packet(&model, &blender, temp.path(), &Run, &CancellationToken::default(), &TimingRecorder::new("real")).unwrap();
        let (meta, glb) = parts(&bytes);
        println!("{}: {} mesh, {} bytes of scene", model.file_name().unwrap().to_str().unwrap(), meta["mesh_count"], glb.len());
        assert_eq!(meta["mesh_count"], 1, "{meta}");
        assert_eq!(glb_json(glb)["asset"]["version"], "2.0");
    }
}
/// A real export (for example from Blender) in `DMB_GLTF_PREVIEW`, read
/// through the preview reader; prints what it found.
#[test]
#[ignore]
fn an_exported_gltf_previews() {
    let source = PathBuf::from(std::env::var("DMB_GLTF_PREVIEW").expect("DMB_GLTF_PREVIEW"));
    let bytes = packet(&source);
    let (meta, glb) = parts(&bytes);
    let doc = glb_json(glb);
    println!("{}", serde_json::to_string_pretty(&meta).unwrap());
    println!("materials: {}", doc["materials"]);
}
#[test]
fn malformed_sparse_stream_and_texture_fail_closed() {
    let sparse: Value =
        serde_json::from_slice(&fs::read(root().join("sparse.gltf")).unwrap()).unwrap();
    for (key, value) in [("count", json!(4)), ("count", json!(-1))] {
        let mut d = sparse.clone();
        d["accessors"][0]["sparse"][key] = value;
        assert!(!rejects(&d).is_empty());
    }
    let temp = tempfile::tempdir().unwrap();
    for name in ["external.gltf", "mesh.bin"] {
        fs::copy(root().join(name), temp.path().join(name)).unwrap();
    }
    fs::write(temp.path().join("cloth.png"), b"not a PNG").unwrap();
    assert!(load_packet(
        &temp.path().join("external.gltf"),
        &CancellationToken::default(),
        &TimingRecorder::new("bad image")
    )
    .is_err());
}
/// A mesh of `vertices` points (one triangle) with `keys` shape keys, written
/// as `shapes.gltf` and `shapes.bin`. `moved(key)` gives the rows a key moves
/// (stored sparse) or None for a key stored in full from `full` (one shared
/// block of non-zero offsets). A second small part carries the same keys and
/// none of them moves it.
fn shape_key_mesh(
    folder: &Path,
    vertices: usize,
    keys: usize,
    moved: impl Fn(usize) -> Option<Vec<u32>>,
    saved: &[f64],
) -> PathBuf {
    let mut bin = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut view = |bin: &mut Vec<u8>, bytes: Vec<u8>| {
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        views.push(json!({"buffer":0,"byteOffset":bin.len(),"byteLength":bytes.len()}));
        bin.extend(bytes);
        views.len() - 1
    };
    let floats = |values: &mut dyn Iterator<Item = f32>| values.flat_map(f32::to_le_bytes).collect::<Vec<u8>>();
    let positions = view(&mut bin, floats(&mut (0..vertices).flat_map(|i| [i as f32 * 1e-6, 0., 0.])));
    let normals = view(&mut bin, floats(&mut (0..vertices).flat_map(|_| [0f32, 1., 0.])));
    let triangle = view(&mut bin, [0u32, 1, 2].iter().flat_map(|v| v.to_le_bytes()).collect());
    let full = view(&mut bin, floats(&mut (0..vertices).flat_map(|_| [0.01f32, 0., 0.])));
    accessors.push(json!({"bufferView":positions,"componentType":5126,"count":vertices,"type":"VEC3"}));
    accessors.push(json!({"bufferView":normals,"componentType":5126,"count":vertices,"type":"VEC3"}));
    accessors.push(json!({"bufferView":triangle,"componentType":5125,"count":3,"type":"SCALAR"}));
    let mut targets = Vec::new();
    for key in 0..keys {
        let accessor = match moved(key) {
            Some(rows) => {
                let indices = view(&mut bin, rows.iter().flat_map(|v| v.to_le_bytes()).collect());
                let values = view(&mut bin, floats(&mut rows.iter().flat_map(|_| [0f32, 0.01, 0.])));
                json!({"componentType":5126,"count":vertices,"type":"VEC3","sparse":{"count":rows.len(),
                    "indices":{"bufferView":indices,"componentType":5125},"values":{"bufferView":values}}})
            }
            None => json!({"bufferView":full,"componentType":5126,"count":vertices,"type":"VEC3"}),
        };
        accessors.push(accessor);
        targets.push(json!({"POSITION":accessors.len() - 1}));
    }
    // The small part: three points, every key all zeros (no buffer view).
    let small = view(&mut bin, floats(&mut [0f32, 0., 0., 1., 0., 0., 0., 1., 0.].into_iter()));
    accessors.push(json!({"bufferView":small,"componentType":5126,"count":3,"type":"VEC3"}));
    let small_position = accessors.len() - 1;
    accessors.push(json!({"componentType":5126,"count":3,"type":"VEC3"}));
    let still = accessors.len() - 1;
    let names = (0..keys).map(|k| format!("Key {k}")).collect::<Vec<_>>();
    let doc = json!({
        "asset":{"version":"2.0"},
        "scene":0,"scenes":[{"nodes":[0]}],
        "nodes":[{"mesh":0}],
        "meshes":[{"name":"Body","weights":saved,"extras":{"targetNames":names},"primitives":[
            {"attributes":{"POSITION":0,"NORMAL":1},"indices":2,"targets":targets},
            {"attributes":{"POSITION":small_position},"targets":(0..keys).map(|_| json!({"POSITION":still})).collect::<Vec<_>>()}
        ]}],
        "accessors":accessors,
        "bufferViews":views,
        "buffers":[{"uri":"shapes.bin","byteLength":bin.len()}]
    });
    fs::write(folder.join("shapes.bin"), &bin).unwrap();
    let path = folder.join("shapes.gltf");
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    path
}
/// 80 shape keys on 700,000 vertices, each moving three of them: in full
/// they would decode to more than the 1 GiB budget, but the keys are held,
/// counted and sent by the rows they move.
#[test]
fn many_shape_keys_that_each_move_a_few_vertices_of_a_large_mesh_load() {
    let temp = tempfile::tempdir().unwrap();
    let (vertices, keys) = (700_000usize, 80usize);
    assert!(keys * vertices * 3 * 8 > 1024 * 1024 * 1024);
    let mut saved = vec![0.; keys];
    saved[0] = 0.5;
    let path = shape_key_mesh(temp.path(), vertices, keys, |k| Some((0..3).map(|j| (k * 3 + j) as u32).collect()), &saved);
    let bytes = packet(&path);
    assert!(bytes.len() < 32 * 1024 * 1024, "{}", bytes.len());
    let (meta, glb) = parts(&bytes);
    assert_eq!(meta["vertex_count"], json!(vertices + 3));
    let doc = glb_json(glb);
    let mesh = &doc["meshes"][0];
    assert_eq!(mesh["extras"]["targetNames"].as_array().unwrap().len(), keys);
    assert_eq!(mesh["weights"][0], json!(0.5));
    let targets = mesh["primitives"][0]["targets"].as_array().unwrap();
    assert_eq!(targets.len(), keys);
    for (key, target) in targets.iter().enumerate() {
        let accessor = &doc["accessors"][target["POSITION"].as_u64().unwrap() as usize];
        assert!(accessor.get("bufferView").is_none(), "{accessor}");
        assert_eq!(accessor["count"], json!(vertices));
        assert_eq!(accessor["sparse"]["count"], json!(3), "key {key}");
        assert_eq!(accessor["sparse"]["indices"]["componentType"], json!(5125));
    }
    // The part no key moves is sent without its targets.
    assert!(mesh["primitives"][1].get("targets").is_none(), "{}", mesh["primitives"][1]);
    // The packet reads back through the same reader.
    let temp2 = tempfile::tempdir().unwrap();
    let copy = temp2.path().join("embedded.glb");
    fs::write(&copy, glb).unwrap();
    let (again, _) = parts(&packet(&copy));
    assert_eq!(again["vertex_count"], meta["vertex_count"]);
}
/// Shape keys that truly move more than the budget allows are still
/// refused: 256 keys that each move all 180,000 vertices.
#[test]
fn shape_keys_that_move_more_than_the_budget_are_refused() {
    let temp = tempfile::tempdir().unwrap();
    let (vertices, keys) = (180_000usize, 256usize);
    assert!(keys * vertices * 3 * 8 > 1024 * 1024 * 1024);
    let path = shape_key_mesh(temp.path(), vertices, keys, |_| None, &[0.; 256]);
    match load_packet(&path, &CancellationToken::default(), &TimingRecorder::new("over budget")) {
        Ok(packet) => panic!("a packet of {} bytes was made", packet.len()),
        Err(error) => assert!(
            error.to_string().contains("Decoded glTF streams exceed memory budget"),
            "{error}"
        ),
    }
}
