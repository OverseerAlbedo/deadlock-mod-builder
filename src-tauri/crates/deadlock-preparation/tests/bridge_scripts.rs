//! The folder of scripts the bridge writes for Blender.
mod staged_imports;

#[test]
fn every_module_a_bridge_script_imports_is_staged_with_it() {
    let folder = tempfile::tempdir().unwrap();
    deadlock_preparation::blender::install_scripts(folder.path()).unwrap();
    let modules = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/blender");
    assert_eq!(staged_imports::missing(&staged_imports::staged(folder.path()), &modules), [""; 0]);
}
