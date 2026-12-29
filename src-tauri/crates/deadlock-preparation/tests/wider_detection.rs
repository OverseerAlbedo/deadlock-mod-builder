//! The wider moving-part detection: switched on in the app, the same switch
//! and numbers in Rust, Python and TypeScript, and the shared fixture case
//! `wider_detection` (the same case runs in Python and TypeScript).
use deadlock_preparation::{algorithms::Bone, cloak_rules::SWITCHES, secondary_bones as secondary, wider_detection::*};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Whether the file has exactly this line (either line ending).
fn has_line(file: &str, line: &str) -> bool { file.lines().any(|l| l.trim_end_matches('\r') == line) }
fn python(value: bool) -> &'static str { if value { "True" } else { "False" } }

struct Case { source: Vec<Bone>, weighted: Vec<String>, roles: BTreeMap<String, String> }
fn case(data: &Value) -> Case {
    Case {
        source: serde_json::from_value(data["bones"].clone()).unwrap(),
        weighted: serde_json::from_value(data["weighted"].clone()).unwrap(),
        roles: serde_json::from_value(data["roles"].clone()).unwrap(),
    }
}
fn fixture() -> Value { serde_json::from_str(include_str!("fixtures/hanging-chains.json")).unwrap() }
fn groups(c: &Case, wider: bool) -> Vec<secondary::PhysicsGroup> {
    secondary::candidates_wider(&c.source, &c.weighted, &c.roles, &c.roles, None, None, SWITCHES, wider).unwrap()
}
fn roots(c: &Case, wider: bool) -> Vec<String> { groups(c, wider).into_iter().map(|g| g.root).collect() }
fn strings(value: &Value) -> Vec<String> { serde_json::from_value(value.clone()).unwrap() }

/// What this version does: the wider detection is on.
#[test]
fn the_app_s_switch_is_on() {
    assert!(SWITCH);
}

/// Switching the detection is three constants; this test says when one was forgotten.
#[test]
fn the_switch_and_numbers_are_the_same_in_rust_python_and_typescript() {
    let script = include_str!("../resources/blender/secondary_bones.py");
    assert!(has_line(script, &format!("WIDER_DETECTION = {}", python(SWITCH))), "secondary_bones.py has another WIDER_DETECTION");
    assert!(has_line(script, &format!("WIDER_HINTS = ({})", HINTS.iter().map(|h| format!("'{h}'")).collect::<Vec<_>>().join(", "))));
    assert!(has_line(script, &format!("COLLARBONE_HINTS = ({})", COLLARBONE_HINTS.iter().map(|h| format!("'{h}'")).collect::<Vec<_>>().join(", "))));
    assert!(has_line(script, &format!("SIDE_PIECE_BONES = {SIDE_PIECE_BONES}")));
    assert!(has_line(script, &format!("SIDE_PIECE_REACH = {SIDE_PIECE_REACH:?}")));
    assert!(has_line(script, &format!("LIMB_HANG_SHARE = {LIMB_HANG_SHARE:?}")));
    assert!(has_line(script, &format!("LIMB_GAP = {LIMB_GAP:?}")));
    assert!(has_line(script, &format!("LIMB_TIP_GAP = {LIMB_TIP_GAP:?}")));
    assert!(has_line(script, &format!("EXTREMITY_DEGREES = {EXTREMITY_DEGREES:?}")));
    let tuple = |words: &[&str]| format!("({}{})", words.iter().map(|h| format!("'{h}'")).collect::<Vec<_>>().join(", "), if words.len() == 1 { "," } else { "" });
    let digit_words = [("DIGIT_HINTS", &DIGIT_HINTS[..]), ("PINYIN_DIGIT_HINTS", &PINYIN_DIGIT_HINTS[..]), ("EVERYDAY_DIGIT_HINTS", &EVERYDAY_DIGIT_HINTS[..]),
        ("FINGER_NAME_HINTS", &FINGER_NAME_HINTS[..]), ("PINYIN_EVERYDAY_DIGIT_HINTS", &PINYIN_EVERYDAY_DIGIT_HINTS[..])];
    for (name, words) in digit_words {
        assert!(has_line(script, &format!("{name} = {}", tuple(words))), "secondary_bones.py has other {name}");
    }
    let page = include_str!("../../../../src/preparation/secondary-bones.ts");
    assert!(has_line(page, &format!("export const WIDER_DETECTION={SWITCH};")), "secondary-bones.ts has another WIDER_DETECTION");
    assert!(has_line(page, &format!("export const WIDER_HINTS=[{}];", HINTS.iter().map(|h| format!("'{h}'")).collect::<Vec<_>>().join(","))));
    assert!(has_line(page, &format!("export const COLLARBONE_HINTS=[{}];", COLLARBONE_HINTS.iter().map(|h| format!("'{h}'")).collect::<Vec<_>>().join(","))));
    for (name, words) in digit_words {
        assert!(has_line(page, &format!("export const {name}=[{}];", words.iter().map(|h| format!("'{h}'")).collect::<Vec<_>>().join(","))), "secondary-bones.ts has other {name}");
    }
    for (name, value) in [("SIDE_PIECE_BONES", SIDE_PIECE_BONES as f64), ("SIDE_PIECE_REACH", SIDE_PIECE_REACH), ("LIMB_HANG_SHARE", LIMB_HANG_SHARE),
        ("LIMB_GAP", LIMB_GAP), ("LIMB_TIP_GAP", LIMB_TIP_GAP), ("EXTREMITY_DEGREES", EXTREMITY_DEGREES)] {
        assert!(has_line(page, &format!("export const {name}={value};")), "secondary-bones.ts has another {name}");
    }
    // The limb lines: the same twelve roles, each with its two joints.
    for (role, a, b) in LIMB_LINES {
        let side = &role[role.len() - 2..];
        let (a, b) = (&a[..a.len() - 2], &b[..b.len() - 2]);
        assert!(side == "_L" || side == "_R");
        assert!(script.contains(&format!("('{}', '{a}', '{b}')", &role[..role.len() - 2])), "secondary_bones.py LIMB_LINES lacks {role}");
        assert!(page.contains(&format!("['{}','{a}','{b}']", &role[..role.len() - 2])), "secondary-bones.ts LIMB_LINES lacks {role}");
    }
}

