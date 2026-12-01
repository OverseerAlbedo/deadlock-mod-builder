//! The model's own arms (`own_arms::apply`) on a small made-up hero and model.
use deadlock_preparation::own_arms::{self, HeroPoses, Pose, PoseFrame};
use deadlock_skeleton::{export::PreparedMesh, Skeleton};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// A hero with two arms along y (identity turns), a palm bone per hand and a
/// gun bone under the right hand.
fn hero() -> Skeleton {
    let bones: [(&str, i32, [f64; 3]); 14] = [
        ("root", -1, [0., 0., 0.]),
        ("spine_3", 0, [0., 0., 50.]),
        ("clavicle_L", 1, [0., 2., 5.]),
        ("arm_upper_L", 2, [0., 6., 0.]),
        ("arm_lower_L", 3, [0., 10., 0.]),
        ("hand_L", 4, [0., 10., 0.]),
        ("finger_middle_0_L", 5, [0., 3., 0.]),
        ("clavicle_R", 1, [0., -2., 5.]),
        ("arm_upper_R", 7, [0., -6., 0.]),
        ("arm_lower_R", 8, [0., -10., 0.]),
        ("hand_R", 9, [0., -10., 0.]),
        ("finger_middle_0_R", 10, [0., -3., 0.]),
        ("weapon_hand_R", 10, [1., -2., 0.]),
        ("head", 1, [0., 0., 10.]),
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
/// The model's own arms are narrower and shorter: its joints after the fit.
fn fit() -> Value {
    let joints = [("Clav", "clavicle", 1.5), ("Up", "arm_upper", 6.), ("Low", "arm_lower", 14.), ("Hand", "hand", 22.), ("Mid", "finger_middle_0", 24.)];
    let (mut maps, mut source, mut mapping, mut parents) = (json!({}), json!({}), json!({}), json!({}));
    let identity = json!([[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]]);
    for (side, sign) in [("L", 1.), ("R", -1.)] {
        let mut parent = Value::Null;
        for (own, hero, y) in joints {
            let name = format!("{own}.{side}");
            maps[&name] = identity.clone();
            source[&name] = json!([[1., 0., 0., 0.], [0., 1., 0., sign * y], [0., 0., 1., 55.], [0., 0., 0., 1.]]);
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
/// The hero at rest and with the forearms turned a quarter about x.
fn poses(skeleton: &Skeleton) -> HeroPoses {
    let world = |turn: bool| -> BTreeMap<String, Pose> {
        let mut out: Vec<([f64; 3], [f64; 4])> = vec![];
        for i in 0..skeleton.names.len() {
            let rot = if turn && skeleton.names[i].starts_with("arm_lower") { [std::f64::consts::FRAC_1_SQRT_2, 0., 0., std::f64::consts::FRAC_1_SQRT_2] } else { [0., 0., 0., 1.] };
            let p = skeleton.parents[i];
            let local = skeleton.positions[i];
            out.push(if p < 0 { (local, rot) } else {
                let (pp, pq) = out[p as usize];
                // rotate local by parent turn (only a quarter about x or none)
                let r = if pq[0] != 0. { [local[0], -local[2], local[1]] } else { local };
                let q = if pq[0] != 0. { pq } else { rot };
                ([pp[0] + r[0], pp[1] + r[1], pp[2] + r[2]], q)
            });
        }
        let wanted: BTreeSet<String> = own_arms::pose_bones(skeleton).into_iter().collect();
        skeleton.names.iter().zip(out).filter(|(n, _)| wanted.contains(*n)).map(|(n, (p, q))| (n.clone(), Pose { position: p, rotation: q })).collect()
    };
    HeroPoses {
        policy: own_arms::POSES_POLICY.into(),
        stand: Some("stand".into()),
        clips: vec!["stand".into(), "bend".into()],
        skipped: vec![],
        frames: vec![PoseFrame { clip: "stand".into(), at: 0., bones: world(false) }, PoseFrame { clip: "bend".into(), at: 0., bones: world(true) }],
    }
}

#[test]
fn the_arms_get_bones_of_their_own_and_the_hands_follow_the_hero() {
    let mut skeleton = hero();
    let hero_count = skeleton.names.len();
    let poses = poses(&skeleton);
    assert_eq!(own_arms::pose_bones(&skeleton), ["arm_lower_L", "arm_lower_R", "arm_upper_L", "arm_upper_R", "clavicle_L", "clavicle_R", "hand_L", "hand_R", "spine_3"]);
    let arm = |side: &str| -> Vec<(String, f64)> { ["clavicle", "arm_upper", "arm_lower", "hand", "finger_middle_0"].iter().map(|b| (format!("{b}_{side}"), 0.2)).collect() };
    let left = arm("L");
    let right = arm("R");
    let mut meshes = vec![
        mesh("body", &[&[("spine_3", 1.)], &left.iter().map(|(n, w)| (n.as_str(), *w)).collect::<Vec<_>>(), &right.iter().map(|(n, w)| (n.as_str(), *w)).collect::<Vec<_>>()]),
        mesh("gun", &[&[("weapon_hand_R", 1.)]]),
    ];
    let guns = BTreeSet::from(["gun".to_string()]);
    let plan = own_arms::apply(&mut skeleton, &mut meshes, &fit(), &poses, &guns, &BTreeSet::new()).unwrap();
    assert_eq!(plan.policy, own_arms::POLICY);
    assert_eq!(plan.form, Some(own_arms::FORM));
    // Twins of the skinned arm bones only; the gun bone keeps following the hero.
    let twins: BTreeSet<&str> = plan.twins.iter().map(|t| t.hero.as_str()).collect();
    assert_eq!(twins, ["arm_lower_L", "arm_lower_R", "arm_upper_L", "arm_upper_R", "clavicle_L", "clavicle_R", "finger_middle_0_L", "finger_middle_0_R", "hand_L", "hand_R"].into_iter().collect());
    assert_eq!(meshes[1].weights[0], vec![("weapon_hand_R".to_string(), 1.)], "the gun's skin stays on the hero's gun bone");
    assert!(meshes[0].weights[1].iter().all(|(n, _)| n.starts_with(own_arms::PREFIX)) && meshes[0].weights[0][0].0 == "spine_3");
    // Each twin sits at the model's own joint with its hero bone's turn.
    let own = |name: &str| plan.twins.iter().find(|t| t.hero == name).unwrap().own_position;
    assert_eq!(own("arm_upper_L"), [0., 6., 55.]);
    assert_eq!(own("hand_R"), [0., -22., 55.]);
    // The right hand carries the gun bone's place, the left the palm centre.
    let hand = |side: &str| plan.hands.iter().find(|h| h.side == side).unwrap();
    assert_eq!(hand("R").carried, "weapon_hand_R");
    assert_eq!(hand("L").carried, "");
    let ratio = plan.palm_ratio["L"];
    assert!((ratio - 2. / 3.).abs() < 1e-12);
    assert_eq!(hand("L").point, [0., 1.5, 0.]);
    assert!((hand("L").offset[1] - 1.5 * (1. - ratio)).abs() < 1e-12);
    // Elbow points are fitted from the poses and stored to the step; their wrist gap is recorded.
    for side in ["L", "R"] {
        let h = hand(side);
        assert!(h.elbow.iter().all(|v| ((v * 100.).round() / 100. - v).abs() < 1e-12), "{:?}", h.elbow);
        assert_eq!(h.gap.as_ref().unwrap().poses, 2);
    }
    // The added bones are all in the skeleton, every constraint moves an added
    // bone and follows a hero bone or an added bone, and aims have their up bones.
    let names: BTreeSet<&str> = skeleton.names.iter().map(String::as_str).collect();
    let added = plan.bones();
    assert_eq!(skeleton.names.len(), hero_count + added.len());
    assert!(added.iter().all(|b| b.starts_with(own_arms::PREFIX) && names.contains(b.as_str())));
    for c in &plan.constraints {
        assert!(added.contains(&c.slave), "{}", c.slave);
        assert!(names.contains(c.target.as_str()));
        assert_eq!(c.kind == "aim", c.up.is_some() && c.aim_offset.is_some(), "{c:?}");
    }
    assert!(plan.slaves().is_subset(&added));
    // The carried form: no added bone hangs from a hero bone except the clavicle twins.
    for a in &plan.added {
        assert!(a.parent.starts_with(own_arms::PREFIX), "{} hangs from {}", a.name, a.parent);
    }
    // Per side: the clavicle first, then its carriers; the hand's place right after its turn.
    assert_eq!((plan.constraints[0].kind.as_str(), plan.constraints[0].slave.as_str()), ("orient", "dmb_own_clavicle_L"));
    assert!(plan.constraints[1].slave.starts_with("dmb_own_hf_at_"));
    let at = |kind: &str, slave: &str| plan.constraints.iter().position(|c| c.kind == kind && c.slave == slave).unwrap();
    assert_eq!(at("point", "dmb_own_hand_L"), at("orient", "dmb_own_hand_L") + 1);
    // The record reads back as written.
    let text = serde_json::to_string(&plan).unwrap();
    assert_eq!(serde_json::from_str::<own_arms::Plan>(&text).unwrap(), plan);
}

/// World place of every bone of `skeleton` by name (identity turns only, as in `hero`).
fn places(skeleton: &Skeleton) -> BTreeMap<String, [f64; 3]> {
    let state = deadlock_skeleton::transforms::bind_state(skeleton).unwrap();
    skeleton.names.iter().cloned().zip(state.world.iter().map(|m| [m[0][3], m[1][3], m[2][3]])).collect()
}

#[test]
fn kept_moving_parts_on_an_arm_hang_from_its_own_bone() {
    let mut skeleton = hero();
    // An arm bone without skin (a twist helper), and kept moving parts the way
    // the preparation adds them: a sleeve on the forearm, a band on the twist
    // helper and a charm on the gun bone.
    let mut push = |name: &str, parent: &str, position: [f64; 3]| {
        let p = skeleton.names.iter().position(|n| n == parent).unwrap() as i32;
        skeleton.names.push(name.into());
        skeleton.parents.push(p);
        skeleton.positions.push(position);
        skeleton.rotations.push([0., 0., 0., 1.]);
        skeleton.scales.push(1.);
        skeleton.flags.push(0x40);
    };
    push("arm_twist_L", "arm_upper_L", [0., 5., 0.]);
    let hero_count = 15;
    push("dmb_secondary_sleeve", "arm_lower_L", [0., 4., -1.]);
    push("dmb_secondary_sleeve_1", "dmb_secondary_sleeve", [0., 0., -2.]);
    push("dmb_secondary_band", "arm_twist_L", [0., 0., 1.]);
    push("dmb_secondary_charm", "weapon_hand_R", [0., 0., -1.]);
    let poses = poses(&skeleton);
    let arm = |side: &str| -> Vec<(String, f64)> { ["clavicle", "arm_upper", "arm_lower", "hand", "finger_middle_0"].iter().map(|b| (format!("{b}_{side}"), 0.2)).collect() };
    let (left, right) = (arm("L"), arm("R"));
    let mut meshes = vec![
        mesh("body", &[&left.iter().map(|(n, w)| (n.as_str(), *w)).collect::<Vec<_>>(), &right.iter().map(|(n, w)| (n.as_str(), *w)).collect::<Vec<_>>()]),
        mesh("sleeve", &[&[("dmb_secondary_sleeve", 0.5), ("dmb_secondary_sleeve_1", 0.5)]]),
    ];
    let anchors = BTreeSet::from(["arm_lower_L".to_string(), "arm_twist_L".to_string(), "weapon_hand_R".to_string()]);
    let plan = own_arms::apply(&mut skeleton, &mut meshes, &fit(), &poses, &BTreeSet::new(), &anchors).unwrap();
    let twins = own_arms::twinned(&plan);
    assert!(twins.contains("arm_twist_L"), "an arm bone a part hangs from gets a twin without skin of its own");
    assert!(!twins.contains("weapon_hand_R"), "a bone below the hand without skin stays the hero's");
    assert_eq!(meshes[1].weights[0][0].0, "dmb_secondary_sleeve", "a kept part keeps its own skin");
    let before = places(&skeleton);
    let parts = [("dmb_secondary_sleeve", "arm_lower_L"), ("dmb_secondary_band", "arm_twist_L"), ("dmb_secondary_charm", "weapon_hand_R")]
        .map(|(a, b)| (a.to_string(), b.to_string()));
    let rehung = own_arms::rehang(&mut skeleton, &plan, &parts).unwrap();
    assert_eq!(rehung.iter().map(|r| (r.root.as_str(), r.twin.as_str())).collect::<Vec<_>>(),
        [("dmb_secondary_sleeve", "dmb_own_arm_lower_L"), ("dmb_secondary_band", "dmb_own_arm_twist_L")]);
    let parent = |name: &str| {
        let i = skeleton.names.iter().position(|n| n == name).unwrap();
        skeleton.names[skeleton.parents[i] as usize].clone()
    };
    assert_eq!(parent("dmb_secondary_sleeve"), "dmb_own_arm_lower_L");
    assert_eq!(parent("dmb_secondary_sleeve_1"), "dmb_secondary_sleeve");
    assert_eq!(parent("dmb_secondary_band"), "dmb_own_arm_twist_L");
    assert_eq!(parent("dmb_secondary_charm"), "weapon_hand_R", "a charm on the gun stays on the hero's gun bone");
    // Nothing moved; the hero's bones come first, the re-hung parts last, parents first.
    let after = places(&skeleton);
    for (name, p) in &before {
        assert!((0..3).all(|k| (after[name][k] - p[k]).abs() < 1e-9), "{name} moved");
    }
    assert_eq!(skeleton.names[..hero_count], hero().names.iter().cloned().chain(["arm_twist_L".to_string()]).collect::<Vec<_>>()[..]);
    assert_eq!(skeleton.names[skeleton.names.len() - 3..], ["dmb_secondary_sleeve", "dmb_secondary_sleeve_1", "dmb_secondary_band"]);
    assert!((0..skeleton.names.len()).all(|i| skeleton.parents[i] < i as i32));
    // Without a part on an arm the skeleton is left exactly as it is.
    let mut again = skeleton.clone();
    assert!(own_arms::rehang(&mut again, &plan, &parts[2..]).unwrap().is_empty());
    assert_eq!(again, skeleton);
}

#[test]
fn a_hero_with_extreme_proportions_is_known_before_blender_runs() {
    let (long_arm, asymmetry, short_legs) = own_arms::EXTREME_LIMITS;
    let script = include_str!("../resources/blender/retarget.py");
    let line = format!("\nLONG_ARM, ARM_ASYMMETRY, SHORT_LEGS = {long_arm:.2}, {asymmetry:.2}, {short_legs:.2}\n");
    assert!(script.contains(&line), "retarget.py limits differ from {line}");
    // The page knows it before the check runs (the Model fitting card is not offered for such a hero).
    let models = include_str!("../../../../src/preparation/models.ts");
    let page = format!("export const OWN_ARMS_EXTREME_LIMITS=[{long_arm:.2},{asymmetry:.2},{short_legs:.2}] as const;");
    assert!(models.contains(&page), "models.ts limits differ from {page}");
    // A made-up hero: torso 20 in, arms 9 + 9 in, legs 16 + 16 in (ordinary).
    let joints = |arm: f64, leg: f64| -> Vec<deadlock_skeleton::transforms::PreparedBone> {
        let mut at = vec![("pelvis", [0., 0., 40.]), ("head", [0., 0., 60.])];
        for (s, y) in [("L", 5.), ("R", -5.)] {
            at.extend([(format!("upper_{s}"), [0., y, 55.]), (format!("lower_{s}"), [0., y * (1. + arm / 5.), 55.]), (format!("hand_{s}"), [0., y * (1. + 2. * arm / 5.), 55.])].map(|(n, p)| (Box::leak(n.into_boxed_str()) as &str, p)));
            at.extend([(format!("thigh_{s}"), [0., y / 2., 40.]), (format!("shin_{s}"), [0., y / 2., 40. - leg]), (format!("foot_{s}"), [0., y / 2., 40. - 2. * leg])].map(|(n, p)| (Box::leak(n.into_boxed_str()) as &str, p)));
        }
        at.into_iter().map(|(name, position)| serde_json::from_value(json!({"name": name, "parent": null, "local_position": position, "local_rotation": [0., 0., 0., 1.], "local_scale": 1., "position": position, "matrix": [[1.,0.,0.,position[0]],[0.,1.,0.,position[1]],[0.,0.,1.,position[2]],[0.,0.,0.,1.]], "inverse_bind_matrix": [[1.,0.,0.,-position[0]],[0.,1.,0.,-position[1]],[0.,0.,1.,-position[2]],[0.,0.,0.,1.]], "length": 1.})).unwrap()).collect()
    };
    let mut roles: BTreeMap<String, String> = [("pelvis", "pelvis"), ("head", "head")].map(|(a, b)| (a.to_string(), b.to_string())).into();
    for s in ["L", "R"] {
        for (role, bone) in [("upperarm", "upper"), ("forearm", "lower"), ("hand", "hand"), ("thigh", "thigh"), ("shin", "shin"), ("foot", "foot")] {
            roles.insert(format!("{role}_{s}"), format!("{bone}_{s}"));
        }
    }
    assert!(!own_arms::extreme_hero(&joints(9., 16.), &roles), "ordinary proportions");
    assert!(own_arms::extreme_hero(&joints(9., 12.), &roles), "short legs (1.2 torso lengths)");
    assert!(own_arms::extreme_hero(&joints(11., 16.), &roles), "long arms (1.1 torso lengths)");
    roles.remove("head");
    assert!(!own_arms::extreme_hero(&joints(9., 12.), &roles), "without the roles the worker decides");
}

#[test]
fn without_the_hero_poses_or_the_fit_nothing_is_made() {
    let mut skeleton = hero();
    let mut meshes = vec![mesh("body", &[&[("arm_upper_L", 1.), ("arm_upper_R", 1.), ("hand_L", 1.), ("hand_R", 1.), ("arm_lower_L", 1.), ("arm_lower_R", 1.)]])];
    let error = own_arms::apply(&mut skeleton, &mut meshes, &fit(), &HeroPoses::default(), &BTreeSet::new(), &BTreeSet::new()).unwrap_err().to_string();
    assert!(error.contains(own_arms::NO_POSES), "{error}");
    let poses = poses(&skeleton);
    let error = own_arms::apply(&mut skeleton, &mut meshes, &json!({}), &poses, &BTreeSet::new(), &BTreeSet::new()).unwrap_err().to_string();
    assert!(error.contains(own_arms::NO_FIT_FILE), "{error}");
}
