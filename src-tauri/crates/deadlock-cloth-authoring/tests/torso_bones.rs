//! Automatic motion on a small made-up character: a torso on the hero
//! skeleton, two short solid pieces standing out from the shoulders, and either
//! a breast pair or a panel hung behind the back. It checks the rules that read
//! the hero's torso bones (the shoulder pieces, the back capsules, the hanging
//! pieces) on a hero whose upper body is named behind one word, and the shoulder
//! pieces beside a breast pair that Breast motion holds still.
use deadlock_cloth_authoring::{parts::Kind, secondary, surface};
use deadlock_core::CancellationToken;
use deadlock_dmx::Dmx;
use deadlock_project::{customization::SecondaryMotion, Project};
use deadlock_skeleton::export::{export_bytes, PreparedFace, PreparedMesh, PreparedReport};
use deadlock_skeleton::extensions::SourceBinding;
use serde_json::json;
use sha2::{Digest, Sha256};

const KEPT: &str = "dmb_secondary_";
/// The hero bones the rules read by name; a hero may name them behind one word.
const UPPER: [&str; 12] = ["spine_0", "spine_1", "spine_2", "spine_3", "neck_0", "head", "clavicle_L", "arm_upper_L", "arm_lower_L", "clavicle_R", "arm_upper_R", "arm_lower_R"];

#[derive(Clone, Copy, PartialEq)]
enum Extra {
    /// A breast pair on the chest.
    Breasts,
    /// A panel 16 in long hung behind the back from the chest.
    Panel,
    /// A head with a short strand and one long enough to reach past the knees,
    /// a neck, hips and thighs, a tail on the lowest spine bone and a broad
    /// shell on the upper back.
    Figure,
    /// Three joined panels hung behind the back from the chest: two reach the
    /// shins, the third ends at the hips.
    Cloak,
}

