//! Test my setup: checks every path in Settings, compiles one small material
//! with the Community SDK and asks the model compiler which ModelDoc format it
//! reads, then removes everything it made. Catches crossed or missing tools
//! before the first real build. It does not compile a hero.
use crate::app::{AppError, Application, Result};
use deadlock_core::{safety, CancellationToken, TimingRecorder};
use deadlock_project::Settings;
use deadlock_tools::setup_checks::{FieldCheck, State};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// One part of the setup test.
#[derive(Debug, Clone, Serialize)]
pub struct SetupTestStep {
    pub name: String,
    pub passed: bool,
    /// What was checked, or what was found.
    pub detail: String,
    /// Why it failed, with the same help as other errors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<AppError>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetupTest {
    pub passed: bool,
    pub steps: Vec<SetupTestStep>,
    /// Optional tools that are not set or not found: the test can pass without them, but these
    /// lines say what cannot be done until they are (shown with the result and its notification).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// The material the test compiles: a plain grey pbr.vfx material like the
/// ones preparation writes, without textures.
const TEST_MATERIAL: &str = "// Deadlock Mod Builder setup test; deleted after the test.\nLayer0\n{\n\tshader \"pbr.vfx\"\n\tF_USE_NPR_LIGHTING 1\n\tTextureColor1 \"[1.000000 1.000000 1.000000 0.000000]\"\n\tg_vColorTint1 \"[0.500000 0.500000 0.500000 0.000000]\"\n}\n";

const FIELD_NAMES: [(&str, &str); 11] = [
    ("workspace", "Workspace folder"),
    ("deadlock", "Deadlock game folder"),
    ("pak", "Deadlock pak01_dir.vpk"),
    ("source2viewer", "Source2Viewer CLI"),
    ("resourcecompiler", "Resource compiler"),
    ("csdk", "Community SDK"),
    ("cswin", "Model compiler"),
    ("cswin_resourcecompiler", "Model resource compiler"),
    ("model_game", "Model game folder"),
    ("vpk_tool", "VPK tool"),
    ("blender", "Blender"),
];

fn step(name: &str, outcome: Result<String>) -> SetupTestStep {
    match outcome {
        Ok(detail) => SetupTestStep { name: name.into(), passed: true, detail, error: None },
        Err(error) => SetupTestStep { name: name.into(), passed: false, detail: error.message.clone(), error: Some(error) },
    }
}

/// Removes the folders the test created (never one that existed before).
struct Created(Vec<PathBuf>);
impl Created {
    fn folder(&mut self, path: PathBuf) -> PathBuf {
        if !path.exists() {
            self.0.push(path.clone());
        }
        path
    }
}
impl Drop for Created {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}

fn random_hex() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// Blender is optional (a game-ready model needs none), but without it no Blender, FBX, glTF or
/// MMD model can be prepared.
pub const BLENDER_NOT_SET: &str = "Blender is not set: Blender, FBX, glTF and MMD models cannot be prepared until it is.";
pub const BLENDER_NOT_FOUND: &str = "Blender is not found at its path in Settings: Blender, FBX, glTF and MMD models cannot be prepared until it is.";
/// These say `as Blender in Settings`, by which the page knows the field to open (`namesBlender`).
pub const BLENDER_NOT_STARTED: &str = "The program chosen as Blender in Settings could not be started: Blender, FBX, glTF and MMD models cannot be prepared until it can.";
pub const BLENDER_IS_OTHER: &str = "The program chosen as Blender in Settings is not Blender: Blender, FBX, glTF and MMD models cannot be prepared until blender.exe is chosen there.";
/// Blender under another name, by the field's own line.
pub const BLENDER_OTHER_NAME: &str = "The file chosen as Blender in Settings is not blender.exe: Blender, FBX, glTF and MMD models cannot be prepared until blender.exe is chosen there.";
/// Every one of them goes through Prepare model, which refuses such a version.
pub const BLENDER_NOT_SUPPORTED: &str = "The program chosen as Blender in Settings is of a version that the app does not support: Blender, FBX, glTF and MMD models cannot be prepared with it.";

/// What the optional tools in Settings leave undone (empty when nothing), by `blender_check::field_checks`.
pub fn setup_notes(settings: &Settings, checks: &[FieldCheck]) -> Vec<String> {
    checks
        .iter()
        .filter(|c| c.field == "blender" && matches!(c.state, State::Warning | State::Problem))
        .map(|c| {
            use crate::blender_check::{NOT_BLENDER, NOT_STARTED, NOT_SUPPORTED};
            match c.message.as_str() {
                _ if settings.blender.trim().is_empty() => BLENDER_NOT_SET,
                NOT_STARTED => BLENDER_NOT_STARTED,
                NOT_BLENDER => BLENDER_IS_OTHER,
                "This is not blender.exe." if c.state == State::Problem => BLENDER_IS_OTHER,
                "This is not blender.exe." => BLENDER_OTHER_NAME,
                line if line.contains(NOT_SUPPORTED) => BLENDER_NOT_SUPPORTED,
                _ => BLENDER_NOT_FOUND,
            }
            .to_string()
        })
        .collect()
}

/// Settings paths that stop a build. Blender, which is optional, does not fail the step;
/// the step's result names it (`setup_notes`).
pub fn path_step(settings: &Settings, checks: &[FieldCheck]) -> SetupTestStep {
    let problems: Vec<String> = checks
        .iter()
        .filter(|c| c.state == State::Problem && c.field != "blender")
        .map(|c| {
            let name = FIELD_NAMES.iter().find(|(key, _)| *key == c.field).map_or(c.field.as_str(), |(_, name)| name);
            format!("{name}: {}", c.message)
        })
        .collect();
    let notes = setup_notes(settings, checks);
    let outcome = if problems.is_empty() && notes.is_empty() {
        Ok("Every path in Settings points at the right file or folder.".to_string())
    } else if problems.is_empty() {
        Ok(format!("Every required path in Settings points at the right file or folder. {}", notes.join(" ")))
    } else {
        Err(AppError::validation("Settings has a wrong path. Fix the paths marked in red in Settings (Fix all marked paths can help).", problems.join("\n")))
    };
    step("Paths in Settings", outcome)
}

impl Application {
    pub fn test_setup(&self, settings: Settings) -> Result<SetupTest> {
        self.operation("Test my setup", |clock, token| {
            let checks = crate::blender_check::field_checks(&settings, true);
            let mut steps = vec![path_step(&settings, &checks)];
            let (runner, _logs) = self.create_runner(clock, token)?;
            steps.push(step("Material compiler (Community SDK)", self.test_material(&settings, &runner, clock, token)));
            steps.push(step("Model compiler (Reduced CSDK 13 or model toolset)", self.test_model_compiler(&settings, &runner, clock, token)));
            Ok(SetupTest { passed: steps.iter().all(|s| s.passed), steps, notes: setup_notes(&settings, &checks) })
        })
        .map(|(result, _)| result)
    }

