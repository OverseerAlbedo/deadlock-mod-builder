use super::*;

/// A BC7 block of one colour (mode 6, both endpoints equal; even values decode exactly).
fn solid_block(c: [u8; 4]) -> [u8; 16] {
    let mut bits = 0u128;
    let mut at = 0;
    let mut put = |value: u128, n: u32| {
        bits |= value << at;
        at += n;
    };
    put(1 << 6, 7);
    for channel in c {
        put(u128::from(channel >> 1), 7);
        put(u128::from(channel >> 1), 7);
    }
    bits.to_le_bytes()
}

fn decode_block(block: &[u8]) -> [[u8; 4]; 16] {
    let mut rgba = [0u8; 64];
    bcdec_rs::bc7(block, &mut rgba, 16);
    std::array::from_fn(|i| rgba[i * 4..i * 4 + 4].try_into().unwrap())
}

/// A texture file the way the game's package and the compiler store BC7: one
/// DATA block, mips smallest first; `compressed` writes LZ4 per mip with the
/// compiler's size list after the 12-byte entry of extra data 4.
fn texture(width: u32, height: u32, levels: &[Vec<u8>], compressed: bool) -> Vec<u8> {
    let mut data = vec![0u8; 40];
    data[0..2].copy_from_slice(&1u16.to_le_bytes());
    data[20..22].copy_from_slice(&(width as u16).to_le_bytes());
    data[22..24].copy_from_slice(&(height as u16).to_le_bytes());
    data[24..26].copy_from_slice(&1u16.to_le_bytes());
    data[26] = 20;
    data[27] = levels.len() as u8;
    data[32..36].copy_from_slice(&8u32.to_le_bytes());
    let stored: Vec<Vec<u8>> = levels.iter().map(|l| if compressed { lz4_flex::block::compress(l) } else { l.clone() }).collect();
    if compressed {
        data[36..40].copy_from_slice(&1u32.to_le_bytes());
        for v in [4u32, 8, 12, 1, 8, levels.len() as u32] {
            data.extend_from_slice(&v.to_le_bytes());
        }
        for s in &stored {
            data.extend_from_slice(&(s.len() as u32).to_le_bytes());
        }
    }
    let mut out = vec![0u8; 32];
    out[4..6].copy_from_slice(&12u16.to_le_bytes());
    out[8..12].copy_from_slice(&8u32.to_le_bytes());
    out[12..16].copy_from_slice(&1u32.to_le_bytes());
    out[16..20].copy_from_slice(b"DATA");
    out[20..24].copy_from_slice(&12u32.to_le_bytes());
    out[24..28].copy_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    let declared = out.len() as u32;
    out[0..4].copy_from_slice(&declared.to_le_bytes());
    for s in stored.iter().rev() {
        out.extend_from_slice(s);
    }
    out
}

fn mip_count(width: u32, height: u32) -> usize {
    32 - width.max(height).leading_zeros() as usize
}

/// A game sheet: every block its own colour, so a moved or changed block shows.
fn game_sheet(size: u32) -> Vec<u8> {
    let levels: Vec<Vec<u8>> = (0..mip_count(size, size))
        .map(|l| {
            let w = (size >> l).max(1).div_ceil(4);
            (0..w * w).flat_map(|i| solid_block([(i * 6 % 256) as u8 & !1, (i * 14 % 256) as u8 & !1, (l * 40) as u8, 2])).collect()
        })
        .collect();
    texture(size, size, &levels, false)
}

