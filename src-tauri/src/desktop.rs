use crate::app::{
    AnalysisResult, AppError, Application, IncludedPhysics, LogEntry, ProjectDocument, Result,
    SetupStatus,
};
use deadlock_core::TimingReport;
use deadlock_project::{Project, Settings};
use std::{path::PathBuf, sync::Arc};
use tauri::{image::Image, Emitter, Manager, State};

type AppState<'a> = State<'a, Arc<Application>>;

async fn background<T: Send + 'static>(
    operation: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(operation)
        .await
        .map_err(|error| AppError::new("internal", "The operation stopped unexpectedly", error))?
}

#[tauri::command]
async fn get_settings(state: AppState<'_>) -> Result<Settings> {
    let app = state.inner().clone();
    background(move || app.settings()).await
}
#[tauri::command]
async fn save_settings(state: AppState<'_>, settings: Settings) -> Result<()> {
    let app = state.inner().clone();
    background(move || app.save_settings(&settings)).await
}
/// The window icon of a theme: the plain D, or one of the gradient Ds (the
/// taskbar and the title bar follow it while the app runs).
fn theme_icon(theme: &str) -> Option<Image<'static>> {
    let bytes: &'static [u8] = match theme {
        "violet" => include_bytes!("../icons/icon-violet.png"),
        "mint" => include_bytes!("../icons/icon-mint.png"),
        _ => include_bytes!("../icons/icon.png"),
    };
    Image::from_bytes(bytes).ok()
}
fn apply_theme_icon(window: &tauri::WebviewWindow, theme: &str) {
    if let Some(icon) = theme_icon(theme) {
        let _ = window.set_icon(icon);
    }
}
/// The window icon a theme uses: a built-in theme's own D, a custom theme's chosen one.
fn icon_for(settings: &Settings) -> String {
    settings.custom_themes.iter().find(|p| p.id == settings.theme).map(|p| p.icon.clone()).unwrap_or_else(|| settings.theme.clone())
}
/// Saves the theme at once (not with the tool paths) and switches the window icon.
#[tauri::command]
async fn set_theme(window: tauri::WebviewWindow, state: AppState<'_>, theme: String, icon: Option<String>) -> Result<Settings> {
    let app = state.inner().clone();
    let settings = background(move || {
        let mut settings = app.settings()?;
        settings.theme = theme;
        app.save_settings(&settings)?;
        Ok(settings)
    })
    .await?;
    apply_theme_icon(&window, icon.as_deref().unwrap_or(&icon_for(&settings)));
    Ok(settings)
}
/// Saves the custom themes at once (Settings → Appearance → Customize).
#[tauri::command]
async fn save_theme_presets(state: AppState<'_>, presets: Vec<deadlock_project::ThemePreset>) -> Result<Settings> {
    let app = state.inner().clone();
    background(move || {
        let mut settings = app.settings()?;
        settings.custom_themes = presets;
        app.save_settings(&settings)?;
        Ok(settings)
    })
    .await
}
#[tauri::command]
async fn detect_settings(
    state: AppState<'_>,
    settings: Settings,
    extra_roots: Vec<PathBuf>,
) -> Result<Settings> {
    let app = state.inner().clone();
    background(move || app.detect_settings(settings, extra_roots)).await
}
#[tauri::command]
async fn get_setup_status(state: AppState<'_>, settings: Settings) -> Result<SetupStatus> {
    let app = state.inner().clone();
    background(move || Ok(app.setup_status(&settings))).await
}
/// What this copy of the app was built with; the UI hides choices that are not compiled in.
#[derive(serde::Serialize)]
pub struct Capabilities {
    /// The reference presets (optional data; see deadlock-cloth-authoring/build.rs).
    pub reference_presets: bool,
    /// The included Vindicta cloth reference (optional; copied in by scripts/sync-private-assets.mjs).
    pub vindicta_reference: bool,
}
/// Installed mods after the game's October 16, 2026 attachment change (Build & install → Installed mods).
#[tauri::command]
async fn scan_installed_mods(state: AppState<'_>) -> Result<Vec<crate::installed_mods::InstalledModView>> {
    let app = state.inner().clone();
    background(move || app.installed_mods()).await
}
#[tauri::command]
async fn update_installed_mods(state: AppState<'_>, paths: Vec<PathBuf>) -> Result<Vec<deadlock_pipeline::mod_update::UpdateReport>> {
    let app = state.inner().clone();
    background(move || app.update_installed_mods(paths)).await
}
#[tauri::command]
fn get_capabilities(state: AppState<'_>) -> Capabilities {
    Capabilities { reference_presets: deadlock_pipeline::REFERENCE_PRESETS, vindicta_reference: state.included_reference_available() }
}
/// Whether the hero has extreme proportions (Shiv, Wraith), for a notice at selection.
#[tauri::command]
async fn hero_proportions(state: AppState<'_>, path: String) -> Result<Option<crate::hero_fit::HeroProportions>> {
    let app = state.inner().clone();
    background(move || app.hero_proportions(&path)).await
}
/// Autosave of the open project (no operation lock; a plain file write).
#[tauri::command]
async fn autosave_project(state: AppState<'_>, document: crate::app::ProjectDocument) -> Result<crate::autosave::Autosave> {
    let app = state.inner().clone();
    background(move || app.autosave_project(&document)).await
}
#[tauri::command]
fn clear_autosaves(state: AppState<'_>, id: String) -> Result<()> {
    state.clear_autosaves(&id)
}
/// Whether the last session crashed, and the autosaves that can be restored.
#[tauri::command]
fn session_recovery(state: AppState<'_>) -> crate::autosave::Recovery {
    state.recovery()
}
#[tauri::command]
fn dismiss_recovery(state: AppState<'_>) {
    state.dismiss_recovery()
}
#[tauri::command]
fn restore_autosave(state: AppState<'_>, id: String, file: String) -> Result<crate::app::ProjectDocument> {
    state.restore_autosave(&id, &file)
}
/// Saved physics presets (Fine-tune movement values per part type).
#[tauri::command]
fn physics_presets(state: AppState<'_>) -> Result<Vec<crate::physics_presets::PhysicsPreset>> {
    state.physics_presets()
}
#[tauri::command]
fn save_physics_preset(state: AppState<'_>, name: String, tuning: std::collections::BTreeMap<String, deadlock_project::customization::MotionTuning>) -> Result<Vec<crate::physics_presets::PhysicsPreset>> {
    state.save_physics_preset(&name, tuning)
}
#[tauri::command]
fn delete_physics_preset(state: AppState<'_>, name: String) -> Result<Vec<crate::physics_presets::PhysicsPreset>> {
    state.delete_physics_preset(&name)
}
/// The movement preview packet of the Physics page (binary).
#[tauri::command]
async fn motion_preview(state: AppState<'_>, project: Project) -> Result<tauri::ipc::Response> {
    let app = state.inner().clone();
    background(move || app.motion_preview(project)).await.map(tauri::ipc::Response::new)
}
/// The movement preview's cloth packet written by Analyze (JSON), or null when
/// there is none for this proxy. No operation lease.
#[tauri::command]
async fn preview_cloth(state: AppState<'_>, project: Project, proxy_sha256: String) -> Result<Option<String>> {
    let app = state.inner().clone();
    background(move || app.preview_cloth(project, proxy_sha256)).await
}
/// Test my setup: paths, one material compile and the model compiler probe.
#[tauri::command]
async fn test_setup(state: AppState<'_>, settings: Settings) -> Result<crate::setup_test::SetupTest> {
    let app = state.inner().clone();
    background(move || app.test_setup(settings)).await
}
/// Warnings shown before Build starts (game running, for a build that installs; low space, OneDrive).
#[tauri::command]
async fn prebuild_warnings(state: AppState<'_>, installs: Option<bool>) -> Result<Vec<String>> {
    let app = state.inner().clone();
    background(move || app.prebuild_warnings(installs.unwrap_or(true))).await
}
/// Typical seconds per operation, for the time-left estimate.
#[tauri::command]
fn operation_durations(state: AppState<'_>) -> std::collections::BTreeMap<String, f64> {
    state.operation_durations()
}
/// Live per-field path checks for the Settings page (files only; Blender is asked once per file, `blender_check`).
#[tauri::command]
async fn check_setting_fields(settings: Settings) -> Result<Vec<deadlock_tools::setup_checks::FieldCheck>> {
    background(move || Ok(crate::blender_check::field_checks(&settings, false))).await
}
/// Apply every suggested path fix (Fix all on the Settings page).
#[tauri::command]
async fn fix_setting_fields(settings: Settings) -> Result<Settings> {
    background(move || Ok(deadlock_tools::setup_checks::apply_fixes(&settings))).await
}
#[tauri::command]
async fn import_source_package(
    state: AppState<'_>,
    path: PathBuf,
    project: Project,
) -> Result<Project> {
    let app = state.inner().clone();
    background(move || app.import_source_package(&path, project)).await
}
#[tauri::command]
async fn analyze_materials(state: AppState<'_>, project: Project) -> Result<Project> {
    let app = state.inner().clone();
    background(move || app.analyze_materials(project)).await
}
#[tauri::command]
fn new_project(state: AppState<'_>) -> Result<ProjectDocument> {
    state.new_project()
}
#[tauri::command]
async fn open_project(state: AppState<'_>, path: PathBuf) -> Result<ProjectDocument> {
    let app = state.inner().clone();
    background(move || app.open_project(&path)).await
}
#[tauri::command]
async fn save_project(
    state: AppState<'_>,
    path: PathBuf,
    project: Project,
) -> Result<ProjectDocument> {
    let app = state.inner().clone();
    background(move || app.save_project(&path, project)).await
}
#[tauri::command]
async fn save_project_as(
    state: AppState<'_>,
    path: PathBuf,
    project: Project,
    current: Option<PathBuf>,
) -> Result<crate::app::SavedAs> {
    let app = state.inner().clone();
    background(move || app.save_project_as(&path, project, current.as_deref())).await
}
#[tauri::command]
async fn analyze_dmx(state: AppState<'_>, path: PathBuf) -> Result<AnalysisResult> {
    let app = state.inner().clone();
    background(move || app.analyze_dmx(&path)).await
}
#[tauri::command]
async fn preview_dmx(state: AppState<'_>, path: PathBuf) -> Result<tauri::ipc::Response> {
    let app = state.inner().clone();
    background(move || app.preview_dmx(&path).map(tauri::ipc::Response::new)).await
}
#[tauri::command]
async fn preview_source(state: AppState<'_>, path: PathBuf) -> Result<tauri::ipc::Response> {
    let app = state.inner().clone();
    background(move || app.preview_source(&path).map(tauri::ipc::Response::new)).await
}
#[tauri::command]
async fn get_heroes(state: AppState<'_>, all_models: bool) -> Result<deadlock_components::unread::Listed<crate::app::HeroModel>> {
    let app = state.inner().clone();
    background(move || app.heroes(all_models)).await
}
#[tauri::command]
async fn select_hero(state: AppState<'_>, project: Project, path: String) -> Result<Project> {
    let app = state.inner().clone();
    background(move || app.select_hero(project, &path)).await
}
#[tauri::command]
async fn copy_project_for_hero(state: AppState<'_>, project: Project, path: String) -> Result<deadlock_project::hero_copy::HeroCopy> {
    let app = state.inner().clone();
    background(move || app.copy_for_hero(project, &path)).await
}
#[tauri::command]
async fn included_physics(state: AppState<'_>, hero_path: String) -> Result<IncludedPhysics> {
    let app = state.inner().clone();
    background(move || app.included_physics(&hero_path)).await
}
#[tauri::command]
async fn validate_asset_path(path: PathBuf, kind: crate::intake::AssetKind) -> Result<String> {
    background(move || crate::intake::validate_asset_path(&path, kind)).await
}
/// For each path, whether nothing is there now (`intake::files_gone`; no lease).
#[tauri::command]
async fn files_gone(paths: Vec<PathBuf>) -> Result<Vec<bool>> {
    background(move || Ok(crate::intake::files_gone(&paths))).await
}
#[tauri::command]
fn cancel_operation(state: AppState<'_>) {
    state.cancel();
}
#[tauri::command]
fn get_timing_report(state: AppState<'_>) -> Option<TimingReport> {
    state.get_timings()
}
#[tauri::command]
async fn read_timing_report(path: PathBuf) -> Result<TimingReport> {
    background(move || deadlock_core::timing::read_report(&path).map_err(AppError::from)).await
}
/// Step timings → Run: the open project, whose runs are kept from now on.
#[tauri::command]
fn set_timing_project(state: AppState<'_>, project: Option<String>) {
    state.set_timing_project(project);
}
#[tauri::command]
async fn get_timing_runs(state: AppState<'_>, project: String) -> Result<Vec<crate::timing_runs::TimingRun>> {
    let app = state.inner().clone();
    background(move || Ok(app.timing_runs(&project))).await
}
#[tauri::command]
async fn read_timing_run(state: AppState<'_>, run_id: String) -> Result<TimingReport> {
    let app = state.inner().clone();
    background(move || app.timing_run(&run_id)).await
}
#[tauri::command]
fn get_log_entries(state: AppState<'_>) -> Vec<LogEntry> {
    state.log_entries()
}
#[tauri::command]
async fn get_log_text(state: AppState<'_>) -> Result<String> {
    let app = state.inner().clone();
    background(move || app.log_text()).await
}
#[tauri::command]
async fn save_log(state: AppState<'_>, path: PathBuf) -> Result<()> {
    let app = state.inner().clone();
    background(move || app.save_log(&path)).await
}
#[tauri::command]
async fn list_tool_logs(state: AppState<'_>) -> Result<Vec<crate::app::ToolLogFile>> {
    let app = state.inner().clone();
    background(move || app.tool_logs()).await
}
#[tauri::command]
async fn read_tool_log(
    state: AppState<'_>,
    path: PathBuf,
    offset: u64,
    limit: usize,
) -> Result<crate::app::ToolLogPage> {
    let app = state.inner().clone();
    background(move || app.read_tool_log(&path, offset, limit)).await
}
#[tauri::command]
async fn inspect_project(
    state: AppState<'_>,
    project: Project,
) -> Result<crate::workflows::ProjectInspection> {
    let app = state.inner().clone();
    background(move || app.inspect_project(project)).await
}
#[tauri::command]
async fn prepare_project(
    state: AppState<'_>,
    project: Project,
    offline: bool,
) -> Result<crate::workflows::ProjectPreparation> {
    let app = state.inner().clone();
    background(move || app.prepare_project(project, offline)).await
}
#[tauri::command]
async fn build_project(
    state: AppState<'_>,
    project: Project,
    overwrite_output: bool,
    overwrite_install: bool,
    project_path: Option<PathBuf>,
) -> Result<crate::workflows::ProjectBuild> {
    let app = state.inner().clone();
    background(move || {
        app.build_project(project, overwrite_output, overwrite_install, project_path)
    })
    .await
}
#[tauri::command]
async fn install_project(
    state: AppState<'_>,
    project: Project,
    path: PathBuf,
    overwrite: bool,
) -> Result<crate::workflows::InstalledProject> {
    let app = state.inner().clone();
    background(move || app.install_project(project, &path, overwrite)).await
}
#[tauri::command]
async fn validate_original(
    state: AppState<'_>,
    project: Project,
    compile: bool,
) -> Result<deadlock_pipeline::model_compile::OriginalValidation> {
    let app = state.inner().clone();
    background(move || app.validate_original(project, compile)).await
}

pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|host| {
            let config = host.path().app_config_dir()?;
            let resources = if cfg!(debug_assertions) {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .parent()
                    .unwrap()
                    .to_path_buf()
            } else {
                host.path().resource_dir()?
            };
            let application = Arc::new(Application::with_resources(config.clone(), resources)?);
            application.begin_session();
            // The marker takes the line of a failed allocation (`main.rs`).
            let _ = crate::out_of_memory::watch(&application.session_marker());
            let handle = host.handle().clone();
            application.set_log_sink(Arc::new(move |entry| {
                let _ = handle.emit("build-log", entry);
            }));
            let handle = host.handle().clone();
            application.set_qr_sink(Arc::new(move |code| {
                let _ = handle.emit("steam-qr", code);
            }));
            let handle = host.handle().clone();
            application.set_timing_sink(Arc::new(move |event| {
                let _ = handle.emit("timing-event", event);
            }));
            // Copy legacy settings once into the new application's own location.
            // The original settings file remains the working reference's property.
            if !config.join("settings.json").exists() {
                if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                    let legacy = PathBuf::from(local).join("DeadlockModBuilder/settings.json");
                    if legacy.is_file() {
                        match Settings::load(&legacy) {
                            Ok(settings) => application.save_settings(&settings)?,
                            Err(error) => {
                                application.append_log(
                                    "warning",
                                    &format!("Existing settings could not be imported: {error}"),
                                )?;
                            }
                        }
                    }
                }
            }
            // The saved theme's icon from the first frame on.
            if let (Ok(settings), Some(window)) = (application.settings(), host.get_webview_window("main")) {
                apply_theme_icon(&window, &icon_for(&settings));
            }
            // A close request sent to the window library's hidden helper window
            // goes to the app's window instead of destroying the helper.
            #[cfg(windows)]
            {
                let guarded = host
                    .get_webview_window("main")
                    .ok_or_else(|| "the main window was not found".to_string())
                    .and_then(|window| window.hwnd().map_err(|error| error.to_string()))
                    .and_then(|main| crate::helper_window::install_for_main(main.0 as isize));
                if let Err(error) = guarded {
                    let _ = application.append_log("warning", &format!("Helper window guard not installed: {error}"));
                }
            }
            crate::effect_player::commands::connect(&application, host.handle().clone());
            host.manage(application);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = window.state::<Arc<Application>>();
                if app.is_busy() {
                    api.prevent_close();
                    app.cancel();
                    let _ = app.append_log(
                        "info",
                        "Cancellation requested. Close the window after the operation has stopped.",
                    );
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            set_theme,
            save_theme_presets,
            detect_settings,
            get_setup_status,
            get_capabilities,
            scan_installed_mods,
            update_installed_mods,
            check_setting_fields,
            hero_proportions,
            prebuild_warnings,
            operation_durations,
            fix_setting_fields,
            test_setup,
            motion_preview,
            preview_cloth,
            autosave_project,
            clear_autosaves,
            session_recovery,
            dismiss_recovery,
            restore_autosave,
            physics_presets,
            save_physics_preset,
            delete_physics_preset,
            import_source_package,
            analyze_materials,
            new_project,
            open_project,
            save_project,
            save_project_as,
            analyze_dmx,
            preview_dmx,
            preview_source,
            get_heroes,
            select_hero,
            copy_project_for_hero,
            included_physics,
            validate_asset_path,
            files_gone,
            cancel_operation,
            get_timing_report,
            read_timing_report,
            set_timing_project,
            get_timing_runs,
            read_timing_run,
            get_log_entries,
            get_log_text,
            save_log,
            list_tool_logs,
            read_tool_log,
            inspect_project,
            prepare_project,
            build_project,
            install_project,
            validate_original,
            crate::preparation::commands::preparation_inspect,
            crate::preparation::commands::preparation_suggest,
            crate::preparation::commands::preparation_save_mapping_preset,
            crate::preparation::commands::preparation_review,
            crate::preparation::commands::preparation_earlier_leg_way,
            crate::preparation::commands::preparation_handoff_check,
            crate::preparation::commands::preparation_weapon_preview,
            crate::preparation::commands::preparation_convert,
            crate::preparation::commands::preparation_accept,
            crate::preparation::commands::preparation_resume,
            crate::preparation::commands::moving_part_bones,
            crate::preparation::commands::chest_pair_found,
            crate::preparation::commands::chest_pair_moves,
            crate::preparation::commands::preparation_open_blend,
            crate::preparation::commands::outfit_save,
            crate::preparation::commands::outfit_load,
            crate::setup::commands::setup_defaults,
            crate::setup::commands::setup_manual_preview,
            crate::setup::commands::setup_manual_export,
            crate::setup::commands::setup_verify_files,
            crate::setup::commands::setup_acquire,
            crate::setup::commands::setup_steam_sign_in,
            crate::setup::commands::setup_validate_existing,
            crate::setup::commands::setup_use_toolset,
            crate::catalogs::commands::discover_components,
            crate::catalogs::commands::discover_extras,
            crate::catalogs::commands::extras_readable,
            crate::catalogs::commands::discover_variants,
            crate::catalogs::commands::discover_weapon_models,
            crate::catalogs::commands::preview_image,
            crate::catalogs::commands::file_stamps,
            crate::catalogs::commands::preview_extra,
            crate::catalogs::commands::app_volume_sample,
            crate::name_trace::commands::name_picture_source,
            crate::catalogs::commands::hero_scene,
            crate::catalogs::commands::replacement_color_scene,
            crate::catalogs::commands::effect_trees,
            crate::catalogs::commands::ambient_effects,
            crate::catalogs::commands::effect_preview,
            crate::sound_edit::commands::sound_edit_preview,
            crate::items::commands::item_catalog,
            crate::items::commands::item_names_state,
            crate::hero_tags::commands::hero_tags_state,
            crate::hero_tags::commands::hero_colors_state,
            crate::hero_tags::commands::name_area_state,
            crate::items::commands::game_names,
            crate::objects::commands::ability_object_catalog,
            crate::objects::commands::prepare_ability_object,
            crate::objects::commands::prepare_reload_door,
            crate::objects::commands::ability_object_fit,
            crate::objects::commands::ability_object_motion,
            crate::row_states::commands::row_states,
            crate::clips::commands::motion_catalog,
            crate::clips::commands::clip_fit,
            crate::clips::commands::clip_preview,
            crate::made_clips::commands::made_clip_check,
            crate::made_clips::commands::made_clip_actions,
            crate::made_clips::commands::make_clip,
            crate::made_clips::commands::made_clip_report,
            crate::made_clips::commands::made_clip_preview,
            crate::taken_clips::commands::taken_clip_heroes,
            crate::taken_clips::commands::taken_clip_check,
            crate::taken_clips::commands::taken_clip_sources,
            crate::taken_clips::commands::taken_clip_report,
            crate::taken_clips::commands::taken_clip_preview,
            crate::effect_player::commands::effect_player_play,
            crate::effect_player::commands::effect_player_edit,
            crate::effect_player::commands::effect_player_control,
            crate::effect_player::commands::effect_player_stop,
            crate::effect_player::commands::effect_player_state,
            crate::effect_player::commands::effect_player_frame,
            crate::diagnostics::commands::tool_candidates,
            crate::diagnostics::commands::tool_diagnostics,
            crate::diagnostics::commands::validate_blender,
            crate::diagnostics::commands::open_output_folder,
            crate::cloth_authoring::commands::skirt_analyze,
            crate::cloth_authoring::commands::skirt_author,
            crate::cloth_authoring::commands::cloth_setup,
            crate::installed_mods::commands::set_installed_mod_label,
            crate::installed_mods::commands::show_installed_mod,
            crate::installed_mods::commands::show_project_file,
            crate::installed_mods::commands::check_hero_tags,
            crate::installed_mods::commands::rebuild_hero_tags,
            crate::installed_mods::commands::reset_hero_tags,
            crate::installed_mods::commands::check_items_file,
            crate::installed_mods::commands::rewrite_items_file,
            crate::installed_mods::commands::apply_project_items,
            crate::installed_mods::commands::project_items_state,
            crate::installed_mods::commands::take_back_item,
            crate::installed_mods::commands::items_counts,
            crate::installed_mods::commands::reset_items,
            crate::installed_mods::commands::make_item_pack,
            crate::installed_mods::commands::check_map_textures_file,
            crate::installed_mods::commands::rewrite_map_textures_file,
            crate::installed_mods::commands::apply_project_map_textures,
            crate::installed_mods::commands::project_map_textures_state,
            crate::installed_mods::commands::take_back_map_texture,
            crate::installed_mods::commands::map_textures_counts,
            crate::installed_mods::commands::reset_map_textures,
            crate::installed_mods::commands::make_map_texture_pack,
            crate::map_pictures::commands::map_picture_list,
            crate::map_pictures::commands::map_picture_preview,
            crate::map_pictures::commands::map_sheet_thumbnails,
            crate::map_pictures::commands::map_source_size,
            crate::reset_questions::commands::log_reset_question,
            crate::page_errors::commands::log_page_error,
            crate::vpk_slots::commands::get_vpk_slots,
            crate::vpk_slots::commands::choose_free_vpk_slot,
            crate::storage::commands::storage_report,
            crate::storage::commands::storage_clear,
            crate::storage::commands::project_linked_by,
            crate::storage::commands::storage_find_projects
        ])
        .build(tauri::generate_context!())
        .map(|app| {
            app.run(|handle, event| {
                // A normal exit; a crash leaves the session marker for recovery.
                if let tauri::RunEvent::Exit = event {
                    if let Some(application) = handle.try_state::<Arc<Application>>() {
                        // No effect player outlives the app.
                        application.effect_player_stop();
                        application.end_session();
                    }
                }
            })
        });
    if let Err(error) = result {
        eprintln!("Deadlock Mod Builder could not start: {error}");
    }
}
