//! A Blender file on a path of 260 characters or more: Blender opens it in Windows' long spelling.
#![cfg(windows)]
use deadlock_core::process::{CommandSpec, ProcessResult, ToolExecutor};
use deadlock_preparation::{ability_object, blender::BlenderBridge, provenance, service::Inspection, source::{self, BlendStager, PackedImage}};
use std::{fs, path::{Path, PathBuf}, sync::{Arc, Mutex}};

fn done() -> ProcessResult {
    let none = PathBuf::new();
    ProcessResult { command_id: "test".into(), code: Some(0), success: true, stdout_path: none.clone(), stderr_path: none.clone(), receipt_path: none,
        elapsed_ns: 1, stdout_bytes: 0, stderr_bytes: 0, dropped_live_events: 0 }
}
/// Writes the copy it is asked for and keeps the path it was told to open.
#[derive(Default)]
struct Opened(Mutex<Vec<String>>);
impl ToolExecutor for Opened {
    fn run(&self, spec: &CommandSpec) -> deadlock_core::Result<ProcessResult> {
        let job: serde_json::Value = serde_json::from_slice(&fs::read(spec.args.last().unwrap()).unwrap()).unwrap();
        self.0.lock().unwrap().push(job["source"].as_str().unwrap().into());
        fs::write(job["destination"].as_str().unwrap(), b"BLENDER-v").unwrap();
        fs::write(job["result"].as_str().unwrap(), br#"{"status":"ok","packed_images":[]}"#).unwrap();
        Ok(done())
    }
}
/// A folder of about 280 characters below `home`.
fn deep(home: &Path) -> PathBuf {
    let folder = home.join("m".repeat(110)).join("n".repeat(110)).join("o".repeat(40));
    fs::create_dir_all(&folder).unwrap();
    folder
}
#[test]
fn a_blender_file_on_a_long_path_is_opened_in_the_long_spelling_and_a_short_one_as_before() {
    let temp = tempfile::tempdir().unwrap();
    let home = deadlock_project::asset_paths::resolve(temp.path()).unwrap();
    let opened = Arc::new(Opened::default());
    let bridge = BlenderBridge { executable: home.join("blender.exe"), executor: opened.clone() };
    let (short, long) = (home.join("model.blend"), deep(&home).join("model.blend"));
    for (at, file) in [&short, &long].into_iter().enumerate() {
        fs::write(file, b"BLENDER-v").unwrap();
        source::stage_source(file.to_str().unwrap(), &home.join(format!("work{at}")), Some(&bridge)).unwrap();
    }
    assert_eq!(*opened.0.lock().unwrap(), [short.display().to_string(), format!(r"\\?\{}", long.display())]);
}
#[test]
fn a_blender_file_whose_copy_would_be_too_long_is_refused_with_the_reason() {
    struct Never;
    impl BlendStager for Never {
        fn stage_blend(&self, _: &Path, _: &Path) -> deadlock_preparation::Result<Vec<PackedImage>> { unreachable!() }
        fn stage_mmd(&self, _: &Path, _: &Path) -> deadlock_preparation::Result<Vec<PackedImage>> { unreachable!() }
    }
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("model.blend");
    fs::write(&file, b"BLENDER-v").unwrap();
    let error = source::stage_source(file.to_str().unwrap(), &deep(temp.path()), Some(&Never)).unwrap_err().to_string();
    assert!(error.starts_with("The model file") && error.contains("once copied into the workspace") && error.contains("Workspace folder in Settings"), "{error}");
}

struct Real;
impl ToolExecutor for Real {
    fn run(&self, spec: &CommandSpec) -> deadlock_core::Result<ProcessResult> {
        let done_ = std::process::Command::new(&spec.program).args(&spec.args).output().unwrap();
        assert!(done_.status.success(), "{}\n{}", String::from_utf8_lossy(&done_.stdout), String::from_utf8_lossy(&done_.stderr));
        Ok(done())
    }
}
/// The same Blender file on a short and on a long path, with a picture beside it, one a folder up and a linked library:
/// the same copy, the same proof, the same model, the same object.
#[test]
#[ignore = "needs DMB_BLENDER (blender.exe)"]
fn blender_reads_a_file_on_a_long_path_like_one_on_a_short_path() {
    let Ok(blender) = std::env::var("DMB_BLENDER") else { return };
    let temp = tempfile::tempdir().unwrap();
    let home = deadlock_project::asset_paths::resolve(temp.path()).unwrap();
    let bridge = BlenderBridge { executable: blender.clone().into(), executor: Arc::new(Real) };
    let make = home.join("make.py");
    fs::write(&make, r#"
import bpy, os, sys
folder = sys.argv[-1]
def picture(path, color):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    image = bpy.data.images.new('x', 8, 8)
    image.pixels = color * 64
    image.filepath_raw = path
    image.file_format = 'PNG'
    image.save()
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.mesh.primitive_uv_sphere_add(location=(.5, 0, 0))
bpy.context.object.name = 'Linked'
bpy.ops.wm.save_as_mainfile(filepath=folder + '\\library.blend')
bpy.ops.wm.read_factory_settings(use_empty=True)
picture(folder + '\\tex\\skin.png', [.8, .2, .1, 1.])
picture(folder + '\\..\\shared\\cloth.png', [.1, .2, .8, 1.])
for name, path in (('Skin', folder + '\\tex\\skin.png'), ('Cloth', folder + '\\..\\shared\\cloth.png')):
    bpy.ops.mesh.primitive_cube_add()
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    node = material.node_tree.nodes.new('ShaderNodeTexImage')
    node.image = bpy.data.images.load(os.path.normpath(path))
    material.node_tree.links.new(node.outputs[0], material.node_tree.nodes['Principled BSDF'].inputs['Base Color'])
    bpy.context.object.data.materials.append(material)
bpy.ops.wm.save_as_mainfile(filepath=folder + '\\object.blend')
bpy.ops.file.make_paths_relative()
bpy.ops.wm.save_as_mainfile(filepath=folder + '\\object.blend')
with bpy.data.libraries.load(folder + '\\library.blend', link=True, relative=True) as (have, take):
    take.objects = ['Linked']
bpy.context.scene.collection.objects.link(take.objects[0])
bpy.ops.wm.save_as_mainfile(filepath=folder + '\\model.blend')
"#).unwrap();
    let (short, long) = (home.join("s").join("model"), deep(&home).join("model"));
    fs::create_dir_all(short.join("tex")).unwrap();
    assert!(std::process::Command::new(&blender).args(["--background", "--factory-startup", "--python-exit-code", "23", "--python"]).arg(&make).arg("--").arg(&short).status().unwrap().success());
    for (from, to) in [("model/model.blend", "model.blend"), ("model/object.blend", "object.blend"), ("model/library.blend", "library.blend"), ("model/tex/skin.png", "tex/skin.png"), ("shared/cloth.png", "")] {
        let to = if to.is_empty() { long.with_file_name("shared").join("cloth.png") } else { long.join(to) };
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(home.join("s").join(from), to).unwrap();
    }
    let read = |folder: &Path, at: &str| {
        let file = folder.join("model.blend");
        let staged = source::stage_source(file.to_str().unwrap(), &home.join(at).join("source"), Some(&bridge)).unwrap();
        let mut proof = provenance::source_proof(&file, &staged).unwrap();
        // The copy itself is written anew by Blender each time; the file is the same.
        proof.sort_by(|a, b| a.relative.cmp(&b.relative));
        let reply: serde_json::Value = serde_json::from_slice(&fs::read(home.join(at).join("source").join("blend-import").join("blender-result.json")).unwrap()).unwrap();
        assert_eq!(reply["warnings"], serde_json::json!([]), "{at}");
        let seen: Inspection = bridge.inspect(&staged, &home.join(at).join("analysis"), [0.; 3], None, None, None).unwrap();
        (proof, serde_json::to_value(seen).unwrap())
    };
    let (one, two) = (read(&short, "a"), read(&long, "b"));
    assert_eq!(one.0.iter().map(|p| p.relative.replace('\\', "/")).collect::<Vec<_>>(), ["", "../shared/cloth.png", "tex/skin.png"]);
    assert_eq!(one.0, two.0);
    assert_eq!(one.1, two.1);
    assert_eq!(one.1["vertices"], 498, "{}", one.1);
    let object = |folder: &Path, at: &str| {
        let place = home.join(at);
        let source = folder.join("object.blend");
        ability_object::prepare(&bridge, &source, &place, "models/x", &Default::default()).unwrap();
        let (_, packet) = ability_object::load(&place, &source, "models/x", &Default::default()).unwrap();
        serde_json::to_string(&packet).unwrap().replace(&format!("{}\\\\", at), "")
    };
    assert_eq!(object(&short, "c"), object(&long, "d"));
    // The view of the file itself.
    for (at, folder) in [("e", &short), ("f", &long)] {
        deadlock_preview::gltf::load_source_packet(&folder.join("object.blend"), Path::new(&blender), &home.join(at), &Real, &Default::default(), &deadlock_core::TimingRecorder::new("view")).unwrap_or_else(|e| panic!("{at}: {e}"));
    }
}

/// Runs the program and, like the app's own runner, answers a failure as an error.
struct Run;
impl ToolExecutor for Run {
    fn run(&self, spec: &CommandSpec) -> deadlock_core::Result<ProcessResult> {
        let out = std::process::Command::new(&spec.program).args(&spec.args).current_dir(spec.cwd.as_ref().unwrap()).output().unwrap();
        if out.status.success() { return Ok(done()) }
        Err(deadlock_core::CoreError::ToolFailed { program: spec.program.display().to_string(), code: out.status.code(), stdout: PathBuf::new(), stderr: PathBuf::new(), diagnostics: String::from_utf8_lossy(&out.stderr).into_owned() })
    }
}
/// An object in an ever deeper workspace: it is prepared, or the path that is too long is the reason, never another one.
/// Its folder has 208 characters at most for a .blend; a picture named after a long material needs a shorter one.
#[test]
#[ignore = "needs DMB_BLENDER (blender.exe)"]
fn an_object_in_a_deep_workspace_is_prepared_or_refused_for_its_path() {
    let Ok(blender) = std::env::var("DMB_BLENDER") else { return };
    let temp = tempfile::tempdir().unwrap();
    let home = deadlock_project::asset_paths::resolve(temp.path()).unwrap();
    let bridge = BlenderBridge { executable: blender.clone().into(), executor: Arc::new(Run) };
    let make = home.join("make.py");
    fs::write(&make, r#"
import bpy, sys
folder = sys.argv[-1]
for file, name in (('short', 'S'), ('long', 'A material with a long name')):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.mesh.primitive_cube_add()
    image = bpy.data.images.new('x', 8, 8)
    image.filepath_raw = folder + '\\' + file + '.png'
    image.file_format = 'PNG'
    image.save()
    image = bpy.data.images.load(image.filepath_raw)
    image.pack()
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    node = material.node_tree.nodes.new('ShaderNodeTexImage')
    node.image = image
    material.node_tree.links.new(node.outputs[0], material.node_tree.nodes['Principled BSDF'].inputs['Base Color'])
    bpy.context.object.data.materials.append(material)
    bpy.ops.wm.save_as_mainfile(filepath=folder + '\\' + file + '.blend')
    bpy.ops.export_scene.gltf(filepath=folder + '\\' + file + '.glb')
"#).unwrap();
    assert!(std::process::Command::new(&blender).args(["--background", "--factory-startup", "--python-exit-code", "23", "--python"]).arg(&make).arg("--").arg(&home).status().unwrap().success());
    let mut wrong = vec![];
    for (at, (file, length, prepared)) in [
        ("short.blend", 185, true), ("short.blend", 208, true), ("short.blend", 209, false),
        ("long.blend", 185, true), ("long.blend", 186, false), ("long.blend", 208, false), ("long.blend", 230, false),
        ("short.glb", 208, true), ("short.glb", 223, false), ("long.glb", 185, true), ("long.glb", 186, false), ("long.glb", 224, false),
    ].into_iter().enumerate() {
        let place = home.join(format!("w{at:02}"));
        let place = place.join("o".repeat(length - place.display().to_string().len() - 1));
        let done = ability_object::prepare(&bridge, &home.join(file), &place, "models/x", &Default::default());
        let as_told = match &done {
            Ok(object) => prepared && object.color_images.values().all(|path| Path::new(path).is_file()) && object.color_images.len() == 1,
            Err(error) => !prepared && matches!(error, deadlock_preparation::Error::TooLong(_)),
        };
        println!("{file} {length}: {}", done.as_ref().map_or_else(|error| error.to_string().chars().take(400).collect(), |object| format!("prepared, {:?}", object.warnings)));
        if !as_told { wrong.push((file, length)); }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
