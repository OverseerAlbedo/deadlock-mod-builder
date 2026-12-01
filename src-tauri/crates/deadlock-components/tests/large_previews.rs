//! Previews of textures above the replacement-picture limit (up to the build's
//! 64 megapixels), decoded at a reduced size. The images are made in the test.
use deadlock_components::icons;
use deadlock_core::CancellationToken;
use image::{ImageEncoder, Rgb, RgbImage};
use std::path::Path;

/// 6000 × 6000 = 36 megapixels: above the 32 a replacement picture may have.
const SIDE: u32 = 6000;

/// Red on the left half, blue on the right.
fn halves() -> RgbImage {
    RgbImage::from_fn(SIDE, SIDE, |x, _| if x < SIDE / 2 { Rgb([220, 20, 20]) } else { Rgb([20, 20, 220]) })
}
fn write_png(path: &Path, image: &RgbImage) {
    let mut raw = vec![];
    image::codecs::png::PngEncoder::new_with_quality(
        &mut raw,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::Sub,
    )
    .write_image(image.as_raw(), image.width(), image.height(), image::ExtendedColorType::Rgb8)
    .unwrap();
    std::fs::write(path, raw).unwrap();
}
fn shown(png: &[u8]) -> image::RgbaImage {
    icons::decode_image(png, &CancellationToken::new()).unwrap().0
}
fn assert_halves(image: &image::RgbaImage) {
    let (w, h) = image.dimensions();
    let left = image.get_pixel(w / 4, h / 2).0;
    let right = image.get_pixel(3 * w / 4, h / 2).0;
    assert!(left[0] > 180 && left[2] < 60, "left half stays red: {left:?}");
    assert!(right[2] > 180 && right[0] < 60, "right half stays blue: {right:?}");
    assert_eq!(left[3], 255);
}

#[test]
fn a_png_above_the_picture_limit_previews_at_the_requested_size() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("large color.png");
    write_png(&path, &halves());
    let cancel = CancellationToken::new();
    let preview = shown(&icons::preview_image(&path, 1024, &cancel).unwrap());
    assert_eq!(preview.dimensions(), (1024, 1024));
    assert_halves(&preview);
    // A replacement picture keeps its own limit, and says so.
    let refused = icons::inspect_image(&path, &cancel).unwrap_err().to_string();
    assert!(refused.contains("6000 × 6000"), "{refused}");
    assert!(refused.contains("32 megapixels a replacement picture"), "{refused}");
    // At Analyze and at build the row's message names the file and gives that reason.
    let row = icons::readable_picture(&path, "panorama/images/sample.vtex_c", &cancel).unwrap_err().to_string();
    assert!(row.contains("large color.png") && row.contains("32 megapixels"), "{row}");
}

#[test]
fn a_jpeg_above_the_picture_limit_previews_at_the_requested_size() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("large color.jpg");
    let mut raw = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut raw, 80)
        .write_image(halves().as_raw(), SIDE, SIDE, image::ExtendedColorType::Rgb8)
        .unwrap();
    std::fs::write(&path, raw).unwrap();
    let preview = shown(&icons::preview_image(&path, 512, &CancellationToken::new()).unwrap());
    assert_eq!(preview.dimensions(), (512, 512));
    assert_halves(&preview);
}

#[test]
fn an_image_above_the_build_limit_is_refused_with_its_file_named() {
    // A small PNG whose header claims 9000 × 8000 (72 megapixels): refused from
    // the header, before any pixel is decoded.
    let mut raw = vec![];
    image::codecs::png::PngEncoder::new(&mut raw)
        .write_image(&[0; 12], 2, 2, image::ExtendedColorType::Rgb8)
        .unwrap();
    raw[16..20].copy_from_slice(&9000u32.to_be_bytes());
    raw[20..24].copy_from_slice(&8000u32.to_be_bytes());
    let crc = crc32fast::hash(&raw[12..29]);
    raw[29..33].copy_from_slice(&crc.to_be_bytes());
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("too large.png");
    std::fs::write(&path, raw).unwrap();
    let refused = icons::preview_image(&path, 1024, &CancellationToken::new()).unwrap_err().to_string();
    assert!(refused.contains("too large.png"), "{refused}");
    assert!(refused.contains("9000 × 8000"), "{refused}");
    assert!(refused.contains("64 megapixels"), "{refused}");
}

#[test]
fn an_ordinary_preview_is_unchanged() {
    // Within the picture limit the preview keeps its exact old path.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("small.png");
    write_png(&path, &RgbImage::from_fn(300, 200, |x, _| if x < 150 { Rgb([220, 20, 20]) } else { Rgb([20, 20, 220]) }));
    let png = icons::preview_image(&path, 64, &CancellationToken::new()).unwrap();
    let raw = std::fs::read(&path).unwrap();
    let (expected, _) = icons::resize_png(&raw, 64, 43, "contain", &CancellationToken::new()).unwrap();
    assert_eq!(png, expected);
}
