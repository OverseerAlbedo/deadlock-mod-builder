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
//! inside it or animation, not too large) and written on its own page
//! (`fit`: the game fits a name picture's page into the name's area keeping
//! its shape, so the page is the picture's own, cropped to what is drawn when
//! the drawn box can be computed safely; the outer `svg` element's size
//! is set to its view box's, and the view box always starts at `0 0`, because
//! the game draws a name picture's coordinates as they are and ignores where
//! the view box starts; the user's shapes are moved by the view box's offset
//! instead, their coordinates rewritten in a plain document and wrapped in one
//! translated group in any other).
//!
//! Whether name pictures are written at all is the switch
//! `SWITCHES.name_pictures`, on: with it off the catalog offers no name
//! picture and a build with a name picture row is refused (`SWITCHED_OFF`).
use crate::{CancellationToken, Result, fail, icon_catalog, read, sha};
use deadlock_core::{safety, text::casefold};
use deadlock_project::name_pictures::{NameLayout, NameMode, NamePictureRow};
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
/// A saved row made for another version of the game's picture.
pub const SAVED_FOR_ANOTHER: &str = "The game's name picture changed after your picture was chosen (a game update). Click Reload assets in Extras, then Keep my replacement on the Select screen page, or choose your picture again.";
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

/// A number in path data, points and moved coordinates: rounded to 6
/// decimals, without trailing zeros or an exponent.
fn coordinate(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6;
    let text = format!("{rounded:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".into() } else { text.into() }
}
/// Numbers and arc flags of path data and points, with whitespace and commas between them.
struct Scan<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl Scan<'_> {
    fn skip(&mut self) {
        while self.at < self.bytes.len() && (self.bytes[self.at].is_ascii_whitespace() || self.bytes[self.at] == b',') {
            self.at += 1;
        }
    }
    fn done(&self) -> bool {
        self.at >= self.bytes.len()
    }
    fn digits(&mut self) -> usize {
        let start = self.at;
        while self.at < self.bytes.len() && self.bytes[self.at].is_ascii_digit() {
            self.at += 1;
        }
        self.at - start
    }
    fn at_number(&self) -> bool {
        self.bytes.get(self.at).is_some_and(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+'))
    }
    /// A sign, digits with a fraction or a leading `.`, and an exponent.
    fn number(&mut self) -> Option<f64> {
        self.skip();
        let start = self.at;
        if matches!(self.bytes.get(self.at), Some(b'-' | b'+')) {
            self.at += 1;
        }
        let mut count = self.digits();
        if self.bytes.get(self.at) == Some(&b'.') {
            self.at += 1;
            count += self.digits();
        }
        if count == 0 {
            return None;
        }
        if matches!(self.bytes.get(self.at), Some(b'e' | b'E')) {
            let back = self.at;
            self.at += 1;
            if matches!(self.bytes.get(self.at), Some(b'-' | b'+')) {
                self.at += 1;
            }
            if self.digits() == 0 {
                self.at = back;
            }
        }
        std::str::from_utf8(&self.bytes[start..self.at]).ok()?.parse::<f64>().ok().filter(|v| v.is_finite())
    }
    /// An arc flag: one `0` or `1`, which may be glued to what follows.
    fn flag(&mut self) -> Option<f64> {
        self.skip();
        let value = match self.bytes.get(self.at)? {
            b'0' => 0.,
            b'1' => 1.,
            _ => return None,
        };
        self.at += 1;
        Some(value)
    }
}
/// Path data as its segments, each with its command letter (implicit
/// repeats made explicit); `None` when it does not parse to the end.
fn path_segments(d: &str) -> Option<Vec<(u8, Vec<f64>)>> {
    let mut scan = Scan { bytes: d.as_bytes(), at: 0 };
    let mut out: Vec<(u8, Vec<f64>)> = vec![];
    loop {
        scan.skip();
        if scan.done() {
            return Some(out);
        }
        let letter = scan.bytes[scan.at];
        let count = match letter.to_ascii_uppercase() {
            b'M' | b'L' | b'T' => 2,
            b'H' | b'V' => 1,
            b'C' => 6,
            b'S' | b'Q' => 4,
            b'A' => 7,
            b'Z' => 0,
            _ => return None,
        };
        if out.is_empty() && letter.to_ascii_uppercase() != b'M' {
            return None;
        }
        scan.at += 1;
        if count == 0 {
            out.push((letter, vec![]));
            continue;
        }
        let mut command = letter;
        loop {
            let mut args = Vec::with_capacity(count);
            for k in 0..count {
                args.push(if command.to_ascii_uppercase() == b'A' && (k == 3 || k == 4) { scan.flag()? } else { scan.number()? });
            }
            out.push((command, args));
            command = match command {
                b'M' => b'L',
                b'm' => b'l',
                other => other,
            };
            scan.skip();
            if !scan.at_number() {
                break;
            }
        }
    }
}
/// Path data moved by `(dx, dy)`, emitted whole: absolute commands shift,
/// relative ones are kept, and a first `m` becomes an `M`.
fn moved_path(d: &str, dx: f64, dy: f64) -> Option<String> {
    let mut out = String::new();
    for (n, (letter, mut args)) in path_segments(d)?.into_iter().enumerate() {
        let letter = if n == 0 && letter == b'm' { b'M' } else { letter };
        match letter {
            b'H' => args[0] += dx,
            b'V' => args[0] += dy,
            b'A' => {
                args[5] += dx;
                args[6] += dy;
            }
            b'M' | b'L' | b'T' | b'C' | b'S' | b'Q' => {
                for (k, arg) in args.iter_mut().enumerate() {
                    *arg += if k % 2 == 0 { dx } else { dy };
                }
            }
            _ => {}
        }
        out.push(letter as char);
        out.push_str(&args.iter().map(|a| coordinate(*a)).collect::<Vec<_>>().join(" "));
    }
    Some(out)
}
/// A `points` list moved by `(dx, dy)`, as `x,y` pairs; `None` unless it is an even count of numbers.
fn moved_points(points: &str, dx: f64, dy: f64) -> Option<String> {
    let mut scan = Scan { bytes: points.as_bytes(), at: 0 };
    let mut numbers = vec![];
    loop {
        scan.skip();
        if scan.done() {
            break;
        }
        numbers.push(scan.number()?);
    }
    if numbers.len() % 2 != 0 {
        return None;
    }
    Some(numbers.chunks(2).map(|p| format!("{},{}", coordinate(p[0] + dx), coordinate(p[1] + dy))).collect::<Vec<_>>().join(" "))
}

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
/// The elements a plain document is made of: their coordinates can be moved one by one.
const PLAIN_ELEMENTS: &[&str] = &[
    "g", "defs", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "clipPath", "linearGradient",
    "radialGradient", "stop", "title", "desc", "metadata", "style",
];
const TRANSFORM_ATTRIBUTES: &[&str] = &["transform", "gradientTransform", "patternTransform"];

