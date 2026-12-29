//! Map pictures: the pictures on the hideout's and the match map's walls (posters,
//! framed portraits, billboards, signs). Most of them share one texture, a picture
//! sheet, with others, so one entry is one picture of a sheet: a rectangle on it.
//! The user's picture is painted into its rectangle on the game's own sheet; every
//! other picture of that sheet stays the game's.
//!
//! - The list (`resources/catalog/map_pictures.json`, [`catalog`]) holds the app's
//!   own description of each sheet: its path in the game's package, size, the
//!   CRC32 the package's directory gives it, and each picture's rectangle, turn
//!   and mirror. It holds no pixel of a game picture.
//! - The guard ([`sheet_state`]): a sheet whose path, size or CRC32 differs in the
//!   user's game is locked, never painted blind.
//! - The writer ([`write_sheet`]): the painted sheet goes through the model
//!   toolset's texture compiler (BC7 at the game's size and mip count); its mips
//!   come LZ4-compressed and are decoded here. Then only the 4 × 4 blocks that touch
//!   a painted rectangle are copied into the game's own file, mip by mip
//!   ([`footprint`]); header, layout and every other block stay the game's bytes.
//!   Without a compiler, or when a compile fails, the sheet is written uncompressed
//!   (RGBA8888) by the icon writer, and the result says so.
//!
//! Everything here is behind [`MAP_TEXTURES`] (on in the product; a call made
//! with it off refuses).
use crate::{CancellationToken, Result, fail, icons, read_file};
use deadlock_core::text::casefold;
use deadlock_vpk::Vpk;
use image::{ImageEncoder, Rgba, RgbaImage, imageops};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

/// Whether the app offers map pictures: Extras → Map textures, the app's map
/// textures file on Installed mods, and its check at app start.
pub const MAP_TEXTURES: bool = true;
#[cfg(feature = "map-textures-test-switches")]
static TEST_SWITCH: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);
/// Another switch for a test or a local test package only (feature
/// `map-textures-test-switches`, never enabled by the app's own build).
#[cfg(feature = "map-textures-test-switches")]
pub fn open_for_test(on: Option<bool>) {
    *TEST_SWITCH.lock().unwrap_or_else(|e| e.into_inner()) = on;
}
/// The switch in force: [`MAP_TEXTURES`] (or a test's own, see `open_for_test`).
pub fn on() -> bool {
    #[cfg(feature = "map-textures-test-switches")]
    if let Some(test) = *TEST_SWITCH.lock().unwrap_or_else(|e| e.into_inner()) {
        return test;
    }
    MAP_TEXTURES
}

/// A decoded sheet or picture (RGBA, 8 bits per channel).
pub type SheetImage = RgbaImage;

/// The answer of every call while the switch is off.
pub const MAP_TEXTURES_OFF: &str = "Map pictures are not available in this version of the app.";
/// Why a sheet's pictures are locked.
pub const SHEET_CHANGED: &str = "The game changed this picture sheet. This version of the app does not know where its pictures are now.";
/// A saved picture id the list does not have.
pub const UNKNOWN_PICTURE: &str = "This map picture is not in this version's list of map pictures";
/// The note of a sheet written uncompressed.
pub const STORED_UNCOMPRESSED: &str = "Stored uncompressed, about four times the game's size";

/// The list of map pictures.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub version: u32,
    pub sheets: Vec<Sheet>,
}

/// One texture of the game's package and the pictures on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    /// The compiled texture's path in the game's package (`….vtex_c`).
    pub texture: String,
    /// The material that shows it (`.vmat`).
    pub material: String,
    /// `hideout` or `match_map`.
    pub group: String,
    pub width: u32,
    pub height: u32,
    /// The CRC32 of the texture in the package's directory, 8 hex digits.
    pub crc32: String,
    /// The CRC32 of other pictures the game puts on this sheet for a season, with the same
    /// size and the same places.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_crc32: Vec<String>,
    /// Other textures of the material that stay the game's.
    #[serde(default)]
    pub companions: Vec<Companion>,
    pub pictures: Vec<Picture>,
}

/// A texture of the same material the app leaves as the game has it, with the
/// one sentence the user gets about it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Companion {
    /// The material's input (`g_tSelfIllumMask`).
    pub input: String,
    pub texture: String,
    pub note_en: String,
    pub note_zh: String,
}

