//! The model's own ankles (`own_arms::add_own_ankles`, Feet on the floor →
//! Shorten the shins) on a small made-up hero and model.
use deadlock_preparation::own_arms::{self, Plan};
use deadlock_skeleton::{export::PreparedMesh, Skeleton};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// A hero with two legs (identity turns): thigh, shin, ankle and ball, and a
/// marker under each ankle that carries no skin.
fn hero() -> Skeleton {
    let bones: [(&str, i32, [f64; 3]); 12] = [
        ("root", -1, [0., 0., 0.]),
        ("pelvis", 0, [0., 0., 40.]),
        ("leg_upper_L", 1, [0., 4., 0.]),
        ("leg_lower_L", 2, [0., 0., -18.]),
        ("ankle_L", 3, [0., 0., -18.]),
        ("ball_L", 4, [4., 0., -3.]),
        ("foot_marker_L", 4, [0., 0., -4.]),
        ("leg_upper_R", 1, [0., -4., 0.]),
        ("leg_lower_R", 7, [0., 0., -18.]),
        ("ankle_R", 8, [0., 0., -18.]),
        ("ball_R", 9, [4., 0., -3.]),
        ("foot_marker_R", 9, [0., 0., -4.]),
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
/// The model's joints after the fit: hips and knees on the hero's, the feet
/// moved up `lift` inches (the shins were shortened), the left ankle also a
/// little forward.
fn fit(lift: f64) -> Value {
    let joints = [("Thigh", "leg_upper", [0., 4., 40.]), ("Knee", "leg_lower", [0., 4., 22.]), ("Ankle", "ankle", [0., 4., 4. + lift]), ("Toe", "ball", [4., 4., 1. + lift])];
    let (mut maps, mut source, mut mapping, mut parents) = (json!({}), json!({}), json!({}), json!({}));
    let identity = json!([[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]]);
    for (side, sign) in [("L", 1.), ("R", -1.)] {
        let mut parent = Value::Null;
        for (own, hero, at) in joints {
            let name = format!("{own}.{side}");
            let x = if side == "L" && own == "Ankle" { 0.5 } else { at[0] };
            maps[&name] = identity.clone();
            source[&name] = json!([[1., 0., 0., x], [0., 1., 0., sign * at[1]], [0., 0., 1., at[2]], [0., 0., 0., 1.]]);
            mapping[&name] = json!(format!("{hero}_{side}"));
            parents[&name] = parent.clone();
            parent = json!(name);
        }
    }
    json!({"maps": maps, "source": source, "mapping": mapping, "parents": parents})
}
fn mesh(name: &str, rows: &[&[(&str, f64)]]) -> PreparedMesh {
    serde_json::from_value(json!({"name": name, "weights": rows.iter().map(|r| r.iter().map(|(n, w)| json!([n, w])).collect::<Vec<_>>()).collect::<Vec<_>>()})).unwrap()
}
fn places(skeleton: &Skeleton) -> BTreeMap<String, [f64; 3]> {
    let state = deadlock_skeleton::transforms::bind_state(skeleton).unwrap();
    skeleton.names.iter().cloned().zip(state.world.iter().map(|m| [m[0][3], m[1][3], m[2][3]])).collect()
}
fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
}

#[test]
fn the_feet_turn_about_the_models_own_ankles() {
    let mut skeleton = hero();
    let hero_count = skeleton.names.len();
    let mut meshes = vec![mesh("body", &[
        &[("leg_lower_L", 0.5), ("ankle_L", 0.5)],
        &[("ankle_L", 0.6), ("ball_L", 0.4)],
        &[("leg_lower_R", 1.)],
        &[("ankle_R", 1.)],
        &[("ball_R", 1.)],
        &[("pelvis", 1.)],
    ])];
    let mut plan = own_arms::ankles_only();
    assert_eq!((plan.policy.as_str(), plan.form), (own_arms::POLICY, None));
    own_arms::add_own_ankles(&mut skeleton, &mut meshes, &fit(3.5), &BTreeSet::new(), &BTreeSet::new(), &mut plan).unwrap();
    // A twin of each ankle and of the skinned bones below it; the marker without skin stays the hero's.
    let twins: Vec<(&str, &str)> = plan.twins.iter().map(|t| (t.hero.as_str(), t.parent.as_str())).collect();
    assert_eq!(twins, [("ankle_L", "leg_lower_L"), ("ball_L", "dmb_own_ankle_L"), ("ankle_R", "leg_lower_R"), ("ball_R", "dmb_own_ankle_R")]);
    // Each ankle twin sits at the model's own ankle; the bones below it keep the hero's offsets from it.
    let world = places(&skeleton);
    assert!(close(world["dmb_own_ankle_L"], [0.5, 4., 7.5]), "{:?}", world["dmb_own_ankle_L"]);
    assert!(close(world["dmb_own_ankle_R"], [0., -4., 7.5]));
    assert!(close(world["dmb_own_ball_L"], [4.5, 4., 4.5]), "{:?}", world["dmb_own_ball_L"]);
    let twin = |hero: &str| plan.twins.iter().find(|t| t.hero == hero).unwrap();
    assert!((twin("ankle_R").moved_inches - 3.5).abs() < 1e-9);
    assert_eq!(twin("ankle_L").source.as_deref(), Some("Ankle.L"));
    // Each twin takes its hero bone's turn (orient), and nothing else is constrained.
    assert_eq!(plan.constraints.len(), 4);
    for (c, t) in plan.constraints.iter().zip(&plan.twins) {
        assert_eq!((c.kind.as_str(), c.slave.as_str(), c.target.as_str()), ("orient", t.twin.as_str(), t.hero.as_str()));
        assert!(close(c.slave_position, t.own_position));
    }
    assert!(plan.added.is_empty() && plan.hands.is_empty());
    // The skin on the ankles and the bones below them moves to the twins, weights unchanged.
    let rows = &meshes[0].weights;
    assert_eq!(rows[0], vec![("leg_lower_L".to_string(), 0.5), ("dmb_own_ankle_L".to_string(), 0.5)]);
    assert_eq!(rows[1], vec![("dmb_own_ankle_L".to_string(), 0.6), ("dmb_own_ball_L".to_string(), 0.4)]);
    assert_eq!(rows[2], vec![("leg_lower_R".to_string(), 1.)]);
    assert_eq!(rows[5], vec![("pelvis".to_string(), 1.)]);
    assert!((plan.moved_skin_weight - 3.5).abs() < 1e-9 && (plan.total_skin_weight - 6.).abs() < 1e-9);
    // Every hero bone stays where it was; the twins come after them, parents first.
    let hero_world = places(&hero());
    for (name, p) in &hero_world {
        assert!(close(world[name], *p), "{name} moved");
    }
    assert_eq!(skeleton.names.len(), hero_count + 4);
    assert!((0..skeleton.names.len()).all(|i| skeleton.parents[i] < i as i32));
    assert_eq!(plan.bones(), plan.slaves());
    let text = serde_json::to_string(&plan).unwrap();
    assert_eq!(serde_json::from_str::<Plan>(&text).unwrap(), plan);
}

#[test]
fn kept_moving_parts_on_a_foot_hang_from_its_own_ankle() {
    let mut skeleton = hero();
    let at = skeleton.names.iter().position(|n| n == "ankle_L").unwrap() as i32;
    skeleton.names.push("dmb_secondary_lace".into());
    skeleton.parents.push(at);
    skeleton.positions.push([1., 0., -1.]);
    skeleton.rotations.push([0., 0., 0., 1.]);
    skeleton.scales.push(1.);
    skeleton.flags.push(0x40);
    let mut meshes = vec![mesh("body", &[&[("ankle_R", 1.)], &[("dmb_secondary_lace", 1.)]])];
    let anchors = BTreeSet::from(["ankle_L".to_string()]);
    let mut plan = own_arms::ankles_only();
    own_arms::add_own_ankles(&mut skeleton, &mut meshes, &fit(2.), &BTreeSet::new(), &anchors, &mut plan).unwrap();
    // The left ankle has no skin but carries a part: it still gets its twin; the lace keeps its skin.
    assert!(own_arms::twinned(&plan).contains("ankle_L"));
    assert_eq!(meshes[0].weights[1][0].0, "dmb_secondary_lace");
    let before = places(&skeleton);
    let rehung = own_arms::rehang(&mut skeleton, &plan, &[("dmb_secondary_lace".to_string(), "ankle_L".to_string())]).unwrap();
    assert_eq!(rehung.len(), 1);
    assert_eq!(rehung[0].twin, "dmb_own_ankle_L");
    let after = places(&skeleton);
    for (name, p) in &before {
        assert!(close(after[name], *p), "{name} moved");
    }
}

#[test]
fn own_ankles_join_the_own_arms_and_need_the_fit() {
    // A plan that already holds the own arms keeps them; the ankles come after.
    let mut skeleton = hero();
    let mut meshes = vec![mesh("body", &[&[("ankle_L", 1.)], &[("ankle_R", 1.)]])];
    let mut plan = own_arms::ankles_only();
    plan.form = Some(own_arms::FORM);
    plan.constraints.push(own_arms::Constraint { kind: "orient".into(), slave: "dmb_own_clavicle_L".into(), target: "clavicle_L".into(), slave_position: [0.; 3], slave_rotation: [0., 0., 0., 1.], up: None, aim_offset: None });
    plan.total_skin_weight = 10.;
    own_arms::add_own_ankles(&mut skeleton, &mut meshes, &fit(1.), &BTreeSet::new(), &BTreeSet::new(), &mut plan).unwrap();
    assert_eq!(plan.constraints[0].slave, "dmb_own_clavicle_L");
    assert_eq!(plan.constraints.len(), 3);
    assert!((plan.total_skin_weight - 10.).abs() < 1e-9, "the arms already counted the skin");
    assert!((plan.moved_skin_weight - 2.).abs() < 1e-9);
    // Without the fit of the model's skeleton nothing is made.
    let mut skeleton = hero();
    let mut plan = own_arms::ankles_only();
    let error = own_arms::add_own_ankles(&mut skeleton, &mut meshes, &json!({}), &BTreeSet::new(), &BTreeSet::new(), &mut plan).unwrap_err().to_string();
    assert!(error.contains(deadlock_preparation::fitting::SHINS_NO_FIT_FILE), "{error}");
    assert_eq!(skeleton, hero());
}
