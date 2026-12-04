//! Flat sheets of loose bones tied by physics joints: the switch, the
//! trigger and the re-hang plan, on small made-up joint graphs.
use deadlock_preparation::{algorithms::Bone, sheets::{self, Body, Graph}};
use std::collections::BTreeMap;

fn bone(name: &str, parent: Option<&str>, position: [f64; 3]) -> Bone {
    Bone { name: name.into(), parent: parent.map(Into::into), position, details: BTreeMap::new() }
}
fn body(bone: &str, dynamic: bool) -> Body { Body { bone: bone.into(), dynamic } }
fn joint(a: &str, b: &str) -> [String; 2] { [a.into(), b.into()] }
fn cell(r: usize, c: usize) -> String { format!("S{r}_{c}") }

/// A body (root, spine, chest, shoulder, upper arm) with a pin body on the
/// chest and one on the upper arm.
fn body_bones() -> Vec<Bone> {
    vec![
        bone("Root", None, [0., 0., 0.]),
        bone("Spine", Some("Root"), [0., 0., 10.]),
        bone("Chest", Some("Spine"), [0., 0., 14.]),
        bone("Shoulder", Some("Chest"), [2., 0., 16.]),
        bone("UpperArm", Some("Shoulder"), [4., 0., 16.]),
        bone("PinC", Some("Chest"), [0., 0., 12.]),
        bone("PinA", Some("UpperArm"), [3., 0., 12.]),
    ]
}
/// A 4×4 grid below z = 11, every bone hanging straight from `parent_of`.
fn grid(parent_of: impl Fn(usize, usize) -> String) -> Vec<Bone> {
    let mut bones = body_bones();
    for r in 0..4 {
        for c in 0..4 {
            bones.push(bone(&cell(r, c), Some(&parent_of(r, c)), [c as f64, 0., 11. - r as f64]));
        }
    }
    bones
}
/// The grid's joints: along each row, down each column, and the top row to `pin_of`.
fn grid_graph(pin_of: impl Fn(usize) -> &'static str) -> Graph {
    let mut bodies = vec![body("PinC", false), body("PinA", false)];
    let mut joints = vec![];
    for r in 0..4 {
        for c in 0..4 {
            bodies.push(body(&cell(r, c), true));
            if c < 3 { joints.push(joint(&cell(r, c), &cell(r, c + 1))); }
            if r < 3 { joints.push(joint(&cell(r, c), &cell(r + 1, c))); }
        }
    }
    for c in 0..4 { joints.push(joint(pin_of(c), &cell(0, c))); }
    Graph { bodies, joints }
}

/// One constant turns the automatic detection on; it is off in this version.
#[test]
fn the_automatic_detection_is_switched_off() {
    assert!(!sheets::AUTOMATIC);
    assert_eq!(sheets::automatic(), sheets::AUTOMATIC);
}

/// Loose bones tied only by joints, joined to a pinned body, hang in columns
/// from the pin: each bone's parent is its joint neighbour one hop nearer.
#[test]
fn a_flat_grid_is_rehung_into_columns_from_its_pins() {
    let bones = grid(|_, _| "Chest".into());
    let plan = sheets::plan(&grid_graph(|_| "PinC"), &bones).expect("a flat sheet");
    assert_eq!(plan.policy, sheets::POLICY);
    assert_eq!(plan.sheets.len(), 1);
    let sheet = &plan.sheets[0];
    assert_eq!(sheet.bones.len(), 16);
    for r in 0..4 {
        for c in 0..4 {
            let up = if r == 0 { "PinC".to_string() } else { cell(r - 1, c) };
            assert_eq!(sheet.parents[&cell(r, c)], up, "{}", cell(r, c));
            assert_eq!(sheet.hops[&cell(r, c)], r as u32 + 1);
            assert_eq!(sheet.old_parents[&cell(r, c)].as_deref(), Some("Chest"));
        }
    }
    // The joints along the rows are the cross links; the top row's joints are the pin links.
    assert_eq!(sheet.cross_links.len(), 12);
    assert!(sheet.cross_links.iter().all(|[a, b]| a[..2] == b[..2]), "{:?}", sheet.cross_links);
    assert_eq!(sheet.pin_links, (0..4).map(|c| joint(&cell(0, c), "PinC")).collect::<Vec<_>>());
    assert!(sheet.unreached.is_empty());
    assert!(plan.released_pins.is_empty());
    assert_eq!(sheets::plan(&grid_graph(|_| "PinC"), &bones), Some(plan));
}

/// A skirt already built as chains (each bone's parent is the one above, with
/// joints across) is not a flat sheet: half its joints follow a parent link.
#[test]
fn chains_with_cross_joints_are_not_a_sheet() {
    let bones = grid(|r, c| if r == 0 { "Chest".into() } else { cell(r - 1, c) });
    assert_eq!(sheets::plan(&grid_graph(|_| "PinC"), &bones), None);
}

/// Too few bones (a breast trio) or no pinned body: no sheet.
#[test]
fn small_or_unpinned_groups_are_not_a_sheet() {
    let bones = grid(|_, _| "Chest".into());
    let trio = Graph {
        bodies: vec![body("PinC", false), body("S0_0", true), body("S0_1", true), body("S0_2", true)],
        joints: vec![joint("PinC", "S0_0"), joint("S0_0", "S0_1"), joint("S0_1", "S0_2")],
    };
    assert_eq!(sheets::plan(&trio, &bones), None);
    let mut unpinned = grid_graph(|_| "PinC");
    unpinned.joints.retain(|[a, b]| a != "PinC" && b != "PinC");
    assert_eq!(sheets::plan(&unpinned, &bones), None);
    assert_eq!(sheets::plan(&Graph::default(), &bones), None);
}

/// A sheet pinned to two body bones (the chest and an upper arm) keeps only
/// the pins on the bone nearest the skeleton's root; the arm's pin becomes a
/// sheet bone and hangs along its joints like the rest.
#[test]
fn a_sheet_pinned_to_two_body_bones_keeps_the_pins_nearest_the_root() {
    let bones = grid(|_, c| if c < 2 { "Chest".into() } else { "UpperArm".into() });
    let plan = sheets::plan(&grid_graph(|c| if c < 2 { "PinC" } else { "PinA" }), &bones).expect("a flat sheet");
    assert_eq!(plan.released_pins, vec!["PinA".to_string()]);
    let sheet = &plan.sheets[0];
    assert!(sheet.bones.contains(&"PinA".to_string()));
    assert_eq!(sheet.parents["S0_1"], "PinC");
    assert_eq!(sheet.parents["S0_2"], "S0_1");
    // The released pin hangs from the nearer of its two top-row neighbours (S0_2), one hop below it.
    assert_eq!(sheet.parents["PinA"], "S0_2");
    assert_eq!(sheet.hops["PinA"], sheet.hops["S0_2"] + 1);
    assert!(sheet.pin_links.iter().all(|[_, pin]| pin == "PinC"), "{:?}", sheet.pin_links);
}

/// Bodies on bones the skeleton does not have, and joints to unknown bones,
/// are left out (never an error).
#[test]
fn unknown_bones_are_left_out() {
    let bones = grid(|_, _| "Chest".into());
    let mut graph = grid_graph(|_| "PinC");
    graph.bodies.push(body("Ghost", true));
    graph.joints.push(joint("Ghost", "S3_3"));
    let plan = sheets::plan(&graph, &bones).expect("a flat sheet");
    assert!(!plan.sheets[0].bones.contains(&"Ghost".to_string()));
}