/// One picture of a sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    /// `<sheet name>/<number>`, unique in the list.
    pub id: String,
    pub label_en: String,
    pub label_zh: String,
    /// Pixels on the sheet, `[x0, y0, x1, y1]` (x1 and y1 exclusive).
    pub rect: [u32; 4],
    /// The clockwise turn (0, 90, 180, 270) the user's upright picture gets
    /// before it is painted; then `mirror` flips it left to right.
    #[serde(default)]
    pub turn: u16,
    #[serde(default)]
    pub mirror: bool,
    #[serde(default)]
    pub places: Vec<Place>,
    /// `crop_varies`, `mixed_orientation`, …
    #[serde(default)]
    pub notes: Vec<String>,
}

/// Where the game shows a picture, and how many times.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub where_en: String,
    pub where_zh: String,
    pub count: u32,
}

impl Sheet {
    /// Whether this CRC32 is the sheet's, with its usual pictures or with those of a season.
    pub fn is_known(&self, crc32: &str) -> bool {
        std::iter::once(&self.crc32).chain(&self.other_crc32).any(|known| known.eq_ignore_ascii_case(crc32))
    }
}
impl Picture {
    pub fn width(&self) -> u32 {
        self.rect[2] - self.rect[0]
    }
    pub fn height(&self) -> u32 {
        self.rect[3] - self.rect[1]
    }
    /// The size of the picture upright (before its turn).
    pub fn upright_size(&self) -> (u32, u32) {
        if self.turn % 180 == 90 { (self.height(), self.width()) } else { (self.width(), self.height()) }
    }
}

/// The note of a picture left out of this version (where the game shows it is
/// not checked): not listed, never painted.
pub const UNVERIFIED_NOTE: &str = "unverified";
/// The reason a picture left out of this version is skipped.
pub const NOT_IN_THIS_VERSION: &str = "This map picture is not in this version of the app, so it was left out";
/// Whether a picture is listed and painted in this version.
pub fn listed(picture: &Picture) -> bool {
    !picture.notes.iter().any(|n| n == UNVERIFIED_NOTE)
}

/// The app's list of map pictures.
pub fn catalog() -> &'static Catalog {
    static LIST: OnceLock<Catalog> = OnceLock::new();
    LIST.get_or_init(|| serde_json::from_str(include_str!("../../../../resources/catalog/map_pictures.json")).unwrap_or_default())
}

/// What is wrong with a list, if anything: every rectangle non-empty and inside
/// its sheet, ids unique, both labels present, turns of whole quarters.
pub fn check_catalog(catalog: &Catalog) -> std::result::Result<(), String> {
    let mut ids = std::collections::BTreeSet::new();
    let mut textures = std::collections::BTreeSet::new();
    for sheet in &catalog.sheets {
        let t = &sheet.texture;
        if !casefold(t).ends_with(".vtex_c") || deadlock_core::safety::relative_asset(t).is_err() {
            return Err(format!("{t}: not a compiled texture path"));
        }
        if !textures.insert(casefold(t)) {
            return Err(format!("{t}: listed twice"));
        }
        if !["hideout", "match_map"].contains(&sheet.group.as_str()) {
            return Err(format!("{t}: group {}", sheet.group));
        }
        let crc32 = |v: &String| v.len() == 8 && u32::from_str_radix(v, 16).is_ok();
        if sheet.width == 0 || sheet.height == 0 || !crc32(&sheet.crc32) || !sheet.other_crc32.iter().all(crc32) {
            return Err(format!("{t}: size or CRC32"));
        }
        if sheet.pictures.is_empty() {
            return Err(format!("{t}: no pictures"));
        }
        for c in &sheet.companions {
            if c.note_en.trim().is_empty() || c.note_zh.trim().is_empty() || c.texture.trim().is_empty() {
                return Err(format!("{t}: a companion without its texture or both notes"));
            }
        }
        for p in &sheet.pictures {
            let [x0, y0, x1, y1] = p.rect;
            if x0 >= x1 || y0 >= y1 || x1 > sheet.width || y1 > sheet.height {
                return Err(format!("{}: rectangle {:?} outside its {}x{} sheet", p.id, p.rect, sheet.width, sheet.height));
            }
            if !ids.insert(p.id.clone()) {
                return Err(format!("{}: id used twice", p.id));
            }
            if p.label_en.trim().is_empty() || p.label_zh.trim().is_empty() {
                return Err(format!("{}: a label is missing", p.id));
            }
            if p.turn % 90 != 0 || p.turn >= 360 {
                return Err(format!("{}: turn {}", p.id, p.turn));
            }
            if p.places.iter().any(|w| w.where_en.trim().is_empty() || w.where_zh.trim().is_empty()) {
                return Err(format!("{}: a place without both texts", p.id));
            }
        }
    }
    Ok(())
}

