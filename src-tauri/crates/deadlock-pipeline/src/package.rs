use crate::{invalid, step, vpk_error, workspace};
use deadlock_core::{
    process::{CommandSpec, ToolExecutor},
    safety, CancellationToken, CoreError, Result, TimingRecorder,
};
use deadlock_project::{Project, Settings};
use deadlock_vpk::{Hashes, SnapshotOptions, SnapshotReceipt, Vpk};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

/// Implementations perform model/motion/component/bundle contracts. There is no
/// default permissive implementation: archive integrity alone cannot authorize
/// publication or installation.
pub trait ResourceValidator {
    fn validate_frozen(
        &self,
        project: &Project,
        root: &Path,
        files: &Hashes,
        cancel: &CancellationToken,
        clock: &TimingRecorder,
    ) -> Result<()>;
    fn validate_install(
        &self,
        project: &Project,
        candidate: &Vpk,
        current_game: &Vpk,
        archive_sha256: &str,
        cancel: &CancellationToken,
        clock: &TimingRecorder,
    ) -> Result<()>;
    /// The hero tag values this package brings (from its build receipt), handed
    /// to the app before the copy into addons (`shared_package::before_copy`).
    fn tag_values(&self) -> Vec<crate::shared_package::HeroValues> {
        vec![]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackagingReceipt {
    pub backend: String,
    pub version: u32,
    pub single_file: bool,
    pub file_count: usize,
    pub crc_verified: bool,
    pub staged_sha256_verified: bool,
    pub archive_md5_verified: bool,
    pub executable: Option<PathBuf>,
    pub snapshot: SnapshotReceipt,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishedPackage {
    pub path: PathBuf,
    pub sha256: String,
    pub files: Hashes,
    pub packaging: PackagingReceipt,
}

struct PrivateDirectory<'a>(PathBuf, &'a dyn ToolExecutor);
impl<'a> PrivateDirectory<'a> {
    fn new(root: &Path, prefix: &str, runner: &'a dyn ToolExecutor) -> Self {
        Self(
            root.join(format!("{prefix}-{}", uuid::Uuid::new_v4().simple())),
            runner,
        )
    }
}
impl Drop for PrivateDirectory<'_> {
    fn drop(&mut self) {
        if let Ok(_guard) = self.1.completed_tree_guard() {
            let _ = deadlock_vpk::remove_snapshot(&self.0);
        }
    }
}
struct PendingArchive<'a>(PathBuf, &'a dyn ToolExecutor);
impl Drop for PendingArchive<'_> {
    fn drop(&mut self) {
        let Ok(_guard) = self.1.completed_tree_guard() else {
            return;
        };
        let _ = fs::remove_file(&self.0);
        // External packers can produce numbered siblings. Only remove siblings
        // bearing this transaction's unpredictable private prefix.
        if let (Some(parent), Some(name)) =
            (self.0.parent(), self.0.file_stem().and_then(|s| s.to_str()))
        {
            let prefix = format!("{}_", name.strip_suffix("_dir").unwrap_or(name));
            if let Ok(entries) = fs::read_dir(parent) {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if name.starts_with(&prefix) && name.ends_with(".vpk") {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
        }
    }
}

pub struct PackageService<'a> {
    pub settings: &'a Settings,
    pub runner: &'a dyn ToolExecutor,
    pub cancel: &'a CancellationToken,
    pub clock: &'a TimingRecorder,
    pub validator: &'a dyn ResourceValidator,
    pub log: &'a dyn Fn(&str),
}
impl PackageService<'_> {
    pub fn package(
        &self,
        project: &Project,
        compiled: &Path,
        support: Hashes,
        required: BTreeSet<String>,
        overwrite: bool,
    ) -> Result<PublishedPackage> {
        project
            .validate_action()
            .map_err(|e| invalid(e.to_string()))?;
        let root = workspace::root(self.settings, project)?;
        let output = root
            .join("output")
            .join(format!("pak{:02}_dir.vpk", project.vpk_number));
        deadlock_vpk::check_unlinked_path(&output, true).map_err(vpk_error)?;
        if output.exists() && !overwrite {
            return Err(invalid(format!(
                "This project's output folder already holds {}, and the build was not allowed to replace it. Click Build mod on Build & install again: it replaces the project's own output.",
                output.display()
            )));
        }
        let stage = PrivateDirectory::new(&root, "stage", self.runner);
        let snapshot = step(
            self.clock,
            "Freeze and verify package snapshot",
            None,
            || {
                let _gate = step(
                    self.clock,
                    "Wait for owned compiler processes",
                    None,
                    || self.runner.quiescent(),
                )?;
                let mut check = || {
                    self.cancel
                        .check()
                        .map_err(|_| deadlock_vpk::Error::Cancelled)
                };
                let mut log = |line: &str| (self.log)(line);
                deadlock_vpk::create_snapshot(
                    compiled,
                    &stage.0,
                    &SnapshotOptions {
                        support,
                        required,
                        ..Default::default()
                    },
                    &mut check,
                    &mut log,
                )
                .map_err(vpk_error)
            },
        )?;
        safety::write_json(&root.join("packaging-snapshot.json"), &snapshot)?;
        // Before the long checks: a mod over one mod file's limit says what takes the space.
        if let Some(message) = crate::mod_fit::before_packing(&stage.0, snapshot.files.keys(), self.cancel)? {
            return Err(invalid(message));
        }
        step(
            self.clock,
            "Validate frozen models and components",
            None,
            || {
                self.validator.validate_frozen(
                    project,
                    &stage.0,
                    &snapshot.files,
                    self.cancel,
                    self.clock,
                )
            },
        )?;
        step(
            self.clock,
            "Validate all packaged dependencies",
            None,
            || {
                let originals = if self.settings.pak.is_empty() {
                    None
                } else {
                    Some(deadlock_components::unread::open_game(&self.settings.pak)?)
                };
                validate_dependencies(&stage.0, &snapshot.files, originals.as_ref(), self.cancel)
            },
        )?;
        let pending = PendingArchive(
            root.join(format!("pending_{}_dir.vpk", uuid::Uuid::new_v4().simple())),
            self.runner,
        );
        let receipt = self.pack(&stage.0, &snapshot.files, &pending.0, snapshot.clone())?;
        let sha256 = safety::digest_with_cancel(&pending.0, self.cancel)?;
        step(self.clock, "Publish verified VPK", None, || {
            publish_copy(
                &pending.0,
                &output,
                &root.join("backups"),
                self.settings.keep_backups as usize,
                overwrite,
                self.cancel,
            )?;
            if safety::digest_with_cancel(&output, self.cancel)? != sha256 {
                return Err(CoreError::inner("packing the mod", "Published package hash changed."));
            }
            Ok(())
        })?;
        step(self.clock, "Clean package snapshot", None, || {
            let _guard = self.runner.completed_tree_guard()?;
            deadlock_vpk::remove_snapshot(&stage.0).map_err(vpk_error)
        })?;
        Ok(PublishedPackage {
            path: output,
            sha256,
            files: snapshot.files,
            packaging: receipt,
        })
    }

    pub(crate) fn pack(
        &self,
        stage: &Path,
        files: &Hashes,
        pending: &Path,
        snapshot: SnapshotReceipt,
    ) -> Result<PackagingReceipt> {
        let mut check = || {
            self.cancel
                .check()
                .map_err(|_| deadlock_vpk::Error::Cancelled)
        };
        let executable = match self.settings.vpk_backend.as_str() {
            "builtin" => {
                step(self.clock, "Write VPK payload", None, || {
                    deadlock_vpk::write_vpk(
                        stage,
                        &files.keys().cloned().collect::<Vec<_>>(),
                        pending,
                        Some(files),
                        2,
                        &mut check,
                    )
                    .map_err(vpk_error)
                })?;
                None
            }
            "valve" => {
                let tool = Path::new(&self.settings.vpk_tool);
                if !tool.is_file() {
                    return Err(invalid("Packaging backend is set to valve, but External VPK tool is not a vpk.exe file. Switch the top bar to Expert, open Settings → Advanced and set Packaging backend back to builtin, or choose vpk.exe as External VPK tool."));
                }
                let list = pending.with_extension("files.txt");
                let text = files
                    .keys()
                    .map(|r| format!("\"{}\"\n", r.replace('/', "\\")))
                    .collect::<String>();
                safety::atomic_write(&list, text.as_bytes())?;
                let command = CommandSpec::new(tool)
                    .arg("a")
                    .arg(pending)
                    .arg(format!("@{}", list.display()))
                    .current_dir(stage);
                let result = step(self.clock, "Run optional Valve VPK packer", None, || {
                    self.runner.run(&command)
                });
                if let Ok(_guard) = self.runner.completed_tree_guard() {
                    let _ = fs::remove_file(list);
                }
                result?;
                if !pending.is_file() {
                    return Err(invalid(
                        "The vpk.exe chosen as External VPK tool ran but made no mod file (its output is in Logs). Switch the top bar to Expert, open Settings → Advanced and set Packaging backend back to builtin, or choose a working vpk.exe.",
                    ));
                }
                Some(tool.to_path_buf())
            }
            other => {
                return Err(invalid(format!(
                    "Packaging backend is set to {other}, which the app does not know. Switch the top bar to Expert, open Settings → Advanced and set Packaging backend back to builtin."
                )))
            }
        };
        let archive = Vpk::open(pending).map_err(vpk_error)?;
        require_single_file(&archive)?;
        step(
            self.clock,
            "Verify packaged CRC and content hashes",
            None,
            || {
                archive
                    .verify_files(Some(files), &mut check)
                    .map_err(vpk_error)
            },
        )?;
        if archive.version == 2 {
            step(self.clock, "Verify VPK footer hashes", None, || {
                archive.verify_v2_hashes(&mut check).map_err(vpk_error)
            })?;
        }
        Ok(PackagingReceipt {
            backend: self.settings.vpk_backend.clone(),
            version: archive.version,
            single_file: true,
            file_count: files.len(),
            crc_verified: true,
            staged_sha256_verified: true,
            archive_md5_verified: archive.version == 2,
            executable,
            snapshot,
        })
    }

    /// Validation reads exactly the private copy that will be installed, and the
    /// original archive from the CURRENT game installation on every call.
    pub fn install(&self, project: &Project, source: &Path, overwrite: bool) -> Result<PathBuf> {
        project
            .validate_action()
            .map_err(|e| invalid(e.to_string()))?;
        if self.settings.deadlock.is_empty() {
            return Err(invalid(
                "Choose the Deadlock folder in Settings (Deadlock installation) before installing.",
            ));
        }
        let root = workspace::root(self.settings, project)?;
        let private = PrivateDirectory::new(&root, "install-package", self.runner);
        let snapshot = private.0.join("package_dir.vpk");
        step(
            self.clock,
            "Copy private installation snapshot",
            None,
            || safety::atomic_copy(source, &snapshot, self.cancel),
        )?;
        let mut permissions = fs::metadata(&snapshot)
            .map_err(|e| CoreError::io("Inspect installation copy", e))?
            .permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&snapshot, permissions)
            .map_err(|e| CoreError::io("Freeze installation copy", e))?;
        let game = Path::new(&self.settings.deadlock);
        let original = game.join("game/citadel/pak01_dir.vpk");
        if !original.is_file() {
            return Err(invalid(format!(
                "The Deadlock installation in Settings ({}) has no game\\citadel\\pak01_dir.vpk. Choose the Deadlock folder itself, the one that holds the game folder, then install again.",
                game.display()
            )));
        }
        let addon = game.join("game/citadel/addons");
        deadlock_vpk::check_unlinked_path(&addon, true).map_err(vpk_error)?;
        fs::create_dir_all(&addon).map_err(|e| CoreError::io("Create addons folder", e))?;
        let target = addon.join(format!("pak{:02}_dir.vpk", project.vpk_number));
        deadlock_vpk::check_unlinked_path(&target, true).map_err(vpk_error)?;
        let archive = Vpk::open(&snapshot).map_err(vpk_error)?;
        require_single_file(&archive)?;
        if project.customization.model_enabled()
            && !archive
                .entries
                .contains_key(&deadlock_core::text::casefold(&format!(
                    "{}_c",
                    project.source_model()
                )))
        {
            return Err(invalid(format!(
                "The chosen VPK does not hold this project's hero model. {}",
                crate::build::BUILD_AGAIN
            )));
        }
        let mut check = || {
            self.cancel
                .check()
                .map_err(|_| deadlock_vpk::Error::Cancelled)
        };
        step(
            self.clock,
            "Verify installation archive integrity",
            None,
            || {
                archive.verify_files(None, &mut check).map_err(vpk_error)?;
                if archive.version == 2 {
                    archive.verify_v2_hashes(&mut check).map_err(vpk_error)?;
                }
                Ok(())
            },
        )?;
        let sha = safety::digest_with_cancel(&snapshot, self.cancel)?;
        let originals = deadlock_components::unread::open_installed(&original)?;
        step(
            self.clock,
            "Validate current-game installation contracts",
            None,
            || {
                self.validator.validate_install(
                    project,
                    &archive,
                    &originals,
                    &sha,
                    self.cancel,
                    self.clock,
                )
            },
        )?;
        // The app's shared package keeps its number: a mod never replaces it.
        if crate::shared_package::holds_own_package(&target) {
            return Err(invalid(crate::shared_package::SHARED_NUMBER));
        }
        // So does the app's items file.
        if crate::items_package::holds_own_items(&target) {
            return Err(invalid(crate::items_package::ITEMS_NUMBER));
        }
        // And the app's map textures file.
        if crate::map_package::holds_own_map(&target) {
            return Err(invalid(crate::map_package::MAP_NUMBER));
        }
        // A taken slot stops the install before anything is written (the copy checks again for a race):
        // saved values would otherwise stand for an install that never happened.
        if !overwrite && target.exists() {
            return Err(slot_taken(&target));
        }
        // The hero tag values reach the app before addons is touched: a failure stops the install here.
        step(self.clock, "Save hero tag values", None, || {
            let identity = deadlock_components::vpk_contents::identity(archive.entries.values());
            crate::shared_package::before_copy(project, &identity, &self.validator.tag_values())
        })?;
        step(self.clock, "Atomically copy installed VPK", None, || {
            publish_copy(
                &snapshot,
                &target,
                &root.join("backups"),
                self.settings.keep_backups as usize,
                overwrite,
                self.cancel,
            )
        })?;
        if safety::digest_with_cancel(&target, self.cancel)? != sha {
            return Err(invalid("The mod file copied into the game's addons folder does not match the built mod (another program or the disk changed it during the copy). Close Deadlock and any mod manager, then install again."));
        }
        // Vpk retains a file-identity handle that denies writes and deletion on
        // Windows. Keep it through validation and the verified installation,
        // then release it before changing permissions/removing the snapshot.
        drop(archive);
        drop(originals);
        (self.log)("Installed to Deadlock addons");
        step(self.clock, "Clean installation snapshot", None, || {
            let _guard = self.runner.completed_tree_guard()?;
            deadlock_vpk::remove_snapshot(&private.0).map_err(vpk_error)
        })?;
        Ok(target)
    }
}