/// A stand-in for the compiler: box mips of the picture, each block the even
/// average of its texels, LZ4 per mip.
fn fake_compile(png: &[u8]) -> Vec<u8> {
    let (image, _) = icons::decode_image(png, &CancellationToken::new()).unwrap();
    let (w, h) = image.dimensions();
    let mut level = image;
    let mut levels = vec![];
    for l in 0..mip_count(w, h) {
        if l > 0 {
            level = imageops::resize(&level, (level.width() / 2).max(1), (level.height() / 2).max(1), imageops::FilterType::Triangle);
        }
        let (lw, lh) = level.dimensions();
        let mut blocks = vec![];
        for by in 0..lh.div_ceil(4) {
            for bx in 0..lw.div_ceil(4) {
                let mut sum = [0u32; 4];
                let mut n = 0;
                for y in by * 4..(by * 4 + 4).min(lh) {
                    for x in bx * 4..(bx * 4 + 4).min(lw) {
                        for c in 0..4 {
                            sum[c] += u32::from(level.get_pixel(x, y)[c]);
                        }
                        n += 1;
                    }
                }
                blocks.extend(solid_block(sum.map(|s| ((s + n / 2) / n) as u8 & !1)));
            }
        }
        levels.push(blocks);
    }
    texture(w, h, &levels, true)
}

fn decode_level(raw: &[u8], level: usize) -> RgbaImage {
    let mips = bc7_mips(raw).unwrap();
    let blocks = level_blocks(raw, &mips, level).unwrap();
    let (w, h) = ((mips.width >> level).max(1), (mips.height >> level).max(1));
    let mut out = RgbaImage::new(w, h);
    for (i, block) in blocks.chunks_exact(16).enumerate() {
        let (bx, by) = ((i as u32 % w.div_ceil(4)) * 4, (i as u32 / w.div_ceil(4)) * 4);
        for (k, p) in decode_block(block).into_iter().enumerate() {
            let (x, y) = (bx + k as u32 % 4, by + k as u32 / 4);
            if x < w && y < h {
                out.put_pixel(x, y, Rgba(p));
            }
        }
    }
    out
}

fn picture(id: &str, rect: [u32; 4], turn: u16, mirror: bool) -> Picture {
    Picture { id: id.into(), label_en: "A".into(), label_zh: "甲".into(), rect, turn, mirror, places: vec![], notes: vec![] }
}

fn flat(w: u32, h: u32, c: [u8; 3]) -> RgbaImage {
    RgbaImage::from_pixel(w, h, Rgba([c[0], c[1], c[2], 255]))
}

/// Four quarters of different colours: shows turns and mirrors.
fn quarters(w: u32, h: u32) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| match (x < w / 2, y < h / 2) {
        (true, true) => Rgba([200, 0, 0, 255]),
        (false, true) => Rgba([0, 200, 0, 255]),
        (true, false) => Rgba([0, 0, 200, 255]),
        (false, false) => Rgba([200, 200, 0, 255]),
    })
}

#[test]
fn the_switch_is_on_and_every_call_made_with_it_off_says_so() {
    assert!(MAP_TEXTURES);
    let dir = tempfile::tempdir().unwrap();
    let archive = one_sheet_archive(dir.path(), &game_sheet(64));
    let error = build(false, &Catalog::default(), &archive, &[], None, &CancellationToken::new()).unwrap_err();
    assert!(error.to_string().contains(MAP_TEXTURES_OFF));
    assert!(sheet_states(false, catalog(), &archive).unwrap_err().to_string().contains(MAP_TEXTURES_OFF));
}

#[test]
fn the_list_is_valid() {
    let parsed: Catalog = serde_json::from_str(include_str!("../../../../resources/catalog/map_pictures.json")).unwrap();
    let list = catalog();
    assert_eq!(list, &parsed);
    assert!(!list.sheets.is_empty());
    check_catalog(list).unwrap();
    assert!(list.sheets.iter().all(|s| s.companions.iter().all(|c| !c.note_en.is_empty())));
}