/// An element's own coordinate attributes `keys` moved by their shifts, as
/// edits (byte range of the document, text): a value is rewritten, a missing
/// one (0) is added after the one before it in `keys`, else after the
/// element's name. `None` when a value to move is not a plain number.
fn moved_coordinates(node: roxmltree::Node, text: &str, keys: &[(&str, f64)], edits: &mut Vec<(usize, usize, String)>) -> Option<()> {
    let start = node.range().start;
    let after_name = start + 1 + text[start + 1..].find(|c: char| c.is_whitespace() || c == '>' || c == '/')?;
    let mut previous: Option<usize> = None;
    for (key, shift) in keys {
        let moves = shift.abs() >= 1e-9;
        match node.attributes().find(|a| a.name() == *key && a.namespace().is_none()) {
            Some(attr) => {
                previous = Some(attr.range().end);
                if moves {
                    let value = attr.value().trim().parse::<f64>().ok().filter(|v| v.is_finite())?;
                    let range = attr.range_value();
                    edits.push((range.start, range.end, coordinate(value + shift)));
                }
            }
            None if moves => {
                let at = previous.unwrap_or(after_name);
                edits.push((at, at, format!(" {key}=\"{}\"", coordinate(*shift))));
            }
            None => {}
        }
    }
    Some(())
}
/// The edits that move every shape of a plain document by `(dx, dy)`, or
/// `None` when the document is not plain (an element or transform whose
/// coordinates cannot be moved one by one, or a coordinate that does not parse).
fn moved_shapes(doc: &roxmltree::Document, text: &str, dx: f64, dy: f64) -> Option<Vec<(usize, usize, String)>> {
    let root = doc.root_element();
    let transformed = |node: roxmltree::Node| {
        node.attributes().any(|a| TRANSFORM_ATTRIBUTES.contains(&a.name()) || (a.name() == "style" && a.value().to_ascii_lowercase().contains("transform")))
    };
    if transformed(root) {
        return None;
    }
    let mut edits = vec![];
    for node in root.descendants().skip(1) {
        if !node.is_element() || node.tag_name().namespace().is_some_and(|ns| ns != SVG_NAMESPACE) {
            continue;
        }
        let name = node.tag_name().name();
        if !PLAIN_ELEMENTS.contains(&name) || transformed(node) {
            return None;
        }
        let attr = |key: &str| node.attributes().find(|a| a.name() == key && a.namespace().is_none());
        let is = |key: &str, value: &str| attr(key).is_some_and(|a| a.value().trim() == value);
        match name {
            "clipPath" if is("clipPathUnits", "objectBoundingBox") => return None,
            "linearGradient" | "radialGradient" if is("gradientUnits", "userSpaceOnUse") => return None,
            "style" if node.descendants().any(|t| t.is_text() && t.text().is_some_and(|s| s.to_ascii_lowercase().contains("transform"))) => return None,
            "path" => {
                if let Some(d) = attr("d") {
                    let range = d.range_value();
                    edits.push((range.start, range.end, moved_path(d.value(), dx, dy)?));
                }
            }
            "polyline" | "polygon" => {
                if let Some(points) = attr("points") {
                    let range = points.range_value();
                    edits.push((range.start, range.end, moved_points(points.value(), dx, dy)?));
                }
            }
            "rect" => moved_coordinates(node, text, &[("x", dx), ("y", dy)], &mut edits)?,
            "circle" | "ellipse" => moved_coordinates(node, text, &[("cx", dx), ("cy", dy)], &mut edits)?,
            "line" => moved_coordinates(node, text, &[("x1", dx), ("y1", dy), ("x2", dx), ("y2", dy)], &mut edits)?,
            _ => {}
        }
    }
    Some(edits)
}

