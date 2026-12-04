//! The store of an app's own file (`items-store`, `map-textures-store` in the
//! state folder): files kept by content, named `<sha256><extension>`.

use std::collections::BTreeSet;
use std::path::Path;

/// Drops every stored file with `extension` that `named` (file names) does not name.
pub fn prune(folder: &Path, extension: &str, named: &BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(extension) && !named.contains(&name) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn prune_keeps_what_is_named_and_other_kinds() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a.png", "b.png", "c.vtex_c"] {
            std::fs::write(dir.path().join(name), b"x").unwrap();
        }
        super::prune(dir.path(), ".png", &["a.png".to_owned()].into_iter().collect());
        assert!(dir.path().join("a.png").is_file());
        assert!(!dir.path().join("b.png").exists());
        assert!(dir.path().join("c.vtex_c").is_file());
    }
}
