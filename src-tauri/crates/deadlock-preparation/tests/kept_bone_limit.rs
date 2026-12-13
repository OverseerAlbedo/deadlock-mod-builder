//! The limit on kept moving-part bones: one number in Rust, Python and
//! TypeScript, and the two messages of the check on the kept groups as a whole.
use deadlock_preparation::{algorithms::{self, Bone}, page_names, secondary_bones::{self as secondary, PhysicsGroup, MAX_KEPT_BONES, MAX_KEPT_GROUPS}};
use deadlock_project::PreparationOptions;
use serde_json::json;

/// Whether the file has exactly this line (either line ending).
fn has_line(file: &str, line: &str) -> bool { file.lines().any(|l| l.trim_end_matches('\r') == line) }

/// Changing the limit is three constants; this test says when one was forgotten.
#[test]
fn the_limit_is_the_same_number_in_rust_python_and_typescript() {
    let script = include_str!("../resources/blender/secondary_bones.py");
    assert!(has_line(script, &format!("MAX_KEPT_BONES = {MAX_KEPT_BONES}")), "secondary_bones.py has another MAX_KEPT_BONES than {MAX_KEPT_BONES}");
    let page = include_str!("../../../../src/preparation/secondary-bones.ts");
    assert!(has_line(page, &format!("export const MAX_KEPT_BONES={MAX_KEPT_BONES};")), "secondary-bones.ts has another MAX_KEPT_BONES than {MAX_KEPT_BONES}");
}

/// The Blender copy of the check says the same words (secondary_bones.py).
#[test]
fn the_messages_are_the_same_in_python() {
    let script = include_str!("../resources/blender/secondary_bones.py");
    for (name, text) in [("SHARED_KEPT_BONES", secondary::shared_bones_template()), ("TOO_MANY_KEPT_BONES", secondary::too_many_bones_template()),
        ("KEPT_GROUP_SIZE", secondary::KEPT_GROUP_SIZE.to_string())] {
        assert!(!text.contains('\''), "{text}");
        assert!(has_line(script, &format!("{name} = '{text}'")), "secondary_bones.py has another {name}: {text}");
    }
    assert!(has_line(script, &format!("LARGEST_NAMED = {}", secondary::LARGEST_NAMED)));
    for text in [secondary::shared_bones_template(), secondary::too_many_bones_template()] {
        assert!(text.contains(page_names::MOVING_PARTS_TAB), "{text}");
        // No other preparation phrase of the review catches them.
        assert!(!text.to_lowercase().contains("stale"), "{text}");
    }
}

fn group(root: &str, bones: &[&str]) -> PhysicsGroup {
    PhysicsGroup { root: root.into(), source_anchor: "head".into(), target_anchor: "head".into(),
        source_bones: bones.iter().map(|b| (*b).into()).collect(), weighted_bones: bones.iter().map(|b| (*b).into()).collect() }
}

#[test]
fn groups_that_share_bones_are_named() {
    let groups = [group("hair_a_01", &["hair_a_01", "hair_a_02"]), group("hair_b_01", &["hair_b_01"]), group("hair_c_01", &["hair_c_01", "hair_a_02"])];
    let message = secondary::kept_bones_problem(&groups).unwrap();
    assert_eq!(message, "The moving parts hair_a_01 and hair_c_01 share bones, so they cannot both be kept. On the Moving parts tab, keep only one of them.");
    assert!(secondary::kept_bones_problem(&groups[..2]).is_none());
    // A bone name that holds braces is written as it is.
    assert_eq!(secondary::shared_bones_message("a{second}", "b"), "The moving parts a{second} and b share bones, so they cannot both be kept. On the Moving parts tab, keep only one of them.");
}

/// Strands of hair on a head, (letter, bones), one bone over the limit in all:
/// the largest first by count, three of equal size (named by root), and a
/// sixth that is too small to be named. Each strand stays under the 512-step
/// walk along one chain.
fn strands() -> [(char, usize); 6] {
    let (f, a, d) = (MAX_KEPT_BONES * 15 / 64, MAX_KEPT_BONES * 25 / 128, MAX_KEPT_BONES * 5 / 32);
    let e = MAX_KEPT_BONES + 1 - f - 3 * a - d;
    assert!(f < 512 && f > a && a > d && d > e && e > 1);
    [('f', f), ('a', a), ('b', a), ('c', a), ('d', d), ('e', e)]
}

