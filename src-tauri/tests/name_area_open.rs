//! The hero's name area with the app's own switches: a build with BOTH a name
//! picture and a name area through the real asset-only build writes the picture
//! in the project's area, and the preview command draws it the same way. Made-up
//! game files: the hero fixture's archive with the hero's definition, its two
//! name pictures and the two name stylesheets. No switch is changed here.
use deadlock_components::name_pictures::{self as names, LOGO_STYLE, ROSTER_STYLE};
use deadlock_core::{
    process::{Runner, RunnerOptions},
    safety, CancellationToken, TimingRecorder,
};
use deadlock_desktop::{app::Application, catalogs::ExtraPreviewRequest};
use deadlock_pipeline::{build::BuildService, inspect::ModelPipeline};
use deadlock_project::{
    name_area::NameArea,
    name_pictures::{NameLayout, NameMode, NamePictureRow},
    Project, Settings,
};
use deadlock_vpk::{write_vpk, Vpk};
use std::{fs, path::Path};

const HERO: &str = "models/heroes_staging/hornet_v3/hornet.vmdl";
const ENGLISH: &str = "panorama/images/heroes/hero_names/sample.vsvg_c";
const LOCALIZED: &str = "panorama/images/heroes/hero_names/sample_localized.vsvg_c";
const LOGO_TEXT: &str = "CitadelHeroLogo{flow-children: down;}#LogoImage{max-width: 600px;height: 160px;}";
const ROSTER_TEXT: &str = "#HeroInfo{flow-children: down;width: 600px;}#HeroInfo .HeroNameContainer #HeroLogo{vertical-align: center;max-width: 500px;}";
/// The user's picture: twice as wide as it is high.
const PICTURE: &str = "<svg width=\"200\" height=\"100\" viewBox=\"0 0 200 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0H200V100H0Z\"/></svg>";

/// A compiled stylesheet laid out as the game's: RED2, DATA (four bytes, `00 00`, the text), SrMa.
fn compiled(text: &str) -> Vec<u8> {
    resource(&[("RED2", b"input".to_vec()), ("DATA", [vec![7, 7, 7, 7, 0, 0], text.as_bytes().to_vec()].concat()), ("SrMa", b"map".to_vec())])
}
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}
/// A name picture as the game stores it: RED2, then DATA (checksum, empty table, SVG text).
fn game_picture(svg: &str) -> Vec<u8> {
    let data = [crc32(svg.as_bytes()).to_le_bytes().to_vec(), 0u16.to_le_bytes().to_vec(), svg.as_bytes().to_vec()].concat();
    let mut out = resource(&[("RED2", b"sample".to_vec()), ("DATA", data)]);
    out[6..8].copy_from_slice(&2u16.to_le_bytes());
    out
}
fn resource(blocks: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0u8; 16];
    out[4..6].copy_from_slice(&12u16.to_le_bytes());
    out[8..12].copy_from_slice(&8u32.to_le_bytes());
    out[12..16].copy_from_slice(&(blocks.len() as u32).to_le_bytes());
    out.resize(16 + 12 * blocks.len(), 0);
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

/// The game archive in `root`, the user's picture beside it, and the settings.
fn world(root: &Path) -> (Settings, String) {
    let tree = root.join("game-source");
    let base = Vpk::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures/components_dir.vpk")).unwrap();
    let mut paths = vec![];
    for entry in base.entries.values() {
        safety::atomic_write(&tree.join(&entry.path), base.read(&entry.path).unwrap()).unwrap();
        paths.push(entry.path.clone());
    }
    let game_name = "<svg width=\"500\" height=\"100\" viewBox=\"0 0 500 100\" xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0L4 1\"/></svg>";
    let definitions = format!(
        r##"{{ hero_sample = {{ m_strModelName = "{HERO}" m_vecHeroTags = [ "#Citadel_Sample_HeroTag_1", "#Citadel_Sample_HeroTag_2", "#Citadel_Sample_HeroTag_3" ] m_strLogoImageEnglish = "file://{{images}}/heroes/hero_names/sample.svg" m_strLogoImageLocalized = "file://{{images}}/heroes/hero_names/sample_localized.svg" }} }}"##
    );
    for (path, bytes) in [
        ("scripts/heroes.vdata", definitions.into_bytes()),
        (LOGO_STYLE, compiled(LOGO_TEXT)),
        (ROSTER_STYLE, compiled(ROSTER_TEXT)),
        (ENGLISH, game_picture(game_name)),
        (LOCALIZED, game_picture(game_name)),
    ] {
        safety::atomic_write(&tree.join(path), bytes).unwrap();
        paths.push(path.into());
    }
    let pak = root.join("deadlock/game/citadel/pak01_dir.vpk");
    fs::create_dir_all(pak.parent().unwrap()).unwrap();
    let spare = pak.with_file_name("pak42_dir.vpk");
    write_vpk(&tree, &paths, &spare, None, 2, &mut || Ok(())).unwrap();
    fs::rename(&spare, &pak).unwrap();
    fs::create_dir_all(root.join("deadlock/game/citadel/addons")).unwrap();
    let picture = root.join("name.svg");
    fs::write(&picture, PICTURE).unwrap();
    let mut settings = Settings::default();
    settings.workspace = root.join("workspace").display().to_string();
    settings.deadlock = root.join("deadlock").display().to_string();
    settings.pak = pak.display().to_string();
    (settings, picture.display().to_string())
}
/// The area: as wide as the box, a little over twice the game's height, lower.
fn area() -> NameArea {
    NameArea { height: Some(300), width: Some(600), bottom: Some(-40), left: None }
}
fn fill() -> NameLayout {
    NameLayout { mode: NameMode::Fill, ..Default::default() }
}