/// The picture `id` and its sheet.
pub fn find<'a>(catalog: &'a Catalog, id: &str) -> Option<(&'a Sheet, &'a Picture)> {
    catalog.sheets.iter().find_map(|s| s.pictures.iter().find(|p| p.id == id).map(|p| (s, p)))
}

/// Whether a sheet's pictures can be painted in the user's game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SheetState {
    Ready,
    Locked { reason: String },
}

fn locked() -> SheetState {
    SheetState::Locked { reason: SHEET_CHANGED.into() }
}

/// The guard, from the package's directory alone: the sheet's texture is in the
/// package at its path with a CRC32 of the list. The size is checked when the
/// sheet is read ([`read_sheet`]).
pub fn sheet_state(archive: &Vpk, sheet: &Sheet) -> SheetState {
    match archive.entries.get(&casefold(&sheet.texture)) {
        Some(entry) if sheet.is_known(&format!("{:08x}", entry.crc)) => SheetState::Ready,
        _ => locked(),
    }
}

/// The state of every sheet of the list, by texture path.
pub fn sheet_states(on: bool, catalog: &Catalog, archive: &Vpk) -> Result<BTreeMap<String, SheetState>> {
    if !on {
        return Err(fail(MAP_TEXTURES_OFF));
    }
    Ok(catalog.sheets.iter().map(|s| (s.texture.clone(), sheet_state(archive, s))).collect())
}

/// The game's sheet: its file and its full image (alpha kept). A sheet that
/// fails the guard (path, CRC32 or size) is `SHEET_CHANGED`.
pub fn read_sheet(archive: &Vpk, sheet: &Sheet, cancel: &CancellationToken) -> Result<(Vec<u8>, RgbaImage)> {
    if sheet_state(archive, sheet) != SheetState::Ready {
        return Err(fail(SHEET_CHANGED));
    }
    let raw = crate::read(archive, &sheet.texture)?;
    let meta = icons::texture_metadata(&raw)?;
    if (u32::from(meta.width), u32::from(meta.height)) != (sheet.width, sheet.height)
        || (meta.display_width, meta.display_height) != (meta.width, meta.height)
    {
        return Err(fail(SHEET_CHANGED));
    }
    let image = icons::texture_full(&raw, cancel)?;
    Ok((raw, image))
}

/// The upright picture turned and mirrored the way the sheet holds it.
pub fn placed(upright: &RgbaImage, turn: u16, mirror: bool) -> RgbaImage {
    let turned = match turn % 360 {
        90 => imageops::rotate90(upright),
        180 => imageops::rotate180(upright),
        270 => imageops::rotate270(upright),
        _ => upright.clone(),
    };
    if mirror { imageops::flip_horizontal(&turned) } else { turned }
}

/// The exact inverse of [`placed`]: a cut from the sheet, upright.
pub fn upright(cut: &RgbaImage, turn: u16, mirror: bool) -> RgbaImage {
    let flipped = if mirror { imageops::flip_horizontal(cut) } else { cut.clone() };
    match turn % 360 {
        90 => imageops::rotate270(&flipped),
        180 => imageops::rotate180(&flipped),
        270 => imageops::rotate90(&flipped),
        _ => flipped,
    }
}

/// The game's own picture for an entry: its rectangle cut from the decoded sheet
/// and turned upright, opaque (sheets keep other data in alpha).
pub fn game_picture(sheet: &RgbaImage, picture: &Picture) -> RgbaImage {
    let [x0, y0, _, _] = picture.rect;
    let cut = imageops::crop_imm(sheet, x0, y0, picture.width(), picture.height()).to_image();
    let mut out = upright(&cut, picture.turn, picture.mirror);
    for p in out.pixels_mut() {
        p[3] = 255;
    }
    out
}

/// How the user's picture fills its frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// The frame is filled; what sticks out at the sides is cut (the default).
    #[default]
    Fill,
    /// All of the picture, with black bars.
    Fit,
    /// Stretched to the frame.
    Stretch,
}