/// A made-up rig with one hair strand per entry under the head, and its options.
fn rig(strands: &[(char, usize)]) -> (Vec<Bone>, Vec<String>, Vec<Bone>, PreparationOptions, Vec<String>) {
    let mut bones = vec![json!({"name":"pelvis","parent":null,"position":[0,0,0]}), json!({"name":"head","parent":"pelvis","position":[0,0,5]})];
    let (mut weighted, mut roots) = (vec![], vec![]);
    for (side, &(letter, count)) in strands.iter().enumerate() {
        let mut parent = "head".to_string();
        for at in 1..=count {
            let name = format!("hair_{letter}_{at:03}");
            bones.push(json!({"name":name,"parent":parent,"position":[side as f64 * 0.1, 0.0, 4.9 - at as f64 * 0.01]}));
            weighted.push(name.clone());
            parent = name;
        }
        roots.push(format!("hair_{letter}_001"));
    }
    let source: Vec<Bone> = serde_json::from_value(json!(bones)).unwrap();
    let target: Vec<Bone> = serde_json::from_value(json!([{"name":"pelvis","parent":null,"position":[0,0,0]}, {"name":"head","parent":"pelvis","position":[0,0,5]}])).unwrap();
    let roles = json!({"pelvis":"pelvis","head":"head"});
    let options = serde_json::from_value(json!({"preserve_physics_bones":true,"physics_roots":roots,"source_roles":roles,"target_roles":roles})).unwrap();
    (source, weighted, target, options, roots)
}

#[test]
fn one_bone_over_the_limit_is_refused_with_the_total_and_the_largest_groups() {
    let strands = strands();
    let total: usize = strands.iter().map(|s| s.1).sum();
    assert_eq!(total, MAX_KEPT_BONES + 1);
    let (source, weighted, target, options, roots) = rig(&strands);
    let detected = secondary::candidates(&source, &weighted, &serde_json::from_value(options.values["source_roles"].clone()).unwrap(), &serde_json::from_value(options.values["target_roles"].clone()).unwrap()).unwrap();
    let mut found: Vec<_> = detected.iter().map(|g| g.root.clone()).collect();
    found.sort();
    let mut expected = roots.clone();
    expected.sort();
    assert_eq!(found, expected, "every strand is one detected group");
    let [(_, f), (_, a), _, _, (_, d), _] = strands;
    let (over, limit) = (MAX_KEPT_BONES + 1, MAX_KEPT_BONES);
    let line = format!("The kept moving parts have {over} bones, more than the limit of {limit}. The largest, with their bone counts: hair_f_001 ({f}), hair_a_001 ({a}), hair_b_001 ({a}), hair_c_001 ({a}), hair_d_001 ({d}). On the Moving parts tab, leave some of them out until the total is {limit} or less; a part that is left out follows the body and stays still.");
    let error = secondary::selection(&source, &weighted, &target, &options).unwrap_err().to_string();
    assert!(error.contains(&line), "{error}");
    // The review shows it on the Moving parts tab, as the page's "things to fix" list does.
    let issues = algorithms::review_issues(&target, &source, &weighted, "rigged_humanoid", "rigged_humanoid", &options);
    assert!(issues.iter().any(|i| i.tab == "physics bones" && i.message == line && i.kind.is_none()), "{issues:?}");
}

/// The group limit of automatic motion is three constants too.
#[test]
fn the_group_limit_is_the_same_number_in_rust_python_and_typescript() {
    let script = include_str!("../resources/blender/secondary_bones.py");
    assert!(has_line(script, &format!("MAX_KEPT_GROUPS = {MAX_KEPT_GROUPS}")), "secondary_bones.py has another MAX_KEPT_GROUPS than {MAX_KEPT_GROUPS}");
    let page = include_str!("../../../../src/preparation/secondary-bones.ts");
    assert!(has_line(page, &format!("export const MAX_KEPT_GROUPS={MAX_KEPT_GROUPS};")), "secondary-bones.ts has another MAX_KEPT_GROUPS than {MAX_KEPT_GROUPS}");
}

