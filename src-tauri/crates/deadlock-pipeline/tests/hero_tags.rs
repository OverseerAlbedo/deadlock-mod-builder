//! The hero's tags through the real asset-only build: the package carries no
//! hero text, only a small marker file when nothing else is built; the manifest
//! keeps the rows and keys, and the install hands the values to the app before
//! the copy. On a made-up text folder and hero definitions beside the hero fixture.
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
fn hero_tags_build_without_hero_text_and_hand_their_values_to_the_install() {
    use deadlock_pipeline::shared_package::{self, HeroValues, InstallValues};
    use std::{cell::RefCell, rc::Rc};
    let w = world();
    let clock = TimingRecorder::new("hero tags build");
    let service = BuildService {
        model: ModelPipeline { settings: &w.settings, runner: &w.runner, cancel: &w.token, clock: &clock, log: &|_| {}, reader_root: w.temp.path() },
    };
    let mut project = project();
    let output = service.build(&mut project, false, false).unwrap().vpk.unwrap();
    let built = Vpk::open(&output).unwrap();
    let marker = hero_tags::project_marker(&project.id);
    assert_eq!(built.entries.keys().collect::<Vec<_>>(), [&marker], "only the project's small marker file, no hero text");
    drop(built); // an open archive denies the rebuild below its write
    let manifest = service.read_manifest(&project).unwrap().customization.unwrap();
    assert!(manifest.hero_tags.files.is_empty(), "the build packages no hero text");
    assert_eq!(manifest.hero_tags.rows, [row(1, "Renamed A"), row(3, "Renamed C")]);
    assert_eq!(manifest.hero_tags.keys, ["Citadel_Sample_HeroTag_1", "Citadel_Sample_HeroTag_2", "Citadel_Sample_HeroTag_3"]);
    assert!(manifest.original_resources.is_empty(), "the marker is not a game archive file");

    // Install: the values reach the app before the copy, with the installed file's identity.
    let seen: Rc<RefCell<Vec<(String, Vec<HeroValues>)>>> = Rc::default();
    let record = seen.clone();
    let hook: Rc<shared_package::BeforeCopy> = Rc::new(move |call: &InstallValues| {
        record.borrow_mut().push((call.identity.to_owned(), call.heroes.to_vec()));
        Ok(())
    });
    let installed = shared_package::with_before_copy(hook, || service.install(&mut project, &output, false)).unwrap();
    let keys = ["Citadel_Sample_HeroTag_1", "Citadel_Sample_HeroTag_2", "Citadel_Sample_HeroTag_3"].map(String::from);
    let values = vec![HeroValues { model: HERO.into(), keys, rows: vec![row(1, "Renamed A"), row(3, "Renamed C")], classes: vec![], colors: None, name_area: None }];
    assert_eq!(*seen.borrow(), [(deadlock_pipeline::mod_update::identity_of(&installed).unwrap(), values)]);
    // Values that cannot be saved stop the install before the addons folder is touched.
    fs::remove_file(&installed).unwrap();
    let refuse: Rc<shared_package::BeforeCopy> = Rc::new(|_: &InstallValues| Err(deadlock_core::CoreError::Integrity("values not saved".into())));
    let error = shared_package::with_before_copy(refuse, || service.install(&mut project, &output, false)).unwrap_err().to_string();
    assert!(error.contains("values not saved"), "{error}");
    assert!(!installed.exists());
    service.install(&mut project, &output, false).unwrap();
    // A slot that is taken, with replacing not allowed, stops the install before the values are saved:
    // nothing is written, so the app's record keeps no mark of a stopped install.
    let present = fs::read(&installed).unwrap();
    let saved: Rc<RefCell<u32>> = Rc::default();
    let counted = saved.clone();
    let hook: Rc<shared_package::BeforeCopy> = Rc::new(move |_: &InstallValues| {
        *counted.borrow_mut() += 1;
        Ok(())
    });
    let error = shared_package::with_before_copy(hook, || service.install(&mut project, &output, false)).unwrap_err().to_string();
    assert!(error.contains("and replacing it is not allowed"), "{error}");
    assert_eq!(*saved.borrow(), 0, "no values saved for an install that the taken slot stops");
    assert_eq!(fs::read(&installed).unwrap(), present, "the installed file is left as it was");

    // Another tag stops a reinstall: the package's saved project is checked first.
    let mut changed = project.clone();
    changed.customization.hero_tags = Some(vec![row(1, "Renamed B"), row(3, "Renamed C")]);
    let error = service.install(&mut changed, &output, true).unwrap_err().to_string();
    assert!(error.contains("The project changed since this mod was built") && error.contains(deadlock_pipeline::build::BUILD_AGAIN), "{error}");
    // A game update that changed a text file no longer stops it: the app's shared package is made from the current text.
    let folder = hero_tags::folder(Path::new(&w.settings.pak));
    fs::write(folder.join("citadel_heroes_german.txt"), text("German", ["Scharf", "Fliegend", "Neu"])).unwrap();
    // Replacing allowed, the taken slot is no stop: the values are saved once, as for a free slot.
    let replaced: Rc<RefCell<u32>> = Rc::default();
    let counted = replaced.clone();
    let hook: Rc<shared_package::BeforeCopy> = Rc::new(move |_: &InstallValues| {
        *counted.borrow_mut() += 1;
        Ok(())
    });
    shared_package::with_before_copy(hook, || service.install(&mut project, &output, true)).unwrap();
    assert_eq!(*replaced.borrow(), 1);
    // A build that installs hands the values over in the same way.
    project.install = true;
    let calls: Rc<RefCell<Vec<usize>>> = Rc::default();
    let count = calls.clone();
    let hook: Rc<shared_package::BeforeCopy> = Rc::new(move |call: &InstallValues| {
        count.borrow_mut().push(call.heroes.len());
        Ok(())
    });
    shared_package::with_before_copy(hook, || service.build(&mut project, true, true)).unwrap();
    assert_eq!(*calls.borrow(), [1]);
    project.install = false;
    // Switched off, the tags are not built: the extras are then empty and the build says so.
    project.customization.hero_tags = Some(vec![HeroTagRow { enabled: false, ..row(1, "Renamed A") }]);
    assert!(service.build(&mut project, true, false).is_err(), "nothing left to build");
}
