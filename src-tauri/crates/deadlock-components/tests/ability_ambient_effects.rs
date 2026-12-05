//! The ambient effect of a hero's own abilities (`m_AmbientParticle`, an
//! effect the game plays on the hero all the time while the ability is held)
//! is one of the hero's effects on Extras → Effects, with its children.
use deadlock_components::effect_build::{HeroTrees, Outcome};
use deadlock_components::resources::{self, ResourceKind};
use deadlock_components::{effect_trees, CancellationToken};
use deadlock_core::safety;
use deadlock_project::effect_edit::{EffectEditRow, PartSettings, TreeEdit};
use deadlock_resource::{binary, Kind, Value};
use deadlock_vpk::{write_vpk, Vpk};
use serde_json::{json, Value as Json};
use std::collections::BTreeSet;
use std::path::Path;

fn value(v: &Json) -> Value {
    Value::new(match v {
        Json::String(s) => Kind::String(s.clone()),
        Json::Array(a) => Kind::Array(a.iter().map(value).collect()),
        Json::Object(o) => Kind::Object(o.iter().map(|(k, v)| (k.clone(), value(v))).collect()),
        _ => Kind::Null,
    })
}
fn resource(data: &[u8]) -> Vec<u8> {
    let mut raw = vec![];
    raw.extend(((28 + data.len()) as u32).to_le_bytes());
    raw.extend(12u16.to_le_bytes());
    raw.extend(3u16.to_le_bytes());
    raw.extend(8u32.to_le_bytes());
    raw.extend(1u32.to_le_bytes());
    raw.extend(b"DATA");
    raw.extend(8u32.to_le_bytes());
    raw.extend((data.len() as u32).to_le_bytes());
    raw.extend(data);
    raw
}
fn definition(v: &Json) -> Vec<u8> {
    resource(&binary::encode(&value(v), [0; 16]).unwrap())
}
fn archive(root: &Path, files: Vec<(&str, Vec<u8>)>) -> Vpk {
    let tree = root.join("source");
    let mut paths = vec![];
    for (p, b) in files {
        safety::atomic_write(&tree.join(p), &b).unwrap();
        paths.push(p.to_owned());
    }
    let pak = root.join("ambient_dir.vpk");
    write_vpk(&tree, &paths, &pak, None, 2, &mut || Ok(())).unwrap();
    Vpk::open(pak).unwrap()
}

const MODEL: &str = "models/heroes/future/body.vmdl";
const JET: &str = "particles/abilities/jets/jet_ambient.vpcf_c";
const GLOW: &str = "particles/abilities/jets/jet_ambient_glow.vpcf_c";

fn heroes() -> Json {
    json!({
        "hero_future": {"m_strModelName": MODEL, "m_mapBoundAbilities": {"ESlot_Signature_1": "ability_future_bomb", "ESlot_Signature_2": "ability_future_jet"}},
        "hero_other": {"m_strModelName": "models/heroes/other/body.vmdl", "m_mapBoundAbilities": {"ESlot_Signature_1": "ability_other_jet"}}
    })
}
fn abilities() -> Json {
    json!({
        // Bound: its ambient effect is the hero's; the other files it names are not taken by this rule.
        "ability_future_jet": {"m_AmbientParticle": "particles/abilities/jets/jet_ambient.vpcf", "m_LaunchParticle": "particles/abilities/jets/jet_launch.vpcf"},
        // Bound, but the ambient key only inside a part of the record.
        "ability_future_bomb": {"m_Modifier": {"m_AmbientParticle": "particles/abilities/jets/bomb_nested.vpcf"}},
        // Bound to no hero, and bound to another hero.
        "ability_future_spare": {"m_AmbientParticle": "particles/abilities/jets/spare_ambient.vpcf"},
        "ability_other_jet": {"m_AmbientParticle": "particles/abilities/jets/other_ambient.vpcf"}
    })
}

#[test]
fn the_ambient_effect_of_a_bound_ability_only_is_named() {
    let found = resources::ability_ambients(&value(&heroes()), &value(&abilities()), MODEL);
    assert_eq!(found, BTreeSet::from([JET.to_owned()]));
    // The model path as the game or a catalog spells it.
    assert_eq!(resources::ability_ambients(&value(&heroes()), &value(&abilities()), "Models/Heroes/Future/Body.vmdl_c"), BTreeSet::from([JET.to_owned()]));
    // Another hero, and a model no hero loads.
    assert_eq!(
        resources::ability_ambients(&value(&heroes()), &value(&abilities()), "models/heroes/other/body.vmdl"),
        BTreeSet::from(["particles/abilities/jets/other_ambient.vpcf_c".to_owned()])
    );
    assert!(resources::ability_ambients(&value(&heroes()), &value(&abilities()), "models/heroes/none/body.vmdl").is_empty());
}

fn particle(children: &[&str]) -> Vec<u8> {
    let kids: Vec<Json> = children.iter().map(|c| json!({"m_ChildRef": c})).collect();
    definition(&json!({"_class": "CParticleSystemDefinition", "m_Renderers": [], "m_Children": kids}))
}

