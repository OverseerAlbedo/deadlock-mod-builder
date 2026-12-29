//! Application-owned state. The UI receives compact summaries and requests work;
//! filesystem operations and operation ownership remain native.
use chrono::Utc;
use deadlock_components::unread::{Listed, Since};
use deadlock_core::{CancellationToken, CoreError, TimingRecorder, TimingReport, TimingStatus};
use deadlock_dmx::{Dmx, DmxSummary, MAX_INPUT_BYTES};
use deadlock_project::{Project, Settings};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
    },
    thread,
    time::Duration,
};

pub type Result<T> = std::result::Result<T, AppError>;

// Opening a project or a model file: one message for each kind of file the app could
// not read; the reader's own words stay in the details (help in troubleshooting.rs).
pub const PROJECT_NOT_FOUND: &str = "The project file is not there any more";
pub const PROJECT_UNREADABLE: &str = "The project file could not be read";
pub const PROJECT_NOT_A_PROJECT: &str = "This file is not a project of this app, or it is damaged";
pub const PROJECT_NOT_ACCEPTED: &str = "The project file holds a value this version of the app does not accept";
pub const MODEL_UNREADABLE: &str = "The model file could not be read";
pub const MODEL_TOO_LARGE: &str = "The model file is larger than 512 MiB, the most the app reads";
pub const MODEL_CHANGED: &str = "The model file changed while the app read it";
pub const DMX_UNREADABLE: &str = "This DMX file could not be read: it is damaged, or it is not a DMX model";
pub const GLTF_UNREADABLE: &str = "This GLB or glTF file could not be read for the preview: it is damaged, or it is not a model";

/// Why a project file could not be opened, by kind of fault (the words of the reader in the details).
fn project_failure(path: &Path, error: deadlock_project::Error) -> AppError {
    let title = match &error {
        deadlock_project::Error::Io(io) if io.kind() == std::io::ErrorKind::NotFound => PROJECT_NOT_FOUND,
        deadlock_project::Error::Io(_) => PROJECT_UNREADABLE,
        deadlock_project::Error::Json(_) => PROJECT_NOT_A_PROJECT,
        deadlock_project::Error::Validation(_) => PROJECT_NOT_ACCEPTED,
    };
    let kind = if matches!(error, deadlock_project::Error::Io(_)) { "io" } else { "validation" };
    AppError::new(kind, title, format!("{}\n{error}", deadlock_core::safety::plain_path(path).display()))
}

