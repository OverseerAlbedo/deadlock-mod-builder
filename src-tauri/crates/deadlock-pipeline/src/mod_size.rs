//! Measuring a mod from its VPK (`deadlock_components::mod_size`): the size of
//! each file from the directory, the pixel size of each compiled texture from
//! its header only, and the longer side of the hero's largest texture read from
//! the game archive. Read only; a failure to measure never fails a build or a scan.
use deadlock_components::mod_size::{self as sizes, Measured, ModSize, MAX_TEXTURE_HEAD_BYTES, TEXTURE_HEAD_BYTES};
use deadlock_components::vpk_contents::{kind, HeroTable, Kind};
use deadlock_core::CancellationToken;
use deadlock_project::Settings;
use deadlock_vpk::Vpk;
use std::path::Path;

/// At most this many texture headers are read from one VPK; the textures after
/// them are counted by size only.
pub const MAX_TEXTURE_HEADS: usize = 4000;

/// The pixel size of a compiled texture in `vpk`, from its head only.
pub fn texture_pixels(vpk: &Vpk, path: &str) -> Option<[u32; 2]> {
    let head = vpk.read_head(path, TEXTURE_HEAD_BYTES).ok()?;
    // The container's declared size (its first four bytes) is where the pixels start.
    let declared = u32::from_le_bytes(head.get(0..4)?.try_into().ok()?) as usize;
    if declared > head.len() && head.len() == TEXTURE_HEAD_BYTES {
        if declared > MAX_TEXTURE_HEAD_BYTES {
            return None;
        }
        return sizes::texture_pixels(&vpk.read_head(path, declared).ok()?);
    }
    sizes::texture_pixels(&head)
}

/// The longer side of the hero's largest texture in the game archive (textures
/// in the hero's own folders by the app's path rules); `None` when it has none
/// that can be read.
pub fn hero_texture_side(game: &Vpk, table: &HeroTable, hero: &str, cancel: &CancellationToken) -> deadlock_core::Result<Option<u32>> {
    let mut side = None;
    for entry in game.entries.values() {
        cancel.check()?;
        if !entry.path.to_ascii_lowercase().ends_with(".vtex_c") || kind(table, &entry.path) != Kind::Texture || !table.heroes_of(&entry.path).contains(hero) {
            continue;
        }
        if let Some([width, height]) = texture_pixels(game, &entry.path) {
            side = side.max(Some(width.max(height)));
        }
    }
    Ok(side)
}

/// The size of an open VPK. `hero_side` gives the hero's own texture size when asked.
pub fn measure(vpk: &Vpk, table: &HeroTable, hero: Option<String>, hero_side: &mut dyn FnMut(&str) -> Option<u32>, cancel: &CancellationToken) -> deadlock_core::Result<ModSize> {
    let mut heads = 0;
    let mut files = Vec::with_capacity(vpk.entries.len());
    for entry in vpk.entries.values() {
        cancel.check()?;
        let texture = kind(table, &entry.path) == Kind::Texture && heads < MAX_TEXTURE_HEADS;
        if texture {
            heads += 1;
        }
        files.push(Measured {
            path: entry.path.clone(),
            bytes: u64::from(entry.length) + entry.preload.len() as u64,
            pixels: if texture { texture_pixels(vpk, &entry.path) } else { None },
        });
    }
    let side = hero.as_deref().and_then(|name| hero_side(name));
    Ok(sizes::measure(table, &files, hero, side))
}

/// The size of a built package, compared with the hero of `original_model`.
/// `None` when the package cannot be read; without the comparison when the game
/// archive cannot be read.
pub fn of_package(package: &Path, settings: &Settings, original_model: &str, cancel: &CancellationToken) -> Option<ModSize> {
    let table = HeroTable::new().ok()?;
    let vpk = Vpk::open(package).ok()?;
    let folded = deadlock_core::text::casefold(original_model.trim_end_matches("_c"));
    let hero = table.body(&format!("{folded}_c")).map(str::to_owned);
    let game = Vpk::open(&settings.pak).ok();
    let mut side = |name: &str| game.as_ref().and_then(|game| hero_texture_side(game, &table, name, cancel).ok().flatten());
    measure(&vpk, &table, hero, &mut side, cancel).ok()
}
