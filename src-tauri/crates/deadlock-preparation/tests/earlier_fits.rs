//! A project prepared with an earlier version keeps its Model fitting choices:
//! every combination that version could store and prepare still passes the
//! handoff checks, though a new preparation may no longer offer it.
use deadlock_preparation::{fitting, mapping_presets};
use deadlock_project::PreparationOptions;
use serde_json::{Map, Value, json};

/// The Model fitting values as version 0.14.6 stored them: `fit_mode`,
/// `fit_leg_joints` and `fit_floor` (each left out when never chosen), with
/// Feet on the floor one of Line up the ankles, Shorten or lengthen the legs
/// and Move the whole character up or down.
fn stored(mode: Option<&str>, legs: Option<&str>, floor: Option<&str>) -> PreparationOptions {
    let mut values = Map::new();
    values.insert("reviewed".into(), json!(true));
    for (key, value) in [("fit_mode", mode), ("fit_leg_joints", legs), ("fit_floor", floor)] {
        if let Some(value) = value {
            values.insert(key.into(), Value::from(value));
        }
    }
    serde_json::from_value(Value::Object(values)).unwrap()
}

const MODES: [Option<&str>; 3] = [None, Some("match_target"), Some("preserve_proportions")];
const LEGS: [Option<&str>; 6] = [None, Some("pelvis"), Some("hips"), Some("scaled"), Some("scaled_joints"), Some("joints")];
const FLOORS: [Option<&str>; 4] = [None, Some("ankles"), Some("legs"), Some("lift")];

/// What 0.14.6 refused before preparing: Shorten or lengthen the legs with
/// Preserve source proportions and the legs on the hero's joints.
fn refused_then(mode: Option<&str>, legs: Option<&str>, floor: Option<&str>) -> bool {
    mode == Some("preserve_proportions") && matches!(legs, Some("scaled_joints" | "joints")) && floor == Some("legs")
}

fn policy(mode: Option<&str>) -> &'static str {
    if mode == Some("preserve_proportions") { fitting::PROPORTIONS_POLICY } else { deadlock_preparation::service::REST_POLICY }
}