/// The user's picture at `width` × `height`, opaque: transparent parts and the
/// bars of `Fit` are black.
pub fn fitted(user: &RgbaImage, width: u32, height: u32, fit: Fit) -> RgbaImage {
    let (uw, uh) = (user.width().max(1) as f64, user.height().max(1) as f64);
    let (w, h) = (width as f64, height as f64);
    let filter = imageops::FilterType::CatmullRom;
    let mut out = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 255]));
    let scaled = |sw: u32, sh: u32| imageops::resize(user, sw.max(1), sh.max(1), filter);
    let (picture, dx, dy) = match fit {
        Fit::Stretch => (scaled(width, height), 0i64, 0i64),
        Fit::Fill | Fit::Fit => {
            let scale = if fit == Fit::Fill { (w / uw).max(h / uh) } else { (w / uw).min(h / uh) };
            let (sw, sh) = ((uw * scale).round() as u32, (uh * scale).round() as u32);
            let (sw, sh) = if fit == Fit::Fill { (sw.max(width), sh.max(height)) } else { (sw.min(width), sh.min(height)) };
            (scaled(sw, sh), (i64::from(width) - i64::from(sw)) / 2, (i64::from(height) - i64::from(sh)) / 2)
        }
    };
    for (x, y, p) in picture.enumerate_pixels() {
        let (tx, ty) = (i64::from(x) + dx, i64::from(y) + dy);
        if tx < 0 || ty < 0 || tx >= i64::from(width) || ty >= i64::from(height) {
            continue;
        }
        let a = u32::from(p[3]);
        let over = |v: u8| ((u32::from(v) * a + 127) / 255) as u8;
        out.put_pixel(tx as u32, ty as u32, Rgba([over(p[0]), over(p[1]), over(p[2]), 255]));
    }
    out
}

/// Paints the user's picture into the picture's rectangle on `sheet`: fitted to
/// the upright frame, then turned and mirrored. Colour only: inside the
/// rectangle the sheet keeps its own alpha (the material's mask or coverage).
/// Outside the rectangle nothing changes.
pub fn paint(sheet: &mut RgbaImage, picture: &Picture, user: &RgbaImage, fit: Fit) {
    let (w, h) = picture.upright_size();
    let block = placed(&fitted(user, w, h, fit), picture.turn, picture.mirror);
    let [x0, y0, _, _] = picture.rect;
    for (x, y, p) in block.enumerate_pixels() {
        let (sx, sy) = (x0 + x, y0 + y);
        if sx < sheet.width() && sy < sheet.height() {
            let alpha = sheet.get_pixel(sx, sy)[3];
            sheet.put_pixel(sx, sy, Rgba([p[0], p[1], p[2], alpha]));
        }
    }
}

/// A picture for a page: at most `max_dimension` on its longer side, as PNG.
pub fn preview_png(image: &RgbaImage, max_dimension: u32) -> Result<Vec<u8>> {
    let longest = image.width().max(image.height()).max(1);
    let max = max_dimension.clamp(32, 1024);
    if longest <= max {
        return png(image);
    }
    let scale = f64::from(max) / f64::from(longest);
    let (w, h) = (((f64::from(image.width()) * scale).round() as u32).max(1), ((f64::from(image.height()) * scale).round() as u32).max(1));
    png(&imageops::resize(image, w, h, imageops::FilterType::Triangle))
}

/// The width and height of the user's picture, as the painter reads it.
pub fn source_size(path: &std::path::Path, cancel: &CancellationToken) -> Result<[u32; 2]> {
    icons::readable_picture(path, "map picture", cancel)?;
    let (user, _) = icons::decode_image(&read_file(path)?, cancel)?;
    Ok([user.width(), user.height()])
}

/// The user's picture as it will fill the entry's frame, upright.
pub fn fitted_picture(path: &std::path::Path, picture: &Picture, fit: Fit, cancel: &CancellationToken) -> Result<RgbaImage> {
    icons::readable_picture(path, &picture.id, cancel)?;
    let (user, _) = icons::decode_image(&read_file(path)?, cancel)?;
    let (w, h) = picture.upright_size();
    Ok(fitted(&user, w, h, fit))
}

fn dword(raw: &[u8], at: usize) -> Result<u32> {
    raw.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).ok_or_else(|| fail("Truncated texture header"))
}

/// A BC7 texture's mips as stored: level 0 (the full image) last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bc7Mips {
    pub width: u32,
    pub height: u32,
    pub flags: u16,
    /// Byte range of each level in the file, level 0 first.
    pub ranges: Vec<(usize, usize)>,
    /// Whether the levels are LZ4-compressed (the compiler's output).
    pub compressed: bool,
}

