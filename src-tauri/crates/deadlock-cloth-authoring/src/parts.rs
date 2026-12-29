//! Per-part secondary motion. Names supply semantic hints; weighted geometry
//! and the hierarchy must independently support the special streamer topology.
use crate::{
    invalid,
    secondary::Group,
    surface,
    surface_geometry::{norm, sub},
    Result,
};
use deadlock_core::CancellationToken;
use deadlock_dmx::Dmx;
use deadlock_skeleton::{transforms, Skeleton};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Hair,
    Streamer,
    Tail,
    Ear,
    Cloth,
    LongSkirt,
    /// One column of a flat sheet of loose bones tied by the model's joints (`sheets.rs`).
    Sheet,
    Accessory,
    /// Gentle spring for breasts (optional breast motion).
    Breast,
    /// Small, stiffer bounce for a butt (optional butt motion, off by default).
    Butt,
    /// Light, quick-settling swing for charms, keychains and pendants (gun charms).
    Charm,
    /// Follows its bone without motion: halos, hats, crowns, hairpins.
    Rigid,
}
impl Kind {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "hair" => Ok(Self::Hair),
            "streamer" => Ok(Self::Streamer),
            "tail" => Ok(Self::Tail),
            "ear" => Ok(Self::Ear),
            "cloth" => Ok(Self::Cloth),
            "long_skirt" => Ok(Self::LongSkirt),
            "sheet" => Ok(Self::Sheet),
            "accessory" => Ok(Self::Accessory),
            "breast" => Ok(Self::Breast),
            "butt" => Ok(Self::Butt),
            "charm" => Ok(Self::Charm),
            "rigid" => Ok(Self::Rigid),
            _ => Err(invalid("Unknown moving-part type.")),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Part {
    pub root: String,
    pub kind: Kind,
    pub reason: String,
    pub weighted_chain: Vec<String>,
    pub chain_length_inches: f64,
    pub shape_radii_inches: [f64; 3],
    pub roll_locked: bool,
    pub review_recommended: bool,
    /// Long hanging strips inside a cloth part, moving like streamers (`strips`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strips: Vec<Strip>,
    /// A tail modelled straight and level (`level_rest`): its rest pose is a
    /// modelling pose, so in automatic motion it hangs under gravity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_rest: Option<LevelRest>,
}
/// The rest shape of a tail's weighted chain that makes it hang.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct LevelRest {
    /// The outer part's end-to-end distance over its summed joint-to-joint
    /// length (1 = straight; see `LEVEL_TAIL_BASE`).
    pub outer_straightness: f64,
    /// Vertical component of the whole chain's root-to-tip unit direction.
    pub vertical: f64,
}
/// A tail's base (the part of the chain within this share of its length from
/// the root) is left out of the straightness. MMD tails leave the hips going
/// down and back and bend up to level: a user's 50 in tail on Lady Geist has a
/// 4.3 in segment at (0, 0.52, -0.85), bends of 26° and 28°, then 39 in dead
/// straight and level; its whole chain measured only 0.957–0.960.
pub const LEVEL_TAIL_BASE: f64 = 0.4;
/// A tail is straight from this outer straightness on (the outer part's
/// end-to-end distance over its summed joint-to-joint length; the whole
/// chain when the outer part has fewer than three joints)...
pub const LEVEL_TAIL_OUTER_STRAIGHTNESS: f64 = 0.98;
/// ...and level up to this vertical component of its root-to-tip direction
/// (within 30° of horizontal). MMD models build tails straight out behind the
/// hips and let physics hang them: that tail (direction (0, 0.99, -0.11))
/// pointed straight out in game. Tails modelled hanging (vertical -0.71 to
/// -0.92 on other models), curved or pointing up keep their values.
pub const LEVEL_TAIL_VERTICAL: f64 = 0.5;
/// Up in the hero's model frame, the direction gravity pulls against, rather
/// than the pelvis-to-head line, which a hero's posture leans (the MMD tail
/// fitted to Lady Geist: vertical -0.225 against z, -0.238 against that line).
const GRAVITY_UP: [f64; 3] = [0., 0., 1.];
/// The rest shape of a chain that is level and straight past its base
/// (`points` root first, `up` the character's unit up direction), or `None`
/// for any other chain.
pub fn level_rest(points: &[[f64; 3]], up: [f64; 3]) -> Option<LevelRest> {
    if points.len() < 2 {
        return None;
    }
    let mut along = vec![0.];
    for w in points.windows(2) {
        along.push(along[along.len() - 1] + norm(sub(w[1], w[0])));
    }
    let length = along[along.len() - 1];
    let span = sub(points[points.len() - 1], points[0]);
    let reach = norm(span);
    if length <= 1e-4 || reach <= 1e-4 {
        return None;
    }
    let vertical = (0..3).map(|r| span[r] * up[r]).sum::<f64>() / reach;
    // The outer part starts at the last joint within LEVEL_TAIL_BASE of the length.
    let start = along.iter().rposition(|&a| a <= LEVEL_TAIL_BASE * length).unwrap_or(0);
    let start = if points.len() - start >= 3 { start } else { 0 };
    let outer_length = length - along[start];
    let outer_straightness = norm(sub(points[points.len() - 1], points[start])) / outer_length;
    (outer_straightness >= LEVEL_TAIL_OUTER_STRAIGHTNESS && vertical.abs() <= LEVEL_TAIL_VERTICAL)
        .then_some(LevelRest { outer_straightness, vertical })
}
const LEVEL_TAIL_REASON: &str = "; straight, level tail in the rest pose: it hangs under gravity";
/// A long hanging strip inside a cloth part: the weighted joints from the part's
/// root to a tip, root first. `branch` is where it leaves the joints it shares
/// with other strips (0 when the part does not fork before it).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Strip {
    pub path: Vec<String>,
    pub branch: usize,
}
/// Torso lengths (head to pelvis) a strip reaches at least: one model's shoulder
/// capes R_capeC/D (0.67) count, skirt panels of 10–12 in (0.4) do not.
pub(crate) const STRIP_REACH: f64 = 0.6;
/// Long hanging strips inside a cloth part (one model's cloak panels L/R_capeB and
/// ribbonC, its shoulder capes R_capeC/D, the capes hanging from its breast
/// bones), which move like streamers, as floor-length sleeves do: each
/// path of weighted joints from the part's root to a tip whose stretch below its
/// last fork has at least three weighted joints, that reaches STRIP_REACH torso
/// lengths, and whose own mesh (below the fork) is at least twice as long as
/// wide and flat (thickness at most 0.4 of its width).
/// The root must be weighted: streamer tethers hang from the fixed point next to it.
fn strips(sk: &Skeleton, group: &Group, position: &dyn Fn(&str) -> [f64; 3], shape: &dyn Fn(&[String]) -> [f64; 3], torso: f64) -> Vec<Strip> {
    let lookup = sk.indices();
    let used = group.weighted_bones.iter().map(String::as_str).collect::<BTreeSet<_>>();
    if !used.contains(group.root.as_str()) || torso <= 1e-4 {
        return vec![];
    }
    let mut children = BTreeMap::<&str, Vec<&str>>::new();
    for name in group.bones.iter().map(String::as_str).filter(|n| used.contains(n) && *n != group.root) {
        let mut at = sk.parents[lookup[name]];
        while at >= 0 && !used.contains(sk.names[at as usize].as_str()) {
            at = sk.parents[at as usize];
        }
        if at < 0 {
            return vec![];
        }
        children.entry(sk.names[at as usize].as_str()).or_default().push(name);
    }
    let mut found = vec![];
    let mut pending = vec![vec![group.root.as_str()]];
    while let Some(path) = pending.pop() {
        let last = *path.last().unwrap();
        match children.get(last) {
            Some(next) => pending.extend(next.iter().rev().map(|&c| [path.clone(), vec![c]].concat())),
            None => {
                let branch = (0..path.len() - 1).rev().find(|&i| children.get(path[i]).is_some_and(|c| c.len() > 1)).map_or(0, |i| i + 1);
                let reach: f64 = path.windows(2).map(|w| norm(sub(position(w[1]), position(w[0])))).sum();
                // Its own mesh, alone or with the joint it hangs from: one model's
                // left cloak panel is a strip only with its fork joint (ribbonC
                // leaves there), the strap below its box only without it.
                let strip_like = |bones: &[&str]| {
                    let r = shape(&bones.iter().map(|n| n.to_string()).collect::<Vec<_>>());
                    r[1] > 1e-5 && r[0] / r[1] >= 2. && r[2] / r[1] <= 0.4
                };
                let strip_like = strip_like(&path[branch..]) || (branch > 0 && strip_like(&path[branch - 1..]));
                if path.len() - branch >= 3 && reach >= STRIP_REACH * torso && strip_like {
                    found.push(Strip { path: path.iter().map(|n| n.to_string()).collect(), branch });
                }
            }
        }
    }
    found
}
/// Ordered weighted joints, allowing unweighted intermediate helpers but never
/// a second weighted branch or a disconnected selection.
pub fn chain(sk: &Skeleton, group: &Group) -> Vec<String> {
    let lookup = sk.indices();
    let used = group.weighted_bones.iter().collect::<BTreeSet<_>>();
    let mut order = group
        .bones
        .iter()
        .filter(|n| used.contains(n))
        .cloned()
        .collect::<Vec<_>>();
    // Groups are parent-first. Check nearest weighted ancestor, not suffixes.
    for j in 1..order.len() {
        let mut at = sk.parents[lookup[order[j].as_str()]];
        while at >= 0 && !used.contains(&sk.names[at as usize]) {
            at = sk.parents[at as usize];
        }
        if at < 0 || sk.names[at as usize] != order[j - 1] {
            order.clear();
            break;
        }
    }
    order
}
/// Weighted joints a small piece hanging off a strand may have (a braid's tie
/// or ornament) for `trunk` to still find one strand.
pub(crate) const SIDE_PIECE_BONES: usize = 2;
/// The note on a hair part without one weighted chain (`hair_fork::describe`
/// replaces it for a fork whose strands move as hair).
pub(crate) const HAIR_CHAIN_NOTE: &str = "; shared hair movement and twist protection need one non-collapsed chain of at least two weighted bones";
/// A strand's main chain when small pieces hang off it: one model's braid
/// `plait__jnt1` carries `L/R_plaitA` and `L/R_plaitB` (one weighted bone each)
/// along its 29 bones. At each fork the chain continues into the branch with
/// the most weighted joints; every other branch must be a piece of at most
/// SIDE_PIECE_BONES and smaller than the continuation. Empty when the group is
/// not one strand (a cape with long panels). Only for hair and tails: their
/// side pieces still get their own simulated points, a streamer's would not.
fn trunk(sk: &Skeleton, group: &Group) -> Vec<String> {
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
    let [mut at] = tops[..] else { return vec![] };
    let mut order = vec![at.to_string()];
    while let Some(next) = children.get(at) {
        let mut ranked = next.iter().map(|&c| (c, size(c, &children))).collect::<Vec<_>>();
        ranked.sort_by(|a, b| b.1.cmp(&a.1));
        if ranked.len() > 1 && (ranked[1].1 > SIDE_PIECE_BONES || ranked[1].1 >= ranked[0].1) {
            return vec![];
        }
        at = ranked[0].0;
        order.push(at.to_string());
    }
    order
}
// Rotation-invariant PCA of the actual weighted vertices. Square-root
// eigenvalues describe length/width/thickness without assuming model axes.
fn radii(points: &[[f64; 3]]) -> [f64; 3] {
    if points.len() < 3 {
        return [0.; 3];
    }
    let mean: [f64; 3] =
        std::array::from_fn(|i| points.iter().map(|p| p[i]).sum::<f64>() / points.len() as f64);
    let mut a: [[f64; 3]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            points
                .iter()
                .map(|p| (p[i] - mean[i]) * (p[j] - mean[j]))
                .sum::<f64>()
                / points.len() as f64
        })
    });
    for _ in 0..24 {
        let (i, j) = [(0, 1), (0, 2), (1, 2)]
            .into_iter()
            .max_by(|&(i, j), &(k, l)| a[i][j].abs().total_cmp(&a[k][l].abs()))
            .unwrap();
        if a[i][j].abs() < 1e-12 {
            break;
        }
        let angle = 0.5 * (2. * a[i][j]).atan2(a[j][j] - a[i][i]);
        let (c, s) = (angle.cos(), angle.sin());
        let (ai, aj, off) = (a[i][i], a[j][j], a[i][j]);
        a[i][i] = c * c * ai - 2. * c * s * off + s * s * aj;
        a[j][j] = s * s * ai + 2. * c * s * off + c * c * aj;
        a[i][j] = 0.;
        a[j][i] = 0.;
        for k in 0..3 {
            if k != i && k != j {
                let (x, y) = (a[k][i], a[k][j]);
                a[k][i] = c * x - s * y;
                a[i][k] = a[k][i];
                a[k][j] = s * x + c * y;
                a[j][k] = a[k][j];
            }
        }
    }
    let mut r = std::array::from_fn(|i| a[i][i].max(0.).sqrt());
    r.sort_by(|a, b| b.total_cmp(a));
    r
}
fn semantic(name: &str) -> Option<Kind> {
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    // Butts, breasts and rigid accessories (hairpin, hair ornament, halo, hat)
    // come first: a hair or ear word in their name must not give them hair motion.
    if deadlock_preparation::secondary_bones::named_butt(name) {
        Some(Kind::Butt)
    } else if deadlock_preparation::secondary_bones::named_breast(name) {
        Some(Kind::Breast)
    } else if deadlock_preparation::secondary_bones::rigid_named(name) {
        Some(Kind::Rigid)
    }
    // Charm names win over hair and accessory words (a hair charm, a chest pendant).
    else if deadlock_preparation::secondary_bones::charm_named(name) {
        Some(Kind::Charm)
    }
    // Hair takes precedence over 'tail' (ponytail) and flat mesh evidence.
    else if has(&["hair", "ponytail", "braid", "plait", "bang", "髪", "发", "髮", "辫", "辮", "三つ編"]) {
        Some(Kind::Hair)
    } else if has(&["tail", "尻尾", "しっぽ", "尾"]) {
        Some(Kind::Tail)
    } else if n
        .split(|c: char| !c.is_alphanumeric())
        .any(|s| ["ear", "ears", "mimi"].contains(&s))
        || n.contains("耳")
    {
        Some(Kind::Ear)
    } else if has(&["chest", "胸", "ornament", "board"]) {
        Some(Kind::Accessory)
    } else if has(&["streamer", "ribbon", "リボン", "飘带", "飄帶", "tassel", "タッセル", "流苏", "流蘇"]) {
        Some(Kind::Streamer)
    } else if has(&[
        "cloth",
        "skirt",
        "cape",
        "shawl",
        "garment",
        "dress",
        "strap",
        "スカート",
        "裙",
    ]) {
        Some(Kind::Cloth)
    } else {
        None
    }
}
/// The hero's hip bones, where tails hang.
/// A sleeve name: "sleeve" in any case, or 袖 (sleeve in Japanese and Chinese,
/// as in 袖1.L or 袖子).
/// Bun names besides the word "bun": お団子 / 団子 (dango), 丸子, 发髻 / 髻, odango.
const BUN_WORDS: [&str; 5] = ["団子", "だんご", "丸子", "髻", "odango"];
/// A hair bun: a bun name, or one round piece of hair on one weighted bone
/// (no axis much longer than the others, like two buns behind a model's head).
/// Buns stay still (Rigid) unless the user picks another part type.
fn hair_bun(name: &str, weighted_bones: usize, shape: [f64; 3]) -> bool {
    let lower = name.to_lowercase();
    let named = lower.split(|c: char| !c.is_alphanumeric()).any(|w| w == "bun" || w == "buns")
        || BUN_WORDS.iter().any(|w| lower.contains(w));
    let round = weighted_bones == 1 && shape[0] > 0.3 && shape[1] > 1e-5 && shape[0] / shape[1] <= 1.6;
    named || round
}
fn sleeve_named(name: &str) -> bool {
    name.to_lowercase().contains("sleeve") || name.contains('袖')
}
/// Weighted joints a long hanging strip has at least (a floor-length sleeve has
/// 24 to 30).
const LONG_STRIP_JOINTS: usize = 6;
/// A long hanging strip: one chain of at least [`LONG_STRIP_JOINTS`] weighted
/// joints whose mesh is thin and elongated.
fn long_strip(joints: usize, slender: bool, flat: bool) -> bool {
    joints >= LONG_STRIP_JOINTS && slender && flat
}
/// Whether every group whose mesh joins group `i` (3 or more shared triangles)
/// is a small part next to it: at most a quarter of its joints (2 or fewer
/// anyway) and a quarter of its length, like a cuff or a band. `sizes` are the
/// groups' (weighted joints, chain length).
fn joined_only_to_small_parts(i: usize, shared: &BTreeMap<(usize, usize), usize>, sizes: &[(usize, f64)]) -> bool {
    let (joints, length) = sizes[i];
    shared.iter().filter(|(&(a, b), &n)| n >= 3 && (a == i || b == i)).all(|(&(a, b), _)| {
        let (other_joints, other_length) = sizes[if a == i { b } else { a }];
        other_joints <= (joints / 4).max(2) && other_length <= length * 0.25
    })
}
/// The pelvis or the lowest spine bone, also where the hero names its spine behind
/// one word (`hero_bones::HeroBones`).
fn is_hips(anchor: &str, hero: &deadlock_preparation::hero_bones::HeroBones, sk: &Skeleton) -> bool {
    ["pelvis", "spine_0"].iter().any(|n| anchor.eq_ignore_ascii_case(n))
        || hero.spine().into_iter().any(|i| sk.names[i] == anchor && anchor.ends_with("_spine_0"))
}
/// A group hanging from a hero weapon bone: a charm on a fitted gun. Same
/// weapon-bone names as deadlock_preparation::weapon::weapon_bones.
fn on_weapon(sk: &Skeleton, anchor: &str) -> bool {
    let mut at = sk.names.iter().position(|n| n == anchor).map_or(-1, |i| i as i32);
    let mut steps = 0;
    while at >= 0 && steps < 512 {
        let n = sk.names[at as usize].to_lowercase();
        if (n.contains("weapon") || n.contains("gun")) && !["target", "aim", "intent", "ik"].iter().any(|w| n.contains(w)) {
            return true;
        }
        at = sk.parents[at as usize];
        steps += 1;
    }
    false
}
/// A generic root (e.g. spring_01) must not hide named hair/tail descendants.
/// Never infer hair just because something is long, flat, or attached to head:
/// those properties are also shared by ribbons, veils and ornaments.
fn group_semantic(group: &Group) -> (Option<Kind>, bool) {
    if let Some(kind) = semantic(&group.source_root) {
        return (Some(kind), false);
    }
    let hints = group
        .bones
        .iter()
        .filter_map(|name| semantic(name))
        .collect::<Vec<_>>();
    if let Some(&kind) = hints.first() {
        if matches!(kind, Kind::Hair | Kind::Tail) && hints.iter().all(|&other| other == kind) {
            return (Some(kind), true);
        }
    }
    (None, false)
}
/// How far (torso lengths, head to pelvis) the weighted bones of a breast- or
/// butt-named group may reach from its root and still be a breast or butt.
/// Small pieces on a breast (about 0.2 on one model) swing as its charms;
/// a cape or garment hanging from it reaches much farther (one MMD model's
/// 胸上2.R carries a cape to the knees, about 2; another model's clothes about 1.3).
const BODY_PART_REACH: f64 = 0.5;
/// The part type of what hangs from a breast or butt bone that carries a
/// longer part: the type its other bones are named for when they agree, Cloth
/// when they name several (a cape and ribbons), none when they are unnamed
/// (the mesh decides then).
fn hanging_hint(group: &Group) -> Option<Kind> {
    let mut kinds: Vec<Kind> = vec![];
    for kind in group.bones.iter().skip(1).filter_map(|n| semantic(n)) {
        if !matches!(kind, Kind::Breast | Kind::Butt) && !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    match kinds.as_slice() {
        [] => None,
        [kind] => Some(*kind),
        _ => Some(Kind::Cloth),
    }
}
/// Why a part got its type, for the mirror rule below.
#[derive(Debug, Clone)]
struct Basis {
    /// The user chose the type.
    explicit: bool,
    /// Typed cloth only because its mesh joins another moving group.
    by_join: bool,
    /// Its own chain and mesh are a streamer's (one chain, thin and flat).
    own_streamer: bool,
    bones: usize,
    length: f64,
    /// Typed accessory only by the last fallback ([`NO_IDENTITY`]): nothing
    /// about the part itself pointed to a type.
    fallback: bool,
    /// The bone the group hangs from, and its number of bones.
    anchor: String,
    group_bones: usize,
}
const JOINED_PANEL: &str = "Weighted mesh joins adjacent moving groups into one cloth panel";
pub(crate) const NO_IDENTITY: &str = "No unambiguous part identity; conservative accessory support";
/// Typed by the last fallback alone: an accessory nobody chose, for no reason
/// but [`NO_IDENTITY`]. Only such a part has no evidence of its own.
pub(crate) fn typed_by_fallback(explicit: bool, kind: Kind, reason: &str) -> bool {
    !explicit && kind == Kind::Accessory && reason.starts_with(NO_IDENTITY)
}

/// Why a part typed Breast stays still while Breast motion is off or unset.
pub const BREAST_MOTION_OFF: &str = "Breast part; Breast motion is off, so it stays still";
/// With Breast motion off or unset (`breast_motion` not true) every part typed
/// Breast, by its name or by a saved part type, and every part whose root is
/// `held` (a breast rule takes it on the prepared model's inspection,
/// `deadlock_preparation::service::held_breast_roots`), stays still: no
/// simulated points, its bones follow the body. A model prepared while breast
/// groups were kept therefore moves no breast until Breast motion is turned on.
pub fn still_breasts(parts: &mut [Part], breast_motion: Option<bool>, held: &std::collections::BTreeSet<String>) {
    if breast_motion == Some(true) { return; }
    for part in parts.iter_mut().filter(|p| p.kind == Kind::Breast || held.contains(&p.root)) {
        part.kind = Kind::Rigid;
        part.reason = BREAST_MOTION_OFF.into();
        part.review_recommended = false;
        part.roll_locked = false;
        part.strips.clear();
        part.level_rest = None;
    }
}

/// With `cloth_switches` shoulder_still: why a stiff piece on a shoulder stays still.
pub(crate) const SHOULDER_PIECE: &str = "Short stiff piece standing out from the shoulder; follows its bone without motion";
/// With `cloth_switches` shoulder_still: the most a shoulder piece reaches
/// from its root, in torso lengths (head to pelvis).
pub(crate) const SHOULDER_PIECE_REACH: f64 = 0.35;
/// ...and the most its lowest bone may hang below its root, as a share of
/// its reach: a piece that hangs is cloth that swings, not a stiff piece.
pub(crate) const SHOULDER_PIECE_HANG: f64 = 0.5;
/// With `cloth_switches` shoulder_still: a group hung on a shoulder or an
/// upper arm (`clavicle_*`, `arm_upper_*` or the twin the model's own arms
/// add) that is short ([`SHOULDER_PIECE_REACH`] of the torso at most), solid
/// (its weighted mesh neither flat nor slender, as a strip or a sheet is) and
/// does not hang ([`SHOULDER_PIECE_HANG`]): a spike, a crystal or a plate
/// standing out from the shoulder. `root` and `bones` are rest positions,
/// `up` the model's up axis, `shape` the radii of its weighted mesh.
pub(crate) fn shoulder_piece(anchor: &str, root: [f64; 3], bones: &[[f64; 3]], shape: [f64; 3], up: [f64; 3], torso: f64) -> bool {
    let anchor = anchor.strip_prefix(deadlock_preparation::own_arms::PREFIX).unwrap_or(anchor);
    if !["clavicle_", "arm_upper_"].iter().any(|p| anchor.starts_with(p)) || torso <= 1e-4 || shape[1] <= 1e-5 {
        return false;
    }
    let solid = shape[0] / shape[1] < 3. && shape[2] / shape[1] > 0.35;
    let reach = bones.iter().map(|&p| norm(sub(p, root))).fold(0., f64::max);
    let below = bones.iter().map(|&p| crate::surface_geometry::dot(sub(root, p), up)).fold(0., f64::max);
    solid && reach > 1e-4 && reach <= SHOULDER_PIECE_REACH * torso && below <= SHOULDER_PIECE_HANG * reach
}
/// With `cloth_switches` shoulder_still (in `on`): the parts typed accessory only by the
/// last fallback ([`typed_by_fallback`]) that `is_piece` names a shoulder
/// piece ([`shoulder_piece`]) become rigid: no simulated points, their bones
/// follow the bone they hang from, so the piece turns with the arm and
/// nothing else. A part the user typed keeps its type, and when that would
/// leave nothing moving the parts keep their types.
pub(crate) fn still_shoulder_pieces(parts: &mut [Part], on: crate::cloth_switches::Switches, is_piece: impl Fn(usize) -> bool) {
    if !on.shoulder_still {
        return;
    }
    let found: Vec<usize> = (0..parts.len()).filter(|&i| typed_by_fallback(false, parts[i].kind, &parts[i].reason) && is_piece(i)).collect();
    if found.is_empty() || parts.iter().filter(|p| p.kind == Kind::Rigid).count() + found.len() >= parts.len() {
        return;
    }
    for i in found {
        let part = &mut parts[i];
        part.kind = Kind::Rigid;
        part.reason = SHOULDER_PIECE.into();
        part.roll_locked = false;
        part.review_recommended = false;
        part.strips.clear();
        part.level_rest = None;
    }
}

/// The name with its side marker replaced (L/R, Left/Right as a word, 左/右),
/// when it has exactly one: L_sleeveD_01_jnt_1 and R_sleeveD_01_jnt_1 match.
fn mirror_key(name: &str) -> Option<String> {
    let chars: Vec<char> = name.chars().collect();
    let (mut out, mut sides, mut i) = (String::new(), 0, 0);
    while i < chars.len() {
        if chars[i] == '左' || chars[i] == '右' {
            out.push('*');
            sides += 1;
            i += 1;
        } else if chars[i].is_ascii_alphanumeric() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_alphanumeric() {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if ["l", "r", "left", "right"].contains(&word.to_ascii_lowercase().as_str()) {
                out.push('*');
                sides += 1;
            } else {
                out.push_str(&word);
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    (sides == 1).then_some(out)
}

/// A left/right pair is one part on two sides. When one side became a cloth
/// panel only because its mesh touches a moving group the other side does not
/// have (on one model, the left sleeve and a cord on the left forearm), while its
/// twin is a streamer by its own shape and both chains match, the joined side
/// takes the twin's type, provided its own shape is a streamer's too. Sheets
/// joined on both sides (MMD sleeves and skirts) and chosen types never change.
fn harmonize_mirrors(mut decided: Vec<(Part, Basis)>) -> Vec<Part> {
    let keys: Vec<Option<String>> = decided.iter().map(|(p, _)| mirror_key(&p.root)).collect();
    for i in 0..decided.len() {
        let Some(key) = &keys[i] else { continue };
        let Some(j) = (0..decided.len()).find(|&j| j != i && keys[j].as_ref() == Some(key)) else { continue };
        let ((a, sa), (b, sb)) = (&decided[i], &decided[j]);
        let matching = sa.bones == sb.bones && (sa.length - sb.length).abs() <= 0.1 * sa.length.max(sb.length);
        if sa.explicit || sb.explicit || !sa.by_join || sb.by_join || !sa.own_streamer || b.kind != Kind::Streamer || a.kind == b.kind || !matching {
            continue;
        }
        let twin = b.root.clone();
        let part = &mut decided[i].0;
        part.kind = Kind::Streamer;
        part.strips.clear();
        part.roll_locked = true;
        part.review_recommended = false;
        part.level_rest = None;
        part.reason = format!("Same type as its mirror twin {twin}: a thin, elongated chain whose mesh also touches a moving group the other side does not have");
    }
    // A side with no evidence of its own (typed accessory only by the fallback)
    // takes the type of a twin typed cloth panel automatically, when both hang
    // from the same or the mirrored bone with the same number of bones. Mirrored
    // hem pieces are not always weighted alike: one side's mesh may join its
    // neighbor's while the other side's weights stay below that threshold.
    for i in 0..decided.len() {
        let Some(key) = &keys[i] else { continue };
        let Some(j) = (0..decided.len()).find(|&j| j != i && keys[j].as_ref() == Some(key)) else { continue };
        let ((a, sa), (b, sb)) = (&decided[i], &decided[j]);
        let anchors = sa.anchor == sb.anchor || mirror_key(&sa.anchor).is_some_and(|k| mirror_key(&sb.anchor) == Some(k));
        if sa.explicit || sb.explicit || !sa.fallback || a.kind != Kind::Accessory || b.kind != Kind::Cloth || !anchors || sa.group_bones != sb.group_bones {
            continue;
        }
        let twin = b.root.clone();
        let part = &mut decided[i].0;
        part.kind = Kind::Cloth;
        part.roll_locked = false;
        part.review_recommended = false;
        part.level_rest = None;
        part.reason = format!("Same type as its mirror twin {twin}, a cloth panel");
    }
    decided.into_iter().map(|(p, _)| p).collect()
}
pub fn analyze(
    d: &Dmx,
    groups: &[Group],
    overrides: &BTreeMap<String, String>,
    cancel: &CancellationToken,
) -> Result<Vec<Part>> {
    analyze_with(d, groups, overrides, crate::cloth_switches::switches(), cancel)
}
/// [`analyze`] with the cloth switches `on`.
pub fn analyze_with(
    d: &Dmx,
    groups: &[Group],
    overrides: &BTreeMap<String, String>,
    on: crate::cloth_switches::Switches,
    cancel: &CancellationToken,
) -> Result<Vec<Part>> {
    let (mut parts, pieces) = analyze_unstilled(d, groups, overrides, cancel)?;
    still_shoulder_pieces(&mut parts, on, |i| pieces[i]);
    Ok(parts)
}
/// [`analyze_with`] before the shoulder pieces are made still: the parts, and
/// for each whether it is a shoulder piece ([`shoulder_piece`]). Automatic
/// motion makes them still ([`still_shoulder_pieces`]) only after Breast motion
/// has held the breasts still (`secondary::setup_held`), so the rule that never
/// leaves a model with nothing moving counts every part that ends still.
pub(crate) fn analyze_unstilled(
    d: &Dmx,
    groups: &[Group],
    overrides: &BTreeMap<String, String>,
    cancel: &CancellationToken,
) -> Result<(Vec<Part>, Vec<bool>)> {
    let bind = surface::binds(d)?;
    let sk = &bind.skeleton;
    let lookup = sk.indices();
    let state = transforms::bind_state(sk)?;
    let position = |n: &str| std::array::from_fn(|r| state.world[lookup[n]][r][3]);
    let meshes = surface::mesh_data(d)?;
    let mut points = vec![vec![]; groups.len()];
    let mut bone_points = BTreeMap::<String, Vec<[f64; 3]>>::new();
    let mut shared = BTreeMap::<(usize, usize), usize>::new();
    let owner = groups
        .iter()
        .enumerate()
        .flat_map(|(i, g)| g.weighted_bones.iter().map(move |n| (n.as_str(), i)))
        .collect::<BTreeMap<_, _>>();
    let palette = bind
        .palette
        .iter()
        .map(|&i| owner.get(d.elements[i].name.as_str()).copied())
        .collect::<Vec<_>>();
    for mesh in meshes.values() {
        let mut dominant = vec![None; mesh.positions.len()];
        for (i, (&p, (js, ws))) in mesh
            .positions
            .iter()
            .zip(mesh.joints.iter().zip(&mesh.weights))
            .enumerate()
        {
            if i % 4096 == 0 {
                cancel.check()?;
            }
            let mut sums = BTreeMap::<usize, f64>::new();
            for (&j, &w) in js.iter().zip(ws) {
                if let Some(Some(g)) = palette.get(j) {
                    *sums.entry(*g).or_default() += w;
                }
            }
            for (g, w) in sums {
                if w >= 0.5 {
                    points[g].push(p);
                    dominant[i] = Some(g);
                }
            }
            // The bone with the most weight on the vertex, for each strip's own shape.
            if let Some((&j, _)) = js.iter().zip(ws).filter(|&(&j, _)| palette.get(j).is_some_and(|g| g.is_some())).max_by(|a, b| a.1.total_cmp(b.1)) {
                bone_points.entry(d.elements[bind.palette[j]].name.clone()).or_default().push(p);
            }
        }
        for face in surface::triangles(d, mesh, cancel, None)? {
            let owners = face
                .into_iter()
                .filter_map(|i| dominant[i])
                .collect::<BTreeSet<_>>();
            for &a in &owners {
                for &b in &owners {
                    if a < b {
                        *shared.entry((a, b)).or_default() += 1;
                    }
                }
            }
        }
    }
    if overrides
        .keys()
        .any(|r| !groups.iter().any(|g| &g.source_root == r))
    {
        return Err(invalid(
            "A saved part type refers to an unselected motion group.",
        ));
    }
    let sizes:Vec<(usize,f64)>=groups.iter().map(|g|{let chain=chain(sk,g);(chain.len(),chain.windows(2).map(|w|norm(sub(position(&w[1]),position(&w[0])))).sum::<f64>())}).collect();
    // The torso (head to pelvis) on the hero's own bones, found as the arms are
    // (`hero_bones::HeroBones`; Baba names her head behind a word, and her
    // pelvis is the plain one, where Prepare model puts the model's hips).
    let hero=deadlock_preparation::hero_bones::HeroBones::new(sk);
    let ends=hero.name("head").zip(hero.name("pelvis")).filter(|(h,p)|lookup.contains_key(h)&&lookup.contains_key(p));
    let torso=ends.map_or(0.,|(h,p)|norm(sub(position(h),position(p))));
    let decided=groups.iter().enumerate().map(|(i,g)|{
        let shape=radii(&points[i]);let slender=shape[1]>1e-5 && shape[0]/shape[1]>=3.;let flat=shape[1]>1e-5&&shape[2]/shape[1]<=0.35;
        let joined_panel=shared.iter().any(|(&(a,b),&n)|n>=3&&(a==i||b==i));
        let (hint, descendant_hint)=group_semantic(g);let explicit=overrides.get(&g.source_root).map(|s|Kind::parse(s)).transpose()?;
        // A breast or butt bone that carries a longer part (a cape, a garment)
        // moves as that part: the whole group is one simulation.
        let reach=g.weighted_bones.iter().map(|n|norm(sub(position(n),position(&g.root)))).fold(0.,f64::max);
        let carried=matches!(hint,Some(Kind::Breast|Kind::Butt))&&torso>1e-4&&reach>BODY_PART_REACH*torso;
        let carrier=if hint==Some(Kind::Butt){"butt"}else{"breast"};
        let (hint,descendant_hint)=if carried{(hanging_hint(g),false)}else{(hint,descendant_hint)};
        // Hair and tails with small pieces hanging off them (a braid's ties) are still one strand.
        let strand_hint=explicit.map_or(matches!(hint,Some(Kind::Hair|Kind::Tail))||(hint.is_none()&&hero.is(&g.anchor,"head")),|k|matches!(k,Kind::Hair|Kind::Tail));
        let chain=match chain(sk,g) {strict if strict.is_empty()&&strand_hint=>trunk(sk,g),strict=>strict};
        let length=chain.windows(2).map(|w|norm(sub(position(&w[1]),position(&w[0])))).sum::<f64>();
        let supported=chain.len()>=2&&length>1e-4;
        // A chain that ends where it starts is a band or ring, never a strand.
        let looped=chain.len()>=4&&length>1e-4&&norm(sub(position(&chain[chain.len()-1]),position(&chain[0])))<0.3*length;
        let (kind,reason,review):(Kind,String,bool)=if let Some(kind)=explicit{(kind,"Selected part type".into(),false)}
        else if looped&&matches!(hint,None|Some(Kind::Hair)){(Kind::Rigid,"Closed ring (halo, crown or hat band); follows its bone without motion".into(),true)}
        else if on_weapon(sk,&g.anchor)&&!matches!(hint,Some(Kind::Rigid|Kind::Breast|Kind::Butt)){(Kind::Charm,"Hangs from the fitted gun; light charm swing".into(),false)}
        else if let Some(kind)=hint{
            if kind==Kind::Streamer && !(supported&&slender&&flat){
                // A long, slender but round chain is a cord or a tassel bundle (such as a
                // tassel on the right arm): it swings like a streamer. Wide or short ones are cloth.
                if supported&&slender{(Kind::Streamer,"Ribbon or tassel name on a long, round cord; streamer motion".into(),false)}
                else{(Kind::Cloth,"Ribbon name, but geometry is not a thin, elongated chain; using cloth support".into(),true)}
            }
            else if descendant_hint{(kind,"Consistent hair/tail names within the preserved physics group".into(),false)}
            else{(kind,"Part name checked against its weighted mesh and attachment hierarchy".into(),false)}
        }
        // Unnamed strands on the head are hair (names in other scripts are
        // often stripped, e.g. F_0_1 ... F_18_1), even when strips join.
        else if hero.is(&g.anchor,"head")&&supported{(Kind::Hair,"Unnamed strand on the head; hair motion".into(),false)}
        // A long hanging sleeve swings like a streamer even where its mesh
        // joins the rest of the sleeve (floor-length sleeves such as 袖1.L/R).
        else if sleeve_named(&g.source_root)&&long_strip(chain.len(),slender,flat){(Kind::Streamer,"Long hanging sleeve; streamer motion".into(),false)}
        else if joined_panel&&long_strip(chain.len(),slender,flat)&&joined_only_to_small_parts(i,&shared,&sizes){(Kind::Streamer,"Long thin strip whose mesh only joins small parts (a cuff or band); streamer motion".into(),false)}
        else if joined_panel{(Kind::Cloth,JOINED_PANEL.into(),false)}
        // A long, round, unnamed strand on the hips is a tail.
        else if is_hips(&g.anchor,&hero,sk)&&supported&&chain.len()>=4&&slender&&!flat{(Kind::Tail,"Unnamed long round strand on the hips; tail motion".into(),false)}
        else if supported&&slender&&flat{(Kind::Streamer,"Thin, elongated weighted mesh on one connected joint chain".into(),false)}
        else{(Kind::Accessory,NO_IDENTITY.into(),true)};
        // Hair buns stay still (a moving bun flung around).
        let (kind,mut reason,mut review)=if explicit.is_none()&&kind==Kind::Hair&&hair_bun(&g.source_root,g.weighted_bones.len(),shape)
            {(Kind::Rigid,"Hair bun (one round piece of hair, or a bun name); stays still".into(),false)} else {(kind,reason,review)};
        if carried&&explicit.is_none(){
            reason=format!("A longer part hangs from this {carrier} bone (reaching {reach:.0} in); it moves with that part, not as a {carrier}");
        }
        if kind==Kind::Streamer&&!supported{return Err(invalid(format!("{} cannot use streamer motion: it needs one chain of at least two weighted bones. Choose Cloth for a branching part.",g.source_root)));}
        let strand=matches!(kind,Kind::Hair|Kind::Tail);
        if strand&&!supported {
            review=true;
            reason.push_str(if kind==Kind::Hair {HAIR_CHAIN_NOTE} else {"; twist protection needs one non-collapsed chain of at least two weighted bones"});
        }
        let basis=Basis{explicit:explicit.is_some(),by_join:reason==JOINED_PANEL,own_streamer:supported&&slender&&flat,bones:chain.len(),length,
            fallback:typed_by_fallback(explicit.is_some(),kind,&reason),anchor:g.anchor.clone(),group_bones:g.bones.len()};
        // Panels whose mesh joins their neighbors stay one sheet (panels such as PF_0_*).
        let strips=if explicit.is_none()&&kind==Kind::Cloth&&reason!=JOINED_PANEL {
            let shape=|bones:&[String]|radii(&bones.iter().flat_map(|b|bone_points.get(b).into_iter().flatten().copied()).collect::<Vec<_>>());
            strips(sk,g,&position,&shape,torso)
        } else {vec![]};
        if !strips.is_empty() {
            reason.push_str(&format!("; {} long hanging strip{} move{} like streamers",strips.len(),if strips.len()==1 {""} else {"s"},if strips.len()==1 {"s"} else {""}));
        }
        let level_rest=if kind==Kind::Tail&&supported {level_rest(&chain.iter().map(|n|position(n)).collect::<Vec<_>>(),GRAVITY_UP)} else {None};
        if level_rest.is_some() {
            reason.push_str(LEVEL_TAIL_REASON);
        }
        Ok((Part{root:g.source_root.clone(),kind,reason,weighted_chain:chain,chain_length_inches:length,shape_radii_inches:shape,roll_locked:kind==Kind::Streamer||(strand&&supported),review_recommended:review,strips,level_rest},basis))
    }).collect::<Result<Vec<_>>>()?;
    let parts = harmonize_mirrors(decided);
    // Stiff pieces standing out from a shoulder stay still
    // (`cloth_switches` shoulder_still, on in this version): which they are.
    let spine = match ends { Some((h, p)) if torso > 1e-4 => sub(position(h), position(p)), _ => [0., 0., 1.] };
    let axis = (0..3).max_by(|&a, &b| spine[a].abs().total_cmp(&spine[b].abs())).unwrap_or(2);
    let up: [f64; 3] = std::array::from_fn(|r| if r == axis { spine[r].signum() } else { 0. });
    let at = |n: &str| lookup.get(n).map(|&i| -> [f64; 3] { std::array::from_fn(|r| state.world[i][r][3]) });
    // A hero whose shoulder bones carry other names (behind one word): a group
    // on one of them is read as on the bone of the app's name. Only bones found
    // there whose name differs are read so, never a copy beside the plain names.
    let shoulders: Vec<(&str, &str)> = ["clavicle_L", "clavicle_R", "arm_upper_L", "arm_upper_R"].into_iter()
        .filter_map(|name| hero.name(name).filter(|bone| *bone != name).map(|bone| (name, bone))).collect();
    let anchor_named = |anchor: &str| -> String {
        let own = anchor.strip_prefix(deadlock_preparation::own_arms::PREFIX);
        let bare = own.unwrap_or(anchor);
        match shoulders.iter().find(|(_, bone)| bare == *bone || bare.starts_with(&format!("{bone}_"))) {
            Some((name, _)) => format!("{}{name}", if own.is_some() { deadlock_preparation::own_arms::PREFIX } else { "" }),
            None => anchor.to_string(),
        }
    };
    let piece = |i: usize| {
        let g = &groups[i];
        let (Some(root), Some(bones)) = (at(&g.root), g.bones.iter().map(|n| at(n)).collect::<Option<Vec<_>>>()) else { return false };
        shoulder_piece(&anchor_named(&g.anchor), root, &bones, parts[i].shape_radii_inches, up, torso)
    };
    let found: Vec<bool> = (0..parts.len()).map(piece).collect();
    Ok((parts, found))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn part(root: &str, kind: Kind) -> Part {
        Part { root: root.into(), kind, reason: String::new(), weighted_chain: vec![], chain_length_inches: 56.2, shape_radii_inches: [0.; 3], roll_locked: kind == Kind::Streamer, review_recommended: false, strips: vec![], level_rest: None }
    }
    fn basis(explicit: bool, by_join: bool, own_streamer: bool, bones: usize, length: f64) -> Basis {
        Basis { explicit, by_join, own_streamer, bones, length, fallback: false, anchor: "spine_3".into(), group_bones: bones }
    }
    fn group(bones: &[&str]) -> Group {
        let names: Vec<String> = bones.iter().map(|n| format!("dmb_secondary_{n}")).collect();
        Group { source_root: bones[0].into(), root: names[0].clone(), anchor: "spine_3".into(), weighted_bones: names.clone(), bones: names }
    }
    /// A skeleton of (name, parent) rows and the group of every bone but the first.
    fn rig(rows: &[(&str, i32)], weighted: &[&str]) -> (Skeleton, Group) {
        let n = rows.len();
        let sk = Skeleton { names: rows.iter().map(|r| r.0.into()).collect(), parents: rows.iter().map(|r| r.1).collect(),
            positions: vec![[0.; 3]; n], rotations: vec![[0., 0., 0., 1.]; n], scales: vec![1.; n], flags: vec![0; n] };
        let bones: Vec<String> = rows[1..].iter().map(|r| r.0.into()).collect();
        (sk, Group { source_root: bones[0].clone(), root: bones[0].clone(), anchor: rows[0].0.into(), bones, weighted_bones: weighted.iter().map(|w| w.to_string()).collect() })
    }
    #[test]
    fn a_strand_with_small_side_pieces_keeps_its_main_chain() {
        // A braid whose ties hang off joints 2 and 4; joint 3 is an unweighted helper.
        let (sk, braid) = rig(&[("head", -1), ("plait1", 0), ("plait2", 1), ("tie_L", 2), ("tie_R", 2), ("plait3", 2), ("plait4", 5), ("bead", 6), ("plait5", 6), ("plait6", 8)],
            &["plait1", "plait2", "tie_L", "tie_R", "plait4", "bead", "plait5", "plait6"]);
        assert!(chain(&sk, &braid).is_empty());
        assert_eq!(trunk(&sk, &braid), ["plait1", "plait2", "plait4", "plait5", "plait6"]);
        // A cape splitting into two long panels is not one strand.
        let (sk, cape) = rig(&[("spine", -1), ("cape1", 0), ("left1", 1), ("left2", 2), ("left3", 3), ("right1", 1), ("right2", 5), ("right3", 6)],
            &["cape1", "left1", "left2", "left3", "right1", "right2", "right3"]);
        assert!(trunk(&sk, &cape).is_empty());
        // Nor is a tip that splits in two equal ends.
        let (sk, fork) = rig(&[("head", -1), ("a", 0), ("b", 1), ("c", 1)], &["a", "b", "c"]);
        assert!(trunk(&sk, &fork).is_empty());
        assert!(semantic("plait__jnt1") == Some(Kind::Hair) && semantic("三つ編み_L") == Some(Kind::Hair) && semantic("辫子_01") == Some(Kind::Hair));
    }
    #[test]
    fn long_panels_inside_a_cloth_part_are_strips() {
        // A back cloak with a short center strip, a small flap, two long
        // panels to the knees, and a short tab that is not a strip.
        let rows = [("spine", -1), ("cape1", 0), ("flap", 1), ("cape2", 1), ("left1", 3), ("left2", 4), ("left3", 5), ("right1", 3), ("right2", 7), ("right3", 8), ("tab1", 1), ("tab2", 10), ("tab3", 11)];
        let weighted: Vec<&str> = rows[1..].iter().map(|r| r.0).collect();
        let (sk, cape) = rig(&rows, &weighted);
        let at = |n: &str| -> [f64; 3] {
            match n {
                "spine" | "cape1" => [0., 0., 70.], "flap" => [0., 3., 66.], "cape2" => [0., 0., 64.],
                "left1" => [-1., 4., 54.], "left2" => [-2., 5., 44.], "left3" => [-3., 6., 34.],
                "right1" => [-1., -4., 54.], "right2" => [-2., -5., 44.], "right3" => [-3., -6., 34.],
                "tab1" => [0., 0., 68.], "tab2" => [0., 0., 66.], _ => [0., 0., 64.],
            }
        };
        let strip_shape = |_: &[String]| [10., 4., 1.];
        let strips_found = strips(&sk, &cape, &at, &strip_shape, 27.);
        let tips: Vec<&str> = strips_found.iter().map(|s| s.path.last().unwrap().as_str()).collect();
        assert_eq!(tips, ["left3", "right3"]);
        assert_eq!(strips_found[0].path, ["cape1", "cape2", "left1", "left2", "left3"]);
        assert_eq!(strips_found[0].branch, 2);
        // A tube or a block is not a strip, and an unweighted root has none.
        assert!(strips(&sk, &cape, &at, &|_: &[String]| [10., 6., 5.], 27.).is_empty());
        let (sk, loose) = rig(&rows, &weighted[1..]);
        assert!(strips(&sk, &loose, &at, &strip_shape, 27.).is_empty());
    }
    #[test]
    fn a_breast_bone_carrying_a_longer_part_takes_that_part_s_type() {
        // An MMD model with a cape hanging from each 胸上2; the left one also
        // carries ribbons, a phone and a clip.
        assert_eq!(hanging_hint(&group(&["胸上2.R", "R_capeA__jnt1", "R_capeA__jnt5", "胸先.R"])), Some(Kind::Cloth));
        assert_eq!(hanging_hint(&group(&["胸上2.L", "L_capeA__jnt1", "ribbonE_01_jnt", "phone_jnt", "clipA_jnt", "ribbonJ_01_jnt", "胸先.L"])), Some(Kind::Cloth));
        // Front clothes flaps with spikes at their ends.
        assert_eq!(hanging_hint(&group(&["胸上2.L", "clothes_base_L_a_01_jnt", "spike_base_L_a_01_jnt"])), Some(Kind::Cloth));
        assert_eq!(hanging_hint(&group(&["胸上2.L", "ribbon_L_01", "ribbon_L_02"])), Some(Kind::Streamer));
        // Unnamed pieces leave it to the mesh; the breast's own tip never counts.
        assert_eq!(hanging_hint(&group(&["胸上2.L", "Bone_012", "胸先.L"])), None);
    }
    #[test]
    fn a_short_solid_piece_standing_out_from_a_shoulder_is_a_shoulder_piece() {
        const UP: [f64; 3] = [0., 0., 1.];
        const SOLID: [f64; 3] = [3.7, 1.9, 1.3];
        let root = [0., 13., 70.];
        // Five joints running back from the shoulder, rising a little: about 6 in on a 24 in torso.
        let level: Vec<[f64; 3]> = (0..5).map(|k| [-1.5 * k as f64, 13., 70. + 0.25 * k as f64]).collect();
        for anchor in ["arm_upper_L", "clavicle_R", "dmb_own_arm_upper_L"] {
            assert!(shoulder_piece(anchor, root, &level, SOLID, UP, 24.), "{anchor}");
        }
        // Elsewhere on the body, or further down the arm, it is not.
        for anchor in ["spine_3", "head", "pelvis", "arm_lower_L", "hand_R"] {
            assert!(!shoulder_piece(anchor, root, &level, SOLID, UP, 24.), "{anchor}");
        }
        // A piece that hangs, a long one, a flat or a slender one is cloth or a strip.
        let hangs: Vec<[f64; 3]> = (0..5).map(|k| [-0.5 * k as f64, 13., 70. - 1.5 * k as f64]).collect();
        assert!(!shoulder_piece("arm_upper_L", root, &hangs, SOLID, UP, 24.));
        let long: Vec<[f64; 3]> = (0..5).map(|k| [-3. * k as f64, 13., 70.]).collect();
        assert!(!shoulder_piece("arm_upper_L", root, &long, SOLID, UP, 24.));
        assert!(!shoulder_piece("arm_upper_L", root, &level, [3.7, 1.9, 0.4], UP, 24.));
        assert!(!shoulder_piece("arm_upper_L", root, &level, [6., 1.9, 1.3], UP, 24.));
        // Without a torso to measure by, nothing is.
        assert!(!shoulder_piece("arm_upper_L", root, &level, SOLID, UP, 0.));
    }
    #[test]
    fn with_shoulder_still_only_fallback_shoulder_pieces_become_rigid() {
        // The rules as they were before the cloth switches: every switch off.
        crate::cloth_switches::with(crate::cloth_switches::Switches::OFF, || {
            use crate::cloth_switches::Switches;
            let typed = |root: &str, kind: Kind, reason: &str| Part { reason: reason.into(), ..part(root, kind) };
            let model = || vec![
                typed("spike_L", Kind::Accessory, NO_IDENTITY),
                typed("spike_named", Kind::Accessory, "Part name checked against its weighted mesh and attachment hierarchy"),
                typed("spike_chosen", Kind::Accessory, "Selected part type"),
                typed("sleeve_L", Kind::Cloth, JOINED_PANEL),
            ];
            let every = |_: usize| true;
            let json = |parts: &[Part]| serde_json::to_value(parts).unwrap();
            // Off: nothing changes.
            let mut off = model();
            still_shoulder_pieces(&mut off, Switches::OFF, every);
            assert_eq!(json(&off), json(&model()));
            // On: only the piece nothing names becomes rigid, with its reason.
            let on = Switches { shoulder_still: true, ..Switches::OFF };
            let mut parts = model();
            still_shoulder_pieces(&mut parts, on, every);
            assert_eq!(parts[0].kind, Kind::Rigid);
            assert_eq!(parts[0].reason, SHOULDER_PIECE);
            assert!(!parts[0].roll_locked && !parts[0].review_recommended);
            assert_eq!(json(&parts[1..]), json(&model()[1..]));
            // Only where the shape says so.
            let mut parts = model();
            still_shoulder_pieces(&mut parts, on, |i| i != 0);
            assert_eq!(json(&parts), json(&model()));
            // Never every part of a model: then nothing would move.
            let alone = || vec![typed("spike_L", Kind::Accessory, NO_IDENTITY), typed("spike_R", Kind::Accessory, NO_IDENTITY)];
            let mut parts = alone();
            still_shoulder_pieces(&mut parts, on, every);
            assert_eq!(json(&parts), json(&alone()));
        })
    }
    #[test]
    fn hair_buns_are_round_one_bone_pieces_or_bun_names() {
        // Buns on one weighted bone, about 1.5 x 1.4 x 0.8 in.
        assert!(hair_bun("L_hairD_01_jnt", 1, [1.54, 1.38, 0.83]));
        // A strand on one bone is long, not round; strands on several bones move.
        assert!(!hair_bun("ahoge_01", 1, [2.4, 0.5, 0.2]));
        assert!(!hair_bun("L_hairC_01_jnt", 3, [4.21, 1.23, 0.42]));
        // Names count whatever the shape, but not words that merely contain "bun".
        for name in ["hair_bun_L", "Buns", "お団子.R", "发髻", "Odango_01"] {
            assert!(hair_bun(name, 4, [3., 0.5, 0.2]), "{name}");
        }
        assert!(!hair_bun("bunny_ear_L", 3, [3., 0.5, 0.2]));
    }
    #[test]
    fn long_sleeves_and_strips_joined_only_to_cuffs_are_streamers() {
        for name in ["L_sleeveD_01_jnt_1", "Sleeve_L", "袖1.L", "左袖子"] {
            assert!(sleeve_named(name), "{name}");
        }
        assert!(!sleeve_named("L_ribbonA_01_jnt_1"));
        // A floor-length sleeve (24 joints, thin and flat) is a long strip; a
        // one- or two-joint cuff is not, and neither is a round cord.
        assert!(long_strip(24, true, true));
        assert!(!long_strip(2, true, true) && !long_strip(24, true, false) && !long_strip(24, false, true));
        // Group 0 is the sleeve; 1 and 2 are a cuff and a band; 3 is a panel of
        // the same size (a skirt panel next to another).
        let sizes = [(24, 56.), (1, 0.), (2, 3.2), (24, 50.)];
        let only_cuffs = BTreeMap::from([((0, 1), 12), ((0, 2), 5), ((1, 2), 3)]);
        assert!(joined_only_to_small_parts(0, &only_cuffs, &sizes));
        let with_panel = BTreeMap::from([((0, 1), 12), ((0, 3), 40)]);
        assert!(!joined_only_to_small_parts(0, &with_panel, &sizes));
        // Two or fewer shared triangles are not a join.
        let touching = BTreeMap::from([((0, 3), 2)]);
        assert!(joined_only_to_small_parts(0, &touching, &sizes));
    }
    #[test]
    fn mirror_names_match_by_their_side_marker() {
        assert_eq!(mirror_key("L_sleeveD_01_jnt_1"), mirror_key("R_sleeveD_01_jnt_1"));
        assert_eq!(mirror_key("sleeve.L"), mirror_key("sleeve.R"));
        assert_eq!(mirror_key("Hair_Left_01"), mirror_key("Hair_Right_01"));
        assert_eq!(mirror_key("袖左"), mirror_key("袖右"));
        assert!(mirror_key("M_hairA_01_jnt").is_none() && mirror_key("裙子_0_1").is_none() && mirror_key("L_R_strap").is_none());
        assert_ne!(mirror_key("L_sleeveD_01_jnt_1"), mirror_key("R_sleeveI_01_jnt"));
    }
    #[test]
    fn a_side_joined_only_on_its_own_follows_its_streamer_twin() {
        // The left sleeve touches a cord on the left forearm only.
        let parts = harmonize_mirrors(vec![
            (part("L_sleeveD_01_jnt_1", Kind::Cloth), basis(false, true, true, 30, 56.2)),
            (part("R_sleeveD_01_jnt_1", Kind::Streamer), basis(false, false, true, 30, 56.2)),
            (part("L_sleeveI_01_jnt", Kind::Accessory), basis(false, false, false, 2, 3.2)),
        ]);
        assert_eq!(parts.iter().map(|p| p.kind).collect::<Vec<_>>(), [Kind::Streamer, Kind::Streamer, Kind::Accessory]);
        assert!(parts[0].roll_locked && parts[0].reason.contains("R_sleeveD_01_jnt_1"));
    }
    #[test]
    fn sheets_joined_on_both_sides_chosen_types_and_different_chains_stay() {
        let kinds = |rows: Vec<(Part, Basis)>| harmonize_mirrors(rows).into_iter().map(|p| p.kind).collect::<Vec<_>>();
        // MMD sleeve or skirt sheets: both sides join their neighbors.
        assert_eq!(kinds(vec![(part("袖_L_0", Kind::Cloth), basis(false, true, true, 8, 20.)), (part("袖_R_0", Kind::Cloth), basis(false, true, true, 8, 20.))]), [Kind::Cloth, Kind::Cloth]);
        // The user chose cloth for the joined side.
        assert_eq!(kinds(vec![(part("L_sleeve", Kind::Cloth), basis(true, false, true, 30, 56.)), (part("R_sleeve", Kind::Streamer), basis(false, false, true, 30, 56.))]), [Kind::Cloth, Kind::Streamer]);
        // Its own shape is not a streamer's (a wide panel).
        assert_eq!(kinds(vec![(part("L_sleeve", Kind::Cloth), basis(false, true, false, 30, 56.)), (part("R_sleeve", Kind::Streamer), basis(false, false, true, 30, 56.))]), [Kind::Cloth, Kind::Streamer]);
        // The chains differ (bone count or length).
        assert_eq!(kinds(vec![(part("L_sleeve", Kind::Cloth), basis(false, true, true, 12, 56.)), (part("R_sleeve", Kind::Streamer), basis(false, false, true, 30, 56.))]), [Kind::Cloth, Kind::Streamer]);
        assert_eq!(kinds(vec![(part("L_sleeve", Kind::Cloth), basis(false, true, true, 30, 30.)), (part("R_sleeve", Kind::Streamer), basis(false, false, true, 30, 56.))]), [Kind::Cloth, Kind::Streamer]);
    }
    #[test]
    fn only_the_last_fallback_counts_as_a_part_with_no_evidence_of_its_own() {
        assert!(typed_by_fallback(false, Kind::Accessory, NO_IDENTITY));
        // A chosen type, a type found from a name or the mesh, and any other
        // kind are evidence of their own.
        assert!(!typed_by_fallback(true, Kind::Accessory, NO_IDENTITY));
        assert!(!typed_by_fallback(false, Kind::Accessory, "Part name checked against its weighted mesh and attachment hierarchy"));
        assert!(!typed_by_fallback(false, Kind::Cloth, JOINED_PANEL));
        assert!(!typed_by_fallback(false, Kind::Rigid, NO_IDENTITY));
    }
    #[test]
    fn a_side_typed_only_by_the_fallback_follows_its_cloth_twin() {
        // Mirrored hem pieces: the left one's mesh joins its neighbor and is a
        // cloth panel; the right one's weights never reach that, so nothing
        // about it pointed to a type.
        let side = |root: &str, kind: Kind, explicit: bool, fallback: bool, anchor: &str, group_bones: usize| {
            let mut basis = basis(explicit, kind == Kind::Cloth, false, 5, 20.);
            basis.fallback = fallback;
            basis.anchor = anchor.into();
            basis.group_bones = group_bones;
            let mut part = part(root, kind);
            part.review_recommended = fallback;
            (part, basis)
        };
        let parts = harmonize_mirrors(vec![
            side("hem_L_01", Kind::Cloth, false, false, "leg_L", 6),
            side("hem_R_01", Kind::Accessory, false, true, "leg_R", 6),
            side("hem_C_01", Kind::Accessory, false, true, "pelvis", 6),
        ]);
        assert_eq!(parts.iter().map(|p| p.kind).collect::<Vec<_>>(), [Kind::Cloth, Kind::Cloth, Kind::Accessory]);
        assert!(!parts[1].review_recommended && !parts[1].roll_locked && parts[1].reason.contains("hem_L_01"));
        // The same anchor on both sides counts too.
        let kinds = |rows: Vec<(Part, Basis)>| harmonize_mirrors(rows).into_iter().map(|p| p.kind).collect::<Vec<_>>();
        assert_eq!(kinds(vec![side("hem_L_01", Kind::Cloth, false, false, "pelvis", 6), side("hem_R_01", Kind::Accessory, false, true, "pelvis", 6)]), [Kind::Cloth, Kind::Cloth]);
        // A type the user chose, on either side, stays.
        assert_eq!(kinds(vec![side("hem_L_01", Kind::Cloth, true, false, "leg_L", 6), side("hem_R_01", Kind::Accessory, false, true, "leg_R", 6)]), [Kind::Cloth, Kind::Accessory]);
        assert_eq!(kinds(vec![side("hem_L_01", Kind::Cloth, false, false, "leg_L", 6), side("hem_R_01", Kind::Accessory, true, false, "leg_R", 6)]), [Kind::Cloth, Kind::Accessory]);
        // A different number of bones, or another anchor, is not the same part.
        assert_eq!(kinds(vec![side("hem_L_01", Kind::Cloth, false, false, "leg_L", 6), side("hem_R_01", Kind::Accessory, false, true, "leg_R", 5)]), [Kind::Cloth, Kind::Accessory]);
        assert_eq!(kinds(vec![side("hem_L_01", Kind::Cloth, false, false, "leg_L", 6), side("hem_R_01", Kind::Accessory, false, true, "spine_3", 6)]), [Kind::Cloth, Kind::Accessory]);
        // An accessory typed by something else than the fallback, and a twin that
        // is not cloth, stay.
        assert_eq!(kinds(vec![side("hem_L_01", Kind::Cloth, false, false, "leg_L", 6), side("hem_R_01", Kind::Accessory, false, false, "leg_R", 6)]), [Kind::Cloth, Kind::Accessory]);
        assert_eq!(kinds(vec![side("hem_L_01", Kind::Streamer, false, false, "leg_L", 6), side("hem_R_01", Kind::Accessory, false, true, "leg_R", 6)]), [Kind::Streamer, Kind::Accessory]);
        // The streamer rule above keeps its result with the new fields.
        let parts = harmonize_mirrors(vec![
            (part("L_sleeveD_01_jnt_1", Kind::Cloth), basis(false, true, true, 30, 56.2)),
            (part("R_sleeveD_01_jnt_1", Kind::Streamer), basis(false, false, true, 30, 56.2)),
        ]);
        assert_eq!(parts.iter().map(|p| p.kind).collect::<Vec<_>>(), [Kind::Streamer, Kind::Streamer]);
    }
    #[test]
    fn generic_group_uses_consistent_descendants_but_never_overrides_a_known_part() {
        let mut group = Group {
            source_root: "spring_001".into(),
            root: "spring_001".into(),
            anchor: "head".into(),
            bones: vec![
                "spring_001".into(),
                "hair_back_02".into(),
                "hair_back_03".into(),
            ],
            weighted_bones: vec!["hair_back_02".into(), "hair_back_03".into()],
        };
        assert_eq!(group_semantic(&group), (Some(Kind::Hair), true));
        group.bones = vec!["spring_001".into(), "tail_02".into()];
        assert_eq!(group_semantic(&group), (Some(Kind::Tail), true));
        group.bones.push("hair_03".into());
        assert_eq!(group_semantic(&group), (None, false));
        group.source_root = "cloth_panel".into();
        assert_eq!(group_semantic(&group), (Some(Kind::Cloth), false));
        group.source_root = "spring_001".into();
        group.bones = vec!["spring_001".into(), "spring_002".into()];
        assert_eq!(group_semantic(&group), (None, false));
    }
    #[test]
    fn names_keep_hair_tail_ears_and_streamers_separate() {
        for (n, k) in [
            ("ponytail_ribbon_hair", Kind::Hair),
            ("tail_base", Kind::Tail),
            ("ear_L", Kind::Ear),
            ("ribbon_left", Kind::Streamer),
            ("tasselA_01_jnt", Kind::Streamer),
            ("sword_tassel_R", Kind::Streamer),
            ("skirt_front", Kind::Cloth),
        ] {
            assert_eq!(semantic(n), Some(k));
        }
        assert_eq!(semantic("spring_01"), None);
        assert_eq!(semantic("rear_support"), None);
    }
    #[test]
    fn breasts_and_rigid_accessories_never_get_hair_motion() {
        for (n, k) in [
            ("Bone_Breast_L_00", Kind::Breast),
            ("Butt_L_00", Kind::Butt),
            ("臀部_R", Kind::Butt),
            ("尻尾_01", Kind::Tail),
            ("左胸", Kind::Breast),
            ("HairPin_01", Kind::Rigid),
            ("hair_ornament", Kind::Rigid),
            ("髪飾り", Kind::Rigid),
            ("Halo_00", Kind::Rigid),
            ("hat_base_M_a_01_jnt", Kind::Rigid),
            ("Hat_Ribbon_00", Kind::Streamer),
            ("hair_back_01", Kind::Hair),
        ] {
            assert_eq!(semantic(n), Some(k), "{n}");
        }
        let maps = crate::secondary_auto::parameters(Kind::Rigid, 0.5, false, 4., 0.2, None).unwrap();
        assert_eq!((maps[0], maps[3]), (1., 0.));
        let breast = crate::secondary_auto::parameters(Kind::Breast, 0., true, 2., 0.2, None).unwrap();
        assert!(breast[0] < 1. && breast[3] == 0. && breast[4] >= 0.4 && breast[4] <= 1.5);
    }
    #[test]
    fn charms_get_a_light_swing_that_never_sags_into_the_gun() {
        for (n, k) in [
            ("Charm_00", Kind::Charm),
            ("Key_Chain_01", Kind::Charm),
            ("hair_charm", Kind::Charm),
            ("chest_pendant", Kind::Charm),
            ("Earring_Dangle", Kind::Charm),
            ("ペンダント", Kind::Charm),
            ("gun_strap", Kind::Cloth),
        ] {
            assert_eq!(semantic(n), Some(k), "{n}");
        }
        let pivot = crate::secondary_auto::parameters(Kind::Charm, 0., true, 3., 0.2, None).unwrap();
        assert_eq!(pivot[0], 1.);
        let tip = crate::secondary_auto::parameters(Kind::Charm, 1., false, 3., 0.2, None).unwrap();
        // Goal, drag, gravity and travel: settles quickly, no sag, small travel.
        assert!(tip[0] >= 0.3 && tip[0] < 0.5 && tip[1] >= 0.3 && tip[3] == 0. && tip[4] > 0. && tip[4] <= 1.2);
        let soft = crate::secondary_auto::parameters(Kind::Charm, 1., false, 3., 0.2, Some("soft")).unwrap();
        let stiff = crate::secondary_auto::parameters(Kind::Charm, 1., false, 3., 0.2, Some("stiff")).unwrap();
        assert!(soft[4] > tip[4] && tip[4] > stiff[4] && stiff[0] > tip[0] && tip[0] > soft[0]);
        // A long strap is still limited; a tiny keychain still moves a little.
        assert!(crate::secondary_auto::parameters(Kind::Charm, 1., false, 40., 0.2, None).unwrap()[4] <= 1.2);
        assert!(crate::secondary_auto::parameters(Kind::Charm, 1., false, 0.1, 0.2, None).unwrap()[4] >= 0.2);
        assert!(crate::secondary_auto::parameters(Kind::Charm, 1., false, 3., 0.2, Some("wild")).is_err());
    }
    #[test]
    fn groups_on_a_hero_weapon_bone_are_charms() {
        let sk = Skeleton {
            names: vec!["pelvis".into(), "hand_R".into(), "weaponPivot".into(), "weapon".into(), "weapon_aim_target".into()],
            parents: vec![-1, 0, 1, 2, 0],
            positions: vec![[0.; 3]; 5],
            rotations: vec![[0., 0., 0., 1.]; 5],
            scales: vec![1.; 5],
            flags: vec![0; 5],
        };
        assert!(on_weapon(&sk, "weapon") && on_weapon(&sk, "weaponPivot"));
        assert!(!on_weapon(&sk, "hand_R") && !on_weapon(&sk, "weapon_aim_target") && !on_weapon(&sk, "missing"));
    }
    #[test]
    fn shape_is_rotation_invariant() {
        let p = vec![
            [-10., -1., 0.],
            [10., -1., 0.],
            [10., 1., 0.],
            [-10., 1., 0.],
        ];
        let a = radii(&p);
        let q = p
            .iter()
            .map(|p| {
                [
                    (p[0] - p[1]) * 0.5f64.sqrt(),
                    (p[0] + p[1]) * 0.5f64.sqrt(),
                    0.,
                ]
            })
            .collect::<Vec<_>>();
        let b = radii(&q);
        for i in 0..3 {
            assert!((a[i] - b[i]).abs() < 1e-8);
        }
    }
    /// Joint positions every `pitch` inches along `direction` from `start`.
    fn line(start: [f64; 3], direction: [f64; 3], joints: usize, pitch: f64) -> Vec<[f64; 3]> {
        (0..joints).map(|k| std::array::from_fn(|r| start[r] + direction[r] * pitch * k as f64)).collect()
    }
    #[test]
    fn only_straight_level_tails_hang_from_their_rest_pose() {
        let up = [0., 0., 1.];
        // The MMD tail: 8 weighted joints, about 50 in, straight back and almost level.
        let d = [0., 0.99, -0.11].map(|v: f64| v / (0.99f64 * 0.99 + 0.11 * 0.11).sqrt());
        let level = level_rest(&line([0., 4., 38.], d, 8, 7.1), up).unwrap();
        assert!((level.outer_straightness - 1.).abs() < 1e-12 && (level.vertical + 0.11).abs() < 1e-3);
        // Joints along `segments` (length, direction) from the origin.
        let path = |segments: &[(f64, [f64; 3])]| {
            let mut points = vec![[0.; 3]];
            for (length, d) in segments {
                let d = d.map(|v| v / norm(*d));
                let last = points[points.len() - 1];
                points.push(std::array::from_fn(|r| last[r] + d[r] * length));
            }
            points
        };
        // That tail's real shape: down and back off the hips, bends of 26° and
        // 28°, then five level 7.86 in segments. The whole chain is not straight
        // (0.957–0.960 measured); past its base it is.
        let mut segments = vec![(4.3, [0., 0.52, -0.85]), (2.5, [0., 0.85, -0.53]), (4.1, [0., 1., -0.08])];
        segments.extend([(7.86, [0., 1., 0.]); 5]);
        let real = level_rest(&path(&segments), up).unwrap();
        assert!(real.outer_straightness > 0.999 && (real.vertical + 0.11).abs() < 0.01, "{real:?}");
        // A bend at the base passes, a bend in the outer part does not.
        let mut base = vec![(5., [0., 1., -1.])];
        base.extend([(5., [0., 1., 0.]); 6]);
        assert!(level_rest(&path(&base), up).is_some());
        let mut outer = vec![(5., [0., 1., 0.]); 5];
        outer.extend([(5., [35f64.to_radians().sin(), 35f64.to_radians().cos(), 0.]); 2]);
        assert_eq!(level_rest(&path(&outer), up), None);
        // A J-shaped tail hangs and only its tip curls out level: steep overall.
        let mut j = vec![(5., [0., 0., -1.]); 6];
        j.extend([(5., [0., 1., 0.]); 2]);
        assert_eq!(level_rest(&path(&j), up), None);
        // Tails modelled hanging (vertical -0.71 to -0.92 on other models).
        for z in [-0.714f64, -0.921, -1.] {
            let h = (1. - z * z).sqrt();
            assert_eq!(level_rest(&line([0., 4., 38.], [0., h, z], 8, 7.1), up), None);
        }
        // Pointing up, and level but curled into a quarter circle.
        assert_eq!(level_rest(&line([0., 4., 38.], [0., 0.5, 0.866], 8, 7.1), up), None);
        let curl: Vec<[f64; 3]> = (0..8).map(|k| {
            let a = std::f64::consts::FRAC_PI_2 * k as f64 / 7.;
            [20. * (1. - a.cos()), 20. * a.sin(), 38.]
        }).collect();
        assert_eq!(level_rest(&curl, up), None);
        // Just inside the limits, and the character's own up direction.
        assert!(level_rest(&line([0.; 3], [0., 0.87, -0.49], 5, 3.), up).is_some());
        assert_eq!(level_rest(&line([0.; 3], [0., 0.86, -0.51], 5, 3.), up), None);
        assert_eq!(level_rest(&line([0.; 3], [0., 1., 0.], 5, 3.), [0., 1., 0.]), None);
        assert!(level_rest(&line([0.; 3], [0., 0., -1.], 5, 3.), [0., 1., 0.]).is_some());
        // Too short for an outer part of three joints: the whole chain, 0.98
        // (a single bend of about 23°).
        let bent = |angle: f64| vec![[0., 0., 0.], [0., 10., 0.], [0., 10. + 10. * angle.cos(), 10. * angle.sin()]];
        assert!(level_rest(&bent(0.35), up).is_some());
        assert_eq!(level_rest(&bent(0.45), up), None);
        // Collapsed or single-joint chains never hang.
        assert_eq!(level_rest(&[[0.; 3]], up), None);
        assert_eq!(level_rest(&[[0.; 3], [0.; 3]], up), None);
    }
}
