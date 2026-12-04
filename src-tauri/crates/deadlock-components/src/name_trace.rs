//! A PNG name picture traced into plain vector shapes, so that it can take the
//! SVG name picture's path (`name_pictures`) unchanged.
//!
//! The lettering is found as a mask: by opacity when at least
//! `TRANSPARENT_SHARE` of the pixels are less than half opaque (half opaque or
//! more is lettering; the colour hidden under transparent pixels is never
//! read), else by brightness over the opaque pixels (the side of the
//! brightness cut that the picture's border is not on; transparent pixels are
//! background). The mask is traced
//! in black and white (`vtracer`), every shape is painted with the lettering's
//! own average colour, and the result is written as one plain document: the
//! outer `svg` with the PNG's page as `viewBox="0 0 w h"`, then only groups and
//! filled paths with absolute page coordinates and no transform, so the name
//! picture's measuring (`name_pictures::measured`) reads it. A picture larger
//! than `MAX_TRACE_SIDE` on its longer side is made smaller first.
use crate::{CancellationToken, CoreError, Result, fail, icons, name_pictures};
use image::{RgbaImage, imageops::FilterType};
use vtracer::{
    ColorImage, Config, PointF64, Preset,
    ir::{Paint, PathCmd},
};

pub const NOTHING_TO_TRACE: &str = "The PNG has no lettering the app can trace: it is fully transparent or one flat colour. Draw the lettering on a transparent background, or in a colour that stands out from a plain background.";
pub const NOT_TRACED: &str = "The PNG could not be traced into vector shapes.";
pub const TRACED_TOO_LARGE: &str = "The PNG traces into more shapes than a name picture can hold (over 2 MB): use plain lettering without texture, noise or photo detail.";
pub const PNG_TOO_LARGE: &str = "The PNG is larger than the app can trace (over 64 megapixels or 512 MiB). Save it smaller: about 4096 pixels on its longer side is plenty for a name picture.";
/// The start of the message for a PNG that cannot be decoded; the decoder's own words follow it.
pub const NOT_READ: &str = "The PNG could not be read as a picture";
/// The longest side a PNG is traced at; a larger one is made smaller first.
pub const MAX_TRACE_SIDE: u32 = 4096;
/// A picture is traced by its transparency when at least this share of its
/// pixels is less than half opaque; with fewer (a card with rounded corners),
/// by brightness, the transparent pixels counting as background.
pub const TRANSPARENT_SHARE: f64 = 0.10;
/// Specks of lettering smaller than this many pixels across are left out.
const SPECKLE: usize = 4;

/// A traced PNG: the SVG text, the size it was traced at, and the PNG's own
/// size when it was made smaller first.
#[derive(Debug, Clone)]
pub struct Traced {
    pub svg: String,
    pub size: (u32, u32),
    pub shrunk_from: Option<(u32, u32)>,
}
impl Traced {
    /// The file name the traced picture is kept under: the PNG's name (ASCII
    /// letters, digits, `-` and `_`, at most 40) and the first 12 digits of the
    /// SVG's SHA-256, so the same trace always gives the same file.
    pub fn file_name(&self, png_stem: &str) -> String {
        let stem: String = png_stem.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).take(40).collect();
        let stem = if stem.is_empty() { "name-picture".to_owned() } else { stem };
        format!("{stem}-{}.svg", &crate::sha(self.svg.as_bytes())[..12])
    }
}

