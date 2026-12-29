//! Blocking application workflows. Tauri commands execute these on worker threads.
use crate::app::{AppError, Application, Result};
use deadlock_pipeline::{
    build::{BuildResult, BuildService},
    inspect::ModelPipeline,
    model_compile::OriginalValidation,
    prepare::PreparedModel,
};
use deadlock_project::Project;
use serde::Serialize;
use std::path::Path;
#[derive(Debug, Serialize)]
pub struct ProjectInspection {
    pub project: Project,
    pub report: InspectionDetails,
}
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum InspectionDetails {
    Model(deadlock_pipeline::inspect::InspectionReport),
    Components(deadlock_components::service::ComponentInspection),
}
#[derive(Debug, Serialize)]
pub struct ProjectPreparation {
    pub project: Project,
    pub prepared: PreparedModel,
}
#[derive(Debug, Serialize)]
pub struct ProjectBuild {
    pub project: Project,
    pub result: BuildResult,
    pub path: std::path::PathBuf,
    /// The install's line about the hero tags (the app's shared package), when it has one.
    pub tags: Option<String>,
    /// The install's line about the app's items file (only while it is switched on).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<String>,
    /// The install's line about the app's map textures file (only while map textures are switched on).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maps: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct InstalledProject {
    pub path: std::path::PathBuf,
    /// As in [`ProjectBuild::tags`].
    pub tags: Option<String>,
    /// As in [`ProjectBuild::items`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<String>,
    /// As in [`ProjectBuild::maps`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maps: Option<String>,
}
/// What every install of an operation does right before its copy into addons:
/// the slot is checked again when only this project's own installed build let
/// it be replaced (`vpk_slots::check_seen_slot`), then the hero tag values are
/// kept in the app's record (`values`). An error stops the install with the
/// folder and the record untouched.
pub(crate) fn before_copy_hook(values: std::path::PathBuf) -> std::rc::Rc<deadlock_pipeline::shared_package::BeforeCopy> {
    std::rc::Rc::new(move |call| {
        crate::vpk_slots::check_seen_slot()?;
        crate::shared_tags::record(&values, call)
    })
}
impl Application {
    fn with_pipeline<T>(
        &self,
        name: &str,
        work: impl FnOnce(&BuildService<'_>) -> Result<T>,
    ) -> Result<T> {
        self.operation(name, |clock, token| {
            let settings = self.settings()?;
            let (runner, _logs) = self.create_runner(clock, token)?;
            let reader = self.native_reader_root();
            let log = |message: &str| {
                let _ = self.append_log("info", message);
            };
            let service = BuildService {
                model: ModelPipeline {
                    settings: &settings,
                    runner: &runner,
                    cancel: token,
                    clock,
                    log: &log,
                    reader_root: &reader,
                },
            };
            let _seen = crate::vpk_slots::SeenSlotScope::new();
            let hook = before_copy_hook(self.state_directory.join(crate::shared_tags::VALUES_FILE));
            deadlock_pipeline::shared_package::with_before_copy(hook, || work(&service))
        })
        .map(|(value, _)| value)
    }
    /// After an install: the app's shared package brought in line with the
    /// loaded mods (one lock inside; its problems are the line, not an error).
    fn reconcile_tags(&self, service: &BuildService<'_>) -> Option<String> {
        let line = service.model.clock.measure("Apply hero tags", None, |_| {
            Ok::<_, deadlock_core::CoreError>(crate::shared_tags::reconcile(
                &self.state_directory,
                service.model.settings,
                self.old_mods(),
                service.model.cancel,
            ))
        });
        let line = line.unwrap_or_else(|error| Some(format!("{}: {error}", crate::shared_tags::NOT_APPLIED)));
        if let Some(line) = &line {
            let _ = self.append_log("info", line);
        }
        line
    }
    /// After an install, with the items file switched on: the installed
    /// project's item changes applied (after the tags file took its number;
    /// its problems are the line, not an error).
    fn apply_items(&self, service: &BuildService<'_>, project: &Project, file: Option<&Path>) -> Option<String> {
        if !deadlock_components::items_file::on() {
            return None;
        }
        let place = crate::items_file::Place::of(&self.state_directory, service.model.settings)?;
        let line = service.model.clock.measure("Apply item changes", None, |_| {
            Ok::<_, deadlock_core::CoreError>(crate::items_file::apply_project(&place, project, file, &[], service.model.cancel))
        });
        let line = line.unwrap_or_else(|error| Some(format!("{}: {error}", crate::items_file::NOT_APPLIED)));
        if let Some(line) = &line {
            let _ = self.append_log("info", line);
        }
        crate::shared_tags::archive_line(line)
    }
    /// After an install (after the items), with map textures switched on: the
    /// installed project's map pictures applied (its problems are the line, not an error).
    fn apply_maps(&self, service: &BuildService<'_>, project: &Project, file: Option<&Path>) -> Option<String> {
        if !deadlock_components::map_pictures::on() {
            return None;
        }
        let place = crate::items_file::Place::of(&self.state_directory, service.model.settings)?;
        let line = service.model.clock.measure("Apply map texture changes", None, |_| {
            let components = deadlock_components::service::ComponentService {
                settings: service.model.settings,
                runner: service.model.runner,
                cancel: service.model.cancel,
                clock: service.model.clock,
                log: service.model.log,
            };
            Ok::<_, deadlock_core::CoreError>(crate::map_textures_file::apply_with(&components, &place, project, file, &[]).0)
        });
        let line = line.unwrap_or_else(|error| Some(format!("{}: {error}", crate::map_textures_file::NOT_APPLIED)));
        if let Some(line) = &line {
            let _ = self.append_log("info", line);
        }
        crate::shared_tags::archive_line(line)
    }
    pub fn inspect_project(&self, mut project: Project) -> Result<ProjectInspection> {
        self.with_pipeline("Analyze project", |service| {
            let root = service.model.root(&project)?;
            let _lease = deadlock_pipeline::workspace::WorkspaceLease::acquire_for_runner(
                &root,
                service.model.runner,
            )?;
            // A picture the build could not stage stops Analyze here, naming its file.
            service.model.clock.measure("Check replacement pictures", None, |_| {
                deadlock_components::service::check_pictures(&project, std::path::Path::new(&service.model.settings.pak), service.model.cancel)
            })?;
            let report = if project.customization.model_enabled() {
                let report = service.model.inspect_for_build(&mut project)?;
                project.meshes = report.project_mappings.clone();
                project.materials = report.materials.clone();
                InspectionDetails::Model(report)
            } else {
                InspectionDetails::Components(
                    deadlock_components::service::ComponentService {
                        settings: service.model.settings,
                        runner: service.model.runner,
                        cancel: service.model.cancel,
                        clock: service.model.clock,
                        log: service.model.log,
                    }
                    // Color ranges for one part read the hero's own meshes (only when there are some).
                    .inspect_with(&project, Some(&deadlock_pipeline::hero_meshes::HeroPartMeshes::new(service.model.sources())))?,
                )
            };
            Ok(ProjectInspection { project, report })
        })
    }
    pub fn prepare_project(
        &self,
        mut project: Project,
        offline: bool,
    ) -> Result<ProjectPreparation> {
        self.with_pipeline("Prepare project sources", |service| {
            let root = service.model.root(&project)?;
            let _lease = deadlock_pipeline::workspace::WorkspaceLease::acquire_for_runner(
                &root,
                service.model.runner,
            )?;
            let report = service.model.inspect(&mut project)?;
            let prepared = service.model.prepare(&mut project, &report, offline)?;
            Ok(ProjectPreparation { project, prepared })
        })
    }
    pub fn build_project(
        &self,
        mut project: Project,
        overwrite_output: bool,
        overwrite_install: bool,
        project_path: Option<std::path::PathBuf>,
    ) -> Result<ProjectBuild> {
        self.with_pipeline("Build project", |service| {
            let path = match project_path {
                Some(path) => path,
                None => service.model.root(&project)?.join("project.dmb.json"),
            };
            service
                .model
                .clock
                .measure("Save project before build", None, |_| {
                    project
                        .save(&path)
                        .map_err(|e| deadlock_core::CoreError::Integrity(e.to_string()))
                })?;
            // The page sends only the Replace choice; this project's own installed
            // build in the slot is read again here (`replaces_install`) and checked
            // again right before the copy (`before_copy_hook`).
            let overwrite_install = self.replaces_install(&project, overwrite_install, service.model.cancel);
            let result = service.build(&mut project, overwrite_output, overwrite_install)?;
            service
                .model
                .clock
                .measure("Save final project state", None, |_| {
                    project
                        .save(&path)
                        .map_err(|e| deadlock_core::CoreError::Integrity(e.to_string()))
                })?;
            self.remember_project(&path, &project);
            let (mut tags, mut items, mut maps) = (None, None, None);
            if let Some(installed) = &result.installed {
                self.record_install(&project, installed);
                tags = self.reconcile_tags(service);
                items = self.apply_items(service, &project, Some(&path));
                maps = self.apply_maps(service, &project, Some(&path));
            }
            if service.model.settings.clear_build_data_after_build {
                // Optional: caches and compiler folders the next build recreates.
                let cleared = service.model.clock.measure("Clear rebuildable build data", None, |_| {
                    deadlock_pipeline::storage::clear_after_build(service.model.settings, &project, service.model.cancel)
                })?;
                (service.model.log)(&format!(
                    "Cleared {:.1} MB of rebuildable build data",
                    cleared.removed_bytes as f64 / 1_048_576.0
                ));
            }
            Ok(ProjectBuild {
                project,
                result,
                path,
                tags,
                items,
                maps,
            })
        })
    }
    pub fn install_project(
        &self,
        mut project: Project,
        path: &Path,
        overwrite: bool,
    ) -> Result<InstalledProject> {
        self.with_pipeline("Install verified package", |service| {
            let overwrite = self.replaces_install(&project, overwrite, service.model.cancel);
            let installed = service
                .install(&mut project, path, overwrite)
                .map_err(AppError::from)?;
            self.record_install(&project, &installed);
            let tags = self.reconcile_tags(service);
            let file = self.project_file(service.model.settings, &project.id).map(std::path::PathBuf::from);
            let items = self.apply_items(service, &project, file.as_deref());
            let maps = self.apply_maps(service, &project, file.as_deref());
            Ok(InstalledProject { path: installed, tags, items, maps })
        })
    }
    pub fn validate_original(&self, project: Project, compile: bool) -> Result<OriginalValidation> {
        self.with_pipeline("Validate original model toolchain", |service| {
            service
                .model
                .validate_original(&project, compile)
                .map_err(AppError::from)
        })
    }
}
