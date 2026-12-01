//! Which clips belong to the hero's menu screens: the clips the model's "ui"
//! animation graph names and no other graph of the model names.
use deadlock_components::motion::{self, MenuScreen};
use deadlock_core::CancellationToken;
use deadlock_resource::{Kind, Value};
use std::collections::BTreeSet;

fn s(text: &str) -> Value {
    Value::new(Kind::String(text.into()))
}
fn graph(identifier: &str, path: &str) -> Value {
    Value::new(Kind::Object(vec![("m_sIdentifier".into(), s(identifier)), ("m_hGraph".into(), s(path))]))
}
fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_menu_graph_is_the_one_the_model_names_ui() {
    let data = Value::new(Kind::Object(vec![(
        "m_animGraph2Refs".into(),
        Value::new(Kind::Array(vec![graph("", "animgraphs/a/hero.vnmgraph+x.vnmgraph"), graph("UI", "animgraphs/a/Hero_UI.vnmgraph+x.vnmgraph"), graph("ui_extra", "animgraphs/a/other.vnmgraph")])),
    )]));
    assert_eq!(motion::menu_graphs(&data), set(&["animgraphs/a/hero_ui.vnmgraph+x.vnmgraph_c"]));
    assert!(motion::menu_graphs(&Value::new(Kind::Object(vec![]))).is_empty(), "no list, no menu graph");
}

#[test]
fn a_clip_the_gameplay_graph_also_names_stays_a_gameplay_clip() {
    let reach = vec![
        (false, set(&["c/run.vnmclip_c", "c/stand_idle.vnmclip_c"])),
        (true, set(&["c/ui_hero_select.vnmclip_c", "c/ui_shop.vnmclip_c", "c/stand_idle.vnmclip_c"])),
    ];
    assert_eq!(motion::menu_only(&reach), set(&["c/ui_hero_select.vnmclip_c", "c/ui_shop.vnmclip_c"]));
    assert!(motion::menu_only(&[(false, set(&["c/ui_hero_select.vnmclip_c"]))]).is_empty(), "no menu graph, no menu clip");
}

/// The fixture hero has no menu graph: nothing moves off the Motion page.
#[test]
fn a_model_without_a_menu_graph_has_no_menu_clips() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/components_dir.vpk");
    let archive = deadlock_vpk::Vpk::open(fixture).unwrap();
    let listed = motion::catalog(&archive, "models/heroes_wip/test/test.vmdl_c", &CancellationToken::new(), |_| {}).unwrap();
    assert!(!listed.is_empty());
    assert!(listed.iter().all(|c| c.details.menu_screen.is_none()));
    assert!(serde_json::to_value(&listed[0]).unwrap().get("menu_screen").is_none(), "absent from the answer");
}

/// The installed game (`DMB_PAK`): Haze's and Vindicta's menu clips.
#[test]
#[ignore = "needs the game (DMB_PAK)"]
fn the_game_s_menu_clips_are_the_ui_graph_s_own() {
    let Some(pak) = std::env::var("DMB_PAK").ok().filter(|v| !v.is_empty()) else { return };
    let archive = deadlock_vpk::Vpk::open(std::path::Path::new(&pak)).unwrap();
    let menu = |model: &str| -> Vec<(String, MenuScreen)> {
        let mut out: Vec<_> = motion::catalog(&archive, model, &CancellationToken::new(), |_| {})
            .unwrap()
            .into_iter()
            .filter_map(|c| c.details.menu_screen.map(|m| (c.row.label, m)))
            .collect();
        out.sort();
        out
    };
    let haze = menu("models/heroes_staging/haze/haze.vmdl");
    println!("Haze: {haze:?}");
    assert_eq!(haze, [("ui_hero_info".into(), MenuScreen::Moving), ("ui_hero_select".into(), MenuScreen::Held), ("ui_main_menu".into(), MenuScreen::Held), ("ui_matchmaking".into(), MenuScreen::Held), ("ui_shop".into(), MenuScreen::Moving)]);
    let vindicta = menu("models/heroes_staging/hornet_v3/hornet.vmdl");
    println!("Vindicta: {vindicta:?}");
    assert!(vindicta.iter().any(|(l, m)| l == "ui_hero_pose" && *m == MenuScreen::Held));
    assert!(!vindicta.iter().any(|(l, _)| l == "weapon_stand_idle"), "the gameplay graph names it too");
    // Every roster hero: what the rule moves (printed, with the clips not named "ui_" apart).
    let (mut heroes, mut clips, mut unnamed) = (0, 0, vec![]);
    for hero in deadlock_components::heroes::roster().unwrap() {
        let Ok(listed) = motion::catalog(&archive, &hero.path, &CancellationToken::new(), |_| {}) else { continue };
        let menu: Vec<_> = listed.iter().filter(|c| c.details.menu_screen.is_some()).map(|c| format!("{}{}", c.row.label, if c.row.summary.frames <= 1 { " (1 frame)" } else { "" })).collect();
        println!("{}: {}", hero.name, menu.join(", "));
        unnamed.extend(listed.iter().filter(|c| c.details.menu_screen.is_some() && !c.row.label.to_ascii_lowercase().starts_with("ui_")).map(|c| format!("{}: {}", hero.name, c.row.label)));
        heroes += usize::from(!menu.is_empty());
        clips += menu.len();
    }
    println!("{heroes} heroes with menu clips, {clips} clips; not named ui_: {unnamed:?}");
}
