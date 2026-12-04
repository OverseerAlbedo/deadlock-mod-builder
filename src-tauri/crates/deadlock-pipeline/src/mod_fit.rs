//! Whether a mod fits in one mod file (`deadlock_vpk::MAX_ARCHIVE_BYTES`, 2 GiB),
//! checked as early as the size can be known: from the pictures' headers
//! before the materials are compiled, and from the compiled files before they
//! are packed. The message says what takes the space and what to do.
use deadlock_core::{CancellationToken, Result};
use deadlock_materials::TextureFloor;
use std::path::Path;

/// The words every "too large" message holds (the help rule matches them).
pub const TOO_LARGE: &str = "would not fit in one mod file, which holds at most 2 GiB";
/// What a person can do, the same in both messages.
pub const SMALLER: &str = "Use smaller copies of the largest pictures (an image editor can save a copy at half the width and height; materials that use the same picture share it), then build again.";

fn gib(bytes: u64) -> String {
    format!("{:.2} GiB", bytes as f64 / (1u64 << 30) as f64)
}
fn mib(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1 << 20))
}
/// A material's name as the Materials list shows it (its file name).
fn material_name(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".vmat").unwrap_or(name)
}

/// The message when the pictures alone (at least) exceed one mod file, else None.
pub fn before_compiling(floor: &TextureFloor) -> Option<String> {
    if floor.bytes <= deadlock_vpk::MAX_ARCHIVE_BYTES {
        return None;
    }
    let largest = floor
        .pictures
        .iter()
        .take(3)
        .map(|p| {
            let mut names: Vec<&str> = p.materials.iter().take(3).map(|m| material_name(m)).collect();
            if p.materials.len() > 3 {
                names.push("…");
            }
            let used = if p.materials.len() == 1 { "used by 1 material".to_owned() } else { format!("used by {} materials", p.materials.len()) };
            format!("{} × {}, at least {}, {used}: {}", p.width, p.height, mib(p.bytes), names.join(", "))
        })
        .collect::<Vec<_>>()
        .join("; ");
    Some(format!(
        "The mod {TOO_LARGE}: its {} pictures alone take at least {} once compiled, before the model is added. The largest: {largest}. {SMALLER}",
        floor.pictures.len(),
        gib(floor.bytes)
    ))
}

/// The message when the compiled files to pack exceed one mod file, else None.
/// `files` are paths inside `stage`.
pub fn before_packing<'a>(stage: &Path, files: impl IntoIterator<Item = &'a String>, cancel: &CancellationToken) -> Result<Option<String>> {
    let mut sizes = Vec::new();
    let mut total = 0u64;
    for file in files {
        cancel.check()?;
        let size = deadlock_core::safety::inside(stage, file)?
            .metadata()
            .map_err(|e| deadlock_core::CoreError::io("Inspect package file", e))?
            .len();
        total += size;
        sizes.push((size, file.as_str()));
    }
    if total <= deadlock_vpk::MAX_ARCHIVE_BYTES {
        return Ok(None);
    }
    sizes.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    let textures: u64 = sizes.iter().filter(|(_, f)| f.ends_with(".vtex_c")).map(|(s, _)| s).sum();
    let largest = sizes.iter().take(3).map(|(size, file)| format!("{} ({})", file.rsplit('/').next().unwrap_or(file), mib(*size))).collect::<Vec<_>>().join(", ");
    Ok(Some(format!(
        "The mod {TOO_LARGE}: its {} files take {}, of which compiled pictures {}. The largest: {largest}. {SMALLER}",
        sizes.len(),
        gib(total),
        gib(textures)
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadlock_materials::PictureFloor;
    fn picture(path: &str, side: u32, materials: &[&str]) -> PictureFloor {
        PictureFloor {
            path: path.into(),
            parameter: "TextureColor1".into(),
            width: side,
            height: side,
            bytes: deadlock_materials::least_compiled_bytes("TextureColor1", side, side),
            materials: materials.iter().map(|m| format!("models/heroes_staging/haze/materials/prepared/{m}.vmat")).collect(),
        }
    }
    #[test]
    fn pictures_that_fit_say_nothing_and_too_many_say_which_and_what_to_do() {
        let big = |n: usize| {
            let pictures: Vec<PictureFloor> = (0..n).map(|i| picture(&format!("models/x/textures/builder/{i:016x}.png"), 8192, &["body_1", "hair_2", "skirt_3", "shoe_4"])).collect();
            TextureFloor { bytes: pictures.iter().map(|p| p.bytes).sum(), pictures }
        };
        // At least 32 MB each: 63 pictures of 8192 × 8192 may fit; 70 cannot.
        assert_eq!(before_compiling(&big(63)), None);
        let message = before_compiling(&big(70)).unwrap();
        assert!(message.starts_with(&format!("The mod {TOO_LARGE}: its 70 pictures alone take at least 2.19 GiB")), "{message}");
        assert!(message.contains("The largest: 8192 × 8192, at least 32 MB, used by 4 materials: body_1, hair_2, skirt_3, …;"), "{message}");
        assert!(!message.contains(".png"), "the staged name means nothing to a person: {message}");
        assert!(message.ends_with(SMALLER), "{message}");
        assert_eq!(before_compiling(&TextureFloor::default()), None);
    }
    #[test]
    fn compiled_files_over_the_limit_name_the_largest() {
        let temp = tempfile::tempdir().unwrap();
        let file = |name: &str, size: u64| {
            let path = temp.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::File::create(&path).unwrap().set_len(size).unwrap();
            name.to_owned()
        };
        let cancel = CancellationToken::new();
        let small = vec![file("models/a.vmdl_c", 1 << 20), file("t/a.vtex_c", 1 << 30)];
        assert_eq!(before_packing(temp.path(), &small, &cancel).unwrap(), None);
        let large = [small, vec![file("t/b.vtex_c", 1 << 30)]].concat();
        let message = before_packing(temp.path(), &large, &cancel).unwrap().unwrap();
        assert!(message.starts_with(&format!("The mod {TOO_LARGE}: its 3 files take 2.00 GiB, of which compiled pictures 2.00 GiB. The largest: a.vtex_c (1024 MB), b.vtex_c (1024 MB), a.vmdl_c (1 MB).")), "{message}");
    }
}
