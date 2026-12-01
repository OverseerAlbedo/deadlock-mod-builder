//! Hash-bound import, prepare, correction, resume and handoff workflow.
use crate::{
    Result,
    algorithms::{self, Bone, Suggestions},
    blender::{BlenderBridge, Request},
    digest, invalid, path_text,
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
    /// The Gun tab's gun file; conversion adds it the same way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_file: Option<WeaponFileRecord>,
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
    let twin = |side: &str| plan.twins.iter().find(|t| t.hero == format!("arm_upper_{side}"));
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
    fn step<T>(&self, name: &str, operation: impl FnOnce() -> Result<T>) -> Result<T> {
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
            source::resolve_source(input)
        })?;
        let geometry = provenance::customization_selection(project)?;
        let clothing = provenance::clothing_selection(project)?;
        let garment = if let Some(c) = &clothing {
            if c.mode != "weighted" {
                return Err(invalid(
                    "New simulated cloth requires separately validated Source 2 simulation data. Choose clothing that follows the body.",
                ));
            }
            let garment = source::resolve_source(&c.source)?;
            if garment == source {
                return Err(invalid(
                    "The clothing file is the same as the character source. Turn off Add clothing if it is already included.",
                ));
            }
            Some(garment)
        } else {
            None
        };
        let weapon_file = provenance::weapon_file_selection(&project.preparation_options)?;
        let gun = match &weapon_file {
            Some(selection) => {
                let gun = source::resolve_source(&selection.source)?;
                if gun == source {
                    return Err(invalid(
                        "The gun file is the character source itself. Clear the gun file and choose the gun in the Gun tab instead.",
                    ));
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
            source::stage_source_with_cancel(
                input,
                &root.join("source"),
                Some(&self.bridge),
                &self.cancel,
            )
        })?;
        let clothing = if let (Some(mut selection), Some(garment)) = (clothing, garment) {
            let local = self.step("Stage fitted garment and dependencies", || {
                source::stage_source_with_cancel(
                    &path_text(&garment)?,
                    &root.join("clothing"),
                    Some(&self.bridge),
                    &self.cancel,
                )
            })?;
            selection.source_files = provenance::source_proof(&garment, &local)?;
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
                source::stage_source_with_cancel(
                    &path_text(&gun)?,
                    &root.join("weapon-file"),
                    Some(&self.bridge),
                    &self.cancel,
                )
            })?;
            selection.source_files = provenance::source_proof(&gun, &local)?;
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
        for (index, prop) in geometry.props.into_iter().enumerate() {
            if !target
                .iter()
                .any(|b| Some(b.name.as_str()) == prop.bone.as_deref())
            {
                return Err(invalid("Choose an existing target bone for the prop."));
            }
            let prop_source = source::resolve_source(prop.source.as_deref().unwrap_or_default())?;
            if prop_source == source {
                return Err(invalid(
                    "The attached prop source is the whole character. Choose a separate rigid prop file.",
                ));
            }
            let local = self.step(
                &format!("Stage rigid prop {} and dependencies", index + 1),
                || {
                    source::stage_source_with_cancel(
                        &path_text(&prop_source)?,
                        &root.join("props").join(index.to_string()),
                        Some(&self.bridge),
                        &self.cancel,
                    )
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
                return Err(invalid(
                    "An attached prop must be rigid geometry without its own skeleton or shape keys.",
                ));
            }
            props.push(PropRecord {
                selection: PropSelection {
                    choice: prop,
                    mode: Some("rigid".into()),
                    source_files: provenance::source_proof(&prop_source, &local)?,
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
            ..Default::default()
        };
        let mut rotation = rotation;
        let mut info: Inspection = self.step("Inspect source geometry in Blender", || {
            self.bridge.inspect_with(&local, &root.join("analysis"), rotation, &inputs)
        })?;
        // Sources exported lying down (Y-up without axis conversion, or on
        // their side) are turned upright automatically when the user did not
        // choose a rotation. Recognition is repeated on the turned source.
        if rotation == [0.; 3] && !info.bones.is_empty() {
            let named = crate::automap::roles(&info.bones, &info.weighted_bones, &Default::default())?;
            if let Some(turn) = crate::structure::orientation(&info.bones, &info.weighted_bones, &named.roles) {
                rotation = turn.rotation;
                info = self.step("Inspect upright source geometry in Blender", || {
                    self.bridge.inspect_with(&local, &root.join("analysis-upright"), rotation, &inputs)
                })?;
                info.warnings.push(format!(
                    "The source was not standing upright, so it was rotated {}° (X, Y, Z) before inspection. Check the mapping preview; set Source orientation yourself to override this.",
                    rotation.iter().map(|v| format!("{v}")).collect::<Vec<_>>().join(", ")
                ));
            }
        }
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
            let found = secondary_bones::breast_bones_with(&info.bones, &info.weighted_bones, &named.roles, !earlier);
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
            weapon_file,
        };
        let mut analysis = analysis;
        analysis.weapon_suggestion = weapon_suggestion(project, &analysis);
        self.step("Save preparation analysis", || {
            Ok(deadlock_core::safety::write_json_compact(&root.join("analysis.json"), &analysis)?)
        })?;
        Ok(analysis)
    }
    pub fn prepare(
        &self,
        project: &Project,
        analysis: &Analysis,
        mut options: PreparationOptions,
        correction: bool,
        compiled: &Path,
    ) -> Result<PreparationResult> {
        self.step("Validate humanoid review", || {
            validate_review(project, analysis, &options)
        })?;
        let original_options = options.clone();
        // Moving parts hanging from the gun follow the fitted gun or are left
        // out with it; corrections keep the gun of their conversion.
        let gun = weapon_plan(project, analysis, &options);
        let preservation = secondary_bones::selection_for(&analysis.analysis.bones, &analysis.analysis.weighted_bones,
            &analysis.target.iter().map(Bone::from).collect::<Vec<_>>(), &options, gun.as_ref().ok().and_then(Option::as_ref))?;
        // Keep the model's own arms: checked before Blender runs.
        let own_arms = project.model_input_mode != ModelInputMode::Weapon && crate::fitting::own_arms(&options)?;
        if own_arms {
            crate::fitting::mode(&options)?;
            if correction {
                return Err(invalid(crate::own_arms::NO_CORRECTION));
            }
            if project.model_input_mode == ModelInputMode::UnriggedHumanoid {
                return Err(invalid(crate::own_arms::NEEDS_RIG));
            }
            let target_roles: BTreeMap<String, String> = options.values.get("target_roles").cloned().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            if crate::own_arms::extreme_hero(&analysis.target, &target_roles) {
                return Err(invalid(crate::own_arms::EXTREME_HERO));
            }
        }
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
                return Err(invalid("Target hero changed; analyze preparation again."));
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
            provenance::check_customization_selection(project, &analysis.geometry_customization)?;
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
        if correction {
            let previous: Receipt = load(Path::new(&project.preparation_report))?;
            crate::fitting::check_unchanged(&previous.options, &options)?;
            if previous.prepared.rest_alignment.policy != crate::weapon::POLICY {
                crate::fitting::check_policy(&previous.options, &previous.prepared.rest_alignment.policy)?;
            }
            if preservation.is_some() {
                let previous: Receipt = load(Path::new(&project.preparation_report))?;
                let previous_gun = weapon_plan(project, analysis, &previous.options).ok().flatten();
                let previous_plan = secondary_bones::selection_for(&analysis.analysis.bones, &analysis.analysis.weighted_bones,
                    &analysis.target.iter().map(Bone::from).collect::<Vec<_>>(), &previous.options, previous_gun.as_ref())?;
                if previous_plan != preservation {
                    return Err(invalid("Physics bone choices changed. Convert from the original source before re-exporting corrections."));
                }
                secondary_bones::export_skeleton(&analysis.target_skeleton, &analysis.target, &previous.prepared.target,
                    &analysis.analysis.bones, preservation.as_ref())?;
                prepared_target = previous.prepared.target;
            } else {
                let previous: Receipt = load(Path::new(&project.preparation_report))?;
                if previous.prepared.target.len() != analysis.target.len() {
                    return Err(invalid("Physics bone choices changed. Convert from the original source before re-exporting corrections."));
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
        let request = Request::Prepare {
            source,
            mode,
            target: prepared_target,
            hero_root: project.hero_root(),
            options: options.clone(),
            rotation,
            correction,
            garment_source: if correction {
                None
            } else {
                analysis.clothing.as_ref().map(|c| c.source.clone())
            },
            face: if correction {
                None
            } else {
                analysis.geometry_customization.face.clone()
            },
            props,
            weapon: weapon_plan.clone(),
            gun_bones: if correction { BTreeMap::new() } else { crate::weapon::gun_marks(&analysis.analysis.bones) },
            breast_bones: if correction { None } else { analysis.breast_generation.clone() },
            weapon_source: if correction { None } else { analysis.weapon_file.as_ref().map(WeaponFileRecord::request) },
            chest_anchor: crate::cloak_rules::switches().chest_anchor,
        };
        let mut report: PreparedResponse = self.step(
            if correction {
                "Re-export corrected Blender scene"
            } else {
                "Prepare geometry in Blender"
            },
            || self.bridge.execute(&request, &destination),
        )?;
        if project.model_input_mode == ModelInputMode::Weapon {
            if report.rest_alignment.policy != crate::weapon::POLICY {
                return Err(invalid("Blender did not return a weapon fit. Convert the source again."));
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
        let mut exported_skeleton = secondary_bones::export_skeleton(&analysis.target_skeleton, &analysis.target,
            &report.target, &analysis.analysis.bones, preservation.as_ref())?;
        if own_arms {
            // The model's own arm bones, made once here and stored beside the model.
            let plan = self.step("Add the model's own arm bones", || {
                let fit = fs::read(destination.join(crate::clip_making::FIT_FILE)).map_err(|_| invalid(crate::own_arms::NO_FIT_FILE))?;
                let fit: serde_json::Value = serde_json::from_slice(&fit).map_err(|_| invalid(crate::own_arms::NO_FIT_FILE))?;
                let poses = self.arm_poses.clone().unwrap_or_default();
                // The model's own fitted guns keep following the hero's gun bones.
                let guns = report.algorithm_audits.get("weapon").map(fitted_gun_meshes).unwrap_or_default();
                let before = exported_skeleton.names.len();
                // Kept moving parts hang from hero bones; those on an arm the own arms
                // replace hang from its twin instead (parts on a fitted gun stay on the
                // hero's gun bone, as the gun does).
                let parts = arm_parts(preservation.as_ref(), weapon_plan.as_ref());
                let anchors = parts.iter().map(|(_, hero)| hero.clone()).collect();
                let plan = crate::own_arms::apply(&mut exported_skeleton, &mut report.meshes, &fit, &poses, &guns, &anchors)?;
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
                Ok((plan, rehung))
            })?;
            let (plan, rehung) = plan;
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
            let previous: Receipt = load(Path::new(&project.preparation_report))?;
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
            geometry_customization: analysis.geometry_customization.clone(),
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
            dmx: path_text(&dmx)?,
            blend: receipt.prepared.blend,
            report: path_text(&report_path)?,
            textures: path_text(&destination.join("textures"))?,
            target_model: project.original_model.clone(),
            warnings: receipt.prepared.warnings,
        })
    }
}
pub fn review_issues(
    project: &Project,
    analysis: &Analysis,
    options: &PreparationOptions,
) -> Result<Vec<algorithms::ReviewIssue>> {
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
    // selection when one is saved (a TangTang preset moves every kept group).
    let motion = project.customization.secondary_motion.as_ref()
        .filter(|m| !matches!(m.preset.as_deref(), Some("tangtang_r2" | "tangtang_reference")));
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
    if let Err(error) = crate::fitting::mode(options) {
        issues.push(algorithms::ReviewIssue {
            tab: "model fitting".into(), message: error.to_string(),
            scope: None, roles: vec![], bones: vec![], kind: None,
        });
    } else if crate::fitting::own_arms(options).unwrap_or(false) {
        // The own arms' refusals that are known before converting (as `prepare` refuses them).
        let target_roles: BTreeMap<String, String> = options.values.get("target_roles").cloned().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        let refusal = if project.model_input_mode == ModelInputMode::UnriggedHumanoid {
            Some(crate::own_arms::NEEDS_RIG)
        } else if crate::own_arms::extreme_hero(&analysis.target, &target_roles) {
            Some(crate::own_arms::EXTREME_HERO)
        } else {
            None
        };
        if let Some(message) = refusal {
            issues.push(issue("model fitting", message.into()));
        }
    }
    let selected = shape_mode.and_then(serde_json::Value::as_str).unwrap_or("");
    let invalid_mode = shape_mode.is_some_and(|value| !value.is_string())
        || !matches!(selected, "" | "current_static" | "basis_static");
    if invalid_mode
        || (!analysis.analysis.morphs.is_empty()
            && analysis.geometry_customization.face.is_none()
            && selected.is_empty())
    {
        issues.push(algorithms::ReviewIssue {
            tab: "shape keys".into(),
            message: if invalid_mode {
                "Choose a supported Shape key handling option in Conversion review.".into()
            } else {
                format!("This source has {} shape keys. In Conversion review, choose Keep the saved shape (static) or Use the base shape (static). Animated morphs are not exported; the original source keeps its shape keys.", analysis.analysis.morphs.len())
            },
            scope: None,
            roles: vec![],
            bones: vec![],
            kind: None,
        });
    }
    Ok(issues)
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

/// Body scale used by "keep the gun's size relative to the body".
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
    Some(target / source)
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

pub fn validate_review(
    project: &Project,
    analysis: &Analysis,
    options: &PreparationOptions,
) -> Result<()> {
    let issues = review_issues(project, analysis, options)?;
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
    let mut out = kept.clone();
    // Whether the material is a hidden face layer (blush, tears) describes the
    // new preparation, like the review lists.
    match fresh.extensions.get("face_layer") {
        Some(kind) => { out.extensions.insert("face_layer".into(), kind.clone()); }
        None => { out.extensions.remove("face_layer"); }
    }
    let Some(earlier) = earlier else { return out };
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
    // A copy made for another hero (`hero_copy`), prepared for the first time: the original's
    // report, with its materials moved to this hero's folder, tells its automatic picks from
    // the user's, so the material choices carry over as they do when preparing again.
    let copied_report = (project.preparation_report.is_empty() && !project.copied_report.is_empty())
        .then(|| load::<Receipt>(Path::new(&project.copied_report)).ok())
        .flatten()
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
    // The pieces kept beside the replacement are this hero's: only the same hero keeps them.
    if !same_hero_preparation {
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
            .join(report.analysis_path),
    )?;
    let analysis: Analysis = load(&analysis_path)?;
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
/// roots the preparation no longer keeps, with their profiles and part types.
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
    fn prune(map: &mut Option<BTreeMap<String, String>>, keep: impl Fn(&String) -> bool) {
        if let Some(values) = map {
            let before = values.len();
            values.retain(|root, _| keep(root));
            if values.is_empty() && before > 0 { *map = None; }
        }
    }
    prune(&mut choice.profiles, keep);
    prune(&mut choice.part_kinds, keep);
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
/// The stored plan of the model's own arms (`own_arms`) of the project's
/// prepared model: None when it was prepared without them. The record must be
/// the one the preparation wrote (its digest is in the receipt), so the build
/// never makes or changes it.
pub fn own_arms_plan(project: &Project) -> Result<Option<crate::own_arms::Plan>> {
    if project.preparation_report.is_empty() {
        return Ok(None);
    }
    let path = Path::new(&project.preparation_report);
    let receipt: Receipt = load(path)?;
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
pub const MOVING_PARTS_CHANGED: &str = "Moving parts or breast motion changed after this model was prepared, so the model in use does not have their bones yet. In Model preparation, convert again and click Use prepared model, then Analyze.";
pub fn check_handoff(project: &Project) -> Result<()> {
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
    let receipt: Receipt = load(Path::new(&project.preparation_report))?;
    crate::fitting::check_unchanged(&receipt.options, &project.preparation_options)?;
    if receipt.prepared.algorithm_audits.contains_key(crate::own_arms::AUDIT) {
        own_arms_plan(project)?;
    }
    if receipt.prepared.rest_alignment.policy != crate::weapon::POLICY {
        crate::fitting::check_policy(&receipt.options, &receipt.prepared.rest_alignment.policy)?;
    }
    if kept_choices(&receipt.options) != kept_choices(&project.preparation_options) {
        return Err(invalid("Physics bone choices changed. Convert the original source and choose Use prepared model before building."));
    }
    provenance::check_clothing_selection(project, receipt.clothing_selection.as_ref())?;
    provenance::check_customization_selection(project, &receipt.geometry_customization)?;
    provenance::check_weapon_file_selection(&project.preparation_options, receipt.weapon_file_selection.as_ref())?;
    if ![REST_POLICY, crate::following::POLICY, crate::fitting::PROPORTIONS_POLICY, crate::weapon::POLICY]
        .contains(&receipt.prepared.rest_alignment.policy.as_str())
    {
        return Err(invalid(
            "This humanoid uses an older bone-axis conversion. Import and prepare again from the original source.",
        ));
    }
    if receipt.export_validation.target_scale_audit.policy != transforms::SCALE_POLICY {
        return Err(invalid(
            "This humanoid predates exact bone-scale preservation. Import and prepare again.",
        ));
    }
    if receipt.target_model != project.original_model {
        return Err(invalid("Prepared target changed. Revalidate preparation."));
    }
    same_hash(
        Path::new(&project.dmx),
        &receipt.dmx_sha256,
        "Prepared model changed. Revalidate preparation before building.",
    )
}
pub fn resume(project: &Project) -> Result<(Analysis, PreparationResult, Receipt)> {
    let path = Path::new(&project.preparation_report);
    let report: Receipt = load(path)?;
    if report.target_model != project.original_model {
        return Err(invalid("Target hero changed; import and analyze again."));
    }
    let analysis_path = asset_paths::resolve(
        &path
            .parent()
            .unwrap_or(Path::new("."))
            .join(&report.analysis_path),
    )?;
    let mut analysis: Analysis = load(&analysis_path)?;
    if analysis.target_model != project.original_model {
        return Err(invalid("Target hero changed; import and analyze again."));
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
    };
    Ok((analysis, result, report))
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
    let receipt: Receipt = load(Path::new(&project.preparation_report))?;
    if (!selection.props.is_empty() && receipt.attached_prop_meshes.is_empty())
        || receipt.attached_prop_meshes.iter().any(String::is_empty)
    {
        return Err(invalid(
            "Preparation receipt has no valid attached prop meshes. Prepare again before building.",
        ));
    }
    Ok(receipt.attached_prop_meshes)
}

#[cfg(test)]
mod tests {
    use super::*;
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
