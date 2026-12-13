//! Filename-based addon slot discovery. Scanning never creates folders; it opens
//! a VPK only to tell whether the configured slot's addons file is this
//! project's own installed build: the same start as its output of that name, or
//! the content identity of an install this app recorded for this project.
use crate::app::{AppError, Application, Result};
use deadlock_core::CancellationToken;
use deadlock_project::Project;
use serde::Serialize;
use std::{collections::BTreeSet, fs, path::PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct VpkSlots {
    pub configured_slot: u32,
    /// Another VPK of that number is in the game's addons folder now.
    pub configured_slot_occupied: bool,
    /// The VPK of that number in the addons folder is this project's own
    /// installed build (same size and start as its output, or the content
    /// identity of an install of this project the app recorded), not another mod.
    #[serde(default)]
    pub configured_slot_own_install: bool,
    pub available_slot: Option<u32>,
    /// Slots used in the game's addons folder (scanned at every call).
    pub occupied_slots: Vec<u32>,
    /// Slots of this project's own earlier builds in its output folder; they
    /// are this project's files, not another mod's, so they do not count as
    /// occupied (Build asks before replacing an output).
    pub previous_outputs: Vec<u32>,
    pub scanned_folders: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VpkSlotChoice {
    pub slot: u32,
    pub filename: String,
    pub occupied_slots: Vec<u32>,
    pub previous_outputs: Vec<u32>,
    pub scanned_folders: Vec<String>,
}

// Preserve the legacy anchored filename grammar: pakN[N], optionally _dir or
// exactly three chunk digits, followed by .vpk (ASCII case insensitive).
fn filename_slot(name: &str) -> Option<u32> {
    let lower = name.to_ascii_lowercase();
    let stem = lower.strip_prefix("pak")?.strip_suffix(".vpk")?;
    let digits = if let Some((digits, suffix)) = stem.split_once('_') {
        if suffix != "dir" && !(suffix.len() == 3 && suffix.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
        digits
    } else {
        stem
    };
    if !(1..=2).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// Why a folder could not be searched for a free slot when its path is not Unicode.
const UNREADABLE_PATH: &str = "The path of the game's addons folder or of the project's output folder holds characters that are not valid Unicode. Choose a Deadlock installation and a Workspace folder in Settings whose paths use plain characters.";

/// Slot numbers of the VPK files in one folder (read fresh every time).
fn slots_in(folder: &PathBuf, cancel: &CancellationToken) -> Result<BTreeSet<u32>> {
    let mut slots = BTreeSet::new();
    let text = folder.to_str().ok_or_else(|| {
        AppError::validation("Could not look for a free VPK slot", UNREADABLE_PATH)
    })?;
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(slots),
        Err(error) => {
            return Err(AppError::io(
                &format!("Could not read {text} to find a free VPK slot"),
                error,
            ))
        }
    };
    for entry in entries {
        cancel.check()?;
        let entry = entry.map_err(|error| {
            AppError::io(&format!("Could not read {text} to find a free VPK slot"), error)
        })?;
        // Non-Unicode names cannot match this ASCII-only filename grammar.
        if let Some(slot) = entry.file_name().to_str().and_then(filename_slot) {
            slots.insert(slot);
        }
    }
    Ok(slots)
}

/// Whether two VPK files have the same size and the same first 64 KiB (the
/// header and the file tree, which holds a checksum of every file). Read only
/// when both exist; any read error means "not the same".
fn same_vpk(a: &std::path::Path, b: &std::path::Path) -> bool {
    use std::io::Read;
    let (Ok(ma), Ok(mb)) = (fs::metadata(a), fs::metadata(b)) else { return false };
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() {
        return false;
    }
    let start = |path: &std::path::Path| -> Option<Vec<u8>> {
        let mut bytes = Vec::with_capacity(65536);
        fs::File::open(path).ok()?.take(65536).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    };
    matches!((start(a), start(b)), (Some(x), Some(y)) if x == y)
}

/// The free slot a project takes: its own number when free, else the lowest
/// free one; a slot in `keep` only when no other is free.
fn free_slot(occupied: &BTreeSet<u32>, preferred: u32, keep: &BTreeSet<u32>) -> Option<u32> {
    // pak01 remains reserved by the native app; this helper never chooses it.
    let free = |slot: &u32| (2..=99).contains(slot) && !occupied.contains(slot);
    let first = |skip: &BTreeSet<u32>| std::iter::once(preferred).chain(2..=99).find(|slot| free(slot) && !skip.contains(slot));
    first(keep).or_else(|| first(&BTreeSet::new()))
}

/// Whether the VPK at `path` has one of the content identities in `installed`
/// (the installs this app recorded for the project). Opened only when there is
/// such a record; any read error means "no".
fn recorded_install(path: &std::path::Path, installed: &BTreeSet<String>) -> bool {
    !installed.is_empty() && path.is_file() && deadlock_pipeline::mod_update::identity_of(path).is_ok_and(|identity| installed.contains(&identity))
}

/// `folders` occupy slots (the game's addons); `output` is this project's own
/// output folder, reported separately. `keep`: free slots left to the app's
/// hero tags file while another is free (`TagsCheck::keep_free`). `installed`:
/// the content identities of the installs this app recorded for this project.
fn scan(folders: Vec<PathBuf>, output: Option<PathBuf>, preferred: u32, keep: &BTreeSet<u32>, installed: &BTreeSet<String>, cancel: &CancellationToken) -> Result<VpkSlots> {
    let mut occupied = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut scanned = Vec::new();
    let mut previous = BTreeSet::new();
    let output_folder = output.clone();
    let folders_scanned = folders.clone();
    if let Some(folder) = output {
        cancel.check()?;
        previous = slots_in(&folder, cancel)?;
        if let Some(text) = folder.to_str() {
            scanned.push(text.to_owned());
        }
        seen.insert(folder);
    }
    for folder in folders {
        cancel.check()?;
        if !seen.insert(folder.clone()) {
            continue;
        }
        let text = folder.to_str().ok_or_else(|| {
            AppError::validation("Could not look for a free VPK slot", UNREADABLE_PATH)
        })?;
        scanned.push(text.to_owned());
        occupied.extend(slots_in(&folder, cancel)?);
    }
    // This project's own installed build is not another mod: the addons copy
    // has the size and the start (header and file tree, with every file's
    // checksum) of the project's output of that number, or, after the project
    // was built again without installing, the content identity of an install
    // of this project that the app recorded. Never by slot number or project
    // alone: another mod's file in the slot stays another mod.
    let name = format!("pak{preferred:02}_dir.vpk");
    let own_install = occupied.contains(&preferred)
        && (output_folder.as_ref().is_some_and(|output| folders_scanned.iter().any(|addons| same_vpk(&addons.join(&name), &output.join(&name))))
            || folders_scanned.iter().any(|addons| recorded_install(&addons.join(&name), installed)));
    if own_install {
        occupied.remove(&preferred);
    }
    let available_slot = free_slot(&occupied, preferred, keep);
    Ok(VpkSlots {
        configured_slot: preferred,
        configured_slot_occupied: occupied.contains(&preferred),
        configured_slot_own_install: own_install,
        available_slot,
        occupied_slots: occupied.into_iter().collect(),
        previous_outputs: previous.into_iter().collect(),
        scanned_folders: scanned,
    })
}

impl Application {
    fn scan_vpk_slots(&self, project: &Project, keep: &BTreeSet<u32>, cancel: &CancellationToken) -> Result<VpkSlots> {
        project
            .validate_draft()
            .map_err(|e| AppError::validation("Could not look for a free VPK slot: a choice of the project is not valid", e))?;
        let settings = self.settings()?;
        if settings.deadlock.is_empty() {
            return Err(AppError::validation(
                "Choose the Deadlock folder in Settings (Deadlock installation) to find a free VPK slot",
                "Settings → Deadlock installation is empty.",
            ));
        }
        let folders = vec![PathBuf::from(&settings.deadlock).join("game/citadel/addons")];
        let output = (!settings.workspace.is_empty()).then(|| {
            PathBuf::from(&settings.workspace)
                .join(&project.id)
                .join("output")
        });
        let installed = self.installed_identities(&project.id);
        scan(folders, output, project.vpk_number, keep, &installed, cancel)
    }

    /// Whether a build or install may replace the file in the project's slot:
    /// with Replace an existing installed VPK ticked, or when the slot holds
    /// this project's own installed build as read again now, under the
    /// operation, never from the page's earlier read (another program may have
    /// put another mod's file there since). In the second case the file's
    /// content identity is kept, and the install checks it again right before
    /// its copy ([`check_seen_slot`]): a build compiles for minutes, and a file
    /// put in the slot meanwhile is not replaced without the Replace choice.
    /// A file whose identity cannot be read is not counted as the project's own.
    pub(crate) fn replaces_install(&self, project: &Project, ticked: bool, cancel: &CancellationToken) -> bool {
        SEEN_SLOT.with(|seen| *seen.borrow_mut() = None);
        if ticked {
            return true;
        }
        if !self.scan_vpk_slots(project, &BTreeSet::new(), cancel).is_ok_and(|slots| slots.configured_slot_own_install) {
            return false;
        }
        let Ok(settings) = self.settings() else { return false };
        let path = PathBuf::from(&settings.deadlock)
            .join("game/citadel/addons")
            .join(format!("pak{:02}_dir.vpk", project.vpk_number));
        match deadlock_pipeline::mod_update::identity_of(&path) {
            Ok(identity) => {
                SEEN_SLOT.with(|seen| *seen.borrow_mut() = Some(SeenSlot { path, identity }));
                true
            }
            Err(_) => false,
        }
    }
}

/// The project's own installed build that [`Application::replaces_install`]
/// found in the slot without the Replace choice: the file and its content identity.
struct SeenSlot {
    path: PathBuf,
    identity: String,
}
thread_local! {
    /// Set by `replaces_install`, taken by the first [`check_seen_slot`] and
    /// cleared when the operation ends ([`SeenSlotScope`]); the install's hook
    /// runs on the operation's own thread.
    static SEEN_SLOT: std::cell::RefCell<Option<SeenSlot>> = const { std::cell::RefCell::new(None) };
}
/// Clears what `replaces_install` saw when an operation starts and ends, so
/// no later operation checks a slot read by an earlier one.
pub(crate) struct SeenSlotScope(());
impl SeenSlotScope {
    pub(crate) fn new() -> Self {
        SEEN_SLOT.with(|seen| *seen.borrow_mut() = None);
        Self(())
    }
}
impl Drop for SeenSlotScope {
    fn drop(&mut self) {
        SEEN_SLOT.with(|seen| *seen.borrow_mut() = None);
    }
}
/// Right before an install's copy (the before-copy hook): when the slot was
/// let be replaced only because it held this project's own installed build,
/// the file there must still be that build. A file gone from the slot is
/// fine (nothing is replaced); another file, or one whose identity cannot be
/// read, stops the install with the slot-taken message before anything is
/// written. Checked once per operation (the first install takes it).
pub(crate) fn check_seen_slot() -> deadlock_core::Result<()> {
    let Some(seen) = SEEN_SLOT.with(|seen| seen.borrow_mut().take()) else { return Ok(()) };
    if !seen.path.exists() {
        return Ok(());
    }
    match deadlock_pipeline::mod_update::identity_of(&seen.path) {
        Ok(identity) if identity == seen.identity => Ok(()),
        _ => Err(deadlock_pipeline::package::slot_taken(&seen.path)),
    }
}

impl Application {

    /// Snapshot availability only. Existing build/install overwrite gates remain
    /// authoritative if another process creates a file after this scan.
    /// A quick read of two folders, without the one-at-a-time operation lock:
    /// it runs whenever the window regains focus (for example when a dialog
    /// closes as Build starts) and must never block another operation.
    pub fn get_vpk_slots(&self, project: Project) -> Result<VpkSlots> {
        self.scan_vpk_slots(&project, &BTreeSet::new(), &CancellationToken::new())
    }

    /// Explicit selection only: builds and rebuilds retain their saved number.
    /// A number that would leave no free number in front of a mod built by an
    /// earlier version of the app with tag words is skipped while another is
    /// free (the app's hero tags file must come before that mod). A check that
    /// cannot read something skips nothing.
    pub fn choose_free_vpk_slot(&self, project: Project) -> Result<VpkSlotChoice> {
        let (choice, _) = self.operation("Find free VPK slot", |clock, cancel| {
            let keep: BTreeSet<u32> = self
                .settings()
                .map(|settings| crate::shared_tags::check(&self.state_directory, &settings, self.old_mods()).keep_free.into_iter().map(u32::from).collect())
                .unwrap_or_default();
            let slots = self.step(clock, "Scan addon and project output filenames", || self.scan_vpk_slots(&project, &keep, cancel))?;
            self.step(clock, "Choose free addon VPK slot", || {
                cancel.check()?;
                let slot = slots.available_slot.ok_or_else(|| AppError::validation(
                    "Every VPK slot from pak02 to pak99 is taken",
                    "The game's addons folder and this project's output folder use every number from 02 to 99 (pak01 is the game's own). Remove a mod you no longer use from the addons folder, or type a VPK slot and switch on Replace an existing installed VPK at the selected slot."))?;
                Ok(VpkSlotChoice { slot, filename: format!("pak{slot:02}_dir.vpk"),
                    occupied_slots: slots.occupied_slots, previous_outputs: slots.previous_outputs, scanned_folders: slots.scanned_folders })
            })
        })?;
        Ok(choice)
    }
}

#[cfg(feature = "desktop")]
pub mod commands {
    use super::*;
    use std::sync::Arc;
    type State<'a> = tauri::State<'a, Arc<Application>>;
    #[tauri::command]
    pub async fn get_vpk_slots(state: State<'_>, project: Project) -> Result<VpkSlots> {
        let app = state.inner().clone();
        tauri::async_runtime::spawn_blocking(move || app.get_vpk_slots(project))
            .await
            .map_err(|e| AppError::new("internal", "Looking for a free VPK slot stopped unexpectedly", e))?
    }
    #[tauri::command]
    pub async fn choose_free_vpk_slot(state: State<'_>, project: Project) -> Result<VpkSlotChoice> {
        let app = state.inner().clone();
        tauri::async_runtime::spawn_blocking(move || app.choose_free_vpk_slot(project))
            .await
            .map_err(|e| AppError::new("internal", "Looking for a free VPK slot stopped unexpectedly", e))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_slot_is_taken_only_when_no_other_is_free() {
        let occupied: BTreeSet<u32> = (3..=99).filter(|n| *n != 40).collect();
        assert_eq!(free_slot(&occupied, 2, &BTreeSet::from([2])), Some(40), "its own number is skipped while another is free");
        assert_eq!(free_slot(&occupied, 2, &BTreeSet::new()), Some(2));
        let full: BTreeSet<u32> = (3..=99).collect();
        assert_eq!(free_slot(&full, 50, &BTreeSet::from([2])), Some(2), "the kept slot when it is the only free one");
        assert_eq!(free_slot(&full.iter().copied().chain([2]).collect(), 50, &BTreeSet::new()), None);
        assert_eq!(free_slot(&BTreeSet::new(), 1, &BTreeSet::new()), Some(2), "pak01 is never chosen");
    }

    /// The slot holds the project's own installed build when the addons copy is the
    /// project's output of that number: the slot then counts as free (an install
    /// replaces it without the Replace choice); another mod's file there does not.
    #[test]
    fn the_projects_own_installed_build_is_told_from_another_mod() {
        let temp = tempfile::tempdir().unwrap();
        let (addons, output) = (temp.path().join("addons"), temp.path().join("output"));
        fs::create_dir_all(&addons).unwrap();
        fs::create_dir_all(&output).unwrap();
        let build = b"VPK of this project's build".to_vec();
        fs::write(output.join("pak09_dir.vpk"), &build).unwrap();
        let read = || scan(vec![addons.clone()], Some(output.clone()), 9, &BTreeSet::new(), &BTreeSet::new(), &CancellationToken::new()).unwrap();
        let free = read();
        assert!(!free.configured_slot_own_install && !free.configured_slot_occupied);
        fs::write(addons.join("pak09_dir.vpk"), &build).unwrap();
        let own = read();
        assert!(own.configured_slot_own_install, "{:?}", own.occupied_slots);
        assert!(!own.configured_slot_occupied);
        assert_eq!(own.available_slot, Some(9));
        // Another mod's file of the same size in the slot.
        fs::write(addons.join("pak09_dir.vpk"), b"VPK of another mod's build!").unwrap();
        let other = read();
        assert!(!other.configured_slot_own_install);
        assert!(other.configured_slot_occupied);
        assert_ne!(other.available_slot, Some(9));
    }

    /// A VPK at `target` holding one file with `text` (replacing what is there).
    fn vpk(target: &std::path::Path, text: &[u8]) {
        let stage = tempfile::tempdir().unwrap();
        fs::create_dir_all(stage.path().join("scripts")).unwrap();
        fs::write(stage.path().join("scripts/sample.txt"), text).unwrap();
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        let _ = fs::remove_file(target);
        deadlock_vpk::write_vpk(stage.path(), &["scripts/sample.txt".to_owned()], target, None, 2, &mut || Ok(())).unwrap();
    }

    /// Built with Install, then built again without it: the slot still holds this
    /// project's own installed build, because its content identity is the one the
    /// app recorded for this project's install, though the output now differs (an
    /// install replaces it without the Replace choice). Another mod's VPK or a file
    /// that is not a VPK later placed in that slot is not its own while the record
    /// is still there, and neither is the slot for a copy of the project under a
    /// new id (Save as).
    #[test]
    fn a_recorded_install_of_this_project_stays_its_own_after_a_build_without_install() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = app.settings().unwrap();
        settings.deadlock = temp.path().join("game install").to_str().unwrap().into();
        settings.workspace = temp.path().join("work").to_str().unwrap().into();
        app.save_settings(&settings).unwrap();
        let mut project = Project::default();
        project.vpk_number = 9;
        let addons = PathBuf::from(&settings.deadlock).join("game/citadel/addons");
        let output = PathBuf::from(&settings.workspace).join(&project.id).join("output");
        let (installed, built) = (addons.join("pak09_dir.vpk"), output.join("pak09_dir.vpk"));
        // Built with Install: the output and the installed copy are the same file.
        vpk(&built, b"first build");
        fs::create_dir_all(&addons).unwrap();
        fs::copy(&built, &installed).unwrap();
        app.record_install(&project, &installed);
        // Built again without Install: the output differs from the installed copy.
        vpk(&built, b"later build");
        assert_ne!(fs::read(&built).unwrap(), fs::read(&installed).unwrap());
        let own = app.get_vpk_slots(project.clone()).unwrap();
        assert!(own.configured_slot_own_install && !own.configured_slot_occupied, "{own:?}");
        assert!(app.replaces_install(&project, false, &CancellationToken::new()));
        assert_eq!(own.available_slot, Some(9));
        // A copy of the project under a new id, with the same number: not its install.
        let mut copy = project.clone();
        copy.id = Project::default().id;
        assert_ne!(copy.id, project.id);
        let other_project = app.get_vpk_slots(copy).unwrap();
        assert!(!other_project.configured_slot_own_install && other_project.configured_slot_occupied, "{other_project:?}");
        assert_ne!(other_project.available_slot, Some(9));
        // Another mod took the number: the record is still there, the file is not ours.
        vpk(&installed, b"another mod");
        let taken = app.get_vpk_slots(project.clone()).unwrap();
        assert!(!taken.configured_slot_own_install && taken.configured_slot_occupied, "{taken:?}");
        assert_ne!(taken.available_slot, Some(9));
        // A build or install decides again when it runs: another mod's file now in the
        // slot is replaced only with the Replace choice ticked.
        let cancel = CancellationToken::new();
        assert!(!app.replaces_install(&project, false, &cancel));
        assert!(app.replaces_install(&project, true, &cancel));
        // A file that is not a VPK in the slot: not ours either.
        fs::write(&installed, b"not an archive").unwrap();
        let unreadable = app.get_vpk_slots(project).unwrap();
        assert!(!unreadable.configured_slot_own_install && unreadable.configured_slot_occupied, "{unreadable:?}");
    }

    /// The slot held this project's own installed build when the build started,
    /// so it may be replaced without the Replace choice; another mod's VPK put
    /// there while the build ran is not: the install stops right before its copy
    /// with the slot-taken message, the other mod's file and the hero tag record
    /// untouched. An unchanged slot, an emptied one and a ticked Replace go on.
    #[test]
    fn a_mod_put_in_the_slot_during_a_build_is_not_replaced_without_the_replace_choice() {
        use deadlock_pipeline::shared_package::{before_copy, with_before_copy, HeroValues};
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = app.settings().unwrap();
        settings.deadlock = temp.path().join("game install").to_str().unwrap().into();
        settings.workspace = temp.path().join("work").to_str().unwrap().into();
        app.save_settings(&settings).unwrap();
        let mut project = Project::default();
        project.vpk_number = 9;
        let installed = PathBuf::from(&settings.deadlock).join("game/citadel/addons/pak09_dir.vpk");
        vpk(&installed, b"this project's build");
        app.record_install(&project, &installed);
        let values = temp.path().join("values.json");
        let heroes = [HeroValues {
            model: "models/heroes/sample/sample.vmdl".into(),
            keys: Default::default(),
            rows: vec![deadlock_project::hero_tags::HeroTagRow { slot: 1, enabled: true, text: "Sample".into() }],
            classes: vec![],
            colors: None,
            name_area: None,
        }];
        let copy = || with_before_copy(crate::workflows::before_copy_hook(values.clone()), || before_copy(&project, "identity", &heroes));
        let cancel = CancellationToken::new();
        // The slot changed between the read and the copy: refused, nothing written.
        {
            let _scope = SeenSlotScope::new();
            assert!(app.replaces_install(&project, false, &cancel));
            vpk(&installed, b"another mod");
            let other = fs::read(&installed).unwrap();
            let error = copy().unwrap_err().to_string();
            assert!(error.contains("pak09_dir.vpk is already in") && error.contains("replacing it is not allowed"), "{error}");
            assert_eq!(fs::read(&installed).unwrap(), other, "the other mod's file is untouched");
            assert!(!values.exists(), "no hero tag values for an install that did not happen");
        }
        // The slot still holds the project's own build at the copy: the install goes on.
        vpk(&installed, b"this project's build");
        {
            let _scope = SeenSlotScope::new();
            assert!(app.replaces_install(&project, false, &cancel));
            copy().unwrap();
            assert!(values.exists(), "the hero tag values are kept before the copy");
        }
        // Emptied meanwhile: nothing is replaced, the install goes on.
        {
            let _scope = SeenSlotScope::new();
            assert!(app.replaces_install(&project, false, &cancel));
            fs::remove_file(&installed).unwrap();
            copy().unwrap();
        }
        // With Replace ticked another mod's file is replaced as before.
        vpk(&installed, b"another mod");
        {
            let _scope = SeenSlotScope::new();
            assert!(app.replaces_install(&project, true, &cancel));
            copy().unwrap();
        }
        // Without it, another mod's file is not the project's own from the start.
        let _scope = SeenSlotScope::new();
        assert!(!app.replaces_install(&project, false, &cancel));
    }
}
