//! The colours of the hero's tags and ability icons through the real asset-only
//! build, the install and the app's shared package, on made-up game files: a
//! project with colours and nothing else builds a small marker file, its
//! receipt keeps the colours and the hero's classes, the install hands them to
//! the app, and the app's package holds the game's stylesheets with them. With
//! the app's switches the colours are refused. One test: the switch is shared
//! by the whole process.
use deadlock_components::hero_styles::{self, ABILITIES_STYLE, BASE_STYLE, TAGS_STYLE};
use deadlock_components::hero_tags;
use deadlock_core::{
    process::{Runner, RunnerOptions},
    safety, CancellationToken, TimingRecorder,
};
use deadlock_desktop::shared_tags;
use deadlock_pipeline::{build::BuildService, inspect::ModelPipeline, shared_package};
use deadlock_project::{hero_colors::HeroColors, Project, Settings};
use deadlock_vpk::{write_vpk, Vpk};
use std::{fs, path::Path};

const HERO: &str = "models/heroes_staging/hornet_v3/hornet.vmdl";
const TAGS_TEXT: &str = "CitadelHeroTags .heroTag .tagBacker{background-color: black;}\n.hero_sample CitadelHeroTags .heroTag .tagBacker{background-color: sampleColor;box-shadow: 0px 0px 1px sampleColor;}\nCitadelHeroTags .heroTag Label{color: offWhite;}\n";
const ABILITIES_TEXT: &str = "CitadelHeroAbilities{opacity: 1;}\nCitadelHeroAbilities.hero_sample{wash-color: sampleColor;}\n";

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
fn text_of(raw: &[u8]) -> String {
    hero_styles::style_text(raw).unwrap().to_owned()
}