/// The character. `word`: its upper body ([`UPPER`]) is named `<word>_<name>`
/// and its spine hangs from a second pelvis `<word>_pelvis` in the same place
/// (as the game's Baba), beside the plain pelvis and legs. `copy`: plain names,
/// plus an unweighted copy of the upper body named `<copy>_<name>` far away (as
/// heroes that carry a second creature).
fn model(word: Option<&str>, copy: Option<&str>, extra: Extra) -> Dmx {
    let n = |name: &str| match word {
        Some(w) if UPPER.contains(&name) => format!("{w}_{name}"),
        _ => name.to_string(),
    };
    // (name, parent name, local offset)
    let mut bones: Vec<(String, String, [f64; 3])> = vec![("pelvis".into(), String::new(), [0., 0., 40.])];
    let spine_parent = match word {
        Some(w) => {
            bones.push((format!("{w}_pelvis"), "pelvis".into(), [0., 0., 0.]));
            format!("{w}_pelvis")
        }
        None => "pelvis".into(),
    };
    bones.push((n("spine_0"), spine_parent, [0., 0., 4.]));
    for k in 1..4 {
        bones.push((n(&format!("spine_{k}")), n(&format!("spine_{}", k - 1)), [0., 0., 4.]));
    }
    // The figure's head stands ahead of its hips, so up is not straight up.
    bones.push((n("neck_0"), n("spine_3"), [if extra == Extra::Figure { 4. } else { 0. }, 0., 2.]));
    bones.push((n("head"), n("neck_0"), [0., 0., 4.]));
    for (side, y) in [("L", 1.), ("R", -1.)] {
        bones.push((n(&format!("clavicle_{side}")), n("spine_3"), [0., 3. * y, -1.]));
        bones.push((n(&format!("arm_upper_{side}")), n(&format!("clavicle_{side}")), [0., 5. * y, 0.]));
        bones.push((n(&format!("arm_lower_{side}")), n(&format!("arm_upper_{side}")), [0., 10. * y, 0.]));
        bones.push((format!("leg_upper_{side}"), "pelvis".into(), [0., 4. * y, -2.]));
        bones.push((format!("leg_lower_{side}"), format!("leg_upper_{side}"), [0., 0., -18.]));
        // A short solid piece standing up 3 in from the shoulder.
        bones.push((format!("{KEPT}knob_{side}"), n(&format!("clavicle_{side}")), [0., 2. * y, 2.]));
        bones.push((format!("{KEPT}knob_{side}_end"), format!("{KEPT}knob_{side}"), [0., 0., 3.]));
        if extra == Extra::Breasts {
            bones.push((format!("{KEPT}breast_{side}"), n("spine_2"), [4., 3. * y, 0.]));
            bones.push((format!("{KEPT}breast_{side}_end"), format!("{KEPT}breast_{side}"), [3., 0., 0.]));
        }
    }
    if extra == Extra::Panel {
        bones.push((format!("{KEPT}flap"), n("spine_3"), [-5., 0., -2.]));
        for k in 1..5 {
            let parent = if k == 1 { format!("{KEPT}flap") } else { format!("{KEPT}flap_{}", k - 1) };
            bones.push((format!("{KEPT}flap_{k}"), parent, [0., 0., -4.]));
        }
    }
    // (root, anchor, the root's offset, each next joint's offset, joints)
    let lines: [(&str, &str, [f64; 3], [f64; 3], usize); 4] = [
        ("strand", "head", [-4., 0., 0.], [-14., 0., -1.], 6),
        ("lock", "head", [3., 4., 1.], [0., 0.5, -2.], 3),
        ("line", "spine_0", [-5., 0., 0.], [-2., 0., -3.], 6),
        ("shell", "spine_3", [-6., 0., 0.], [0., 0., -3.], 3),
    ];
    let joint = |root: &str, k: usize| if k == 0 { format!("{KEPT}{root}") } else { format!("{KEPT}{root}_{k}") };
    if extra == Extra::Figure {
        for (root, anchor, first, step, count) in lines {
            for k in 0..count {
                bones.push((joint(root, k), if k == 0 { n(anchor) } else { joint(root, k - 1) }, if k == 0 { first } else { step }));
            }
        }
    }
    // A small end beside the short strand, so its joints are no plain line.
    if extra == Extra::Figure {
        bones.push((format!("{KEPT}lock_side"), joint("lock", 0), [0., 1.5, 0.]));
    }
    let panels: [(&str, f64, usize); 3] = [("panel_a", -6., 7), ("panel_b", 0., 7), ("panel_c", 6., 3)];
    if extra == Extra::Cloak {
        for (root, y, count) in panels {
            for k in 0..count {
                bones.push((joint(root, k), if k == 0 { n("spine_3") } else { joint(root, k - 1) }, if k == 0 { [-7., y, -2.] } else { [0., 0., -5.] }));
            }
        }
    }
    if let Some(c) = copy {
        bones.push((format!("{c}_pelvis"), "pelvis".into(), [100., 0., 0.]));
        for name in UPPER {
            bones.push((format!("{c}_{name}"), format!("{c}_pelvis"), [0., 0., 10.]));
        }
    }
    let index = |name: &str| bones.iter().position(|b| b.0 == name).unwrap();
    let parents: Vec<i32> = bones.iter().map(|b| if b.1.is_empty() { -1 } else { index(&b.1) as i32 }).collect();
    let world = |i: usize| -> [f64; 3] {
        let (mut at, mut p) = (i as i32, [0.; 3]);
        while at >= 0 {
            for k in 0..3 {
                p[k] += bones[at as usize].2[k];
            }
            at = parents[at as usize];
        }
        p
    };
    let skeleton = deadlock_skeleton::Skeleton {
        names: bones.iter().map(|b| b.0.clone()).collect(),
        parents: parents.clone(),
        positions: bones.iter().map(|b| b.2).collect(),
        rotations: vec![[0., 0., 0., 1.]; bones.len()],
        scales: vec![1.; bones.len()],
        flags: vec![],
    };
    let mut mesh = PreparedMesh { name: "body".into(), positions: vec![], normals: vec![], uvs: vec![vec![]], colors: vec![], tangents: vec![], weights: vec![], faces: vec![], extra: Default::default() };
    let triangle = |mesh: &mut PreparedMesh, v: [usize; 3]| {
        let corner = mesh.normals.len();
        for _ in 0..3 {
            mesh.normals.push([0., 0., 1.]);
            mesh.uvs[0].push([0., 0.]);
        }
        mesh.faces.push(PreparedFace { vertices: v.to_vec(), corners: (corner..corner + 3).collect(), material: "models/sample/body.vmat".into() });
    };
    // The torso: rings 1 in apart from 40.5 to 56.5 in, weighted to the spine bone at their height.
    for ring in 0..17 {
        let z = 40.5 + ring as f64;
        let bone = n(&format!("spine_{}", (((z - 40.) / 4.).floor() as usize).min(3)));
        for k in 0..16 {
            let angle = k as f64 * std::f64::consts::TAU / 16.;
            mesh.positions.push([1. + 4. * angle.cos(), 6. * angle.sin(), z]);
            mesh.weights.push(vec![(bone.clone(), 1.)]);
        }
    }
    for ring in 0..16 {
        for k in 0..16 {
            let (a, b) = (ring * 16 + k, ring * 16 + (k + 1) % 16);
            triangle(&mut mesh, [a, b, a + 16]);
            triangle(&mut mesh, [b, b + 16, a + 16]);
        }
    }
    // A box round a piece's two joints, each half weighted to its nearer joint.
    let block = |mesh: &mut PreparedMesh, root: &str, end: &str, half: [f64; 3]| {
        let (a, b) = (world(index(root)), world(index(end)));
        let first = mesh.positions.len();
        for corner in 0..8 {
            let top = corner & 4 != 0;
            let at = if top { b } else { a };
            let sx = if corner & 1 != 0 { 1. } else { -1. };
            let sy = if corner & 2 != 0 { 1. } else { -1. };
            mesh.positions.push([at[0] + sx * half[0], at[1] + sy * half[1], at[2] + if top { half[2] } else { -half[2] }]);
            mesh.weights.push(vec![((if top { end } else { root }).to_string(), 1.)]);
        }
        for f in [[0, 1, 3], [0, 3, 2], [4, 6, 7], [4, 7, 5], [0, 4, 5], [0, 5, 1], [2, 3, 7], [2, 7, 6], [0, 2, 6], [0, 6, 4], [1, 5, 7], [1, 7, 3]] {
            triangle(mesh, f.map(|v| first + v));
        }
    };
    for side in ["L", "R"] {
        block(&mut mesh, &format!("{KEPT}knob_{side}"), &format!("{KEPT}knob_{side}_end"), [1.2, 1.2, 0.]);
        if extra == Extra::Breasts {
            block(&mut mesh, &format!("{KEPT}breast_{side}"), &format!("{KEPT}breast_{side}_end"), [0., 1.5, 1.5]);
        }
    }
    if extra == Extra::Panel {
        // A sheet 6 in wide behind the back, one row of vertices per joint.
        let first = mesh.positions.len();
        let joints: Vec<String> = std::iter::once(format!("{KEPT}flap")).chain((1..5).map(|k| format!("{KEPT}flap_{k}"))).collect();
        for joint in &joints {
            let at = world(index(joint));
            for k in 0..4 {
                mesh.positions.push([at[0], -3. + 2. * k as f64, at[2]]);
                mesh.weights.push(vec![(joint.clone(), 1.)]);
            }
        }
        for row in 0..4 {
            for k in 0..3 {
                let a = first + row * 4 + k;
                triangle(&mut mesh, [a, a + 1, a + 4]);
                triangle(&mut mesh, [a + 1, a + 5, a + 4]);
            }
        }
    }
    if extra == Extra::Figure {
        // Rings round a line of places, each ring weighted to one bone.
        let tube = |mesh: &mut PreparedMesh, rings: &[([f64; 3], [f64; 2], String)]| {
            let first = mesh.positions.len();
            for (at, half, bone) in rings {
                for k in 0..12 {
                    let angle = k as f64 * std::f64::consts::TAU / 12.;
                    mesh.positions.push([at[0] + half[0] * angle.cos(), at[1] + half[1] * angle.sin(), at[2]]);
                    mesh.weights.push(vec![(bone.clone(), 1.)]);
                }
            }
            for ring in 0..rings.len() - 1 {
                for k in 0..12 {
                    let (a, b) = (first + ring * 12 + k, first + ring * 12 + (k + 1) % 12);
                    triangle(mesh, [a, b, a + 12]);
                    triangle(mesh, [b, b + 12, a + 12]);
                }
            }
        };
        tube(&mut mesh, &[58., 59., 60., 61.].map(|z| ([0., 0., z], [2., 2.], n("neck_0"))));
        tube(&mut mesh, &[62., 63., 64., 65., 66.].map(|z| ([0., 0., z], [3., 3.], n("head"))));
        tube(&mut mesh, &[36., 37., 38., 39., 40.].map(|z| ([-1., 0., z], [5., 6.], "pelvis".to_string())));
        for (side, y) in [("L", 4.), ("R", -4.)] {
            tube(&mut mesh, &[22., 26., 30., 34.].map(|z| ([0., y, z], [3., 3.], format!("leg_upper_{side}"))));
        }
        for (root, _, _, _, count) in &lines[..3] {
            let rings: Vec<_> = (0..*count).map(|k| (world(index(&joint(root, k))), [0.4, 0.4], joint(root, k))).collect();
            tube(&mut mesh, &rings);
        }
        let side = world(index("dmb_secondary_lock_side"));
        tube(&mut mesh, &[0., 0.5].map(|z| ([side[0], side[1], side[2] - z], [0.3, 0.3], format!("{KEPT}lock_side"))));
        // The shell: a sheet 12 in wide, 48 points on each joint.
        let first = mesh.positions.len();
        for row in 0..12 {
            for k in 0..12 {
                mesh.positions.push([-6., -6. + 12. * k as f64 / 11., world(index(&joint("shell", 0)))[2] + 1. - row as f64 * 0.75]);
                mesh.weights.push(vec![(joint("shell", row / 4), 1.)]);
            }
        }
        for row in 0..11 {
            for k in 0..11 {
                let a = first + row * 12 + k;
                triangle(&mut mesh, [a, a + 1, a + 12]);
                triangle(&mut mesh, [a + 1, a + 13, a + 12]);
            }
        }
    }
    if extra == Extra::Cloak {
        // A sheet 18 in wide; the third panel's part ends 11 in below its top.
        let first = mesh.positions.len();
        for row in 0..32 {
            for k in 0..13 {
                let (y, z) = (-9. + 1.5 * k as f64, 54.5 - row as f64);
                let weights = |panel: usize| (joint(panels[panel].0, ((54. - z) / 5.).round().clamp(0., panels[panel].2 as f64 - 1.) as usize), 1.);
                mesh.positions.push([-7., y, z]);
                mesh.weights.push(match k {
                    0..=3 => vec![weights(0)],
                    4 => vec![(weights(0).0, 0.6), (weights(1).0, 0.4)],
                    5..=7 => vec![weights(1)],
                    8 => vec![(weights(1).0, 0.6), (weights(2).0, 0.4)],
                    _ => vec![weights(2)],
                });
            }
        }
        for row in 0..31 {
            for k in 0..if row < 11 { 12 } else { 7 } {
                let a = first + row * 13 + k;
                triangle(&mut mesh, [a, a + 1, a + 13]);
                triangle(&mut mesh, [a + 1, a + 14, a + 13]);
            }
        }
        // The rows below the third panel hold no drawn points of it.
        for row in 12..32 {
            for k in 8..13 {
                let at = first + row * 13 + k;
                mesh.weights[at] = vec![(n("spine_3"), 1.)];
            }
        }
    }
    Dmx::parse(export_bytes(&PreparedReport { meshes: vec![mesh], extra: Default::default() }, &skeleton).unwrap().0).unwrap()
}

