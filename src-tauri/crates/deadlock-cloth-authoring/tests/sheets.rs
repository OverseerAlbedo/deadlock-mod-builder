//! Flat sheets at Analyze: the plan a preparation recorded makes its columns
//! one fabric of Sheet parts; without a plan nothing changes.
use deadlock_cloth_authoring::{parts::Kind, secondary::{self, Setup}, surface};
use deadlock_core::CancellationToken;
use deadlock_dmx::Dmx;
use deadlock_project::{customization::SecondaryMotion, Project};
use deadlock_skeleton::extensions::SourceBinding;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

fn binding(d: &Dmx) -> SourceBinding {
    let mut skeleton = surface::binds(d).unwrap().skeleton;
    skeleton.flags.fill(64);
    let extra = skeleton.names.iter().filter(|n| n.starts_with("dmb_secondary_")).cloned().collect::<Vec<_>>();
    SourceBinding { source_sha256: format!("{:x}", Sha256::digest(d.bytes())), original_sha256: "0".repeat(64),
        skeleton, extra_names: extra.clone(), required_extra_names: extra }
}
/// The four hanging panels of the long-skirt fixture, and the other parts.
fn fixture() -> (Dmx, Project) {
    let d = Dmx::parse(include_bytes!("fixtures/long_skirt/panels.dmx").to_vec()).unwrap();
    let oracle: serde_json::Value = serde_json::from_str(include_str!("fixtures/long_skirt/oracle.json")).unwrap();
    let mut p = Project::default();
    p.original_model = "models/heroes/independent_fixture/model.vmdl".into();
    p.customization.enabled = Some(true);
    p.customization.secondary_motion = Some(SecondaryMotion { enabled: Some(true), preset: Some("automatic".into()), ..Default::default() });
    p.preparation_options.values.insert("preserve_physics_bones".into(), true.into());
    p.preparation_options.values.insert("physics_roots".into(), oracle["roots"].clone());
    (d, p)
}
fn setup(d: &Dmx, p: &Project) -> Setup {
    secondary::setup(p, d, Some(&binding(d)), &CancellationToken::new()).unwrap().unwrap()
}
fn bone(c: usize, r: usize) -> String { if r == 0 { format!("spring{c}") } else { format!("spring{c}_{r}") } }
/// A preparation report whose sheet plan joins the four panels row by row,
/// with one diagonal joint.
fn report(dir: &std::path::Path) -> String {
    let mut bones = vec![];
    let (mut parents, mut hops, mut cross) = (BTreeMap::new(), BTreeMap::new(), vec![]);
    for c in 0..4 {
        for r in 0..5 {
            bones.push(bone(c, r));
            hops.insert(bone(c, r), r + 1);
            parents.insert(bone(c, r), if r == 0 { "pelvis".to_string() } else { bone(c, r - 1) });
            if c < 3 { cross.push([bone(c, r), bone(c + 1, r)]); }
        }
    }
    cross.push([bone(0, 1), bone(1, 2)]);
    let old: BTreeMap<String, Option<String>> = bones.iter().map(|b| (b.clone(), Some("pelvis".to_string()))).collect();
    let plan = json!({"policy": deadlock_preparation::sheets::POLICY, "sheets": [{"bones": bones, "parents": parents,
        "old_parents": old, "hops": hops, "cross_links": cross, "pin_links": (0..4).map(|c| [bone(c, 0), "pelvis".to_string()]).collect::<Vec<_>>()}]});
    let path = dir.join("preparation-report.json");
    std::fs::write(&path, serde_json::to_vec(&json!({"status": "ok", "sheets": plan})).unwrap()).unwrap();
    path.to_str().unwrap().to_owned()
}