/// The elements whose drawn extent the crop computes (besides the outer `svg`).
const MEASURED_ELEMENTS: &[&str] = &[
    "g", "defs", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "clipPath", "linearGradient",
    "radialGradient", "stop", "title", "desc", "metadata",
];
/// Elements that hold no drawn shape: their content does not widen the drawn box.
const NOT_DRAWN: &[&str] = &["defs", "clipPath", "linearGradient", "radialGradient", "stop", "title", "desc", "metadata"];
/// The smallest reach of a stroke beyond its shape, in half stroke widths: a square cap's (√2, rounded up).
const SQUARE_CAP_REACH: f64 = 1.42;

/// Attributes whose effect on what is drawn the crop does not compute.
fn unmeasured_attribute(name: &str) -> bool {
    matches!(name, "class" | "style" | "filter" | "mask" | "vector-effect") || TRANSFORM_ATTRIBUTES.contains(&name) || name.starts_with("marker")
}

/// The stroke a shape inherits: whether it is drawn, its width and its miter limit.
#[derive(Debug, Clone, Copy)]
struct Stroke {
    on: bool,
    width: f64,
    miter: f64,
}
impl Stroke {
    /// The stroke of `node` from the one it inherits; `None` when a value cannot be read with certainty.
    fn of(node: roxmltree::Node, inherited: Stroke) -> Option<Stroke> {
        let mut stroke = inherited;
        let own = |key: &str| node.attributes().find(|a| a.name() == key && a.namespace().is_none()).map(|a| a.value().trim()).filter(|v| *v != "inherit");
        if let Some(paint) = own("stroke") {
            stroke.on = paint != "none";
        }
        if let Some(width) = own("stroke-width") {
            stroke.width = number(width).filter(|w| *w >= 0.)?;
        }
        if let Some(miter) = own("stroke-miterlimit") {
            stroke.miter = miter.parse::<f64>().ok().filter(|m| m.is_finite() && *m >= 1.)?;
        }
        if own("stroke-linejoin").is_some_and(|j| !matches!(j, "miter" | "round" | "bevel")) || own("stroke-linecap").is_some_and(|c| !matches!(c, "butt" | "round" | "square")) {
            return None;
        }
        Some(stroke)
    }
    /// How far the stroke can reach beyond the shape's own outline: half its
    /// width times the miter limit, never less than a square cap's reach.
    fn reach(self) -> f64 {
        if self.on { self.width / 2. * self.miter.max(SQUARE_CAP_REACH) } else { 0. }
    }
}

/// The points whose box holds every point a path draws (before its stroke):
/// the ends and control points of every segment, the reflected control
/// points of S and T, and for an arc a box around its start that the ellipse
/// it lies on (its radii scaled up when too small for its ends) cannot leave.
fn path_points(d: &str) -> Option<Vec<[f64; 2]>> {
    let mut out = vec![];
    let (mut cur, mut start) = ([0., 0.], [0., 0.]);
    let (mut last_cubic, mut last_quadratic): (Option<[f64; 2]>, Option<[f64; 2]>) = (None, None);
    let reflected = |control: Option<[f64; 2]>, cur: [f64; 2]| control.map_or(cur, |c| [2. * cur[0] - c[0], 2. * cur[1] - c[1]]);
    for (letter, a) in path_segments(d)? {
        let base = if letter.is_ascii_lowercase() { cur } else { [0., 0.] };
        let at = |i: usize| [base[0] + a[i], base[1] + a[i + 1]];
        let (mut cubic, mut quadratic) = (None, None);
        let end = match letter.to_ascii_uppercase() {
            b'M' => {
                start = at(0);
                at(0)
            }
            b'L' => at(0),
            b'H' => [base[0] + a[0], cur[1]],
            b'V' => [cur[0], base[1] + a[0]],
            b'C' => {
                out.extend([at(0), at(2)]);
                cubic = Some(at(2));
                at(4)
            }
            b'S' => {
                out.extend([reflected(last_cubic, cur), at(0)]);
                cubic = Some(at(0));
                at(2)
            }
            b'Q' => {
                out.push(at(0));
                quadratic = Some(at(0));
                at(2)
            }
            b'T' => {
                let control = reflected(last_quadratic, cur);
                out.push(control);
                quadratic = Some(control);
                at(0)
            }
            b'A' => {
                let end = at(5);
                let (rx, ry) = (a[0].abs(), a[1].abs());
                if rx > 0. && ry > 0. {
                    let half = ((end[0] - cur[0]).powi(2) + (end[1] - cur[1]).powi(2)).sqrt() / 2.;
                    let radius = rx.max(ry) * (half / rx.min(ry)).max(1.);
                    out.extend([[cur[0] - 2. * radius, cur[1] - 2. * radius], [cur[0] + 2. * radius, cur[1] + 2. * radius]]);
                }
                end
            }
            _ => start,
        };
        // A segment runs from the current point to its end; a move only sets the current point.
        if letter.to_ascii_uppercase() != b'M' {
            out.push(cur);
        }
        out.push(end);
        cur = end;
        (last_cubic, last_quadratic) = (cubic, quadratic);
    }
    Some(out)
}

