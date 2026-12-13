//! The build's side of the surface values taken from the model's own file
//! (`deadlock_project::source_surfaces`, each behind its own switch; the two
//! read here are on in this version). Preparation marks a material `two_sided` or
//! `color_alpha`; with the switch of the mark on, the written material:
//! - `two_sided`: draws its back faces (`F_RENDER_BACKFACES`, as the game's
//!   own hair materials do), unless it faces inward (a lining is never drawn
//!   over the layer it copies, see `INWARD_FACING_SHARE`);
//! - `color_alpha`: takes its transparency from its colour picture's alpha
//!   (`TextureTranslucency1`, a grey picture from that alpha, white opaque,
//!   written beside the colour picture under a name no other picture of the
//!   build has, see [`mask_name`]): cut out (`F_ALPHA_TEST`) or see-through
//!   (`F_TRANSLUCENT`) as `alpha_kind` says, without the outline, as the
//!   game's own cut-out materials are drawn. A material that is already
//!   see-through (an Opacity on Appearance & weapons, the Transparent preset)
//!   and a face layer keep their own transparency; a picture without
//!   transparency changes nothing. The picture is read in the format its file
//!   name says (a TGA has no signature its bytes could be told by).
//!
//! Runs after the material files, the appearance changes and the face layers
//! are written; a material kept as its own source is never changed.
use crate::*;
use deadlock_project::source_surfaces::{alpha_kind, AlphaKind, Switches, ALPHA_TEST_REFERENCE, COLOR_ALPHA, TWO_SIDED};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

/// What [`patch_source_surfaces`] wrote (content-relative paths): the changed
/// materials, and the transparency pictures written for them, each once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceSurfaces {
    pub materials: Vec<String>,
    pub masks: Vec<String>,
}

/// Writes the surface values the switches in force allow.
pub fn patch_source_surfaces(content: &Path, plans: &Plans, inward: &BTreeSet<String>, cancel: &CancellationToken) -> Result<SourceSurfaces> {
    patch_source_surfaces_with(content, plans, inward, deadlock_project::source_surfaces::switches(), cancel)
}

fn marked(config: &MaterialChoices, mark: &str) -> bool {
    config.extensions.get(mark).and_then(|v| v.as_bool()) == Some(true)
}

fn mask_error(color: &str, reason: impl std::fmt::Display) -> Error {
    invalid(format!("A transparency mask cannot be written ({color}): {reason}"))
}