#[test]
fn the_list_check_finds_each_fault() {
    let good = || Catalog {
        version: 1,
        sheets: vec![Sheet {
            texture: "materials/a/b_color_psd_1.vtex_c".into(),
            material: "materials/a/b.vmat".into(),
            group: "hideout".into(),
            width: 64,
            height: 32,
            crc32: "0123abcd".into(),
            other_crc32: vec![],
            companions: vec![],
            pictures: vec![picture("b/1", [0, 0, 64, 32], 0, false), picture("b/2", [2, 2, 8, 8], 90, true)],
        }],
    };
    check_catalog(&good()).unwrap();
    let faults: [(&str, fn(&mut Catalog)); 7] = [
        ("outside", |c| c.sheets[0].pictures[0].rect = [0, 0, 65, 32]),
        ("outside", |c| c.sheets[0].pictures[1].rect = [8, 2, 8, 8]),
        ("twice", |c| c.sheets[0].pictures[1].id = "b/1".into()),
        ("label", |c| c.sheets[0].pictures[1].label_zh = " ".into()),
        ("turn", |c| c.sheets[0].pictures[1].turn = 45),
        ("CRC32", |c| c.sheets[0].crc32 = "12".into()),
        ("CRC32", |c| c.sheets[0].other_crc32 = vec!["12".into()]),
    ];
    for (words, fault) in faults {
        let mut list = good();
        fault(&mut list);
        let error = check_catalog(&list).unwrap_err();
        assert!(error.contains(words), "{error}");
    }
}

#[test]
fn a_turn_is_clockwise_and_upright_undoes_placed() {
    let image = quarters(6, 4);
    // Turned 90 degrees clockwise: the top-left (red) goes to the top-right.
    let turned = placed(&image, 90, false);
    assert_eq!(turned.dimensions(), (4, 6));
    assert_eq!(turned.get_pixel(3, 0), &Rgba([200, 0, 0, 255]));
    // Mirrored after the turn: red comes back to the left.
    assert_eq!(placed(&image, 90, true).get_pixel(0, 0), &Rgba([200, 0, 0, 255]));
    for turn in [0, 90, 180, 270] {
        for mirror in [false, true] {
            assert_eq!(upright(&placed(&image, turn, mirror), turn, mirror), image, "turn {turn} mirror {mirror}");
        }
    }
}

#[test]
fn the_games_picture_is_the_rectangle_upright_and_opaque() {
    let mut sheet = RgbaImage::from_pixel(32, 32, Rgba([9, 9, 9, 3]));
    for (turn, mirror) in [(0, false), (90, false), (270, true), (180, true)] {
        let p = picture("s/1", [4, 6, 20, 30], turn, mirror);
        let (w, h) = p.upright_size();
        let user = quarters(w, h);
        paint(&mut sheet, &p, &user, Fit::Stretch);
        assert_eq!(game_picture(&sheet, &p), user, "turn {turn} mirror {mirror}");
    }
}

#[test]
fn painting_keeps_the_sheets_alpha_and_everything_outside() {
    let before = RgbaImage::from_fn(40, 40, |x, y| Rgba([x as u8, y as u8, 7, (x * 3 + y) as u8]));
    let mut sheet = before.clone();
    let p = picture("s/1", [10, 5, 30, 25], 0, false);
    paint(&mut sheet, &p, &flat(5, 5, [250, 20, 30]), Fit::Fill);
    for (x, y, pixel) in sheet.enumerate_pixels() {
        let inside = (10..30).contains(&x) && (5..25).contains(&y);
        if inside {
            assert_eq!(pixel.0, [250, 20, 30, before.get_pixel(x, y)[3]]);
        } else {
            assert_eq!(pixel, before.get_pixel(x, y));
        }
    }
}

#[test]
fn where_two_frames_overlap_the_later_request_is_on_top() {
    // Edge-to-edge frames share a few pixels: they are painted in applied order.
    let mut sheet = RgbaImage::from_pixel(40, 20, Rgba([9, 9, 9, 255]));
    let (left, right) = (picture("s/1", [0, 0, 22, 20], 0, false), picture("s/2", [19, 0, 40, 20], 0, false));
    paint(&mut sheet, &left, &flat(4, 4, [200, 0, 0]), Fit::Fill);
    paint(&mut sheet, &right, &flat(4, 4, [0, 200, 0]), Fit::Fill);
    assert_eq!(sheet.get_pixel(18, 5).0[..3], [200, 0, 0]);
    for x in 19..22 {
        assert_eq!(sheet.get_pixel(x, 5).0[..3], [0, 200, 0], "{x}");
    }
}

