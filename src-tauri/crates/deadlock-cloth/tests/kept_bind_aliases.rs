//! Kept source bones next to the hero's restored cloth: the compiler writes the
//! hero's `$`-named cloth bones as `_name` and stores the kept bones' model
//! locals slightly off. The kept-bind repair must still take the animation
//! rest values before the alias repair checks the kept bones.
use deadlock_cloth::{restore, validate_motion};
use deadlock_resource::{binary, container, Kind, Value};
use deadlock_skeleton::extensions::SourceBinding;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::PathBuf};

fn fixture(name: &str) -> Vec<u8> {
    fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)).unwrap()
}
fn edit(raw: &[u8], blocks: &[&str], mut mutate: impl FnMut(&str, &mut Value)) -> Vec<u8> {
    let layout = container::layout(raw).unwrap();
    let mut changes = BTreeMap::new();
    for (i, b) in layout.blocks.iter().enumerate() {
        if !blocks.contains(&b.name.as_str()) {
            continue;
        }
        let mut doc = binary::decode(container::payload(raw, b).unwrap()).unwrap();
        mutate(&b.name, &mut doc.root);
        changes.insert(i, binary::encode(&doc.root, doc.format_guid).unwrap());
    }
    container::rebuild_ordinals(raw, &changes).unwrap()
}
fn rename(v: &mut Value, from: &str, to: &str) {
    match &mut v.kind {
        Kind::String(s) if s == from => *s = to.into(),
        Kind::Array(rows) => rows.iter_mut().for_each(|v| rename(v, from, to)),
        Kind::Object(rows) => rows.iter_mut().for_each(|(_, v)| rename(v, from, to)),
        _ => (),
    }
}
fn array(v: &mut Value) -> &mut Vec<Value> {
    let Kind::Array(a) = &mut v.kind else { panic!("array required") };
    a
}
/// The candidate with the kept tip bone's model-skeleton local moved 0.002 in
/// (its animation rest value stays exact), optionally with the hero's cloth
/// bones under the compiler's `_` spelling.
fn candidate(respelled: bool) -> Vec<u8> {
    let mut raw = fixture("extended-candidate.vmdl_c");
    let names = binary::decode(container::payload(&raw, container::unique(&container::layout(&raw).unwrap().blocks, "DATA").unwrap()).unwrap()).unwrap();
    let names: Vec<String> = names.root.get("m_modelSkeleton").unwrap().get("m_boneName").unwrap().array().unwrap().iter().map(|v| v.string().unwrap().to_owned()).collect();
    let tip = names.iter().position(|n| n == "custom_skirt_tip").unwrap();
    raw = edit(&raw, &["DATA"], |_, d| {
        let sk = d.get_mut("m_modelSkeleton").unwrap();
        let p = &mut array(sk.get_mut("m_bonePosParent").unwrap())[tip];
        let y = array(p)[1].number().unwrap();
        array(p)[1].kind = Kind::F64(y + 0.002);
    });
    if respelled {
        for name in ["$cloth_a", "$cloth_b"] {
            let exported = name.replace('$', "_");
            raw = edit(&raw, &["DATA", "MDAT", "AGRP", "CTRL"], |_, v| rename(v, name, &exported));
        }
    }
    raw
}
fn inputs() -> (Vec<u8>, SourceBinding) {
    let original = fixture("extended-original.vmdl_c");
    let mut source: SourceBinding = serde_json::from_slice(&fixture("extended-source.json")).unwrap();
    source.original_sha256 = format!("{:x}", Sha256::digest(&original));
    (original, source)
}

/// Moves the named bone's animation rest position (`m_pos` beside its `m_name`).
fn move_rest(v: &mut Value, name: &str, by: f64) {
    match &mut v.kind {
        Kind::Object(rows) => {
            if rows.iter().any(|(k, v)| k == "m_name" && v.string().ok() == Some(name)) {
                if let Some((_, pos)) = rows.iter_mut().find(|(k, _)| k == "m_pos") {
                    let y = array(pos)[1].number().unwrap();
                    array(pos)[1].kind = Kind::F64(y + by);
                }
            }
            rows.iter_mut().for_each(|(_, v)| move_rest(v, name, by));
        }
        Kind::Array(rows) => rows.iter_mut().for_each(|v| move_rest(v, name, by)),
        _ => (),
    }
}

#[test]
fn a_kept_bone_the_repair_cannot_correct_says_why_the_repair_did_not_run() {
    let (original, source) = inputs();
    // The animation rest table is off as well, so it is no evidence for the repair.
    let candidate = edit(&candidate(false), &["AGRP"], |_, v| move_rest(v, "custom_skirt_tip", 0.002));
    let error = restore(&original, &candidate, Some(&source)).unwrap_err().to_string();
    assert!(error.contains("came out of the model compiler slightly away from where it was prepared"), "{error}");
    assert!(error.contains("The kept-bone repair did not run:"), "{error}");
}

#[test]
fn kept_bones_are_repaired_when_the_compiler_respells_the_heros_cloth_bones() {
    let (original, source) = inputs();
    for respelled in [false, true] {
        let candidate = candidate(respelled);
        let (fixed, receipt) = restore(&original, &candidate, Some(&source)).unwrap_or_else(|e| panic!("respelled {respelled}: {e}"));
        let repair = receipt.kept_bind_repair.expect("kept bones reconciled");
        assert_eq!(repair.corrected_bones, ["custom_skirt_tip"], "respelled {respelled}");
        assert!((repair.max_position_component_correction_inches - 0.002).abs() < 1e-6);
        assert_eq!(receipt.bone_name_restoration.is_some(), respelled);
        assert!(validate_motion(&original, &fixed, Some(&source)).unwrap().passed);
    }
}
