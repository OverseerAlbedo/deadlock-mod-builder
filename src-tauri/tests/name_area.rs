//! The hero's name area through the real asset-only build, the install and the
//! app's shared package, on made-up game files: a project with a name area and
//! nothing else builds a small marker file, its receipt keeps the area and the
//! hero's classes, the install hands them to the app, and the app's package
//! holds the game's name and select screen stylesheets with the area written in.
//! The app's switches apply it; with the switch closed (test builds only) the
//! area is refused. One test: the switch is shared by the whole process.
use deadlock_components::name_area;
use deadlock_components::name_pictures::{LOGO_STYLE, ROSTER_STYLE};
use deadlock_components::hero_tags;
use deadlock_core::{
    process::{Runner, RunnerOptions},
    safety, CancellationToken, TimingRecorder,
};
use deadlock_desktop::shared_tags;
use deadlock_pipeline::{build::BuildService, inspect::ModelPipeline, shared_package};
use deadlock_project::{name_area::NameArea, Project, Settings};
use deadlock_vpk::{write_vpk, Vpk};
use std::{fs, path::Path};

const HERO: &str = "models/heroes_staging/hornet_v3/hornet.vmdl";
const LOGO_TEXT: &str = "CitadelHeroLogo{flow-children: down;}#LogoImage{max-width: 600px;height: 160px;}.hero_other :not(.DisablePerHeroAdjustments) #LogoImage{height: 200px;}";
const ROSTER_TEXT: &str = "CitadelPopupRosterSelect{width: 100%;}#HeroInfo .HeroNameContainer #HeroLogo{vertical-align: center;max-width: 500px;}";

/// A compiled stylesheet laid out as the game's: RED2, DATA (four bytes, `00 00`, the text), SrMa.
fn compiled(text: &str) -> Vec<u8> {
    let mut data = vec![7, 7, 7, 7, 0, 0];
    data.extend(text.as_bytes());
    let blocks: [(&str, Vec<u8>); 3] = [("RED2", b"input".to_vec()), ("DATA", data), ("SrMa", b"map".to_vec())];
    let mut out = vec![0u8; 16];
    out[4..6].copy_from_slice(&12u16.to_le_bytes());
    out[8..12].copy_from_slice(&8u32.to_le_bytes());
    out[12..16].copy_from_slice(&3u32.to_le_bytes());
    out.resize(16 + 36, 0);
    for (i, (name, bytes)) in blocks.iter().enumerate() {
        out.resize((out.len() + 15) & !15, 0);
        let (start, at) = (out.len(), 16 + 12 * i);
        out.extend(bytes);
        out[at..at + 4].copy_from_slice(name.as_bytes());
        out[at + 4..at + 8].copy_from_slice(&((start - at - 4) as u32).to_le_bytes());
        out[at + 8..at + 12].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
    }
    let size = out.len() as u32;
    out[..4].copy_from_slice(&size.to_le_bytes());
    out
}