/// Bytes of a level's 4 × 4 blocks.
fn level_bytes(width: u32, height: u32, level: usize) -> usize {
    let (w, h) = ((width >> level).max(1), (height >> level).max(1));
    w.div_ceil(4) as usize * h.div_ceil(4) as usize * 16
}

/// Reads where each mip of a BC7 texture is: a plain 2D BC7 texture, its mips
/// stored one after the other to the end of the file, smallest first, raw or
/// LZ4-compressed per mip (the size list after the 12-byte entry of extra
/// data 4, as the compiler writes it, or inside it).
pub fn bc7_mips(raw: &[u8]) -> Result<Bc7Mips> {
    let layout = deadlock_vpk::resource_blocks(raw).map_err(fail)?;
    let data = layout.blocks.iter().filter(|b| b.name == "DATA").collect::<Vec<_>>();
    let [data] = data.as_slice() else { return Err(fail("Texture has no unique DATA block")) };
    let (start, end) = (data.offset, data.offset + data.size);
    if data.size < 40 {
        return Err(fail("Truncated texture header"));
    }
    let word = |at: usize| u16::from_le_bytes([raw[start + at], raw[start + at + 1]]);
    let (version, flags, width, height, depth) = (word(0), word(2), u32::from(word(20)), u32::from(word(22)), word(24));
    let (format, mips) = (raw[start + 26], raw[start + 27] as usize);
    if version != 1 || format != 20 || depth != 1 || mips == 0 || width == 0 || height == 0 || flags & (16 | 32 | 64) != 0 {
        return Err(fail("Not a plain BC7 texture"));
    }
    let table = start + 32 + dword(raw, start + 32)? as usize;
    let count = dword(raw, start + 36)? as usize;
    let mut stored: Option<Vec<usize>> = None;
    for i in 0..count {
        let pos = table + i * 12;
        if pos + 12 > end {
            return Err(fail("Texture extra-data table is invalid"));
        }
        if dword(raw, pos)? != 4 {
            continue;
        }
        let item = pos + 4 + dword(raw, pos + 4)? as usize;
        let mode = dword(raw, item)?;
        let values = item + 4 + dword(raw, item + 4)? as usize;
        let n = dword(raw, item + 8)? as usize;
        if n != mips || values < item + 12 || values + n * 4 > end {
            return Err(fail("Texture mip size table is invalid"));
        }
        if mode == 1 {
            stored = Some((0..n).map(|k| dword(raw, values + k * 4).map(|v| v as usize)).collect::<Result<_>>()?);
        }
    }
    let sizes: Vec<usize> = (0..mips).map(|l| stored.as_ref().map_or_else(|| level_bytes(width, height, l), |s| s[l])).collect();
    let total: usize = sizes.iter().sum();
    if end.checked_add(total) != Some(raw.len()) {
        return Err(fail("Texture mips do not fill the file"));
    }
    let mut ranges = Vec::with_capacity(mips);
    let mut at = raw.len();
    for size in sizes {
        ranges.push((at - size, at));
        at -= size;
    }
    Ok(Bc7Mips { width, height, flags, ranges, compressed: stored.is_some() })
}

/// The blocks of one level, decompressed where they are stored compressed.
pub fn level_blocks(raw: &[u8], mips: &Bc7Mips, level: usize) -> Result<Vec<u8>> {
    let (a, b) = mips.ranges[level];
    let expected = level_bytes(mips.width, mips.height, level);
    let bytes = if b - a != expected {
        lz4_flex::block::decompress(&raw[a..b], expected).map_err(fail)?
    } else {
        raw[a..b].to_vec()
    };
    if bytes.len() != expected {
        return Err(fail("Texture mip has the wrong size"));
    }
    Ok(bytes)
}

/// The blocks of level `level` the writer replaces for the painted rectangles
/// `rects` (sheet pixels, x1 and y1 exclusive), row by row: each rectangle scaled
/// to the level, one texel of margin on every side, rounded out to whole 4 × 4
/// blocks. A level whose longer side is 16 texels or less is replaced whole.
pub fn footprint(width: u32, height: u32, level: usize, rects: &[[u32; 4]]) -> Vec<bool> {
    let (w, h) = ((width >> level).max(1), (height >> level).max(1));
    let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
    let mut mask = vec![false; (bw * bh) as usize];
    let whole = w.max(h) <= 16 && !rects.is_empty();
    let scale = 1u32 << level;
    for r in rects {
        let (x0, x1) = ((r[0] / scale).saturating_sub(1), (r[2].div_ceil(scale) + 1).min(w));
        let (y0, y1) = ((r[1] / scale).saturating_sub(1), (r[3].div_ceil(scale) + 1).min(h));
        for by in y0 / 4..y1.div_ceil(4) {
            for bx in x0 / 4..x1.div_ceil(4) {
                mask[(by * bw + bx) as usize] = true;
            }
        }
    }
    if whole {
        mask.fill(true);
    }
    mask
}