#[test]
fn fill_cuts_the_sides_fit_adds_black_bars_stretch_fills() {
    // A wide picture, left half red and right half green, with a blue middle column.
    let user = RgbaImage::from_fn(40, 10, |x, _| if (18..22).contains(&x) { Rgba([0, 0, 240, 255]) } else if x < 20 { Rgba([240, 0, 0, 255]) } else { Rgba([0, 240, 0, 255]) });
    let fill = fitted(&user, 10, 10, Fit::Fill);
    assert_eq!(fill.dimensions(), (10, 10));
    assert_eq!(fill.get_pixel(5, 5).0[2], 240, "the middle stays");
    assert!(fill.get_pixel(0, 5).0[0] > 200 && fill.get_pixel(9, 5).0[1] > 200, "the outer quarters are cut");
    let fit = fitted(&user, 10, 10, Fit::Fit);
    assert_eq!(fit.get_pixel(5, 0), &Rgba([0, 0, 0, 255]), "a bar above");
    assert_eq!(fit.get_pixel(5, 9), &Rgba([0, 0, 0, 255]), "a bar below");
    assert!(fit.get_pixel(0, 5).0[0] > 200);
    let stretch = fitted(&user, 10, 10, Fit::Stretch);
    assert!(stretch.get_pixel(0, 0).0[0] > 200 && stretch.get_pixel(9, 9).0[1] > 200);
    // Transparent parts are black.
    let clear = fitted(&RgbaImage::from_pixel(4, 4, Rgba([255, 255, 255, 0])), 4, 4, Fit::Stretch);
    assert!(clear.pixels().all(|p| p.0 == [0, 0, 0, 255]));
}

#[test]
fn the_footprint_is_the_rectangle_plus_one_texel_in_whole_blocks() {
    let rect = [[37, 10, 59, 30]];
    let blocks = |level: usize| {
        let mask = footprint(128, 128, level, &rect);
        let w = (128u32 >> level).div_ceil(4);
        let on: Vec<(u32, u32)> = mask.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| (i as u32 % w, i as u32 / w)).collect();
        let (xs, ys): (Vec<u32>, Vec<u32>) = on.iter().copied().unzip();
        (xs.iter().min().copied(), xs.iter().max().copied(), ys.iter().min().copied(), ys.iter().max().copied(), on.len())
    };
    // Level 0: texels 36..60 and 9..31, blocks 9..=14 and 2..=7.
    assert_eq!(blocks(0), (Some(9), Some(14), Some(2), Some(7), 36));
    // Level 1: texels 17..31 and 4..16, blocks 4..=7 and 1..=3.
    assert_eq!(blocks(1), (Some(4), Some(7), Some(1), Some(3), 12));
    // Level 2: texels 8..16 and 1..9, blocks 2..=3 and 0..=2.
    assert_eq!(blocks(2), (Some(2), Some(3), Some(0), Some(2), 6));
    // Level 3 (16 x 16) and smaller: whole.
    for level in 3..8 {
        assert!(footprint(128, 128, level, &rect).iter().all(|on| *on), "level {level}");
    }
    assert!(footprint(128, 128, 5, &[]).iter().all(|on| !*on));
}