/// The box of what is drawn: lowest and highest x and y.
#[derive(Debug, Default)]
struct Drawn(Option<[f64; 4]>);
impl Drawn {
    fn add(&mut self, [x, y]: [f64; 2], pad: f64) {
        let [a, b, c, d] = self.0.unwrap_or([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY]);
        self.0 = Some([a.min(x - pad), b.min(y - pad), c.max(x + pad), d.max(y + pad)]);
    }
}
/// Adds the drawn children of `node` to `drawn`; `None` when a shape's extent cannot be read with certainty.
fn add_drawn(node: roxmltree::Node, inherited: Stroke, drawn: &mut Drawn) -> Option<()> {
    for child in node.children().filter(|c| c.is_element()) {
        let name = child.tag_name().name();
        if NOT_DRAWN.contains(&name) || child.attribute("display").is_some_and(|d| d.trim() == "none") {
            continue;
        }
        let stroke = Stroke::of(child, inherited)?;
        let pad = stroke.reach();
        let value = |key: &str| child.attributes().find(|a| a.name() == key && a.namespace().is_none()).map(|a| a.value());
        // A coordinate: 0 when missing, `None` when it is not a plain number.
        let at = |key: &str| value(key).map_or(Some(0.), number);
        let mut points: Vec<[f64; 2]> = vec![];
        match name {
            "g" => add_drawn(child, stroke, drawn)?,
            "path" => {
                if let Some(d) = value("d") {
                    points = path_points(d)?;
                }
            }
            "rect" => {
                let (x, y, w, h) = (at("x")?, at("y")?, at("width")?, at("height")?);
                if w > 0. && h > 0. {
                    points = vec![[x, y], [x + w, y + h]];
                }
            }
            "circle" => {
                let (x, y, r) = (at("cx")?, at("cy")?, at("r")?);
                if r > 0. {
                    points = vec![[x - r, y - r], [x + r, y + r]];
                }
            }
            "ellipse" => {
                let (x, y) = (at("cx")?, at("cy")?);
                let (rx, ry) = (number(value("rx")?)?, number(value("ry")?)?);
                if rx > 0. && ry > 0. {
                    points = vec![[x - rx, y - ry], [x + rx, y + ry]];
                }
            }
            "line" => points = vec![[at("x1")?, at("y1")?], [at("x2")?, at("y2")?]],
            "polyline" | "polygon" => {
                if let Some(list) = value("points") {
                    let mut scan = Scan { bytes: list.as_bytes(), at: 0 };
                    let mut numbers = vec![];
                    loop {
                        scan.skip();
                        if scan.done() {
                            break;
                        }
                        numbers.push(scan.number()?);
                    }
                    if numbers.len() % 2 != 0 {
                        return None;
                    }
                    points = numbers.chunks(2).map(|p| [p[0], p[1]]).collect();
                }
            }
            _ => return None,
        }
        for point in points {
            drawn.add(point, pad);
        }
    }
    Some(())
}

