//! The saved form of a replaced name picture (`Customization.name_pictures`):
//! the lettering of the hero's name on the select screen, which the game keeps
//! as a compiled vector picture. One row names the game's picture of the name
//! (the hero definition's English one) and the user's SVG file; the build
//! writes the game's picture and its twin for other languages from it. The
//! picture belongs to the project's hero, so the row is emptied when the hero
//! changes. Which files the build writes, and whether this version writes them
//! at all, live in `deadlock-components` (`name_pictures`); this is the plain
//! data and its limits, here so the project file can hold and check it.
//!
//! Loading never depends on the game: a picture the game does not have is
//! refused by the build (with help), never by load.
use crate::{asset_paths::relative_asset, Error, Result};
use serde::{Deserialize, Serialize};

/// The folder of the game's name pictures.
pub const NAME_FOLDER: &str = "panorama/images/heroes/hero_names/";
/// A hero has one name picture to replace.
pub const MAX_NAME_PICTURES: usize = 1;

pub const NAME_TARGET: &str = "A name picture row names one of the game's name pictures (panorama/images/heroes/hero_names/….vsvg_c).";
pub const NAME_SOURCE: &str = "A name picture row needs an SVG file.";
pub const NAME_FINGERPRINT: &str = "Invalid original name picture fingerprint.";

fn yes() -> bool {
    true
}
fn is_yes(value: &bool) -> bool {
    *value
}
/// The replaced name picture of the project's hero.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamePictureRow {
    /// The game's name picture (the hero definition's English one).
    pub target: String,
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub enabled: bool,
    /// The user's `.svg` file.
    pub source: String,
    /// The game picture's SHA-256 when the row was made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_sha256: Option<String>,
}
fn error(text: impl Into<String>) -> Error {
    Error::Validation(text.into())
}
/// Whether `target` is one of the game's name pictures (by its folder and kind).
pub fn is_name_picture(target: &str) -> bool {
    let target = target.replace('\\', "/").to_lowercase();
    target.starts_with(NAME_FOLDER) && target.ends_with(".vsvg_c") && !target[NAME_FOLDER.len()..].contains('/')
}
/// Rows: at most `MAX_NAME_PICTURES`, each naming a name picture and an SVG file.
pub fn validate_rows(rows: &[NamePictureRow]) -> Result<()> {
    if rows.len() > MAX_NAME_PICTURES {
        return Err(error("A hero has one name picture to replace."));
    }
    for row in rows {
        relative_asset(&row.target).map_err(|_| error(NAME_TARGET))?;
        if !is_name_picture(&row.target) {
            return Err(error(NAME_TARGET));
        }
        let source = row.source.trim();
        if source.is_empty() || source != row.source || !source.to_lowercase().ends_with(".svg") || source.contains('\0') {
            return Err(error(NAME_SOURCE));
        }
        if let Some(hash) = &row.original_sha256 {
            if hash.len() != 64 || !hash.bytes().all(|v| v.is_ascii_digit() || (b'a'..=b'f').contains(&v)) {
                return Err(error(NAME_FINGERPRINT));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const TARGET: &str = "panorama/images/heroes/hero_names/sample.vsvg_c";
    fn row(target: &str, source: &str) -> NamePictureRow {
        NamePictureRow { target: target.into(), enabled: true, source: source.into(), original_sha256: None }
    }
    #[test]
    fn rows_round_trip_and_keep_their_limits() {
        let rows: Vec<NamePictureRow> = serde_json::from_value(serde_json::json!([{"target": TARGET, "source": "D:/art/name.svg"}])).unwrap();
        assert!(rows[0].enabled, "enabled by default");
        validate_rows(&rows).unwrap();
        // An enabled row writes no `enabled` key; a paused one does.
        assert_eq!(serde_json::to_value(&rows[0]).unwrap(), serde_json::json!({"target": TARGET, "source": "D:/art/name.svg"}));
        let paused = NamePictureRow { enabled: false, ..rows[0].clone() };
        assert_eq!(serde_json::to_value(&paused).unwrap()["enabled"], false);
        for bad in [
            serde_json::json!({"target": TARGET, "source": "a.svg", "fit": "contain"}),
            serde_json::json!({"target": TARGET}),
            serde_json::json!({"source": "a.svg"}),
        ] {
            assert!(serde_json::from_value::<NamePictureRow>(bad.clone()).is_err(), "{bad}");
        }
        assert!(validate_rows(&[row(TARGET, "a.svg"), row(TARGET, "b.svg")]).is_err(), "one picture");
        for target in ["panorama/images/heroes/sample_card_psd.vtex_c", "panorama/images/heroes/hero_names/sub/sample.vsvg_c", "panorama/images/hud/sample.vsvg_c", "../hero_names/sample.vsvg_c"] {
            assert!(validate_rows(&[row(target, "a.svg")]).unwrap_err().to_string().contains(NAME_TARGET), "{target}");
        }
        for source in ["", "a.png", " a.svg", "a.svg.txt"] {
            assert!(validate_rows(&[row(TARGET, source)]).unwrap_err().to_string().contains(NAME_SOURCE), "{source:?}");
        }
        assert!(validate_rows(&[row(TARGET, "A.SVG")]).is_ok(), "the extension is read case-blind");
        let mut hashed = row(TARGET, "a.svg");
        hashed.original_sha256 = Some("ab".into());
        assert!(validate_rows(&[hashed]).unwrap_err().to_string().contains(NAME_FINGERPRINT));
    }
}