/// The lettering's pixels, and their average colour (weighted by opacity).
fn lettering(image: &RgbaImage) -> Option<(Vec<bool>, [u8; 3])> {
    let pixels = || image.as_raw().chunks_exact(4);
    let opaque = |p: &[u8]| p[3] >= 128;
    let transparent = pixels().filter(|p| !opaque(p)).count();
    let mask: Vec<bool> = if transparent as f64 >= TRANSPARENT_SHARE * (image.width() as f64 * image.height() as f64) {
        pixels().map(opaque).collect()
    } else {
        // By brightness, over the opaque pixels; the transparent ones are background.
        let light = |p: &[u8]| (u32::from(p[0]) * 299 + u32::from(p[1]) * 587 + u32::from(p[2]) * 114) / 1000;
        let cut = brightness_cut(pixels().filter(|p| opaque(p)).map(light))?;
        let (w, h) = (image.width() as usize, image.height() as usize);
        let (mut bright, mut total) = (0usize, 0usize);
        for (i, p) in pixels().enumerate() {
            let (x, y) = (i % w, i / w);
            if (x == 0 || y == 0 || x + 1 == w || y + 1 == h) && opaque(p) {
                total += 1;
                bright += usize::from(light(p) > cut);
            }
        }
        // The lettering is the side the border is not on.
        let lettering_bright = bright * 2 < total;
        pixels().map(|p| opaque(p) && (light(p) > cut) == lettering_bright).collect()
    };
    let (mut sum, mut weight) = ([0u64; 3], 0u64);
    for (p, _) in pixels().zip(&mask).filter(|(_, m)| **m) {
        let a = u64::from(p[3]);
        for k in 0..3 {
            sum[k] += u64::from(p[k]) * a;
        }
        weight += a;
    }
    if weight == 0 {
        return None;
    }
    Some((mask, sum.map(|s| ((s + weight / 2) / weight) as u8)))
}
/// The brightness that best splits the picture in two (Otsu's method), or
/// `None` for a picture of one brightness.
fn brightness_cut(values: impl Iterator<Item = u32>) -> Option<u32> {
    let mut histogram = [0u64; 256];
    for v in values {
        histogram[v.min(255) as usize] += 1;
    }
    let total: u64 = histogram.iter().sum();
    let sum: f64 = histogram.iter().enumerate().map(|(i, n)| i as f64 * *n as f64).sum();
    let (mut below, mut below_sum, mut best, mut cut) = (0u64, 0f64, 0f64, None);
    for (i, n) in histogram.iter().enumerate().take(255) {
        below += n;
        below_sum += i as f64 * *n as f64;
        let above = total - below;
        if below == 0 || above == 0 {
            continue;
        }
        let (m0, m1) = (below_sum / below as f64, (sum - below_sum) / above as f64);
        let between = below as f64 * above as f64 * (m0 - m1).powi(2);
        if between > best {
            best = between;
            cut = Some(i as u32);
        }
    }
    cut
}