struct World {
    temp: tempfile::TempDir,
    settings: Settings,
    token: CancellationToken,
    runner: Runner,
}
/// The game: the hero fixture's archive with the hero's definition (class
/// `hero_sample`) and the two stylesheets, and an empty addons folder.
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
    for (path, bytes) in [("scripts/heroes.vdata", definitions.into_bytes()), (TAGS_STYLE, compiled(TAGS_TEXT)), (ABILITIES_STYLE, compiled(ABILITIES_TEXT)), (BASE_STYLE, compiled("@define sampleColor: #A1B2C3;\n@define offWhite: #FFEFD7;\n"))] {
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
fn colors() -> HeroColors {
    HeroColors { tag_background: Some("#112233".into()), tag_words: Some("#445566".into()), ability_icons: Some("#778899".into()) }
}
fn project() -> Project {
    let mut project = Project::default();
    project.original_model = HERO.into();
    project.install = false;
    project.vpk_number = 30;
    project.customization.enabled = Some(true);
    project.customization.model_enabled = Some(false);
    project.customization.hero_colors = Some(colors());
    project
}

#[test]
fn colours_build_alone_reach_the_app_s_shared_package_and_follow_the_switch() {
    let w = world();
    let clock = TimingRecorder::new("hero colours build");
    let service = BuildService {
        model: ModelPipeline { settings: &w.settings, runner: &w.runner, cancel: &w.token, clock: &clock, log: &|_| {}, reader_root: w.temp.path() },
    };
    let mut project = project();

    let off = hero_styles::Switches { colors: false };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // Switched off: refused, with its plain sentence.
        hero_styles::open_for_test(Some(off));
        let error = service.build(&mut project, false, false).unwrap_err().to_string();
        assert!(error.contains(hero_styles::SWITCHED_OFF), "{error}");

        // The app's switches apply the colours.
        hero_styles::open_for_test(None);
        assert!(hero_styles::switches().colors);
        // A build of colours only: the project's small marker file, nothing else.
        let output = service.build(&mut project, false, false).unwrap().vpk.unwrap();
        let built = Vpk::open(&output).unwrap();
        assert_eq!(built.entries.keys().collect::<Vec<_>>(), [&hero_tags::project_marker(&project.id)]);
        drop(built);
        let manifest = service.read_manifest(&project).unwrap().customization.unwrap();
        assert!(manifest.hero_tags.rows.is_empty() && manifest.hero_tags.keys.is_empty());
        assert_eq!(manifest.hero_tags.colors, Some(colors()));
        assert_eq!(manifest.hero_tags.classes, ["hero_sample"]);

        // The install records the colours with the hero's class, then the app's package carries them.
        let state = w.temp.path().join("state");
        fs::create_dir_all(&state).unwrap();
        let values_file = state.join(shared_tags::VALUES_FILE);
        let hook: std::rc::Rc<shared_package::BeforeCopy> = std::rc::Rc::new(move |call| shared_tags::record(&values_file, call));
        shared_package::with_before_copy(hook, || service.install(&mut project, &output, false)).unwrap();
        let stored = shared_tags::load(&state.join(shared_tags::VALUES_FILE)).unwrap();
        let heroes: Vec<_> = stored.values.values().flat_map(|v| v.entry.heroes.clone()).collect();
        assert_eq!(heroes.len(), 1);
        assert_eq!((heroes[0].classes.clone(), heroes[0].colors.clone(), heroes[0].rows.len()), (vec!["hero_sample".to_owned()], Some(colors()), 0));
        let line = shared_tags::reconcile(&state, &w.settings, Ok(Default::default()), &w.token).unwrap();
        let addons = Path::new(&w.settings.deadlock).join("game/citadel/addons");
        let package = addons.join("pak02_dir.vpk");
        assert!(package.is_file(), "{line}");
        let shared = Vpk::open(&package).unwrap();
        let tags = text_of(&shared.read(TAGS_STYLE).unwrap());
        assert!(tags.contains(".hero_sample CitadelHeroTags .heroTag .tagBacker{background-color: #112233;box-shadow: 0px 0px 1px #112233;}"), "{tags}");
        assert!(tags.contains(".hero_sample CitadelHeroTags .heroTag Label{color: #445566;}"), "{tags}");
        assert!(text_of(&shared.read(ABILITIES_STYLE).unwrap()).contains("CitadelHeroAbilities.hero_sample{wash-color: #778899;}"));
        drop(shared);
        // The page's view: the game's colours, and no other mod's while this project's show.
        let state_of = |id: &str| deadlock_desktop::hero_tags::colors_state(Path::new(&w.settings.pak), &state, HERO, id);
        let seen = state_of(&project.id);
        assert!(seen.open && seen.reason.is_none() && seen.other.is_none(), "{seen:?}");
        assert_eq!(seen.classes, ["hero_sample"]);
        assert_eq!(seen.game, HeroColors { tag_background: Some("#a1b2c3".into()), tag_words: Some("#ffefd7".into()), ability_icons: Some("#a1b2c3".into()) });
        let source = stored.values.values().next().unwrap().entry.source.clone();
        assert_eq!(state_of("another-project").other, Some(source), "another project's page names the mod whose colours show");

        // Other colours since the build stop a reinstall: build again.
        let mut changed = project.clone();
        changed.customization.hero_colors = Some(HeroColors { tag_words: None, ..colors() });
        let error = service.install(&mut changed, &output, true).unwrap_err().to_string();
        assert!(error.contains(deadlock_pipeline::build::BUILD_AGAIN), "{error}");

        // Switched off, the recorded colours are not applied: the package goes.
        hero_styles::open_for_test(Some(off));
        shared_tags::reconcile(&state, &w.settings, Ok(Default::default()), &w.token);
        assert!(!package.exists());
        assert_eq!(deadlock_desktop::hero_tags::colors_state(Path::new(&w.settings.pak), &state, HERO, &project.id), Default::default(), "nothing shown with the switch off");
    }));
    hero_styles::open_for_test(None);
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}
