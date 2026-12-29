//! Whether everything a list was made from could be read. While the game is
//! being updated some of its files cannot be opened; a list made then leaves
//! parts out, and is not kept as the answer for later calls.
use deadlock_vpk::Vpk;
use std::cell::Cell;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;

thread_local! {
    /// The game's files outside its package that could not be read on this thread.
    static OUTSIDE: Cell<usize> = const { Cell::new(0) };
}
/// Counts a game file outside the package that is there and could not be read.
pub fn note() {
    OUTSIDE.with(|n| n.set(n.get() + 1));
}
pub(crate) fn noted(error: Error) -> Error {
    if error.kind() != ErrorKind::NotFound {
        note();
    }
    error
}
/// A text file beside the game's package; one that is there and cannot be read is counted.
pub fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(noted)
}
/// `read`, as text.
pub fn read_to_string(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(noted)
}

/// The start of making a list, to ask at its end what could not be read. The
/// files outside the package are read on the thread that makes the list; the
/// package's may be read on any.
#[derive(Debug, Clone, Copy)]
pub struct Since {
    package: usize,
    outside: usize,
}
impl Since {
    pub fn now(archive: Option<&Vpk>) -> Self {
        Self { package: archive.map_or(0, Vpk::unread), outside: OUTSIDE.with(Cell::get) }
    }
    /// How many reads of the game's files failed since.
    pub fn count(&self, archive: Option<&Vpk>) -> usize {
        let now = Self::now(archive);
        (now.package - self.package) + (now.outside - self.outside)
    }
}

/// Why an answer that needs all of the game's files is refused.
pub const UNREAD: &str = "Some of the game's files could not be read, for example because the game is being updated";

/// `work` with the game's package, refused with `UNREAD` when one of the game's files could not be
/// read for it: what is made then may lack something without a word, and another reason given for
/// a refusal may not be true.
pub fn whole<T>(archive: &Vpk, work: impl FnOnce() -> deadlock_core::Result<T>) -> deadlock_core::Result<T> {
    refused(Some(archive), work)
}
/// `whole` for work that opens the package itself and counts what it could not read with `note`.
pub fn whole_noted<T>(work: impl FnOnce() -> deadlock_core::Result<T>) -> deadlock_core::Result<T> {
    refused(None, work)
}
fn refused<T>(archive: Option<&Vpk>, work: impl FnOnce() -> deadlock_core::Result<T>) -> deadlock_core::Result<T> {
    let since = Since::now(archive);
    let done = work();
    if since.count(archive) == 0 {
        return done;
    }
    Err(match done {
        Err(deadlock_core::CoreError::Cancelled) => deadlock_core::CoreError::Cancelled,
        Err(error) => deadlock_core::CoreError::Integrity(format!("{UNREAD}\n{error}")),
        Ok(_) => deadlock_core::CoreError::Integrity(UNREAD.into()),
    })
}

/// What a page says when the game's archive chosen in Settings could not be opened. The help for it
/// leads to that field; another package (an installed mod, one the app made) never gets this title.
pub const GAME_ARCHIVE: &str = "Could not read the game archive";
/// Opens the game's archive chosen in Settings. The reader's reason follows on a second line, for the
/// technical details. One that another program holds keeps the system's own text, which has its own help.
pub fn open_game(path: impl AsRef<Path>) -> deadlock_core::Result<Vpk> {
    Vpk::open(path.as_ref()).map_err(|error| game_archive(path.as_ref(), error))
}
/// The error of `open_game` for the reader's `error`.
pub fn game_archive(path: &Path, error: deadlock_vpk::Error) -> deadlock_core::CoreError {
    use deadlock_core::CoreError;
    if matches!(error, deadlock_vpk::Error::Cancelled) {
        return CoreError::Cancelled;
    }
    let text = error.to_string();
    if is_file_text(&text) {
        return CoreError::Integrity(text);
    }
    CoreError::Integrity(format!("{GAME_ARCHIVE}\n{}", with_path(path, &text)))
}
/// The reader's reason with the file it is about before it, where it does not begin with that already.
pub fn with_path(path: &Path, text: &str) -> String {
    let file = deadlock_core::safety::plain_path(path).display().to_string();
    if text.starts_with(&file) { text.to_owned() } else { format!("{file}: {text}") }
}
/// The same for the archive below the folder chosen as Deadlock installation, which an install and the items file
/// read whatever the field of the game's archive holds: the help leads to that folder.
pub const INSTALLED_ARCHIVE: &str = "Could not read the game's own archive in the Deadlock installation";
/// `open_game` for that archive.
pub fn open_installed(path: impl AsRef<Path>) -> deadlock_core::Result<Vpk> {
    open_game(path).map_err(installed)
}
/// An error of work that read that archive in place of the one chosen in Settings.
pub fn installed(error: deadlock_core::CoreError) -> deadlock_core::CoreError {
    match error {
        deadlock_core::CoreError::Integrity(text) if text.starts_with(GAME_ARCHIVE) => deadlock_core::CoreError::Integrity(format!("{INSTALLED_ARCHIVE}{}", &text[GAME_ARCHIVE.len()..])),
        other => other,
    }
}
/// Where a line says that one of the two could not be read.
pub fn archive_named(line: &str) -> Option<usize> {
    [GAME_ARCHIVE, INSTALLED_ARCHIVE].iter().find_map(|title| line.find(title))
}