/// A model file a reader refused: one title for the kind of file, the reader's words in
/// the details. Cancelling, tool runs and the app's own checks keep their own messages.
fn unreadable_model(title: &str, path: &Path, error: CoreError) -> AppError {
    match &error {
        CoreError::Cancelled | CoreError::ToolFailed { .. } | CoreError::Timeout { .. } => AppError::from(error),
        CoreError::Integrity(text) if text.starts_with(deadlock_core::error::INNER_FAULT) => AppError::from(error),
        CoreError::Io { .. } => AppError::new("io", MODEL_UNREADABLE, format!("{}\n{error}", deadlock_core::safety::plain_path(path).display())),
        _ => AppError::new("validation", title, format!("{}\n{error}", deadlock_core::safety::plain_path(path).display())),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppError {
    pub kind: String,
    pub message: String,
    pub details: String,
    /// Where the check of the model file is missing (`service::CHECK_MISSING`): the model orientation (degrees X, Y, Z)
    /// that check was asked for, zeros for none, by the rule of `MadeWith::asked_turn`. Absent where the records do not tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_turn: Option<[f64; 3]>,
    /// What went wrong in plain words and what to do (see troubleshooting.rs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<crate::troubleshooting::Help>,
    /// The title and help in the other interface languages, by language id (troubleshooting.rs).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub translations: std::collections::BTreeMap<String, crate::troubleshooting::Shown>,
}
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.message, self.details)
    }
}
impl std::error::Error for AppError {}
impl AppError {
    pub(crate) fn new(kind: &str, message: &str, details: impl ToString) -> Self {
        let details = details.to_string();
        let help = crate::troubleshooting::help(kind, message, &details);
        Self {
            kind: kind.into(),
            message: message.into(),
            translations: crate::troubleshooting::translations(message, help.as_ref()),
            help,
            details,
            asked_turn: None,
        }
    }
    pub(crate) fn io(message: &str, error: impl ToString) -> Self {
        Self::new("io", message, error)
    }
    pub(crate) fn validation(message: &str, error: impl ToString) -> Self {
        Self::new("validation", message, error)
    }
    /// The archive chosen in Settings, at `path`, could not be opened: one title for every page, with the file and
    /// the reader's reason in the details. One that another program holds keeps the system's text there.
    pub(crate) fn game_archive(path: impl AsRef<Path>, error: deadlock_vpk::Error) -> Self {
        use deadlock_components::unread::{self, GAME_ARCHIVE};
        match unread::game_archive(path.as_ref(), error) {
            CoreError::Integrity(text) if unread::is_file_text(&text) => Self::validation(GAME_ARCHIVE, text),
            other => other.into(),
        }
    }
    /// `validation` for a step that Cancel can stop: once `cancel` is, the
    /// step was cancelled and names no failure of its own.
    pub(crate) fn step_failed(message: &str, error: impl ToString, cancel: &CancellationToken) -> Self {
        if cancel.is_cancelled() { CoreError::Cancelled.into() } else { Self::validation(message, error) }
    }
}
impl From<CoreError> for AppError {
    fn from(error: CoreError) -> Self {
        if matches!(error, CoreError::Cancelled) {
            Self::new("cancelled", "Operation cancelled", error)
        } else if let CoreError::ToolFailed { program, .. } = &error {
            let compiler = Path::new(program).file_name().is_some_and(|name| {
                name.to_string_lossy()
                    .eq_ignore_ascii_case("resourcecompiler.exe")
            });
            Self::new(
                "tool",
                if compiler {
                    "Resource compiler failed"
                } else {
                    "External tool failed"
                },
                &error,
            )
        } else if let Some(message) = match &error {
            CoreError::Integrity(message) if deadlock_components::unread::is_file_text(message) => Some(message),
            _ => None,
        } {
            Self::new("validation", crate::catalogs::EFFECTS_UNREAD, message)
        } else if let CoreError::Integrity(message) | CoreError::Unsupported(message) = &error {
            Self::new(
                "validation",
                message.lines().next().unwrap_or("Validation failed"),
                &error,
            )
        } else if let CoreError::NativePathTooLong { path, units } = &error {
            Self::validation(&CoreError::native_path_title(path, *units), &error)
        } else {
            Self::new("internal", "Operation could not be completed", error)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDocument {
    pub path: Option<String>,
    pub project: Project,
}
/// What "Save as…" saved.
#[derive(Debug, Clone, Serialize)]
pub struct SavedAs {
    pub document: ProjectDocument,
    /// A copy with its own project id was saved to another file (the first file is unchanged).
    pub copy: bool,
    /// The copy left the first project's prepared model behind: it is prepared again.
    pub prepare_again: bool,
    /// The copy left the first project's gun project behind (`save_copy::leave_gun_projects`):
    /// its gun model is made again on Prepare model → Gun.
    pub gun_again: bool,
}
/// Whether two project file paths name the same file (Windows paths in any letter case).
fn same_file(a: &Path, b: &Path) -> bool {
    let full = |path: &Path| deadlock_project::asset_paths::resolve(path).unwrap_or_else(|_| path.to_path_buf());
    let (a, b) = (full(a), full(b));
    if cfg!(windows) {
        a.to_string_lossy().replace('/', "\\").to_lowercase() == b.to_string_lossy().replace('/', "\\").to_lowercase()
    } else {
        a == b
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct ModelSummary {
    pub path: String,
    #[serde(flatten)]
    pub summary: DmxSummary,
}
#[derive(Debug, Clone, Serialize)]
pub struct AnalysisResult {
    pub summary: ModelSummary,
    pub timings: TimingReport,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub sequence: u64,
    pub timestamp_utc: String,
    pub level: String,
    pub message: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct IncludedPhysics {
    pub source: String,
    pub hero_path: String,
    pub enabled: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct SetupStatus {
    pub files_found: std::collections::BTreeMap<String, bool>,
    pub model_status: String,
    pub model_files_found: bool,
    /// Every path field: right, wrong (with a suggested fix) or optional.
    pub fields: Vec<deadlock_tools::setup_checks::FieldCheck>,
}
pub type LogSink = Arc<dyn Fn(&LogEntry) + Send + Sync>;
pub type TimingSink = Arc<dyn Fn(&deadlock_core::TimingEvent) + Send + Sync>;
/// The Steam QR code DepotDownloader is waiting on, or none when its sign-in
/// is over.
pub type QrSink = Arc<dyn Fn(Option<&SteamQr>) + Send + Sync>;
/// A Steam sign-in QR code for the UI: one string per row, "1" dark, "0" light,
/// without the quiet zone.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SteamQr {
    pub rows: Vec<String>,
}

struct LogBook {
    entries: Vec<LogEntry>,
    writer: File,
    sequence: u64,
}
pub struct Application {
    pub state_directory: PathBuf,
    resource_directory: PathBuf,
    settings_path: PathBuf,
    log_path: PathBuf,
    log: Arc<Mutex<LogBook>>,
    sink: Arc<Mutex<Option<LogSink>>>,
    tool_directories: Mutex<Vec<PathBuf>>,
    timing_sink: Mutex<Option<TimingSink>>,
    qr_sink: Arc<Mutex<Option<QrSink>>>,
    active: Mutex<Option<CancellationToken>>,
    current_timings: Mutex<Option<TimingRecorder>>,
    last_timings: Mutex<Option<TimingReport>>,
    /// Step timings → Run: the open project, whose runs are kept (`timing_runs.rs`).
    pub(crate) timing_project: Mutex<Option<String>>,
    pub(crate) extras_catalog: Mutex<Option<crate::catalogs::PreviewCatalog>>,
    /// Images a preview refused this session, with the file stamp they had then
    /// (catalogs.rs `preview_image`), so a failing image is not decoded again.
    pub(crate) refused_previews: Mutex<std::collections::HashMap<PathBuf, (crate::catalogs::FileStamp, AppError)>>,
    /// Extras → Effects: the effect player helper (started on demand).
    pub(crate) effect_player: crate::effect_player::EffectPlayer,
    /// Extras → Effects: the last answer of `ambient_effects`, with what it was made from.
    pub(crate) ambient_effects: Mutex<Option<(String, Vec<deadlock_pipeline::ambient_effects::AmbientPart>)>>,
}

/// A game model with what the installed game does with it.
#[derive(Debug, Clone, Serialize)]
pub struct HeroModel {
    #[serde(flatten)]
    pub model: deadlock_vpk::Model,
    /// Roster name of the hero this model belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hero: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game: Option<deadlock_components::heroes::GameTarget>,
}
fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
fn path_text(path: &Path) -> Result<String> {
    path.to_str().map(str::to_owned).ok_or_else(|| {
        AppError::validation(
            "This path cannot be displayed losslessly",
            "Use a Unicode path supported by the project format.",
        )
    })
}

impl Application {
    pub fn new(state_directory: PathBuf) -> Result<Self> {
        Self::with_resources(
            state_directory,
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .to_path_buf(),
        )
    }
    pub fn with_resources(state_directory: PathBuf, resource_directory: PathBuf) -> Result<Self> {
        fs::create_dir_all(&state_directory)
            .map_err(|e| AppError::io("Could not create application settings folder", e))?;
        let log_path =
            state_directory.join(format!("session-{}.log", uuid::Uuid::new_v4().simple()));
        let writer = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&log_path)
            .map_err(|e| AppError::io("Could not create application log", e))?;
        Ok(Self {
            settings_path: state_directory.join("settings.json"),
            state_directory,
            resource_directory,
            log_path,
            log: Arc::new(Mutex::new(LogBook {
                entries: Vec::new(),
                writer,
                sequence: 0,
            })),
            sink: Arc::new(Mutex::new(None)),
            tool_directories: Mutex::new(Vec::new()),
            timing_sink: Mutex::new(None),
            qr_sink: Arc::new(Mutex::new(None)),
            active: Mutex::new(None),
            current_timings: Mutex::new(None),
            last_timings: Mutex::new(None),
            timing_project: Mutex::new(None),
            extras_catalog: Mutex::new(None),
            refused_previews: Mutex::new(std::collections::HashMap::new()),
            effect_player: crate::effect_player::EffectPlayer::default(),
            ambient_effects: Mutex::new(None),
        })
    }
    pub fn set_log_sink(&self, sink: LogSink) {
        *lock(&self.sink) = Some(sink);
    }
    pub fn set_timing_sink(&self, sink: TimingSink) {
        *lock(&self.timing_sink) = Some(sink);
    }
    pub fn set_qr_sink(&self, sink: QrSink) {
        *lock(&self.qr_sink) = Some(sink);
    }
    /// Shows DepotDownloader's Steam QR codes from `runner` until dropped.
    pub(crate) fn steam_qr_watcher(&self, runner: &deadlock_core::process::Runner) -> SteamQrWatcher {
        SteamQrWatcher::start(runner, self.qr_sink.clone())
    }
    pub fn is_busy(&self) -> bool {
        lock(&self.active).is_some()
    }
    pub fn cancel(&self) {
        if let Some(token) = lock(&self.active).as_ref() {
            token.cancel();
        }
    }
    pub fn settings(&self) -> Result<Settings> {
        Settings::load(&self.settings_path)
            .map_err(|e| AppError::validation("Settings could not be loaded", e))
    }
    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let _lease = self.lease()?;
        self.persist_settings(settings)
    }
    // Call only while holding the application operation lease.
    pub(crate) fn persist_settings(&self, settings: &Settings) -> Result<()> {
        settings
            .save(&self.settings_path)
            .map_err(|e| AppError::io("Settings could not be saved", e))?;
        self.append_log("info", "Settings saved")
    }
    pub fn detect_settings(&self, settings: Settings, roots: Vec<PathBuf>) -> Result<Settings> {
        self.operation("Detect installed tools", |clock, token| {
            self.step(clock, "Find game and compiler paths", || {
                deadlock_tools::detection::detect(&settings, &roots, token).map_err(AppError::from)
            })
        })
        .map(|(settings, _)| settings)
    }
    /// Whether the included Vindicta cloth reference (a private asset) was packaged with this build.
    pub fn included_reference_available(&self) -> bool {
        self.resource_directory
            .join("physics-references/Vindicta-R12-Balanced/cloth_supported_hair_balanced.vmdl_c")
            .is_file()
    }
    pub fn setup_status(&self, settings: &Settings) -> SetupStatus {
        let model = deadlock_tools::toolchain::select(settings, true);
        SetupStatus {
            files_found: deadlock_tools::detection::status(settings),
            model_status: match &model {
                // Says when Reduced CSDK 13 compiles the models.
                Ok(_) => deadlock_tools::detection::model_status(settings),
                Err(error) => error.to_string().trim_start_matches("Integrity check failed: ").to_owned(),
            },
            model_files_found: model.is_ok(),
            fields: crate::blender_check::field_checks(settings, true),
        }
    }
    pub fn import_source_package(&self, path: &Path, mut project: Project) -> Result<Project> {
        self.operation("Import source package", |clock, token| {
            let settings = self.settings()?;
            if settings.workspace.is_empty() {
                return Err(AppError::validation(
                    "Choose a workspace in Settings",
                    "Source packages need a workspace for verified extraction.",
                ));
            }
            let package = self.step(clock, "Extract and verify source package", || {
                deadlock_materials::import_zip(path, Path::new(&settings.workspace), token).map_err(
                    |e| {
                        if token.is_cancelled() {
                            CoreError::Cancelled.into()
                        } else {
                            AppError::validation("Source package could not be imported", e)
                        }
                    },
                )
            })?;
            token.check()?;
            project.dmx = package.dmx;
            project.expected_dmx_sha256 = package.expected_dmx_sha256;
            project.mesh_template = package.mesh_template;
            project.source_overlay = package.source_overlay;
            project.material_mapping = package.material_mapping;
            project.material_remap = package.material_remap;
            project.skeleton_reference = package.skeleton_reference;
            project.meshes.clear();
            project.mesh_pieces.clear();
            project.own_parts.clear();
            project.materials.clear();
            project.lod_strategy = deadlock_project::LodStrategy::Choose;
            project.review_lods = false;
            project
                .validate_draft()
                .map_err(|e| AppError::validation("Imported project could not be validated", e))?;
            self.append_log(
                "info",
                "Source package verified; overlay and material identity files imported",
            )?;
            Ok(project)
        })
        .map(|(project, _)| project)
    }
    pub fn analyze_materials(&self, mut project: Project) -> Result<Project> {
        self.operation("Analyze materials", |clock, token| {
            let settings = self.settings()?;
            let (runner, _logs) = self.create_runner(clock, token)?;
            let log = |message: &str| {
                let _ = self.append_log("info", message);
            };
            let source = deadlock_pipeline::sources::SourceService {
                settings: &settings,
                runner: &runner,
                cancel: token,
                clock,
                log: &log,
            };
            let base = source.ensure_base(&project)?;
            let dmx = self.step(clock, "Read replacement material identities", || {
                Dmx::load_with_cancel(Path::new(&project.dmx), token).map_err(|e| {
                    if token.is_cancelled() {
                        CoreError::Cancelled.into()
                    } else {
                        AppError::validation(DMX_UNREADABLE, format!("{}\n{e}", project.dmx))
                    }
                })
            })?;
            let summary = dmx
                .summary_with_cancel(token)
                .map_err(|e| AppError::step_failed(DMX_UNREADABLE, format!("{}\n{e}", project.dmx), token))?;
            if !settings.pak.is_empty() && Path::new(&settings.pak).is_file() {
                let archive = deadlock_vpk::Vpk::open(&settings.pak)
                    .map_err(|e| AppError::game_archive(&settings.pak, e))?;
                for material in &summary.materials {
                    token.check()?;
                    if !project.source_overlay.is_empty()
                        && deadlock_core::safety::inside(
                            Path::new(&project.source_overlay),
                            material,
                        )?
                        .is_file()
                    {
                        continue;
                    }
                    if !deadlock_core::safety::inside(&base, material)?.is_file()
                        && archive
                            .entries
                            .contains_key(&deadlock_core::text::casefold(&format!("{material}_c")))
                    {
                        source.decompile(
                            Path::new(&settings.pak),
                            &format!("{material}_c"),
                            &base,
                            None,
                        )?;
                    }
                }
            }
            let root = deadlock_pipeline::workspace::root(&settings, &project)?;
            let overlay =
                (!project.source_overlay.is_empty()).then(|| Path::new(&project.source_overlay));
            let effective = self.step(clock, "Apply source overlay", || {
                deadlock_materials::effective_sources(
                    &base,
                    overlay,
                    &root.join("effective-sources"),
                    token,
                )
                .map_err(|e| AppError::validation("Source overlay could not be prepared", e))
            })?;
            let bindings = if Path::new(&project.preparation_blend).is_file() {
                self.step(clock, "Recover textures from prepared Blender materials", || {
                    let bridge = deadlock_preparation::blender::BlenderBridge {
                        executable: PathBuf::from(&settings.blender),
                        executor: Arc::new(runner.clone()),
                    };
                    match deadlock_preparation::material_recovery::recover(
                        &bridge,
                        Path::new(&project.preparation_blend),
                        &project.hero_root(),
                        &root.join("material-analysis"),
                        token,
                    ) {
                        Ok(recovered) => {
                            for warning in &recovered.warnings {
                                self.append_log("warning", warning)?;
                            }
                            Ok(recovered.materials)
                        }
                        Err(error) => {
                            token.check()?;
                            self.append_log("warning", &format!("Blender texture recovery was unavailable: {error}. Continuing with saved choices and the selected texture folder."))?;
                            Ok(Default::default())
                        }
                    }
                })?
            } else {
                Default::default()
            };
            let textures = if project.textures.is_empty() {
                root.join("no-textures-selected")
            } else {
                PathBuf::from(&project.textures)
            };
            let plans = self.step(clock, "Plan texture and material mappings", || {
                deadlock_materials::plan_with_bindings(
                    &summary.materials,
                    &effective,
                    &textures,
                    &project.materials,
                    &bindings,
                    token,
                )
                .map_err(|e| AppError::step_failed("Materials could not be planned", e, token))
            })?;
            project.materials = deadlock_materials::apply_materials(&plans, &project.customization)
                .map_err(|e| AppError::validation("Material overrides could not be applied", e))?;
            Ok(project)
        })
        .map(|(project, _)| project)
    }
    /// The Physics page's movement preview: the prepared skeleton and the
    /// hero's idle, run and jump clips (see `deadlock_pipeline::motion_preview`).
    pub fn motion_preview(&self, project: Project) -> Result<Vec<u8>> {
        self.waiting_operation("Load movement preview", |_, token| {
            let settings = self.settings()?;
            deadlock_pipeline::motion_preview::build(&settings, &project, token).map_err(AppError::from)
        })
        .map(|(packet, _)| packet)
    }
    /// The movement preview's cloth packet the last Analyze wrote (JSON), when
    /// it was made for `proxy_sha256`. Reads one workspace file; it never takes
    /// the operation lease.
    pub fn preview_cloth(&self, project: Project, proxy_sha256: String) -> Result<Option<String>> {
        let settings = self.settings()?;
        deadlock_pipeline::preview_cloth::read(&settings, &project, &proxy_sha256).map_err(AppError::from)
    }
    pub fn new_project(&self) -> Result<ProjectDocument> {
        let _lease = self.lease()?;
        Ok(ProjectDocument {
            path: None,
            project: Project::default(),
        })
    }
    pub fn open_project(&self, path: &Path) -> Result<ProjectDocument> {
        self.operation("Open project", |clock, token| {
            token.check()?;
            let project = self.step(clock, "Read and resolve project assets", || {
                Project::load(path).map_err(|e| project_failure(path, e))
            })?;
            token.check()?;
            self.remember_project(path, &project);
            Ok(ProjectDocument {
                path: Some(path_text(path)?),
                project,
            })
        })
        .map(|(document, _)| document)
    }
    pub fn save_project(&self, path: &Path, mut project: Project) -> Result<ProjectDocument> {
        self.operation("Save project", |clock, token| {
            token.check()?;
            self.step(clock, "Validate and save project", || {
                project
                    .save(path)
                    .map_err(|e| AppError::validation("Project could not be saved", e))
            })?;
            self.remember_project(path, &project);
            Ok(ProjectDocument {
                path: Some(path_text(path)?),
                project,
            })
        })
        .map(|(document, _)| document)
    }
    /// "Save as…": to the project's own file (or a project never saved) it is a plain Save; to
    /// another file it saves a copy with its own project id that does not share the project's
    /// prepared files (`deadlock_project::save_copy`), so the copy is prepared again. The first
    /// project's file and its workspace folder are not changed.
    pub fn save_project_as(&self, path: &Path, project: Project, current: Option<&Path>) -> Result<SavedAs> {
        if current.is_none_or(|current| same_file(current, path)) {
            return self.save_project(path, project).map(|document| SavedAs { document, copy: false, prepare_again: false, gun_again: false });
        }
        let original = deadlock_preparation::service::original_source(&project);
        let mut copy = deadlock_project::save_copy::copy_for_save_as(&project, original);
        // The first project's gun project stays its own: the copy makes its gun again.
        let gun_again = deadlock_project::save_copy::leave_gun_projects(&mut copy.project, deadlock_components::variants::weapon_like);
        let document = self.save_project(path, copy.project)?;
        Ok(SavedAs { document, copy: true, prepare_again: copy.prepare_again, gun_again })
    }
    pub fn analyze_dmx(&self, path: &Path) -> Result<AnalysisResult> {
        let (summary, timings) = self.operation("Analyze model", |clock, token| {
            token.check()?;
            let bytes = self.step(clock, "Read DMX", || {
                let unreadable = |e: std::io::Error| AppError::io(MODEL_UNREADABLE, format!("{}\n{e}", deadlock_core::safety::plain_path(path).display()));
                let file = File::open(path).map_err(unreadable)?;
                let metadata = file.metadata().map_err(unreadable)?;
                if !metadata.is_file() {
                    return Err(AppError::io(MODEL_UNREADABLE, format!("{}\nThis is not a file.", deadlock_core::safety::plain_path(path).display())));
                }
                if metadata.len() > MAX_INPUT_BYTES as u64 {
                    return Err(AppError::validation(MODEL_TOO_LARGE, deadlock_core::safety::plain_path(path).display()));
                }
                let mut bytes = Vec::new();
                file.take(MAX_INPUT_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(unreadable)?;
                if bytes.len() > MAX_INPUT_BYTES {
                    return Err(AppError::validation(MODEL_CHANGED, format!("{}\nIt grew past 512 MiB while it was read.", deadlock_core::safety::plain_path(path).display())));
                }
                Ok(bytes)
            })?;
            token.check()?;
            let dmx = self.step(clock, "Parse DMX", || {
                Dmx::parse_with_cancel(bytes, token).map_err(|e| {
                    if token.is_cancelled() {
                        AppError::from(CoreError::Cancelled)
                    } else {
                        AppError::validation(DMX_UNREADABLE, format!("{}\n{e}", deadlock_core::safety::plain_path(path).display()))
                    }
                })
            })?;
            token.check()?;
            let summary = self.step(clock, "Inspect meshes, materials and bones", || {
                dmx.summary_with_cancel(token).map_err(|e| {
                    if token.is_cancelled() {
                        AppError::from(CoreError::Cancelled)
                    } else {
                        AppError::validation(DMX_UNREADABLE, format!("{}\n{e}", deadlock_core::safety::plain_path(path).display()))
                    }
                })
            })?;
            token.check()?;
            Ok(ModelSummary {
                path: path_text(path)?,
                summary,
            })
        })?;
        Ok(AnalysisResult { summary, timings })
    }
    pub fn preview_dmx(&self, path: &Path) -> Result<Vec<u8>> {
        self.operation("Load model preview", |clock, token| {
            // Mesh mapping draws and lights the separate parts of the model (`own_parts`).
            deadlock_preview::load_packet_with(path, token, clock, crate::catalogs::scene::own_parts).map_err(|e| unreadable_model(DMX_UNREADABLE, path, e))
        })
        .map(|(packet, _)| packet)
    }
    pub fn preview_source(&self, path: &Path) -> Result<Vec<u8>> {
        self.operation("Load source model preview", |clock, token| {
            let settings = self.settings()?;
            if path
                .extension()
                .and_then(|value| value.to_str())
                .is_some_and(|value| {
                    ["blend", "fbx", "pmx", "pmd"].iter().any(|s| value.eq_ignore_ascii_case(s))
                })
            {
                deadlock_preparation::blender::check_executable(Path::new(&settings.blender))
                    .map_err(|error| crate::preparation::failure(error, token))?;
            }
            let (runner, _logs) = self.create_runner(clock, token)?;
            let workspace = self
                .state_directory
                .join("operations")
                .join(clock.report().run_id)
                .join("preview");
            deadlock_preview::gltf::load_source_packet(
                path,
                Path::new(&settings.blender),
                &workspace,
                &runner,
                token,
                clock,
            )
            .map_err(|e| {
                // A GLB or glTF file is read by the app itself; the other kinds go
                // through Blender, whose refusals keep their own messages.
                let own = path.extension().and_then(|v| v.to_str()).is_some_and(|v| v.eq_ignore_ascii_case("glb") || v.eq_ignore_ascii_case("gltf"));
                if own { return unreadable_model(GLTF_UNREADABLE, path, e) }
                crate::preparation::wrong_program(Path::new(&settings.blender), &runner, &e.to_string(), token).unwrap_or_else(|| AppError::from(e))
            })
        })
        .map(|(packet, _)| packet)
    }
    /// The models of the game archive with what the installed game does with each. `unread`: the
    /// hero definitions could not be read, so that part is missing.
    pub fn heroes(&self, all_models: bool) -> Result<Listed<HeroModel>> {
        self.operation("Read game model catalog", |clock, token| {
            let settings = self.settings()?;
            if settings.pak.is_empty() {
                return Err(AppError::validation(
                    "Choose the game archive in Settings",
                    "Select Deadlock's pak01_dir.vpk to list its actual models.",
                ));
            }
            token.check()?;
            let archive = self.step(clock, "Read VPK directory", || {
                deadlock_vpk::Vpk::open(&settings.pak)
                    .map_err(|e| AppError::game_archive(&settings.pak, e))
            })?;
            token.check()?;
            let models = self.step(clock, "List game models", || Ok(archive.models(all_models)))?;
            let since = Since::now(Some(&archive));
            // Hero definitions say which model the game loads for each hero. A
            // missing or unreadable definition only removes this extra detail.
            let game = self.step(clock, "Read hero model choices of the game", || {
                Ok(deadlock_components::heroes::GameModels::read(&archive).unwrap_or_else(|error| {
                    let _ = self.append_log("warning", &format!("Hero definitions could not be read: {error}"));
                    None
                }))
            })?;
            let rows = models
                .into_iter()
                .map(|model| {
                    let target = game.as_ref().and_then(|g| g.target(&model.path).ok().flatten());
                    HeroModel { hero: deadlock_components::heroes::display_name(&model.path), game: target, model }
                })
                .collect();
            Ok(Listed { rows, unread: since.count(Some(&archive)) })
        })
        .map(|(models, _)| models)
    }
    /// `path`: a model of the game archive, as the archive lists it (`….vmdl_c`) or as the pages and
    /// the links of gun models write it (`….vmdl`). The project gets the archive's own path.
    pub fn select_hero(&self, mut project: Project, path: &str) -> Result<Project> {
        use deadlock_core::text::casefold;
        let wanted = deadlock_components::compiled(path).map(|path| casefold(&path)).ok();
        let models = self.heroes(true)?.rows;
        let selected = models
            .iter()
            .find(|record| wanted.as_ref().is_some_and(|wanted| casefold(&record.model.path) == *wanted))
            .ok_or_else(|| {
                AppError::validation(
                    "Select an existing game model",
                    "The selected model is not in the configured archive.",
                )
            })?;
        deadlock_preparation::service::change_hero(
            &mut project,
            selected.hero.clone().unwrap_or_else(|| selected.model.name.clone()),
            selected.model.path.clone(),
        );
        project
            .validate_draft()
            .map_err(|e| AppError::validation("Project could not be updated", e))?;
        Ok(project)
    }
    /// "Make a copy for another hero": a new, unsaved project for the hero `path` with the
    /// character's choices carried over (`deadlock_project::hero_copy`). The original project
    /// and its files are not changed.
    pub fn copy_for_hero(&self, project: Project, path: &str) -> Result<deadlock_project::hero_copy::HeroCopy> {
        use deadlock_core::text::casefold;
        // Compared as `select_hero` takes a path: with or without `_c`, in any letter case.
        let key = |path: &str| deadlock_components::compiled(path).map(|path| casefold(&path)).ok();
        let wanted = key(path);
        if wanted.is_some() && key(&project.original_model) == wanted {
            return Err(AppError::validation("Choose another hero", "The copy is for a hero other than this project's."));
        }
        let models = self.heroes(true)?.rows;
        let selected = models.iter().find(|record| wanted.as_ref().is_some_and(|wanted| casefold(&record.model.path) == *wanted)).ok_or_else(|| {
            AppError::validation("Select an existing game model", "The selected model is not in the configured archive.")
        })?;
        let name = selected.hero.clone().unwrap_or_else(|| selected.model.name.clone());
        let original = deadlock_preparation::service::original_source(&project);
        let copy = deadlock_project::hero_copy::copy_for_hero(&project, &name, &selected.model.path, original);
        copy.project.validate_draft().map_err(|e| AppError::validation("The copy could not be made", e))?;
        Ok(copy)
    }
    pub fn included_physics(&self, hero_path: &str) -> Result<IncludedPhysics> {
        const HERO: &str = "models/heroes_staging/hornet_v3/hornet.vmdl";
        const SHA: &str = "27dd44ea4db29f671cff53d0dd8ad171792fe5f12f45b05aca5db65e0a6b5b0c";
        if hero_path.strip_suffix("_c").unwrap_or(hero_path) != HERO {
            return Err(AppError::validation("Select Vindicta to use the included cloth setup", "This reference is qualified for hornet_v3/hornet.vmdl. Other heroes need their own cloth setup."));
        }
        self.operation("Verify included cloth reference", |clock, token| {
            let path = self.resource_directory.join(
                "physics-references/Vindicta-R12-Balanced/cloth_supported_hair_balanced.vmdl_c",
            );
            let hash = self.step(clock, "Hash accepted Vindicta reference", || {
                deadlock_core::safety::digest_with_cancel(&path, token).map_err(AppError::from)
            })?;
            if hash != SHA {
                return Err(AppError::validation(
                    "Included cloth reference is missing or changed",
                    "Restore the complete application package. No altered reference was selected.",
                ));
            }
            Ok(IncludedPhysics {
                source: path_text(&path)?,
                hero_path: hero_path.into(),
                enabled: true,
            })
        })
        .map(|(selection, _)| selection)
    }
    pub fn get_timings(&self) -> Option<TimingReport> {
        let current = lock(&self.current_timings).clone();
        current
            .map(|clock| clock.report())
            .or_else(|| lock(&self.last_timings).clone())
    }
    fn durations_path(&self) -> PathBuf {
        self.state_directory.join("operation-durations.json")
    }
    /// Remember how long a successful operation took (the last 5 per name), for
    /// the time-left estimate of the next run.
    fn record_duration(&self, name: &str, seconds: f64) {
        let path = self.durations_path();
        let mut all: std::collections::BTreeMap<String, Vec<f64>> = fs::read(&path)
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default();
        let list = all.entry(name.to_owned()).or_default();
        list.push(seconds);
        if list.len() > 5 {
            list.drain(..list.len() - 5);
        }
        let _ = deadlock_core::safety::write_json(&path, &all);
    }
    /// Typical (median) seconds of each operation's recent successful runs.
    pub fn operation_durations(&self) -> std::collections::BTreeMap<String, f64> {
        let all: std::collections::BTreeMap<String, Vec<f64>> = fs::read(self.durations_path())
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default();
        all.into_iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, mut v)| {
                v.sort_by(f64::total_cmp);
                (k, v[v.len() / 2])
            })
            .collect()
    }
    /// Common causes of failed builds, checked before Build starts.
    pub fn prebuild_warnings(&self, installs: bool) -> Result<Vec<String>> {
        Ok(deadlock_tools::setup_checks::prebuild_warnings(&self.settings()?, installs))
    }
    // `installed_mods` (the scan with labels and projects) is in installed_mods.rs.
    /// Rewrites the hero models of these installed VPKs to the game's current
    /// attachment convention; the previous files are kept under the workspace.
    pub fn update_installed_mods(&self, paths: Vec<PathBuf>) -> Result<Vec<deadlock_pipeline::mod_update::UpdateReport>> {
        self.operation("Update installed mods", |_, token| {
            let settings = self.settings()?;
            let backups = deadlock_project::asset_paths::resolve(Path::new(&settings.workspace))
                .map_err(|e| AppError::validation("Invalid workspace folder", e))?
                .join("mod-updates")
                .join("backups");
            let log = |message: &str| {
                let _ = self.append_log("info", message);
            };
            paths
                .iter()
                .map(|path| {
                    // The label and install record follow the rewritten contents.
                    let before = deadlock_pipeline::mod_update::identity_of(path).unwrap_or_default();
                    let report = deadlock_pipeline::mod_update::update(&settings, path, &backups, settings.keep_backups as usize, token, &log)
                        .map_err(AppError::from)?;
                    self.carry_identity(&before, &deadlock_pipeline::mod_update::identity_of(path).unwrap_or_default());
                    Ok(report)
                })
                .collect()
        })
        .map(|(reports, _)| reports)
    }
    pub fn log_entries(&self) -> Vec<LogEntry> {
        lock(&self.log).entries.clone()
    }
    pub fn log_text(&self) -> Result<String> {
        lock(&self.log)
            .writer
            .flush()
            .map_err(|e| AppError::io("Log could not be flushed", e))?;
        fs::read_to_string(&self.log_path).map_err(|e| AppError::io("Log could not be read", e))
    }
    pub fn save_log(&self, path: &Path) -> Result<()> {
        self.export_full_log(path)
    }
    pub fn append_log(&self, level: &str, message: &str) -> Result<()> {
        append_shared(&self.log, &self.sink, level, message)
    }
    pub(crate) fn resource_directory(&self) -> PathBuf {
        self.resource_directory.clone()
    }
    pub(crate) fn native_reader_root(&self) -> PathBuf {
        let packaged = self.resource_directory.join("native/cloth-reader");
        if packaged.is_dir() {
            packaged
        } else {
            self.resource_directory
                .join("resources/native/cloth-reader")
        }
    }
    pub(crate) fn create_runner(
        &self,
        clock: &TimingRecorder,
        token: &CancellationToken,
    ) -> Result<(deadlock_core::process::Runner, ToolLogObserver)> {
        self.create_runner_with_options(clock, token, Default::default())
    }
    pub(crate) fn create_runner_with_options(
        &self,
        clock: &TimingRecorder,
        token: &CancellationToken,
        options: deadlock_core::process::RunnerOptions,
    ) -> Result<(deadlock_core::process::Runner, ToolLogObserver)> {
        let directory = self
            .state_directory
            .join("operations")
            .join(clock.report().run_id)
            .join("tools");
        let runner = deadlock_core::process::Runner::new(&directory, token.clone(), options)?;
        lock(&self.tool_directories).push(directory.clone());
        self.append_log(
            "info",
            &format!("Full tool output: {}", directory.display()),
        )?;
        let observer = ToolLogObserver::start(&runner, self.log.clone(), self.sink.clone());
        Ok((runner, observer))
    }
    /// Polls of 50 ms an operation waits for the one before it: two seconds.
    const LEASE_POLLS: u32 = 40;
    /// Polls a preview load waits: one minute. A preview is asked for while
    /// the character, its images or an analysis are still loading; it takes
    /// its turn instead of failing as "Another operation is running".
    const PATIENT_POLLS: u32 = 1200;
    fn lease(&self) -> Result<OperationLease<'_>> {
        self.lease_within(Self::LEASE_POLLS)
    }
    fn lease_within(&self, polls: u32) -> Result<OperationLease<'_>> {
        // A short operation that is just finishing (a slot scan, a save) should
        // not make the next one fail: wait for the lock, 50 ms at a time.
        let mut active = lock(&self.active);
        for _ in 0..polls {
            if active.is_none() {
                break;
            }
            drop(active);
            std::thread::sleep(std::time::Duration::from_millis(50));
            active = lock(&self.active);
        }
        if active.is_some() {
            return Err(AppError::new(
                "busy",
                "Another operation is running",
                "Cancel it or wait for it to finish.",
            ));
        }
        let token = CancellationToken::new();
        *active = Some(token.clone());
        Ok(OperationLease { owner: self, token })
    }
    pub(crate) fn step<T>(
        &self,
        clock: &TimingRecorder,
        name: &str,
        work: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        let guard = clock.start_step(name, None)?;
        self.append_log("info", name)?;
        match work() {
            Ok(value) => {
                guard.success()?;
                Ok(value)
            }
            Err(error) => {
                let _ = guard.finish(
                    if error.kind == "cancelled" {
                        TimingStatus::Cancelled
                    } else {
                        TimingStatus::Failed
                    },
                    Some(error.to_string()),
                );
                Err(error)
            }
        }
    }
    pub(crate) fn operation<T>(
        &self,
        name: &str,
        work: impl FnOnce(&TimingRecorder, &CancellationToken) -> Result<T>,
    ) -> Result<(T, TimingReport)> {
        self.operation_within(name, Self::LEASE_POLLS, work)
    }
    /// An operation that takes its turn behind a running one for up to a
    /// minute: preview loads (the movement clips, a texture image).
    pub(crate) fn waiting_operation<T>(
        &self,
        name: &str,
        work: impl FnOnce(&TimingRecorder, &CancellationToken) -> Result<T>,
    ) -> Result<(T, TimingReport)> {
        self.operation_within(name, Self::PATIENT_POLLS, work)
    }
    fn operation_within<T>(
        &self,
        name: &str,
        polls: u32,
        work: impl FnOnce(&TimingRecorder, &CancellationToken) -> Result<T>,
    ) -> Result<(T, TimingReport)> {
        let lease = self.lease_within(polls)?;
        let clock = TimingRecorder::new(name);
        let project = self.timing_project();
        *lock(&self.current_timings) = Some(clock.clone());
        let directory = self
            .state_directory
            .join("operations")
            .join(&clock.report().run_id);
        std::fs::create_dir_all(&directory)
            .map_err(|e| AppError::io("Could not create operation evidence folder", e))?;
        clock.enable_journal(&directory.join("timing-events.jsonl"))?;
        let _observer = TimingObserver::start(&clock, lock(&self.timing_sink).clone());
        self.append_log("info", &format!("{name} started"))?;
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&clock, &lease.token)))
                .unwrap_or_else(|panic| {
                    Err(AppError::new(
                        "internal",
                        "The operation stopped unexpectedly",
                        panic
                            .downcast_ref::<String>()
                            .map(String::as_str)
                            .or_else(|| panic.downcast_ref::<&str>().copied())
                            .unwrap_or("Native worker panic; operation evidence was retained."),
                    ))
                });
        let status = match &result {
            Ok(_) => TimingStatus::Succeeded,
            Err(e) if e.kind == "cancelled" => TimingStatus::Cancelled,
            Err(_) => TimingStatus::Failed,
        };
        let report = clock.finish(status, result.as_ref().err().map(ToString::to_string))?;
        *lock(&self.last_timings) = Some(report.clone());
        if result.is_ok() {
            self.record_duration(name, report.total_ns as f64 / 1e9);
        }
        let evidence = clock.write_json(&directory.join("timings.json"));
        for step in &report.steps {
            let _ = self.append_log(
                "info",
                &format!(
                    "Step time: {} — {:.3}s [{:?}]",
                    step.name,
                    step.inclusive_ns as f64 / 1e9,
                    step.status
                ),
            );
        }
        if let Err(error) = &result {
            let _ = self.append_log("error", &error.to_string());
        }
        let _ = self.append_log(
            if result.is_ok() { "info" } else { "error" },
            &format!("{name}: {status:?} in {:.3}s", report.total_ns as f64 / 1e9),
        );
        match evidence {
            Ok(()) => {
                let _ = self.append_log(
                    "info",
                    &format!(
                        "Timing report: {}",
                        directory.join("timings.json").display()
                    ),
                );
                if let Some(project) = &project {
                    if let Err(error) = self.keep_timing_run(project, &report) {
                        let _ = self.append_log(
                            "warning",
                            &format!("The run could not be added to the project's step timings: {error}"),
                        );
                    }
                }
            }
            Err(error) => {
                let _ = self.append_log(
                    "warning",
                    &format!("Timing evidence could not be saved: {error}"),
                );
            }
        }
        result.map(|value| (value, report))
    }
}
fn append_shared(
    log: &Mutex<LogBook>,
    sink: &Mutex<Option<LogSink>>,
    level: &str,
    message: &str,
) -> Result<()> {
    let entry = {
        let mut book = lock(log);
        let entry = LogEntry {
            sequence: book.sequence,
            timestamp_utc: Utc::now().to_rfc3339(),
            level: level.into(),
            // The user's profile folder never reaches the log (logs are shared).
            message: crate::privacy::scrub(message),
        };
        writeln!(book.writer, "{}  {}", entry.timestamp_utc, entry.message)
            .and_then(|_| book.writer.flush())
            .map_err(|e| AppError::io("Log could not be saved", e))?;
        crate::out_of_memory::still_running();
        book.sequence += 1;
        if book.entries.len() >= 20_000 {
            book.entries.drain(..5_000);
        }
        book.entries.push(entry.clone());
        entry
    };
    if let Some(sink) = lock(sink).clone() {
        sink(&entry);
    }
    Ok(())
}
struct OperationLease<'a> {
    owner: &'a Application,
    token: CancellationToken,
}
impl Drop for OperationLease<'_> {
    fn drop(&mut self) {
        *lock(&self.owner.current_timings) = None;
        *lock(&self.owner.active) = None;
    }
}
struct TimingObserver {
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl TimingObserver {
    fn start(clock: &TimingRecorder, sink: Option<TimingSink>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let worker = sink.and_then(|sink| {
            let receiver = clock.subscribe(256);
            let done = stop.clone();
            thread::Builder::new()
                .name("dmb-stage-events".into())
                .spawn(move || {
                    while !done.load(Ordering::Acquire) {
                        if let Ok(event) = receiver.recv_timeout(Duration::from_millis(25)) {
                            sink(&event);
                        }
                    }
                    for event in receiver.try_iter() {
                        sink(&event);
                    }
                })
                .ok()
        });
        Self { stop, worker }
    }
}
impl Drop for TimingObserver {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub(crate) struct ToolLogObserver {
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl ToolLogObserver {
    fn start(
        runner: &deadlock_core::process::Runner,
        log: Arc<Mutex<LogBook>>,
        sink: Arc<Mutex<Option<LogSink>>>,
    ) -> Self {
        let receiver = runner.subscribe(128);
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let worker = thread::Builder::new()
            .name("dmb-tool-events".into())
            .spawn(move || {
                let mut seen = std::collections::BTreeMap::<String, u64>::new();
                let mut receive = |event: deadlock_core::process::LogEvent| {
                    let stream = match event.stream {
                        deadlock_core::process::OutputStream::Stdout => "stdout",
                        deadlock_core::process::OutputStream::Stderr => "stderr",
                    };
                    let key = format!("{} {stream}", event.command_id);
                    let count = seen.entry(key.clone()).or_default();
                    if *count < 64 * 1024 {
                        let _ = append_shared(
                            &log,
                            &sink,
                            "tool",
                            &format!("[{key}] {}", event.preview),
                        );
                        if *count + event.byte_count >= 64 * 1024 {
                            let _ = append_shared(
                                &log,
                                &sink,
                                "info",
                                &format!(
                                    "[{key}] Remaining output is available in the full tool log."
                                ),
                            );
                        }
                    }
                    *count = (*count + event.byte_count).min(64 * 1024 + 1);
                };
                while !done.load(Ordering::Acquire) {
                    if let Ok(event) = receiver.recv_timeout(Duration::from_millis(25)) {
                        receive(event);
                    }
                }
                for event in receiver.try_iter() {
                    receive(event);
                }
            })
            .ok();
        Self { stop, worker }
    }
}
impl Drop for ToolLogObserver {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
/// Reads DepotDownloader's output during a QR sign-in and sends the code to
/// the UI as it appears, renews and ends. The app runs DepotDownloader without
/// a console, so the code is otherwise only in Logs, where the block
/// characters arrive as unreadable replacement characters.
pub(crate) struct SteamQrWatcher {
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl SteamQrWatcher {
    /// Output read per run before giving up on finding a code in it.
    const SEARCH_BYTES: usize = 256 * 1024;
    fn start(runner: &deadlock_core::process::Runner, sink: Arc<Mutex<Option<QrSink>>>) -> Self {
        use deadlock_core::process::OutputStream;
        use deadlock_tools::steam_qr::{self, SignIn};
        let receiver = runner.subscribe(512);
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let worker = thread::Builder::new()
            .name("dmb-steam-qr".into())
            .spawn(move || {
                let mut output = std::collections::BTreeMap::<String, String>::new();
                let mut finished = std::collections::BTreeSet::<String>::new();
                let mut shown: Option<SteamQr> = None;
                let mut show = |code: Option<SteamQr>| {
                    if code != shown {
                        if let Some(sink) = lock(&sink).clone() {
                            sink(code.as_ref());
                        }
                        shown = code;
                    }
                };
                let mut receive = |event: deadlock_core::process::LogEvent| {
                    if finished.contains(&event.command_id) {
                        return;
                    }
                    let over = match event.stream {
                        // DepotDownloader reports a failed sign-in on stderr.
                        OutputStream::Stderr => !event.preview.trim().is_empty(),
                        OutputStream::Stdout => {
                            let text = output.entry(event.command_id.clone()).or_default();
                            text.push_str(&event.preview);
                            match steam_qr::read(text) {
                                SignIn::Code(rows) => {
                                    show(Some(SteamQr {
                                        rows: rows.iter().map(|row| row.iter().map(|d| if *d { '1' } else { '0' }).collect()).collect(),
                                    }));
                                    false
                                }
                                SignIn::Over => true,
                                SignIn::Unknown => text.len() > Self::SEARCH_BYTES,
                            }
                        }
                    };
                    if over {
                        output.remove(&event.command_id);
                        finished.insert(event.command_id);
                        show(None);
                    }
                };
                while !done.load(Ordering::Acquire) {
                    if let Ok(event) = receiver.recv_timeout(Duration::from_millis(25)) {
                        receive(event);
                    }
                }
                drop(receive);
                show(None);
            })
            .ok();
        Self { stop, worker }
    }
}
impl Drop for SteamQrWatcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct ToolLogFile {
    pub path: PathBuf,
    pub bytes: u64,
    pub kind: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct ToolLogPage {
    pub text: String,
    pub next_offset: u64,
    pub eof: bool,
}
impl Application {
    pub fn tool_logs(&self) -> Result<Vec<ToolLogFile>> {
        let mut results = Vec::new();
        for directory in lock(&self.tool_directories).iter() {
            for entry in
                fs::read_dir(directory).map_err(|e| AppError::io("Could not list tool logs", e))?
            {
                let path = entry
                    .map_err(|e| AppError::io("Could not list tool logs", e))?
                    .path();
                deadlock_vpk::check_unlinked_path(&path, false)
                    .map_err(|e| AppError::validation("Unsafe tool log path", e))?;
                let kind = match path.extension().and_then(|s| s.to_str()) {
                    Some("bin") => "output",
                    Some("json") => "receipt",
                    _ => continue,
                };
                let metadata = fs::metadata(&path)
                    .map_err(|e| AppError::io("Could not inspect tool log", e))?;
                if metadata.is_file() {
                    results.push(ToolLogFile {
                        path,
                        bytes: metadata.len(),
                        kind: kind.into(),
                    });
                }
            }
        }
        results.sort_by(|a, b| a.path.cmp(&b.path));
        results.dedup_by(|a, b| a.path == b.path);
        Ok(results)
    }
    pub fn read_tool_log(&self, path: &Path, offset: u64, limit: usize) -> Result<ToolLogPage> {
        use std::io::{Seek, SeekFrom};
        if !self.tool_logs()?.iter().any(|item| item.path == path) {
            return Err(AppError::validation(
                "Unknown tool log",
                "Choose a log from this session's tool output list.",
            ));
        }
        let mut input = File::open(path).map_err(|e| AppError::io("Could not read tool log", e))?;
        let size = input
            .metadata()
            .map_err(|e| AppError::io("Could not inspect tool log", e))?
            .len();
        if offset > size {
            return Err(AppError::validation(
                "Invalid log offset",
                "The requested offset exceeds the file length.",
            ));
        }
        input
            .seek(SeekFrom::Start(offset))
            .map_err(|e| AppError::io("Could not seek tool log", e))?;
        let mut raw = Vec::new();
        input
            .take(limit.clamp(1, 256 * 1024) as u64)
            .read_to_end(&mut raw)
            .map_err(|e| AppError::io("Could not read tool log", e))?;
        let next_offset = offset + raw.len() as u64;
        Ok(ToolLogPage {
            text: String::from_utf8_lossy(&raw).into_owned(),
            next_offset,
            eof: next_offset >= size,
        })
    }
    fn export_full_log(&self, path: &Path) -> Result<()> {
        let logs = self.tool_logs()?;
        deadlock_vpk::check_unlinked_path(path, true)
            .map_err(|e| AppError::validation("Unsafe log destination", e))?;
        let resolved = deadlock_project::asset_paths::resolve(path)
            .map_err(|e| AppError::validation("Invalid log destination", e))?;
        if resolved == self.log_path || logs.iter().any(|entry| entry.path == resolved) {
            return Err(AppError::validation(
                "Choose a different log destination",
                "Active evidence files cannot be overwritten by an export.",
            ));
        }
        let parent = resolved.parent().ok_or_else(|| {
            AppError::validation("Invalid log destination", "Choose a file path.")
        })?;
        fs::create_dir_all(parent).map_err(|e| AppError::io("Could not create log folder", e))?;
        let mut output = tempfile::Builder::new()
            .prefix(".dmb-log-")
            // Verbatim, so persist works past 260 characters; writes go through
            // the file because tempfile's Write names that path in its errors.
            .tempfile_in(deadlock_core::safety::long_path(parent))
            .map_err(|e| {
                AppError::io(
                    "Could not create log export",
                    deadlock_core::safety::plain_error(e),
                )
            })?;
        lock(&self.log)
            .writer
            .flush()
            .map_err(|e| AppError::io("Could not flush session log", e))?;
        output
            .as_file_mut()
            .write_all(saved_line(&chrono::Local::now()).as_bytes())
            .map_err(|e| AppError::io("Could not export session log", e))?;
        std::io::copy(
            &mut File::open(&self.log_path)
                .map_err(|e| AppError::io("Could not read session log", e))?,
            output.as_file_mut(),
        )
        .map_err(|e| AppError::io("Could not export session log", e))?;
        for entry in logs {
            let mut raw = vec![];
            File::open(&entry.path)
                .map_err(|e| AppError::io("Could not read tool log", e))?
                .take(entry.bytes)
                .read_to_end(&mut raw)
                .map_err(|e| AppError::io("Could not read tool log", e))?;
            let (header, text) =
                evidence_section(&entry.path, entry.bytes, &raw, crate::privacy::scrub);
            output
                .as_file_mut()
                .write_all(header.as_bytes())
                .map_err(|e| AppError::io("Could not write tool log header", e))?;
            output
                .as_file_mut()
                .write_all(text.as_bytes())
                .map_err(|e| AppError::io("Could not export tool log", e))?;
        }
        output
            .as_file_mut()
            .flush()
            .and_then(|_| output.as_file().sync_all())
            .map_err(|e| AppError::io("Could not flush log export", e))?;
        output
            .persist(deadlock_core::safety::long_path(&resolved))
            .map_err(|e| AppError::io("Could not publish log export", e.error))?;
        Ok(())
    }
}

/// The first line of a saved log: when it was saved, in this PC's time with its
/// offset, and in UTC.
fn saved_line<Tz: chrono::TimeZone>(now: &chrono::DateTime<Tz>) -> String
where
    Tz::Offset: std::fmt::Display,
{
    format!(
        "Log saved: {} (UTC {})\n",
        now.format("%Y-%m-%d %H:%M:%S %:z"),
        now.with_timezone(&Utc).format("%Y-%m-%d %H:%M:%S")
    )
}

/// One tool log in an exported log: its header and its output. Tool output
/// and the log's own path can name the user's profile folder; exports are
/// shared, so both go through `hide`.
fn evidence_section(
    path: &Path,
    bytes: u64,
    raw: &[u8],
    hide: impl Fn(&str) -> String,
) -> (String, String) {
    (
        format!(
            "\n--- Full tool evidence: {} ({} bytes) ---\n",
            hide(&path.display().to_string()),
            bytes
        ),
        hide(&String::from_utf8_lossy(raw)),
    )
}

#[cfg(test)]
mod log_tests {
    use super::*;

