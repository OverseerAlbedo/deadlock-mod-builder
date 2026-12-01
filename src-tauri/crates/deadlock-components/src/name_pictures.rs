//! The hero's name picture: the lettering of the hero's name on the select
//! screen, which the game keeps as a compiled vector picture
//! (`panorama/images/heroes/hero_names/<hero>.vsvg_c`, and a twin for other
//! languages named by the hero definition's `m_strLogoImageLocalized`).
//!
//! The game's file is two blocks, RED2 (what the compiler read) and DATA: the
//! CRC-32 of the SVG text, a table count of 0 and the SVG text itself. A
//! replacement takes the game's own file as the template and replaces only that
//! SVG text (`write`); every other block keeps its bytes, which `check_written`
//! proves on the written file at build and at install. The user's SVG is
//! checked first (`check_svg`: an SVG, no scripts, outside links, pictures
//! inside it or animation, not too large) and fitted into the game picture's own box
//! (`fit`: only the outer `svg` element's size and view box change, the
//! user's shapes are kept as they are).
//!
//! Whether name pictures are written at all is the switch
//! `SWITCHES.name_pictures`, on: with it off the catalog offers no name
//! picture and a build with a name picture row is refused (`SWITCHED_OFF`).
use crate::{CancellationToken, Result, fail, icon_catalog, read, sha};
use deadlock_core::{safety, text::casefold};
use deadlock_project::name_pictures::NamePictureRow;
use deadlock_resource::container;
use deadlock_vpk::Vpk;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// What this version can do with name pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switches {
    /// Replace the hero's name picture with the user's SVG.
    pub name_pictures: bool,
}
/// The switches of the app.
pub const SWITCHES: Switches = Switches { name_pictures: true };
#[cfg(feature = "name-picture-test-switches")]
static TEST_SWITCHES: std::sync::Mutex<Option<Switches>> = std::sync::Mutex::new(None);
/// Other switches for an end-to-end test only (feature
/// `name-picture-test-switches`, never enabled by the app's own build).
#[cfg(feature = "name-picture-test-switches")]
pub fn open_for_test(switches: Option<Switches>) {
    *TEST_SWITCHES.lock().unwrap_or_else(|e| e.into_inner()) = switches;
}
/// The switches in force: `SWITCHES` (or a test's own, see `open_for_test`).
pub fn switches() -> Switches {
    #[cfg(feature = "name-picture-test-switches")]
    if let Some(test) = *TEST_SWITCHES.lock().unwrap_or_else(|e| e.into_inner()) {
        return test;
    }
    SWITCHES
}

/// The largest SVG file taken, in bytes (the game's largest name picture is
/// about 128 KB; the written picture must stay well below the previewer's 4 MiB).
pub const MAX_SVG_BYTES: u64 = 2 * 1024 * 1024;

pub const NOT_AN_SVG: &str = "The name picture is not an SVG file the app can read.";
pub const ACTIVE_CONTENT: &str = "The name picture holds a script, a link to another file or an animation, which a name picture cannot use.";
pub const TOO_LARGE: &str = "The name picture's file is larger than 2 MB.";
pub const NO_SIZE: &str = "The name picture has no size the app can read: give its svg element a viewBox, or a width and height in pixels.";
pub const SWITCHED_OFF: &str = "This version of the app cannot replace the hero's name picture yet. Remove the name picture from the Select screen page.";
pub const NOT_THE_NAME: &str = "The name picture row does not name this hero's name picture. Remove it and choose the file again on the Select screen page.";
pub const NO_NAME: &str = "The game names no name picture for this hero.";
pub const GAME_LAYOUT: &str = "The game's name picture is stored in a way this version of the app does not know, so it was not replaced.";
pub const NOT_CARRIED: &str = "The written name picture did not read back as the game's file with only its SVG text replaced.";
pub const GAME_CHANGED: &str = "The game's name picture changed since this mod was built: build the mod again before installing.";
pub const NAME_CHANGED: &str = "The name picture changed since this mod was built: build the mod again before installing.";
/// What the catalog says of the twin for other languages, which is written with the name picture.
pub const WRITTEN_WITH_THE_NAME: &str = "Written together with the hero's name picture on the Select screen page.";

