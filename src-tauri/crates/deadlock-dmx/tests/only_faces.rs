use deadlock_dmx::Dmx;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

/// The face sets of a file with their `faces` lists.
fn face_sets(dmx: &Dmx) -> BTreeMap<usize, Vec<i32>> {
    dmx.elements
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == "DmeFaceSet")
        .map(|(i, e)| (i, dmx.integer_values(e.get("faces").unwrap()).unwrap()))
        .collect()
}

#[test]
fn a_cut_keeps_only_the_chosen_polygons_and_every_vertex() {
    let source = Dmx::load(&fixture("split-v9.dmx")).unwrap();
    let sets = face_sets(&source);
    assert_eq!(source.geometry_counts().unwrap().meshes[0].polygons, 2);
    // The first polygon of the first face set; every other polygon goes.
    let (&element, faces) = sets.iter().next().expect("a face set");
    let first: Vec<i32> = faces.iter().take_while(|c| **c >= 0).copied().chain([-1]).collect();
    let cut = Dmx::parse(source.only_faces(&BTreeMap::from([(element, first.clone())])).unwrap()).unwrap();
    let counts = cut.geometry_counts().unwrap();
    assert_eq!(counts.meshes[0].polygons, 1);
    assert_eq!(counts.meshes[0].vertices, source.geometry_counts().unwrap().meshes[0].vertices, "vertices stay");
    assert_eq!(face_sets(&cut).into_values().collect::<Vec<_>>(), vec![first]);
    // Unchanged lists give the same bytes.
    assert_eq!(source.only_faces(&sets).unwrap(), source.bytes());
}

#[test]
fn face_sets_left_out_take_their_materials_with_them() {
    let source = Dmx::load(&fixture("split-v9.dmx")).unwrap();
    let materials = |d: &Dmx| d.elements.iter().filter(|e| e.kind == "DmeMaterial").count();
    let cut = Dmx::parse(source.only_faces(&BTreeMap::new()).unwrap()).unwrap();
    assert_eq!(face_sets(&cut).len(), 0);
    assert_eq!(cut.geometry_counts().unwrap().meshes[0].polygons, 0);
    assert!(materials(&source) > 0 && materials(&cut) == 0);
    // Only face sets can be cut.
    let mesh = source.elements.iter().position(|e| e.kind == "DmeMesh").unwrap();
    assert!(source.only_faces(&BTreeMap::from([(mesh, vec![0, 1, 2, -1])])).is_err());
}
