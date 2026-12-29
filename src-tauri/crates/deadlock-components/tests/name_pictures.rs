//! The hero's name picture: the SVG check, the picture's own page at 0 0,
//! the writer that replaces only the SVG text, the build's staging and the
//! install check, and the switch that turns it on.
use deadlock_components::{CancellationToken, icons, name_pictures::{self as names, Switches}};
use deadlock_core::safety;
use deadlock_project::name_pictures::{NameLayout, NameMode, NamePictureRow, NamePlace};
use deadlock_vpk::{Vpk, write_vpk};
use std::path::{Path, PathBuf};

const MODEL: &str = "models/heroes_wip/sample/sample.vmdl";
const ENGLISH: &str = "panorama/images/heroes/hero_names/sample.vsvg_c";
const LOCALIZED: &str = "panorama/images/heroes/hero_names/sample_localized.vsvg_c";
const GAME_SVG: &str = "<svg width=\"400\" height=\"100\" viewBox=\"0 0 400 100\" fill=\"none\" xmlns=\"http://www.w3.org/2000/svg\">\n<path d=\"M0 0L400 100\" fill=\"white\"/>\n</svg>\n";
const OFF: Switches = Switches { name_pictures: false };

/// A compiled resource of the given blocks, laid out as the game's are.
fn resource(blocks: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0u8; 16];
    out[4..6].copy_from_slice(&12u16.to_le_bytes());
    out[6..8].copy_from_slice(&2u16.to_le_bytes());
    out[8..12].copy_from_slice(&8u32.to_le_bytes());
    out[12..16].copy_from_slice(&(blocks.len() as u32).to_le_bytes());
    out.resize(16 + 12 * blocks.len(), 0);
    for (i, (name, data)) in blocks.iter().enumerate() {
        out.resize((out.len() + 15) & !15, 0);
        let start = out.len();
        out.extend(data);
        let entry = 16 + 12 * i;
        out[entry..entry + 4].copy_from_slice(name.as_bytes());
        out[entry + 4..entry + 8].copy_from_slice(&((start - entry - 4) as u32).to_le_bytes());
        out[entry + 8..entry + 12].copy_from_slice(&(data.len() as u32).to_le_bytes());
    }
    let size = out.len() as u32;
    out[..4].copy_from_slice(&size.to_le_bytes());
    out
}
fn data(svg: &str) -> Vec<u8> {
    let mut data = crc32fast::hash(svg.as_bytes()).to_le_bytes().to_vec();
    data.extend(0u16.to_le_bytes());
    data.extend(svg.as_bytes());
    data
}
/// A name picture as the game stores it: what the compiler read, then the SVG text.
fn game_picture(svg: &str, red2: &[u8]) -> Vec<u8> {
    resource(&[("RED2", red2.to_vec()), ("DATA", data(svg))])
}

#[test]
fn the_app_s_switches_are_the_enabled_kinds() {
    assert_eq!(names::SWITCHES, Switches { name_pictures: true });
    assert_eq!(names::switches(), names::SWITCHES);
}

#[test]
fn the_writer_replaces_only_the_svg_text() {
    let original = game_picture(GAME_SVG, b"what the compiler read, kept as it is");
    // Given the game's own text, the writer gives the game's file back.
    assert_eq!(names::write(&original, names::game_svg(&original).unwrap()).unwrap(), original);
    let svg = "<svg width=\"400\" height=\"100\" viewBox=\"0 0 400 100\" xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"10\" height=\"10\" fill=\"#ff00aa\"/></svg>";
    let written = names::write(&original, svg).unwrap();
    assert_eq!(names::game_svg(&written).unwrap(), svg);
    names::check_written(&original, &written, svg.as_bytes()).unwrap();
    let layout = deadlock_vpk::resource_blocks(&written).unwrap();
    assert_eq!(layout.blocks.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["RED2", "DATA"]);
    assert_eq!(&written[layout.blocks[0].offset..][..layout.blocks[0].size], b"what the compiler read, kept as it is");
    // Anything else changed is refused.
    let mut other = written.clone();
    let red2 = layout.blocks[0].offset;
    other[red2] ^= 1;
    assert_eq!(names::check_written(&original, &other, svg.as_bytes()).unwrap_err().to_string(), format!("Integrity check failed: {}", names::NOT_CARRIED));
    assert!(names::check_written(&original, &written, b"<svg/>").is_err());
    // A file that is not laid out as the game's name pictures is not written.
    let table = resource(&[("DATA", { let mut d = data(GAME_SVG); d[4] = 1; d })]);
    assert!(names::write(&table, svg).unwrap_err().to_string().contains(names::GAME_LAYOUT));
    let crc = resource(&[("DATA", { let mut d = data(GAME_SVG); d[0] ^= 1; d })]);
    assert!(names::write(&crc, svg).unwrap_err().to_string().contains(names::GAME_LAYOUT));
    assert_eq!(names::game_size(&original).unwrap(), (400., 100.));
}

