use deadlock_cloth_authoring::{
    secondary::{self, Group},
    surface,
};
use deadlock_core::CancellationToken;
use deadlock_dmx::Dmx;
use deadlock_project::{customization::SecondaryMotion, Project};
use deadlock_skeleton::extensions::SourceBinding;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};
mod common;
fn raw(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/secondary")
            .join(name),
    )
    .unwrap()
}
fn binding(d: &Dmx) -> SourceBinding {
    let mut s = surface::binds(d).unwrap().skeleton;
    s.flags = vec![64; s.names.len()];
    let extra = s.names[1..].to_vec();
    SourceBinding {
        source_sha256: format!("{:x}", Sha256::digest(d.bytes())),
        original_sha256: "a".repeat(64),
        skeleton: s,
        extra_names: extra.clone(),
        required_extra_names: extra,
    }
}
fn stream(d: &Dmx, name: &str) -> Vec<f64> {
    let e = d
        .elements
        .iter()
        .find(|e| e.kind == "DmeVertexData" && e.get(name).is_some())
        .unwrap();
    let a = e.attributes.iter().find(|a| a.name == name).unwrap();
    d.raw_attribute(a)[4..]
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()) as f64)
        .collect()
}
#[test]
fn automatic_frames_match_independent_python_and_preserve_all_binds() {
    for name in ["chain", "independent"] {
        let d = Dmx::parse(raw(&format!("{name}.dmx"))).unwrap();
        let j: serde_json::Value = serde_json::from_slice(&raw(&format!("{name}.json"))).unwrap();
        let expected: Vec<Group> = serde_json::from_value(j["groups"].clone()).unwrap();
        let roots = expected
            .iter()
            .map(|g| g.source_root.clone())
            .collect::<Vec<_>>();
        let source = binding(&d);
        let groups = secondary::reviewed_groups(&d, &roots, &source).unwrap();
        assert_eq!(groups, expected);
        let (bytes, _, _) =
            secondary::generate(&d, &groups, &BTreeMap::new(), &CancellationToken::new()).unwrap();
        let actual = Dmx::parse(bytes).unwrap();
        let oracle = Dmx::parse(raw(&format!("{name}.proxy.dmx"))).unwrap();
        for key in [
            "position$0",
            "blendweights$0",
            "blendindices$0",
            "cloth_enable$0",
            "cloth_goal_strength$0",
            "cloth_drag$0",
            "cloth_antishrink$0",
        ] {
            let a = stream(&actual, key);
            let b = stream(&oracle, key);
            assert_eq!(a.len(), b.len(), "{key}");
            for (a, b) in a.iter().zip(&b) {
                assert!((a - b).abs() < 1e-6, "{name} {key}: {a} vs {b}");
            }
        }
        assert_eq!(
            surface::binds(&actual).unwrap().skeleton.positions,
            source.skeleton.positions
        );
        assert_eq!(d.bytes(), raw(&format!("{name}.dmx")));
    }
}
#[test]
fn selection_rejects_body_children_duplicates_unweighted_and_carries_a_collapsed_joint() {
    let d = Dmx::parse(raw("chain.dmx")).unwrap();
    let source = binding(&d);
    for roots in [
        vec![],
        vec!["pelvis".into()],
        vec!["garment_mid".into()],
        vec!["garment_root".into(), "garment_root".into()],
    ] {
        assert!(secondary::reviewed_groups(&d, &roots, &source).is_err());
    }
    let d = Dmx::parse(raw("unweighted.dmx")).unwrap();
    assert!(secondary::reviewed_groups(&d, &["garment_root".into()], &binding(&d)).is_err());
    // A collapsed joint inside the chain is no fault: the joint above it carries it.
    let d = Dmx::parse(raw("collapsed.dmx")).unwrap();
    let reviewed = secondary::reviewed_groups_leaving(&d, &["garment_root".into()], &binding(&d), &Default::default(), &BTreeMap::new()).unwrap();
    assert!(!reviewed.without_length.is_empty());
    for (part, bone) in &reviewed.without_length {
        assert_eq!(part, "garment_root");
        assert!(!reviewed.groups[0].bones.contains(bone), "{bone} is carried");
        assert_eq!(reviewed.left_out.get(bone), Some(part));
    }
    assert!(secondary::generate(&d, &reviewed.groups, &BTreeMap::new(), &CancellationToken::new()).is_ok());
}
/// The plain chain with one bone moved onto its parent (its own position, from
/// its parent, set to zero).
fn chain_with_a_bone_on_its_parent(bone: &str) -> Dmx {
    on_its_parent(raw("chain.dmx"), bone)
}
/// `bytes` with one bone moved onto its parent.
fn on_its_parent(mut bytes: Vec<u8>, bone: &str) -> Dmx {
    let sk = surface::binds(&Dmx::parse(bytes.clone()).unwrap()).unwrap().skeleton;
    let at = sk.names.iter().position(|n| n == bone).unwrap();
    let own: Vec<u8> = sk.positions[at].iter().flat_map(|v| (*v as f32).to_le_bytes()).collect();
    // Bones with the same own position are stored one after the other, in the skeleton's order.
    let found: Vec<usize> = bytes.windows(12).enumerate().filter(|(_, w)| *w == own.as_slice()).map(|(i, _)| i).collect();
    let same: Vec<usize> = (0..sk.names.len()).filter(|&i| sk.positions[i] == sk.positions[at]).collect();
    assert_eq!(found.len(), same.len(), "each bone's position is stored once");
    let rank = same.iter().position(|&i| i == at).unwrap();
    bytes[found[rank]..found[rank] + 12].fill(0);
    let d = Dmx::parse(bytes).unwrap();
    let moved = surface::binds(&d).unwrap().skeleton.positions;
    for (i, position) in moved.iter().enumerate() {
        assert_eq!(*position, if i == at { [0.; 3] } else { sk.positions[i] }, "only {bone} moved");
    }
    d
}
/// A bone without length at the end of a chain (a rig's weight bone, for
/// one) is no joint of its own: its parent carries it, with the mesh skinned
/// to it. In the middle of a chain it is carried too, as a bone left out of the
/// part is, and named for a note; `generate` still refuses such a joint when it
/// is handed one, naming the part and both bones.
#[test]
fn a_bone_without_length_is_carried_at_the_end_of_a_chain_and_inside_it() {
    let c = CancellationToken::new();
    let roots = vec!["garment_root".to_string()];
    let d = chain_with_a_bone_on_its_parent("dmb_secondary_garment_tip");
    let groups = secondary::reviewed_groups(&d, &roots, &binding(&d)).unwrap();
    assert_eq!(groups[0].bones, ["dmb_secondary_garment_root", "dmb_secondary_garment_mid"]);
    assert_eq!(groups[0].weighted_bones, groups[0].bones);
    let (bytes, _, _) = secondary::generate(&d, &groups, &BTreeMap::new(), &c).unwrap();
    // The carried bone stays in the skeleton where it was.
    assert_eq!(surface::binds(&Dmx::parse(bytes).unwrap()).unwrap().skeleton.positions, surface::binds(&d).unwrap().skeleton.positions);
    // Its parent is a joint as in the plain chain: only the end of the chain is gone.
    let plain = Dmx::parse(raw("chain.dmx")).unwrap();
    let whole = secondary::reviewed_groups(&plain, &roots, &binding(&plain)).unwrap();
    assert_eq!(whole[0].bones[..2], groups[0].bones[..]);

    // At the end of the chain it is no joint left out: nothing to note.
    let end = secondary::reviewed_groups_leaving(&d, &roots, &binding(&d), &Default::default(), &BTreeMap::new()).unwrap();
    assert!(end.without_length.is_empty() && end.left_out.is_empty());

    // Inside the chain: carried by the joint above it, the joint below it hangs from that joint.
    let d = chain_with_a_bone_on_its_parent("dmb_secondary_garment_mid");
    let reviewed = secondary::reviewed_groups_leaving(&d, &roots, &binding(&d), &Default::default(), &BTreeMap::new()).unwrap();
    assert_eq!(reviewed.groups[0].bones, ["dmb_secondary_garment_root", "dmb_secondary_garment_tip"]);
    assert_eq!(reviewed.groups[0].weighted_bones, reviewed.groups[0].bones, "the carried bone's mesh is its carrier's");
    assert_eq!(reviewed.without_length, [("garment_root".to_string(), "dmb_secondary_garment_mid".to_string())]);
    assert_eq!(reviewed.left_out, BTreeMap::from([("dmb_secondary_garment_mid".to_string(), "garment_root".to_string())]));
    assert!(reviewed.not_in_part.is_empty());
    let (bytes, _, _) = secondary::generate(&d, &reviewed.groups, &BTreeMap::new(), &c).unwrap();
    assert_eq!(surface::binds(&Dmx::parse(bytes).unwrap()).unwrap().skeleton.positions, surface::binds(&d).unwrap().skeleton.positions);
    // The same groups as the bone left out of the part.
    let mid = BTreeMap::from([("garment_root".to_string(), vec!["garment_mid".to_string()])]);
    let unticked = secondary::reviewed_groups_leaving(&d, &roots, &binding(&d), &Default::default(), &mid).unwrap();
    assert_eq!((&unticked.groups, &unticked.left_out), (&reviewed.groups, &reviewed.left_out));
    assert!(unticked.without_length.is_empty() && unticked.not_in_part.is_empty(), "a bone left out is not noted again");

    // `generate` handed the joint without length (the plain chain's groups, every bone a joint) still refuses it.
    let groups = whole.clone();
    let error = secondary::generate(&d, &groups, &BTreeMap::new(), &c).unwrap_err().to_string();
    let message = secondary::joint_without_length("garment_root", "dmb_secondary_garment_mid", "dmb_secondary_garment_root");
    assert_eq!(message, "The moving part garment_root has a joint without length: the bone garment_mid sits exactly on its parent garment_root and has other bones below it.");
    assert!(error.contains(&message), "{error}");

    // Several joints without length are named in one refusal (the groups of the
    // plain chain, where every bone is a joint, on a chain with two bones moved).
    let twice = on_its_parent(d.bytes().to_vec(), "dmb_secondary_garment_tip");
    let error = secondary::generate(&twice, &whole, &BTreeMap::new(), &c).unwrap_err().to_string();
    let both = "2 bones are joints without length: each sits exactly on its parent and has other bones below it. They are garment_mid on garment_root (moving part garment_root), garment_tip on garment_mid (moving part garment_root).";
    assert!(error.contains(both), "{error}");
    let many: Vec<(String, String, String)> = (0..10).map(|i| ("skirt".to_string(), format!("dmb_secondary_b{i}"), format!("dmb_secondary_a{i}"))).collect();
    let message = secondary::joints_without_length(&many);
    // The first line (the error's title) names eight; the line after it names every one.
    let (title, all) = message.split_once('\n').unwrap();
    assert!(title.starts_with("10 bones are joints without length:") && title.ends_with("b7 on a7 (moving part skirt) and 2 more (Technical details lists them all)."), "{title}");
    assert!(all.starts_with("All 10: b0 on a0 (moving part skirt), ") && all.ends_with(", b9 on a9 (moving part skirt)"), "{all}");
    let parts: Vec<String> = (0..9).map(|i| format!("strand_{i}")).collect();
    let missing = secondary::no_bones_for(&parts);
    assert!(missing.starts_with("The prepared model has no moving-part bones for 9 chosen moving parts (strand_0, strand_1, strand_2, strand_3, strand_4, strand_5, strand_6, strand_7 and 1 more (Technical details lists them all)). If you changed"), "{missing}");
    assert!(missing.ends_with("\nAll 9: strand_0, strand_1, strand_2, strand_3, strand_4, strand_5, strand_6, strand_7, strand_8"), "{missing}");
    // A list the first line holds has no second line.
    assert!(!secondary::no_mesh_on(&parts[..8]).contains('\n'));
}

