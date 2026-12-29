//! Build and install transactions backed by fresh resource validation.
use crate::{
    compilation::CompilerService,
    inspect::{InspectionReport, ModelPipeline},
    invalid,
    motion::{Restoration, TestedContract, ValidatedMotion},
    package::{PackageService, PublishedPackage, ResourceValidator},
    workspace::WorkspaceLease,
};
use deadlock_core::{safety, CancellationToken, CoreError, Result, TimingRecorder};
use deadlock_project::{Ag2Mode, Project};
use deadlock_vpk::{Hashes, Vpk};
use serde::{Deserialize, Serialize};
/// The last sentence of every message that the built mod no longer matches the project or
/// the game: the one fix is a new build (the help has one rule for it).
pub const BUILD_AGAIN: &str = "Build the mod again on Build & install, then install it.";
/// The project's extras are not the ones the mod was built with.
const EXTRAS_CHANGED: &str = "The extras changed since this mod was built. Build the mod again on Build & install, then install it.";

/// Two switched-on extras replace one game file (`target`, as the game names it).
fn same_target(target: &str) -> String {
    format!("Two extras that are switched on replace the same game file ({target}). On Extras, switch one of them off, then build again.")
}
/// A switched-on replacement on `place` with no game file chosen (`source`: the user's file, if any).
fn no_target(place: &str, source: &str) -> String {
    let name = std::path::Path::new(source).file_name().map(|n| format!(" ({})", n.to_string_lossy())).unwrap_or_default();
    format!("A replacement on {place} that is switched on{name} has no game file chosen to replace. Choose what it replaces there or switch it off, then build again.")
}
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildResult {
    pub prepared: Option<PathBuf>,
    pub compiled: bool,
    pub vpk: Option<PathBuf>,
    pub installed: Option<PathBuf>,
    pub manifest: Option<PathBuf>,
    /// How large the package is and what takes the space (`mod_size`); absent
    /// without a package, or when it could not be measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<deadlock_components::mod_size::ModSize>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildManifest {
    pub schema: u32,
    pub builder_version: String,
    pub project: Project,
    pub package: PublishedPackage,
    pub original_model_sha256: Option<String>,
    pub runtime_motion: Option<ValidatedMotion>,
    pub motion_restoration: Option<Restoration>,
    pub tested_contract: Option<TestedContract>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub generated_contract: Option<crate::secondary_motion::NativeContract>,
    pub source_binding: Option<deadlock_skeleton::extensions::SourceBinding>,
    pub customization: Option<deadlock_components::service::ComponentReceipt>,
    pub warnings: Vec<String>,
}
pub struct BuildService<'a> {
    pub model: ModelPipeline<'a>,
}
impl BuildService<'_> {
    pub(crate) fn components(&self) -> deadlock_components::service::ComponentService<'_> {
        deadlock_components::service::ComponentService {
            settings: self.model.settings,
            runner: self.model.runner,
            cancel: self.model.cancel,
            clock: self.model.clock,
            log: self.model.log,
        }
    }
    pub fn build(
        &self,
        p: &mut Project,
        overwrite_output: bool,
        overwrite_install: bool,
    ) -> Result<BuildResult> {
        let root = self.model.root(p)?;
        let lease = WorkspaceLease::acquire_for_runner(&root, self.model.runner)?;
        let result = self.build_owned(p, overwrite_output, overwrite_install);
        let cleanup = self
            .model
            .clock
            .measure("Release build workspace", None, |_| lease.release());
        if let Err(error) = &cleanup {
            (self.model.log)(&error.to_string());
        }
        match (result, cleanup) {
            (Err(e), _) => Err(e),
            (Ok(_), Err(e)) => Err(e),
            (Ok(v), Ok(_)) => Ok(v),
        }
    }
    fn build_owned(
        &self,
        p: &mut Project,
        overwrite_output: bool,
        overwrite_install: bool,
    ) -> Result<BuildResult> {
        let root = self.model.root(p)?;
        let clock = self.model.clock;
        let cancel = self.model.cancel;
        p.validate_action().map_err(|e| invalid(e.to_string()))?;

        if crate::bundle::active(p) {
            return self.build_bundle_owned(p, overwrite_output, overwrite_install);
        }
        // A build without the replacement model does not use the prepared one.
        if p.customization.model_enabled() {
            deadlock_preparation::service::check_handoff(p).map_err(|error| match error {
                deadlock_preparation::Error::Core(error) => error,
                other => invalid(other.to_string()),
            })?;
        }
        if p.build_vpk && !p.compile_model && p.customization.model_enabled() {
            return Err(invalid("Package a VPK after validation is on but Compile replacement model is off, so the mod would hold an old compiled model. Switch on Compile replacement model under Build & install → Customize build → Output settings, then build again."));
        }
        let output = root
            .join("output")
            .join(format!("pak{:02}_dir.vpk", p.vpk_number));
        if p.build_vpk && output.exists() && !overwrite_output {
            return Err(invalid(format!(
                "This project's output folder already holds {}, and the build was not allowed to replace it. Click Build mod on Build & install again: it replaces the project's own output.",
                output.display()
            )));
        }
        let components = self.components();
        let mut report = None;
        let mut restoration = None;
        let mut motion = None;
        let mut support = Hashes::new();
        let mut required = BTreeSet::new();
        let (content, game, compiled) = if p.customization.model_enabled() {
            let mut inspection = self.model.inspect_for_build(p)?;
            if p.compile_model && !inspection.vertex_preflight.errors.is_empty() {
                return Err(invalid(format!(
                    "Model compilation stopped by vertex preflight:\n{}",
                    inspection.vertex_preflight.errors.join("\n")
                )));
            }
            crate::inspect::check_props_mapped(&inspection)?;
            if inspection.needs_review {
                return Err(invalid(format!("Review mesh mappings, materials, LODs and unskinned meshes before building. Inspection: {}",root.join("inspection.json").display())));
            }
            let cswin = p.ag2_mode == Ag2Mode::Cswin
                || (p.ag2_mode == Ag2Mode::Auto && !inspection.model.ag2.is_empty());
            if cswin && p.compile_model {
                deadlock_tools::toolchain::select(self.model.settings, true)?;
            }
            let prepared = self.model.prepare(p, &inspection, false)?;
            let secondary_sources = if let Some(setup)=&inspection.secondary_motion {
                let model=safety::inside(&prepared.content,p.source_model())?;
                let proxy=safety::inside(&prepared.content,&format!("{}/dmx/dmb_secondary_proxy.dmx",p.hero_root()))?;
                let proxy_sha=safety::digest_with_cancel(&proxy,cancel)?;
                if proxy_sha!=setup.proxy_sha256{return Err(CoreError::inner("compiling the model", "Generated proxy changed before compilation."));}
                Some((model.clone(),safety::digest_with_cancel(&model,cancel)?,proxy,proxy_sha))
            } else {None};
            if !p.compile_model {
                clock.skip_step("Compile model", None, "Compile model is disabled")?;
                clock.skip_step("Package VPK", None, "Compilation is disabled")?;
                clock.skip_step("Install", None, "No compiled package")?;
                return Ok(BuildResult {
                    prepared: Some(prepared.content),
                    compiled: false,
                    vpk: None,
                    installed: None,
                    manifest: None,
                    size: None,
                });
            }
            support =
                self.model
                    .sources()
                    .support_resources(p, &prepared.content, &prepared.game)?;
            let mut targets = prepared
                .generated_materials
                .iter()
                .cloned()
                .collect::<BTreeSet<_>>();
            for material in inspection.materials.keys() {
                if safety::inside(&prepared.content, material)?.is_file() {
                    targets.insert(material.clone());
                }
            }
            // A mod over one mod file's limit stops here, before the long
            // compile: the pictures' sizes are known from their headers.
            if p.build_vpk {
                let floor = clock.measure("Check that the pictures fit in one mod file", None, |_| {
                    deadlock_materials::compiled_texture_floor(&prepared.content, &targets.iter().cloned().collect::<Vec<_>>(), cancel)
                        .map_err(|e| match e {
                            deadlock_materials::Error::Core(e) => e,
                            other => invalid(other.to_string()),
                        })
                })?;
                if let Some(message) = crate::mod_fit::before_compiling(&floor) {
                    return Err(invalid(message));
                }
            }
            let compiler = CompilerService {
                settings: self.model.settings,
                runner: self.model.runner,
                cancel,
                clock,
                log: self.model.log,
                inventory: Default::default(),
            };
            clock.measure("Build materials", None, |span| {
                for material in &targets {
                    cancel.check()?;
                    compiler.compile_material(
                        p,
                        material,
                        &prepared.content,
                        &prepared.game,
                        Some(span.id()),
                    )?;
                }
                Ok(())
            })?;
            let output = safety::inside(&prepared.game, &format!("{}_c", p.source_model()))?;
            if p.ag2_mode == Ag2Mode::Adapter {
                compiler.adapter(p, &prepared.content, &prepared.game)?;
            } else if cswin {
                self.model
                    .compile_cswin(p, &prepared.content, &prepared.game)?;
            } else {
                let target_game = deadlock_tools::toolchain::sdk_game(self.model.settings)?;
                deadlock_tools::compiler::compile_resource(
                    self.model.runner,
                    Path::new(&self.model.settings.resourcecompiler),
                    &safety::inside(&prepared.content, p.source_model())?,
                    &output,
                    Some(&target_game),
                    clock,
                    None,
                    cancel,
                )?;
            }
            if let Some((model,model_sha,proxy,proxy_sha))=&secondary_sources {
                if safety::digest_with_cancel(model,cancel)?!=*model_sha||safety::digest_with_cancel(proxy,cancel)?!=*proxy_sha{return Err(invalid("A file the build made for the model changed while the model compiled (another program wrote into the workspace folder). Build again, and leave the workspace folder alone until the build ends."));}
            }
            if inspection.original.compiled_available || p.build_vpk {
                let original = inspection.original.compiled_bytes(cancel)?;
                // The game's compiled model is the authority for attachments (camera
                // pivots, muzzles, holsters): since October 16, 2026 the game stores
                // root-bone attachments without the bone's rotation, and a decompiler
                // of any age may spell them differently. Taking the game's values makes
                // the output independent of both (deadlock_resource::attachments).
                let taken = clock.measure("Take attachments from the game's compiled model", None, |_| {
                    crate::mod_update::take_game_attachments(&output, &original)
                })?;
                if taken > 0 {
                    (self.model.log)(&format!("Attachments: {taken} taken from the game's compiled model (camera pivots follow the game's October 2026 convention)."));
                }
                let source = inspection.source_binding();
                let directory = root.join("runtime-motion");
                let (restored, _) = if inspection.secondary_motion.is_some() {
                    let (contract, restored, validated)=self.model.restore_secondary(p,&inspection,&output)?;
                    inspection.generated_contract=Some(contract);
                    (restored,validated)
                } else { self.model.motion(&directory).restore(
                    p,
                    &original,
                    &output,
                    inspection.original.tested_physics.as_ref(),
                    source.as_ref(),
                )? };
                restoration = Some(restored);
                let verified = self.model.validate_compiled(p, &output, &inspection)?;
                motion = Some(verified.runtime_motion);
            } else {
                self.model.verify_ag2(&inspection.original.ag2, &output)?;
                clock.skip_step(
                    "Restore and validate runtime motion",
                    None,
                    "Source-only diagnostic compile; original compiled authority unavailable",
                )?;
                (self.model.log)("Diagnostic compilation completed. Runtime motion is unverified and this output cannot be packaged or installed.");
            }
            required.insert(format!("{}_c", p.source_model()));
            required.extend(targets.into_iter().map(|m| format!("{m}_c")));
            report = Some(inspection);
            (prepared.content, prepared.game, true)
        } else {
            let content = root.join("components-content");
            let game = root.join("components-game");
            crate::compilation::clear_owned(p, &[content.clone(), game.clone()], cancel)?;
            clock.skip_step("Compile model", None, "Assets-only project")?;
            (content, game, false)
        };
        let extras = if p.customization.active() {
            let objects = crate::ability_objects::ObjectBuild {
                settings: self.model.settings,
                runner: self.model.runner,
                cancel,
                clock,
                log: self.model.log,
            };
            // Color ranges for one part read the hero's own meshes (only when there are some).
            let meshes = crate::hero_meshes::HeroPartMeshes::new(self.model.sources());
            components.compile_full(p, &game, Some(&objects), Some(&meshes))?
        } else {
            clock.skip_step("Build optional components", None, "No components selected")?;
            None
        };
        let mut warnings = report.as_ref().map(|r| r.warnings.clone()).unwrap_or_default();
        if let Some(extra) = &extras {
            name_unturned(&extra.animations.unturned, &mut warnings, self.model.log);
        }
        if let Some(extra) = &extras {
            required.extend(extra.files.keys().cloned());
        }
        if !p.build_vpk {
            clock.skip_step("Package VPK", None, "VPK output is disabled")?;
            clock.skip_step("Install", None, "No VPK requested")?;
            return Ok(BuildResult {
                prepared: Some(content),
                compiled,
                vpk: None,
                installed: None,
                manifest: None,
                size: None,
            });
        }
        let gate = BuildGate {
            service: self,
            report: report.as_ref(),
            extras: extras.as_ref(),
            expected_package: None,
        };
        let package = PackageService {
            settings: self.model.settings,
            runner: self.model.runner,
            cancel,
            clock,
            validator: &gate,
            log: self.model.log,
        }
        .package(p, &game, support, required, overwrite_output)?;
        let manifest = BuildManifest {
            schema: 1,
            builder_version: env!("CARGO_PKG_VERSION").into(),
            project: p.clone(),
            package,
            original_model_sha256: report
                .as_ref()
                .and_then(|r| r.original.compiled_sha256.clone()),
            runtime_motion: motion,
            motion_restoration: restoration,
            tested_contract: report
                .as_ref()
                .and_then(|r| r.original.tested_physics.clone()),
            generated_contract: report.as_ref().and_then(|r|r.generated_contract.clone()),
            source_binding: report.as_ref().and_then(|r| r.source_binding()),
            customization: extras,
            warnings,
        };
        let manifest_path = root.join("build-manifest.json");
        clock.measure("Save verified build manifest", None, |_| {
            safety::write_json(&manifest_path, &manifest)
        })?;
        let installed = if p.install {
            let gate = BuildGate {
                service: self,
                report: report.as_ref(),
                extras: manifest.customization.as_ref(),
                expected_package: Some(&manifest.package),
            };
            Some(
                PackageService {
                    settings: self.model.settings,
                    runner: self.model.runner,
                    cancel,
                    clock,
                    validator: &gate,
                    log: self.model.log,
                }
                .install(p, &manifest.package.path, overwrite_install)?,
            )
        } else {
            clock.skip_step("Install", None, "Installation is disabled")?;
            None
        };
        // Measured after the install: read only, and never a reason to fail the build.
        let size = crate::mod_size::of_package(&manifest.package.path, self.model.settings, &p.original_model, cancel);
        Ok(BuildResult {
            prepared: Some(content),
            compiled,
            vpk: Some(manifest.package.path),
            installed,
            manifest: Some(manifest_path),
            size,
        })
    }
    pub fn read_manifest(&self, p: &Project) -> Result<BuildManifest> {
        let raw = crate::motion::read_resource(
            &self.model.root(p)?.join("build-manifest.json"),
            64 * 1024 * 1024,
            self.model.cancel,
        )?;
        let manifest: BuildManifest = serde_json::from_slice(&raw)?;
        if manifest.schema != 1
            || manifest.project.id != p.id
            || manifest.project.original_model != p.original_model
            || manifest.project.customization != p.customization
        {
            return Err(invalid(format!("The project changed since this mod was built (its hero, its model or its extras), or the mod was built by an older version of the app. {BUILD_AGAIN}")));
        }
        validate_component_receipt(p, manifest.customization.as_ref(), &manifest.package.files)?;
        Ok(manifest)
    }
    pub fn install(&self, p: &mut Project, source: &Path, overwrite: bool) -> Result<PathBuf> {
        let root = self.model.root(p)?;
        let _lease = WorkspaceLease::acquire_for_runner(&root, self.model.runner)?;
        if crate::bundle::active(p) {
            return self.install_bundle_owned(p, source, overwrite);
        }
        let manifest = self.read_manifest(p)?;
        let mut settings = self.model.settings.clone();
        settings.pak = Path::new(&settings.deadlock)
            .join("game/citadel/pak01_dir.vpk")
            .to_string_lossy()
            .into_owned();
        let current = BuildService {
            model: ModelPipeline {
                settings: &settings,
                runner: self.model.runner,
                cancel: self.model.cancel,
                clock: self.model.clock,
                log: self.model.log,
                reader_root: self.model.reader_root,
            },
        };
        let mut report = if p.customization.model_enabled() {
            Some(current.model.inspect(p).map_err(deadlock_components::unread::installed)?)
        } else {
            None
        };
        if let Some(report) = &mut report {
            crate::inspect::check_props_mapped(report)?;
            report.generated_contract=manifest.generated_contract.clone();
            if manifest.original_model_sha256 != report.original.compiled_sha256 {
                return Err(invalid(format!("The game's hero model changed since this mod was built (Deadlock was updated). {BUILD_AGAIN}")));
            }
        }
        let gate = BuildGate {
            service: &current,
            report: report.as_ref(),
            extras: manifest.customization.as_ref(),
            expected_package: Some(&manifest.package),
        };
        PackageService {
            settings: &settings,
            runner: self.model.runner,
            cancel: self.model.cancel,
            clock: self.model.clock,
            validator: &gate,
            log: self.model.log,
        }
        .install(p, source, overwrite)
        .map_err(deadlock_components::unread::installed)
    }
}
pub(crate) struct BuildGate<'a, 'b> {
    pub service: &'a BuildService<'b>,
    pub report: Option<&'a InspectionReport>,
    pub extras: Option<&'a deadlock_components::service::ComponentReceipt>,
    pub expected_package: Option<&'a PublishedPackage>,
}
impl ResourceValidator for BuildGate<'_, '_> {
    fn validate_frozen(
        &self,
        p: &Project,
        root: &Path,
        files: &Hashes,
        cancel: &CancellationToken,
        _clock: &TimingRecorder,
    ) -> Result<()> {
        cancel.check()?;
        validate_component_receipt(p, self.extras, files)?;
        if let Some(report) = self.report {
            let path = format!("{}_c", p.source_model());
            let expected = files
                .get(&path)
                .ok_or_else(|| CoreError::inner("checking the mod's files", "Replacement model is absent from frozen package."))?;
            let validated =
                self.service
                    .model
                    .validate_compiled(p, &safety::inside(root, &path)?, report)?;
            if &validated.compiled_sha256 != expected {
                return Err(CoreError::inner("checking the mod's files", "Frozen model differs from validated package bytes."));
            }
        } else if p.customization.model_enabled() {
            return Err(CoreError::inner("checking the mod's files", "Model package requires a fresh original and source contract."));
        }
        if let Some(extras) = self.extras {
            self.service.components().verify_snapshot(p, extras, root)?;
        }
        for (path, hash) in files {
            if safety::digest_with_cancel(&safety::inside(root, path)?, cancel)? != *hash {
                return Err(CoreError::inner("checking the mod's files", "Frozen package changed during validation."));
            }
        }
        Ok(())
    }
    fn tag_values(&self) -> Vec<crate::shared_package::HeroValues> {
        crate::shared_package::hero_values(self.extras.map(|r| (r.hero_path.as_str(), &r.hero_tags)))
    }
    fn validate_install(
        &self,
        p: &Project,
        candidate: &Vpk,
        current_game: &Vpk,
        sha: &str,
        cancel: &CancellationToken,
        clock: &TimingRecorder,
    ) -> Result<()> {
        let expected = self.expected_package.ok_or_else(|| {
            CoreError::inner("installing the mod", "Installation requires a verified build manifest.")
        })?;
        validate_component_receipt(p, self.extras, &expected.files)?;
        if expected.sha256 != sha {
            return Err(invalid(format!("The chosen VPK is not the last build of this project, or it changed since this mod was built. {BUILD_AGAIN}")));
        }
        let mut check = || cancel.check().map_err(|_| deadlock_vpk::Error::Cancelled);
        candidate
            .verify_files(Some(&expected.files), &mut check)
            .map_err(crate::vpk_error)?;
        let directory = tempfile::Builder::new()
            .prefix("install-contract-")
            .tempdir_in(self.service.model.root(p)?)
            .map_err(|e| CoreError::io("Create installation validation snapshot", e))?;
        for path in expected.files.keys() {
            cancel.check()?;
            safety::atomic_write(
                &safety::inside(directory.path(), path)?,
                candidate.read(path).map_err(crate::vpk_error)?,
            )?;
        }
        if let Some(report) = self.report {
            let original = current_game
                .read(&format!("{}_c", p.source_model()))
                .map_err(crate::vpk_error)?;
            if report.original.compiled_sha256.as_deref()
                != Some(crate::inspect::hash(&original).as_str())
            {
                return Err(invalid(format!("The game's hero model changed while the mod was being installed (Deadlock was updated meanwhile). {BUILD_AGAIN}")));
            }
        }
        self.validate_frozen(p, directory.path(), &expected.files, cancel, clock)?;
        if let Some(extras) = self.extras {
            self.service
                .components()
                .verify_install(p, extras, candidate, current_game)?;
        }
        crate::package::validate_dependencies(
            directory.path(),
            &expected.files,
            Some(current_game),
            cancel,
        )
    }
}