/// Where a cubic's coordinate (`p0`..`p3`) turns: the `t` in (0, 1) where its derivative is 0.
fn turns(p0: f64, p1: f64, p2: f64, p3: f64) -> Vec<f64> {
    // The derivative is 3 (a t² + b t + c).
    let (a, b, c) = (-p0 + 3. * p1 - 3. * p2 + p3, 2. * (p0 - 2. * p1 + p2), p1 - p0);
    let roots = if a.abs() < 1e-12 {
        if b.abs() < 1e-12 { vec![] } else { vec![-c / b] }
    } else {
        let d = b * b - 4. * a * c;
        if d < 0. { vec![] } else { vec![(-b + d.sqrt()) / (2. * a), (-b - d.sqrt()) / (2. * a)] }
    };
    roots.into_iter().filter(|t| *t > 1e-6 && *t < 1. - 1e-6).collect()
}
/// Each cubic split where it turns in x or y, so that its control points lie
/// within the box of its ends: the name picture's measuring counts control
/// points, and a curve's own overshoot would widen its box.
fn split_at_turns(commands: &[PathCmd]) -> Vec<PathCmd> {
    let mut out = Vec::with_capacity(commands.len());
    let mut current = PointF64 { x: 0., y: 0. };
    let mut start = current;
    let lerp = |a: PointF64, b: PointF64, t: f64| PointF64 { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
    for command in commands {
        match *command {
            PathCmd::MoveTo(p) => {
                current = p;
                start = p;
                out.push(*command);
            }
            PathCmd::LineTo(p) => {
                current = p;
                out.push(*command);
            }
            PathCmd::Close => {
                current = start;
                out.push(*command);
            }
            PathCmd::CubicTo(c1, c2, end) => {
                let mut at: Vec<f64> = turns(current.x, c1.x, c2.x, end.x).into_iter().chain(turns(current.y, c1.y, c2.y, end.y)).collect();
                at.sort_by(f64::total_cmp);
                at.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
                let (mut p0, mut p1, mut p2, p3) = (current, c1, c2, end);
                let mut done = 0.;
                for t in at {
                    // The remaining piece covers (done, 1): split it at t, in its own terms.
                    let u = (t - done) / (1. - done);
                    let (a, b, c) = (lerp(p0, p1, u), lerp(p1, p2, u), lerp(p2, p3, u));
                    let (d, e) = (lerp(a, b, u), lerp(b, c, u));
                    let f = lerp(d, e, u);
                    out.push(PathCmd::CubicTo(a, d, f));
                    (p0, p1, p2) = (f, e, c);
                    done = t;
                }
                out.push(PathCmd::CubicTo(p1, p2, p3));
                current = end;
            }
        }
    }
    out
}

/// Traces a PNG into an SVG of plain filled paths on the PNG's page (see the
/// module). A PNG of up to 64 megapixels and 512 MiB (the build's own image
/// limits) is taken: one larger on its longer side than `MAX_TRACE_SIDE` is
/// averaged down while it is decoded and then made exactly that size, so the
/// full-size picture is held only once, during decoding.
pub fn trace_png(raw: &[u8], cancel: &CancellationToken) -> Result<Traced> {
    cancel.check()?;
    if raw.len() as u64 > icons::MAX_PREVIEW_BYTES {
        return Err(fail(PNG_TOO_LARGE));
    }
    let not_read = |e: CoreError| if matches!(e, CoreError::Cancelled) { e } else { fail(format!("{NOT_READ}: {}", e.to_string().trim_start_matches("Integrity check failed: "))) };
    let (width, height) = image::ImageReader::new(std::io::Cursor::new(raw))
        .with_guessed_format()
        .map_err(|e| not_read(fail(e)))?
        .into_dimensions()
        .map_err(|e| not_read(fail(e)))?;
    if u64::from(width) * u64::from(height) > icons::MAX_PREVIEW_PIXELS {
        return Err(fail(PNG_TOO_LARGE));
    }
    let image = icons::decode_reduced(raw, MAX_TRACE_SIDE, cancel).map_err(not_read)?;
    traced(image, (width, height), cancel)
}
/// Traces a decoded picture (see `trace_png`); nothing is checked for
/// cancelling before the tracer runs, which stops by itself when `cancel` is.
pub fn trace_image(image: RgbaImage, cancel: &CancellationToken) -> Result<Traced> {
    let size = image.dimensions();
    traced(image, size, cancel)
}
/// `image`, of a picture whose own size is `original`, traced.
fn traced(image: RgbaImage, original: (u32, u32), cancel: &CancellationToken) -> Result<Traced> {
    let (width, height) = image.dimensions();
    let longer = width.max(height);
    let image = if longer > MAX_TRACE_SIDE {
        let scale = f64::from(MAX_TRACE_SIDE) / f64::from(longer);
        let side = |v: u32| ((f64::from(v) * scale).round() as u32).max(1);
        let smaller = image::imageops::resize(&image, side(width), side(height), FilterType::Triangle);
        drop(image);
        smaller
    } else {
        image
    };
    let (w, h) = image.dimensions();
    let shrunk_from = (original != (w, h)).then_some(original);
    let (mask, colour) = lettering(&image).ok_or_else(|| fail(NOTHING_TO_TRACE))?;
    drop(image);
    let mut input = ColorImage::new_w_h(w as usize, h as usize);
    for (pixel, inside) in input.pixels.chunks_exact_mut(4).zip(&mask) {
        pixel.copy_from_slice(if *inside { &[0, 0, 0, 255] } else { &[255, 255, 255, 255] });
    }
    drop(mask);
    let config = Config { filter_speckle: SPECKLE, ..Config::from_preset(Preset::Bw) };
    let pipeline = config.build().map_err(|_| fail(NOT_TRACED))?;
    let stop = vtracer::CancelToken::new();
    let mut doc = pipeline
        .run_with_progress(&input, &stop, &mut |_| {
            if cancel.is_cancelled() {
                stop.cancel();
            }
        })
        .map_err(|e| if matches!(e, vtracer::Error::Cancelled) { CoreError::Cancelled } else { fail(NOT_TRACED) })?;
    drop(input);
    cancel.check()?;
    if doc.shapes.is_empty() {
        return Err(fail(NOTHING_TO_TRACE));
    }
    let paint = Paint::Solid(vtracer::Color::new(colour[0], colour[1], colour[2]));
    for shape in &mut doc.shapes {
        shape.paint = paint;
        for sub in &mut shape.path.subpaths {
            sub.commands = split_at_turns(&sub.commands);
        }
    }
    let written = pipeline.writer.write(&doc);
    // The writer's own declaration, comment and outer element give way to the page.
    let outer = format!("<svg version=\"1.1\" xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\">");
    let start = written.find(&outer).ok_or_else(|| fail(NOT_TRACED))?;
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">{}", &written[start + outer.len()..]);
    if svg.len() as u64 > name_pictures::MAX_SVG_BYTES {
        return Err(fail(TRACED_TOO_LARGE));
    }
    Ok(Traced { svg, size: (w, h), shrunk_from })
}