fn binding(d: &Dmx) -> SourceBinding {
    let mut sk = surface::binds(d).unwrap().skeleton;
    sk.flags = vec![64; sk.names.len()];
    let extra = sk.names.iter().filter(|n| n.starts_with(KEPT)).cloned().collect::<Vec<_>>();
    SourceBinding {
        source_sha256: format!("{:x}", Sha256::digest(d.bytes())),
        original_sha256: format!("{:x}", Sha256::digest(b"test authority")),
        skeleton: sk,
        extra_names: extra.clone(),
        required_extra_names: extra,
    }
}

fn project(roots: &[&str]) -> Project {
    let mut p = Project::default();
    p.original_model = "models/heroes_wip/abrams/abrams.vmdl".into();
    p.customization.enabled = Some(true);
    p.customization.secondary_motion = Some(SecondaryMotion { enabled: Some(true), preset: Some("automatic".into()), ..Default::default() });
    let options = &mut p.preparation_options.values;
    options.insert("preserve_physics_bones".into(), true.into());
    options.insert("physics_roots".into(), json!(roots));
    p
}

fn setup_with(d: &Dmx, p: &Project) -> Result<secondary::Setup, String> {
    secondary::setup(p, d, Some(&binding(d)), &CancellationToken::new()).map(|s| s.unwrap()).map_err(|e| e.to_string())
}
fn setup(d: &Dmx, roots: &[&str]) -> Result<secondary::Setup, String> {
    setup_with(d, &project(roots))
}
fn kinds(s: &secondary::Setup) -> Vec<(String, Kind)> {
    s.parts.iter().map(|p| (p.root.clone(), p.kind)).collect()
}