/// Whether a packaged path (casefolded) is a character extra rather than part
/// of the replacement model: `hero_model` is the project's own compiled model,
/// `colors_folder` the recolored hero textures' folder (with its slash).
fn is_component_path(path: &str, model_enabled: bool, hero_model: &str, colors_folder: &str) -> bool {
    path.ends_with(".vnmclip_c")
        // The hero's menu graph of an animation that repeats while the hero is
        // hovered (a replacement model packages no graph of its own).
        || path.ends_with(".vnmgraph_c")
        || path.ends_with(".vpcf_c")
        || path.ends_with(".vsnd_c")
        || (path.starts_with("panorama/images/") && path.ends_with(".vtex_c"))
        // Hero colors exist only without a replacement model, whose own
        // compiled materials are never extras.
        || (!model_enabled && path.ends_with(".vmat_c"))
        || (!model_enabled && path.starts_with(colors_folder) && path.ends_with(".vtex_c"))
        // Ability objects: the replaced game models and their own files, in both modes.
        // Without a replacement model the hero's own model is an extra too: the
        // game's, carried with its cloth set free on the menu scenes (the
        // receipt's `animations.models`).
        || (path.ends_with(".vmdl_c") && (path != hero_model || !model_enabled))
        || deadlock_components::ability_objects::own_file(path)
        // Renamed items: the game's names files (text, the same in both modes).
        || deadlock_components::item_names::is_names_file(path)
        // Hero tags: an older build's heroes text files or the marker (the same in both modes).
        || deadlock_components::hero_tags::is_packaged_file(path)
        // The hero's name picture and its twin (the same in both modes).
        || deadlock_project::name_pictures::is_name_picture(path)
}
/// The clips a build wrote without their turn (`notes`): added to the manifest's `warnings`, where
/// the project check of a replacement model (`inspect_for_build`) has named them already, and to the log.
fn name_unturned(notes: &[String], warnings: &mut Vec<String>, log: &dyn Fn(&str)) {
    for note in notes {
        log(note);
        if !warnings.contains(note) {
            warnings.push(note.clone());
        }
    }
}
#[cfg(test)]
mod component_path_tests {
    /// A clip built without its turn is named in the build's log and once in its manifest, whether
    /// or not the project check has named it.
    #[test]
    fn a_clip_built_without_its_turn_is_in_the_log_and_once_in_the_manifest() {
        use deadlock_components::hero_clips::{UNTURNED, UNTURNED_POSE};
        let notes = [format!("ui_hero_select {UNTURNED}"), format!("ui_hero_pose {UNTURNED_POSE}")];
        for checked in [vec![], vec![notes[0].clone()], notes.to_vec()] {
            let mut warnings: Vec<String> = ["another note".to_owned()].into_iter().chain(checked).collect();
            let log = std::sync::Mutex::new(vec![]);
            super::name_unturned(&notes, &mut warnings, &|line| log.lock().unwrap().push(line.to_owned()));
            assert_eq!(*log.lock().unwrap(), notes);
            assert_eq!(warnings, ["another note".to_owned(), notes[0].clone(), notes[1].clone()]);
        }
    }
    #[test]
    fn ability_objects_count_as_extras_next_to_a_model_build_and_the_model_does_not() {
        let hero = "models/heroes_staging/haze/haze.vmdl_c";
        let colors = "materials/dmb_hero_colors/";
        let object = "models/abilities/haze_dagger_model.vmdl_c";
        let own = "models/dmb_objects/haze_dagger_model_7296bf4f/materials/prepared/a_12345678.vmat_c";
        let own_texture = "models/dmb_objects/haze_dagger_model_7296bf4f/textures/builder/a_png_1.vtex_c";
        let model_material = "models/heroes_staging/haze/materials/prepared/skin_0ae57f18.vmat_c";
        assert!(!super::is_component_path(hero, true, hero, colors), "the project's own model");
        assert!(super::is_component_path(hero, false, hero, colors), "the hero's own model, carried by a build that keeps it");
        for model_enabled in [true, false] {
            assert!(super::is_component_path(object, model_enabled, hero, colors));
            assert!(super::is_component_path(own, model_enabled, hero, colors));
            assert!(super::is_component_path(own_texture, model_enabled, hero, colors));
        }
        assert!(!super::is_component_path(model_material, true, hero, colors), "the replacement's own materials");
        // A weapon-model project: its own compiled model is the weapon, never an extra.
        let weapon = "models/weapons/sample_gun.vmdl_c";
        assert!(!super::is_component_path(weapon, true, weapon, colors));
    }
    /// An asset-only package of renamed items built by an earlier version: with
    /// the items file on, installing it again asks for a new build.
    #[test]
    fn a_names_only_package_of_an_earlier_version_asks_for_a_new_build() {
        let english = "resource/localization/citadel_gc_mod_names/citadel_gc_mod_names_english.txt";
        let hero = "models/heroes_staging/haze/haze.vmdl";
        let receipt: deadlock_components::service::ComponentReceipt = serde_json::from_value(serde_json::json!({
            "schema": 1, "hero_path": hero, "model_enabled": false,
            "icons": {"version": 1, "entries": [], "native_validated": false, "in_game_validated": false},
            "animations": {"files": [], "compile_sources": [], "replacements": []},
            "effects": {"schema": 1, "kind": "effects", "hero_path": hero, "entries": [], "native_validated": false, "in_game_validated": false},
            "audio": {"schema": 1, "kind": "audio", "hero_path": hero, "entries": [], "native_validated": false, "in_game_validated": false},
            "item_names": {"rows": [{"item": "upgrade_sample", "enabled": true, "name": "New Name"}],
                "files": [{"language": "english", "path": english, "game_sha256": "a", "sha256": "b", "changed": 2}]},
            "files": {english: "b"}, "original_resources": {}, "prepared_content": "", "clothing": null,
            "native_validated": false, "in_game_validated": false
        }))
        .unwrap();
        let mut project = deadlock_project::Project::default();
        project.original_model = hero.into();
        project.customization.enabled = Some(true);
        project.customization.model_enabled = Some(false);
        project.customization.item_names = Some(vec![deadlock_project::item_names::ItemNameRow { item: "upgrade_sample".into(), enabled: true, name: "New Name".into() }]);
        let files: deadlock_vpk::Hashes = [(english.to_owned(), "b".to_owned())].into_iter().collect();
        let message = super::validate_component_receipt(&project, Some(&receipt), &files).unwrap_err().to_string();
        assert!(message.contains(deadlock_components::items_file::OLD_BUILD), "{message}");
        assert!(super::validate_component_receipt(&project, None, &files).is_err());
    }
    #[test]
    fn item_names_files_count_as_extras_in_both_modes_and_other_text_does_not() {
        let hero = "models/heroes_staging/haze/haze.vmdl_c";
        let colors = "materials/dmb_hero_colors/";
        for model_enabled in [true, false] {
            assert!(super::is_component_path("resource/localization/citadel_gc_mod_names/citadel_gc_mod_names_english.txt", model_enabled, hero, colors));
            assert!(!super::is_component_path("resource/localization/citadel_mods/citadel_mods_english.txt", model_enabled, hero, colors));
            assert!(!super::is_component_path("resource/localization/citadel_gc_mod_names/notes.txt", model_enabled, hero, colors));
        }
    }
    #[test]
    fn the_face_movement_clips_are_extras_bound_to_the_face_choice() {
        let hero = "models/heroes_wip/abrams/abrams.vmdl";
        let clip = "models/heroes_wip/abrams/animation/clips/idle.vnmclip_c";
        let moves = serde_json::json!({"eyes_degrees": 10.0});
        // With the face following the hero the jaw is put at rest too.
        let built = serde_json::json!({"eyes_degrees": 10.0, "jaw_at_rest": true});
        let receipt: deadlock_components::service::ComponentReceipt = serde_json::from_value(serde_json::json!({
            "schema": 1, "hero_path": hero, "model_enabled": true,
            "icons": {"version": 1, "entries": [], "native_validated": false, "in_game_validated": false},
            "animations": {"files": [clip], "compile_sources": [], "replacements": [{"target": clip, "source": "face-track-v1",
                "source_sha256": "a", "original_sha256": "a", "output_sha256": "b", "status": "verified",
                "face": {"policy": "face-track-v1", "moves": built, "report": {"glances": 1, "mouth": 0, "blinks": 0}}}]},
            "effects": {"schema": 1, "kind": "effects", "hero_path": hero, "entries": [], "native_validated": false, "in_game_validated": false},
            "audio": {"schema": 1, "kind": "audio", "hero_path": hero, "entries": [], "native_validated": false, "in_game_validated": false},
            "files": {clip: "b"}, "original_resources": {}, "prepared_content": "", "clothing": null,
            "native_validated": false, "in_game_validated": false
        }))
        .unwrap();
        let mut project = deadlock_project::Project::default();
        project.original_model = hero.into();
        project.customization.model_enabled = Some(true);
        project.preparation_options.values.insert("face_follows_hero".into(), true.into());
        project.preparation_options.values.insert("face_motion".into(), moves.clone());
        let files: deadlock_vpk::Hashes = [(clip.to_owned(), "b".to_owned())].into_iter().collect();
        // With no other extra, the clips are the receipt's.
        super::validate_component_receipt(&project, Some(&receipt), &files).unwrap();
        assert!(super::validate_component_receipt(&project, None, &files).is_err());
        let mut changed = project.clone();
        changed.preparation_options.values.insert("face_motion".into(), serde_json::json!({"eyes_degrees": 12.0}));
        let message = super::validate_component_receipt(&changed, Some(&receipt), &files).unwrap_err().to_string();
        assert!(message.contains(deadlock_components::face_clips::CHANGED_SINCE_BUILD), "{message}");
        // Off: no clip of the face may be packaged.
        let mut off = project.clone();
        off.preparation_options.values.remove("face_follows_hero");
        assert!(super::validate_component_receipt(&off, Some(&receipt), &files).is_err());
        assert!(super::validate_component_receipt(&off, None, &deadlock_vpk::Hashes::default()).is_ok());
    }
    #[test]
    fn a_menu_graph_is_an_extra_bound_to_a_selected_clip() {
        let hero = "models/heroes_staging/haze/haze.vmdl";
        let colors = "materials/dmb_hero_colors/";
        let clip = "models/heroes_staging/haze/clips/ui_hero_select.vnmclip_c";
        let graph = "animgraphs/animgraph2/hero/hero_ui.vnmgraph+haze.vnmgraph_c";
        for model_enabled in [true, false] {
            assert!(super::is_component_path(graph, model_enabled, "models/heroes_staging/haze/haze.vmdl_c", colors));
        }
        let receipt = |graphs: serde_json::Value, files: serde_json::Value| -> deadlock_components::service::ComponentReceipt {
            serde_json::from_value(serde_json::json!({
                "schema": 1, "hero_path": hero, "model_enabled": false,
                "icons": {"version": 1, "entries": [], "native_validated": false, "in_game_validated": false},
                "animations": {"files": [clip, graph], "compile_sources": [], "graphs": graphs, "replacements": [{"target": clip, "source": "taken",
                    "source_sha256": "a", "original_sha256": "a", "output_sha256": "b", "status": "verified"}]},
                "effects": {"schema": 1, "kind": "effects", "hero_path": hero, "entries": [], "native_validated": false, "in_game_validated": false},
                "audio": {"schema": 1, "kind": "audio", "hero_path": hero, "entries": [], "native_validated": false, "in_game_validated": false},
                "files": files, "original_resources": {}, "prepared_content": "", "clothing": null,
                "native_validated": false, "in_game_validated": false
            }))
            .unwrap()
        };
        let entry = |of: &str| serde_json::json!([{"target": graph, "clip": of, "original_sha256": "c", "output_sha256": "d"}]);
        let mut project = deadlock_project::Project::default();
        project.original_model = hero.into();
        project.customization.enabled = Some(true);
        project.customization.model_enabled = Some(false);
        project.customization.animations = Some(vec![deadlock_project::customization::ResourceReplacement { enabled: Some(true), target: Some(clip.into()), ..Default::default() }]);
        let both: deadlock_vpk::Hashes = [(clip.to_owned(), "b".to_owned()), (graph.to_owned(), "d".to_owned())].into_iter().collect();
        let alone: deadlock_vpk::Hashes = [(clip.to_owned(), "b".to_owned())].into_iter().collect();
        let with = receipt(entry(clip), serde_json::json!({clip: "b", graph: "d"}));
        super::validate_component_receipt(&project, Some(&with), &both).unwrap();
        // The receipt names a graph the package does not hold, or the package holds one the receipt does not name.
        assert!(super::validate_component_receipt(&project, Some(&with), &alone).is_err());
        let without = receipt(serde_json::json!([]), serde_json::json!({clip: "b"}));
        super::validate_component_receipt(&project, Some(&without), &alone).unwrap();
        assert!(super::validate_component_receipt(&project, Some(&without), &both).is_err());
        // A graph for a clip that is not one of the project's rows.
        let stray = receipt(entry("models/heroes_staging/haze/clips/ui_shop.vnmclip_c"), serde_json::json!({clip: "b", graph: "d"}));
        assert!(super::validate_component_receipt(&project, Some(&stray), &both).is_err());
    }
    #[test]
    fn the_heros_own_model_is_an_extra_of_a_build_that_keeps_it_unless_switched_off() {
        use deadlock_components::hero_clips;
        let hero = "models/heroes_staging/haze/haze.vmdl";
        let model = "models/heroes_staging/haze/haze.vmdl_c";
        let other = "models/heroes_wip/abrams/abrams.vmdl_c";
        let clip = "models/heroes_staging/haze/clips/ui_hero_select.vnmclip_c";
        let receipt = |models: serde_json::Value, files: serde_json::Value, model_enabled: bool| -> deadlock_components::service::ComponentReceipt {
            let names: Vec<String> = files.as_object().unwrap().keys().cloned().collect();
            serde_json::from_value(serde_json::json!({
                "schema": 1, "hero_path": hero, "model_enabled": model_enabled,
                "icons": {"version": 1, "entries": [], "native_validated": false, "in_game_validated": false},
                "animations": {"files": names, "compile_sources": [], "carry_model": true, "models": models, "replacements": [{"target": clip, "source": "taken",
                    "source_sha256": "a", "original_sha256": "a", "output_sha256": "b", "status": "verified"}]},
                "effects": {"schema": 1, "kind": "effects", "hero_path": hero, "entries": [], "native_validated": false, "in_game_validated": false},
                "audio": {"schema": 1, "kind": "audio", "hero_path": hero, "entries": [], "native_validated": false, "in_game_validated": false},
                "files": files, "original_resources": {}, "prepared_content": "", "clothing": null,
                "native_validated": false, "in_game_validated": false
            }))
            .unwrap()
        };
        let entry = |target: &str| serde_json::json!([{"target": target, "scenes": 8, "original_sha256": "c", "output_sha256": "d"}]);
        let mut project = deadlock_project::Project::default();
        project.original_model = hero.into();
        project.customization.enabled = Some(true);
        project.customization.model_enabled = Some(false);
        project.customization.animations = Some(vec![deadlock_project::customization::ResourceReplacement { enabled: Some(true), target: Some(clip.into()), ..Default::default() }]);
        let hashes = |names: &[&str]| -> deadlock_vpk::Hashes { names.iter().map(|n| (n.to_string(), if n.ends_with(".vmdl_c") { "d" } else { "b" }.to_owned())).collect() };
        let (both, alone) = (hashes(&[clip, model]), hashes(&[clip]));
        let with = receipt(entry(model), serde_json::json!({clip: "b", model: "d"}), false);
        let without = receipt(serde_json::json!([]), serde_json::json!({clip: "b"}), false);
        // A version that carries no model refuses a package with one.
        hero_clips::open_for_test(Some(hero_clips::TakenSwitches { menu_cloth_model: false, ..hero_clips::TAKEN_SWITCHES }));
        assert!(super::validate_component_receipt(&project, Some(&with), &both).is_err());
        super::validate_component_receipt(&project, Some(&without), &alone).unwrap();
        // The app as it is: the hero's own model is one of the build's extras.
        hero_clips::open_for_test(None);
        super::validate_component_receipt(&project, Some(&with), &both).unwrap();
        // The receipt names a model the package does not hold, or the package holds the hero's model and the receipt names none.
        assert!(super::validate_component_receipt(&project, Some(&with), &alone).is_err());
        super::validate_component_receipt(&project, Some(&without), &alone).unwrap();
        assert!(super::validate_component_receipt(&project, Some(&without), &both).is_err());
        // Switched off in the project, and switched on by name.
        let mut off = project.clone();
        off.customization.menu_cloth_model = Some(false);
        assert!(super::validate_component_receipt(&off, Some(&with), &both).is_err());
        off.customization.menu_cloth_model = Some(true);
        super::validate_component_receipt(&off, Some(&with), &both).unwrap();
        // Another model than the hero's own.
        let stray = receipt(entry(other), serde_json::json!({clip: "b", other: "d"}), false);
        assert!(super::validate_component_receipt(&project, Some(&stray), &hashes(&[clip, other])).is_err());
        // A build with a model of its own never carries the hero's.
        let mut own = project.clone();
        own.customization.model_enabled = Some(true);
        let own_receipt = receipt(entry(model), serde_json::json!({clip: "b", model: "d"}), true);
        assert!(super::validate_component_receipt(&own, Some(&own_receipt), &both).is_err());
        hero_clips::open_for_test(None);
    }
    #[test]
    fn hero_text_files_count_as_extras_in_both_modes_and_bind_to_their_rows() {
        let hero = "models/heroes_staging/haze/haze.vmdl";
        let colors = "materials/dmb_hero_colors/";
        let english = "resource/localization/citadel_heroes/citadel_heroes_english.txt";
        for model_enabled in [true, false] {
            assert!(super::is_component_path(english, model_enabled, "models/heroes_staging/haze/haze.vmdl_c", colors));
            assert!(!super::is_component_path("resource/localization/citadel_heroes/notes.txt", model_enabled, hero, colors));
            assert!(!super::is_component_path("resource/localization/citadel_heroes_english.txt", model_enabled, hero, colors));
        }
        let receipt: deadlock_components::service::ComponentReceipt = serde_json::from_value(serde_json::json!({
            "schema": 1, "hero_path": hero, "model_enabled": false,
            "icons": {"version": 1, "entries": [], "native_validated": false, "in_game_validated": false},
            "animations": {"files": [], "compile_sources": [], "replacements": []},
            "effects": {"schema": 1, "kind": "effects", "hero_path": hero, "entries": [], "native_validated": false, "in_game_validated": false},
            "audio": {"schema": 1, "kind": "audio", "hero_path": hero, "entries": [], "native_validated": false, "in_game_validated": false},
            "hero_tags": {"rows": [{"slot": 1, "enabled": true, "text": "Sample"}], "keys": ["Citadel_Sample_HeroTag_1", "Citadel_Sample_HeroTag_2", "Citadel_Sample_HeroTag_3"],
                "files": [{"language": "english", "path": english, "game_sha256": "a", "sha256": "b", "changed": 1}]},
            "files": {english: "b"}, "original_resources": {}, "prepared_content": "", "clothing": null,
            "native_validated": false, "in_game_validated": false
        }))
        .unwrap();
        let mut project = deadlock_project::Project::default();
        project.original_model = hero.into();
        project.customization.enabled = Some(true);
        project.customization.model_enabled = Some(false);
        project.customization.hero_tags = Some(vec![deadlock_project::hero_tags::HeroTagRow { slot: 1, enabled: true, text: "Sample".into() }]);
        let files: deadlock_vpk::Hashes = [(english.to_owned(), "b".to_owned())].into_iter().collect();
        super::validate_component_receipt(&project, Some(&receipt), &files).unwrap();
        let mut changed = project.clone();
        changed.customization.hero_tags.as_mut().unwrap()[0].text = "Other".into();
        let message = super::validate_component_receipt(&changed, Some(&receipt), &files).unwrap_err().to_string();
        assert!(message.contains(deadlock_components::hero_tags::HERO_TAGS_CHANGED), "{message}");
        assert!(super::validate_component_receipt(&project, None, &files).is_err());
        let other: deadlock_vpk::Hashes = [(english.replace("english", "german"), "b".to_owned())].into_iter().collect();
        assert!(super::validate_component_receipt(&project, Some(&receipt), &other).is_err());
    }
}
/// A receipt is mandatory authority, not an optional UI detail. Bind it to the
/// live project before any model reader or component validator is invoked.
fn validate_component_receipt(
    project: &Project,
    receipt: Option<&deadlock_components::service::ComponentReceipt>,
    files: &Hashes,
) -> Result<()> {
    use deadlock_core::text::casefold;
    let choices = &project.customization;
    // The items file on: item changes are never in the mod (an older build that carries them is built again).
    let items_file = deadlock_components::items_file::on();
    if items_file && receipt.is_some_and(|r| !r.item_icons.entries.is_empty() || !r.item_names.is_empty()) {
        return Err(invalid(deadlock_components::items_file::OLD_BUILD));
    }
    let mut selected = BTreeSet::new();
    if choices.active() {
        for (rows, place) in [
            (&choices.icons, "Extras → Icons"),
            (&choices.item_icons, "Extras → Items"),
            (&choices.animations, "the Motion page"),
            (&choices.effects, "Extras → Effects"),
            (&choices.audio, "Extras → Sounds"),
        ] {
            // The items file on: item pictures are not in the mod.
            if items_file && std::ptr::eq(rows, &choices.item_icons) {
                continue;
            }
            for row in rows
                .as_deref()
                .unwrap_or_default()
                .iter()
                .filter(|r| r.enabled.unwrap_or(true))
            {
                let target = row
                    .target
                    .as_deref()
                    .filter(|t| !t.is_empty())
                    .ok_or_else(|| invalid(no_target(place, row.source.as_deref().unwrap_or_default())))?;
                safety::relative_asset(target)?;
                if !selected.insert(casefold(target)) {
                    return Err(invalid(same_target(target)));
                }
            }
        }
        if let Some(colors) = choices.hero_materials.as_ref().filter(|c| c.enabled.unwrap_or(true)) {
            for row in colors
                .materials
                .as_deref()
                .unwrap_or_default()
                .iter()
                .filter(|r| r.enabled.unwrap_or(true))
            {
                let target = row
                    .target
                    .as_deref()
                    .filter(|t| !t.is_empty())
                    .ok_or_else(|| {
                        invalid("A hero color that is switched on has no material chosen. On Extras → Colors, select its material or switch it off, then build again.")
                    })?;
                safety::relative_asset(target)?;
                if !selected.insert(casefold(target)) {
                    return Err(invalid(same_target(target)));
                }
            }
        }
        // Effect edits package the edited parts of the enabled rows' trees,
        // which the receipt names (and the component service checked).
        if let Some(receipt) = receipt {
            let mut rows: BTreeSet<String> = choices.effect_edits.as_deref().unwrap_or_default().iter().filter(|r| r.enabled).map(|r| casefold(&r.target)).collect();
            // The rows the app adds by itself (`part_effects::default_rows`: a reload prop's hidden
            // outline, the hidden effects on hero parts): built unless the game lacks the effect.
            let users = rows.len();
            let absent: BTreeSet<String> = receipt.effect_edits.absent.iter().map(|t| casefold(t)).collect();
            let door: BTreeSet<String> = deadlock_components::part_effects::default_rows(project).iter().map(|r| casefold(&r.target)).filter(|t| !rows.contains(t)).collect();
            let door_built = door.iter().filter(|t| !absent.contains(*t)).count();
            rows.extend(door);
            if receipt.effect_edits.trees.len() != users + door_built || receipt.effect_edits.trees.iter().any(|t| !rows.contains(&casefold(&t.target))) {
                return Err(invalid(format!("The effect edits changed since this mod was built. {BUILD_AGAIN}")));
            }
            for entry in &receipt.effect_edits.entries {
                if !rows.contains(&casefold(&entry.tree)) {
                    return Err(invalid(format!("The effect edits changed since this mod was built. {BUILD_AGAIN}")));
                }
                safety::relative_asset(&entry.target)?;
                if !selected.insert(casefold(&entry.target)) {
                    return Err(invalid(same_target(&entry.target)));
                }
            }
        }
        // Ability objects package the replaced game model and their own files
        // (materials, textures), which the receipt names under their folder.
        for row in choices.ability_objects.as_deref().unwrap_or_default().iter().filter(|r| r.enabled) {
            let target = row.compiled_target().map_err(|e| invalid(e.to_string()))?;
            if !selected.insert(casefold(&target)) {
                return Err(invalid(same_target(&target)));
            }
        }
        if let Some(receipt) = receipt {
            for file in receipt.ability_objects.own_files() {
                safety::relative_asset(&file)?;
                if !deadlock_components::ability_objects::own_file(&file) || !selected.insert(casefold(&file)) {
                    return Err(invalid(format!("The ability objects changed since this mod was built. {BUILD_AGAIN}")));
                }
            }
        }
        // Hero colors with color ranges also package their recolored texture,
        // a new file the receipt names for one of the selected materials.
        if let Some(receipt) = receipt {
            for entry in &receipt.materials.entries {
                let Some(texture) = &entry.texture else { continue };
                if !selected.contains(&casefold(&entry.target)) {
                    return Err(invalid(EXTRAS_CHANGED));
                }
                safety::relative_asset(&texture.target)?;
                if !selected.insert(casefold(&texture.target)) {
                    return Err(invalid(same_target(&texture.target)));
                }
            }
        }
        // An animation that repeats while the hero is hovered also packages
        // the hero's menu graph, a file the receipt names for one of the
        // selected clips (the component service computes it again from the
        // rows and the game: `motion::verify_graphs`).
        if let Some(receipt) = receipt {
            for entry in &receipt.animations.graphs {
                if !selected.contains(&casefold(&entry.clip)) {
                    return Err(invalid(EXTRAS_CHANGED));
                }
                safety::relative_asset(&entry.target)?;
                if !selected.insert(casefold(&entry.target)) {
                    return Err(invalid(same_target(&entry.target)));
                }
            }
        }
        // A project that keeps the hero's own model carries that model with its
        // cloth set free on the menu scenes, a file the receipt names (the
        // component service writes it again from the game's model:
        // `motion::verify_models`). Only the hero's own, and not when the
        // project switched it off.
        if let Some(receipt) = receipt {
            for entry in &receipt.animations.models {
                if !deadlock_components::menu_cloth::carry_wanted(choices) || casefold(&entry.target) != casefold(&deadlock_components::compiled(&project.original_model)?) {
                    return Err(invalid(EXTRAS_CHANGED));
                }
                safety::relative_asset(&entry.target)?;
                if !selected.insert(casefold(&entry.target)) {
                    return Err(invalid(same_target(&entry.target)));
                }
            }
        }
        // Renamed items package whole language files of the game's names, which
        // the receipt names for exactly the project's enabled rows.
        let rows: Vec<_> = choices.item_names.as_deref().unwrap_or_default().iter().filter(|r| r.enabled && !items_file).cloned().collect();
        if receipt.is_none() && !rows.is_empty() {
            return Err(invalid(EXTRAS_CHANGED));
        }
        if let Some(receipt) = receipt {
            if !receipt.item_names.same_rows(&rows) {
                return Err(invalid(deadlock_components::item_names::ITEM_NAMES_CHANGED));
            }
            for file in receipt.item_names.packaged() {
                safety::relative_asset(&file)?;
                if !deadlock_components::item_names::is_names_file(&file) || !selected.insert(casefold(&file)) {
                    return Err(invalid(format!("The renamed items changed since this mod was built. {BUILD_AGAIN}")));
                }
            }
        }
        // Hero tags: the receipt holds exactly the project's enabled rows; it
        // names the marker of a build of only tag words (an older build's
        // heroes text files read here and are refused at install).
        let tags: Vec<_> = choices.hero_tags.as_deref().unwrap_or_default().iter().filter(|r| r.enabled).cloned().collect();
        let colors = choices.hero_colors.clone().filter(|c| !c.is_empty());
        let area = choices.name_area.filter(|a| !a.is_empty());
        if receipt.is_none() && (!tags.is_empty() || colors.is_some() || area.is_some()) {
            return Err(invalid(EXTRAS_CHANGED));
        }
        if let Some(receipt) = receipt {
            if !receipt.hero_tags.same_rows(&tags) {
                return Err(invalid(deadlock_components::hero_tags::HERO_TAGS_CHANGED));
            }
            if !receipt.hero_tags.same_colors(colors.as_ref()) {
                return Err(invalid(deadlock_components::hero_tags::HERO_COLORS_CHANGED));
            }
            if !receipt.hero_tags.same_area(area.as_ref()) {
                return Err(invalid(deadlock_components::hero_tags::AREA_CHANGED));
            }
            for file in receipt.hero_tags.packaged() {
                safety::relative_asset(&file)?;
                if !deadlock_components::hero_tags::is_packaged_file(&file) || !selected.insert(casefold(&file)) {
                    return Err(invalid(format!("The hero tags changed since this mod was built. {BUILD_AGAIN}")));
                }
            }
        }
        // The name picture replaces the game's two name pictures, which the
        // receipt names for exactly the project's enabled row.
        let names: Vec<_> = choices.name_pictures.as_deref().unwrap_or_default().iter().filter(|r| r.enabled).cloned().collect();
        if receipt.is_none() && !names.is_empty() {
            return Err(invalid(EXTRAS_CHANGED));
        }
        if let Some(receipt) = receipt {
            if !receipt.name_pictures.same_rows(&names) {
                return Err(invalid(deadlock_components::name_pictures::NAME_CHANGED));
            }
            for file in receipt.name_pictures.packaged() {
                safety::relative_asset(&file)?;
                if !deadlock_project::name_pictures::is_name_picture(&file) || !selected.insert(casefold(&file)) {
                    return Err(invalid(format!("The name picture changed since this mod was built. {BUILD_AGAIN}")));
                }
            }
        }
    }
    // Face in the game (Beta): the hero's own clips with the face movement, which the
    // receipt names for exactly the project's choice (with or without other extras).
    let face = deadlock_components::face_clips::chosen(project)?;
    if receipt.is_none() && face.is_some() {
        return Err(invalid(EXTRAS_CHANGED));
    }
    if let Some(receipt) = receipt {
        if !deadlock_components::face_clips::same_choice(face.as_ref(), &receipt.animations.replacements) {
            return Err(invalid(deadlock_components::face_clips::CHANGED_SINCE_BUILD));
        }
        for entry in receipt.animations.replacements.iter().filter(|e| e.face.is_some()) {
            safety::relative_asset(&entry.target)?;
            if !selected.insert(casefold(&entry.target)) {
                return Err(invalid(same_target(&entry.target)));
            }
        }
    }
    let colors_folder = format!("{}/", deadlock_components::texture_recolor::TEXTURE_FOLDER);
    // The replacement model's own compiled model is never an extra; any other model is an ability object.
    let hero_model = casefold(&format!("{}_c", project.source_model()));
    let package_files = files
        .keys()
        .map(|path| casefold(path))
        .collect::<BTreeSet<_>>();
    if package_files.len() != files.len() {
        return Err(CoreError::inner("checking the mod's files", "Package files have duplicate or case-colliding targets."));
    }
    let component_path = |path: &str| is_component_path(path, choices.model_enabled(), &hero_model, &colors_folder);
    let packaged_components = package_files
        .iter()
        .filter(|p| component_path(p))
        .cloned()
        .collect::<BTreeSet<_>>();
    if packaged_components != selected {
        return Err(invalid(EXTRAS_CHANGED));
    }
    if !choices.model_enabled() && selected.is_empty() {
        return Err(invalid("This project leaves out the hero model (Extras → Build options → Include replacement model and textures is off) and no extra is switched on, so there is nothing to build. Switch on an extra on Extras, or include the model, then build again."));
    }
    if !choices.model_enabled() && package_files != selected {
        return Err(invalid(EXTRAS_CHANGED));
    }
    match receipt {
        None if !selected.is_empty() || !choices.model_enabled() => Err(invalid(EXTRAS_CHANGED)),
        None => Ok(()),
        Some(receipt) => {
            let targets = receipt
                .files
                .keys()
                .map(|path| casefold(path))
                .collect::<BTreeSet<_>>();
            if receipt.schema != 1
                || targets.len() != receipt.files.len()
                || targets != selected
                || receipt.model_enabled != choices.model_enabled()
                || casefold(receipt.hero_path.trim_end_matches("_c"))
                    != casefold(project.source_model())
            {
                return Err(invalid(EXTRAS_CHANGED));
            }
            for (path, expected) in &receipt.files {
                let actual = files
                    .iter()
                    .find(|(target, _)| casefold(target) == casefold(path))
                    .map(|(_, hash)| hash);
                if actual != Some(expected) {
                    return Err(invalid(format!("The extras in the chosen VPK are not the ones this mod was built with. {BUILD_AGAIN}")));
                }
            }
            Ok(())
        }
    }
}
