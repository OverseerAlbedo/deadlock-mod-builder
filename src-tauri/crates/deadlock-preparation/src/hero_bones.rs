//! The hero's body bones by the names the app gives them (`head`, `pelvis`,
//! `spine_*`, `clavicle_<side>`, `arm_upper_<side>` ...). Most heroes carry
//! those names; one (the game's Baba) names her upper body behind one word
//! (`baba_head`, `baba_spine_0..3`, `baba_clavicle_L`, `baba_arm_upper_L`)
//! beside a plainly named pelvis and legs. The rules that read the hero's body
//! by these names find its bones here, in one order: the bone of that name,
//! else the bone of its body role (`automap::hero_roles`, which also reads
//! names behind one word), else the one bone `<word>_<name>`.
//!
//! The plain name always comes first, so a hero that has the plain names and
//! also a copy of them behind a word (a second creature it carries) is read by
//! its plain names, exactly as before.
use crate::automap;
use deadlock_skeleton::Skeleton;
use std::{
    cell::OnceCell,
    collections::{BTreeMap, BTreeSet},
};

/// The body role of a bone the app names (`automap` roles), when it has one.
fn role_of(name: &str) -> Option<&'static str> {
    Some(match name {
        "pelvis" => "pelvis",
        "head" => "head",
        "neck_0" => "neck",
        "arm_upper_L" => "upperarm_L",
        "arm_upper_R" => "upperarm_R",
        "arm_lower_L" => "forearm_L",
        "arm_lower_R" => "forearm_R",
        "hand_L" => "hand_L",
        "hand_R" => "hand_R",
        "leg_upper_L" => "thigh_L",
        "leg_upper_R" => "thigh_R",
        "leg_lower_L" => "shin_L",
        "leg_lower_R" => "shin_R",
        _ => return None,
    })
}

/// A hero skeleton's bones by the names the app gives them. The body roles are
/// read once, and only when a plain name is missing.
pub struct HeroBones<'a> {
    skeleton: &'a Skeleton,
    roles: OnceCell<BTreeMap<String, String>>,
}

impl<'a> HeroBones<'a> {
    pub fn new(skeleton: &'a Skeleton) -> Self {
        Self { skeleton, roles: OnceCell::new() }
    }
    fn roles(&self) -> &BTreeMap<String, String> {
        self.roles.get_or_init(|| {
            let Ok((target, _)) = deadlock_skeleton::transforms::prepare_target(self.skeleton) else { return BTreeMap::new() };
            let bones: Vec<crate::algorithms::Bone> = target.iter().map(crate::algorithms::Bone::from).collect();
            automap::hero_roles(&bones, &BTreeMap::new()).map(|found| found.roles).unwrap_or_default()
        })
    }
    /// The bone the app calls `name` (its index): the bone of that name, else
    /// the bone of its body role, else the one bone `<word>_<name>`
    /// ([`by_name`]). A bone without a body role (a clavicle) skips the second.
    pub fn bone(&self, name: &str) -> Option<usize> {
        let names = &self.skeleton.names;
        if let Some(i) = names.iter().position(|n| n == name) {
            return Some(i);
        }
        role_of(name)
            .and_then(|role| self.roles().get(role))
            .and_then(|bone| names.iter().position(|n| n == bone))
            .or_else(|| by_name(self.skeleton, name))
    }
    /// [`Self::bone`] for the rules that read the plain name in any letter case.
    pub fn any_case(&self, name: &str) -> Option<usize> {
        self.skeleton.names.iter().position(|n| n.eq_ignore_ascii_case(name)).or_else(|| self.bone(name))
    }
    /// Whether `bone` is the bone the app calls `name` ([`Self::any_case`]).
    pub fn is(&self, bone: &str, name: &str) -> bool {
        bone.eq_ignore_ascii_case(name) || self.any_case(name).is_some_and(|i| self.skeleton.names[i] == bone)
    }
    /// The name of [`Self::bone`].
    pub fn name(&self, name: &str) -> Option<&'a str> {
        self.bone(name).map(|i| self.skeleton.names[i].as_str())
    }
    /// The spine bones (indices, in skeleton order): every bone named
    /// `spine_*`, or when there is none, every bone `<word>_spine_*` of the one
    /// word that names spine bones so (none when several words do). The spine
    /// is a row of bones with no single body role, so no role is read.
    pub fn spine(&self) -> Vec<usize> {
        let names = &self.skeleton.names;
        let plain: Vec<usize> = (0..names.len()).filter(|&i| names[i].starts_with("spine_")).collect();
        if !plain.is_empty() {
            return plain;
        }
        let all: BTreeSet<&str> = names.iter().map(String::as_str).collect();
        let word_of = |n: &str| automap::unprefixed(n, &all).filter(|(_, rest)| rest.starts_with("spine_")).map(|(word, _)| word.to_string());
        let words: BTreeSet<String> = names.iter().filter_map(|n| word_of(n)).collect();
        if words.len() != 1 {
            return vec![];
        }
        let word = words.into_iter().next().unwrap_or_default();
        (0..names.len()).filter(|&i| word_of(&names[i]).as_deref() == Some(word.as_str())).collect()
    }
}

/// A hero bone by its usual name, or `<word>_<name>` when no bone is called
/// `<name>` and exactly one bone carries it behind one word (the rule of the
/// hero's body roles, `automap::hero_roles`).
pub(crate) fn by_name(skeleton: &Skeleton, name: &str) -> Option<usize> {
    if let Some(i) = skeleton.names.iter().position(|n| n == name) {
        return Some(i);
    }
    let names: BTreeSet<&str> = skeleton.names.iter().map(String::as_str).collect();
    let mut found = skeleton.names.iter().enumerate().filter(|(_, n)| automap::unprefixed(n, &names).is_some_and(|(_, rest)| rest == name));
    let (first, _) = found.next()?;
    found.next().is_none().then_some(first)
}