#[test]
fn mips_are_found_raw_and_compressed() {
    let game = game_sheet(64);
    let mips = bc7_mips(&game).unwrap();
    assert_eq!((mips.width, mips.height, mips.ranges.len(), mips.compressed), (64, 64, 7, false));
    assert_eq!(mips.ranges[0].1, game.len());
    let compiled = fake_compile(&png(&decode_level(&game, 0)).unwrap());
    let built = bc7_mips(&compiled).unwrap();
    assert!(built.compressed && compiled.len() < game.len());
    // The stand-in compiler makes its own smaller mips; the full image is the game's blocks again.
    assert_eq!(level_blocks(&compiled, &built, 0).unwrap(), level_blocks(&game, &mips, 0).unwrap());
    for level in 0..7 {
        assert_eq!(level_blocks(&compiled, &built, level).unwrap().len(), level_blocks(&game, &mips, level).unwrap().len());
    }
    // The app's own reader refuses the compiler's layout; the spliced file is the game's.
    assert!(icons::texture_metadata(&compiled).is_err());
    let mut short = game.clone();
    short.pop();
    assert!(bc7_mips(&short).is_err());
}

/// Every block outside the footprint of `rects` is the game's, at every mip; inside it is the compiled one.
fn check_splice(game: &[u8], compiled: &[u8], out: &[u8], rects: &[[u32; 4]]) {
    assert_eq!(out.len(), game.len());
    let (g, c) = (bc7_mips(game).unwrap(), bc7_mips(compiled).unwrap());
    assert_eq!(out[..g.ranges.last().unwrap().0], game[..g.ranges.last().unwrap().0], "header and layout are the game's");
    assert_eq!(icons::texture_metadata(out).unwrap(), icons::texture_metadata(game).unwrap());
    for level in 0..g.ranges.len() {
        let (start, _) = g.ranges[level];
        let made = level_blocks(compiled, &c, level).unwrap();
        for (i, inside) in footprint(g.width, g.height, level, rects).into_iter().enumerate() {
            let block = &out[start + i * 16..start + i * 16 + 16];
            if inside {
                assert_eq!(block, &made[i * 16..i * 16 + 16], "level {level} block {i}");
            } else {
                assert_eq!(block, &game[start + i * 16..start + i * 16 + 16], "level {level} block {i} outside");
            }
        }
    }
}

#[test]
fn two_pictures_are_spliced_into_the_games_own_file() {
    let game = game_sheet(128);
    let cancel = CancellationToken::new();
    let mut sheet = icons::texture_full(&game, &cancel).unwrap();
    // Block-aligned rectangles, so the stand-in compiler's flat blocks match the picture exactly.
    let (a, b) = (picture("s/1", [8, 8, 40, 24], 0, false), picture("s/2", [64, 80, 96, 120], 0, false));
    paint(&mut sheet, &a, &flat(10, 10, [200, 40, 60]), Fit::Fill);
    paint(&mut sheet, &b, &flat(10, 10, [20, 160, 220]), Fit::Fill);
    let rects = [a.rect, b.rect];
    let mut compiled = None;
    let mut compile = |target: &str, original: &[u8], picture: &[u8]| {
        assert_eq!((target, original), ("s.vtex_c", game.as_slice()));
        let made = fake_compile(picture);
        compiled = Some(made.clone());
        Ok(made)
    };
    let written = write_sheet("s.vtex_c", &game, &sheet, &rects, Some(&mut compile), &cancel).unwrap();
    assert!(written.compressed && written.note.is_none(), "{:?}", written.note);
    check_splice(&game, compiled.as_ref().unwrap(), &written.bytes, &rects);
    // Inside a rectangle the decoded result is the painted picture: at most 1 off per channel.
    let decoded = decode_level(&written.bytes, 0);
    for p in [&a, &b] {
        let [x0, y0, x1, y1] = p.rect;
        for y in y0..y1 {
            for x in x0..x1 {
                let (got, want) = (decoded.get_pixel(x, y), sheet.get_pixel(x, y));
                assert!((0..4).all(|c| got[c].abs_diff(want[c]) <= 1), "{x},{y}: {got:?} {want:?}");
            }
        }
    }
}

