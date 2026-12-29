use deadlock_core::{safety, CancellationToken, TimingStatus};
use deadlock_desktop::app::Application;
use deadlock_project::{Project, Settings};
use std::path::{Path, PathBuf};
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("crates/deadlock-components/tests/fixtures/icons")
        .join(name)
}

#[test]
fn preview_command_returns_real_bounded_png_and_measured_steps() {
    let temp = tempfile::tempdir().unwrap();
    let app = Application::new(temp.path().join("state")).unwrap();
    let png = app.preview_image(&fixture("oriented.jpg"), 10).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    let (image, _) =
        deadlock_components::icons::decode_image(&png, &CancellationToken::new()).unwrap();
    assert_eq!(image.dimensions(), (7, 10));
    let times = app.get_timings().unwrap();
    assert_eq!(times.status, TimingStatus::Succeeded);
    assert!(times
        .steps
        .iter()
        .any(|s| s.name == "Decode, orient and resize thumbnail" && s.inclusive_ns > 0));
    assert!(app.preview_image(&fixture("source.png"), 4096).is_err());
    assert!(!app.is_busy());
    assert_eq!(app.get_timings().unwrap().status, TimingStatus::Failed);
}

#[test]
fn a_refused_preview_is_answered_from_memory_until_the_file_changes() {
    let temp = tempfile::tempdir().unwrap();
    let app = Application::new(temp.path().join("state")).unwrap();
    let image = temp.path().join("broken.png");
    std::fs::write(&image, b"\x89PNG\r\n\x1a\nnot a picture").unwrap();
    let first = app.preview_image(&image, 256).unwrap_err();
    assert!(first.message.contains("broken.png"), "the refusal names the file: {}", first.message);
    let run = app.get_timings().unwrap().run_id;
    // Asked again unchanged: the same answer, and no new operation ran.
    let again = app.preview_image(&image, 256).unwrap_err();
    assert_eq!(again.message, first.message);
    assert_eq!(app.get_timings().unwrap().run_id, run);
    // A size out of range is refused for the request and never remembered for the file.
    let good = temp.path().join("good.png");
    std::fs::copy(fixture("source.png"), &good).unwrap();
    assert!(app.preview_image(&good, 4096).is_err());
    assert!(app.preview_image(&good, 64).is_ok());
    // A changed file is decoded again.
    std::fs::copy(fixture("source.png"), &image).unwrap();
    assert!(app.preview_image(&image, 64).is_ok());
    assert_ne!(app.get_timings().unwrap().run_id, run);
}

#[test]
fn catalog_uses_current_game_vpk_and_reports_unavailable_optional_animation_without_guessing() {
    let temp = tempfile::tempdir().unwrap();
    let app = Application::new(temp.path().join("state")).unwrap();
    let tree = temp.path().join("tree");
    let hero = "models/heroes_staging/hornet_v3/hornet.vmdl_c";
    let icon = "panorama/images/heroes/vindicta_png.vtex_c";
    // Empty typed-resource stand-in is intentional: the catalog must retain an
    // explicit animation-unavailable reason while discovering a valid image.
    safety::atomic_write(&tree.join(hero), b"not a model").unwrap();
    safety::atomic_write(
        &tree.join(icon),
        &std::fs::read(fixture("embedded.vtex_c")).unwrap(),
    )
    .unwrap();
    let pak = temp.path().join("pak18_dir.vpk");
    deadlock_vpk::write_vpk(
        &tree,
        &[hero.into(), icon.into()],
        &pak,
        None,
        2,
        &mut || Ok(()),
    )
    .unwrap();
    let mut settings = Settings::default();
    settings.pak = pak.display().to_string();
    app.save_settings(&settings).unwrap();
    let mut project = Project::default();
    project.original_model = hero.into();
    let catalog = app.discover_components(project.clone()).unwrap();
    assert_eq!(catalog.icons.len(), 1);
    assert_eq!(catalog.icons[0].target, icon);
    assert!(catalog.icons[0].supported);
    assert!(catalog.animation_unavailable.is_some());
    assert!(app.discover_variants(project.clone()).unwrap().is_empty());
    project.original_model = "models/heroes/haze/haze.vmdl".into();
    assert!(app.discover_components(project).is_err());
}