#[test]
fn too_many_cloth_points_says_how_many_and_how_many_bones_must_go() {
    assert_eq!(secondary::MAX_CLOTH_POINTS, 3840);
    let message = secondary::too_many_points(4502);
    // The title on its own first line (the error's title), then the sentence with the numbers.
    assert_eq!(message, "Too many moving bones for the cloth\nYour moving parts need 4,502 cloth points; the cloth of a hero takes at most 3,840. Every moving bone takes 3 points, so about 221 bones have to stop moving.");
    assert_eq!(message.lines().next(), Some(secondary::TOO_MANY_POINTS));
    assert!(secondary::too_many_points(1_203_841).contains("need 1,203,841 cloth points") && secondary::too_many_points(1_203_841).contains("about 400,001 bones have"));
    assert!(secondary::too_many_points(3841).ends_with("so about 1 bone has to stop moving."));
    assert_eq!(message.lines().count(), 2);
}
/// Every chosen part is looked at before a selection is refused, so one message
/// names all the parts with the same fault; a refusal holds one kind of fault.
#[test]
fn a_refused_selection_names_every_part_with_the_same_fault() {
    let d = Dmx::parse(raw("chain.dmx")).unwrap();
    let source = binding(&d);
    let refused = |d: &Dmx, source: &SourceBinding, roots: &[&str]| {
        let roots: Vec<String> = roots.iter().map(|r| r.to_string()).collect();
        secondary::reviewed_groups(d, &roots, source).unwrap_err().to_string()
    };
    assert_eq!(secondary::NO_PARTS_CHOSEN, "Automatic secondary motion has nothing to move: no group is ticked under Detected groups on the Moving parts tab of Prepare model.");
    assert!(refused(&d, &source, &[]).contains(secondary::NO_PARTS_CHOSEN));
    let twice = refused(&d, &source, &["garment_root", "garment_root"]);
    assert!(twice.contains("The moving part garment_root is in this project's list of moving parts twice. On the Moving parts tab of Prepare model, untick it and tick it again, then click Prepare model again."), "{twice}");
    // No bones in the prepared model: one part by its name, several counted and listed.
    let one = refused(&d, &source, &["sleeve_L"]);
    assert!(one.contains("The prepared model has no moving-part bones for sleeve_L. If you changed the moving parts or breast motion since the model was prepared, open Prepare model and click Prepare model again; otherwise turn on Keep existing physics bones (rig only) on its Moving parts tab first."), "{one}");
    let two = refused(&d, &source, &["sleeve_L", "garment_root", "sleeve_R"]);
    assert!(two.contains("The prepared model has no moving-part bones for 2 chosen moving parts (sleeve_L, sleeve_R). If you changed"), "{two}");
    // Parts that hang from another added bone instead of the body.
    let off = refused(&d, &source, &["garment_mid", "garment_tip"]);
    assert!(off.contains("2 moving parts do not hang from one of the hero's bones: garment_mid (hangs from garment_root), garment_tip (hangs from garment_mid). A moving part must start at the body. Open Prepare model and click Prepare model again; if this message comes back, untick them on its Moving parts tab and prepare the model once more."), "{off}");
    let single = refused(&d, &source, &["garment_root", "garment_tip"]);
    assert!(single.contains("A moving part does not hang from one of the hero's bones: garment_tip (hangs from garment_mid)."), "{single}");
    // One kind of fault for each refusal: missing bones before the rest.
    let first = refused(&d, &source, &["garment_mid", "sleeve_L"]);
    assert!(first.contains("no moving-part bones for sleeve_L.") && !first.contains("garment_mid"), "{first}");
    // A part that reaches a bone which is not an added one.
    let mut hero_tip = binding(&d);
    hero_tip.extra_names.retain(|n| n != "dmb_secondary_garment_tip");
    let reaches = refused(&d, &hero_tip, &["garment_root"]);
    assert!(reaches.contains("A moving part reaches one of the hero's own bones: garment_root (reaches dmb_secondary_garment_tip). The hero's bones cannot be part of a moving part. Open Prepare model and click Prepare model again; if this message comes back, untick it on its Moving parts tab and prepare the model once more."), "{reaches}");
    // A part no mesh is skinned to.
    let bare = Dmx::parse(raw("unweighted.dmx")).unwrap();
    let meshless = refused(&bare, &binding(&bare), &["garment_root"]);
    assert!(meshless.contains("No mesh is skinned to the moving part garment_root, so automatic motion has nothing to move there. Untick it on the Moving parts tab of Prepare model, then click Prepare model again."), "{meshless}");
    assert_eq!(secondary::no_mesh_on(&["skirt".into(), "tail".into()]), "No mesh is skinned to 2 moving parts (skirt, tail), so automatic motion has nothing to move there. Untick them on the Moving parts tab of Prepare model, then click Prepare model again.");
}
/// A group may hang from an added bone only when it is a twin of the model's
/// own arms (the stored plan's twins), never from any other added bone.
#[test]
fn a_group_hangs_from_an_added_bone_only_when_it_is_an_own_arm_twin() {
    let d = Dmx::parse(raw("chain.dmx")).unwrap();
    let mut source = binding(&d);
    let roots = vec!["garment_root".to_string()];
    let sk = &source.skeleton;
    let at = sk.names.iter().position(|n| n == "dmb_secondary_garment_root").unwrap();
    let anchor = sk.names[sk.parents[at] as usize].clone();
    // The anchor as an added bone (as a twin is in a prepared model).
    source.extra_names = sk.names.clone();
    source.required_extra_names = sk.names.clone();
    let none = std::collections::BTreeSet::new();
    assert!(secondary::reviewed_groups_with(&d, &roots, &source, &none).is_err());
    let other = std::collections::BTreeSet::from(["another_bone".to_string()]);
    assert!(secondary::reviewed_groups_with(&d, &roots, &source, &other).is_err());
    let twins = std::collections::BTreeSet::from([anchor.clone()]);
    let groups = secondary::reviewed_groups_with(&d, &roots, &source, &twins).unwrap();
    assert_eq!(groups[0].anchor, anchor);
    // Without twins the selection is exactly as before.
    let plain = binding(&d);
    assert_eq!(secondary::reviewed_groups_with(&d, &roots, &plain, &none).unwrap(), secondary::reviewed_groups(&d, &roots, &plain).unwrap());
}
#[test]
fn setup_requires_reviewed_metadata_and_the_reference_presets_reject_other_models() {
    let d = Dmx::parse(raw("chain.dmx")).unwrap();
    let source = binding(&d);
    let c = CancellationToken::new();
    let mut p = Project::default();
    p.original_model = "models/heroes_staging/haze/haze.vmdl".into();
    p.customization.enabled = Some(true);
    p.customization.secondary_motion = Some(SecondaryMotion {
        enabled: Some(true),
        preset: Some("automatic".into()),
        ..Default::default()
    });
    assert!(secondary::setup(&p, &d, Some(&source), &c).is_err());
    p.preparation_options
        .values
        .insert("preserve_physics_bones".into(), true.into());
    p.preparation_options
        .values
        .insert("physics_roots".into(), serde_json::json!(["garment_root"]));
    assert!(secondary::setup(&p, &d, Some(&source), &c)
        .unwrap()
        .is_some());
    p.customization.secondary_motion.as_mut().unwrap().preset = Some("tangtang_r2".into());
    assert!(secondary::setup(&p, &d, Some(&source), &c).is_err());
    p.customization.secondary_motion.as_mut().unwrap().preset = Some("tangtang_reference".into());
    assert!(secondary::setup(&p, &d, Some(&source), &c).is_err());
    p.customization.enabled = Some(false);
    assert!(secondary::setup(&p, &d, None, &c).unwrap().is_none());
}
/// Parts unticked on Prepare model after the Physics page saved its own list
/// (here two more saved than kept, with a profile and a part type of their own)
/// are left out with a note, never an Analyze error; every kept part stays.
#[test]
fn parts_unticked_after_the_physics_page_saved_its_list_are_left_out() {
    let d = Dmx::parse(raw("independent.dmx")).unwrap();
    let source = binding(&d);
    let c = CancellationToken::new();
    let kept = ["garment_root", "garment_mid", "garment_tip"].map(String::from).to_vec();
    let mut p = Project::default();
    p.original_model = "models/heroes_staging/haze/haze.vmdl".into();
    p.customization.enabled = Some(true);
    p.preparation_options.values.insert("preserve_physics_bones".into(), true.into());
    p.preparation_options.values.insert("physics_roots".into(), serde_json::json!(kept));
    p.customization.secondary_motion = Some(SecondaryMotion {
        enabled: Some(true),
        preset: Some("automatic".into()),
        roots: Some(["garment_tip", "chest_L", "garment_root", "chest_R"].map(String::from).to_vec()),
        profiles: Some(BTreeMap::from([("chest_L".into(), "soft".into()), ("garment_root".into(), "stiff".into())])),
        part_kinds: Some(BTreeMap::from([("chest_R".into(), "breast".into())])),
        ..Default::default()
    });
    assert_eq!(secondary::left_out_roots(&p), ["chest_L", "chest_R"]);
    let setup = secondary::setup(&p, &d, Some(&source), &c).unwrap().unwrap();
    // The Physics page's own choice of the kept parts stays, in its order.
    assert_eq!(setup.groups.iter().map(|g| g.source_root.as_str()).collect::<Vec<_>>(), ["garment_tip", "garment_root"]);
    assert_eq!(setup.profiles.get("garment_root").map(String::as_str), Some("stiff"));
    let note = secondary::left_out_note(&secondary::left_out_roots(&p));
    assert!(note.contains("chest_L, chest_R") && note.contains("Prepare model"), "{note}");
    // When none of the saved roots is kept any more, every kept part moves.
    p.customization.secondary_motion.as_mut().unwrap().roots = Some(vec!["chest_L".into()]);
    let setup = secondary::setup(&p, &d, Some(&source), &c).unwrap().unwrap();
    assert_eq!(setup.groups.len(), kept.len());
    // A profile for a kept part the Physics page left unselected is still refused.
    p.customization.secondary_motion.as_mut().unwrap().roots = Some(vec!["garment_tip".into()]);
    assert!(secondary::setup(&p, &d, Some(&source), &c).unwrap_err().to_string().contains("A saved motion profile refers to an unselected group"));
    // Nothing is left out while every saved root is kept.
    let cfg = p.customization.secondary_motion.as_mut().unwrap();
    cfg.roots = Some(kept.clone());
    cfg.profiles = None;
    cfg.part_kinds = None;
    assert!(secondary::left_out_roots(&p).is_empty());
}
/// Analyze's group limit says what Prepare model's review says, with the same
/// numbers and families.
#[test]
fn analyze_refuses_more_groups_than_the_limit_in_the_review_s_words() {
    use deadlock_preparation::secondary_bones::{kept_groups_problem, PhysicsGroup, MAX_KEPT_GROUPS};
    let pairs: Vec<(String, &str)> = (0..MAX_KEPT_GROUPS - 9).map(|i| (format!("ribbon_L_{i:03}"), "arm_lower_L"))
        .chain((0..10).map(|i| (format!("hair_{i}"), "head"))).collect();
    let analyzed: Vec<Group> = pairs.iter().map(|(root, anchor)| Group { source_root: root.clone(), root: format!("dmb_secondary_{root}"), anchor: (*anchor).into(), bones: vec![], weighted_bones: vec![] }).collect();
    let reviewed: Vec<PhysicsGroup> = pairs.iter().map(|(root, anchor)| PhysicsGroup { root: root.clone(), source_anchor: "source_bone".into(), target_anchor: (*anchor).into(), source_bones: vec![root.clone()], weighted_bones: vec![root.clone()] }).collect();
    let message = secondary::too_many_groups(&analyzed).unwrap();
    assert_eq!(Some(message.clone()), kept_groups_problem(&reviewed));
    assert!(message.contains(&format!("and {} are kept", MAX_KEPT_GROUPS + 1)) && message.contains(&format!("ribbon_L on arm_lower_L ({})", MAX_KEPT_GROUPS - 9)), "{message}");
    assert!(secondary::too_many_groups(&analyzed[1..]).is_none());
}
/// The group limits take 200 kept moving parts, more than the 128 Analyze once
/// took: the project's choices are valid, every kept group is a moving root and
/// the group count is not refused, with or without a Physics page selection. It
/// checks the counts only: no model with that many groups is set up here.
#[test]
fn the_group_limits_take_two_hundred_kept_groups() {
    let kept: Vec<String> = (0..200).map(|i| format!("ribbon_{i:03}")).collect();
    let mut p = Project::default();
    p.customization.enabled = Some(true);
    p.preparation_options.values.insert("preserve_physics_bones".into(), true.into());
    p.preparation_options.values.insert("physics_roots".into(), serde_json::json!(kept));
    p.customization.secondary_motion = Some(SecondaryMotion { enabled: Some(true), preset: Some("automatic".into()), roots: Some(kept.clone()), ..Default::default() });
    assert!(p.customization.validate().is_ok());
    let groups: Vec<Group> = secondary::moving_roots(&p).iter().map(|r| Group { source_root: r.clone(), root: format!("dmb_secondary_{r}"), anchor: "head".into(), bones: vec![], weighted_bones: vec![] }).collect();
    assert_eq!(groups.len(), 200);
    assert!(secondary::too_many_groups(&groups).is_none());
    p.customization.secondary_motion.as_mut().unwrap().roots = None;
    assert_eq!(secondary::moving_roots(&p).len(), 200);
}
/// Analyze moves the Physics page's selection of the kept groups, so more groups
/// kept than the limit pass when the selection is within it; without a selection
/// every kept group counts, refused in the review's words.
#[test]
fn analyze_counts_the_physics_page_selection_against_the_group_limit() {
    use deadlock_preparation::secondary_bones::{kept_groups_problem, PhysicsGroup, MAX_KEPT_GROUPS};
    let kept: Vec<String> = (0..MAX_KEPT_GROUPS + 2).map(|i| format!("ribbon_{i:03}")).collect();
    let mut p = Project::default();
    p.customization.enabled = Some(true);
    p.preparation_options.values.insert("preserve_physics_bones".into(), true.into());
    p.preparation_options.values.insert("physics_roots".into(), serde_json::json!(kept));
    let as_groups = |roots: &[String]| roots.iter().map(|r| Group { source_root: r.clone(), root: format!("dmb_secondary_{r}"), anchor: "head".into(), bones: vec![], weighted_bones: vec![] }).collect::<Vec<_>>();
    let mut chosen = kept[..MAX_KEPT_GROUPS].to_vec();
    chosen.push("chest_L".into());
    p.customization.secondary_motion = Some(SecondaryMotion { enabled: Some(true), preset: Some("automatic".into()), roots: Some(chosen), ..Default::default() });
    assert_eq!(secondary::moving_roots(&p), kept[..MAX_KEPT_GROUPS]);
    assert!(secondary::too_many_groups(&as_groups(&secondary::moving_roots(&p))).is_none());
    p.customization.secondary_motion.as_mut().unwrap().roots = None;
    assert_eq!(secondary::moving_roots(&p), kept);
    let reviewed: Vec<PhysicsGroup> = kept.iter().map(|r| PhysicsGroup { root: r.clone(), source_anchor: "head".into(), target_anchor: "head".into(), source_bones: vec![r.clone()], weighted_bones: vec![r.clone()] }).collect();
    assert_eq!(secondary::too_many_groups(&as_groups(&secondary::moving_roots(&p))), kept_groups_problem(&reviewed));
    assert!(kept_groups_problem(&reviewed).is_some());
}
#[test]
fn stronger_and_softer_groups_change_only_motion_streams() {
    let d = Dmx::parse(raw("independent.dmx")).unwrap();
    let roots = vec![
        "garment_root".into(),
        "garment_mid".into(),
        "garment_tip".into(),
    ];
    let groups = secondary::reviewed_groups(&d, &roots, &binding(&d)).unwrap();
    let c = CancellationToken::new();
    let (before, _, _) = secondary::generate(&d, &groups, &BTreeMap::new(), &c).unwrap();
    let (after, _, _) = secondary::generate(
        &d,
        &groups,
        &BTreeMap::from([
            ("garment_root".into(), "stiff".into()),
            ("garment_mid".into(), "soft".into()),
        ]),
        &c,
    )
    .unwrap();
    let a = Dmx::parse(before).unwrap();
    let b = Dmx::parse(after).unwrap();
    for k in [
        "position$0",
        "blendweights$0",
        "blendindices$0",
        "cloth_enable$0",
        "cloth_antishrink$0",
    ] {
        assert_eq!(stream(&a, k), stream(&b, k));
    }
    let a = stream(&a, "cloth_goal_strength$0");
    let b = stream(&b, "cloth_goal_strength$0");
    assert!(b[3] > a[3]);
    assert!(b[9] < a[9]);
    assert_eq!(&a[12..], &b[12..]);
}

