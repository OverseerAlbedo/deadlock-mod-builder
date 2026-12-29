//! What the files of a saved row say before anything is opened or built: whether a build would take what was prepared or made
//! for it. The decision is the one of the build's own `load` (`ability_object`, `clip_making`), with two differences: a
//! checksum is made again only when the file's size or time is another one, and a file that is only online is not read.
use crate::own_file::Reads;
use deadlock_core::safety;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RowState {
    /// A build takes it.
    Fine,
    /// Not prepared (or made), or a file changed since.
    Again,
    /// The row's own file, or one that its model uses, is not there.
    Missing { file: String },
    /// Nothing speaks against it, but a file that is only online was not read.
    Unread,
    /// Refused for another reason, in the engine's words.
    Refused { reason: String },
}
/// Why a build does not take a row's files.
#[derive(Debug)]
pub(crate) enum Refusal {
    Again,
    Missing(std::path::PathBuf),
    Other(crate::Error),
}
impl From<crate::Error> for Refusal {
    fn from(error: crate::Error) -> Self {
        Self::Other(error)
    }
}
impl From<deadlock_core::CoreError> for Refusal {
    fn from(error: deadlock_core::CoreError) -> Self {
        Self::Other(error.into())
    }
}
/// How a check reads a file: its checksum, or `None` for a file that it leaves out.
pub(crate) type Digests<'a> = &'a dyn Fn(&Path) -> Option<crate::Result<String>>;
/// Whether `path` has the checksum `sha256`, or is left out.
pub(crate) fn same(path: &Path, sha256: &str, digests: Digests) -> crate::Result<bool> {
    digests(path).map_or(Ok(true), |found| found.map(|found| found == sha256))
}
/// The path as messages show it, without the `..` of a file above the row's folder.
pub(crate) fn shown(file: &Path) -> String {
    safety::plain_path(&deadlock_project::asset_paths::resolve(file).unwrap_or_else(|_| file.into())).display().to_string()
}
/// The state of a row whose own file is `source`, as `check` decides it.
pub(crate) fn of<T>(source: &Path, check: impl FnOnce(Digests) -> std::result::Result<T, Refusal>) -> RowState {
    let reads = Reads::from_disk();
    match check(&|path| reads.digest(path)) {
        Ok(_) if reads.unread().count > 0 => RowState::Unread,
        Ok(_) => RowState::Fine,
        Err(Refusal::Again) if crate::clip_making::source_missing(source) => RowState::Missing { file: shown(source) },
        Err(Refusal::Again) => RowState::Again,
        Err(Refusal::Missing(file)) => RowState::Missing { file: shown(&file) },
        Err(Refusal::Other(error)) => RowState::Refused { reason: error.to_string() },
    }
}
