use crate::safety::plain_path;
use std::{io, path::PathBuf};
use thiserror::Error;

pub type Result<T> = std::result::Result<T, CoreError>;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Operation cancelled.")]
    Cancelled,
    #[error("Tool timed out after {seconds:.3} seconds: {program}")]
    Timeout { program: String, seconds: f64 },
    #[error("Unsafe game-relative asset path: {0:?}")]
    UnsafePath(String),
    /// Shown as the user knows it, like the next one: a path that `safety` resolved carries Windows' mark for long paths.
    #[error("Path escapes workspace: {}", plain_path(.0).display())]
    PathEscape(PathBuf),
    #[error(
        "Windows native-tool path is too long ({units} UTF-16 code units; limit 259): {path}. {advice}",
        path = plain_path(.path).display(),
        advice = tools_folder(.path).map_or("Choose a shorter workspace; keep the original asset filename.", |(_, advice)| advice)
    )]
    NativePathTooLong { path: PathBuf, units: usize },
    #[error("{context}: {source}")]
    Io {
        context: String,
        #[source]
        source: io::Error,
    },
    #[error("Invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Invalid timing transition: {0}")]
    Timing(String),
    #[error(
        "Tool output exceeded {limit} bytes. Partial logs are retained; incomplete output was not returned for validation."
    )]
    OutputLimit { limit: u64 },
    #[error("Tool {program} failed (exit code {exit_code}).\n{diagnostics}\nFull stdout: {stdout}\nFull stderr: {stderr}", exit_code = .code.map_or_else(|| "unavailable".to_owned(), |value| value.to_string()))]
    ToolFailed {
        program: String,
        code: Option<i32>,
        stdout: PathBuf,
        stderr: PathBuf,
        diagnostics: String,
    },
    #[error("Integrity check failed: {0}")]
    Integrity(String),
    #[error("Unsupported operation: {0}")]
    Unsupported(String),
}

/// The first words of every message of [`CoreError::inner`]; the app's help has one
/// rule for all of them.
pub const INNER_FAULT: &str = "The app found a fault in its own work";

/// The folder of Settings, by its field, in which the game's compiler works, when `path` lies in one, and how to shorten it.
/// The app's folders there are `<root>/content|game/<game>_addons/dmb_…`: `citadel` is the game folder of the Community SDK, any
/// other one the older toolset's. Not for the private copy of the toolset (validation.rs), which is `<Workspace folder>/v/<8>/t`.
fn tools_folder(path: &std::path::Path) -> Option<(&'static str, &'static str)> {
    let parts: Vec<_> = path.components().map(|part| part.as_os_str().to_string_lossy().to_lowercase()).collect();
    let at = parts.windows(3).position(|p| (p[0] == "content" || p[0] == "game") && p[1].ends_with("_addons") && p[2].starts_with("dmb_"))?;
    if at >= 3 && parts[at - 1] == "t" && parts[at - 2].len() == 8 && parts[at - 3] == "v" {
        return None;
    }
    Some(if parts[at + 1] == "citadel_addons" {
        ("Community SDK", r"Move the Community SDK folder to a short path such as C:\CSDK13 and choose it again in Settings.")
    } else {
        ("Model compiler toolset", r"Move the Model compiler toolset folder to a short path such as C:\DMBTools\toolset and choose it again in Settings.")
    })
}

impl CoreError {
    /// The message the app shows for `NativePathTooLong`: what is too long, and both numbers.
    pub fn native_path_title(path: &std::path::Path, units: usize) -> String {
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
        // Both written out: the page's test compares its translated titles with these.
        match tools_folder(path) {
            Some(("Community SDK", _)) => return format!("The Community SDK folder is too deep for the game's tools: the path of {name} there has {units} characters, and they open only paths shorter than 260."),
            Some(_) => return format!("The Model compiler toolset folder is too deep for the game's tools: the path of {name} there has {units} characters, and they open only paths shorter than 260."),
            None => {}
        }
        format!("The path of {name} is too long for the game's tools: it has {units} characters, and they open only paths shorter than 260.")
    }
    pub fn io(context: impl Into<String>, source: io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }
    /// A check of the app on its own work failed, not a choice of the user: one honest
    /// first line (the title the user sees) naming the step (`while {step}`), and the
    /// check's own words on the next line, kept for the technical details.
    pub fn inner(step: &str, check: impl Into<String>) -> Self {
        Self::Integrity(format!(
            "{INNER_FAULT} while {step}. This is not something you did.\nIts own check: {}",
            check.into()
        ))
    }
}