pub const EMBEDDED_PICTURE: &str = "The name picture holds a picture inside it, which the game does not draw: draw the lettering as vector shapes (paths) instead.";

/// Elements a name picture may not hold: scripts, other documents and animation.
const REFUSED_ELEMENTS: &[&str] = &[
    "script", "foreignObject", "animate", "animateMotion", "animateTransform", "animateColor", "set", "discard",
    "iframe", "object", "embed", "audio", "video", "handler", "listener",
];
/// Elements that hold a picture, embedded or linked: the game does not draw
/// them inside a name picture.
const PICTURE_ELEMENTS: &[&str] = &["image", "feImage"];

/// The box of a picture: x, y, width, height.
pub type ViewBox = [f64; 4];

fn number(value: &str) -> Option<f64> {
    let value = value.trim();
    let value = value.strip_suffix("px").unwrap_or(value).trim();
    value.parse::<f64>().ok().filter(|v| v.is_finite())
}
fn view_box(value: &str) -> Option<ViewBox> {
    let parts: Vec<f64> = value.split(|c: char| c.is_whitespace() || c == ',').filter(|s| !s.is_empty()).map(|s| s.parse::<f64>().ok().filter(|v| v.is_finite())).collect::<Option<_>>()?;
    let [x, y, w, h] = parts[..] else { return None };
    (w > 0. && h > 0.).then_some([x, y, w, h])
}
/// The picture's box: its view box, else its width and height in pixels.
fn picture_box(root: roxmltree::Node) -> Option<ViewBox> {
    if let Some(found) = root.attribute("viewBox").and_then(view_box) {
        return Some(found);
    }
    let (w, h) = (number(root.attribute("width")?)?, number(root.attribute("height")?)?);
    (w > 0. && h > 0.).then_some([0., 0., w, h])
}
/// The size the game draws a picture at: its width and height in pixels, else its view box's.
fn drawn_size(root: roxmltree::Node) -> Option<(f64, f64)> {
    let pair = root.attribute("width").and_then(number).zip(root.attribute("height").and_then(number)).filter(|(w, h)| *w > 0. && *h > 0.);
    pair.or_else(|| picture_box(root).map(|b| (b[2], b[3])))
}
fn parse(text: &str) -> std::result::Result<roxmltree::Document<'_>, roxmltree::Error> {
    roxmltree::Document::parse_with_options(text, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() })
}

/// The user's SVG, checked: its text (without a byte-order mark) and its box.
#[derive(Debug, Clone)]
pub struct Svg {
    pub text: String,
    pub view: ViewBox,
}

/// Checks a name picture the user chose: an SVG (UTF-8 text whose root is an
/// `svg` element) of at most `MAX_SVG_BYTES`, without scripts, event
/// attributes, outside links, pictures (embedded or linked: the game draws
/// only the vector shapes), style imports, entity declarations or animation,
/// with a size.
pub fn check_svg(raw: &[u8]) -> Result<Svg> {
    if raw.len() as u64 > MAX_SVG_BYTES {
        return Err(fail(TOO_LARGE));
    }
    let text = std::str::from_utf8(raw).map_err(|_| fail(NOT_AN_SVG))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.contains("<!ENTITY") {
        return Err(fail(ACTIVE_CONTENT));
    }
    let doc = parse(text).map_err(|_| fail(NOT_AN_SVG))?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" || root.tag_name().namespace().is_some_and(|ns| ns != "http://www.w3.org/2000/svg") {
        return Err(fail(NOT_AN_SVG));
    }
    for node in doc.descendants() {
        if node.is_pi() {
            return Err(fail(ACTIVE_CONTENT));
        }
        if !node.is_element() {
            continue;
        }
        let name = node.tag_name().name();
        if PICTURE_ELEMENTS.iter().any(|p| p.eq_ignore_ascii_case(name)) {
            return Err(fail(EMBEDDED_PICTURE));
        }
        if REFUSED_ELEMENTS.contains(&name) {
            return Err(fail(ACTIVE_CONTENT));
        }
        for attr in node.attributes() {
            let key = attr.name().to_ascii_lowercase();
            let value = attr.value().trim();
            if key.starts_with("on") {
                return Err(fail(ACTIVE_CONTENT));
            }
            if key == "href" && !value.starts_with('#') {
                return Err(fail(if value.to_ascii_lowercase().starts_with("data:image/") { EMBEDDED_PICTURE } else { ACTIVE_CONTENT }));
            }
        }
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains("data:image/") {
        return Err(fail(EMBEDDED_PICTURE));
    }
    if lower.contains("@import") || lower.split("url(").skip(1).any(|v| !v.trim_start().trim_start_matches(['\'', '"']).starts_with('#')) {
        return Err(fail(ACTIVE_CONTENT));
    }
    let view = picture_box(root).ok_or_else(|| fail(NO_SIZE))?;
    Ok(Svg { text: text.to_owned(), view })
}