#[cfg(unix)]
#[test]
fn thumbnail_input_does_not_follow_symlinks() {
    let temp = tempfile::tempdir().unwrap();
    let link = temp.path().join("link.png");
    std::os::unix::fs::symlink(fixture("source.png"), &link).unwrap();
    let app = Application::new(temp.path().join("state")).unwrap();
    assert!(app.preview_image(&link, 64).is_err());
}

#[test]
fn extras_previews_are_real_read_only_and_bound_to_the_current_character_catalog() {
    use deadlock_desktop::catalogs::ExtraPreviewRequest;
    let temp = tempfile::tempdir().unwrap();
    let app = Application::new(temp.path().join("state")).unwrap();
    let tree=temp.path().join("tree");
    let hero="models/heroes_staging/hornet_v3/hornet.vmdl_c";
    let icon="panorama/images/heroes/vindicta_png.vtex_c";
    let sound="sounds/heroes/hornet/voice.vsnd_c";
    let effect="particles/heroes/hornet/card.vpcf_c";
    let root=fixture("source.png").parent().unwrap().parent().unwrap().to_path_buf();
    for (target,raw) in [(hero,deadlock_vpk::Vpk::open(root.join("components_dir.vpk")).unwrap().read(hero).unwrap()),(icon,std::fs::read(fixture("embedded.vtex_c")).unwrap()),(sound,std::fs::read(root.join("sound-data.bin")).unwrap()),(effect,std::fs::read(root.join("particle.bin")).unwrap())]{safety::atomic_write(&tree.join(target),&raw).unwrap();}
    let pak=temp.path().join("pak18_dir.vpk");
    deadlock_vpk::write_vpk(&tree,&[hero.into(),icon.into(),sound.into(),effect.into()],&pak,None,2,&mut||Ok(())).unwrap();
    let settings=Settings{pak:pak.display().to_string(),..Default::default()};app.save_settings(&settings).unwrap();
    let mut project=Project::default();project.original_model=hero.into();
    let catalog=app.discover_extras(project).unwrap();assert!(!catalog.includes_animations);assert!(catalog.animations.is_empty());
    let before=serde_json::to_value(app.get_timings().unwrap()).unwrap();let original_pak=std::fs::read(&pak).unwrap();
    let make=|target:&str,kind:&str|ExtraPreviewRequest{hero_path:hero.into(),target:target.into(),kind:kind.into(),source:None,fit:None,audio_fit:None,max_dimension:Some(64),name_layout:None,name_area:None};
    let unpack=|raw:Vec<u8>|{let len=u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;let head:serde_json::Value=serde_json::from_slice(&raw[4..4+len]).unwrap();(head,raw[4+len..].to_vec())};
    let (head,png)=unpack(app.preview_extra(make(icon,"icons")).unwrap());assert_eq!(head["mime_type"],"image/png");assert!(png.starts_with(b"\x89PNG"));
    let (head,wave)=unpack(app.preview_extra(make(sound,"audio")).unwrap());assert_eq!(head["mime_type"],"audio/wav");assert_eq!(&wave[..4],b"RIFF");
    let (head,data)=unpack(app.preview_extra(make(effect,"effects")).unwrap());assert!(data.is_empty());assert!(head["details"]["groups"].is_object());
    let mut replacement=make(sound,"audio");replacement.source=Some(root.join("samples.wav").display().to_string());replacement.audio_fit=Some("pad".into());let (_,wave)=unpack(app.preview_extra(replacement).unwrap());assert_eq!(&wave[..4],b"RIFF");
    assert!(!app.is_busy());assert_eq!(serde_json::to_value(app.get_timings().unwrap()).unwrap(),before);assert_eq!(std::fs::read(&pak).unwrap(),original_pak);
    assert!(app.preview_extra(make(icon,"audio")).is_err());assert!(app.preview_extra(make("panorama/images/other.vtex_c","icons")).is_err());
    let mut other=make(icon,"icons");other.hero_path="models/heroes_wip/wraith/wraith.vmdl".into();assert!(app.preview_extra(other).is_err());
    app.save_settings(&Settings{pak:temp.path().join("other_dir.vpk").display().to_string(),..settings}).unwrap();assert!(app.preview_extra(make(icon,"icons")).is_err());
}