/// The game's file with the compiled blocks of the painted footprint copied in,
/// mip by mip. Nothing else changes.
fn splice(original: &[u8], game: &Bc7Mips, compiled: &[u8], built: &Bc7Mips, rects: &[[u32; 4]]) -> Result<Vec<u8>> {
    let mut out = original.to_vec();
    for level in 0..game.ranges.len() {
        let blocks = level_blocks(compiled, built, level)?;
        let (start, _) = game.ranges[level];
        for (i, on) in footprint(game.width, game.height, level, rects).into_iter().enumerate() {
            if on {
                out[start + i * 16..start + i * 16 + 16].copy_from_slice(&blocks[i * 16..i * 16 + 16]);
            }
        }
    }
    Ok(out)
}

/// One written sheet.
#[derive(Debug, Clone)]
pub struct SheetWrite {
    pub bytes: Vec<u8>,
    /// Written by compile and splice (the game's size and layout).
    pub compressed: bool,
    /// Why the sheet is stored uncompressed (`STORED_UNCOMPRESSED`, then the cause).
    pub note: Option<String>,
}

/// The compiler of the writer: (the sheet's path, the game's file, the painted
/// sheet as PNG at the sheet's size) → the compiled texture.
pub type Compile<'a> = dyn FnMut(&str, &[u8], &[u8]) -> Result<Vec<u8>> + 'a;

fn png(image: &RgbaImage) -> Result<Vec<u8>> {
    let mut out = vec![];
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(image.as_raw(), image.width(), image.height(), image::ExtendedColorType::Rgba8)
        .map_err(fail)?;
    Ok(out)
}

/// Compile and splice, when the game's sheet is a plain BC7 texture and the
/// compiler's output has its size, flags and mip count.
fn compressed(target: &str, original: &[u8], picture: &[u8], rects: &[[u32; 4]], compile: &mut Compile<'_>) -> Result<Vec<u8>> {
    let game = bc7_mips(original).map_err(|e| fail(format!("the game's sheet is not stored the way the writer handles ({e})")))?;
    let meta = icons::texture_metadata(original)?;
    if game.compressed || meta.flags & !(1 | 2 | 4 | 8) != 0 {
        return Err(fail("the game's sheet is not stored the way the writer handles"));
    }
    let compiled = compile(target, original, picture)?;
    let built = bc7_mips(&compiled).map_err(|e| fail(format!("the compiled sheet is unreadable ({e})")))?;
    if (built.width, built.height, built.flags, built.ranges.len()) != (game.width, game.height, game.flags, game.ranges.len()) {
        return Err(fail("the compiled sheet differs from the game's in size, flags or mips"));
    }
    let out = splice(original, &game, &compiled, &built, rects)?;
    if out.len() != original.len() || icons::texture_metadata(&out)? != meta {
        return Err(fail("the written sheet differs from the game's layout"));
    }
    Ok(out)
}

/// Writes a painted sheet: compressed by compile and splice when `compile` is
/// given and works, else uncompressed with a note.
pub fn write_sheet(
    target: &str,
    original: &[u8],
    painted: &RgbaImage,
    rects: &[[u32; 4]],
    compile: Option<&mut Compile<'_>>,
    cancel: &CancellationToken,
) -> Result<SheetWrite> {
    let picture = png(painted)?;
    let cause = match compile {
        None => "no picture compiler is set up".to_string(),
        Some(compile) => match compressed(target, original, &picture, rects, compile) {
            Ok(bytes) => return Ok(SheetWrite { bytes, compressed: true, note: None }),
            Err(deadlock_core::CoreError::Cancelled) => return Err(deadlock_core::CoreError::Cancelled),
            Err(deadlock_core::CoreError::Integrity(cause)) => cause,
            Err(deadlock_core::CoreError::ToolFailed { .. }) => "the picture compiler failed (Logs hold its output)".into(),
            Err(e) => e.to_string().lines().next().unwrap_or_default().trim_end_matches('.').to_string(),
        },
    };
    cancel.check()?;
    let bytes = icons::rgba_texture(original, &picture, cancel)?;
    Ok(SheetWrite { bytes, compressed: false, note: Some(format!("{STORED_UNCOMPRESSED}: {cause}.")) })
}