fn shown(value: f64) -> String {
    let rounded = (value * 10000.).round() / 10000.;
    let text = format!("{rounded:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".into() } else { text.into() }
}

/// The user's picture fitted into a box of `width` × `height` (the game
/// picture's): scaled to fit inside, centred, keeping its shape. Only the
/// outer `svg` element changes: its width and height become the box's and
/// its view box is widened to the box's shape around the picture's own;
/// everything inside it is kept byte for byte. Anything before the `svg`
/// element (an XML declaration, a document type) is left out. A picture
/// whose element already has the box's size and view box is kept whole.
pub fn fit(svg: &Svg, width: f64, height: f64) -> Result<String> {
    let doc = parse(&svg.text).map_err(|_| fail(NOT_AN_SVG))?;
    let root = doc.root_element();
    let [x, y, w, h] = svg.view;
    let (mut vx, mut vy, mut vw, mut vh) = (x, y, w, h);
    let ratio = width / height;
    if w / h < ratio {
        vw = h * ratio;
        vx = x - (vw - w) / 2.;
    } else {
        vh = w / ratio;
        vy = y - (vh - h) / 2.;
    }
    let view = format!("{} {} {} {}", shown(vx), shown(vy), shown(vw), shown(vh));
    let same = |name: &str, want: f64| root.attribute(name).and_then(number).is_some_and(|v| (v - want).abs() < 1e-9);
    let same_view = root.attribute("viewBox").and_then(view_box).is_some_and(|b| b.iter().zip([vx, vy, vw, vh]).all(|(a, b)| (a - b).abs() < 1e-9));
    let range = root.range();
    let element = &svg.text[range.clone()];
    if same("width", width) && same("height", height) && same_view && root.attribute("preserveAspectRatio").is_none() {
        return Ok(element.to_owned());
    }
    // Edits inside the start tag, as (start, end, text) relative to the element.
    let mut edits: Vec<(usize, usize, String)> = vec![];
    let after_name = 1 + element[1..].find(|c: char| c.is_whitespace() || c == '>' || c == '/').ok_or_else(|| fail(NOT_AN_SVG))?;
    for (name, value) in [("width", shown(width)), ("height", shown(height)), ("viewBox", view.clone()), ("preserveAspectRatio", "xMidYMid meet".into())] {
        match root.attributes().find(|a| a.name() == name && a.namespace().is_none()) {
            Some(attr) => {
                let value_range = attr.range_value();
                edits.push((value_range.start - range.start, value_range.end - range.start, value));
            }
            None if name != "preserveAspectRatio" => edits.push((after_name, after_name, format!(" {name}=\"{value}\""))),
            None => {}
        }
    }
    // From the end, so earlier positions stay valid; insertions at one place keep their order.
    let mut edits: Vec<(usize, (usize, usize, String))> = edits.into_iter().enumerate().collect();
    edits.sort_by(|(i, a), (j, b)| b.0.cmp(&a.0).then(j.cmp(i)));
    let mut out = element.to_owned();
    for (_, (start, end, text)) in edits {
        out.replace_range(start..end, &text);
    }
    Ok(out)
}