/// Shoulder pieces and a breast pair that Breast motion (unset here) holds
/// still: the pieces keep moving, so that something moves, instead of every
/// part ending still and Analyze stopping although nothing was set to stay
/// still.
#[test]
fn shoulder_pieces_beside_a_held_breast_pair_keep_moving() {
    let d = model(None, None, Extra::Breasts);
    let roots = ["knob_L", "knob_R", "breast_L", "breast_R"];
    let s = setup(&d, &roots).unwrap();
    assert_eq!(s.still_roots, ["breast_L", "breast_R"]);
    for p in s.parts.iter().filter(|p| p.root.starts_with("knob_")) {
        assert_ne!(p.kind, Kind::Rigid, "{p:?}");
    }
    // With Breast motion on the pair moves, and the pieces stand still.
    let mut p = project(&roots);
    p.preparation_options.values.insert("breast_motion".into(), true.into());
    let s = setup_with(&d, &p).unwrap();
    assert_eq!(s.still_roots, ["knob_L", "knob_R"]);
    assert!(s.parts.iter().all(|p| p.kind != Kind::Rigid || p.reason.contains("shoulder")), "{:?}", kinds(&s));
}

/// What the torso rules decide, with the hero's bone names read as plain
/// names: each part's type and reason, the back capsules (bones and places),
/// and the panel's motion values.
fn torso_rules(s: &secondary::Setup, word: &str) -> serde_json::Value {
    let plain = |n: &str| n.strip_prefix(&format!("{word}_")).unwrap_or(n).to_string();
    let round = |v: f64| (v * 1e6).round() / 1e6;
    json!({
        "parts": s.parts.iter().map(|p| (p.root.clone(), p.kind, p.reason.clone())).collect::<Vec<_>>(),
        "back": s.body_colliders.iter().filter(|c| plain(&c.bone).starts_with("spine_"))
            .map(|c| (plain(&c.bone), plain(&c.tip_bone), c.endpoints_world.map(|e| e.map(round)), round(c.radius_world))).collect::<Vec<_>>(),
        "panel": s.preview_nodes.iter().filter(|n| n.root.contains("flap"))
            .map(|n| (n.bone.clone(), round(n.goal), round(n.drag), round(n.gravity), round(n.travel))).collect::<Vec<_>>(),
    })
}

