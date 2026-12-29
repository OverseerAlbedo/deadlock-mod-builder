//! The user's own model file behind a preparation. A prepared project names the app's copy of
//! that file, so a build never reads the user's file again; this tells when it, or an image beside it
//! that the model uses, has other content by now.
use crate::{
    Result, digest,
    provenance::{self, SourceProof},
    source,
};
use deadlock_project::{ModelInputMode, Project, asset_paths};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Component, Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::SystemTime,
};

/// A model file of the user's, with the checksum it had when a check read it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OwnModelFile {
    pub path: String,
    pub sha256: String,
    /// The files outside the model file that the check read with it. Absent where a check did not write them down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<SourceProof>>,
}
/// Images of the user's with other content than those a model was prepared with.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChangedImages {
    /// Their full paths, sorted; the first `MOST_IMAGES`.
    pub files: Vec<String>,
    /// How many there are.
    pub count: usize,
}
/// The user's files with other content than those the project's model was prepared from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Changes {
    pub model: Option<String>,
    pub images: Option<ChangedImages>,
}
/// Changed images named in one answer.
pub const MOST_IMAGES: usize = 20;
/// What a check's `analysis.json` tells of the file it read.
#[derive(Deserialize)]
struct Check {
    source: String,
    source_sha256: String,
    source_original: String,
    #[serde(default)]
    source_files: Option<Vec<SourceProof>>,
    #[serde(default)]
    own_model_file: Option<OwnModelFile>,
}
/// Checks made one from the other's copy that are followed back to the user's file.
const MOST_CHECKS: usize = 32;