/// The SVG text of a game name picture (`GAME_LAYOUT` for any other layout).
pub fn game_svg(original: &[u8]) -> Result<&str> {
    let layout = container::layout(original).map_err(|_| fail(GAME_LAYOUT))?;
    let block = container::unique(&layout.blocks, "DATA").map_err(|_| fail(GAME_LAYOUT))?;
    let data = container::payload(original, block).map_err(|_| fail(GAME_LAYOUT))?;
    if data.len() < 6 || u16::from_le_bytes([data[4], data[5]]) != 0 {
        return Err(fail(GAME_LAYOUT));
    }
    let svg = &data[6..];
    if crc32fast::hash(svg) != u32::from_le_bytes(data[..4].try_into().unwrap()) {
        return Err(fail(GAME_LAYOUT));
    }
    std::str::from_utf8(svg).map_err(|_| fail(GAME_LAYOUT))
}
/// The size the game draws its name picture at.
pub fn game_size(original: &[u8]) -> Result<(f64, f64)> {
    let text = game_svg(original)?;
    let doc = parse(text).map_err(|_| fail(GAME_LAYOUT))?;
    drawn_size(doc.root_element()).ok_or_else(|| fail(GAME_LAYOUT))
}
fn data_of(svg: &[u8]) -> Vec<u8> {
    let mut data = crc32fast::hash(svg).to_le_bytes().to_vec();
    data.extend(0u16.to_le_bytes());
    data.extend(svg);
    data
}
/// The game's name picture `original` with its SVG text replaced by `svg`,
/// every other byte of the file as the game has it (`check_written` holds).
pub fn write(original: &[u8], svg: &str) -> Result<Vec<u8>> {
    game_svg(original)?;
    let written = container::rebuild(original, &BTreeMap::from([("DATA".to_owned(), data_of(svg.as_bytes()))])).map_err(|_| fail(GAME_LAYOUT))?;
    check_written(original, &written, svg.as_bytes())?;
    Ok(written)
}
/// `written` is `original` with only its SVG text replaced by `svg`: the same
/// header, the same blocks in the same order, every block but DATA byte for
/// byte, and DATA the checksum, an empty table and `svg`.
pub fn check_written(original: &[u8], written: &[u8], svg: &[u8]) -> Result<()> {
    let not = || fail(NOT_CARRIED);
    let old = container::layout(original).map_err(|_| not())?;
    let new = container::layout(written).map_err(|_| not())?;
    if original.get(4..8) != written.get(4..8) || old.resource_version != new.resource_version || old.blocks.len() != new.blocks.len() {
        return Err(not());
    }
    for (a, b) in old.blocks.iter().zip(&new.blocks) {
        if a.name != b.name {
            return Err(not());
        }
        let after = container::payload(written, b).map_err(|_| not())?;
        if a.name == "DATA" {
            if after != data_of(svg).as_slice() {
                return Err(not());
            }
        } else if container::payload(original, a).map_err(|_| not())? != after {
            return Err(not());
        }
    }
    if game_svg(written).map_err(|_| not())?.as_bytes() != svg {
        return Err(not());
    }
    Ok(())
}

/// One written file: the game's picture it replaces and what was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameFile {
    pub target: String,
    pub original_sha256: String,
    pub sha256: String,
    /// The SVG text written into it.
    pub svg_sha256: String,
}
/// What a build wrote for the name picture rows. Empty without rows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameReceipt {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<NamePictureRow>,
    /// The user's SVG file's SHA-256.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_sha256: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<NameFile>,
}
impl NameReceipt {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.files.is_empty()
    }
    /// The game files the build replaced.
    pub fn packaged(&self) -> Vec<String> {
        self.files.iter().map(|f| f.target.clone()).collect()
    }
    /// The rows this receipt was built from are exactly `rows`.
    pub fn same_rows(&self, rows: &[NamePictureRow]) -> bool {
        self.rows == rows
    }
}

/// The hero's name pictures from the game's definitions.
pub fn names_of(archive: &Vpk, model: &str, cancel: &CancellationToken) -> Result<icon_catalog::NamePair> {
    icon_catalog::discover(archive, model, cancel)?.names.ok_or_else(|| fail(NO_NAME))
}
/// The user's SVG file, read and checked (`check_svg`), with its SHA-256.
pub fn read_svg(path: &Path) -> Result<(Svg, String)> {
    let size = std::fs::metadata(path).map_err(fail)?.len();
    if size > MAX_SVG_BYTES {
        return Err(fail(TOO_LARGE));
    }
    let raw = crate::read_file(path)?;
    Ok((check_svg(&raw)?, sha(&raw)))
}
/// The game's name picture `target` replaced by the user's picture, fitted
/// into its box: the bytes to write.
pub fn replaced(original: &[u8], svg: &Svg) -> Result<Vec<u8>> {
    let (width, height) = game_size(original)?;
    write(original, &fit(svg, width, height)?)
}