    #[test]
    fn a_saved_log_starts_with_the_date_and_time_it_was_saved_at() {
        use chrono::TimeZone;
        let now = chrono::FixedOffset::east_opt(2 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 3, 4, 5, 6, 7)
            .unwrap();
        assert_eq!(
            saved_line(&now),
            "Log saved: 2026-03-04 05:06:07 +02:00 (UTC 2026-03-04 03:06:07)\n"
        );
    }

    #[test]
    fn an_exported_tool_log_hides_the_profile_folder_in_its_header_and_output() {
        let profile = r"C:\Users\sample-person";
        let path = Path::new(r"C:\Users\sample-person\AppData\Local\app\logs\tool\stdout.bin");
        let raw = br"Read C:\Users\sample-person\Documents\model.pmx and C:/Users/sample-person/Desktop";
        let (header, output) = evidence_section(path, 42, raw, |t| crate::privacy::scrub_with(t, profile));
        let text = header + &output;
        assert!(!text.contains("sample-person"), "{text}");
        assert!(text.contains(r"--- Full tool evidence: C:\Users\<you>\AppData\Local\app\logs\tool\stdout.bin (42 bytes) ---"), "{text}");
        assert!(text.contains(r"C:\Users\<you>\Documents\model.pmx"), "{text}");
        assert!(text.contains("C:/Users/<you>/Desktop"), "{text}");
    }
    /// A short operation still finishing (a slot scan, a save) must not make
    /// the next one fail with "Another operation is running".
    #[test]
    fn the_next_operation_waits_for_a_short_one_to_finish() {
        let folder = tempfile::tempdir().unwrap();
        let app = Arc::new(Application::new(folder.path().into()).unwrap());
        let holder = app.clone();
        let (started, wait) = std::sync::mpsc::channel();
        let running = std::thread::spawn(move || {
            holder.operation("short", |_, _| { started.send(()).unwrap(); std::thread::sleep(std::time::Duration::from_millis(300)); Ok(()) }).map(|_| ())
        });
        wait.recv().unwrap();
        assert!(app.operation("next", |_, _| Ok(())).is_ok());
        running.join().unwrap().unwrap();
    }
    /// A preview load asked for while something longer runs (the character,
    /// its images, an analysis) takes its turn; an ordinary operation still
    /// gives up after two seconds.
    #[test]
    fn a_preview_load_waits_its_turn_behind_a_longer_operation() {
        let folder = tempfile::tempdir().unwrap();
        let app = Arc::new(Application::new(folder.path().into()).unwrap());
        let holder = app.clone();
        let (started, wait) = std::sync::mpsc::channel();
        let running = std::thread::spawn(move || {
            holder.operation("long", |_, _| { started.send(()).unwrap(); std::thread::sleep(std::time::Duration::from_millis(2600)); Ok(()) }).map(|_| ())
        });
        wait.recv().unwrap();
        let refused = app.operation("ordinary", |_, _| Ok(())).unwrap_err();
        assert_eq!((refused.kind.as_str(), refused.message.as_str()), ("busy", "Another operation is running"));
        assert!(app.waiting_operation("preview", |_, _| Ok(())).is_ok());
        running.join().unwrap().unwrap();
    }
    #[test]
    fn panic_finalizes_evidence_and_releases_operation() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().into()).unwrap();
        let result: Result<((), TimingReport)> = app.operation("panic fixture", |clock, _| {
            let _span = clock.start_step("failing stage", None)?;
            panic!("deliberate fixture panic")
        });
        assert!(result.is_err());
        assert!(!app.is_busy());
        let report = app.get_timings().unwrap();
        assert_eq!(report.status, TimingStatus::Failed);
        assert!(folder
            .path()
            .join("operations")
            .join(report.run_id)
            .join("timings.json")
            .is_file());
        assert!(app.log_text().unwrap().contains("deliberate fixture panic"));
        assert!(app.new_project().is_ok());
    }
    /// DepotDownloader's QR code reaches the UI from a real tool run: the
    /// console code page's block bytes (0xDB in code page 437) read back as
    /// replacement characters, the code is shown, then cleared when the
    /// sign-in moves on or the operation ends (issue #2).
    #[cfg(windows)]
    #[test]
    fn a_steam_qr_code_printed_by_a_tool_is_shown_and_cleared() {
        let size = 21;
        let mut rows = vec![vec![false; size]; size];
        for (top, left) in [(0, 0), (0, size - 7), (size - 7, 0)] {
            for r in 0..7 {
                for c in 0..7 {
                    rows[top + r][left + c] = r == 0 || r == 6 || c == 0 || c == 6 || ((2..=4).contains(&r) && (2..=4).contains(&c));
                }
            }
        }
        rows[10][13] = true;
        let mut bytes = b"Connecting to Steam3... Done!\r\nLogging in with QR code...\r\nUse the Steam Mobile App to sign in with this QR code:\r\n".to_vec();
        let blank = vec![b' '; (size + 8) * 2];
        for _ in 0..4 {
            bytes.extend(&blank);
            bytes.extend(b"\r\n");
        }
        for row in &rows {
            bytes.extend(b"        ");
            for dark in row {
                bytes.extend(if *dark { [0xDB, 0xDB] } else { [b' ', b' '] });
            }
            bytes.extend(b"        \r\n");
        }
        for _ in 0..4 {
            bytes.extend(&blank);
            bytes.extend(b"\r\n");
        }
        let folder = tempfile::tempdir().unwrap();
        let waiting = folder.path().join("waiting.txt");
        fs::write(&waiting, &bytes).unwrap();
        let app = Application::new(folder.path().join("state")).unwrap();
        let seen = Arc::new(Mutex::new(Vec::<Option<SteamQr>>::new()));
        let record = seen.clone();
        app.set_qr_sink(Arc::new(move |code| lock(&record).push(code.cloned())));
        let expected = SteamQr { rows: rows.iter().map(|r| r.iter().map(|d| if *d { '1' } else { '0' }).collect()).collect() };
        let cmd = std::env::var_os("ComSpec").unwrap_or_else(|| "cmd.exe".into());
        for ends in ["operation", "output"] {
            lock(&seen).clear();
            app.operation("qr fixture", |clock, token| {
                let (runner, _observer) = app.create_runner(clock, token)?;
                let watcher = app.steam_qr_watcher(&runner);
                let mut spec = deadlock_core::process::CommandSpec::new(&cmd).args(["/d", "/c", "type"]).arg(&waiting);
                if ends == "output" {
                    // Signed in a moment later.
                    spec = spec.args(["&", "ping", "-n", "2", "127.0.0.1", ">nul", "&", "echo", "Done!"]);
                }
                runner.run(&spec)?;
                std::thread::sleep(Duration::from_millis(200));
                if ends == "output" {
                    // Signed in: cleared by the tool's own output.
                    assert_eq!(*lock(&seen), vec![Some(expected.clone()), None]);
                } else {
                    assert_eq!(*lock(&seen), vec![Some(expected.clone())]);
                }
                drop(watcher);
                Ok(())
            })
            .unwrap();
            // Every sign-in ends with the code cleared.
            assert_eq!(lock(&seen).last(), Some(&None), "{ends}");
        }
    }
    #[cfg(unix)]
    #[test]
    fn raw_tool_logs_are_paged_and_exported_without_losing_bytes() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().join("state")).unwrap();
        app.operation("tool fixture", |clock, token| {
            let (runner, _observer) = app.create_runner(clock, token)?;
            app.step(clock, "run tool", || {
                runner.run(&deadlock_core::process::CommandSpec::new("/bin/sh").args([
                    "-c",
                    "printf 'hello raw stdout'; printf 'diagnostic stderr' >&2",
                ]))?;
                Ok(())
            })
        })
        .unwrap();
        let logs = app.tool_logs().unwrap();
        assert_eq!(logs.len(), 3);
        let stdout = logs
            .iter()
            .find(|p| p.path.to_string_lossy().ends_with("stdout.bin"))
            .unwrap();
        let first = app.read_tool_log(&stdout.path, 0, 5).unwrap();
        assert_eq!(first.text, "hello");
        assert!(!first.eof);
        assert_eq!(
            app.read_tool_log(&stdout.path, first.next_offset, 100)
                .unwrap()
                .text,
            " raw stdout"
        );
        assert!(app
            .read_tool_log(&folder.path().join("unknown.log"), 0, 10)
            .is_err());
        assert!(app.save_log(&stdout.path).is_err());
        let output = folder.path().join("export.log");
        app.save_log(&output).unwrap();
        let text = fs::read_to_string(output).unwrap();
        // The saved file starts with the date and time it was saved at.
        let first = text.lines().next().unwrap();
        assert!(first.starts_with("Log saved: 20") && first.contains("(UTC 20"), "{first}");
        assert!(text.contains("hello raw stdout"));
        assert!(text.contains("diagnostic stderr"));
        assert!(text.contains("Step time: run tool"));
    }
}
#[cfg(test)]
mod save_as_tests {
    use super::*;

