//! Ability effects that sit on a hero part (a hero's jetpack: its fire while
//! standing, its thrust, its overheat): effects an ability record names that
//! the game draws on a part of the hero's own model, so a replacement model
//! without that part shows them floating where the part was. Where the game
//! draws them is the game code's, not the files', so they are not found by the
//! attachment rule of `ambient_effects`; they are listed here instead, in
//! `resources/catalog/part_effects.json`: one group per hero part, each effect
//! by its top `.vpcf_c` with the parts that draw it.
//!
//! With a replacement model each listed effect is hidden by default (its parts
//! with `PartSettings::hidden`, the writer of Extras → Effects, and chosen in
//! `TreeEdit.shared`, as the parts lie outside the hero's own folders), unless
//! the user turned it on (`Customization.part_effects`, Extras → Effects). A
//! part two effects of a group share is hidden while one of them is off. When
//! Mesh mapping keeps the hero's part (`PartEffectGroup::kept_by`, `kept`), the
//! default is the other way round: every effect of the group shown. A saved
//! choice is used as saved either way.
use deadlock_core::text::casefold;
use deadlock_project::effect_edit::{EffectEditRow, PartSettings, TreeEdit};
use deadlock_project::{MeshMapping, Project};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// One effect of a group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartEffect {
    /// The effect's top (`.vpcf_c`), as Extras → Effects lists it.
    pub top: String,
    /// Its name on the page (English; `effectTexts.ts` holds its translation).
    pub label: String,
    /// The parts hidden while it is off (`.vpcf_c`).
    pub parts: Vec<String>,
}
/// What on Mesh mapping keeps the hero's part a group's effects sit on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptBy {
    /// The hero's base render node that holds the part: kept whole ("Keep
    /// original"), the part stays.
    pub node: String,
    /// The game materials of the part: a hero piece of `node` (Mesh mapping's
    /// "The hero's own pieces", id `<materials joined by +>:<bone>`) that draws
    /// one of them and is switched on keeps the part beside the replacement.
    pub materials: Vec<String>,
}
/// The effects that sit on one part of one hero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartEffectGroup {
    pub id: String,
    /// The hero model (`.vmdl`).
    pub model: String,
    /// Its name on the page (English; `effectTexts.ts` holds its translation).
    pub name: String,
    pub effects: Vec<PartEffect>,
    /// How Mesh mapping keeps the part; absent: the part never counts as kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_by: Option<KeptBy>,
}

/// Every group.
pub fn all() -> &'static [PartEffectGroup] {
    static LIST: OnceLock<Vec<PartEffectGroup>> = OnceLock::new();
    LIST.get_or_init(|| serde_json::from_str(include_str!("../../../../resources/catalog/part_effects.json")).unwrap_or_default())
}

/// The groups of the hero model `model` (`.vmdl` or `.vmdl_c`, case-blind).
pub fn of(model: &str) -> Vec<&'static PartEffectGroup> {
    let key = casefold(model.trim_end_matches("_c").trim_end_matches("_C"));
    if key.is_empty() {
        return vec![];
    }
    all().iter().filter(|g| casefold(&g.model) == key).collect()
}

/// The rows hiding the effects of `group` that `shown` (the saved choice) does
/// not turn on: one per effect, its parts hidden and chosen as shared parts.
pub fn rows(group: &PartEffectGroup, shown: &deadlock_project::part_effects::PartEffects) -> Vec<EffectEditRow> {
    let hidden = PartSettings { hidden: true, ..Default::default() };
    group
        .effects
        .iter()
        .filter(|e| !shown.is_shown(&e.top))
        .map(|e| EffectEditRow {
            target: e.top.clone(),
            enabled: true,
            edit: TreeEdit { parts: e.parts.iter().map(|p| (p.clone(), hidden.clone())).collect(), shared: e.parts.clone(), ..Default::default() },
            main: None,
        })
        .collect()
}

