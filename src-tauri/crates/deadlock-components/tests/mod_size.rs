//! The size of a mod by what takes the space, its largest files, the pixel size
//! of a compiled texture and the rule that decides when the textures are worth
//! a hint. Synthetic paths and resources only.
use deadlock_components::mod_size::{self, Group, Measured, SizeGroups, TextureHint};
use deadlock_components::vpk_contents::{HeroTable, Kind};

const MB: u64 = 1024 * 1024;

/// A compiled texture: the resource container with one DATA block whose header
/// holds the width and height, then `payload` bytes of pixels after the container.
fn vtex(width: u16, height: u16, payload: usize) -> Vec<u8> {
    let mut data = vec![0u8; 40];
    data[0..2].copy_from_slice(&1u16.to_le_bytes());
    data[20..22].copy_from_slice(&width.to_le_bytes());
    data[22..24].copy_from_slice(&height.to_le_bytes());
    data[24..26].copy_from_slice(&1u16.to_le_bytes());
    data[27] = 1;
    let size = 16 + 12 + data.len();
    let mut out = vec![];
    out.extend_from_slice(&(size as u32).to_le_bytes());
    out.extend_from_slice(&12u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(b"DATA");
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out.extend(std::iter::repeat_n(7u8, payload));
    out
}

#[test]
fn every_kind_falls_in_one_of_the_five_groups() {
    let table = HeroTable::new().unwrap();
    let group = |path: &str| mod_size::group(deadlock_components::vpk_contents::kind(&table, path));
    assert_eq!(group("models/heroes_staging/haze/materials/body_color.vtex_c"), Group::Textures);
    assert_eq!(group("models/heroes_staging/haze/haze.vmdl_c"), Group::Model);
    assert_eq!(group("models/heroes_staging/haze/haze.vmesh_c"), Group::Model);
    assert_eq!(group("models/weapons/rifle/rifle.vmdl_c"), Group::Model);
    assert_eq!(group("sounds/heroes/haze/haze_fire_01.vsnd_c"), Group::Sounds);
    assert_eq!(group("soundevents/hero/haze.vsndevts_c"), Group::Sounds);
    assert_eq!(group("models/heroes_staging/haze/anims/run.vanim_c"), Group::Animations);
    assert_eq!(group("models/heroes_staging/haze/haze.vnmclip_c"), Group::Animations);
    assert_eq!(group("models/heroes_staging/haze/materials/body.vmat_c"), Group::Other);
    assert_eq!(group("particles/abilities/haze_dagger.vpcf_c"), Group::Other);
    // Panorama pictures are icons, not the model's textures.
    assert_eq!(group("panorama/images/heroes/haze_card_psd.vtex_c"), Group::Other);
}

#[test]
fn the_size_adds_up_by_group_and_lists_the_largest_files_first() {
    let table = HeroTable::new().unwrap();
    let mut files = vec![
        Measured { path: "models/heroes_staging/haze/haze.vmdl_c".into(), bytes: 21 * MB, pixels: None },
        Measured { path: "models/heroes_staging/haze/materials/body.vmat_c".into(), bytes: 2_000, pixels: None },
        Measured { path: "sounds/heroes/haze/fire.vsnd_c".into(), bytes: 3 * MB, pixels: None },
        Measured { path: "models/heroes_staging/haze/anims/run.vanim_c".into(), bytes: MB, pixels: None },
    ];
    for i in 0..10u64 {
        files.push(Measured { path: format!("models/heroes_staging/haze/materials/t{i:02}_color.vtex_c"), bytes: (10 + i) * MB, pixels: Some([4096, 4096]) });
    }
    let size = mod_size::measure(&table, &files, Some("Haze".into()), None);
    assert_eq!(size.groups, SizeGroups { textures: 145 * MB, model: 21 * MB, sounds: 3 * MB, animations: MB, other: 2_000 });
    assert_eq!(size.total, 170 * MB + 2_000);
    assert_eq!(size.textures, 10);
    assert_eq!(size.hero.as_deref(), Some("Haze"));
    assert_eq!(size.largest.len(), mod_size::LARGEST_FILES);
    assert_eq!(size.largest[0].path, "models/heroes_staging/haze/haze.vmdl_c");
    assert_eq!(size.largest[0].kind, Kind::CharacterModel);
    assert_eq!(size.largest[1].path, "models/heroes_staging/haze/materials/t09_color.vtex_c");
    assert_eq!(size.largest[1].pixels, Some([4096, 4096]));
    assert!(size.largest.windows(2).all(|w| w[0].bytes >= w[1].bytes));
    // No size of the hero's own textures: no hint, whatever the textures are.
    assert_eq!(size.hero_side, None);
    assert_eq!(size.hint, None);
}

#[test]
fn the_pixel_size_comes_from_the_compiled_texture_header() {
    assert_eq!(mod_size::texture_pixels(&vtex(4096, 2048, 64)), Some([4096, 2048]));
    // Only the head is needed: the pixels after the container may be missing.
    assert_eq!(mod_size::texture_pixels(&vtex(2048, 2048, 0)), Some([2048, 2048]));
    assert_eq!(mod_size::texture_pixels(b"not a texture at all"), None);
    assert_eq!(mod_size::texture_pixels(&vtex(0, 2048, 0)), None);
    let mut truncated = vtex(1024, 1024, 0);
    truncated.truncate(40);
    assert_eq!(mod_size::texture_pixels(&truncated), None);
}

#[test]
fn the_hint_needs_the_heros_size_and_textures_larger_than_it_that_take_real_space() {
    let total = 500 * MB;
    let big = vec![(22 * MB, [4096, 4096]); 17];
    // The hero's own size could not be read: no hint.
    assert_eq!(mod_size::texture_hint(total, &big, None), None);
    // Nothing larger than the hero's own: no hint.
    assert_eq!(mod_size::texture_hint(total, &big, Some(4096)), None);
    // Larger, and a real share of the mod: 17 textures, 374 MB, each down to a quarter.
    let hint = mod_size::texture_hint(total, &big, Some(2048)).unwrap();
    assert_eq!(hint, TextureHint { count: 17, bytes: 374 * MB, hero_side: 2048, saving: 17 * (22 * MB - 22 * MB / 4) });
    // Larger but small next to the whole mod (under a quarter of it): no hint.
    let one = vec![(22 * MB, [4096, 4096]), (5 * MB, [2048, 2048])];
    assert_eq!(mod_size::texture_hint(total, &one, Some(2048)), None);
    // A texture wider than tall counts by its longer side.
    let wide = vec![(45 * MB, [8192, 4096])];
    let hint = mod_size::texture_hint(100 * MB, &wide, Some(4096)).unwrap();
    assert_eq!((hint.count, hint.bytes, hint.saving), (1, 45 * MB, 45 * MB - 45 * MB / 4));
    // Textures without a pixel size are left out of the count.
    assert_eq!(mod_size::texture_hint(total, &[], Some(2048)), None);
}

#[test]
fn the_hint_is_part_of_the_measured_size() {
    let table = HeroTable::new().unwrap();
    let files: Vec<Measured> = (0..17)
        .map(|i| Measured { path: format!("models/heroes_staging/haze/materials/t{i:02}_color.vtex_c"), bytes: 22 * MB, pixels: Some([4096, 4096]) })
        .chain([Measured { path: "models/heroes_staging/haze/haze.vmdl_c".into(), bytes: 21 * MB, pixels: None }])
        .collect();
    let size = mod_size::measure(&table, &files, Some("Haze".into()), Some(2048));
    assert_eq!(size.hero_side, Some(2048));
    assert_eq!(size.hint.map(|h| h.count), Some(17));
}

#[test]
fn the_size_reads_and_writes_as_json_with_snake_case_names() {
    let table = HeroTable::new().unwrap();
    let files = [Measured { path: "models/heroes_staging/haze/materials/a_color.vtex_c".into(), bytes: MB, pixels: Some([1024, 512]) }];
    let size = mod_size::measure(&table, &files, None, None);
    let json = serde_json::to_value(&size).unwrap();
    assert_eq!(json["groups"]["textures"], MB);
    assert_eq!(json["largest"][0]["kind"], "texture");
    assert_eq!(json["largest"][0]["pixels"], serde_json::json!([1024, 512]));
    assert!(json.get("hint").is_none() || json["hint"].is_null());
    let back: mod_size::ModSize = serde_json::from_value(json).unwrap();
    assert_eq!(back, size);
}
