//! Renamed shop items through the real asset-only build while the items file
//! is on: the package holds no names file (the app applies the names through
//! its items file) and installs. On a made-up names folder beside the hero
//! fixture.
use deadlock_components::item_names;
use deadlock_core::{
    process::{Runner, RunnerOptions},
    safety, CancellationToken, TimingRecorder,
};
use deadlock_pipeline::{build::BuildService, inspect::ModelPipeline};
use deadlock_project::{item_names::ItemNameRow, Project, Settings};
use deadlock_vpk::{write_vpk, Vpk};
use std::{fs, path::Path};

const ENGLISH: &str = "resource/localization/citadel_gc_mod_names/citadel_gc_mod_names_english.txt";
const GERMAN: &str = "resource/localization/citadel_gc_mod_names/citadel_gc_mod_names_german.txt";

/// A made-up names file: an item with a search token and a buff name, and a plain item.
fn names(language: &str, rite: &str, plain: &str) -> String {
    format!(
        "\u{feff}\"lang\"\r\n{{\r\n\t\"Language\"\t\t\"{language}\"\r\n\t\"Tokens\"\r\n\t{{\r\n\t\t\"upgrade_sample_rite\"\t\t\"{rite}\"\r\n\t\t\"upgrade_sample_rite_search\"\t\"{rite} SR\"\r\n\t\t\"modifier_sample_regen\"\t\"{rite}\"\r\n\t\t\"upgrade_plain_item\"\t\"{plain}\"\r\n\t}}\r\n}}\r\n"
    )
}
struct World {
    temp: tempfile::TempDir,
    settings: Settings,
    token: CancellationToken,
    runner: Runner,
}
fn world() -> World {
    let temp = tempfile::tempdir().unwrap();
    let token = CancellationToken::new();
    let tree = temp.path().join("game-source");
    let base = Vpk::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../deadlock-components/tests/fixtures/components_dir.vpk")).unwrap();
    let mut paths = vec![];
    for entry in base.entries.values() {
        safety::atomic_write(&tree.join(&entry.path), base.read(&entry.path).unwrap()).unwrap();
        paths.push(entry.path.clone());
    }
    // The writer refuses the game's own name: written as another number and renamed.
    let pak = temp.path().join("deadlock/game/citadel/pak01_dir.vpk");
    fs::create_dir_all(pak.parent().unwrap()).unwrap();
    let spare = pak.with_file_name("pak42_dir.vpk");
    write_vpk(&tree, &paths, &spare, None, 2, &mut || Ok(())).unwrap();
    fs::rename(&spare, &pak).unwrap();
    let folder = item_names::folder(&pak);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("citadel_gc_mod_names_english.txt"), names("English", "Sample Rite", "Plain Item")).unwrap();
    fs::write(folder.join("citadel_gc_mod_names_german.txt"), names("German", "Probe Ritus", "Schlichtes Ding")).unwrap();
    fs::write(folder.join("citadel_gc_mod_names_danish.txt"), "\u{feff}\"lang\"\r\n{\r\n\t\"Tokens\"\r\n\t{\r\n\t}\r\n}\r\n").unwrap();
    let mut settings = Settings::default();
    settings.workspace = temp.path().join("workspace").display().to_string();
    settings.deadlock = temp.path().join("deadlock").display().to_string();
    settings.pak = pak.display().to_string();
    fs::create_dir_all(Path::new(&settings.deadlock).join("game/citadel/addons")).unwrap();
    let runner = Runner::new(temp.path().join("logs"), token.clone(), RunnerOptions::default()).unwrap();
    World { temp, settings, token, runner }
}
fn row(item: &str, name: &str) -> ItemNameRow {
    ItemNameRow { item: item.into(), enabled: true, name: name.into() }
}
fn project() -> Project {
    let mut project = Project::default();
    project.original_model = "models/heroes_staging/hornet_v3/hornet.vmdl".into();
    project.install = false;
    project.customization.enabled = Some(true);
    project.customization.model_enabled = Some(false);
    project.customization.item_names = Some(vec![row("upgrade_sample_rite", "New Rite"), row("upgrade_plain_item", "Plainer")]);
    project
}

#[test]
fn renamed_items_alone_build_a_mod_without_names_files() {
    let w = world();
    let clock = TimingRecorder::new("item names build");
    let service = BuildService {
        model: ModelPipeline { settings: &w.settings, runner: &w.runner, cancel: &w.token, clock: &clock, log: &|_| {}, reader_root: w.temp.path() },
    };
    let mut project = project();
    let output = service.build(&mut project, false, false).unwrap().vpk.unwrap();
    let built = Vpk::open(&output).unwrap();
    let paths: Vec<&String> = built.entries.keys().collect();
    assert!(!paths.iter().any(|p| p.as_str() == ENGLISH || p.as_str() == GERMAN), "no names file in the mod: {paths:?}");
    assert!(paths.iter().all(|p| p.starts_with("resource/deadlock_mod_builder/")), "only the note: {paths:?}");
    drop(built);
    let manifest = service.read_manifest(&project).unwrap().customization.unwrap();
    assert!(manifest.item_names.files.is_empty());
    service.install(&mut project, &output, false).unwrap();
    let installed = Path::new(&w.settings.deadlock).join("game/citadel/addons").join(output.file_name().unwrap());
    assert_eq!(fs::read(&installed).unwrap(), fs::read(&output).unwrap());
}