/// Whether the file lies among the app's own copies.
pub(crate) fn app_copy(path: &Path) -> bool {
    path.components().any(|part| part.as_os_str().eq_ignore_ascii_case("humanoid_preparation"))
}
fn read(path: &Path) -> Option<Check> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}
/// The file the check in the folder `root` was made from, with its checksum.
fn read_from(check: Check, root: &Path) -> Option<OwnModelFile> {
    let files = check.source_files.or_else(|| {
        let copy = root.join("source").join(Path::new(&check.source).file_name()?);
        provenance::source_proof(Path::new(&check.source_original), &copy).ok()
    })?;
    let (model, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|file| file.relative.is_empty());
    Some(OwnModelFile { path: check.source_original, sha256: model.into_iter().next()?.sha256, files: Some(files) })
}
/// The user's file behind `file`, a copy the app made for an earlier check. That check must still
/// be there and have made this very copy; otherwise the user's file is not known.
fn behind_copy(file: OwnModelFile) -> Option<OwnModelFile> {
    // Written down without the files beside it: kept, unless an earlier check tells those too.
    let mut known = None;
    let mut at = Some(file);
    for _ in 0..MOST_CHECKS {
        let Some(file) = at else { break };
        if !app_copy(Path::new(&file.path)) {
            return Some(file);
        }
        at = made_from(&file, &mut known);
        if known.as_ref().is_some_and(|own: &OwnModelFile| own.files.is_some()) {
            break;
        }
    }
    known
}
/// The file that the check which made the copy `file` read; the user's file, where that check wrote it down, goes to `known`.
fn made_from(file: &OwnModelFile, known: &mut Option<OwnModelFile>) -> Option<OwnModelFile> {
    let root = Path::new(&file.path).parent()?.parent()?;
    let mut earlier = read(&root.join("analysis.json")).filter(|earlier| earlier.source_sha256 == file.sha256)?;
    if let Some(own) = earlier.own_model_file.take().filter(|own| known.is_none() || own.files.is_some()) {
        *known = Some(own);
    }
    read_from(earlier, root)
}
/// `Analysis::own_model_file` of a check that read an app copy; `None` for one that read the user's file itself.
pub(crate) fn of_check(analysis: &crate::service::Analysis) -> Option<OwnModelFile> {
    if !app_copy(Path::new(&analysis.source_original)) {
        return None;
    }
    let read = analysis.source_files.iter().flatten().find(|file| file.relative.is_empty())?;
    behind_copy(OwnModelFile { path: analysis.source_original.clone(), sha256: read.sha256.clone(), files: None })
}
/// The user's model file behind the check saved in the folder `root`, with the checksum it had then.
pub(crate) fn behind_check(root: &Path) -> Option<OwnModelFile> {
    let mut check = read(&root.join("analysis.json"))?;
    let written = check.own_model_file.take();
    if written.as_ref().is_some_and(|own| own.files.is_some()) {
        return written;
    }
    read_from(check, root).and_then(behind_copy).or(written)
}
/// The user's own model file, where it is proven to have other content than the file the project's
/// model was prepared from. A missing or unreadable file, one that is only online (`on_disk`), and one
/// the records do not tell, is `None`.
pub fn changed(project: &Project) -> Option<String> {
    changed_model(&behind_project(project)?)
}
/// `changed`, and the images outside the model file that the project's materials use, where they are
/// proven to have other content than the ones the model was prepared with; by the same rules, and only
/// while the model file itself can be read: only a check of that file takes the images in.
pub fn changes(project: &Project) -> Changes {
    behind_project(project).map(|own| Changes { model: changed_model(&own), images: changed_images(project, &own) }).unwrap_or_default()
}
/// The user's model file behind the project's preparation, at the place the project names now.
fn behind_project(project: &Project) -> Option<OwnModelFile> {
    #[derive(Deserialize)]
    struct Report {
        analysis_path: String,
    }
    if project.model_input_mode == ModelInputMode::Prepared || project.preparation_report.is_empty() {
        return None;
    }
    let report = Path::new(&project.preparation_report);
    let paths: Report = serde_json::from_slice(&fs::read(report).ok()?).ok()?;
    let analysis = asset_paths::resolve(&report.parent()?.join(paths.analysis_path)).ok()?;
    let mut own = behind_check(analysis.parent()?)?;
    // The same model at another place, chosen since then.
    let named = project.preparation_source.trim();
    if !named.is_empty() && !app_copy(Path::new(named)) {
        own.path = named.into();
    }
    Path::new(&own.path).is_absolute().then_some(own)
}
fn changed_model(own: &OwnModelFile) -> Option<String> {
    let path = Path::new(&own.path);
    (remembered_digest(path)? != own.sha256 || changed_buffer(path, own.files.as_deref().unwrap_or_default())).then(|| own.path.clone())
}
/// A `.gltf` keeps its shapes in a file beside it: other content there is another model.
fn changed_buffer(path: &Path, files: &[SourceProof]) -> bool {
    let (Some(buffers), Ok(path)) = (source::outside_files(path, source::Outside::Buffers), asset_paths::resolve(path)) else { return false };
    files.iter().filter(|file| buffers.contains(&provenance::original_path(&path, &file.relative)))
        .any(|file| remembered_digest(&provenance::original_path(&path, &file.relative)).is_some_and(|found| found != file.sha256))
}
fn changed_images(project: &Project, own: &OwnModelFile) -> Option<ChangedImages> {
    remembered_digest(Path::new(&own.path))?;
    // A preparation keeps each image it uses in its own folder, named by its content
    // (`material_textures.copy_image`). Images found beside the model that no material uses,
    // and an image chosen by hand from another place, are none of these.
    let used: BTreeSet<&str> = project.materials.values().filter_map(|material| material.textures.as_ref()).flat_map(BTreeMap::values)
        .map(Path::new).filter(|path| app_copy(path))
        .filter_map(|path| path.file_stem()?.to_str()?.rsplit_once('_')).map(|(_, sum)| sum).filter(|sum| sum.len() == 12).collect();
    let changed: BTreeSet<String> = own.files.iter().flatten()
        .filter(|file| file.sha256.get(..12).is_some_and(|sum| used.contains(sum)))
        .filter_map(|file| {
            let path = plain(&provenance::original_path(Path::new(&own.path), &file.relative));
            (remembered_digest(&path)? != file.sha256).then(|| path.to_string_lossy().into_owned())
        })
        .collect();
    (!changed.is_empty()).then(|| ChangedImages { count: changed.len(), files: changed.into_iter().take(MOST_IMAGES).collect() })
}
/// The path without `..`, by its text alone.
fn plain(path: &Path) -> PathBuf {
    path.components().fold(PathBuf::new(), |mut out, part| {
        match part {
            Component::ParentDir => { out.pop(); }
            Component::CurDir => {}
            other => out.push(other),
        }
        out
    })
}
/// Whether the file's data is on this disk. Reading a file that a cloud storage keeps online would
/// download it; its attributes tell without that (offline, recall on open, recall on data access).
fn on_disk(file: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        file.file_attributes() & (0x1000 | 0x4_0000 | 0x40_0000) == 0
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        true
    }
}
/// Files that a check did not read, because they are only online.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Unread {
    /// Their full paths, sorted; the first `MOST_UNREAD`.
    pub files: Vec<String>,
    /// How many there are.
    pub count: usize,
}
/// Unread files named in one answer.
pub const MOST_UNREAD: usize = 20;
/// How a check reads the files it compares.
pub(crate) enum Reads {
    /// Every file, each time, also one that has to be downloaded for it.
    All,
    /// For a check that nobody asked for: a file that is only online is left out and noted here, and a
    /// checksum is made again only when the file's size or modified time is another one.
    FromDisk(RefCell<BTreeSet<String>>),
}
impl Reads {
    pub(crate) fn from_disk() -> Self {
        Self::FromDisk(RefCell::default())
    }
    /// The file's checksum; `None` when it is left out.
    pub(crate) fn digest(&self, path: &Path) -> Option<Result<String>> {
        let Self::FromDisk(unread) = self else { return Some(digest(path)) };
        if fs::metadata(path).is_ok_and(|file| !on_disk(&file)) {
            unread.borrow_mut().insert(plain(path).to_string_lossy().into_owned());
            return None;
        }
        Some(remembered_digest(path).map_or_else(|| digest(path), Ok))
    }
    pub(crate) fn unread(self) -> Unread {
        let Self::FromDisk(unread) = self else { return Unread::default() };
        let unread = unread.into_inner();
        Unread { count: unread.len(), files: unread.into_iter().take(MOST_UNREAD).collect() }
    }
}
/// The file's checksum, made again only when its size or modified time is another one.
fn remembered_digest(path: &Path) -> Option<String> {
    type Known = HashMap<PathBuf, ((u64, SystemTime), String)>;
    static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);
    let stamp = || fs::metadata(path).ok().filter(|m| m.is_file() && on_disk(m)).and_then(|m| Some((m.len(), m.modified().ok()?)));
    let before = stamp()?;
    let known = || KNOWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((_, sum)) = known().get(path).filter(|(stamp, _)| *stamp == before) {
        return Some(sum.clone());
    }
    let sum = digest(path).ok()?;
    // Written to while it was read: neither the old content nor the new.
    if stamp()? != before {
        return None;
    }
    known().insert(path.into(), (before, sum.clone()));
    Some(sum)
}
