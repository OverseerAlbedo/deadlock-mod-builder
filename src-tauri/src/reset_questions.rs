//! Installed mods → Reset all to default… of the app's items file, map textures file and hero tags file: a line in the
//! session log for each of the two questions as it is asked and as it is answered, so a look at the log
//! shows which question was seen and what it was answered. Only fixed words go into the log.
use crate::app::{Application, Result};
use serde::Deserialize;

/// Which of the app's files is reset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetFile {
    Items,
    Map,
    Tags,
}
/// The first question or the second ("are you sure?").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetQuestion {
    First,
    Second,
}
/// What happened to the question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetEvent {
    Asked,
    Yes,
    No,
    /// The dialog could not be shown (the call failed): counts as no.
    NotShown,
}

/// The log line, e.g. "Reset all to default (the app's map textures file): second question answered yes".
pub fn reset_question_line(file: ResetFile, question: ResetQuestion, event: ResetEvent) -> String {
    let file = match file {
        ResetFile::Items => "the app's items file",
        ResetFile::Map => "the app's map textures file",
        ResetFile::Tags => "the app's hero tags file",
    };
    let question = match question {
        ResetQuestion::First => "first question",
        ResetQuestion::Second => "second question",
    };
    let event = match event {
        ResetEvent::Asked => "asked",
        ResetEvent::Yes => "answered yes",
        ResetEvent::No => "answered no",
        ResetEvent::NotShown => "could not be shown (counts as no)",
    };
    format!("Reset all to default ({file}): {question} {event}")
}

impl Application {
    pub fn log_reset_question(&self, file: ResetFile, question: ResetQuestion, event: ResetEvent) -> Result<()> {
        self.append_log("info", &reset_question_line(file, question, event))
    }
}

#[cfg(feature = "desktop")]
pub mod commands {
    use super::*;
    use std::sync::Arc;
    type State<'a> = tauri::State<'a, Arc<Application>>;
    /// One line in the session log (no lease, nothing else written).
    #[tauri::command]
    pub fn log_reset_question(state: State<'_>, file: ResetFile, question: ResetQuestion, event: ResetEvent) -> Result<()> {
        state.inner().log_reset_question(file, question, event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_question_and_answer_is_one_plain_line_naming_the_file() {
        assert_eq!(
            reset_question_line(ResetFile::Items, ResetQuestion::First, ResetEvent::Asked),
            "Reset all to default (the app's items file): first question asked"
        );
        assert_eq!(
            reset_question_line(ResetFile::Map, ResetQuestion::Second, ResetEvent::Yes),
            "Reset all to default (the app's map textures file): second question answered yes"
        );
        assert_eq!(
            reset_question_line(ResetFile::Map, ResetQuestion::Second, ResetEvent::NotShown),
            "Reset all to default (the app's map textures file): second question could not be shown (counts as no)"
        );
        assert_eq!(
            reset_question_line(ResetFile::Tags, ResetQuestion::First, ResetEvent::No),
            "Reset all to default (the app's hero tags file): first question answered no"
        );
    }

    #[test]
    fn only_the_fixed_words_are_taken_from_the_page() {
        let parsed: (ResetFile, ResetQuestion, ResetEvent) = serde_json::from_str(r#"["map","second","not_shown"]"#).unwrap();
        assert_eq!(parsed, (ResetFile::Map, ResetQuestion::Second, ResetEvent::NotShown));
        assert!(serde_json::from_str::<ResetFile>(r#""items\nfake line""#).is_err());
        assert!(serde_json::from_str::<ResetEvent>(r#""maybe""#).is_err());
    }
}
