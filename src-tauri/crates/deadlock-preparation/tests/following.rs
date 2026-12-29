use deadlock_preparation::{
    algorithms::{self, Bone},
    automap, following, mapping_presets,
};
use deadlock_project::PreparationOptions;
use serde_json::{Value, json};
mod common;
/// The captured reference rig (optional data), or `None` when it is not checked out.
fn fixture() -> Option<(Vec<Bone>, Vec<String>, Vec<Bone>)> {
    let v: Value = serde_json::from_str(&common::private_text("fixtures/tangtang-rig.json")?).unwrap();
    Some((
        serde_json::from_value(v["source"].clone()).unwrap(),
        serde_json::from_value(v["weighted"].clone()).unwrap(),
        serde_json::from_value(v["target"].clone()).unwrap(),
    ))
}
#[test]
fn reference_rig_groups_resolve_weights_only_after_explicit_secondary_choices() {
    let Some((source, weighted, target)) = fixture() else { return };
    let result =
        automap::suggest(&source, &weighted, &target, &PreparationOptions::default()).unwrap();
    let mut mapping = result.mapping.clone();
    let assist = result.assistance.unwrap();
    let mut anchors = assist.anchors.clone();
    let first = weighted.iter().filter(|n| mapping.contains_key(*n)).count();
    let mut groups = std::collections::BTreeSet::new();
    for entry in assist.entries {
        if mapping.contains_key(&entry.source) {
            continue;
        }
        if let Some(p) = entry.follow {
            assert!(!p.automatic);
            groups.insert(p.group);
            mapping.insert(entry.source.clone(), p.target);
            anchors.insert(entry.source, p.anchor);
        }
    }
    let missing: Vec<_> = weighted
        .iter()
        .filter(|n| !mapping.contains_key(*n))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    let mut options:PreparationOptions=serde_json::from_value(json!({"mapping":mapping,"mapping_anchors":anchors,"source_roles":result.source.unwrap().roles,"target_roles":result.target.roles,"reviewed":true})).unwrap();
    assert!(!following::errors(&source, &options).is_empty());
    options
        .values
        .insert("follow_motion_reviewed".into(), true.into());
    assert!(
        algorithms::review_issues(
            &target,
            &source,
            &weighted,
            "rigged_humanoid",
            "rigged_humanoid",
            &options
        )
        .is_empty()
    );
    eprintln!(
        "Reference rig: {first}/{} weighted bones assigned initially; {} review groups resolve the rest. This is a rig test, not a converted-model or game test.",
        weighted.len(),
        groups.len()
    );
    options.values.get_mut("mapping").unwrap()["ひじ.L"] = json!("head");
    assert!(!following::errors(&source, &options).is_empty());
}
#[test]
fn unexpected_geometry_and_side_disable_automatic_helper_adaptation() {
    let Some((mut source, weighted, target)) = fixture() else { return };
    let helper = source
        .iter_mut()
        .find(|b| b.name == "Bip001_L_Forearm_ty_minus")
        .unwrap();
    helper
        .details
        .insert("skin".into(), json!({"centroid":[100.,0.,0.]}));
    let result =
        automap::suggest(&source, &weighted, &target, &PreparationOptions::default()).unwrap();
    assert!(!result.mapping.contains_key("Bip001_L_Forearm_ty_minus"));
    let p = result
        .assistance
        .unwrap()
        .entries
        .into_iter()
        .find(|e| e.source == "Bip001_L_Forearm_ty_minus")
        .unwrap()
        .follow
        .unwrap();
    assert!(!p.automatic);
    let helper = source
        .iter_mut()
        .find(|b| b.name == "Bip001_L_Forearm_ty_minus")
        .unwrap();
    helper.details.remove("skin");
    helper.parent = Some("ひじ.R".into());
    assert!(
        !automap::suggest(&source, &weighted, &target, &PreparationOptions::default())
            .unwrap()
            .mapping
            .contains_key("Bip001_L_Forearm_ty_minus")
    );
}
#[test]
fn existing_direct_choices_are_never_overwritten_by_helper_suggestions() {
    let Some((source, weighted, target)) = fixture() else { return };
    let options: PreparationOptions =
        serde_json::from_value(json!({"mapping":{"手捩.L":"hand_L","HB_1_0":"pelvis"}})).unwrap();
    let result = automap::suggest(&source, &weighted, &target, &options).unwrap();
    assert_eq!(result.mapping["手捩.L"], "hand_L");
    assert!(!result.assistance.unwrap().anchors.contains_key("HB_1_0"));
}
#[test]
fn presets_bind_to_rig_geometry_and_never_restore_approval() {
    let Some((source, weighted, mut target)) = fixture() else { return };
    let key = mapping_presets::fingerprint(&source, &weighted, &target, [0.; 3]).unwrap();
    let mut reordered = source.clone();
    reordered.reverse();
    let mut weights = weighted.clone();
    weights.reverse();
    assert_eq!(
        key,
        mapping_presets::fingerprint(&reordered, &weights, &target, [0.; 3]).unwrap()
    );
    target[0].position[0] += 0.01;
    assert_ne!(
        key,
        mapping_presets::fingerprint(&source, &weighted, &target, [0.; 3]).unwrap()
    );
    let preset=mapping_presets::Preset{policy:mapping_presets::POLICY.into(),fingerprint:key.clone(),options:serde_json::from_value(json!({"mapping":{"a":"b"},"reviewed":true,"follow_motion_reviewed":true,"install":true})).unwrap()};
    let restored = mapping_presets::restore(preset, &key).unwrap();
    assert_eq!(restored.values["reviewed"], false);
    assert_eq!(restored.values["follow_motion_reviewed"], false);
    assert!(!restored.values.contains_key("install"));
}
/// The fit policies the Blender retarget reports are the ones Rust accepts
/// (`fitting::check_policy`). Match hero proportions with body-following
/// mappings once reported "-v1" against Rust's "-v2" and never converted.
#[test]
fn retarget_reports_the_fit_policies_rust_accepts() {
    let script = include_str!("../resources/blender/retarget.py");
    for (constant, policy) in [
        ("POLICY", deadlock_preparation::service::REST_POLICY),
        ("PROPORTIONS_POLICY", deadlock_preparation::fitting::PROPORTIONS_POLICY),
        ("FOLLOWING_POLICY", following::POLICY),
    ] {
        assert!(script.contains(&format!("\n{constant} = '{policy}'")), "retarget.py {constant} is not {policy}");
    }
    assert!(!script.contains("ancestor-offset-preservation-v1"));
}
/// Feet on the floor: the choices Rust accepts are the ones Blender applies,
/// and an unset choice (every older project) keeps the ankle alignment.
#[test]
fn feet_on_the_floor_choices_match_the_retarget() {
    use deadlock_preparation::fitting;
    let script = include_str!("../resources/blender/retarget.py");
    let modes = fitting::FLOOR_MODES.iter().map(|m| format!("'{m}'")).collect::<Vec<_>>().join(", ");
    assert!(script.contains(&format!("\nFLOOR_MODES = ({modes})")), "retarget.py FLOOR_MODES is not ({modes})");
    let on_joints = fitting::ON_JOINTS_FLOORS.iter().map(|m| format!("'{m}'")).collect::<Vec<_>>().join(", ");
    assert!(script.contains(&format!("\nON_JOINTS_FLOORS = ({on_joints})")), "retarget.py ON_JOINTS_FLOORS is not ({on_joints})");
    let page = include_str!("../../../../src/preparation/models.ts");
    let quoted = |list: &[&str]| list.iter().map(|m| format!("'{m}'")).collect::<Vec<_>>().join(",");
    assert!(page.contains(&format!("export const FLOOR_MODES = [{}] as const;", quoted(&fitting::FLOOR_MODES))), "models.ts FLOOR_MODES differs");
    assert!(page.contains(&format!("export const ON_JOINTS_FLOORS: readonly FloorFit[] = [{}];", quoted(&fitting::ON_JOINTS_FLOORS))), "models.ts ON_JOINTS_FLOORS differs");
    assert!(fitting::FLOOR_MODES.contains(&fitting::SHINS) && fitting::ON_JOINTS_FLOORS.contains(&fitting::SHINS));
    let mut options = deadlock_project::PreparationOptions::default();
    assert_eq!(fitting::floor(&options).unwrap(), "ankles");
    for mode in fitting::FLOOR_MODES {
        options.values.insert("fit_floor".into(), mode.into());
        assert_eq!(fitting::floor(&options).unwrap(), mode);
        // Shorten the shins needs the legs on the hero's joints (Preserve source proportions).
        assert_eq!(fitting::mode(&options).is_ok(), mode != fitting::SHINS, "{mode}");
    }
    let mut previous = deadlock_project::PreparationOptions::default();
    options.values.insert("fit_floor".into(), "ankles".into());
    fitting::check_unchanged(&previous, &options).unwrap();
    options.values.insert("fit_floor".into(), "lift".into());
    assert!(fitting::check_unchanged(&previous, &options).unwrap_err().to_string().contains("Model fitting changed"));
    previous.values.insert("fit_floor".into(), "lift".into());
    fitting::check_unchanged(&previous, &options).unwrap();
    for wrong in [serde_json::json!("feet"), serde_json::json!("floor"), serde_json::json!(true), serde_json::json!(null)] {
        options.values.insert("fit_floor".into(), wrong);
        assert!(fitting::mode(&options).unwrap_err().to_string().contains("Feet on the floor"));
    }
}

