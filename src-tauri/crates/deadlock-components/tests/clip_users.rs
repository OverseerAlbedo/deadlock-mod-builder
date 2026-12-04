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

#[test]
fn no_other_hero_means_no_users() {
    let own = set(&["s.vnmskel"]);
    assert!(motion::users_of(&own, &set(&["c.vnmclip_c"]), Vec::<(&str, BTreeSet<String>, BTreeSet<String>)>::new()).is_empty());
}