#[test]
#[ignore = "requires the separately supplied reference prepared DMX and project"]
fn supplied_reference_model_reuses_the_tuned_preset_and_automatic_preserves_its_geometry() {
    let path = std::env::var("DMB_REFERENCE_DMX").unwrap();
    let project = std::env::var("DMB_REFERENCE_PROJECT").unwrap();
    let d = Dmx::parse(fs::read(path).unwrap()).unwrap();
    let mut p: Project = serde_json::from_slice(&fs::read(project).unwrap()).unwrap();
    let mut s = surface::binds(&d).unwrap().skeleton;
    s.flags = vec![64; s.names.len()];
    let extras = s
        .names
        .iter()
        .filter(|n| n.starts_with("dmb_secondary_"))
        .cloned()
        .collect::<Vec<_>>();
    // Source authoring comparison only. This is not a compiled-original authority.
    let source = SourceBinding {
        original_sha256: "0".repeat(64),
        source_sha256: format!("{:x}", Sha256::digest(d.bytes())),
        skeleton: s,
        extra_names: extras.clone(),
        required_extra_names: extras,
    };
    p.customization.enabled = Some(true);
    if let Some(old) = &mut p.customization.physics {
        old.enabled = Some(false);
    }
    p.customization.secondary_motion = Some(SecondaryMotion {
        enabled: Some(true),
        preset: Some("tangtang_r2".into()),
        ..Default::default()
    });
    let cancel = CancellationToken::new();
    let tuned = secondary::setup(&p, &d, Some(&source), &cancel)
        .unwrap()
        .unwrap();
    assert_eq!(tuned.proxy_sha256, secondary::TUNED_HAZE_PROXY_SHA256);
    assert_eq!(tuned.groups.len(), 38);
    assert_eq!(tuned.dynamic_positions, 786);
    p.customization.secondary_motion.as_mut().unwrap().preset = Some("tangtang_reference".into());
    let reference = secondary::setup(&p, &d, Some(&source), &cancel)
        .unwrap()
        .unwrap();
    assert_eq!(reference.proxy_sha256, secondary::REFERENCE_PROXY_SHA256);
    assert_eq!(reference.groups, tuned.groups);
    assert_eq!(
        (reference.proxy_positions, reference.dynamic_positions),
        (900, 786)
    );
    let new = Dmx::parse(reference.proxy).unwrap();
    let old = Dmx::parse(tuned.proxy.clone()).unwrap();
    for key in [
        "blendweights$0",
        "blendindices$0",
        "cloth_enable$0",
        "cloth_antishrink$0",
    ] {
        assert_eq!(stream(&new, key), stream(&old, key), "{key}");
    }
    let gravity = stream(&new, "cloth_gravity$0");
    assert_eq!(gravity.len(), 900);
    assert!(gravity.contains(&0.) && gravity.contains(&1.));
    assert!(gravity.iter().any(|v| (*v - 0.35).abs() < 1e-7));
    // Alpha.23 changes only selected proxy frames. The rendered source and
    // every serialized joint bind stay exact; accepted groups keep geometry.
    assert_eq!(surface::binds(&new).unwrap().skeleton, surface::binds(&old).unwrap().skeleton);
    let receipt: serde_json::Value = serde_json::from_str(
        &common::private_text("cloth-authoring/tangtang-stabilized.json").expect("private assets"),
    ).unwrap();
    let positions = stream(&new, "position$0");
    let prior = stream(&old, "position$0");
    let mut target = vec![false; 900];
    for group in receipt["changes"].as_array().unwrap() {
        let range = group["dynamic_point_range"].as_array().unwrap();
        let start = range[0].as_u64().unwrap() as usize;
        let end = range[1].as_u64().unwrap() as usize;
        target[start-3..end].fill(true);
    }
    for point in 0..900 {
        if !target[point] {
            assert_eq!(&positions[point*3..point*3+3], &prior[point*3..point*3+3]);
        }
    }
    let radii = stream(&new, "cloth_stray_radius$0");
    assert_eq!(radii.iter().filter(|v| **v > 0.).count(), 90);
    assert!(radii.iter().all(|v| v.is_finite() && (0.0..=17.16).contains(v)));
    // Alpha.25 changes only streamer proxy geometry/topology and free goals.
    // The independent Python checks additionally compare every corner normal
    // and face outside the two groups, and prove finite hinge rotations.
    let approved = Dmx::parse(common::private_asset("cloth-authoring/tangtang-streamers-proxy.dmx").expect("private assets")).unwrap();
    for key in ["cloth_gravity$0", "cloth_drag$0", "cloth_stray_radius$0",
                "cloth_stray_radius_stretchiness$0", "cloth_antishrink$0"] {
        assert_eq!(stream(&new, key), stream(&approved, key), "{key}");
    }
    let previous_positions = stream(&approved, "position$0");
    let goal = stream(&new, "cloth_goal_strength$0");
    let previous_goal = stream(&approved, "cloth_goal_strength$0");
    for point in 0..900 {
        let streamer = (660..702).contains(&point) || (705..747).contains(&point);
        if !streamer {
            assert_eq!(&positions[point*3..point*3+3], &previous_positions[point*3..point*3+3]);
        }
        let free = (666..702).contains(&point) || (711..747).contains(&point);
        assert_eq!(goal[point] != previous_goal[point], free, "goal {point}");
        if free {
            assert!((0.0199..=0.0401).contains(&goal[point]));
        }
    }
    assert!(!reference.render_source_modified);
    // Exact presets cannot silently accept an incomplete preparation review.
    let roots = p.preparation_options.values["physics_roots"].clone();
    p.preparation_options
        .values
        .get_mut("physics_roots")
        .unwrap()
        .as_array_mut()
        .unwrap()
        .pop();
    assert!(secondary::setup(&p, &d, Some(&source), &cancel).is_err());
    p.preparation_options
        .values
        .insert("physics_roots".into(), roots);
    p.customization.secondary_motion.as_mut().unwrap().preset = Some("automatic".into());
    let auto = secondary::setup(&p, &d, Some(&source), &cancel)
        .unwrap()
        .unwrap();
    assert_eq!(auto.groups, tuned.groups);
    assert_eq!(auto.proxy_positions, 900);
    assert!(auto.reused_accepted_reference);
    assert_eq!(auto.proxy_sha256, secondary::REFERENCE_PROXY_SHA256);
    assert_eq!(auto.roll_lock_chains.len(), 2);
    let automatic = Dmx::parse(auto.proxy).unwrap();
    assert_eq!(surface::binds(&automatic).unwrap().skeleton, surface::binds(&d).unwrap().skeleton);
    println!("Reference model: exact tuned and accepted reference digests, 38 groups, 262 source bones, 900 points; automatic selects the accepted reference and two streamer roll locks. Render geometry and binds remain unchanged.");
}
/// The chain's project with automatic motion on its one part, `garment_root`,
/// leaving out `left_out` (bones named as in the user's model).
fn leaving_out(left_out: &[&str]) -> Project {
    let mut p = Project::default();
    p.original_model = "models/heroes_staging/haze/haze.vmdl".into();
    p.customization.enabled = Some(true);
    p.customization.secondary_motion = Some(SecondaryMotion {
        enabled: Some(true),
        preset: Some("automatic".into()),
        left_out_bones: (!left_out.is_empty()).then(|| BTreeMap::from([("garment_root".to_string(), left_out.iter().map(|b| b.to_string()).collect())])),
        ..Default::default()
    });
    p.preparation_options.values.insert("preserve_physics_bones".into(), true.into());
    p.preparation_options.values.insert("physics_roots".into(), serde_json::json!(["garment_root"]));
    p
}
/// A bone left out of a moving part is no joint: it stays in the skeleton and
/// moves with the joint above it, and the mesh skinned to it with that joint.
/// Left out in the middle of a chain, the bones below it still move, hanging
/// from the joint above it; a joint without length that is left out no longer
/// stops Analyze.
#[test]
fn a_bone_left_out_of_a_part_moves_with_the_joint_above_it() {
    let c = CancellationToken::new();
    let roots = vec!["garment_root".to_string()];
    let none = std::collections::BTreeSet::new();
    let mid = BTreeMap::from([("garment_root".to_string(), vec!["garment_mid".to_string()])]);
    for d in [Dmx::parse(raw("chain.dmx")).unwrap(), chain_with_a_bone_on_its_parent("dmb_secondary_garment_mid")] {
        let source = binding(&d);
        let secondary::Reviewed { groups, not_in_part: missing, left_out, .. } = secondary::reviewed_groups_leaving(&d, &roots, &source, &none, &mid).unwrap();
        assert_eq!(left_out, BTreeMap::from([("dmb_secondary_garment_mid".to_string(), "garment_root".to_string())]));
        assert!(missing.is_empty());
        assert_eq!(groups[0].bones, ["dmb_secondary_garment_root", "dmb_secondary_garment_tip"]);
        assert_eq!(groups[0].weighted_bones, groups[0].bones, "the left-out bone's mesh is its carrier's");
        let (bytes, _, _) = secondary::generate(&d, &groups, &BTreeMap::new(), &c).unwrap();
        assert_eq!(surface::binds(&Dmx::parse(bytes).unwrap()).unwrap().skeleton, surface::binds(&d).unwrap().skeleton);
        // Automatic motion, every part type: the tip still moves, the left-out bone does not.
        for kind in ["hair", "tail", "ear", "cloth", "streamer", "accessory", "breast", "butt", "charm"] {
            let mut p = leaving_out(&["garment_mid"]);
            p.customization.secondary_motion.as_mut().unwrap().part_kinds = Some(BTreeMap::from([("garment_root".into(), kind.into())]));
            // A part typed Breast moves only with Breast motion on.
            if kind == "breast" { p.preparation_options.values.insert("breast_motion".into(), true.into()); }
            let setup = secondary::setup(&p, &d, Some(&source), &c).unwrap_or_else(|e| panic!("{kind}: {e}")).unwrap();
            let moving: Vec<&str> = setup.preview_nodes.iter().map(|n| n.bone.as_str()).collect();
            assert!(moving.contains(&"dmb_secondary_garment_tip"), "{kind}: {moving:?}");
            assert!(!moving.contains(&"dmb_secondary_garment_mid"), "{kind}: {moving:?}");
            assert!(setup.roll_lock_chains.iter().all(|chain| !chain.bones.iter().any(|b| b.ends_with("garment_mid"))), "{kind}");
            assert_eq!(surface::binds(&Dmx::parse(setup.proxy).unwrap()).unwrap().skeleton, surface::binds(&d).unwrap().skeleton, "{kind}");
        }
    }
    // A joint without length inside the chain: carried by itself, with the
    // same setup and proxy as when it is left out, and a note; left out, it is
    // neither noted nor reported missing.
    let d = chain_with_a_bone_on_its_parent("dmb_secondary_garment_mid");
    let carried = secondary::setup(&leaving_out(&[]), &d, Some(&binding(&d)), &c).unwrap().unwrap();
    let unticked = secondary::setup(&leaving_out(&["garment_mid"]), &d, Some(&binding(&d)), &c).unwrap().unwrap();
    assert_eq!(carried.proxy, unticked.proxy);
    assert_eq!(serde_json::to_string(&carried).unwrap(), serde_json::to_string(&unticked).unwrap());
    assert_eq!(carried.carried_without_length, [("garment_root".to_string(), "dmb_secondary_garment_mid".to_string())]);
    assert_eq!(secondary::carried_note(&carried.carried_without_length), "Automatic motion: the bone garment_mid of the moving part garment_root has no length, so it moves with the bone above it.");
    assert!(unticked.carried_without_length.is_empty() && unticked.left_out_missing.is_empty());
    assert!(carried.left_out_missing.is_empty());
    // At the end of a chain the part keeps its other joints.
    let d = Dmx::parse(raw("chain.dmx")).unwrap();
    let tip = BTreeMap::from([("garment_root".to_string(), vec!["garment_tip".to_string()])]);
    let groups = secondary::reviewed_groups_leaving(&d, &roots, &binding(&d), &none, &tip).unwrap().groups;
    assert_eq!(groups[0].bones, ["dmb_secondary_garment_root", "dmb_secondary_garment_mid"]);
}
/// The first bone of a part is never left out (the part is unticked instead);
/// a bone that is no longer in the part (the model prepared again) is dropped
/// with a note, never refused; nothing left out is the part as before.
#[test]
fn left_out_bones_that_do_not_apply_are_noted_or_ignored() {
    let c = CancellationToken::new();
    let d = Dmx::parse(raw("chain.dmx")).unwrap();
    let source = binding(&d);
    let roots = vec!["garment_root".to_string()];
    let none = std::collections::BTreeSet::new();
    let whole = secondary::reviewed_groups(&d, &roots, &source).unwrap();
    let odd = BTreeMap::from([
        ("garment_root".to_string(), vec!["garment_root".to_string(), "garment_gone".to_string()]),
        ("other_part".to_string(), vec!["other_bone".to_string()]),
    ]);
    let secondary::Reviewed { groups, not_in_part: missing, left_out, .. } = secondary::reviewed_groups_leaving(&d, &roots, &source, &none, &odd).unwrap();
    assert!(left_out.is_empty());
    assert_eq!(groups, whole);
    assert_eq!(missing, [("garment_root".to_string(), "garment_gone".to_string())]);
    let note = secondary::left_out_bones_note(&missing);
    assert_eq!(note, "Automatic motion: a bone left out on the Moving parts tab is no longer in its part and is ignored: garment_gone (garment_root).");
    let setup = secondary::setup(&leaving_out(&["garment_gone"]), &d, Some(&source), &c).unwrap().unwrap();
    assert_eq!(setup.left_out_missing, missing);
    // Nothing left out: the same setup and proxy as a project without the list.
    let plain = secondary::setup(&leaving_out(&[]), &d, Some(&source), &c).unwrap().unwrap();
    let mut empty = leaving_out(&[]);
    empty.customization.secondary_motion.as_mut().unwrap().left_out_bones = Some(BTreeMap::from([("garment_root".to_string(), vec![])]));
    let same = secondary::setup(&empty, &d, Some(&source), &c).unwrap().unwrap();
    assert_eq!(serde_json::to_string(&same).unwrap(), serde_json::to_string(&plain).unwrap());
    assert_eq!(same.proxy, plain.proxy);
    assert!(plain.left_out_missing.is_empty());
}
/// Two bones in a row inside a strand that sit on the joint above them (the
/// strand of five joints of the hair fixture, its second and third moved onto
/// the first) are both carried by the first: the second is measured from the
/// joint that carries the first. The result equals leaving both out, or only
/// the first; the note names each carried bone.
#[test]
fn two_bones_without_length_in_a_row_are_both_carried_by_the_joint_above_them() {
    let c = CancellationToken::new();
    let plain = Dmx::parse(fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hair_motion/mixed.dmx")).unwrap()).unwrap();
    let once = on_its_parent(plain.bytes().to_vec(), "dmb_secondary_hair_dense_1");
    let d = on_its_parent(once.bytes().to_vec(), "dmb_secondary_hair_dense_2");
    let mut skeleton = surface::binds(&d).unwrap().skeleton;
    skeleton.flags = vec![64; skeleton.names.len()];
    let extras: Vec<String> = skeleton.names.iter().filter(|n| n.starts_with("dmb_secondary_")).cloned().collect();
    let source = SourceBinding { source_sha256: format!("{:x}", Sha256::digest(d.bytes())), original_sha256: "0".repeat(64), skeleton, extra_names: extras.clone(), required_extra_names: extras };
    let roots = vec!["hair_dense_0".to_string()];
    let none = std::collections::BTreeSet::new();
    let reviewed = secondary::reviewed_groups_leaving(&d, &roots, &source, &none, &BTreeMap::new()).unwrap();
    assert_eq!(reviewed.groups[0].bones, ["dmb_secondary_hair_dense_0", "dmb_secondary_hair_dense_3", "dmb_secondary_hair_dense_4"]);
    let carried = [("hair_dense_0".to_string(), "dmb_secondary_hair_dense_1".to_string()), ("hair_dense_0".to_string(), "dmb_secondary_hair_dense_2".to_string())];
    assert_eq!(reviewed.without_length, carried);
    let project = |left_out: &[&str]| {
        let mut p = Project::default();
        p.original_model = "models/heroes_staging/hornet_v3/hornet.vmdl".into();
        p.customization.enabled = Some(true);
        p.customization.secondary_motion = Some(SecondaryMotion {
            enabled: Some(true),
            preset: Some("automatic".into()),
            left_out_bones: (!left_out.is_empty()).then(|| BTreeMap::from([("hair_dense_0".to_string(), left_out.iter().map(|b| b.to_string()).collect())])),
            ..Default::default()
        });
        p.preparation_options.values.insert("preserve_physics_bones".into(), true.into());
        p.preparation_options.values.insert("physics_roots".into(), serde_json::json!(["hair_dense_0"]));
        p
    };
    let as_is = secondary::setup(&project(&[]), &d, Some(&source), &c).unwrap().unwrap();
    assert_eq!(as_is.carried_without_length, carried);
    assert_eq!(secondary::carried_note(&as_is.carried_without_length), "Automatic motion: 2 bones have no length, so each moves with the bone above it: hair_dense_1 (hair_dense_0), hair_dense_2 (hair_dense_0).");
    let moving: Vec<&str> = as_is.preview_nodes.iter().map(|n| n.bone.as_str()).collect();
    assert!(moving.contains(&"dmb_secondary_hair_dense_3") && !moving.contains(&"dmb_secondary_hair_dense_1") && !moving.contains(&"dmb_secondary_hair_dense_2"), "{moving:?}");
    // Both left out by hand, or only the first: the same setup and proxy; the
    // second, still without length below the joint that carries the first, is
    // then carried by itself and noted alone.
    let both = secondary::setup(&project(&["hair_dense_1", "hair_dense_2"]), &d, Some(&source), &c).unwrap().unwrap();
    let first = secondary::setup(&project(&["hair_dense_1"]), &d, Some(&source), &c).unwrap().unwrap();
    for other in [&both, &first] {
        assert_eq!(other.proxy, as_is.proxy);
        assert_eq!(serde_json::to_string(other).unwrap(), serde_json::to_string(&as_is).unwrap());
        assert!(other.left_out_missing.is_empty());
    }
    assert!(both.carried_without_length.is_empty());
    assert_eq!(first.carried_without_length, carried[1..]);
    // The plain strand carries nothing and notes nothing.
    let mut skeleton = surface::binds(&plain).unwrap().skeleton;
    skeleton.flags = vec![64; skeleton.names.len()];
    let extras: Vec<String> = skeleton.names.iter().filter(|n| n.starts_with("dmb_secondary_")).cloned().collect();
    let source = SourceBinding { source_sha256: format!("{:x}", Sha256::digest(plain.bytes())), original_sha256: "0".repeat(64), skeleton, extra_names: extras.clone(), required_extra_names: extras };
    let whole = secondary::reviewed_groups_leaving(&plain, &roots, &source, &none, &BTreeMap::new()).unwrap();
    assert_eq!(whole.groups[0].bones.len(), 5);
    assert!(whole.without_length.is_empty() && whole.left_out.is_empty());
}

/// The Analyze note of a bone carried for having no length and the refusal of
/// a joint without length name each bone as the Moving parts list does: a bone
/// that needed a distinct name in the prepared model (two of the model's names
/// the compiler would merge) without the six characters added to it.
#[test]
fn notes_and_refusals_name_a_bone_as_the_moving_parts_list_does() {
    let distinct = deadlock_preparation::secondary_bones::distinct_name("Strand_B");
    let suffix = distinct.rsplit_once('_').unwrap().1.to_string();
    assert_eq!(suffix.len(), 6);
    let plain = "dmb_secondary_Strand_C".to_string();
    let texts = [
        secondary::carried_note(&[("Strand_A".into(), distinct.clone())]),
        secondary::carried_note(&[("Strand_A".into(), distinct.clone()), ("Strand_A".into(), plain.clone())]),
        secondary::joint_without_length("Strand_A", &distinct, &plain),
        secondary::joints_without_length(&[("Strand_A".into(), distinct.clone(), plain.clone()), ("Strand_A".into(), plain.clone(), distinct.clone())]),
    ];
    assert_eq!(texts[0], "Automatic motion: the bone Strand_B of the moving part Strand_A has no length, so it moves with the bone above it.");
    assert_eq!(texts[1], "Automatic motion: 2 bones have no length, so each moves with the bone above it: Strand_B (Strand_A), Strand_C (Strand_A).");
    assert_eq!(texts[2], "The moving part Strand_A has a joint without length: the bone Strand_B sits exactly on its parent Strand_C and has other bones below it.");
    assert!(texts[3].contains("Strand_B on Strand_C (moving part Strand_A)") && texts[3].contains("Strand_C on Strand_B (moving part Strand_A)"), "{}", texts[3]);
    for text in &texts {
        assert!(!text.contains(&suffix) && !text.contains("dmb_secondary_"), "{text}");
    }
}