/// Feet on the floor never chosen: Shorten the shins where it is allowed (the legs
/// on the hero's joints with Preserve source proportions, and a model whose own
/// ankles can be added), Line up the ankles everywhere else. A stored way stays.
#[test]
fn feet_on_the_floor_default_follows_the_legs_on_the_hero_joints() {
    use deadlock_preparation::fitting;
    use serde_json::json;
    let mut options = deadlock_project::PreparationOptions::default();
    assert_eq!(fitting::default_floor(&options, true), "ankles");
    options.values.insert("fit_mode".into(), json!("preserve_proportions"));
    for legs in fitting::LEG_JOINT_MODES {
        options.values.insert("fit_leg_joints".into(), json!(legs));
        let on_joints = fitting::LEGS_ON_HERO_JOINTS.contains(&legs);
        assert_eq!(fitting::default_floor(&options, true), if on_joints { "shins" } else { "ankles" }, "{legs}");
        assert_eq!(fitting::default_floor(&options, false), "ankles", "{legs} without own ankles");
        assert_eq!(fitting::floor_in_use(&options, true).unwrap(), fitting::default_floor(&options, true));
        // The default is never a refused combination.
        let mut used = options.clone();
        used.values.insert("fit_floor".into(), json!(fitting::default_floor(&options, true)));
        fitting::mode(&used).unwrap();
        // A stored way is kept, Line up the ankles too.
        for floor in fitting::FLOOR_MODES {
            used.values.insert("fit_floor".into(), json!(floor));
            assert_eq!(fitting::floor_in_use(&used, true).unwrap(), floor);
        }
    }
    options.values.insert("fit_mode".into(), json!("match_target"));
    options.values.insert("fit_leg_joints".into(), json!("joints"));
    assert_eq!(fitting::default_floor(&options, true), "ankles");
    options.values.insert("fit_floor".into(), json!("feet"));
    assert!(fitting::floor_in_use(&options, true).is_err());
    // The same rule in Blender's script and on the page.
    let script = include_str!("../resources/blender/retarget.py");
    assert!(script.contains("\ndef default_floor(fit_mode, leg_joints, own_ankles):\n"), "retarget.py default_floor");
    assert!(script.contains("    return 'shins' if fit_mode == 'preserve_proportions' and leg_joints in LEGS_ON_HERO_JOINTS and own_ankles else 'ankles'\n"), "retarget.py default_floor rule");
    let worker = include_str!("../resources/blender/worker.py");
    assert!(worker.contains("fit_floor=options['fit_floor'] if 'fit_floor' in options else default_floor(fit_mode,fit_leg_joints,mode=='rigged_humanoid')"), "worker.py default");
    let page = include_str!("../../../../src/preparation/models.ts");
    assert!(page.contains("export const floorDefault=(onJoints:boolean,ownAnkles:boolean):FloorFit=>onJoints&&ownAnkles?'shins':'ankles';"), "models.ts floorDefault");
}

