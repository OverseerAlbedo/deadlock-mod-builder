//! The model's own arms in a pose (`own_arms_pose::Evaluator`): the plan's
//! constraints on a small hand-made rig, and on a plan `own_arms::apply` made
//! for a made-up hero, whose recorded wrist gaps the evaluator must give again.
use deadlock_preparation::own_arms::{self, Constraint, HeroPoses, Plan, Pose, PoseFrame};
use deadlock_preparation::own_arms_pose::{has_own_arms, Evaluator};
use deadlock_skeleton::transforms::{prepare_target, Matrix4};
use deadlock_skeleton::{export::PreparedMesh, Skeleton};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const H: f64 = std::f64::consts::FRAC_1_SQRT_2;

fn skeleton(bones: &[(&str, i32, [f64; 3], [f64; 4])]) -> Skeleton {
    Skeleton {
        names: bones.iter().map(|b| b.0.to_string()).collect(),
        parents: bones.iter().map(|b| b.1).collect(),
        positions: bones.iter().map(|b| b.2).collect(),
        rotations: bones.iter().map(|b| b.3).collect(),
        scales: vec![1.; bones.len()],
        flags: vec![0; bones.len()],
    }
}
fn matrix(q: [f64; 4], p: [f64; 3]) -> Matrix4 {
    let [x, y, z, w] = q;
    [
        [1. - 2. * (y * y + z * z), 2. * (x * y - z * w), 2. * (x * z + y * w), p[0]],
        [2. * (x * y + z * w), 1. - 2. * (x * x + z * z), 2. * (y * z - x * w), p[1]],
        [2. * (x * z - y * w), 2. * (y * z + x * w), 1. - 2. * (x * x + y * y), p[2]],
        [0., 0., 0., 1.],
    ]
}
fn rule(kind: &str, slave: &str, target: &str) -> Constraint {
    Constraint { kind: kind.into(), slave: slave.into(), target: target.into(), slave_position: [0.; 3], slave_rotation: [0., 0., 0., 1.], up: None, aim_offset: None }
}
fn close(a: &Matrix4, b: &Matrix4) -> bool {
    a.iter().flatten().zip(b.iter().flatten()).all(|(x, y)| (x - y).abs() < 1e-9)
}
fn at(m: &Matrix4) -> [f64; 3] {
    [m[0][3], m[1][3], m[2][3]]
}
/// A direction in a bone's own frame, in model space.
fn turned(m: &Matrix4, v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|r| (0..3).map(|c| m[r][c] * v[c]).sum())
}

