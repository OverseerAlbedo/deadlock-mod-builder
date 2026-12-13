//! Other heroes that play one of the hero's clips: only a hero whose graphs name the clip and
//! who shares a skeleton with the hero (no other hero can play a clip made for that skeleton).
use deadlock_components::motion;
use std::collections::BTreeSet;

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_clip_is_also_used_by_a_hero_whose_graph_names_it_on_the_same_skeleton() {
    let own = set(&["models/heroes_staging/a/a.vnmskel"]);
    let wanted = set(&["models/heroes_staging/a/clip/run.vnmclip_c", "models/heroes_staging/a/clip/jump.vnmclip_c"]);
    let others = vec![
        // Shares the skeleton and names one clip: it plays that clip.
        ("Hero B", set(&["models/heroes_staging/a/a.vnmskel"]), set(&["models/heroes_staging/a/clip/run.vnmclip_c", "models/heroes_staging/b/clip/idle.vnmclip_c"])),
        // Names the clip, but on another skeleton: it cannot play it.
        ("Hero C", set(&["models/heroes_staging/c/c.vnmskel"]), set(&["models/heroes_staging/a/clip/jump.vnmclip_c"])),
        // Shares the skeleton but names none of the clips.
        ("Hero D", set(&["models/heroes_staging/a/a.vnmskel"]), set(&["models/heroes_staging/d/clip/idle.vnmclip_c"])),
    ];
    let users = motion::users_of(&own, &wanted, others);
    assert_eq!(users.len(), 1);
    assert_eq!(users["models/heroes_staging/a/clip/run.vnmclip_c"], vec!["Hero B".to_string()]);
}

/// The installed game (`DMB_PAK`): how many of each roster hero's listed clips another hero
/// plays (`also_used_by`), and how many lie outside the hero's own folders.
#[test]
#[ignore = "needs the game (DMB_PAK)"]
fn the_game_s_clips_other_heroes_play_are_counted() {
    let Some(pak) = std::env::var("DMB_PAK").ok().filter(|v| !v.is_empty()) else { return };
    let archive = deadlock_vpk::Vpk::open(std::path::Path::new(&pak)).unwrap();
    let cancel = deadlock_components::CancellationToken::new();
    let (mut used, mut outside, mut listed) = (0, 0, 0);
    for hero in deadlock_components::heroes::roster().unwrap() {
        let Ok(clips) = motion::catalog(&archive, &hero.path, &cancel, |_| {}) else { continue };
        let tokens = deadlock_components::heroes::tokens(&hero.path).unwrap();
        let rows = deadlock_components::service::AnimationDiscovery::listed(&archive, &hero.path, clips, &cancel);
        let shared: Vec<_> = rows.iter().filter(|r| !r.also_used_by.is_empty()).map(|r| format!("{} ({})", r.row.label, r.also_used_by.join(", "))).collect();
        let foreign: Vec<_> = rows.iter().filter(|r| !deadlock_components::heroes::owned(&r.row.target, &tokens)).map(|r| r.row.target.clone()).collect();
        println!("{}: {} clips, {} also used: {shared:?}; {} outside its folders: {foreign:?}", hero.name, rows.len(), shared.len(), foreign.len());
        (used, outside, listed) = (used + shared.len(), outside + foreign.len(), listed + rows.len());
    }
    println!("{listed} clips listed; {used} also used by another hero; {outside} outside the hero's own folders");
}

#[test]
fn no_other_hero_means_no_users() {
    let own = set(&["s.vnmskel"]);
    assert!(motion::users_of(&own, &set(&["c.vnmclip_c"]), Vec::<(&str, BTreeSet<String>, BTreeSet<String>)>::new()).is_empty());
}