    /// A project prepared in its own workspace folder, saved to `first.dmb.json`.
    fn saved_first(folder: &Path, app: &Application) -> (PathBuf, Project) {
        let mut project = Project::default();
        project.name = "Sample".into();
        let out = folder.join("workspace").join(&project.id).join("humanoid_preparation").join("run").join("prepared-1");
        fs::create_dir_all(&out).unwrap();
        for file in ["model.dmx", "report.json", "prepared.blend"] {
            fs::write(out.join(file), file).unwrap();
        }
        project.dmx = path_text(&out.join("model.dmx")).unwrap();
        project.preparation_report = path_text(&out.join("report.json")).unwrap();
        project.preparation_blend = path_text(&out.join("prepared.blend")).unwrap();
        let path = folder.join("first.dmb.json");
        let saved = app.save_project(&path, project).unwrap();
        (path, saved.project)
    }

    #[test]
    fn save_as_to_another_file_saves_a_copy_with_its_own_id_and_leaves_the_first_unchanged() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().join("state")).unwrap();
        let (first_path, first) = saved_first(folder.path(), &app);
        let first_bytes = fs::read(&first_path).unwrap();
        let prepared: Vec<_> = [&first.dmx, &first.preparation_report, &first.preparation_blend].iter().map(|p| fs::read(p).unwrap()).collect();