struct World {
    temp: tempfile::TempDir,
    settings: Settings,
    token: CancellationToken,
    runner: Runner,
}
/// The game: the hero fixture's archive with the hero's definition (class
/// `hero_sample`) and the two name stylesheets, and an empty addons folder.
fn world() -> World {
    let temp = tempfile::tempdir().unwrap();
    let token = CancellationToken::new();
    let tree = temp.path().join("game-source");
    let base = Vpk::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures/components_dir.vpk")).unwrap();
    let mut paths = vec![];
    for entry in base.entries.values() {
        safety::atomic_write(&tree.join(&entry.path), base.read(&entry.path).unwrap()).unwrap();
        paths.push(entry.path.clone());
    }
    let definitions = format!(r##"{{ hero_sample = {{ m_strModelName = "{HERO}" m_vecHeroTags = [ "#Citadel_Sample_HeroTag_1", "#Citadel_Sample_HeroTag_2", "#Citadel_Sample_HeroTag_3" ] }} }}"##);
    for (path, bytes) in [("scripts/heroes.vdata", definitions.into_bytes()), (LOGO_STYLE, compiled(LOGO_TEXT)), (ROSTER_STYLE, compiled(ROSTER_TEXT))] {
        safety::atomic_write(&tree.join(path), bytes).unwrap();
        paths.push(path.into());
    }
    // The writer refuses the game's own name: written as another number and renamed.
    let pak = temp.path().join("deadlock/game/citadel/pak01_dir.vpk");
    fs::create_dir_all(pak.parent().unwrap()).unwrap();
    let spare = pak.with_file_name("pak42_dir.vpk");
    write_vpk(&tree, &paths, &spare, None, 2, &mut || Ok(())).unwrap();
    fs::rename(&spare, &pak).unwrap();
    let mut settings = Settings::default();
    settings.workspace = temp.path().join("workspace").display().to_string();
    settings.deadlock = temp.path().join("deadlock").display().to_string();
    settings.pak = pak.display().to_string();
    fs::create_dir_all(Path::new(&settings.deadlock).join("game/citadel/addons")).unwrap();
    let runner = Runner::new(temp.path().join("logs"), token.clone(), RunnerOptions::default()).unwrap();
    World { temp, settings, token, runner }
}
fn area() -> NameArea {
    NameArea { height: Some(300), width: Some(580), bottom: Some(-40), left: Some(60) }
}
fn project() -> Project {
    let mut project = Project::default();
    project.original_model = HERO.into();
    project.install = false;
    project.vpk_number = 30;
    project.customization.enabled = Some(true);
    project.customization.model_enabled = Some(false);
    project.customization.name_area = Some(area());
    project
}

#[test]
fn a_name_area_built_alone_reaches_the_app_s_shared_package_and_follows_the_switch() {
    let result = std::panic::catch_unwind(a_name_area_built_alone);
    name_area::open_for_test(None);
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}
fn a_name_area_built_alone() {
    let w = world();
    let clock = TimingRecorder::new("name area build");
    let service = BuildService {
        model: ModelPipeline { settings: &w.settings, runner: &w.runner, cancel: &w.token, clock: &clock, log: &|_| {}, reader_root: w.temp.path() },
    };
    let mut project = project();

    // The switch closed: refused, with its plain sentence.
    name_area::open_for_test(Some(name_area::Switches { area: false }));
    let error = service.build(&mut project, false, false).unwrap_err().to_string();
    assert!(error.contains(name_area::SWITCHED_OFF), "{error}");

    // The app's own switches apply it.
    name_area::open_for_test(None);
    {
        // A build of the area only: the project's small marker file, nothing else.
        let output = service.build(&mut project, false, false).unwrap().vpk.unwrap();
        let built = Vpk::open(&output).unwrap();
        assert_eq!(built.entries.keys().collect::<Vec<_>>(), [&hero_tags::project_marker(&project.id)]);
        drop(built);
        let manifest = service.read_manifest(&project).unwrap().customization.unwrap();
        assert!(manifest.hero_tags.rows.is_empty() && manifest.hero_tags.colors.is_none());
        assert_eq!(manifest.hero_tags.name_area, Some(area()));
        assert_eq!(manifest.hero_tags.classes, ["hero_sample"]);

        // The install records the area with the hero's class, then the app's package carries it.
        let state = w.temp.path().join("state");
        fs::create_dir_all(&state).unwrap();
        let values_file = state.join(shared_tags::VALUES_FILE);
        let hook: std::rc::Rc<shared_package::BeforeCopy> = std::rc::Rc::new(move |call| shared_tags::record(&values_file, call));
        shared_package::with_before_copy(hook, || service.install(&mut project, &output, false)).unwrap();
        let stored = shared_tags::load(&state.join(shared_tags::VALUES_FILE)).unwrap();
        let heroes: Vec<_> = stored.values.values().flat_map(|v| v.entry.heroes.clone()).collect();
        assert_eq!(heroes.len(), 1);
        assert_eq!((heroes[0].classes.clone(), heroes[0].name_area, heroes[0].colors.clone(), heroes[0].rows.len()), (vec!["hero_sample".to_owned()], Some(area()), None, 0));
        let line = shared_tags::reconcile(&state, &w.settings, Ok(Default::default()), &w.token).unwrap();
        assert!(line.contains("name area"), "{line}");
        let addons = Path::new(&w.settings.deadlock).join("game/citadel/addons");
        let package = addons.join("pak02_dir.vpk");
        assert!(package.is_file(), "{line}");
        let shared = Vpk::open(&package).unwrap();
        let logo = name_area::style_text(&shared.read(LOGO_STYLE).unwrap()).unwrap();
        assert!(logo.ends_with(".hero_sample :not(.DisablePerHeroAdjustments) #LogoImage{height: 300px;max-width: 580px;margin-left: 60px;margin-bottom: -40px;}"), "{logo}");
        let roster = name_area::style_text(&shared.read(ROSTER_STYLE).unwrap()).unwrap();
        assert!(roster.contains("max-width: 500px;}.hero_sample #HeroInfo .HeroNameContainer #HeroLogo{max-width: 580px;}"), "{roster}");
        drop(shared);
        // The page's view: the game's area, the limits, and no other mod's while this project's shows.
        let state_of = |id: &str| deadlock_desktop::hero_tags::name_area_state(Path::new(&w.settings.pak), &state, HERO, id);
        let view = state_of(&project.id);
        assert!(view.open && view.reason.is_none() && view.other.is_none(), "{view:?}");
        assert_eq!(view.game, name_area::GameArea { height: 160, width: 500, bottom: 0, left: 0, space: 600, read: true, fade: None });
        assert_eq!(view.limits, deadlock_project::name_area::LIMITS);
        let source = stored.values.values().next().unwrap().entry.source.clone();
        assert_eq!(state_of("another-project").other, Some(source), "another project's page names the mod whose area shows");

        // Another maker's add-on with a lower number carrying the style file for the hero's name: the
        // game reads its copy, so Installed mods names it; a reconcile cannot place the package below it.
        let front = addons.join("pak01_dir.vpk");
        let stage = w.temp.path().join("front");
        safety::atomic_write(&stage.join(LOGO_STYLE), compiled(LOGO_TEXT)).unwrap();
        let spare = w.temp.path().join("pak42_dir.vpk");
        write_vpk(&stage, &[LOGO_STYLE.to_owned()], &spare, None, 2, &mut || Ok(())).unwrap();
        fs::rename(&spare, &front).unwrap();
        let found = shared_tags::check(&state, &w.settings, Ok(Default::default()));
        assert_eq!(found.area_lost_to, ["pak01_dir.vpk"], "{found:?}");
        let line = shared_tags::reconcile(&state, &w.settings, Ok(Default::default()), &w.token).unwrap();
        assert!(line.contains("pak01_dir.vpk") && line.contains("style file for the hero's name") && line.contains("name area"), "{line}");
        fs::remove_file(&front).unwrap();
        shared_tags::reconcile(&state, &w.settings, Ok(Default::default()), &w.token).unwrap();
        assert!(package.is_file() && shared_tags::check(&state, &w.settings, Ok(Default::default())).area_lost_to.is_empty());

        // Another area since the build stops a reinstall: build again.
        let mut changed = project.clone();
        changed.customization.name_area = Some(NameArea { left: None, ..area() });
        let error = service.install(&mut changed, &output, true).unwrap_err().to_string();
        assert!(error.contains(deadlock_pipeline::build::BUILD_AGAIN), "{error}");

        // With the switch closed the recorded area is not applied: the package goes.
        name_area::open_for_test(Some(name_area::Switches { area: false }));
        shared_tags::reconcile(&state, &w.settings, Ok(Default::default()), &w.token);
        assert!(!package.exists());
        assert!(!deadlock_desktop::hero_tags::name_area_state(Path::new(&w.settings.pak), &state, HERO, &project.id).open, "nothing shown with the switch off");
    }
}