fn require_single_file(archive: &Vpk) -> Result<()> {
    if archive.entries.values().any(|e| e.archive != 0x7fff) {
        Err(invalid(format!(
            "The chosen VPK is split into several files, and the app installs only the single-file VPK it builds. {}",
            crate::build::BUILD_AGAIN
        )))
    } else {
        Ok(())
    }
}
/// The files the game's own copy of `relative` names (casefolded, compiled
/// names); none when the game has no such file. One that cannot be read is refused: the
/// names the mod may keep are not known then.
fn own_references(original: Option<&Vpk>, relative: &str) -> Result<BTreeSet<String>> {
    let Some((vpk, entry)) = original.and_then(|vpk| Some((vpk, vpk.entries.get(&deadlock_core::text::casefold(relative))?))) else { return Ok(BTreeSet::new()) };
    let raw = deadlock_components::unread::whole(vpk, || vpk.read(&entry.path).map_err(vpk_error))?;
    Ok(deadlock_vpk::resource_references(&raw)
        .unwrap_or_default()
        .into_iter()
        .map(|reference| deadlock_core::text::casefold(&if reference.ends_with("_c") { reference } else { format!("{reference}_c") }))
        .collect())
}
pub fn validate_dependencies(
    root: &Path,
    files: &Hashes,
    original: Option<&Vpk>,
    cancel: &CancellationToken,
) -> Result<()> {
    let keys = files
        .keys()
        .map(|path| deadlock_core::text::casefold(path))
        .collect::<BTreeSet<_>>();
    // Shared engine assets (game/core beside the game archive) are provided too.
    let engine = original.and_then(|vpk| deadlock_components::engine_archive(&vpk.path));
    for relative in files.keys() {
        cancel.check()?;
        let path = safety::inside(root, relative)?;
        let file = fs::File::open(&path).map_err(|e| CoreError::io("Read compiled resource", e))?;
        if file
            .metadata()
            .map_err(|e| CoreError::io("Inspect compiled resource", e))?
            .len()
            > deadlock_vpk::MAX_READ_BYTES
        {
            return Err(CoreError::inner("checking the compiled files", "Compiled resource exceeds bounded validation size."));
        }
        let mut raw = Vec::new();
        file.take(deadlock_vpk::MAX_READ_BYTES + 1)
            .read_to_end(&mut raw)
            .map_err(|e| CoreError::io("Read compiled resource", e))?;
        if raw.len() as u64 > deadlock_vpk::MAX_READ_BYTES {
            return Err(CoreError::inner("checking the compiled files", "Compiled resource grew beyond validation limit."));
        }
        // A menu graph in the mod is the game's own graph with one value
        // changed and keeps the game's list of files. A game graph may name a
        // clip the game does not ship: a name the game's own copy of the graph
        // has too is the game's loose end, not asked of the mod.
        let own = if deadlock_core::text::casefold(relative).ends_with(".vnmgraph_c") { own_references(original, relative)? } else { BTreeSet::new() };
        for reference in deadlock_vpk::resource_references(&raw).map_err(vpk_error)? {
            let path = if reference.ends_with("_c") {
                reference
            } else {
                format!("{reference}_c")
            };
            let key = deadlock_core::text::casefold(&path);
            if !keys.contains(&key) && !own.contains(&key) && !original.is_some_and(|vpk| deadlock_components::provided(vpk, engine.as_ref(), &key)) {
                return Err(invalid(format!(
                    "The mod needs {path}, which is neither in the mod nor in the game (a Deadlock update may have removed it). {}",
                    crate::build::BUILD_AGAIN
                )));
            }
        }
    }
    Ok(())
}