        let copy_path = folder.path().join("copy.dmb.json");
        let saved = app.save_project_as(&copy_path, first.clone(), Some(&first_path)).unwrap();
        assert!(saved.copy && saved.prepare_again);
        let copy = &saved.document.project;
        assert_ne!(copy.id, first.id);
        assert!(copy.dmx.is_empty() && copy.preparation_report.is_empty() && copy.preparation_blend.is_empty());
        // The copy's file names nothing of the first's folder but the report its first preparation reads once.
        let written: serde_json::Value = serde_json::from_slice(&fs::read(&copy_path).unwrap()).unwrap();
        let mut named: Vec<_> = written.as_object().unwrap().iter().filter(|(_, v)| v.to_string().contains(&first.id)).map(|(k, _)| k.clone()).collect();
        named.sort();
        assert_eq!(named, ["copied_report"]);
        let reopened = app.open_project(&copy_path).unwrap().project;
        assert_eq!(reopened.id, copy.id);
        // The first project loads byte-identically, and its prepared files are untouched.
        assert_eq!(fs::read(&first_path).unwrap(), first_bytes);
        assert_eq!(app.open_project(&first_path).unwrap().project.id, first.id);
        let after: Vec<_> = [&first.dmx, &first.preparation_report, &first.preparation_blend].iter().map(|p| fs::read(p).unwrap()).collect();
        assert_eq!(after, prepared);
    }

