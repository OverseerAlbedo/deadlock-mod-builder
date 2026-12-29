//! The project check of a project with a replacement model (`ComponentService::check_extras`):
//! an extra the build refuses is refused with the build's own sentence, one it accepts is not
//! mentioned, for each kind of extra. The game is made up: the shared hero fixture with
//! definitions, pictures, texts and stylesheets for one hero.
use deadlock_components::{
    ability_objects, effect_build, hero_tags, icons, item_names, name_pictures, service::{check_pictures, ComponentService}, CancellationToken, CoreError,
};
use deadlock_core::{process::{Runner, RunnerOptions}, safety, TimingRecorder};
use deadlock_project::{
    ability_objects::AbilityObjectRow, customization::{Customization, HeroMaterial, HeroMaterials, ResourceReplacement}, effect_edit::{EffectEditRow, TreeEdit},
    hero_colors::HeroColors, hero_tags::HeroTagRow, item_names::ItemNameRow, made_clip::MadeClip, name_area::NameArea, name_pictures::NamePictureRow, Project, Settings,
};
use deadlock_resource::{binary, Kind, Value};
use deadlock_vpk::{write_vpk, Vpk};
use std::{fs, path::{Path, PathBuf}};

const HERO: &str = "models/heroes_staging/hornet_v3/hornet.vmdl";
/// A hero of the fixture that no definition names, with one clip.
const UNNAMED: &str = "models/heroes_wip/test/test.vmdl";
const CLIP: &str = "models/heroes_wip/test/idle.vnmclip_c";
const SOUND: &str = "sounds/heroes/hornet/rifle.vsnd_c";
const EFFECT: &str = "particles/heroes/hornet/trail.vpcf_c";
const CARD: &str = "panorama/images/heroes/hornet_card_psd.vtex_c";
const ITEM: &str = "panorama/images/items/weapon/basic_magazine_psd.vtex_c";
const NAME: &str = "panorama/images/heroes/hero_names/hornet.vsvg_c";
const NAME_LOCALIZED: &str = "panorama/images/heroes/hero_names/hornet_localized.vsvg_c";
const GAME_SVG: &str = "<svg width=\"400\" height=\"100\" viewBox=\"0 0 400 100\" fill=\"none\" xmlns=\"http://www.w3.org/2000/svg\">\n<path d=\"M0 0L400 100\" fill=\"white\"/>\n</svg>\n";
const TAGS_STYLE: &str = "CitadelHeroTags .heroTag .tagBacker{background-color: black;}\n.hero_hornet CitadelHeroTags .heroTag .tagBacker{background-color: sampleColor;box-shadow: 0px 0px 1px sampleColor;}\nCitadelHeroTags .heroTag Label{color: offWhite;}\n";
const LOGO_STYLE: &str = "CitadelHeroLogo{flow-children: down;}#LogoImage{max-width: 600px;height: 160px;wash-color: offWhite;}.ShowHeroLogo #LogoImage{visibility: visible;}.hero_hornet :not(.DisablePerHeroAdjustments) #LogoImage{height: 200px;margin-bottom: 10px;}";
const ROSTER_STYLE: &str = "CitadelPopupRosterSelect{width: 100%;}#HeroInfo .HeroNameContainer #HeroLogo{vertical-align: center;horizontal-align: center;max-width: 500px;}#Other{opacity: 1;}";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}
fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
/// A compiled resource of the given blocks, laid out as the game's are.
fn resource(blocks: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0u8; 16];
    out[4..6].copy_from_slice(&12u16.to_le_bytes());
    out[6..8].copy_from_slice(&2u16.to_le_bytes());
    out[8..12].copy_from_slice(&8u32.to_le_bytes());
    out[12..16].copy_from_slice(&(blocks.len() as u32).to_le_bytes());
    out.resize(16 + 12 * blocks.len(), 0);
    for (i, (name, data)) in blocks.iter().enumerate() {
        out.resize((out.len() + 15) & !15, 0);
        let (start, entry) = (out.len(), 16 + 12 * i);
        out.extend(data);
        out[entry..entry + 4].copy_from_slice(name.as_bytes());
        out[entry + 4..entry + 8].copy_from_slice(&((start - entry - 4) as u32).to_le_bytes());
        out[entry + 8..entry + 12].copy_from_slice(&(data.len() as u32).to_le_bytes());
    }
    let size = out.len() as u32;
    out[..4].copy_from_slice(&size.to_le_bytes());
    out
}
fn name_picture(marker: &[u8]) -> Vec<u8> {
    let mut data = crc32fast::hash(GAME_SVG.as_bytes()).to_le_bytes().to_vec();
    data.extend([0, 0]);
    data.extend(GAME_SVG.as_bytes());
    resource(&[("RED2", marker.to_vec()), ("DATA", data)])
}
fn stylesheet(text: &str) -> Vec<u8> {
    let mut data = vec![7, 7, 7, 7, 0, 0];
    data.extend(text.as_bytes());
    resource(&[("RED2", b"input".to_vec()), ("DATA", data), ("SrMa", b"map".to_vec())])
}
/// A compiled definitions file (`scripts/*.vdata_c`).
fn definition(value: Value) -> Vec<u8> {
    resource(&[("DATA", binary::encode(&value, [0; 16]).unwrap())])
}
/// A Panorama RGBA texture that is replaced without the resource compiler.
fn texture(size: u16) -> Vec<u8> {
    let mut data = vec![0u8; 40 + 24 + 1024 + 128];
    data[..2].copy_from_slice(&1u16.to_le_bytes());
    data[2..4].copy_from_slice(&395u16.to_le_bytes());
    data[20..22].copy_from_slice(&size.to_le_bytes());
    data[22..24].copy_from_slice(&size.to_le_bytes());
    data[24..26].copy_from_slice(&1u16.to_le_bytes());
    data[26] = 4;
    data[27] = 1;
    data[32..36].copy_from_slice(&8u32.to_le_bytes());
    data[36..40].copy_from_slice(&2u32.to_le_bytes());
    for (at, kind, offset, length) in [(40, 1u32, 20u32, 1024u32), (52, 3, 1032, 128)] {
        data[at..at + 4].copy_from_slice(&kind.to_le_bytes());
        data[at + 4..at + 8].copy_from_slice(&offset.to_le_bytes());
        data[at + 8..at + 12].copy_from_slice(&length.to_le_bytes());
    }
    data[1090..1092].copy_from_slice(&size.to_le_bytes());
    data[1092..1094].copy_from_slice(&size.to_le_bytes());
    let mut raw = vec![];
    raw.extend((28 + data.len() as u32).to_le_bytes());
    raw.extend(12u16.to_le_bytes());
    raw.extend(1u16.to_le_bytes());
    raw.extend(8u32.to_le_bytes());
    raw.extend(1u32.to_le_bytes());
    raw.extend(b"DATA");
    raw.extend(8u32.to_le_bytes());
    raw.extend((data.len() as u32).to_le_bytes());
    raw.extend(data);
    raw.extend(vec![200u8; usize::from(size) * usize::from(size) * 4]);
    raw
}