/// With the detection off nothing of the case moves and the collarbones and
/// the pair above the breasts are the breasts; with it on the pieces on the
/// limbs, the pieces with side pieces, the chains from one shared joint and
/// the pieces named coat and sleeve move, and the real pair is the breasts.
#[test]
fn the_wider_case_is_found_only_when_switched_on() {
    let data = fixture();
    let w = &data["wider_detection"];
    let c = case(w);
    assert_eq!(roots(&c, false), strings(&w["roots_off"]));
    // The app's own switch (on).
    assert_eq!(secondary::candidates_switched(&c.source, &c.weighted, &c.roles, &c.roles, None, None, SWITCHES).unwrap(), groups(&c, true));
    let on = groups(&c, true);
    assert_eq!(on.iter().map(|g| g.root.clone()).collect::<Vec<_>>(), strings(&w["roots_on"]));
    let anchors: BTreeMap<String, String> = serde_json::from_value(w["limb_anchors_on"].clone()).unwrap();
    let limbs: BTreeSet<&str> = c.roles.iter().filter(|(r, _)| !["pelvis", "spine", "chest", "neck", "head"].contains(&r.as_str())).map(|(_, n)| n.as_str()).collect();
    let found: BTreeMap<String, String> = on.iter().filter(|g| limbs.contains(g.source_anchor.as_str())).map(|g| (g.root.clone(), g.source_anchor.clone())).collect();
    assert_eq!(found, anchors);
    for g in &on { assert_eq!(g.target_anchor, g.source_anchor, "{g:?}"); }
    // The shared joint keeps both its chains, the side pieces stay with their piece.
    let panel = on.iter().find(|g| g.root == "Panel_0").unwrap();
    assert!(panel.source_bones.iter().any(|b| b.starts_with("Panel_L")) && panel.source_bones.iter().any(|b| b.starts_with("Panel_R")));
    assert!(on.iter().find(|g| g.root == "Drape_L_0").unwrap().source_bones.contains(&"Drape_L_1b".to_owned()));
    assert!(on.iter().find(|g| g.root == "Flap_L_0").unwrap().source_bones.iter().any(|b| b.starts_with("Fold_L")));
    // No twist or helper bone, finger, toe or twice-forked piece moves.
    assert!(on.iter().all(|g| !g.source_bones.iter().any(|b| ["Twist", "KneeHelper", "Band", "Finger", "Toe", "Plume"].iter().any(|n| b.contains(n)))));
    // Breasts.
    assert_eq!(secondary::breast_bones_switched(&c.source, &c.weighted, &c.roles, true, false), strings(&w["breast_bones_off"]));
    assert_eq!(secondary::breast_bones(&c.source, &c.weighted, &c.roles), strings(&w["breast_bones_on"]));
    assert_eq!(secondary::breast_bones_switched(&c.source, &c.weighted, &c.roles, true, true), strings(&w["breast_bones_on"]));
    let breasts = secondary::candidates_wider(&c.source, &c.weighted, &c.roles, &c.roles, Some(true), None, SWITCHES, true).unwrap();
    assert!(breasts.iter().any(|g| g.root == "Pad_L") && breasts.iter().any(|g| g.root == "Pad_R"));
    assert!(!breasts.iter().any(|g| g.root.starts_with("Clavicle") || g.root.starts_with("Knot")));
}

