//! A PNG name picture traced into plain vector shapes: the result is an SVG
//! the name picture's own check takes and its measuring can measure, whose
//! drawn box is the PNG's lettering, with holes left open.
use deadlock_components::{CancellationToken, name_pictures as names, name_trace::{self, MAX_TRACE_SIDE, NOTHING_TO_TRACE}};
use image::{Rgba, RgbaImage};

fn png(image: &RgbaImage) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}
/// A picture of `w` × `h` filled with `background`, with `paint` where `inside` says.
fn picture(w: u32, h: u32, background: [u8; 4], paint: [u8; 4], inside: impl Fn(f64, f64) -> bool) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| Rgba(if inside(f64::from(x) + 0.5, f64::from(y) + 0.5) { paint } else { background }))
}
const CLEAR: [u8; 4] = [0, 0, 0, 0];
const ORANGE: [u8; 4] = [255, 136, 0, 255];
fn ring(cx: f64, cy: f64, outer: f64, inner: f64) -> impl Fn(f64, f64) -> bool {
    move |x, y| {
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        d <= outer && d >= inner
    }
}
fn trace(image: &RgbaImage) -> name_trace::Traced {
    name_trace::trace_png(&png(image), &CancellationToken::new()).unwrap()
}
fn near(a: [f64; 4], b: [f64; 4], tolerance: f64) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= tolerance)
}