#[test]
fn a_turned_rectangle_is_spliced_and_reads_back_upright() {
    let game = game_sheet(64);
    let cancel = CancellationToken::new();
    let mut sheet = icons::texture_full(&game, &cancel).unwrap();
    let p = picture("s/1", [8, 4, 24, 36], 90, false);
    let (w, h) = p.upright_size();
    assert_eq!((w, h), (32, 16));
    paint(&mut sheet, &p, &quarters(w, h), Fit::Stretch);
    let mut compiled = None;
    let mut compile = |_: &str, _: &[u8], picture: &[u8]| {
        compiled = Some(fake_compile(picture));
        Ok(compiled.clone().unwrap())
    };
    let written = write_sheet("s.vtex_c", &game, &sheet, &[p.rect], Some(&mut compile), &cancel).unwrap();
    check_splice(&game, compiled.as_ref().unwrap(), &written.bytes, &[p.rect]);
    let back = game_picture(&decode_level(&written.bytes, 0), &p);
    assert_eq!(back.dimensions(), (32, 16));
    // The quarters read back upright: red top-left, yellow bottom-right.
    assert_eq!(back.get_pixel(2, 2).0, [200, 0, 0, 255]);
    assert_eq!(back.get_pixel(29, 13).0, [200, 200, 0, 255]);
}

#[test]
fn without_a_working_compiler_the_sheet_is_stored_uncompressed() {
    let game = game_sheet(64);
    let cancel = CancellationToken::new();
    let mut sheet = icons::texture_full(&game, &cancel).unwrap();
    paint(&mut sheet, &picture("s/1", [8, 8, 24, 24], 0, false), &flat(4, 4, [100, 100, 100]), Fit::Fill);
    let none = write_sheet("s.vtex_c", &game, &sheet, &[[8, 8, 24, 24]], None, &cancel).unwrap();
    assert!(!none.compressed);
    assert_eq!(none.note.as_deref(), Some(format!("{STORED_UNCOMPRESSED}: no picture compiler is set up.").as_str()));
    let meta = icons::texture_metadata(&none.bytes).unwrap();
    assert_eq!((meta.format_name.as_str(), meta.width, meta.mips), ("RGBA8888", 64, 7));
    assert!(none.bytes.len() > game.len() * 3);
    let mut failing = |_: &str, _: &[u8], _: &[u8]| Err(fail("compiler stopped"));
    let failed = write_sheet("s.vtex_c", &game, &sheet, &[[8, 8, 24, 24]], Some(&mut failing), &cancel).unwrap();
    assert_eq!(failed.note.as_deref(), Some(format!("{STORED_UNCOMPRESSED}: compiler stopped.").as_str()));
    // A compiled sheet with another mip count is not spliced.
    let mut fewer = |_: &str, _: &[u8], picture: &[u8]| {
        let made = fake_compile(picture);
        let mips = bc7_mips(&made).unwrap();
        let levels: Vec<Vec<u8>> = (0..3).map(|l| level_blocks(&made, &mips, l).unwrap()).collect();
        Ok(texture(64, 64, &levels, true))
    };
    let other = write_sheet("s.vtex_c", &game, &sheet, &[[8, 8, 24, 24]], Some(&mut fewer), &cancel).unwrap();
    assert!(!other.compressed && other.note.unwrap().contains("mips"));
    let mut cancelled = |_: &str, _: &[u8], _: &[u8]| Err(deadlock_core::CoreError::Cancelled);
    assert!(matches!(write_sheet("s.vtex_c", &game, &sheet, &[], Some(&mut cancelled), &cancel), Err(deadlock_core::CoreError::Cancelled)));
}

const SHEET: &str = "materials/test/sheet_color_psd_1.vtex_c";

fn one_sheet_archive(dir: &std::path::Path, raw: &[u8]) -> Vpk {
    let stage = dir.join("stage");
    std::fs::create_dir_all(stage.join("materials/test")).unwrap();
    std::fs::write(stage.join(SHEET), raw).unwrap();
    let pak = dir.join("pak02_dir.vpk");
    deadlock_vpk::write_vpk(&stage, &[SHEET.to_string()], &pak, None, 2, &mut || Ok(())).unwrap();
    Vpk::open(&pak).unwrap()
}