/// The slot's file is there and replacing it is not allowed (also given by the
/// app's before-copy check when the slot changed during a build).
pub fn slot_taken(target: &Path) -> CoreError {
    invalid(format!(
        "{} is already in {}, and replacing it is not allowed. On Build & install, click Choose free slot, or switch on Replace an existing installed VPK at the selected slot (under Replace existing output), then try again.",
        target.file_name().unwrap_or_default().to_string_lossy(),
        target.parent().unwrap_or(target).display()
    ))
}

/// An independently hashed copy is committed atomically. Without overwrite
/// authorization, persist_noclobber closes the check/rename race as well.
pub(crate) fn publish_copy(
    source: &Path,
    target: &Path,
    backups: &Path,
    keep_backups: usize,
    overwrite: bool,
    cancel: &CancellationToken,
) -> Result<()> {
    deadlock_vpk::check_unlinked_path(target, true).map_err(vpk_error)?;
    if target
        .file_name()
        .and_then(|v| v.to_str())
        .is_some_and(|v| v.eq_ignore_ascii_case("pak01_dir.vpk"))
    {
        return Err(invalid(
            "pak01_dir.vpk is the game's own archive. Choose a VPK slot from 02 to 99 on Build & install, then try again.",
        ));
    }
    let parent = target
        .parent()
        .ok_or_else(|| CoreError::inner("copying the mod", "Output needs a parent folder."))?;
    fs::create_dir_all(parent).map_err(|e| CoreError::io("Create output folder", e))?;
    let mut pending = tempfile::Builder::new()
        .prefix(".dmb-publish-")
        // Verbatim, so persist works past 260 characters (`safety::long_path`);
        // the copy is written and read through its handle, whose errors carry no path.
        .tempfile_in(safety::long_path(parent))
        .map_err(|e| CoreError::io("Create publication copy", safety::plain_error(e)))?;
    let mut input =
        fs::File::open(source).map_err(|e| CoreError::io("Open verified package", e))?;
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        cancel.check()?;
        let count = input
            .read(&mut buffer)
            .map_err(|e| CoreError::io("Read verified package", e))?;
        if count == 0 {
            break;
        }
        pending
            .as_file_mut()
            .write_all(&buffer[..count])
            .map_err(|e| CoreError::io("Write publication copy", e))?;
    }
    pending
        .as_file_mut()
        .flush()
        .and_then(|_| pending.as_file().sync_all())
        .map_err(|e| CoreError::io("Sync publication copy", e))?;
    let mut written = pending.as_file();
    written
        .seek(SeekFrom::Start(0))
        .map_err(|e| CoreError::io("Read publication copy", e))?;
    if safety::digest_reader(&mut written, cancel)?
        != safety::digest_with_cancel(source, cancel)?
    {
        return Err(invalid(
            "The copy of the mod does not match the built mod (another program or the disk changed it while it was written). Close Deadlock and any mod manager, then try again.",
        ));
    }
    cancel.check()?;
    deadlock_vpk::check_unlinked_path(target, true).map_err(vpk_error)?;
    if target.exists() {
        if !overwrite {
            return Err(slot_taken(target));
        }
        let name = target
            .file_name()
            .and_then(|v| v.to_str())
            .ok_or_else(|| CoreError::inner("copying the mod", "Unsupported output filename."))?;
        let backup = backups.join(format!("{name}.{}.bak", uuid::Uuid::new_v4().simple()));
        safety::atomic_copy(target, &backup, cancel)?;
    }
    cancel.check()?;
    if overwrite {
        pending
            .persist(safety::long_path(target))
            .map_err(|e| CoreError::io("Publish verified package", e.error))?;
    } else {
        pending
            .persist_noclobber(safety::long_path(target))
            .map_err(|e| CoreError::io("Publish new verified package", e.error))?;
    }
    // Older replaced copies beyond the retention setting are removed only
    // after the new package is in place.
    crate::storage::prune_backups(backups, keep_backups, &|_| {});
    Ok(())
}

