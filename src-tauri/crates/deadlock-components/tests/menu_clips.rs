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

#[path = "support/menu_graph.rs"]
mod menu_graph;
use motion::MenuPlace::{Click, Hover, Shop};

fn places(data: &Value) -> Vec<(String, Vec<motion::MenuPlace>)> {
    motion::menu_places(data).into_iter().map(|(clip, at)| (clip, at.into_iter().collect())).collect()
}

/// Each clip of the menu graph plays where its state does: the state is the
/// one whose condition compares the game's value with "hero_select" (the
/// hero hovered on the hero selection screen), "hero_info" (the moment the
/// hero is picked) or "shop" (the shop during a match). Other states are no
/// place a player sees, so a clip only there has no place.
#[test]
fn a_menu_clip_plays_where_the_graph_s_states_put_it() {
    let data = menu_graph::graph(&menu_graph::game_shape(
        "c/ui_shop.vnmclip",
        "c/ui_hero_info.vnmclip",
        "c/ui_main_menu.vnmclip",
        "c/ui_matchmaking.vnmclip",
        "c/ui_hero_select.vnmclip",
        "c/ui_hero_reveal.vnmclip",
    ));
    assert_eq!(places(&data), [("c/ui_hero_info.vnmclip_c".into(), vec![Click]), ("c/ui_hero_select.vnmclip_c".into(), vec![Hover]), ("c/ui_shop.vnmclip_c".into(), vec![Shop])]);
}

/// One file on several states plays on each of their places; the name of the
/// file says nothing (a shop idle on the hero-picked state, a hero select
/// pose on the main menu state too); a clip under follow-bone nodes is found.
#[test]
fn one_file_can_play_on_several_places_whatever_its_name() {
    let data = menu_graph::graph(&menu_graph::game_shape(
        "c/ui_shop_idle.vnmclip",
        "c/ui_shop_idle.vnmclip",
        "c/ui_hero_select.vnmclip",
        "c/ui_shop_idle.vnmclip",
        "c/ui_hero_select.vnmclip",
        "c/ui_hero_reveal.vnmclip",
    ));
    assert_eq!(places(&data), [("c/ui_hero_select.vnmclip_c".into(), vec![Hover]), ("c/ui_shop_idle.vnmclip_c".into(), vec![Click, Shop])]);
    // The hero-picked state's file under two follow-bone nodes (as the reveal's is).
    let mut shape = menu_graph::game_shape("c/a.vnmclip", "c/b.vnmclip", "c/c.vnmclip", "c/d.vnmclip", "c/e.vnmclip", "c/f.vnmclip");
    shape[1].follow = 2;
    assert!(places(&menu_graph::graph(&shape)).contains(&("c/b.vnmclip_c".into(), vec![Click])));
    // The state without an entry condition is found by the transitions into it.
    let mut shape = menu_graph::game_shape("c/a.vnmclip", "c/b.vnmclip", "c/c.vnmclip", "c/d.vnmclip", "c/e.vnmclip", "c/f.vnmclip");
    shape[4].entry = false;
    assert!(places(&menu_graph::graph(&shape)).contains(&("c/e.vnmclip_c".into(), vec![Hover])));
}

/// A graph the reader does not understand gives no places, never an error:
/// the catalog serves every hero's Motion page.
#[test]
fn a_graph_that_cannot_be_read_gives_no_places() {
    assert!(motion::menu_places(&Value::new(Kind::Object(vec![]))).is_empty());
    let mut data = menu_graph::graph(&menu_graph::game_shape("c/a.vnmclip", "c/b.vnmclip", "c/c.vnmclip", "c/d.vnmclip", "c/e.vnmclip", "c/f.vnmclip"));
    let Kind::Object(rows) = &mut data.kind else { panic!() };
    rows.retain(|(k, _)| k != "m_resources");
    assert!(motion::menu_places(&data).is_empty());
}