#[test]
fn leg_joint_choices_match_the_retarget_and_the_page() {
    use deadlock_preparation::fitting;
    use serde_json::json;
    let quoted = |list: &[&str], quote: char| list.iter().map(|m| format!("{quote}{m}{quote}")).collect::<Vec<_>>();
    let script = include_str!("../resources/blender/retarget.py");
    let modes = quoted(&fitting::LEG_JOINT_MODES, '\'').join(", ");
    assert!(script.contains(&format!("\nLEG_JOINT_MODES = ({modes})")), "retarget.py LEG_JOINT_MODES is not ({modes})");
    let on_joints = quoted(&fitting::LEGS_ON_HERO_JOINTS, '\'').join(", ");
    assert!(script.contains(&format!("\nLEGS_ON_HERO_JOINTS = ({on_joints})")), "retarget.py LEGS_ON_HERO_JOINTS is not ({on_joints})");
    let page = include_str!("../../../../src/preparation/models.ts");
    let modes = quoted(&fitting::LEG_JOINT_MODES, '\'').join(",");
    assert!(page.contains(&format!("export const LEG_JOINT_MODES = [{modes}] as const;")), "models.ts LEG_JOINT_MODES is not [{modes}]");
    let on_joints = quoted(&fitting::LEGS_ON_HERO_JOINTS, '\'').join(",");
    assert!(page.contains(&format!("export const LEGS_ON_HERO_JOINTS: readonly LegJointFit[] = [{on_joints}];")), "models.ts LEGS_ON_HERO_JOINTS is not [{on_joints}]");

    let mut options = deadlock_project::PreparationOptions::default();
    assert_eq!(fitting::leg_joints(&options).unwrap(), "pelvis");
    options.values.insert("fit_mode".into(), json!("preserve_proportions"));
    for mode in fitting::LEG_JOINT_MODES {
        options.values.insert("fit_leg_joints".into(), mode.into());
        assert_eq!(fitting::leg_joints(&options).unwrap(), mode);
        assert_eq!(fitting::mode(&options).unwrap(), fitting::PRESERVE_PROPORTIONS);
        for floor in fitting::FLOOR_MODES {
            options.values.insert("fit_floor".into(), floor.into());
            // Legs on the hero's joints take only the floor ways that keep them there
            // (shortened or lengthened legs and a lift would take them off again);
            // the shortened shins need the legs on the hero's joints.
            let on_joints = fitting::LEGS_ON_HERO_JOINTS.contains(&mode);
            let refused = if on_joints { !fitting::ON_JOINTS_FLOORS.contains(&floor) } else { floor == fitting::SHINS };
            assert_eq!(fitting::mode(&options).is_err(), refused, "{mode} with {floor}");
            if refused {
                let message = fitting::mode(&options).unwrap_err().to_string();
                assert!(message.contains("Leg joints") && message.contains("Feet on the floor"), "{message}");
                assert_eq!(message, if on_joints { fitting::LEG_FLOOR_REFUSED } else { fitting::SHINS_NEEDS_JOINTS }, "{mode} with {floor}");
            }
        }
        options.values.remove("fit_floor");
    }
    for floor in ["legs", "lift"] {
        options.values.insert("fit_leg_joints".into(), json!("joints"));
        options.values.insert("fit_floor".into(), json!(floor));
        assert_eq!(fitting::mode(&options).unwrap_err().to_string(), fitting::LEG_FLOOR_REFUSED, "joints with {floor}");
    }
    options.values.insert("fit_floor".into(), json!("shins"));
    assert_eq!(fitting::mode(&options).unwrap(), fitting::PRESERVE_PROPORTIONS);
    options.values.remove("fit_floor");
    // Match hero proportions ignores the choice, even next to shortened legs or a lift,
    // but the shortened shins need the legs on the hero's joints.
    let mut matched = options.clone();
    matched.values.insert("fit_mode".into(), json!("match_target"));
    matched.values.insert("fit_leg_joints".into(), json!("joints"));
    for floor in ["legs", "lift"] {
        matched.values.insert("fit_floor".into(), json!(floor));
        assert_eq!(fitting::mode(&matched).unwrap(), fitting::MATCH_TARGET);
    }
    matched.values.insert("fit_floor".into(), json!("shins"));
    assert_eq!(fitting::mode(&matched).unwrap_err().to_string(), fitting::SHINS_NEEDS_JOINTS);
    matched.values.insert("fit_floor".into(), json!("legs"));
    for wrong in [json!("knees"), json!("Pelvis"), json!(true), json!(null), json!(1)] {
        options.values.insert("fit_leg_joints".into(), wrong);
        assert!(fitting::mode(&options).unwrap_err().to_string().contains("Leg joints"));
    }

    // A changed choice needs a new conversion with Preserve source proportions only;
    // unset and "pelvis" are the same fit.
    let mut previous = deadlock_project::PreparationOptions::default();
    previous.values.insert("fit_mode".into(), json!("preserve_proportions"));
    let mut current = previous.clone();
    current.values.insert("fit_leg_joints".into(), json!("pelvis"));
    fitting::check_unchanged(&previous, &current).unwrap();
    for mode in &fitting::LEG_JOINT_MODES[1..] {
        current.values.insert("fit_leg_joints".into(), (*mode).into());
        assert!(fitting::check_unchanged(&previous, &current).unwrap_err().to_string().contains("Model fitting changed"), "{mode}");
    }
    previous.values.insert("fit_leg_joints".into(), json!("joints"));
    current.values.insert("fit_leg_joints".into(), json!("joints"));
    fitting::check_unchanged(&previous, &current).unwrap();
    previous.values.insert("fit_mode".into(), json!("match_target"));
    current.values.insert("fit_mode".into(), json!("match_target"));
    current.values.insert("fit_leg_joints".into(), json!("hips"));
    fitting::check_unchanged(&previous, &current).unwrap();
}

