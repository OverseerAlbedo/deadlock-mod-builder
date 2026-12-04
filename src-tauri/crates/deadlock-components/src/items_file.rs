//! The items file: item pictures and item names are never packed into a
//! character mod. The app keeps them in a file of its own for the whole PC
//! (`deadlock_pipeline::items_package`), written from the item changes of the
//! projects applied or installed on that PC. Behind the switch
//! [`ITEMS_FILE`], ON in the app: while it is off (a test's own switch) a
//! hero build packs its item changes inside the mod as earlier versions did.
//!
//! * With the switch on, a hero build leaves its item rows out of the mod and
//!   keeps them in its receipt ([`LeftOut`]) only so Build & install can say
//!   what happens to them; a build of only item changes packages the project's
//!   small marker file so it is still a file in the addons folder.
//! * An install of a build that still carries item pictures or names (made
//!   while the switch was off, or by an earlier version) is refused
//!   ([`OLD_BUILD`]): built again, it leaves them to the items file.
//! * [`compile_pictures`] turns a project's item picture rows into the bytes
//!   the items file holds, with the same staging a hero build uses.
use crate::{CancellationToken, Result, fail, icons, item_icons, sha};
use deadlock_core::text::casefold;
use deadlock_project::customization::ResourceReplacement;
use deadlock_project::item_names::ItemNameRow;
use deadlock_vpk::Vpk;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The switch: item changes go into the app's items file instead of the mod.
pub const ITEMS_FILE: bool = true;
#[cfg(feature = "items-file-test-switches")]
static TEST_SWITCH: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);
/// Another switch for a test or a local test package only (feature
/// `items-file-test-switches`, never enabled by the app's own build).
#[cfg(feature = "items-file-test-switches")]
pub fn open_for_test(on: Option<bool>) {
    *TEST_SWITCH.lock().unwrap_or_else(|e| e.into_inner()) = on;
}
/// The switch in force: [`ITEMS_FILE`] (or a test's own, see `open_for_test`).
pub fn on() -> bool {
    #[cfg(feature = "items-file-test-switches")]
    if let Some(test) = *TEST_SWITCH.lock().unwrap_or_else(|e| e.into_inner()) {
        return test;
    }
    ITEMS_FILE
}

/// An install of a build that still carries item pictures or item names.
pub const OLD_BUILD: &str = "Build the mod again: this build still carries item pictures or item names, which the app now applies through its items file.";
/// What a project's marker file says when the build has only item changes.
pub const MARKER_TEXT: &str = "This mod changes items. The app that installs it applies them on that PC in its items file.\n";
/// A picture that only the game's texture compiler could write.
pub const NEEDS_COMPILER: &str = "This item picture can only be written by the game's texture compiler, which the items file does not use";

/// What a hero build left out of the mod for the items file: the targets of
/// its item pictures and its item name rows (enabled rows, in project order).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeftOut {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<ItemNameRow>,
}
impl LeftOut {
    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty() && self.names.is_empty()
    }
}

/// One item picture as the items file holds it: the written bytes and what
/// they were made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// The game's picture path, as the game spells it.
    pub target: String,
    pub bytes: Vec<u8>,
    /// SHA-256 of `bytes`.
    pub sha256: String,
    /// SHA-256 of the game's own picture it was made for.
    pub original_sha256: String,
    /// SHA-256 of the user's picture file.
    pub source_sha256: String,
    /// How it was fitted (`contain`, `cover`, …).
    pub fit: String,
}

/// The enabled item picture rows of `rows`, written as a hero build writes
/// them (`item_icons::stage`, then the compiled-output check), in `work` (a
/// new, empty folder). A picture only the game's compiler could write is
/// refused ([`NEEDS_COMPILER`]). Nothing for no enabled rows.
pub fn compile_pictures(archive: &Vpk, rows: &[ResourceReplacement], work: &Path, cancel: &CancellationToken) -> Result<Vec<Picture>> {
    let rows: Vec<ResourceReplacement> = rows.iter().filter(|r| r.enabled.unwrap_or(true)).cloned().collect();
    if rows.is_empty() {
        return Ok(vec![]);
    }
    for row in &rows {
        if row.source.as_deref().unwrap_or_default().trim().is_empty() || row.target.as_deref().unwrap_or_default().trim().is_empty() {
            return Err(fail(item_icons::EMPTY_ROW));
        }
    }
    let (content, game) = (work.join("content"), work.join("game"));
    let mut receipt = item_icons::stage(archive, &rows, &content, cancel)?;
    if let Some(native) = receipt.entries.iter().find(|e| e.method == "native_vtex") {
        return Err(fail(format!("{NEEDS_COMPILER}: {}.", native.target)));
    }
    icons::compile_entries(&mut receipt, &content, &game, &mut |_, _| Err(fail(NEEDS_COMPILER)), cancel)?;
    icons::verify_compiled(&mut receipt, &game, cancel)?;
    let mut out = vec![];
    for entry in &receipt.entries {
        let bytes = crate::read_file(&deadlock_core::safety::inside(&game, &entry.target)?)?;
        out.push(Picture {
            target: entry.target.clone(),
            sha256: sha(&bytes),
            bytes,
            original_sha256: entry.original_sha256.clone(),
            source_sha256: entry.source_sha256.clone(),
            fit: entry.fit.clone(),
        });
    }
    Ok(out)
}

/// Whether a package path (any case) is an item picture of the game's item folder.
pub fn is_item_picture(path: &str) -> bool {
    let path = casefold(path);
    path.starts_with(item_icons::ITEM_FOLDER) && path.ends_with(".vtex_c") && !path.contains("..")
}
/// Whether a package path belongs in the items file: an item picture or an item names file.
pub fn is_items_path(path: &str) -> bool {
    is_item_picture(path) || crate::item_names::is_names_file(path)
}