/// The fixture hero has no menu graph: nothing moves off the Motion page.
#[test]
fn a_model_without_a_menu_graph_has_no_menu_clips() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/components_dir.vpk");
    let archive = deadlock_vpk::Vpk::open(fixture).unwrap();
    let listed = motion::catalog(&archive, "models/heroes_wip/test/test.vmdl_c", &CancellationToken::new(), |_| {}).unwrap();
    assert!(!listed.is_empty());
    assert!(listed.iter().all(|c| c.details.menu_screen.is_none() && c.details.menu_places.is_empty()));
    assert!(serde_json::to_value(&listed[0]).unwrap().get("menu_screen").is_none(), "absent from the answer");
    assert!(serde_json::to_value(&listed[0]).unwrap().get("menu_places").is_none(), "absent from the answer");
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

/// The installed game (`DMB_PAK`): where each roster hero's menu clips play,
/// printed per hero; two heroes checked against their decoded graphs (a shop
/// idle on the shop and on the hero-picked state; a hero whose hero-picked
/// state plays a gameplay clip, which stays off the menu list).
#[test]
#[ignore = "needs the game (DMB_PAK)"]
fn the_game_s_menu_clips_play_where_the_graph_s_states_put_them() {
    let Some(pak) = std::env::var("DMB_PAK").ok().filter(|v| !v.is_empty()) else { return };
    let archive = deadlock_vpk::Vpk::open(std::path::Path::new(&pak)).unwrap();
    let places = |model: &str| -> Vec<(String, Vec<motion::MenuPlace>)> {
        motion::catalog(&archive, model, &CancellationToken::new(), |_| {}).unwrap().into_iter().filter(|c| c.details.menu_screen.is_some()).map(|c| (c.row.label, c.details.menu_places)).collect()
    };
    assert_eq!(places("models/heroes_wip/abrams/abrams.vmdl"), [("ui_hero_select".into(), vec![Hover]), ("ui_shop_idle".into(), vec![Click, Shop])]);
    assert_eq!(places("models/heroes_wip/fencer/fencer.vmdl"), [("ui_hero_mvp".into(), vec![]), ("ui_hero_select".into(), vec![Hover]), ("ui_shop".into(), vec![Shop])]);
    let (mut heroes, mut select_on_click) = (0, vec![]);
    for hero in deadlock_components::heroes::roster().unwrap() {
        let Ok(listed) = motion::catalog(&archive, &hero.path, &CancellationToken::new(), |_| {}) else { continue };
        let menu: Vec<_> = listed.iter().filter(|c| c.details.menu_screen.is_some()).collect();
        if menu.is_empty() {
            continue;
        }
        heroes += 1;
        println!("{}: {}", hero.name, menu.iter().map(|c| format!("{} {:?}", c.row.label, c.details.menu_places)).collect::<Vec<_>>().join(", "));
        assert!(listed.iter().all(|c| c.details.menu_screen.is_some() || c.details.menu_places.is_empty()), "{}: only menu clips have places", hero.name);
        if menu.iter().any(|c| c.row.label.eq_ignore_ascii_case("ui_hero_select") && c.details.menu_places.contains(&Click)) {
            select_on_click.push(hero.name.clone());
        }
    }
    println!("{heroes} heroes with menu clips; hero select pose also on the hero-picked state: {select_on_click:?}");
    assert!(heroes > 30);
}

#[path = "support/menu_map.rs"]
mod menu_map;

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4)
}

