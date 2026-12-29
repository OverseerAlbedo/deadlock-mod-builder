//! The path fields of Settings with what the program chosen as Blender answers, so that Settings says the same as a step
//! that failed because of it (`preparation::blender_step_failed`).
use deadlock_preparation::{blender, blender_answer::{self, Answer}};
use deadlock_project::Settings;
use deadlock_tools::setup_checks::{self, FieldCheck, State};
use std::{path::{Path, PathBuf}, time::Duration};

/// How long Settings waits for a program at most. One that takes longer is told at the next question.
const WAIT: Duration = Duration::from_secs(1);
pub const NOT_STARTED: &str = "This program could not be started.";
pub const NOT_BLENDER: &str = "This is not Blender.";
/// In the line of an unsupported version, after its number.
pub const NOT_SUPPORTED: &str = ", which the app does not support. Supported: ";

/// `setup_checks::field_checks`, with Blender's field by what the program answers. It is started only when it is named
/// blender.exe, and once for the same file (`blender_answer`); `again`: once more when it was not known to be Blender.
pub fn field_checks(settings: &Settings, again: bool) -> Vec<FieldCheck> {
    let mut checks = setup_checks::field_checks(settings);
    let path = PathBuf::from(settings.blender.trim());
    if let Some(check) = checks.iter_mut().find(|check| check.field == "blender") {
        let answer = if check.state == State::Ok { let program = path.clone(); blender_answer::answer(&path, WAIT, again, move || ask(&program)) } else { blender_answer::known(&path) };
        let wrong = match answer {
            Some(Answer::Fault(blender::Fault::NotStarted)) => NOT_STARTED.into(),
            Some(Answer::Fault(blender::Fault::NotBlender)) => NOT_BLENDER.into(),
            // A problem, not a warning: Prepare model refuses it (`blender::validate`).
            Some(Answer::Unsupported([major, minor, patch])) => format!("This is Blender {major}.{minor}.{patch}{NOT_SUPPORTED}{}.", blender::SUPPORTED_DESCRIPTION),
            Some(Answer::Blender | Answer::Unclear) | None => return checks,
        };
        check.state = State::Problem;
        check.message = wrong;
    }
    checks
}
/// The question of a failed step, outside any operation: its tool log is not kept.
fn ask(program: &Path) -> Answer {
    let Ok(folder) = tempfile::tempdir() else { return Answer::Unclear };
    let Ok(runner) = deadlock_core::process::Runner::new(folder.path(), Default::default(), Default::default()) else { return Answer::Unclear };
    blender::tell(program, &runner)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::app::Application;

    fn blender_of(checks: &[FieldCheck]) -> (State, &str) {
        let check = checks.iter().find(|check| check.field == "blender").unwrap();
        (check.state, &check.message)
    }
    /// Settings does not call a program right that a step has to refuse.
    #[test]
    fn settings_says_of_a_wrong_blender_what_a_failed_step_says() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let windows = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32").join("where.exe");
        let ([text, other], system) = (["text", "other"].map(|name| temp.path().join(name).join("blender.exe")), temp.path().join("program.exe"));
        for path in [&text, &other] { std::fs::create_dir_all(path.parent().unwrap()).unwrap(); }
        std::fs::write(&text, b"no program").unwrap();
        for path in [&other, &system] { std::fs::copy(&windows, path).unwrap(); }
        for (path, words) in [(&text, NOT_STARTED), (&other, NOT_BLENDER), (&system, "This is not blender.exe.")] {
            let settings = Settings { blender: path.display().to_string(), ..Settings::default() };
            // On a busy PC the program can take longer than one question waits.
            let end = std::time::Instant::now() + Duration::from_secs(30);
            while path != &system && field_checks(&settings, false).iter().any(|check| check.field == "blender" && check.state == State::Ok) && std::time::Instant::now() < end {}
            assert_eq!(blender_of(&field_checks(&settings, false)), (State::Problem, words), "{}", path.display());
            // Asked once more by these two, unless it is told by its name.
            assert_eq!(blender_of(&app.setup_status(&settings).fields), (State::Problem, words));
            // Test my setup: a note, as for a Blender that is not there. It names no Blender among the wrong paths.
            let test = app.test_setup(settings.clone()).unwrap();
            // The note gives the field's reason, in words that lead to the field (`namesBlender` of the page).
            let note = if path == &text { "could not be started: " } else { "is not Blender: " };
            assert!(test.notes.len() == 1 && test.notes[0].starts_with(&format!("The program chosen as Blender in Settings {note}")), "{}: {:?}", path.display(), test.notes);
            assert!(!test.steps[0].error.as_ref().unwrap().details.contains("Blender"), "{:?}", test.steps[0]);
            // It can still be saved, as any other path that is marked.
            app.save_settings(&settings).unwrap();
            assert_eq!(app.settings().unwrap().blender, settings.blender);
        }
        // A step has asked it: then also under its own name.
        assert_eq!(blender::tell(&system, &deadlock_core::process::Runner::new(temp.path().join("log"), Default::default(), Default::default()).unwrap()), Answer::Fault(blender::Fault::NotBlender));
        assert_eq!(blender_of(&field_checks(&Settings { blender: system.display().to_string(), ..Settings::default() }, false)), (State::Problem, NOT_BLENDER));
        // A path that names nothing is told as before, and nothing is started.
        let gone = Settings { blender: temp.path().join("gone").join("blender.exe").display().to_string(), ..Settings::default() };
        assert_eq!(blender_of(&field_checks(&gone, false)), (State::Warning, "This file does not exist."));
    }
    /// A Blender of a version that Prepare model refuses is not called right. The answer is made: no such Blender is started.
    #[test]
    fn settings_says_of_an_unsupported_blender_which_versions_work() {
        use deadlock_core::process::{CommandSpec, ProcessResult, ToolExecutor};
        struct Says(PathBuf);
        impl ToolExecutor for Says {
            fn run(&self, spec: &CommandSpec) -> deadlock_core::Result<ProcessResult> {
                assert_eq!(spec.args, ["--version"]);
                Ok(ProcessResult { command_id: "test".into(), code: Some(0), success: true, stdout_path: self.0.clone(), stderr_path: self.0.clone(), receipt_path: self.0.clone(), elapsed_ns: 1, stdout_bytes: 0, stderr_bytes: 0, dropped_live_events: 0 })
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let (path, said) = (temp.path().join("blender.exe"), temp.path().join("said.txt"));
        std::fs::write(&path, b"Blender").unwrap();
        let settings = Settings { blender: path.display().to_string(), ..Settings::default() };
        for (version, state, words) in [
            ("4.1.2", State::Problem, "This is Blender 4.1.2, which the app does not support. Supported: Blender 4.2–4.5, 5.0, 5.2 LTS or 5.3."),
            ("5.2.0", State::Ok, "Blender found."),
            ("5.1.0", State::Problem, "This is Blender 5.1.0, which the app does not support. Supported: Blender 4.2–4.5, 5.0, 5.2 LTS or 5.3."),
        ] {
            std::fs::write(&said, format!("Blender {version}\n\tbuild date: 2026-01-01\n")).unwrap();
            // What a step of the app learns by asking it is kept for Settings.
            let refused = blender::validate(&path, &Says(said.clone()));
            assert_eq!(refused.is_err(), state == State::Problem);
            for again in [false, true] {
                let checks = field_checks(&settings, again);
                assert_eq!(blender_of(&checks), (state, words));
                assert_eq!(crate::setup_test::setup_notes(&settings, &checks), if state == State::Ok { vec![] } else { vec![crate::setup_test::BLENDER_NOT_SUPPORTED.to_string()] });
            }
            // A failed step does not name the program as wrong: it is Blender.
            assert!(blender::fault(&path, &Says(said.clone())).is_none());
        }
        // The page's own line of it names the same versions.
        assert!(include_str!("../../src/setup/setupLines.ts").contains(&format!("m('{}')", blender::SUPPORTED_DESCRIPTION)));
    }
    #[test]
    #[ignore = "needs DMB_BLENDER (blender.exe)"]
    fn a_real_blender_is_found_and_asked_once() {
        let Ok(path) = std::env::var("DMB_BLENDER") else { return };
        let settings = Settings { blender: path.clone(), ..Settings::default() };
        for round in 0..3 {
            let began = std::time::Instant::now();
            assert_eq!(blender_of(&field_checks(&settings, round == 2)), (State::Ok, "Blender found."));
            println!("round {round}: {:.1} ms", began.elapsed().as_secs_f64() * 1000.);
            assert_eq!(blender_answer::known(Path::new(&path)), Some(Answer::Blender));
        }
    }
}
