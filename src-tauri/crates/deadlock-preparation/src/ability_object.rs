//! Preparing the user's file for an ability object: its own operation, before
//! and apart from the build (which needs no Blender).
//!
//! The file is staged by the source staging every model uses (`source.rs`:
//! manifests, long paths, shorter image copies and stand-ins), then Blender
//! runs `ability_object.py` as its own script (never `worker.py`): the file's
//! visible meshes, evaluated and triangulated, become one packet in the file's
//! own coordinates and units (`unit_metres`) without a skeleton, with each
//! material's colour image and basic values as `material_textures.py` finds
//! them, and a lighter preview when the object is large. The fit and the game
//! object's axis system are applied later, in Rust, when the build writes the
//! DMX, so changing the fit never needs Blender again.
//!
//! Everything lives in one folder per object under the project's workspace:
//! `source/` (the staged copy), `textures/` (the material images), `packet.json`
//! and `prepared.json` (the stamp). A preparation is reused while the source
//! file's stamp (path, size, modification time, digest), the digests of the
//! files outside it and the scripts' digest match; the build checks the
//! digests of the source, of those files and of the packet.
use crate::{blender::BlenderBridge, invalid, path_text, provenance::{self, SourceProof}, row_state::{self, Digests, Refusal, RowState}, source::{self, Outside}, write_json, Result};
use deadlock_core::{safety, CancellationToken};
use deadlock_project::MaterialChoices;
use deadlock_skeleton::export::PreparedMesh;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

/// The packet's version; equals `VERSION` in `ability_object.py`.
pub const PACKET_VERSION: &str = "ability-object-packet-v2";
/// Packets of the first version still build (each mesh object was already one
/// named mesh; they hold no armature or weights).
pub const OLD_PACKET_VERSIONS: [&str; 1] = ["ability-object-packet-v1"];
/// A packet or stamp version this build reads.
pub fn readable_version(version: &str) -> bool {
    version == PACKET_VERSION || OLD_PACKET_VERSIONS.contains(&version)
}
/// A bone of the file's armature (packet version 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArmatureBone {
    pub name: String,
    #[serde(default)]
    pub parent: Option<String>,
}
pub const SCRIPT: &str = "ability_object.py";
/// Messages the page and troubleshooting compare.
pub const NOT_PREPARED: &str = "This ability object's file is not prepared, or changed since it was prepared. Prepare it again in Extras → Objects";
/// A file outside the object's file that it needs is not there: a glTF's .bin or picture, a picture of a .blend or .fbx (its path follows).
pub const MODEL_FILE_GONE: &str = "A file that this ability object's model uses is not there";
pub const UNSUPPORTED_FILE: &str = "An ability object comes from a Blender, FBX, GLB or glTF file";