    #[test]
    fn save_as_to_the_same_file_or_of_a_project_never_saved_is_a_plain_save() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().join("state")).unwrap();
        let (first_path, first) = saved_first(folder.path(), &app);
        // The same file in another letter case and with forward slashes.
        let same = PathBuf::from(path_text(&first_path).unwrap().to_uppercase().replace('\\', "/"));
        let current = if cfg!(windows) { same } else { first_path.clone() };
        let saved = app.save_project_as(&first_path, first.clone(), Some(&current)).unwrap();
        assert!(!saved.copy && !saved.prepare_again);
        assert_eq!(saved.document.project.id, first.id);
        assert_eq!(saved.document.project.dmx, first.dmx);

        let never = Project::default();
        let saved = app.save_project_as(&folder.path().join("new.dmb.json"), never.clone(), None).unwrap();
        assert!(!saved.copy);
        assert_eq!(saved.document.project.id, never.id);
    }

    /// The copy carries the project's ability-object row and its row of a clip made from an
    /// animation, but not what was prepared for them: that lives in the first project's own
    /// workspace folder, found by its id, so the copy prepares them again, as its model.
    #[test]
    fn save_as_carries_object_and_made_clip_rows_but_not_their_prepared_data() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().join("state")).unwrap();
        let (first_path, mut first) = saved_first(folder.path(), &app);
        let (object, clip, animation) = ("models/abilities/sample_dagger_model.vmdl", "models/heroes/x/clips/idle.vnmclip_c", "C:/files/moves.blend");
        first.customization = serde_json::from_value(serde_json::json!({
            "enabled": true,
            "ability_objects": [{"target": object, "source": "C:/files/shape.fbx"}],
            "animations": [{"enabled": true, "source": animation, "target": clip, "made": {"action": "Wave"}}],
        }))
        .unwrap();
        let first = app.save_project(&first_path, first).unwrap().project;
        let made: deadlock_project::made_clip::MadeClip = serde_json::from_value(serde_json::json!({"action": "Wave"})).unwrap();
        let workspace = folder.path().join("workspace");
        let prepared = |id: &str| {
            let root = workspace.join(id);
            [deadlock_preparation::ability_object::folder(&root, object), deadlock_preparation::clip_making::packet_folder(&root, Path::new(animation), &made)]
        };
        for done in prepared(&first.id) {
            fs::create_dir_all(&done).unwrap();
            fs::write(done.join("prepared.json"), b"{}").unwrap();
        }

        let saved = app.save_project_as(&folder.path().join("copy.dmb.json"), first.clone(), Some(&first_path)).unwrap();
        assert!(saved.copy && saved.prepare_again);
        let copy = &saved.document.project;
        let rows = |project: &Project| {
            let value = serde_json::to_value(&project.customization).unwrap();
            (value["ability_objects"].clone(), value["animations"].clone())
        };
        assert_eq!(rows(copy), rows(&first), "the rows are carried");
        assert_eq!(rows(copy).0.as_array().map(Vec::len), Some(1));
        assert_eq!(rows(copy).1.as_array().map(Vec::len), Some(1));
        for (theirs, ours) in prepared(&first.id).iter().zip(prepared(&copy.id)) {
            assert!(theirs.join("prepared.json").is_file(), "the first project's prepared data stays");
            assert!(!ours.exists(), "nothing prepared is in the copy's folder: {}", ours.display());
        }
    }

    /// The gun project a hero's separate gun model is made in belongs to the first project: the
    /// copy keeps which gun model it replaces but not the link, so nothing done in the copy can
    /// prepare that file again or save over it, and the copy's build neither fails on the row nor
    /// uses the first project's gun. The gun is made again in the copy, as its model, ability
    /// objects and made clips are; an alternate form of another kind stays linked.
    #[test]
    fn save_as_leaves_the_first_projects_gun_project_behind() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().join("state")).unwrap();
        let (gun, form) = ("models/weapons/sample_gun.vmdl", "models/heroes_staging/sample/sample_alt.vmdl");
        let gun_project = folder.path().join("first.gun-sample_gun.dmb.json");
        let form_project = folder.path().join("form.dmb.json");
        for file in [&gun_project, &form_project] {
            app.save_project(file, Project::default()).unwrap();
        }
        let gun_bytes = fs::read(&gun_project).unwrap();
        let with_gun = |mut project: Project| {
            project.customization = serde_json::from_value(serde_json::json!({
                "enabled": true, "model_enabled": true,
                "equipment": {"enabled": true, "variants": [
                    {"enabled": true, "model": gun, "project": path_text(&gun_project).unwrap()},
                    {"enabled": true, "model": form, "project": path_text(&form_project).unwrap()},
                ]},
            }))
            .unwrap();
            project
        };
        // A prepared project, and one with nothing prepared (only the gun is left behind).
        let (prepared_path, prepared) = saved_first(folder.path(), &app);
        let prepared = app.save_project(&prepared_path, with_gun(prepared)).unwrap().project;
        let plain_path = folder.path().join("plain.dmb.json");
        let plain = app.save_project(&plain_path, with_gun(Project::default())).unwrap().project;
        for (path, first) in [(&prepared_path, &prepared), (&plain_path, &plain)] {
            let saved = app.save_project_as(&folder.path().join("copy.dmb.json"), first.clone(), Some(path)).unwrap();
            let copy = &saved.document.project;
            let rows = copy.customization.equipment.as_ref().and_then(|e| e.variants.clone()).unwrap_or_default();
            let gun_row = rows.iter().find(|row| row.model.as_deref() == Some(gun)).expect("the gun model choice stays");
            assert!(gun_row.project.as_deref().unwrap_or_default().is_empty(), "the copy still names the first's gun project");
            assert_eq!(gun_row.enabled, Some(false));
            let form_row = rows.iter().find(|row| row.model.as_deref() == Some(form)).unwrap();
            assert_eq!(form_row.project.as_deref(), Some(path_text(&form_project).unwrap().as_str()));
            assert_eq!(form_row.enabled, Some(true));
            // The copy's build takes only the alternate form, and does not stop on the gun row.
            copy.customization.validate().unwrap();
            let chosen = deadlock_pipeline::bundle::selection(copy).unwrap();
            assert_eq!(chosen.len(), 1);
            // The first project keeps its link, and the gun project file is untouched.
            let first_rows = app.open_project(path).unwrap().project.customization.equipment.and_then(|e| e.variants).unwrap();
            assert!(first_rows.iter().any(|row| row.project.as_deref() == Some(path_text(&gun_project).unwrap().as_str())));
        }
        assert_eq!(fs::read(&gun_project).unwrap(), gun_bytes);
    }

    /// The Save as notice names the gun among the things to make again exactly when a gun
    /// project was left behind, also for a project with nothing prepared.
    #[test]
    fn save_as_says_when_the_gun_is_made_again() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().join("state")).unwrap();
        let plain_path = folder.path().join("plain.dmb.json");
        let mut plain = Project::default();
        plain.customization = serde_json::from_value(serde_json::json!({
            "enabled": true, "model_enabled": true,
            "equipment": {"enabled": true, "variants": [{"enabled": true, "model": "models/weapons/sample_gun.vmdl", "project": "C:/files/first.gun-sample_gun.dmb.json"}]},
        }))
        .unwrap();
        let plain = app.save_project(&plain_path, plain).unwrap().project;
        let saved = app.save_project_as(&folder.path().join("copy.dmb.json"), plain, Some(&plain_path)).unwrap();
        assert!(saved.gun_again && !saved.prepare_again);
        let (first_path, first) = saved_first(folder.path(), &app);
        let saved = app.save_project_as(&folder.path().join("copy2.dmb.json"), first, Some(&first_path)).unwrap();
        assert!(!saved.gun_again && saved.prepare_again);
    }
}