/// The subpaths of a path's data as polylines (curves sampled), for the
/// commands the tracer writes: M L H V C S Z, absolute and relative.
fn polylines(d: &str) -> Vec<Vec<[f64; 2]>> {
    let mut tokens = vec![];
    let mut number = String::new();
    let flush = |number: &mut String, tokens: &mut Vec<String>| {
        if !number.is_empty() {
            tokens.push(std::mem::take(number));
        }
    };
    for c in d.chars() {
        if c.is_ascii_alphabetic() && c != 'e' && c != 'E' {
            flush(&mut number, &mut tokens);
            tokens.push(c.to_string());
        } else if c == ',' || c.is_whitespace() {
            flush(&mut number, &mut tokens);
        } else if c == '-' && !number.is_empty() && !number.ends_with(['e', 'E']) {
            flush(&mut number, &mut tokens);
            number.push(c);
        } else if c == '.' && number.contains('.') && !number.contains(['e', 'E']) {
            flush(&mut number, &mut tokens);
            number.push(c);
        } else {
            number.push(c);
        }
    }
    flush(&mut number, &mut tokens);
    let (mut lines, mut line): (Vec<Vec<[f64; 2]>>, Vec<[f64; 2]>) = (vec![], vec![]);
    let (mut cur, mut start, mut last_control) = ([0., 0.], [0., 0.], None::<[f64; 2]>);
    let mut i = 0;
    let mut command = 'M';
    let cubic = |line: &mut Vec<[f64; 2]>, p0: [f64; 2], p1: [f64; 2], p2: [f64; 2], p3: [f64; 2]| {
        for step in 1..=16 {
            let t = f64::from(step) / 16.;
            let u = 1. - t;
            line.push([0, 1].map(|k| u * u * u * p0[k] + 3. * u * u * t * p1[k] + 3. * u * t * t * p2[k] + t * t * t * p3[k]));
        }
    };
    while i < tokens.len() {
        if tokens[i].chars().next().unwrap().is_ascii_alphabetic() {
            command = tokens[i].chars().next().unwrap();
            i += 1;
            if command.eq_ignore_ascii_case(&'z') {
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                cur = start;
                last_control = None;
                continue;
            }
        }
        let relative = command.is_ascii_lowercase();
        let base = if relative { cur } else { [0., 0.] };
        let mut take = |n: usize| -> Vec<f64> {
            let v: Vec<f64> = tokens[i..i + n].iter().map(|t| t.parse().unwrap()).collect();
            i += n;
            v
        };
        match command.to_ascii_uppercase() {
            'M' => {
                let v = take(2);
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                cur = [base[0] + v[0], base[1] + v[1]];
                start = cur;
                line.push(cur);
                command = if relative { 'l' } else { 'L' };
                last_control = None;
            }
            'L' => {
                let v = take(2);
                cur = [base[0] + v[0], base[1] + v[1]];
                line.push(cur);
                last_control = None;
            }
            'H' => {
                let v = take(1);
                cur = [if relative { cur[0] + v[0] } else { v[0] }, cur[1]];
                line.push(cur);
                last_control = None;
            }
            'V' => {
                let v = take(1);
                cur = [cur[0], if relative { cur[1] + v[0] } else { v[0] }];
                line.push(cur);
                last_control = None;
            }
            'C' => {
                let v = take(6);
                let (p1, p2, p3) = ([base[0] + v[0], base[1] + v[1]], [base[0] + v[2], base[1] + v[3]], [base[0] + v[4], base[1] + v[5]]);
                cubic(&mut line, cur, p1, p2, p3);
                last_control = Some(p2);
                cur = p3;
            }
            'S' => {
                let v = take(4);
                let p1 = last_control.map_or(cur, |c| [2. * cur[0] - c[0], 2. * cur[1] - c[1]]);
                let (p2, p3) = ([base[0] + v[0], base[1] + v[1]], [base[0] + v[2], base[1] + v[3]]);
                cubic(&mut line, cur, p1, p2, p3);
                last_control = Some(p2);
                cur = p3;
            }
            other => panic!("the tracer wrote a command the test does not read: {other}"),
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}
/// The nonzero winding number of every path in `svg` around `point` (the SVG default fill rule).
fn winding(svg: &str, point: [f64; 2]) -> i32 {
    let doc = roxmltree::Document::parse(svg).unwrap();
    let mut total = 0;
    for path in doc.descendants().filter(|n| n.has_tag_name("path")) {
        assert_eq!(path.attribute("fill-rule").unwrap_or("nonzero"), "nonzero");
        for line in polylines(path.attribute("d").unwrap()) {
            for (a, b) in line.iter().zip(line.iter().cycle().skip(1)) {
                let side = (b[0] - a[0]) * (point[1] - a[1]) - (point[0] - a[0]) * (b[1] - a[1]);
                if a[1] <= point[1] && b[1] > point[1] && side > 0. {
                    total += 1;
                } else if a[1] > point[1] && b[1] <= point[1] && side < 0. {
                    total -= 1;
                }
            }
        }
    }
    total
}

#[test]
fn a_traced_png_is_a_plain_picture_the_app_can_measure() {
    // A bar and a ring on a transparent page; the lettering's box is 40..260 × 30..130.
    let bar = |x: f64, y: f64| (40. ..=150.).contains(&x) && (60. ..=100.).contains(&y);
    let round = ring(210., 80., 50., 25.);
    let traced = trace(&picture(320, 180, CLEAR, ORANGE, |x, y| bar(x, y) || round(x, y)));
    assert_eq!(traced.size, (320, 180));
    assert_eq!(traced.shrunk_from, None);
    let svg = names::check_svg(traced.svg.as_bytes()).unwrap();
    assert_eq!(svg.view, [0., 0., 320., 180.], "the page is the PNG's");
    let doc = roxmltree::Document::parse(&traced.svg).unwrap();
    for node in doc.descendants().filter(|n| n.is_element()) {
        assert!(matches!(node.tag_name().name(), "svg" | "g" | "path"), "{}", node.tag_name().name());
        for attr in node.attributes() {
            assert!(matches!(attr.name(), "xmlns" | "width" | "height" | "viewBox" | "d" | "fill"), "{}", attr.name());
        }
    }
    assert!(traced.svg.starts_with("<svg ") && !traced.svg.contains("transform"), "{}", &traced.svg[..80]);
    let drawn = names::measured(&svg).expect("the app can measure a traced picture");
    assert!(near(drawn, [40., 30., 220., 100.], 2.), "{drawn:?}");
    // The default way crops the page to it, as for any SVG.
    let written = names::fit(&svg).unwrap();
    let page = roxmltree::Document::parse(&written).unwrap().root_element().attribute("viewBox").unwrap().to_owned();
    let page: Vec<f64> = page.split(' ').map(|v| v.parse().unwrap()).collect();
    assert!(near([page[0], page[1], page[2], page[3]], [0., 0., 220., 100.], 2.), "{page:?}");
    // The lettering keeps its colour.
    assert!(doc.descendants().filter_map(|n| n.attribute("fill")).all(|f| f.eq_ignore_ascii_case("#ff8800")), "{}", traced.svg);
}

#[test]
fn a_ring_traced_keeps_its_hole_open() {
    let traced = trace(&picture(160, 160, CLEAR, ORANGE, ring(80., 80., 60., 30.)));
    assert_eq!(winding(&traced.svg, [80., 80.]), 0, "the hole is open: {}", traced.svg);
    assert_ne!(winding(&traced.svg, [80., 35.]), 0, "the ring is filled");
    assert_eq!(winding(&traced.svg, [5., 5.]), 0, "the page around it is empty");
}

#[test]
fn soft_edges_are_traced_by_opacity_not_by_hidden_colour() {
    // The transparent pixels hide black (as most drawing programs write them);
    // the lettering is white with a half-transparent edge.
    let image = RgbaImage::from_fn(200, 100, |x, y| {
        let inside = (50..150).contains(&x) && (30..70).contains(&y);
        let edge = (49..151).contains(&x) && (29..71).contains(&y);
        Rgba(if inside { [255, 255, 255, 255] } else if edge { [255, 255, 255, 110] } else { [0, 0, 0, 0] })
    });
    let traced = trace(&image);
    let svg = names::check_svg(traced.svg.as_bytes()).unwrap();
    let drawn = names::measured(&svg).unwrap();
    assert!(near(drawn, [50., 30., 100., 40.], 2.), "{drawn:?}");
}

#[test]
fn an_opaque_png_is_traced_by_brightness_whichever_is_lighter() {
    let dark_on_light = trace(&picture(200, 100, [250, 250, 250, 255], [20, 20, 20, 255], |x, y| (60. ..140.).contains(&x) && (20. ..80.).contains(&y)));
    let drawn = names::measured(&names::check_svg(dark_on_light.svg.as_bytes()).unwrap()).unwrap();
    assert!(near(drawn, [60., 20., 80., 60.], 2.), "{drawn:?}");
    // Light lettering on a dark page: the lettering is traced, not the page.
    let light_on_dark = trace(&picture(200, 100, [10, 10, 40, 255], [240, 240, 200, 255], |x, y| (30. ..90.).contains(&x) && (40. ..70.).contains(&y)));
    let drawn = names::measured(&names::check_svg(light_on_dark.svg.as_bytes()).unwrap()).unwrap();
    assert!(near(drawn, [30., 40., 60., 30.], 2.), "{drawn:?}");
    // A picture whose pixels are all at least half opaque has no transparent background: brightness decides.
    let mut nearly = picture(200, 100, [250, 250, 250, 255], [20, 20, 20, 255], |x, y| (60. ..140.).contains(&x) && (20. ..80.).contains(&y));
    nearly.put_pixel(5, 5, Rgba([250, 250, 250, 254]));
    let drawn = names::measured(&names::check_svg(trace(&nearly).svg.as_bytes()).unwrap()).unwrap();
    assert!(near(drawn, [60., 20., 80., 60.], 2.), "{drawn:?}");
}

#[test]
fn a_png_with_nothing_to_trace_is_refused_with_a_plain_message() {
    for image in [picture(120, 60, CLEAR, CLEAR, |_, _| false), picture(120, 60, [90, 140, 200, 255], [90, 140, 200, 255], |_, _| false)] {
        let error = name_trace::trace_png(&png(&image), &CancellationToken::new()).unwrap_err().to_string();
        assert!(error.ends_with(NOTHING_TO_TRACE), "{error}");
    }
}

#[test]
fn a_large_png_is_made_smaller_before_it_is_traced() {
    let wide = picture(MAX_TRACE_SIDE * 2, 400, CLEAR, ORANGE, |x, y| (400. ..3600.).contains(&x) && (100. ..300.).contains(&y));
    let traced = trace(&wide);
    assert_eq!(traced.shrunk_from, Some((MAX_TRACE_SIDE * 2, 400)));
    assert_eq!(traced.size, (MAX_TRACE_SIDE, 200));
    let svg = names::check_svg(traced.svg.as_bytes()).unwrap();
    assert_eq!(svg.view, [0., 0., f64::from(MAX_TRACE_SIDE), 200.]);
    let drawn = names::measured(&svg).unwrap();
    assert!(near(drawn, [200., 50., 1600., 100.], 2.), "{drawn:?}");
}

#[test]
fn tracing_stops_when_cancelled() {
    // Cancelled before the tracer runs: `trace_image` checks nothing before it, so the tracer itself stops.
    let cancel = CancellationToken::new();
    cancel.cancel();
    let image = picture(400, 200, CLEAR, ORANGE, ring(200., 100., 80., 40.));
    assert!(matches!(name_trace::trace_image(image, &cancel), Err(deadlock_components::CoreError::Cancelled)));
}

#[test]
fn an_opaque_card_with_transparent_corners_is_traced_by_brightness() {
    // A light card with rounded (transparent) corners and dark lettering on it.
    let card = RgbaImage::from_fn(200, 100, |x, y| {
        let (x, y) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
        let (cx, cy) = (x.clamp(20., 180.), y.clamp(20., 80.));
        let corner = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() > 20.;
        let letter = (60. ..140.).contains(&x) && (30. ..70.).contains(&y);
        Rgba(if corner { CLEAR } else if letter { [20, 20, 20, 255] } else { [240, 240, 240, 255] })
    });
    let drawn = names::measured(&names::check_svg(trace(&card).svg.as_bytes()).unwrap()).unwrap();
    assert!(near(drawn, [60., 30., 80., 40.], 2.), "the lettering, not the card's silhouette: {drawn:?}");
}

/// A PNG whose header says `w` × `h` (the pixels are a 1 × 1 picture's: only the size is read).
fn claimed_size(w: u32, h: u32) -> Vec<u8> {
    let mut raw = png(&RgbaImage::new(1, 1));
    raw[16..20].copy_from_slice(&w.to_be_bytes());
    raw[20..24].copy_from_slice(&h.to_be_bytes());
    let crc = crc32fast::hash(&raw[12..29]);
    raw[29..33].copy_from_slice(&crc.to_be_bytes());
    raw
}

#[test]
fn a_png_over_32_megapixels_is_traced_smaller_not_refused() {
    // 8200 × 4100 is 33.6 megapixels: over the 32 an icon may have.
    let (w, h) = (8200, 4100);
    let wide = image::GrayAlphaImage::from_fn(w, h, |x, y| image::LumaA(if (1000..7000).contains(&x) && (1000..3000).contains(&y) { [230, 255] } else { [0, 0] }));
    let mut raw = std::io::Cursor::new(vec![]);
    wide.write_to(&mut raw, image::ImageFormat::Png).unwrap();
    drop(wide);
    let traced = name_trace::trace_png(&raw.into_inner(), &CancellationToken::new()).unwrap();
    assert_eq!(traced.shrunk_from, Some((w, h)));
    assert_eq!(traced.size, (MAX_TRACE_SIDE, 2048));
    let drawn = names::measured(&names::check_svg(traced.svg.as_bytes()).unwrap()).unwrap();
    let k = f64::from(MAX_TRACE_SIDE) / f64::from(w);
    assert!(near(drawn, [1000. * k, 1000. * k, 6000. * k, 2000. * k], 3.), "{drawn:?}");
}

#[test]
fn a_png_the_app_cannot_trace_is_refused_with_a_plain_message() {
    let cancel = CancellationToken::new();
    let huge = name_trace::trace_png(&claimed_size(9000, 8000), &cancel).unwrap_err().to_string();
    assert!(huge.ends_with(name_trace::PNG_TOO_LARGE), "{huge}");
    let junk = name_trace::trace_png(b"not a picture", &cancel).unwrap_err().to_string();
    assert!(junk.contains(name_trace::NOT_READ), "{junk}");
    let truncated = name_trace::trace_png(&png(&picture(40, 20, CLEAR, ORANGE, |x, _| x > 5.))[..60], &cancel).unwrap_err().to_string();
    assert!(truncated.contains(name_trace::NOT_READ), "{truncated}");
}
