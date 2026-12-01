//! `hero_tags_state`: what a page needs about the hero's tags, read from the
//! game's hero definitions and the heroes text beside the archive. Lease-free
//! and read-only. One test, because the kept answer is shared by the whole process.
use deadlock_core::safety;
use deadlock_desktop::app::Application;
use deadlock_project::Settings;

const HERO: &str = "models/heroes_wip/sample/sample.vmdl";

fn text(tags: [&str; 3]) -> String {
    format!(
        "\u{feff}\"lang\"\r\n{{\r\n\t\"Language\"\t\t\"english\"\r\n\t\"Tokens\"\r\n\t{{\r\n\t\t\"Citadel_Sample_HeroTag_1\" \"{}\"\r\n\t\t\"Citadel_Sample_HeroTag_2\" \"{}\"\r\n\t\t\"Citadel_Sample_HeroTag_3\" \"{}\"\r\n\t}}\r\n}}\r\n",
        tags[0], tags[1], tags[2]
    )
}

#[test]
fn hero_tags_state_answers_the_tags_the_limits_and_why_not() {
    let temp = tempfile::tempdir().unwrap();
    let app = Application::new(temp.path().join("state")).unwrap();
    // No game archive: refused with help.
    let error = app.hero_tags_state(HERO).unwrap_err();
    assert!(error.to_string().contains(deadlock_desktop::hero_tags::TAGS_NO_GAME), "{error}");
    assert!(error.help.is_some());

    let tree = temp.path().join("tree");
    let definitions = format!(
        r##"{{ hero_sample = {{ m_strModelName = "{HERO}" m_vecHeroTags = [ "#Citadel_Sample_HeroTag_1", "#Citadel_Sample_HeroTag_2", "#Citadel_Sample_HeroTag_3" ] }} hero_bare = {{ m_strModelName = "models/heroes_wip/bare/bare.vmdl" }} }}"##
    );
    safety::atomic_write(&tree.join("scripts/heroes.vdata"), definitions.into_bytes()).unwrap();
    let game = temp.path().join("game");
    let pak = game.join("pak18_dir.vpk");
    std::fs::create_dir_all(&game).unwrap();
    deadlock_vpk::write_vpk(&tree, &["scripts/heroes.vdata".to_owned()], &pak, None, 2, &mut || Ok(())).unwrap();
    let mut settings = Settings::default();
    settings.pak = pak.display().to_string();
    app.save_settings(&settings).unwrap();
    let run = app.get_timings().map(|t| t.run_id);

    // Definitions but no text folder: the keys are known, the tags are not.
    let answer = app.hero_tags_state(HERO).unwrap();
    assert!(!answer.game.settable);
    assert_eq!(answer.game.reason.as_deref(), Some(deadlock_components::hero_tags::TEXT_MISSING));

    let folder = deadlock_components::hero_tags::folder(&pak);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("citadel_heroes_english.txt"), text(["Sniper", "Soaring", "One Shot Kill"])).unwrap();
    let answer = app.hero_tags_state(HERO).unwrap();
    // The JSON the page reads (`src/extras/heroTags.ts HeroTagsState`).
    let json = serde_json::to_value(&answer).unwrap();
    let mut keys: Vec<&str> = json.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["keys", "languages", "max_tag_chars", "max_tags", "settable", "tags"], "no reason while settable");
    assert_eq!(json["tags"], serde_json::json!(["Sniper", "Soaring", "One Shot Kill"]));
    assert_eq!(json["keys"][0], "Citadel_Sample_HeroTag_1");
    assert_eq!(json["languages"], serde_json::json!(["english"]));
    assert_eq!((json["max_tags"].as_u64(), json["max_tag_chars"].as_u64()), (Some(3), Some(24)));
    // A changed text file is read again.
    std::fs::write(folder.join("citadel_heroes_english.txt"), text(["Changed", "Soaring", "One Shot Kill"])).unwrap();
    assert_eq!(app.hero_tags_state(HERO).unwrap().game.tags[0], "Changed");
    // A hero the definitions give no tags: not settable, saying why.
    let bare = app.hero_tags_state("models/heroes_wip/bare/bare.vmdl").unwrap();
    assert!(!bare.game.settable && bare.game.tags.is_empty());
    assert_eq!(bare.game.reason.as_deref(), Some(deadlock_components::hero_tags::KEYS_NOT_THREE));
    // No operation ran, and nothing was written beside the archive.
    assert_eq!(app.get_timings().map(|t| t.run_id), run, "no operation ran");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
}
