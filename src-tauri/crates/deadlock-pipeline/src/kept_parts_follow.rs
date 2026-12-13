//! Bone constraints that hold the root of every kept moving-part chain the
//! automatic motion moves at its rest offset from the bone it hangs from (its
//! anchor): one point and one orient constraint per root, written into the
//! hero's model source before the compile, in the layout of the game's own
//! decompiled models (the slave's base is its model-space rest; the bone
//! input is the anchor, its relative origin and angles are the root's rest
//! offset in the anchor's space). The compiler computes the compiled
//! constraints from them; nothing is baked from a game model.
//!
//! Behind a switch (`SWITCH`), off in this version: with it off, and for a
//! model without such chains or with a tested cloth setup (a preset), the
//! model source is written exactly as before.
use crate::invalid;
use crate::own_arms_build::n;
use deadlock_cloth_authoring::secondary::{Group, Setup};
use deadlock_core::Result;
use deadlock_skeleton::{aliases::compiler_spelling, Skeleton};

/// The switch of the app: the constraints are not written.
pub const SWITCH: bool = false;
#[cfg(feature = "parts-follow-test-switch")]
static TEST_SWITCH: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);
/// Another switch for an end-to-end test only (feature
/// `parts-follow-test-switch`, never enabled by the app's own build); `None`
/// puts the app's back.
#[cfg(feature = "parts-follow-test-switch")]
pub fn open_for_test(on: Option<bool>) {
    *TEST_SWITCH.lock().unwrap_or_else(|e| e.into_inner()) = on;
}
/// The switch in force: [`SWITCH`] (or a test's own, see `open_for_test`).
pub fn switched_on() -> bool {
    #[cfg(feature = "parts-follow-test-switch")]
    if let Some(test) = *TEST_SWITCH.lock().unwrap_or_else(|e| e.into_inner()) {
        return test;
    }
    SWITCH
}

/// The chains whose roots get the constraints, as (root, anchor): every group
/// the automatic motion moves (parts set to stay still have no cloth and
/// follow the body already), none for a tested cloth setup.
pub fn chains(preset: &str, reused_reference: bool, groups: &[Group], still_roots: &[String]) -> Vec<(String, String)> {
    if preset != "automatic" || reused_reference {
        return vec![];
    }
    groups
        .iter()
        .filter(|g| !still_roots.contains(&g.source_root))
        .map(|g| (g.root.clone(), g.anchor.clone()))
        .collect()
}
/// `chains` of a build's automatic motion.
pub fn chains_of(setup: &Setup) -> Vec<(String, String)> {
    chains(&setup.preset, setup.reused_accepted_reference, &setup.groups, &setup.still_roots)
}

/// The model source with the constraints of `chains` (rest transforms from
/// `skeleton`) and their count; with `on` false or no chains, `text` as it is.
pub fn with_constraints(text: &str, on: bool, chains: &[(String, String)], skeleton: &Skeleton) -> Result<(String, usize)> {
    if !on || chains.is_empty() {
        return Ok((text.to_owned(), 0));
    }
    let world = world(skeleton)?;
    let index = |name: &str| skeleton.names.iter().position(|b| b == name);
    let mut nodes = String::new();
    for (root, anchor) in chains {
        let (Some(r), Some(a)) = (index(root), index(anchor)) else {
            return Err(invalid(format!("A kept moving part's root {root} or the bone it hangs from ({anchor}) is not in the model's skeleton.")));
        };
        // The root's rest in the anchor's space: its own rest values when the
        // anchor is its parent, else from both model-space rests.
        let (offset, turn) = if skeleton.parents[r] >= 0 && skeleton.parents[r] as usize == a {
            (skeleton.positions[r], skeleton.rotations[r])
        } else {
            let ((rp, rq), (ap, aq)) = (world[r], world[a]);
            let back = conj(aq);
            (qrot(back, [rp[0] - ap[0], rp[1] - ap[1], rp[2] - ap[2]]), qmul(back, rq))
        };
        let (base, base_turn) = world[r];
        // The compiled model names its bones in the compiler's spelling, and a
        // compiled constraint finds its bones by the hash of the names written here.
        let (root, anchor) = (compiler_spelling(root), compiler_spelling(anchor));
        let (sa, la) = (deadlock_model::modeldoc::angles_of(base_turn), deadlock_model::modeldoc::angles_of(turn));
        for class in ["AnimConstraintPoint", "AnimConstraintOrient"] {
            nodes.push_str(&format!(
                "\n\t\t\t\t\t{{\n\t\t\t\t\t\t_class = \"{class}\"\n\t\t\t\t\t\tchildren = \n\t\t\t\t\t\t[\n\t\t\t\t\t\t\t{{\n\t\t\t\t\t\t\t\t_class = \"AnimConstraintSlave\"\n\t\t\t\t\t\t\t\tparent_bone = \"{root}\"\n\t\t\t\t\t\t\t\tweight = 1.0\n\t\t\t\t\t\t\t\trelative_origin = [ {}, {}, {} ]\n\t\t\t\t\t\t\t\trelative_angles = [ {}, {}, {} ]\n\t\t\t\t\t\t\t}},\n\t\t\t\t\t\t\t{{\n\t\t\t\t\t\t\t\t_class = \"AnimConstraintBoneInput\"\n\t\t\t\t\t\t\t\tparent_bone = \"{anchor}\"\n\t\t\t\t\t\t\t\tweight = 1.0\n\t\t\t\t\t\t\t\trelative_origin = [ {}, {}, {} ]\n\t\t\t\t\t\t\t\trelative_angles = [ {}, {}, {} ]\n\t\t\t\t\t\t\t}},\n\t\t\t\t\t\t]\n\t\t\t\t\t\tup_vector = [ 0.0, 0.0, 0.0 ]\n\t\t\t\t\t}},",
                n(base[0]), n(base[1]), n(base[2]), n(sa[0]), n(sa[1]), n(sa[2]),
                n(offset[0]), n(offset[1]), n(offset[2]), n(la[0]), n(la[1]), n(la[2])
            ));
        }
    }
    Ok((crate::own_arms_build::insert(text, &nodes)?, 2 * chains.len()))
}