#[cfg(test)]
mod cleanup_tests {
    use super::*;
    struct Cleanup(bool);
    impl ToolExecutor for Cleanup {
        fn run(&self, _: &CommandSpec) -> Result<deadlock_core::process::ProcessResult> {
            unreachable!()
        }
        fn completed_tree_guard(&self) -> Result<Box<dyn Send>> {
            if self.0 {
                Ok(Box::new(()))
            } else {
                Err(invalid("packer tree still owns input files"))
            }
        }
    }
    #[test]
    fn unproven_packer_cleanup_retains_private_inputs_and_archive_siblings() {
        for clean in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let runner = Cleanup(clean);
            let stage = PrivateDirectory::new(temp.path(), "stage", &runner);
            fs::create_dir_all(&stage.0).unwrap();
            fs::write(stage.0.join("model.vmdl_c"), b"packer input").unwrap();
            let path = stage.0.clone();
            let pending = PendingArchive(temp.path().join("pending_token_dir.vpk"), &runner);
            fs::write(&pending.0, b"output").unwrap();
            fs::write(temp.path().join("pending_token_000.vpk"), b"chunk").unwrap();
            let output = pending.0.clone();
            drop(pending);
            drop(stage);
            assert_eq!(path.exists(), !clean);
            assert_eq!(output.exists(), !clean);
            assert_eq!(temp.path().join("pending_token_000.vpk").exists(), !clean);
        }
    }
}

