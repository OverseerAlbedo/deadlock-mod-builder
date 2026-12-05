//! A prop a hero shows only at a reload (Doorman's little door): a render node
//! of the hero's model that a body-group event of the reload clips shows, and an
//! effect of those clips that draws around it (the door's glowing outline). The
//! suggested mapping switches such a node off with the hero's other parts, so
//! with a replacement model the game drew the outline around nothing.
//!
//! ONE stored choice decides everything (`Customization.reload_door`, absent =
//! left out; Extras → Objects writes it, and so does Mesh mapping's door line):
//! - left out (the default): with a replacement model
//!   every node of the prop is switched off and the build hides the effect's
//!   listed parts too (`PartSettings::hidden`, the writer of Extras → Effects), so
//!   neither door nor outline shows;
//! - the game's door: every node kept, with its pieces of other nodes, and the
//!   effect as the game has it;
//! - the user's own object (`RELOAD_DOOR_SWAP`): the nodes stay switched off
//!   in the project and the build draws the user's object on them instead
//!   (`deadlock-pipeline reload_door_build`); the outline is hidden, as it traces
//!   the game door's frame.
//!
//! Analyze writes the nodes from the choice (`apply`), so a mapping row never
//! contradicts it. The heroes and names come from
//! `resources/catalog/reload_doors.json`, read from the game's files.
use deadlock_core::text::casefold;
use deadlock_project::effect_edit::{EffectEditRow, PartSettings, TreeEdit};
use deadlock_project::reload_door::ReloadDoorShow;
use deadlock_project::{MeshMapping, Project};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Whether the app applies the default and offers the choice.
pub const RELOAD_DOORS: bool = true;
/// The switch in force: [`RELOAD_DOORS`].
pub fn on() -> bool {
    RELOAD_DOORS
}

/// Whether the user's own object may stand in the prop's place (Extras → Objects);
/// while off an own object counts as left out.
pub const RELOAD_DOOR_SWAP: bool = true;
/// The swap's switch in force: [`RELOAD_DOOR_SWAP`].
pub fn swap_on() -> bool {
    RELOAD_DOOR_SWAP
}

/// The choice in force for `project`: the stored one, and the own object only
/// while `swap` is on (else it counts as left out).
pub fn choice(project: &Project, swap: bool) -> ReloadDoorShow {
    let show = project.customization.reload_door.as_ref().map(|d| d.show).unwrap_or_default();
    if show == ReloadDoorShow::Own && !swap { ReloadDoorShow::LeftOut } else { show }
}

/// The mesh name the build gives the user's own object on the base node `base`
/// (and on its detail levels).
pub fn own_mesh(base: &str) -> String {
    format!("dmb_own_{base}")
}

/// One hero's reload prop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReloadDoor {
    /// The hero model (`.vmdl`).
    pub model: String,
    /// Base render nodes of the prop (their detail levels follow them).
    pub nodes: Vec<String>,
    /// Bones of the prop: a piece of another node whose skin is mostly on one
    /// of them belongs to the prop too.
    pub piece_bones: Vec<String>,
    /// Tops of the effects that draw around the prop (`.vpcf_c`).
    pub effects: Vec<String>,
    /// The parts of those effects hidden with the prop (`.vpcf_c`).
    pub parts: Vec<String>,
}

/// Every hero's reload prop.
pub fn all() -> &'static [ReloadDoor] {
    static LIST: OnceLock<Vec<ReloadDoor>> = OnceLock::new();
    LIST.get_or_init(|| serde_json::from_str(include_str!("../../../../resources/catalog/reload_doors.json")).unwrap_or_default())
}

/// The reload prop of the hero model `model` (`.vmdl` or `.vmdl_c`, case-blind).
pub fn of(model: &str) -> Option<&'static ReloadDoor> {
    let key = casefold(model.trim_end_matches("_c").trim_end_matches("_C"));
    if key.is_empty() {
        return None;
    }
    all().iter().find(|d| casefold(&d.model) == key)
}