#[test]
fn a_build_with_a_name_picture_and_a_name_area_writes_the_picture_in_the_project_s_area() {
    let temp = tempfile::tempdir().unwrap();
    let (settings, picture) = world(temp.path());
    let token = CancellationToken::new();
    let runner = Runner::new(temp.path().join("logs"), token.clone(), RunnerOptions::default()).unwrap();
    let clock = TimingRecorder::new("name area and picture build");
    let service = BuildService { model: ModelPipeline { settings: &settings, runner: &runner, cancel: &token, clock: &clock, log: &|_| {}, reader_root: temp.path() } };
    let mut project = Project::default();
    project.original_model = HERO.into();
    project.install = false;
    project.vpk_number = 30;
    project.customization.enabled = Some(true);
    project.customization.model_enabled = Some(false);
    project.customization.name_area = Some(area());
    project.customization.name_pictures = Some(vec![NamePictureRow { target: ENGLISH.into(), enabled: true, source: picture, original_sha256: None, layout: Some(fill()) }]);

    let output = service.build(&mut project, false, false).unwrap().vpk.unwrap();
    let built = Vpk::open(&output).unwrap();
    for target in [ENGLISH, LOCALIZED] {
        // Fill covers the project's area (600 × 300), not the game's (500 × 160).
        let (width, height) = names::game_size(&built.read(target).unwrap()).unwrap();
        assert!((width / height - 2.0).abs() < 0.01, "{target}: {width} × {height}");
    }
    let manifest = service.read_manifest(&project).unwrap().customization.unwrap();
    assert_eq!(manifest.hero_tags.name_area, Some(area()));
}

#[test]
fn the_preview_of_a_name_picture_uses_the_project_s_name_area() {
    let temp = tempfile::tempdir().unwrap();
    let (settings, picture) = world(temp.path());
    let app = Application::new(temp.path().join("state")).unwrap();
    app.save_settings(&settings).unwrap();
    let mut project = Project::default();
    project.original_model = HERO.into();
    app.discover_extras(project).unwrap();
    let request = |name_area: Option<NameArea>| ExtraPreviewRequest {
        hero_path: HERO.into(), target: ENGLISH.into(), kind: "icons".into(), source: Some(picture.clone()), fit: None, audio_fit: None,
        max_dimension: None, name_layout: Some(fill()), name_area,
    };
    let details = |raw: Vec<u8>| {
        let len = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
        serde_json::from_slice::<serde_json::Value>(&raw[4..4 + len]).unwrap()["details"].clone()
    };
    let own = details(app.preview_extra(request(Some(area()))).unwrap());
    let size = |d: &serde_json::Value, a: &str, b: &str| (d[a].as_f64().unwrap(), d[b].as_f64().unwrap());
    assert_eq!(size(&own, "area_width", "area_height"), (600.0, 300.0), "{own}");
    let (width, height) = size(&own, "width", "height");
    assert!((width / height - 2.0).abs() < 0.05, "{own}");
    let game = details(app.preview_extra(request(None)).unwrap());
    assert_eq!(size(&game, "area_width", "area_height"), (500.0, 160.0), "{game}");
}