/// Whether Mesh mapping of `project` keeps the hero's part `group` sits on:
/// its node kept whole ("Keep original"), or the node showing the user's meshes
/// with a hero piece of the part's materials switched on. Only what the project
/// saves counts (such a piece is off unless switched on), so the build and the
/// checks before installing answer alike. The page's copy is `effectEdits.ts
/// partGroupKept`.
pub fn kept(group: &PartEffectGroup, project: &Project) -> bool {
    let Some(by) = &group.kept_by else { return false };
    let node = casefold(&by.node);
    match project.meshes.iter().find(|(name, _)| casefold(name) == node).map(|(_, m)| m) {
        Some(MeshMapping::One(v)) if v == deadlock_model::KEEP => return true,
        Some(m) if m.targets().is_ok_and(|t| !t.is_empty()) => {}
        _ => return false,
    }
    let materials: Vec<String> = by.materials.iter().map(|m| casefold(m)).collect();
    project.mesh_pieces.iter().filter(|(name, _)| casefold(name) == node).flat_map(|(_, pieces)| pieces).any(|(id, on)| {
        let drawn = id.rsplit_once(':').map_or(id.as_str(), |(m, _)| m);
        *on && drawn.split('+').any(|m| materials.contains(&casefold(m)))
    })
}

/// The rows a build adds for `project`: none without a replacement model or for
/// a hero without groups; else every effect the saved choice does not turn on,
/// hidden. Without a saved choice: every effect hidden, or none when Mesh
/// mapping keeps the part (`kept`). With extras paused too: the effects belong
/// to the replacement model.
pub fn hide_rows(project: &Project) -> Vec<EffectEditRow> {
    if !project.customization.model_enabled() {
        return vec![];
    }
    let choice = project.customization.part_effects.as_ref();
    of(&project.original_model)
        .into_iter()
        .flat_map(|g| match choice {
            Some(shown) => rows(g, shown),
            None if kept(g, project) => vec![],
            None => rows(g, &Default::default()),
        })
        .collect()
}