/// The shared cases of the name stem (the page's test reads the same file).
#[test]
fn group_stems_follow_the_shared_cases() {
    let data: serde_json::Value = serde_json::from_str(include_str!("fixtures/group-stems.json")).unwrap();
    for case in data["cases"].as_array().unwrap() {
        let (root, stem) = (case[0].as_str().unwrap(), case[1].as_str().unwrap());
        assert_eq!(secondary::group_stem(root), stem, "{root}");
    }
}

/// A made-up rig with two-bone ribbons under the head, named `{stem}_{i:03}`.
fn ribbons(families: &[(&str, usize)]) -> (Vec<Bone>, Vec<String>, Vec<Bone>, PreparationOptions) {
    let mut bones = vec![json!({"name":"pelvis","parent":null,"position":[0,0,0]}), json!({"name":"head","parent":"pelvis","position":[0,0,5]})];
    let (mut weighted, mut roots) = (vec![], vec![]);
    let mut at = 0.0;
    for &(stem, count) in families {
        for i in 0..count {
            let (root, end) = (format!("{stem}_{i:03}"), format!("{stem}_{i:03}_end"));
            at += 0.01;
            bones.push(json!({"name":root,"parent":"head","position":[at, 0.0, 4.9]}));
            bones.push(json!({"name":end,"parent":root,"position":[at, 0.0, 4.5]}));
            weighted.extend([root.clone(), end]);
            roots.push(root);
        }
    }
    let source: Vec<Bone> = serde_json::from_value(json!(bones)).unwrap();
    let target: Vec<Bone> = serde_json::from_value(json!([{"name":"pelvis","parent":null,"position":[0,0,0]}, {"name":"head","parent":"pelvis","position":[0,0,5]}])).unwrap();
    let roles = json!({"pelvis":"pelvis","head":"head"});
    let options = serde_json::from_value(json!({"preserve_physics_bones":true,"automatic_secondary_motion":true,"physics_roots":roots,"source_roles":roles,"target_roles":roles})).unwrap();
    (source, weighted, target, options)
}

/// A made-up model with 200 moving-part groups (more than the 128 automatic
/// motion once took): Prepare model's review keeps them all with automatic
/// motion on, as with it off.
#[test]
fn two_hundred_groups_pass_the_review_with_automatic_motion() {
    let (source, weighted, target, options) = ribbons(&[("ribbon", 171), ("tail", 20), ("ear", 9)]);
    let plan = secondary::selection(&source, &weighted, &target, &options).unwrap().unwrap();
    assert_eq!(plan.groups.len(), 200, "every ribbon is one kept group");
    assert_eq!(secondary::kept_groups_problem(&plan.groups), None);
    assert!(moving_part_issues(&algorithms::review_issues(&target, &source, &weighted, "rigged_humanoid", "rigged_humanoid", &options)).is_empty());
    let mut rig_only = options.clone();
    rig_only.values.insert("automatic_secondary_motion".into(), json!(false));
    assert!(moving_part_issues(&algorithms::review_issues(&target, &source, &weighted, "rigged_humanoid", "rigged_humanoid", &rig_only)).is_empty());
}

/// The group limit is the kept-bone limit: every group keeps at least one bone,
/// so a model never has more groups than the kept-bone check lets through, and
/// that check speaks first.
#[test]
fn the_group_limit_is_the_kept_bone_limit() {
    assert_eq!(MAX_KEPT_GROUPS, MAX_KEPT_BONES);
    assert_eq!(MAX_KEPT_GROUPS, deadlock_project::customization::MAX_MOTION_GROUPS);
    let (source, weighted, target, options) = ribbons(&[("ribbon", MAX_KEPT_BONES / 2 + 1)]);
    let issues = moving_part_issues(&algorithms::review_issues(&target, &source, &weighted, "rigged_humanoid", "rigged_humanoid", &options));
    assert!(issues.iter().any(|i| i.starts_with(&format!("The kept moving parts have {} bones, more than the limit of {MAX_KEPT_BONES}.", MAX_KEPT_BONES + 2))), "{issues:?}");
    assert!(!issues.iter().any(|i| i.starts_with("Automatic motion can move at most")), "{issues:?}");
}