/// With the detection on, the pair it finds moves only with breast motion on:
/// with the choice off or never made, the pair and the bones it carries stay on
/// the chest, and the other pieces are found as with the choice on.
#[test]
fn the_breasts_it_finds_move_only_with_breast_motion_on() {
    let data = fixture();
    let c = case(&data["wider_detection"]);
    let pad = |g: &secondary::PhysicsGroup| g.root.starts_with("Pad") || g.source_bones.iter().any(|b| b.starts_with("Pad"));
    let found = |breasts| secondary::candidates_motion(&c.source, &c.weighted, &c.roles, &c.roles, breasts, None).unwrap();
    let on = found(Some(true));
    assert!(on.iter().any(|g| g.root == "Pad_L") && on.iter().any(|g| g.root == "Pad_R"));
    for breasts in [None, Some(false)] {
        let groups = found(breasts);
        assert!(!groups.iter().any(pad), "{breasts:?}: {groups:?}");
        assert_eq!(groups.iter().map(|g| g.root.clone()).collect::<Vec<_>>(), strings(&data["wider_detection"]["roots_on"]), "{breasts:?}");
        assert_eq!(groups, on.iter().filter(|g| !pad(g)).cloned().collect::<Vec<_>>(), "{breasts:?}");
    }
}

/// Every existing case of the fixture is found the same with the detection on.
#[test]
fn the_existing_cases_are_found_the_same_either_way() {
    let data = fixture();
    for key in ["", "branched_breasts", "chest_anchor"] {
        let c = case(if key.is_empty() { &data } else { &data[key] });
        for (breasts, butts) in [(None, None), (Some(true), None), (None, Some(true)), (Some(true), Some(true)), (Some(false), Some(false))] {
            let found = |wider| secondary::candidates_wider(&c.source, &c.weighted, &c.roles, &c.roles, breasts, butts, SWITCHES, wider).unwrap();
            assert_eq!(found(true), found(false), "case {key:?} {breasts:?} {butts:?}");
        }
        assert_eq!(secondary::breast_bones_switched(&c.source, &c.weighted, &c.roles, true, true),
            secondary::breast_bones_switched(&c.source, &c.weighted, &c.roles, true, false), "case {key:?}");
    }
}

/// A piece on a hand that belongs to a gun is never a piece of the hand.
/// A twist joint on a limb's line, away from both of the limb's joints, is
/// never the root of a moving part, also when it carries a piece that hangs
/// away from the limb: the named ribbon below it is the moving part, as with
/// the detection off.
#[test]
fn a_twist_joint_on_the_limb_is_never_the_root_of_a_moving_part() {
    let data = fixture();
    let c = case(&data["twist_root"]);
    let (on, off) = (groups(&c, true), groups(&c, false));
    assert_eq!(on.iter().map(|g| g.root.clone()).collect::<Vec<_>>(), strings(&data["twist_root"]["roots"]));
    assert_eq!(on, off);
}

#[test]
fn a_gun_piece_on_the_hand_is_not_a_limb_piece() {
    let data = fixture();
    let mut c = case(&data["wider_detection"]);
    for b in c.source.iter_mut().filter(|b| b.name.starts_with("Pennon_")) { b.details.insert("weapon".into(), serde_json::json!(["gun_1"])); }
    assert!(!roots(&c, true).contains(&"Pennon_L_0".to_owned()));
}

