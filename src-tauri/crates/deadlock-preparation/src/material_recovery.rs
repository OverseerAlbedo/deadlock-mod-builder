//! Read-only image recovery for already prepared projects. A content-keyed cache
//! avoids reopening Blender on each material review and works without Blender
//! once the images are recovered. Geometry and DMX files are never rewritten.
use crate::{
    blender::{self, BlenderBridge, Request, SCRIPTS},
    invalid, path_text, Result,
};
use deadlock_core::{safety, CancellationToken};
use deadlock_project::{asset_paths, MaterialChoices};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialRecovery {
    pub status: String,
    pub materials: BTreeMap<String, MaterialChoices>,
    #[serde(default)]
    pub warnings: Vec<String>,
}
/// What a kept recovery was made from: the model, and every script that Blender runs it with (the worker imports nearly
/// all of them). Another key is another folder, so Blender recovers anew.
fn key(source_hash: &str, hero_root: &str, scripts: &[(&str, &[u8])]) -> String {
    let mut digest = Sha256::new();
    digest.update(source_hash.as_bytes());
    digest.update(hero_root.as_bytes());
    for (_, bytes) in scripts {
        digest.update(bytes);
    }
    format!("{:x}", digest.finalize())
}
fn cached_images_exist(value: &MaterialRecovery, destination: &Path) -> bool {
    value.status == "ok"
        && value.materials.values().all(|material| {
            let chosen = material.textures.iter().flat_map(|m| m.values());
            let candidates = material
                .candidates
                .iter()
                .flat_map(|m| m.values())
                .flatten();
            chosen.chain(candidates).all(|p| {
                let p = Path::new(p);
                !p.as_os_str().is_empty()
                    && p.starts_with(destination.join("textures"))
                    && p.is_file()
            })
        })
}
pub fn recover(
    bridge: &BlenderBridge,
    source: &Path,
    hero_root: &str,
    cache_root: &Path,
    cancel: &CancellationToken,
) -> Result<MaterialRecovery> {
    cancel.check()?;
    let source = asset_paths::resolve(source)?;
    let source_hash = safety::digest_with_cancel(&source, cancel)?;
    let key = key(&source_hash, hero_root, &SCRIPTS);
    let destination = asset_paths::resolve(&cache_root.join(&key[..28]))?;
    let receipt = destination.join("blender-result.json");
    if let Ok(bytes) = fs::read(&receipt) {
        if let Ok(cached) = serde_json::from_slice::<MaterialRecovery>(&bytes) {
            if cached_images_exist(&cached, &destination) {
                return Ok(cached);
            }
        }
    }
    blender::validate(&bridge.executable, bridge.executor.as_ref())?;
    let recovered: MaterialRecovery = bridge.execute(
        &Request::RecoverMaterials {
            source: path_text(&source)?,
            hero_root: hero_root.into(),
        },
        &destination,
    )?;
    if safety::digest_with_cancel(&source, cancel)? != source_hash {
        return Err(invalid(
            "Prepared Blender file changed during texture analysis. Analyze materials again.",
        ));
    }
    if !cached_images_exist(&recovered, &destination) {
        return Err(invalid(
            "Recovered material images are missing or outside the texture workspace.",
        ));
    }
    Ok(recovered)
}

#[cfg(test)]
#[path = "../tests/staged_imports/mod.rs"]
mod staged_imports;
#[cfg(test)]
mod tests {
    use super::*;

    /// Every module that decides what is recovered is part of the key, also one that another module imports.
    #[test]
    fn every_module_the_recovery_imports_is_part_of_its_key() {
        let scripts: Vec<_> = SCRIPTS.iter().filter(|(name, _)| name.ends_with(".py")).map(|(name, bytes)| (name.to_string(), String::from_utf8(bytes.to_vec()).unwrap())).collect();
        let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/blender");
        assert_eq!(staged_imports::missing(&scripts, &modules), [""; 0]);
    }
    /// A changed script makes another key: what the earlier one recovered is not used again.
    #[test]
    fn a_change_of_any_script_of_the_recovery_makes_another_key() {
        let now = key("model", "models/test", &SCRIPTS);
        for name in ["worker.py", "material_textures.py", "staged_images.py", "readable_names.py", "cjk_readings.txt"] {
            let changed: Vec<(&str, &[u8])> = SCRIPTS.iter().map(|&(script, bytes)| (script, if script == name { b"changed" } else { bytes })).collect();
            assert_ne!(key("model", "models/test", &changed), now, "{name}");
        }
    }
}