/// [`patch_source_surfaces`] with these switches.
pub fn patch_source_surfaces_with(
    content: &Path,
    plans: &Plans,
    inward: &BTreeSet<String>,
    switches: Switches,
    cancel: &CancellationToken,
) -> Result<SourceSurfaces> {
    let mut staged = Vec::new();
    // Mask path → its colour picture and its bytes (materials sharing a picture share its mask).
    let mut masks: BTreeMap<String, (String, Vec<u8>)> = BTreeMap::new();
    // Picture path → what its alpha gives (each picture is read once).
    let mut read: BTreeMap<String, Option<(AlphaKind, String, Vec<u8>)>> = BTreeMap::new();
    for (material, config) in plans {
        cancel.check()?;
        if config.mode.as_deref() == Some("keep") || crate::face_layer(config).is_some() {
            continue;
        }
        let backfaces = switches.two_sided && marked(config, TWO_SIDED) && !inward.contains(material);
        let alpha = switches.color_alpha && marked(config, COLOR_ALPHA);
        if !backfaces && !alpha {
            continue;
        }
        let path = inside(content, material)?;
        if !path.is_file() {
            return Err(invalid(format!("Material source missing for its surface from the model's file: {material}")));
        }
        let text = read_text(&path)?;
        let (params, _) = crate::appearance::layer(&text)?;
        let mut edits: Vec<(&str, String)> = Vec::new();
        if backfaces {
            edits.push(("F_RENDER_BACKFACES", "1".into()));
        }
        let see_through = params.get("F_TRANSLUCENT").is_some_and(|v| v.value.trim() == "1");
        let color = params.get("TextureColor1").map(|t| t.value.clone()).filter(|v| !v.trim_start().starts_with('['));
        if let (true, false, Some(color)) = (alpha, see_through, color) {
            if !read.contains_key(&color) {
                read.insert(color.clone(), alpha_of(content, material, &color, cancel)?);
            }
            if let Some((kind, mask, png)) = &read[&color] {
                match masks.get(mask) {
                    Some((other, _)) if *other != color => return Err(mask_error(&color, format_args!("{mask} is already the mask of {other}"))),
                    Some(_) => {}
                    None => {
                        masks.insert(mask.clone(), (color.clone(), png.clone()));
                    }
                }
                edits.push(("TextureTranslucency1", mask.clone()));
                edits.push(("F_DISABLE_NPR_OUTLINE", "1".into()));
                match kind {
                    AlphaKind::Test => {
                        edits.push(("F_ALPHA_TEST", "1".into()));
                        edits.push(("g_flAlphaTestReference1", crate::appearance::number(ALPHA_TEST_REFERENCE)));
                    }
                    AlphaKind::Blend => edits.push(("F_TRANSLUCENT", "1".into())),
                }
            }
        }
        if edits.is_empty() {
            continue;
        }
        let patched = crate::appearance::apply_edits(&text, edits)?;
        if patched != text {
            staged.push((material.clone(), path, patched));
        }
    }
    // A mask never replaces a file: before anything is written, every mask's name must be free.
    let mut targets = Vec::new();
    for (mask, (color, png)) in masks {
        let target = inside(content, &mask)?;
        if target.exists() {
            return Err(mask_error(&color, format_args!("a file named {mask} is already there")));
        }
        targets.push((mask, target, png));
    }
    let mut written = SourceSurfaces::default();
    for (mask, target, png) in targets {
        cancel.check()?;
        safety::atomic_write(&target, png)?;
        written.masks.push(mask);
    }
    for (material, path, text) in staged {
        cancel.check()?;
        safety::atomic_write(&path, text)?;
        written.materials.push(material);
    }
    Ok(written)
}

/// The transparency picture's name for the colour picture at `color`: beside
/// it, `<name>_<extension>_dmb_alpha.png` (`<name>_dmb_alpha.png` for a name
/// without an extension). No other picture of a build is named so: a staged
/// picture is named by digits of its bytes, an adjusted colour picture ends in
/// `_dmb_` and ten hexadecimal digits, a face layer's mask in `_a.png`; and
/// two colour pictures of one name with two extensions keep two masks.
fn mask_name(color: &str) -> String {
    let (folder, file) = color.rsplit_once('/').map_or(("", color), |(folder, file)| (folder, file));
    let name = match file.rsplit_once('.') {
        Some((stem, extension)) => format!("{stem}_{extension}_dmb_alpha.png"),
        None => format!("{file}_dmb_alpha.png"),
    };
    if folder.is_empty() { name } else { format!("{folder}/{name}") }
}

