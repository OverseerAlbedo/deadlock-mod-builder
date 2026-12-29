//! Native application entry points for optional Blender preparation and outfit files.
//! Desktop commands dispatch these blocking methods onto Tauri's worker runtime.
use crate::app::{AppError, Application, Result};
use deadlock_core::{process::Runner, CancellationToken, CoreError, TimingRecorder};
use deadlock_preparation::{
    algorithms::{self, Bone, ReviewIssue},
    blender::BlenderBridge,
    service::{self, Analysis, PreparationResult, PreparationService, Receipt},
    source::{Chosen, OBJECT_FILE, OBJECT_USED},
};
use deadlock_project::{asset_paths, presets::OutfitPreset, PreparationOptions, Project};
use deadlock_skeleton::Skeleton;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
};

pub(crate) fn failure(error: deadlock_preparation::Error, cancel: &CancellationToken) -> AppError {
    if cancel.is_cancelled() {
        CoreError::Cancelled.into()
    } else {
        match error {
            error @ deadlock_preparation::Error::BlenderNotConfigured => {
                AppError::validation("Blender is not configured", error)
            }
            error @ deadlock_preparation::Error::BlenderNotFound(_) => {
                AppError::validation("Blender executable not found", error)
            }
            deadlock_preparation::Error::Core(error) => error.into(),
            // One that no step has named yet is the model's.
            deadlock_preparation::Error::TooLong(long) => long.refusal(&Chosen::Model.file(), &Chosen::Model.used()).into(),
            // Its own sentence is the message, as in a refusal of the saved model.
            error if error.to_string().contains(service::CHECK_MISSING) => CoreError::Integrity(error.to_string()).into(),
            other => AppError::validation("Preparation could not be completed", other),
        }
    }
}
/// The program that Settings names as Blender is the reason why a file could not be read, in the user's words (`troubleshooting.rs`).
pub const BLENDER_NOT_STARTED: &str = "The program chosen as Blender in Settings could not be started";
pub const NOT_BLENDER: &str = "The program chosen as Blender in Settings is not Blender";
/// A step that failed in Blender: `message`, or that the program is not Blender or does not start, where that is the reason.
pub(crate) fn blender_step_failed(message: &str, error: deadlock_preparation::Error, bridge: &deadlock_preparation::blender::BlenderBridge, cancel: &CancellationToken) -> AppError {
    // The reason itself, found before Blender was asked. Of these steps only an object's copies the file and names it here.
    if let (deadlock_preparation::Error::TooLong(long), false) = (&error, cancel.is_cancelled()) {
        return long.refusal(OBJECT_FILE, OBJECT_USED).into();
    }
    let error = error.to_string();
    wrong_program(&bridge.executable, bridge.executor.as_ref(), &format!("{message}: {error}"), cancel).unwrap_or_else(|| AppError::step_failed(message, error, cancel))
}
/// The error of a failed step whose reason is the program itself; `failed` is what the step said. None for Blender, and once cancelled.
pub(crate) fn wrong_program(program: &Path, executor: &dyn deadlock_core::process::ToolExecutor, failed: &str, cancel: &CancellationToken) -> Option<AppError> {
    use deadlock_preparation::blender::{fault, Fault};
    if cancel.is_cancelled() {
        return None;
    }
    let (fault, answer) = fault(program, executor)?;
    let reason = match fault { Fault::NotStarted => BLENDER_NOT_STARTED, Fault::NotBlender => NOT_BLENDER };
    Some(AppError::step_failed(reason, format!("{}\n{answer}\n{failed}", program.display()), cancel))
}
/// `failure` for the steps of Prepare model that run Blender.
fn blender_failure(error: deadlock_preparation::Error, settings: &deadlock_project::Settings, runner: &Runner, cancel: &CancellationToken) -> AppError {
    // What the app or Blender's own script says about the file or a choice is the reason itself.
    let asked = deadlock_preparation::blender::may_be_the_program(&error).then(|| wrong_program(Path::new(&settings.blender), runner, &error.to_string(), cancel));
    asked.flatten().unwrap_or_else(|| failure(error, cancel))
}
/// `failure` for what reads the check of the model file behind the receipt `report`: where that check is missing, with the
/// orientation it was asked for.
fn failure_of(report: &str, error: deadlock_preparation::Error, cancel: &CancellationToken) -> AppError {
    let mut error = failure(error, cancel);
    if error.message.contains(service::CHECK_MISSING) {
        error.asked_turn = service::turn_of_check(Path::new(report));
    }
    error
}
fn text(path: &Path) -> Result<String> {
    asset_paths::text(path)
        .map_err(|e| AppError::validation("Path cannot be represented without loss", e))
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumedPreparation {
    pub analysis: Analysis,
    pub result: PreparationResult,
    pub report: PreparationReview,
    /// The choices the saved preparation was made with; the project may hold others by now.
    pub made_with: service::MadeWith,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparedMeshSummary {
    pub name: String,
    pub vertices: usize,
    pub polygons: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparationReview {
    pub target_model: String,
    pub dmx_sha256: String,
    pub options: PreparationOptions,
    pub warnings: Vec<String>,
    pub attached_prop_meshes: Vec<String>,
    pub materials: std::collections::BTreeMap<String, deadlock_project::MaterialChoices>,
    pub meshes: Vec<PreparedMeshSummary>,
    pub rest_alignment_policy: String,
    pub native_compiler_validated: bool,
    pub in_game_validated: bool,
}
impl From<&Receipt> for PreparationReview {
    fn from(receipt: &Receipt) -> Self {
        Self {
            target_model: receipt.target_model.clone(),
            dmx_sha256: receipt.dmx_sha256.clone(),
            options: receipt.options.clone(),
            warnings: receipt.prepared.warnings.clone(),
            attached_prop_meshes: receipt.attached_prop_meshes.clone(),
            materials: receipt.prepared.materials.clone(),
            meshes: receipt
                .prepared
                .meshes
                .iter()
                .map(|mesh| PreparedMeshSummary {
                    name: mesh.name.clone(),
                    vertices: mesh.vertex_count(),
                    polygons: mesh.polygon_count(),
                })
                .collect(),
            rest_alignment_policy: receipt.prepared.rest_alignment.policy.clone(),
            native_compiler_validated: receipt.native_compiler_validated,
            in_game_validated: receipt.in_game_validated,
        }
    }
}

/// What Build's checks of the saved model (`service::check_handoff`, `face_clips::check_project`) say about a project now.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum HandoffCheck {
    /// Build would not get as far as this check: no model replacement in this project, no model file
    /// for it yet, or a project a build refuses before it (`Project::validate_action`).
    Nothing,
    Passes {
        /// The user's own model file, where it has other content by now than the file the model was
        /// prepared from (`own_file::changed`). A build still uses the prepared model as it is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        own_model_file_changed: Option<String>,
        /// Images of the user's outside the model file, by the same rules (`own_file::changes`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        own_images_changed: Option<deadlock_preparation::own_file::ChangedImages>,
        /// The model orientation asked for (degrees X, Y, Z), where the project itself holds none (`service::asked_turn`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asked_turn: Option<[f64; 3]>,
    },
    /// Nothing is refused, but files to compare are only online, and the check downloads none: whether the
    /// model is up to date is not known. A build reads them.
    Unread {
        /// Full paths, sorted, of the first ones, and how many there are (`own_file::Unread`).
        files: Vec<String>,
        count: usize,
        /// As in `Passes`, where it can be told without the unread files.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        own_model_file_changed: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        own_images_changed: Option<deadlock_preparation::own_file::ChangedImages>,
        /// The model orientation asked for (degrees X, Y, Z), where the project itself holds none (`service::asked_turn`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asked_turn: Option<[f64; 3]>,
    },
    /// The error Build would stop with, with its help and translations.
    Refused {
        error: AppError,
        /// As in `Passes`; absent where the project names another model file than the prepared one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asked_turn: Option<[f64; 3]>,
    },
}

impl Application {
    pub fn preparation_suggest(
        &self,
        analysis: &Analysis,
        options: &PreparationOptions,
    ) -> Result<algorithms::Suggestions> {
        let target = analysis.target.iter().map(Bone::from).collect::<Vec<_>>();
        let mut choices = options.clone();
        let mut preset_note = None;
        if deadlock_preparation::following::map(options, "mapping").is_empty() {
            let key = deadlock_preparation::mapping_presets::key(analysis)
                .map_err(|e| AppError::validation("Mapping identity could not be read", e))?;
            let path = self
                .state_directory
                .join("mapping-presets")
                .join(format!("{key}.json"));
            if path.is_file() {
                let load = || -> deadlock_preparation::Result<deadlock_preparation::mapping_presets::Restored> {
                    let bytes = std::fs::read(&path)?;
                    deadlock_preparation::mapping_presets::restore_noted(
                        serde_json::from_slice(&bytes)?,
                        &key,
                    )
                };
                match load() {
                    Ok(saved) => {
                        choices = saved.options;
                        preset_note = Some(if saved.feet_way_changed {
                            deadlock_preparation::mapping_presets::FEET_WAY_CHANGED.into()
                        } else {
                            "Saved mapping for this rig pair loaded. Review the model before conversion.".into()
                        });
                    }
                    Err(_) => {
                        preset_note = Some(
                            "Saved mapping could not be used. Fresh suggestions were generated."
                                .into(),
                        );
                    }
                }
            }
        }
        let mut result = deadlock_preparation::automap::suggest(
            &analysis.analysis.bones,
            &analysis.analysis.weighted_bones,
            &target,
            &choices,
        )
        .map_err(|e| AppError::validation("Bone suggestions could not be generated", e))?;
        if let Some(assistance) = result.assistance.as_mut() {
            assistance.preset = preset_note;
        }
        Ok(result)
    }
    pub fn preparation_save_mapping_preset(
        &self,
        analysis: &Analysis,
        options: &PreparationOptions,
    ) -> Result<()> {
        let preset = deadlock_preparation::mapping_presets::capture(analysis, options)
            .map_err(|e| AppError::validation("Mapping preset could not be saved", e))?;
        let root = self.state_directory.join("mapping-presets");
        deadlock_vpk::check_unlinked_path(&root, true)
            .map_err(|e| AppError::validation("Invalid preset directory", e))?;
        std::fs::create_dir_all(&root)
            .map_err(|e| AppError::validation("Preset directory could not be created", e))?;
        let path = root.join(format!("{}.json", preset.fingerprint));
        deadlock_vpk::check_unlinked_path(&path, true)
            .map_err(|e| AppError::validation("Invalid preset path", e))?;
        let bytes = serde_json::to_vec_pretty(&preset)
            .map_err(|e| AppError::validation("Invalid mapping preset", e))?;
        deadlock_core::safety::atomic_write(&path, &bytes)?;
        Ok(())
    }
    fn preparation_service(
        &self,
        settings: &deadlock_project::Settings,
        project: &Project,
        clock: &TimingRecorder,
        runner: Runner,
    ) -> Result<PreparationService> {
        let root = deadlock_pipeline::workspace::root(settings, project)?;
        Ok(PreparationService::new(
            root,
            BlenderBridge {
                executable: PathBuf::from(&settings.blender),
                executor: Arc::new(runner),
            },
        )
        .with_timing(clock.clone(), None))
    }
    /// Always inspect the selected original again. A frontend-supplied skeleton
    /// or an old JSON receipt never authorizes a new target rig.
    fn preparation_original(
        &self,
        settings: &deadlock_project::Settings,
        project: &Project,
        clock: &TimingRecorder,
        cancel: &CancellationToken,
        runner: &Runner,
    ) -> Result<(PathBuf, Skeleton, String)> {
        let log = |message: &str| {
            let _ = self.append_log("info", message);
        };
        let reader_root = self.native_reader_root();
        let pipeline = deadlock_pipeline::inspect::ModelPipeline {
            settings,
            runner,
            cancel,
            clock,
            log: &log,
            reader_root: &reader_root,
        };
        let original = pipeline.inspect_original(project, None)?;
        let model_text = original.verified_source(cancel)?;
        let compiled = original.compiled_snapshot.clone().ok_or_else(|| {
            AppError::validation(
                "Select the original compiled hero",
                "Choose the current game VPK in Settings or the offline original compiled model.",
            )
        })?;
        let raw = original.compiled_bytes(cancel)?;
        let skeleton = self.step(clock, "Read original target skeleton", || {
            cancel.check()?;
            let blocks = deadlock_resource::container::read_blocks(&raw, "DATA")
                .map_err(|e| AppError::validation("Original hero DATA could not be read", e))?;
            if blocks.len() != 1 {
                return Err(AppError::validation(
                    "Original hero has no unique target skeleton",
                    "Exactly one embedded DATA block is required.",
                ));
            }
            let value = blocks[0].root.get("m_modelSkeleton").ok_or_else(|| {
                AppError::validation(
                    "Original hero has no target skeleton",
                    "m_modelSkeleton is missing from the selected original DATA.",
                )
            })?;
            let skeleton = Skeleton::from_value(value)
                .map_err(|e| AppError::validation("Original skeleton failed validation", e))?;
            cancel.check()?;
            Ok(skeleton)
        })?;
        Ok((compiled, skeleton, model_text))
    }
    /// Measure the original model's gun from its decompiled sources. Never
    /// blocks inspection: a model without readable gun data simply has none.
    fn weapon_reference(
        &self,
        settings: &deadlock_project::Settings,
        project: &Project,
        skeleton: &Skeleton,
        model_text: &str,
        clock: &TimingRecorder,
        cancel: &CancellationToken,
    ) -> Option<deadlock_preparation::weapon::Reference> {
        let result = self.step(clock, "Measure the original gun", || {
            cancel.check()?;
            let base = deadlock_pipeline::sources::base_dir(settings, project)?;
            let (target, _) = deadlock_skeleton::transforms::prepare_target(skeleton)
                .map_err(|e| AppError::validation("Original skeleton failed validation", e))?;
            let separate = project.model_input_mode == deadlock_project::ModelInputMode::Weapon;
            // Cloth-simulated bones keep their rest shape in the holding pose.
            let simulated = skeleton.names.iter().zip(&skeleton.flags).filter(|(_, f)| **f & 0x400000 != 0).map(|(n, _)| n.clone()).collect();
            deadlock_preparation::weapon::reference_with_simulated(&base, model_text, &target, &simulated, separate, cancel)
                .map_err(|e| AppError::validation("The original gun could not be measured", e))
        });
        match result {
            Ok(reference) => Some(reference),
            Err(error) => {
                let _ = self.append_log("warning", &format!("Gun customization unavailable for this model: {error}"));
                None
            }
        }
    }
    pub fn preparation_inspect(
        &self,
        project: Project,
        source: String,
        rotation: [f64; 3],
    ) -> Result<Analysis> {
        self.operation("Import and analyze preparation source",|clock,cancel|{
            project.validate_action().map_err(|e|AppError::validation("Select the target hero before preparation",e))?;
            let settings=self.settings()?;
            deadlock_preparation::blender::check_executable(Path::new(&settings.blender)).map_err(|e|failure(e,cancel))?;
            let root=deadlock_pipeline::workspace::root(&settings,&project)?;
            let(runner,_logs)=self.create_runner(clock,cancel)?;
            let lease_runner=runner.clone();
            let lease=deadlock_pipeline::workspace::WorkspaceLease::acquire_for_runner(&root,&lease_runner)?;
            let(compiled,skeleton,model_text)=self.preparation_original(&settings,&project,clock,cancel,&runner)?;
            cancel.check()?;
            let reference=self.weapon_reference(&settings,&project,&skeleton,&model_text,clock,cancel);
            let service=self.preparation_service(&settings,&project,clock,runner)?.with_cancel(cancel.clone()).with_weapon_reference(reference);
            let mut analysis=service.inspect(&project,&source,rotation,&compiled,skeleton).map_err(|e|blender_failure(e,&settings,&lease_runner,cancel))?;
            let mut complete=PreparationOptions::default();
            complete.values.insert("complete_mapping".into(),true.into());
            analysis.suggestions=self.preparation_suggest(&analysis,&complete)?;
            cancel.check()?;
            // Earlier unused inspections are removed once this one is complete.
            drop(lease);
            self.prune_preparation(&settings,&[&project],Some(Path::new(&analysis.root)));
            self.append_log("info","Source imported into a separate preparation workspace. Review target/source roles and mappings before preparing.")?;
            Ok(analysis)
        }).map(|(value,_)|value)
    }
    pub fn preparation_weapon_preview(
        &self,
        project: &Project,
        analysis: &Analysis,
        options: &PreparationOptions,
    ) -> Result<deadlock_preparation::weapon::Preview> {
        service::weapon_preview(project, analysis, options)
            .map_err(|e| AppError::validation("The gun fit could not be computed", e))
    }
    /// A project prepared with the earlier Feet on the floor way (Rust `leg_way::earlier`): for the mark
    /// "prepared with the earlier leg way" on a page.
    pub fn preparation_earlier_leg_way(&self, project: &Project) -> Result<Option<deadlock_preparation::leg_way::EarlierLegWay>> {
        deadlock_preparation::leg_way::earlier(project)
            .map_err(|e| AppError::validation("The prepared model's leg way could not be checked", e))
    }
    /// Whether Build's check of the saved model would pass, for the checklist of Build & install.
    /// The answers are `service::check_handoff`'s and `face_clips::check_project`'s own. It only reads the saved preparation and its
    /// files, so it takes no lease and never waits for a running operation. The page asks by itself, so no file is downloaded
    /// for it (`check_handoff_from_disk`): one that is only online is named as unread.
    pub fn preparation_handoff_check(&self, project: &Project) -> HandoffCheck {
        // A project that is not valid is refused for another reason, first; `check_handoff` reads
        // the extras too and would give that reason as if it were the saved model's.
        if !project.customization.model_enabled() || project.dmx.is_empty() || project.validate_action().is_err() {
            return HandoffCheck::Nothing;
        }
        let refused = |error: AppError| {
            let another = error.message.contains(deadlock_preparation::choices::MODEL_FILE_CHANGED);
            HandoffCheck::Refused { error, asked_turn: if another { None } else { service::asked_turn(project) } }
        };
        let answer = |unread: deadlock_preparation::own_file::Unread| {
            let changes = deadlock_preparation::own_file::changes(project);
            let (own_model_file_changed, own_images_changed, asked_turn) = (changes.model, changes.images, service::asked_turn(project));
            match unread.count {
                0 => HandoffCheck::Passes { own_model_file_changed, own_images_changed, asked_turn },
                count => HandoffCheck::Unread { files: unread.files, count, own_model_file_changed, own_images_changed, asked_turn },
            }
        };
        match service::check_handoff_from_disk(project) {
            // The angles of the clips a build makes are compared later, in a build that compiles.
            Ok(unread) if project.compile_model => match deadlock_components::face_clips::check_project(project) {
                Ok(()) => answer(unread),
                Err(error) => refused(error.into()),
            },
            Ok(unread) => answer(unread),
            // As `deadlock_pipeline::build` hands the refusal on.
            Err(deadlock_preparation::Error::Core(error)) => refused(error.into()),
            Err(other) => refused(CoreError::Integrity(other.to_string()).into()),
        }
    }
    pub fn preparation_review(
        &self,
        project: &Project,
        analysis: &Analysis,
        options: &PreparationOptions,
    ) -> Result<Vec<ReviewIssue>> {
        service::review_issues(project, analysis, options)
            .map_err(|e| AppError::validation("Preparation review failed", e))
    }
    /// The review before a corrected scene is exported (`service::correction_review_issues`).
    pub fn preparation_correction_review(
        &self,
        project: &Project,
        analysis: &Analysis,
        options: &PreparationOptions,
    ) -> Result<Vec<ReviewIssue>> {
        service::correction_review_issues(project, analysis, options)
            .map_err(|e| AppError::validation("Preparation review failed", e))
    }
    pub fn preparation_convert(
        &self,
        mut project: Project,
        analysis: Analysis,
        options: PreparationOptions,
        correction: bool,
        correction_blend: Option<String>,
    ) -> Result<PreparationResult> {
        self.operation(if correction{"Re-export corrected character"}else{"Prepare character model"},|clock,cancel|{
            if let Some(path)=correction_blend.filter(|p|!p.is_empty()){if !correction{return Err(AppError::validation("Choose correction mode","A correction Blender file is only accepted when re-exporting a corrected scene."));}project.preparation_blend=path;}
            let settings=self.settings()?;
            deadlock_preparation::blender::check_executable(Path::new(&settings.blender)).map_err(|e|failure(e,cancel))?;
            let root=deadlock_pipeline::workspace::root(&settings,&project)?;
            let(runner,_logs)=self.create_runner(clock,cancel)?;
            let lease_runner=runner.clone();
            let lease=deadlock_pipeline::workspace::WorkspaceLease::acquire_for_runner(&root,&lease_runner)?;
            let(compiled,skeleton,_)=self.preparation_original(&settings,&project,clock,cancel,&runner)?;
            self.step(clock,"Verify reviewed target against current game",||{cancel.check()?;if skeleton!=analysis.target_skeleton{return Err(AppError::validation("Target skeleton changed","Import and analyze the original replacement again before preparing."));}Ok(())})?;
            // Keep the model's own arms: the hero's arms in its own animations, read once here.
            // Not read: the conversion fits the arms to the hero and says why.
            let own_arms=!correction&&deadlock_preparation::service::own_arms_use(&project,&analysis,&options,correction).ok()==Some(deadlock_preparation::own_arms::Use::On);
            let mut service=self.preparation_service(&settings,&project,clock,runner)?.with_cancel(cancel.clone());
            if own_arms{
                let mut reason=deadlock_preparation::own_arms::Fallback::Poses;
                match self.step(clock,"Read the hero's arm movement",||{
                    cancel.check()?;
                    deadlock_pipeline::own_arms_poses::from_game(Path::new(&settings.pak),&project.original_model,&skeleton,&deadlock_preparation::own_arms::hero_roles(&analysis.target,&options),cancel)
                        .map_err(|(why,error)|{reason=why;AppError::validation("The hero's animations could not be read",error)})
                }){
                    Ok(poses)=>service=service.with_arm_poses(Some(poses)),
                    Err(error)=>{cancel.check()?;self.append_log("warning",&format!("The hero's animations could not be read for the model's own arms, so its arms are fitted to the hero: {error}"))?;service=service.without_arm_poses(reason);}
                }
            }
            let result=service.prepare(&project,&analysis,options,correction,&compiled).map_err(|e|blender_failure(e,&settings,&lease_runner,cancel))?;
            cancel.check()?;
            // Older unaccepted results of this run are replaced by this one.
            drop(lease);
            self.prune_preparation(&settings,&[&project],Some(Path::new(&analysis.root)));
            self.append_log("info","Prepared DMX passed its native bind and stream checks. Review it before accepting; compiler and in-game validation are still required.")?;
            Ok(result)
        }).map(|(value,_)|value)
    }
    pub fn preparation_accept(
        &self,
        project: Project,
        result: PreparationResult,
    ) -> Result<Project> {
        self.operation("Accept prepared character",|clock,cancel|{
            let settings=self.settings()?;
            let root=deadlock_pipeline::workspace::root(&settings,&project)?;
            let _lease=deadlock_pipeline::workspace::WorkspaceLease::acquire(&root)?;
            let allowed=asset_paths::resolve(&root.join("humanoid_preparation")).map_err(|e|AppError::validation("Preparation workspace could not be resolved",e))?;
            for path in [&result.dmx,&result.blend,&result.report]{let path=asset_paths::resolve(Path::new(path)).map_err(|e|AppError::validation("Preparation result path could not be resolved",e))?;if !path.starts_with(&allowed)||!path.is_file(){return Err(AppError::validation("Prepared result is outside this project workspace",text(&path)?));}}
            let accepted=self.step(clock,"Verify and accept prepared model",||{cancel.check()?;let p=service::handoff(&project,&result).map_err(|e|failure_of(&result.report,e,cancel))?;service::check_handoff(&p).map_err(|e|failure(e,cancel))?;cancel.check()?;Ok(p)})?;
            drop(_lease);
            let run=Path::new(&accepted.preparation_report).parent().and_then(Path::parent).map(Path::to_path_buf);
            self.prune_preparation(&settings,&[&accepted],run.as_deref());
            self.append_log("info","Prepared source, material choices and skeleton reference accepted. Run Analyze to review build mappings.")?;
            Ok(accepted)
        }).map(|(value,_)|value)
    }
    /// The bones of each kept moving part, for the ticks of the Moving parts
    /// tab (`service::kept_part_bones`). It only reads the saved preparation,
    /// so it takes no lease; a preparation it cannot read lists nothing (the
    /// tab then says so) and the reason goes to the log.
    pub fn moving_part_bones(&self, project: &Project) -> Vec<service::PartBones> {
        service::kept_part_bones(project).unwrap_or_else(|error| {
            let _ = self.append_log("warning", &format!("The bones of the moving parts could not be read from the prepared model: {error}"));
            vec![]
        })
    }
    /// Whether the prepared model's check found a chest pair, for the notice
    /// beside Breast motion on the Physics & preview page
    /// (`service::chest_pair_found`). It only reads the saved preparation, so
    /// it takes no lease; None when it cannot be read (no notice then).
    pub fn chest_pair_found(&self, project: &Project) -> Option<bool> {
        service::chest_pair_found(project)
    }
    /// Whether that chest pair would move with Breast motion on
    /// (`service::chest_pair_moves`), for the hint beside Breast motion on the
    /// Physics & preview page; read like `chest_pair_found`.
    pub fn chest_pair_moves(&self, project: &Project) -> Option<bool> {
        service::chest_pair_moves(project)
    }
    pub fn preparation_resume(&self, project: Project) -> Result<ResumedPreparation> {
        self.operation("Resume preparation review", |clock, cancel| {
            self.step(clock, "Resolve saved preparation and review", || {
                cancel.check()?;
                let (analysis, result, report) =
                    service::resume(&project).map_err(|e| failure_of(&project.preparation_report, e, cancel))?;
                cancel.check()?;
                Ok(ResumedPreparation {
                    made_with: service::MadeWith::of(&analysis, &report),
                    analysis,
                    result,
                    report: PreparationReview::from(&report),
                })
            })
        })
        .map(|(value, _)| value)
    }
    pub fn preparation_open_blend(&self, project: Project) -> Result<()> {
        self.operation("Open prepared character in Blender",|clock,cancel|{
            let settings=self.settings()?;
            let root=deadlock_pipeline::workspace::root(&settings,&project)?;
            // Not known yet as Blender: asked first, since another program would start and show nothing.
            let program=Path::new(&settings.blender);
            let (runner,_observer)=self.create_runner(clock,cancel)?;
            self.step(clock,"Open workspace correction scene",||{cancel.check()?;let spec=deadlock_preparation::blender::correction_command(Path::new(&settings.blender),Path::new(&project.preparation_blend),&root.join("humanoid_preparation")).map_err(|e|failure(e,cancel))?;use deadlock_preparation::blender_answer::{known,Answer};if !matches!(known(program),Some(Answer::Blender|Answer::Unsupported(_))){if let Some(error)=wrong_program(program,&runner,"The accepted Blender file was not opened.",cancel){return Err(error);}cancel.check()?;}let mut child=Command::new(&spec.program).args(&spec.args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e|AppError::validation(BLENDER_NOT_STARTED,format!("{}\n{e}",settings.blender)))?;std::thread::spawn(move||{let _=child.wait();});Ok(())})?;
            self.append_log("info","Prepared scene opened in Blender with automatic script execution disabled. Save corrections, then use Re-export corrected character.")
        }).map(|(value,_)|value)
    }
    pub fn outfit_save(&self, project: Project, path: &Path, name: &str) -> Result<()> {
        self.operation("Save character outfit", |clock, cancel| {
            self.step(clock, "Validate and save outfit choices", || {
                cancel.check()?;
                OutfitPreset::save(&project, path, name)
                    .map_err(|e| AppError::validation("Outfit could not be saved", e))?;
                cancel.check()?;
                Ok(())
            })
        })
        .map(|(value, _)| value)
    }
    pub fn outfit_load(&self, project: Project, path: &Path) -> Result<Project> {
        self.operation("Load character outfit", |clock, cancel| {
            let preset = self.step(clock, "Read and resolve outfit sources", || {
                cancel.check()?;
                OutfitPreset::load(path)
                    .map_err(|e| AppError::validation("Outfit could not be read", e))
            })?;
            self.step(clock, "Apply hero-bound outfit choices", || {
                cancel.check()?;
                preset
                    .apply(&project)
                    .map_err(|e| AppError::validation("Outfit could not be applied", e))
            })
        })
        .map(|(value, _)| value)
    }
}

/// Registration paths are `crate::preparation::commands::<name>`.
#[cfg(feature = "desktop")]
pub mod commands {
    use super::*;
    use tauri::State;
    type AppState<'a> = State<'a, Arc<Application>>;
    async fn background<T: Send + 'static>(
        operation: impl FnOnce() -> Result<T> + Send + 'static,
    ) -> Result<T> {
        tauri::async_runtime::spawn_blocking(operation)
            .await
            .map_err(|error| {
                AppError::new(
                    "internal",
                    "The preparation operation stopped unexpectedly",
                    error,
                )
            })?
    }
    #[tauri::command]
    pub async fn preparation_suggest(
        state: AppState<'_>,
        analysis: Analysis,
        options: PreparationOptions,
    ) -> Result<algorithms::Suggestions> {
        let app = state.inner().clone();
        background(move || app.preparation_suggest(&analysis, &options)).await
    }
    #[tauri::command]
    pub async fn preparation_save_mapping_preset(
        state: AppState<'_>,
        analysis: Analysis,
        options: PreparationOptions,
    ) -> Result<()> {
        let app = state.inner().clone();
        background(move || app.preparation_save_mapping_preset(&analysis, &options)).await
    }
    #[tauri::command]
    pub async fn preparation_inspect(
        state: AppState<'_>,
        project: Project,
        source: String,
        rotation: [f64; 3],
    ) -> Result<Analysis> {
        let app = state.inner().clone();
        background(move || app.preparation_inspect(project, source, rotation)).await
    }
    #[tauri::command]
    pub async fn preparation_weapon_preview(
        state: AppState<'_>,
        project: Project,
        analysis: Analysis,
        options: PreparationOptions,
    ) -> Result<deadlock_preparation::weapon::Preview> {
        let app = state.inner().clone();
        background(move || app.preparation_weapon_preview(&project, &analysis, &options)).await
    }
    #[tauri::command]
    pub async fn preparation_earlier_leg_way(
        state: AppState<'_>,
        project: Project,
    ) -> Result<Option<deadlock_preparation::leg_way::EarlierLegWay>> {
        let app = state.inner().clone();
        background(move || app.preparation_earlier_leg_way(&project)).await
    }
    #[tauri::command]
    pub async fn preparation_handoff_check(state: AppState<'_>, project: Project) -> Result<HandoffCheck> {
        let app = state.inner().clone();
        background(move || Ok(app.preparation_handoff_check(&project))).await
    }
    #[tauri::command]
    pub async fn preparation_review(
        state: AppState<'_>,
        project: Project,
        analysis: Analysis,
        options: PreparationOptions,
        correction: Option<bool>,
    ) -> Result<Vec<ReviewIssue>> {
        let app = state.inner().clone();
        if correction == Some(true) {
            return background(move || app.preparation_correction_review(&project, &analysis, &options)).await;
        }
        background(move || app.preparation_review(&project, &analysis, &options)).await
    }
    #[tauri::command]
    pub async fn preparation_convert(
        state: AppState<'_>,
        project: Project,
        analysis: Analysis,
        options: PreparationOptions,
        correction: bool,
        correction_blend: Option<String>,
    ) -> Result<PreparationResult> {
        let app = state.inner().clone();
        background(move || {
            app.preparation_convert(project, analysis, options, correction, correction_blend)
        })
        .await
    }
    #[tauri::command]
    pub async fn preparation_accept(
        state: AppState<'_>,
        project: Project,
        result: PreparationResult,
    ) -> Result<Project> {
        let app = state.inner().clone();
        background(move || app.preparation_accept(project, result)).await
    }
    #[tauri::command]
    pub async fn moving_part_bones(state: AppState<'_>, project: Project) -> Result<Vec<service::PartBones>> {
        let app = state.inner().clone();
        background(move || Ok(app.moving_part_bones(&project))).await
    }
    #[tauri::command]
    pub async fn chest_pair_found(state: AppState<'_>, project: Project) -> Result<Option<bool>> {
        let app = state.inner().clone();
        background(move || Ok(app.chest_pair_found(&project))).await
    }
    #[tauri::command]
    pub async fn chest_pair_moves(state: AppState<'_>, project: Project) -> Result<Option<bool>> {
        let app = state.inner().clone();
        background(move || Ok(app.chest_pair_moves(&project))).await
    }
    #[tauri::command]
    pub async fn preparation_resume(
        state: AppState<'_>,
        project: Project,
    ) -> Result<ResumedPreparation> {
        let app = state.inner().clone();
        background(move || app.preparation_resume(project)).await
    }
    #[tauri::command]
    pub async fn preparation_open_blend(state: AppState<'_>, project: Project) -> Result<()> {
        let app = state.inner().clone();
        background(move || app.preparation_open_blend(project)).await
    }
    #[tauri::command]
    pub async fn outfit_save(
        state: AppState<'_>,
        project: Project,
        path: PathBuf,
        name: String,
    ) -> Result<()> {
        let app = state.inner().clone();
        background(move || app.outfit_save(project, &path, &name)).await
    }
    #[tauri::command]
    pub async fn outfit_load(
        state: AppState<'_>,
        project: Project,
        path: PathBuf,
    ) -> Result<Project> {
        let app = state.inner().clone();
        background(move || app.outfit_load(project, &path)).await
    }
}

#[cfg(all(test, windows))]
mod wrong_blender_tests {
    use super::*;

    /// What a model, and an object's view, say in an ever deeper Workspace folder, with the game's archive and the real tools
    /// (all read only). The game's materials fit up to 152 characters; Blender's scripts for a model need a shorter folder.
    #[test]
    #[ignore = "needs DMB_PAK, DMB_S2V (Source2Viewer-CLI.exe) and DMB_BLENDER"]
    fn a_model_in_a_deep_workspace_folder_names_what_is_too_long() {
        let (Ok(pak), Ok(viewer), Ok(blender)) = (std::env::var("DMB_PAK"), std::env::var("DMB_S2V"), std::env::var("DMB_BLENDER")) else { return };
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = app.settings().unwrap();
        (settings.pak, settings.source2viewer, settings.blender) = (pak, viewer, blender);
        let home = asset_paths::resolve(temp.path()).unwrap().display().to_string();
        let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-preview/tests/fixtures/gltf/basic.glb").display().to_string();
        let mut object = None;
        for (length, words) in [(80, ""), (149, "The Workspace folder is too long for Blender: "), (152, "The Workspace folder is too long for Blender: "), (153, "The path of hazev2_headsmoke_invis.vmat is too long for the game's tools: it has 260 characters"), (170, "The path of hazev2_head.vmat is too long for the game's tools: it has 266 characters")] {
            settings.workspace = format!(r"{home}\{}", "w".repeat(length - home.len() - 1));
            app.save_settings(&settings).unwrap();
            let mut project = Project::default();
            project.original_model = "models/heroes_staging/haze/haze.vmdl_c".into();
            let said = |error: AppError| (error.message, error.help.and_then(|help| help.action).map_or(String::new(), |action| action.page));
            let model = app.preparation_inspect(project.clone(), model.clone(), [0.; 3]).err().map(said);
            println!("{length} model: {model:?}");
            assert!(model.map_or(words.is_empty(), |(message, page)| !words.is_empty() && message.starts_with(words) && page == "settings"), "{length}");
            // An object's view decompiles the game's object and its picture; it runs no Blender.
            let target = object.get_or_insert_with(|| {
                let catalog = app.ability_object_catalog(project.clone(), false).unwrap();
                deadlock_components::ability_objects::allowed_in(&catalog).into_iter().next().unwrap()
            });
            let view = app.ability_object_fit(project, target.clone(), None, Default::default()).err().map(said);
            println!("{length} view of {target}: {view:?}");
            assert!(view.map_or(length < 170, |(message, page)| length == 170 && message.contains(" is too long for the game's tools: it has ") && page == "settings"), "{length}");
        }
    }
    /// Another program would start and show nothing, or stop at once: it is not taken for Blender.
    #[test]
    fn the_accepted_blender_file_is_not_opened_with_another_program() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = app.settings().unwrap();
        settings.workspace = temp.path().join("workspace").display().to_string();
        let mut project = Project::default();
        project.original_model = "models/heroes/a/a.vmdl_c".into();
        let folder = deadlock_pipeline::workspace::root(&settings, &project).unwrap().join("humanoid_preparation");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("prepared.blend"), b"BLENDER-v").unwrap();
        project.preparation_blend = folder.join("prepared.blend").display().to_string();
        let (no_program, other) = (temp.path().join("text").join("blender.exe"), temp.path().join("other").join("blender.exe"));
        for path in [&no_program, &other] { std::fs::create_dir_all(path.parent().unwrap()).unwrap(); }
        std::fs::write(&no_program, b"no program").unwrap();
        std::fs::copy(PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32").join("where.exe"), &other).unwrap();
        for (program, words) in [(&no_program, BLENDER_NOT_STARTED), (&other, NOT_BLENDER)] {
            settings.blender = program.display().to_string();
            app.save_settings(&settings).unwrap();
            let error = app.preparation_open_blend(project.clone()).unwrap_err();
            assert_eq!((error.kind.as_str(), error.message.as_str()), ("validation", words));
            assert!(error.details.contains(&settings.blender), "{}", error.details);
            assert_eq!(error.help.unwrap().action.unwrap().page, "settings");
        }
        // A program that answered as Blender is not asked again; it is only started.
        deadlock_preparation::blender_answer::remember(&other, deadlock_preparation::blender_answer::Answer::Blender);
        app.preparation_open_blend(project).unwrap();
    }
    /// A step of Prepare model that the program chosen as Blender stopped says so; what is said of the file stays.
    #[test]
    fn a_step_that_a_wrong_blender_stops_names_the_program() {
        let temp = tempfile::tempdir().unwrap();
        let cancel = CancellationToken::new();
        let runner = Runner::new(temp.path().join("log"), cancel.clone(), Default::default()).unwrap();
        let no_program = temp.path().join("blender.exe");
        std::fs::write(&no_program, b"no program").unwrap();
        let other = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32").join("where.exe");
        for (program, words) in [(&no_program, BLENDER_NOT_STARTED), (&other, NOT_BLENDER)] {
            let settings = deadlock_project::Settings { blender: program.display().to_string(), ..Default::default() };
            // As the first Blender step of a check answers (`service::inspect`).
            let stopped = || deadlock_preparation::blender::validate(program, &runner).unwrap_err();
            let error = blender_failure(stopped(), &settings, &runner, &cancel);
            assert_eq!((error.kind.as_str(), error.message.as_str()), ("validation", words));
            assert!(error.details.contains(&settings.blender), "{}", error.details);
            assert_eq!(error.help.unwrap().action.unwrap().page, "settings");
            // The file's own reason is not covered by it.
            let file = blender_failure(deadlock_preparation::Error::Validation("The gun file has no scene.".into()), &settings, &runner, &cancel);
            assert_eq!(file.message, "Preparation could not be completed");
            let cancelled = CancellationToken::new();
            cancelled.cancel();
            assert_eq!(blender_failure(deadlock_preparation::Error::Core(CoreError::Cancelled), &settings, &runner, &cancelled).kind, "cancelled");
        }
        // Checking and preparing both answer this way.
        assert_eq!(include_str!("preparation.rs").split("mod wrong_blender_tests").next().unwrap().matches("|e|blender_failure(e,&settings,&lease_runner,cancel)").count(), 2);
    }
}