/// The game's Baba names her upper body behind a word (`baba_spine_0`,
/// `baba_head`, `baba_clavicle_L` ...) beside a plain pelvis and legs. The
/// shoulder pieces, the back capsules and the hanging panel come out as on a
/// hero with the plain names.
#[test]
fn a_hero_whose_upper_body_is_named_behind_a_word_gets_the_torso_rules() {
    let roots = ["knob_L", "knob_R", "flap"];
    let plain = setup(&model(None, None, Extra::Panel), &roots).unwrap();
    // The rules act on the plain model: the pieces stand still, two back
    // capsules, and the panel hangs with the torso's values.
    assert_eq!(plain.still_roots, ["knob_L", "knob_R"]);
    let rules = torso_rules(&plain, "baba");
    assert_eq!(rules["back"].as_array().unwrap().len(), 2, "{rules}");
    assert!(!rules["panel"].as_array().unwrap().is_empty());
    let named = setup(&model(Some("baba"), None, Extra::Panel), &roots).unwrap();
    assert_eq!(torso_rules(&named, "baba"), rules);
    assert_eq!(named.still_roots, plain.still_roots);
}

/// The whole setup with the hero's bone names read as plain names, without the
/// sums of the two files (they hold the names).
fn read_plain(s: &secondary::Setup, word: &str) -> serde_json::Value {
    let text = serde_json::to_string(s).unwrap().replace(&format!("\"{word}_"), "\"");
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    for key in ["source_sha256", "proxy_sha256"] {
        v.as_object_mut().unwrap().remove(key);
    }
    // The motion of each proxy point, which the setup keeps out of its JSON.
    v["points"] = serde_json::to_value(&s.preview_points).unwrap();
    v
}