/// Each near miss of the case is left out by its own limit: without it, it moves.
#[test]
fn the_near_misses_sit_close_to_their_limits() {
    let data = fixture();
    let c = case(&data["wider_detection"]);
    let on = roots(&c, true);
    // The knee helper's bands end close to the shin (LIMB_TIP_GAP) and the
    // forearm twist bones lie on the forearm (LIMB_GAP): moved off, each moves.
    for (bones, by, root) in [(&["Band_L_A_0", "Band_L_A_1", "Band_L_B_0", "Band_L_B_1"][..], [0., -0.3, 0.], "KneeHelper_L"),
        (&["ForearmTwist_R_1", "ForearmTwist_R_2"][..], [0., 0.08, 0.], "ForearmTwist_R_0")] {
        let mut source = c.source.clone();
        for b in source.iter_mut().filter(|b| bones.contains(&b.name.as_str())) { for k in 0..3 { b.position[k] += by[k]; } }
        let near = Case { source, weighted: c.weighted.clone(), roles: c.roles.clone() };
        assert!(!on.contains(&root.to_owned()));
        assert!(roots(&near, true).contains(&root.to_owned()), "{root}");
        assert!(!roots(&near, false).contains(&root.to_owned()), "{root}");
    }
    // The finger points along the arm (EXTREMITY_DEGREES): pointing down, the
    // same chain moves once it is not named as a finger (DIGIT_HINTS).
    let mut source = c.source.clone();
    for b in source.iter_mut().filter(|b| b.name.starts_with("Finger_L_") && b.name != "Finger_L_0") {
        let at: f64 = b.name[9..].parse().unwrap();
        b.position = [0.53, 0., 1.03 - 0.06 * at];
    }
    let near = Case { source: source.clone(), weighted: c.weighted.clone(), roles: c.roles.clone() };
    assert!(!on.contains(&"Finger_L_0".to_owned()));
    assert!(!roots(&near, true).contains(&"Finger_L_0".to_owned()));
    let renamed = |n: &str| n.replace("Finger_L_", "Strand_L_");
    for b in source.iter_mut() { b.name = renamed(&b.name); b.parent = b.parent.as_deref().map(renamed); }
    let near = Case { source, weighted: c.weighted.iter().map(|n| renamed(n)).collect(), roles: c.roles.clone() };
    assert!(roots(&near, true).contains(&"Strand_L_0".to_owned()));
}

/// A chain on a hand or foot named as a finger or toe is never a moving part,
/// whatever its shape: the same chains with other names move.
#[test]
fn fingers_and_toes_are_never_moving_parts() {
    let data = fixture();
    let d = &data["digits"];
    let c = case(d);
    assert_eq!(roots(&c, false), strings(&d["roots_off"]));
    assert_eq!(roots(&c, true), strings(&d["roots_on"]));
    // Renamed without a finger or toe word, each digit chain is found as it stands.
    let digits = strings(&d["digit_roots"]);
    let names: BTreeMap<String, String> = digits.iter().enumerate()
        .flat_map(|(at, root)| chain_of(&c.source, root).into_iter().enumerate().map(move |(k, n)| (n, format!("Piece{at}_{k}")))).collect();
    let neutral = |n: &str| names.get(n).cloned().unwrap_or_else(|| n.to_owned());
    let source: Vec<Bone> = c.source.iter().map(|b| { let mut b = b.clone(); b.name = neutral(&b.name); b.parent = b.parent.as_deref().map(neutral); b }).collect();
    let renamed = Case { source, weighted: c.weighted.iter().map(|n| neutral(n)).collect(), roles: c.roles.clone() };
    let found = roots(&renamed, true);
    for at in 0..digits.len() { assert!(found.contains(&format!("Piece{at}_0")), "{} renamed: {found:?}", digits[at]); }
    // The words that always name a finger or toe, in the languages the detectors
    // know (the everyday words: everyday_words_name_a_finger_only_among_fingers_named_the_same_way).
    for name in ["Thumb_L_1", "Bip001LFinger0", "Bip01 R Finger12", "Pinky3.R", "LeftToeBase", "toes_l",
        "親指_1", "小指先.R", "拇指_L", "脚趾_R", "ShiZhi_L", "Wumingzhi_R"] {
        assert!(secondary::digit_named(name), "{name}");
    }
    for name in ["Strand_L_0", "Pennon_L_0", "Earring_L", "Spring_R", "Wrist_Ribbon", "Spur_R_0", "Bracelet_L", "Zhiwu_L",
        "LeftHandIndex2", "f_middle.01.L", "ring_02_r"] {
        assert!(!secondary::digit_named(name), "{name}");
    }
}