fn one_sheet_list(archive: &Vpk) -> Catalog {
    let crc = archive.entries[&casefold(SHEET)].crc;
    Catalog {
        version: 1,
        sheets: vec![Sheet {
            texture: SHEET.into(),
            material: "materials/test/sheet.vmat".into(),
            group: "match_map".into(),
            width: 64,
            height: 64,
            crc32: format!("{crc:08x}"),
            other_crc32: vec![],
            companions: vec![],
            pictures: vec![picture("sheet/1", [4, 4, 20, 20], 0, false), picture("sheet/2", [32, 32, 60, 48], 270, true)],
        }],
    }
}

#[test]
fn the_guard_locks_a_sheet_the_game_changed() {
    let dir = tempfile::tempdir().unwrap();
    let archive = one_sheet_archive(dir.path(), &game_sheet(64));
    let mut list = one_sheet_list(&archive);
    check_catalog(&list).unwrap();
    assert_eq!(sheet_states(true, &list, &archive).unwrap()[SHEET], SheetState::Ready);
    let (raw, image) = read_sheet(&archive, &list.sheets[0], &CancellationToken::new()).unwrap();
    assert_eq!((raw.len(), image.dimensions()), (game_sheet(64).len(), (64, 64)));
    // Another CRC32, another path, another size: locked with the plain reason.
    let locked = SheetState::Locked { reason: SHEET_CHANGED.into() };
    let mut other = list.clone();
    other.sheets[0].crc32 = "00000000".into();
    assert_eq!(sheet_states(true, &other, &archive).unwrap()[SHEET], locked);
    // The sheet with the pictures of a season is known by its own CRC32.
    other.sheets[0].other_crc32 = vec![list.sheets[0].crc32.clone()];
    assert_eq!(sheet_states(true, &other, &archive).unwrap()[SHEET], SheetState::Ready);
    read_sheet(&archive, &other.sheets[0], &CancellationToken::new()).unwrap();
    other = list.clone();
    other.sheets[0].texture = "materials/test/sheet_color_psd_2.vtex_c".into();
    assert_eq!(sheet_state(&archive, &other.sheets[0]), locked);
    list.sheets[0].width = 128;
    let error = read_sheet(&archive, &list.sheets[0], &CancellationToken::new()).unwrap_err();
    assert!(error.to_string().contains(SHEET_CHANGED));
}

#[test]
fn a_picture_left_out_of_this_version_is_skipped_with_its_reason() {
    let dir = tempfile::tempdir().unwrap();
    let archive = one_sheet_archive(dir.path(), &game_sheet(64));
    let mut list = one_sheet_list(&archive);
    list.sheets[0].pictures[1].notes = vec![UNVERIFIED_NOTE.into()];
    assert!(!listed(&list.sheets[0].pictures[1]) && listed(&list.sheets[0].pictures[0]));
    let path = dir.path().join("red.png");
    std::fs::write(&path, png(&flat(8, 8, [200, 0, 0])).unwrap()).unwrap();
    let request = PictureRequest { id: "sheet/2".into(), picture: path, fit: Fit::Fill, from: "A project".into() };
    let built = build(true, &list, &archive, &[request], None, &CancellationToken::new()).unwrap();
    assert!(built.sheets.is_empty() && built.files.is_empty());
    assert_eq!(built.skipped, vec![Skipped { id: "sheet/2".into(), from: "A project".into(), reason: NOT_IN_THIS_VERSION.into() }]);
    // The app's own list leaves the two "Voted" badges out this way.
    for id in ["1_26_voted_permanent_sticker/1", "9_26_voted_permanent_sticker/1"] {
        assert!(!listed(find(catalog(), id).unwrap().1), "{id}");
    }
    assert_eq!(catalog().sheets.iter().flat_map(|s| &s.pictures).filter(|p| !listed(p)).count(), 2);
}

