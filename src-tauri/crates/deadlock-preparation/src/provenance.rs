//! Geometry selections and dependency hashes bind a preparation receipt to its inputs.
use crate::{
    Result, digest, invalid,
    own_file::Reads,
    path_text,
    source::{self, ManifestEntry},
};
use deadlock_project::{
    PreparationOptions, Project,
    customization::{Face, Prop},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SourceProof {
    pub relative: String,
    pub sha256: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClothingSelection {
    pub source: String,
    pub mode: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_files: Vec<SourceProof>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PropSelection {
    #[serde(flatten)]
    pub choice: Prop,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_files: Vec<SourceProof>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GeometrySelection {
    pub props: Vec<Prop>,
    pub face: Option<Face>,
}
pub fn clothing_selection(project: &Project) -> Result<Option<ClothingSelection>> {
    if !project.customization.active() {
        return Ok(None);
    }
    let Some(clothing) = project
        .customization
        .clothing
        .as_ref()
        .filter(|c| c.enabled.unwrap_or(false))
    else {
        return Ok(None);
    };
    let text = clothing.source.as_deref().unwrap_or_default();
    Ok(Some(ClothingSelection {
        source: if text.trim().is_empty() {
            String::new()
        } else {
            path_text(&source::normalized_input(text)?)?
        },
        mode: clothing.mode.as_deref().unwrap_or("weighted").into(),
        source_files: vec![],
    }))
}
pub fn customization_selection(project: &Project) -> Result<GeometrySelection> {
    let mut props = deadlock_model::equipment::selected_props(&project.customization)
        .map_err(|e| invalid(e.to_string()))?;
    for prop in &mut props {
        let text = prop.source.as_deref().unwrap_or_default();
        prop.source = Some(if text.trim().is_empty() {
            String::new()
        } else {
            path_text(&source::normalized_input(text)?)?
        });
        prop.translation = Some(prop.translation.unwrap_or([0.; 3]));
        prop.rotation = Some(prop.rotation.unwrap_or([0.; 3]));
        prop.scale = Some(prop.scale.unwrap_or(1.));
        prop.enabled = Some(true);
    }
    let face = deadlock_model::equipment::face_selection(&project.customization)
        .map_err(|e| invalid(e.to_string()))?
        .map(|f| Face {
            enabled: Some(true),
            mode: Some("static".into()),
            weights: Some(f.weights.unwrap_or_default()),
            ..Default::default()
        });
    Ok(GeometrySelection { props, face })
}
pub(crate) fn original_path(source: &Path, relative: &str) -> PathBuf {
    if relative.is_empty() {
        source.to_owned()
    } else {
        source.parent().unwrap_or(Path::new(".")).join(relative)
    }
}
/// The files outside `source` that it names (`source::outside_files`), with their checksums now; one that is not there is left out.
pub(crate) fn outside_proof(source: &Path, which: source::Outside, cancel: &deadlock_core::CancellationToken) -> Result<Option<Vec<SourceProof>>> {
    let Some(files) = source::outside_files(source, which) else { return Ok(None) };
    let source = deadlock_project::asset_paths::resolve(source)?;
    let parent = source.parent().ok_or_else(|| invalid("Source has no parent directory."))?;
    let mut proof = vec![];
    for file in files.iter().filter(|file| file.is_file()) {
        proof.push(SourceProof { relative: relative_path(file, parent)?, sha256: deadlock_core::safety::digest_with_cancel(file, cancel)? });
    }
    Ok(Some(proof))
}
/// The pictures outside a model that is no glTF, with their checksums: those its staged copy was made with
/// (`source_proof`), and those an FBX names by their whole path (`source::whole_path_pictures`).
pub(crate) fn picture_proof(source: &Path, staged: &Path, cancel: &deadlock_core::CancellationToken) -> Result<Vec<SourceProof>> {
    let mut proof = source_proof(source, staged)?;
    proof.retain(|file| !file.relative.is_empty());
    for path in source::whole_path_pictures(source, cancel)? {
        proof.push(SourceProof { relative: path_text(&path)?, sha256: deadlock_core::safety::digest_with_cancel(&path, cancel)? });
    }
    proof.sort_by(|a, b| a.relative.cmp(&b.relative));
    proof.dedup();
    Ok(proof)
}
/// A file that the check of a model reads (the model, the garment, the gun file or a prop) and the files outside it that were read: those of its staged copy (`source_proof`), and the pictures an
/// FBX names by their whole path. One of these that cannot be read is left out: Blender does without it, and so does the check.
pub(crate) fn model_proof(source: &Path, staged: &Path, cancel: &deadlock_core::CancellationToken) -> Result<Vec<SourceProof>> {
    let mut proof = source_proof(source, staged)?;
    let place = |path: &Path| deadlock_project::asset_paths::resolve(path).unwrap_or_else(|_| path.into());
    let mut known: std::collections::BTreeSet<PathBuf> = proof.iter().map(|file| place(&original_path(source, &file.relative))).collect();
    for path in source::whole_path_pictures(source, cancel)? {
        if !known.insert(place(&path)) {
            continue;
        }
        if let Ok(sha256) = deadlock_core::safety::digest_with_cancel(&path, cancel) {
            proof.push(SourceProof { relative: path_text(&path)?, sha256 });
        }
        cancel.check()?;
    }
    Ok(proof)
}
/// Whether a stamp tells the files outside `source`, or there are none to tell: only then is what it stands for used again
/// where the user asks for it to be made.
pub(crate) fn outside_known(source: &Path, which: source::Outside, saved: Option<&[SourceProof]>) -> bool {
    saved.is_some() || source::outside_files(source, which).is_none_or(|files| files.is_empty())
}
/// Whether every file outside `source` still has the checksum it had when the stamp was written. `None`: the stamp does not
/// tell them (an earlier version of the app wrote it), so nothing is known against it.
pub(crate) fn outside_unchanged(source: &Path, saved: Option<&[SourceProof]>, cancel: &deadlock_core::CancellationToken) -> Result<bool> {
    outside_unchanged_by(source, saved, &|path| Some(deadlock_core::safety::digest_with_cancel(path, cancel).map_err(Into::into)), cancel)
}
/// `outside_unchanged` with the checksums that `digests` tells.
pub(crate) fn outside_unchanged_by(source: &Path, saved: Option<&[SourceProof]>, digests: crate::row_state::Digests, cancel: &deadlock_core::CancellationToken) -> Result<bool> {
    for file in saved.unwrap_or_default() {
        let path = original_path(source, &file.relative);
        let same = path.is_file() && crate::row_state::same(&path, &file.sha256, digests).unwrap_or(false);
        cancel.check()?;
        if !same {
            return Ok(false);
        }
    }
    Ok(true)
}
/// What to do when a file the model was prepared from is not the one checked.
pub const CHECK_AGAIN: &str = "On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.";
/// The first words when the garment's or a prop's file is no longer chosen, or is now another kind of file (the prop's number follows).
pub const GARMENT_REPLACED: &str = "A file the model was prepared from is no longer chosen, or is now another kind of file (the file of the added garment)";
pub const PROP_REPLACED: &str = "A file the model was prepared from is no longer chosen, or is now another kind of file (the file of attached prop ";
/// The first words when a file the model was prepared from is another one now, or is not there any more (its path follows).
pub const SOURCE_FILE_CHANGED: &str = "A file the model was prepared from changed since the model was checked";
pub const SOURCE_FILE_GONE: &str = "A file the model was prepared from is not where it was when the model was checked";
/// The same for the gun file, or a file it uses.
pub const GUN_FILE_CHANGED: &str = "The gun file changed since the model was checked";
pub const GUN_FILE_GONE: &str = "The gun file is not where it was when the model was checked";
/// What to do about one that is not there: put back, it is the file that was checked.
pub const PUT_BACK: &str = "Put it back, or choose it again. If you choose it again, click Load and check only on Prepare model (under Model file & orientation), then click Prepare model.";
pub fn verify_files(source: &str, old_source: &str, files: &[SourceProof], of: Of) -> Result<()> {
    verify_read(source, old_source, files, &Reads::All).map_err(|other| other.refusal(of))
}
/// What `verify_read` found: another choice, or the first file that is not the one checked or is not there.
enum Other {
    Choice,
    File(PathBuf),
    Gone(PathBuf),
}
impl Other {
    fn refusal(self, of: Of) -> crate::Error {
        invalid(match (self, of) {
            (Self::Choice, Of::Garment) => format!("{GARMENT_REPLACED}. {CHECK_AGAIN}"),
            (Self::Choice, Of::Prop(number)) => format!("{PROP_REPLACED}{number}). {CHECK_AGAIN}"),
            (Self::File(path), Of::Garment) => format!("{SOURCE_FILE_CHANGED}: {} (a file of the added garment). {CHECK_AGAIN}", path.display()),
            (Self::File(path), Of::Prop(number)) => format!("{SOURCE_FILE_CHANGED}: {} (a file of attached prop {number}). {CHECK_AGAIN}", path.display()),
            (Self::Gone(path), Of::Garment) => format!("{SOURCE_FILE_GONE}: {} (a file of the added garment). {PUT_BACK}", path.display()),
            (Self::Gone(path), Of::Prop(number)) => format!("{SOURCE_FILE_GONE}: {} (a file of attached prop {number}). {PUT_BACK}", path.display()),
        })
    }
}
/// What a file belongs to: the garment, or a prop with its number on the page (`prop_numbers`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of {
    Garment,
    Prop(usize),
}
/// The numbers of the props in use as the page counts them: a prop that is switched off counts too.
pub fn prop_numbers(project: &Project) -> Vec<usize> {
    let props = project.customization.equipment.as_ref().and_then(|e| e.props.as_deref()).unwrap_or_default();
    (1..).zip(props).filter(|(_, prop)| prop.enabled.unwrap_or(true)).map(|(number, _)| number).collect()
}
/// `verify_files` for the files that `reads` takes.
fn verify_read(source: &str, old_source: &str, files: &[SourceProof], reads: &Reads) -> std::result::Result<(), Other> {
    if source.is_empty()
        || source::suffix(Path::new(source)) != source::suffix(Path::new(old_source))
    {
        return Err(Other::Choice);
    }
    for entry in files {
        let path = original_path(Path::new(source), &entry.relative);
        if reads.digest(&path).is_some_and(|found| found.ok().as_deref() != Some(entry.sha256.as_str())) {
            return Err(if fs::metadata(&path).is_err() { Other::Gone(path) } else { Other::File(path) });
        }
    }
    Ok(())
}
pub fn check_clothing_selection(
    project: &Project,
    record: Option<&ClothingSelection>,
) -> Result<()> {
    check_clothing_read(project, record, &Reads::All)
}
pub(crate) fn check_clothing_read(project: &Project, record: Option<&ClothingSelection>, reads: &Reads) -> Result<()> {
    let current = clothing_selection(project)?;
    match (current, record) {
        (None, None) => Ok(()),
        (Some(now), Some(old)) if now.mode == old.mode => {
            if !old.source_files.is_empty() {
                verify_read(&now.source, &old.source, &old.source_files, reads).map_err(|other| other.refusal(Of::Garment))
            } else if &now == old {
                Ok(())
            } else {
                Err(invalid(
                    "Clothing selection changed. Import and prepare the garment again.",
                ))
            }
        }
        _ => Err(invalid(
            "Clothing selection changed. Import and prepare the garment again.",
        )),
    }
}
/// The Gun tab's gun file (`options.weapon_source`) and the SHA-256 of the
/// original file and its textures when it was inspected.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WeaponFileSelection {
    pub source: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_files: Vec<SourceProof>,
}
pub fn weapon_file_selection(options: &PreparationOptions) -> Result<Option<WeaponFileSelection>> {
    let text = match options.values.get("weapon_source") {
        None | Some(serde_json::Value::Null) => return Ok(None),
        Some(value) => value.as_str().ok_or_else(|| invalid("The gun file must be a file path. Choose it again in the Gun tab."))?,
    };
    if text.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(WeaponFileSelection { source: path_text(&source::normalized_input(text)?)?, source_files: vec![] }))
}
/// A changed, moved-and-edited or removed gun file invalidates the preparation
/// like a changed character source: inspect again.
pub fn check_weapon_file_selection(options: &PreparationOptions, record: Option<&WeaponFileSelection>) -> Result<()> {
    check_weapon_file_read(options, record, &Reads::All)
}
pub(crate) fn check_weapon_file_read(options: &PreparationOptions, record: Option<&WeaponFileSelection>, reads: &Reads) -> Result<()> {
    let changed = || invalid("The gun file changed since the model was checked. On Prepare model, click Load and check only (under Model file & orientation), then prepare the model again.");
    match (weapon_file_selection(options)?, record) {
        (None, None) => Ok(()),
        (Some(now), Some(old)) if !old.source_files.is_empty() => {
            verify_read(&now.source, &old.source, &old.source_files, reads).map_err(|other| match other {
                Other::Choice => changed(),
                Other::File(path) => invalid(format!("The gun file changed since the model was checked: {}. On Prepare model, click Load and check only (under Model file & orientation), then prepare the model again.", path.display())),
                Other::Gone(path) => invalid(format!("The gun file is not where it was when the model was checked: {}. Put it back, or choose it again. If you choose it again, click Load and check only on Prepare model (under Model file & orientation), then prepare the model again.", path.display())),
            })
        }
        _ => Err(changed()),
    }
}
fn relative_path(path: &Path, parent: &Path) -> Result<String> {
    if let Ok(relative) = path.strip_prefix(parent) {
        return path_text(relative);
    }
    let left: Vec<_> = path.components().collect();
    let right: Vec<_> = parent.components().collect();
    let common = left.iter().zip(&right).take_while(|(a, b)| a == b).count();
    if common == 0 {
        return path_text(path);
    }
    let mut result = PathBuf::new();
    for _ in common..right.len() {
        result.push("..");
    }
    for c in &left[common..] {
        result.push(c.as_os_str());
    }
    path_text(&result)
}
pub fn source_proof(original: &Path, staged: &Path) -> Result<Vec<SourceProof>> {
    let manifest: Vec<ManifestEntry> = serde_json::from_slice(&fs::read(
        staged
            .parent()
            .ok_or_else(|| invalid("Staged source has no parent."))?
            .join("source-manifest.json"),
    )?)?;
    let filename = original
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or_else(|| invalid("Source filename cannot be encoded."))?;
    let mut files = Vec::new();
    for entry in manifest {
        // An image staged under a shorter path is proved at its own place.
        let relative = entry.found.or(entry.origin).unwrap_or(entry.relative);
        files.push(SourceProof {
            relative: if relative == filename {
                String::new()
            } else {
                relative
            },
            sha256: entry.original_sha256.unwrap_or(entry.sha256),
        });
        for image in entry.packed_images.unwrap_or_default() {
            if image.origin == "already-packed" {
                continue;
            }
            files.push(SourceProof {
                relative: relative_path(Path::new(&image.origin), original.parent().unwrap())?,
                sha256: image.sha256,
            });
        }
    }
    Ok(files)
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PropRecord {
    pub selection: PropSelection,
    pub source: String,
    pub source_sha256: String,
    pub analysis: crate::service::Inspection,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct GeometryRecord {
    #[serde(default)]
    pub props: Vec<PropRecord>,
    pub face: Option<Face>,
}
/// At conversion: the attached props are part of the checked geometry, so a change needs a new check.
pub const PROPS_CHANGED: &str = "The attached props changed since the model was checked. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.";
/// At conversion: the project names another model file than the one that was checked.
pub const MODEL_FILE_NOT_CHECKED: &str = "The model file changed since the model was checked. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.";
/// Before a conversion: whether the project names a model file proven to be another one than
/// `analysis` checked: at another place and with other content. The app's own copies, which
/// Blender can write in more than one form, and a file that cannot be read prove nothing.
pub(crate) fn not_the_checked_file(project: &Project, analysis: &crate::service::Analysis) -> bool {
    let (now, checked) = (Path::new(project.preparation_source.trim()), Path::new(&analysis.source_original));
    use crate::own_file::app_copy;
    let Some(proof) = analysis.source_files.iter().flatten().find(|file| file.relative.is_empty()) else { return false };
    if now.as_os_str().is_empty() || app_copy(now) || app_copy(checked) {
        return false;
    }
    let place = |path: &Path| deadlock_project::asset_paths::resolve(path).map(|p| p.to_string_lossy().to_lowercase()).ok();
    place(now).is_some_and(|now| Some(now) != place(checked)) && digest(now).is_ok_and(|found| found != proof.sha256)
}
/// Before Analyze and Build: the prepared model was made with other attached props or another expression.
pub const PROPS_OR_EXPRESSION_CHANGED: &str = "The attached props or the expression changed since the model was prepared. Open Prepare model; if you changed the attached props, click Load and check only (under Model file & orientation) first; then click Prepare model.";
/// An attached prop recorded by an older version, without the proof of its files.
pub const PROPS_UNPROVED: &str = "The attached props were checked by an older version of the app, which kept no record of their files. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.";
/// The attached props against the record of the inspection (the expression is a choice of the
/// conversion and is not compared here).
pub fn check_prop_selection(project: &Project, record: &GeometryRecord) -> Result<()> {
    let current = customization_selection(project)?;
    if current.props.len() != record.props.len() {
        return Err(invalid(PROPS_CHANGED));
    }
    check_props(&current, &prop_numbers(project), record, PROPS_CHANGED, &Reads::All)
}
/// The attached props and the expression against a preparation receipt.
pub fn check_customization_selection(project: &Project, record: &GeometryRecord) -> Result<()> {
    check_customization_read(project, record, &Reads::All)
}
pub(crate) fn check_customization_read(project: &Project, record: &GeometryRecord, reads: &Reads) -> Result<()> {
    let current = customization_selection(project)?;
    if current.face != record.face || current.props.len() != record.props.len() {
        return Err(invalid(PROPS_OR_EXPRESSION_CHANGED));
    }
    check_props(&current, &prop_numbers(project), record, PROPS_OR_EXPRESSION_CHANGED, reads)
}
/// `numbers`: `prop_numbers`. `changed`: the refusal for a prop whose choices are no longer the recorded ones.
fn check_props(current: &GeometrySelection, numbers: &[usize], record: &GeometryRecord, changed: &str, reads: &Reads) -> Result<()> {
    for ((now, number), entry) in current.props.iter().zip(numbers).zip(&record.props) {
        let mut observed = now.clone();
        observed.source = None;
        let mut expected = entry.selection.choice.clone();
        expected.source = None;
        if observed != expected {
            return Err(invalid(changed));
        }
        if entry.selection.source_files.is_empty() {
            return Err(invalid(PROPS_UNPROVED));
        }
        verify_read(
            now.source.as_deref().unwrap_or_default(),
            entry.selection.choice.source.as_deref().unwrap_or_default(),
            &entry.selection.source_files,
            reads,
        )
        .map_err(|other| other.refusal(Of::Prop(*number)))?;
    }
    Ok(())
}