/// The builder of ability objects as far as its rows are concerned: the pipeline's checks them with
/// `check_rows` before it writes anything. Nothing is compiled here.
struct Objects<'a>(PathBuf, &'a CancellationToken);
impl ability_objects::Builder for Objects<'_> {
    fn build(&self, project: &Project, rows: &[AbilityObjectRow], archive: &Vpk, _: &Path) -> deadlock_components::Result<ability_objects::ObjectReceipt> {
        ability_objects::check_rows(archive, &project.original_model, rows, &self.0, self.1)?;
        Ok(ability_objects::ObjectReceipt::empty(&project.original_model))
    }
}

struct World {
    temp: tempfile::TempDir,
    settings: Settings,
}
impl World {
    fn new() -> Self {
        Self::holding(vec![])
    }
    /// The same game with `more` files.
    fn holding(more: Vec<(&str, Vec<u8>)>) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let tree = temp.path().join("game-source");
        let base = Vpk::open(fixture("components_dir.vpk")).unwrap();
        let mut files: Vec<(String, Vec<u8>)> = base.entries.values().map(|e| (e.path.clone(), base.read(&e.path).unwrap())).collect();
        let heroes = format!(
            r##"{{ hero_hornet = {{ m_strModelName = "{HERO}" m_strIconHeroCard = "file://{{images}}/heroes/hornet_card.psd" m_strLogoImageEnglish = "file://{{images}}/heroes/hero_names/hornet.svg" m_strLogoImageLocalized = "file://{{images}}/heroes/hero_names/hornet_localized.svg" m_vecHeroTags = [ "#Citadel_Hornet_HeroTag_1", "#Citadel_Hornet_HeroTag_2", "#Citadel_Hornet_HeroTag_3" ] }} }}"##
        );
        let abilities = r#"{ upgrade_clip_size = { m_eAbilityType = "EAbilityType_Item" m_eItemSlotType = "EItemSlotType_WeaponMod" m_iItemTier = "EModTier_1" m_strShopIconLarge = "file://{images}/items/weapon/basic_magazine.psd" } }"#;
        for (path, raw) in [
            ("scripts/heroes.vdata", heroes.into_bytes()),
            ("scripts/abilities.vdata", abilities.as_bytes().to_vec()),
            ("scripts/generic_data.vdata", b"{ m_nItemPricePerTier = [ 0, 800, 1600, 3200, 6400, 9999 ] }".to_vec()),
            (CARD, texture(64)),
            (ITEM, texture(64)),
            (NAME, name_picture(b"english")),
            (NAME_LOCALIZED, name_picture(b"localized")),
            (deadlock_components::hero_styles::TAGS_STYLE, stylesheet(TAGS_STYLE)),
            (deadlock_components::hero_styles::ABILITIES_STYLE, stylesheet("CitadelHeroAbilities{opacity: 1;}\nCitadelHeroAbilities.hero_hornet{wash-color: sampleColor;}\n")),
            (name_pictures::LOGO_STYLE, stylesheet(LOGO_STYLE)),
            (name_pictures::ROSTER_STYLE, stylesheet(ROSTER_STYLE)),
        ] {
            files.push((path.to_owned(), raw));
        }
        files.extend(more.into_iter().map(|(path, raw)| (path.to_owned(), raw)));
        for (path, raw) in &files {
            safety::atomic_write(&tree.join(path), raw).unwrap();
        }
        let pak = temp.path().join("game/citadel/pak42_dir.vpk");
        fs::create_dir_all(pak.parent().unwrap()).unwrap();
        write_vpk(&tree, &files.into_iter().map(|f| f.0).collect::<Vec<_>>(), &pak, None, 2, &mut || Ok(())).unwrap();
        let words = |tokens: &str| format!("\u{feff}\"lang\"\r\n{{\r\n\t\"Language\"\t\t\"English\"\r\n\t\"Tokens\"\r\n\t{{\r\n{tokens}\t}}\r\n}}\r\n");
        for (folder, file, tokens) in [
            (hero_tags::folder(&pak), "citadel_heroes_english.txt", "\t\t\"Citadel_Hornet_HeroTag_1\" \"Sniper\"\r\n\t\t\"Citadel_Hornet_HeroTag_2\" \"Soaring\"\r\n\t\t\"Citadel_Hornet_HeroTag_3\" \"Shot\"\r\n"),
            (item_names::folder(&pak), "citadel_gc_mod_names_english.txt", "\t\t\"upgrade_clip_size\"\t\"Extended Magazine\"\r\n"),
        ] {
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(file), words(tokens)).unwrap();
        }
        fs::copy(fixture("particle-replaced.bin"), temp.path().join("own.vpcf_c")).unwrap();
        fs::copy(fixture("clip-replaced.bin"), temp.path().join("own.vnmclip_c")).unwrap();
        fs::write(temp.path().join("own.txt"), "words").unwrap();
        fs::write(temp.path().join("own.glb"), "no file").unwrap();
        fs::write(temp.path().join("name.svg"), "<svg viewBox=\"0 0 20 10\" xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"20\" height=\"10\" fill=\"#ff00aa\"/></svg>").unwrap();
        fs::write(temp.path().join("script.svg"), "<svg viewBox=\"0 0 20 10\" xmlns=\"http://www.w3.org/2000/svg\"><script/></svg>").unwrap();
        let settings = Settings { workspace: text(&temp.path().join("workspace")), pak: text(&pak), ..Default::default() };
        World { temp, settings }
    }
    fn own(&self, name: &str) -> Option<String> {
        Some(text(&self.temp.path().join(name)))
    }
    fn with<T>(&self, cancel: &CancellationToken, work: impl FnOnce(&ComponentService) -> T) -> T {
        let runner = Runner::new(self.temp.path().join("logs"), cancel.clone(), RunnerOptions::default()).unwrap();
        let clock = TimingRecorder::new("extras");
        work(&ComponentService { settings: &self.settings, runner: &runner, cancel, clock: &clock, log: &|_| {} })
    }
    /// What the project check says of `project`: the same as its build, word for word. The check
    /// leaves nothing in the project's workspace.
    fn agree(&self, project: &Project) -> Result<Vec<String>, String> {
        let cancel = CancellationToken::new();
        let root = Path::new(&self.settings.workspace).join(&project.id);
        let checked = self.with(&cancel, |s| s.check_extras(project, None)).map_err(|e| e.to_string());
        let left: Vec<_> = fs::read_dir(&root).map(|d| d.map(|e| e.unwrap().file_name()).collect()).unwrap_or_default();
        assert!(left.is_empty(), "left in the workspace: {left:?}");
        let objects = Objects(root.clone(), &cancel);
        let out = self.temp.path().join("built").join(&project.id);
        let built = self.with(&cancel, |s| s.compile_full(project, &out, Some(&objects), None)).map(|r| r.map(|r| r.animations.unturned).unwrap_or_default()).map_err(|e| e.to_string());
        assert_eq!(checked, built);
        checked
    }
}
fn project(hero: &str, extras: Customization) -> Project {
    let mut project = Project::default();
    project.original_model = hero.into();
    project.customization = Customization { enabled: Some(true), model_enabled: Some(true), ..extras };
    project
}
fn row(target: &str, source: Option<String>) -> ResourceReplacement {
    ResourceReplacement { target: Some(target.into()), source, ..Default::default() }
}
/// The row chosen for another version of the game's file.
fn stale(row: ResourceReplacement) -> ResourceReplacement {
    ResourceReplacement { original_sha256: Some("0".repeat(64)), ..row }
}
fn edit(target: &str) -> EffectEditRow {
    EffectEditRow { target: target.into(), enabled: true, edit: TreeEdit { hue: 40., ..Default::default() }, main: None }
}
fn object(target: &str, source: String) -> AbilityObjectRow {
    AbilityObjectRow { target: target.into(), enabled: true, source, fit: Default::default(), follow: None, with_frame: false }
}
fn wide() -> Option<NameArea> {
    Some(NameArea { height: Some(250), ..Default::default() })
}
fn paint() -> Option<HeroColors> {
    Some(HeroColors { tag_words: Some("#123456".into()), ..Default::default() })
}
fn tag() -> Option<Vec<HeroTagRow>> {
    Some(vec![HeroTagRow { slot: 1, enabled: true, text: "Renamed".into() }])
}
/// Extras of every kind the build writes for the hero without another program, all of them accepted.
fn accepted(w: &World) -> Customization {
    Customization {
        icons: Some(vec![row(CARD, Some(text(&fixture("icons/profile.png"))))]),
        effects: None,
        effect_edits: Some(vec![edit(EFFECT)]),
        audio: Some(vec![row(SOUND, Some(text(&fixture("samples.wav"))))]),
        hero_tags: tag(),
        hero_colors: paint(),
        name_area: wide(),
        name_pictures: Some(vec![NamePictureRow { target: NAME.into(), enabled: true, source: w.own("name.svg").unwrap(), original_sha256: None, layout: None }]),
        ..Default::default()
    }
}