/// Writes the replaced name picture and its twin for other languages into
/// `game` (the build's output folder) from the game's files and the user's
/// SVG. Refused while the switch is off, for a row that does not name the
/// hero's English name picture, and when the game's picture changed since
/// the row was made.
pub fn stage(archive: &Vpk, model: &str, rows: &[NamePictureRow], game: &Path, cancel: &CancellationToken) -> Result<NameReceipt> {
    stage_with(archive, model, rows, game, cancel, switches())
}
/// `stage` with the switches given.
pub fn stage_with(archive: &Vpk, model: &str, rows: &[NamePictureRow], game: &Path, cancel: &CancellationToken, switches: Switches) -> Result<NameReceipt> {
    if rows.is_empty() {
        return Ok(NameReceipt::default());
    }
    if !switches.name_pictures {
        return Err(fail(SWITCHED_OFF));
    }
    let names = names_of(archive, model, cancel)?;
    let mut receipt = NameReceipt { rows: rows.to_vec(), ..Default::default() };
    for row in rows {
        if casefold(&row.target) != names.english {
            return Err(fail(NOT_THE_NAME));
        }
        let (svg, source_sha256) = read_svg(Path::new(&row.source))?;
        receipt.source_sha256 = source_sha256;
        for target in std::iter::once(&names.english).chain(names.localized.as_ref()) {
            cancel.check()?;
            let entry = archive.entries.get(target).ok_or_else(|| fail(NO_NAME))?;
            let original = read(archive, &entry.path)?;
            if target == &names.english && row.original_sha256.as_ref().is_some_and(|h| *h != sha(&original)) {
                return Err(fail(GAME_CHANGED));
            }
            let written = replaced(&original, &svg)?;
            safety::atomic_write(&safety::inside(game, &entry.path)?, &written)?;
            receipt.files.push(NameFile {
                target: entry.path.clone(),
                original_sha256: sha(&original),
                sha256: sha(&written),
                svg_sha256: sha(game_svg(&written)?.as_bytes()),
            });
        }
    }
    Ok(receipt)
}

/// At install and for a frozen build: the written files are still the
/// hero's name pictures, made from the game's current files, and read back
/// as those files with only their SVG text replaced. Nothing is read without rows.
pub fn verify_entries(archive: &Vpk, model: &str, receipt: &NameReceipt, directory: &Path, cancel: &CancellationToken) -> Result<()> {
    verify_entries_with(archive, model, receipt, directory, cancel, switches())
}
/// `verify_entries` with the switches given.
pub fn verify_entries_with(archive: &Vpk, model: &str, receipt: &NameReceipt, directory: &Path, cancel: &CancellationToken, switches: Switches) -> Result<()> {
    if receipt.is_empty() {
        return Ok(());
    }
    if !switches.name_pictures {
        return Err(fail(SWITCHED_OFF));
    }
    let names = names_of(archive, model, cancel)?;
    let wanted: Vec<&String> = std::iter::once(&names.english).chain(names.localized.as_ref()).collect();
    let mut targets: Vec<String> = receipt.files.iter().map(|f| casefold(&f.target)).collect();
    targets.sort();
    let mut expected: Vec<String> = wanted.iter().map(|t| (*t).clone()).collect();
    expected.sort();
    if targets != expected || receipt.rows.iter().any(|r| casefold(&r.target) != names.english) {
        return Err(fail(NOT_THE_NAME));
    }
    for file in &receipt.files {
        cancel.check()?;
        let original = read(archive, &file.target)?;
        if sha(&original) != file.original_sha256 {
            return Err(fail(GAME_CHANGED));
        }
        let written = crate::read_file(&safety::inside(directory, &file.target)?)?;
        if sha(&written) != file.sha256 {
            return Err(fail(NAME_CHANGED));
        }
        let svg = game_svg(&written).map_err(|_| fail(NOT_CARRIED))?;
        if sha(svg.as_bytes()) != file.svg_sha256 {
            return Err(fail(NOT_CARRIED));
        }
        check_written(&original, &written, svg.as_bytes())?;
    }
    Ok(())
}