#[test]
fn every_combination_the_earlier_version_prepared_passes_the_handoff_checks() {
    let mut checked = 0;
    for mode in MODES {
        for legs in LEGS {
            for floor in FLOORS {
                if refused_then(mode, legs, floor) {
                    continue;
                }
                let options = stored(mode, legs, floor);
                let what = format!("{mode:?} {legs:?} {floor:?}");
                fitting::check_unchanged(&options, &options).unwrap_or_else(|e| panic!("{what}: {e}"));
                fitting::check_policy(&options, policy(mode)).unwrap_or_else(|e| panic!("{what}: {e}"));
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 3 * 6 * 4 - 2);
}

#[test]
fn the_earlier_lift_with_legs_on_the_joints_keeps_its_checks_but_is_not_a_new_choice() {
    for legs in ["scaled_joints", "joints"] {
        let prepared = stored(Some("preserve_proportions"), Some(legs), Some("lift"));
        fitting::check_unchanged(&prepared, &prepared).unwrap();
        fitting::check_policy(&prepared, fitting::PROPORTIONS_POLICY).unwrap();
        // The other way still does not match the prepared model.
        assert!(fitting::check_policy(&prepared, deadlock_preparation::service::REST_POLICY).is_err());
        // A changed choice still asks for a new preparation.
        for (floor, other_legs) in [("ankles", legs), ("shins", legs), ("lift", "pelvis")] {
            let now = stored(Some("preserve_proportions"), Some(other_legs), Some(floor));
            let error = fitting::check_unchanged(&prepared, &now).unwrap_err().to_string();
            assert!(error.contains("Model fitting changed"), "{floor} {other_legs}: {error}");
        }
        // A new preparation does not offer it; a corrected scene of such a model keeps it.
        assert_eq!(fitting::mode(&prepared).unwrap_err().to_string(), fitting::LEG_FLOOR_REFUSED);
        assert_eq!(fitting::correction_mode(&prepared).unwrap(), fitting::PRESERVE_PROPORTIONS);
        let legs_floor = stored(Some("preserve_proportions"), Some(legs), Some("legs"));
        assert_eq!(fitting::correction_mode(&legs_floor).unwrap_err().to_string(), fitting::LEG_FLOOR_REFUSED);
    }
}

#[test]
fn a_corrected_scene_takes_the_earlier_lift_and_moves_nothing_by_it() {
    let retarget = include_str!("../resources/blender/retarget.py");
    let worker = include_str!("../resources/blender/worker.py");
    assert_eq!(fitting::EARLIER_ON_JOINTS_FLOOR, "lift");
    assert!(retarget.contains(&format!("EARLIER_ON_JOINTS_FLOOR = '{}'", fitting::EARLIER_ON_JOINTS_FLOOR)), "retarget.py has another earlier way");
    // The worker takes it in a correction only, and refuses every other way off the joints.
    assert!(worker.contains("    if on_joints and fit_floor not in ON_JOINTS_FLOORS and not (job.get('correction',False) and fit_floor==EARLIER_ON_JOINTS_FLOOR):\n        raise ValueError(LEG_FLOOR_REFUSED)\n"));
    // A correction has no Feet on the floor step: the choice reaches no geometry there.
    assert!(worker.contains("    if not job.get('correction',False):\n        alignment_audit['floor']=floor_fit(fit_floor,"));
    assert_eq!(worker.matches("floor_fit(").count(), 2, "worker.py calls floor_fit elsewhere");
    let prepare = &worker[worker.find("def prepare(job,").unwrap()..];
    let prepare = &prepare[..prepare.find("\ndef ").unwrap_or(prepare.len())];
    // Read once, checked (three lines), and given to floor_fit only.
    assert_eq!(prepare.matches("fit_floor").count(), 9, "fit_floor is read elsewhere in prepare()");
}

/// A mapping preset as the earlier versions wrote it: matches beside the Model
/// fitting values of `stored`.
fn saved_preset(mode: Option<&str>, legs: Option<&str>, floor: Option<&str>) -> mapping_presets::Preset {
    let mut options = stored(mode, legs, floor);
    options.values.remove("reviewed");
    options.values.insert("mapping".into(), json!({"Hips": "pelvis", "LeftUpLeg": "leg_upper_L"}));
    options.values.insert("source_roles".into(), json!({"pelvis": "Hips"}));
    options.values.insert("fit_foot_turn".into(), json!(false));
    mapping_presets::Preset { policy: mapping_presets::POLICY.into(), fingerprint: "rig".into(), options }
}

/// What loading a preset gave before Move the whole character up or down with
/// the legs on the hero's joints was loaded with another Feet on the floor way.
fn loaded_before(preset: &mapping_presets::Preset) -> Option<PreparationOptions> {
    let mut options = preset.options.clone();
    fitting::mode(&options).ok()?;
    options.values.insert("reviewed".into(), json!(false));
    options.values.insert("follow_motion_reviewed".into(), json!(false));
    Some(options)
}

#[test]
fn a_mapping_preset_with_the_earlier_lift_and_legs_on_the_joints_loads_with_another_feet_way() {
    let floors = [None, Some("ankles"), Some("legs"), Some("lift"), Some("shins")];
    let mut changed = 0;
    for mode in MODES {
        for legs in LEGS {
            for floor in floors {
                let preset = saved_preset(mode, legs, floor);
                let what = format!("{mode:?} {legs:?} {floor:?}");
                let before = loaded_before(&preset);
                let pair = mode == Some("preserve_proportions") && matches!(legs, Some("scaled_joints" | "joints")) && floor == Some("lift");
                assert_eq!(fitting::earlier_on_joints_floor(&preset.options), pair, "{what}");
                let restored = mapping_presets::restore_noted(preset, "rig");
                if pair {
                    assert!(before.is_none(), "{what}");
                    let restored = restored.unwrap_or_else(|e| panic!("{what}: {e}"));
                    assert!(restored.feet_way_changed, "{what}");
                    // The default Feet on the floor way, taken by a new preparation; every other choice as saved.
                    assert!(!restored.options.values.contains_key("fit_floor"), "{what}");
                    assert_eq!(fitting::mode(&restored.options).unwrap(), fitting::PRESERVE_PROPORTIONS);
                    let mut expected = loaded_before(&saved_preset(mode, legs, Some("ankles"))).unwrap();
                    expected.values.remove("fit_floor");
                    assert_eq!(serde_json::to_vec(&restored.options).unwrap(), serde_json::to_vec(&expected).unwrap(), "{what}");
                    changed += 1;
                    continue;
                }
                // Every other preset loads exactly as before, or is refused as before.
                match (before, restored) {
                    (Some(before), Ok(restored)) => {
                        assert!(!restored.feet_way_changed, "{what}");
                        assert_eq!(serde_json::to_vec(&restored.options).unwrap(), serde_json::to_vec(&before).unwrap(), "{what}");
                    }
                    (None, Err(_)) => {}
                    (before, restored) => panic!("{what}: before {before:?}, now {restored:?}"),
                }
            }
        }
    }
    assert_eq!(changed, 2);
    // Still refused: Shorten or lengthen the legs with the legs on the joints, another rig, an unknown way.
    let legs_floor = saved_preset(Some("preserve_proportions"), Some("joints"), Some("legs"));
    assert_eq!(mapping_presets::restore_noted(legs_floor, "rig").unwrap_err().to_string(), fitting::LEG_FLOOR_REFUSED);
    assert!(mapping_presets::restore_noted(saved_preset(Some("preserve_proportions"), Some("joints"), Some("lift")), "other rig").is_err());
    let mut unknown = saved_preset(Some("preserve_proportions"), Some("joints"), Some("lift"));
    unknown.options.values.insert("fit_leg_joints".into(), json!("knees"));
    assert!(!fitting::earlier_on_joints_floor(&unknown.options));
    assert!(mapping_presets::restore_noted(unknown, "rig").is_err());
    // `restore` gives the same choices.
    let pair = || saved_preset(Some("preserve_proportions"), Some("scaled_joints"), Some("lift"));
    assert_eq!(mapping_presets::restore(pair(), "rig").unwrap(), mapping_presets::restore_noted(pair(), "rig").unwrap().options);
}

#[test]
fn combinations_no_version_prepared_stay_refused() {
    for legs in ["scaled_joints", "joints"] {
        let legs_floor = stored(Some("preserve_proportions"), Some(legs), Some("legs"));
        assert!(fitting::check_unchanged(&legs_floor, &legs_floor).is_err());
        assert!(fitting::check_policy(&legs_floor, fitting::PROPORTIONS_POLICY).is_err());
    }
    let shins_alone = stored(Some("preserve_proportions"), Some("pelvis"), Some("shins"));
    assert!(fitting::check_unchanged(&shins_alone, &shins_alone).is_err());
    assert!(fitting::check_policy(&shins_alone, fitting::PROPORTIONS_POLICY).is_err());
    let unknown = stored(Some("preserve_proportions"), Some("joints"), Some("knees"));
    assert!(fitting::check_unchanged(&unknown, &unknown).is_err());
}

#[test]
fn shorten_the_shins_finds_a_knee_without_skin_by_its_joint_only_with_its_switch() {
    assert!(!fitting::KNEES_FROM_JOINTS, "the switch is off in this version");
    let worker = include_str!("../resources/blender/worker.py");
    // Told with every conversion; absent is off.
    assert!(worker.contains("knees_from_joints=bool(job.get('knees_from_joints',False)))"));
    // Off: only the rest maps of joints with skin are read, as before.
    assert!(worker.contains("joints=extra if knees_from_joints and extra is not None else {}"));
    assert!(worker.contains("table=maps if name in maps else joints if name in joints else None"));
    // The receipt says why the shins were left, and the note gives that reason, not the hips.
    assert!(worker.contains("if not knees:audit['reason']='no_knee'"));
    assert!(worker.contains("if audit['mode']=='shins' and audit.get('reason')=='no_knee':"));
    assert!(worker.contains("but Shorten the shins found no knee: the model\\'s knee joints carry no skin of their own."));
}

#[test]
fn thigh_skin_moves_onto_the_thigh_twist_joints_only_with_its_switch() {
    assert!(!fitting::THIGH_TWIST, "the switch is off in this version");
    let worker = include_str!("../resources/blender/worker.py");
    // Told with every conversion; absent is off, and a correction keeps its weights.
    assert!(worker.contains("thigh_plan = thigh_skin_plan(target, target_roles) if job.get('thigh_twist', False) and not job.get('correction',False) else []"));
    // Off: no plan, the weights and the receipt are as before.
    assert!(worker.contains("        if thigh_plan:\n"));
    assert!(worker.contains("**({'thigh_skinning':thigh_skin_audit} if job.get('thigh_twist', False) else {}),"));
    let skinning = include_str!("../resources/blender/arm_skinning.py");
    // Only a thigh with exactly two twist joints along it.
    assert!(skinning.contains("if len(helpers) != 2 or helpers[1][0]-helpers[0][0] < 1e-4:"));
    // Near the hip 0.9 of the thigh's weight goes to the first, then to the second, none at the knee.
    assert!(skinning.contains("first = .9 if t < .5 else min(.9, max(0., .9-(t-.5)*3.6))"));
    assert!(skinning.contains("second = 0. if t < .5 else ((t-.5)*2.4 if t < .75 else min(.6, max(0., .6-(t-.75)*2.4)))"));
    // Kept moving-part skin and the influence budget stay as they are.
    assert!(skinning.contains("if any(weight > 0 and (name in protected or mapping[name] in protected) for name, weight in row):"));
    assert!(skinning.contains("        if len(merged) > limit:\n            limited += bool(moved)\n            result.append(list(before.items()))"));
}

#[test]
fn hip_helper_skin_follows_the_thigh_only_when_chosen() {
    assert!(!fitting::hip_fixes(&PreparationOptions::default()).helpers, "a project that never chose it has it off");
    let worker = include_str!("../resources/blender/worker.py");
    // Told with every conversion; absent is off, and a correction keeps its weights.
    assert!(worker.contains("if job.get('hip_helpers', False) and mode=='rigged_humanoid' and not job.get('correction',False) else {})"));
    // Off: the skin is the model's own rows, so the weights and the receipt are as before.
    assert!(worker.contains("        skin=rows\n        if hip_plan:\n            skin,hip_audit=hip_helper_rows(rows,hip_plan,hip_full)\n"));
    // Helpers hung below a lower-body joint are named in the receipt only when there are any.
    assert!(worker.contains("    hip_full=hip_helper_full(hip_plan,parents,source_roles)\n"));
    assert!(worker.contains("'meshes':[],**({'full_share':sorted(hip_full)} if hip_full else {})}"));
    assert!(worker.contains("**({'hip_helper_skinning':hip_skin_audit} if job.get('hip_helpers', False) else {}),"));
    // Weights only: the rest shape is still made from the model's own rows.
    assert!(worker.contains("        vindex,names,ws=mx.flat_rows(rows)\n"));
    assert!(worker.contains("weights,stats=normalize_weights(skin,mapping,target_matrices,options.get('influence_limit',4))"));
    assert!(worker.contains("arm_skin_weights(skin,points,mapping,"));
    assert!(worker.contains("thigh_skin_weights(fitted_rows if skin_plan else skin,point_array,"));
    let skinning = include_str!("../resources/blender/arm_skinning.py");
    // A helper: no children, hung from the model's pelvis or from a lower-body joint (hung straight from the pelvis
    // and folded into the hero's pelvis; never deeper), folded into the hero's pelvis, not kept, near one thigh's joint
    // and on that thigh's side of the body's middle.
    assert!(skinning.contains("    lower = {name for name, parent in parents.items() if parent == pelvis and mapping.get(name) == hero_pelvis}\n"));
    assert!(skinning.contains("if ((parent != pelvis and parent not in lower) or name in with_children or name in kept or name not in points\n                or mapping.get(name) != hero_pelvis):"));
    // Hung from the pelvis: within HIP_HELPER_REACH, as before. Hung from a lower-body joint: only at the thigh's joint,
    // within HIP_HELPER_NEAR, so a buttock or skirt joint near the hip is not taken.
    assert!(skinning.contains("        reach = HIP_HELPER_REACH if parent == pelvis else HIP_HELPER_NEAR\n"));
    assert!(skinning.contains("if np.linalg.norm(at-joint) <= reach*length and float((at-middle)@out) >= .5*half2:"));
    assert!(skinning.contains("HIP_HELPER_NEAR = .05\n"));
    assert!(skinning.contains("HIP_HELPER_SHARE = .5\n"));
    assert!(skinning.contains("HIP_HELPER_REACH = .35\n"));
    // Half of the helper's weight moves to its thigh; the total is unchanged.
    // A helper hung from a lower-body joint gives all of it, and keeps no empty entry of its own.
    assert!(skinning.contains("    return {name for name in plan if parents.get(name) != pelvis}\n"));
    assert!(skinning.contains("            if name in plan and weight > 0 and name in full:\n                moved.append((plan[name], weight))\n            elif name in plan and weight > 0:\n"));
    assert!(skinning.contains("moved.append((name, weight*(1.-HIP_HELPER_SHARE)))\n                moved.append((plan[name], weight*HIP_HELPER_SHARE))"));
}

#[test]
fn hip_blend_widens_the_thigh_share_at_the_hip_only_when_chosen() {
    assert!(!fitting::hip_fixes(&PreparationOptions::default()).blend, "a project that never chose it has it off");
    let worker = include_str!("../resources/blender/worker.py");
    // Told with every conversion; absent is off, and a correction keeps its weights.
    assert!(worker.contains("if job.get('hip_blend', False) and mode=='rigged_humanoid' and not job.get('correction',False) else [])"));
    // Off: the plan is empty, so the skin, the weights and the receipt are as before.
    assert!(worker.contains("        if hip_blend:\n            # The thigh's share at the hip is widened on the skin's weights; the rest shape above keeps the model's own rows.\n            skin,blend_audit=hip_blend_rows(skin,point_array,mapping,hip_blend,options.get('influence_limit',4),kept_skin)\n            weights,stats=normalize_weights(skin,mapping,target_matrices,options.get('influence_limit',4))\n"));
    assert!(worker.contains("**({'hip_blend_skinning':hip_blend_audit} if job.get('hip_blend', False) else {}),"));
    // Weights only: the rest shape is made from the model's own rows before the blend, and the arm and
    // thigh twist steps take the blended skin.
    let rest = worker.find("        vindex,names,ws=mx.flat_rows(rows)\n").expect("rest shape from the model's rows");
    let blend = worker.find("skin,blend_audit=hip_blend_rows(").expect("hip blend");
    let arm = worker.find("arm_skin_weights(skin,points,mapping,").expect("arm skinning");
    assert!(rest < blend && blend < arm);
    assert!(worker.contains("thigh_skin_weights(fitted_rows if skin_plan else skin,point_array,"));
    let skinning = include_str!("../resources/blender/arm_skinning.py");
    // The shares by height above the hip joint (thigh lengths), the fade toward the middle and the reach.
    assert!(skinning.contains("HIP_BLEND_SHARES = ((-.45, .9), (-.2, .75), (0., .45), (.12, .15), (.2, 0.))\n"));
    assert!(skinning.contains("HIP_BLEND_MIDDLE = (-.9, -.4)\n"));
    assert!(skinning.contains("HIP_BLEND_REACH = .6\n"));
    // A vertex below the knee is not near the thigh and keeps its row.
    assert!(skinning.contains("if along > segment['length']:\n                continue  # below the knee is not near the thigh\n"));
    // Only a vertex held by the pelvis and that thigh alone; a share is never lowered; kept parts and the
    // influence limit keep the row; the total is unchanged.
    assert!(skinning.contains("if held+thigh <= 0 or held+thigh < .98*total:"));
    assert!(skinning.contains("add = min(held, (want-thigh/(held+thigh))*(held+thigh))\n            if add <= 1e-12:\n                continue"));
    assert!(skinning.contains("if any(weight > 0 and (name in protected or mapping[name] in protected) for name, weight in row):\n            kept_parts += 1"));
    assert!(skinning.contains("if len({mapping[n] for n in moved}) > limit:"));
    assert!(skinning.contains("raise ValueError('Hip blend skinning changed total vertex influence.')"));
    // The model's thigh bone must be the one mapped to the hero's thigh.
    assert!(skinning.contains("if thigh not in bones or shin not in bones or own is None or mapping.get(own) != thigh:"));
}

/// Smoother hips is ticked by the page for a model new to its project; a project
/// or a mapping preset saved before has no hip choice stored and keeps all three
/// fixes off: it hands over, loads and prepares exactly as before. An unticked
/// box is stored as false, which is off in the same way.
#[test]
fn hip_fixes_not_stored_stay_off_in_projects_and_presets_saved_before() {
    let none = fitting::HipFixes::default();
    for mode in [None, Some("match_target"), Some("preserve_proportions")] {
        let before = stored(mode, Some("pelvis"), Some("ankles"));
        assert_eq!(fitting::hip_fixes(&before), none, "{mode:?}");
        // The same choices with the box unticked (stored false) are the same fit: no new preparation is asked for.
        let mut unticked = before.clone();
        for key in [fitting::HIP_HELPERS, fitting::HIP_BLEND, fitting::HIP_PUSH] { unticked.values.insert(key.into(), json!(false)); }
        assert_eq!(fitting::hip_fixes(&unticked), none);
        fitting::check_unchanged(&before, &unticked).unwrap();
        fitting::check_unchanged(&unticked, &before).unwrap();
        // A preset saved before loads without a hip choice: none is added.
        let restored = mapping_presets::restore(saved_preset(mode, Some("pelvis"), Some("ankles")), "rig").unwrap();
        for key in [fitting::HIP_HELPERS, fitting::HIP_BLEND, fitting::HIP_PUSH] { assert!(!restored.values.contains_key(key), "{key}"); }
        assert_eq!(fitting::hip_fixes(&restored), none);
    }
    // A preset saved with the box unticked keeps it unticked, one saved ticked keeps it ticked.
    for value in [false, true] {
        let mut preset = saved_preset(Some("preserve_proportions"), Some("pelvis"), Some("ankles"));
        for key in [fitting::HIP_HELPERS, fitting::HIP_BLEND, fitting::HIP_PUSH] { preset.options.values.insert(key.into(), json!(value)); }
        let restored = mapping_presets::restore(preset, "rig").unwrap();
        for key in [fitting::HIP_HELPERS, fitting::HIP_BLEND, fitting::HIP_PUSH] { assert_eq!(restored.values[key], json!(value), "{key}"); }
        assert_eq!(fitting::hip_fixes(&restored), fitting::HipFixes { helpers: value, blend: value, push: value });
    }
}