/// The hero selection camera is read from the hero's selection map: the
/// first `point_camera`, in the space of the first hero prop (the hero's
/// model, matched without case or `_c`): moved to the prop's place and
/// turned back by its yaw. Another hero's map, a map without a camera, or a
/// lump the reader does not understand gives none.
#[test]
fn the_selection_camera_stands_where_the_map_puts_it_in_the_hero_s_own_space() {
    use menu_map::{entity, lump};
    let hero = "models/heroes_wip/test/test.vmdl";
    let map = lump(&[
        entity("worldspawn", "", [0.; 3], 0.),
        entity("prop_dynamic", "models/props/crate.vmdl", [500., 0., 0.], 0.),
        entity("prop_dynamic", "models/heroes_wip/TEST/test.vmdl", [10., 20., -5.], 90.),
        entity("point_camera", "", [10., 120., 65.], 270.),
        entity("point_camera", "", [0., 0., 0.], 0.),
    ]);
    // 100 in along the world's +y = the prop's forward after a 90° yaw.
    let camera = motion::selection_camera(&map, hero).expect("a camera");
    assert!(near(camera, [100., 0., 70.]), "{camera:?}");
    assert!(near(motion::selection_camera(&map, "models/heroes_wip/test/test.vmdl_c").unwrap(), camera));
    assert_eq!(motion::selection_camera(&map, "models/heroes_wip/other/other.vmdl"), None, "another hero's map");
    let no_camera = lump(&[entity("prop_dynamic", hero, [0.; 3], 0.)]);
    assert_eq!(motion::selection_camera(&no_camera, hero), None);
    assert_eq!(motion::selection_camera(&Value::new(Kind::Object(vec![])), hero), None);
    // Places and angles kept as arrays of numbers read the same.
    let arrays = menu_map::lump_with_arrays(&[entity("prop_dynamic", hero, [10., 20., -5.], 90.), entity("point_camera", "", [10., 120., 65.], 270.)]);
    assert!(near(motion::selection_camera(&arrays, hero).expect("a camera"), [100., 0., 70.]));
}

/// The maps sit beside the game archive (`maps/ui/hero_prefabs/<name>.vpk`);
/// the hero's is found by its prop, whatever the map's name. Without the
/// folder there is no camera, never an error.
#[test]
fn the_selection_camera_is_found_in_the_maps_beside_the_game_archive() {
    use menu_map::{entity, write_map};
    let dir = tempfile::tempdir().unwrap();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/components_dir.vpk");
    std::fs::copy(&fixture, dir.path().join("pak01_dir.vpk")).unwrap();
    let archive = deadlock_vpk::Vpk::open(dir.path().join("pak01_dir.vpk")).unwrap();
    let hero = "models/heroes_wip/test/test.vmdl";
    assert_eq!(motion::selection_camera_of(&archive, hero), None, "no maps folder");
    write_map(dir.path(), "aaa", &[entity("prop_dynamic", "models/heroes_wip/other/other.vmdl", [0.; 3], 0.), entity("point_camera", "", [5., 0., 0.], 180.)]);
    write_map(dir.path(), "zzz", &[entity("prop_dynamic", hero, [1., 1., 0.], 0.), entity("point_camera", "", [1., 51., 60.], 270.)]);
    std::fs::write(dir.path().join("maps/ui/hero_prefabs/broken.vpk"), b"not an archive").unwrap();
    let camera = motion::selection_camera_of(&archive, hero).expect("the hero's map");
    assert!(near(camera, [0., 50., 60.]), "{camera:?}");
}

/// The installed game (`DMB_PAK`): every roster hero's selection camera, as
/// the reader gives it (direction from the hero's origin, degrees to the left
/// of forward); one hero checked against its decoded map.
#[test]
#[ignore = "needs the game (DMB_PAK)"]
fn the_game_s_selection_cameras_are_read_from_its_maps() {
    let Some(pak) = std::env::var("DMB_PAK").ok().filter(|v| !v.is_empty()) else { return };
    let archive = deadlock_vpk::Vpk::open(std::path::Path::new(&pak)).unwrap();
    let azimuth = |c: [f64; 3]| c[1].atan2(c[0]).to_degrees();
    let apollo = motion::selection_camera_of(&archive, "models/heroes_wip/fencer/fencer.vmdl").expect("a camera");
    assert!((azimuth(apollo) - 76.33).abs() < 0.05, "{apollo:?}");
    let (mut found, mut missing) = (0, vec![]);
    for hero in deadlock_components::heroes::roster().unwrap() {
        match motion::selection_camera_of(&archive, &hero.path) {
            Some(c) => {
                found += 1;
                println!("{}: {:.1}° at {:.1} in, {:.1} in up", hero.name, azimuth(c), c[0].hypot(c[1]), c[2]);
            }
            None => missing.push(hero.name.clone()),
        }
    }
    println!("{found} heroes with a selection camera; none for {missing:?}");
    assert!(found > 40);
}