    fn test_material(&self, settings: &Settings, runner: &deadlock_core::process::Runner, clock: &TimingRecorder, token: &CancellationToken) -> Result<String> {
        let target_game = deadlock_tools::toolchain::sdk_game(settings)?;
        let csdk = safety::resolve_path(Path::new(&settings.csdk))?;
        let addon = format!("dmb_setup_test_{}", &random_hex()[..8]);
        let mut created = Created(vec![]);
        let content = created.folder(safety::inside(&csdk, &format!("content/citadel_addons/{addon}"))?);
        let game = created.folder(safety::inside(&csdk, &format!("game/citadel_addons/{addon}"))?);
        let source = safety::inside(&content, "materials/dmb_setup_test.vmat")?;
        let output = safety::inside(&game, "materials/dmb_setup_test.vmat_c")?;
        safety::atomic_write(&source, TEST_MATERIAL.as_bytes())?;
        let compiler = Path::new(&settings.resourcecompiler);
        deadlock_tools::compiler::compile_resource(runner, compiler, &source, &output, Some(&target_game), clock, None, token)?;
        Ok(format!("Compiled a test material with {}.", shown_path(compiler)))
    }

    fn test_model_compiler(&self, settings: &Settings, runner: &deadlock_core::process::Runner, clock: &TimingRecorder, token: &CancellationToken) -> Result<String> {
        let toolset = deadlock_tools::toolchain::select(settings, true)?;
        let paths = toolset.paths(&random_hex())?;
        let mut created = Created(vec![]);
        let content = created.folder(paths.content);
        let game = created.folder(paths.game);
        std::fs::create_dir_all(&content).map_err(|e| AppError::io("Could not create the test folder", e))?;
        std::fs::create_dir_all(&game).map_err(|e| AppError::io("Could not create the test folder", e))?;
        let report = created.folder(std::env::temp_dir().join(format!("dmb_setup_test_{}", &random_hex()[..8])));
        std::fs::create_dir_all(&report).map_err(|e| AppError::io("Could not create the test folder", e))?;
        let probe = deadlock_tools::compiler::detect_target(&toolset, runner, &content, &game, &report.join("format.json"), "auto", clock, None, token)?;
        let format = probe.target.map_or("an unknown format".to_string(), |t| format!("ModelDoc format {t}"));
        if toolset.backend == "csdk" {
            return Ok(format!("The Community SDK compiles the models: its compiler answers and reads {format}. No separate model toolset is needed. Compile your hero once to be sure it builds."));
        }
        Ok(format!("The {} model compiler answers and reads {format}. Compile your hero once to be sure it builds.", toolset.backend))
    }
}

/// A settings path as the user reads it: without Windows' mark for long paths, on Windows with one kind of separator
/// (a path typed or detected with `/` keeps working, but reads oddly beside `\`).
fn shown_path(path: &Path) -> String {
    let text = safety::plain_path(path).display().to_string();
    if cfg!(windows) { text.replace('/', "\\") } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_shown_path_uses_one_kind_of_separator() {
        let shown = shown_path(Path::new("C:/Tools\\SDK/game/bin\\win64/resourcecompiler.exe"));
        if cfg!(windows) {
            assert_eq!(shown, "C:\\Tools\\SDK\\game\\bin\\win64\\resourcecompiler.exe");
        } else {
            assert!(!shown.is_empty());
        }
    }
    #[test]
    fn an_empty_setup_fails_every_step_with_help_and_leaves_nothing_behind() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let result = app.test_setup(Settings::default()).unwrap();
        assert!(!result.passed);
        assert_eq!(result.steps.len(), 3);
        for s in &result.steps {
            assert!(!s.passed, "{s:?}");
            assert!(s.error.is_some(), "{s:?}");
        }
        assert!(result.steps[1].detail.contains("Community SDK"), "{:?}", result.steps[1]);
        // A Community SDK without its compiler fails before anything is written.
        let csdk = temp.path().join("csdk");
        std::fs::create_dir_all(csdk.join("game/citadel")).unwrap();
        std::fs::write(csdk.join("game/citadel/gameinfo.gi"), b"gameinfo").unwrap();
        let settings = Settings { csdk: csdk.to_string_lossy().into_owned(), ..Settings::default() };
        let result = app.test_setup(settings).unwrap();
        assert!(!result.steps[1].passed);
        assert!(!csdk.join("content").exists() && !csdk.join("game/citadel_addons").exists());
    }
    /// Blender is optional: an empty Blender does not fail the paths step, but the step and the
    /// result say what cannot be done until it is set.
    #[test]
    fn an_empty_blender_is_named_with_what_it_leaves_undone() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let result = app.test_setup(Settings::default()).unwrap();
        assert_eq!(result.notes, vec![BLENDER_NOT_SET.to_string()]);
        assert!(BLENDER_NOT_SET.contains("Blender, FBX, glTF and MMD models"));
        let set = Settings { blender: temp.path().join("missing/blender.exe").to_string_lossy().into_owned(), ..Settings::default() };
        assert_eq!(app.test_setup(set).unwrap().notes, vec![BLENDER_NOT_FOUND.to_string()]);
        let found = temp.path().join("Blender/blender.exe");
        std::fs::create_dir_all(found.parent().unwrap()).unwrap();
        std::fs::write(&found, b"x").unwrap();
        // As a step that Blender itself answered leaves it.
        deadlock_preparation::blender_answer::remember(&found, deadlock_preparation::blender_answer::Answer::Blender);
        let set = Settings { blender: found.to_string_lossy().into_owned(), ..Settings::default() };
        assert!(app.test_setup(set).unwrap().notes.is_empty());
        let shown = serde_json::to_value(SetupTest { passed: true, steps: vec![], notes: vec![] }).unwrap();
        assert!(shown.get("notes").is_none(), "{shown}");
    }
    /// Each line of the field has its note. A Blender under another name is not called another program.
    #[test]
    fn the_note_for_blender_gives_the_reason_of_the_field() {
        let temp = tempfile::tempdir().unwrap();
        let note = |path: &std::path::Path| {
            let settings = Settings { blender: path.display().to_string(), ..Settings::default() };
            setup_notes(&settings, &deadlock_tools::setup_checks::field_checks(&settings))
        };
        let file = temp.path().join("other.exe");
        assert_eq!(note(&file), [BLENDER_NOT_FOUND]);
        assert_eq!(note(temp.path()), [BLENDER_NOT_FOUND]);
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(note(&file), [BLENDER_IS_OTHER]);
        std::fs::create_dir_all(temp.path().join("5.2").join("scripts")).unwrap();
        assert_eq!(note(&file), [BLENDER_OTHER_NAME]);
    }
    /// Another program at Blender is a note; any other wrong path fails the step, with or without it.
    #[test]
    fn a_wrong_blender_does_not_fail_the_paths_step_and_every_other_wrong_path_does() {
        let check = |field: &str, state| FieldCheck { field: field.into(), state, message: "wrong".into(), fix: None, backend: None, layout: None };
        let settings = Settings { blender: r"C:\Tools\blender.exe".into(), ..Settings::default() };
        for state in [State::Problem, State::Warning] {
            let step = path_step(&settings, &[check("pak", State::Ok), check("blender", state)]);
            assert!(step.passed && step.detail.ends_with(BLENDER_NOT_FOUND), "{step:?}");
        }
        assert!(path_step(&settings, &[check("blender", State::Ok)]).detail.starts_with("Every path in Settings"));
        for (field, name) in FIELD_NAMES.iter().filter(|(field, _)| *field != "blender") {
            let step = path_step(&settings, &[check(field, State::Problem), check("blender", State::Problem)]);
            assert!(!step.passed);
            assert_eq!(step.error.unwrap().details, format!("{name}: wrong"));
        }
        // One run asks once: its step and its notes come from the same answer.
        assert_eq!(include_str!("setup_test.rs").split("mod tests").next().unwrap().matches("field_checks(").count(), 1);
    }
    /// The details of "Paths in Settings" name every wrong path, the model compiler's too:
    /// the step still carries the help for wrong paths, and the next step its own.
    #[test]
    fn the_paths_step_carries_the_help_for_wrong_paths_and_other_steps_their_own() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let result = app.test_setup(Settings::default()).unwrap();
        let paths = &result.steps[0];
        assert_eq!(paths.name, "Paths in Settings");
        let error = paths.error.as_ref().unwrap();
        assert!(error.details.to_lowercase().contains("model compiler") || error.details.contains("Community SDK"), "{error:?}");
        let help = error.help.as_ref().expect("help for wrong paths");
        assert!(help.cause.contains("paths in Settings"), "{help:?}");
        assert!(help.steps.iter().any(|s| s.contains("marked in red")), "{help:?}");
        assert_eq!(help.action.as_ref().map(|a| a.page.as_str()), Some("settings"));
        let compiler = result.steps[1].error.as_ref().and_then(|e| e.help.as_ref()).expect("the model compiler step keeps its help");
        assert_ne!(compiler, help);
    }
}