/// Whether a package is there and could not be opened or read.
pub fn held(error: &deadlock_vpk::Error) -> bool {
    matches!(error, deadlock_vpk::Error::Io { source, .. } if source.kind() != ErrorKind::NotFound)
}

/// Whether an error text is only the system's about one of the game's own package files
/// (`...\citadel\pak01_010.vpk: ... (os error 32)`); a text that starts with a sentence of its own
/// keeps it. A `pak01_dir.vpk` that is not there is not: that is a question for Settings.
pub fn is_file_text(text: &str) -> bool {
    let Some((path, why)) = text.split_once(".vpk: ") else { return false };
    let path = path.replace('\\', "/").to_lowercase();
    let Some((folder, name)) = path.rsplit_once('/') else { return false };
    let absent = why.contains("(os error 2)") || why.contains("(os error 3)");
    !path.contains(": ")
        && folder.ends_with("/citadel")
        && name.strip_prefix("pak01_").is_some_and(|part| {
            if part == "dir" { !absent && why.contains("(os error ") } else { part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit()) }
        })
}
/// A note with the reason of `error` in it (`{}` in `text`). For a file of the game that could not
/// be read the reason is `UNREAD`, and the system's own text follows on a second line, which
/// `shown` takes off again.
pub fn note_of(text: &str, error: &deadlock_core::CoreError) -> String {
    let own = match error {
        deadlock_core::CoreError::Integrity(own) => own.clone(),
        other => other.to_string(),
    };
    if is_file_text(&own) { format!("{}\n{own}", text.replacen("{}", UNREAD, 1)) } else { text.replacen("{}", &error.to_string(), 1) }
}
/// The notes of one answer as a page shows them: `shown` gives the first line of a note, and when the
/// answer is made the log gets one line for each file behind them, with how many notes named it.
pub struct Files<'a> {
    log: &'a dyn Fn(&str),
    seen: std::cell::RefCell<std::collections::BTreeMap<String, (String, usize)>>,
}
impl<'a> Files<'a> {
    pub fn new(log: &'a dyn Fn(&str)) -> Self {
        Self { log, seen: Default::default() }
    }
    pub fn shown(&self, note: String) -> String {
        let Some((line, file)) = note.split_once('\n') else { return note };
        self.seen.borrow_mut().entry(file.to_owned()).or_insert_with(|| (line.to_owned(), 0)).1 += 1;
        line.to_owned()
    }
}
impl Drop for Files<'_> {
    fn drop(&mut self) {
        for (file, (line, count)) in self.seen.borrow().iter() {
            let times = if *count > 1 { format!(" ({count} entries)") } else { String::new() };
            (self.log)(&format!("{line} {file}{times}"));
        }
    }
}

/// Whether every numbered file the package's list names can be opened and is long enough for what
/// the list says is in it. No contents are read.
pub fn package_opens(archive: &Vpk) -> bool {
    let mut ends = std::collections::BTreeMap::new();
    for entry in archive.entries.values().filter(|e| e.archive != 0x7fff && e.length != 0) {
        let end = ends.entry(entry.archive).or_insert(0u64);
        *end = (*end).max(entry.offset as u64 + entry.length as u64);
    }
    let stem = archive.path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let stem = stem.strip_suffix("_dir").unwrap_or(stem);
    ends.into_iter().all(|(number, end)| {
        std::fs::File::open(archive.path.with_file_name(format!("{stem}_{number:03}.vpk")))
            .and_then(|file| file.metadata())
            .is_ok_and(|file| file.len() >= end)
    })
}

/// A map package beside the game's own; one that is there and cannot be opened is counted
/// (not one that is no package).
pub fn open_beside(path: &Path) -> Option<Vpk> {
    match Vpk::open(path) {
        Ok(map) => Some(map),
        Err(deadlock_vpk::Error::Io { source, .. }) => {
            noted(source);
            None
        }
        Err(_) => None,
    }
}

/// A list made from the game's files, with how many of them could not be read for it (0: the
/// list is whole). One that is not whole is shown and never kept for later calls.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Listed<T> {
    pub rows: Vec<T>,
    pub unread: usize,
}

/// The note on a list with parts left out (`parts`: their names, for a list of several).
pub fn warning(parts: &[&str]) -> String {
    let of = if parts.is_empty() { String::new() } else { format!(" ({})", parts.join(", ")) };
    format!("Some of the game's files could not be read, so this list is not complete{of}. The game may be updating. Click Reload assets when the update is done.")
}
