//! Breast motion off or unset: a kept moving part that a breast rule takes on
//! the prepared model's saved inspection stays on the chest at Analyze. Before
//! the model is prepared again it stays still; after, when the prepared model
//! has no bones for it, it is left out instead of stopping Analyze; when every
//! kept part is such a part, Analyze stops with a message that names Breast
//! motion, the same before and after. With Breast motion on nothing changes.
use deadlock_cloth_authoring::{parts::{self, Kind}, secondary, surface};
use deadlock_core::CancellationToken;
use deadlock_dmx::Dmx;
use deadlock_project::{customization::SecondaryMotion, Project};
use deadlock_skeleton::extensions::SourceBinding;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path};

fn binding(d: &Dmx) -> SourceBinding {
    let mut sk = surface::binds(d).unwrap().skeleton;
    sk.flags = vec![64; sk.names.len()];
    let extra = sk.names.iter().filter(|n| n.starts_with("dmb_secondary_")).cloned().collect::<Vec<_>>();
    SourceBinding {
        source_sha256: format!("{:x}", Sha256::digest(d.bytes())),
        original_sha256: format!("{:x}", Sha256::digest(b"test authority")),
        skeleton: sk,
        extra_names: extra.clone(),
        required_extra_names: extra,
    }
}
fn model() -> Dmx {
    Dmx::parse(fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/secondary/independent.dmx")).unwrap()).unwrap()
}
const GARMENT: [&str; 3] = ["garment_root", "garment_mid", "garment_tip"];
/// The moving-part fixture's case with a breast pair under a joint of its own
/// (`FrontJoint`, which a breast rule takes), saved as the prepared model's
/// inspection; `roots` are the kept moving parts.
fn project(dir: &Path, roots: &[&str], breasts: Option<bool>) -> Project {
    let fixture: Value = serde_json::from_str(include_str!("../../deadlock-preparation/tests/fixtures/hanging-chains.json")).unwrap();
    let data = &fixture["still_breasts"];
    fs::write(dir.join("analysis.json"), json!({"analysis": {"bones": data["bones"], "weighted_bones": data["weighted"]}}).to_string()).unwrap();
    fs::write(dir.join("receipt.json"), json!({"analysis_path": "analysis.json"}).to_string()).unwrap();
    let mut p = Project::default();
    p.original_model = "models/heroes_staging/haze/haze.vmdl".into();
    p.preparation_report = dir.join("receipt.json").to_string_lossy().into_owned();
    p.customization.enabled = Some(true);
    p.customization.secondary_motion = Some(SecondaryMotion { enabled: Some(true), preset: Some("automatic".into()), ..Default::default() });
    let options = &mut p.preparation_options.values;
    options.insert("preserve_physics_bones".into(), true.into());
    options.insert("physics_roots".into(), json!(roots));
    options.insert("source_roles".into(), data["roles"].clone());
    if let Some(on) = breasts {
        options.insert("breast_motion".into(), on.into());
    }
    p
}
fn roots(setup: &secondary::Setup) -> Vec<&str> {
    setup.groups.iter().map(|g| g.source_root.as_str()).collect()
}

/// A project saved with a breast pair and other parts, prepared again while
/// Breast motion is off or unset: the prepared model has no bones for the pair,
/// and Analyze leaves it out instead of asking to prepare again.
#[test]
fn a_held_breast_part_without_bones_is_left_out_and_the_other_parts_move() {
    let dir = tempfile::tempdir().unwrap();
    let (d, c) = (model(), CancellationToken::new());
    let source = binding(&d);
    let all = [&GARMENT[..], &["FrontJoint"]].concat();
    for breasts in [None, Some(false)] {
        let p = project(dir.path(), &all, breasts);
        assert_eq!(deadlock_preparation::service::held_breast_roots(&p), Some(vec!["FrontJoint".to_string()]));
        let setup = secondary::setup(&p, &d, Some(&source), &c).unwrap().unwrap();
        assert_eq!(roots(&setup), GARMENT, "{breasts:?}");
        assert!(setup.still_roots.is_empty());
    }
    // Breast motion on: the pair is a part again and the model needs preparing again.
    let p = project(dir.path(), &all, Some(true));
    assert_eq!(deadlock_preparation::service::held_breast_roots(&p), Some(vec![]));
    let error = secondary::setup(&p, &d, Some(&source), &c).unwrap_err().to_string();
    assert!(error.contains("The prepared model has no moving-part bones for FrontJoint"), "{error}");
}

/// Every kept part is held on the chest: one message that names Breast motion
/// and both ways out, with the prepared model's bones or without them.
#[test]
fn only_held_breast_parts_stop_analyze_with_the_breast_motion_message() {
    let dir = tempfile::tempdir().unwrap();
    let (d, c) = (model(), CancellationToken::new());
    let source = binding(&d);
    let message = secondary::only_held_breasts();
    assert!(message.contains("Breast motion is off for this project") && message.contains("Turn on Breast motion") && message.contains("Preserve original physics"), "{message}");
    for breasts in [None, Some(false)] {
        let p = project(dir.path(), &["FrontJoint"], breasts);
        for bound in [None, Some(&source)] {
            assert_eq!(secondary::setup(&p, &d, bound, &c).unwrap_err().to_string(), message, "{breasts:?}");
        }
    }
    // Before the model is prepared again its bones are there: every part held still gives the same message.
    let p = project(dir.path(), &GARMENT, Some(false));
    let held: BTreeSet<String> = GARMENT.map(String::from).into();
    assert_eq!(secondary::setup_held(&p, &d, Some(&source), &[], &held, &c).unwrap_err().to_string(), message);
    // Parts the user set to stay still keep the plainer message.
    let mut p = project(dir.path(), &GARMENT, Some(false));
    p.customization.secondary_motion.as_mut().unwrap().part_kinds = Some(GARMENT.iter().map(|r| (r.to_string(), "rigid".to_string())).collect());
    let error = secondary::setup_held(&p, &d, Some(&source), &[], &BTreeSet::new(), &c).unwrap_err().to_string();
    assert!(error.contains("Every moving part is set to stay still"), "{error}");
    // No moving part kept at all: never the Breast motion message.
    let p = project(dir.path(), &[], Some(false));
    let error = secondary::setup_held(&p, &d, Some(&source), &[], &BTreeSet::new(), &c).map(|_| String::new()).unwrap_or_else(|e| e.to_string());
    assert_ne!(error, message);
}

/// Before the model is prepared again, a held part the prepared model has bones
/// for stays still; the others move.
#[test]
fn a_held_breast_part_with_bones_stays_still() {
    let dir = tempfile::tempdir().unwrap();
    let (d, c) = (model(), CancellationToken::new());
    let source = binding(&d);
    let held: BTreeSet<String> = ["garment_mid".to_string()].into();
    let p = project(dir.path(), &GARMENT, None);
    let setup = secondary::setup_held(&p, &d, Some(&source), &[], &held, &c).unwrap().unwrap();
    assert_eq!(setup.still_roots, ["garment_mid"]);
    assert_eq!(setup.simulated_groups().map(|g| g.source_root.as_str()).collect::<Vec<_>>(), ["garment_root", "garment_tip"]);
    let part = setup.parts.iter().find(|p| p.root == "garment_mid").unwrap();
    assert_eq!((part.kind, part.reason.as_str()), (Kind::Rigid, parts::BREAST_MOTION_OFF));
    // With Breast motion on nothing is held.
    let p = project(dir.path(), &GARMENT, Some(true));
    let setup = secondary::setup_held(&p, &d, Some(&source), &[], &held, &c).unwrap().unwrap();
    assert!(setup.still_roots.is_empty());
}

/// Without a readable inspection of the prepared model nothing is held by the
/// breast rules, but every kept part typed Breast (here by the preparation's
/// part type) stays still: the same Breast motion message, from the check of
/// the parts made.
#[test]
fn every_kept_part_typed_breast_stops_analyze_with_the_breast_motion_message() {
    let dir = tempfile::tempdir().unwrap();
    let (d, c) = (model(), CancellationToken::new());
    let source = binding(&d);
    for breasts in [None, Some(false)] {
        let mut p = project(dir.path(), &GARMENT, breasts);
        p.preparation_report = String::new();
        p.preparation_options.values.insert("physics_kinds".into(), json!({"garment_root": "breast", "garment_mid": "breast", "garment_tip": "breast"}));
        assert_eq!(deadlock_preparation::service::held_breast_roots(&p).unwrap_or_default(), Vec::<String>::new());
        assert_eq!(secondary::setup(&p, &d, Some(&source), &c).unwrap_err().to_string(), secondary::only_held_breasts(), "{breasts:?}");
    }
}

/// A kept part unticked on Physics & preview was set to stay still by the
/// user: when the parts still ticked are all held on the chest, Analyze gives
/// the plainer message (tick the part again, or turn Secondary motion off),
/// not the Breast motion one, whether the held part has bones or not.
#[test]
fn a_kept_part_unticked_on_physics_keeps_the_plain_message() {
    let dir = tempfile::tempdir().unwrap();
    let (d, c) = (model(), CancellationToken::new());
    let source = binding(&d);
    let chosen = |p: &mut Project, roots: &[&str]| p.customization.secondary_motion.as_mut().unwrap().roots = Some(roots.iter().map(|r| r.to_string()).collect());
    // The held pair without bones (prepared again), the garment unticked.
    let all = [&GARMENT[..], &["FrontJoint"]].concat();
    let mut p = project(dir.path(), &all, Some(false));
    chosen(&mut p, &["FrontJoint"]);
    for bound in [None, Some(&source)] {
        assert_eq!(secondary::setup(&p, &d, bound, &c).unwrap_err().to_string(), secondary::ALL_SET_STILL);
    }
    // A held part with bones, the others unticked.
    let mut p = project(dir.path(), &GARMENT, Some(false));
    chosen(&mut p, &["garment_mid"]);
    let held: BTreeSet<String> = ["garment_mid".to_string()].into();
    assert_eq!(secondary::setup_held(&p, &d, Some(&source), &[], &held, &c).unwrap_err().to_string(), secondary::ALL_SET_STILL);
    // A part typed Breast, the others unticked (no inspection).
    p.preparation_report = String::new();
    p.preparation_options.values.insert("physics_kinds".into(), json!({"garment_mid": "breast"}));
    assert_eq!(secondary::setup(&p, &d, Some(&source), &c).unwrap_err().to_string(), secondary::ALL_SET_STILL);
    // Ticked again, the garment moves.
    chosen(&mut p, &GARMENT);
    let setup = secondary::setup(&p, &d, Some(&source), &c).unwrap().unwrap();
    assert_eq!(setup.still_roots, ["garment_mid"]);
}