/// Hair on the head, its length and jump limits, the tail on the lowest spine
/// bone, the head, neck and hip capsules and the shell on the upper back are
/// read on the hero's own bones: everything comes out as on the plain hero.
#[test]
fn hair_tail_capsules_and_shell_come_out_alike_on_an_upper_body_named_behind_a_word() {
    let roots = ["strand", "lock", "line", "shell"];
    let plain = setup(&model(None, None, Extra::Figure), &roots).unwrap();
    // Each rule acts on the plain model.
    let kind = |root: &str| plain.parts.iter().find(|p| p.root == root).unwrap().kind;
    assert_eq!([kind("strand"), kind("lock"), kind("line")], [Kind::Hair, Kind::Hair, Kind::Tail], "{:?}", plain.parts);
    let hair = plain.hair_motion.as_ref().unwrap();
    assert!(!hair.length_adjusted_groups.is_empty());
    assert!(hair.jump_protected_groups.iter().all(|p| serde_json::to_string(p).unwrap().contains("head_to_pelvis")));
    let capsules: Vec<&str> = plain.body_colliders.iter().map(|c| c.bone.as_str()).collect();
    for bone in ["head", "neck_0", "pelvis"] {
        assert!(capsules.contains(&bone), "{bone}: {capsules:?}");
    }
    assert!(plain.attachments.is_some());
    // The short strand has a side end, so it is hair by its own line of joints.
    assert_eq!(plain.parts.iter().find(|p| p.root == "lock").unwrap().weighted_chain.len(), 3);
    let named = setup(&model(Some("baba"), None, Extra::Figure), &roots).unwrap();
    assert!(named.body_colliders.iter().any(|c| c.bone == "baba_head"));
    assert_eq!(read_plain(&named, "baba"), read_plain(&plain, "baba"));
    // A second creature's copy behind a word changes nothing.
    let copied = setup(&model(None, Some("owl"), Extra::Figure), &roots).unwrap();
    assert_eq!(read_plain(&copied, "baba"), read_plain(&plain, "baba"));
}

/// A cloak from the chest: its two long panels are one long skirt (it starts
/// below the bones that carry the arms) and the short panel is joined to them by
/// their shared mesh, on the hero's own bones too.
#[test]
fn a_cloak_from_the_chest_comes_out_alike_on_an_upper_body_named_behind_a_word() {
    let roots = ["panel_a", "panel_b", "panel_c"];
    let plain = setup(&model(None, None, Extra::Cloak), &roots).unwrap();
    let kinds: Vec<Kind> = plain.parts.iter().map(|p| p.kind).collect();
    assert_eq!(kinds, [Kind::LongSkirt, Kind::LongSkirt, Kind::Cloth], "{:?}", plain.parts);
    let seams = &plain.long_skirt.as_ref().unwrap().stability.seams;
    assert!(seams.iter().any(|s| s.iter().any(|n| n.contains("panel_c"))), "{seams:?}");
    let named = setup(&model(Some("baba"), None, Extra::Cloak), &roots).unwrap();
    assert_eq!(read_plain(&named, "baba"), read_plain(&plain, "baba"));
}

