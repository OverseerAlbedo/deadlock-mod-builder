//! The hero's tags through the real asset-only build: the package holds the
//! whole heroes text file of every language with the hero's tags, the manifest
//! check binds it to the rows, and install refuses changed rows and a changed
//! game text. On a made-up text folder and hero definitions beside the hero fixture.
use deadlock_components::hero_tags;
use deadlock_core::{
    process::{Runner, RunnerOptions},
    safety, CancellationToken, TimingRecorder,
};
use deadlock_pipeline::{build::BuildService, inspect::ModelPipeline};
use deadlock_project::{hero_tags::HeroTagRow, Project, Settings};
use deadlock_vpk::{write_vpk, Vpk};
use std::{fs, path::Path};

const HERO: &str = "models/heroes_staging/hornet_v3/hornet.vmdl";
const ENGLISH: &str = "resource/localization/citadel_heroes/citadel_heroes_english.txt";
const GERMAN: &str = "resource/localization/citadel_heroes/citadel_heroes_german.txt";

/// A made-up heroes text file holding the hero's three tags and another text.
fn text(language: &str, tags: [&str; 3]) -> String {
    format!(
        "\u{feff}\"lang\"\r\n{{\r\n\t\"Language\"\t\t\"{language}\"\r\n\t\"Tokens\"\r\n\t{{\r\n\t\t\"citadel_ability_sample\"\t\"Sample\"\r\n\t\t\"Citadel_Sample_HeroTag_1\" \"{}\"\r\n\t\t\"Citadel_Sample_HeroTag_2\" \"{}\"\r\n\t\t\"Citadel_Sample_HeroTag_3\" \"{}\"\r\n\t}}\r\n}}\r\n",
        tags[0], tags[1], tags[2]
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
    // The hero's definition with its tag keys (the key word is not the model's folder name).
    let definitions = format!(r##"{{ hero_sample = {{ m_strModelName = "{HERO}" m_vecHeroTags = [ "#Citadel_Sample_HeroTag_1", "#Citadel_Sample_HeroTag_2", "#Citadel_Sample_HeroTag_3" ] }} }}"##);
    safety::atomic_write(&tree.join("scripts/heroes.vdata"), definitions.into_bytes()).unwrap();
    paths.push("scripts/heroes.vdata".into());
    // The writer refuses the game's own name: written as another number and renamed.
    let pak = temp.path().join("deadlock/game/citadel/pak01_dir.vpk");
    fs::create_dir_all(pak.parent().unwrap()).unwrap();
    let spare = pak.with_file_name("pak42_dir.vpk");
    write_vpk(&tree, &paths, &spare, None, 2, &mut || Ok(())).unwrap();
    fs::rename(&spare, &pak).unwrap();
    let folder = hero_tags::folder(&pak);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("citadel_heroes_english.txt"), text("English", ["Sniper", "Soaring", "One Shot Kill"])).unwrap();
    fs::write(folder.join("citadel_heroes_german.txt"), text("German", ["Scharf", "Fliegend", "Ein Schuss"])).unwrap();
    fs::write(folder.join("citadel_heroes_danish.txt"), "\u{feff}\"lang\"\r\n{\r\n\t\"Tokens\"\r\n\t{\r\n\t}\r\n}\r\n").unwrap();
    let mut settings = Settings::default();
    settings.workspace = temp.path().join("workspace").display().to_string();
    settings.deadlock = temp.path().join("deadlock").display().to_string();
    settings.pak = pak.display().to_string();
    fs::create_dir_all(Path::new(&settings.deadlock).join("game/citadel/addons")).unwrap();
    let runner = Runner::new(temp.path().join("logs"), token.clone(), RunnerOptions::default()).unwrap();
    World { temp, settings, token, runner }
}
fn row(slot: u8, text: &str) -> HeroTagRow {
    HeroTagRow { slot, enabled: true, text: text.into() }
}
fn project() -> Project {
    let mut project = Project::default();
    project.original_model = HERO.into();
    project.install = false;
    project.customization.enabled = Some(true);
    project.customization.model_enabled = Some(false);
    project.customization.hero_tags = Some(vec![row(1, "Renamed A"), row(3, "Renamed C")]);
    project
}

#[test]
fn hero_tags_build_as_whole_text_files_and_install_only_while_current() {
    let w = world();
    let clock = TimingRecorder::new("hero tags build");
    let service = BuildService {
        model: ModelPipeline { settings: &w.settings, runner: &w.runner, cancel: &w.token, clock: &clock, log: &|_| {}, reader_root: w.temp.path() },
    };
    let mut project = project();
    let output = service.build(&mut project, false, false).unwrap().vpk.unwrap();
    let built = Vpk::open(&output).unwrap();
    assert_eq!(built.entries.keys().collect::<Vec<_>>(), [ENGLISH, GERMAN], "the two languages with the tags, nothing else");
    assert_eq!(String::from_utf8(built.read(ENGLISH).unwrap()).unwrap(), text("English", ["Renamed A", "Soaring", "Renamed C"]));
    assert_eq!(String::from_utf8(built.read(GERMAN).unwrap()).unwrap(), text("German", ["Renamed A", "Fliegend", "Renamed C"]));
    drop(built); // an open archive denies the rebuild below its write
    let manifest = service.read_manifest(&project).unwrap().customization.unwrap();
    assert_eq!(manifest.hero_tags.files.len(), 2);
    assert_eq!(manifest.hero_tags.keys, ["Citadel_Sample_HeroTag_1", "Citadel_Sample_HeroTag_2", "Citadel_Sample_HeroTag_3"]);
    assert!(manifest.original_resources.is_empty(), "loose text files are not game archive files");
    assert!(serde_json::to_value(&manifest).unwrap().get("item_names").is_none());

    // Install, then another tag stops a reinstall.
    service.install(&mut project, &output, false).unwrap();
    let mut changed = project.clone();
    changed.customization.hero_tags = Some(vec![row(1, "Renamed B"), row(3, "Renamed C")]);
    // The package's saved project is checked first, so that is the sentence the user sees.
    let error = service.install(&mut changed, &output, true).unwrap_err().to_string();
    assert!(error.contains("saved project or component selection differs from the current project"), "{error}");
    // A game update that changed a text file: the install is refused, saying so.
    let folder = hero_tags::folder(Path::new(&w.settings.pak));
    fs::write(folder.join("citadel_heroes_german.txt"), text("German", ["Scharf", "Fliegend", "Neu"])).unwrap();
    let error = service.install(&mut project, &output, true).unwrap_err().to_string();
    assert!(error.contains(hero_tags::GAME_TEXT_CHANGED), "{error}");
    // Built again from the current files, it installs.
    let output = service.build(&mut project, true, false).unwrap().vpk.unwrap();
    service.install(&mut project, &output, true).unwrap();
    // Switched off, the tags are not built: the extras are then empty and the build says so.
    project.customization.hero_tags = Some(vec![HeroTagRow { enabled: false, ..row(1, "Renamed A") }]);
    assert!(service.build(&mut project, true, false).is_err(), "nothing left to build");
}