type V = [f64; 3];
type Q = [f64; 4];
fn qmul(a: Q, b: Q) -> Q {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
fn conj(q: Q) -> Q {
    [-q[0], -q[1], -q[2], q[3]]
}
fn qrot(q: Q, v: V) -> V {
    let r = qmul(qmul(q, [v[0], v[1], v[2], 0.]), conj(q));
    [r[0], r[1], r[2]]
}
/// Every bone's model-space rest (position, rotation); parents may come after
/// their children in the list.
fn world(sk: &Skeleton) -> Result<Vec<(V, Q)>> {
    let count = sk.names.len();
    if sk.parents.len() != count || sk.positions.len() != count || sk.rotations.len() != count {
        return Err(invalid("The model's skeleton lists are not the same length."));
    }
    let mut out: Vec<Option<(V, Q)>> = vec![None; count];
    for start in 0..count {
        let mut chain = vec![];
        let mut at = Some(start);
        while let Some(i) = at {
            if out[i].is_some() {
                break;
            }
            if chain.len() > count {
                return Err(invalid("The model's skeleton has a loop."));
            }
            chain.push(i);
            at = usize::try_from(sk.parents[i]).ok();
            if at.is_some_and(|p| p >= count) {
                return Err(invalid("The model's skeleton names a parent it does not have."));
            }
        }
        for i in chain.into_iter().rev() {
            let local = (sk.positions[i], sk.rotations[i]);
            out[i] = Some(match usize::try_from(sk.parents[i]).ok() {
                None => local,
                Some(p) => {
                    let (pp, pq) = out[p].expect("parent placed first");
                    let r = qrot(pq, local.0);
                    ([pp[0] + r[0], pp[1] + r[1], pp[2] + r[2]], qmul(pq, local.1))
                }
            });
        }
    }
    Ok(out.into_iter().map(|w| w.expect("every bone placed")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    type V = [f64; 3];
    type Q = [f64; 4];
    fn skeleton() -> Skeleton {
        let turn = |deg: f64, axis: V| -> Q {
            let h = deg.to_radians() / 2.;
            [axis[0] * h.sin(), axis[1] * h.sin(), axis[2] * h.sin(), h.cos()]
        };
        let bones: Vec<(&str, i32, V, Q)> = vec![
            ("root", -1, [0., 0., 0.], [0., 0., 0., 1.]),
            ("pelvis", 0, [0., 0., 40.], turn(90., [0., 0., 1.])),
            ("head", 1, [0., 2., 25.], turn(-30., [1., 0., 0.])),
            ("dmb_secondary_hair_0", 2, [1.5, -2., 4.], turn(45., [0., 1., 0.])),
            ("dmb_secondary_hair_1", 3, [3., 0., 0.], [0., 0., 0., 1.]),
            ("dmb_secondary_tail_0", 1, [-6., 0., -1.], turn(180., [0., 0., 1.])),
            ("dmb_secondary_skirt_0", 1, [4., 3., -2.], [0., 0., 0., 1.]),
        ];
        Skeleton {
            names: bones.iter().map(|b| b.0.to_string()).collect(),
            parents: bones.iter().map(|b| b.1).collect(),
            positions: bones.iter().map(|b| b.2).collect(),
            rotations: bones.iter().map(|b| b.3).collect(),
            scales: vec![1.; bones.len()],
            flags: vec![0; bones.len()],
        }
    }
    fn group(root: &str, anchor: &str, bones: &[&str]) -> Group {
        Group { source_root: format!("src_{root}"), root: root.into(), anchor: anchor.into(), bones: bones.iter().map(|b| b.to_string()).collect(), weighted_bones: bones.iter().map(|b| b.to_string()).collect() }
    }
    fn groups() -> Vec<Group> {
        vec![
            group("dmb_secondary_hair_0", "head", &["dmb_secondary_hair_0", "dmb_secondary_hair_1"]),
            group("dmb_secondary_tail_0", "pelvis", &["dmb_secondary_tail_0"]),
            group("dmb_secondary_skirt_0", "pelvis", &["dmb_secondary_skirt_0"]),
        ]
    }
    const SOURCE: &str = "{\n\trootNode = \n\t{\n\t\t_class = \"RootNode\"\n\t\tchildren = \n\t\t[\n\t\t\t{\n\t\t\t\t_class = \"AnimConstraintList\"\n\t\t\t\tchildren = \n\t\t\t\t[\n\t\t\t\t\t{ _class = \"AnimConstraintTiltTwist\" },\n\t\t\t\t]\n\t\t\t},\n\t\t]\n\t}\n}\n";
    fn numbers(line: &str) -> Vec<f64> {
        line.split(['[', ']', ',']).filter_map(|x| x.trim().parse().ok()).collect()
    }
    /// The constraint nodes of the written source: class, slave and its
    /// relative origin, bone input and its relative origin and angles.
    fn written(text: &str) -> Vec<(String, String, Vec<f64>, String, Vec<f64>, Vec<f64>)> {
        let mut out = vec![];
        let starts = text.match_indices("_class = \"AnimConstraint").map(|(at, _)| at + "_class = \"AnimConstraint".len());
        for part in starts.map(|at| &text[at..]) {
            let class = format!("{}\"", part.split('"').next().unwrap());
            if !["Point\"", "Orient\""].iter().any(|c| part.starts_with(c)) {
                continue;
            }
            let field = |from: usize, key: &str| -> (String, usize) {
                let at = from + part[from..].find(key).unwrap();
                let end = at + part[at..].find('\n').unwrap();
                (part[at + key.len()..end].trim().to_string(), end)
            };
            let (slave, k) = field(0, "parent_bone = ");
            let (slave_origin, k) = field(k, "relative_origin = ");
            let (target, k) = field(k, "parent_bone = ");
            let (origin, k) = field(k, "relative_origin = ");
            let (angles, _) = field(k, "relative_angles = ");
            out.push((class, slave.trim_matches('"').into(), numbers(&slave_origin), target.trim_matches('"').into(), numbers(&origin), numbers(&angles)));
        }
        out
    }

    /// Every moved chain root gets a point and an orient constraint to its
    /// anchor at its rest offset, and nothing else does: not the bones below
    /// the root, not a part set to stay still.
    #[test]
    fn every_moved_chain_root_follows_its_anchor_at_rest() {
        let still = vec!["src_dmb_secondary_skirt_0".to_string()];
        let found = chains("automatic", false, &groups(), &still);
        assert_eq!(found, vec![("dmb_secondary_hair_0".to_string(), "head".to_string()), ("dmb_secondary_tail_0".to_string(), "pelvis".to_string())]);
        let (text, count) = with_constraints(SOURCE, true, &found, &skeleton()).unwrap();
        assert_eq!(count, 4);
        let nodes = written(&text);
        assert_eq!(nodes.len(), 4, "{text}");
        let slaves: Vec<&str> = nodes.iter().map(|n| n.1.as_str()).collect();
        assert_eq!(slaves, ["dmb_secondary_hair_0", "dmb_secondary_hair_0", "dmb_secondary_tail_0", "dmb_secondary_tail_0"]);
        assert_eq!(nodes.iter().map(|n| n.0.as_str()).collect::<Vec<_>>(), ["Point\"", "Orient\"", "Point\"", "Orient\""]);
        let sk = skeleton();
        for node in &nodes {
            let i = sk.names.iter().position(|b| *b == node.1).unwrap();
            assert_eq!(node.3, sk.names[sk.parents[i] as usize], "the anchor is the bone input");
            for k in 0..3 {
                assert!((node.4[k] - sk.positions[i][k]).abs() < 1e-5, "offset = rest offset: {:?} {:?}", node.4, sk.positions[i]);
            }
            let rest = deadlock_model::modeldoc::angles_of(sk.rotations[i]);
            for k in 0..3 {
                assert!((node.5[k] - rest[k]).abs() < 1e-4, "angles = rest angles: {:?} {rest:?}", node.5);
            }
        }
        // The slave's base is its model-space rest: the hair root under the turned pelvis and head.
        let hair = &nodes[0].2;
        let (pelvis, head) = (sk.rotations[1], sk.rotations[2]);
        let rot = |q: Q, v: V| -> V {
            let t = [2. * (q[1] * v[2] - q[2] * v[1]), 2. * (q[2] * v[0] - q[0] * v[2]), 2. * (q[0] * v[1] - q[1] * v[0])];
            [v[0] + q[3] * t[0] + q[1] * t[2] - q[2] * t[1], v[1] + q[3] * t[1] + q[2] * t[0] - q[0] * t[2], v[2] + q[3] * t[2] + q[0] * t[1] - q[1] * t[0]]
        };
        let head_at = { let r = rot(pelvis, sk.positions[2]); [r[0], r[1], r[2] + 40.] };
        let mul = |a: Q, b: Q| -> Q {
            [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0], a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]]
        };
        let r = rot(mul(pelvis, head), sk.positions[3]);
        let want = [head_at[0] + r[0], head_at[1] + r[1], head_at[2] + r[2]];
        for k in 0..3 {
            assert!((hair[k] - want[k]).abs() < 1e-4, "{hair:?} {want:?}");
        }
        // They come first, before the hero's own.
        assert!(text.find("AnimConstraintPoint").unwrap() < text.find("AnimConstraintTiltTwist").unwrap());
        assert_eq!(text.matches("_class = \"AnimConstraintList\"").count(), 1);
    }

    /// A model without kept moving parts, and a build with the switch off,
    /// write the model source byte for byte as before.
    #[test]
    fn nothing_changes_without_chains_or_with_the_switch_off() {
        assert!(chains("automatic", false, &[], &[]).is_empty());
        let (text, count) = with_constraints(SOURCE, true, &[], &skeleton()).unwrap();
        assert_eq!((text.as_bytes(), count), (SOURCE.as_bytes(), 0));
        let found = chains("automatic", false, &groups(), &[]);
        assert_eq!(found.len(), 3);
        let (text, count) = with_constraints(SOURCE, false, &found, &skeleton()).unwrap();
        assert_eq!((text.as_bytes(), count), (SOURCE.as_bytes(), 0));
    }

    /// A root named with characters outside A–Z, 0–9 and _ is written in the
    /// compiler's spelling of bone names (`aliases::compiler_spelling`): the
    /// compiled model names the bone so, and the compiled constraint finds its
    /// bone by the hash of the name written here.
    #[test]
    fn a_root_is_named_as_the_compiled_model_names_it() {
        let mut sk = skeleton();
        sk.names[5] = "dmb_secondary_尾巴.L".into();
        let chain = vec![("dmb_secondary_尾巴.L".to_string(), "pelvis".to_string())];
        let (text, count) = with_constraints(SOURCE, true, &chain, &sk).unwrap();
        assert_eq!(count, 2);
        let spelled = deadlock_skeleton::aliases::compiler_spelling("dmb_secondary_尾巴.L");
        assert_eq!(spelled, "dmb_secondary________L");
        assert_eq!(written(&text).iter().map(|n| n.1.as_str()).collect::<Vec<_>>(), [spelled.as_str(), spelled.as_str()]);
        assert!(!text.contains("尾巴"));
    }

    /// Off in this version (the app's own build has no test switch).
    #[test]
    fn the_switch_is_off() {
        assert!(!SWITCH);
        assert!(!switched_on());
    }

    /// A tested cloth setup (a preset, or a reused tested reference) gets none.
    #[test]
    fn tested_cloth_setups_are_not_changed() {
        for preset in [deadlock_project::customization::REFERENCE_PRESET, deadlock_project::customization::TUNED_HAZE_PRESET] {
            assert!(chains(preset, false, &groups(), &[]).is_empty(), "{preset}");
        }
        assert!(chains("automatic", true, &groups(), &[]).is_empty());
    }

    /// A chain whose root or anchor the skeleton does not hold is refused,
    /// never written with made-up numbers.
    #[test]
    fn an_unknown_bone_is_refused() {
        let missing = vec![("dmb_secondary_gone_0".to_string(), "head".to_string())];
        assert!(with_constraints(SOURCE, true, &missing, &skeleton()).is_err());
        let anchor = vec![("dmb_secondary_hair_0".to_string(), "jaw".to_string())];
        assert!(with_constraints(SOURCE, true, &anchor, &skeleton()).is_err());
    }
}