/// A menu graph in a mod may keep a name the game's own copy of the graph has.
#[cfg(test)]
mod graph_dependency_tests {
    use super::*;
    /// A compiled file with only a reference table naming `names`.
    fn naming(names: &[&str]) -> Vec<u8> {
        let table = deadlock_components::texture_recolor::reference_table(&names.iter().enumerate().map(|(n, x)| (n as u64 + 1, (*x).to_owned())).collect::<Vec<_>>());
        let mut out = vec![0u8; 16 + 12];
        out[4..6].copy_from_slice(&12u16.to_le_bytes());
        out[8..12].copy_from_slice(&8u32.to_le_bytes());
        out[12..16].copy_from_slice(&1u32.to_le_bytes());
        out.resize((out.len() + 15) & !15, 0);
        let start = out.len();
        out.extend_from_slice(&table);
        out[16..20].copy_from_slice(b"RERL");
        out[20..24].copy_from_slice(&((start - 20) as u32).to_le_bytes());
        out[24..28].copy_from_slice(&(table.len() as u32).to_le_bytes());
        let size = out.len() as u32;
        out[..4].copy_from_slice(&size.to_le_bytes());
        out
    }
    #[test]
    fn a_menu_graph_keeps_a_name_the_game_s_own_copy_has_and_nothing_else_does() {
        let temp = tempfile::tempdir().unwrap();
        let cancel = CancellationToken::new();
        let (graph, model, kept, gone) = ("animgraphs/hero/menu.vnmgraph_c", "models/x/x.vmdl_c", "models/x/clips/kept.vnmclip", "models/x/clips/gone.vnmclip");
        // The game: a graph and a model that both name a clip the game does not ship.
        let game_folder = temp.path().join("game");
        let write = |folder: &Path, name: &str, bytes: &[u8]| {
            let place = folder.join(name);
            fs::create_dir_all(place.parent().unwrap()).unwrap();
            fs::write(place, bytes).unwrap();
        };
        write(&game_folder, graph, &naming(&[kept, gone]));
        write(&game_folder, model, &naming(&[kept, gone]));
        write(&game_folder, &format!("{kept}_c"), b"clip");
        let archive = temp.path().join("pak02_dir.vpk");
        deadlock_vpk::write_vpk(&game_folder, &[graph.to_owned(), model.to_owned(), format!("{kept}_c")], &archive, None, 2, &mut || Ok(())).unwrap();
        let game = Vpk::open(&archive).unwrap();
        let check = |name: &str, bytes: &[u8]| {
            let root = temp.path().join(format!("mod-{}", uuid::Uuid::new_v4().simple()));
            write(&root, name, bytes);
            let files: Hashes = [(name.to_owned(), "a".to_owned())].into_iter().collect();
            validate_dependencies(&root, &files, Some(&game), &cancel)
        };
        // The game's own names: fine for the graph.
        check(graph, &naming(&[kept, gone])).unwrap();
        // A name the game's copy does not have is still asked of the mod.
        let message = check(graph, &naming(&[kept, "models/x/clips/new.vnmclip"])).unwrap_err().to_string();
        assert!(message.contains("models/x/clips/new.vnmclip_c") && message.contains("neither in the mod nor in the game"), "{message}");
        // Another kind of file gets no such allowance, and neither does a graph the game does not have.
        assert!(check(model, &naming(&[kept, gone])).is_err());
        assert!(check("animgraphs/hero/other.vnmgraph_c", &naming(&[kept, gone])).is_err());
    }
    /// The game's own copy of the graph is there and cannot be read: whether the name is the game's
    /// own is not known, so the reason is not that the game has no such file.
    #[test]
    fn a_menu_graph_whose_game_copy_cannot_be_read_is_not_a_mod_that_lacks_a_file() {
        let temp = tempfile::tempdir().unwrap();
        let (graph, gone) = ("animgraphs/hero/menu.vnmgraph_c", "models/x/clips/gone.vnmclip");
        let bytes = naming(&[gone]);
        for folder in ["game", "mod"] {
            let place = temp.path().join(folder).join(graph);
            fs::create_dir_all(place.parent().unwrap()).unwrap();
            fs::write(place, &bytes).unwrap();
        }
        let archive = temp.path().join("pak02_dir.vpk");
        deadlock_vpk::write_vpk(&temp.path().join("game"), &[graph.to_owned()], &archive, None, 2, &mut || Ok(())).unwrap();
        let check = || {
            let files: Hashes = [(graph.to_owned(), "a".to_owned())].into_iter().collect();
            validate_dependencies(&temp.path().join("mod"), &files, Some(&Vpk::open(&archive).unwrap()), &CancellationToken::new())
        };
        check().unwrap();
        let mut raw = fs::read(&archive).unwrap();
        let at = raw.windows(bytes.len()).position(|w| w == bytes).unwrap();
        raw[at + bytes.len() / 2] ^= 0xff;
        fs::write(&archive, raw).unwrap();
        let message = check().unwrap_err().to_string();
        assert!(message.contains(deadlock_components::unread::UNREAD) && !message.contains("neither in the mod nor in the game"), "{message}");
    }
}

/// Issue #7: tempfile's rename needs verbatim paths from 260 characters on.
#[cfg(all(test, windows))]
mod long_path_tests {
    use super::*;
    #[test]
    fn a_package_publishes_and_replaces_past_260_characters() {
        let temp = tempfile::tempdir().unwrap();
        let mut folder = temp.path().join("addons");
        while folder.as_os_str().len() < 280 {
            folder.push("long output folder");
        }
        let target = folder.join("pak22_dir.vpk");
        let source = temp.path().join("built.vpk");
        let backups = temp.path().join("backups");
        let cancel = CancellationToken::new();
        fs::write(&source, b"first").unwrap();
        publish_copy(&source, &target, &backups, 2, false, &cancel).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"first");
        fs::write(&source, b"second").unwrap();
        // Without overwrite it refuses; with it, the old copy is backed up.
        assert!(publish_copy(&source, &target, &backups, 2, false, &cancel).is_err());
        publish_copy(&source, &target, &backups, 2, true, &cancel).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"second");
        assert_eq!(fs::read_dir(&backups).unwrap().count(), 1);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }
}