/// The page cropped to what is drawn, or `None` to keep the page as it is.
/// The box is one that can never cut a shape: paths by all their points and
/// control points (arcs by a bound they cannot pass), basic shapes by their
/// own box, each widened by the furthest its stroke can reach (inherited
/// strokes counted). There is no crop when the document holds anything whose
/// drawn extent this does not compute (a `style` element, a `class` or
/// `style` attribute, a filter, mask, marker, transform, `use`, text, pattern
/// or any other element), when a stroke or coordinate cannot be read with
/// certainty, when nothing with an area is drawn, when the box is the page
/// itself, or when the shapes' coordinates cannot be moved one by one. The
/// crop never makes the page larger: shapes outside the page stay cut by it.
fn cropped_page(doc: &roxmltree::Document, text: &str, page: ViewBox) -> Option<ViewBox> {
    let [left, top, width, height] = drawn_box(doc, page)?;
    let [x, y, w, h] = page;
    let same = |a: f64, b: f64| (a - b).abs() < 1e-6;
    if same(left, x) && same(top, y) && same(left + width, x + w) && same(top + height, y + h) {
        return None;
    }
    moved_shapes(doc, text, -left, -top)?;
    Some([left, top, width, height])
}
/// What is drawn, as a box inside the page (see `cropped_page`), or `None`
/// when it cannot be computed with certainty or nothing with an area is drawn.
fn drawn_box(doc: &roxmltree::Document, page: ViewBox) -> Option<ViewBox> {
    let root = doc.root_element();
    for node in root.descendants().filter(|n| n.is_element()) {
        if node.ancestors().skip(1).any(|a| matches!(a.tag_name().name(), "title" | "desc" | "metadata")) {
            continue;
        }
        let name = node.tag_name().name();
        if node.tag_name().namespace() != Some(SVG_NAMESPACE) || (node != root && !MEASURED_ELEMENTS.contains(&name)) {
            return None;
        }
        if node.attributes().any(|a| a.namespace().is_none() && unmeasured_attribute(a.name())) {
            return None;
        }
    }
    if root.attribute("display").is_some_and(|d| d.trim() == "none") {
        return None;
    }
    let mut drawn = Drawn::default();
    add_drawn(root, Stroke::of(root, Stroke { on: false, width: 1., miter: 4. })?, &mut drawn)?;
    let [min_x, min_y, max_x, max_y] = drawn.0?;
    let [x, y, w, h] = page;
    // Outward to the 4 decimals the page is written with, and inside the page.
    let low = |v: f64, edge: f64| ((v * 1e4).floor() / 1e4).max(edge);
    let high = |v: f64, edge: f64| ((v * 1e4).ceil() / 1e4).min(edge);
    let (left, top, right, bottom) = (low(min_x, x), low(min_y, y), high(max_x, x + w), high(max_y, y + h));
    let (width, height) = (right - left, bottom - top);
    if !(width > 1e-6 && height > 1e-6) {
        return None;
    }
    Some([left, top, width, height])
}

/// The user's picture on its own page, as the game draws it. The game fits a
/// name picture's page into the name's area, keeping the page's shape (only
/// the shape counts, not its numbers), so the page written is the picture's
/// own, cropped to what is drawn where that is safe (`cropped_page`, so that
/// empty margins do not make the picture smaller): its view box, with the
/// outer `svg` element's width and height set to
/// the view box's size, so that the page has the same shape whichever of the
/// two the game reads. The game draws a name picture's coordinates as they
/// are and ignores where the view box starts, so a view box that does not
/// start at `0 0` is written as `0 0 w h` and the picture's content is moved
/// by its offset instead: in a plain document (only groups, basic shapes,
/// paths, clip paths, gradients and descriptions, without transforms) each
/// coordinate is rewritten in place, everything else kept byte for byte; any
/// other document has the outer element's children wrapped in one translated
/// group, unchanged inside it. A view box that already starts at `0 0`
/// changes only the outer element. Anything before the `svg` element (an XML
/// declaration, a document type) is left out. A picture whose element already
/// has its view box's size and a view box at `0 0` is kept whole.
pub fn fit(svg: &Svg) -> Result<String> {
    let doc = parse(&svg.text).map_err(|_| fail(NOT_AN_SVG))?;
    // The page written: the picture's own, cropped to what is drawn where that is safe.
    let page: ViewBox = cropped_page(&doc, &svg.text, svg.view).unwrap_or(svg.view);
    on_page(svg, &doc, page)
}

/// An edit of the outer element's text: (start, end, text), relative to the element.
type Edit = (usize, usize, String);