#[test]
fn a_recorded_sheet_plan_makes_its_columns_one_fabric_of_sheet_parts() {
    let temp = tempfile::tempdir().unwrap();
    let (d, mut p) = fixture();
    let before = setup(&d, &p);
    p.preparation_report = report(temp.path());
    let after = setup(&d, &p);
    let plan = after.long_skirt.as_ref().expect("a sheet plan");
    assert_eq!(plan.policy, "flat-joint-sheets-fabric-v1");
    assert_eq!(plan.groups.iter().map(|g| g.root.as_str()).collect::<Vec<_>>(), ["spring0", "spring1", "spring2", "spring3"]);
    let kind = |s: &Setup, root: &str| s.parts.iter().find(|p| p.root == root).unwrap().kind;
    for c in 0..4 { assert_eq!(kind(&after, &bone(c, 0)), Kind::Sheet); }
    // Every other part keeps its type.
    for part in &before.parts {
        if !part.root.starts_with("spring") { assert_eq!(kind(&after, &part.root), part.kind, "{}", part.root); }
    }
    // Rows joined across all four columns, the diagonal joint left out.
    let links: Vec<[&str; 2]> = plan.links.iter().map(|l| [l.bones[0].as_str(), l.bones[1].as_str()]).collect();
    assert!(links.contains(&["dmb_secondary_spring0_2", "dmb_secondary_spring1_2"]), "{links:?}");
    assert!(links.contains(&["dmb_secondary_spring1_2", "dmb_secondary_spring2_2"]), "{links:?}");
    assert!(!links.iter().any(|l| l.contains(&"dmb_secondary_spring0_1") && l.contains(&"dmb_secondary_spring1_2")), "{links:?}");
    assert!(!plan.shear_cells.is_empty());
    // Every bone of the sheet turns with the fabric: none is left without a frame.
    let framed: std::collections::BTreeSet<&str> = plan.stability.frames.iter().map(|f| f.bone.as_str()).collect();
    let unframed: Vec<&String> = plan.stability.bones.iter().filter(|b| !framed.contains(b.as_str())).collect();
    assert!(unframed.is_empty(), "{unframed:?}");
    // The same plan in every run.
    assert_eq!(setup(&d, &p).proxy_sha256, after.proxy_sha256);
    assert_ne!(after.proxy_sha256, before.proxy_sha256);
}

/// A column given another type by hand keeps it; a Sheet chosen where no
/// sheet plan exists moves as cloth.
#[test]
fn hand_chosen_types_win_and_a_sheet_without_a_plan_moves_as_cloth() {
    let temp = tempfile::tempdir().unwrap();
    let (d, mut p) = fixture();
    let motion = p.customization.secondary_motion.as_mut().unwrap();
    motion.part_kinds = Some(BTreeMap::from([("spring3".to_string(), "hair".to_string()), ("cape_a".to_string(), "sheet".to_string())]));
    let plain = setup(&d, &p);
    assert_eq!(plain.parts.iter().find(|p| p.root == "cape_a").unwrap().kind, Kind::Cloth);
    p.preparation_report = report(temp.path());
    let after = setup(&d, &p);
    let kind = |root: &str| after.parts.iter().find(|p| p.root == root).unwrap().kind;
    assert_eq!(kind("spring3"), Kind::Hair);
    assert_eq!(kind("spring2"), Kind::Sheet);
    assert_eq!(kind("cape_a"), Kind::Cloth);
}

/// A report without a plan (every preparation while the detection is off)
/// changes nothing.
#[test]
fn without_a_sheet_plan_analyze_is_unchanged() {
    let temp = tempfile::tempdir().unwrap();
    let (d, mut p) = fixture();
    let before = setup(&d, &p);
    let path = temp.path().join("preparation-report.json");
    std::fs::write(&path, br#"{"status":"ok"}"#).unwrap();
    p.preparation_report = path.to_str().unwrap().into();
    let after = setup(&d, &p);
    assert_eq!(serde_json::to_vec(&after).unwrap(), serde_json::to_vec(&before).unwrap());
}

/// Fine-tune's Sheets settings reach the sheet columns; another type's do not.
#[test]
fn sheets_fine_tuning_changes_the_sheet_columns() {
    use deadlock_project::customization::MotionTuning;
    let temp = tempfile::tempdir().unwrap();
    let (d, mut p) = fixture();
    p.preparation_report = report(temp.path());
    let before = setup(&d, &p).proxy_sha256;
    let tuned = |p: &mut Project, kind: &str| {
        let tuning = MotionTuning { stiffness: Some(0.5), ..Default::default() };
        p.customization.secondary_motion.as_mut().unwrap().tuning = Some(BTreeMap::from([(kind.to_string(), tuning)]));
        setup(&d, p).proxy_sha256
    };
    assert_eq!(tuned(&mut p, "long_skirt"), before);
    assert_ne!(tuned(&mut p, "sheet"), before);
}
