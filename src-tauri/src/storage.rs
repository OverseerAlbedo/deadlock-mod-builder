//! Settings → Storage: disk use per project, Clear actions and retention. The
//! app remembers which saved project files use which workspace so that data a
//! saved project still references is never removed.
use crate::app::{AppError, Application, Result};
use deadlock_pipeline::storage::{self, ClearRequest, ClearResult, KnownProject, StorageReport};
use deadlock_project::{Project, Settings};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageClear {
    pub result: ClearResult,
    /// Measured again after the removal; absent when a cancel stopped it or
    /// the measure failed (the page measures again on its own then), so what
    /// was removed is still reported.
    pub report: Option<StorageReport>,
}

/// Saved project files by project ID.
type Registry = BTreeMap<String, BTreeSet<String>>;

const MAX_PROJECT_BYTES: u64 = 16 * 1024 * 1024;

fn project_id(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_PROJECT_BYTES {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    let id = value.get("id")?.as_str()?;
    (storage::is_project_id(id) && value.get("schema").is_some()).then(|| id.to_owned())
}
fn inside(path: &Path, folder: &Path) -> bool {
    let normalize = |p: &Path| {
        let text = p.to_string_lossy().replace('\\', "/");
        if cfg!(windows) {
            text.to_lowercase()
        } else {
            text
        }
    };
    let (path, folder) = (normalize(path), normalize(folder));
    path.starts_with(&format!("{}/", folder.trim_end_matches('/')))
}

impl Application {
    fn registry_path(&self) -> PathBuf {
        self.state_directory.join("known-projects.json")
    }
    fn registry(&self) -> Registry {
        fs::read(self.registry_path())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
    /// Record that `path` is a saved file of `project`. A failure here only
    /// costs the Storage page some knowledge, so it is logged, not raised.
    pub(crate) fn remember_project(&self, path: &Path, project: &Project) {
        let Ok(path) = deadlock_project::asset_paths::resolve(path) else {
            return;
        };
        let mut registry = self.registry();
        let entry = registry.entry(project.id.clone()).or_default();
        if !entry.insert(path.to_string_lossy().into_owned()) {
            return;
        }
        if let Err(error) = deadlock_core::safety::write_json(&self.registry_path(), &registry) {
            let _ = self.append_log(
                "warning",
                &format!("The list of saved projects could not be updated: {error}"),
            );
        }
    }
    /// Saved project files outside the workspace that still carry their ID.
    pub(crate) fn known_projects(&self, settings: &Settings, open: Option<&Project>) -> BTreeMap<String, KnownProject> {
        let workspace = PathBuf::from(&settings.workspace);
        let mut candidates = self.registry();
        if !settings.last_project.is_empty() {
            if let Some(id) = project_id(Path::new(&settings.last_project)) {
                candidates
                    .entry(id)
                    .or_default()
                    .insert(settings.last_project.clone());
            }
        }
        let mut known: BTreeMap<String, KnownProject> = BTreeMap::new();
        for (id, files) in candidates {
            for file in files {
                let path = PathBuf::from(&file);
                if (settings.workspace.is_empty() || !inside(&path, &workspace))
                    && project_id(&path).as_deref() == Some(id.as_str())
                {
                    known.entry(id.clone()).or_default().files.push(path);
                }
            }
        }
        if let Some(project) = open {
            known.entry(project.id.clone()).or_default().open = Some(project.clone());
        }
        known
    }
    pub fn storage_report(&self, open: Option<Project>) -> Result<StorageReport> {
        self.operation("Measure stored data", |clock, cancel| {
            let settings = self.settings()?;
            self.step(clock, "Measure workspace and compiler folders", || {
                let known = self.known_projects(&settings, open.as_ref());
                storage::report(&settings, &known, cancel).map_err(AppError::from)
            })
        })
        .map(|(report, _)| report)
    }
    pub fn storage_clear(&self, request: ClearRequest, open: Option<Project>) -> Result<StorageClear> {
        self.operation("Clear stored data", |clock, cancel| {
            let settings = self.settings()?;
            let known = self.known_projects(&settings, open.as_ref());
            let result = self.step(clock, "Remove selected data", || {
                storage::clear(&settings, &known, &request, cancel).map_err(AppError::from)
            })?;
            self.append_log(
                "info",
                &format!(
                    "Removed {} item(s), {:.1} MB",
                    result.removed.len(),
                    result.removed_bytes as f64 / 1_048_576.0
                ),
            )?;
            if !request.projects.is_empty() {
                self.append_log(
                    "info",
                    &format!(
                        "Removed {} of {} project(s); {} not removed{}",
                        result.projects_removed.len(),
                        request.projects.iter().collect::<BTreeSet<_>>().len(),
                        result.projects_kept.len(),
                        if result.cancelled { "; stopped by the cancel" } else { "" }
                    ),
                )?;
            }
            for skipped in &result.skipped {
                self.append_log("warning", &format!("Not removed: {skipped}"))?;
            }
            if result.cancelled {
                return Ok(StorageClear { result, report: None });
            }
            let report = self.step(clock, "Measure workspace and compiler folders", || {
                storage::report(&settings, &known, cancel).map_err(AppError::from)
            });
            let report = match report {
                Ok(report) => Some(report),
                Err(error) => {
                    self.append_log("warning", &format!("Could not measure again after the removal: {error}"))?;
                    None
                }
            };
            Ok(StorageClear { result, report })
        })
        .map(|(value, _)| value)
    }
    /// Look for saved project files in a folder the user chooses, so projects
    /// saved before this list existed are recognised.
    pub fn storage_find_projects(&self, folder: &Path) -> Result<usize> {
        self.operation("Find saved projects", |clock, cancel| {
            self.step(clock, "Search the folder for project files", || {
                let mut found = 0;
                let mut pending = vec![(folder.to_path_buf(), 0usize)];
                let mut visited = 0usize;
                while let Some((current, depth)) = pending.pop() {
                    cancel.check()?;
                    let Ok(entries) = fs::read_dir(&current) else { continue };
                    for entry in entries.flatten() {
                        visited += 1;
                        if visited > 200_000 {
                            return Ok(found);
                        }
                        let Ok(kind) = entry.file_type() else { continue };
                        let path = entry.path();
                        if kind.is_dir() && depth < 6 {
                            pending.push((path, depth + 1));
                        } else if kind.is_file()
                            && path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .is_some_and(|n| n.to_ascii_lowercase().ends_with(".json"))
                        {
                            if let Some(id) = project_id(&path) {
                                let mut project = Project::default();
                                project.id = id;
                                self.remember_project(&path, &project);
                                found += 1;
                            }
                        }
                    }
                }
                Ok(found)
            })
        })
        .map(|(count, _)| count)
    }
    /// The names of the other projects the app knows that link the project file `file` (a gun
    /// project, an alternate form). `project_file`: the project that asks, which does not count.
    pub fn project_linked_by(&self, file: &Path, project_file: &Path) -> Result<Vec<String>> {
        let settings = self.settings()?;
        let uses = storage::project_uses(&settings, &self.known_projects(&settings, None));
        Ok(storage::projects_naming(&uses, file, project_file))
    }
    /// Retention after Inspect, Convert or Accept. Call after releasing the
    /// workspace lease; a held lock leaves everything in place.
    pub(crate) fn prune_preparation(&self, settings: &Settings, current: &[&Project], keep: Option<&Path>) {
        let Some(first) = current.first() else { return };
        let mut known = self.known_projects(settings, None);
        // Another project may use files in this project's folder (a copy reads its report).
        let named = storage::named_paths(&storage::project_uses(settings, &known));
        let files = known.remove(&first.id).map(|k| k.files).unwrap_or_default();
        let log = |message: &str| {
            let _ = self.append_log("info", message);
        };
        storage::prune_preparation(settings, current, &files, &named, keep, &log);
    }
}

#[cfg(feature = "desktop")]
pub mod commands {
    use super::*;
    use std::sync::Arc;
    type State<'a> = tauri::State<'a, Arc<Application>>;
    async fn background<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
        tauri::async_runtime::spawn_blocking(work)
            .await
            .map_err(|e| AppError::new("internal", "The storage worker stopped", e))?
    }
    #[tauri::command]
    pub async fn storage_report(state: State<'_>, project: Option<Project>) -> Result<StorageReport> {
        let app = state.inner().clone();
        background(move || app.storage_report(project)).await
    }
    #[tauri::command]
    pub async fn storage_clear(
        state: State<'_>,
        request: ClearRequest,
        project: Option<Project>,
    ) -> Result<StorageClear> {
        let app = state.inner().clone();
        background(move || app.storage_clear(request, project)).await
    }
    #[tauri::command]
    pub async fn project_linked_by(state: State<'_>, file: PathBuf, project_file: PathBuf) -> Result<Vec<String>> {
        let app = state.inner().clone();
        background(move || app.project_linked_by(&file, &project_file)).await
    }
    #[tauri::command]
    pub async fn storage_find_projects(state: State<'_>, folder: PathBuf) -> Result<usize> {
        let app = state.inner().clone();
        background(move || app.storage_find_projects(&folder)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn text(path: &Path) -> String {
        path.to_string_lossy().into_owned()
    }
    /// A prepared result folder with its report and model.
    fn result(folder: &Path) -> String {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("report.json"), b"{}").unwrap();
        fs::write(folder.join("model.dmx"), b"dmx").unwrap();
        // Folder times follow creation order (newest first decides what stays).
        std::thread::sleep(Duration::from_millis(30));
        text(&folder.join("report.json"))
    }
    fn settings(workspace: &Path, keep_previous: bool) -> Settings {
        Settings { workspace: text(workspace), keep_previous_preparation: keep_previous, ..Default::default() }
    }
    fn first_project(workspace: &Path) -> (Project, PathBuf) {
        let mut project = Project::default();
        project.name = "Sample".into();
        let run = workspace.join(&project.id).join("humanoid_preparation").join("run");
        project.preparation_report = result(&run.join("prepared-1"));
        project.dmx = text(&run.join("prepared-1").join("model.dmx"));
        (project, run)
    }

    /// Save as… copies read the first project's report once, at their own first preparation
    /// (`copied_report`). The first project's clean-up keeps it, also after the first project
    /// was prepared again and no longer names it.
    #[test]
    fn the_clean_up_keeps_the_report_a_save_as_copy_still_reads() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().join("state")).unwrap();
        let workspace = folder.path().join("workspace");
        let (first, run) = first_project(&workspace);
        let first_path = folder.path().join("first.dmb.json");
        let first = app.save_project(&first_path, first).unwrap().project;
        let copy = app.save_project_as(&folder.path().join("copy.dmb.json"), first.clone(), Some(&first_path)).unwrap();
        assert_eq!(copy.document.project.copied_report, first.preparation_report);
        // The first project is prepared again in the same run and saved: it names prepared-2 only.
        let mut again = first.clone();
        again.preparation_report = result(&run.join("prepared-2"));
        again.dmx = text(&run.join("prepared-2").join("model.dmx"));
        let again = app.save_project(&first_path, again).unwrap().project;
        app.prune_preparation(&settings(&workspace, true), &[&again], Some(&run));
        assert!(Path::new(&first.preparation_report).is_file(), "the copy's report was removed");
        assert!(Path::new(&again.preparation_report).is_file());
    }

    /// A copy made earlier (by Save as or by Make a copy for another hero) is protected the same
    /// way: it is the saved file that names the report, whichever version wrote it, and also when
    /// the whole run it names is otherwise unused.
    #[test]
    fn the_clean_up_keeps_a_whole_run_an_earlier_copy_names() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().join("state")).unwrap();
        let workspace = folder.path().join("workspace");
        let (first, old_run) = first_project(&workspace);
        let first_path = folder.path().join("first.dmb.json");
        let first = app.save_project(&first_path, first).unwrap().project;
        // A copy file as it was written before: another id, only `copied_report` into the first's folder.
        let mut earlier = Project::default();
        earlier.name = "Sample copy".into();
        earlier.copied_report = first.preparation_report.clone();
        app.save_project(&folder.path().join("earlier-copy.dmb.json"), earlier).unwrap();
        // Two newer runs; the first project now uses the newest.
        let root = workspace.join(&first.id).join("humanoid_preparation");
        result(&root.join("middle").join("prepared-1"));
        let newest = root.join("newest");
        let mut again = first.clone();
        again.preparation_report = result(&newest.join("prepared-1"));
        again.dmx = text(&newest.join("prepared-1").join("model.dmx"));
        let again = app.save_project(&first_path, again).unwrap().project;
        app.prune_preparation(&settings(&workspace, false), &[&again], Some(&newest));
        assert!(old_run.is_dir(), "the run the earlier copy reads was removed");
        // What no project names is still removed, as before.
        assert!(!root.join("middle").exists());
        assert!(newest.is_dir());
    }

    /// A project given another hero reads the report before at its first preparation: the clean-up
    /// after the first check for the new hero keeps it, whether the project was saved since or not.
    #[test]
    fn the_clean_up_keeps_the_report_before_another_hero() {
        for saved in [false, true] {
            let folder = tempfile::tempdir().unwrap();
            let app = Application::new(folder.path().join("state")).unwrap();
            let workspace = folder.path().join("workspace");
            let (mut project, old_run) = first_project(&workspace);
            project.original_model = "models/heroes/first/first.vmdl".into();
            let report = project.preparation_report.clone();
            deadlock_preparation::service::change_hero(&mut project, "Second".into(), "models/heroes/second/second.vmdl".into());
            assert_eq!(project.copied_report, report);
            if saved { project = app.save_project(&folder.path().join("first.dmb.json"), project).unwrap().project; }
            let root = workspace.join(&project.id).join("humanoid_preparation");
            result(&root.join("middle").join("prepared-1"));
            let newest = root.join("newest");
            fs::create_dir_all(&newest).unwrap();
            app.prune_preparation(&settings(&workspace, false), &[&project], Some(&newest));
            assert!(old_run.is_dir() && Path::new(&report).is_file(), "saved: {saved}");
            assert!(!root.join("middle").exists());
        }
    }

    /// After another hero was chosen, a material whose image is the same goes on naming the file in
    /// the earlier hero's preparation. No clean-up removes that file while a project names it:
    /// after the first check for the new hero, after its preparation, after later ones, after a
    /// build, and Settings → Storage → Clear with the project open or closed.
    #[test]
    fn the_clean_up_keeps_an_image_that_a_material_names_in_an_earlier_preparation() {
        const MATERIAL: &str = "models/heroes/second/materials/prepared/skin_0123abcd.vmat";
        for saved in [false, true] {
            let folder = tempfile::tempdir().unwrap();
            let app = Application::new(folder.path().join("state")).unwrap();
            let workspace = folder.path().join("workspace");
            let settings = settings(&workspace, false);
            app.save_settings(&settings).unwrap();
            let file = folder.path().join("first.dmb.json");
            let (mut project, old_run) = first_project(&workspace);
            let image = old_run.join("prepared-1").join("textures").join("skin_color_0123.png");
            fs::create_dir_all(image.parent().unwrap()).unwrap();
            fs::write(&image, b"png").unwrap();
            project.original_model = "models/heroes/first/first.vmdl".into();
            let named = |project: &Project| project.materials[MATERIAL].textures.as_ref().unwrap()["color"].clone();
            let material = serde_json::json!({"mode": "generate", "textures": {"color": text(&image)}});
            project.materials.insert(MATERIAL.into(), serde_json::from_value(material).unwrap());
            deadlock_preparation::service::change_hero(&mut project, "Second".into(), "models/heroes/second/second.vmdl".into());
            let root = workspace.join(&project.id).join("humanoid_preparation");
            let keep = |project: Project| if saved { app.save_project(&file, project).unwrap().project } else { project };
            project = keep(project);
            // The first check for the new hero, its preparation, and a later one in a folder of its own.
            for run in ["second", "third"] {
                result(&root.join(format!("unused-{run}")).join("prepared-1"));
                let run = root.join(run);
                fs::create_dir_all(&run).unwrap();
                app.prune_preparation(&settings, &[&project], Some(&run));
                assert!(image.is_file(), "saved: {saved}, checked: {run:?}");
                project.preparation_report = result(&run.join("prepared-1"));
                project.dmx = text(&run.join("prepared-1").join("model.dmx"));
                project.copied_report.clear();
                app.prune_preparation(&settings, &[&project], Some(&run));
                project = keep(project);
                assert!(image.is_file() && Path::new(&named(&project)).is_file(), "saved: {saved}, prepared: {run:?}");
            }
            assert!(!root.join("unused-second").exists() && !root.join("unused-third").exists());
            // The saved file named the second one until it was saved with the third.
            assert_eq!(root.join("second").exists(), saved);
            storage::clear_after_build(&settings, &project, &deadlock_core::CancellationToken::new()).unwrap();
            assert!(image.is_file(), "saved: {saved}, built");
            use deadlock_pipeline::storage::Kind::*;
            let request = |project: Option<String>| ClearRequest {
                project,
                kinds: vec![Preparation, Originals, Backups, Output, BuildData, Compiler, Temporary, Records],
                unused_shared: true,
                ..Default::default()
            };
            for open in [Some(project.clone()), None].into_iter().take(if saved { 2 } else { 1 }) {
                for one in [Some(project.id.clone()), None] {
                    let stays = (open.is_some(), one.is_some());
                    // Two that nothing names: the newest unused one stays, the older one goes.
                    let (older, newer) = (root.join("older"), root.join("newer"));
                    result(&older.join("prepared-1"));
                    result(&newer.join("prepared-1"));
                    app.storage_clear(request(one), open.clone()).unwrap();
                    assert!(image.is_file() && Path::new(&project.preparation_report).is_file(), "saved: {saved}, cleared: {stays:?}");
                    assert!(!older.exists() && newer.exists(), "saved: {saved}, cleared: {stays:?}");
                    fs::remove_dir_all(&newer).unwrap();
                }
            }
            let whole = ClearRequest { project: Some(project.id.clone()), remove_project: true, ..Default::default() };
            assert!(app.storage_clear(whole, Some(project.clone())).is_err() && image.is_file(), "an open project's data was removed");
            // Once no project names the image, its preparation goes like any other.
            let run = root.join("third");
            project.materials.clear();
            project = keep(project);
            app.prune_preparation(&settings, &[&project], Some(&run));
            assert!(!old_run.exists(), "saved: {saved}");
        }
    }

    /// A weapon project with a name of the user's own that two projects link: each is told of the
    /// other, whatever the slashes and letter case, and a file only one links has no other.
    #[test]
    fn a_linked_project_file_names_the_other_projects_that_link_it() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().join("state")).unwrap();
        let gun = folder.path().join("my weapon.dmb.json");
        app.save_project(&gun, Project::default()).unwrap();
        let link = |name: &str| {
            let mut project = Project::default();
            project.name = name.into();
            let variant = serde_json::json!({"variants": [{"enabled": true, "model": "models/weapons/sample_gun.vmdl", "project": text(&gun)}]});
            project.customization.equipment = Some(serde_json::from_value(variant).unwrap());
            project
        };
        let (first, copy) = (folder.path().join("First.dmb.json"), folder.path().join("Copy.dmb.json"));
        app.save_project(&first, link("First")).unwrap();
        assert!(app.project_linked_by(&gun, &first).unwrap().is_empty());
        app.save_project(&copy, link("Copy")).unwrap();
        assert_eq!(app.project_linked_by(&gun, &copy).unwrap(), ["First"]);
        assert_eq!(app.project_linked_by(Path::new(&text(&gun).replace('\\', "/")), &first).unwrap(), ["Copy"]);
    }

    /// An image or a project chosen in a field of a page (`intake::validate_asset_path`) is the
    /// same file to the clean-up and to the links as one a saved project names, before any save.
    #[test]
    fn a_file_chosen_in_a_field_is_known_by_its_path() {
        use crate::intake::{validate_asset_path, AssetKind};
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().join("state")).unwrap();
        let workspace = folder.path().join("workspace");
        let (mut project, old_run) = first_project(&workspace);
        let image = old_run.join("prepared-1").join("skin.png");
        fs::write(&image, b"png").unwrap();
        let chosen = validate_asset_path(&image, AssetKind::Texture).unwrap();
        // The next preparation is accepted; the material keeps the image that was chosen.
        project.materials.insert("models/a/skin.vmat".into(), serde_json::from_value(serde_json::json!({"mode": "generate", "textures": {"color": chosen}})).unwrap());
        let next = old_run.with_file_name("next");
        project.preparation_report = result(&next.join("prepared-1"));
        project.dmx = text(&next.join("prepared-1").join("model.dmx"));
        app.prune_preparation(&settings(&workspace, false), &[&project], Some(&next));
        assert!(image.is_file(), "the chosen image was removed");

        let gun = folder.path().join("my weapon.dmb.json");
        app.save_project(&gun, Project::default()).unwrap();
        let chosen = validate_asset_path(&gun, AssetKind::VariantProject).unwrap();
        let mut first = Project::default();
        first.name = "First".into();
        first.customization.equipment = Some(serde_json::from_value(serde_json::json!({"variants": [{"enabled": true, "model": "models/weapons/sample_gun.vmdl", "project": text(&gun)}]})).unwrap());
        app.save_project(&folder.path().join("First.dmb.json"), first).unwrap();
        assert_eq!(app.project_linked_by(Path::new(&chosen), &folder.path().join("Copy.dmb.json")).unwrap(), ["First"]);
    }
    /// Projects of earlier versions still hold such a path in its long Windows spelling.
    #[cfg(windows)]
    #[test]
    fn a_long_windows_spelling_names_the_same_file() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().join("state")).unwrap();
        let workspace = folder.path().join("workspace");
        let (mut project, old_run) = first_project(&workspace);
        project.dmx = format!(r"\\?\{}", project.dmx);
        project.preparation_report.clear();
        let next = old_run.with_file_name("next");
        result(&next.join("prepared-1"));
        app.prune_preparation(&settings(&workspace, false), &[&project], Some(&next));
        assert!(old_run.is_dir());
    }
}