/// The panels of the long-skirt fixture on a hero whose head is named behind a
/// word: the skirt, the joined fabric, and with a sheet plan the sheets, as on
/// the plain hero.
#[test]
fn a_long_skirt_and_sheets_come_out_alike_on_a_head_named_behind_a_word() {
    let plain = Dmx::parse(include_bytes!("fixtures/long_skirt/panels.dmx").to_vec()).unwrap();
    let mut rewrite = deadlock_dmx::Rewrite::default();
    for (i, e) in plain.elements.iter().enumerate().filter(|(_, e)| e.name == "head") {
        rewrite.names.insert(i, format!("baba_{}", e.name));
    }
    assert!(!rewrite.names.is_empty());
    let named = Dmx::parse(plain.rewrite_binary9(&rewrite).unwrap()).unwrap();
    let oracle: serde_json::Value = serde_json::from_str(include_str!("fixtures/long_skirt/oracle.json")).unwrap();
    let roots: Vec<&str> = oracle["roots"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
    let mut p = project(&roots);
    let skirt = setup_with(&plain, &p).unwrap();
    assert!(!skirt.long_skirt.as_ref().unwrap().stability.seams.is_empty());
    assert_eq!(read_plain(&setup_with(&named, &p).unwrap(), "baba"), read_plain(&skirt, "baba"));
    // The four panels as one flat sheet.
    let bone = |c: usize, r: usize| if r == 0 { format!("spring{c}") } else { format!("spring{c}_{r}") };
    let all: Vec<(usize, usize)> = (0..4).flat_map(|c| (0..5).map(move |r| (c, r))).collect();
    let map = |f: &dyn Fn(usize, usize) -> serde_json::Value| all.iter().map(|&(c, r)| (bone(c, r), f(c, r))).collect::<serde_json::Map<_, _>>();
    let plan = json!({"policy": deadlock_preparation::sheets::POLICY, "sheets": [{
        "bones": all.iter().map(|&(c, r)| bone(c, r)).collect::<Vec<_>>(),
        "parents": map(&|c, r| if r == 0 { "pelvis".into() } else { bone(c, r - 1).into() }),
        "old_parents": map(&|_, _| "pelvis".into()), "hops": map(&|_, r| (r + 1).into()),
        "cross_links": all.iter().filter(|(c, _)| *c < 3).map(|&(c, r)| [bone(c, r), bone(c + 1, r)]).collect::<Vec<_>>(),
        "pin_links": (0..4).map(|c| [bone(c, 0), "pelvis".to_string()]).collect::<Vec<_>>()}]});
    let temp = tempfile::tempdir().unwrap();
    let report = temp.path().join("preparation-report.json");
    std::fs::write(&report, serde_json::to_vec(&json!({"status": "ok", "sheets": plan})).unwrap()).unwrap();
    p.preparation_report = report.to_str().unwrap().to_owned();
    let sheets = setup_with(&plain, &p).unwrap();
    assert!(sheets.parts.iter().any(|part| part.kind == Kind::Sheet));
    assert_eq!(read_plain(&setup_with(&named, &p).unwrap(), "baba"), read_plain(&sheets, "baba"));
}

/// A hero with the plain names that also carries a copy of them behind a word
/// (a second creature): the copy changes nothing.
#[test]
fn a_copy_of_the_upper_body_behind_a_word_changes_nothing() {
    let roots = ["knob_L", "knob_R", "flap"];
    let without = |s: &secondary::Setup| {
        let mut v = serde_json::to_value(s).unwrap();
        for key in ["source_sha256", "proxy_sha256"] {
            v.as_object_mut().unwrap().remove(key);
        }
        v
    };
    let plain = setup(&model(None, None, Extra::Panel), &roots).unwrap();
    let copied = setup(&model(None, Some("owl"), Extra::Panel), &roots).unwrap();
    assert_eq!(without(&copied), without(&plain));
}