/// Whether a refusal says which row it is about: its kind and the game's file, the user's file when
/// no game file is chosen, or its number when neither is.
fn names_its_row(kind: &str, refusal: &str) -> bool {
    let row = match kind {
        "animation file" | "animation not made" => format!("Animation {CLIP}: "),
        "sound" | "no file" => format!("Sound {SOUND}: "),
        "no target" => "Sound samples.wav: ".into(),
        "nothing chosen" => "Sound 1: ".into(),
        "effect file" => format!("Effect {EFFECT}: "),
        "changed icon" => format!("Icon {CARD}: "),
        "icon" => format!(": {ITEM}"),
        "item icon without a file" => format!("Item icon {ITEM}: "),
        "object without a file" => "Object models/abilities/none.vmdl: ".into(),
        // About the hero, or naming what it is about in its own words.
        _ => String::new(),
    };
    refusal.contains(&row)
}

#[test]
fn each_kind_of_extra_is_refused_by_the_project_check_as_the_build_refuses_it() {
    let w = World::new();
    let none = Customization::default;
    let picture = Some(text(&fixture("icons/profile.png")));
    let wave = Some(text(&fixture("samples.wav")));
    let name = |file: &str| Some(vec![NamePictureRow { target: NAME.into(), enabled: true, source: w.own(file).unwrap(), original_sha256: None, layout: None }]);
    let color = HeroMaterial { target: Some("models/heroes_staging/hornet_v3/hornet.vmat_c".into()), ..Default::default() };
    // The kind, one the build refuses (for this hero, with this sentence), one it accepts.
    let cases: Vec<(&str, &str, Customization, &str, Option<Customization>)> = vec![
        ("animation file", UNNAMED, Customization { animations: Some(vec![row(CLIP, w.own("own.txt"))]), ..none() }, deadlock_components::motion::UNSUPPORTED_SOURCE,
            Some(Customization { animations: Some(vec![row(CLIP, w.own("own.vnmclip_c"))]), ..none() })),
        ("animation not made", UNNAMED, Customization { animations: Some(vec![ResourceReplacement { made: Some(MadeClip::new("walk")), ..row(CLIP, w.own("own.glb")) }]), ..none() }, "repar", None),
        ("sound", HERO, Customization { audio: Some(vec![stale(row(SOUND, wave.clone()))]), ..none() }, "This game asset changed since selection",
            Some(Customization { audio: Some(vec![row(SOUND, wave.clone())]), ..none() })),
        ("effect file", HERO, Customization { effects: Some(vec![stale(row(EFFECT, w.own("own.vpcf_c")))]), ..none() }, "This game asset changed since selection",
            Some(Customization { effects: Some(vec![row(EFFECT, w.own("own.vpcf_c"))]), ..none() })),
        ("effect edit", HERO, Customization { effect_edits: Some(vec![edit("particles/heroes/hornet/gone.vpcf_c")]), ..none() }, effect_build::EFFECT_NOT_IN_GAME,
            Some(Customization { effect_edits: Some(vec![edit(EFFECT)]), ..none() })),
        ("icon", HERO, Customization { icons: Some(vec![row(ITEM, picture.clone())]), ..none() }, "Choose an image discovered for the selected hero",
            Some(Customization { icons: Some(vec![row(CARD, picture.clone())]), ..none() })),
        ("hero tag", UNNAMED, Customization { hero_tags: tag(), ..none() }, hero_tags::TAGS_UNKNOWN, Some(Customization { hero_tags: tag(), ..none() })),
        ("tag colors", UNNAMED, Customization { hero_colors: paint(), ..none() }, hero_tags::CLASSES_UNKNOWN, Some(Customization { hero_colors: paint(), ..none() })),
        ("name area", UNNAMED, Customization { name_area: wide(), ..none() }, hero_tags::AREA_CLASSES_UNKNOWN, Some(Customization { name_area: wide(), ..none() })),
        ("name picture", HERO, Customization { name_pictures: name("script.svg"), ..none() }, name_pictures::ACTIVE_CONTENT, Some(Customization { name_pictures: name("name.svg"), ..none() })),
        ("no file", HERO, Customization { audio: Some(vec![row(SOUND, None)]), ..none() }, "Add a source file for each enabled character replacement", None),
        ("nothing chosen", HERO, Customization { audio: Some(vec![row("", None)]), ..none() }, "Add a source file for each enabled character replacement", None),
        ("object without a file", HERO, Customization { ability_objects: Some(vec![object("models/abilities/none.vmdl", String::new())]), ..none() }, ability_objects::EMPTY_ROW, None),
        ("changed icon", HERO, Customization { icons: Some(vec![stale(row(CARD, picture.clone()))]), ..none() }, "The game image changed after selection", None),
        ("no target", HERO, Customization { audio: Some(vec![row("", wave)]), ..none() }, "Choose which hero asset to replace", None),
        ("item icon without a file", HERO, Customization { item_icons: Some(vec![row(ITEM, None)]), ..none() }, deadlock_components::item_icons::EMPTY_ROW,
            Some(Customization { item_icons: Some(vec![row(ITEM, picture)]), ..none() })),
        ("hero color", HERO, Customization { hero_materials: Some(HeroMaterials { materials: Some(vec![color]), ..Default::default() }), ..none() }, "Hero colors change the game's own model", None),
    ];
    let mut faults = vec![];
    for (kind, hero, refused, why, fine) in cases {
        let said = w.agree(&project(hero, refused));
        if !said.as_ref().is_err_and(|e| e.contains(why) && names_its_row(kind, e)) {
            faults.push(format!("{kind}: {said:?}"));
        }
        let hero = if kind == "animation file" { UNNAMED } else { HERO };
        if let Some(said) = fine.map(|extras| w.agree(&project(hero, extras))).filter(|said| *said != Ok(vec![])) {
            faults.push(format!("{kind}, accepted: {said:?}"));
        }
    }
    // Objects are listed from the game's compiled definitions.
    let object_of = |field: &str| Value::new(Kind::Object(vec![("hero_hornet".into(), Value::new(Kind::Object(vec![(field.into(), Value::new(Kind::String(HERO.into())))])))]));
    let compiled = World::holding(vec![("scripts/heroes.vdata_c", definition(object_of("m_strModelName"))), ("scripts/abilities.vdata_c", definition(object_of("m_strName")))]);
    let said = compiled.agree(&project(HERO, Customization { ability_objects: Some(vec![object("models/abilities/none.vmdl", compiled.own("own.glb").unwrap())]), ..none() }));
    if !said.as_ref().is_err_and(|e| e.contains(ability_objects::NOT_OFFERED)) {
        faults.push(format!("object: {said:?}"));
    }
    let all = w.agree(&project(HERO, accepted(&w)));
    assert_eq!((faults, all), (vec![], Ok(vec![])));
}