#[test]
fn orient_point_and_aim_follow_their_targets_in_the_plan_order() {
    let z90 = [0., 0., H, H];
    let rig = skeleton(&[
        ("root", -1, [0., 0., 0.], [0., 0., 0., 1.]),
        ("hero_arm", 0, [0., 0., 10.], [0., 0., 0., 1.]),
        ("copy", 0, [5., 0., 0.], [0., 0., 0., 1.]),
        ("copy_child", 2, [0., 2., 0.], [0., 0., 0., 1.]),
        ("chained", 0, [0., 0., 0.], [0., 0., 0., 1.]),
        ("hero_goal", 0, [0., 10., 0.], [0., 0., 0., 1.]),
        ("pinned", 0, [1., 1., 1.], [0., 0., 0., 1.]),
        ("aimer", 0, [0., 0., 0.], z90),
        ("up_point", 0, [0., 0., 5.], [0., 0., 0., 1.]),
    ]);
    let (target, _) = prepare_target(&rig).unwrap();
    assert!(!has_own_arms(&target));
    // The aim offset as the plan writer makes it: the rest frame (aimed at the
    // goal's rest place, up toward the up point) times the offset is the rest turn.
    let frame = own_arms::aim_frame([0., 0., 0.], [0., 10., 0.], [0., 0., 5.]);
    assert!((frame[3].abs() - 1.).abs() < 1e-12, "the rest frame here is no turn at all: {frame:?}");
    let mut aim = rule("aim", "aimer", "hero_goal");
    aim.up = Some("up_point".into());
    aim.aim_offset = Some(z90);
    let plan = Plan {
        // `chained` follows `copy`, which an earlier rule turns.
        constraints: vec![rule("orient", "copy", "hero_arm"), rule("orient", "chained", "copy"), rule("point", "pinned", "hero_goal"), aim],
        ..Default::default()
    };
    let evaluator = Evaluator::new(&plan, &target).unwrap();
    // A pose: the hero's arm turned a quarter about z, the goal moved.
    let held: BTreeMap<String, Matrix4> = [
        ("root", matrix([0., 0., 0., 1.], [0., 0., 0.])),
        ("hero_arm", matrix(z90, [0., 0., 10.])),
        ("hero_goal", matrix([0., 0., 0., 1.], [3., 4., 0.])),
    ]
    .map(|(n, m)| (n.to_string(), m))
    .into();
    let (pose, steps) = evaluator.pose_traced(&held).unwrap();
    // Orient: the target's turn at the place the parent gives.
    assert!(close(&pose["copy"], &matrix(z90, [5., 0., 0.])));
    // What hangs from a slave follows it.
    assert!(close(&pose["copy_child"], &matrix(z90, [3., 0., 0.])), "{:?}", pose["copy_child"]);
    // A slave whose target is itself a slave takes the target's new turn.
    assert!(close(&pose["chained"], &matrix(z90, [0., 0., 0.])));
    // Point: the target's place, the slave's own turn.
    assert!(close(&pose["pinned"], &matrix([0., 0., 0., 1.], [3., 4., 0.])));
    // Aim: the direction that pointed at the goal at rest points at it now; the up side stays up.
    let rest_aimer = matrix(z90, [0., 0., 0.]);
    let toward_rest = [0, 1, 2].map(|c| (0..3).map(|r| rest_aimer[r][c] * [0., 1., 0.][r]).sum::<f64>());
    let now = turned(&pose["aimer"], toward_rest);
    assert!((0..3).all(|k| (now[k] - [0.6, 0.8, 0.][k]).abs() < 1e-9), "{now:?}");
    let up_rest = [0, 1, 2].map(|c| (0..3).map(|r| rest_aimer[r][c] * [0., 0., 1.][r]).sum::<f64>());
    let up_now = turned(&pose["aimer"], up_rest);
    assert!((0..3).all(|k| (up_now[k] - [0., 0., 1.][k]).abs() < 1e-9), "{up_now:?}");
    assert_eq!(at(&pose["aimer"]), [0., 0., 0.]);
    // Bones the pose holds are never changed; bones nothing moves are not added.
    for (name, m) in &held {
        assert_eq!(&pose[name], m);
    }
    assert!(!pose.contains_key("up_point"));
    assert_eq!(steps.iter().map(|s| (s.kind, s.slave.as_str())).collect::<Vec<_>>(), [("orient", "copy"), ("orient", "chained"), ("point", "pinned"), ("aim", "aimer")]);
    assert_eq!((steps[2].before, steps[2].after), ([1., 1., 1.], [3., 4., 0.]));
    // A rule that names a bone the skeleton lacks is refused, not skipped.
    let mut wrong = plan.clone();
    wrong.constraints.push(rule("orient", "missing", "hero_arm"));
    assert!(Evaluator::new(&wrong, &target).is_err());
    // A later rule that moves a slave's parent carries the slave along.
    let mut late = plan.clone();
    late.constraints.insert(0, rule("orient", "copy_child", "hero_goal"));
    let pose = Evaluator::new(&late, &target).unwrap().pose(&held).unwrap();
    assert!(close(&pose["copy_child"], &matrix(z90, [3., 0., 0.])), "{:?}", pose["copy_child"]);
}

