//! The bones of each kept moving part, for the ticks of the Moving parts tab
//! (`service::kept_part_bones`): read from the saved preparation, so they are
//! there even when Analyze stops on one of them.
use deadlock_preparation::service::{kept_part_bones, PartBone, PartBones};
use deadlock_project::Project;
use serde_json::json;
use std::fs;

fn bone(name: &str, parent: Option<&str>) -> serde_json::Value {
    json!({"name": name, "parent": parent, "position": [0., 0., 0.]})
}
fn row(name: &str, parent: Option<&str>) -> PartBone {
    PartBone { name: name.into(), parent: parent.map(String::from) }
}
/// A saved preparation: a strand of four bones with a side piece on its second
/// bone, and a breast of one bone.
fn prepared(dir: &std::path::Path, kept: bool) -> Project {
    let bones = vec![
        bone("Hips", None), bone("Head", Some("Hips")),
        bone("hair_0", Some("Head")), bone("hair_1", Some("hair_0")), bone("bow", Some("hair_1")),
        bone("hair_2", Some("hair_1")), bone("hair_3", Some("hair_2")),
        bone("breast_L", Some("Hips")),
    ];
    fs::write(dir.join("analysis.json"), json!({"analysis": {"bones": bones}}).to_string()).unwrap();
    let mut receipt = json!({"analysis_path": "analysis.json"});
    if kept {
        receipt["preserved_physics_bones"] = json!({"policy": "p", "new_physics": false, "in_game_motion_tested": false, "exported_bones": {},
            "groups": [
                {"root": "hair_0", "source_anchor": "Head", "target_anchor": "head", "source_bones": ["hair_0", "hair_1", "bow", "hair_2", "hair_3"], "weighted_bones": ["hair_0"]},
                {"root": "breast_L", "source_anchor": "Hips", "target_anchor": "pelvis", "source_bones": ["breast_L"], "weighted_bones": ["breast_L"]}]});
    }
    fs::write(dir.join("receipt.json"), receipt.to_string()).unwrap();
    let mut p = Project::default();
    p.preparation_report = dir.join("receipt.json").to_string_lossy().into_owned();
    p
}
#[test]
fn each_kept_part_lists_its_bones_parent_first_with_the_bone_each_hangs_from() {
    let dir = tempfile::tempdir().unwrap();
    let parts = kept_part_bones(&prepared(dir.path(), true)).unwrap();
    assert_eq!(parts, vec![
        PartBones { root: "hair_0".into(), bones: vec![row("hair_0", None), row("hair_1", Some("hair_0")), row("bow", Some("hair_1")), row("hair_2", Some("hair_1")), row("hair_3", Some("hair_2"))] },
        PartBones { root: "breast_L".into(), bones: vec![row("breast_L", None)] },
    ]);
}
/// A model prepared without kept bones, or not prepared, has no parts to list.
#[test]
fn nothing_to_list_without_kept_bones() {
    let dir = tempfile::tempdir().unwrap();
    assert!(kept_part_bones(&prepared(dir.path(), false)).unwrap().is_empty());
    assert!(kept_part_bones(&Project::default()).unwrap().is_empty());
}
