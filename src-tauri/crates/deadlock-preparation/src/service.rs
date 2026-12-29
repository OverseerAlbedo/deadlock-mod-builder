//! Hash-bound import, prepare, correction, resume and handoff workflow.
use crate::{
    Result,
    algorithms::{self, Bone, Suggestions},
    blender::{BlenderBridge, Request},
    digest, invalid,
    own_file::Reads,
    path_text,
    provenance::{self, ClothingSelection, GeometryRecord, PropRecord, PropSelection},
    source, write_json, secondary_bones,
};
use deadlock_project::{MaterialChoices, ModelInputMode, PreparationOptions, Project, asset_paths};
use deadlock_skeleton::{
    Skeleton,
    export::{self, PreparedReport},
    transforms::{self, PreparedBone, ScaleAudit},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
pub const REST_POLICY: &str = "anatomical-rest-alignment-v1";
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeshInfo {
    pub name: String,
    pub vertices: u64,
    pub polygons: u64,
    pub materials: Vec<String>,
    pub disconnected_components: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Morph {
    pub name: String,
    pub mesh: String,
    pub shape: String,
    /// The shape key is on one of the model file's own meshes (not a clothing or gun-file mesh
    /// joined later), so an expression can be baked from it. None in analyses saved before the
    /// mark: every listed key is offered then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<bool>,
    /// Per bone, the share of what the key moves down that the bone carries (each point counted
    /// by how far it moves; bones carrying 0.01 or more; `made_mouth.py`). Absent in analyses
    /// saved before the measure and for keys that move nothing down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub down_weights: Option<std::collections::BTreeMap<String, f64>>,
    /// The panel of the model's MMD morph list the key is filed under (`brows`, `eyes`, `mouth` or
    /// `other`; `source_helpers.morph_panels`), read from MMD Tools' saved data. Absent for other
    /// models and in analyses saved before: the Shape keys tab then groups the key by its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Inspection {
    pub armatures: u32,
    pub bones: Vec<Bone>,
    pub vertices: u64,
    pub bounds: [[f64; 3]; 2],
    pub meshes: Vec<MeshInfo>,
    pub morphs: Vec<Morph>,
    pub weighted_bones: Vec<String>,
    pub suggested_mode: ModelInputMode,
    pub humanoid: serde_json::Value,
    #[serde(default)]
    pub source_helpers: Vec<serde_json::Value>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub status: String,
    /// Which scene objects were kept, set aside or repaired, and why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<serde_json::Value>,
    /// Objects in the source that look like a held gun.
    #[serde(default)]
    pub weapons: Vec<crate::weapon::Candidate>,
    /// Result of adding breast bones for breast motion, when requested.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breast_bones: Option<serde_json::Value>,
    /// The model's joint graph, when asked for (`sheets::automatic`); read
    /// once to plan the sheets and never stored.
    #[serde(default, skip_serializing)]
    pub sheet_graph: Option<crate::sheets::Graph>,
    /// Result of re-hanging flat sheets, when a plan was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet_rehang: Option<serde_json::Value>,
    /// The gun file's objects added to the scene, and the bone holding them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_file: Option<serde_json::Value>,
    /// The character meshes carry bone weights but the file has no skeleton
    /// (worker.py `missing_skeleton`); absent in every other case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing_skeleton: Option<MissingSkeleton>,
}
/// `worker.py MISSING_SKELETON_POLICY`.
pub const MISSING_SKELETON_POLICY: &str = "missing-skeleton-v1";
/// Bone weights without their skeleton: the armature was deleted or never
/// saved with the mesh, so the file is treated as a model without a skeleton.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MissingSkeleton {
    /// `missing-skeleton-v1`.
    pub policy: String,
    /// Vertex groups that carry weights on the kept character meshes.
    pub groups: u32,
    /// The kept character meshes with weights (or an armature modifier without its object).
    pub meshes: Vec<String>,
    /// An armature modifier without its object was on one of them.
    pub modifier: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceInput {
    pub received: String,
    pub resolved: String,
    pub cwd: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClothingRecord {
    pub selection: ClothingSelection,
    pub source: String,
    pub source_sha256: String,
}
/// The gun file of an inspection: the user's file with its hashes, the staged
/// copy Blender reads, and the bone that holds the gun.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WeaponFileRecord {
    pub selection: provenance::WeaponFileSelection,
    pub source: String,
    pub source_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand: Option<String>,
    /// The left hand, which holds the second gun of a pair.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_hand: Option<String>,
}
impl WeaponFileRecord {
    pub fn request(&self) -> crate::weapon::GunFile {
        crate::weapon::GunFile { source: self.source.clone(), hand: self.hand.clone(), left_hand: self.left_hand.clone() }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Analysis {
    pub source: String,
    pub source_sha256: String,
    pub source_original: String,
    /// The user's model file (`relative` empty) and the files beside it that
    /// went into the model, with their checksums: the same for every check of
    /// the same files, unlike `source_sha256`, the workspace copy's, which
    /// Blender can write in more than one form. Absent where the staging
    /// record cannot be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_files: Option<Vec<provenance::SourceProof>>,
    /// For a check of the app's own copy of an earlier check: the user's model file
    /// behind that copy. Absent where the check read the user's file itself
    /// (`source_original`) and where the earlier check does not tell it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_model_file: Option<crate::own_file::OwnModelFile>,
    pub source_input: SourceInput,
    pub root: String,
    pub target_model: String,
    pub target_sha256: String,
    pub target_skeleton: Skeleton,
    pub target: Vec<PreparedBone>,
    pub target_scale_audit: ScaleAudit,
    pub analysis: Inspection,
    pub suggestions: Suggestions,
    pub rotation: [f64; 3],
    #[serde(default)]
    pub geometry_customization: GeometryRecord,
    pub clothing: Option<ClothingRecord>,
    /// The original model's gun (hero gun meshes, weapon bones, or a weapon model).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_reference: Option<crate::weapon::Reference>,
    /// Automatic gun choice for a fresh inspection (the user can change it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_suggestion: Option<crate::weapon::Choice>,
    /// Breast bones added in Blender; conversion repeats this request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breast_generation: Option<serde_json::Value>,
    /// Flat sheets re-hung in Blender (`sheets::Plan`); conversion repeats it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet_generation: Option<crate::sheets::Plan>,
    /// The Gun tab's gun file; conversion adds it the same way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_file: Option<WeaponFileRecord>,
    /// The choices this check read from the project (absent in a check of an
    /// earlier version, which did not write them down).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_with: Option<CheckedWith>,
}
/// The project's choices a check read, as they were stored (null: never chosen).
/// The gun file, clothing and props of a check have their own records.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CheckedWith {
    #[serde(default)]
    pub scene: serde_json::Value,
    #[serde(default)]
    pub breast_motion: serde_json::Value,
    pub mode: ModelInputMode,
    /// The orientation asked for; `Analysis::rotation` is the one used (a model
    /// lying down is turned upright by itself, before the turn asked for).
    pub rotation: [f64; 3],
}
/// What a saved preparation was made with, for the page that opens it again: the
/// project may hold other choices by now. Only what its files hold.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MadeWith {
    /// The conversion's options, as the page sent them.
    pub options: PreparationOptions,
    /// The preparation mode of the conversion.
    pub mode: ModelInputMode,
    /// The model file as the user chose it, and its orientation.
    pub source: String,
    pub rotation: [f64; 3],
    /// The orientation the check was asked for, zeros for none; also for a check of an earlier version (`asked_of`).
    #[serde(default)]
    pub asked_turn: [f64; 3],
    /// Absent for a check of an earlier version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_with: Option<CheckedWith>,
    /// As in `PreparationResult::mouth_kept`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mouth_kept: bool,
    /// The expression the conversion baked into the model (absent without one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<deadlock_project::customization::Face>,
}
impl MadeWith {
    pub fn of(analysis: &Analysis, receipt: &Receipt) -> Self {
        Self {
            options: receipt.options.clone(),
            // A character is only converted in the mode its check found (`review_issues`).
            mode: if receipt.prepared.rest_alignment.policy == crate::weapon::POLICY { ModelInputMode::Weapon } else { analysis.analysis.suggested_mode },
            source: analysis.source_original.clone(),
            rotation: analysis.rotation,
            asked_turn: asked_of(Path::new(&analysis.root), analysis.checked_with.as_ref(), analysis.rotation, &analysis.analysis.warnings),
            checked_with: analysis.checked_with.clone(),
            mouth_kept: mouth_kept(&receipt.prepared.algorithm_audits),
            expression: receipt.geometry_customization.face.clone(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyAudit {
    pub policy: String,
    #[serde(flatten)]
    pub values: BTreeMap<String, serde_json::Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparedResponse {
    pub status: String,
    pub meshes: Vec<export::PreparedMesh>,
    pub materials: BTreeMap<String, MaterialChoices>,
    pub warnings: Vec<String>,
    pub blend: String,
    pub target: Vec<PreparedBone>,
    pub rest_alignment: PolicyAudit,
    #[serde(flatten)]
    pub algorithm_audits: BTreeMap<String, serde_json::Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationReceipt {
    pub target_scale_audit: ScaleAudit,
    #[serde(flatten)]
    pub audits: BTreeMap<String, serde_json::Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Receipt {
    #[serde(flatten)]
    pub prepared: PreparedResponse,
    pub export_validation: ValidationReceipt,
    pub target_model: String,
    pub target_sha256: String,
    pub analysis_path: String,
    pub options: PreparationOptions,
    pub dmx_sha256: String,
    pub blender_operation_completed: bool,
    pub native_compiler_validated: bool,
    pub in_game_validated: bool,
    pub clothing_selection: Option<ClothingSelection>,
    #[serde(default)]
    pub geometry_customization: GeometryRecord,
    #[serde(default)]
    pub attached_prop_meshes: Vec<String>,
    /// The gun file (path and hashes) this preparation used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_file_selection: Option<provenance::WeaponFileSelection>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparationResult {
    pub dmx: String,
    pub blend: String,
    pub report: String,
    pub textures: String,
    pub target_model: String,
    pub warnings: Vec<String>,
    /// Model fitting -> Leg joints as this conversion measured it (Preserve source
    /// proportions only): the choice, the body scale, the thigh and shin length
    /// scales and the inches between the model's joints and the hero's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leg_fit: Option<serde_json::Value>,
    /// Model fitting → Preserve source proportions, own arms as this conversion
    /// made them (absent without them): the width between the model's own
    /// shoulders and the hero's, and how many kept moving parts hang from the
    /// own arms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_arms: Option<OwnArmsSummary>,
    /// Why this conversion fitted the arms to the hero although the model's own
    /// arms were chosen (absent when they were made or not chosen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_arms_fallback: Option<OwnArmsFallback>,
    /// Face in the game: where this conversion put the model's eyes against the hero's eye
    /// bones (absent without the face following the hero or without eye points).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face_reach: Option<FaceReach>,
    /// Face in the game: a mouth shape key was chosen, but the lips already follow the jaw
    /// bone, so the model kept its weights and is the same for any jaw angle. Written only when true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mouth_kept: bool,
}
/// How far the model's eye points sit from the hero's eye bones after the fit (the farther
/// side, inches; `up_inches` above them, negative below). Receipt audit `face_reach`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct FaceReach {
    pub eyes_inches: f64,
    pub up_inches: f64,
    /// The Character size of this conversion in percent, only when it is not the
    /// automatic one, and how far the eyes would sit at the automatic size (absent
    /// when that could not be measured).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eyes_inches_at_100: Option<f64>,
}
impl FaceReach {
    /// Too far for the eyes and the blink to look right (`face_track::EYES_REACH_INCHES`).
    pub fn too_far(&self) -> bool {
        self.eyes_inches > crate::face_track::EYES_REACH_INCHES
    }
    /// The Character size that alone put the eyes too far: at the automatic size
    /// they would sit near enough.
    pub fn too_far_by_size(&self) -> Option<u32> {
        let near = self.eyes_inches_at_100.is_some_and(|inches| inches <= crate::face_track::EYES_REACH_INCHES);
        self.character_size.filter(|_| self.too_far() && near)
    }
}
fn face_reach(audits: &BTreeMap<String, serde_json::Value>) -> Option<FaceReach> {
    audits.get(FACE_REACH_AUDIT).and_then(|v| serde_json::from_value(v.clone()).ok())
}
/// Whether the mouth's receipt says that its weights were kept (`made_mouth.py add`).
fn mouth_kept(audits: &BTreeMap<String, serde_json::Value>) -> bool {
    audits.get(SHAPE_AUDITS[1].0).and_then(|mouth| mouth.get("kept")).and_then(serde_json::Value::as_bool) == Some(true)
}
/// The receipt audit with the `FaceReach`.
pub const FACE_REACH_AUDIT: &str = "face_reach";
/// The step of the second conversion of a far fit (`PreparationService::prepare`).
pub const PREPARE_AGAIN_STEP: &str = "Prepare geometry in Blender again: your character's eyes sit too far from the hero's";
/// The hero's eye and upper lid bones (`face::HERO_BONES`) among `target`.
fn hero_eye_bones(target: &[Bone]) -> std::collections::BTreeSet<String> {
    use crate::face::Part;
    [Part::EyeL, Part::EyeR, Part::LidL, Part::LidR].into_iter().filter_map(|part| crate::face::hero_bone(target, part)).collect()
}
/// The options of the second conversion of a far fit: `options` with the eye and
/// lid rows left out ("" in `face_bones`), the blink and the eyes the app moves
/// off, and the bone matches suggested again for that, as Fit & review does
/// when those rows are unticked (the bones that drove the hero's eyes and lids,
/// and what followed them there, follow the head again). Everything else stays.
pub fn eyes_left_out(analysis: &Analysis, options: &PreparationOptions) -> Result<PreparationOptions> {
    let target: Vec<Bone> = analysis.target.iter().map(Bone::from).collect();
    let eyes = hero_eye_bones(&target);
    let mut off = options.clone();
    let values = &mut off.values;
    let mut bones = values.get(crate::face::CHOSEN).and_then(|v| v.as_object()).cloned().unwrap_or_default();
    for part in ["eye_L", "eye_R", "lid_L", "lid_R"] {
        bones.insert(part.into(), "".into());
    }
    values.insert(crate::face::CHOSEN.into(), serde_json::Value::Object(bones));
    values.remove("face_blink");
    values.remove("face_blink_shape");
    if let Some(motion) = values.get_mut("face_motion").and_then(|v| v.as_object_mut()) {
        motion.remove("eyes_degrees");
    }
    let mut mapping = crate::following::map(&off, "mapping");
    let dropped: std::collections::BTreeSet<String> = mapping.iter().filter(|(_, hero)| eyes.contains(*hero)).map(|(name, _)| name.clone()).collect();
    mapping.retain(|name, _| !dropped.contains(name));
    let mut anchors = crate::following::map(&off, "mapping_anchors");
    anchors.retain(|name, _| !dropped.contains(name));
    off.values.insert("mapping".into(), serde_json::to_value(&mapping)?);
    off.values.insert("mapping_anchors".into(), serde_json::to_value(&anchors)?);
    // Every bone freed here gets a match again, also in a project whose own suggestions were not asked to be complete.
    let mut complete = off.clone();
    complete.values.insert("complete_mapping".into(), true.into());
    let suggested = crate::automap::suggest(&analysis.analysis.bones, &analysis.analysis.weighted_bones, &target, &complete)?;
    off.values.insert("mapping".into(), serde_json::to_value(&suggested.mapping)?);
    if let Some(assistance) = suggested.assistance {
        // The eyes and lids follow the head again, as before Face in the game: their own
        // motion is not reproduced, which is what this conversion is for, so the matches
        // it adds need no review of their own (the user reviewed the fit).
        let chosen = crate::following::map(options, "mapping_anchors");
        if assistance.anchors.keys().any(|name| !chosen.contains_key(name)) {
            off.values.insert("follow_motion_reviewed".into(), true.into());
        }
        off.values.insert("mapping_anchors".into(), serde_json::to_value(&assistance.anchors)?);
    }
    Ok(off)
}
/// The second conversion of a far fit as the user's: its receipt keeps the first
/// conversion's options (the user's own choices, as every check compares them
/// with the project's) and the first conversion's measure, so the page keeps
/// showing the far fit and a build leaves out the eyes and the blink
/// (`face_clips::played_options`). The first conversion's folder is removed.
fn far_fit(first: &PreparationResult, mut second: PreparationResult) -> Result<PreparationResult> {
    let kept: Receipt = load(Path::new(&first.report))?;
    let mut receipt: Receipt = load(Path::new(&second.report))?;
    receipt.options = kept.options;
    let mut measure = kept.prepared.algorithm_audits.get(FACE_REACH_AUDIT).cloned().ok_or_else(|| invalid("The first conversion's eyes measure is missing."))?;
    measure["eyes_left_out"] = true.into();
    receipt.prepared.algorithm_audits.insert(FACE_REACH_AUDIT.into(), measure);
    deadlock_core::safety::write_json_compact(Path::new(&second.report), &receipt)?;
    second.face_reach = first.face_reach;
    if let Some(folder) = Path::new(&first.report).parent().filter(|f| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("prepared-"))) {
        let _ = fs::remove_dir_all(folder);
    }
    Ok(second)
}
/// The accepted preparation's `FaceReach` (None without one, or for a prepared DMX).
pub fn prepared_face_reach(project: &Project) -> Option<FaceReach> {
    if project.model_input_mode == ModelInputMode::Prepared || project.preparation_report.is_empty() {
        return None;
    }
    let receipt: serde_json::Value = serde_json::from_slice(&fs::read(&project.preparation_report).ok()?).ok()?;
    receipt.get("face_reach").and_then(|v| serde_json::from_value(v.clone()).ok())
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnArmsFallback {
    pub reason: crate::own_arms::Fallback,
    /// What stopped them, in the app's words (only when they could not be made from the fitted model).
    #[serde(default)]
    pub detail: Option<String>,
    /// The Character size (percent) that alone kept the hands out of reach: at the
    /// automatic size they would reach (`own_arms::reaches_at_automatic_size`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_size: Option<u32>,
}
/// What stopped the own arms of the conversion before (`OwnArmsFallback`).
#[derive(Default)]
struct Stopped {
    detail: Option<String>,
    character_size: Option<u32>,
}
/// The receipt's own-arms fallback for the page.
fn own_arms_fallback(audits: &BTreeMap<String, serde_json::Value>) -> Option<OwnArmsFallback> {
    serde_json::from_value(audits.get(crate::own_arms::FALLBACK_AUDIT)?.clone()).ok()
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnArmsSummary {
    pub shoulders_inches: f64,
    pub hero_shoulders_inches: f64,
    pub parts_on_arms: usize,
}
/// The own arms of a prepared model for the page, from the receipt's audit and
/// the plan beside the report (None without them, or when the plan cannot be read).
fn own_arms_summary(audits: &BTreeMap<String, serde_json::Value>, report: &Path) -> Option<OwnArmsSummary> {
    let audit = audits.get(crate::own_arms::AUDIT)?;
    let plan: crate::own_arms::Plan = serde_json::from_slice(&fs::read(report.parent()?.join(crate::own_arms::FILE)).ok()?).ok()?;
    // The upper arm's twin (its hero name also behind one word, `own_arms::arm_bones`).
    let twin = |side: &str| plan.twins.iter().find(|t| t.hero == format!("arm_upper_{side}") || t.hero.ends_with(&format!("_arm_upper_{side}")));
    let (left, right) = (twin("L")?, twin("R")?);
    let width = |a: [f64; 3], b: [f64; 3]| ((0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt() * 10.).round() / 10.;
    Some(OwnArmsSummary {
        shoulders_inches: width(left.own_position, right.own_position),
        hero_shoulders_inches: width(left.hero_position, right.hero_position),
        parts_on_arms: audit.get("parts_on_arms").and_then(serde_json::Value::as_array).map_or(0, Vec::len),
    })
}
/// The receipt's Leg joints measurements for the page (without the joint positions).
fn leg_fit(audit: &PolicyAudit) -> Option<serde_json::Value> {
    let mut value = audit.values.get("leg_joint_fit")?.clone();
    if let Some(fields) = value.as_object_mut() {
        fields.remove("fitted");
        fields.remove("hero_joints");
    }
    Some(value)
}
fn load<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
/// The receipt of the project's accepted preparation; what stopped the read stays in the lines below the sentence.
/// What the check of a model says about the garment, the gun file and the props itself, before Blender reads the model.
pub const GARMENT_SIMULATED: &str = "New simulated cloth requires separately validated Source 2 simulation data. Choose clothing that follows the body.";
pub const GARMENT_IS_MODEL: &str = "The garment file is the same as the model file. Turn off Include an added garment if your model already has it.";
pub const GUN_IS_MODEL: &str = "The gun file is the character source itself. On Prepare model, clear Gun from another file (optional): the gun of your model is chosen once the model is checked.";
/// `number`: the prop's on the page (`provenance::prop_numbers`), here and below.
pub fn prop_without_bone(number: usize) -> String {
    format!("Choose an existing target bone for attached prop {number}.")
}
pub fn prop_is_model(number: usize) -> String {
    format!("The file of attached prop {number} is the whole character. Choose a separate rigid prop file.")
}
pub fn prop_not_rigid(number: usize) -> String {
    format!("Attached prop {number} must be rigid geometry without its own skeleton or shape keys.")
}
/// Such a sentence as an integrity error: its first line is the message the app shows.
fn refused(sentence: impl Into<String>) -> crate::Error {
    deadlock_core::CoreError::Integrity(sentence.into()).into()
}
fn project_receipt(path: &Path) -> Result<Receipt> {
    let raw = fs::read(path).map_err(|e| invalid(format!("{RECORD_MISSING}\n{}: {e}", path.display())))?;
    serde_json::from_slice(&raw).map_err(|e| invalid(format!("{RECORD_DAMAGED}\n{}: {e}", path.display())))
}
/// The check (`analysis.json`) that the preparation with the receipt `report` was made from: `analysis_path` as the receipt names it.
pub(crate) fn saved_check<T: serde::de::DeserializeOwned>(report: &Path, analysis_path: &str) -> Result<T> {
    let path = report.parent().unwrap_or(Path::new(".")).join(analysis_path);
    let missing = |e: &dyn std::fmt::Display| invalid(format!("{CHECK_MISSING}\n{}: {e}", path.display()));
    let path = asset_paths::resolve(&path).map_err(|e| missing(&e))?;
    serde_json::from_slice(&fs::read(&path).map_err(|e| missing(&e))?).map_err(|e| missing(&e))
}
fn same_hash(path: &Path, expected: &str, message: &str) -> Result<()> {
    if digest(path)? != expected {
        return Err(invalid(message));
    }
    Ok(())
}
/// The application supplies an already extracted, validated original skeleton
/// and its compiled file. This service never chooses a different hero implicitly.
#[derive(Clone)]
pub struct PreparationTimings {
    pub recorder: deadlock_core::TimingRecorder,
    pub parent_id: Option<String>,
}
pub struct PreparationService {
    pub project_root: PathBuf,
    pub bridge: BlenderBridge,
    pub timing: Option<PreparationTimings>,
    pub cancel: deadlock_core::CancellationToken,
    /// Measured from the decompiled original model by the application.
    pub weapon_reference: Option<crate::weapon::Reference>,
    /// The hero's arms in its own animations, read by the application, for the
    /// model's own arms (own_arms; only when that choice is on).
    pub arm_poses: Option<crate::own_arms::HeroPoses>,
    /// Why there are none (what the result says when the own arms need them).
    pub no_arm_poses: crate::own_arms::Fallback,
}
impl PreparationService {
    pub fn new(project_root: PathBuf, bridge: BlenderBridge) -> Self {
        Self {
            project_root,
            bridge,
            timing: None,
            cancel: deadlock_core::CancellationToken::new(),
            weapon_reference: None,
            arm_poses: None,
            no_arm_poses: crate::own_arms::Fallback::Poses,
        }
    }
    pub fn with_weapon_reference(mut self, reference: Option<crate::weapon::Reference>) -> Self {
        self.weapon_reference = reference;
        self
    }
    pub fn with_arm_poses(mut self, poses: Option<crate::own_arms::HeroPoses>) -> Self {
        self.arm_poses = poses;
        self
    }
    /// The hero's arms could not be read, for this reason.
    pub fn without_arm_poses(mut self, reason: crate::own_arms::Fallback) -> Self {
        (self.arm_poses, self.no_arm_poses) = (None, reason);
        self
    }
    pub fn with_cancel(mut self, cancel: deadlock_core::CancellationToken) -> Self {
        self.cancel = cancel;
        self
    }
    pub fn with_timing(
        mut self,
        recorder: deadlock_core::TimingRecorder,
        parent_id: Option<String>,
    ) -> Self {
        self.timing = Some(PreparationTimings {
            recorder,
            parent_id,
        });
        self
    }
    /// Copies a chosen file and what it uses into `folder`. A path there that is too long for Blender names the file.
    fn stage(&self, file: &str, folder: &Path, chosen: source::Chosen) -> Result<PathBuf> {
        source::stage_source_with_cancel(file, folder, Some(&self.bridge), &self.cancel).map_err(|error| match error {
            crate::Error::TooLong(long) => long.refusal(&chosen.file(), &chosen.used()).into(),
            error => error,
        })
    }
    fn step<T>(&self, name: &str, operation: impl FnOnce() -> Result<T>) -> Result<T> {
        self.step_or_retry(name, None, operation)
    }
    /// A step of a conversion that `prepare` converts once more when the
    /// model's own arms stop it: `retried` is that conversion's cell, and a
    /// step that fails after setting it ends as skipped, with the error, so
    /// the operation can still succeed.
    fn step_or_retry<T>(&self, name: &str, retried: Option<&std::cell::Cell<Option<crate::own_arms::Fallback>>>, operation: impl FnOnce() -> Result<T>) -> Result<T> {
        self.cancel.check()?;
        let operation = || {
            let result = operation()?;
            self.cancel.check()?;
            Ok(result)
        };
        let Some(timing) = &self.timing else {
            return operation();
        };
        let guard = timing
            .recorder
            .start_step(name, timing.parent_id.as_deref())?;
        match operation() {
            Ok(value) => {
                guard.success()?;
                Ok(value)
            }
            Err(error) => {
                let status = if matches!(
                    error,
                    crate::Error::Core(deadlock_core::CoreError::Cancelled)
                ) {
                    deadlock_core::TimingStatus::Cancelled
                } else if retried.is_some_and(|cell| cell.get().is_some()) {
                    deadlock_core::TimingStatus::Skipped
                } else {
                    deadlock_core::TimingStatus::Failed
                };
                guard.finish(status, Some(error.to_string()))?;
                Err(error)
            }
        }
    }

    pub fn inspect(
        &self,
        project: &Project,
        input: &str,
        rotation: [f64; 3],
        compiled: &Path,
        skeleton: Skeleton,
    ) -> Result<Analysis> {
        project.validate_action()?;
        let source = self.step("Validate preparation source", || {
            source::resolve_named(input, source::Chosen::Model)
        })?;
        let geometry = provenance::customization_selection(project)?;
        let clothing = provenance::clothing_selection(project)?;
        let garment = if let Some(c) = &clothing {
            if c.mode != "weighted" {
                return Err(refused(GARMENT_SIMULATED));
            }
            let garment = source::resolve_named(&c.source, source::Chosen::Garment)?;
            if garment == source {
                return Err(refused(GARMENT_IS_MODEL));
            }
            Some(garment)
        } else {
            None
        };
        let weapon_file = provenance::weapon_file_selection(&project.preparation_options)?;
        let gun = match &weapon_file {
            Some(selection) => {
                let gun = source::resolve_named(&selection.source, source::Chosen::Gun)?;
                if gun == source {
                    return Err(refused(GUN_IS_MODEL));
                }
                Some(gun)
            }
            None => None,
        };
        self.step("Verify Blender launch", || {
            crate::blender::validate(&self.bridge.executable, self.bridge.executor.as_ref())
        })?;
        let root = asset_paths::resolve(&self.project_root)?
            .join("humanoid_preparation")
            .join(uuid::Uuid::new_v4().simple().to_string());
        let local = self.step("Stage character source and dependencies", || {
            self.stage(input, &root.join("source"), source::Chosen::Model)
        })?;
        let clothing = if let (Some(mut selection), Some(garment)) = (clothing, garment) {
            let local = self.step("Stage fitted garment and dependencies", || {
                self.stage(&path_text(&garment)?, &root.join("clothing"), source::Chosen::Garment)
            })?;
            selection.source_files = provenance::model_proof(&garment, &local, &self.cancel)?;
            Some(ClothingRecord {
                selection,
                source: path_text(&local)?,
                source_sha256: digest(&local)?,
            })
        } else {
            None
        };
        let mut weapon_file = if let (Some(mut selection), Some(gun)) = (weapon_file, gun) {
            let local = self.step("Stage gun file and dependencies", || {
                self.stage(&path_text(&gun)?, &root.join("weapon-file"), source::Chosen::Gun)
            })?;
            selection.source_files = provenance::model_proof(&gun, &local, &self.cancel)?;
            Some(WeaponFileRecord {
                selection,
                source: path_text(&local)?,
                source_sha256: digest(&local)?,
                hand: None,
                left_hand: None,
            })
        } else {
            None
        };
        let (target, target_scale_audit) = self.step("Derive exact target binds", || {
            transforms::prepare_target(&skeleton).map_err(|e| invalid(e.to_string()))
        })?;
        let mut props = Vec::new();
        let prop_numbers = provenance::prop_numbers(project);
        for (index, prop) in geometry.props.into_iter().enumerate() {
            if !target
                .iter()
                .any(|b| Some(b.name.as_str()) == prop.bone.as_deref())
            {
                return Err(refused(prop_without_bone(prop_numbers[index])));
            }
            let prop_source = source::resolve_named(prop.source.as_deref().unwrap_or_default(), source::Chosen::Prop(prop_numbers[index]))?;
            if prop_source == source {
                return Err(refused(prop_is_model(prop_numbers[index])));
            }
            let local = self.step(
                &format!("Stage rigid prop {} and dependencies", index + 1),
                || {
                    self.stage(&path_text(&prop_source)?, &root.join("props").join(index.to_string()), source::Chosen::Prop(prop_numbers[index]))
                },
            )?;
            let info: Inspection = self.step(
                &format!("Inspect rigid prop {} in Blender", index + 1),
                || {
                    self.bridge.inspect(
                        &local,
                        &local.parent().unwrap().join("analysis"),
                        [0.; 3],
                        None,
                        None,
                        None,
                    )
                },
            )?;
            if !info.bones.is_empty() || !info.morphs.is_empty() {
                return Err(refused(prop_not_rigid(prop_numbers[index])));
            }
            props.push(PropRecord {
                selection: PropSelection {
                    choice: prop,
                    mode: Some("rigid".into()),
                    source_files: provenance::model_proof(&prop_source, &local, &self.cancel)?,
                },
                source: path_text(&local)?,
                source_sha256: digest(&local)?,
                // A rigid prop's leftover vertex groups are not a missing character skeleton.
                analysis: Inspection { missing_skeleton: None, ..info },
            });
        }
        let weapon_model = project.model_input_mode == ModelInputMode::Weapon;
        let mut inputs = crate::blender::InspectInputs {
            garment: clothing.as_ref().map(|c| PathBuf::from(&c.source)),
            scene: project.preparation_options.values.get("scene").cloned(),
            weapon_model,
            sheet_graph: crate::sheets::automatic() && !weapon_model,
            // Face in the game: whether the lips follow the jaw, measured only where it is offered.
            face_lips: !weapon_model && crate::face_track::moves_hero(&project.original_model),
            ..Default::default()
        };
        let chosen = |key: &str| project.preparation_options.values.get(key).cloned().unwrap_or_default();
        let checked_with = Some(CheckedWith { scene: chosen("scene"), breast_motion: chosen("breast_motion"), mode: project.model_input_mode, rotation });
        let mut rotation = rotation;
        let mut info: Inspection = self.step("Inspect source geometry in Blender", || {
            self.bridge.inspect_with(&local, &root.join("analysis"), rotation, &inputs)
        })?;
        // Sources exported lying down (Y-up without axis conversion, or on
        // their side) are turned upright automatically, before a rotation the
        // user chose that leaves them lying. Recognition is repeated on the
        // turned source.
        if !info.bones.is_empty() {
            let found = if rotation == [0.; 3] {
                let named = crate::automap::roles(&info.bones, &info.weighted_bones, &Default::default())?;
                crate::structure::orientation(&info.bones, &info.weighted_bones, &named.roles).map(|turn| turn.rotation)
            } else {
                crate::structure::upright_under(&info.bones, &info.weighted_bones, rotation)?
            };
            if let Some(turn) = found {
                rotation = turn;
                info = self.step("Inspect upright source geometry in Blender", || {
                    self.bridge.inspect_with(&local, &root.join("analysis-upright"), rotation, &inputs)
                })?;
                info.warnings.push(format!(
                    "The source was not standing upright, so it was rotated {}° (X, Y, Z) before inspection. Check the mapping preview; set Model orientation yourself (under Model file & orientation) to override this.",
                    rotation.iter().map(|v| format!("{v}")).collect::<Vec<_>>().join(", ")
                ));
            }
        }
        // Flat sheets of loose bones tied by joints: Blender re-hangs them into
        // columns along the joints, and conversion repeats the same plan. The
        // user's file is never changed. Only while `sheets::automatic` is on.
        let mut sheet_generation = None;
        let graph = info.sheet_graph.take().filter(|_| inputs.sheet_graph);
        if let Some(plan) = graph.and_then(|graph| crate::sheets::plan(&graph, &info.bones)) {
            inputs.sheet_graph = false;
            inputs.sheets = Some(serde_json::to_value(&plan)?);
            let rehung: Inspection = self.step("Hang cloth sheets along their joints in Blender", || {
                self.bridge.inspect_with(&local, &root.join("analysis-sheets"), rotation, &inputs)
            })?;
            let warnings = info.warnings.clone();
            info = Inspection { warnings, ..rehung };
            sheet_generation = Some(plan);
        }
        inputs.sheet_graph = false;
        // Breast motion on a rig without breast bones: Blender adds them where
        // the chest has breasts (a flat chest gets none), and conversion repeats
        // the same request. The user's file is never changed.
        let mut breast_generation = None;
        if project.preparation_options.values.get("breast_motion").and_then(|v| v.as_bool()) == Some(true)
            && !info.bones.is_empty()
        {
            let named = crate::automap::roles(&info.bones, &info.weighted_bones, &Default::default())?;
            let existing = secondary_bones::breast_named_bones(&info.bones, &info.weighted_bones);
            // A project that already uses added breast bones on a rig with its own
            // Chest_L / Chest_R pair keeps them, decided and requested as before,
            // until the user switches (Prepare model's check results suggest it).
            let earlier = secondary_bones::earlier_generation(&info.bones, &info.weighted_bones, &named.roles, &project.preparation_options);
            // The wider detection's breasts never stop a project that already
            // uses added breast bones from getting them again.
            let wider = crate::wider_detection::switched_on() && !secondary_bones::uses_generated_breasts(&project.preparation_options);
            let found = secondary_bones::breast_bones_switched(&info.bones, &info.weighted_bones, &named.roles, !earlier, wider);
            if found.is_empty() && !existing.is_empty() {
                // Breast bones that carry other parts (a ribbon or cape strip) are
                // not single breasts, but the rig has them: never add more.
                info.breast_bones = Some(serde_json::json!({
                    "policy": "generated-breast-bones-v1", "status": "present",
                    "reason": format!("this rig already has breast bones ({}).", existing.join(", ")),
                }));
            } else if found.is_empty() {
                if let Some(request) = secondary_bones::breast_request_with(&info.bones, &named.roles, earlier) {
                    let with_breasts = crate::blender::InspectInputs { breast_bones: Some(request.clone()), ..inputs.clone() };
                    let added: Inspection = self.step("Add breast bones in Blender", || {
                        self.bridge.inspect_with(&local, &root.join("analysis-breasts"), rotation, &with_breasts)
                    })?;
                    let receipt = added.breast_bones.clone().unwrap_or_default();
                    if receipt.get("status").and_then(|v| v.as_str()) == Some("added") {
                        let warnings = info.warnings.clone();
                        info = added;
                        info.warnings = warnings;
                        info.warnings.push("Breast motion: added two breast bones where the chest has breasts. Check the bounce in game.".into());
                        breast_generation = Some(request);
                    } else {
                        info.breast_bones = Some(receipt.clone());
                        info.warnings.push(format!(
                            "Breast motion: no breast bones were added. {}",
                            receipt.get("reason").and_then(|v| v.as_str()).unwrap_or("The chest shape could not be measured.")
                        ));
                    }
                }
            }
        }
        // The gun file joins the finished scene in a last pass, held by the
        // right hand the native recognition found (a pair's second gun by the
        // left hand); conversion repeats it.
        if let Some(record) = &mut weapon_file {
            let roles = if info.bones.is_empty() {
                BTreeMap::new()
            } else {
                crate::automap::roles(&info.bones, &info.weighted_bones, &Default::default())?.roles
            };
            record.hand = roles.get("hand_R").cloned();
            record.left_hand = roles.get("hand_L").cloned();
            inputs.breast_bones = breast_generation.clone();
            inputs.weapon_source = Some(record.request());
            let with_gun: Inspection = self.step("Add the gun file in Blender", || {
                self.bridge.inspect_with(&local, &root.join("analysis-gun"), rotation, &inputs)
            })?;
            let mut warnings = info.warnings.clone();
            warnings.extend(with_gun.warnings.iter().filter(|w| !info.warnings.contains(w)).cloned());
            let breast_bones = info.breast_bones.take();
            info = Inspection { warnings, breast_bones: with_gun.breast_bones.clone().or(breast_bones), ..with_gun };
        }
        let bones: Vec<_> = target.iter().map(Bone::from).collect();
        let mut complete = PreparationOptions::default();
        complete.values.insert("complete_mapping".into(), true.into());
        let suggestions = crate::automap::suggest(&info.bones, &info.weighted_bones, &bones, &complete)?;
        if !weapon_model {
            // Only objects that plausibly are a held gun (named, hand-held or on a
            // weapon bone) are offered; rigid hairpins and badges are not guns.
            // The gun file's gun is always offered.
            let roles = suggestions.source.as_ref().map(|s| s.roles.clone()).unwrap_or_default();
            info.weapons.retain(|c| c.gun_file || crate::weapon::score(c, &info.bones, &roles) >= 2.5);
            // A gun inside a body mesh only below the hand roles found here.
            info.weapons.retain(|c| c.attach_kind != crate::weapon::BONE_PART || crate::weapon::below_hand(c, &info.bones, &roles));
            // Charms hanging from an offered gun are recognised by these marks.
            crate::weapon::mark_gun_bones(&mut info.bones, &info.weapons);
        }
        let analysis = Analysis {
            source: path_text(&local)?,
            source_sha256: digest(&local)?,
            source_original: path_text(&source)?,
            source_files: Some(provenance::model_proof(&source, &local, &self.cancel)?),
            own_model_file: None,
            source_input: SourceInput {
                received: input.into(),
                resolved: path_text(&source)?,
                cwd: path_text(&std::env::current_dir()?)?,
            },
            root: path_text(&root)?,
            target_model: project.original_model.clone(),
            target_sha256: digest(compiled)?,
            target_skeleton: skeleton,
            target,
            target_scale_audit,
            analysis: info,
            suggestions,
            rotation,
            geometry_customization: GeometryRecord {
                props,
                face: geometry.face,
            },
            clothing,
            weapon_reference: self.weapon_reference.clone(),
            weapon_suggestion: None,
            breast_generation,
            sheet_generation,
            weapon_file,
            checked_with,
        };
        let mut analysis = analysis;
        analysis.own_model_file = crate::own_file::of_check(&analysis);
        analysis.weapon_suggestion = weapon_suggestion(project, &analysis);
        self.step("Save preparation analysis", || {
            Ok(deadlock_core::safety::write_json_compact(&root.join("analysis.json"), &analysis)?)
        })?;
        Ok(analysis)
    }
    /// Converts the model. The model's own arms are made where they were chosen
    /// and can be (`own_arms_use`, and the hero's animations read by the
    /// application); where they cannot, or where making them from the fitted
    /// model fails, the model is converted with its arms fitted to the hero and
    /// the result says why (`PreparationResult::own_arms_fallback`). The
    /// receipt keeps the options as given.
    ///
    /// Face in the game: where the conversion put the model's eyes too far from
    /// the hero's eye bones (`FaceReach::too_far`), the model is converted once
    /// more (never more than once) with the eye and lid bones not following the
    /// hero and the blink off (`eyes_left_out`), so the hero's animations never
    /// turn the eyes or the lids where they are not; the receipt keeps the
    /// user's own choices and the first conversion's measure (`far_fit`).
    pub fn prepare(
        &self,
        project: &Project,
        analysis: &Analysis,
        options: PreparationOptions,
        correction: bool,
        compiled: &Path,
    ) -> Result<PreparationResult> {
        let first = self.prepare_arms(project, analysis, options.clone(), correction, compiled, false)?;
        if correction || !first.face_reach.is_some_and(|reach| reach.too_far()) {
            return Ok(first);
        }
        let without = eyes_left_out(analysis, &options)?;
        let second = self.prepare_arms(project, analysis, without, correction, compiled, true)?;
        far_fit(&first, second)
    }
    fn prepare_arms(
        &self,
        project: &Project,
        analysis: &Analysis,
        options: PreparationOptions,
        correction: bool,
        compiled: &Path,
        again: bool,
    ) -> Result<PreparationResult> {
        use crate::own_arms::{Fallback, Use};
        let mut arms = own_arms_use(project, analysis, &options, correction)?;
        if arms == Use::On && self.arm_poses.is_none() {
            arms = Use::Instead(self.no_arm_poses);
        }
        let failed = std::cell::Cell::new(None);
        let too_sized = std::cell::Cell::new(None);
        match self.prepare_once(project, analysis, options.clone(), correction, compiled, arms, Stopped::default(), &failed, &too_sized, again) {
            Err(error) if arms == Use::On && failed.get().is_some() => {
                let reason = failed.get().unwrap_or(Fallback::Failed);
                let detail = matches!(reason, Fallback::Failed | Fallback::Reach).then(|| error.to_string());
                self.prepare_once(project, analysis, options, correction, compiled, Use::Instead(reason), Stopped { detail, character_size: too_sized.get() }, &failed, &too_sized, again)
            }
            other => other,
        }
    }
    /// One conversion with the model's own arms made (`Use::On`) or not; `failed`
    /// is set when making them stopped it (`prepare` then converts once more
    /// without them), and `too_sized` when only the Character size did.
    #[allow(clippy::too_many_arguments)]
    fn prepare_once(
        &self,
        project: &Project,
        analysis: &Analysis,
        mut options: PreparationOptions,
        correction: bool,
        compiled: &Path,
        arms: crate::own_arms::Use,
        stopped: Stopped,
        failed: &std::cell::Cell<Option<crate::own_arms::Fallback>>,
        too_sized: &std::cell::Cell<Option<u32>>,
        again: bool,
    ) -> Result<PreparationResult> {
        self.step("Validate humanoid review", || {
            validate_review(project, analysis, &options, correction)
        })?;
        let original_options = options.clone();
        // Moving parts hanging from the gun follow the fitted gun or are left
        // out with it; corrections keep the gun of their conversion.
        let gun = weapon_plan(project, analysis, &options);
        let preservation = secondary_bones::selection_for(&analysis.analysis.bones, &analysis.analysis.weighted_bones,
            &analysis.target.iter().map(Bone::from).collect::<Vec<_>>(), &options, gun.as_ref().ok().and_then(Option::as_ref))?;
        // The model's own arms: decided before Blender runs (`prepare`).
        crate::fitting::own_arms(&options)?;
        let own_arms = arms == crate::own_arms::Use::On;
        // Shorten the shins: the feet turn about the model's own ankles, made
        // after Blender from the fit of the model's skeleton. A way never chosen is
        // the default (`fitting::default_floor`); Blender is told the way in use.
        let floor_way = crate::fitting::floor_in_use(&options, own_ankles_default(project, correction))?.to_string();
        let own_ankles = project.model_input_mode != ModelInputMode::Weapon && floor_way == crate::fitting::SHINS;
        if own_ankles {
            crate::fitting::mode(&options)?;
            if correction {
                return Err(invalid(crate::fitting::SHINS_NO_CORRECTION));
            }
            if project.model_input_mode == ModelInputMode::UnriggedHumanoid {
                return Err(invalid(crate::fitting::SHINS_NEEDS_RIG));
            }
        }
        // A corrected scene already has its size, which is never given twice.
        let character_size = if correction { 100 } else { crate::fitting::character_size_in_use(&options)? };
        let mut corrected_leg_fit = None;
        let mut prepared_target = analysis.target.clone();
        let (root, allowed) = self.step("Verify preparation input provenance", || {
            let root = asset_paths::resolve(Path::new(&analysis.root))?;
            let allowed = asset_paths::resolve(&self.project_root.join("humanoid_preparation"))?;
            if !root.starts_with(&allowed) {
                return Err(invalid(
                    "Preparation workspace belongs to a different project.",
                ));
            }
            if project.original_model != analysis.target_model {
                return Err(invalid(HERO_CHANGED));
            }
            // A correction is compared with its own preparation below (`choices::check`).
            if !correction && provenance::not_the_checked_file(project, analysis) {
                return Err(invalid(provenance::MODEL_FILE_NOT_CHECKED));
            }
            same_hash(
                compiled,
                &analysis.target_sha256,
                "Original hero changed; analyze preparation again.",
            )?;
            same_hash(
                Path::new(&analysis.source),
                &analysis.source_sha256,
                "Workspace source changed; import it again.",
            )?;
            provenance::check_prop_selection(project, &analysis.geometry_customization)?;
            for prop in &analysis.geometry_customization.props {
                same_hash(
                    Path::new(&prop.source),
                    &prop.source_sha256,
                    "Workspace prop changed; import it again.",
                )?;
            }
            provenance::check_clothing_selection(
                project,
                analysis.clothing.as_ref().map(|c| &c.selection),
            )?;
            if let Some(clothing) = &analysis.clothing {
                same_hash(
                    Path::new(&clothing.source),
                    &clothing.source_sha256,
                    "Workspace garment changed; import it again.",
                )?;
            }
            provenance::check_weapon_file_selection(&options, analysis.weapon_file.as_ref().map(|w| &w.selection))?;
            if let Some(gun) = &analysis.weapon_file {
                same_hash(
                    Path::new(&gun.source),
                    &gun.source_sha256,
                    "Workspace gun file changed; inspect the source again.",
                )?;
            }
            if analysis.target_scale_audit.policy != transforms::SCALE_POLICY {
                return Err(invalid(
                    "Analysis predates exact target bone scale preservation; import again.",
                ));
            }
            let (expected, _) = transforms::prepare_target(&analysis.target_skeleton)
                .map_err(|e| invalid(e.to_string()))?;
            if serde_json::to_value(&expected)? != serde_json::to_value(&analysis.target)? {
                return Err(invalid(
                    "Target bind transforms changed in the preparation analysis. Import again.",
                ));
            }
            Ok((root, allowed))
        })?;
        let destination = root.join(format!("prepared-{}", uuid::Uuid::new_v4().simple()));
        let mut source = analysis.source.clone();
        let mut mode = project.model_input_mode;
        let mut rotation = analysis.rotation;
        // The expression is a choice of the conversion: the project's, never the inspection's.
        // A correction keeps the expression of the preparation it corrects.
        let mut face = provenance::customization_selection(project)?.face;
        if correction {
            let previous = project_receipt(Path::new(&project.preparation_report))?;
            if face != previous.geometry_customization.face {
                return Err(invalid(provenance::PROPS_OR_EXPRESSION_CHANGED));
            }
            face = previous.geometry_customization.face.clone();
            crate::choices::check_model_file(project, &previous, &Reads::All)?;
            check_fit_unchanged(&previous, &options)?;
            crate::choices::check(project, &previous, &options)?;
            check_gun_choices(project, &previous, &options)?;
            corrected_leg_fit = previous.prepared.rest_alignment.values.get("leg_joint_fit").cloned();
            if previous.prepared.rest_alignment.policy != crate::weapon::POLICY {
                crate::fitting::check_policy(&previous.options, &previous.prepared.rest_alignment.policy)?;
            }
            if preservation.is_some() {
                let previous = project_receipt(Path::new(&project.preparation_report))?;
                let previous_gun = weapon_plan(project, analysis, &previous.options).ok().flatten();
                let previous_plan = secondary_bones::selection_for(&analysis.analysis.bones, &analysis.analysis.weighted_bones,
                    &analysis.target.iter().map(Bone::from).collect::<Vec<_>>(), &previous.options, previous_gun.as_ref())?;
                if previous_plan != preservation {
                    return Err(invalid("The moving-part choices changed since this model was prepared. Open Prepare model and click Prepare model again before exporting a corrected scene."));
                }
                secondary_bones::export_chained_skeleton(&analysis.target_skeleton, &analysis.target, &previous.prepared.target,
                    &analysis.analysis.bones, preservation.as_ref(),
                    &secondary_bones::kept_fans(&analysis.analysis.bones, &analysis.analysis.weighted_bones, &previous.options)?)?;
                prepared_target = previous.prepared.target;
            } else {
                let previous = project_receipt(Path::new(&project.preparation_report))?;
                if previous.prepared.target.len() != analysis.target.len() {
                    return Err(invalid("The moving-part choices changed since this model was prepared. Open Prepare model and click Prepare model again before exporting a corrected scene."));
                }
            }
            let blend = asset_paths::resolve(Path::new(&project.preparation_blend))?;
            if !blend.starts_with(&allowed) || !blend.is_file() {
                return Err(invalid(
                    "Choose the workspace prepared.blend for corrections.",
                ));
            }
            source = path_text(&blend)?;
            if mode != ModelInputMode::Weapon {
                mode = ModelInputMode::RiggedHumanoid;
            }
            rotation = [0.; 3];
            let mapping: BTreeMap<_, _> = prepared_target
                .iter()
                .map(|b| (b.name.clone(), b.name.clone()))
                .collect();
            options
                .values
                .insert("mapping".into(), serde_json::to_value(mapping)?);
            if mode != ModelInputMode::Weapon {
                let target_roles = options
                    .values
                    .get("target_roles")
                    .cloned()
                    .ok_or_else(|| invalid("Review target roles before correcting."))?;
                options.values.insert("source_roles".into(), target_roles);
            }
            // The editable output already has the target rig. Source helper
            // anchors must never be applied a second time on correction export.
            options.values.remove("mapping_anchors");
            options.values.remove("follow_motion_reviewed");
        }
        let weapon_plan = if correction { None } else { gun? };
        let props = if correction {
            vec![]
        } else {
            analysis
                .geometry_customization
                .props
                .iter()
                .map(|p| {
                    let mut choice = p.selection.choice.clone();
                    choice.source = Some(p.source.clone());
                    choice
                })
                .collect()
        };
        let surfaces = deadlock_project::source_surfaces::switches();
        // Smoother hips: the project's own hip fixes (none chosen: the job is what it was).
        // A correction keeps the corrected scene's weights and is told none.
        let hips = crate::fitting::hip_fixes(&options);
        let request = Request::Prepare {
            source,
            mode,
            target: prepared_target,
            hero_root: project.hero_root(),
            // The receipt keeps the options as given (no choice stored for a default).
            // Blender is told the floor way and the own arms in use (a project that
            // never chose the own arms sends none).
            options: {
                let mut sent = options.clone();
                sent.values.insert("fit_floor".into(), floor_way.clone().into());
                if own_arms || sent.values.contains_key("fit_own_arms") {
                    sent.values.insert("fit_own_arms".into(), own_arms.into());
                }
                // The size in use; the automatic size sends none.
                sent.values.remove(crate::fitting::CHARACTER_SIZE);
                if character_size != 100 {
                    sent.values.insert(crate::fitting::CHARACTER_SIZE.into(), character_size.into());
                }
                sent
            },
            rotation,
            correction,
            garment_source: if correction {
                None
            } else {
                analysis.clothing.as_ref().map(|c| c.source.clone())
            },
            face: if correction { None } else { face.clone() },
            props,
            weapon: weapon_plan.clone(),
            gun_bones: if correction { BTreeMap::new() } else { crate::weapon::gun_marks(&analysis.analysis.bones) },
            breast_bones: if correction { None } else { analysis.breast_generation.clone() },
            // Kept in a correction too: the worker does not apply it again, and Analyze reads it from the report.
            sheets: analysis.sheet_generation.as_ref().map(serde_json::to_value).transpose()?,
            weapon_source: if correction { None } else { analysis.weapon_file.as_ref().map(WeaponFileRecord::request) },
            chest_anchor: crate::cloak_rules::switches().chest_anchor,
            wider_detection: crate::wider_detection::switched_on(),
            knees_from_joints: crate::fitting::KNEES_FROM_JOINTS,
            drape_fans: crate::wider_detection::DRAPE_FANS,
            thigh_twist: crate::fitting::THIGH_TWIST,
            hip_helpers: !correction && hips.helpers,
            hip_blend: !correction && hips.blend,
            plain_metal: surfaces.plain_metal,
            two_sided: surfaces.two_sided,
            color_alpha: surfaces.color_alpha,
            corrected_leg_fit,
        };
        // Only a conversion with the own arms on is converted once more.
        let retried = own_arms.then_some(failed);
        let mut report: PreparedResponse = self.step_or_retry(
            if correction {
                "Re-export corrected Blender scene"
            } else if again {
                PREPARE_AGAIN_STEP
            } else {
                "Prepare geometry in Blender"
            },
            retried,
            || self.bridge.execute(&request, &destination).inspect_err(|error| {
                // The worker's own check of a hero with a long or uneven arm.
                if own_arms && error.to_string().contains(crate::own_arms::EXTREME_HERO) {
                    failed.set(Some(crate::own_arms::Fallback::Hero));
                }
            }),
        )?;
        if project.model_input_mode == ModelInputMode::Weapon {
            if report.rest_alignment.policy != crate::weapon::POLICY {
                return Err(invalid("Blender did not return a weapon fit. Click Prepare model again."));
            }
        } else {
            crate::fitting::check_policy(&options, &report.rest_alignment.policy)?;
        }
        if let Some(plan) = &weapon_plan {
            // Record which original meshes each fitted gun replaces for the hand-off.
            let mut audit = report.algorithm_audits.get("weapon").cloned().unwrap_or(serde_json::Value::Null);
            crate::weapon::record_replacements(&mut audit, plan);
            report.algorithm_audits.insert("weapon".into(), audit);
        } else if correction {
            // Corrections keep the previous gun fit and its mesh mapping.
            if let Ok(previous) = load::<Receipt>(Path::new(&project.preparation_report)) {
                if let Some(weapon) = previous.prepared.algorithm_audits.get("weapon") {
                    report.algorithm_audits.insert("weapon".into(), weapon.clone());
                }
            }
        }
        if correction {
            // The corrected scene keeps the weights made from shape keys, and so the angle they were made for.
            if let Ok(previous) = load::<Receipt>(Path::new(&project.preparation_report)) {
                for (audit, _) in SHAPE_AUDITS {
                    if let Some(kept) = previous.prepared.algorithm_audits.get(audit) {
                        report.algorithm_audits.insert(audit.into(), kept.clone());
                    }
                }
                // A far fit was made without the eyes (`far_fit`): the corrected scene has
                // no eye points to measure, and keeps the measure that left them out.
                if let Some(kept) = previous.prepared.algorithm_audits.get(FACE_REACH_AUDIT) {
                    report.algorithm_audits.entry(FACE_REACH_AUDIT.into()).or_insert_with(|| kept.clone());
                }
            }
        }
        if let Some(plan) = &preservation {
            let expected = serde_json::to_value(plan)?;
            if !correction && report.algorithm_audits.get("preserved_physics_bones") != Some(&expected) {
                return Err(invalid("Blender physics bindings changed since inspection. Inspect the original source again."));
            }
            report.algorithm_audits.insert("preserved_physics_bones".into(), expected);
        }
        if correction { options = original_options; } else {
            // The model's own breast bones named Chest_L / Chest_R move as breasts
            // when kept with breast motion on, unless a part type was chosen
            // (the receipt's options become the project's when it is used).
            let own = secondary_bones::own_breast_kinds(&analysis.analysis.bones, &analysis.analysis.weighted_bones, &options);
            if !own.is_empty() {
                let mut kinds = options.values.get("physics_kinds").and_then(|v| v.as_object()).cloned().unwrap_or_default();
                for root in own { kinds.insert(root, "breast".into()); }
                options.values.insert("physics_kinds".into(), serde_json::Value::Object(kinds));
            }
        }
        let mut exported_skeleton = secondary_bones::export_chained_skeleton(&analysis.target_skeleton, &analysis.target,
            &report.target, &analysis.analysis.bones, preservation.as_ref(),
            &secondary_bones::kept_fans(&analysis.analysis.bones, &analysis.analysis.weighted_bones, &options)?)?;
        // The own ankles only when Shorten the shins moved the feet (within the
        // floor tolerance nothing moved and nothing is added).
        let floor = report.rest_alignment.values.get("floor");
        let own_ankles = own_ankles
            && floor.and_then(|f| f.get("mode")).and_then(serde_json::Value::as_str) == Some(crate::fitting::SHINS)
            && floor.and_then(|f| f.get("applied")).and_then(serde_json::Value::as_bool) == Some(true);
        // What the push-out helpers of Smoother hips did (None: not tried, as the model got no own bones).
        let mut pushed = None;
        if own_arms || own_ankles {
            // The model's own arm (and ankle) bones, made once here and stored beside the model.
            let step = if own_arms { "Add the model's own arm bones" } else { "Add the model's own ankle bones" };
            let plan = self.step_or_retry(step, retried, || {
                let no_fit = if own_arms { crate::own_arms::NO_FIT_FILE } else { crate::fitting::SHINS_NO_FIT_FILE };
                let fit = fs::read(destination.join(crate::clip_making::FIT_FILE)).ok().and_then(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok());
                let Some(fit) = fit else {
                    if own_arms {
                        failed.set(Some(crate::own_arms::Fallback::Failed));
                    }
                    return Err(invalid(no_fit));
                };
                let poses = self.arm_poses.clone().unwrap_or_default();
                // The model's own fitted guns keep following the hero's gun bones.
                let guns = report.algorithm_audits.get("weapon").map(fitted_gun_meshes).unwrap_or_default();
                let before = exported_skeleton.names.len();
                // Kept moving parts hang from hero bones; those on an arm the own arms
                // replace hang from its twin instead (parts on a fitted gun stay on the
                // hero's gun bone, as the gun does).
                let parts = arm_parts(preservation.as_ref(), weapon_plan.as_ref());
                let anchors = parts.iter().map(|(_, hero)| hero.clone()).collect();
                let mut plan = if own_arms {
                    let roles = crate::own_arms::hero_roles(&analysis.target, &options);
                    let unchanged = (character_size != 100).then(|| (exported_skeleton.clone(), crate::own_arms::skin_only(&report.meshes)));
                    crate::own_arms::apply(&mut exported_skeleton, &mut report.meshes, &fit, &poses, &guns, &anchors, &roles)
                        .inspect_err(|error| {
                            let reason = crate::own_arms::failure_reason(&error.to_string());
                            failed.set(Some(reason));
                            // Out of reach at this Character size only?
                            if let (crate::own_arms::Fallback::Reach, Some((skeleton, meshes))) = (reason, unchanged) {
                                if crate::own_arms::reaches_at_automatic_size(skeleton, meshes, &fit, &poses, &guns, &anchors, &roles) {
                                    too_sized.set(Some(character_size));
                                }
                            }
                        })?
                } else {
                    crate::own_arms::ankles_only()
                };
                if own_ankles {
                    crate::own_arms::add_own_ankles(&mut exported_skeleton, &mut report.meshes, &fit, &guns, &anchors, &mut plan)?;
                }
                let pushed = if hips.push {
                    let limit = options.values.get("influence_limit").and_then(serde_json::Value::as_u64).unwrap_or(4) as usize;
                    Some(crate::own_arms::add_hip_push(&mut exported_skeleton, &mut report.meshes, &guns, limit, &mut plan)?)
                } else {
                    None
                };
                // The added bones join the prepared skeleton the later checks compare with.
                let (canonical, _) = transforms::prepare_target(&exported_skeleton).map_err(|e| invalid(e.to_string()))?;
                if report.target.len() != before {
                    return Err(invalid("own arms: prepared skeleton and exported skeleton differ in length"));
                }
                report.target.extend(canonical.into_iter().skip(before));
                let rehung = crate::own_arms::rehang(&mut exported_skeleton, &plan, &parts)?;
                if !rehung.is_empty() {
                    // The prepared skeleton in the skeleton's new order; the re-hung roots
                    // take their new parent and local place (their model-space place is
                    // unchanged, and so is every other bone's record).
                    let (canonical, _) = transforms::prepare_target(&exported_skeleton).map_err(|e| invalid(e.to_string()))?;
                    let roots: std::collections::BTreeSet<&str> = rehung.iter().map(|r| r.root.as_str()).collect();
                    let mut by_name: BTreeMap<String, transforms::PreparedBone> = report.target.drain(..).map(|b| (b.name.clone(), b)).collect();
                    for bone in canonical {
                        let kept = by_name.remove(&bone.name).ok_or_else(|| invalid("own arms: prepared skeleton and exported skeleton differ"))?;
                        report.target.push(if roots.contains(bone.name.as_str()) { bone } else { kept });
                    }
                    if !by_name.is_empty() {
                        return Err(invalid("own arms: prepared skeleton and exported skeleton differ"));
                    }
                }
                Ok((plan, rehung, pushed))
            })?;
            let (plan, rehung, made) = plan;
            pushed = made;
            let file = destination.join(crate::own_arms::FILE);
            write_json(&file, &plan)?;
            let mut audit = serde_json::json!({
                "policy": crate::own_arms::POLICY, "file": crate::own_arms::FILE, "sha256": digest(&file)?, "form": plan.form,
            });
            if !rehung.is_empty() {
                audit["parts_on_arms"] = serde_json::to_value(&rehung)?;
            }
            report.algorithm_audits.insert(crate::own_arms::AUDIT.into(), audit);
        }
        // Smoother hips: one note of what the chosen hip fixes did (none chosen: no note).
        if !correction && hips.any() && project.model_input_mode != ModelInputMode::Weapon {
            report.warnings.push(hip_fixes_note(hips, project.model_input_mode == ModelInputMode::RiggedHumanoid, &report.algorithm_audits, pushed));
        }
        // A copy's first preparation whose carried report is gone says so (the hand-over then
        // starts the copy afresh).
        if !correction {
            report.warnings.extend(copied_report_note(project));
        }
        // Chosen but not made: the arms are fitted to the hero, and the receipt says why.
        if let crate::own_arms::Use::Instead(reason) = arms {
            let mut audit = serde_json::json!({"reason": reason, "detail": stopped.detail});
            if let Some(size) = stopped.character_size {
                audit["character_size"] = size.into();
            }
            report.algorithm_audits.insert(crate::own_arms::FALLBACK_AUDIT.into(), audit);
        }
        // Kept moving-part bones clear of the compiler's near-pole Euler
        // conversion (under 1°; their children and the mesh stay in place).
        let hero: std::collections::BTreeSet<String> = analysis.target_skeleton.names.iter().cloned().collect();
        let tilts = deadlock_skeleton::euler_pole::clear(&mut exported_skeleton, &hero).map_err(|e| invalid(e.to_string()))?;
        if !tilts.is_empty() {
            report.algorithm_audits.insert("euler_pole".into(), serde_json::json!({"policy": deadlock_skeleton::euler_pole::POLICY, "tilted": tilts}));
        }
        let dmx = destination.join("prepared.dmx");
        let exported = self.step("Export and validate prepared DMX", || {
            export::export_dmx(
                &PreparedReport {
                    meshes: report.meshes.clone(),
                    extra: BTreeMap::new(),
                },
                &exported_skeleton,
                &dmx,
            )
            .map_err(|e| invalid(e.to_string()))
        })?;
        let(receipt,report_path)=self.step("Assemble and verify preparation handoff",||{
        let template = mesh_template(&analysis.target, &report.meshes)?;
        deadlock_core::safety::atomic_write(
            &destination.join("mesh_mapping.vmdl"),
            template.as_bytes(),
        )?;
        write_json(
            &destination.join("skeleton_reference.json"),
            &serde_json::json!({"sha256":analysis.target_sha256,"skeleton":analysis.target_skeleton,"scale_policy":transforms::SCALE_POLICY}),
        )?;
        let mut attached: Vec<_> = report
            .meshes
            .iter()
            .filter(|m| {
                m.extra
                    .get("attachment")
                    .is_some_and(|a| !a.is_null() && a != &serde_json::Value::Bool(false))
            })
            .map(|m| m.name.clone())
            .collect();
        if correction && !analysis.geometry_customization.props.is_empty() {
            let previous = project_receipt(Path::new(&project.preparation_report))?;
            attached = previous.attached_prop_meshes;
            if attached
                .iter()
                .any(|name| !report.meshes.iter().any(|mesh| &mesh.name == name))
            {
                return Err(invalid(
                    "The corrected scene removed an attached prop. Reconfigure it and prepare from source again.",
                ));
            }
        }
        // The DMX holds the geometry now; the receipt keeps each mesh's name,
        // counts, materials, bones and audits (a full copy was hundreds of MB).
        report.meshes = report.meshes.iter().map(export::PreparedMesh::slim).collect();
        let mut export_validation: ValidationReceipt =
            serde_json::from_value(serde_json::to_value(exported)?)?;
        // The compile template/reference retains only original hero authority.
        // Additional DMX bones are checked here, then discovered and qualified
        // independently by the existing custom-bone build contract.
        let required = report.target.iter().map(|b| (b.name.clone(), b.parent.clone())).collect();
        let reference = deadlock_skeleton::source_bones::SkeletonReference {
            sha256: analysis.target_sha256.clone(),
            skeleton: exported_skeleton.clone(),
            scale_policy: Some(transforms::SCALE_POLICY.into()),
        };
        let parsed =
            deadlock_dmx::Dmx::parse(fs::read(&dmx)?).map_err(|e| invalid(e.to_string()))?;
        let target_bones = deadlock_skeleton::source_bones::source_bones(
            &parsed,
            &required,
            Some(&reference),
            Some(&analysis.target_sha256),
        )
        .map_err(|e| invalid(e.to_string()))?;
        export_validation
            .audits
            .insert("target_bones".into(), serde_json::to_value(target_bones)?);
        let receipt = Receipt {
            prepared: report,
            export_validation,
            target_model: project.original_model.clone(),
            target_sha256: analysis.target_sha256.clone(),
            analysis_path: "../analysis.json".into(),
            options,
            dmx_sha256: digest(&dmx)?,
            blender_operation_completed: true,
            native_compiler_validated: false,
            in_game_validated: false,
            clothing_selection: analysis.clothing.as_ref().map(|c| c.selection.clone()),
            geometry_customization: GeometryRecord { props: analysis.geometry_customization.props.clone(), face },
            attached_prop_meshes: attached,
            weapon_file_selection: analysis.weapon_file.as_ref().map(|w| w.selection.clone()),
        };
        let report_path = destination.join("preparation-report.json");
            Ok((receipt,report_path))
        })?;
        self.step("Save preparation provenance", || {
            deadlock_core::safety::write_json_compact(&report_path, &receipt)?;
            // The Blender result is in the receipt and the DMX now.
            let raw = destination.join("blender-result.json");
            if raw.is_file() {
                fs::remove_file(&raw)?;
            }
            // A corrected export keeps the exact bind, roles and mapping, so the
            // fit clips are made with stays the original conversion's.
            if correction {
                if let Some(previous) = Path::new(&project.preparation_report).parent().map(|p| p.join(crate::clip_making::FIT_FILE)) {
                    let here = destination.join(crate::clip_making::FIT_FILE);
                    // Never stops the export: without it, making a clip asks to prepare again.
                    if previous.is_file() && !here.exists() {
                        let _ = fs::copy(&previous, &here);
                    }
                }
            }
            Ok(())
        })?;
        Ok(PreparationResult {
            leg_fit: leg_fit(&receipt.prepared.rest_alignment),
            own_arms: own_arms_summary(&receipt.prepared.algorithm_audits, &report_path),
            own_arms_fallback: own_arms_fallback(&receipt.prepared.algorithm_audits),
            face_reach: face_reach(&receipt.prepared.algorithm_audits),
            mouth_kept: mouth_kept(&receipt.prepared.algorithm_audits),
            dmx: path_text(&dmx)?,
            blend: receipt.prepared.blend,
            report: path_text(&report_path)?,
            textures: path_text(&destination.join("textures"))?,
            target_model: project.original_model.clone(),
            warnings: receipt.prepared.warnings,
        })
    }
}
/// The review of a new preparation (and of the page's check).
pub fn review_issues(
    project: &Project,
    analysis: &Analysis,
    options: &PreparationOptions,
) -> Result<Vec<algorithms::ReviewIssue>> {
    review_issues_as(project, analysis, options, false)
}
/// The review of a corrected scene: as `review_issues`, but the Model fitting
/// choices are read as the prepared model's (`fitting::correction_mode`), so a
/// model prepared by version 0.14.6 with Move the whole character up or down and
/// the legs on the hero's joints can be corrected. The conversion then refuses
/// any choice that differs from its receipt (`check_fit_unchanged`).
pub fn correction_review_issues(
    project: &Project,
    analysis: &Analysis,
    options: &PreparationOptions,
) -> Result<Vec<algorithms::ReviewIssue>> {
    review_issues_as(project, analysis, options, true)
}
fn review_issues_as(
    project: &Project,
    analysis: &Analysis,
    options: &PreparationOptions,
    correction: bool,
) -> Result<Vec<algorithms::ReviewIssue>> {
    let fit_mode = if correction { crate::fitting::correction_mode(options) } else { crate::fitting::mode(options) };
    let issue = |tab: &str, message: String| algorithms::ReviewIssue { tab: tab.into(), message, scope: None, roles: vec![], bones: vec![], kind: None };
    // A gun file chosen, changed or cleared after the inspection needs a new one.
    let gun_file = provenance::check_weapon_file_selection(options, analysis.weapon_file.as_ref().map(|w| &w.selection))
        .err()
        .map(|error| issue("weapon", error.to_string()));
    if project.model_input_mode == ModelInputMode::Weapon {
        // A separate weapon model needs a chosen gun and a computable fit only.
        return Ok(match weapon_plan(project, analysis, options) {
            Ok(Some(_)) => vec![],
            Ok(None) => vec![issue("weapon", "Choose the gun to use for this weapon model in the Gun tab.".into())],
            Err(error) => vec![issue("weapon", error.to_string())],
        }
        .into_iter()
        .chain(gun_file)
        .collect());
    }
    let target: Vec<_> = analysis.target.iter().map(Bone::from).collect();
    let mode = serde_json::to_value(project.model_input_mode)?;
    let suggested = serde_json::to_value(analysis.analysis.suggested_mode)?;
    // The kept moving parts are counted with the gun plan, as the conversion counts them.
    let gun = weapon_plan(project, analysis, options);
    // The group limit counts what Analyze would move: the Physics page's own
    // selection when one is saved (a reference preset moves every kept group).
    let motion = project.customization.secondary_motion.as_ref()
        .filter(|m| !deadlock_project::customization::is_reference_preset(m.preset.as_deref()));
    let motion_roots = motion.and_then(|m| m.roots.as_deref());
    let mut issues = algorithms::review_issues_for(
        &target,
        &analysis.analysis.bones,
        &analysis.analysis.weighted_bones,
        suggested.as_str().unwrap(),
        mode.as_str().unwrap(),
        options,
        gun.as_ref().ok().and_then(Option::as_ref),
        motion_roots,
    );
    if let Err(error) = gun {
        issues.push(issue("weapon", error.to_string()));
    }
    issues.extend(gun_file);
    let shape_mode = options.values.get("shape_key_mode");
    if let Err(error) = &fit_mode {
        issues.push(algorithms::ReviewIssue {
            tab: "model fitting".into(), message: error.to_string(),
            scope: None, roles: vec![], bones: vec![], kind: None,
        });
    }
    // The model's own arms are not a review issue: where they cannot be made the
    // conversion fits the arms to the hero and says why (`own_arms_use`).
    // Shorten the shins takes the model's own ankles from its skeleton (as `prepare` refuses it).
    if fit_mode.is_ok() && crate::fitting::shins(options).unwrap_or(false) && project.model_input_mode == ModelInputMode::UnriggedHumanoid {
        issues.push(issue("model fitting", crate::fitting::SHINS_NEEDS_RIG.into()));
    }
    let selected = shape_mode.and_then(serde_json::Value::as_str).unwrap_or("");
    let invalid_mode = shape_mode.is_some_and(|value| !value.is_string())
        || !matches!(selected, "" | "current_static" | "basis_static");
    // The expression chosen in the project (the conversion bakes the project's, not the inspection's).
    let expression = provenance::customization_selection(project)?.face.is_some();
    if invalid_mode
        || (!analysis.analysis.morphs.is_empty()
            && !expression
            && selected.is_empty())
    {
        issues.push(algorithms::ReviewIssue {
            tab: "shape keys".into(),
            message: if invalid_mode {
                shape_key_choice_unsupported()
            } else {
                shape_key_choice_needed(analysis.analysis.morphs.len())
            },
            scope: None,
            roles: vec![],
            bones: vec![],
            kind: None,
        });
    }
    Ok(issues)
}
/// The review's issue for a saved Shape key handling choice this version does not offer.
pub fn shape_key_choice_unsupported() -> String {
    format!("Choose a supported Shape key handling option on the {} tab.", crate::page_names::SHAPE_KEYS_TAB)
}
/// The review's issue for a model with shape keys and neither a Shape key handling choice nor an expression.
pub fn shape_key_choice_needed(count: usize) -> String {
    format!("This source has {count} shape keys. On the {} tab, choose Keep the saved shape (static), Use the base shape (static) or Choose an expression (static). Animated morphs are not exported; the original source keeps its shape keys.", crate::page_names::SHAPE_KEYS_TAB)
}
/// Default gun handling for a fresh inspection (a gun in each hand of a
/// dual-wield hero).
pub fn weapon_suggestion(project: &Project, analysis: &Analysis) -> Option<crate::weapon::Choice> {
    if analysis.analysis.weapons.is_empty() {
        return None;
    }
    let roles = analysis.suggestions.source.as_ref().map(|s| s.roles.clone()).unwrap_or_default();
    let target = target_bones(analysis);
    crate::weapon::suggest_choice(&gun_context(project, analysis, &roles, &target, None))
}

/// Hero bones with their bind matrices, as the gun fit measures them.
fn target_bones(analysis: &Analysis) -> Vec<Bone> {
    analysis
        .target
        .iter()
        .map(|b| {
            let mut bone = Bone::from(b);
            bone.details.insert("matrix".into(), serde_json::to_value(b.matrix).unwrap_or_default());
            bone
        })
        .collect()
}

fn gun_context<'a>(
    project: &Project,
    analysis: &'a Analysis,
    roles: &'a BTreeMap<String, String>,
    target: &'a [Bone],
    body_scale: Option<f64>,
) -> crate::weapon::Context<'a> {
    crate::weapon::Context {
        candidates: &analysis.analysis.weapons,
        reference: analysis.weapon_reference.as_ref(),
        source: &analysis.analysis.bones,
        roles,
        target,
        body_scale,
        weapon_model: project.model_input_mode == ModelInputMode::Weapon,
    }
}

/// Body scale used by "keep the gun's size relative to the body": the automatic
/// size times the Character size in use, as the worker sizes the body.
fn body_scale(analysis: &Analysis, options: &PreparationOptions) -> Option<f64> {
    let roles = |key: &str| -> BTreeMap<String, String> {
        options.values.get(key).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
    };
    let (source_roles, target_roles) = (roles("source_roles"), roles("target_roles"));
    let height = |roles: &BTreeMap<String, String>, position: &dyn Fn(&str) -> Option<[f64; 3]>| -> Option<f64> {
        let head = position(roles.get("head")?)?;
        let foot = position(roles.get("foot_L")?)?[2].min(position(roles.get("foot_R")?)?[2]);
        Some(head[2] - foot).filter(|h| *h > 1e-6)
    };
    let source = height(&source_roles, &|n| analysis.analysis.bones.iter().find(|b| b.name == n).map(|b| b.position))?;
    let target = height(&target_roles, &|n| analysis.target.iter().find(|b| b.name == n).map(|b| b.position))?;
    let size = crate::fitting::character_size_in_use(options).unwrap_or(100);
    Some(target / source * (f64::from(size) / 100.))
}

/// The gun fit requested in options.weapon (each hand of a dual-wield hero),
/// or None when the gun is not customized.
pub fn weapon_plan(project: &Project, analysis: &Analysis, options: &PreparationOptions) -> Result<Option<crate::weapon::Plan>> {
    let choice = crate::weapon::choice(options)?;
    let source_roles: BTreeMap<String, String> = options.values.get("source_roles").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    let target = target_bones(analysis);
    crate::weapon::plan_choice(&choice, &gun_context(project, analysis, &source_roles, &target, body_scale(analysis, options)))
}

/// Fit preview for the Gun tab (no Blender run): each hand of a dual-wield
/// hero, with the hero's body around the guns.
pub fn weapon_preview(project: &Project, analysis: &Analysis, options: &PreparationOptions) -> Result<crate::weapon::Preview> {
    let choice = crate::weapon::choice(options)?;
    let source_roles: BTreeMap<String, String> = options.values.get("source_roles").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    let target = target_bones(analysis);
    crate::weapon::preview_choice(&choice, &gun_context(project, analysis, &source_roles, &target, body_scale(analysis, options)))
}

/// The review before Blender starts; a corrected scene's is `correction_review_issues`.
pub fn validate_review(
    project: &Project,
    analysis: &Analysis,
    options: &PreparationOptions,
    correction: bool,
) -> Result<()> {
    let issues = review_issues_as(project, analysis, options, correction)?;
    if !issues.is_empty() {
        return Err(invalid(format!(
            "Humanoid review needs attention before Blender starts:\n{}",
            issues
                .into_iter()
                .map(|i| i.message)
                .collect::<Vec<_>>()
                .join("\n")
        )));
    }
    if options
        .values
        .get("reviewed")
        .and_then(serde_json::Value::as_bool)
        != Some(true)
    {
        return Err(invalid(
            "Confirm bone mapping/landmarks and orientation before preparation.",
        ));
    }
    Ok(())
}
// Keep literal UTF-8 names identical to the binary DMX string table.
fn kv_string(value: &str) -> String {
    serde_json::to_string(value).expect("string serialization")
}
pub fn mesh_template(bones: &[PreparedBone], meshes: &[export::PreparedMesh]) -> Result<String> {
    fn node(bone: &PreparedBone, bones: &[PreparedBone], depth: usize) -> Result<String> {
        if depth > bones.len() {
            return Err(invalid("Cyclic target hierarchy."));
        }
        let children = bones
            .iter()
            .filter(|b| b.parent.as_deref() == Some(&bone.name))
            .map(|b| node(b, bones, depth + 1))
            .collect::<Result<Vec<_>>>()?;
        Ok(format!(
            "{{ _class = \"Bone\" name = {} do_not_discard = true children = [ {} ] }}",
            kv_string(&bone.name),
            children.join(" ")
        ))
    }
    let roots = bones
        .iter()
        .filter(|b| b.parent.is_none())
        .map(|b| node(b, bones, 0))
        .collect::<Result<Vec<_>>>()?;
    let render=meshes.iter().map(|m|{let name=kv_string(&m.name);Ok(format!("{{ _class = \"RenderMeshFile\" name = {name} import_scale = 1 import_filter = {{ exclude_by_default = true exception_list = [ {name} ] }} }}"))}).collect::<Result<Vec<_>>>()?;
    Ok(format!(
        "{{ rootNode = {{ children = [ {{ _class = \"Skeleton\" children = [ {} ] }} {{ _class = \"BoneMarkupList\" bone_cull_type = \"None\" }} {} ] }} }}",
        roots.join(" "),
        render.join(" ")
    ))
}
/// Prepared materials whose path changed but kept their identity (the hash of
/// the full Blender material name at the end): old path -> new path.
fn renamed_materials<'a>(old: impl Iterator<Item = &'a String>, new: &BTreeMap<String, MaterialChoices>) -> BTreeMap<String, String> {
    let identity = |path: &str| -> Option<String> {
        let (folder, file) = path.rsplit_once('/')?;
        let (_, hash) = file.strip_suffix(".vmat")?.rsplit_once('_')?;
        (folder.ends_with("/materials/prepared") && hash.len() == 8 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("{folder}/{hash}"))
    };
    let mut by_identity: BTreeMap<String, Vec<&String>> = BTreeMap::new();
    for path in new.keys() {
        if let Some(key) = identity(path) {
            by_identity.entry(key).or_default().push(path);
        }
    }
    old.filter(|path| !new.contains_key(*path))
        .filter_map(|path| {
            let found = by_identity.get(&identity(path)?)?;
            (found.len() == 1).then(|| (path.clone(), found[0].clone()))
        })
        .collect()
}

/// Whether two texture paths name the same prepared image. Prepared images are
/// named `<material>_<channel>_<hash>.<ext>` after their bytes, so the same
/// image keeps its file name across preparations of one source.
fn same_image(a: Option<&String>, b: Option<&String>) -> bool {
    let file = |p: &String| p.replace('\\', "/").rsplit('/').next().unwrap_or_default().to_owned();
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => file(a) == file(b),
        _ => false,
    }
}
/// Whether two image files hold the same bytes (false when either cannot be read).
fn same_bytes(a: &str, b: &str) -> bool {
    let (Ok(x), Ok(y)) = (std::fs::metadata(a), std::fs::metadata(b)) else { return false };
    x.is_file() && y.is_file() && x.len() == y.len() && matches!((std::fs::read(a), std::fs::read(b)), (Ok(p), Ok(q)) if p == q)
}
/// A material's settings after preparing the same hero again: what the user
/// changed is kept, while a texture or tint that is still the previous
/// preparation's automatic pick takes the new automatic pick. Before October
/// 2026 every earlier value was kept, so a wrong automatic pick (an MMD
/// sphere map) survived every new preparation.
fn refreshed_material(kept: &MaterialChoices, earlier: Option<&MaterialChoices>, fresh: &MaterialChoices) -> MaterialChoices {
    refreshed_material_with(kept, earlier, fresh, deadlock_project::source_surfaces::switches().plain_metal)
}
/// [`refreshed_material`], where `plain_metal` is the switch of the same name
/// (`deadlock_project::source_surfaces`): with it on, a Metalness that is still
/// the previous preparation's takes the new preparation's (none when the
/// model's file gives only a plain value the switch leaves out).
fn refreshed_material_with(kept: &MaterialChoices, earlier: Option<&MaterialChoices>, fresh: &MaterialChoices, plain_metal: bool) -> MaterialChoices {
    let mut out = kept.clone();
    // Whether the material is a hidden face layer (blush, tears), and the
    // surface marks taken from the model's file (two-sided, transparency in
    // the colour picture), describe the new preparation, like the review lists.
    use deadlock_project::source_surfaces::{COLOR_ALPHA, TWO_SIDED};
    for mark in ["face_layer", TWO_SIDED, COLOR_ALPHA] {
        match fresh.extensions.get(mark) {
            Some(value) => { out.extensions.insert(mark.into(), value.clone()); }
            None => { out.extensions.remove(mark); }
        }
    }
    let Some(earlier) = earlier else { return out };
    if plain_metal && kept.metalness == earlier.metalness {
        out.metalness = fresh.metalness.clone();
    }
    let empty = BTreeMap::new();
    let (kept_textures, earlier_textures, fresh_textures) = (
        kept.textures.as_ref().unwrap_or(&empty),
        earlier.textures.as_ref().unwrap_or(&empty),
        fresh.textures.as_ref().unwrap_or(&empty),
    );
    let channels: std::collections::BTreeSet<&String> = kept_textures.keys().chain(earlier_textures.keys()).chain(fresh_textures.keys()).collect();
    let mut textures = kept_textures.clone();
    let mut refreshed = false;
    let mut chosen = Vec::new();
    for channel in channels {
        if same_image(kept_textures.get(channel), earlier_textures.get(channel)) {
            refreshed |= !same_image(kept_textures.get(channel), fresh_textures.get(channel));
            match fresh_textures.get(channel) {
                Some(path) => textures.insert(channel.clone(), path.clone()),
                None => textures.remove(channel),
            };
        } else if kept_textures.get(channel).is_some_and(|p| !p.is_empty()) {
            chosen.push(channel.clone());
        }
    }
    // A preparation label ("Blender image connection" ...) describes only an
    // image the preparation found: never one the user chose, and never a
    // channel without an image (earlier runs labelled channels they found
    // nothing for, and the page showed that label beside a hand pick).
    let unlabel = |out: &mut MaterialChoices| {
        let images = out.textures.clone().unwrap_or_default();
        if let Some(serde_json::Value::Object(sources)) = out.extensions.get_mut("texture_match_sources") {
            sources.retain(|channel, _| !chosen.contains(channel) && images.get(channel).is_some_and(|p| !p.is_empty()));
        }
    };
    // The images this preparation found for a channel the user chose are
    // offered beside the pick (never put in its place), unless one of them is
    // the picked file itself (a prepared copy holds the same bytes).
    let offer = |out: &mut MaterialChoices| {
        for channel in &chosen {
            let found: Vec<String> = fresh.candidates.as_ref().and_then(|c| c.get(channel)).cloned().unwrap_or_default()
                .into_iter().chain(fresh_textures.get(channel).cloned())
                .filter(|p| !p.is_empty()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            let found = if found.iter().any(|p| kept_textures.get(channel).is_some_and(|k| same_bytes(k, p))) { Vec::new() } else { found };
            let lists = out.candidates.get_or_insert_with(Default::default);
            if found.is_empty() { lists.remove(channel); } else { lists.insert(channel.clone(), found); }
        }
    };
    if !refreshed {
        // Nothing automatic changed: the material stays as it was.
        unlabel(&mut out);
        offer(&mut out);
        return out;
    }
    out.textures = Some(textures);
    // The tint goes with the texture pick (white over a base-color image),
    // unless the user changed it.
    if kept.color == earlier.color {
        out.color = fresh.color;
    }
    if let Some(sources) = fresh.extensions.get("texture_match_sources") {
        out.extensions.insert("texture_match_sources".into(), sources.clone());
    }
    unlabel(&mut out);
    // The review lists describe the new preparation.
    out.candidates = fresh.candidates.clone();
    out.ambiguous = fresh.ambiguous.clone();
    out
}

/// The user's own model file the project was last prepared from (the project points at the
/// staged copy), when its report and analysis can be read.
pub fn original_source(project: &Project) -> Option<String> {
    let path = Path::new(&project.preparation_report);
    let report: Receipt = load(path).ok()?;
    let analysis: Analysis = load(&asset_paths::resolve(&path.parent()?.join(report.analysis_path)).ok()?).ok()?;
    Some(analysis.source_original).filter(|source| !source.is_empty())
}
/// Another hero for the project (`Project::change_hero`). The user's own model file, from which the model
/// is prepared again, and the turn it was checked with where the project holds none (`asked_turn`) are
/// read from the preparation's record before the change clears it.
pub fn change_hero(project: &mut Project, name: String, path: String) {
    if project.original_model == path {
        return project.change_hero(name, path, None);
    }
    let own_source = original_source(project).filter(|path| Path::new(path).is_file());
    let another = || load::<Receipt>(Path::new(&project.preparation_report))
        .is_ok_and(|receipt| crate::choices::check_model_file(project, &receipt, &Reads::from_disk()).is_err());
    let turn = asked_turn(project).map(|turn| (turn, another()));
    project.change_hero(name, path, own_source.clone());
    // Not for another model file that the project names and keeps.
    if let Some((turn, another)) = turn && (!another || own_source.as_ref() == Some(&project.preparation_source)) {
        project.preparation_options.values.insert("source_rotation".into(), serde_json::json!(turn));
    }
}
/// The report a first preparation reads the carried choices from (`copied_report`, set by Save
/// as…, by Make a copy for another hero and by choosing another hero), when this preparation is
/// that one. `None` when the project carries none; `Some(Err)` when the report cannot be read.
fn copied_receipt(project: &Project) -> Option<Result<Receipt>> {
    (project.preparation_report.is_empty() && !project.copied_report.is_empty())
        .then(|| load::<Receipt>(Path::new(&project.copied_report)))
}
/// The preparation note of a project whose carried report is gone (`copied_receipt`): without it
/// the hand-over cannot tell the user's choices from the earlier preparation's automatic picks,
/// so the project starts with fresh materials and Physics & preview choices. A report in the
/// project's own folder is of the hero it had before.
pub fn copied_report_note(project: &Project) -> Option<String> {
    let gone = matches!(copied_receipt(project), Some(Err(_)));
    if gone && deadlock_project::save_copy::in_project_folder(&project.copied_report, &project.id) {
        return Some(format!(
            "The material choices and Physics & preview settings you made before choosing another hero could not be carried over: the earlier preparation report ({}) is missing or cannot be read. This happens when this project's stored data was cleared or the project comes from another computer. Check Appearance & weapons → Materials and Physics & preview.",
            project.copied_report
        ));
    }
    gone.then(|| format!(
        "The material choices and Physics & preview settings of the project this copy was made from could not be carried over: that project's preparation report ({}) is missing or cannot be read. This happens when that project's stored data was cleared or the copy comes from another computer. Check Appearance & weapons → Materials and Physics & preview.",
        project.copied_report
    ))
}
pub fn handoff(project: &Project, result: &PreparationResult) -> Result<Project> {
    if result.target_model != project.original_model {
        return Err(invalid("Prepared result targets another hero."));
    }
    let report: Receipt = load(Path::new(&result.report))?;
    // The gun parts each receipt's fitted gun disables (see the mesh mapping below).
    let disabled = |receipt: &Receipt| receipt.prepared.algorithm_audits.get("weapon").map(crate::weapon::receipt_disabled).unwrap_or_default();
    let still_off = disabled(&report);
    let earlier_report = load::<Receipt>(Path::new(&project.preparation_report)).ok();
    let same_hero_preparation = earlier_report.as_ref()
        .is_some_and(|old| old.target_model == report.target_model && old.target_sha256 == report.target_sha256);
    // A copy made for another hero (`hero_copy`) or a project given another one (`Project::change_hero`),
    // prepared for the first time: the report before, with its materials moved to this hero's folder, tells its automatic picks from
    // the user's, so the material choices carry over as they do when preparing again. A report
    // that cannot be read was named in the preparation's notes (`copied_report_note`).
    let copied_report = copied_receipt(project)
        .and_then(|read| read.ok())
        .map(|mut old| {
            let from = old.target_model.clone();
            old.prepared.materials = std::mem::take(&mut old.prepared.materials).into_iter()
                .map(|(path, choice)| (deadlock_project::hero_copy::moved_material(&path, &from, &project.original_model), choice))
                .collect();
            old
        });
    let copied = copied_report.is_some();
    let earlier_report = if copied { copied_report } else { earlier_report };
    let mut p = project.clone();
    p.copied_report.clear();
    p.dmx = result.dmx.clone();
    p.preparation_blend = result.blend.clone();
    p.preparation_report = result.report.clone();
    p.textures = result.textures.clone();
    let parent = Path::new(&result.dmx)
        .parent()
        .ok_or_else(|| invalid("Prepared DMX has no parent."))?;
    p.source_root = path_text(parent)?;
    p.source_overlay.clear();
    p.material_mapping.clear();
    p.material_remap.clear();
    p.expected_dmx_sha256.clear();
    p.mesh_template = path_text(&parent.join("mesh_mapping.vmdl"))?;
    p.skeleton_reference = path_text(&parent.join("skeleton_reference.json"))?;
    p.materials = report.prepared.materials;
    p.meshes.clear();
    p.review_lods = false;
    // The pieces kept beside the replacement are this hero's: a preparation for another hero
    // drops them; the first preparation keeps choices made for this hero before it, also on a
    // copy for another hero (`hero_copy` dropped the original hero's pieces when it was made).
    if !copied && earlier_report.is_some() && !same_hero_preparation {
        p.mesh_pieces.clear();
    }
    if same_hero_preparation || copied {
        // The mesh mapping names this hero's meshes: only the same hero keeps it.
        if same_hero_preparation {
            let available: std::collections::BTreeSet<_> = report.prepared.meshes.iter().map(|m| m.name.as_str()).collect();
            // Gun parts the earlier fitted gun disabled and this preparation's
            // gun does not come back with the hero's gun.
            let fitted_off = earlier_report.as_ref().map(disabled).unwrap_or_default();
            for (name, mapping) in &project.meshes {
                if fitted_off.contains(name) && !still_off.contains(name) && *mapping == deadlock_project::MeshMapping::One("@disable".into()) {
                    continue;
                }
                if mapping.targets().is_ok_and(|targets| targets.iter().all(|n| available.contains(n))) {
                    p.meshes.insert(name.clone(), mapping.clone());
                }
            }
            p.review_lods = project.review_lods && p.meshes.len() == project.meshes.len();
        }
        // A material whose readable name was shortened keeps its identity
        // hash; its choices and surface changes follow it to the new path.
        let renamed = renamed_materials(project.materials.keys(), &p.materials);
        for (old_name, settings) in &project.materials {
            let name = renamed.get(old_name).unwrap_or(old_name);
            if let Some(fresh) = p.materials.get(name).cloned() {
                let earlier = earlier_report.as_ref().and_then(|r| r.prepared.materials.get(old_name));
                p.materials.insert(name.clone(), refreshed_material(settings, earlier, &fresh));
            }
        }
        if let Some(rows) = p.customization.appearance.as_mut().and_then(|a| a.materials.as_mut()) {
            for row in rows {
                if let Some(path) = row.target.as_ref().and_then(|t| renamed.get(t)) { row.target = Some(path.clone()); }
            }
        }
        if !project.textures.is_empty() { p.textures = project.textures.clone(); }
    }
    if let Some(weapon) = report.prepared.algorithm_audits.get("weapon").filter(|w| !w.is_null()) {
        p.meshes.extend(crate::weapon::receipt_mappings(weapon));
    }
    p.preparation_options = report.options;
    if p.preparation_options.values.get("automatic_secondary_motion").and_then(|v|v.as_bool())==Some(true)
        && p.preparation_options.values.get("preserve_physics_bones").and_then(|v|v.as_bool())==Some(true) {
        let roots:Vec<String>=serde_json::from_value(p.preparation_options.values.get("physics_roots").cloned().unwrap_or_default())?;
        if !roots.is_empty() {
            let mut choice=project.customization.secondary_motion.clone().unwrap_or_default();
            let same_roots=project.preparation_options.values.get("physics_roots")==p.preparation_options.values.get("physics_roots");
            if !(same_hero_preparation || copied) || !same_roots {choice=Default::default();}
            // Parts the preparation no longer keeps leave the Physics page's own choices.
            keep_motion_roots(&mut choice, &roots);
            if let Some(plan) = report.prepared.algorithm_audits.get("preserved_physics_bones").cloned().and_then(|v| serde_json::from_value::<secondary_bones::PreservationPlan>(v).ok()) {
                keep_part_bones(&mut choice, &plan.groups);
            }
            choice.enabled=Some(choice.enabled.unwrap_or(true));
            choice.preset.get_or_insert_with(||"automatic".into());
            if choice.enabled==Some(true){
                p.customization.enabled=Some(true);p.customization.model_enabled=Some(true);
                if let Some(physics)=&mut p.customization.physics{physics.enabled=Some(false);}
            }
            p.customization.secondary_motion=Some(choice);
        }
    }
    let analysis_path = asset_paths::resolve(
        &Path::new(&result.report)
            .parent()
            .unwrap()
            .join(&report.analysis_path),
    )?;
    let analysis: Analysis = saved_check(Path::new(&result.report), &report.analysis_path)?;
    p.preparation_source = path_text(
        &analysis_path.parent().unwrap().join("source").join(
            Path::new(&analysis.source)
                .file_name()
                .ok_or_else(|| invalid("Analysis source filename missing."))?,
        ),
    )?;
    Ok(p)
}
/// Drops from the Physics page's choices (`customization.secondary_motion`) the
/// roots the preparation no longer keeps, with their profiles, part types and
/// left-out bones.
/// Every root still kept stays, in its order; a list left empty is removed, so
/// every kept part moves. The same rule is `motionForKept` in
/// src/preparation/savedChoices.ts.
pub fn keep_motion_roots(choice: &mut deadlock_project::customization::SecondaryMotion, kept: &[String]) {
    let keep = |root: &String| kept.contains(root);
    if let Some(roots) = &mut choice.roots {
        roots.retain(keep);
        if roots.is_empty() { choice.roots = None; }
    }
    // A map emptied here is removed (one that was saved empty stays as it is).
    fn prune<T>(map: &mut Option<BTreeMap<String, T>>, keep: impl Fn(&String) -> bool) {
        if let Some(values) = map {
            let before = values.len();
            values.retain(|root, _| keep(root));
            if values.is_empty() && before > 0 { *map = None; }
        }
    }
    prune(&mut choice.profiles, keep);
    prune(&mut choice.part_kinds, keep);
    prune(&mut choice.left_out_bones, keep);
}
/// Drops from the Physics page's left-out bones (`left_out_bones`) the bones
/// the kept parts (`groups`, the preparation's plan) no longer have, so a model
/// prepared again keeps only the choices that still apply. A part with none left
/// loses its entry, and the map is removed when no entry is left. The page
/// does the same for a part whenever one of its ticks changes.
pub fn keep_part_bones(choice: &mut deadlock_project::customization::SecondaryMotion, groups: &[secondary_bones::PhysicsGroup]) {
    let Some(map) = &mut choice.left_out_bones else { return };
    let before = map.len();
    for (root, bones) in map.iter_mut() {
        let Some(group) = groups.iter().find(|g| &g.root == root) else { continue };
        bones.retain(|bone| group.source_bones.contains(bone));
    }
    map.retain(|_, bones| !bones.is_empty());
    if map.is_empty() && before > 0 { choice.left_out_bones = None; }
}
fn prior_geometry(project: &Project) -> Option<GeometryRecord> {
    let value: serde_json::Value = load(Path::new(&project.preparation_report)).ok()?;
    serde_json::from_value(value.get("geometry_customization")?.clone()).ok()
}
fn kept_choices(o: &PreparationOptions) -> serde_json::Value {
    if o.values.get("preserve_physics_bones").and_then(|v| v.as_bool()) != Some(true) { return serde_json::Value::Null; }
    let roots = o.values.get("physics_roots").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|n| n.as_str()).collect::<std::collections::BTreeSet<_>>());
    serde_json::json!(roots)
}
/// Moving-part choices (including breast motion) changed after the accepted
/// conversion: the project's model does not have the bones they need yet.
pub fn moving_parts_changed(project: &Project) -> bool {
    !project.preparation_report.is_empty()
        && load::<Receipt>(Path::new(&project.preparation_report))
            .is_ok_and(|receipt| kept_choices(&receipt.options) != kept_choices(&project.preparation_options))
}
/// The kept moving parts (source roots) that the project's prepared model
/// hangs from another hero bone than this version would, such as the front
/// panels of a cloak prepared before the chest anchor
/// (`secondary_bones::arm_panels_moved_to_chest`, the upper arm to the chest
/// only, the case the card's words describe): Prepare model again moves them.
/// Empty when the receipt, its analysis or its moving-part record cannot be
/// read, or nothing differs.
pub fn moving_parts_prepared_earlier(project: &Project) -> Vec<String> {
    let earlier = || -> Option<Vec<String>> {
        let path = Path::new(&project.preparation_report);
        let receipt: Receipt = load(path).ok()?;
        let prepared: secondary_bones::PreservationPlan =
            serde_json::from_value(receipt.prepared.algorithm_audits.get("preserved_physics_bones")?.clone()).ok()?;
        let analysis: Analysis = load(&asset_paths::resolve(&path.parent()?.join(&receipt.analysis_path)).ok()?).ok()?;
        let gun = weapon_plan(project, &analysis, &receipt.options).ok().flatten();
        let target: Vec<Bone> = analysis.target.iter().map(Bone::from).collect();
        let current = secondary_bones::selection_for(&analysis.analysis.bones, &analysis.analysis.weighted_bones,
            &target, &receipt.options, gun.as_ref()).ok()??;
        let target_roles: BTreeMap<String, String> =
            serde_json::from_value(receipt.options.values.get("target_roles")?.clone()).ok()?;
        Some(secondary_bones::arm_panels_moved_to_chest(&prepared.groups, &current.groups, &target_roles))
    };
    if project.preparation_report.is_empty() { return vec![]; }
    earlier().unwrap_or_default()
}
/// Kept moving-part groups as (prepared root name, hero anchor), except those
/// on a fitted gun (they hang from the gun's hero bone, as the gun does):
/// the ones that hang from an arm bone the model's own arms twin are hung
/// from the twin (`own_arms::rehang`).
fn arm_parts(plan: Option<&secondary_bones::PreservationPlan>, gun: Option<&crate::weapon::Plan>) -> Vec<(String, String)> {
    let Some(plan) = plan else { return vec![] };
    let gun_anchors: std::collections::BTreeSet<&str> = gun.map(|g| g.hands()).unwrap_or_default().into_iter().map(|h| h.anchor.as_str()).filter(|a| !a.is_empty()).collect();
    plan.groups
        .iter()
        .filter(|g| !gun_anchors.contains(g.target_anchor.as_str()))
        .filter_map(|g| plan.exported_bones.get(&g.root).map(|root| (root.clone(), g.target_anchor.clone())))
        .collect()
}
/// The meshes of the user's fitted guns in the project's prepared model (every
/// hand), from its preparation receipt; empty without a receipt or a fitted gun.
pub fn fitted_gun_meshes_of(project: &Project) -> std::collections::BTreeSet<String> {
    if project.preparation_report.is_empty() {
        return Default::default();
    }
    load::<Receipt>(Path::new(&project.preparation_report))
        .ok()
        .and_then(|receipt| receipt.prepared.algorithm_audits.get("weapon").map(fitted_gun_meshes))
        .unwrap_or_default()
}
/// The meshes of the model's own fitted guns in a weapon audit (every hand).
fn fitted_gun_meshes(audit: &serde_json::Value) -> std::collections::BTreeSet<String> {
    let list = |value: Option<&serde_json::Value>| -> Vec<String> { value.and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default() };
    let hands = audit.get("hands").and_then(|h| h.as_array()).into_iter().flatten();
    list(audit.get("meshes")).into_iter().chain(hands.flat_map(|hand| list(hand.get("meshes")))).collect()
}
/// Whether a Feet on the floor way never chosen may be Shorten the shins here
/// (`fitting::default_floor`): a model with its own skeleton and no tested cloth
/// setup (which refuses the own ankles). A corrected scene keeps the way of the
/// preparation it corrects.
pub fn own_ankles_default(project: &Project, correction: bool) -> bool {
    if project.model_input_mode != ModelInputMode::RiggedHumanoid || tested_cloth(project) {
        return false;
    }
    if !correction {
        return true;
    }
    load::<Receipt>(Path::new(&project.preparation_report))
        .ok()
        .and_then(|receipt| receipt.prepared.rest_alignment.values.get("floor").and_then(|f| f.get("mode")).and_then(|m| m.as_str()).map(|m| m == crate::fitting::SHINS))
        .unwrap_or(false)
}
/// The parts of the Smoother hips note (`hip_fixes_note`), one per chosen hip fix;
/// `preparedNotes.ts` shows each in the interface language.
pub const HIP_NOTE_PARTS: [&str; 7] = [
    "hip helper joints follow the thighs ({count} found)",
    "no hip helper joints in this model",
    "wider skin hand-over applied",
    "wider skin hand-over found no skin to change",
    "push-out helpers added",
    "no push-out helpers (they need your model's own arm or ankle bones)",
    "no push-out helpers (the hero's hip or leg bones have other names)",
];
/// The Smoother hips note when the model has no skeleton of its own.
pub const HIP_NOTE_NO_SKELETON: &str = "not used (the model has no skeleton of its own)";
/// One line of what the chosen hip fixes did (Fit & review → Legs → Smoother hips):
/// each chosen fix applied, or why it could not reach the model. `pushed` is what
/// `own_arms::add_hip_push` did (None: the model got no own arm or ankle bones).
pub fn hip_fixes_note(hips: crate::fitting::HipFixes, rigged: bool, audits: &BTreeMap<String, serde_json::Value>, pushed: Option<crate::own_arms::HipPush>) -> String {
    let changed = |audit: &str| audits.get(audit).and_then(|a| a.get("meshes")).and_then(serde_json::Value::as_array).into_iter().flatten()
        .filter_map(|m| m.get("adjusted_vertices").and_then(serde_json::Value::as_u64)).sum::<u64>() > 0;
    let mut parts: Vec<String> = vec![];
    if !rigged {
        parts.push(HIP_NOTE_NO_SKELETON.into());
    } else {
        if hips.helpers {
            // How many hip helper joints the preparation found (the receipt names them).
            let found = audits.get("hip_helper_skinning").and_then(|a| a.get("helpers")).and_then(serde_json::Value::as_object).map_or(0, |h| h.len());
            parts.push(if changed("hip_helper_skinning") { HIP_NOTE_PARTS[0].replace("{count}", &found.to_string()) } else { HIP_NOTE_PARTS[1].into() });
        }
        if hips.blend {
            parts.push(HIP_NOTE_PARTS[if changed("hip_blend_skinning") { 2 } else { 3 }].into());
        }
        if hips.push {
            parts.push(HIP_NOTE_PARTS[match pushed { Some(crate::own_arms::HipPush::Added) => 4, None => 5, Some(crate::own_arms::HipPush::NoHeroBone) => 6 }].into());
        }
    }
    format!("Smoother hips: {}.", parts.join("; "))
}
/// `fitting::check_unchanged` against a receipt. A model prepared with its arms
/// fitted to the hero although the own arms were chosen (`own_arms::FALLBACK_AUDIT`)
/// is also compared as a model with the fitted arms, whose switches (Align arms to
/// hero joints, Put finger joints on the hero's) then count.
fn check_fit_unchanged(receipt: &Receipt, current: &PreparationOptions) -> Result<()> {
    crate::fitting::check_unchanged(&receipt.options, current)?;
    if receipt.prepared.algorithm_audits.contains_key(crate::own_arms::FALLBACK_AUDIT) {
        let fitted = |options: &PreparationOptions| {
            let mut options = options.clone();
            options.values.insert("fit_own_arms".into(), false.into());
            options
        };
        crate::fitting::check_unchanged(&fitted(&receipt.options), &fitted(current))?;
    }
    Ok(())
}
/// The gun is the one the conversion of `receipt` made, with the same choices and where it was
/// fitted. A corrected scene keeps that gun, so a correction is refused too: its receipt would name
/// choices the model does not have.
fn check_gun_choices(project: &Project, receipt: &Receipt, current: &PreparationOptions) -> Result<()> {
    let audit = receipt.prepared.algorithm_audits.get("weapon");
    let weapon_model = project.model_input_mode == ModelInputMode::Weapon;
    if crate::weapon::choices_changed(&receipt.options, current, audit, weapon_model, || hero_has_two_guns(project, receipt)) {
        return Err(invalid(GUN_CHOICES_CHANGED));
    }
    if crate::weapon::placement_changed(&receipt.options, current, audit, weapon_model) {
        return Err(invalid(GUN_PLACEMENT_CHANGED));
    }
    Ok(())
}
/// Whether the hero of the prepared model holds a gun in each hand, by its saved inspection; false
/// when that cannot be read.
fn hero_has_two_guns(project: &Project, receipt: &Receipt) -> bool {
    #[derive(Deserialize)]
    struct Saved { weapon_reference: Option<Guns> }
    #[derive(Deserialize)]
    struct Guns { #[serde(default)] sides: Vec<Side> }
    #[derive(Deserialize)]
    struct Side { side: String }
    let folder = Path::new(&project.preparation_report).parent().unwrap_or(Path::new("."));
    let Some(saved) = asset_paths::resolve(&folder.join(&receipt.analysis_path)).ok().and_then(|path| load::<Saved>(&path).ok()) else { return false };
    let sides = saved.weapon_reference.map(|guns| guns.sides).unwrap_or_default();
    ["left", "right"].iter().all(|hand| sides.iter().any(|s| s.side == *hand))
}
/// Whether the project uses a tested cloth setup for its hero (compiled for one
/// replacement model, so it takes no added bones).
fn tested_cloth(project: &Project) -> bool {
    let customization = &project.customization;
    customization.active()
        && customization.physics.as_ref().is_some_and(|p| p.enabled == Some(true) && p.hero_path.as_deref() == Some(project.original_model.as_str()))
}
/// Whether a conversion makes the model's own arms (`fit_own_arms` chosen):
/// with Preserve source proportions, on a model with its own skeleton, and only
/// where they can be made; everywhere else the arms are fitted to the hero (the
/// earlier way) and the reason is given (`Use::Instead`). Not chosen, Match hero
/// proportions and gun projects never use them. A corrected scene follows the
/// preparation it corrects (a corrected scene of a model with its own arms is
/// refused). The hero's animations are checked by `prepare`, and a failure to
/// make them from the fitted model is found only after Blender ran.
pub fn own_arms_use(project: &Project, analysis: &Analysis, options: &PreparationOptions, correction: bool) -> Result<crate::own_arms::Use> {
    use crate::own_arms::{Fallback, Use};
    // A corrected scene reads the choices as the model it corrects was prepared with
    // (`fitting::correction_mode`), so its own arms are found there too.
    let fit_mode = if correction { crate::fitting::correction_mode(options) } else { crate::fitting::mode(options) };
    let preserving = fit_mode.ok() == Some(crate::fitting::PRESERVE_PROPORTIONS);
    if project.model_input_mode == ModelInputMode::Weapon || !preserving || !crate::fitting::own_arms(options).unwrap_or(false) {
        return Ok(Use::Off);
    }
    if correction {
        let previous = project_receipt(Path::new(&project.preparation_report))?;
        let made = previous.prepared.algorithm_audits.get(crate::own_arms::AUDIT).and_then(|a| a.get("form")).is_some_and(|f| !f.is_null());
        return if made { Err(invalid(crate::own_arms::NO_CORRECTION)) } else { Ok(Use::Off) };
    }
    if project.model_input_mode == ModelInputMode::UnriggedHumanoid {
        return Ok(Use::Instead(Fallback::NoSkeleton));
    }
    if tested_cloth(project) {
        return Ok(Use::Instead(Fallback::Cloth));
    }
    let roles = crate::own_arms::hero_roles(&analysis.target, options);
    if crate::own_arms::extreme_hero(&analysis.target, &roles) {
        return Ok(Use::Instead(Fallback::Hero));
    }
    if ["L", "R"].iter().any(|side| crate::own_arms::arm_bones(&analysis.target_skeleton, &roles, side).is_err()) {
        return Ok(Use::Instead(Fallback::Bones));
    }
    Ok(Use::On)
}
/// One bone of a kept moving part as the Moving parts tab lists it: its name
/// in the user's model and the bone of the part it hangs from (none for the
/// part's first bone).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PartBone {
    pub name: String,
    pub parent: Option<String>,
}
/// A kept moving part (`root`) and its bones, each before the bones below it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PartBones {
    pub root: String,
    pub bones: Vec<PartBone>,
}
/// Whether the check of the prepared model found a chest pair
/// (`secondary_bones::chest_pair_bones` on its saved inspection, breast bones
/// added in Blender included), for the notice beside Breast motion on the
/// Physics & preview page, whether Breast motion is on or off. None when the
/// model was not prepared or its inspection cannot be read.
pub fn chest_pair_found(project: &Project) -> Option<bool> {
    let (bones, weighted, roles) = saved_rig(project)?;
    Some(!secondary_bones::chest_pair_bones(&bones, &weighted, &roles).is_empty())
}
/// The source rig of the prepared model's saved inspection (bones, weighted
/// bones) and the project's source body roles. None when the model was not
/// prepared or the inspection cannot be read.
fn saved_rig(project: &Project) -> Option<(Vec<Bone>, Vec<String>, BTreeMap<String, String>)> {
    if project.preparation_report.is_empty() {
        return None;
    }
    #[derive(Deserialize)]
    struct Kept { analysis_path: String }
    #[derive(Deserialize)]
    struct Saved { analysis: Rig }
    #[derive(Deserialize)]
    struct Rig { bones: Vec<Bone>, #[serde(default)] weighted_bones: Vec<String> }
    let path = Path::new(&project.preparation_report);
    let kept: Kept = load(path).ok()?;
    let saved: Saved = load(&asset_paths::resolve(&path.parent().unwrap_or(Path::new(".")).join(&kept.analysis_path)).ok()?).ok()?;
    let roles: BTreeMap<String, String> = project.preparation_options.values.get("source_roles")
        .map(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_else(|| Some(BTreeMap::new()))?;
    Some((saved.analysis.bones, saved.analysis.weighted_bones, roles))
}
/// Whether the chest pair the check found would move with Breast motion on: a
/// root a breast rule takes (`secondary_bones::still_breast_bones`) is a moving
/// part the preparation would keep then (`candidates_motion`), for the hint
/// beside Breast motion on the Physics & preview page (a named pair that no
/// rule moves is not, and preparing again does not change that). None when the
/// model was not prepared or its inspection cannot be read.
pub fn chest_pair_moves(project: &Project) -> Option<bool> {
    let (bones, weighted, roles) = saved_rig(project)?;
    let targets: BTreeMap<String, String> = project.preparation_options.values.get("target_roles")
        .map(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_else(|| Some(BTreeMap::new()))?;
    let butts = secondary_bones::butt_motion(&project.preparation_options).ok()?;
    let still = secondary_bones::still_breast_bones(&bones, &weighted, &roles);
    let groups = secondary_bones::candidates_motion(&bones, &weighted, &roles, &targets, Some(true), butts).ok()?;
    Some(groups.iter().any(|g| still.contains(&g.root)))
}
/// The kept moving parts (`physics_roots`) that stay on the chest while Breast
/// motion is off or unset: those a breast rule takes on the prepared model's
/// saved inspection (`secondary_bones::still_breast_bones`; preparation keeps
/// none of them then, `selection_for`). Empty with Breast motion on. None when
/// the model was not prepared or its inspection cannot be read. Analyze holds
/// them still (`deadlock-cloth-authoring secondary::setup_with`).
pub fn held_breast_roots(project: &Project) -> Option<Vec<String>> {
    if secondary_bones::breast_motion(&project.preparation_options).ok()? == Some(true) {
        return Some(vec![]);
    }
    let roots: Vec<String> = match project.preparation_options.values.get("physics_roots") {
        Some(saved) => serde_json::from_value(saved.clone()).ok()?,
        None => vec![],
    };
    if roots.is_empty() {
        return Some(vec![]);
    }
    let (bones, weighted, roles) = saved_rig(project)?;
    let still = secondary_bones::still_breast_bones(&bones, &weighted, &roles);
    Some(roots.into_iter().filter(|r| still.contains(r)).collect())
}
/// The bones of each moving part the prepared model keeps, read from the
/// preparation's receipt and its saved inspection (no Analyze needed, so they
/// are listed even when Analyze stops on one of them). Each part's bones come
/// depth first, in the source rig's order. Empty when the model was not
/// prepared or keeps no moving-part bones.
pub fn kept_part_bones(project: &Project) -> Result<Vec<PartBones>> {
    if project.preparation_report.is_empty() {
        return Ok(vec![]);
    }
    #[derive(Deserialize)]
    struct Kept {
        analysis_path: String,
        #[serde(default)]
        preserved_physics_bones: Option<secondary_bones::PreservationPlan>,
        #[serde(default)]
        target: Vec<Joint>,
    }
    #[derive(Deserialize)]
    struct Joint { name: String, #[serde(default)] parent: Option<String> }
    #[derive(Deserialize)]
    struct Saved { analysis: Rig }
    #[derive(Deserialize)]
    struct Rig { bones: Vec<Bone> }
    let path = Path::new(&project.preparation_report);
    let kept: Kept = load(path)?;
    let Some(plan) = kept.preserved_physics_bones.filter(|plan| !plan.groups.is_empty()) else { return Ok(vec![]) };
    let saved: Saved = load(&asset_paths::resolve(&path.parent().unwrap_or(Path::new(".")).join(&kept.analysis_path))?)?;
    let parents: BTreeMap<&str, Option<&str>> = saved.analysis.bones.iter().map(|b| (b.name.as_str(), b.parent.as_deref())).collect();
    // A bone the model hangs outside its part (a drape fan's joint, `secondary_bones::drape_fans`)
    // hangs in the part as the preparation kept it: its kept parent, named as the model names it.
    let source_of: BTreeMap<&str, &str> = plan.exported_bones.iter().map(|(s, e)| (e.as_str(), s.as_str())).collect();
    let kept_parents: BTreeMap<&str, &str> = kept.target.iter()
        .filter_map(|j| Some((*source_of.get(j.name.as_str())?, *source_of.get(j.parent.as_deref()?)?))).collect();
    Ok(plan.groups.iter().map(|group| {
        let inside = |name: &str| group.source_bones.iter().any(|b| b == name);
        let parent_of = |name: &str| parents.get(name).copied().flatten().filter(|p| inside(p)).or_else(|| kept_parents.get(name).copied().filter(|p| inside(p)));
        let mut bones = vec![];
        let mut pending = vec![group.root.as_str()];
        while let Some(name) = pending.pop() {
            if bones.iter().any(|b: &PartBone| b.name == name) { continue; }
            bones.push(PartBone { name: name.to_string(), parent: if name == group.root { None } else { parent_of(name).map(String::from) } });
            pending.extend(group.source_bones.iter().rev().filter(|b| b.as_str() != group.root && parent_of(b) == Some(name)).map(String::as_str));
        }
        PartBones { root: group.root.clone(), bones }
    }).collect())
}
/// The stored plan of the model's own arms (`own_arms`) of the project's
/// prepared model: None when it was prepared without them. The record must be
/// the one the preparation wrote (its digest is in the receipt), so the build
/// never makes or changes it.
pub fn own_arms_plan(project: &Project) -> Result<Option<crate::own_arms::Plan>> {
    if project.preparation_report.is_empty() {
        return Ok(None);
    }
    let path = Path::new(&project.preparation_report);
    let receipt = project_receipt(path)?;
    let Some(audit) = receipt.prepared.algorithm_audits.get(crate::own_arms::AUDIT) else { return Ok(None) };
    let stale = || invalid(crate::own_arms::STALE);
    if audit.get("policy").and_then(|v| v.as_str()) != Some(crate::own_arms::POLICY) {
        return Err(stale());
    }
    let file = path.parent().ok_or_else(stale)?.join(crate::own_arms::FILE);
    if !file.is_file() || audit.get("sha256").and_then(|v| v.as_str()) != Some(digest(&file).map_err(|_| stale())?.as_str()) {
        return Err(stale());
    }
    let plan: crate::own_arms::Plan = serde_json::from_slice(&fs::read(&file).map_err(|_| stale())?).map_err(|_| stale())?;
    if plan.policy != crate::own_arms::POLICY {
        return Err(stale());
    }
    Ok(Some(plan))
}
pub const MOVING_PARTS_CHANGED: &str = "Moving parts or breast motion changed after this model was prepared, so the model in use does not have their bones yet. Open Prepare model and click Prepare model again, then click Analyze project.";
/// The project's hero is not the one the model was checked and prepared for.
pub const HERO_CHANGED: &str = "The hero changed since this model was checked and prepared. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.";
/// The Gun tab's other choices are not the ones the model was prepared with (`weapon::choices_changed`).
pub const GUN_CHOICES_CHANGED: &str = "The gun choices changed since this model was prepared.";
/// The Gun tab's Exact numbers are not the ones the gun was fitted with.
pub const GUN_PLACEMENT_CHANGED: &str = "The gun's placement changed since this model was prepared.";
/// A preparation made by an older version of the app, before its current bone rules.
pub const OLDER_PREPARATION: &str = "This model was prepared by an older version of the app, which turned or sized its bones another way. Open Prepare model and click Prepare model again.";
/// The prepared model file is not the one the preparation wrote.
pub const PREPARED_CHANGED: &str = "The prepared model file changed after it was prepared (another program wrote it, or it was copied over). Open Prepare model and click Prepare model again.";
/// The prepared model file cannot be opened.
pub const PREPARED_MISSING: &str = "The prepared model file is missing or cannot be read (it was moved, renamed or deleted). Open Prepare model and click Prepare model again.";
/// The receipt of the preparation cannot be opened.
pub const RECORD_MISSING: &str = "The record of this model's preparation is missing or cannot be read (it was moved, renamed or deleted). On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.";
/// The receipt of the preparation is not one this version of the app can read.
pub const RECORD_DAMAGED: &str = "The record of this model's preparation is damaged, or another version of the app wrote it, so it cannot be used. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.";
/// The check of the model file that the preparation was made from cannot be opened.
pub const CHECK_MISSING: &str = "The check of this model's file is missing or cannot be read (its analysis.json was moved, renamed, deleted or damaged). On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.";
/// The amount a blink or a mouth made from a shape key is played with is not the one its
/// weights were made for (`check_shape_amounts`).
pub const SHAPE_AMOUNT_CHANGED: &str = "Face in the game changed since this model was prepared: the blink or the mouth made from your model's shape key was made for another angle than the one chosen now. Open Prepare model and click Prepare model again.";
/// The audits that record the angle the conversion made shape-key weights for.
const SHAPE_AUDITS: [(&str, &str); 2] = [("blink_from_shape_key", "closed_degrees"), ("mouth_from_shape_key", "jaw_degrees")];
/// A build closes the lids by each of `blinks` degrees and opens the jaw by
/// `jaw` degrees: refused when the accepted preparation made weights from a
/// shape key for another angle (the receipt keeps the angle with the weights).
/// A mouth whose lips already followed the jaw kept its weights (`kept`) and
/// plays at any angle; a part that is not played is not compared.
pub fn check_shape_amounts(project: &Project, blinks: &[f64], jaw: Option<f64>) -> Result<()> {
    if project.model_input_mode == ModelInputMode::Prepared || project.preparation_report.is_empty() {
        return Ok(());
    }
    let Ok(raw) = fs::read(&project.preparation_report) else { return Ok(()) };
    let Ok(receipt) = serde_json::from_slice::<serde_json::Value>(&raw) else { return Ok(()) };
    shape_amounts_match(|audit| receipt.get(audit), blinks, jaw).then_some(()).ok_or_else(|| invalid(SHAPE_AMOUNT_CHANGED))
}
/// `check_shape_amounts` on the audits of a receipt (`audit`: one by its name).
pub fn shape_amounts_match<'a>(audit: impl Fn(&str) -> Option<&'a serde_json::Value>, blinks: &[f64], jaw: Option<f64>) -> bool {
    let made = |(name, field): (&str, &str)| audit(name).filter(|a| a.get("kept").and_then(serde_json::Value::as_bool) != Some(true)).and_then(|a| a.get(field)).and_then(serde_json::Value::as_f64);
    let same = |made: f64, played: f64| (made - played).abs() < 1e-6;
    made(SHAPE_AUDITS[0]).is_none_or(|made| blinks.iter().all(|&played| same(made, played)))
        && made(SHAPE_AUDITS[1]).is_none_or(|made| jaw.is_none_or(|played| same(made, played)))
}
pub fn check_handoff(project: &Project) -> Result<()> {
    check_handoff_read(project, &Reads::All)
}
/// `check_handoff` for an answer that nobody asked for: it downloads no file that a cloud storage
/// keeps online, and gives the ones it left out: with any, it can tell neither that the model is up
/// to date nor that it is not. Everything else is refused as there. A file is read again only when
/// its size or modified time is another one.
pub fn check_handoff_from_disk(project: &Project) -> Result<crate::own_file::Unread> {
    let reads = Reads::from_disk();
    check_handoff_read(project, &reads)?;
    Ok(reads.unread())
}
fn check_handoff_read(project: &Project, reads: &Reads) -> Result<()> {
    let selection = provenance::customization_selection(project)?;
    if project.model_input_mode == ModelInputMode::Prepared
        && selection.props.is_empty()
        && selection.face.is_none()
    {
        if prior_geometry(project).is_none_or(|g| g.props.is_empty() && g.face.is_none()) {
            return Ok(());
        }
    }
    if project.preparation_report.is_empty() {
        return Err(invalid(
            "Prepare this humanoid and accept its review before Analyze / Build.",
        ));
    }
    let receipt = project_receipt(Path::new(&project.preparation_report))?;
    crate::choices::check_model_file(project, &receipt, reads)?;
    check_fit_unchanged(&receipt, &project.preparation_options)?;
    if receipt.prepared.algorithm_audits.contains_key(crate::own_arms::AUDIT) {
        own_arms_plan(project)?;
    }
    if receipt.prepared.rest_alignment.policy != crate::weapon::POLICY {
        crate::fitting::check_policy(&receipt.options, &receipt.prepared.rest_alignment.policy)?;
    }
    if kept_choices(&receipt.options) != kept_choices(&project.preparation_options) {
        return Err(invalid("The moving-part choices changed since this model was prepared. Open Prepare model and click Prepare model again before building."));
    }
    provenance::check_clothing_read(project, receipt.clothing_selection.as_ref(), reads)?;
    provenance::check_customization_read(project, &receipt.geometry_customization, reads)?;
    provenance::check_weapon_file_read(&project.preparation_options, receipt.weapon_file_selection.as_ref(), reads)?;
    if ![REST_POLICY, crate::following::POLICY, crate::fitting::PROPORTIONS_POLICY, crate::weapon::POLICY]
        .contains(&receipt.prepared.rest_alignment.policy.as_str())
    {
        return Err(invalid(OLDER_PREPARATION));
    }
    if receipt.export_validation.target_scale_audit.policy != transforms::SCALE_POLICY {
        return Err(invalid(OLDER_PREPARATION));
    }
    if receipt.target_model != project.original_model {
        return Err(invalid(HERO_CHANGED));
    }
    // After the changes that need the model file read again: these need only Prepare model.
    crate::choices::check(project, &receipt, &project.preparation_options)?;
    check_gun_choices(project, &receipt, &project.preparation_options)?;
    let Some(found) = reads.digest(Path::new(&project.dmx)) else { return Ok(()) };
    let found = found.map_err(|e| invalid(format!("{PREPARED_MISSING}\n{}: {e}", project.dmx)))?;
    if found != receipt.dmx_sha256 {
        return Err(invalid(PREPARED_CHANGED));
    }
    Ok(())
}
pub fn resume(project: &Project) -> Result<(Analysis, PreparationResult, Receipt)> {
    let path = Path::new(&project.preparation_report);
    let report = project_receipt(path)?;
    if report.target_model != project.original_model {
        return Err(invalid(HERO_CHANGED));
    }
    let mut analysis: Analysis = saved_check(path, &report.analysis_path)?;
    let analysis_path = asset_paths::resolve(
        &path
            .parent()
            .unwrap_or(Path::new("."))
            .join(&report.analysis_path),
    )?;
    if analysis.target_model != project.original_model {
        return Err(invalid(HERO_CHANGED));
    }
    let root = analysis_path.parent().unwrap();
    analysis.root = path_text(root)?;
    fn moved(root: &Path, path: &str) -> Result<String> {
        path_text(
            &root.join(
                Path::new(path)
                    .file_name()
                    .ok_or_else(|| invalid("Source filename missing."))?,
            ),
        )
    }
    analysis.source = moved(&root.join("source"), &analysis.source)?;
    // A check of an earlier version did not write them down; its staging record has them.
    if analysis.source_files.is_none() {
        analysis.source_files = provenance::source_proof(Path::new(&analysis.source_original), Path::new(&analysis.source)).ok();
    }
    if analysis.own_model_file.is_none() {
        analysis.own_model_file = crate::own_file::of_check(&analysis);
    }
    if let Some(c) = &mut analysis.clothing {
        c.source = moved(&root.join("clothing"), &c.source)?;
    }
    if let Some(gun) = &mut analysis.weapon_file {
        gun.source = moved(&root.join("weapon-file"), &gun.source)?;
    }
    for (i, prop) in analysis.geometry_customization.props.iter_mut().enumerate() {
        prop.source = moved(&root.join("props").join(i.to_string()), &prop.source)?;
    }
    let result = PreparationResult {
        dmx: project.dmx.clone(),
        blend: project.preparation_blend.clone(),
        report: path_text(path)?,
        textures: project.textures.clone(),
        target_model: report.target_model.clone(),
        warnings: report.prepared.warnings.clone(),
        leg_fit: leg_fit(&report.prepared.rest_alignment),
        own_arms: own_arms_summary(&report.prepared.algorithm_audits, path),
        own_arms_fallback: own_arms_fallback(&report.prepared.algorithm_audits),
        face_reach: face_reach(&report.prepared.algorithm_audits),
        mouth_kept: mouth_kept(&report.prepared.algorithm_audits),
    };
    Ok((analysis, result, report))
}
/// How `inspect` begins the note that it turned a model lying down upright by itself.
const TURNED_BY_ITSELF: &str = "The source was not standing upright, so it was rotated";
/// The orientation that the check in the folder `root` was asked for; `used` is the one it used. A check of an earlier
/// version (without `checked_with`) has it in the job of its first look at the file. Where that is gone, it is the one used,
/// or none where the check says that the app turned the model by itself: those versions did so only then.
pub(crate) fn asked_of(root: &Path, checked: Option<&CheckedWith>, used: [f64; 3], notes: &[String]) -> [f64; 3] {
    if let Some(checked) = checked {
        return checked.rotation;
    }
    match first_job_turn(root) {
        Some(turn) => turn,
        None if notes.iter().any(|note| note.starts_with(TURNED_BY_ITSELF)) => [0.; 3],
        None => used,
    }
}
/// The orientation in the job of the first look at the model file, of the check in the folder `root`.
fn first_job_turn(root: &Path) -> Option<[f64; 3]> {
    #[derive(Deserialize)]
    struct Job { rotation: [f64; 3] }
    load::<Job>(&root.join("analysis").join("job.json")).ok().map(|job| job.rotation)
}
/// The orientation asked for of the check that the preparation with the receipt `report` was made from (`asked_of`), zeros
/// for none; also where that check (`analysis.json`) is missing or damaged and the records beside it still tell. `None`
/// where they do not.
pub fn turn_of_check(report: &Path) -> Option<[f64; 3]> {
    #[derive(Deserialize)]
    struct Report { analysis_path: String }
    #[derive(Deserialize)]
    struct Asked { checked_with: CheckedWith }
    #[derive(Deserialize)]
    struct Saved { rotation: [f64; 3], #[serde(default)] checked_with: Option<CheckedWith>, analysis: Notes }
    #[derive(Deserialize)]
    struct Notes { #[serde(default)] warnings: Vec<String> }
    let path = load::<Report>(report).ok()?.analysis_path;
    let root = asset_paths::resolve(report.parent()?.join(&path).parent()?).ok()?;
    if let Ok(saved) = saved_check::<Saved>(report, &path) {
        return Some(asked_of(&root, saved.checked_with.as_ref(), saved.rotation, &saved.analysis.warnings));
    }
    // One that is damaged may still hold this part.
    saved_check::<Asked>(report, &path).ok().map(|saved| saved.checked_with.rotation).or_else(|| first_job_turn(&root))
}
/// `turn_of_check` for the check behind the project's prepared model, where the project says no orientation of its own
/// (`source_rotation`, which earlier versions did not write). `None` for no turn, and where the records do not tell.
pub fn asked_turn(project: &Project) -> Option<[f64; 3]> {
    if project.model_input_mode == ModelInputMode::Prepared || project.preparation_report.is_empty()
        || project.preparation_options.values.get("source_rotation").is_some_and(|turn| !turn.is_null()) {
        return None;
    }
    turn_of_check(Path::new(&project.preparation_report)).filter(|turn| *turn != [0.; 3])
}
pub fn required_prop_meshes(project: &Project) -> Result<Vec<String>> {
    let selection = provenance::customization_selection(project)?;
    if selection.props.is_empty()
        && selection.face.is_none()
        && prior_geometry(project).is_none_or(|g| g.props.is_empty() && g.face.is_none())
    {
        return Ok(vec![]);
    }
    check_handoff(project)?;
    let receipt = project_receipt(Path::new(&project.preparation_report))?;
    if (!selection.props.is_empty() && receipt.attached_prop_meshes.is_empty())
        || receipt.attached_prop_meshes.iter().any(String::is_empty)
    {
        return Err(invalid(
            "Preparation receipt has no valid attached prop meshes. Prepare again before building.",
        ));
    }
    Ok(receipt.attached_prop_meshes)
}

#[cfg(all(test, windows))]
mod long_copies {
    use super::*;
    use deadlock_core::process::{CommandSpec, ProcessResult, ToolExecutor};
    struct Never;
    impl ToolExecutor for Never {
        fn run(&self, _: &CommandSpec) -> deadlock_core::Result<ProcessResult> { unreachable!() }
    }
    /// The message of a copy that Blender could not open: which file, and both numbers; the sentence before follows.
    #[test]
    fn a_copy_too_long_for_blender_names_the_chosen_file() {
        let temp = tempfile::tempdir().unwrap();
        let service = PreparationService::new(temp.path().into(), BlenderBridge { executable: "blender.exe".into(), executor: std::sync::Arc::new(Never) });
        let home = asset_paths::resolve(temp.path()).unwrap();
        let folder = home.join("w".repeat(240 - home.display().to_string().len() - 1));
        let name = format!("{}.fbx", "n".repeat(20));
        fs::write(temp.path().join(&name), b"model").unwrap();
        // A glTF whose data file gets the long path.
        fs::create_dir_all(temp.path().join("d")).unwrap();
        fs::write(temp.path().join("d").join("0123456789012.bin"), b"0000").unwrap();
        fs::write(temp.path().join("a.gltf"), r#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":4,"uri":"d/0123456789012.bin"}]}"#).unwrap();
        use source::Chosen::*;
        for (chosen, file, used) in [(Model, "the model file", "a file of the model"), (Gun, "the gun file", "a file of the gun"), (Garment, "the garment file", "a file of the added garment"), (Prop(2), "the file of attached prop 2", "a file of attached prop 2")] {
            for (source, what, copy, units) in [(name.as_str(), file, name.as_str(), 265), ("a.gltf", used, "0123456789012.bin", 260)] {
                let error = service.stage(temp.path().join(source).to_str().unwrap(), &folder, chosen).unwrap_err();
                let crate::Error::Core(deadlock_core::CoreError::Integrity(said)) = error else { panic!("{error:?}") };
                let (message, details) = said.split_once('\n').unwrap();
                assert_eq!(message, format!("The path of {what} ({copy}) is too long for Blender: it would have {units} characters in the workspace, and Blender opens only paths shorter than 260."));
                assert!(details.contains(copy) && details.contains(&format!("its path there would be {units} characters, and Blender can only open paths shorter than 260")), "{details}");
            }
        }
    }
    /// An MMD file is opened where it is: its own path is the one named.
    #[test]
    fn an_mmd_file_on_a_path_too_long_for_blender_is_named() {
        let temp = tempfile::tempdir().unwrap();
        let service = PreparationService::new(temp.path().into(), BlenderBridge { executable: "blender.exe".into(), executor: std::sync::Arc::new(Never) });
        let home = asset_paths::resolve(temp.path()).unwrap();
        let folder = home.join("m".repeat(252 - home.display().to_string().len() - 1));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("gun.pmx");
        fs::write(&file, b"PMX ").unwrap();
        let error = service.stage(file.to_str().unwrap(), &home.join("w"), source::Chosen::Gun).unwrap_err();
        let crate::Error::Core(deadlock_core::CoreError::Integrity(said)) = error else { panic!("{error:?}") };
        let (message, details) = said.split_once('\n').unwrap();
        assert_eq!(message, "The path of the gun file (gun.pmx) is too long for Blender: it has 260 characters, and Blender opens only paths shorter than 260.");
        assert!(details.starts_with("The model file ") && details.contains("its path is 260 characters"), "{details}");
        // Blender opens it where it is: the Workspace folder changes nothing.
        assert!(details.ends_with(r"Move the model's folder to a shorter path, for example C:\Models.") && !details.contains("Workspace"), "{details}");
    }
    /// Blender writes a copy of a .blend under a name one character longer first.
    #[test]
    fn a_blend_copy_leaves_room_for_the_name_blender_writes() {
        let temp = tempfile::tempdir().unwrap();
        let service = PreparationService::new(temp.path().into(), BlenderBridge { executable: "blender.exe".into(), executor: std::sync::Arc::new(Never) });
        let home = asset_paths::resolve(temp.path()).unwrap();
        fs::write(temp.path().join("a.blend"), b"BLENDER-v").unwrap();
        // 259 characters for the copy itself.
        let folder = home.join("w".repeat(251 - home.display().to_string().len() - 1));
        let error = service.stage(temp.path().join("a.blend").to_str().unwrap(), &folder, source::Chosen::Model).unwrap_err().to_string();
        assert!(error.contains("(a.blend) is too long for Blender: it would have 260 characters"), "{error}");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// The MMD panel of a shape key (worker.py) reaches the page; an analysis saved without it
    /// reads as before and is saved without it.
    #[test]
    fn a_morphs_mmd_panel_round_trips_and_stays_absent_when_unknown() {
        let old: Morph = serde_json::from_value(serde_json::json!({"name": "Face/眉上", "mesh": "Face", "shape": "眉上"})).unwrap();
        assert_eq!(old.panel, None);
        assert!(serde_json::to_value(&old).unwrap().get("panel").is_none());
        let filed: Morph = serde_json::from_value(serde_json::json!({"name": "Face/眉上", "mesh": "Face", "shape": "眉上", "panel": "brows"})).unwrap();
        assert_eq!(filed.panel.as_deref(), Some("brows"));
        assert_eq!(serde_json::to_value(&filed).unwrap()["panel"], "brows");
        // The worker lists the panel with each morph, read before the character is isolated.
        let worker = include_str!("../resources/blender/worker.py");
        assert!(worker.contains("MORPH_PANELS.update(") && worker.contains("{'panel':MORPH_PANELS[o.as_pointer()][key.name]}"));
        let helpers = include_str!("../resources/blender/source_helpers.py");
        assert!(helpers.contains("_PANELS = {0: 'other', 1: 'brows', 2: 'eyes', 3: 'mouth', 4: 'other',"));
    }
    #[test]
    fn shortened_material_names_keep_their_choices_by_identity_hash() {
        let root = "models/heroes_staging/haze/materials/prepared";
        let new: BTreeMap<String, MaterialChoices> = [
            format!("{root}/optional_frost___translu_2362886d.vmat"),
            format!("{root}/cloth1_122bd52d.vmat"),
            format!("{root}/a_0000000a.vmat"),
            format!("{root}/b_0000000a.vmat"),
        ]
        .into_iter()
        .map(|k| (k, MaterialChoices::default()))
        .collect();
        let old = [
            format!("{root}/optional_frost___translucent_pale_ice_2362886d.vmat"),
            format!("{root}/cloth1_122bd52d.vmat"),
            format!("{root}/long_name_of_a_0000000a.vmat"),
            "models/heroes_staging/haze/materials/other/frost_2362886d.vmat".to_string(),
        ];
        let renamed = renamed_materials(old.iter(), &new);
        // Unchanged paths need nothing; two new paths with one hash are ambiguous;
        // only the prepared-material folder counts.
        assert_eq!(renamed, BTreeMap::from([(old[0].clone(), format!("{root}/optional_frost___translu_2362886d.vmat"))]));
    }
    #[test]
    fn preparing_again_refreshes_automatic_texture_picks_and_keeps_user_choices() {
        let textures = |pairs: &[(&str, &str)]| Some(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>());
        let material = |t: Option<BTreeMap<String, String>>, color: [f64; 3]| MaterialChoices { textures: t, color: Some(color), confirmed: Some(true), ..Default::default() };
        // The previous preparation picked an MMD sphere map for color and no
        // normal; the project still holds that pick (in an older run's folder).
        let earlier = material(textures(&[("color", "C:/w/prep-2/textures/body_color_cd89ade64349.png")]), [1., 1., 1.]);
        let kept = material(textures(&[("color", "../w/prep-1/textures/body_color_cd89ade64349.png")]), [1., 1., 1.]);
        let fresh = material(textures(&[("color", "C:/w/prep-3/textures/body_color_a3712397e07c.png"), ("normal", "C:/w/prep-3/textures/body_normal_0123456789ab.png")]), [1., 1., 1.]);
        let out = refreshed_material(&kept, Some(&earlier), &fresh);
        assert_eq!(out.textures, fresh.textures);
        assert_eq!(out.confirmed, Some(true));
        // A texture or tint the user chose stays.
        let chosen = material(textures(&[("color", "D:/my art/body_fixed.png")]), [0.8, 0.7, 0.6]);
        let out = refreshed_material(&chosen, Some(&earlier), &fresh);
        assert_eq!(out.textures.unwrap()["color"], "D:/my art/body_fixed.png");
        assert_eq!(out.color, Some([0.8, 0.7, 0.6]));
        // A channel the previous run could not fill (a BMP sphere map) is filled now.
        let unfilled = material(Some(BTreeMap::new()), [1., 1., 1.]);
        let out = refreshed_material(&unfilled, Some(&material(Some(BTreeMap::new()), [1., 1., 1.])), &fresh);
        assert_eq!(out.textures, fresh.textures);
        // Without the previous preparation's report nothing is replaced.
        assert_eq!(refreshed_material(&kept, None, &fresh), kept);
        // A face layer found by the new preparation always arrives, even when
        // nothing else about the material changed.
        let mut layer = kept.clone();
        layer.extensions.insert("face_layer".into(), serde_json::json!("blush"));
        assert_eq!(refreshed_material(&kept, Some(&kept), &layer).extensions.get("face_layer"), Some(&serde_json::json!("blush")));
        assert!(!refreshed_material(&layer, Some(&layer), &kept).extensions.contains_key("face_layer"));
    }
    #[test]
    fn preparing_again_with_plain_metal_on_drops_a_metalness_that_is_still_the_previous_preparation_s() {
        use deadlock_project::customization::NumericChoice;
        let metal = |value: Option<f64>| MaterialChoices { metalness: value.map(NumericChoice::Value), confirmed: Some(true), ..Default::default() };
        // The previous preparation took Metallic 1 from the file; this one takes none.
        let (earlier, fresh) = (metal(Some(1.)), metal(None));
        // Switch off: the project keeps what it had.
        assert_eq!(refreshed_material_with(&earlier, Some(&earlier), &fresh, false).metalness, Some(NumericChoice::Value(1.)));
        // Switch on (the app): untouched since that preparation, it follows the new one;
        assert_eq!(refreshed_material(&earlier, Some(&earlier), &fresh).metalness, None);
        assert_eq!(refreshed_material_with(&earlier, Some(&earlier), &fresh, true).metalness, None);
        // a value the user chose stays;
        assert_eq!(refreshed_material_with(&metal(Some(0.3)), Some(&earlier), &fresh, true).metalness, Some(NumericChoice::Value(0.3)));
        // without the previous report nothing is replaced.
        assert_eq!(refreshed_material_with(&earlier, None, &fresh, true).metalness, Some(NumericChoice::Value(1.)));
        // A first preparation (nothing earlier in the project) has the new value already.
        assert_eq!(refreshed_material_with(&fresh, Some(&fresh), &fresh, true).metalness, None);
    }
    #[test]
    fn the_surface_marks_of_the_new_preparation_always_arrive() {
        use deadlock_project::source_surfaces::{COLOR_ALPHA, TWO_SIDED};
        let plain = MaterialChoices { confirmed: Some(true), ..Default::default() };
        let mut marked = plain.clone();
        marked.extensions.insert(TWO_SIDED.into(), serde_json::json!(true));
        marked.extensions.insert(COLOR_ALPHA.into(), serde_json::json!(true));
        let out = refreshed_material(&plain, Some(&plain), &marked);
        assert_eq!((out.extensions.get(TWO_SIDED), out.extensions.get(COLOR_ALPHA)), (Some(&serde_json::json!(true)), Some(&serde_json::json!(true))));
        let out = refreshed_material(&marked, Some(&marked), &plain);
        assert!(!out.extensions.contains_key(TWO_SIDED) && !out.extensions.contains_key(COLOR_ALPHA));
        // With no marks anywhere (every switch off) the material is what it was.
        assert_eq!(refreshed_material(&plain, Some(&plain), &plain), plain);
    }
    #[test]
    fn the_worker_hears_of_a_surface_switch_only_when_it_is_on() {
        let request = |on: bool| Request::Prepare {
            source: "model.fbx".into(),
            mode: ModelInputMode::RiggedHumanoid,
            target: Vec::new(),
            hero_root: "models/heroes_wip/test".into(),
            options: Default::default(),
            rotation: [0.; 3],
            correction: false,
            garment_source: None,
            face: None,
            props: Vec::new(),
            weapon: None,
            gun_bones: BTreeMap::new(),
            breast_bones: None,
            weapon_source: None,
            chest_anchor: false,
            wider_detection: false,
            knees_from_joints: on,
            drape_fans: on,
            thigh_twist: on,
            hip_helpers: on,
            hip_blend: on,
            plain_metal: on,
            two_sided: on,
            color_alpha: on,
            sheets: None,
            corrected_leg_fit: None,
        };
        let off = serde_json::to_value(request(false)).unwrap();
        for key in ["plain_metal", "two_sided", "color_alpha", "knees_from_joints", "drape_fans", "thigh_twist", "hip_helpers", "hip_blend"] {
            assert!(off.get(key).is_none(), "{key} written while off");
        }
        let on = serde_json::to_value(request(true)).unwrap();
        for key in ["plain_metal", "two_sided", "color_alpha", "knees_from_joints", "drape_fans", "thigh_twist", "hip_helpers", "hip_blend"] {
            assert_eq!(on[key], serde_json::json!(true), "{key}");
        }
    }
    #[test]
    fn the_smoother_hips_note_names_each_chosen_fix_and_why_one_could_not_reach_the_model() {
        use crate::fitting::HipFixes;
        use crate::own_arms::HipPush;
        let changed = |n: u64| serde_json::json!({"meshes": [{"mesh": "a", "adjusted_vertices": 0}, {"mesh": "b", "adjusted_vertices": n}]});
        let mut audits = BTreeMap::new();
        audits.insert("hip_helper_skinning".to_string(), changed(0));
        audits.insert("hip_blend_skinning".to_string(), changed(7));
        let all = HipFixes { helpers: true, blend: true, push: true };
        assert_eq!(hip_fixes_note(all, true, &audits, Some(HipPush::Added)),
            "Smoother hips: no hip helper joints in this model; wider skin hand-over applied; push-out helpers added.");
        assert_eq!(hip_fixes_note(HipFixes { push: true, ..Default::default() }, true, &audits, Some(HipPush::NoHeroBone)),
            "Smoother hips: no push-out helpers (the hero's hip or leg bones have other names).");
        assert_eq!(hip_fixes_note(HipFixes { blend: true, ..Default::default() }, true, &BTreeMap::new(), None),
            "Smoother hips: wider skin hand-over found no skin to change.");
        assert_eq!(hip_fixes_note(all, false, &audits, None), "Smoother hips: not used (the model has no skeleton of its own).");
        // Found helpers: the note says how many (the receipt names them).
        audits.insert("hip_helper_skinning".to_string(), serde_json::json!({"helpers": {"helper_a": "thigh_l", "helper_b": "thigh_r"}, "meshes": [{"mesh": "a", "adjusted_vertices": 5}]}));
        assert_eq!(hip_fixes_note(HipFixes { helpers: true, ..Default::default() }, true, &audits, None),
            "Smoother hips: hip helper joints follow the thighs (2 found).");
        // One sentence: the page shows a note sentence by sentence.
        for part in HIP_NOTE_PARTS.iter().chain([&HIP_NOTE_NO_SKELETON]) {
            assert!(!part.contains(". ") && !part.contains(';'), "{part}");
        }
    }
    #[test]
    fn a_base_color_picked_by_file_name_is_refreshed_like_any_automatic_pick() {
        let textures = |pairs: &[(&str, &str)]| Some(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>());
        let source = |label: &str| serde_json::json!({"color": label});
        let mut earlier = MaterialChoices { textures: Some(BTreeMap::new()), color: Some([0.8, 0.8, 0.8]), confirmed: Some(false), ..Default::default() };
        earlier.extensions.insert("texture_match_sources".into(), source("Blender image connection"));
        let mut fresh = MaterialChoices { textures: textures(&[("color", "C:/w/prep-2/textures/mi_hair_color_0123456789ab.jpg")]), color: Some([1., 1., 1.]), confirmed: Some(false), ..Default::default() };
        fresh.extensions.insert("texture_match_sources".into(), source("Image file name beside the model"));
        // The project still holds the earlier preparation's empty pick.
        let out = refreshed_material(&earlier, Some(&earlier), &fresh);
        assert_eq!((out.textures, out.color, out.confirmed), (fresh.textures.clone(), fresh.color, Some(false)));
        assert_eq!(out.extensions["texture_match_sources"], source("Image file name beside the model"));
        // An image the user chose meanwhile stays, without the earlier run's
        // label for the channel it found nothing for.
        let chosen = MaterialChoices { textures: textures(&[("color", "D:/art/hair.png")]), ..earlier.clone() };
        let out = refreshed_material(&chosen, Some(&earlier), &fresh);
        assert_eq!((&out.textures, out.color, out.confirmed), (&chosen.textures, chosen.color, chosen.confirmed));
        assert_eq!(out.extensions["texture_match_sources"], serde_json::json!({}));
    }
    /// Two materials sharing one image whose file was missing, and a third
    /// material (a prop's, left out of this run) with its own image. The user
    /// picked the prop's image for the second material by hand. Preparing
    /// again with the images found keeps that pick (it was not automatic),
    /// gives the first material the shared image, and labels only images the
    /// preparation found.
    #[test]
    fn preparing_again_keeps_a_hand_pick_and_labels_only_found_images() {
        let label = || serde_json::json!({"color": "Blender image connection", "opacity": "Blender image connection"});
        let material = |color: Option<&str>| {
            let mut m = MaterialChoices {
                textures: Some(color.map(|p| BTreeMap::from([("color".to_string(), p.to_string())])).unwrap_or_default()),
                color: Some([1., 1., 1.]),
                confirmed: Some(false),
                ..Default::default()
            };
            m.extensions.insert("texture_match_sources".into(), label());
            m
        };
        // The earlier run found nothing and still wrote its labels.
        let earlier = material(None);
        let mut whites = material(Some("D:/art/T_Sample_Prop.jpg"));
        whites.confirmed = Some(true);
        let fresh_face = {
            let mut m = material(Some("C:/w/prep-2/textures/mi_whites_color_0092be636f5d.jpg"));
            m.extensions.insert("texture_match_sources".into(), serde_json::json!({"color": "Blender image connection"}));
            m
        };
        let mut fresh_face = fresh_face;
        fresh_face.candidates = Some(BTreeMap::from([("color".to_string(), vec!["C:/w/prep-2/textures/mi_whites_color_0092be636f5d.jpg".to_string()])]));
        let out = refreshed_material(&whites, Some(&earlier), &fresh_face);
        assert_eq!(out.textures.as_ref().unwrap()["color"], "D:/art/T_Sample_Prop.jpg");
        assert_eq!(out.confirmed, Some(true));
        assert_eq!(out.ambiguous, whites.ambiguous);
        assert_eq!(out.extensions["texture_match_sources"], serde_json::json!({}));
        // The image found now is offered beside the hand pick.
        assert_eq!(out.candidates.as_ref().unwrap()["color"], vec!["C:/w/prep-2/textures/mi_whites_color_0092be636f5d.jpg".to_string()]);
        // Only the hand pick and its offer differ from the material as it was.
        let mut expected = whites.clone();
        expected.candidates = out.candidates.clone();
        expected.extensions = out.extensions.clone();
        assert_eq!(out, expected);
        // A prepared copy of the very file the user picked is not offered.
        let temp = tempfile::tempdir().unwrap();
        let (picked, copy) = (temp.path().join("T_Sample_Face.jpg"), temp.path().join("mi_face_color_0092be636f5d.jpg"));
        std::fs::write(&picked, b"same pixels").unwrap();
        std::fs::write(&copy, b"same pixels").unwrap();
        let mut face = material(Some(picked.to_str().unwrap()));
        face.confirmed = Some(true);
        let mut fresh_copy = material(Some(copy.to_str().unwrap()));
        fresh_copy.candidates = Some(BTreeMap::from([("color".to_string(), vec![copy.to_string_lossy().into_owned()])]));
        let out = refreshed_material(&face, Some(&earlier), &fresh_copy);
        assert!(out.candidates.unwrap_or_default().get("color").is_none());
        assert_eq!(out.textures, face.textures);
        // A material the user had not touched takes the image found now.
        let untouched = refreshed_material(&earlier, Some(&earlier), &fresh_face);
        assert_eq!(untouched.textures, fresh_face.textures);
        assert_eq!(untouched.extensions["texture_match_sources"], serde_json::json!({"color": "Blender image connection"}));
    }
    /// The page's line about the own arms: shoulder widths from the plan's upper-arm twins and the
    /// parts the receipt says hang from them; nothing without the audit or the plan.
    #[test]
    fn the_own_arms_summary_reads_the_plan_beside_the_report() {
        let folder = tempfile::tempdir().unwrap();
        let report = folder.path().join("preparation-report.json");
        let twin = |side: &str, own: f64, hero: f64| crate::own_arms::Twin {
            hero: format!("arm_upper_{side}"), twin: format!("dmb_own_arm_upper_{side}"), parent: String::new(), source: None,
            own_position: [0., own, 50.], hero_position: [0., hero, 50.], moved_inches: 0.,
        };
        let plan = crate::own_arms::Plan { twins: vec![twin("L", 5.15, 7.1), twin("R", -5.15, -7.1)], ..Default::default() };
        let mut audits = BTreeMap::new();
        assert_eq!(own_arms_summary(&audits, &report), None, "without the audit there are no own arms");
        audits.insert(crate::own_arms::AUDIT.to_string(), serde_json::json!({"policy": crate::own_arms::POLICY, "parts_on_arms": [{}, {}, {}]}));
        assert_eq!(own_arms_summary(&audits, &report), None, "without the plan nothing is said");
        fs::write(folder.path().join(crate::own_arms::FILE), serde_json::to_vec(&plan).unwrap()).unwrap();
        assert_eq!(own_arms_summary(&audits, &report), Some(OwnArmsSummary { shoulders_inches: 10.3, hero_shoulders_inches: 14.2, parts_on_arms: 3 }));
        audits.insert(crate::own_arms::AUDIT.to_string(), serde_json::json!({"policy": crate::own_arms::POLICY}));
        assert_eq!(own_arms_summary(&audits, &report).map(|s| s.parts_on_arms), Some(0));
    }
}
