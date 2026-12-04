//! How large a built or installed mod is and what takes the space: bytes by
//! group (textures, model, sounds, animations, other) from the sizes of the
//! files in its directory, the largest files with the pixel size of each
//! compiled texture, and the rule that decides when its textures are worth a
//! hint (larger than the hero's own textures in the game, and a real share of
//! the mod). Pure: the caller reads the files and the game.
use crate::vpk_contents::{kind, HeroTable, Kind};
use serde::{Deserialize, Serialize};

/// How many of the largest files are listed.
pub const LARGEST_FILES: usize = 8;
/// Bytes read from the start of a compiled texture to find its pixel size: the
/// resource container (its header and blocks) comes before the pixels.
pub const TEXTURE_HEAD_BYTES: usize = 64 * 1024;
/// A container larger than this is not a texture header worth reading.
pub const MAX_TEXTURE_HEAD_BYTES: usize = 1024 * 1024;

/// The five groups a mod's size is shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Textures,
    Model,
    Sounds,
    Animations,
    Other,
}

/// Bytes per group.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SizeGroups {
    pub textures: u64,
    pub model: u64,
    pub sounds: u64,
    pub animations: u64,
    pub other: u64,
}

/// One file of the mod as the caller measured it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measured {
    pub path: String,
    pub bytes: u64,
    /// Width and height of a compiled texture, when its header could be read.
    pub pixels: Option<[u32; 2]>,
}

/// One of the largest files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LargeFile {
    pub path: String,
    pub kind: Kind,
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixels: Option<[u32; 2]>,
}

/// Textures larger than the hero's own that take a real share of the mod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextureHint {
    /// How many textures are larger than the hero's own.
    pub count: usize,
    /// Their bytes together.
    pub bytes: u64,
    /// The longer side of the hero's largest texture in the game, in pixels.
    pub hero_side: u32,
    /// About how many bytes they would take less at the hero's size.
    pub saving: u64,
}

/// The size of one mod.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModSize {
    /// The files' bytes together (the directory's content, without the VPK's own index).
    pub total: u64,
    pub groups: SizeGroups,
    /// How many model textures it holds (Panorama pictures are not counted).
    pub textures: usize,
    /// The largest files, largest first.
    pub largest: Vec<LargeFile>,
    /// The hero the textures were compared with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hero: Option<String>,
    /// The longer side of the hero's largest texture in the game; absent when it could not be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hero_side: Option<u32>,
    /// Present only when the textures are worth a hint (`texture_hint`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<TextureHint>,
}

/// The group of a kind of file.
pub fn group(kind: Kind) -> Group {
    match kind {
        Kind::Texture => Group::Textures,
        Kind::CharacterModel | Kind::Gun | Kind::AbilityObject | Kind::OtherModel | Kind::ModelData => Group::Model,
        Kind::Sound | Kind::SoundEvent => Group::Sounds,
        Kind::Animation => Group::Animations,
        _ => Group::Other,
    }
}

/// The width and height in a compiled texture's header (the DATA block's
/// texture header, as `icons::texture_metadata` reads it). Only the head of the
/// file is needed. `None` when it is not a readable texture header.
pub fn texture_pixels(head: &[u8]) -> Option<[u32; 2]> {
    let layout = deadlock_vpk::resource_blocks(head).ok()?;
    let mut data = layout.blocks.iter().filter(|b| b.name == "DATA");
    let block = data.next()?;
    if data.next().is_some() || block.size < 40 {
        return None;
    }
    let at = |offset: usize| head.get(block.offset + offset..block.offset + offset + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let (version, width, height) = (at(0)?, at(20)?, at(22)?);
    (version == 1 && width > 0 && height > 0).then_some([u32::from(width), u32::from(height)])
}

/// The hint rule. `textures`: bytes and pixel size of each model texture whose
/// header could be read. A hint only when the hero's own size is known, some
/// textures are larger than it (by their longer side), and those take at least
/// a quarter of the mod; `saving` is what they would take less with their longer
/// side at the hero's size.
pub fn texture_hint(total: u64, textures: &[(u64, [u32; 2])], hero_side: Option<u32>) -> Option<TextureHint> {
    let hero_side = hero_side.filter(|side| *side > 0)?;
    let larger: Vec<(u64, u32)> = textures.iter().map(|(bytes, [w, h])| (*bytes, (*w).max(*h))).filter(|(_, side)| *side > hero_side).collect();
    let bytes: u64 = larger.iter().map(|(b, _)| b).sum();
    if larger.is_empty() || bytes.saturating_mul(4) < total {
        return None;
    }
    let saving = larger
        .iter()
        .map(|(b, side)| {
            let kept = (*b as f64 * (f64::from(hero_side) / f64::from(*side)).powi(2)).round() as u64;
            b.saturating_sub(kept)
        })
        .sum();
    Some(TextureHint { count: larger.len(), bytes, hero_side, saving })
}

/// The size of a mod from its files.
pub fn measure(table: &HeroTable, files: &[Measured], hero: Option<String>, hero_side: Option<u32>) -> ModSize {
    let mut groups = SizeGroups::default();
    let mut rows = Vec::with_capacity(files.len());
    let mut textures = vec![];
    for file in files {
        let kind = kind(table, &file.path);
        let slot = match group(kind) {
            Group::Textures => &mut groups.textures,
            Group::Model => &mut groups.model,
            Group::Sounds => &mut groups.sounds,
            Group::Animations => &mut groups.animations,
            Group::Other => &mut groups.other,
        };
        *slot += file.bytes;
        if kind == Kind::Texture {
            textures.push(file.pixels.map(|p| (file.bytes, p)));
        }
        rows.push(LargeFile { path: file.path.clone(), kind, bytes: file.bytes, pixels: file.pixels });
    }
    let total = groups.textures + groups.model + groups.sounds + groups.animations + groups.other;
    rows.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    rows.truncate(LARGEST_FILES);
    let read: Vec<(u64, [u32; 2])> = textures.iter().flatten().copied().collect();
    let hint = texture_hint(total, &read, hero_side);
    ModSize { total, groups, textures: textures.len(), largest: rows, hero, hero_side, hint }
}