#[test]
fn a_name_picture_must_be_a_plain_svg() {
    let refused = |text: &str| names::check_svg(text.as_bytes()).unwrap_err().to_string();
    let svg = |inner: &str| format!("<svg viewBox=\"0 0 10 10\" xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\">{inner}</svg>");
    for text in ["", "not a picture", "<html><body/></html>", "<svg viewBox=\"0 0 10 10\"><path></svg>"] {
        assert!(refused(text).contains(names::NOT_AN_SVG), "{text:?}");
    }
    assert!(names::check_svg(&[0xff, 0xfe, 0x3c]).unwrap_err().to_string().contains(names::NOT_AN_SVG));
    for inner in [
        "<script>alert(1)</script>",
        "<path d=\"M0 0\" onclick=\"alert(1)\"/>",
        "<use href=\"https://example.com/a.svg#x\"/>",
        "<use xlink:href=\"other.svg#x\"/>",
        "<a href=\"https://example.com\"><path d=\"M0 0\"/></a>",
        "<style>@import url(https://example.com/a.css);</style>",
        "<path d=\"M0 0\" style=\"fill:url(https://example.com/a.svg#g)\"/>",
        "<animate attributeName=\"x\" to=\"10\" dur=\"1s\"/>",
        "<animateTransform attributeName=\"transform\" type=\"rotate\" to=\"90\" dur=\"1s\"/>",
        "<set attributeName=\"x\" to=\"1\"/>",
        "<foreignObject><div/></foreignObject>",
    ] {
        assert!(refused(&svg(inner)).contains(names::ACTIVE_CONTENT), "{inner}");
    }
    assert!(refused("<?xml-stylesheet href=\"https://example.com/a.css\"?><svg viewBox=\"0 0 1 1\" xmlns=\"http://www.w3.org/2000/svg\"/>").contains(names::ACTIVE_CONTENT));
    assert!(refused("<!DOCTYPE svg [<!ENTITY a \"aaaa\">]><svg viewBox=\"0 0 1 1\" xmlns=\"http://www.w3.org/2000/svg\">&a;</svg>").contains(names::ACTIVE_CONTENT));
    for root in ["<svg xmlns=\"http://www.w3.org/2000/svg\"/>", "<svg width=\"10mm\" height=\"5mm\" xmlns=\"http://www.w3.org/2000/svg\"/>", "<svg viewBox=\"0 0 0 10\" xmlns=\"http://www.w3.org/2000/svg\"/>"] {
        assert!(refused(root).contains(names::NO_SIZE), "{root}");
    }
    let large = svg(&format!("<!--{}-->", "a".repeat(names::MAX_SVG_BYTES as usize)));
    assert!(refused(&large).contains(names::TOO_LARGE));
    // A picture inside the file, embedded or linked, in any form: the game does not draw it.
    for inner in [
        "<image href=\"data:image/png;base64,iVBORw0KGgo=\" width=\"10\" height=\"10\"/>",
        "<image xlink:href=\"data:image/jpeg;base64,/9j/\" width=\"10\" height=\"10\"/>",
        "<IMAGE href=\"data:image/png;base64,iVBORw0KGgo=\"/>",
        "<image href=\"https://example.com/a.png\" width=\"10\" height=\"10\"/>",
        "<image href=\"file:///C:/a.png\" width=\"10\" height=\"10\"/>",
        "<image/>",
        "<filter id=\"f\"><feImage href=\"#g\"/></filter>",
        "<use href=\"data:image/png;base64,iVBORw0KGgo=\"/>",
        "<path d=\"M0 0\" style=\"fill:url(data:image/png;base64,iVBORw0KGgo=)\"/>",
    ] {
        assert!(refused(&svg(inner)).contains(names::EMBEDDED_PICTURE), "{inner}");
    }
    // Accepted: inner links, gradients by reference, a document type without
    // entities, a byte-order mark, sizes in pixels.
    for text in [
        svg("<defs><linearGradient id=\"g\"/></defs><path d=\"M0 0L10 10\" fill=\"url(#g)\"/><use href=\"#g\"/>"),
        format!("<?xml version=\"1.0\"?>\n<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\">\n{}", svg("<path d=\"M0 0\"/>")),
        format!("\u{feff}{}", svg("")),
        "<svg width=\"20px\" height=\"10\" xmlns=\"http://www.w3.org/2000/svg\"/>".to_owned(),
    ] {
        names::check_svg(text.as_bytes()).unwrap_or_else(|e| panic!("{text}: {e}"));
    }
    assert_eq!(names::check_svg(b"<svg width=\"20px\" height=\"10\" xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap().view, [0., 0., 20., 10.]);
}

#[test]
fn the_fit_puts_the_picture_on_a_page_that_starts_at_zero() {
    let fitted = |text: &str| names::fit(&names::check_svg(text.as_bytes()).unwrap()).unwrap();
    // Already its own page at 0 0: kept whole.
    let exact = "<svg width=\"400\" height=\"100\" viewBox=\"0 0 400 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0L400 100\"/></svg>";
    assert_eq!(fitted(exact), exact);
    // A page that starts away from zero: written at zero in its own shape, the
    // shapes moved by its offset; what comes before the svg element is left out.
    let square = "<?xml version=\"1.0\"?>\n<svg viewBox=\"10 20 50 50\" preserveAspectRatio=\"none\" class=\"a\" xmlns=\"http://www.w3.org/2000/svg\">\n<path d=\"M10 20L60 70\"/>\n</svg>\n";
    let out = fitted(square);
    assert_eq!(out, "<svg width=\"50\" height=\"50\" viewBox=\"0 0 50 50\" preserveAspectRatio=\"xMidYMid meet\" class=\"a\" xmlns=\"http://www.w3.org/2000/svg\">\n<path d=\"M0 0L50 50\"/>\n</svg>");
    // A size without a view box: the view box is added, nothing moves.
    let wide = "<svg width=\"300\" height=\"30\" xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"300\" height=\"30\"/></svg>";
    assert_eq!(fitted(wide), "<svg viewBox=\"0 0 300 30\" width=\"300\" height=\"30\" xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"300\" height=\"30\"/></svg>");
    // The result is a picture the check takes, of its own page.
    let again = names::check_svg(out.as_bytes()).unwrap();
    assert_eq!(again.view, [0., 0., 50., 50.]);
    // A view box that starts away from zero: the shapes move to it.
    let offset = "<svg viewBox=\"50 160 400 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M50 160L450 260\"/></svg>";
    let out = fitted(offset);
    assert!(out.contains("viewBox=\"0 0 400 100\""), "{out}");
    assert!(out.contains("d=\"M0 0L400 100\""), "{out}");
}

/// A page of 400 × 100 starting at (-10, -100): its shapes move by (10, 100).
fn on_offset_page(inner: &str) -> String {
    let text = format!("<svg viewBox=\"-10 -100 400 100\" xmlns=\"http://www.w3.org/2000/svg\">{inner}</svg>");
    names::fit(&names::check_svg(text.as_bytes()).unwrap()).unwrap()
}
/// `on_offset_page` with a shape along the whole page, so the page is kept whole.
fn on_framed_offset_page(inner: &str) -> String {
    on_offset_page(&format!("{inner}<rect x=\"-10\" y=\"-100\" width=\"400\" height=\"100\" fill=\"none\"/>"))
}

#[test]
fn the_fit_moves_path_data_and_shapes_of_a_plain_picture() {
    for (d, want) in [
        ("M0 0L10 10", "M10 100L20 110"),
        ("m5 5 10 0 0 10z", "M15 105l10 0l0 10z"),
        ("M1 2H5V7h3v-2", "M11 102H15V107h3v-2"),
        ("M0 0C1 2 3 4 5 6S7 8 9 10Q1 1 2 2T4 4", "M10 100C11 102 13 104 15 106S17 108 19 110Q11 101 12 102T14 104"),
        ("M0 0A5 5 0 0 1 10 10a1 1 0 00.5.5", "M10 100A5 5 0 0 1 20 110a1 1 0 0 0 0.5 0.5"),
        ("M.5.5-1-2 1e1 2E-1", "M10.5 100.5L9 98L20 100.2"),
    ] {
        let out = on_framed_offset_page(&format!("<path d=\"{d}\"/>"));
        assert!(out.contains(&format!("<path d=\"{want}\"/>")), "{d}: {out}");
        assert!(out.contains("viewBox=\"0 0 400 100\""), "{out}");
    }
    for (inner, want) in [
        ("<circle r=\"5\"/>", "<circle cx=\"10\" cy=\"100\" r=\"5\"/>"),
        ("<line x2=\"4\"/>", "<line x1=\"10\" y1=\"100\" x2=\"14\" y2=\"100\"/>"),
        ("<polygon points=\"0,0 4 0,4,4\"/>", "<polygon points=\"10,100 14,100 14,104\"/>"),
        ("<defs><clipPath id=\"c\"><rect width=\"4\" height=\"4\"/></clipPath></defs>", "<defs><clipPath id=\"c\"><rect x=\"10\" y=\"100\" width=\"4\" height=\"4\"/></clipPath></defs>"),
    ] {
        let out = on_framed_offset_page(inner);
        assert!(out.contains(want), "{inner}: {out}");
        assert!(!out.contains("<g transform"), "{out}");
    }
}

#[test]
fn the_fit_wraps_a_picture_that_is_not_plain_in_one_moved_group() {
    for inner in [
        "<g transform=\"rotate(10)\"><path d=\"M0 0L1 1\"/></g>",
        "<text x=\"1\" y=\"2\">A</text>",
        "<path d=\"M0 0L5\"/>",
        "<rect x=\"5%\" width=\"4\" height=\"4\"/>",
        "<path d=\"M0 0\" style=\"transform:scale(2)\"/>",
    ] {
        let out = on_offset_page(inner);
        assert!(out.contains(&format!("<g transform=\"translate(10 100)\">{inner}</g>")), "{inner}: {out}");
        assert!(out.contains("viewBox=\"0 0 400 100\""), "{out}");
    }
}

/// The user's SVG written into the game's 400 × 100 name picture: its SVG text,
/// after the written file is proven to be the game's with only that text replaced.
fn written_into_the_game_s(user: &str) -> String {
    let original = game_picture(GAME_SVG, b"what the compiler read");
    let written = names::replaced(&original, &names::check_svg(user.as_bytes()).unwrap()).unwrap();
    let text = names::game_svg(&written).unwrap().to_owned();
    names::check_written(&original, &written, text.as_bytes()).unwrap();
    text
}

#[test]
fn the_written_picture_keeps_its_own_page_whatever_the_game_s_shape() {
    // A logo in the middle of a large page that starts away from 0 0, with a
    // frame drawn along the page's edge: the page keeps its own shape and size
    // (not the game picture's), starts at 0 0, and the shapes move by its offset.
    let margins = "<svg viewBox=\"-500 -300 2000 1000\" xmlns=\"http://www.w3.org/2000/svg\"><rect x=\"-500\" y=\"-300\" width=\"2000\" height=\"1000\" fill=\"none\"/><rect x=\"300\" y=\"100\" width=\"400\" height=\"200\" fill=\"#00aa66\"/></svg>";
    let text = written_into_the_game_s(margins);
    assert_eq!(text, "<svg width=\"2000\" height=\"1000\" viewBox=\"0 0 2000 1000\" xmlns=\"http://www.w3.org/2000/svg\"><rect x=\"0\" y=\"0\" width=\"2000\" height=\"1000\" fill=\"none\"/><rect x=\"800\" y=\"400\" width=\"400\" height=\"200\" fill=\"#00aa66\"/></svg>");
    assert_eq!(names::check_svg(text.as_bytes()).unwrap().view, [0., 0., 2000., 1000.]);
    // A page already at 0 0 whose size is its view box's: kept byte for byte,
    // though the game's picture is of another shape.
    let square = "<svg width=\"300\" height=\"300\" viewBox=\"0 0 300 300\" xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"300\" height=\"300\" fill=\"none\"/><circle cx=\"150\" cy=\"150\" r=\"100\"/></svg>";
    assert_eq!(written_into_the_game_s(square), square);
    // The size is the view box's, so the page's shape is the same whichever the game reads.
    let sized = "<svg width=\"64\" height=\"64\" viewBox=\"0 0 200 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0L200 100\"/></svg>";
    assert_eq!(written_into_the_game_s(sized), "<svg width=\"200\" height=\"100\" viewBox=\"0 0 200 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0L200 100\"/></svg>");
    // A document that is not plain keeps its own page; its content moves in one group.
    let turned = "<svg viewBox=\"10 20 50 50\" xmlns=\"http://www.w3.org/2000/svg\"><g transform=\"rotate(5)\"><path d=\"M10 20L60 70\"/></g></svg>";
    assert_eq!(written_into_the_game_s(turned), "<svg width=\"50\" height=\"50\" viewBox=\"0 0 50 50\" xmlns=\"http://www.w3.org/2000/svg\"><g transform=\"translate(-10 -20)\"><g transform=\"rotate(5)\"><path d=\"M10 20L60 70\"/></g></g></svg>");
    // An empty drawing keeps its page.
    let empty = "<svg viewBox=\"0 0 30 10\" xmlns=\"http://www.w3.org/2000/svg\"/>";
    assert_eq!(written_into_the_game_s(empty), "<svg width=\"30\" height=\"10\" viewBox=\"0 0 30 10\" xmlns=\"http://www.w3.org/2000/svg\"/>");
}

/// The written page's size (its view box starts at 0 0).
fn page_of(text: &str) -> [f64; 2] {
    let view = names::check_svg(text.as_bytes()).unwrap().view;
    assert_eq!((view[0], view[1]), (0., 0.), "{text}");
    [view[2], view[3]]
}
fn close(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}
/// Every point of the written picture's paths (absolute `M L C Q Z` only),
/// polygons, rectangles and circles, widened by `pad`, lies inside its page.
fn all_inside(text: &str, pad: f64) {
    let [w, h] = page_of(text);
    let doc = roxmltree::Document::parse(text).unwrap();
    let number = |node: roxmltree::Node, key: &str| node.attribute(key).map_or(0., |v| v.parse::<f64>().unwrap());
    let mut points: Vec<[f64; 2]> = vec![];
    let drawn = |node: roxmltree::Node| !node.ancestors().any(|a| matches!(a.tag_name().name(), "defs" | "clipPath") || a.attribute("display") == Some("none"));
    for node in doc.descendants().filter(|n| n.is_element() && drawn(*n)) {
        let pairs = |s: &str| {
            let numbers: Vec<f64> = s.split(|c: char| c.is_ascii_alphabetic() || c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).map(|t| t.parse().unwrap()).collect();
            numbers.chunks(2).map(|p| [p[0], p[1]]).collect::<Vec<_>>()
        };
        match node.tag_name().name() {
            "path" => points.extend(pairs(node.attribute("d").unwrap())),
            "polygon" | "polyline" => points.extend(pairs(node.attribute("points").unwrap())),
            "rect" => {
                let (x, y) = (number(node, "x"), number(node, "y"));
                points.extend([[x, y], [x + number(node, "width"), y + number(node, "height")]]);
            }
            "circle" => {
                let (x, y, r) = (number(node, "cx"), number(node, "cy"), number(node, "r"));
                points.extend([[x - r, y - r], [x + r, y + r]]);
            }
            _ => {}
        }
    }
    assert!(!points.is_empty());
    for [x, y] in points {
        assert!(x - pad >= -1e-6 && y - pad >= -1e-6 && x + pad <= w + 1e-6 && y + pad <= h + 1e-6, "({x}, {y}) ± {pad} outside {w} × {h}: {text}");
    }
}

#[test]
fn a_picture_with_wide_margins_is_cropped_to_its_shapes() {
    // A logo in the middle of a large page that starts away from 0 0. Shapes
    // that are not drawn (definitions, clip paths, hidden groups) do not count.
    let user = "<svg viewBox=\"-500 -300 2000 1000\" xmlns=\"http://www.w3.org/2000/svg\">\
        <defs><rect x=\"-450\" y=\"-250\" width=\"10\" height=\"10\"/></defs>\
        <clipPath id=\"c\"><rect x=\"1400\" y=\"600\" width=\"10\" height=\"10\"/></clipPath>\
        <g display=\"none\"><rect x=\"-400\" y=\"600\" width=\"10\" height=\"10\"/></g>\
        <path d=\"M300 100L700 100L700 300L300 300Z\" fill=\"#00aa66\"/>\
        <g fill=\"#ff00aa\" clip-path=\"url(#c)\"><rect x=\"400\" y=\"150\" width=\"50\" height=\"20\"/><circle cx=\"500\" cy=\"250\" r=\"20\"/></g>\
        </svg>";
    let text = written_into_the_game_s(user);
    assert_eq!(page_of(&text), [400., 200.], "{text}");
    assert!(text.contains("<path d=\"M0 0L400 0L400 200L0 200Z\""), "{text}");
    all_inside(&text, 0.);
}

#[test]
fn a_stroke_widens_the_cropped_page() {
    let page = |inner: &str| written_into_the_game_s(&format!("<svg viewBox=\"0 0 1000 1000\" xmlns=\"http://www.w3.org/2000/svg\">{inner}</svg>"));
    // A stroke inherited from a group: half its width times the miter limit (4).
    let text = page("<g stroke=\"#000\" stroke-width=\"10\"><rect x=\"100\" y=\"100\" width=\"200\" height=\"100\" fill=\"none\"/></g>");
    assert!(close(page_of(&text), [240., 140.]), "{text}");
    all_inside(&text, 20.);
    // A miter limit below the square cap's reach: the cap's reach counts.
    let text = page("<g stroke=\"#000\" stroke-width=\"10\" stroke-miterlimit=\"1\"><rect x=\"100\" y=\"100\" width=\"200\" height=\"100\"/></g>");
    assert!(close(page_of(&text), [214.2, 114.2]), "{text}");
    // A stroke without a width is one wide.
    let text = page("<path d=\"M100 100L200 100\" stroke=\"red\"/>");
    assert!(close(page_of(&text), [104., 4.]), "{text}");
    // A stroke turned off again does not widen.
    let text = page("<g stroke=\"#000\" stroke-width=\"10\"><rect x=\"100\" y=\"100\" width=\"200\" height=\"100\" stroke=\"none\"/></g>");
    assert!(close(page_of(&text), [200., 100.]), "{text}");
}

#[test]
fn a_mitered_corner_stays_inside_the_page() {
    // A sharp corner at (500, 480) whose miter is drawn (limit 50): its tip lies
    // half the width over the sine of half the angle beyond the corner.
    let user = "<svg viewBox=\"0 0 1000 1000\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M100 500L500 480L100 460\" fill=\"none\" stroke=\"#000\" stroke-width=\"4\" stroke-miterlimit=\"50\"/></svg>";
    let text = written_into_the_game_s(user);
    let [w, h] = page_of(&text);
    let half_angle = (20f64 / 400.).atan();
    let tip = 500. + 2. / half_angle.sin();
    // The page starts where the box does: 100 to the left of x = 100, so x is not moved.
    assert!(tip <= w, "the miter's tip {tip} is cut by a page {w} wide: {text}");
    assert!(h >= 40. + 4., "{text}");
    all_inside(&text, 2.);
}

#[test]
fn a_curve_s_control_points_are_inside_the_cropped_page() {
    let page = |inner: &str| written_into_the_game_s(&format!("<svg viewBox=\"0 0 1000 1000\" xmlns=\"http://www.w3.org/2000/svg\">{inner}</svg>"));
    // C and its reflected control point in S, which lies below every point written.
    let text = page("<path d=\"M100 100C100 0 300 0 300 100S500 150 500 100\"/>");
    assert!(close(page_of(&text), [400., 200.]), "{text}");
    // Q and its reflected control point in T.
    let text = page("<path d=\"M100 600Q200 500 300 600T500 600\"/>");
    assert!(close(page_of(&text), [400., 200.]), "{text}");
    // Relative commands, H and V, and Z back to the start of the subpath.
    let text = page("<path d=\"M200 200h100v50h-50zl-100 -100\"/>");
    assert!(close(page_of(&text), [200., 150.]), "{text}");
    // An arc whose radii are too small for its ends is scaled up: this one
    // reaches 100 above or below its ends, and both stay inside.
    let text = page("<path d=\"M300 300A5 50 0 0 1 320 300\"/>");
    let [w, h] = page_of(&text);
    let start = text.split("d=\"M").nth(1).unwrap();
    let mut numbers = start.split(|c: char| c == 'A' || c == ' ').filter(|t| !t.is_empty()).map(|t| t.parse::<f64>().unwrap());
    let (x, y) = (numbers.next().unwrap(), numbers.next().unwrap());
    for reach in [[x + 10., y - 100.], [x + 10., y + 100.]] {
        assert!(reach[0] >= 0. && reach[1] >= 0. && reach[0] <= w && reach[1] <= h, "{reach:?} outside {w} × {h}: {text}");
    }
}

#[test]
fn a_document_the_crop_cannot_measure_keeps_its_own_page() {
    for inner in [
        "<style>rect { stroke: #000; stroke-width: 300px; }</style>",
        "<rect class=\"a\" x=\"100\" y=\"100\" width=\"10\" height=\"10\"/>",
        "<rect style=\"stroke:#000\" x=\"100\" y=\"100\" width=\"10\" height=\"10\"/>",
        "<filter id=\"f\"/><rect filter=\"url(#f)\" x=\"100\" y=\"100\" width=\"10\" height=\"10\"/>",
        "<path d=\"M100 100L110 110\" marker-end=\"url(#m)\"/>",
        "<use href=\"#r\"/>",
        "<text x=\"100\" y=\"100\">A</text>",
        "<mask id=\"m\"/>",
        "<pattern id=\"p\"/>",
        "<g transform=\"translate(5 5)\"><rect x=\"100\" y=\"100\" width=\"10\" height=\"10\"/></g>",
        "<rect stroke=\"#000\" stroke-width=\"2%\" x=\"100\" y=\"100\" width=\"10\" height=\"10\"/>",
        "<rect stroke=\"#000\" stroke-width=\"1em\" x=\"100\" y=\"100\" width=\"10\" height=\"10\"/>",
        "<rect stroke=\"#000\" stroke-miterlimit=\"x\" x=\"100\" y=\"100\" width=\"10\" height=\"10\"/>",
        "<rect stroke=\"#000\" stroke-linejoin=\"arcs\" x=\"100\" y=\"100\" width=\"10\" height=\"10\"/>",
        "<rect vector-effect=\"non-scaling-stroke\" x=\"100\" y=\"100\" width=\"10\" height=\"10\"/>",
        "<rect x=\"5%\" width=\"10\" height=\"10\"/>",
        "<path d=\"M100 100L5\"/>",
        "<polygon points=\"100,100 110\"/>",
        "<ellipse cx=\"100\" cy=\"100\" rx=\"5\"/>",
    ] {
        let text = written_into_the_game_s(&format!("<svg viewBox=\"0 0 1000 1000\" xmlns=\"http://www.w3.org/2000/svg\"><rect x=\"100\" y=\"100\" width=\"10\" height=\"10\"/>{inner}</svg>"));
        assert_eq!(page_of(&text), [1000., 1000.], "{inner}: {text}");
    }
    // A class on the outer element also keeps the page.
    let text = written_into_the_game_s("<svg class=\"a\" viewBox=\"0 0 1000 1000\" xmlns=\"http://www.w3.org/2000/svg\"><rect x=\"100\" y=\"100\" width=\"10\" height=\"10\"/></svg>");
    assert_eq!(page_of(&text), [1000., 1000.], "{text}");
}

#[test]
fn a_tight_page_an_empty_drawing_and_a_page_frame_keep_their_page() {
    // Tight: byte for byte.
    let tight = "<svg width=\"200\" height=\"100\" viewBox=\"0 0 200 100\" xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"200\" height=\"100\"/><path d=\"M20 20L180 80\" stroke=\"#000\"/></svg>";
    assert_eq!(written_into_the_game_s(tight), tight);
    // A frame drawn along the page's edge is drawn: the margins inside it stay.
    let framed = "<svg viewBox=\"-100 -100 1000 500\" xmlns=\"http://www.w3.org/2000/svg\"><rect x=\"-96\" y=\"-96\" width=\"992\" height=\"492\" fill=\"none\" stroke=\"#999\" stroke-width=\"8\"/><rect x=\"300\" y=\"100\" width=\"200\" height=\"100\"/></svg>";
    assert_eq!(page_of(&written_into_the_game_s(framed)), [1000., 500.]);
    // Nothing drawn, or only what is not drawn, or a shape with no area: the page stays.
    for inner in ["", "<defs><rect x=\"10\" y=\"10\" width=\"10\" height=\"10\"/></defs>", "<g display=\"none\"><rect x=\"10\" y=\"10\" width=\"10\" height=\"10\"/></g>", "<rect x=\"10\" y=\"10\" width=\"0\" height=\"10\"/>", "<circle cx=\"10\" cy=\"10\"/>"] {
        let text = written_into_the_game_s(&format!("<svg viewBox=\"0 0 300 100\" xmlns=\"http://www.w3.org/2000/svg\">{inner}</svg>"));
        assert_eq!(page_of(&text), [300., 100.], "{inner}: {text}");
    }
    // A shape with a height but no width (a vertical line) gives a box with no width: the page stays.
    let line = written_into_the_game_s("<svg viewBox=\"0 0 300 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M50 10L50 90\"/></svg>");
    assert_eq!(page_of(&line), [300., 100.], "{line}");
}

#[test]
fn a_crop_never_makes_the_page_larger() {
    // A shape running out of the page: the page cuts it as before, the crop stays inside the page.
    let text = written_into_the_game_s("<svg viewBox=\"0 0 100 100\" xmlns=\"http://www.w3.org/2000/svg\"><rect x=\"50\" y=\"-50\" width=\"100\" height=\"100\"/></svg>");
    assert_eq!(page_of(&text), [50., 50.], "{text}");
    assert!(text.contains("<rect x=\"0\" y=\"-50\" width=\"100\" height=\"100\"/>"), "{text}");
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/icons").join(name)
}
fn archive(root: &Path, files: Vec<(String, Vec<u8>)>) -> Vpk {
    let tree = root.join("source");
    let mut paths = vec![];
    for (p, b) in files {
        safety::atomic_write(&tree.join(&p), &b).unwrap();
        paths.push(p);
    }
    let pak = root.join("game/pak18_dir.vpk");
    std::fs::create_dir_all(pak.parent().unwrap()).unwrap();
    write_vpk(&tree, &paths, &pak, None, 2, &mut || Ok(())).unwrap();
    Vpk::open(pak).unwrap()
}
fn sample_game(root: &Path) -> Vpk {
    let definitions = format!(
        r#"{{ hero_sample = {{ m_strModelName = "{MODEL}" m_strLogoImageEnglish = "file://{{images}}/heroes/hero_names/sample.svg" m_strLogoImageLocalized = "file://{{images}}/heroes/hero_names/sample_localized.svg" m_strIconHeroCard = "file://{{images}}/heroes/sample_card.psd" }} }}"#
    );
    archive(root, vec![
        ("scripts/heroes.vdata".into(), definitions.into_bytes()),
        (ENGLISH.into(), game_picture(GAME_SVG, b"english")),
        (LOCALIZED.into(), game_picture(GAME_SVG, b"localized")),
        ("panorama/images/heroes/sample_card_psd.vtex_c".into(), std::fs::read(fixture("embedded.vtex_c")).unwrap()),
    ])
}

#[test]
fn the_catalog_offers_the_name_picture() {
    let temp = tempfile::tempdir().unwrap();
    let game = sample_game(temp.path());
    let rows = icons::discover(&game, MODEL, &CancellationToken::new()).unwrap();
    let row = |target: &str| rows.iter().find(|r| r.target == target).unwrap();
    // The English picture is offered; its twin is written with it.
    assert!(row(ENGLISH).supported, "{}", row(ENGLISH).reason);
    assert_eq!(row(ENGLISH).method.as_deref(), Some("name_picture"));
    assert!(!row(LOCALIZED).supported);
    assert!(row(LOCALIZED).reason.contains(names::WRITTEN_WITH_THE_NAME));
    assert_eq!(row(ENGLISH).label, "Name picture");
    assert_eq!(row(LOCALIZED).label, "Name picture, other languages");
}

#[test]
fn the_build_writes_both_name_pictures_and_install_checks_them() {
    let temp = tempfile::tempdir().unwrap();
    let game = sample_game(temp.path());
    let cancel = CancellationToken::new();
    let source = temp.path().join("art/name.svg");
    let svg = "<svg viewBox=\"0 0 20 10\" xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"20\" height=\"10\" fill=\"#ff00aa\"/></svg>";
    safety::atomic_write(&source, svg.as_bytes()).unwrap();
    let row = NamePictureRow { target: ENGLISH.into(), enabled: true, source: source.display().to_string(), original_sha256: None, layout: None };
    let out = temp.path().join("out");
    // Off: refused, nothing written.
    let off = names::stage_with(&game, MODEL, &[row.clone()], &out, &cancel, OFF).unwrap_err().to_string();
    assert!(off.contains(names::SWITCHED_OFF), "{off}");
    assert!(!out.exists());
    assert!(names::stage(&game, MODEL, &[], &out, &cancel).unwrap().is_empty(), "no row, nothing read");
    // On: the English picture and its twin, each from its own game file.
    let receipt = names::stage(&game, MODEL, &[row.clone()], &out, &cancel).unwrap();
    assert_eq!(receipt.packaged(), [ENGLISH, LOCALIZED]);
    assert!(receipt.same_rows(&[row.clone()]));
    for (target, red2) in [(ENGLISH, b"english".as_slice()), (LOCALIZED, b"localized".as_slice())] {
        let written = std::fs::read(out.join(target)).unwrap();
        let original = game.read(target).unwrap();
        let text = names::game_svg(&written).unwrap();
        assert_eq!(text, "<svg width=\"20\" height=\"10\" viewBox=\"0 0 20 10\" xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"20\" height=\"10\" fill=\"#ff00aa\"/></svg>", "the user's own page, not the game picture's shape");
        names::check_written(&original, &written, text.as_bytes()).unwrap();
        let layout = deadlock_vpk::resource_blocks(&written).unwrap();
        assert_eq!(&written[layout.blocks[0].offset..][..layout.blocks[0].size], red2);
    }
    names::verify_entries(&game, MODEL, &receipt, &out, &cancel).unwrap();
    // The switch off at install, a changed file, another row: refused.
    assert!(names::verify_entries_with(&game, MODEL, &receipt, &out, &cancel, OFF).unwrap_err().to_string().contains(names::SWITCHED_OFF));
    let mut changed = std::fs::read(out.join(LOCALIZED)).unwrap();
    *changed.last_mut().unwrap() ^= 1;
    safety::atomic_write(&out.join(LOCALIZED), &changed).unwrap();
    assert!(names::verify_entries(&game, MODEL, &receipt, &out, &cancel).unwrap_err().to_string().contains(names::NAME_CHANGED));
    let mut wrong = receipt.clone();
    wrong.files.pop();
    assert!(names::verify_entries(&game, MODEL, &wrong, &out, &cancel).unwrap_err().to_string().contains(names::NOT_THE_NAME));
    let localized = NamePictureRow { target: LOCALIZED.into(), ..row.clone() };
    assert!(names::stage(&game, MODEL, &[localized], &out, &cancel).unwrap_err().to_string().contains(names::NOT_THE_NAME));
    let stale = NamePictureRow { original_sha256: Some("0".repeat(64)), ..row.clone() };
    assert!(names::stage(&game, MODEL, &[stale], &out, &cancel).unwrap_err().to_string().contains(names::SAVED_FOR_ANOTHER));
    safety::atomic_write(&source, b"<svg><script/></svg>").unwrap();
    assert!(names::stage(&game, MODEL, &[row], &out, &cancel).unwrap_err().to_string().contains(names::ACTIVE_CONTENT));
}

// The ways inside the picture: how it sits in the hero's name area.

/// A test drawing: a frame drawn along its page's edge (so the drawn box is the
/// page) and a block inside it.
const FRAMED: &str = "<svg width=\"832\" height=\"432\" viewBox=\"0 0 832 432\" xmlns=\"http://www.w3.org/2000/svg\">\n<rect x=\"16\" y=\"16\" width=\"800\" height=\"400\" fill=\"none\" stroke=\"#22cc44\" stroke-width=\"8\"/>\n<path d=\"M56 56h150v40h-150z\" fill=\"#ff00aa\"/>\n</svg>";
const FRAMED_INSIDE: &str = "\n<rect x=\"16\" y=\"16\" width=\"800\" height=\"400\" fill=\"none\" stroke=\"#22cc44\" stroke-width=\"8\"/>\n<path d=\"M56 56h150v40h-150z\" fill=\"#ff00aa\"/>\n";
const AREA: names::NameArea = names::NameArea { width: 500., height: 160., read: true };
fn way(mode: NameMode, size: u8, place: NamePlace) -> NameLayout {
    NameLayout { mode, size, place }
}
fn written_way(user: &str, layout: NameLayout, area: &names::NameArea) -> String {
    let original = game_picture(GAME_SVG, b"what the compiler read");
    let written = names::replaced_with(&original, &names::check_svg(user.as_bytes()).unwrap(), layout, area).unwrap();
    let text = names::game_svg(&written).unwrap().to_owned();
    names::check_written(&original, &written, text.as_bytes()).unwrap();
    text
}
fn framed(width: &str, height: &str, transform: &str) -> String {
    format!("<svg width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\" xmlns=\"http://www.w3.org/2000/svg\"><g transform=\"{transform}\">{FRAMED_INSIDE}</g></svg>")
}

#[test]
fn the_default_way_is_the_fit_byte_for_byte() {
    let pictures = [
        FRAMED,
        "<svg viewBox=\"0 0 1000 1000\" xmlns=\"http://www.w3.org/2000/svg\"><rect x=\"100\" y=\"200\" width=\"400\" height=\"100\"/></svg>",
        "<svg viewBox=\"10 20 50 50\" xmlns=\"http://www.w3.org/2000/svg\"><g transform=\"rotate(5)\"><path d=\"M10 20L60 70\"/></g></svg>",
        "<svg viewBox=\"0 0 300 100\" xmlns=\"http://www.w3.org/2000/svg\"><text x=\"10\" y=\"50\">A</text></svg>",
    ];
    for user in pictures {
        let svg = names::check_svg(user.as_bytes()).unwrap();
        for area in [AREA, names::NameArea::default(), names::NameArea { width: 480., height: 250., read: true }] {
            // The default way, absent or saved.
            for layout in [NameLayout::default(), way(NameMode::Fit, 100, NamePlace::Center)] {
                assert_eq!(names::written(&svg, layout, &area).unwrap(), names::fit(&svg).unwrap(), "{user}");
            }
        }
        assert_eq!(written_way(user, NameLayout::default(), &AREA), written_into_the_game_s(user));
    }
}

#[test]
fn fill_covers_the_area_with_the_middle_of_the_drawing() {
    // The drawing (832 × 432) covers a 500 × 160 area: the page is a band of the
    // area's shape across the middle, the drawing moved up by half of what is cut.
    let text = written_way(FRAMED, way(NameMode::Fill, 100, NamePlace::Center), &AREA);
    assert_eq!(text, framed("832", "266.24", "translate(0 -82.88)"));
    // Size and place are not used by Fill.
    assert_eq!(written_way(FRAMED, way(NameMode::Fill, 40, NamePlace::TopLeft), &AREA), text);
    // A tall area: a column from the middle.
    let tall = names::NameArea { width: 100., height: 200., read: true };
    assert_eq!(written_way(FRAMED, way(NameMode::Fill, 100, NamePlace::Center), &tall), framed("216", "432", "translate(-308 0)"));
}

#[test]
fn stretch_pulls_the_drawing_to_the_area_s_shape_in_one_scaled_group() {
    // The page keeps the drawing's height and takes the area's shape; one
    // group scales the drawing across (the view box and the size agree).
    let text = written_way(FRAMED, way(NameMode::Stretch, 100, NamePlace::Center), &AREA);
    assert_eq!(text, framed("1350", "432", "scale(1.622596 1)"));
    assert!(!text.contains("preserveAspectRatio"));
    assert_eq!(written_way(FRAMED, way(NameMode::Stretch, 50, NamePlace::Bottom), &AREA), text, "size and place are not used");
}

#[test]
fn a_smaller_picture_is_placed_on_a_page_of_the_area_s_shape() {
    // Half size: the page of the area's shape that the whole drawing fits, the
    // drawing scaled to half and moved into the chosen corner.
    for mode in [NameMode::Fit, NameMode::AsDrawn] {
        assert_eq!(written_way(FRAMED, way(mode, 50, NamePlace::BottomLeft), &AREA), framed("1350", "432", "translate(0 216) scale(0.5)"), "{mode:?}");
        assert_eq!(written_way(FRAMED, way(mode, 50, NamePlace::TopRight), &AREA), framed("1350", "432", "translate(934 0) scale(0.5)"), "{mode:?}");
        assert_eq!(written_way(FRAMED, way(mode, 50, NamePlace::Center), &AREA), framed("1350", "432", "translate(467 108) scale(0.5)"), "{mode:?}");
    }
    // Full size at the right: only moved.
    assert_eq!(written_way(FRAMED, way(NameMode::Fit, 100, NamePlace::Right), &AREA), framed("1350", "432", "translate(518 0)"));
}

#[test]
fn each_way_measures_from_what_is_drawn_except_as_drawn() {
    // A block of 400 × 100 at (100, 200) on a page of 1000 × 1000.
    let user = "<svg viewBox=\"0 0 1000 1000\" xmlns=\"http://www.w3.org/2000/svg\"><rect x=\"100\" y=\"200\" width=\"400\" height=\"100\"/></svg>";
    let svg = names::check_svg(user.as_bytes()).unwrap();
    assert_eq!(names::measured(&svg), Some([100., 200., 400., 100.]));
    let inside = "<rect x=\"100\" y=\"200\" width=\"400\" height=\"100\"/>";
    let page = |w: &str, h: &str, transform: &str| format!("<svg width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" xmlns=\"http://www.w3.org/2000/svg\"><g transform=\"{transform}\">{inside}</g></svg>");
    // Fill: 312.5 × 100 from the middle of the block.
    assert_eq!(written_way(user, way(NameMode::Fill, 100, NamePlace::Center), &AREA), page("312.5", "100", "translate(-143.75 -200)"));
    // Stretch: the block pulled to 312.5 × 100 (narrower: the block is wider than the area).
    assert_eq!(written_way(user, way(NameMode::Stretch, 100, NamePlace::Center), &AREA), page("312.5", "100", "translate(-78.125 -200) scale(0.78125 1)"));
    // Fit at the left: the block fills the width of a 400 × 128 page, in the middle of its height.
    assert_eq!(written_way(user, way(NameMode::Fit, 100, NamePlace::Left), &AREA), page("400", "128", "translate(-100 -186)"));
    // As drawn at the top, three quarters: the page with its margins (1000 × 1000) in a 3125 × 1000 page.
    assert_eq!(written_way(user, way(NameMode::AsDrawn, 75, NamePlace::Top), &AREA), page("3125", "1000", "translate(1187.5 0) scale(0.75)"));
    // As drawn at full size in the middle: the user's own page, not cropped.
    assert_eq!(written_way(user, way(NameMode::AsDrawn, 100, NamePlace::Center), &AREA), "<svg width=\"1000\" height=\"1000\" viewBox=\"0 0 1000 1000\" xmlns=\"http://www.w3.org/2000/svg\"><rect x=\"100\" y=\"200\" width=\"400\" height=\"100\"/></svg>");
    // A page frame keeps the box at the page.
    assert_eq!(names::measured(&names::check_svg(FRAMED.as_bytes()).unwrap()), Some([0., 0., 832., 432.]));
}

#[test]
fn a_picture_the_app_cannot_measure_is_only_drawn_as_it_is() {
    let user = "<svg viewBox=\"0 0 300 100\" xmlns=\"http://www.w3.org/2000/svg\"><text x=\"10\" y=\"50\">A</text></svg>";
    let svg = names::check_svg(user.as_bytes()).unwrap();
    assert_eq!(names::measured(&svg), None);
    // Fill and Stretch are written as As drawn at full size in the middle, never refused.
    let as_drawn = names::written(&svg, way(NameMode::AsDrawn, 100, NamePlace::Center), &AREA).unwrap();
    for mode in [NameMode::Fill, NameMode::Stretch] {
        assert_eq!(names::written(&svg, way(mode, 100, NamePlace::Center), &AREA).unwrap(), as_drawn, "{mode:?}");
    }
    // Fit is its own page (as before); a smaller or placed one is placed from the page.
    assert_eq!(names::written(&svg, NameLayout::default(), &AREA).unwrap(), names::fit(&svg).unwrap());
    let inside = "<text x=\"10\" y=\"50\">A</text>";
    for mode in [NameMode::Fit, NameMode::AsDrawn] {
        assert_eq!(
            names::written(&svg, way(mode, 50, NamePlace::BottomRight), &AREA).unwrap(),
            format!("<svg width=\"312.5\" height=\"100\" viewBox=\"0 0 312.5 100\" xmlns=\"http://www.w3.org/2000/svg\"><g transform=\"translate(162.5 50) scale(0.5)\">{inside}</g></svg>"),
            "{mode:?}"
        );
    }
    // Nothing drawn: nothing to measure either.
    assert_eq!(names::measured(&names::check_svg(b"<svg viewBox=\"0 0 30 10\" xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap()), None);
}

#[test]
fn a_picture_whose_shapes_cannot_be_moved_one_by_one_is_still_filled_in_one_group() {
    // A gradient in user space: measured, but its coordinates are not moved one
    // by one, so the fit keeps the own page; Fill moves the whole drawing in a group.
    let inside = "<defs><linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" x2=\"100\"/></defs><rect x=\"100\" y=\"200\" width=\"400\" height=\"100\" fill=\"url(#g)\"/>";
    let user = format!("<svg viewBox=\"0 0 1000 1000\" xmlns=\"http://www.w3.org/2000/svg\">{inside}</svg>");
    assert_eq!(page_of(&written_into_the_game_s(&user)), [1000., 1000.]);
    assert_eq!(
        written_way(&user, way(NameMode::Fill, 100, NamePlace::Center), &AREA),
        format!("<svg width=\"312.5\" height=\"100\" viewBox=\"0 0 312.5 100\" xmlns=\"http://www.w3.org/2000/svg\"><g transform=\"translate(-143.75 -200)\">{inside}</g></svg>")
    );
}

#[test]
fn a_smaller_fit_starts_from_the_page_the_default_fit_writes() {
    // The same gradient picture: the default Fit keeps the own page (1000 × 1000),
    // so a Fit at 99 % starts from that page too and only shrinks a little.
    let inside = "<defs><linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" x2=\"100\"/></defs><rect x=\"100\" y=\"200\" width=\"400\" height=\"100\" fill=\"url(#g)\"/>";
    let user = format!("<svg viewBox=\"0 0 1000 1000\" xmlns=\"http://www.w3.org/2000/svg\">{inside}</svg>");
    // The block's width in the 500 × 160 area: its width on the page times the
    // scale at which the game fits the page into the area.
    let shown = |text: &str, block: f64| {
        let [w, h] = page_of(text);
        block * (500. / w).min(160. / h)
    };
    // Default: the page 1000 × 1000 fits at 0.16, the block (400) is 64 wide.
    let default = written_way(&user, NameLayout::default(), &AREA);
    assert!((shown(&default, 400.) - 64.).abs() < 1e-9, "{default}");
    // 99 %: a page of the area's shape around the own page, 3125 × 1000 (also at
    // 0.16); the block 396 on it, so 63.36 wide; the page moved to the middle.
    let smaller = written_way(&user, way(NameMode::Fit, 99, NamePlace::Center), &AREA);
    assert_eq!(smaller, format!("<svg width=\"3125\" height=\"1000\" viewBox=\"0 0 3125 1000\" xmlns=\"http://www.w3.org/2000/svg\"><g transform=\"translate(1067.5 5) scale(0.99)\">{inside}</g></svg>"));
    assert!((shown(&smaller, 396.) - 63.36).abs() < 1e-9);
    // Full size at the left: the same page, nothing moved (it already spans the height).
    assert_eq!(written_way(&user, way(NameMode::Fit, 100, NamePlace::Left), &AREA), format!("<svg width=\"3125\" height=\"1000\" viewBox=\"0 0 3125 1000\" xmlns=\"http://www.w3.org/2000/svg\">{inside}</svg>"));
}

/// A compiled stylesheet: what the compiler read, then the DATA block's head and the CSS text.
fn stylesheet(text: &str) -> Vec<u8> {
    let mut data = vec![1, 2, 3, 4, 0, 0];
    data.extend(text.as_bytes());
    resource(&[("RED2", b"style".to_vec()), ("DATA", data)])
}
const LOGO_CSS: &str = "CitadelHeroLogo{flow-children: down;}#LogoImage{max-width: 640px;height: 150px;background-size: contain;}.ShowHeroLogo #LogoImage{visibility: visible;}.hero_sample :not(.DisablePerHeroAdjustments) #LogoImage{margin-bottom: 10px;height: 210px;}#CitadelPostGameNew .hero_sample #LogoImage{height: 90px;}.hero_narrow :not(.DisablePerHeroAdjustments) #LogoImage{max-width: 300px;}";
const ROSTER_CSS: &str = "CitadelPopupRosterSelect{width: 100%;}#HeroInfo .HeroNameContainer #HeroLogo{vertical-align: center;horizontal-align: center;max-width: 480px;}#Other #HeroLogo{max-width: 100px;}";

#[test]
fn the_name_area_is_read_from_the_game_s_stylesheets() {
    let (logo, roster) = (stylesheet(LOGO_CSS), stylesheet(ROSTER_CSS));
    let area = |hero: &str| names::area_from(Some(&logo), Some(&roster), hero);
    // The hero's own rule (not another screen's), the select screen's width limit.
    assert_eq!(area("hero_sample"), names::NameArea { width: 480., height: 210., read: true });
    // A hero without a rule: the base height.
    assert_eq!(area("hero_other"), names::NameArea { width: 480., height: 150., read: true });
    // The narrower of the two width limits.
    assert_eq!(area("hero_narrow"), names::NameArea { width: 300., height: 150., read: true });
    // Without either stylesheet, or one the app cannot read: the usual area, said so.
    let usual = names::NameArea { width: 500., height: 160., read: false };
    assert_eq!(usual, names::NameArea::default());
    assert_eq!(names::area_from(None, Some(&roster), "hero_sample"), usual);
    assert_eq!(names::area_from(Some(&logo), None, "hero_sample"), usual);
    assert_eq!(names::area_from(Some(b"not a stylesheet"), Some(&roster), "hero_sample"), usual);
    assert_eq!(names::area_from(Some(&stylesheet("#LogoImage{max-width: 640px;}")), Some(&roster), "hero_sample"), usual, "no base height");
}

#[test]
fn the_build_writes_the_chosen_way_for_the_hero_s_area() {
    let temp = tempfile::tempdir().unwrap();
    let definitions = format!(r#"{{ hero_sample = {{ m_strModelName = "{MODEL}" m_strLogoImageEnglish = "file://{{images}}/heroes/hero_names/sample.svg" m_strLogoImageLocalized = "file://{{images}}/heroes/hero_names/sample_localized.svg" }} }}"#);
    let game = archive(temp.path(), vec![
        ("scripts/heroes.vdata".into(), definitions.into_bytes()),
        (ENGLISH.into(), game_picture(GAME_SVG, b"english")),
        (LOCALIZED.into(), game_picture(GAME_SVG, b"localized")),
        (names::LOGO_STYLE.into(), stylesheet(LOGO_CSS)),
        (names::ROSTER_STYLE.into(), stylesheet(ROSTER_CSS)),
    ]);
    let cancel = CancellationToken::new();
    assert_eq!(names::names_of(&game, MODEL, &cancel).unwrap().hero, "hero_sample");
    assert_eq!(names::hero_area(&game, "hero_sample"), names::NameArea { width: 480., height: 210., read: true });
    let source = temp.path().join("art/name.svg");
    safety::atomic_write(&source, FRAMED.as_bytes()).unwrap();
    let plain = NamePictureRow { target: ENGLISH.into(), enabled: true, source: source.display().to_string(), original_sha256: None, layout: None };
    let filled = NamePictureRow { layout: Some(way(NameMode::Fill, 100, NamePlace::Center)), ..plain.clone() };
    let out = temp.path().join("out");
    let receipt = names::stage(&game, MODEL, &[filled.clone()], &out, &cancel).unwrap();
    // 480 × 210 is wider than the drawing's own shape: a band 832 wide, 364 high.
    let expected = framed("832", "364", "translate(0 -34)");
    for target in [ENGLISH, LOCALIZED] {
        assert_eq!(names::game_svg(&std::fs::read(out.join(target)).unwrap()).unwrap(), expected, "{target}");
    }
    names::verify_entries(&game, MODEL, &receipt, &out, &cancel).unwrap();
    // A changed way, size or place is another build.
    assert!(receipt.same_rows(&[filled.clone()]));
    assert!(!receipt.same_rows(&[plain.clone()]));
    assert!(!receipt.same_rows(&[NamePictureRow { layout: Some(way(NameMode::Fit, 60, NamePlace::Center)), ..plain.clone() }]));
    // A row without a way is written as before, whatever the area.
    let receipt = names::stage(&game, MODEL, &[plain.clone()], &out, &cancel).unwrap();
    assert_eq!(names::game_svg(&std::fs::read(out.join(ENGLISH)).unwrap()).unwrap(), names::fit(&names::check_svg(FRAMED.as_bytes()).unwrap()).unwrap());
    assert!(receipt.same_rows(&[plain.clone()]));
    // The project's own name area, when it has one: its height and width, the game's for what it leaves out.
    let own = deadlock_project::name_area::NameArea { height: Some(300), width: Some(600), bottom: Some(-20), left: None };
    assert_eq!(names::hero_area(&game, "hero_sample").with_own(Some(&own)), names::NameArea { width: 600., height: 300., read: true });
    let taller = deadlock_project::name_area::NameArea { height: Some(320), ..Default::default() };
    assert_eq!(names::hero_area(&game, "hero_sample").with_own(Some(&taller)), names::NameArea { width: 480., height: 320., read: true });
    names::stage_for(&game, MODEL, &[filled.clone()], Some(&own), &out, &cancel).unwrap();
    // 600 × 300 is wider than the drawing's own shape: a band 832 wide, 416 high.
    assert_eq!(names::game_svg(&std::fs::read(out.join(ENGLISH)).unwrap()).unwrap(), framed("832", "416", "translate(0 -8)"));
    // A picture the app cannot measure is built as it is drawn, not refused.
    let unmeasured = "<svg viewBox=\"0 0 300 100\" xmlns=\"http://www.w3.org/2000/svg\"><text x=\"10\" y=\"50\">A</text></svg>";
    safety::atomic_write(&source, unmeasured.as_bytes()).unwrap();
    names::stage(&game, MODEL, &[filled], &out, &cancel).unwrap();
    let as_drawn = names::written(&names::check_svg(unmeasured.as_bytes()).unwrap(), way(NameMode::AsDrawn, 100, NamePlace::Center), &names::NameArea::default()).unwrap();
    assert_eq!(names::game_svg(&std::fs::read(out.join(ENGLISH)).unwrap()).unwrap(), as_drawn);
}