/// Every effect row the app adds by itself to a build of `project`, before the
/// user's rows are merged in (`reload_doors::merge`): the hidden outline of a
/// reload prop, then the hidden effects on hero parts. The build and the
/// checks before installing both use this one list.
pub fn default_rows(project: &Project) -> Vec<EffectEditRow> {
    let mut rows = crate::reload_doors::hide_rows(project, crate::reload_doors::on(), crate::reload_doors::swap_on());
    rows.extend(hide_rows(project));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadlock_project::part_effects::PartEffects;

    const DANNY: &str = "models/heroes_wip/deadpack/deadpack.vmdl";

    fn project(shown: &[&str]) -> Project {
        let mut p = Project::default();
        p.original_model = DANNY.into();
        if !shown.is_empty() {
            p.customization.part_effects = Some(PartEffects { shown: shown.iter().map(|s| s.to_string()).collect() });
        }
        p
    }

    #[test]
    fn the_jetpack_group_lists_its_effects_with_their_drawn_parts() {
        assert_eq!(all().len(), 1);
        let groups = of("Models/Heroes_WIP/deadpack/deadpack.vmdl_c");
        assert_eq!(groups.len(), 1);
        let jetpack = groups[0];
        assert_eq!((jetpack.id.as_str(), jetpack.name.as_str()), ("jetpack", "Jetpack effects"));
        assert_eq!(jetpack.effects.len(), 6);
        assert_eq!(jetpack.effects.iter().map(|e| e.parts.len()).sum::<usize>(), 27);
        for effect in &jetpack.effects {
            assert!(casefold(&effect.top).ends_with(".vpcf_c") && !effect.label.is_empty());
            // Only the burst's top draws something itself (its sprites), so it is one of its own parts.
            let own_top = effect.parts.iter().any(|p| casefold(p) == casefold(&effect.top));
            assert_eq!(own_top, effect.top.ends_with("/airheart_air_dash.vpcf_c"), "{}", effect.top);
        }
        assert!(of("models/heroes_staging/haze/haze.vmdl").is_empty());
        assert!(of("").is_empty());
    }

    #[test]
    fn by_default_every_effect_is_hidden_and_each_one_turned_on_is_left_as_the_game_has_it() {
        let rows = hide_rows(&project(&[]));
        let jetpack = of(DANNY)[0];
        assert_eq!(rows.iter().map(|r| r.target.as_str()).collect::<Vec<_>>(), jetpack.effects.iter().map(|e| e.top.as_str()).collect::<Vec<_>>());
        for (row, effect) in rows.iter().zip(&jetpack.effects) {
            assert!(row.enabled && row.main.is_none());
            assert_eq!(row.edit.parts.len(), effect.parts.len());
            assert!(row.edit.parts.values().all(|s| *s == PartSettings { hidden: true, ..Default::default() }));
            assert_eq!(row.edit.shared, effect.parts, "shared parts are chosen, else the build leaves them out");
            assert_eq!(TreeEdit { parts: Default::default(), shared: vec![], ..row.edit.clone() }, TreeEdit::default(), "nothing but the hidden parts");
            row.edit.validate().unwrap();
        }
        // One turned on (any spelling): the others stay hidden.
        let thrust = &jetpack.effects[1].top;
        let rows = hide_rows(&project(&[&thrust.to_uppercase()]));
        assert_eq!(rows.len(), 5);
        assert!(!rows.iter().any(|r| r.target == *thrust));
        // All turned on: nothing.
        let all: Vec<&str> = jetpack.effects.iter().map(|e| e.top.as_str()).collect();
        assert!(hide_rows(&project(&all)).is_empty());
    }

    #[test]
    fn the_page_gets_the_group_with_the_effects_that_are_trees_of_the_hero() {
        let jetpack = of(DANNY)[0];
        let tops: std::collections::BTreeSet<String> = jetpack.effects.iter().skip(1).map(|e| casefold(&e.top)).collect();
        let groups = crate::effect_trees::part_groups(DANNY, &tops);
        assert_eq!(groups.len(), 1);
        assert_eq!((groups[0].id.as_str(), groups[0].name.as_str()), ("jetpack", "Jetpack effects"));
        assert_eq!(groups[0].effects.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(), jetpack.effects[1..].iter().map(|e| e.label.as_str()).collect::<Vec<_>>());
        // With the parts a build hides while the effect is off, so the page can say so on each part.
        let parts = serde_json::to_value(&groups[0]).unwrap();
        for (i, effect) in jetpack.effects[1..].iter().enumerate() {
            assert_eq!(parts["effects"][i]["parts"], serde_json::json!(effect.parts));
        }
        // With what keeps the part on Mesh mapping, so the page starts the switches as a build does.
        assert_eq!(parts["kept_by"], serde_json::json!({"node": "deadpack_model", "materials": ["deadpack_jetpack", "deadpack_jetpack_glass"]}));
        assert!(crate::effect_trees::part_groups(DANNY, &Default::default()).is_empty(), "no tree of the group, no group");
        assert!(crate::effect_trees::part_groups("models/heroes_staging/haze/haze.vmdl", &tops).is_empty());
    }

    #[test]
    fn no_rows_without_a_replacement_model_or_on_another_hero_and_paused_extras_keep_them() {
        let mut assets_only = project(&[]);
        assets_only.customization.enabled = Some(true);
        assets_only.customization.model_enabled = Some(false);
        assert!(hide_rows(&assets_only).is_empty());
        let mut haze = project(&[]);
        haze.original_model = "models/heroes_staging/haze/haze.vmdl".into();
        assert!(hide_rows(&haze).is_empty());
        let mut paused = project(&[]);
        paused.customization.enabled = Some(false);
        assert_eq!(hide_rows(&paused).len(), 6);
        // The one list of default rows holds them, after a reload prop's.
        assert_eq!(default_rows(&project(&[])), hide_rows(&project(&[])));
    }

    /// Danny's project with a replacement on his body node and the hero pieces `pieces` (id → switch).
    fn mapped(body: &str, pieces: &[(&str, bool)]) -> Project {
        let mut p = project(&[]);
        p.meshes.insert("deadpack_model".into(), MeshMapping::One(body.into()));
        p.meshes.insert("primary_weapon_only".into(), MeshMapping::One(deadlock_model::KEEP.into()));
        if !pieces.is_empty() {
            p.mesh_pieces.insert("deadpack_model".into(), pieces.iter().map(|(id, on)| (id.to_string(), *on)).collect());
        }
        p
    }

    #[test]
    fn the_jetpack_counts_as_kept_by_its_body_node_kept_whole_or_a_jetpack_piece_switched_on() {
        let jetpack = of(DANNY)[0];
        assert_eq!(jetpack.kept_by, Some(KeptBy { node: "deadpack_model".into(), materials: vec!["deadpack_jetpack".into(), "deadpack_jetpack_glass".into()] }));
        // The same cases as `EffectsPartGroups.test.tsx` ("partGroupKept").
        let cases: [(Project, bool); 9] = [
            (mapped("body", &[]), false),
            (mapped(deadlock_model::KEEP, &[]), true),
            (mapped(deadlock_model::DISABLE, &[("deadpack_jetpack:jetpack_nozzles_L", true)]), false),
            (mapped("body", &[("deadpack_jetpack:jetpack_nozzles_L", true)]), true),
            (mapped("body", &[("Deadpack_Jetpack+deadpack_lenses:jetpack_core", true)]), true),
            (mapped("body", &[("deadpack_jetpack:jetpack_nozzles_L", false)]), false),
            (mapped("body", &[("deapack_weapon_glass:weapon", true), ("deadpack_head:jaw_0", true)]), false),
            (mapped("body", &[("deadpack_head:jetpack_core", true)]), false),
            (project(&[]), false),
        ];
        for (i, (project, expected)) in cases.iter().enumerate() {
            assert_eq!(kept(jetpack, project), *expected, "case {i}");
        }
        // A group without the entry is never kept.
        let plain = PartEffectGroup { kept_by: None, ..jetpack.clone() };
        assert!(!kept(&plain, &mapped(deadlock_model::KEEP, &[])));
    }

    #[test]
    fn with_the_jetpack_kept_its_effects_start_shown_and_a_saved_choice_stays() {
        let jetpack = of(DANNY)[0];
        let tops: Vec<&str> = jetpack.effects.iter().map(|e| e.top.as_str()).collect();
        let on = mapped("body", &[("deadpack_jetpack:jetpack_nozzles_L", true)]);
        // Kept, nothing saved: every effect as the game has it.
        assert!(hide_rows(&on).is_empty());
        assert!(default_rows(&on).is_empty());
        assert!(hide_rows(&mapped(deadlock_model::KEEP, &[])).is_empty());
        // Kept, every effect turned off (an empty choice is saved as such): all six hidden.
        let mut none_on = on.clone();
        none_on.customization.part_effects = Some(PartEffects::default());
        assert_eq!(hide_rows(&none_on), hide_rows(&project(&[])));
        assert_eq!(serde_json::to_value(&none_on.customization).unwrap()["part_effects"], serde_json::json!({}), "saved, not dropped");
        let read: deadlock_project::customization::Customization = serde_json::from_value(serde_json::to_value(&none_on.customization).unwrap()).unwrap();
        assert_eq!(read.part_effects, Some(PartEffects::default()));
        // Kept, one turned off: the five others stay shown.
        let mut one_off = on.clone();
        one_off.customization.part_effects = Some(PartEffects { shown: tops.iter().skip(1).map(|t| t.to_string()).collect() });
        assert_eq!(hide_rows(&one_off).iter().map(|r| r.target.as_str()).collect::<Vec<_>>(), [tops[0]]);
        // A choice saved without the jetpack kept stays when it is kept later.
        let mut thrust_only = on.clone();
        thrust_only.customization.part_effects = Some(PartEffects { shown: vec![tops[1].to_string()] });
        assert_eq!(hide_rows(&thrust_only), hide_rows(&project(&[tops[1]])));
        // Not kept: as before.
        assert_eq!(hide_rows(&mapped("body", &[])), hide_rows(&project(&[])));
        assert_eq!(hide_rows(&mapped("body", &[])).len(), 6);
        // Assets only: still nothing.
        let mut assets_only = on.clone();
        assets_only.customization.enabled = Some(true);
        assets_only.customization.model_enabled = Some(false);
        assert!(hide_rows(&assets_only).is_empty());
    }
}
