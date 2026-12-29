//! An error that stopped a page of the window, as one line of the session log, so that a saved log
//! holds it too.
use crate::app::{Application, Result};

/// The longest line, in characters; the rest is cut off.
pub const LONGEST: usize = 4_000;

/// One line of `message`: its lines joined, no other control characters, the profile folder hidden
/// before it is cut, and no longer than `LONGEST`.
pub fn page_error_line(message: &str) -> String {
    let lines: Vec<&str> = message.split(['\n', '\r']).map(str::trim).filter(|line| !line.is_empty()).collect();
    let line: String = lines.join(" | ").chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let line = crate::privacy::scrub(&line);
    match line.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}...", &line[..end]),
        None => line,
    }
}

impl Application {
    /// Writes the error as a line of the level "error"; an empty message writes nothing.
    pub fn log_page_error(&self, message: &str) -> Result<()> {
        let line = page_error_line(message);
        if line.is_empty() { Ok(()) } else { self.append_log("error", &line) }
    }
}

#[cfg(feature = "desktop")]
pub mod commands {
    use super::*;
    use std::sync::Arc;
    /// One line in the session log (no lease, nothing else written).
    #[tauri::command]
    pub fn log_page_error(state: tauri::State<'_, Arc<Application>>, message: String) -> Result<()> {
        state.inner().log_page_error(&message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_error_is_one_line_of_the_saved_log() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let before = app.log_entries().len();
        app.log_page_error("Stopped because of an error (logs): x is undefined\r\n    at Broken\n\n\tat Page\u{7}\n").unwrap();
        app.log_page_error(" \n").unwrap();
        let entries = app.log_entries();
        assert_eq!(entries.len(), before + 1, "an empty message writes no line");
        let entry = entries.last().unwrap();
        assert_eq!((entry.level.as_str(), entry.message.trim_end()), ("error", "Stopped because of an error (logs): x is undefined | at Broken | at Page"));
        let saved = temp.path().join("saved.log");
        app.save_log(&saved).unwrap();
        let text = std::fs::read_to_string(saved).unwrap();
        assert_eq!(text.lines().filter(|line| line.contains("x is undefined | at Broken | at Page")).count(), 1, "{text}");
    }

    #[test]
    fn a_long_page_error_is_cut_between_characters() {
        assert_eq!(page_error_line(&"字".repeat(LONGEST)).chars().count(), LONGEST);
        let cut = page_error_line(&"字".repeat(LONGEST + 1));
        assert_eq!((cut.chars().count(), cut.ends_with("字...")), (LONGEST + 3, true));
    }

    /// Also where the cut goes through the folder's name.
    #[test]
    fn the_profile_folder_is_hidden_before_the_line_is_cut() {
        let Ok(profile) = std::env::var("USERPROFILE") else { return };
        let name = profile.rsplit(['\\', '/']).next().unwrap().to_owned();
        for lead in [0, LONGEST - profile.chars().count() + 1] {
            let line = page_error_line(&format!("{}{profile}\\model.blend", "-".repeat(lead)));
            assert!(line.contains("<you>") || lead > 0, "{line}");
            assert!(!line.contains(&name[..name.len() - 1]), "{line}");
        }
    }
}