/// The scripts a packet depends on: the entry and what it imports.
const DEPENDS_ON: [(&str, &[u8]); 5] = [
    ("ability_object.py", include_bytes!("../resources/blender/ability_object.py")),
    ("material_textures.py", include_bytes!("../resources/blender/material_textures.py")),
    ("mesh_export.py", include_bytes!("../resources/blender/mesh_export.py")),
    ("staged_images.py", include_bytes!("../resources/blender/staged_images.py")),
    ("readable_names.py", include_bytes!("../resources/blender/readable_names.py")),
];
/// Those scripts and the surface switches in force: a preparation kept from
/// other scripts or switches is not reused by `prepare` (`load` still takes it).
fn scripts_digest() -> String {
    let mut digest = Sha256::new();
    let surfaces = deadlock_project::source_surfaces::switches();
    digest.update(format!("surfaces {} {} {}", surfaces.plain_metal, surfaces.two_sided, surfaces.color_alpha).as_bytes());
    for (_, bytes) in DEPENDS_ON {
        digest.update(Sha256::digest(bytes));
    }
    format!("{:x}", digest.finalize())
}
/// The script's job. The surface switches (`deadlock_project::source_surfaces`)
/// are written only when on, as for a model's preparation; the script takes an
/// absent one as off.
#[derive(Serialize)]
struct Job<'a> {
    source: String,
    root: &'a str,
    packet: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    plain_metal: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    two_sided: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    color_alpha: bool,
}
impl<'a> Job<'a> {
    fn new(source: String, root: &'a str, packet: String, surfaces: deadlock_project::source_surfaces::Switches) -> Self {
        Self { source, root, packet, plain_metal: surfaces.plain_metal, two_sided: surfaces.two_sided, color_alpha: surfaces.color_alpha }
    }
}
/// The prepared object as Blender wrote it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Packet {
    pub version: String,
    /// Metres per file unit (the file's scene unit scale).
    pub unit_metres: f64,
    pub meshes: Vec<PreparedMesh>,
    /// Material path (under the object's folder) → choices (`material_textures.py`).
    pub materials: BTreeMap<String, MaterialChoices>,
    #[serde(default)]
    pub warnings: Vec<String>,
    /// A lighter copy for the fit view (only when the object is large).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preview: Vec<PreparedMesh>,
    /// The bones of the armatures deforming the file's meshes (rest pose used), when
    /// there are any; each mesh then carries its points' weights on them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub armature: Vec<ArmatureBone>,
}
impl Packet {
    pub fn points(&self) -> impl Iterator<Item = [f64; 3]> + '_ {
        self.meshes.iter().flat_map(|m| m.positions.iter().copied())
    }
    /// The meshes the fit view draws.
    pub fn preview_meshes(&self) -> &[PreparedMesh] {
        if self.preview.is_empty() { &self.meshes } else { &self.preview }
    }
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Counts {
    pub meshes: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub materials: usize,
}
/// The stamp of a preparation (`prepared.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prepared {
    pub version: String,
    pub source: String,
    pub source_size: u64,
    pub source_modified: u128,
    pub source_sha256: String,
    /// The files outside it, as they were then: those a glTF names, or the pictures of another kind of file that went into
    /// the object. Absent where an earlier version of the app wrote the stamp: not known, and taken as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside_files: Option<Vec<SourceProof>>,
    pub scripts_sha256: String,
    /// The object's folder in the game, the materials' prefix.
    pub root: String,
    pub packet_sha256: String,
    pub counts: Counts,
    pub warnings: Vec<String>,
    /// Bounds of the packet's points (file units).
    pub bounds_min: [f64; 3],
    pub bounds_max: [f64; 3],
    pub unit_metres: f64,
    /// Material path → its colour image, when one was found.
    pub color_images: BTreeMap<String, String>,
}
impl Prepared {
    /// Whether the scripts and the surface switches of this version made it (`load` takes it either way).
    pub fn by_these_scripts(&self) -> bool {
        self.scripts_sha256 == scripts_digest()
    }
}
fn stamp(path: &Path) -> Result<(u64, u128)> {
    let meta = fs::metadata(path)?;
    let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    Ok((meta.len(), modified))
}
/// Whether `source` is a file type an ability object may come from.
pub fn check_source(source: &Path) -> Result<()> {
    let suffix = source::suffix(source);
    if !deadlock_project::ability_objects::SOURCE_SUFFIXES.contains(&suffix.as_str()) {
        return Err(invalid(format!("{UNSUPPORTED_FILE}: {}", safety::plain_path(source).display())));
    }
    Ok(())
}
/// The kept preparation in `folder` for `source` and `root`, when it is still current
/// (same file stamp and digest, same scripts, packet present with its digest).
pub fn current(folder: &Path, source: &Path, root: &str, cancel: &CancellationToken) -> Option<Prepared> {
    let saved: Prepared = serde_json::from_slice(&fs::read(folder.join("prepared.json")).ok()?).ok()?;
    let source = &source::resolve_source(&path_text(source).ok()?).ok()?;
    let (size, modified) = stamp(source).ok()?;
    let packet = folder.join("packet.json");
    (saved.version == PACKET_VERSION
        && saved.source == path_text(source).ok()?
        && saved.root == root
        && saved.source_size == size
        && saved.source_modified == modified
        && (saved.outside_files.is_some() || source::outside_files(source, Outside::All).is_some_and(|files| files.is_empty()))
        && provenance::outside_unchanged(source, saved.outside_files.as_deref(), cancel).ok()?
        && saved.by_these_scripts()
        && safety::digest_with_cancel(&packet, cancel).ok()? == saved.packet_sha256)
        .then_some(saved)
}
/// Prepares `source` for the object whose own files live under `root` (a game
/// folder) into `folder`, or returns the kept preparation when it is current. Where preparing fails or is cancelled,
/// the preparation that was there before is put back: `load` says whether it still is the file's.
pub fn prepare(bridge: &BlenderBridge, source: &Path, folder: &Path, root: &str, cancel: &CancellationToken) -> Result<Prepared> {
    cancel.check()?;
    check_source(source)?;
    let source = source::resolve_source(&path_text(source)?)?;
    // Put aside by a run that was ended before it could put it back.
    let aside = folder.with_extension("before");
    if aside.join("prepared.json").is_file() && !folder.join("prepared.json").is_file() {
        let _ = fs::remove_dir_all(folder);
        let _ = fs::rename(&aside, folder);
    }
    if let Some(kept) = current(folder, &source, root, cancel) {
        return Ok(kept);
    }
    if aside.is_dir() {
        let _ = fs::remove_dir_all(&aside);
    }
    let kept = folder.join("prepared.json").is_file() && fs::rename(folder, &aside).is_ok();
    let result = prepare_anew(bridge, &source, folder, root, cancel);
    if kept && result.is_ok() {
        let _ = fs::remove_dir_all(&aside);
    } else if kept {
        let _ = fs::remove_dir_all(folder);
        let _ = fs::rename(&aside, folder);
    }
    result
}
fn prepare_anew(bridge: &BlenderBridge, source: &Path, folder: &Path, root: &str, cancel: &CancellationToken) -> Result<Prepared> {
    let before = safety::digest_with_cancel(source, cancel)?;
    let named = provenance::outside_proof(source, Outside::All, cancel)?;
    let (size, modified) = stamp(source)?;
    fs::create_dir_all(folder)?;
    for old in ["source", "textures", "blender"] {
        let path = folder.join(old);
        if path.exists() {
            fs::remove_dir_all(&path)?;
        }
    }
    for old in ["packet.json", "prepared.json"] {
        let path = folder.join(old);
        if path.exists() {
            fs::remove_file(&path)?;
        }
    }
    let staged = source::stage_source_with_cancel(&path_text(source)?, &folder.join("source"), Some(bridge), cancel)?;
    cancel.check()?;
    let mut outside_files = match &named {
        Some(files) => files.clone(),
        None => provenance::picture_proof(source, &staged, cancel)?,
    };
    #[derive(Deserialize)]
    struct Reply {
        meshes: usize,
        vertices: usize,
        triangles: usize,
        materials: usize,
        #[serde(default)]
        warnings: Vec<String>,
    }
    let packet_path = folder.join("packet.json");
    let reply: Reply = bridge.execute_script(
        SCRIPT,
        &Job::new(path_text(&staged)?, root, path_text(&packet_path)?, deadlock_project::source_surfaces::switches()),
        &folder.join("blender"),
    )
    .map_err(|error| picture_too_long(error, folder))?;
    // The script writes textures beside its job; keep them in the object's folder.
    let images = folder.join("blender").join("textures");
    if images.is_dir() {
        fs::rename(&images, folder.join("textures"))?;
    }
    if safety::digest_with_cancel(source, cancel)? != before
        || provenance::outside_proof(source, Outside::All, cancel)? != named
        || !provenance::outside_unchanged(source, Some(&outside_files), cancel)?
    {
        return Err(invalid("The object's file changed while it was being prepared. Prepare it again."));
    }
    if named.is_none() {
        // Staging takes along what the object may need; the script copies the pictures it uses byte for byte.
        let used = pictures(&folder.join("textures"), cancel)?;
        outside_files.retain(|file| used.contains(&file.sha256));
    }
    let mut packet = read_packet(&packet_path)?;
    // Image paths pointed into the job folder; they now live in `textures/`.
    let moved = |path: &mut String| {
        if let Ok(rest) = Path::new(path.as_str()).strip_prefix(folder.join("blender").join("textures")) {
            *path = folder.join("textures").join(rest).to_string_lossy().into_owned();
        }
    };
    for choices in packet.materials.values_mut() {
        for path in choices.textures.iter_mut().flat_map(|m| m.values_mut()) {
            moved(path);
        }
        for paths in choices.candidates.iter_mut().flat_map(|m| m.values_mut()) {
            paths.iter_mut().for_each(moved);
        }
    }
    let bounds = crate::ability_object::bounds(&packet).ok_or_else(|| invalid("The prepared object has no points."))?;
    write_json(&packet_path, &packet)?;
    let prepared = Prepared {
        version: PACKET_VERSION.into(),
        source: path_text(source)?,
        source_size: size,
        source_modified: modified,
        source_sha256: before,
        outside_files: Some(outside_files),
        scripts_sha256: scripts_digest(),
        root: root.into(),
        packet_sha256: safety::digest_with_cancel(&packet_path, cancel)?,
        counts: Counts { meshes: reply.meshes, vertices: reply.vertices, triangles: reply.triangles, materials: reply.materials },
        warnings: reply.warnings,
        bounds_min: bounds.0,
        bounds_max: bounds.1,
        unit_metres: packet.unit_metres,
        color_images: packet.materials.iter().filter_map(|(m, c)| c.textures.as_ref()?.get("color").map(|p| (m.clone(), p.clone()))).collect(),
    };
    write_json(&folder.join("prepared.json"), &prepared)?;
    Ok(prepared)
}
/// The error of a run that could not write a picture into the object's `folder` because its path there is too long for
/// Blender: only the script knows the names, which come from the materials.
fn picture_too_long(error: crate::Error, folder: &Path) -> crate::Error {
    // As `execute_script` hands it to the script.
    let Ok(folder) = deadlock_project::asset_paths::resolve(&folder.join("blender")).map(|job| job.join("textures")) else { return error };
    if let (true, crate::Error::Validation(said)) = (cfg!(windows), &error) {
        // Python writes the path between quotes, each backslash doubled.
        for path in said.split(['\'', '"']).map(|part| PathBuf::from(part.replace("\\\\", "\\"))) {
            if let (true, Some(units)) = (path.starts_with(&folder), source::too_long_for_blender(&path)) {
                return source::TooLong::own(&path, units);
            }
        }
    }
    error
}
/// The checksums of the pictures a preparation holds.
fn pictures(folder: &Path, cancel: &CancellationToken) -> Result<BTreeSet<String>> {
    if !folder.is_dir() {
        return Ok(BTreeSet::new());
    }
    fs::read_dir(folder)?.map(|entry| Ok(safety::digest_with_cancel(&entry?.path(), cancel)?)).collect()
}
fn read_packet(path: &Path) -> Result<Packet> {
    let packet: Packet = serde_json::from_slice(&fs::read(path)?)?;
    if !readable_version(&packet.version) {
        return Err(invalid(NOT_PREPARED));
    }
    if packet.meshes.is_empty() || !packet.unit_metres.is_finite() || packet.unit_metres <= 0. {
        return Err(invalid("The prepared object has no meshes or no valid unit."));
    }
    Ok(packet)
}
/// Bounds (min, max) of a packet's points.
pub fn bounds(packet: &Packet) -> Option<([f64; 3], [f64; 3])> {
    let mut out: Option<([f64; 3], [f64; 3])> = None;
    for p in packet.points() {
        let b = out.get_or_insert((p, p));
        for i in 0..3 {
            b.0[i] = b.0[i].min(p[i]);
            b.1[i] = b.1[i].max(p[i]);
        }
    }
    out
}
/// The first file outside `source` that it needs and that is not there: one the stamp tells, while the object's file is the one
/// it was prepared from, else one that a glTF names.
fn gone(source: &Path, saved: Option<&Prepared>, digests: Digests) -> Option<PathBuf> {
    let same = saved.filter(|saved| row_state::same(source, &saved.source_sha256, digests).unwrap_or(false));
    let recorded = same.and_then(|saved| saved.outside_files.as_deref()).unwrap_or_default().iter().map(|file| provenance::original_path(source, &file.relative));
    recorded.chain(source::outside_files(source, Outside::All).unwrap_or_default()).find(|file| !file.is_file())
}
/// The stamp in `folder`, unless a build refuses it: the stamp is there, the source file and the files outside it still have
/// the digests they were prepared from and the packet the digest the stamp recorded.
fn verified(folder: &Path, source: &Path, root: &str, digests: Digests, cancel: &CancellationToken) -> std::result::Result<Prepared, Refusal> {
    let refusal = |saved: Option<&Prepared>| gone(source, saved, digests).filter(|_| source.is_file()).map_or(Refusal::Again, Refusal::Missing);
    let not_prepared = || refusal(None);
    // The path as preparing saved it (resolved: any spelling of the same file).
    let source = &path_text(source).ok().and_then(|s| source::resolve_source(&s).ok()).ok_or_else(not_prepared)?;
    let saved: Prepared = fs::read(folder.join("prepared.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or_else(not_prepared)?;
    let packet = folder.join("packet.json");
    if !readable_version(&saved.version)
        || saved.root != root
        || saved.source != path_text(source)?
        || !source.is_file()
        || !row_state::same(source, &saved.source_sha256, digests)?
        || !provenance::outside_unchanged_by(source, saved.outside_files.as_deref(), digests, cancel)?
        || !packet.is_file()
        || !row_state::same(&packet, &saved.packet_sha256, digests)?
    {
        return Err(refusal(Some(&saved)));
    }
    Ok(saved)
}
/// The prepared packet for a build or the fit view: refused (`NOT_PREPARED`, or `MODEL_FILE_GONE` with the file)
/// unless it is `verified`. No Blender.
pub fn load(folder: &Path, source: &Path, root: &str, cancel: &CancellationToken) -> Result<(Prepared, Packet)> {
    let saved = verified(folder, source, root, &|path| Some(safety::digest_with_cancel(path, cancel).map_err(Into::into)), cancel).map_err(|refusal| match refusal {
        Refusal::Missing(file) => invalid(format!("{MODEL_FILE_GONE}: {}", row_state::shown(&file))),
        Refusal::Again => invalid(format!("{NOT_PREPARED}: {}", safety::plain_path(source).display())),
        Refusal::Other(error) => error,
    })?;
    let packet = read_packet(&folder.join("packet.json"))?;
    Ok((saved, packet))
}
/// Whether a build takes what is in `folder`, as `load` decides it, without opening the packet: with the digest its stamp
/// recorded it is the one that preparing read.
pub fn state(folder: &Path, source: &Path, root: &str) -> RowState {
    row_state::of(source, |digests| verified(folder, source, root, digests, &CancellationToken::new()))
}
/// The folder of one object's preparation under a project's workspace root.
pub fn folder(project_root: &Path, target: &str) -> PathBuf {
    let key = format!("{:x}", Sha256::digest(deadlock_core::text::casefold(target).as_bytes()));
    project_root.join(OBJECTS_FOLDER).join(&key[..16])
}
const OBJECTS_FOLDER: &str = "ability-objects";
/// The files outside `source` that the preparations made from it under `workspace` (any project's) recorded: a cheap look, for
/// a file whose kind does not tell them itself. Empty where none tells any.
pub fn recorded_files(workspace: &Path, source: &Path) -> Vec<PathBuf> {
    #[derive(Deserialize)]
    struct Told {
        source: String,
        outside_files: Option<Vec<SourceProof>>,
    }
    let entries = |folder: &Path| fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let Some(source) = path_text(source).ok().and_then(|s| source::resolve_source(&s).ok()) else { return vec![] };
    let files: BTreeSet<PathBuf> = entries(workspace)
        .flat_map(|project| entries(&project.join(OBJECTS_FOLDER)))
        .filter_map(|object| serde_json::from_slice::<Told>(&fs::read(object.join("prepared.json")).ok()?).ok())
        .filter(|told| Path::new(&told.source) == source)
        .flat_map(|told| told.outside_files.unwrap_or_default())
        .map(|file| provenance::original_path(&source, &file.relative))
        .collect();
    files.into_iter().collect()
}

#[cfg(test)]
#[path = "../tests/staged_imports/mod.rs"]
mod staged_imports;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_packet_version_and_the_script_agree() {
        let script = include_str!("../resources/blender/ability_object.py");
        assert!(script.contains(&format!("VERSION = '{PACKET_VERSION}'")));
        assert!(!script.contains("import worker") && !script.contains("from worker"), "its own entry, never worker.py");
    }
    /// Whether a refusal says that `file` is not there, by its path.
    fn names_gone(says: &str, file: &Path) -> bool {
        says.strip_prefix(&format!("{MODEL_FILE_GONE}: ")).is_some_and(|path| Path::new(path) == file)
    }
    /// Blender's part of a preparation: one triangle whose first corner lies as far out as the staged .bin is long.
    #[derive(Default)]
    struct Triangle {
        runs: std::sync::atomic::AtomicUsize,
    }
    impl deadlock_core::process::ToolExecutor for Triangle {
        fn run(&self, spec: &deadlock_core::process::CommandSpec) -> deadlock_core::Result<deadlock_core::process::ProcessResult> {
            self.runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let job: serde_json::Value = serde_json::from_slice(&fs::read(spec.args.last().unwrap()).unwrap()).unwrap();
            let bin = Path::new(job["source"].as_str().unwrap()).with_file_name("wand data.bin");
            write_json(Path::new(job["packet"].as_str().unwrap()), &serde_json::json!({
                "version": PACKET_VERSION, "unit_metres": 1., "materials": {},
                "meshes": [{"name": "m", "positions": [[fs::metadata(bin).unwrap().len(), 0, 0], [0, 0, 0], [0, 1, 0]], "normals": [[0, 0, 1], [0, 0, 1], [0, 0, 1]], "faces": []}]
            })).unwrap();
            write_json(Path::new(job["result"].as_str().unwrap()), &serde_json::json!({"status": "ok", "meshes": 1, "vertices": 3, "triangles": 1, "materials": 0})).unwrap();
            let none = PathBuf::new();
            Ok(deadlock_core::process::ProcessResult { command_id: "fixture".into(), code: Some(0), success: true, stdout_path: none.clone(), stderr_path: none.clone(),
                receipt_path: none, elapsed_ns: 1, stdout_bytes: 0, stderr_bytes: 0, dropped_live_events: 0 })
        }
    }
    /// An object is prepared from the files its glTF names too: one of them changed or gone, it has to be prepared again.
    #[test]
    fn a_file_beside_a_gltf_counts_as_the_object_s_own() {
        const ROOT: &str = "models/dmb_ability_objects/x";
        let temp = tempfile::tempdir().unwrap();
        let (files, place, cancel) = (temp.path().join("my wand"), temp.path().join("prepared"), CancellationToken::new());
        fs::create_dir_all(files.join("tex")).unwrap();
        let source = files.join("wand.gltf");
        // A buffer with an escaped name, a picture in a folder, one that a .jpg stands in for, and one inside the file.
        fs::write(&source, serde_json::json!({
            "buffers": [{"uri": "wand%20data.bin"}, {"uri": "data:application/octet-stream;base64,AAAA"}, {"byteLength": 4}],
            "images": [{"uri": "tex/skin.png"}, {"uri": "./tex/glow.tga"}, {"bufferView": 0}]
        }).to_string()).unwrap();
        let (bin, skin, glow) = (files.join("wand data.bin"), files.join("tex/skin.png"), files.join("tex/glow.jpg"));
        for (file, content) in [(&bin, "old"), (&skin, "skin"), (&glow, "glow"), (&files.join("other.png"), "not named")] {
            fs::write(file, content).unwrap();
        }
        let blender = std::sync::Arc::new(Triangle::default());
        let bridge = BlenderBridge { executable: temp.path().join("blender.exe"), executor: blender.clone() };
        let prepare = || prepare(&bridge, &source, &place, ROOT, &cancel).unwrap();
        let runs = || blender.runs.load(std::sync::atomic::Ordering::SeqCst);
        let reach = || load(&place, &source, ROOT, &cancel).map(|(_, packet)| packet.meshes[0].positions[0][0]).map_err(|e| e.to_string());
        let mut told: Vec<_> = prepare().outside_files.unwrap().into_iter().map(|file| file.relative.replace('\\', "/")).collect();
        told.sort();
        assert_eq!(told, ["tex/glow.jpg", "tex/skin.png", "wand data.bin"]);
        assert_eq!((reach(), prepare().counts.triangles, runs()), (Ok(3.), 1, 1), "kept while nothing changed");
        for (file, content) in [(&bin, "old"), (&skin, "skin"), (&glow, "glow")] {
            for change in [Some("newer"), None] {
                match change {
                    Some(change) => fs::write(file, change).unwrap(),
                    None => fs::remove_file(file).unwrap(),
                }
                let says = reach().unwrap_err();
                match change {
                    Some(_) => assert!(says.starts_with(NOT_PREPARED), "{}: {says}", file.display()),
                    None => assert!(names_gone(&says, file), "{}: {says}", file.display()),
                }
                assert!(current(&place, &source, ROOT, &cancel).is_none());
            }
            fs::write(file, content).unwrap();
            assert_eq!(reach(), Ok(3.), "put back as it was");
        }
        fs::write(files.join("other.png"), b"changed").unwrap();
        assert_eq!((reach(), prepare().counts.triangles, runs()), (Ok(3.), 1, 1), "a file it does not name");
        // Prepared by an earlier version, whose stamp does not tell those files: still built from, as before. The user's
        // Prepare makes it anew, since nothing says that it is still what the files hold.
        let stamp_file = place.join("prepared.json");
        let mut earlier: serde_json::Value = serde_json::from_slice(&fs::read(&stamp_file).unwrap()).unwrap();
        earlier.as_object_mut().unwrap().remove("outside_files").unwrap();
        write_json(&stamp_file, &earlier).unwrap();
        assert_eq!(reach(), Ok(3.));
        fs::write(&bin, b"newer").unwrap();
        assert_eq!(reach(), Ok(3.));
        prepare();
        assert_eq!((reach(), runs()), (Ok(5.), 2));
    }
    /// Prepared anew because another version of the scripts made it: where that fails, what was kept is still there to build from.
    #[test]
    fn a_failed_preparation_leaves_the_one_before_it_in_its_place() {
        const ROOT: &str = "models/dmb_ability_objects/x";
        struct Stopped;
        impl deadlock_core::process::ToolExecutor for Stopped {
            fn run(&self, _: &deadlock_core::process::CommandSpec) -> deadlock_core::Result<deadlock_core::process::ProcessResult> {
                Err(deadlock_core::CoreError::Cancelled)
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let home = deadlock_project::asset_paths::resolve(temp.path()).unwrap();
        let (source, place, cancel) = (home.join("wand.gltf"), home.join("objects/prepared"), CancellationToken::new());
        fs::write(&source, r#"{"buffers":[{"uri":"wand data.bin"}]}"#).unwrap();
        fs::write(home.join("wand data.bin"), "old").unwrap();
        let [works, stops] = [std::sync::Arc::new(Triangle::default()) as std::sync::Arc<dyn deadlock_core::process::ToolExecutor>, std::sync::Arc::new(Stopped)]
            .map(|executor| BlenderBridge { executable: home.join("blender.exe"), executor });
        assert!(prepare(&stops, &source, &place, ROOT, &cancel).is_err() && load(&place, &source, ROOT, &cancel).is_err(), "nothing was kept yet");
        assert!(prepare(&works, &source, &place, ROOT, &cancel).unwrap().by_these_scripts());
        let file = place.join("prepared.json");
        let mut earlier: Prepared = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        earlier.scripts_sha256 = "other scripts".into();
        write_json(&file, &earlier).unwrap();
        assert!(prepare(&stops, &source, &place, ROOT, &cancel).is_err());
        let (kept, _) = load(&place, &source, ROOT, &cancel).unwrap();
        assert!(!kept.by_these_scripts());
        // Ended in the middle, the folder half made: the next run finds what was put aside.
        fs::rename(&place, home.join("objects/prepared.before")).unwrap();
        fs::create_dir_all(place.join("textures")).unwrap();
        assert!(prepare(&stops, &source, &place, ROOT, &cancel).is_err());
        assert!(load(&place, &source, ROOT, &cancel).is_ok());
        assert!(prepare(&works, &source, &place, ROOT, &cancel).unwrap().by_these_scripts());
        assert_eq!(fs::read_dir(home.join("objects")).unwrap().count(), 1, "nothing is left beside it");
    }
    /// Blender's part of a preparation from a .blend: `packed` are the pictures its scene holds, `used` those of its materials.
    struct Pictures {
        packed: Vec<PathBuf>,
        used: Vec<PathBuf>,
        runs: std::sync::atomic::AtomicUsize,
    }
    impl deadlock_core::process::ToolExecutor for Pictures {
        fn run(&self, spec: &deadlock_core::process::CommandSpec) -> deadlock_core::Result<deadlock_core::process::ProcessResult> {
            let job: serde_json::Value = serde_json::from_slice(&fs::read(spec.args.last().unwrap()).unwrap()).unwrap();
            let of = |key: &str| PathBuf::from(job[key].as_str().unwrap());
            let sum = |file: &Path| safety::digest_with_cancel(file, &CancellationToken::new()).unwrap();
            let answer = if job["operation"] == "stage_blend" {
                fs::copy(of("source"), of("destination")).unwrap();
                let mut packed: Vec<_> = self.packed.iter().filter(|file| file.is_file()).map(|file| serde_json::json!({"image": "x", "sha256": sum(file), "origin": path_text(file).unwrap()})).collect();
                packed.push(serde_json::json!({"image": "inside", "sha256": "0", "origin": "already-packed"}));
                serde_json::json!({"status": "ok", "packed_images": packed})
            } else {
                self.runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let textures = of("workspace").join("textures");
                fs::create_dir_all(&textures).unwrap();
                for (i, file) in self.used.iter().filter(|file| file.is_file()).enumerate() {
                    fs::copy(file, textures.join(format!("{i}.png"))).unwrap();
                }
                write_json(&of("packet"), &serde_json::json!({
                    "version": PACKET_VERSION, "unit_metres": 1., "materials": {},
                    "meshes": [{"name": "m", "positions": [[1, 0, 0], [0, 0, 0], [0, 1, 0]], "normals": [[0, 0, 1], [0, 0, 1], [0, 0, 1]], "faces": []}]
                })).unwrap();
                serde_json::json!({"status": "ok", "meshes": 1, "vertices": 3, "triangles": 1, "materials": 0})
            };
            write_json(&of("result"), &answer).unwrap();
            let none = PathBuf::new();
            Ok(deadlock_core::process::ProcessResult { command_id: "fixture".into(), code: Some(0), success: true, stdout_path: none.clone(), stderr_path: none.clone(),
                receipt_path: none, elapsed_ns: 1, stdout_bytes: 0, stderr_bytes: 0, dropped_live_events: 0 })
        }
    }
    /// A .blend keeps its pictures in files of their own, beside it or in another folder: they count too.
    #[test]
    fn a_picture_outside_a_blender_file_counts_as_the_object_s_own() {
        const ROOT: &str = "models/dmb_ability_objects/x";
        let temp = tempfile::tempdir().unwrap();
        let home = deadlock_project::asset_paths::resolve(temp.path()).unwrap();
        let (files, place, cancel) = (home.join("my wand"), home.join("prepared"), CancellationToken::new());
        for folder in [&files, &home.join("tex")] {
            fs::create_dir_all(folder).unwrap();
        }
        let source = files.join("wand.blend");
        let (beside, above, unused) = (files.join("skin.png"), home.join("tex/glow.png"), files.join("other.png"));
        for (file, content) in [(&source, "scene"), (&beside, "skin"), (&above, "glow"), (&unused, "of nothing in the object")] {
            fs::write(file, content).unwrap();
        }
        let blender = std::sync::Arc::new(Pictures { packed: vec![beside.clone(), above.clone(), unused.clone()], used: vec![beside.clone(), above.clone()], runs: Default::default() });
        let bridge = BlenderBridge { executable: home.join("blender.exe"), executor: blender.clone() };
        let prepare = || prepare(&bridge, &source, &place, ROOT, &cancel).unwrap();
        let runs = || blender.runs.load(std::sync::atomic::Ordering::SeqCst);
        let read = || load(&place, &source, ROOT, &cancel).map(|_| ()).map_err(|e| e.to_string());
        let told: Vec<_> = prepare().outside_files.unwrap().into_iter().map(|file| file.relative.replace('\\', "/")).collect();
        assert_eq!(told, ["../tex/glow.png", "skin.png"]);
        prepare();
        assert_eq!((read(), runs()), (Ok(()), 1), "kept while nothing changed");
        for (file, content) in [(&beside, "skin"), (&above, "glow")] {
            fs::write(file, "newer").unwrap();
            assert!(read().is_err_and(|e| e.starts_with(NOT_PREPARED)), "{} changed", file.display());
            assert!(current(&place, &source, ROOT, &cancel).is_none());
            fs::remove_file(file).unwrap();
            let says = read().unwrap_err();
            assert!(names_gone(&says, file), "{}: {says}", file.display());
            assert!(current(&place, &source, ROOT, &cancel).is_none());
            fs::write(file, content).unwrap();
            assert_eq!(read(), Ok(()), "put back as it was");
        }
        fs::write(&unused, "changed").unwrap();
        prepare();
        assert_eq!((read(), runs()), (Ok(()), 1), "a picture the object does not use");
        // Prepared by an earlier version, whose stamp does not tell the pictures: still built from, and made anew when asked for.
        let stamp_file = place.join("prepared.json");
        let mut earlier: serde_json::Value = serde_json::from_slice(&fs::read(&stamp_file).unwrap()).unwrap();
        earlier.as_object_mut().unwrap().remove("outside_files").unwrap();
        write_json(&stamp_file, &earlier).unwrap();
        fs::write(&beside, "newer").unwrap();
        assert_eq!(read(), Ok(()));
        prepare();
        assert_eq!((read(), runs()), (Ok(()), 2));
        prepare();
        // Saved again without a picture that went away: the object is to be prepared again, and nothing is missing.
        fs::remove_file(&above).unwrap();
        fs::write(&source, "saved without it").unwrap();
        assert!(read().is_err_and(|e| e.starts_with(NOT_PREPARED)));
    }
    /// What a page is told of a saved object and what a build does with it are one decision, asked twice so that kept
    /// checksums count too.
    #[test]
    fn the_state_of_an_object_is_what_a_build_decides() {
        const ROOT: &str = "models/dmb_ability_objects/x";
        let temp = tempfile::tempdir().unwrap();
        let home = deadlock_project::asset_paths::resolve(temp.path()).unwrap();
        let (files, place, cancel) = (home.join("my wand"), home.join("prepared"), CancellationToken::new());
        for folder in [&files, &home.join("tex")] {
            fs::create_dir_all(folder).unwrap();
        }
        let (source, beside, above) = (files.join("wand.blend"), files.join("skin.png"), home.join("tex").join("glow.png"));
        for (file, content) in [(&source, "scene"), (&beside, "skin"), (&above, "glow")] {
            fs::write(file, content).unwrap();
        }
        let asked = |source: &Path, root: &str| {
            let told = state(&place, source, root);
            assert_eq!(state(&place, source, root), told);
            match (load(&place, source, root, &cancel).map_err(|e| e.to_string()), &told) {
                (Ok(_), RowState::Fine) => {}
                (Err(says), RowState::Missing { file }) if source.is_file() => assert_eq!(says, format!("{MODEL_FILE_GONE}: {file}")),
                (Err(says), RowState::Missing { file }) => assert!(says.starts_with(NOT_PREPARED) && Path::new(file) == source, "{says}"),
                (Err(says), RowState::Again) => assert!(says.starts_with(NOT_PREPARED), "{says}"),
                other => panic!("{other:?}"),
            }
            told
        };
        let missing = |file: &Path| RowState::Missing { file: safety::plain_path(file).display().to_string() };
        assert_eq!(asked(&source, ROOT), RowState::Again, "never prepared");
        let blender = std::sync::Arc::new(Pictures { packed: vec![beside.clone(), above.clone()], used: vec![beside.clone(), above.clone()], runs: Default::default() });
        prepare(&BlenderBridge { executable: home.join("blender.exe"), executor: blender }, &source, &place, ROOT, &cancel).unwrap();
        assert_eq!(asked(&source, ROOT), RowState::Fine);
        assert_eq!(asked(&source, "models/dmb_ability_objects/y"), RowState::Again, "another object's");
        assert_eq!(asked(&files.join("other.blend"), ROOT), missing(&files.join("other.blend")));
        for file in [&beside, &above, &source, &place.join("packet.json")] {
            let was = fs::read(file).unwrap();
            fs::write(file, "something longer than it was").unwrap();
            assert_eq!(asked(&source, ROOT), RowState::Again, "{} changed", file.display());
            fs::remove_file(file).unwrap();
            assert_eq!(asked(&source, ROOT), if file.starts_with(&place) { RowState::Again } else { missing(file) }, "{} gone", file.display());
            fs::write(file, was).unwrap();
            assert_eq!(asked(&source, ROOT), RowState::Fine, "{} back", file.display());
        }
        let stamp_file = place.join("prepared.json");
        let edit = |change: &dyn Fn(&mut serde_json::Map<String, serde_json::Value>)| {
            let mut saved: serde_json::Value = serde_json::from_slice(&fs::read(&stamp_file).unwrap()).unwrap();
            change(saved.as_object_mut().unwrap());
            write_json(&stamp_file, &saved).unwrap();
        };
        // An earlier version's stamp does not tell the pictures.
        edit(&|saved| { saved.remove("outside_files").unwrap(); });
        fs::remove_file(&above).unwrap();
        assert_eq!(asked(&source, ROOT), RowState::Fine);
        edit(&|saved| { saved.insert("version".into(), "from another app".into()); });
        assert_eq!(asked(&source, ROOT), RowState::Again);
        #[cfg(windows)]
        {
            edit(&|saved| { saved.insert("version".into(), PACKET_VERSION.into()); });
            let offline = |change: &str| assert!(std::process::Command::new("attrib").arg(change).arg(&source).status().unwrap().success());
            offline("+o");
            assert_eq!(state(&place, &source, ROOT), RowState::Unread);
            offline("-o");
            assert_eq!(asked(&source, ROOT), RowState::Fine);
        }
    }
    /// A glTF of smooth pieces: a ball of `rings` × 100 × 2 triangles, a double pyramid, a cube and a flat sheet of eight triangles.
    /// `cubes`: how many more cubes stand in the same place as the first.
    /// `apart`: every face of the ball has points of its own, as a file keeps a flat-shaded surface.
    fn write_pieces(file: &Path, rings: usize, apart: bool, cubes: usize) {
        type Piece = (Vec<[f32; 3]>, Vec<[u32; 3]>);
        let mut ball: Piece = Default::default();
        for i in 0..=rings {
            for j in 0..100 {
                let (up, around) = (std::f32::consts::PI * (i as f32 + 0.5) / (rings as f32 + 1.), std::f32::consts::TAU * j as f32 / 100.);
                ball.0.push([up.sin() * around.cos(), up.cos(), up.sin() * around.sin()]);
            }
        }
        for (i, j) in (0..rings as u32).flat_map(|i| (0..100).map(move |j| (i, j))) {
            let (a, b, c, d) = (i * 100 + j, i * 100 + (j + 1) % 100, (i + 1) * 100 + j, (i + 1) * 100 + (j + 1) % 100);
            ball.1.extend([[a, b, c], [b, d, c]]);
        }
        if apart {
            ball = (ball.1.iter().flatten().map(|i| ball.0[*i as usize]).collect(), (0..ball.1.len() as u32).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect());
        }
        let pyramids: Piece = (vec![[1., 0., 0.], [-0.5, 0.8, 0.], [-0.5, -0.8, 0.], [0., 0., 1.], [0., 0., -1.]], vec![[0, 1, 3], [1, 2, 3], [2, 0, 3], [1, 0, 4], [2, 1, 4], [0, 2, 4]]);
        let cube: Piece = ((0..8).map(|i| [0, 1, 2].map(|bit| if i >> bit & 1 == 1 { 1. } else { -1. })).collect(),
            vec![[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]]);
        let sheet: Piece = ((0..9).map(|i| [(i % 3) as f32, 0., (i / 3) as f32]).collect(), [0, 1, 3, 4].into_iter().flat_map(|i: u32| [[i, i + 3, i + 1], [i + 1, i + 3, i + 4]]).collect());
        let (mut data, mut views, mut accessors, mut meshes) = (vec![], vec![], vec![], vec![]);
        for (points, faces) in [ball, pyramids, cube, sheet] {
            // Every corner of a piece's point has one normal: it is shaded smooth.
            let normals: Vec<_> = points.iter().map(|p| { let length = p.iter().map(|v| v * v).sum::<f32>().sqrt(); if points.len() == 9 { [0., 1., 0.] } else { p.map(|v| v / length) } }).collect();
            let at = accessors.len();
            for (kind, bytes, count, component) in [("VEC3", points.iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>(), points.len(), 5126),
                ("VEC3", normals.iter().flatten().flat_map(|v| v.to_le_bytes()).collect(), normals.len(), 5126), ("SCALAR", faces.iter().flatten().flat_map(|v| v.to_le_bytes()).collect(), faces.len() * 3, 5125)] {
                views.push(serde_json::json!({"buffer": 0, "byteOffset": data.len(), "byteLength": bytes.len()}));
                let mut accessor = serde_json::json!({"bufferView": views.len() - 1, "componentType": component, "count": count, "type": kind});
                if accessors.len() == at {
                    let edge = |pick: fn(f32, f32) -> f32| [0, 1, 2].map(|i| points.iter().map(|p| p[i]).reduce(pick).unwrap());
                    (accessor["min"], accessor["max"]) = (edge(f32::min).to_vec().into(), edge(f32::max).to_vec().into());
                }
                accessors.push(accessor);
                data.extend(bytes);
            }
            meshes.push(serde_json::json!({"primitives": [{"attributes": {"POSITION": at, "NORMAL": at + 1}, "indices": at + 2}]}));
        }
        fs::write(file.with_extension("bin"), &data).unwrap();
        write_json(file, &serde_json::json!({"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": (0..4 + cubes).collect::<Vec<_>>()}],
            "nodes": (0..4 + cubes).map(|i| serde_json::json!({"mesh": if i < 4 { i } else { 2 }, "name": format!("piece {i}")})).collect::<Vec<_>>(), "meshes": meshes, "accessors": accessors, "bufferViews": views,
            "buffers": [{"uri": file.with_extension("bin").file_name().unwrap().to_str().unwrap(), "byteLength": data.len()}]})).unwrap();
    }
    /// A piece's surface, in the file's units.
    fn area(mesh: &PreparedMesh) -> f64 {
        mesh.faces.iter().map(|face| {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.positions[face.vertices[i]]);
            let (u, v) = ([0, 1, 2].map(|i| b[i] - a[i]), [0, 1, 2].map(|i| c[i] - a[i]));
            [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]].iter().map(|x| x * x).sum::<f64>().sqrt() / 2.
        }).sum()
    }
    /// Its small pieces are left as they are and the large ones keep their ends and their surface, also when no two faces share a point.
    #[test]
    #[ignore = "needs DMB_BLENDER (blender.exe)"]
    fn the_lighter_copy_of_a_large_object_shows_every_piece_whole() {
        let Ok(blender) = std::env::var("DMB_BLENDER") else { return };
        struct Run;
        impl deadlock_core::process::ToolExecutor for Run {
            fn run(&self, spec: &deadlock_core::process::CommandSpec) -> deadlock_core::Result<deadlock_core::process::ProcessResult> {
                let done = std::process::Command::new(&spec.program).args(&spec.args).output().unwrap();
                assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
                let none = PathBuf::new();
                Ok(deadlock_core::process::ProcessResult { command_id: "real".into(), code: Some(0), success: true, stdout_path: none.clone(), stderr_path: none.clone(),
                    receipt_path: none, elapsed_ns: 1, stdout_bytes: 0, stderr_bytes: 0, dropped_live_events: 0 })
            }
        }
        let bridge = BlenderBridge { executable: blender.into(), executor: std::sync::Arc::new(Run) };
        // The last with so many small pieces that they fill the lighter copy by themselves.
        for (rings, apart, cubes) in [(153, false, 0), (900, false, 0), (153, true, 0), (900, true, 0), (153, false, 1800)] {
            let temp = tempfile::tempdir().unwrap();
            let (source, place, cancel) = (temp.path().join("pieces.gltf"), temp.path().join("prepared"), CancellationToken::new());
            write_pieces(&source, rings, apart, cubes);
            prepare(&bridge, &source, &place, "models/x", &cancel).unwrap();
            let (_, packet) = load(&place, &source, "models/x", &cancel).unwrap();
            let faces = |meshes: &[PreparedMesh]| meshes.iter().map(|m| m.faces.len()).collect::<Vec<_>>();
            let small = [vec![6, 12, 8], vec![12; cubes]].concat();
            assert_eq!(faces(&packet.meshes), [vec![rings * 200], small.clone()].concat());
            let light = faces(&packet.preview);
            assert!(light[1..] == small && light[0] < 21_000, "{light:?}");
            for (mesh, full) in packet.preview.iter().zip(&packet.meshes) {
                let kept = area(mesh) / area(full);
                assert!((0.99..1.01).contains(&kept), "{} keeps {kept} of its surface ({rings} rings, apart: {apart})", mesh.name);
                for axis in 0..3 {
                    for pick in [f64::min as fn(f64, f64) -> f64, f64::max] {
                        let [here, there] = [mesh, full].map(|m| m.positions.iter().map(|p| p[axis]).reduce(pick).unwrap());
                        assert!((here - there).abs() < 0.01, "{} ends at {here}, not {there}", mesh.name);
                    }
                }
                assert!(mesh.normals.iter().all(|n| (n.iter().map(|v| v * v).sum::<f64>() - 1.).abs() < 1e-6), "{}", mesh.name);
            }
            let drawn: Vec<_> = packet.preview.iter().map(|m| PreparedMesh { weights: vec![], ..m.clone() }).collect();
            deadlock_skeleton::export::export_rigid_bytes(&drawn, None).unwrap();
        }
    }
    /// The object's own mesh is read as strictly as before: only its lighter copy may take a face's direction.
    #[test]
    fn only_the_lighter_copy_takes_a_face_s_direction_for_a_corner_without_one() {
        let script = include_str!("../resources/blender/ability_object.py").replace("\r\n", "\n");
        assert!(script.contains("'meshes': exported(objects, paths), 'materials'"));
        assert!(script.contains("    return exported(light, paths, lighter=True)\n"));
        assert!(script.contains("        normals = mx.corner_normals(mesh)\n        if lighter:\n            normals = directed(mesh, normals)\n"));
        // A piece that thinning would spoil is drawn as it is.
        assert!(script.contains("        if mesh is None:\n            light.append(obj)\n            continue\n"));
    }
    /// A module the entry imports decides as much about a prepared object as the entry.
    #[test]
    fn every_module_the_object_s_scripts_import_is_one_it_depends_on() {
        let scripts = DEPENDS_ON.map(|(name, bytes)| (name.to_owned(), String::from_utf8(bytes.to_vec()).unwrap()));
        let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/blender");
        assert_eq!(staged_imports::missing(&scripts, &modules), [""; 0]);
    }
    /// The scripts' checksums, with a checkout's own line ends left out.
    #[test]
    fn the_scripts_that_decide_whether_a_prepared_object_is_kept_change_only_on_purpose() {
        let pinned = [
            ("ability_object.py", "4942d0a1964d098c899b11b976bcd9c35a04bd1c8460719fafb7540c4f0e81d9"),
            ("material_textures.py", "616cd53a5a598933a7304c588ba82fee2c899fd12c31e83bc2a957af13de03e0"),
            ("mesh_export.py", "e11727575a1db24a0fa540c6e81353fff6db763cba54fcbb5c5a6b13ec55bd0b"),
            ("staged_images.py", "3515efa0d81a1f71ccd92bc5269da071b76634ce8ecb40b77b8dab47433ebd2c"),
            ("readable_names.py", "55197b2556d3a84bb4d55527ffb562c2500ff84049b44225ca4c11d859e69ca1"),
        ];
        assert_eq!(DEPENDS_ON.map(|(name, _)| name), pinned.map(|(name, _)| name));
        for ((name, bytes), (_, sha)) in DEPENDS_ON.into_iter().zip(pinned) {
            let text = std::str::from_utf8(bytes).unwrap().replace("\r\n", "\n");
            assert_eq!(
                format!("{:x}", Sha256::digest(text.as_bytes())),
                sha,
                "{name} changed: no object that a user prepared before is reused, so each one runs Blender again the next time it is prepared \
                 (it still builds as it is until then). Change the pinned value only on purpose."
            );
        }
    }
    #[test]
    fn the_job_carries_the_surface_switches_that_are_on_as_a_model_s_preparation_does() {
        use deadlock_project::source_surfaces::Switches;
        let job = |surfaces| serde_json::to_value(Job::new("s.fbx".into(), "models/x", "p.json".into(), surfaces)).unwrap();
        let off = job(Switches::OFF);
        for key in ["plain_metal", "two_sided", "color_alpha"] {
            assert!(off.get(key).is_none(), "{key} written while off");
        }
        let all = job(Switches::ALL);
        for key in ["plain_metal", "two_sided", "color_alpha"] {
            assert_eq!(all[key], serde_json::json!(true), "{key}");
        }
        // The app's own set: plain_metal on, so an object from an FBX file keeps no plain Metallic from the file.
        assert_eq!(job(deadlock_project::source_surfaces::switches())["plain_metal"], serde_json::json!(true));
        // The script reads them, and marks an imported file's materials for them, as the model's worker does.
        let script = include_str!("../resources/blender/ability_object.py");
        let read = script.find("material_textures.set_switches(job)").expect("switches read");
        let known = script.find("known = material_textures.known_materials(bpy)").expect("materials before the import");
        let marked = script.find("material_textures.mark_import(bpy, known, suffix)").expect("imported materials marked");
        let reset = script.find("read_factory_settings").unwrap();
        assert!(reset < known && known < marked, "materials counted after the reset and marked after the import");
        assert!(script.find("import_file(job['source'])").unwrap() > read, "switches set before the import");
    }

    #[test]
    fn only_object_file_types_are_accepted_and_folders_are_per_target() {
        assert!(check_source(Path::new("C:/files/shape.pmx")).is_err());
        assert!(check_source(Path::new("C:/files/shape.FBX")).is_ok());
        let root = Path::new("C:/w/p");
        assert_eq!(folder(root, "models/abilities/A.vmdl"), folder(root, "MODELS/abilities/a.vmdl"));
        assert_ne!(folder(root, "models/abilities/a.vmdl"), folder(root, "models/abilities/b.vmdl"));
    }

    #[test]
    fn a_missing_or_changed_preparation_is_refused_without_blender() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("shape.fbx");
        fs::write(&source, b"first").unwrap();
        let place = temp.path().join("object");
        let cancel = CancellationToken::new();
        let error = load(&place, &source, "models/dmb_ability_objects/x", &cancel).unwrap_err().to_string();
        assert!(error.starts_with(NOT_PREPARED), "{error}");
        // A stamp and packet as a preparation leaves them.
        fs::create_dir_all(&place).unwrap();
        let packet = Packet {
            version: PACKET_VERSION.into(),
            unit_metres: 1.,
            meshes: vec![serde_json::from_value(serde_json::json!({"name": "m", "positions": [[0, 0, 0], [1, 0, 0], [0, 1, 0]], "normals": [[0, 0, 1], [0, 0, 1], [0, 0, 1]], "faces": [{"vertices": [0, 1, 2], "corners": [0, 1, 2], "material": "models/dmb_ability_objects/x/materials/prepared/m.vmat"}]})).unwrap()],
            materials: BTreeMap::new(),
            warnings: vec![],
            preview: vec![],
            armature: vec![],
        };
        write_json(&place.join("packet.json"), &packet).unwrap();
        let (size, modified) = stamp(&source).unwrap();
        let prepared = Prepared {
            version: PACKET_VERSION.into(),
            source: path_text(&source::resolve_source(&path_text(&source).unwrap()).unwrap()).unwrap(),
            source_size: size,
            source_modified: modified,
            source_sha256: safety::digest_with_cancel(&source, &cancel).unwrap(),
            outside_files: Some(vec![]),
            scripts_sha256: scripts_digest(),
            root: "models/dmb_ability_objects/x".into(),
            packet_sha256: safety::digest_with_cancel(&place.join("packet.json"), &cancel).unwrap(),
            counts: Counts::default(),
            warnings: vec![],
            bounds_min: [0.; 3],
            bounds_max: [1., 1., 0.],
            unit_metres: 1.,
            color_images: BTreeMap::new(),
        };
        write_json(&place.join("prepared.json"), &prepared).unwrap();
        let (_, loaded) = load(&place, &source, "models/dmb_ability_objects/x", &cancel).unwrap();
        // A packet of the first version, kept from before: still built from, prepared again only on request.
        {
            let old = place.join("old");
            fs::create_dir_all(&old).unwrap();
            write_json(&old.join("packet.json"), &Packet { version: OLD_PACKET_VERSIONS[0].into(), ..packet.clone() }).unwrap();
            write_json(&old.join("prepared.json"), &Prepared { version: OLD_PACKET_VERSIONS[0].into(), packet_sha256: safety::digest_with_cancel(&old.join("packet.json"), &cancel).unwrap(), ..prepared.clone() }).unwrap();
            assert!(load(&old, &source, "models/dmb_ability_objects/x", &cancel).is_ok());
            assert!(current(&old, &source, "models/dmb_ability_objects/x", &cancel).is_none());
        }
        // Another spelling of the same file (forward slashes) is the same preparation.
        let spelled = PathBuf::from(source.to_string_lossy().replace('\\', "/"));
        assert!(load(&place, &spelled, "models/dmb_ability_objects/x", &cancel).is_ok());
        assert_eq!(bounds(&loaded), Some(([0.; 3], [1., 1., 0.])));
        assert!(current(&place, &source, "models/dmb_ability_objects/x", &cancel).is_some());
        assert!(load(&place, &source, "models/dmb_ability_objects/y", &cancel).is_err(), "another object's folder");
        // Prepared by an earlier version of the scripts: still built from (the packet and the
        // file are what they were), only prepared again when the user prepares it.
        write_json(&place.join("prepared.json"), &Prepared { scripts_sha256: "an earlier script".into(), ..prepared.clone() }).unwrap();
        assert!(load(&place, &source, "models/dmb_ability_objects/x", &cancel).is_ok());
        assert!(current(&place, &source, "models/dmb_ability_objects/x", &cancel).is_none());
        write_json(&place.join("prepared.json"), &prepared).unwrap();
        fs::write(&source, b"second").unwrap();
        assert!(load(&place, &source, "models/dmb_ability_objects/x", &cancel).is_err(), "the file changed");
        assert!(current(&place, &source, "models/dmb_ability_objects/x", &cancel).is_none());
    }
}