/// A project that kept a finger root as a moving part before fingers were left
/// out stops with the one message that names the fix (Use the detected
/// groups), and prepares once that root is dropped: the finger then follows
/// the hand.
#[test]
fn a_saved_finger_root_asks_for_the_detected_groups() {
    let data = fixture();
    let d = &data["digits"];
    let c = case(d);
    let options = |roots: &[&str]| -> deadlock_project::PreparationOptions {
        serde_json::from_value(serde_json::json!({"source_roles": d["roles"], "target_roles": d["roles"], "preserve_physics_bones": true,
            "automatic_secondary_motion": true, "physics_roots": roots})).unwrap()
    };
    let error = secondary::selection(&c.source, &c.weighted, &c.source, &options(&["Strand_L_0", "Thumb_L_0"])).unwrap_err().to_string();
    assert!(error.contains(&secondary::stale_groups_message()), "{error}");
    // Prepare model's check shows it first, as the issue the page fixes in one click.
    let issues = deadlock_preparation::algorithms::review_issues(&c.source, &c.source, &c.weighted, "rigged_humanoid", "rigged_humanoid", &options(&["Strand_L_0", "Thumb_L_0"]));
    let physics: Vec<_> = issues.iter().filter(|i| i.tab == "physics bones").collect();
    assert_eq!(physics.len(), 1, "{issues:?}");
    assert_eq!(physics[0].kind.as_deref(), Some(secondary::STALE_GROUPS_KIND));
    let plan = secondary::selection(&c.source, &c.weighted, &c.source, &options(&["Strand_L_0"])).unwrap().unwrap();
    assert_eq!(plan.groups.iter().map(|g| g.root.as_str()).collect::<Vec<_>>(), ["Strand_L_0"]);
    assert!(!plan.groups.iter().any(|g| g.source_bones.iter().any(|b| b.starts_with("Thumb"))));
}

/// The fixture case `everyday_digits` with its five finger chains renamed after
/// the scheme `scheme` (`None`: as they stand, named without a finger word).
fn with_fingers(d: &Value, scheme: Option<&str>) -> Case {
    let c = case(d);
    let Some(scheme) = scheme else { return c };
    let templates: Vec<Option<String>> = serde_json::from_value(d["finger_names"][scheme].clone()).unwrap();
    let rename = |n: &str| -> Option<Option<String>> {
        let rest = n.strip_prefix("Lace")?;
        let (finger, joint) = rest.split_once('_')?;
        let template = templates[finger.parse::<usize>().ok()?].as_ref();
        Some(template.map(|t| t.replace('#', joint)))
    };
    // Some(None): the hand has no such finger, its chain is left out.
    let keep = |n: &str| !matches!(rename(n), Some(None));
    let name = |n: &str| match rename(n) { Some(Some(new)) => new, _ => n.to_owned() };
    let source = c.source.iter().filter(|b| keep(&b.name)).map(|b| {
        let mut b = b.clone(); b.name = name(&b.name); b.parent = b.parent.as_deref().map(name); b
    }).collect();
    Case { source, weighted: c.weighted.iter().filter(|n| keep(n)).map(|n| name(n)).collect(), roles: c.roles }
}
fn sorted(mut roots: Vec<String>) -> Vec<String> { roots.sort(); roots }

/// A piece on a hand or foot named with an everyday word that also names a
/// finger (index, middle, mid, ring, little, a pinyin name part ending in zhi)
/// moves unless the hand's other bones are fingers named the same way; fingers
/// named in the common schemes never move.
#[test]
fn everyday_words_name_a_finger_only_among_fingers_named_the_same_way() {
    let data = fixture();
    let d = &data["everyday_digits"];
    // As they stand every chain has the shape of a moving piece.
    let c = with_fingers(d, None);
    assert_eq!(roots(&c, false), strings(&d["roots_off"]));
    assert_eq!(sorted(roots(&c, true)), strings(&d["roots_on"]));
    let expected: BTreeMap<String, Vec<String>> = serde_json::from_value(d["roots_with_fingers"].clone()).unwrap();
    for (scheme, roots_on) in &expected {
        let c = with_fingers(d, Some(scheme));
        assert_eq!(&sorted(roots(&c, true)), roots_on, "{scheme}");
        assert!(roots(&c, false).is_empty(), "{scheme}");
    }
}