#[test]
fn requests_from_several_projects_merge_per_picture() {
    let dir = tempfile::tempdir().unwrap();
    let game = game_sheet(64);
    let archive = one_sheet_archive(dir.path(), &game);
    let list = one_sheet_list(&archive);
    let file = |name: &str, c: [u8; 3]| {
        let path = dir.path().join(name);
        std::fs::write(&path, png(&flat(8, 8, c)).unwrap()).unwrap();
        path
    };
    let request = |id: &str, picture: &std::path::Path, from: &str| PictureRequest { id: id.into(), picture: picture.into(), fit: Fit::Fill, from: from.into() };
    let (red, green, blue) = (file("red.png", [200, 0, 0]), file("green.png", [0, 200, 0]), file("blue.png", [0, 0, 200]));
    let requests = [
        request("sheet/1", &red, "First project"),
        request("sheet/2", &blue, "First project"),
        request("sheet/9", &blue, "First project"),
        request("sheet/1", &green, "Second project"),
    ];
    let cancel = CancellationToken::new();
    let mut calls = 0;
    let mut compile = |_: &str, _: &[u8], picture: &[u8]| {
        calls += 1;
        Ok(fake_compile(picture))
    };
    let built = build(true, &list, &archive, &requests, Some(&mut compile), &cancel).unwrap();
    assert_eq!(calls, 1, "one compile per sheet");
    assert_eq!(built.overridden, vec![Overridden { id: "sheet/1".into(), painted: "Second project".into(), replaced: "First project".into() }]);
    assert_eq!(built.skipped, vec![Skipped { id: "sheet/9".into(), from: "First project".into(), reason: UNKNOWN_PICTURE.into() }]);
    assert_eq!(built.sheets.len(), 1);
    let sheet = &built.sheets[0];
    assert_eq!((sheet.pictures.clone(), sheet.compressed, sheet.bytes, sheet.game_bytes), (vec!["sheet/1".to_string(), "sheet/2".into()], true, game.len(), game.len()));
    let (path, bytes) = &built.files[0];
    assert_eq!(path, SHEET);
    let decoded = decode_level(bytes, 0);
    assert_eq!(decoded.get_pixel(10, 10).0[..3], [0, 200, 0], "the later picture is painted");
    assert_eq!(decoded.get_pixel(44, 40).0[..3], [0, 0, 200]);
    // A locked sheet's pictures are skipped, never painted.
    let mut changed = list.clone();
    changed.sheets[0].crc32 = "00000000".into();
    let built = build(true, &changed, &archive, &requests[..2], None, &cancel).unwrap();
    assert!(built.files.is_empty());
    assert!(built.skipped.iter().all(|s| s.reason == SHEET_CHANGED) && built.skipped.len() == 2);
    // A file that is no picture names itself.
    let text = dir.path().join("notes.png");
    std::fs::write(&text, b"not a picture").unwrap();
    let error = build(true, &list, &archive, &[request("sheet/1", &text, "First project")], None, &cancel).unwrap_err();
    assert!(error.to_string().contains(icons::PICTURE_NOT_READABLE), "{error}");
}

/// The list against the user's own game (`DMB_PAK`): every sheet is there with its CRC32 and size.
#[test]
fn every_listed_sheet_matches_the_game() {
    let Some(pak) = std::env::var("DMB_PAK").ok().filter(|v| !v.is_empty()) else { return };
    let archive = Vpk::open(&pak).unwrap();
    let cancel = CancellationToken::new();
    let other: Vec<_> = catalog().sheets.iter().filter(|s| sheet_state(&archive, s) != SheetState::Ready).map(|s| &s.texture).collect();
    println!("{} sheets, not the game's: {other:?}", catalog().sheets.len());
    assert!(other.is_empty(), "{other:?}");
    for sheet in &catalog().sheets {
        let (_, image) = read_sheet(&archive, sheet, &cancel).unwrap();
        for p in &sheet.pictures {
            assert_eq!(game_picture(&image, p).dimensions(), p.upright_size(), "{}", p.id);
        }
    }
}
