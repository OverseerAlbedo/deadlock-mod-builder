//! A moving part unticked on Prepare model leaves the Physics page's own choices
//! when the prepared model is used (`service::keep_motion_roots`, called by
//! `service::handoff`).
use deadlock_preparation::service::keep_motion_roots;
use deadlock_project::customization::SecondaryMotion;
use std::collections::BTreeMap;

fn names(prefix: &str, count: usize) -> Vec<String> {
    (0..count).map(|i| format!("{prefix}_{i:02}")).collect()
}

/// The Physics page saved 17 roots; Prepare model keeps 15 of them.
#[test]
fn roots_no_longer_kept_leave_with_their_profiles_and_part_types() {
    let kept = names("hair", 15);
    let mut saved = kept.clone();
    saved.insert(3, "chest_L".into());
    saved.push("chest_R".into());
    assert_eq!(saved.len(), 17);
    let mut choice = SecondaryMotion {
        enabled: Some(true),
        roots: Some(saved),
        profiles: Some(BTreeMap::from([("chest_L".into(), "soft".into()), ("hair_02".into(), "stiff".into())])),
        part_kinds: Some(BTreeMap::from([("chest_R".into(), "breast".into()), ("hair_04".into(), "tail".into())])),
        ..Default::default()
    };
    keep_motion_roots(&mut choice, &kept);
    assert_eq!(choice.roots.as_deref(), Some(kept.as_slice()), "every kept root stays, in its order");
    assert_eq!(choice.profiles, Some(BTreeMap::from([("hair_02".into(), "stiff".into())])));
    assert_eq!(choice.part_kinds, Some(BTreeMap::from([("hair_04".into(), "tail".into())])));
    assert_eq!(choice.enabled, Some(true));
}

/// Nothing changes while every saved root is kept, and a choice without a list of
/// its own gets none; a list left empty is removed, so every kept part moves.
#[test]
fn kept_roots_and_missing_lists_stay_as_they_are() {
    let kept = names("hair", 3);
    let mut choice = SecondaryMotion { roots: Some(kept[..2].to_vec()), ..Default::default() };
    let before = choice.clone();
    keep_motion_roots(&mut choice, &kept);
    assert_eq!(choice, before);
    let mut plain = SecondaryMotion { enabled: Some(true), ..Default::default() };
    keep_motion_roots(&mut plain, &kept);
    assert_eq!(plain, SecondaryMotion { enabled: Some(true), ..Default::default() });
    let mut gone = SecondaryMotion { roots: Some(vec!["chest_L".into()]), ..Default::default() };
    keep_motion_roots(&mut gone, &kept);
    assert_eq!(gone.roots, None);
}