#[test]
fn the_effects_catalog_lists_the_ambient_effect_of_the_heros_own_ability_with_its_children() {
    let temp = tempfile::tempdir().unwrap();
    let files = |with_definitions: bool| {
        let mut files = vec![
            ("models/heroes/future/body.vmdl_c", definition(&json!({"m_name": "body"}))),
            (JET, particle(&["particles/abilities/jets/jet_ambient_glow.vpcf"])),
            (GLOW, particle(&[])),
            ("particles/abilities/jets/jet_launch.vpcf_c", particle(&[])),
            ("particles/abilities/jets/bomb_nested.vpcf_c", particle(&[])),
            ("particles/abilities/jets/spare_ambient.vpcf_c", particle(&[])),
            ("particles/abilities/jets/other_ambient.vpcf_c", particle(&[])),
        ];
        if with_definitions {
            files.push(("scripts/heroes.vdata_c", definition(&heroes())));
            files.push(("scripts/abilities.vdata_c", definition(&abilities())));
        }
        files
    };
    let cancel = CancellationToken::new();
    let pak = archive(&temp.path().join("with"), files(true));
    let catalog = resources::catalog_paths(&pak, MODEL, ResourceKind::Effects, &cancel).unwrap();
    let listed: BTreeSet<&str> = catalog.keys().map(String::as_str).collect();
    // The ambient effect with its child, and the other files the hero's own bound abilities name
    // (see the next test); not the unbound ability's, not the other hero's.
    assert_eq!(listed, BTreeSet::from([JET, GLOW, "particles/abilities/jets/jet_launch.vpcf_c", "particles/abilities/jets/bomb_nested.vpcf_c"]), "{catalog:?}");
    // Outside the hero's own folders: listed as a linked file, as the hero's other linked effects.
    assert!(catalog.values().all(|a| a.shared && a.association == "resource_reference"));
    // Sounds are not looked for there.
    assert!(resources::catalog_paths(&pak, MODEL, ResourceKind::Audio, &cancel).unwrap().is_empty());
    // A game without readable definitions: as before, nothing from them.
    let bare = archive(&temp.path().join("bare"), files(false));
    assert!(resources::catalog_paths(&bare, MODEL, ResourceKind::Effects, &cancel).unwrap().is_empty());
}

/// Every particle file the hero's own bound ability records name (any key, nested parts too)
/// is listed when no other hero reaches it; a file another enabled hero reaches stays as it was.
#[test]
fn the_files_only_the_heros_own_abilities_name_are_listed_and_shared_ones_are_not() {
    let heroes = json!({
        "hero_future": {"m_strModelName": MODEL, "m_mapBoundAbilities": {"ESlot_Signature_1": "ability_future_jet"}},
        "hero_other": {"m_strModelName": "models/heroes/other/body.vmdl", "m_mapBoundAbilities": {"ESlot_Signature_1": "ability_other_jet"}},
        "hero_off": {"m_strModelName": "models/heroes/off/body.vmdl", "m_bDisabled": "1", "m_mapBoundAbilities": {"ESlot_Signature_1": "ability_off"}},
        // A switched-off definition loading the same model: its abilities are not the hero's.
        "hero_future_old": {"m_strModelName": MODEL, "m_bDisabled": "1", "m_mapBoundAbilities": {"ESlot_Signature_1": "ability_future_old"}}
    });
    let abilities = json!({
        "ability_future_jet": {
            "m_LaunchParticle": "particles/abilities/jets/jet_launch.vpcf",
            "m_Flying": {"m_strParticleStatusEffect": "particles/abilities/jets/jet_thrust.vpcf"},
            "m_Shared": "particles/generic/shared_dust.vpcf",
            "m_Off": "particles/abilities/jets/jet_off_too.vpcf",
            "m_Link": "modifier_future_spark"
        },
        // Linked from the bound ability, not bound itself: not taken.
        "modifier_future_spark": {"m_strParticleEffect": "particles/abilities/jets/linked_spark.vpcf"},
        // Another enabled hero reaches the shared dust through a link.
        "ability_other_jet": {"m_Link": "modifier_other_dust"},
        "modifier_other_dust": {"m_strParticleEffect": "particles/generic/shared_dust.vpcf"},
        // A hero the game switched off does not take a file away.
        "ability_off": {"m_strParticleEffect": "particles/abilities/jets/jet_off_too.vpcf"},
        "ability_future_old": {"m_strParticleEffect": "particles/abilities/jets/old_salvo.vpcf"}
    });
    let child = "particles/abilities/jets/jet_thrust_flame.vpcf_c";
    let temp = tempfile::tempdir().unwrap();
    let pak = archive(
        temp.path(),
        vec![
            ("models/heroes/future/body.vmdl_c", definition(&json!({"m_name": "body"}))),
            ("particles/abilities/jets/jet_launch.vpcf_c", particle(&[])),
            ("particles/abilities/jets/jet_thrust.vpcf_c", particle(&["particles/abilities/jets/jet_thrust_flame.vpcf"])),
            (child, particle(&[])),
            ("particles/generic/shared_dust.vpcf_c", particle(&[])),
            ("particles/abilities/jets/jet_off_too.vpcf_c", particle(&[])),
            ("particles/abilities/jets/linked_spark.vpcf_c", particle(&[])),
            ("particles/abilities/jets/old_salvo.vpcf_c", particle(&[])),
            ("scripts/heroes.vdata_c", definition(&heroes)),
            ("scripts/abilities.vdata_c", definition(&abilities)),
        ],
    );
    let cancel = CancellationToken::new();
    let catalog = resources::catalog_paths(&pak, MODEL, ResourceKind::Effects, &cancel).unwrap();
    let listed: BTreeSet<&str> = catalog.keys().map(String::as_str).collect();
    assert_eq!(
        listed,
        BTreeSet::from(["particles/abilities/jets/jet_launch.vpcf_c", "particles/abilities/jets/jet_thrust.vpcf_c", child, "particles/abilities/jets/jet_off_too.vpcf_c"]),
        "{catalog:?}"
    );
    assert!(catalog.values().all(|a| a.shared), "outside the hero's folders: linked files");
    // Sounds are not looked for there.
    assert!(resources::catalog_paths(&pak, MODEL, ResourceKind::Audio, &cancel).unwrap().is_empty());
}