/// One group over the limit: the message names the count, the limit and the
/// largest families (one anchor bone and one name stem).
#[test]
fn one_group_over_the_limit_is_named_with_its_families() {
    let ribbon = MAX_KEPT_GROUPS - 28;
    let groups: Vec<PhysicsGroup> = [("ribbon", ribbon), ("tail", 20), ("ear", 9)].into_iter()
        .flat_map(|(stem, count)| (0..count).map(move |i| format!("{stem}_{i:03}")))
        .map(|root| group(&root, &[root.as_str()])).collect();
    assert_eq!(groups.len(), MAX_KEPT_GROUPS + 1);
    let line = format!("Automatic motion can move at most {MAX_KEPT_GROUPS} moving-part groups, and {} are kept. The largest families of groups (one body bone and one name), with their group counts: ribbon on head ({ribbon}), tail on head (20), ear on head (9). On the Moving parts tab, untick whole families or other groups until {MAX_KEPT_GROUPS} or fewer are kept; a part that is left out follows the body and stays still.", MAX_KEPT_GROUPS + 1);
    assert_eq!(secondary::kept_groups_problem(&groups).as_deref(), Some(line.as_str()));
    // The kept-bones rule's words are not in it, so each message reaches its own help.
    assert!(!line.to_lowercase().contains("the kept moving parts have"));
    // Exactly the limit passes.
    assert_eq!(secondary::kept_groups_problem(&groups[1..]), None);
}

/// The count is what Analyze would move: more groups kept than the limit pass
/// when the Physics page's own selection (narrowed to the kept groups) is within
/// it; with no selection every kept group counts.
#[test]
fn the_group_limit_counts_the_physics_page_selection_like_analyze() {
    let kept: Vec<PhysicsGroup> = (0..MAX_KEPT_GROUPS + 2).map(|i| format!("ribbon_{i:04}")).map(|r| group(&r, &[r.as_str()])).collect();
    let roots: Vec<String> = kept.iter().map(|g| g.root.clone()).collect();
    let problem = |selection: Option<&[String]>| secondary::kept_groups_problem(&secondary::moving_groups(&kept, selection));
    // A selection of the limit, plus a root no longer kept (Analyze leaves it out too).
    let mut chosen = roots[..MAX_KEPT_GROUPS].to_vec();
    chosen.push("chest_L".into());
    assert_eq!(problem(Some(&chosen)), None);
    // No selection, or none of it kept: every kept group counts, in Analyze's words.
    let line = secondary::too_many_groups_message(roots.iter().map(|r| (r.as_str(), "head")));
    assert!(line.contains(&format!("and {} are kept", MAX_KEPT_GROUPS + 2)), "{line}");
    assert_eq!(problem(None).as_deref(), Some(line.as_str()));
    assert_eq!(problem(Some(&["chest_L".to_string()])).as_deref(), Some(line.as_str()));
    // One over within the selection is refused.
    assert!(problem(Some(&roots[..=MAX_KEPT_GROUPS])).is_some());
    // The review takes the selection too: 200 kept groups, 150 of them chosen.
    let (source, weighted, target, options) = ribbons(&[("ribbon", 200)]);
    let saved: Vec<String> = serde_json::from_value(options.values["physics_roots"].clone()).unwrap();
    assert!(moving_part_issues(&algorithms::review_issues_for(&target, &source, &weighted, "rigged_humanoid", "rigged_humanoid", &options, None, Some(&saved[..150]))).is_empty());
}

/// The review's moving-part issues and the weighted bones it asks targets for
/// (the made-up rigs leave the body roles unset, which the review lists too).
fn moving_part_issues(issues: &[algorithms::ReviewIssue]) -> Vec<String> {
    issues.iter().filter(|i| i.tab == "physics bones" || i.message.starts_with("Choose targets for weighted source bones")).map(|i| i.message.clone()).collect()
}

