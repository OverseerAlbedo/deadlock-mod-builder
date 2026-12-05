//! A hair part that forks into long branches moves as hair: each branch is a
//! strand of its own that shares the joints above the fork, and gets the
//! shared hair profile worked out for its own length (pull from length, the
//! long-hair softening, jump protection, twist protection). The joints the
//! branches share take the values of the longest branch; short side pieces
//! (`parts::SIDE_PIECE_BONES` weighted joints at most) move with the joint
//! they hang from, as on a strand without a fork.
//!
//! Such a part has no single weighted chain (`parts::chain` refuses a second
//! weighted branch and `parts::trunk` a second long one), so it was a review
//! group with the base hair values: its points were pulled to their pose many
//! times harder than an unforked strand of the same length beside it.
//!
//! On the Moving parts list such a part says it forks into strands that each
//! move as hair (`describe`), with no review flag. Only automatic hair; tails,
//! ears and the other parts keep their own motion. With the switch (`SWITCH`)
//! off every part would be authored as before.
use crate::{
    parts::{Kind, Part, SIDE_PIECE_BONES},
    secondary::Group,
    surface_geometry::{norm, sub},
};
use deadlock_skeleton::{transforms::BindState, Skeleton};
use std::collections::{BTreeMap, BTreeSet};

/// The switch of the app: forked hair moves as hair (off: the review values).
pub const SWITCH: bool = true;
#[cfg(test)]
thread_local! {
    static UNIT_SWITCH: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}
/// The switch in force: [`SWITCH`] (or a unit test's own).
pub fn switched_on() -> bool {
    #[cfg(test)]
    if let Some(unit) = UNIT_SWITCH.with(|s| s.get()) {
        return unit;
    }
    SWITCH
}
/// A unit test's own switch, for its thread only.
#[cfg(test)]
pub(crate) fn open_for_unit_test(on: Option<bool>) {
    UNIT_SWITCH.with(|s| s.set(on));
}
thread_local! {
    static HELD_BACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// `f` with no strand found on this thread: a tested cloth setup's movement
/// preview stays as it is.
pub(crate) fn held_back<T>(f: impl FnOnce() -> T) -> T {
    let before = HELD_BACK.with(|h| h.replace(true));
    let result = f();
    HELD_BACK.with(|h| h.set(before));
    result
}

/// The strands of a forked hair part, longest first: each runs from the
/// part's top weighted joint to the tip of one long branch, through the
/// joints the branches share and past short side pieces. Each is `part` with
/// that weighted chain and its length. Empty with the switch off, for every
/// other part (another kind, one with a weighted chain, a movement setting
/// other than Automatic) and for a fork that is not clear (two tops, side
/// pieces of equal size, a branch without length), and inside `held_back`.
pub(crate) fn strands(sk: &Skeleton, group: &Group, part: &Part, state: &BindState, choice: Option<&str>) -> Vec<Part> {
    if !switched_on() || HELD_BACK.with(|h| h.get()) || part.kind != Kind::Hair || !part.weighted_chain.is_empty() || choice.is_some_and(|c| c != "automatic") {
        return vec![];
    }
    let lookup = sk.indices();
    let used = group.weighted_bones.iter().map(String::as_str).collect::<BTreeSet<_>>();
    let mut children = BTreeMap::<&str, Vec<&str>>::new();
    let mut tops = vec![];
    for name in group.bones.iter().map(String::as_str).filter(|n| used.contains(n)) {
        let mut at = sk.parents[lookup[name]];
        while at >= 0 && !used.contains(sk.names[at as usize].as_str()) {
            at = sk.parents[at as usize];
        }
        if at >= 0 {
            children.entry(sk.names[at as usize].as_str()).or_default().push(name);
        } else {
            tops.push(name);
        }
    }
    fn size(at: &str, children: &BTreeMap<&str, Vec<&str>>) -> usize {
        1 + children.get(at).into_iter().flatten().map(|c| size(c, children)).sum::<usize>()
    }
    /// Paths from `at` to each long branch's tip; false when a fork is not clear.
    fn walk<'a>(at: &'a str, mut path: Vec<&'a str>, children: &BTreeMap<&'a str, Vec<&'a str>>, out: &mut Vec<Vec<&'a str>>, forked: &mut bool) -> bool {
        path.push(at);
        let Some(next) = children.get(at) else {
            out.push(path);
            return true;
        };
        let mut ranked = next.iter().map(|&c| (c, size(c, children))).collect::<Vec<_>>();
        ranked.sort_by(|a, b| b.1.cmp(&a.1));
        let long = ranked.iter().filter(|c| c.1 > SIDE_PIECE_BONES).count();
        if long >= 2 {
            *forked = true;
            return ranked[..long].iter().all(|c| walk(c.0, path.clone(), children, out, forked));
        }
        if ranked.len() > 1 && ranked[1].1 >= ranked[0].1 {
            return false;
        }
        walk(ranked[0].0, path, children, out, forked)
    }
    let [top] = tops[..] else { return vec![] };
    let (mut paths, mut forked) = (vec![], false);
    if !walk(top, vec![], &children, &mut paths, &mut forked) || !forked || paths.len() < 2 {
        return vec![];
    }
    let position = |n: &str| std::array::from_fn::<_, 3, _>(|r| state.world[lookup[n]][r][3]);
    let mut found = vec![];
    for path in paths {
        let length = path.windows(2).map(|w| norm(sub(position(w[1]), position(w[0])))).sum::<f64>();
        if path.len() < 2 || !length.is_finite() || length <= 1e-4 {
            return vec![];
        }
        let mut strand = part.clone();
        strand.weighted_chain = path.iter().map(|n| n.to_string()).collect();
        strand.chain_length_inches = length;
        strand.roll_locked = true;
        found.push(strand);
    }
    found.sort_by(|a, b| b.chain_length_inches.total_cmp(&a.chain_length_inches));
    found
}

