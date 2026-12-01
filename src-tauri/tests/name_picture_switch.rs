//! With the app's switches the catalog offers the hero's English name picture
//! and says its twin is written with it; with the switch closed (test builds
//! only), both stay view only.
use deadlock_components::{CancellationToken, icons, name_pictures};
use deadlock_core::safety;

const MODEL: &str = "models/heroes_wip/sample/sample.vmdl";
const ENGLISH: &str = "panorama/images/heroes/hero_names/sample.vsvg_c";
const LOCALIZED: &str = "panorama/images/heroes/hero_names/sample_localized.vsvg_c";

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}
/// A name picture as the game stores it: RED2, then DATA (checksum, empty table, SVG text).
fn game_picture(svg: &str) -> Vec<u8> {
    let mut data = crc32(svg.as_bytes()).to_le_bytes().to_vec();
    data.extend(0u16.to_le_bytes());
    data.extend(svg.as_bytes());
    let blocks: [(&[u8; 4], Vec<u8>); 2] = [(b"RED2", b"sample".to_vec()), (b"DATA", data)];
    let mut out = vec![0u8; 16 + 24];
    out[4..6].copy_from_slice(&12u16.to_le_bytes());
    out[6..8].copy_from_slice(&2u16.to_le_bytes());
    out[8..12].copy_from_slice(&8u32.to_le_bytes());
    out[12..16].copy_from_slice(&2u32.to_le_bytes());
    for (i, (name, bytes)) in blocks.iter().enumerate() {
        out.resize((out.len() + 15) & !15, 0);
        let start = out.len();
        out.extend(bytes);
        let entry = 16 + 12 * i;
        out[entry..entry + 4].copy_from_slice(*name);
        out[entry + 4..entry + 8].copy_from_slice(&((start - entry - 4) as u32).to_le_bytes());
        out[entry + 8..entry + 12].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
    }
    let size = out.len() as u32;
    out[..4].copy_from_slice(&size.to_le_bytes());
    out
}

#[test]
fn the_catalog_follows_the_name_picture_switch() {
    let temp = tempfile::tempdir().unwrap();
    let tree = temp.path().join("tree");
    let svg = "<svg width=\"400\" height=\"100\" viewBox=\"0 0 400 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0L4 1\"/></svg>";
    let definitions = format!(r#"{{ hero_sample = {{ m_strModelName = "{MODEL}" m_strLogoImageEnglish = "file://{{images}}/heroes/hero_names/sample.svg" m_strLogoImageLocalized = "file://{{images}}/heroes/hero_names/sample_localized.svg" }} }}"#);
    let files = [("scripts/heroes.vdata", definitions.into_bytes()), (ENGLISH, game_picture(svg)), (LOCALIZED, game_picture(svg))];
    for (path, bytes) in &files {
        safety::atomic_write(&tree.join(path), bytes).unwrap();
    }
    let pak = temp.path().join("game/pak18_dir.vpk");
    std::fs::create_dir_all(pak.parent().unwrap()).unwrap();
    let names: Vec<String> = files.iter().map(|(p, _)| p.to_string()).collect();
    deadlock_vpk::write_vpk(&tree, &names, &pak, None, 2, &mut || Ok(())).unwrap();
    let game = deadlock_vpk::Vpk::open(&pak).unwrap();
    let discover = || icons::discover(&game, MODEL, &CancellationToken::new()).unwrap();
    let row = |rows: &[icons::IconDiscovery], target: &str| rows.iter().find(|r| r.target == target).cloned().unwrap();

    let rows = discover();
    let english = row(&rows, ENGLISH);
    assert!(english.supported, "{}", english.reason);
    assert_eq!(english.method.as_deref(), Some("name_picture"));
    assert_eq!((english.width, english.height), (400, 100));
    let localized = row(&rows, LOCALIZED);
    assert!(!localized.supported);
    assert_eq!(localized.reason, format!("Integrity check failed: {}", name_pictures::WRITTEN_WITH_THE_NAME));

    // Closed: both view only.
    name_pictures::open_for_test(Some(name_pictures::Switches { name_pictures: false }));
    let rows = discover();
    name_pictures::open_for_test(None);
    assert!(!row(&rows, ENGLISH).supported && !row(&rows, LOCALIZED).supported);
    assert_eq!(row(&rows, ENGLISH).method.as_deref(), Some("vector_preview"));
}