/// Writes the choice `show` into the prop's render nodes (every level the offer
/// lists) and its pieces of other nodes: the game's door keeps them all; left
/// out and the own object switch them off (the build draws the own object).
/// Returns whether anything changed.
pub fn apply(meshes: &mut BTreeMap<String, MeshMapping>, pieces: &mut BTreeMap<String, BTreeMap<String, bool>>, offer: &Offer, show: ReloadDoorShow) -> bool {
    let game = show == ReloadDoorShow::GameDoor;
    let value = MeshMapping::One(if game { deadlock_model::KEEP } else { deadlock_model::DISABLE }.into());
    let mut changed = false;
    for node in &offer.nodes {
        if meshes.get(node) != Some(&value) {
            meshes.insert(node.clone(), value.clone());
            changed = true;
        }
    }
    for piece in &offer.pieces {
        let row = pieces.entry(piece.node.clone()).or_default();
        if game {
            changed |= row.insert(piece.id.clone(), true) != Some(true);
        } else {
            changed |= row.remove(&piece.id).is_some();
        }
        if row.is_empty() {
            pieces.remove(&piece.node);
        }
    }
    changed
}

/// The effect rows a build adds for `project`: none unless `on`, the project
/// builds a replacement model of a hero with a reload prop, and the game's door
/// is not chosen; then one row per effect hiding the listed parts.
pub fn hide_rows(project: &Project, on: bool, swap: bool) -> Vec<EffectEditRow> {
    if !on || !project.customization.model_enabled() {
        return vec![];
    }
    let Some(door) = of(&project.original_model) else { return vec![] };
    if choice(project, swap) == ReloadDoorShow::GameDoor {
        return vec![];
    }
    let hidden = PartSettings { hidden: true, ..Default::default() };
    door.effects
        .iter()
        .map(|top| EffectEditRow {
            target: top.clone(),
            enabled: true,
            edit: TreeEdit { parts: door.parts.iter().map(|p| (p.clone(), hidden.clone())).collect(), ..Default::default() },
            main: None,
        })
        .collect()
}

/// Puts `extra` into `rows`: a row of the same effect (case-blind) gets the
/// hidden parts it has no own settings for, with the shared-part choice
/// `extra` makes for them; the others are returned, to be built after the
/// user's rows.
pub fn merge(rows: &mut [EffectEditRow], extra: Vec<EffectEditRow>) -> Vec<EffectEditRow> {
    let mut left = vec![];
    for add in extra {
        let Some(row) = rows.iter_mut().find(|r| casefold(&r.target) == casefold(&add.target)) else {
            left.push(add);
            continue;
        };
        for (part, settings) in add.edit.parts {
            if !row.edit.parts.keys().any(|p| casefold(p) == casefold(&part)) {
                let chosen = add.edit.shared.iter().any(|s| casefold(s) == casefold(&part));
                if chosen && !row.edit.shared.iter().any(|s| casefold(s) == casefold(&part)) {
                    row.edit.shared.push(part.clone());
                }
                row.edit.parts.insert(part, settings);
            }
        }
    }
    left
}

