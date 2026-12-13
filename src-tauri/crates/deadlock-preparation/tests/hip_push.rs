//! The push-out helpers at the front of each hip (`own_arms::add_hip_push`,
//! a project's choice `fitting::HIP_PUSH`) on a small made-up hero and model.
use deadlock_preparation::{fitting, own_arms};
use deadlock_skeleton::{export::PreparedMesh, Skeleton};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// A hero facing +x with two legs (identity turns): pelvis 40 in up, hips
/// 4 in to each side, knees 18 in below them.
fn hero() -> Skeleton {
    let bones: [(&str, i32, [f64; 3]); 10] = [
        ("root", -1, [0., 0., 0.]),
        ("pelvis", 0, [0., 0., 40.]),
        ("leg_upper_L", 1, [0., 4., 0.]),
        ("leg_lower_L", 2, [0., 0., -18.]),
        ("ankle_L", 3, [0., 0., -18.]),
        ("ball_L", 4, [4., 0., -3.]),
        ("leg_upper_R", 1, [0., -4., 0.]),
        ("leg_lower_R", 6, [0., 0., -18.]),
        ("ankle_R", 7, [0., 0., -18.]),
        ("ball_R", 8, [4., 0., -3.]),
    ];
    Skeleton {
        names: bones.iter().map(|b| b.0.to_string()).collect(),
        parents: bones.iter().map(|b| b.1).collect(),
        positions: bones.iter().map(|b| b.2).collect(),
        rotations: vec![[0., 0., 0., 1.]; bones.len()],
        scales: vec![1.; bones.len()],
        flags: vec![0; bones.len()],
    }
}
fn mesh(name: &str, rows: &[([f64; 3], &[(&str, f64)])]) -> PreparedMesh {
    serde_json::from_value(json!({
        "name": name,
        "positions": rows.iter().map(|r| r.0).collect::<Vec<_>>(),
        "weights": rows.iter().map(|r| r.1.iter().map(|(n, w)| json!([n, w])).collect::<Vec<_>>()).collect::<Vec<_>>(),
    }))
    .unwrap()
}
fn places(skeleton: &Skeleton) -> BTreeMap<String, [f64; 3]> {
    let state = deadlock_skeleton::transforms::bind_state(skeleton).unwrap();
    skeleton.names.iter().cloned().zip(state.world.iter().map(|m| [m[0][3], m[1][3], m[2][3]])).collect()
}
fn weight(row: &[(String, f64)], name: &str) -> f64 {
    row.iter().filter(|(n, _)| n == name).map(|(_, w)| *w).sum()
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn a_project_that_never_chose_it_has_it_off() {
    assert!(!fitting::hip_fixes(&deadlock_project::PreparationOptions::default()).push);
}

#[test]
fn helpers_sit_on_the_thigh_line_and_follow_a_thigh_marker() {
    let mut skeleton = hero();
    let count = skeleton.names.len();
    let mut meshes = vec![mesh("body", &[([3., 4., 39.], &[("pelvis", 1.)])])];
    let mut plan = own_arms::ankles_only();
    assert_eq!(own_arms::add_hip_push(&mut skeleton, &mut meshes, &BTreeSet::new(), 4, &mut plan).unwrap(), own_arms::HipPush::Added);
    assert_eq!(skeleton.names[count..], ["dmb_own_hip_push_L", "dmb_own_hip_push_at_L", "dmb_own_hip_push_R", "dmb_own_hip_push_at_R"]);
    let parent = |name: &str| skeleton.names[skeleton.parents[skeleton.names.iter().position(|n| n == name).unwrap()] as usize].clone();
    assert_eq!([parent("dmb_own_hip_push_L"), parent("dmb_own_hip_push_at_L")], ["pelvis", "leg_upper_L"]);
    assert_eq!([parent("dmb_own_hip_push_R"), parent("dmb_own_hip_push_at_R")], ["pelvis", "leg_upper_R"]);
    let at = places(&skeleton);
    for (name, y) in [("dmb_own_hip_push_L", 4.), ("dmb_own_hip_push_at_L", 4.), ("dmb_own_hip_push_R", -4.), ("dmb_own_hip_push_at_R", -4.)] {
        let p = at[name];
        assert!(near(p[0], 0.) && near(p[1], y) && near(p[2], 40. - own_arms::HIP_PUSH_DEPTH), "{name} at {p:?}");
    }
    // The hero's own bones keep their places.
    let before = places(&hero());
    assert!(before.iter().all(|(n, p)| at[n] == *p));
    let points: Vec<_> = plan.constraints.iter().map(|c| (c.kind.as_str(), c.slave.as_str(), c.target.as_str())).collect();
    assert_eq!(points, [("point", "dmb_own_hip_push_L", "dmb_own_hip_push_at_L"), ("point", "dmb_own_hip_push_R", "dmb_own_hip_push_at_R")]);
    assert!(near(plan.constraints[0].slave_position[2], 40. - own_arms::HIP_PUSH_DEPTH));
}

#[test]
fn the_front_of_each_hip_gives_a_share_of_its_pelvis_weight_to_the_helper() {
    let share = own_arms::HIP_PUSH_SHARE;
    let mut skeleton = hero();
    let mut meshes = vec![mesh("body", &[
        // In front of the left hip, 4 in below it, where the area is in full.
        ([3., 4., 36.], &[("pelvis", 0.6), ("leg_upper_L", 0.4)]),
        // Behind it.
        ([-3., 4., 36.], &[("pelvis", 0.6), ("leg_upper_L", 0.4)]),
        // In front of the right hip.
        ([3., -4., 36.], &[("pelvis", 1.)]),
        // In front of the left hip, 6 in above it.
        ([3., 4., 46.], &[("pelvis", 1.)]),
        // In front, but mostly on a moving part.
        ([3., 4., 36.], &[("pelvis", 0.5), ("dmb_secondary_part_0", 0.5)]),
        // In front, already on four bones.
        ([3., 4., 36.], &[("pelvis", 0.4), ("leg_upper_L", 0.3), ("spine_1", 0.2), ("leg_upper_L_TWIST", 0.1)]),
    ])];
    let mut plan = own_arms::ankles_only();
    own_arms::add_hip_push(&mut skeleton, &mut meshes, &BTreeSet::new(), 4, &mut plan).unwrap();
    let rows = &meshes[0].weights;
    assert!(near(weight(&rows[0], "pelvis"), 0.6 * (1. - share)) && near(weight(&rows[0], "dmb_own_hip_push_L"), 0.6 * share) && near(weight(&rows[0], "leg_upper_L"), 0.4));
    assert_eq!(rows[1].len(), 2);
    assert!(near(weight(&rows[2], "dmb_own_hip_push_R"), share) && near(weight(&rows[2], "dmb_own_hip_push_L"), 0.));
    assert_eq!(rows[3], vec![("pelvis".to_string(), 1.)]);
    assert_eq!(rows[4].len(), 2);
    // Over four bones: the smallest weight goes and the total stays; the helper stays.
    assert_eq!(rows[5].len(), 4);
    assert!(near(weight(&rows[5], "leg_upper_L_TWIST"), 0.));
    assert!(near(rows[5].iter().map(|(_, w)| w).sum::<f64>(), 1.));
    assert!(near(weight(&rows[5], "dmb_own_hip_push_L"), 0.4 * share / 0.9));
    assert!(plan.notes.iter().any(|n| n.contains("1 vertices dropped")));
}

#[test]
fn the_share_fades_smoothly_along_the_thigh_and_toward_the_sides() {
    let share = own_arms::hip_push_share;
    let full = own_arms::HIP_PUSH_SHARE;
    // In full from 4 in to 3.5 in below the joint.
    assert!(near(share(-4., 3., 0., 3.), full) && near(share(-3.5, 3., 0., 3.), full));
    assert!(near(full, 0.45));
    // 2 in below the joint, and at the joint itself: less than in full.
    assert!((share(-2., 3., 0., 3.) - 0.3528).abs() < 1e-9);
    assert!(share(0., 3., 0., 3.) > 0. && share(0., 3., 0., 3.) < 0.3 * full);
    // None from 1.5 in above the joint or from 8 in below it.
    assert!(near(share(1.5, 3., 0., 3.), 0.) && near(share(4., 3., 0., 3.), 0.));
    assert!(near(share(-8., 3., 0., 3.), 0.) && share(-6., 3., 0., 3.) > 0.);
    // No sharp edge: half an inch along the body never changes the share by a fifth of its full value.
    let mut up = -9.;
    while up < 3. {
        assert!((share(up + 0.5, 3., 0., 3.) - share(up, 3., 0., 3.)).abs() < 0.2 * full, "at {up}");
        up += 0.25;
    }
    // 60 degrees round from straight ahead, far from the thigh line, toward the body's middle.
    assert!(near(share(-4., 3., 3. * 3f64.sqrt(), 3.), 0.));
    assert!(near(share(-4., 3., 0., 10.), 0.));
    assert!(near(share(-4., 3., -3.6, 3.), 0.));
    assert!(share(-4., 3., -2.5, 3.) > 0. && share(-4., 3., -2.5, 3.) < full);
}

/// `hero()` with its hips `half` in to each side of the middle.
fn hero_with_hips(half: f64) -> Skeleton {
    let mut skeleton = hero();
    for (name, y) in [("leg_upper_L", half), ("leg_upper_R", -half)] {
        let i = skeleton.names.iter().position(|n| n == name).unwrap();
        skeleton.positions[i][1] = y;
    }
    skeleton
}

#[test]
fn a_hero_without_the_usual_leg_bones_gets_no_helpers_and_keeps_every_row() {
    let mut skeleton = hero();
    let i = skeleton.names.iter().position(|n| n == "ball_L").unwrap();
    skeleton.names[i] = "toe_L".into();
    let before = skeleton.clone();
    let rows = mesh("body", &[([3., 4., 36.], &[("pelvis", 0.6), ("leg_upper_L", 0.4)])]);
    let mut meshes = vec![rows.clone()];
    let mut plan = own_arms::ankles_only();
    assert_eq!(own_arms::add_hip_push(&mut skeleton, &mut meshes, &BTreeSet::new(), 4, &mut plan).unwrap(), own_arms::HipPush::NoHeroBone);
    assert_eq!(skeleton.names, before.names);
    assert_eq!(skeleton.positions, before.positions);
    assert_eq!(meshes[0].weights, rows.weights);
    assert!(plan.added.is_empty() && plan.constraints.is_empty());
    assert!(plan.notes.iter().any(|n| n.contains("no ball_L")), "{:?}", plan.notes);
}

#[test]
fn a_row_that_would_lose_the_helper_to_the_limit_keeps_its_own_weights() {
    let share = own_arms::HIP_PUSH_SHARE;
    let mut skeleton = hero();
    // Two bones at a limit of two: the helper would be the smallest of three.
    let rows = mesh("body", &[([3., 4., 36.], &[("pelvis", 0.6), ("leg_upper_L", 0.4)]), ([3., 4., 36.], &[("pelvis", 0.9), ("leg_upper_L", 0.1)])]);
    let mut meshes = vec![rows.clone()];
    let mut plan = own_arms::ankles_only();
    own_arms::add_hip_push(&mut skeleton, &mut meshes, &BTreeSet::new(), 2, &mut plan).unwrap();
    assert_eq!(meshes[0].weights[0], rows.weights[0]);
    // The second row keeps the helper and drops the thigh, its total kept.
    let row = &meshes[0].weights[1];
    assert_eq!(row.len(), 2);
    assert!(near(weight(row, "dmb_own_hip_push_L"), 0.9 * share / 0.9) && near(weight(row, "pelvis"), 0.9 * (1. - share) / 0.9));
    // The notes count only the weight the helper keeps.
    assert!(plan.notes.iter().any(|n| n.starts_with("hip push L: 1 vertices give ")), "{:?}", plan.notes);
    assert!(plan.notes.iter().any(|n| n.contains("1 vertices dropped")), "{:?}", plan.notes);
}

#[test]
fn close_hips_take_both_shares_from_the_rows_own_pelvis_weight() {
    // Hips 2 in to each side: a point in front of the middle is within reach of both.
    let mut skeleton = hero_with_hips(2.);
    let mut meshes = vec![mesh("body", &[([3., 0.5, 37.], &[("pelvis", 1.)]), ([3., -0.5, 37.], &[("pelvis", 1.)])])];
    let mut plan = own_arms::ankles_only();
    own_arms::add_hip_push(&mut skeleton, &mut meshes, &BTreeSet::new(), 4, &mut plan).unwrap();
    let rows = &meshes[0].weights;
    let (near_l, far_r) = (weight(&rows[0], "dmb_own_hip_push_L"), weight(&rows[0], "dmb_own_hip_push_R"));
    assert!(near_l > 0. && far_r > 0., "{:?}", rows[0]);
    // Mirror points give mirror weights.
    assert!(near(near_l, weight(&rows[1], "dmb_own_hip_push_R")) && near(far_r, weight(&rows[1], "dmb_own_hip_push_L")), "{rows:?}");
    // Each share is of the whole pelvis weight.
    let share = |out: f64| own_arms::hip_push_share(-3., 3., out, (9f64 + out * out).sqrt());
    assert!(near(near_l, share(-1.5)) && near(far_r, share(-2.5)), "{near_l} {far_r}");
}
