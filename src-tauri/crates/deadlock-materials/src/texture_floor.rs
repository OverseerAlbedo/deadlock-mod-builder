//! The least the materials' pictures take in the mod once compiled, read from
//! the pictures' headers before anything is compiled, so a mod that cannot fit
//! in one mod file stops before the long compile.
use crate::*;
use std::collections::{BTreeMap, BTreeSet};

/// One picture as the compiler will use it (one parameter), and the materials using it so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureFloor {
    pub path: String,
    pub parameter: String,
    pub width: u32,
    pub height: u32,
    /// The least bytes its compiled texture takes.
    pub bytes: u64,
    pub materials: Vec<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextureFloor {
    pub bytes: u64,
    /// Largest first.
    pub pictures: Vec<PictureFloor>,
}

/// Bytes of 4 × 4 blocks of `block` bytes covering `width` × `height`.
fn blocks(width: u32, height: u32, block: u64) -> u64 {
    u64::from(width.div_ceil(4)) * u64::from(height.div_ceil(4)) * block
}
/// The least a compiled texture of this size takes, whatever its parameter:
/// the smallest block format (8 bytes per 4 × 4 block) without mip levels, so
/// the sum never exceeds what any supported compiler makes. Reduced CSDK 13
/// makes a base color or a normal map as BC7 with every mip level, about 2.7
/// times this (a 1024 × 1024 base color: 1,400,244 bytes against 524,288).
pub fn least_compiled_bytes(_parameter: &str, width: u32, height: u32) -> u64 {
    blocks(width.max(1), height.max(1), 8)
}

fn image_reference(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    [".png", ".tga", ".jpg", ".jpeg", ".tif", ".tiff", ".exr"].iter().any(|e| lower.ends_with(e))
}

/// Every picture the given materials (paths inside `content`) use, each
/// picture and parameter once, with the least its compiled texture takes.
/// What cannot be read (a material that is not a flat layer, a picture
/// without a readable header) is left out, so the total stays a lower bound.
pub fn compiled_texture_floor(content: &Path, materials: &[String], cancel: &CancellationToken) -> Result<TextureFloor> {
    let mut used: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for material in materials {
        cancel.check()?;
        let Ok(path) = inside(content, material) else { continue };
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let Ok((params, _)) = crate::appearance::layer(&text) else { continue };
        for (parameter, token) in params {
            if !parameter.starts_with("Texture") || !image_reference(&token.value) {
                continue;
            }
            let Ok(relative) = safety::relative_asset(&token.value.replace('\\', "/")) else { continue };
            used.entry((relative, parameter)).or_default().insert(material.clone());
        }
    }
    let mut floor = TextureFloor::default();
    for ((relative, parameter), users) in used {
        cancel.check()?;
        let Ok(file) = inside(content, &relative) else { continue };
        let Ok(reader) = image::ImageReader::open(&file).and_then(|r| r.with_guessed_format()) else { continue };
        let Ok((width, height)) = reader.into_dimensions() else { continue };
        let bytes = least_compiled_bytes(&parameter, width, height);
        floor.bytes += bytes;
        floor.pictures.push(PictureFloor { path: relative, parameter, width, height, bytes, materials: users.into_iter().collect() });
    }
    floor.pictures.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    Ok(floor)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_picture_counts_the_smallest_block_format_without_mip_levels() {
        // Below the compiler's own 1,400,244 bytes for a 1024 × 1024 base color.
        assert_eq!(least_compiled_bytes("TextureColor1", 1024, 1024), 524_288);
        assert_eq!(least_compiled_bytes("TextureRoughness1", 1024, 1024), 524_288);
        assert_eq!(least_compiled_bytes("TextureColor1", 8192, 8192), 32 << 20);
        // Partial blocks count whole.
        assert_eq!(least_compiled_bytes("TextureColor1", 3, 5), 16);
    }
}
