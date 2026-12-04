//! A project prepared with an earlier version keeps its Model fitting choices:
//! every combination that version could store and prepare still passes the
//! handoff checks, though a new preparation may no longer offer it.
use deadlock_preparation::fitting;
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
        // A new preparation does not offer it.
        assert_eq!(fitting::mode(&prepared).unwrap_err().to_string(), fitting::LEG_FLOOR_REFUSED);
    }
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