/// A row whose file is gone names the file as the user knows it.
#[test]
fn a_file_that_is_gone_is_named_without_the_long_path_prefix() {
    let w = World::new();
    let gone = |name: &str| Some(text(&safety::long_path(&w.temp.path().join(name))));
    for (hero, target, name, extras) in [
        (HERO, SOUND, "gone.wav", Customization { audio: Some(vec![row(SOUND, gone("gone.wav"))]), ..Default::default() }),
        (HERO, EFFECT, "gone.vpcf_c", Customization { effects: Some(vec![row(EFFECT, gone("gone.vpcf_c"))]), ..Default::default() }),
        (UNNAMED, CLIP, "gone.vnmclip_c", Customization { animations: Some(vec![row(CLIP, gone("gone.vnmclip_c"))]), ..Default::default() }),
    ] {
        let said = w.agree(&project(hero, extras)).unwrap_err();
        assert!(said.contains(target) && said.contains(name) && said.contains("(os error 2)") && !said.contains(r"\\?\"), "{said}");
    }
}

/// A row saved for another version of the game's file is refused until it is kept: with the fingerprint
/// of the game's file as it is now, and nothing else changed, the check and the build accept it.
#[test]
fn a_row_kept_after_a_game_update_is_accepted() {
    use sha2::{Digest, Sha256};
    let w = World::new();
    let game = Vpk::open(Path::new(&w.settings.pak)).unwrap();
    let now = |target: &str| Some(format!("{:x}", Sha256::digest(game.read(target).unwrap())));
    let old = Some("0".repeat(64));
    let extras = |fingerprint: &dyn Fn(&str) -> Option<String>, only: Option<&str>| {
        let row = |target: &str, source: Option<String>| ResourceReplacement { original_sha256: fingerprint(target), ..row(target, source) };
        let chosen = |target: &str| only.is_none_or(|only| only == target);
        Customization {
            icons: chosen(CARD).then(|| vec![row(CARD, Some(text(&fixture("icons/profile.png"))))]),
            audio: chosen(SOUND).then(|| vec![row(SOUND, Some(text(&fixture("samples.wav"))))]),
            effects: chosen(EFFECT).then(|| vec![row(EFFECT, w.own("own.vpcf_c"))]),
            name_pictures: chosen(NAME).then(|| vec![NamePictureRow { target: NAME.into(), enabled: true, source: w.own("name.svg").unwrap(), original_sha256: fingerprint(NAME), layout: None }]),
            ..Default::default()
        }
    };
    for (target, why) in [(CARD, "The game image changed after selection"), (SOUND, "This game asset changed since selection"), (EFFECT, "This game asset changed since selection"), (NAME, name_pictures::SAVED_FOR_ANOTHER)] {
        let said = w.agree(&project(HERO, extras(&|_| old.clone(), Some(target))));
        assert!(said.as_ref().is_err_and(|e| e.contains(why)), "{target}: {said:?}");
    }
    assert_eq!(w.agree(&project(HERO, extras(&now, None))), Ok(vec![]));
}

/// The roster picture and the ability pictures are changed on the Select screen page: a refusal of
/// such a row says which it is, by the game's own definitions, also when the user's file is gone.
#[test]
fn a_refused_select_screen_picture_says_which_it_is() {
    let (roster, ability, model) = ("panorama/images/heroes/other_name_psd.vtex_c", "panorama/images/hud/abilities/first_psd.vtex_c", HERO);
    let text_of = |value: &str| Value::new(Kind::String(value.into()));
    let object = |rows: Vec<(&str, Value)>| Value::new(Kind::Object(rows.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()));
    let heroes = object(vec![("hero_hornet", object(vec![("m_strModelName", text_of(model)), ("m_strIconHeroCard", text_of("file://{images}/heroes/hornet_card.psd")), ("m_strTopBarVertical", text_of("file://{images}/heroes/other_name.psd")),
        ("m_mapBoundAbilities", object(vec![("ESlot_Signature_1", text_of("ability_first"))]))]))]);
    let abilities = object(vec![("ability_first", object(vec![("m_strAbilityImage", text_of("file://{images}/hud/abilities/first.psd"))]))]);
    let w = World::holding(vec![("scripts/heroes.vdata_c", definition(heroes)), ("scripts/abilities.vdata_c", definition(abilities)), (roster, texture(64)), (ability, texture(64))]);
    let picture = Some(text(&fixture("icons/profile.png")));
    for (target, kind) in [(roster, "Roster picture"), (ability, "Ability picture"), (CARD, "Icon")] {
        let shared = |row: ResourceReplacement| project(model, Customization { icons: Some(vec![ResourceReplacement { allow_shared: Some(true), ..row }]), ..Default::default() });
        let said = w.agree(&shared(stale(row(target, picture.clone())))).unwrap_err();
        assert!(said.contains(&format!("{kind} {target}: The game image changed after selection")), "{said}");
        assert_eq!(said.contains("Click Reload assets in Extras, then Keep my replacement on the Select screen page"), kind != "Icon", "{said}");
        // Analyze reads the pictures before anything else: a file that is gone, and one that is no picture.
        fs::write(w.temp.path().join("text.png"), "no picture").unwrap();
        for (file, start, why) in [("gone.png", "The replacement picture", "(os error 2)"), ("text.png", icons::PICTURE_NOT_READABLE, "text.png")] {
            let refused = shared(row(target, w.own(file)));
            let first = check_pictures(&refused, Path::new(&w.settings.pak), &CancellationToken::new()).unwrap_err().to_string();
            let said = w.agree(&refused).unwrap_err();
            for said in [first, said] {
                assert!(said.contains(why) && said.contains(file) && said.contains(&format!("{kind} {target}: {start}")) && said.matches(&format!("{target}: ")).count() == 1, "{said}");
            }
        }
    }
}

/// A name picture whose file is gone is named with its file, as the user knows it.
#[test]
fn a_name_picture_that_is_gone_is_named_with_its_file() {
    let w = World::new();
    let file = text(&safety::long_path(&w.temp.path().join("gone.svg")));
    let said = w.agree(&project(HERO, Customization { name_pictures: Some(vec![NamePictureRow { target: NAME.into(), enabled: true, source: file, original_sha256: None, layout: None }]), ..Default::default() })).unwrap_err();
    let shown = w.temp.path().join("gone.svg");
    assert!(said.contains(&format!("Your name picture {} could not be used: ", shown.display())) && said.contains("(os error 2)"), "{said}");
}

/// Item pictures and item names, for a build that packs them (the items file switched off).
#[cfg(feature = "items-file-test-switches")]
#[test]
fn item_rows_are_refused_by_the_project_check_as_the_build_refuses_them() {
    // The switch is the whole process's; the other tests here have no item row that it changes the answer of.
    deadlock_components::items_file::open_for_test(Some(false));
    let w = World::new();
    let picture = Some(text(&fixture("icons/profile.png")));
    let names = |item: &str| Customization { item_names: Some(vec![ItemNameRow { item: item.into(), enabled: true, name: "New name".into() }]), ..Default::default() };
    let icons = |target: &str| Customization { item_icons: Some(vec![row(target, picture.clone())]), ..Default::default() };
    for (refused, why, fine) in [(names("upgrade_gone"), item_names::UNKNOWN_ITEM, names("upgrade_clip_size")), (icons(CARD), deadlock_components::item_icons::NOT_AN_ITEM_ICON, icons(ITEM))] {
        let said = w.agree(&project(HERO, refused));
        let accepted = w.agree(&project(HERO, fine));
        assert!(said.as_ref().is_err_and(|e| e.contains(why)), "{said:?}");
        assert_eq!(accepted, Ok(vec![]));
    }
    let changed = w.agree(&project(HERO, Customization { item_icons: Some(vec![stale(row(ITEM, picture.clone()))]), ..Default::default() }));
    assert!(changed.as_ref().is_err_and(|e| e.contains(&format!("Item icon {ITEM}: {}", deadlock_components::item_icons::ITEM_ICON_CHANGED))), "{changed:?}");
    // Its file gone: named at the first look at the pictures and in the build, as at Apply item changes (the same staging).
    let gone = project(HERO, Customization { item_icons: Some(vec![row(ITEM, w.own("gone.png"))]), ..Default::default() });
    let first = check_pictures(&gone, Path::new(&w.settings.pak), &CancellationToken::new()).unwrap_err().to_string();
    for said in [first, w.agree(&gone).unwrap_err()] {
        assert!(said.contains(&format!("Item icon {ITEM}: The replacement picture")) && said.contains("(os error 2)"), "{said}");
    }
    let game = Vpk::open(Path::new(&w.settings.pak)).unwrap();
    let now = { use sha2::{Digest, Sha256}; format!("{:x}", Sha256::digest(game.read(ITEM).unwrap())) };
    assert_eq!(w.agree(&project(HERO, Customization { item_icons: Some(vec![ResourceReplacement { original_sha256: Some(now), ..row(ITEM, picture.clone()) }]), ..Default::default() })), Ok(vec![]));
    deadlock_components::items_file::open_for_test(None);
}

/// Without an extra of the user's the check reads no game file and makes no folder: here there is
/// no game archive to read. The effects the app hides by itself on some heroes are no reason to.
#[test]
fn a_project_without_extras_reads_nothing_more() {
    let temp = tempfile::tempdir().unwrap();
    let mut w = World::new();
    let extras = accepted(&w);
    w.settings.pak = text(&temp.path().join("none.vpk"));
    let cancel = CancellationToken::new();
    let check = |p: &Project| w.with(&cancel, |s| s.check_extras(p, None));
    let hides = "models/heroes_wip/deadpack/deadpack.vmdl";
    assert!(!deadlock_components::part_effects::of(hides).is_empty());
    let off = Customization { audio: extras.audio.clone().map(|rows| rows.into_iter().map(|r| ResourceReplacement { enabled: Some(false), ..r }).collect()), ..Default::default() };
    for p in [project(HERO, Customization::default()), project(hides, Customization::default()), project(HERO, off)] {
        assert_eq!(check(&p).unwrap(), Vec::<String>::new());
    }
    let mut paused = project(HERO, extras.clone());
    paused.customization.enabled = Some(false);
    assert_eq!(check(&paused).unwrap(), Vec::<String>::new());
    assert!(!Path::new(&w.settings.workspace).exists(), "no folder");
    assert!(check(&project(HERO, extras)).unwrap_err().to_string().contains("Choose the current Deadlock pak01_dir.vpk"), "with a row the archive is asked for");
}

/// Cancel ends the check with "cancelled" wherever it comes, never with a reason of an extra, and
/// nothing of it stays in the workspace.
#[test]
fn a_cancelled_check_of_the_extras_is_cancelled() {
    let w = World::new();
    let project = project(HERO, accepted(&w));
    let started = std::time::Instant::now();
    assert!(w.with(&CancellationToken::new(), |s| s.check_extras(&project, None)).unwrap().is_empty());
    let whole = started.elapsed();
    let mut stopped = 0;
    for part in 0..40 {
        let cancel = CancellationToken::new();
        if part == 0 {
            cancel.cancel();
        }
        let answer = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(whole * part / 40);
                cancel.cancel();
            });
            w.with(&cancel, |s| s.check_extras(&project, None))
        });
        match answer {
            Ok(notes) => assert!(notes.is_empty() && part > 0),
            Err(error) => {
                assert!(matches!(error, CoreError::Cancelled), "{part}: {error:?}");
                stopped += 1;
            }
        }
        assert_eq!(fs::read_dir(Path::new(&w.settings.workspace).join(&project.id)).map_or(0, |d| d.count()), 0);
    }
    assert!(stopped > 0);
}