/// Fingers that hang from one palm bone are one piece: its main line runs down
/// one finger, and the other fingers inside the piece name it a finger.
#[test]
fn a_palm_carrying_fingers_named_by_words_is_no_moving_part() {
    let data = fixture();
    let d = &data["everyday_digits"];
    let palm = &d["palm"];
    let left_out = palm["left_out"].as_str().unwrap();
    let variants: BTreeMap<String, Value> = serde_json::from_value(palm["variants"].clone()).unwrap();
    for (variant, v) in &variants {
        let mut d = d.clone();
        d["finger_names"] = serde_json::json!({ "palm": v["finger_names"] });
        let named = v["finger_names"].is_array();
        // The fingers hang from the palm, the chain left out goes with every bone below it.
        let below = chain_of(&case(&d).source, left_out);
        let bones: Vec<Value> = std::iter::once(palm["bone"].clone()).chain(d["bones"].as_array().unwrap().iter().filter_map(|b| {
            let name = b["name"].as_str().unwrap();
            if below.iter().any(|n| n == name) { return None; }
            let mut b = b.clone();
            if name.starts_with("Lace") && b["parent"] == "Hand_L" { b["parent"] = "Palm_L".into(); }
            Some(b)
        })).collect();
        let weighted: Vec<Value> = d["weighted"].as_array().unwrap().iter().filter(|n| !n.as_str().is_some_and(|n| below.iter().any(|b| b == n))).cloned()
            .chain(std::iter::once("Palm_L".into())).collect();
        d["bones"] = bones.into();
        d["weighted"] = weighted.into();
        let c = with_fingers(&d, named.then_some("palm"));
        assert_eq!(sorted(roots(&c, true)), strings(&v["roots"]), "{variant}");
    }
}

/// How the finger and toe rule reads single names, the same in Rust, Python
/// and TypeScript: any character other than an ASCII letter or digit separates
/// name parts.
#[test]
fn finger_and_toe_words_are_read_alike_in_every_copy() {
    let data = fixture();
    let names = &data["everyday_digits"]["names"];
    for name in strings(&names["always"]) { assert!(secondary::digit_named(&name), "{name}"); }
    for name in strings(&names["everyday"]) { assert!(!secondary::digit_named(&name) && secondary::everyday_digit_named(&name), "{name}"); }
    for name in strings(&names["none"]) { assert!(!secondary::digit_named(&name) && !secondary::everyday_digit_named(&name), "{name}"); }
}

/// The bones of the chain at `root` (it and every bone below it, one line).
fn chain_of(source: &[Bone], root: &str) -> Vec<String> {
    let mut out = vec![root.to_owned()];
    while let Some(next) = source.iter().find(|b| b.parent.as_deref() == Some(out.last().unwrap().as_str())) { out.push(next.name.clone()); }
    out
}

fn fan_groups(c: &Case, wider: bool, fans: bool) -> BTreeMap<String, Vec<String>> {
    secondary::candidates_fans(&c.source, &c.weighted, &c.roles, &c.roles, None, None, SWITCHES, wider, fans).unwrap()
        .into_iter().map(|g| (g.root, g.source_bones)).collect()
}