#[cfg(test)]
mod game_file_tests {
    use super::*;
    #[test]
    fn only_a_package_file_of_the_game_that_cannot_be_read_is_the_update() {
        let held = "The process cannot access the file because it is being used by another process. (os error 32)";
        let gone = "The system cannot find the file specified. (os error 2)";
        let message = |path: &str, why: &str| AppError::from(CoreError::Integrity(format!("{path}: {why}"))).message;
        for (path, why) in [
            (r"G:\Deadlock\game\citadel\pak01_010.vpk", held),
            (r"G:\Deadlock\game\citadel\pak01_010.vpk", gone),
            (r"G:\Deadlock\game\citadel\pak01_010.vpk", "failed to fill whole buffer"),
            ("/games/citadel/pak01_010.vpk", gone),
            (r"G:\Deadlock\game\citadel\pak01_dir.vpk", held),
        ] {
            assert_eq!(message(path, why), crate::catalogs::EFFECTS_UNREAD, "{path}: {why}");
        }
        for (path, why) in [
            (r"G:\Deadlock\game\citadel\pak01_dir.vpk", gone),
            (r"G:\Deadlock\game\citadel\addons\pak01_dir.vpk", held),
            (r"C:\Models\pak01_010.vpk", held),
            (r"C:\Models\hero.dmx", held),
            (r"The game's map pictures could not be read: G:\Deadlock\game\citadel\pak01_010.vpk", held),
        ] {
            assert_eq!(message(path, why), format!("{path}: {why}"));
        }
    }
    /// A path too long for the game's tools is the message itself: its file and both numbers, without the mark that
    /// Windows' long spelling adds.
    #[test]
    fn a_path_too_long_for_the_tools_is_named_in_the_message() {
        let plain = format!(r"C:\{}\hazev2_head.vmat", "w".repeat(266 - 20));
        for path in [plain.clone(), format!(r"\\?\{plain}")] {
            let error: AppError = deadlock_core::safety::require_windows_native_path(Path::new(&path)).unwrap_err().into();
            assert_eq!((error.kind.as_str(), error.message.as_str()), ("validation", "The path of hazev2_head.vmat is too long for the game's tools: it has 266 characters, and they open only paths shorter than 260."));
            assert!(error.details.contains("(266 UTF-16 code units; limit 259)") && error.details.contains(&format!(": {plain}. ")), "{}", error.details);
            let help = error.help.unwrap();
            // Only the Workspace folder helps: the file is the game's, and the tools' own folder has its own title.
            assert!(help.cause.contains("Workspace folder") && help.cause.contains("the game's own files"), "{help:?}");
            assert_eq!(help.steps, [r"Open Settings and choose a shorter Workspace folder, for example C:\DMB.", "Click Save settings, then try again."]);
            assert_eq!(help.action.unwrap().page, "settings");
            let shown = error.translations["zh-CN"].help.clone().unwrap();
            assert!(!shown.cause.is_ascii() && shown.steps.iter().all(|step| !step.is_ascii()));
        }
        assert!(deadlock_core::safety::require_windows_native_path(Path::new(&format!(r"\\?\C:\{}", "w".repeat(256)))).is_ok());
    }
    /// In the folder that the game's compiler works in, a shorter Workspace folder helps nothing: that folder is named,
    /// by its field in Settings. The private copy of the toolset (validation.rs) lies in the Workspace folder.
    #[test]
    fn a_path_too_long_in_the_folder_of_the_tools_names_that_folder() {
        let error = |head: String, tail: &str| -> AppError {
            let path = format!(r"\\?\{head}{}{tail}", "w".repeat(270 - head.len() - tail.len()));
            deadlock_core::safety::require_windows_native_path(Path::new(&path)).unwrap_err().into()
        };
        for (addon, folder, short) in [
            (r"game\citadel_addons\dmb_0011223344556677_custommotion", "Community SDK", r"C:\CSDK13"),
            (r"content\citadel_addons\dmb_0011223344556677", "Community SDK", r"C:\CSDK13"),
            (r"content\csgo_addons\dmb_0011223344556677_model", "Model compiler toolset", r"C:\DMBTools"),
        ] {
            let error = error(format!(r"C:\Tools\{addon}\"), r"\walk.vnmclip_c");
            assert_eq!(error.message, format!("The {folder} folder is too deep for the game's tools: the path of walk.vnmclip_c there has 270 characters, and they open only paths shorter than 260."));
            assert!(error.details.contains(short) && error.details.contains("(270 UTF-16 code units; limit 259)"), "{}", error.details);
            let help = error.help.unwrap();
            let said = format!("{} {} {}", error.details, help.cause, help.steps.join(" "));
            assert!(!said.to_lowercase().contains("workspace") && help.steps.iter().any(|step| step.contains(folder) && step.contains(short)), "{said}");
            assert_eq!(help.action.unwrap().page, "settings");
            assert!(error.translations["zh-CN"].help.as_ref().unwrap().steps.iter().all(|step| !step.is_ascii()));
        }
        for head in [r"C:\Work\v\0011aabb\t\content\csgo_addons\dmb_0011223344556677_model\", r"C:\Work\citadel_addons\", r"C:\Work\content\citadel_addons\mine\"] {
            let error = error(head.into(), r"\walk.vnmclip_c");
            assert!(error.message.starts_with("The path of walk.vnmclip_c is too long for the game's tools: ") && error.details.contains("Choose a shorter workspace"), "{error}");
        }
    }
    /// Preparing an object's file and making a clip: stopped, they say so and
    /// not that the file could not be used.
    #[test]
    fn a_step_stopped_in_blender_is_cancelled() {
        use deadlock_core::process::{CommandSpec, ProcessResult, ToolExecutor};
        struct Never;
        impl ToolExecutor for Never {
            fn run(&self, _: &CommandSpec) -> deadlock_core::Result<ProcessResult> {
                unreachable!()
            }
        }
        let bridge = deadlock_preparation::blender::BlenderBridge { executable: "blender.exe".into(), executor: Arc::new(Never) };
        let (cancel, folder, title) = (CancellationToken::new(), Path::new("C:/nowhere"), "The file could not be prepared");
        cancel.cancel();
        let object = deadlock_preparation::ability_object::prepare(&bridge, &folder.join("a.glb"), folder, "models/a", &cancel).err().unwrap();
        let clip = deadlock_preparation::clip_making::make_packet(&bridge, folder, &folder.join("a.glb"), &folder.join("fit.json"), &deadlock_project::made_clip::MadeClip::new("walk"), &cancel).err().unwrap();
        for error in [object, clip] {
            let shown = AppError::step_failed(title, &error, &cancel);
            assert_eq!((shown.kind.as_str(), shown.message.as_str()), ("cancelled", "Operation cancelled"), "{error}");
            // Nor is the program asked what it is.
            let said = error.to_string();
            let shown = crate::preparation::blender_step_failed(title, error, &bridge, &cancel);
            assert_eq!((shown.kind.as_str(), shown.message.as_str()), ("cancelled", "Operation cancelled"), "{said}");
        }
        assert_eq!(AppError::step_failed(title, "damaged", &CancellationToken::new()).kind, "validation");
        // The steps answer that way: both of Analyze materials, an object's file, a file's animations and a clip.
        let this = include_str!("app.rs").split("mod log_tests").next().unwrap();
        for (source, call, times) in [(this, "::step_failed", 2), (include_str!("objects.rs"), "::blender_step_failed", 1), (include_str!("made_clips.rs"), "::blender_step_failed", 2)] {
            assert_eq!(source.matches(call).count(), times);
        }
    }
}