const DANNY: &str = "models/heroes_wip/deadpack/deadpack.vmdl";
const JETPACK: &str = "particles/abilities/airheart/airheart_jetpack_ambient.vpcf_c";

/// Deadman Danny's jetpack flames from the installed game (`DMB_PAK`, read
/// only): the ambient effect of Chimera Mk1 is one of his effects, and hiding
/// its parts on the page (with the shared parts chosen) writes every part.
#[test]
#[ignore = "needs the game's pak01_dir.vpk in DMB_PAK"]
fn the_jetpack_flames_are_one_of_the_heros_effects_and_their_parts_can_be_hidden() {
    let Ok(pak) = std::env::var("DMB_PAK") else { return };
    let game = Vpk::open(&pak).unwrap();
    let cancel = CancellationToken::new();
    let catalog = resources::discover(&game, DANNY, ResourceKind::Effects, &cancel).unwrap();
    let row = catalog.iter().find(|r| r.target == JETPACK).expect("the jetpack flames are in the Effects catalog");
    assert!(row.supported, "{}", row.reason);
    let (trees, _) = effect_trees::tree_files(&game, &catalog, &cancel).unwrap();
    let tree = trees.iter().find(|t| t.top == JETPACK).expect("the jetpack flames are a tree of their own");
    let parts: BTreeSet<&str> = tree.parts.iter().map(String::as_str).collect();
    for part in [
        JETPACK,
        "particles/abilities/airheart/airheart_jetpack_ambient_thrust_constant_refract.vpcf_c",
        "particles/abilities/airheart/airheart_jetpack_ambient_thrust_constant.vpcf_c",
        "particles/heroes/airheart/airheart_port_ambient_glow.vpcf_c",
    ] {
        assert!(parts.contains(part), "{part} is not a part: {parts:?}");
    }
    let visible: Vec<&String> = tree.parts.iter().filter(|p| *p != JETPACK).collect();
    let hide = |shared: bool| {
        let mut edit = TreeEdit::default();
        for p in &visible {
            edit.parts.insert((*p).clone(), PartSettings { hidden: true, ..Default::default() });
        }
        if shared {
            edit.shared = visible.iter().map(|p| (*p).clone()).collect();
        }
        EffectEditRow { target: JETPACK.into(), enabled: true, edit, main: None }
    };
    let built = HeroTrees::from_catalog(&game, &catalog, &cancel).unwrap();
    // Outside his folders: left out until the shared parts are chosen, as his other linked effects.
    let (left, files) = built.files(&game, &hide(false), &BTreeSet::new(), &cancel).unwrap();
    assert!(files.is_empty() && left.parts.iter().filter(|p| p.path != JETPACK).all(|p| p.outcome == Outcome::SharedLeftOut), "{left:?}");
    let (done, files) = built.files(&game, &hide(true), &BTreeSet::new(), &cancel).unwrap();
    let written: BTreeSet<&str> = files.keys().map(String::as_str).collect();
    // Every part that draws something is written; a part without renderers of its own has nothing to hide.
    let drawn = |p: &str| {
        let raw = game.read(p).unwrap();
        let root = deadlock_components::icon_catalog::definition(&raw).unwrap();
        root.get("m_Renderers").and_then(|r| r.array().ok()).is_some_and(|r| !r.is_empty())
    };
    let wanted: BTreeSet<&str> = visible.iter().map(|p| p.as_str()).filter(|p| drawn(p)).collect();
    assert!(wanted.len() >= 4, "{wanted:?}");
    assert_eq!(written, wanted, "{done:?}");
    assert!(done.parts.iter().filter(|p| !wanted.contains(p.path.as_str())).all(|p| matches!(p.outcome, Outcome::Unchanged | Outcome::SharedLeftOut)), "{done:?}");
}
