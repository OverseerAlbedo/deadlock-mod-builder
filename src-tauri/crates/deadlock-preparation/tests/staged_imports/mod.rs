//! The local modules that Blender scripts import. Blender finds one only when it
//! is staged in the folder of the script it runs.
use std::{collections::BTreeSet, fs, path::Path};

/// Every import in `scripts` (name, text) of a module of our own that is not
/// one of them, as "script imports module". Our own modules are the files of
/// `modules`; a module an import names that is not there is Blender's or Python's.
pub fn missing(scripts: &[(String, String)], modules: &Path) -> Vec<String> {
    let own: BTreeSet<String> = fs::read_dir(modules).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter_map(|name| name.strip_suffix(".py").map(str::to_owned)).collect();
    assert!(own.contains("refusals") && own.len() > 20, "{own:?}");
    let mut missing = vec![];
    for (name, text) in scripts {
        for module in text.lines().flat_map(imported) {
            if own.contains(module) && !scripts.iter().any(|(staged, _)| staged.strip_suffix(".py") == Some(module)) {
                missing.push(format!("{name} imports {module}"));
            }
        }
    }
    missing
}
/// The modules one line imports: `from a import b`, `import a, b as c`, also after a `:` or `;`.
fn imported(line: &str) -> Vec<&str> {
    let code = line.split('#').next().unwrap();
    code.split([':', ';']).flat_map(|part| {
        let part = part.trim();
        if let Some((module, _)) = part.strip_prefix("from ").and_then(|rest| rest.split_once(" import ")) {
            return vec![module.trim()];
        }
        part.strip_prefix("import ").map_or_else(Vec::new, |names| names.split(',').filter_map(|name| name.split_whitespace().next()).collect())
    }).collect()
}
/// The scripts that stand in a folder.
#[allow(dead_code)]
pub fn staged(folder: &Path) -> Vec<(String, String)> {
    let mut scripts: Vec<_> = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).filter(|path| path.extension().is_some_and(|e| e == "py"))
        .map(|path| (path.file_name().unwrap().to_str().unwrap().to_owned(), fs::read_to_string(&path).unwrap())).collect();
    scripts.sort();
    assert!(!scripts.is_empty());
    scripts
}
#[test]
fn an_import_is_read_in_each_way_a_script_writes_it() {
    for (line, modules) in [
        ("from refusals import Refused", vec!["refusals"]),
        ("    import mesh_export as mx, staged_images", vec!["mesh_export", "staged_images"]),
        ("try: import mmd_source  # import worker", vec!["mmd_source"]),
        ("import sys; from worker import main", vec!["sys", "worker"]),
        ("    from the pelvis: the import of a rig", vec![]),
    ] {
        assert_eq!(imported(line), modules, "{line}");
    }
}