#[test]
fn file_stamps_follow_the_preview_image_path_rule() {
    use deadlock_desktop::catalogs::file_stamps;
    let temp = tempfile::tempdir().unwrap();
    let image = temp.path().join("color.png");
    std::fs::copy(fixture("source.png"), &image).unwrap();
    let text = temp.path().join("notes.txt");
    std::fs::write(&text, b"not an image").unwrap();
    let stamps = file_stamps(&[image.clone(), temp.path().join("missing.png"), text, temp.path().to_path_buf()]);
    let first = stamps[0].expect("a readable PNG has a stamp");
    assert_eq!(first.len, std::fs::metadata(&image).unwrap().len());
    assert!(first.modified_ms > 0);
    // Paths preview_image would refuse have none: missing, not an image, a folder.
    assert_eq!(&stamps[1..], &[None, None, None]);
    // Another kind of file has its own endings: a model file is no picture, a picture no model file.
    let model = temp.path().join("object.glb");
    std::fs::write(&model, b"glTF").unwrap();
    assert_eq!(file_stamps(&[model.clone()]), [None]);
    let of = |path: &std::path::Path| deadlock_desktop::catalogs::file_stamps_of(&[path.to_path_buf()], deadlock_desktop::intake::AssetKind::Prop, None)[0];
    assert_eq!(of(&model).unwrap().len, 4);
    assert_eq!(of(&image), None);
    // The page's word for it, and every ending an object's file may have.
    assert!(matches!(serde_json::from_str("\"prop\"").unwrap(), deadlock_desktop::intake::AssetKind::Prop));
    for ending in ["blend", "fbx", "gltf"] {
        let other = model.with_extension(ending);
        std::fs::copy(&model, &other).unwrap();
        assert_eq!(of(&other).unwrap().len, 4, "{ending}");
    }
    // A glTF is stamped with the files it names: each changed, gone or back is another stamp, the same again the same one.
    let (object, data, skin) = (temp.path().join("wand.gltf"), temp.path().join("wand 1.bin"), temp.path().join("skin.png"));
    std::fs::write(&object, br#"{"buffers":[{"uri":"wand%201.bin"},{"uri":"data:,AAAA"}],"images":[{"uri":"skin.png"}]}"#).unwrap();
    let at = |file: &std::path::Path, content: &[u8], seconds: u64| {
        std::fs::write(file, content).unwrap();
        std::fs::File::options().write(true).open(file).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds)).unwrap();
    };
    at(&data, b"shapes", 1_000);
    at(&skin, b"skin", 1_000);
    let whole = of(&object).unwrap();
    assert_eq!(whole.len, std::fs::metadata(&object).unwrap().len() + 10);
    assert!(whole.modified_ms < 1 << 53, "a number of the page holds it exactly");
    at(&temp.path().join("other.bin"), b"not named", 2_000);
    assert_eq!(of(&object), Some(whole));
    for (file, content) in [(&data, &b"shapes"[..]), (&skin, b"skin")] {
        // Another file copied over it, here an older one of the same size; then none at all.
        at(file, content, 500);
        let older = of(&object).unwrap();
        std::fs::remove_file(file).unwrap();
        let gone = of(&object).unwrap();
        at(file, content, 1_000);
        assert!(older != whole && gone != whole && gone != older, "{}", file.display());
        assert_eq!(of(&object), Some(whole));
    }
    // A rewritten file gets a different stamp.
    std::fs::write(&image, b"\x89PNG\r\n\x1a\nchanged").unwrap();
    assert_ne!(file_stamps(&[image])[0], Some(first));
}