/// One picture the user replaced, in applied order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PictureRequest {
    pub id: String,
    /// The user's picture (PNG or JPEG, as on the Items tab).
    pub picture: PathBuf,
    #[serde(default)]
    pub fit: Fit,
    /// Where the request comes from (a project's name), for the report.
    #[serde(default)]
    pub from: String,
}

/// A picture replaced by two requests: the later one is painted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overridden {
    pub id: String,
    pub painted: String,
    pub replaced: String,
}

/// A request that is not painted, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skipped {
    pub id: String,
    pub from: String,
    pub reason: String,
}

/// One written sheet in the report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetOutput {
    pub texture: String,
    /// The picture ids painted on it, in painted order.
    pub pictures: Vec<String>,
    pub compressed: bool,
    pub note: Option<String>,
    pub bytes: usize,
    pub game_bytes: usize,
    pub seconds: f64,
}

/// The engine's answer: one file per sheet (path in the package, bytes) and the report.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MapBuild {
    #[serde(skip)]
    pub files: Vec<(String, Vec<u8>)>,
    pub sheets: Vec<SheetOutput>,
    pub overridden: Vec<Overridden>,
    pub skipped: Vec<Skipped>,
}

/// Paints every request onto its sheet and writes one file per sheet. Requests
/// may come from several projects in applied order; for the same picture the
/// later one is painted and both are reported. A sheet's pictures are painted
/// in the order their ids first appear, so where two frames overlap (edge-to-edge
/// frames share a few pixels) the later one is on top. Pictures of a locked sheet and
/// ids the list does not have are skipped with their reason.
pub fn build(
    on: bool,
    catalog: &Catalog,
    archive: &Vpk,
    requests: &[PictureRequest],
    mut compile: Option<&mut Compile<'_>>,
    cancel: &CancellationToken,
) -> Result<MapBuild> {
    if !on {
        return Err(fail(MAP_TEXTURES_OFF));
    }
    let mut result = MapBuild::default();
    // The last request per picture, in the order of first appearance.
    let mut chosen: Vec<&PictureRequest> = vec![];
    for request in requests {
        match find(catalog, &request.id) {
            None => {
                result.skipped.push(Skipped { id: request.id.clone(), from: request.from.clone(), reason: UNKNOWN_PICTURE.into() });
                continue;
            }
            Some((_, picture)) if !listed(picture) => {
                result.skipped.push(Skipped { id: request.id.clone(), from: request.from.clone(), reason: NOT_IN_THIS_VERSION.into() });
                continue;
            }
            Some(_) => {}
        }
        if let Some(earlier) = chosen.iter_mut().find(|r| r.id == request.id) {
            result.overridden.push(Overridden { id: request.id.clone(), painted: request.from.clone(), replaced: earlier.from.clone() });
            *earlier = request;
        } else {
            chosen.push(request);
        }
    }
    for sheet in &catalog.sheets {
        let mine: Vec<&&PictureRequest> = chosen.iter().filter(|r| sheet.pictures.iter().any(|p| p.id == r.id)).collect();
        if mine.is_empty() {
            continue;
        }
        cancel.check()?;
        if sheet_state(archive, sheet) != SheetState::Ready {
            result.skipped.extend(mine.iter().map(|r| Skipped { id: r.id.clone(), from: r.from.clone(), reason: SHEET_CHANGED.into() }));
            continue;
        }
        let started = std::time::Instant::now();
        let (original, mut painted) = match read_sheet(archive, sheet, cancel) {
            Ok(read) => read,
            Err(e) if e.to_string().contains(SHEET_CHANGED) => {
                result.skipped.extend(mine.iter().map(|r| Skipped { id: r.id.clone(), from: r.from.clone(), reason: SHEET_CHANGED.into() }));
                continue;
            }
            Err(e) => return Err(e),
        };
        let mut rects = vec![];
        for request in &mine {
            let picture = sheet.pictures.iter().find(|p| p.id == request.id).expect("filtered above");
            icons::readable_picture(&request.picture, &picture.id, cancel)?;
            let (user, _) = icons::decode_image(&read_file(&request.picture)?, cancel)?;
            paint(&mut painted, picture, &user, request.fit);
            rects.push(picture.rect);
        }
        let written = write_sheet(&sheet.texture, &original, &painted, &rects, compile.as_deref_mut(), cancel)?;
        result.sheets.push(SheetOutput {
            texture: sheet.texture.clone(),
            pictures: mine.iter().map(|r| r.id.clone()).collect(),
            compressed: written.compressed,
            note: written.note,
            bytes: written.bytes.len(),
            game_bytes: original.len(),
            seconds: started.elapsed().as_secs_f64(),
        });
        result.files.push((sheet.texture.clone(), written.bytes));
    }
    Ok(result)
}