/// The user's picture on `page` (a box in its own coordinates), as `fit` writes
/// it: the view box at `0 0`, the content moved by the page's offset.
fn on_page(svg: &Svg, doc: &roxmltree::Document, page: ViewBox) -> Result<String> {
    let root = doc.root_element();
    let [vx, vy, vw, vh] = page;
    let (width, height) = (vw, vh);
    let (dx, dy) = (-vx, -vy);
    let moved = dx.abs() >= 1e-9 || dy.abs() >= 1e-9;
    let view = if moved { format!("0 0 {} {}", shown(vw), shown(vh)) } else { format!("{} {} {} {}", shown(vx), shown(vy), shown(vw), shown(vh)) };
    let same = |name: &str, want: f64| root.attribute(name).and_then(number).is_some_and(|v| (v - want).abs() < 1e-9);
    let same_view = root.attribute("viewBox").and_then(view_box).is_some_and(|b| b.iter().zip([vx, vy, vw, vh]).all(|(a, b)| (a - b).abs() < 1e-9));
    let range = root.range();
    let element = &svg.text[range.clone()];
    if !moved && same("width", width) && same("height", height) && same_view && root.attribute("preserveAspectRatio").is_none() {
        return Ok(element.to_owned());
    }
    let mut edits = page_edits(root, element, width, height, view)?;
    if moved {
        match moved_shapes(doc, &svg.text, dx, dy) {
            Some(shapes) => edits.extend(shapes.into_iter().map(|(start, end, text)| (start - range.start, end - range.start, text))),
            None => edits.extend(wrapped(element, &format!("translate({} {})", coordinate(dx), coordinate(dy)))?),
        }
    }
    Ok(edited(element, edits))
}
/// The start tag's edits that give the outer element `root` (its text
/// `element`) the size `width × height` and the view box `view`.
fn page_edits(root: roxmltree::Node, element: &str, width: f64, height: f64, view: String) -> Result<Vec<Edit>> {
    let start = root.range().start;
    let mut edits: Vec<Edit> = vec![];
    let after_name = 1 + element[1..].find(|c: char| c.is_whitespace() || c == '>' || c == '/').ok_or_else(|| fail(NOT_AN_SVG))?;
    for (name, value) in [("width", shown(width)), ("height", shown(height)), ("viewBox", view), ("preserveAspectRatio", "xMidYMid meet".into())] {
        match root.attributes().find(|a| a.name() == name && a.namespace().is_none()) {
            Some(attr) => {
                let value_range = attr.range_value();
                edits.push((value_range.start - start, value_range.end - start, value));
            }
            None if name != "preserveAspectRatio" => edits.push((after_name, after_name, format!(" {name}=\"{value}\""))),
            None => {}
        }
    }
    Ok(edits)
}
/// The edits that wrap the outer element's children in one group with
/// `transform`; none for a self-closing element (no content to move).
fn wrapped(element: &str, transform: &str) -> Result<Vec<Edit>> {
    // The end of the start tag, outside quoted values.
    let mut quote = None;
    let tag_end = element.char_indices().skip(1).find_map(|(i, c)| match (quote, c) {
        (None, '"' | '\'') => {
            quote = Some(c);
            None
        }
        (Some(q), _) if q == c => {
            quote = None;
            None
        }
        (None, '>') => Some(i),
        _ => None,
    });
    let tag_end = tag_end.ok_or_else(|| fail(NOT_AN_SVG))?;
    if element[..tag_end].ends_with('/') {
        return Ok(vec![]);
    }
    let end_tag = element.rfind("</").ok_or_else(|| fail(NOT_AN_SVG))?;
    Ok(vec![(tag_end + 1, tag_end + 1, format!("<g transform=\"{transform}\">")), (end_tag, end_tag, "</g>".into())])
}
/// `element` with `edits` made.
fn edited(element: &str, edits: Vec<Edit>) -> String {
    // From the end, so earlier positions stay valid; insertions at one place keep their order.
    let mut edits: Vec<(usize, Edit)> = edits.into_iter().enumerate().collect();
    edits.sort_by(|(i, a), (j, b)| b.0.cmp(&a.0).then(j.cmp(i)));
    let mut out = element.to_owned();
    for (_, (start, end, text)) in edits {
        out.replace_range(start..end, &text);
    }
    out
}

/// The game's stylesheet of the name picture (`#LogoImage`: the area's height, per hero).
pub const LOGO_STYLE: &str = "panorama/styles/citadel_hero_logo.vcss_c";
/// The select screen's stylesheet (`#HeroLogo`: the area's width limit).
pub const ROSTER_STYLE: &str = "panorama/styles/popups/citadel_popup_roster_select.vcss_c";
/// The name area used when the game's stylesheets cannot be read.
pub const GAME_AREA: (f64, f64) = (500., 160.);

/// The hero's name area on the select screen, in the game's layout units:
/// the box the game fits the name picture's page into. `read` is false when
/// the game's stylesheets could not be read and `GAME_AREA` is used.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct NameArea {
    pub width: f64,
    pub height: f64,
    pub read: bool,
}
impl Default for NameArea {
    fn default() -> Self {
        Self { width: GAME_AREA.0, height: GAME_AREA.1, read: false }
    }
}
impl NameArea {
    /// This area with the project's own height and width (`customization.name_area`),
    /// each where it is set.
    pub fn with_own(self, own: Option<&deadlock_project::name_area::NameArea>) -> Self {
        let Some(own) = own else { return self };
        Self { width: own.width.map_or(self.width, f64::from), height: own.height.map_or(self.height, f64::from), read: self.read }
    }
}

