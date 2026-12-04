//! What the app's own files of one kind each (the items file, the map textures
//! file) do the same way: the marker test, the number search, the private stage
//! read back before anything reaches the addons folder, and the rules of a pack
//! given away. What a file holds, its record and its writer stay with its kind.
use crate::shared_package::{self, FIRST_SLOT, LAST_SLOT};
use crate::{invalid, vpk_error};
use deadlock_core::{safety, text::casefold, CancellationToken, CoreError, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Whether a package with these paths is one of the app's own files: its
/// `marker` and nothing but the marker and paths that `belongs` accepts
/// (each casefolded first).
pub fn is_own<'a>(paths: impl IntoIterator<Item = &'a str>, marker: &str, belongs: impl Fn(&str) -> bool) -> bool {
    let mut found = false;
    for path in paths {
        let path = casefold(path);
        if path == marker {
            found = true;
        } else if !belongs(&path) {
            return false;
        }
    }
    found
}

/// The HIGHEST number from 02 that no name of `names` takes and that is below
/// `limit` (the lowest loaded file holding one of the own file's paths; `None`:
/// no such file).
pub fn highest_free_below<'a>(names: impl IntoIterator<Item = &'a str>, limit: Option<u8>) -> Option<u8> {
    let taken: BTreeSet<u8> = names.into_iter().filter_map(shared_package::slot_of).collect();
    let limit = limit.unwrap_or(LAST_SLOT + 1);
    (FIRST_SLOT..limit.min(LAST_SLOT + 1)).rev().find(|s| !taken.contains(s))
}

/// Packs `outputs` into a new package in a private folder under `work` (named
/// with `prefix`) and reads it back (`not_read_back` starts the error).
pub fn packed(outputs: &BTreeMap<String, Vec<u8>>, work: &Path, prefix: &str, not_read_back: &str, cancel: &CancellationToken) -> Result<(tempfile::TempDir, PathBuf)> {
    fs::create_dir_all(work).map_err(|e| CoreError::io(format!("Create {}", work.display()), e))?;
    let private = tempfile::Builder::new().prefix(prefix).tempdir_in(work).map_err(|e| CoreError::io("Create the private folder of the app's own file", e))?;
    let root = private.path().join("stage");
    fs::create_dir_all(&root).map_err(|e| CoreError::io("Create the stage of the app's own file", e))?;
    for (relative, bytes) in outputs {
        safety::atomic_write(&safety::inside(&root, relative)?, bytes)?;
    }
    let pending = private.path().join("package.vpk");
    let mut check = || cancel.check().map_err(|_| deadlock_vpk::Error::Cancelled);
    deadlock_vpk::write_vpk(&root, &outputs.keys().cloned().collect::<Vec<_>>(), &pending, None, 2, &mut check).map_err(vpk_error)?;
    read_back(&pending, outputs, not_read_back)?;
    Ok((private, pending))
}
/// Reads a package back against `outputs` (`not_read_back` starts the error).
pub fn read_back(path: &Path, outputs: &BTreeMap<String, Vec<u8>>, not_read_back: &str) -> Result<()> {
    shared_package::read_back(path, outputs).map_err(|_| invalid(format!("{not_read_back}: {}.", path.display())))
}

/// The two rules of a pack given away: named `pakNN_dir.vpk` from 02 to 99
/// (`name_rule` otherwise) and never saved into `addons` (`in_addons`), and a
/// place a package may be written to.
pub fn pack_target(dest: &Path, addons: Option<&Path>, name_rule: &str, in_addons: &str) -> Result<()> {
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if !shared_package::loaded_slot(&name).is_some_and(|slot| (FIRST_SLOT..=LAST_SLOT).contains(&slot)) {
        return Err(invalid(name_rule));
    }
    if let (Some(addons), Some(parent)) = (addons, dest.parent()) {
        let same = |a: &Path, b: &Path| match (fs::canonicalize(a), fs::canonicalize(b)) {
            (Ok(a), Ok(b)) => a == b,
            _ => casefold(&a.to_string_lossy()) == casefold(&b.to_string_lossy()),
        };
        if same(parent, addons) {
            return Err(invalid(in_addons));
        }
    }
    deadlock_vpk::check_unlinked_path(dest, true).map_err(vpk_error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_highest_free_number_below_the_lowest_holder() {
        assert_eq!(highest_free_below(["pak05_dir.vpk", "pak04_dir.vpk"], Some(5)), Some(3));
        assert_eq!(highest_free_below(["pak99_dir.vpk"], None), Some(98));
        assert_eq!(highest_free_below(["pak02_dir.vpk"], Some(3)), None);
    }

    #[test]
    fn own_means_the_marker_and_only_paths_of_its_kind() {
        let belongs = |p: &str| p.starts_with("a/");
        assert!(is_own(["M", "a/x"], "m", belongs));
        assert!(!is_own(["a/x"], "m", belongs));
        assert!(!is_own(["m", "b/x"], "m", belongs));
    }
}
