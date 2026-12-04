//! Every label the mapping assistance gives a bone ("pelvis", "upperarm L",
//! "Left thumb") is in the table of labels Joint matches translates
//! (`BONE_LABELS` in `src/preparation/mapping.ts`), so a new label cannot stay
//! English in another interface language by accident.
use deadlock_preparation::{algorithms::Bone, automap};
use deadlock_project::PreparationOptions;
use serde_json::Value;

const MAPPING_TS: &str = include_str!("../../../../src/preparation/mapping.ts");

#[test]
fn every_label_the_mapping_assistance_gives_is_in_the_page_table() {
    let labels = automap::bone_labels();
    assert_eq!(labels.len(), 27, "{labels:?}");
    let missing: Vec<_> = labels.iter().filter(|label| !MAPPING_TS.contains(&format!("mc('bone label','{label}')"))).collect();
    assert!(missing.is_empty(), "BONE_LABELS in src/preparation/mapping.ts lacks {missing:?}");

    // A real suggestion (body roles and five fingers per hand) gives only labels of that list.
    let v: Value = serde_json::from_str(include_str!("fixtures/arm-deformation.json")).unwrap();
    let source: Vec<Bone> = serde_json::from_value(v["source"].clone()).unwrap();
    let weighted: Vec<String> = serde_json::from_value(v["weighted"].clone()).unwrap();
    let target: Vec<Bone> = serde_json::from_value(v["target"].clone()).unwrap();
    let result = automap::suggest(&source, &weighted, &target, &PreparationOptions::default()).unwrap();
    let given = result.assistance.unwrap().labels;
    for expected in ["pelvis", "upperarm R", "Left thumb", "Right pinky"] {
        assert!(given.values().any(|label| label == expected), "no bone labelled {expected}: {given:?}");
    }
    for label in given.values() {
        assert!(labels.contains(label), "{label} is not in automap::bone_labels()");
    }

    // Every place that writes a label builds it with `role_label` or `finger_label`, the two
    // `bone_labels` lists; a new kind of label has to be added there (and to the page's table).
    let code: String = include_str!("../src/automap.rs").split_whitespace().collect();
    let sites: Vec<&str> = code.split(".labels.insert(").skip(1).collect();
    assert!(!sites.is_empty());
    for site in sites {
        let call = &site[..site.find(");").unwrap()];
        assert!(call.contains("role_label(") || call.contains("finger_label("), "a label written another way: {call}");
    }
}