/// Families keep the largest first, then by stem and anchor; only five are named.
#[test]
fn families_are_ordered_by_size_then_name() {
    let roots: Vec<(String, &str)> = [("b_hair", 3, "head"), ("a_hair", 3, "head"), ("a_hair", 3, "neck"), ("sleeve", 7, "arm_lower_L"), ("x", 1, "head"), ("y", 1, "head"), ("z", 1, "head")]
        .iter().flat_map(|&(stem, n, anchor)| (0..n).map(move |i| (format!("{stem}_{i:02}"), anchor))).collect();
    let families = secondary::group_families(roots.iter().map(|(r, a)| (r.as_str(), *a)));
    let shown: Vec<_> = families.iter().map(|f| (f.stem.as_str(), f.anchor.as_str(), f.roots.len())).collect();
    assert_eq!(shown, [("sleeve", "arm_lower_L", 7), ("a_hair", "head", 3), ("a_hair", "neck", 3), ("b_hair", "head", 3), ("x", "head", 1), ("y", "head", 1), ("z", "head", 1)]);
    let message = secondary::too_many_groups_message(roots.iter().map(|(r, a)| (r.as_str(), *a)));
    assert!(message.contains("sleeve on arm_lower_L (7), a_hair on head (3), a_hair on neck (3), b_hair on head (3), x on head (1). On"), "{message}");
}

/// A gun with a long charm that the conversion leaves out: the review counts the
/// kept bones as the conversion does (without the charm), and the charm's bones
/// need no body mapping.
#[test]
fn the_review_counts_kept_bones_with_the_gun_plan() {
    use deadlock_preparation::weapon;
    let mut strands = strands();
    strands[5].1 -= 20;
    let (mut source, mut weighted, target, mut options, mut roots) = rig(&strands);
    // An unweighted gun bone on the head with a 30-bone ribbon hanging from it.
    source.push(serde_json::from_value(json!({"name":"pistol","parent":"head","position":[1.0,0.0,4.8],"weapon":["Pistol"]})).unwrap());
    let mut parent = "pistol".to_string();
    for at in 1..=30 {
        let name = format!("charm_ribbon_{at:02}");
        source.push(serde_json::from_value(json!({"name":name,"parent":parent,"position":[1.0, 0.0, 4.7 - at as f64 * 0.01]})).unwrap());
        weighted.push(name.clone());
        parent = name;
    }
    roots.push("charm_ribbon_01".into());
    options.values.insert("physics_roots".into(), json!(roots));
    let kept: usize = strands.iter().map(|s| s.1).sum();
    assert_eq!(kept, MAX_KEPT_BONES - 19);
    // Without the gun plan the charm counts and the total is over the limit.
    let without = algorithms::review_issues(&target, &source, &weighted, "rigged_humanoid", "rigged_humanoid", &options);
    assert!(without.iter().any(|i| i.message.contains(&format!("have {} bones", kept + 30))), "{without:?}");
    // The conversion leaves the gun out, and the charm with it.
    let removed = weapon::Plan { policy: weapon::POLICY.into(), objects: vec!["Pistol".into()], action: "remove".into(), ..Default::default() };
    let plan = secondary::selection_for(&source, &weighted, &target, &options, Some(&removed)).unwrap().unwrap();
    assert_eq!(plan.exported_bones.len(), kept);
    let with = algorithms::review_issues_for(&target, &source, &weighted, "rigged_humanoid", "rigged_humanoid", &options, Some(&removed), None);
    assert!(moving_part_issues(&with).is_empty(), "{with:?}");
}

#[test]
fn exactly_the_limit_is_kept() {
    let mut strands = strands();
    strands[5].1 -= 1;
    let (source, weighted, target, options, _) = rig(&strands);
    let plan = secondary::selection(&source, &weighted, &target, &options).unwrap().unwrap();
    assert_eq!(plan.exported_bones.len(), MAX_KEPT_BONES);
    assert_eq!(plan.groups.len(), strands.len());
}
