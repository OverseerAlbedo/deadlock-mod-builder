//! Materials whose pictures hold the same bytes share one staged picture, so
//! the compiler makes one texture for them and the mod holds it once.
use deadlock_core::CancellationToken;
use deadlock_materials::*;
use deadlock_project::customization::Customization;
use std::{collections::BTreeSet, fs, path::Path};

fn plans(entries: &[(&str, &str, &Path)]) -> Plans {
    let mut value = serde_json::Map::new();
    for (material, channel, source) in entries {
        value.insert(
            (*material).into(),
            serde_json::json!({"confirmed": true, "preset": "generic", "textures": {*channel: source}}),
        );
    }
    serde_json::from_value(value.into()).unwrap()
}
fn reference(content: &Path, material: &str) -> Vec<String> {
    texture_references(&fs::read_to_string(content.join(material)).unwrap())
}
fn staged(content: &Path) -> BTreeSet<String> {
    fs::read_dir(content.join("models/test/textures/builder"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn materials_with_pictures_of_the_same_bytes_share_one_staged_picture() {
    let temp = tempfile::tempdir().unwrap();
    // As preparation writes them: one file per material, two of them the same picture.
    let pictures = temp.path().join("pictures");
    fs::create_dir_all(&pictures).unwrap();
    let a = pictures.join("first_1111_color_aaaaaaaaaaaa.png");
    let b = pictures.join("second_2222_color_aaaaaaaaaaaa.png");
    let c = pictures.join("third_3333_color_bbbbbbbbbbbb.png");
    fs::write(&a, b"the same picture").unwrap();
    fs::write(&b, b"the same picture").unwrap();
    fs::write(&c, b"another picture").unwrap();
    let content = temp.path().join("content");
    let plans = plans(&[
        ("models/test/first.vmat", "color", &a),
        ("models/test/second.vmat", "color", &b),
        ("models/test/third.vmat", "color", &c),
    ]);
    generate(&plans, &content, "models/test", &CancellationToken::new()).unwrap();
    let first = reference(&content, "models/test/first.vmat");
    assert_eq!(first, reference(&content, "models/test/second.vmat"));
    assert_ne!(first, reference(&content, "models/test/third.vmat"));
    assert_eq!(staged(&content).len(), 2, "{:?}", staged(&content));
    assert_eq!(fs::read(content.join(&first[0])).unwrap(), b"the same picture");
    // The name comes from the bytes alone: no material's or file's name in it.
    let name = Path::new(&first[0]).file_name().unwrap().to_string_lossy().into_owned();
    assert!(!name.contains("first") && !name.contains("second") && !name.contains("aaaa"), "{name}");
    assert!(name.ends_with(".png"), "{name}");
}

#[test]
fn the_shared_name_is_the_same_from_build_to_build_and_follows_the_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("one.png");
    let b = temp.path().join("two.PNG");
    fs::write(&a, b"picture bytes").unwrap();
    fs::write(&b, b"picture bytes").unwrap();
    let cancel = CancellationToken::new();
    // Another set of materials and another order of the same picture.
    let first = temp.path().join("first");
    generate(&plans(&[("models/test/x.vmat", "color", &a)]), &first, "models/test", &cancel).unwrap();
    let second = temp.path().join("second");
    generate(
        &plans(&[("models/test/a.vmat", "color", &b), ("models/test/y.vmat", "color", &a)]),
        &second,
        "models/test",
        &cancel,
    )
    .unwrap();
    let name = reference(&first, "models/test/x.vmat");
    assert_eq!(name, reference(&second, "models/test/a.vmat"));
    assert_eq!(name, reference(&second, "models/test/y.vmat"));
    // Other bytes under the same file name: another staged picture.
    fs::write(&a, b"changed picture").unwrap();
    let third = temp.path().join("third");
    generate(&plans(&[("models/test/x.vmat", "color", &a)]), &third, "models/test", &cancel).unwrap();
    assert_ne!(name, reference(&third, "models/test/x.vmat"));
}

#[test]
fn one_picture_in_two_channels_is_staged_once_and_referenced_by_each() {
    // The compiler names each texture it makes after the picture AND its
    // settings, so a base color and a normal map of the same picture stay two
    // textures; staging only stops making a copy per material.
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a.png");
    fs::write(&a, b"picture").unwrap();
    let content = temp.path().join("content");
    generate(
        &plans(&[("models/test/c.vmat", "color", &a), ("models/test/n.vmat", "normal", &a)]),
        &content,
        "models/test",
        &CancellationToken::new(),
    )
    .unwrap();
    let color = fs::read_to_string(content.join("models/test/c.vmat")).unwrap();
    let normal = fs::read_to_string(content.join("models/test/n.vmat")).unwrap();
    let path = &reference(&content, "models/test/c.vmat")[0];
    assert!(color.contains(&format!("\"TextureColor1\"\t\"{path}\"")), "{color}");
    assert!(normal.contains(&format!("\"TextureNormal1\"\t\"{path}\"")), "{normal}");
    assert_eq!(staged(&content).len(), 1);
}

#[test]
fn a_colour_change_on_one_material_leaves_the_shared_picture_of_the_others_alone() {
    let temp = tempfile::tempdir().unwrap();
    let pictures = temp.path().join("pictures");
    fs::create_dir_all(&pictures).unwrap();
    let mut image = image::RgbaImage::new(4, 4);
    image.pixels_mut().for_each(|p| *p = image::Rgba([200, 40, 40, 255]));
    let a = pictures.join("a.png");
    let b = pictures.join("b.png");
    image.save(&a).unwrap();
    fs::copy(&a, &b).unwrap();
    let content = temp.path().join("content");
    let plans = plans(&[("models/test/a.vmat", "color", &a), ("models/test/b.vmat", "color", &b)]);
    let cancel = CancellationToken::new();
    generate(&plans, &content, "models/test", &cancel).unwrap();
    let shared = reference(&content, "models/test/a.vmat")[0].clone();
    let before = fs::read(content.join(&shared)).unwrap();
    let state: Customization = serde_json::from_value(serde_json::json!({"enabled":true,"appearance":{"enabled":true,"materials":[{"target":"models/test/a.vmat","hue":120}]}})).unwrap();
    assert_eq!(patch_materials(&content, &plans, &state, &cancel).unwrap(), ["models/test/a.vmat"]);
    let adjusted = reference(&content, "models/test/a.vmat")[0].clone();
    assert_ne!(adjusted, shared, "the changed material draws its own copy");
    assert_eq!(reference(&content, "models/test/b.vmat"), [shared.clone()]);
    assert_eq!(fs::read(content.join(&shared)).unwrap(), before, "the shared picture is unchanged");
}

#[test]
fn the_least_compiled_size_counts_a_shared_picture_once_per_way_it_is_used() {
    let temp = tempfile::tempdir().unwrap();
    let pictures = temp.path().join("pictures");
    fs::create_dir_all(&pictures).unwrap();
    let big = pictures.join("big.png");
    let copy = pictures.join("copy_of_big.png");
    let small = pictures.join("small.png");
    image::RgbaImage::new(64, 32).save(&big).unwrap();
    fs::copy(&big, &copy).unwrap();
    image::RgbaImage::new(8, 8).save(&small).unwrap();
    let content = temp.path().join("content");
    let materials = [
        ("models/test/a.vmat", "color", big.as_path()),
        ("models/test/b.vmat", "color", copy.as_path()),
        ("models/test/c.vmat", "normal", big.as_path()),
        ("models/test/d.vmat", "roughness", small.as_path()),
    ];
    let names: Vec<String> = materials.iter().map(|m| m.0.to_owned()).collect();
    let cancel = CancellationToken::new();
    generate(&plans(&materials), &content, "models/test", &cancel).unwrap();
    let floor = compiled_texture_floor(&content, &names, &cancel).unwrap();
    let color = least_compiled_bytes("TextureColor1", 64, 32);
    assert_eq!(floor.bytes, color + least_compiled_bytes("TextureNormal1", 64, 32) + least_compiled_bytes("TextureRoughness1", 8, 8));
    assert_eq!(floor.pictures.len(), 3);
    let shared = floor.pictures.iter().find(|p| p.parameter == "TextureColor1").unwrap();
    assert_eq!((shared.width, shared.height, shared.bytes), (64, 32, color));
    assert_eq!(shared.materials, ["models/test/a.vmat", "models/test/b.vmat"]);
    // A material that is missing or not a flat layer is left out, never an error.
    fs::write(content.join("models/test/d.vmat"), "not a layer").unwrap();
    let names = [names, vec!["models/test/missing.vmat".into()]].concat();
    assert_eq!(compiled_texture_floor(&content, &names, &cancel).unwrap().pictures.len(), 2);
}

#[test]
fn a_material_cached_under_its_old_picture_name_is_not_restored() {
    // A build before sharing staged a copy per material under another name, so
    // the material's text and its cache key differ: nothing cached by it is
    // restored, and the material is compiled again with the shared picture.
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("body_1111_color_aaaaaaaaaaaa.png");
    fs::write(&source, b"picture").unwrap();
    let content = temp.path().join("content");
    let cancel = CancellationToken::new();
    let compiler = temp.path().join("bin/resourcecompiler.exe");
    fs::create_dir_all(compiler.parent().unwrap()).unwrap();
    fs::write(&compiler, "compiler").unwrap();
    let csdk = temp.path().join("csdk");
    fs::create_dir_all(csdk.join("game/core")).unwrap();
    let material = "models/test/body.vmat";
    // The earlier build's material: the staged name made from the file's path.
    let old = "models/test/textures/builder/0123456789_body_1111_color_aaaaaaaaaaaa.png";
    fs::create_dir_all(content.join("models/test/textures/builder")).unwrap();
    fs::write(content.join(old), b"picture").unwrap();
    fs::write(content.join(material), format!("\"Layer0\"\n{{\n\t\"TextureColor1\"\t\"{old}\"\n}}\n")).unwrap();
    let earlier = plan_cache(material, &content, &compiler, &csdk, &cancel).unwrap();
    generate(&plans(&[(material, "color", &source)]), &content, "models/test", &cancel).unwrap();
    let now = plan_cache(material, &content, &compiler, &csdk, &cancel).unwrap();
    assert_ne!(reference(&content, material), [old.to_owned()]);
    assert_ne!(earlier.key, now.key);
}