/// The name area of the hero whose definition is `hero` (`hero_<code>`), from
/// the compiled stylesheets `logo` (`LOGO_STYLE`) and `roster` (`ROSTER_STYLE`).
/// The area is the base rule `#LogoImage` (its height and width limit), the
/// hero's own rule `.hero_<code> :not(.DisablePerHeroAdjustments) #LogoImage`
/// (the select screen's; other screens' rules are not read) and the select
/// screen's limit `#HeroInfo .HeroNameContainer #HeroLogo` (its `max-width`).
/// Without either stylesheet, the base height or the select screen's limit,
/// `GAME_AREA` (not read).
pub fn area_from(logo: Option<&[u8]>, roster: Option<&[u8]>, hero: &str) -> NameArea {
    let (Some(logo), Some(roster)) = (logo.and_then(style_rules), roster.and_then(style_rules)) else {
        return NameArea::default();
    };
    let own = format!(".{hero} :not(.DisablePerHeroAdjustments) #LogoImage");
    let (Some(base_height), Some(limit)) = (property(&logo, "#LogoImage", "height"), property(&roster, "#HeroInfo .HeroNameContainer #HeroLogo", "max-width")) else {
        return NameArea::default();
    };
    let height = property(&logo, &own, "height").unwrap_or(base_height);
    let width = property(&logo, &own, "max-width").or_else(|| property(&logo, "#LogoImage", "max-width")).map_or(limit, |w| w.min(limit));
    NameArea { width, height, read: true }
}
/// A compiled stylesheet's rules: (selector, [(property, value)]), from its
/// DATA block's text; `None` when it is not laid out as a compiled resource.
fn style_rules(raw: &[u8]) -> Option<Vec<(String, Vec<(String, String)>)>> {
    let layout = container::layout(raw).ok()?;
    let data = container::payload(raw, container::unique(&layout.blocks, "DATA").ok()?).ok()?;
    let text = String::from_utf8_lossy(data);
    let rules = text.split('}').filter_map(|rule| {
        let (selector, body) = rule.rsplit_once('{')?;
        let declarations = body.split(';').filter_map(|d| d.split_once(':').map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))).collect();
        Some((selector.trim().to_owned(), declarations))
    });
    Some(rules.collect())
}
/// The last value in pixels of `name` in the rules whose selector is exactly `selector`.
fn property(rules: &[(String, Vec<(String, String)>)], selector: &str, name: &str) -> Option<f64> {
    let values = rules.iter().filter(|(s, _)| s == selector).flat_map(|(_, d)| d.iter().filter(|(k, _)| k == name));
    let (_, value) = values.last()?;
    value.strip_suffix("px")?.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.)
}
/// The name area of the hero whose definition is `hero`, read from the game's archive.
pub fn hero_area(archive: &Vpk, hero: &str) -> NameArea {
    let style = |path: &str| archive.entries.get(path).and_then(|e| read(archive, &e.path).ok());
    let (logo, roster) = (style(LOGO_STYLE), style(ROSTER_STYLE));
    area_from(logo.as_deref(), roster.as_deref(), hero)
}
/// What the user's picture draws, as a box inside its page, or `None` when the
/// app cannot measure it (see `cropped_page`): such a picture can only be drawn as it is.
pub fn measured(svg: &Svg) -> Option<ViewBox> {
    drawn_box(&parse(&svg.text).ok()?, svg.view)
}
/// The user's picture written the way `layout` says, for the name area `area`.
/// The default way is `fit`, byte for byte.
///
/// The game draws the page whole in the area, keeping its shape, centred,
/// and cuts at the page's edge. Every way but the default and a full-size
/// As drawn writes a page of the area's shape (`0 0 w h`, the element's size
/// the same) with the user's content wrapped, unchanged, in ONE group:
/// - Fill: the page is the area's shape cut from the middle of what is
///   drawn, the content moved (`translate`);
/// - Stretch: the page keeps the drawing's height and takes the area's shape,
///   the content scaled across (`scale(sx 1)`), so the view box and the size
///   agree whichever the game reads;
/// - Fit or As drawn, smaller or placed: the page of the area's shape that the
///   page `fit` writes (Fit: cropped where `fit` crops, else the user's own) or
///   the user's page (As drawn) fits, the content scaled to `size` percent and
///   moved to `place` (`translate … scale(k)`), so that a size or a place
///   changes only the size and the place.
///
/// Fill and Stretch need what is drawn (`measured`): a picture the app cannot
/// measure is written as As drawn at full size in the middle, never refused.
pub fn written(svg: &Svg, layout: NameLayout, area: &NameArea) -> Result<String> {
    let layout = layout.normalized();
    if layout.is_default() {
        return fit(svg);
    }
    let doc = parse(&svg.text).map_err(|_| fail(NOT_AN_SVG))?;
    let root = doc.root_element();
    let element = &svg.text[root.range()];
    let drawn = drawn_box(&doc, svg.view);
    let (aw, ah) = (area.width, area.height);
    let grouped = |pw: f64, ph: f64, transform: String| -> Result<String> {
        let mut edits = page_edits(root, element, pw, ph, format!("0 0 {} {}", shown(pw), shown(ph)))?;
        if !transform.is_empty() {
            edits.extend(wrapped(element, &transform)?);
        }
        Ok(edited(element, edits))
    };
    match layout.mode {
        NameMode::Fill | NameMode::Stretch if drawn.is_none() => on_page(svg, &doc, svg.view),
        NameMode::Fill => {
            let [x, y, w, h] = drawn.unwrap_or(svg.view);
            let s = (aw / w).max(ah / h);
            let (pw, ph) = (aw / s, ah / s);
            grouped(pw, ph, transform(-(x + (w - pw) / 2.), -(y + (h - ph) / 2.), (1., 1.)))
        }
        NameMode::Stretch => {
            let [x, y, w, h] = drawn.unwrap_or(svg.view);
            let (pw, ph) = (h * aw / ah, h);
            let sx = pw / w;
            grouped(pw, ph, transform(-x * sx, -y, (sx, 1.)))
        }
        NameMode::AsDrawn if !layout.placed() => on_page(svg, &doc, svg.view),
        NameMode::Fit | NameMode::AsDrawn => {
            let [x, y, w, h] = if layout.mode == NameMode::Fit { cropped_page(&doc, &svg.text, svg.view).unwrap_or(svg.view) } else { svg.view };
            let s = (aw / w).min(ah / h);
            let (pw, ph) = (aw / s, ah / s);
            let k = f64::from(layout.size) / 100.;
            let (along_x, along_y) = layout.place.along();
            let (ox, oy) = (along_x * (pw - k * w), along_y * (ph - k * h));
            grouped(pw, ph, transform(ox - k * x, oy - k * y, (k, k)))
        }
    }
}
/// A group's transform: a move, then a scale; each left out when it changes nothing.
fn transform(dx: f64, dy: f64, (sx, sy): (f64, f64)) -> String {
    let mut parts = vec![];
    if dx.abs() >= 1e-9 || dy.abs() >= 1e-9 {
        parts.push(format!("translate({} {})", coordinate(dx), coordinate(dy)));
    }
    if (sx - sy).abs() < 1e-12 && (sx - 1.).abs() >= 1e-9 {
        parts.push(format!("scale({})", coordinate(sx)));
    } else if (sx - sy).abs() >= 1e-12 {
        parts.push(format!("scale({} {})", coordinate(sx), coordinate(sy)));
    }
    parts.join(" ")
}
/// `replaced` the way `layout` says, for the name area `area`.
pub fn replaced_with(original: &[u8], svg: &Svg, layout: NameLayout, area: &NameArea) -> Result<Vec<u8>> {
    write(original, &written(svg, layout, area)?)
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
/// The user's SVG file, read and checked (`check_svg`), with its SHA-256. A file that cannot be
/// opened is named (troubleshooting.rs matches the words).
pub fn read_svg(path: &Path) -> Result<(Svg, String)> {
    let unusable = |cause: String| fail(format!("Your name picture {} could not be used: {cause}", deadlock_core::safety::plain_path(path).display()));
    let size = std::fs::metadata(path).map_err(|e| unusable(e.to_string()))?.len();
    if size > MAX_SVG_BYTES {
        return Err(fail(TOO_LARGE));
    }
    let raw = crate::read_file(path).map_err(|e| match e {
        deadlock_core::CoreError::Integrity(cause) => unusable(cause),
        other => other,
    })?;
    Ok((check_svg(&raw)?, sha(&raw)))
}
/// The game's name picture `target` replaced by the user's picture on its
/// own page (`fit`): the bytes to write.
pub fn replaced(original: &[u8], svg: &Svg) -> Result<Vec<u8>> {
    write(original, &fit(svg)?)
}

/// Writes the replaced name picture and its twin for other languages into
/// `game` (the build's output folder) from the game's files and the user's
/// SVG. Refused while the switch is off, for a row that does not name the
/// hero's English name picture, and when the game's picture changed since
/// the row was made.
pub fn stage(archive: &Vpk, model: &str, rows: &[NamePictureRow], game: &Path, cancel: &CancellationToken) -> Result<NameReceipt> {
    stage_for(archive, model, rows, None, game, cancel)
}
/// `stage` for the project's own name area (`own`, when the app applies it):
/// the chosen way is written for its height and width.
pub fn stage_for(archive: &Vpk, model: &str, rows: &[NamePictureRow], own: Option<&deadlock_project::name_area::NameArea>, game: &Path, cancel: &CancellationToken) -> Result<NameReceipt> {
    stage_in(archive, model, rows, own, game, cancel, switches())
}
/// `stage` with the switches given.
pub fn stage_with(archive: &Vpk, model: &str, rows: &[NamePictureRow], game: &Path, cancel: &CancellationToken, switches: Switches) -> Result<NameReceipt> {
    stage_in(archive, model, rows, None, game, cancel, switches)
}
fn stage_in(archive: &Vpk, model: &str, rows: &[NamePictureRow], own: Option<&deadlock_project::name_area::NameArea>, game: &Path, cancel: &CancellationToken, switches: Switches) -> Result<NameReceipt> {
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
        // The hero's name area, read from the game's files when the way needs it.
        let way = row.way();
        let area = if way.is_default() { NameArea::default() } else { hero_area(archive, &names.hero).with_own(own) };
        for target in std::iter::once(&names.english).chain(names.localized.as_ref()) {
            cancel.check()?;
            let entry = archive.entries.get(target).ok_or_else(|| fail(NO_NAME))?;
            let original = read(archive, &entry.path)?;
            if target == &names.english && row.original_sha256.as_ref().is_some_and(|h| *h != sha(&original)) {
                return Err(fail(SAVED_FOR_ANOTHER));
            }
            let written = replaced_with(&original, &svg, way, &area)?;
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