/// The made-up hero of `own_arms.rs`: two arms along y, a palm bone per hand and a gun bone.
fn hero() -> Skeleton {
    let i = [0., 0., 0., 1.];
    skeleton(&[
        ("root", -1, [0., 0., 0.], i),
        ("spine_3", 0, [0., 0., 50.], i),
        ("clavicle_L", 1, [0., 2., 5.], i),
        ("arm_upper_L", 2, [0., 6., 0.], i),
        ("arm_lower_L", 3, [0., 10., 0.], i),
        ("hand_L", 4, [0., 10., 0.], i),
        ("finger_middle_0_L", 5, [0., 3., 0.], i),
        ("clavicle_R", 1, [0., -2., 5.], i),
        ("arm_upper_R", 7, [0., -6., 0.], i),
        ("arm_lower_R", 8, [0., -10., 0.], i),
        ("hand_R", 9, [0., -10., 0.], i),
        ("finger_middle_0_R", 10, [0., -3., 0.], i),
        ("weapon_hand_R", 10, [1., -2., 0.], i),
        ("head", 1, [0., 0., 10.], i),
    ])
}
fn fit() -> Value {
    let joints = [("Clav", "clavicle", 1.5), ("Up", "arm_upper", 6.), ("Low", "arm_lower", 16.), ("Hand", "hand", 26.), ("Mid", "finger_middle_0", 28.)];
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
/// Every hero bone's model-space place and turn with the forearms turned by
/// `turn` about x (no turn, or one of several angles).
fn hero_pose(skeleton: &Skeleton, angle: f64) -> Vec<([f64; 3], [f64; 4])> {
    let q = [(angle / 2.).sin(), 0., 0., (angle / 2.).cos()];
    let rotate = |q: [f64; 4], v: [f64; 3]| -> [f64; 3] {
        let m = matrix(q, [0.; 3]);
        [0, 1, 2].map(|r| (0..3).map(|c| m[r][c] * v[c]).sum())
    };
    let mut out: Vec<([f64; 3], [f64; 4])> = vec![];
    for i in 0..skeleton.names.len() {
        let own = if skeleton.names[i].starts_with("arm_lower") { q } else { [0., 0., 0., 1.] };
        let p = skeleton.parents[i];
        out.push(if p < 0 { (skeleton.positions[i], own) } else {
            let (pp, pq) = out[p as usize];
            let r = rotate(pq, skeleton.positions[i]);
            // Bones below a turned forearm keep its turn (their own turns are none).
            let turn = if pq[0] != 0. { pq } else { own };
            ([pp[0] + r[0], pp[1] + r[1], pp[2] + r[2]], turn)
        });
    }
    out
}

#[test]
fn the_evaluator_gives_the_wrist_gaps_the_plan_recorded() {
    let mut skeleton = hero();
    let hero_names = skeleton.names.clone();
    let angles = [0., 0.4, 0.9, std::f64::consts::FRAC_PI_2, 2.1];
    let wanted: BTreeSet<String> = own_arms::pose_bones(&skeleton, &BTreeMap::new()).into_iter().collect();
    let frames: Vec<PoseFrame> = angles
        .iter()
        .map(|&a| PoseFrame {
            clip: format!("bend {a}"),
            at: 0.,
            bones: hero_names.iter().zip(hero_pose(&skeleton, a)).filter(|(n, _)| wanted.contains(*n)).map(|(n, (p, q))| (n.clone(), Pose { position: p, rotation: q })).collect(),
        })
        .collect();
    let poses = HeroPoses { policy: own_arms::POSES_POLICY.into(), stand: None, clips: frames.iter().map(|f| f.clip.clone()).collect(), skipped: vec![], frames };
    let arm = |side: &str| -> Vec<(String, f64)> { ["clavicle", "arm_upper", "arm_lower", "hand", "finger_middle_0"].iter().map(|b| (format!("{b}_{side}"), 0.2)).collect() };
    let rows: Vec<Vec<(String, f64)>> = vec![arm("L"), arm("R")];
    let mut meshes: Vec<PreparedMesh> = vec![serde_json::from_value(json!({"name": "body", "weights": rows})).unwrap()];
    let plan = own_arms::apply(&mut skeleton, &mut meshes, &fit(), &poses, &BTreeSet::new(), &BTreeSet::new(), &BTreeMap::new()).unwrap();
    let (target, _) = prepare_target(&skeleton).unwrap();
    assert!(has_own_arms(&target));
    let evaluator = Evaluator::new(&plan, &target).unwrap();
    let mut gaps: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for &a in &angles {
        let held: BTreeMap<String, Matrix4> = hero_names.iter().zip(hero_pose(&hero(), a)).map(|(n, (p, q))| (n.clone(), matrix(q, p))).collect();
        let (pose, steps) = evaluator.pose_traced(&held).unwrap();
        for side in ["L", "R"] {
            // The own hand's place before the rule that puts it on the hand target is the end of
            // the own forearm: how far it moves is the wrist gap.
            let hand = format!("{}hand_{side}", own_arms::PREFIX);
            let step = steps.iter().find(|s| s.kind == "point" && s.slave == hand).unwrap();
            let d = (0..3).map(|k| (step.after[k] - step.before[k]).powi(2)).sum::<f64>().sqrt();
            gaps.entry(side.into()).or_default().push(d);
            // The own hand ends on the hand target, which follows the hero's hand.
            assert_eq!(at(&pose[&hand]), at(&pose[&format!("{}hf_hand_{side}", own_arms::PREFIX)]));
        }
        // The own clavicle turns as the hero's does, at the model's own place.
        let clavicle = &pose[&format!("{}clavicle_L", own_arms::PREFIX)];
        assert!(close(&matrix([0., 0., 0., 1.], at(clavicle)), clavicle));
    }
    for hand in &plan.hands {
        let recorded = hand.gap.as_ref().unwrap();
        let mut g = gaps[&hand.side].clone();
        g.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let n = g.len();
        let r = |x: f64| (x * 1000.).round() / 1000.;
        assert_eq!(recorded.poses, n);
        assert_eq!(r(g[((0.5 * (n - 1) as f64).round() as usize).min(n - 1)]), recorded.median, "{}", hand.side);
        assert_eq!(r(g[n - 1]), recorded.largest, "{}", hand.side);
        assert!(recorded.largest > 0., "the poses bend the arm enough to leave a gap");
    }
}