/// Put finger joints on the hero's: one boolean read the same way by Rust, the
/// Blender worker and the page (unset = on), recorded under its own policy, and
/// a changed choice needs a new conversion with Preserve source proportions.
#[test]
fn finger_joint_choice_matches_the_worker_the_retarget_and_the_page() {
    use deadlock_preparation::fitting;
    use serde_json::json;
    let script = include_str!("../resources/blender/retarget.py");
    assert!(script.contains(&format!("\nFINGER_JOINT_POLICY = '{}'", fitting::FINGER_JOINT_POLICY)), "retarget.py FINGER_JOINT_POLICY is not {}", fitting::FINGER_JOINT_POLICY);
    assert!(script.contains("fit_leg_joints='pelvis', fit_finger_joints=True, own_arms=False, face_bones=None, character_size=1.):"), "rest_maps must default fit_finger_joints to on");
    assert!(script.contains("audit['finger_joint_fit'] = finger_joint_fit("), "the choice must be recorded as finger_joint_fit");
    // The choice takes effect only with the arms on the hero's joints, in the
    // snap, the bend's pivot, the record and the note alike.
    assert!(script.contains("    return bool(fit_finger_joints) and bool(fit_arm_joints) and not fit_own_arms"), "retarget.py finger_joints_apply must need the choice, the arms aligned and the own arms off");
    assert!(script.contains("fingers_on_joints = finger_joints_apply(fit_finger_joints, fit_arm_joints)
        if fingers_on_joints:"), "the snap and the record must follow finger_joints_apply");
    assert!(script.contains("snapped=fingers_on_joints)"), "the bend must turn about the hero's joints only when they apply");
    let worker = include_str!("../resources/blender/worker.py");
    assert!(worker.contains("fit_finger_joints=options.get('fit_finger_joints',True)"), "worker.py must read the choice with the default on");
    assert_eq!(worker.matches("fit_finger_joints=fit_finger_joints").count(), 4, "every rest_maps call in worker.py gets the choice");
    assert!(worker.contains("finger_joints_apply(fit_finger_joints,fit_arm_joints,fit_own_arms) else None)"), "the note must follow finger_joints_apply");
    let models = include_str!("../../../../src/preparation/models.ts");
    assert!(models.contains("fit_finger_joints?:boolean;"), "models.ts PreparationOptions lacks fit_finger_joints");
    let panel = include_str!("../../../../src/preparation/panels/FitPanel.tsx");
    assert!(panel.contains("value={options.fit_finger_joints??true}"), "the page must show the choice on when unset");
    assert!(panel.contains("disabled={busy||!(options.fit_arm_joints??true)}"), "the page must disable the choice while the arms are not aligned");
    assert!(panel.contains("{preserve&&!ownArms&&<><Check label={t('Put finger joints on the hero’s (recommended)')}"), "the page must not offer the choice while the own arms are in use");

    let mut options = PreparationOptions::default();
    assert!(fitting::finger_joints(&options).unwrap());
    options.values.insert("fit_mode".into(), json!("preserve_proportions"));
    for value in [true, false] {
        options.values.insert("fit_finger_joints".into(), json!(value));
        assert_eq!(fitting::finger_joints(&options).unwrap(), value);
        assert_eq!(fitting::mode(&options).unwrap(), fitting::PRESERVE_PROPORTIONS);
    }
    for wrong in [json!("yes"), json!(null), json!(1), json!([])] {
        options.values.insert("fit_finger_joints".into(), wrong);
        assert!(fitting::mode(&options).unwrap_err().to_string().contains("Put finger joints on the hero's"));
    }

    // Unset and true are the same fit; false needs a new conversion.
    let mut previous = PreparationOptions::default();
    previous.values.insert("fit_mode".into(), json!("preserve_proportions"));
    let mut current = previous.clone();
    current.values.insert("fit_finger_joints".into(), json!(true));
    fitting::check_unchanged(&previous, &current).unwrap();
    current.values.insert("fit_finger_joints".into(), json!(false));
    assert!(fitting::check_unchanged(&previous, &current).unwrap_err().to_string().contains("Model fitting changed"));
    previous.values.insert("fit_finger_joints".into(), json!(false));
    fitting::check_unchanged(&previous, &current).unwrap();
    // With the arms not aligned the choice has no effect, so changing it needs
    // no new conversion; aligning the arms again makes it count.
    let mut arms_off = previous.clone();
    arms_off.values.insert("fit_arm_joints".into(), json!(false));
    assert!(!fitting::finger_joints_apply(&arms_off).unwrap());
    let mut arms_off_changed = arms_off.clone();
    for value in [json!(true), json!(false)] {
        arms_off_changed.values.insert("fit_finger_joints".into(), value);
        fitting::check_unchanged(&arms_off, &arms_off_changed).unwrap();
    }
    arms_off_changed.values.remove("fit_finger_joints");
    fitting::check_unchanged(&arms_off, &arms_off_changed).unwrap();
    let mut arms_on = arms_off.clone();
    arms_on.values.insert("fit_arm_joints".into(), json!(true));
    assert!(!fitting::finger_joints_apply(&arms_on).unwrap());
    let mut arms_on_changed = arms_on.clone();
    arms_on_changed.values.insert("fit_finger_joints".into(), json!(true));
    assert!(fitting::finger_joints_apply(&arms_on_changed).unwrap());
    assert!(fitting::check_unchanged(&arms_on, &arms_on_changed).unwrap_err().to_string().contains("Model fitting changed"));
    // Match hero proportions always places the joints: the choice does not matter there.
    previous.values.insert("fit_mode".into(), json!("match_target"));
    current.values.insert("fit_mode".into(), json!("match_target"));
    current.values.insert("fit_finger_joints".into(), json!(true));
    fitting::check_unchanged(&previous, &current).unwrap();
}

/// Turn the feet toward the hero's: one boolean read the same way by Rust, the
/// Blender worker and the page (unset = on), one share and one record policy in
/// Python and Rust, given to every rest map, and a changed choice needs a new
/// conversion with Preserve source proportions only.
#[test]
fn foot_turn_choice_matches_the_worker_the_retarget_and_the_page() {
    use deadlock_preparation::fitting;
    use serde_json::json;
    let script = include_str!("../resources/blender/retarget.py");
    assert!(script.contains(&format!("\nFOOT_TURN_POLICY = '{}'", fitting::FOOT_TURN_POLICY)), "retarget.py FOOT_TURN_POLICY is not {}", fitting::FOOT_TURN_POLICY);
    assert!(script.contains("\nFOOT_TURN_SHARE = 2 / 3\n"), "retarget.py FOOT_TURN_SHARE must be two thirds");
    assert!((fitting::FOOT_TURN_SHARE - 2.0 / 3.0).abs() < 1e-15);
    assert!(script.contains("fit_finger_curl=True,\n              foot_turn=None, fit_leg_joints='pelvis', fit_finger_joints=True, own_arms=False, face_bones=None, character_size=1.):"), "rest_maps must leave the feet as fitted without a record");
    assert!(script.contains("    return bool(fit_foot_turn) and fit_mode == 'preserve_proportions' and bool(rigged)"), "the turn needs the choice, Preserve source proportions and a rigged source");
    assert!(script.contains("turn = round((hero - model) * FOOT_TURN_SHARE, 3)"), "the turn is the share of the hero's toe-out minus the model's");
    assert!(script.contains("    turn_feet(role_maps, sp, source_roles, foot_turn)\n    floor = min("), "the feet turn before the floor step");
    assert!(script.contains("            audit['foot_turn'] = foot_turn"), "the choice must be recorded as foot_turn");
    // The rule's safety limits: no turn over 45 degrees or under half a degree,
    // and a sole needs enough vertices to be measured.
    assert!(script.contains("\nFOOT_TURN_MAX_DEGREES = 45.\n") && script.contains("\nFOOT_TURN_MIN_DEGREES = 0.5\n") && script.contains("\nFOOT_SOLE_MIN_VERTICES = 20\n"));
    let worker = include_str!("../resources/blender/worker.py");
    assert!(worker.contains("fit_foot_turn=options.get('fit_foot_turn',True)"), "worker.py must read the choice with the default on");
    assert!(worker.contains("if foot_turn_applies(fit_foot_turn,fit_mode,mode=='rigged_humanoid') and not job.get('correction',False) else None)"), "the measurement must follow foot_turn_applies");
    assert_eq!(worker.matches("foot_turn=feet, own_arms=fit_own_arms)").count(), 4, "every rest_maps call in worker.py gets the turn");
    let models = include_str!("../../../../src/preparation/models.ts");
    assert!(models.contains("fit_foot_turn?:boolean;"), "models.ts PreparationOptions lacks fit_foot_turn");
    let panel = include_str!("../../../../src/preparation/panels/FitPanel.tsx");
    assert!(panel.contains("value={options.fit_foot_turn??true}"), "the page must show the choice on when unset");
    assert!(panel.contains("{fitMode==='preserve_proportions'&&<div className=\"prep-fit-switches\">"), "the page must offer the choice with Preserve source proportions");
    assert!(panel.contains("<Check label={t('Turn the feet toward the hero’s (recommended)')}"), "the page must name the choice");
    // The page states the same share as the rule.
    assert!(panel.contains("each foot is turned two thirds of the way toward the hero’s."), "the page's help must give the share");
    assert!(panel.contains("disabled={busy||!rigged}"), "the page must disable the choice for a model without a skeleton");

    let mut options = PreparationOptions::default();
    assert!(fitting::foot_turn(&options).unwrap());
    options.values.insert("fit_mode".into(), json!("preserve_proportions"));
    for value in [true, false] {
        options.values.insert("fit_foot_turn".into(), json!(value));
        assert_eq!(fitting::foot_turn(&options).unwrap(), value);
        assert_eq!(fitting::mode(&options).unwrap(), fitting::PRESERVE_PROPORTIONS);
    }
    for wrong in [json!("yes"), json!(null), json!(1), json!([])] {
        options.values.insert("fit_foot_turn".into(), wrong);
        assert!(fitting::mode(&options).unwrap_err().to_string().contains("Turn the feet toward the hero's"));
    }

    // Unset and true are the same fit; false needs a new conversion.
    let mut previous = PreparationOptions::default();
    previous.values.insert("fit_mode".into(), json!("preserve_proportions"));
    let mut current = previous.clone();
    current.values.insert("fit_foot_turn".into(), json!(true));
    fitting::check_unchanged(&previous, &current).unwrap();
    current.values.insert("fit_foot_turn".into(), json!(false));
    assert!(fitting::check_unchanged(&previous, &current).unwrap_err().to_string().contains("Model fitting changed"));
    previous.values.insert("fit_foot_turn".into(), json!(false));
    fitting::check_unchanged(&previous, &current).unwrap();
    // Match hero proportions keeps the model's own foot direction: the choice does not matter there.
    previous.values.insert("fit_mode".into(), json!("match_target"));
    current.values.insert("fit_mode".into(), json!("match_target"));
    current.values.insert("fit_foot_turn".into(), json!(true));
    fitting::check_unchanged(&previous, &current).unwrap();
}

/// Keep the model's own arms: one boolean read the same way by Rust, the Blender
/// worker and the page's type (unset = off), refused outside Preserve source
/// proportions, replacing Align arms to hero joints and the finger-joint choice
/// under it, a record policy of its own (no fit policy bumped), and a changed
/// choice needs a new conversion with Preserve source proportions.
#[test]
fn own_arms_choice_matches_the_worker_and_the_page() {
    use deadlock_preparation::{fitting, own_arms};
    use serde_json::json;
    let worker = include_str!("../resources/blender/worker.py");
    assert!(worker.contains("fit_own_arms=options.get('fit_own_arms',False)"), "worker.py must read the choice with the default off");
    assert!(worker.contains("        if fit_mode!='preserve_proportions':raise Refused(OWN_ARMS_NEEDS_PRESERVE)\n        if mode!='rigged_humanoid':raise Refused(OWN_ARMS_NEEDS_RIG)\n        fit_arm_joints=False"),
        "under the own arms the worker fits with the arms not aligned, on Preserve source proportions and a rigged source only");
    assert!(worker.contains("if fit_own_arms and (alignment_audit.get('hero_fit') or {}).get('extremes'):raise Refused(OWN_ARMS_EXTREME_HERO)"), "extreme-proportion heroes are refused");
    for (name, text) in [("OWN_ARMS_NEEDS_PRESERVE", own_arms::NEEDS_PRESERVE), ("OWN_ARMS_NEEDS_RIG", own_arms::NEEDS_RIG), ("OWN_ARMS_EXTREME_HERO", own_arms::EXTREME_HERO)] {
        assert!(worker.contains(&format!("\n{name}=\"{text}\"\n")), "worker.py {name} must equal own_arms.rs");
    }
    let retarget = include_str!("../resources/blender/retarget.py");
    assert!(retarget.contains("def finger_joints_apply(fit_finger_joints, fit_arm_joints, fit_own_arms=False):"));
    let models = include_str!("../../../../src/preparation/models.ts");
    assert!(models.contains("fit_own_arms?:boolean;"), "models.ts PreparationOptions lacks fit_own_arms");
    // A record policy of its own; the fit policies are unchanged.
    assert_eq!(own_arms::POLICY, "own-arms-v1");
    assert_eq!(fitting::PROPORTIONS_POLICY, "source-proportions-v1");
    assert!(![fitting::PROPORTIONS_POLICY, fitting::FINGER_JOINT_POLICY, fitting::FOOT_TURN_POLICY, deadlock_preparation::service::REST_POLICY, deadlock_preparation::following::POLICY].contains(&own_arms::POLICY));

    let mut options = PreparationOptions::default();
    assert!(!fitting::own_arms(&options).unwrap());
    options.values.insert("fit_mode".into(), json!("preserve_proportions"));
    for value in [true, false] {
        options.values.insert("fit_own_arms".into(), json!(value));
        assert_eq!(fitting::own_arms(&options).unwrap(), value);
        assert_eq!(fitting::mode(&options).unwrap(), fitting::PRESERVE_PROPORTIONS);
    }
    for wrong in [json!("yes"), json!(null), json!(1), json!([])] {
        options.values.insert("fit_own_arms".into(), wrong);
        assert!(fitting::mode(&options).unwrap_err().to_string().contains("own-arms choice must be on or off"));
    }
    // Kept but not used with Match hero proportions (and with the fit mode unset,
    // which is Match): the choice stays for a return to Preserve source proportions.
    for mode in [Some("match_target"), None] {
        let mut matched = PreparationOptions::default();
        if let Some(mode) = mode { matched.values.insert("fit_mode".into(), json!(mode)); }
        matched.values.insert("fit_own_arms".into(), json!(true));
        assert_eq!(fitting::mode(&matched).unwrap(), fitting::MATCH_TARGET);
        matched.values.insert("fit_own_arms".into(), json!(false));
        fitting::mode(&matched).unwrap();
    }
    // Under the own arms, Align arms to hero joints has no meaning and the
    // finger-joint choice does not apply.
    options.values.insert("fit_own_arms".into(), json!(true));
    options.values.insert("fit_arm_joints".into(), json!(true));
    options.values.insert("fit_finger_joints".into(), json!(true));
    assert!(!fitting::arms_on_hero_joints(&options).unwrap());
    assert!(!fitting::finger_joints_apply(&options).unwrap());
    options.values.insert("fit_own_arms".into(), json!(false));
    assert!(fitting::arms_on_hero_joints(&options).unwrap());
    assert!(fitting::finger_joints_apply(&options).unwrap());

    // Unset and false are the same fit; true needs a new conversion.
    let mut previous = PreparationOptions::default();
    previous.values.insert("fit_mode".into(), json!("preserve_proportions"));
    let mut current = previous.clone();
    current.values.insert("fit_own_arms".into(), json!(false));
    fitting::check_unchanged(&previous, &current).unwrap();
    current.values.insert("fit_own_arms".into(), json!(true));
    assert!(fitting::check_unchanged(&previous, &current).unwrap_err().to_string().contains("Model fitting changed"));
    previous.values.insert("fit_own_arms".into(), json!(true));
    fitting::check_unchanged(&previous, &current).unwrap();
    // With the own arms on, Align arms to hero joints and the finger-joint choice
    // change nothing, so changing them needs no new conversion.
    for (key, value) in [("fit_arm_joints", json!(false)), ("fit_arm_joints", json!(true)), ("fit_finger_joints", json!(false))] {
        let mut changed = current.clone();
        changed.values.insert(key.into(), value);
        fitting::check_unchanged(&previous, &changed).unwrap();
    }
}
/// A finger that follows the finger beside it on a hero hand with one finger
/// chain (`automap::finger_sibling`) is accepted by the worker without the review
/// of body-following motion, and takes that finger's whole fitted rest map (its
/// rest curl and its joint move as well), in both fit modes.
#[test]
fn a_finger_beside_the_heros_one_finger_chain_shares_its_fit() {
    assert!(automap::finger_sibling("人指２.L", "中指２.L"));
    assert!(automap::finger_sibling("mixamorig:LeftHandRing1", "mixamorig:LeftHandMiddle1"));
    assert!(!automap::finger_sibling("人指２.L", "中指１.L"), "another joint");
    assert!(!automap::finger_sibling("人指２.L", "中指２.R"), "another hand");
    assert!(!automap::finger_sibling("親指１.L", "中指１.L"), "the thumb");
    let script = include_str!("../resources/blender/retarget.py");
    assert!(script.contains("\ndef finger_siblings(follow_anchors, source_parents, mapping):\n"));
    assert!(script.contains("        if name in siblings:\n            continue  # A finger beside its anchor (finger_siblings)."));
    assert_eq!(script.matches(" share_finger_maps(result, siblings, audit)\n").count(), 2, "both fit modes, after the finger fits");
    let worker = include_str!("../resources/blender/worker.py");
    assert!(worker.contains("    reviewed = {n: a for n, a in following.items() if n not in finger_siblings(following, parents, mapping)}\n    if reviewed and options.get('follow_motion_reviewed') is not True:"));
}

#[test]
fn character_size_is_the_same_choice_in_the_retarget() {
    use deadlock_preparation::fitting;
    use serde_json::json;
    let script = include_str!("../resources/blender/retarget.py");
    let (low, high) = fitting::CHARACTER_SIZE_LIMITS;
    assert_eq!((low, high), (80, 125));
    assert!(script.contains(&format!("\nCHARACTER_SIZE_LIMITS = ({low}, {high})\n")), "retarget.py CHARACTER_SIZE_LIMITS");
    assert!(script.contains(&format!("\nCHARACTER_SIZE_REFUSED = '{}'\n", fitting::CHARACTER_SIZE_REFUSED)), "retarget.py CHARACTER_SIZE_REFUSED");
    assert!(script.contains(&format!("options.get('{}', 100)", fitting::CHARACTER_SIZE)), "retarget.py character_size");
    let mut options = deadlock_project::PreparationOptions::default();
    options.values.insert("fit_mode".into(), json!("preserve_proportions"));
    assert_eq!((fitting::character_size(&options).unwrap(), fitting::character_size_in_use(&options).unwrap()), (100, 100));
    for size in low..=high {
        options.values.insert(fitting::CHARACTER_SIZE.into(), json!(size));
        assert_eq!(u64::from(fitting::character_size_in_use(&options).unwrap()), size);
        fitting::mode(&options).unwrap();
    }
    for wrong in [json!(79), json!(126), json!(0), json!(-100), json!(110.5), json!("110"), json!(true), json!(null)] {
        options.values.insert(fitting::CHARACTER_SIZE.into(), wrong.clone());
        assert_eq!(fitting::mode(&options).unwrap_err().to_string(), fitting::CHARACTER_SIZE_REFUSED, "{wrong}");
    }
    // Match hero proportions takes its height from the hero's joints: a size left there is not used.
    options.values.insert(fitting::CHARACTER_SIZE.into(), json!(110));
    for mode in [json!("match_target"), json!(null)] {
        options.values.insert("fit_mode".into(), mode);
        assert_eq!((fitting::character_size(&options).unwrap(), fitting::character_size_in_use(&options).unwrap()), (110, 100));
    }
}