/// The game's package is not set (the map pictures' own message).
pub const MAP_NO_GAME: &str = "Choose the current Deadlock pak01_dir.vpk in Settings to see the map pictures";
/// The compiler made other files than the sheet.
pub const MAP_EXTRA_OUTPUT: &str = "The picture compiler made other files than the picture sheet";

impl crate::service::ComponentService<'_> {
    /// Writes the requested map pictures against the game in Settings, with the
    /// model toolset's compiler when one is set up (else uncompressed, noted per
    /// sheet). The caller holds the operation lease; nothing is written outside
    /// the toolset's temporary add-on, which is removed on every path.
    pub fn map_pictures(&self, on: bool, requests: &[PictureRequest]) -> Result<MapBuild> {
        if !on {
            return Err(fail(MAP_TEXTURES_OFF));
        }
        let pak = std::path::Path::new(&self.settings.pak);
        if self.settings.pak.is_empty() || !pak.is_file() {
            return Err(fail(MAP_NO_GAME));
        }
        let archive = crate::unread::open_game(pak)?;
        match deadlock_tools::toolchain::select(self.settings, true) {
            Ok(toolset) => {
                let mut compile = |target: &str, original: &[u8], picture: &[u8]| self.compile_map_sheet(&toolset, target, original, picture);
                build(on, catalog(), &archive, requests, Some(&mut compile), self.cancel)
            }
            Err(error) => {
                (self.log)(&format!("Map pictures: no picture compiler ({error}); sheets are stored uncompressed."));
                build(on, catalog(), &archive, requests, None, self.cancel)
            }
        }
    }

    /// One painted sheet through the toolset's compiler, the way the app compiles
    /// its other textures: a temporary add-on in the tool tree, the PNG at the
    /// sheet's size, the recipe named after the game's exact path; BC7 at the
    /// game's size with full mips. Returns the compiled file as the compiler wrote it.
    pub fn compile_map_sheet(&self, toolset: &deadlock_tools::toolchain::ModelToolset, target: &str, original: &[u8], picture: &[u8]) -> Result<Vec<u8>> {
        use deadlock_core::safety;
        let target = safety::relative_asset(target)?;
        let meta = icons::texture_metadata(original)?;
        let game_name = toolset.game.file_name().and_then(|n| n.to_str()).ok_or_else(|| fail("Invalid model game target"))?;
        let (_owner, content, game) = self.mount(&toolset.root, game_name, "mappictures")?;
        let folder = target.rsplit_once('/').map_or("", |(folder, _)| folder);
        let stem = target.rsplit('/').next().unwrap_or(&target).trim_end_matches(".vtex_c");
        let image = format!("{folder}/dmb_map_pictures/{stem}.png");
        let source_name = target.strip_suffix("_c").ok_or_else(|| fail("Not a compiled texture path"))?;
        let (image_path, source, output) = (safety::inside(&content, &image)?, safety::inside(&content, source_name)?, safety::inside(&game, &target)?);
        for path in [&image_path, &source, &output] {
            safety::require_native_path(path)?;
            std::fs::create_dir_all(path.parent().ok_or_else(|| fail("No folder"))?).map_err(fail)?;
        }
        std::fs::write(&image_path, picture).map_err(fail)?;
        std::fs::write(&source, icons::texture_source(&image, &meta)?).map_err(fail)?;
        deadlock_tools::compiler::compile_resource(self.runner, &toolset.compiler, &source, &output, Some(&toolset.game), self.clock, None, self.cancel)?;
        if crate::service::inventory(&game, self.cancel)?.keys().any(|p| casefold(p) != casefold(&target)) {
            return Err(fail(MAP_EXTRA_OUTPUT));
        }
        let _barrier = self.runner.quiescent()?;
        read_file(&output)
    }
}

#[cfg(test)]
#[path = "map_pictures_tests.rs"]
mod tests;