/// Drape fans are on in this version, and their numbers are the same in Rust, Python and TypeScript.
#[test]
fn the_drape_fan_switch_is_on_and_the_same_in_rust_python_and_typescript() {
    assert!(DRAPE_FANS);
    let script = include_str!("../resources/blender/secondary_bones.py");
    assert!(has_line(script, &format!("DRAPE_FANS = {}", python(DRAPE_FANS))), "secondary_bones.py has another DRAPE_FANS");
    assert!(has_line(script, &format!("FAN_JOINTS = {FAN_JOINTS}")));
    let page = include_str!("../../../../src/preparation/secondary-bones.ts");
    assert!(has_line(page, &format!("export const DRAPE_FANS={DRAPE_FANS};")), "secondary-bones.ts has another DRAPE_FANS");
    assert!(has_line(page, &format!("export const FAN_JOINTS={FAN_JOINTS};")));
    for (name, value) in [("FAN_SPAN", FAN_SPAN), ("FAN_LINE", FAN_LINE), ("FAN_OFF_LIMB", FAN_OFF_LIMB)] {
        assert!(has_line(script, &format!("{name} = {value:?}")), "secondary_bones.py has another {name}");
        assert!(has_line(page, &format!("export const {name}={value};")), "secondary-bones.ts has another {name}");
    }
    // The worker hears the switch from the job and keeps the model's own parents for every other step.
    let worker = include_str!("../resources/blender/worker.py");
    assert!(worker.contains("bool(job.get('wider_detection', False)), bool(job.get('drape_fans', False)))"));
    assert!(worker.contains("kept_parents = {**parents, **drape_fans(source_info['bones'], weighted_names | gun_weighted, source_roles)}"));
    assert!(worker.contains("target = extend_target(target, source, kept_parents, kept, anchor_transforms, group_transforms, bone_transforms)"));
}

/// The fan joints under each upper arm's helper hang as one chain under the
/// piece above them, only with drape fans on; the helper never moves.
#[test]
fn drape_fans_hang_as_one_chain_under_the_piece_above_them() {
    let data = fixture();
    let f = &data["drape_fans"];
    let c = case(f);
    let fans: BTreeMap<String, String> = serde_json::from_value(f["fans"].clone()).unwrap();
    assert_eq!(secondary::drape_fans(&c.source, &c.weighted, &c.roles), fans);
    let bones = |key: &str| serde_json::from_value::<BTreeMap<String, Vec<String>>>(f[key].clone()).unwrap();
    assert_eq!(fan_groups(&c, false, false), bones("bones_off"));
    assert_eq!(fan_groups(&c, false, true), bones("bones_on"));
    assert_eq!(fan_groups(&c, true, true), bones("bones_wider_on"));
    // The app's own switch (on): with fans.
    assert_eq!(groups(&c, true).into_iter().map(|g| (g.root, g.source_bones)).collect::<BTreeMap<_, _>>(), fan_groups(&c, true, true));
    for wider in [false, true] {
        let found = secondary::candidates_fans(&c.source, &c.weighted, &c.roles, &c.roles, None, None, SWITCHES, wider, true).unwrap();
        for g in &found {
            assert!(!g.source_bones.iter().any(|b| b.starts_with("ArmHelper") || b.starts_with("Shin")), "{g:?}");
        }
    }
}

/// The joints along the shin are on the limb's line (FAN_OFF_LIMB): moved off it, they are a fan.
#[test]
fn single_joints_along_a_limb_are_no_fan() {
    let data = fixture();
    let c = case(&data["drape_fans"]);
    assert!(!secondary::drape_fans(&c.source, &c.weighted, &c.roles).contains_key("ShinTwist_L_1"));
    let mut source = c.source.clone();
    for b in source.iter_mut().filter(|b| b.name.starts_with("ShinTwist_L_")) { b.position[1] += 0.25; }
    let near = secondary::drape_fans(&source, &c.weighted, &c.roles);
    assert_eq!(near.get("ShinTwist_L_1").map(String::as_str), Some("ShinPad_L"));
    assert_eq!(near.get("ShinTwist_L_3").map(String::as_str), Some("ShinTwist_L_2"));
}

/// Every other case of the fixture is found the same with drape fans on.
#[test]
fn drape_fans_leave_every_other_case_as_it_was() {
    let data = fixture();
    for key in ["", "branched_breasts", "chest_anchor", "wider_detection"] {
        let c = case(if key.is_empty() { &data } else { &data[key] });
        assert!(secondary::drape_fans(&c.source, &c.weighted, &c.roles).is_empty(), "case {key:?}");
        for wider in [false, true] {
            for (breasts, butts) in [(None, None), (Some(true), None), (None, Some(true)), (Some(true), Some(true)), (Some(false), Some(false))] {
                let found = |fans| secondary::candidates_fans(&c.source, &c.weighted, &c.roles, &c.roles, breasts, butts, SWITCHES, wider, fans).unwrap();
                assert_eq!(found(true), found(false), "case {key:?} {wider} {breasts:?} {butts:?}");
            }
        }
    }
}