/// The part's reason and review flag on the Moving parts list when its fork
/// moves as hair (`strands`).
pub(crate) fn describe(sk: &Skeleton, group: &Group, part: &mut Part, state: &BindState, choice: Option<&str>) {
    let count = strands(sk, group, part, state, choice).len();
    if count == 0 {
        return;
    }
    if let Some(reason) = part.reason.strip_suffix(crate::parts::HAIR_CHAIN_NOTE) {
        part.reason = reason.to_owned();
    }
    part.reason.push_str(&format!("; forks into {count} strands, each moving as hair of its own length"));
    part.review_recommended = false;
}

/// For each bone of the group, the strand (a place in `strands`) whose values
/// it takes: the longest strand it lies on (the bone is its tip or above it),
/// so the joints the branches share move as the longest branch; a bone on no
/// strand (a side piece, a helper below a tip) as the nearest joint above it.
/// Empty when there are no strands.
pub(crate) fn owners(sk: &Skeleton, group: &Group, strands: &[Part]) -> BTreeMap<String, usize> {
    if strands.is_empty() {
        return BTreeMap::new();
    }
    let lookup = sk.indices();
    let above_tips: Vec<BTreeSet<usize>> = strands
        .iter()
        .map(|s| {
            let mut on = BTreeSet::new();
            let mut at = lookup[s.weighted_chain[s.weighted_chain.len() - 1].as_str()] as i32;
            while at >= 0 {
                on.insert(at as usize);
                at = sk.parents[at as usize];
            }
            on
        })
        .collect();
    let mut owners = BTreeMap::new();
    // Groups are parent-first: a bone's joint parent is placed before it.
    for name in &group.bones {
        let i = lookup[name.as_str()];
        let owner = above_tips.iter().position(|on| on.contains(&i)).unwrap_or_else(|| {
            let parent = group.joint_parent(sk, i);
            owners.get(&sk.names[parent]).copied().unwrap_or(0)
        });
        owners.insert(name.clone(), owner);
    }
    owners
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secondary_auto::{append, Body, Maps};
    use crate::surface_geometry::Surface;
    use deadlock_skeleton::transforms;

    /// A pelvis, a head 24 in above it (a short-hair limit of 12 in), and
    /// hair hanging 3 in behind the head: `trunk` joints straight down, then
    /// one branch per entry of `branches` (its joint count and direction),
    /// 1.5 in between joints. Bones are named `trunk{k}` and `b{branch}_{k}`.
    fn rig(trunk: usize, branches: &[(usize, [f64; 3])]) -> (Skeleton, Group, Part) {
        let down = [0., -0.2, -0.98];
        let unit = |d: [f64; 3]| { let l = norm(d); d.map(|v| v / l * 1.5) };
        let mut names = vec!["pelvis".to_string(), "head".to_string()];
        let mut parents = vec![-1, 0];
        let mut positions = vec![[0., 0., 40.], [0., 0., 24.]];
        for k in 1..=trunk {
            names.push(format!("trunk{k}"));
            parents.push(names.len() as i32 - 2);
            positions.push(if k == 1 { [0., -3., 0.] } else { unit(down) });
        }
        let fork = names.len() as i32 - 1;
        for (b, &(n, d)) in branches.iter().enumerate() {
            for k in 1..=n {
                names.push(format!("b{b}_{k}"));
                parents.push(if k == 1 { fork } else { names.len() as i32 - 2 });
                positions.push(unit(d));
            }
        }
        let count = names.len();
        let sk = Skeleton { names: names.clone(), parents, positions, rotations: vec![[0., 0., 0., 1.]; count], scales: vec![1.; count], flags: vec![0; count] };
        let bones = names[2..].to_vec();
        let group = Group { source_root: "trunk1".into(), root: "trunk1".into(), anchor: "head".into(), bones: bones.clone(), weighted_bones: bones };
        let part = Part { root: "trunk1".into(), kind: Kind::Hair, reason: String::new(), weighted_chain: vec![], chain_length_inches: 0.,
            shape_radii_inches: [16., 1., 0.8], roll_locked: false, review_recommended: true, strips: vec![], level_rest: None };
        (sk, group, part)
    }
    /// The part as the part analysis has it: a weighted chain when it is one
    /// strand (`parts::chain`, or `parts::trunk` past short side pieces).
    fn analyzed(sk: &Skeleton, group: &Group, mut part: Part, chain: &[&str]) -> Part {
        let state = transforms::bind_state(sk).unwrap();
        let p = |n: &str| std::array::from_fn::<_, 3, _>(|r| state.world[sk.indices()[n]][r][3]);
        part.weighted_chain = chain.iter().map(|n| n.to_string()).collect();
        part.chain_length_inches = chain.windows(2).map(|w| norm(sub(p(w[1]), p(w[0])))).sum();
        part.roll_locked = !chain.is_empty();
        part.review_recommended = chain.is_empty();
        let _ = group;
        part
    }
    fn surface() -> Surface {
        Surface { points: vec![], faces: vec![], influences: vec![], enabled: vec![], initial_proxy_positions: 0,
            fixed_positions_not_on_dynamic_faces: 0, components: 0, degenerate_triangles_excluded: 0, overlay_followers: serde_json::Value::Null }
    }
    /// Each moving bone's row (pull, drag, ..., travel, ...) as authored, by
    /// bone name, and the points and faces.
    fn author(sk: &Skeleton, group: &Group, part: &Part, choice: Option<&str>, on: bool) -> (BTreeMap<String, Maps>, Vec<[f64; 3]>, Vec<[usize; 3]>) {
        open_for_unit_test(Some(on));
        let lookup: BTreeMap<&str, usize> = sk.names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
        let state = transforms::bind_state(sk).unwrap();
        let body = Body { points: vec![[0., -2.5, 62.4], [0., -6., 45.], [0., -4., 35.]], ..Default::default() };
        let (mut s, mut maps) = (surface(), vec![]);
        append(&mut s, group, part, &lookup, &lookup, sk, &state, choice, None, &mut maps, None, Some(&body)).unwrap();
        open_for_unit_test(None);
        let mut rows = BTreeMap::new();
        for (k, ring) in maps[3..].chunks(3).enumerate() {
            assert!(ring.iter().all(|m| *m == ring[0]));
            let slot = *s.influences[3 + 3 * k].keys().next().unwrap();
            rows.insert(sk.names[slot].clone(), ring[0]);
        }
        (rows, s.points, s.faces)
    }
    const DOWN: [f64; 3] = [0., -0.2, -0.98];
    const SIDE: [f64; 3] = [0.5, -0.2, -0.85];

    /// The rows of an unforked strand: the trunk and one branch alone.
    fn mirror(trunk: usize, branch: (usize, [f64; 3]), tag: &str) -> BTreeMap<String, Maps> {
        let (sk, group, part) = rig(trunk, &[branch]);
        let mut chain: Vec<String> = (1..=trunk).map(|k| format!("trunk{k}")).collect();
        chain.extend((1..=branch.0).map(|k| format!("b0_{k}")));
        let part = analyzed(&sk, &group, part, &chain.iter().map(String::as_str).collect::<Vec<_>>());
        author(&sk, &group, &part, None, false).0.into_iter().map(|(n, r)| (n.replace("b0_", tag), r)).collect()
    }
    /// A fork of two long branches beside the unforked strands of the same
    /// shape (its mirror): with the switch on, the shared joints and the
    /// longer branch get exactly the longer mirror's values (a held root, the
    /// firm upper pull, the shared pull softened for its 16.5 in, travel
    /// limits and tethers), the other branch those of a strand of its own
    /// 13.5 in; before, the base hair pull 0.6 to 0.4 with no travel limit.
    #[test]
    fn a_forked_strand_moves_like_its_unforked_mirror() {
        let (sk, group, part) = rig(4, &[(8, DOWN), (6, SIDE)]);
        let long = mirror(4, (8, DOWN), "b0_");
        let short = mirror(4, (6, SIDE), "b1_");
        let before = author(&sk, &group, &part, None, false).0;
        let after = author(&sk, &group, &part, None, true).0;
        // Before: the review values.
        assert!(before.values().all(|r| r[4] == 0. && r[6] == 0.), "{before:?}");
        assert!(before.iter().filter(|(n, _)| n.as_str() != "trunk1").all(|(_, r)| r[0] >= 0.4 - 1e-9 && r[0] <= 0.6 + 1e-9));
        // The mirror is long hair: softened below the base pull and limited.
        assert!(long.iter().filter(|(n, _)| n.starts_with("b0_")).all(|(_, r)| r[0] < 0.4 && r[4] > 0. && r[6] == 1.), "{long:?}");
        for (name, row) in &after {
            let expected = if name.starts_with("b1_") { short[name] } else { long[name] };
            assert_eq!(*row, expected, "{name}");
        }
        assert_eq!(after.len(), 18);
    }

    /// Three long branches: three strands, longest first; the shared joints
    /// take the longest branch's values.
    #[test]
    fn a_fork_of_three_long_branches_gives_three_strands() {
        let (sk, group, part) = rig(3, &[(5, DOWN), (7, SIDE), (4, [-0.5, -0.2, -0.85])]);
        let state = transforms::bind_state(&sk).unwrap();
        open_for_unit_test(Some(true));
        let found = strands(&sk, &group, &part, &state, None);
        let owners = owners(&sk, &group, &found);
        open_for_unit_test(None);
        let tips: Vec<&str> = found.iter().map(|s| s.weighted_chain.last().unwrap().as_str()).collect();
        assert_eq!(tips, ["b1_7", "b0_5", "b2_4"]);
        assert!(found.iter().all(|s| s.weighted_chain[..3] == ["trunk1", "trunk2", "trunk3"] && s.roll_locked));
        assert_eq!((owners["trunk1"], owners["trunk3"], owners["b0_1"], owners["b1_1"], owners["b2_4"]), (0, 0, 1, 0, 2));
    }

    /// A strand without a fork, one with a short side piece (a tie of one or
    /// two joints) and one forked into short pieces only are authored as
    /// before with the switch on; so is a forked strand under another
    /// movement setting.
    #[test]
    fn strands_without_a_long_fork_and_other_settings_are_unchanged() {
        let (sk, group, part) = rig(10, &[]);
        let chain: Vec<String> = (1..=10).map(|k| format!("trunk{k}")).collect();
        let plain = analyzed(&sk, &group, part, &chain.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(author(&sk, &group, &plain, None, true), author(&sk, &group, &plain, None, false));
        for side in [1, 2] {
            let (sk, group, part) = rig(4, &[(8, DOWN), (side, SIDE)]);
            let mut chain: Vec<String> = (1..=4).map(|k| format!("trunk{k}")).collect();
            chain.extend((1..=8).map(|k| format!("b0_{k}")));
            let tied = analyzed(&sk, &group, part.clone(), &chain.iter().map(String::as_str).collect::<Vec<_>>());
            assert_eq!(author(&sk, &group, &tied, None, true), author(&sk, &group, &tied, None, false), "side piece of {side}");
            let state = transforms::bind_state(&sk).unwrap();
            open_for_unit_test(Some(true));
            assert!(strands(&sk, &group, &part, &state, None).is_empty(), "side piece of {side}");
            open_for_unit_test(None);
        }
        // Two short pieces of equal size: no clear strand, review as before.
        let (sk, group, part) = rig(4, &[(2, DOWN), (2, SIDE)]);
        assert_eq!(author(&sk, &group, &part, None, true), author(&sk, &group, &part, None, false));
        // A long fork under an explicit movement setting.
        let (sk, group, part) = rig(4, &[(8, DOWN), (6, SIDE)]);
        for choice in ["soft", "stiff", "balanced"] {
            assert_eq!(author(&sk, &group, &part, Some(choice), true), author(&sk, &group, &part, Some(choice), false), "{choice}");
        }
        // Other kinds keep their own motion.
        for kind in [Kind::Tail, Kind::Ear, Kind::Cloth, Kind::Accessory] {
            let mut other = part.clone();
            other.kind = kind;
            assert_eq!(author(&sk, &group, &other, None, true), author(&sk, &group, &other, None, false), "{kind:?}");
        }
    }

    /// The whole automatic motion of a model with plain strands, a dense one
    /// and a fork into two one-joint pieces: the same with the switch on, the
    /// short fork still a review group.
    #[test]
    fn a_model_without_a_long_fork_is_set_up_as_before() {
        use deadlock_project::{customization::SecondaryMotion, Project};
        use sha2::{Digest, Sha256};
        let d = deadlock_dmx::Dmx::parse(include_bytes!("../tests/fixtures/hair_motion/mixed.dmx").to_vec()).unwrap();
        let oracle: serde_json::Value = serde_json::from_str(include_str!("../tests/fixtures/hair_motion/oracle.json")).unwrap();
        let mut skeleton = crate::surface::binds(&d).unwrap().skeleton;
        skeleton.flags = vec![64; skeleton.names.len()];
        let extras: Vec<String> = skeleton.names.iter().filter(|n| n.starts_with("dmb_secondary_")).cloned().collect();
        let binding = deadlock_skeleton::extensions::SourceBinding {
            source_sha256: format!("{:x}", Sha256::digest(d.bytes())), original_sha256: "0".repeat(64),
            skeleton, extra_names: extras.clone(), required_extra_names: extras,
        };
        let mut p = Project::default();
        p.original_model = "models/heroes_staging/hornet_v3/hornet.vmdl".into();
        p.customization.enabled = Some(true);
        p.customization.secondary_motion = Some(SecondaryMotion { enabled: Some(true), preset: Some("automatic".into()), ..Default::default() });
        p.preparation_options.values.insert("preserve_physics_bones".into(), true.into());
        p.preparation_options.values.insert("physics_roots".into(), oracle["roots"].clone());
        let run = |on: bool| {
            open_for_unit_test(Some(on));
            let setup = crate::secondary::setup(&p, &d, Some(&binding), &deadlock_core::CancellationToken::new()).unwrap().unwrap();
            open_for_unit_test(None);
            serde_json::to_string(&setup).unwrap()
        };
        let (off, on) = (run(false), run(true));
        assert!(off.contains("\"review_groups\":[\"hair_single\",\"hair_branch\"]"));
        assert_eq!(on, off);
    }

    /// A tested cloth setup's movement preview (`held_back`) finds no strand.
    #[test]
    fn tested_cloth_setups_find_no_strand() {
        let (sk, group, part) = rig(4, &[(8, DOWN), (6, SIDE)]);
        let state = transforms::bind_state(&sk).unwrap();
        open_for_unit_test(Some(true));
        assert_eq!(strands(&sk, &group, &part, &state, None).len(), 2);
        assert!(held_back(|| strands(&sk, &group, &part, &state, None)).is_empty());
        assert_eq!(strands(&sk, &group, &part, &state, None).len(), 2);
        open_for_unit_test(None);
    }

    #[test]
    fn the_switch_is_on() {
        assert!(SWITCH);
        assert!(switched_on());
        let (sk, group, part) = rig(4, &[(8, DOWN), (6, SIDE)]);
        let state = transforms::bind_state(&sk).unwrap();
        assert_eq!(strands(&sk, &group, &part, &state, None).len(), 2);
    }

    /// The part as the part analysis leaves a hair part without one chain.
    fn flagged(part: Part) -> Part {
        Part { reason: format!("Unnamed strand on the head; hair motion{}", crate::parts::HAIR_CHAIN_NOTE), review_recommended: true, ..part }
    }
    /// A fork the rule handles says so in plain words and is not flagged for
    /// review; one it does not handle (short pieces only, an explicit
    /// setting, the switch off) keeps the flag and the note.
    #[test]
    fn a_handled_fork_is_not_flagged_for_review() {
        let (sk, group, part) = rig(4, &[(8, DOWN), (6, SIDE)]);
        let state = transforms::bind_state(&sk).unwrap();
        let mut handled = flagged(part.clone());
        describe(&sk, &group, &mut handled, &state, None);
        assert_eq!(handled.reason, "Unnamed strand on the head; hair motion; forks into 2 strands, each moving as hair of its own length");
        assert!(!handled.review_recommended);
        assert!(handled.weighted_chain.is_empty() && !handled.roll_locked);
        let untouched = |sk: &Skeleton, group: &Group, part: &Part, choice: Option<&str>| {
            let state = transforms::bind_state(sk).unwrap();
            let mut kept = flagged(part.clone());
            describe(sk, group, &mut kept, &state, choice);
            assert_eq!(serde_json::to_string(&kept).unwrap(), serde_json::to_string(&flagged(part.clone())).unwrap(), "{choice:?}");
        };
        untouched(&sk, &group, &part, Some("soft"));
        let (short_sk, short_group, short_part) = rig(4, &[(2, DOWN), (2, SIDE)]);
        untouched(&short_sk, &short_group, &short_part, None);
        open_for_unit_test(Some(false));
        untouched(&sk, &group, &part, None);
        open_for_unit_test(None);
    }
}
