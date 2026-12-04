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
    #[error("Path escapes workspace: {0}")]
    PathEscape(PathBuf),
    #[error(
        "Windows native-tool path is too long ({units} UTF-16 code units; limit 259): {path}. Choose a shorter workspace; keep the original asset filename."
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

impl CoreError {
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
