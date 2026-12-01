//! The hero's name picture: the SVG check, the fit into the game picture's box,
//! the writer that replaces only the SVG text, the build's staging and the
//! install check, and the switch that turns it on.
use deadlock_components::{CancellationToken, icons, name_pictures::{self as names, Switches}};
use deadlock_core::safety;
use deadlock_project::name_pictures::NamePictureRow;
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
fn the_fit_changes_only_the_outer_element() {
    let fitted = |text: &str, w: f64, h: f64| names::fit(&names::check_svg(text.as_bytes()).unwrap(), w, h).unwrap();
    // Already the game's box: kept whole.
    let exact = "<svg width=\"400\" height=\"100\" viewBox=\"0 0 400 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M1 2L3 4\"/></svg>";
    assert_eq!(fitted(exact, 400., 100.), exact);
    // A square picture in a wide box: the view box widens around it, centred.
    let square = "<?xml version=\"1.0\"?>\n<svg viewBox=\"10 20 50 50\" preserveAspectRatio=\"none\" class=\"a\" xmlns=\"http://www.w3.org/2000/svg\">\n<path d=\"M10 20L60 70\"/>\n</svg>\n";
    let out = fitted(square, 400., 100.);
    assert_eq!(out, "<svg width=\"400\" height=\"100\" viewBox=\"-65 20 200 50\" preserveAspectRatio=\"xMidYMid meet\" class=\"a\" xmlns=\"http://www.w3.org/2000/svg\">\n<path d=\"M10 20L60 70\"/>\n</svg>");
    // A tall box: the view box grows in height instead.
    let wide = "<svg width=\"300\" height=\"30\" xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"300\" height=\"30\"/></svg>";
    assert_eq!(fitted(wide, 100., 100.), "<svg viewBox=\"0 -135 300 300\" width=\"100\" height=\"100\" xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"300\" height=\"30\"/></svg>");
    // The result is a picture the check takes, of the box's size.
    let again = names::check_svg(out.as_bytes()).unwrap();
    assert_eq!(again.view, [-65., 20., 200., 50.]);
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
    let row = NamePictureRow { target: ENGLISH.into(), enabled: true, source: source.display().to_string(), original_sha256: None };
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
        assert!(text.starts_with("<svg width=\"400\" height=\"100\" viewBox=\"-10 0 40 10\" xmlns="), "{text}");
        assert!(text.contains("<rect width=\"20\" height=\"10\" fill=\"#ff00aa\"/>"), "the user's shapes are kept");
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
    assert!(names::stage(&game, MODEL, &[stale], &out, &cancel).unwrap_err().to_string().contains(names::GAME_CHANGED));
    safety::atomic_write(&source, b"<svg><script/></svg>").unwrap();
    assert!(names::stage(&game, MODEL, &[row], &out, &cancel).unwrap_err().to_string().contains(names::ACTIVE_CONTENT));
}