/// What the alpha of the staged picture at `color` (content-relative) of
/// `material` gives: its kind, the name of its mask ([`mask_name`]) and the
/// mask, grey from that alpha (white opaque); none when the picture has no
/// transparency to carry.
fn alpha_of(content: &Path, material: &str, color: &str, cancel: &CancellationToken) -> Result<Option<(AlphaKind, String, Vec<u8>)>> {
    cancel.check()?;
    let raw = fs::read(inside(content, color)?)?;
    let unreadable = |reason: String| invalid(format!("A colour picture cannot be read for its transparency ({material}: {color}): {reason}"));
    // The format its name says; guessed from the bytes only for a name without an extension.
    let named = Path::new(color.rsplit('/').next().unwrap_or(color)).extension().is_some();
    if named && crate::color_adjust::image_format(color).is_none() {
        return Err(unreadable("the build reads PNG, JPEG, TGA, TIFF and EXR pictures".into()));
    }
    let image = crate::color_adjust::decode_picture(&raw, color).map_err(unreadable)?;
    if !image.color().has_alpha() {
        return Ok(None);
    }
    let rgba = image.to_rgba8();
    let Some(kind) = alpha_kind(rgba.pixels().map(|p| p[3])) else { return Ok(None) };
    let mask = image::GrayImage::from_fn(rgba.width(), rgba.height(), |x, y| image::Luma([rgba.get_pixel(x, y)[3]]));
    let mut png = Vec::new();
    mask.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| mask_error(color, e))?;
    Ok(Some((kind, mask_name(color), png)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURES: &str = "models/test/textures/builder";
    /// A material file as `generate` writes it, with this colour picture (or a plain value).
    fn material(dir: &Path, name: &str, color: &str, extra: &str) -> String {
        let relative = format!("models/test/materials/prepared/{name}.vmat");
        let path = dir.join(&relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, format!("\"Layer0\"\n{{\n\t\"shader\"\t\"pbr.vfx\"\n\t\"F_USE_NPR_LIGHTING\"\t\"1\"\n{extra}\t\"TextureColor1\"\t\"{color}\"\n\t\"TextureTranslucency1\"\t\"{color}\"\n}}\n")).unwrap();
        relative
    }
    /// A 10 × 10 picture with this many clear and partly see-through pixels, saved as `file`.
    fn picture_as(dir: &Path, file: &str, clear: usize, partial: usize) -> String {
        let relative = format!("{PICTURES}/{file}");
        fs::create_dir_all(dir.join(PICTURES)).unwrap();
        let image = image::RgbaImage::from_fn(10, 10, |x, y| {
            let at = (y * 10 + x) as usize;
            image::Rgba([200, 40, 40, if at < clear { 0 } else if at < clear + partial { 120 } else { 255 }])
        });
        let format = image::ImageFormat::from_path(&relative).unwrap();
        image.save_with_format(dir.join(&relative), format).unwrap();
        relative
    }
    fn picture(dir: &Path, name: &str, clear: usize, partial: usize) -> String {
        picture_as(dir, &format!("{name}.png"), clear, partial)
    }
    fn plan(marks: &[&str], keep: bool, layer: bool) -> MaterialChoices {
        let mut config = MaterialChoices { mode: Some(if keep { "keep" } else { "generate" }.into()), ..Default::default() };
        for mark in marks {
            config.extensions.insert(mark.to_string(), serde_json::json!(true));
        }
        if layer {
            config.extensions.insert("face_layer".into(), serde_json::json!("other"));
        }
        config
    }
    fn plans(rows: &[(&String, MaterialChoices)]) -> Plans {
        rows.iter().map(|(k, v)| ((*k).clone(), v.clone())).collect()
    }
    /// The files in the pictures' folder, by name.
    fn pictures(root: &Path) -> BTreeSet<String> {
        fs::read_dir(root.join(PICTURES)).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()
    }
    const ALPHA: Switches = Switches { color_alpha: true, ..Switches::OFF };

    #[test]
    fn marked_materials_draw_their_back_faces_and_their_colour_picture_s_alpha_only_with_the_switches_on() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let (cut, soft, opaque) = (picture(root, "cut", 60, 10), picture(root, "soft", 5, 80), picture(root, "opaque", 0, 0));
        let both = material(root, "both", &cut, "");
        let veil = material(root, "veil", &soft, "");
        let solid = material(root, "solid", &opaque, "");
        let lining = material(root, "lining", &cut, "");
        let chosen = material(root, "chosen", &cut, "\t\"F_TRANSLUCENT\"\t\"1\"\n");
        let layer = material(root, "layer", &cut, "");
        let kept = material(root, "kept", &cut, "");
        let unmarked = material(root, "unmarked", &cut, "");
        let flat = material(root, "flat", "[1.000000 1.000000 1.000000 1.000000]", "");
        let all = [TWO_SIDED, COLOR_ALPHA];
        let plans = plans(&[
            (&both, plan(&all, false, false)),
            (&veil, plan(&[COLOR_ALPHA], false, false)),
            (&solid, plan(&[COLOR_ALPHA], false, false)),
            (&lining, plan(&[TWO_SIDED], false, false)),
            (&chosen, plan(&all, false, false)),
            (&layer, plan(&all, false, true)),
            (&kept, plan(&all, true, false)),
            (&unmarked, plan(&[], false, false)),
            (&flat, plan(&[COLOR_ALPHA], false, false)),
        ]);
        let inward = BTreeSet::from([lining.clone()]);
        let cancel = CancellationToken::new();
        let read = |m: &str| fs::read_to_string(root.join(m)).unwrap();
        let before: Vec<String> = plans.keys().map(|m| read(m)).collect();
        let pictures_before = pictures(root);

        // Off: nothing changes and no mask is written.
        assert_eq!(patch_source_surfaces_with(root, &plans, &inward, Switches::OFF, &cancel).unwrap(), SourceSurfaces::default());
        assert_eq!(plans.keys().map(|m| read(m)).collect::<Vec<_>>(), before);
        assert_eq!(pictures(root), pictures_before);

        // Only two_sided: back faces, no transparency.
        let two = Switches { two_sided: true, ..Switches::OFF };
        let written = patch_source_surfaces_with(root, &plans, &inward, two, &cancel).unwrap();
        assert_eq!(written, SourceSurfaces { materials: vec![both.clone(), chosen.clone()], masks: vec![] });
        assert!(read(&both).contains("\"F_RENDER_BACKFACES\"\t\"1\"") && !read(&both).contains("F_ALPHA_TEST"));
        assert!(!read(&lining).contains("F_RENDER_BACKFACES"), "a lining facing inward stays one-sided");
        assert_eq!(pictures(root), pictures_before);
        for m in [&both, &chosen] {
            fs::write(root.join(m), &before[plans.keys().position(|k| k == m).unwrap()]).unwrap();
        }

        // Only color_alpha: hard edges cut out, soft ones see-through, through a mask from the alpha.
        let written = patch_source_surfaces_with(root, &plans, &inward, ALPHA, &cancel).unwrap();
        let (mask, soft_mask) = (format!("{PICTURES}/cut_png_dmb_alpha.png"), format!("{PICTURES}/soft_png_dmb_alpha.png"));
        assert_eq!(written, SourceSurfaces { materials: vec![both.clone(), veil.clone()], masks: vec![mask.clone(), soft_mask.clone()] });
        let text = read(&both);
        assert!(text.contains(&format!("\"TextureTranslucency1\"\t\"{mask}\"")), "{text}");
        assert!(text.contains("\"F_ALPHA_TEST\"\t\"1\"") && text.contains("\"g_flAlphaTestReference1\"\t\"0.5\"") && text.contains("\"F_DISABLE_NPR_OUTLINE\"\t\"1\""), "{text}");
        assert!(!text.contains("F_TRANSLUCENT") && !text.contains("F_RENDER_BACKFACES"), "{text}");
        let text = read(&veil);
        assert!(text.contains("\"F_TRANSLUCENT\"\t\"1\"") && !text.contains("F_ALPHA_TEST"), "{text}");
        assert!(text.contains(&format!("\"TextureTranslucency1\"\t\"{soft_mask}\"")), "{text}");
        let grey = image::open(root.join(&mask)).unwrap().to_luma8();
        assert_eq!((grey.get_pixel(0, 0)[0], grey.get_pixel(0, 6)[0], grey.get_pixel(9, 9)[0]), (0, 120, 255));
        // An opaque picture, a plain colour, an Opacity already chosen, a face layer,
        // a kept material and an unmarked one stay as they were; only the two listed masks are new.
        for m in [&solid, &flat, &chosen, &layer, &kept, &unmarked, &lining] {
            assert_eq!(read(m), before[plans.keys().position(|k| k == m).unwrap()], "{m}");
        }
        let mut expected = pictures_before.clone();
        expected.extend(["cut_png_dmb_alpha.png".to_string(), "soft_png_dmb_alpha.png".to_string()]);
        assert_eq!(pictures(root), expected);
    }

    /// A `.tga` carries no signature at its start, so its format comes from its name.
    #[test]
    fn a_tga_colour_picture_s_alpha_is_read_by_its_file_name() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let tga = picture_as(root, "cut.tga", 60, 0);
        let veil = material(root, "veil", &tga, "");
        let plans = plans(&[(&veil, plan(&[COLOR_ALPHA], false, false))]);
        let cancel = CancellationToken::new();
        let written = patch_source_surfaces_with(root, &plans, &BTreeSet::new(), ALPHA, &cancel).unwrap();
        let mask = format!("{PICTURES}/cut_tga_dmb_alpha.png");
        assert_eq!(written, SourceSurfaces { materials: vec![veil.clone()], masks: vec![mask.clone()] });
        let text = fs::read_to_string(root.join(&veil)).unwrap();
        assert!(text.contains("\"F_ALPHA_TEST\"\t\"1\"") && text.contains(&format!("\"TextureTranslucency1\"\t\"{mask}\"")), "{text}");
        let grey = image::open(root.join(&mask)).unwrap().to_luma8();
        assert_eq!((grey.get_pixel(0, 0)[0], grey.get_pixel(9, 9)[0]), (0, 255));

        // A picture of a kind the build does not read is named in the refusal with its material.
        let other = dir.path().join("other");
        let bmp = format!("{PICTURES}/cut.bmp");
        fs::create_dir_all(other.join(PICTURES)).unwrap();
        fs::write(other.join(&bmp), b"BM").unwrap();
        let veil = material(&other, "veil", &bmp, "");
        let error = patch_source_surfaces_with(&other, &plans, &BTreeSet::new(), ALPHA, &cancel).unwrap_err().to_string();
        assert_eq!(error, format!("A colour picture cannot be read for its transparency ({veil}: {bmp}): the build reads PNG, JPEG, TGA, TIFF and EXR pictures"));
    }

    /// The mask's name is taken by no other picture: a picture already named as the
    /// earlier `<name>_a.png` stays as it was, two colour pictures of one name with two
    /// extensions keep two masks, and a file already at a mask's name stops the step
    /// before anything is written.
    #[test]
    fn a_mask_never_replaces_another_picture() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let (png, tga) = (picture_as(root, "cut.png", 60, 0), picture_as(root, "cut.tga", 5, 80));
        let beside = picture_as(root, "cut_a.png", 0, 0);
        let beside_bytes = fs::read(root.join(&beside)).unwrap();
        let (front, back) = (material(root, "front", &png, ""), material(root, "back", &tga, ""));
        let plans = plans(&[(&front, plan(&[COLOR_ALPHA], false, false)), (&back, plan(&[COLOR_ALPHA], false, false))]);
        let cancel = CancellationToken::new();
        let written = patch_source_surfaces_with(root, &plans, &BTreeSet::new(), ALPHA, &cancel).unwrap();
        assert_eq!(written.masks, vec![format!("{PICTURES}/cut_png_dmb_alpha.png"), format!("{PICTURES}/cut_tga_dmb_alpha.png")]);
        assert_eq!(fs::read(root.join(&beside)).unwrap(), beside_bytes);
        assert_ne!(fs::read(root.join(&written.masks[0])).unwrap(), fs::read(root.join(&written.masks[1])).unwrap());

        // Patched again over the same folder: the masks' names are taken, nothing is written.
        material(root, "front", &png, "");
        material(root, "back", &tga, "");
        let fresh: Vec<String> = [&front, &back].iter().map(|m| fs::read_to_string(root.join(m)).unwrap()).collect();
        let error = patch_source_surfaces_with(root, &plans, &BTreeSet::new(), ALPHA, &cancel).unwrap_err().to_string();
        assert_eq!(error, format!("A transparency mask cannot be written ({png}): a file named {PICTURES}/cut_png_dmb_alpha.png is already there"));
        assert_eq!([&front, &back].iter().map(|m| fs::read_to_string(root.join(m)).unwrap()).collect::<Vec<_>>(), fresh, "no material was changed");
        assert_eq!(mask_name("models/a.b/textures/plain"), "models/a.b/textures/plain_dmb_alpha.png");
    }
}