#[cfg(test)]
mod real_tests {
    /// The setup test's material at the longest paths, through the real compiler. DMB_CSDK_COPY: a copy of the Community SDK that
    /// may be written to, never the one in use.
    #[test]
    #[ignore = "needs DMB_CSDK_COPY (a copy of the Community SDK) and writes into it"]
    fn the_real_compiler_takes_paths_of_up_to_259_characters() {
        use super::*;
        let Ok(copy) = std::env::var("DMB_CSDK_COPY") else { return };
        let settings = Settings { resourcecompiler: format!(r"{copy}\game\bin\win64\resourcecompiler.exe"), csdk: copy, ..Settings::default() };
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let target_game = deadlock_tools::toolchain::sdk_game(&settings).unwrap();
        let csdk = safety::resolve_path(Path::new(&settings.csdk)).unwrap();
        let plain = |path: &Path| safety::plain_path(path).as_os_str().len();
        let mut taken = vec![];
        // The setup test's own colour becomes a texture named after the material, which is longer than it; a picture of the SDK does not.
        let pictures = TEST_MATERIAL.replace("[1.000000 1.000000 1.000000 0.000000]", "materials/default/default_mask.tga");
        assert_ne!(pictures, TEST_MATERIAL);
        for (length, text) in [140, 255, 256, 258, 259, 260].map(|length| (length, pictures.as_str())).into_iter().chain([(140, TEST_MATERIAL), (232, TEST_MATERIAL), (255, TEST_MATERIAL)]) {
            let addon = format!("dmb_setup_test_{}", &random_hex()[..8]);
            let mut created = Created(vec![]);
            let content = created.folder(safety::inside(&csdk, &format!("content/citadel_addons/{addon}")).unwrap());
            let game = created.folder(safety::inside(&csdk, &format!("game/citadel_addons/{addon}")).unwrap());
            let name = "w".repeat(length - plain(&content.join("materials/.vmat")));
            let source = safety::inside(&content, &format!("materials/{name}.vmat")).unwrap();
            let output = safety::inside(&game, &format!("materials/{name}.vmat_c")).unwrap();
            assert_eq!((plain(&source), plain(&output)), (length, length - 1));
            safety::atomic_write(&source, text.as_bytes()).unwrap();
            let result = app.operation("Compile at a long path", |clock, token| {
                let (runner, _logs) = app.create_runner(clock, token)?;
                Ok(deadlock_tools::compiler::compile_resource(&runner, Path::new(&settings.resourcecompiler), &source, &output, Some(&target_game), clock, None, token)?)
            });
            println!("== {length}{}: {}", if text == TEST_MATERIAL { " own colour" } else { "" }, match &result { Ok((made, _)) => format!("compiled, uses {:?}", made.resource_references), Err(error) => format!("{error}") });
            let mut folders = vec![content, game];
            while let Some(folder) = folders.pop() {
                for entry in std::fs::read_dir(folder).into_iter().flatten() {
                    let path = entry.unwrap().path();
                    if path.is_dir() { folders.push(path) } else { println!("   {} characters, {} bytes: {}", plain(&path), path.metadata().unwrap().len(), path.file_name().unwrap().to_string_lossy()) }
                }
            }
            taken.push((length, result.is_ok()));
        }
        assert_eq!(taken, [(140, true), (255, true), (256, true), (258, true), (259, true), (260, false), (140, true), (232, true), (255, false)]);
    }
    /// Runs the setup test with the settings file in DMB_SETTINGS (run with --ignored).
    #[test]
    #[ignore = "needs the real tools"]
    fn real_setup() {
        let Ok(path) = std::env::var("DMB_SETTINGS") else { return };
        let settings: deadlock_project::Settings = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let app = crate::app::Application::new(temp.path().join("state")).unwrap();
        let result = app.test_setup(settings.clone()).unwrap();
        for s in &result.steps {
            println!("{}: {} — {}{}", s.name, s.passed, s.detail, s.error.as_ref().map(|e| format!(" [{}]", e.details)).unwrap_or_default());
        }
        assert!(result.passed);
        let addons = std::path::Path::new(&settings.csdk).join("content/citadel_addons");
        assert!(!std::fs::read_dir(addons).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("dmb_setup_test")));
    }
}
