//! A file chosen in a field is given to the page in its ordinary spelling, as a check of the model names it. A project
//! opened in an earlier version can hold the long Windows spelling of one: the pages take both as the same file. `src/preparation/chosenFilePaths.test.ts` reads the same file.
#![cfg(windows)]
use deadlock_core::safety::plain_path;
use deadlock_desktop::intake::{validate_asset_path, AssetKind};
use deadlock_project::asset_paths;
use std::path::Path;

#[derive(serde::Deserialize)]
struct Pair {
    chosen: String,
    checked: String,
}

#[test]
fn a_chosen_file_is_spelled_as_the_checked_one() {
    let pairs: Vec<Pair> = serde_json::from_str(include_str!("fixtures/chosen-file-paths.json")).unwrap();
    for pair in &pairs {
        assert_eq!(plain_path(Path::new(&pair.chosen)), Path::new(&pair.checked));
    }
    let temp = tempfile::tempdir().unwrap();
    // Each kind of file and folder that has a field, also when its long spelling was typed or kept.
    for (name, kind) in [
        ("Gun.fbx", AssetKind::Weapon), ("Coat.blend", AssetKind::Garment), ("Hat.glb", AssetKind::Prop), ("Skin.png", AssetKind::Texture), ("Icon.png", AssetKind::Icon),
        ("Name.svg", AssetKind::VectorPicture), ("Wave.vnmclip_c", AssetKind::Animation), ("Spark.vpcf_c", AssetKind::Effect), ("Shot.wav", AssetKind::Audio),
        ("Cloth.vmdl_c", AssetKind::Physics), ("Gun.dmb.json", AssetKind::VariantProject), ("", AssetKind::TextureDirectory),
    ] {
        let file = temp.path().join(name);
        if !name.is_empty() {
            std::fs::write(&file, b"sample").unwrap();
        }
        let long = file.canonicalize().unwrap();
        assert!(long.to_str().unwrap().starts_with(r"\\?\"));
        for given in [&file, &long] {
            let chosen = validate_asset_path(given, kind).unwrap();
            assert_eq!(Path::new(&chosen), plain_path(&long), "{kind:?}");
            assert_eq!(asset_paths::resolve(&file).unwrap(), Path::new(&chosen), "{kind:?}");
        }
    }
    // A file in a folder whose path is longer than Windows' own programs take is opened by the ordinary spelling too.
    let deep = temp.path().join("a folder with a long name ".repeat(4).trim()).join("another with a long name ".repeat(6).trim()).join("and one more ".repeat(5).trim());
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(deep.join("Gun.fbx"), b"sample").unwrap();
    let chosen = validate_asset_path(&deep.join("Gun.fbx"), AssetKind::Weapon).unwrap();
    assert!(chosen.len() > 260 && !chosen.starts_with(r"\\?\"), "{chosen}");
    assert_eq!(std::fs::read(&chosen).unwrap(), b"sample");
}

/// The included cloth reference is selected in the app's own folder, which the installed app holds in its
/// long Windows spelling; a project opened again holds the ordinary one, and Analyze always gives the long one.
/// `src/cloth/includedSetup.test.ts` reads the same file.
#[test]
fn the_included_cloth_reference_is_spelled_as_the_pages_are_told() {
    #[derive(serde::Deserialize)]
    struct Spelled {
        selected: String,
        opened: String,
        analyzed: String,
    }
    let told: Spelled = serde_json::from_str(include_str!("fixtures/included-cloth-paths.json")).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let app_folder = temp.path().canonicalize().unwrap();
    // As in the fixture, below the app's folder.
    let below = |path: &str, folder: &Path| path.strip_prefix(folder.to_str().unwrap()).unwrap_or_else(|| panic!("{path}")).to_owned();
    let selected = app_folder.join("physics-references/Included/cloth.vmdl_c");
    std::fs::create_dir_all(selected.parent().unwrap()).unwrap();
    std::fs::write(&selected, b"sample").unwrap();
    let selected = selected.to_str().unwrap();
    assert_eq!(below(selected, &app_folder), below(&told.selected, Path::new(r"\\?\C:\App")));

    let mut project = deadlock_project::Project::default();
    project.original_model = "models/heroes/sample/sample.vmdl".into();
    project.customization =
        serde_json::from_value(serde_json::json!({"enabled": true, "model_enabled": true, "physics": {"enabled": true, "source": selected, "hero_path": project.original_model}})).unwrap();
    let app = deadlock_desktop::app::Application::new(temp.path().join("state")).unwrap();
    let file = temp.path().join("Sample.dmb.json");
    let saved = app.save_project(&file, project.clone()).unwrap().project;
    let opened = app.open_project(&file).unwrap().project;
    let source = |held: &deadlock_project::Project| held.customization.physics.as_ref().unwrap().source.clone().unwrap();
    assert_eq!(source(&saved), selected);
    assert_eq!(below(&source(&opened), &plain_path(&app_folder)), below(&told.opened, Path::new(r"C:\App")));
    for held in [&project, &saved, &opened] {
        let analyzed = deadlock_pipeline::motion::selection(held).unwrap().unwrap();
        assert_eq!(below(analyzed.to_str().unwrap(), &app_folder), below(&told.analyzed, Path::new(r"\\?\C:\App")));
    }
}