/// What Mesh mapping offers for a hero's reload prop: the render nodes (every
/// detail level) the choice sets, and the hero's own pieces of other nodes that
/// belong to the prop (kept with the game's door).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Offer {
    pub nodes: Vec<String>,
    pub pieces: Vec<OfferPiece>,
    /// The user's own object may be chosen (`RELOAD_DOOR_SWAP`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub swap: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OfferPiece {
    pub node: String,
    pub id: String,
}
/// The offer for the hero model `model` as Analyze read it: none unless `on`
/// and the model has a listed prop with at least one of its nodes.
pub fn offer(model: &str, analysis: &deadlock_model::Analysis, on: bool, swap: bool) -> Option<Offer> {
    if !on {
        return None;
    }
    let door = of(model)?;
    let nodes: Vec<String> = analysis.meshes.iter().filter(|m| door.nodes.contains(&deadlock_model::lod_base(&m.name))).map(|m| m.name.clone()).collect();
    if nodes.is_empty() {
        return None;
    }
    // A piece's id ends with the bone most of its skin is on (`built_in`).
    let pieces = analysis
        .meshes
        .iter()
        .filter(|m| !m.lower_lod)
        .flat_map(|m| m.pieces.iter().map(move |p| (m, p)))
        .filter(|(_, p)| p.id.rsplit_once(':').is_some_and(|(_, bone)| door.piece_bones.iter().any(|b| b == bone)))
        .map(|(m, p)| OfferPiece { node: m.name.clone(), id: p.id.clone() })
        .collect();
    Some(Offer { nodes, pieces, swap })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = "models/heroes_wip/doorman_v2/doorman.vmdl";
    const TOP: &str = "particles/abilities/doorman/doorman_anim_reload.vpcf_c";
    const TRACE: &str = "particles/abilities/doorman/doorman_anim_reload_trace.vpcf_c";

    fn project(show: Option<ReloadDoorShow>) -> Project {
        let mut p = Project::default();
        p.original_model = MODEL.into();
        p.meshes.insert("doorman".into(), MeshMapping::One("body_mesh".into()));
        if let Some(show) = show {
            p.customization.reload_door = Some(deadlock_project::reload_door::ReloadDoor { show, ..Default::default() });
        }
        p
    }
    use ReloadDoorShow::{GameDoor, LeftOut, Own};

    #[test]
    fn the_switches_are_on_and_the_default_hides_the_outline() {
        assert!(RELOAD_DOORS && on());
        assert!(RELOAD_DOOR_SWAP && swap_on());
        assert!(!hide_rows(&project(None), on(), swap_on()).is_empty());
    }

    #[test]
    fn doorman_is_listed_by_either_model_spelling() {
        assert_eq!(all().len(), 1);
        let door = of("Models/Heroes_WIP/doorman_v2/doorman.vmdl_c").expect("Doorman");
        assert_eq!(door.nodes, ["reload_door", "parry_door"]);
        assert!(of("models/heroes_wip/haze/haze.vmdl").is_none());
        assert!(of("").is_none());
    }

    #[test]
    fn an_old_project_is_left_out_and_the_own_object_counts_only_with_its_switch() {
        assert_eq!(choice(&project(None), true), LeftOut, "saved before the choice existed");
        assert_eq!(choice(&project(Some(GameDoor)), false), GameDoor);
        assert_eq!(choice(&project(Some(Own)), true), Own);
        assert_eq!(choice(&project(Some(Own)), false), LeftOut, "the swap switched off");
    }

    #[test]
    fn left_out_and_the_own_object_hide_the_outline_and_sparks_of_every_effect() {
        for show in [None, Some(LeftOut), Some(Own)] {
            let rows = hide_rows(&project(show), true, true);
            assert_eq!(rows.iter().map(|r| r.target.as_str()).collect::<Vec<_>>(), of(MODEL).unwrap().effects.iter().map(String::as_str).collect::<Vec<_>>());
            for row in &rows {
                assert!(row.enabled && row.main.is_none());
                let hidden: Vec<&str> = row.edit.parts.iter().filter(|(_, s)| s.hidden && **s == PartSettings { hidden: true, ..Default::default() }).map(|(p, _)| p.as_str()).collect();
                assert_eq!(hidden.len(), 2);
                assert!(hidden.contains(&TRACE));
                assert_eq!(TreeEdit { parts: Default::default(), ..row.edit.clone() }, TreeEdit::default(), "nothing but the hidden parts");
                row.edit.validate().unwrap();
            }
        }
    }

    #[test]
    fn no_rows_with_the_games_door_without_a_replacement_model_or_on_another_hero() {
        assert!(hide_rows(&project(Some(GameDoor)), true, true).is_empty());
        let mut assets_only = project(None);
        assets_only.customization.enabled = Some(true);
        assets_only.customization.model_enabled = Some(false);
        assert!(hide_rows(&assets_only, true, true).is_empty());
        let mut haze = project(None);
        haze.original_model = "models/heroes_staging/haze/haze.vmdl".into();
        assert!(hide_rows(&haze, true, true).is_empty());
    }

    #[test]
    fn paused_extras_still_get_the_default() {
        let mut paused = project(None);
        paused.customization.enabled = Some(false);
        assert_eq!(hide_rows(&paused, true, false).len(), 2);
    }

    #[test]
    fn the_choice_writes_every_level_of_both_doors_and_the_hinge_piece() {
        let offer = Offer {
            nodes: vec!["reload_door".into(), "parry_door".into(), "reload_door_lod1".into()],
            pieces: vec![OfferPiece { node: "doorman".into(), id: "doorman_door:door_hinge".into() }],
            swap: true,
        };
        let (mut meshes, mut pieces) = (BTreeMap::new(), BTreeMap::new());
        meshes.insert("doorman".to_string(), MeshMapping::One("body_mesh".into()));
        pieces.insert("doorman".to_string(), BTreeMap::from([("doorman_gun:weapon_offset".to_string(), false)]));
        assert!(apply(&mut meshes, &mut pieces, &offer, GameDoor));
        assert!(offer.nodes.iter().all(|n| meshes[n] == MeshMapping::One("@keep".into())));
        assert_eq!(pieces["doorman"]["doorman_door:door_hinge"], true);
        assert!(!apply(&mut meshes, &mut pieces, &offer, GameDoor), "nothing to change twice");
        for show in [Own, LeftOut] {
            apply(&mut meshes, &mut pieces, &offer, show);
            assert!(offer.nodes.iter().all(|n| meshes[n] == MeshMapping::One("@disable".into())), "{show:?}: the build draws an own object, never the game's door too");
            assert_eq!(pieces["doorman"], BTreeMap::from([("doorman_gun:weapon_offset".to_string(), false)]), "other choices kept");
        }
        assert_eq!(meshes["doorman"], MeshMapping::One("body_mesh".into()));
        let mut alone = BTreeMap::from([("doorman".to_string(), BTreeMap::from([("doorman_door:door_hinge".to_string(), true)]))]);
        apply(&mut meshes, &mut alone, &offer, LeftOut);
        assert!(alone.is_empty(), "an emptied node row goes");
        assert_eq!(own_mesh("parry_door"), "dmb_own_parry_door");
    }

    #[test]
    fn a_users_row_of_the_same_effect_takes_the_hidden_parts_it_does_not_set() {
        let extra = hide_rows(&project(None), true, false);
        let mut own = TreeEdit { hue: 40., ..Default::default() };
        own.parts.insert(TRACE.to_uppercase(), PartSettings { size: Some(2.), ..Default::default() });
        let mut rows = vec![EffectEditRow { target: TOP.to_uppercase(), enabled: true, edit: own, main: None }];
        let left = merge(&mut rows, extra);
        assert_eq!(left.len(), 1, "the blue effect stays a row of its own");
        assert!(left[0].target.ends_with("_blue.vpcf_c"));
        let parts = &rows[0].edit.parts;
        assert_eq!(rows[0].edit.hue, 40.);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[&TRACE.to_uppercase()], PartSettings { size: Some(2.), ..Default::default() }, "the user's own part settings win");
        assert!(parts["particles/abilities/doorman/doorman_anim_reload_burst.vpcf_c"].hidden);
    }

    fn mesh(name: &str, pieces: &[&str]) -> deadlock_model::MeshInfo {
        deadlock_model::MeshInfo {
            name: name.into(),
            filename: None,
            lower_lod: deadlock_model::lod_base(name) != name,
            carried: false,
            gun_part: false,
            pieces: pieces
                .iter()
                .map(|id| deadlock_model::Piece { id: (*id).into(), label: (*id).into(), vertices: 40, faces: 30, materials: vec![], weapon: false, gun_replaced: false, held: false, on_body: false })
                .collect(),
            gun_pieces: vec![],
        }
    }
    fn analysis(meshes: Vec<deadlock_model::MeshInfo>) -> deadlock_model::Analysis {
        deadlock_model::Analysis { meshes, ag2: vec![], lod_groups: 0, attachments: 0, classes: vec![] }
    }

    #[test]
    fn mesh_mapping_offers_every_level_of_the_door_and_its_pieces_of_the_body() {
        let model = analysis(vec![
            mesh("doorman", &["doorman_door:door_hinge", "doorman_gun:weapon_offset", "doorman_body:key_a_0"]),
            mesh("reload_door", &[]),
            mesh("parry_door", &[]),
            mesh("doorman_lod1", &[]),
            mesh("reload_door_lod1", &[]),
            mesh("parry_door_lod3", &[]),
        ]);
        assert_eq!(offer(MODEL, &model, false, true), None, "nothing while the switch is off");
        let offered = offer("models/heroes_wip/doorman_v2/doorman.vmdl_c", &model, true, false).unwrap();
        assert_eq!(offered.nodes, ["reload_door", "parry_door", "reload_door_lod1", "parry_door_lod3"]);
        assert_eq!(offered.pieces, [OfferPiece { node: "doorman".into(), id: "doorman_door:door_hinge".into() }]);
        assert_eq!(offer(MODEL, &analysis(vec![mesh("doorman", &[])]), true, true), None, "a model without the door");
        assert_eq!(offer("models/heroes_staging/haze/haze.vmdl", &model, true, true), None);
    }
}
