//! The saved form of map textures (`Customization.map_textures`, Extras → Map
//! textures): one row per map picture, naming the picture by its id in the
//! app's list of map pictures (`<sheet>/<number>`), the user's picture and how
//! it fills the frame. The list, the painting and the app's own map textures
//! file live in `deadlock-components` (`map_pictures`) and the app; this is the
//! plain data and its limits.
//!
//! A hero mod never holds a map texture: the rows reach the game only through
//! the app's own map textures file, at "Apply map texture changes" or an
//! install. Map textures are the same for every hero: another hero keeps them.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The most map pictures a project changes.
pub const MAX_MAP_TEXTURES: usize = 256;
/// The longest picture id.
pub const MAX_PICTURE_ID: usize = 128;

/// The same picture twice in one project.
pub const PICTURE_TWICE: &str = "A map picture is changed only once in a project.";
/// A row without its picture file.
pub const NO_PICTURE_FILE: &str = "Choose a PNG or JPEG picture for the map picture.";
/// A fit the app does not know.
pub const UNKNOWN_FIT: &str = "A map picture fills its frame with Fit, Fill or Stretch.";
/// More rows than the limit.
pub const TOO_MANY: &str = "A project changes at most 256 map pictures.";
/// An id that is not a picture id.
pub const BAD_PICTURE_ID: &str = "A map picture is named by its id in the app's list of map pictures.";

fn yes() -> bool {
    true
}
fn fill() -> String {
    "fill".into()
}
fn is_fill(value: &String) -> bool {
    value == "fill"
}
fn is_true(value: &bool) -> bool {
    *value
}

/// One changed map picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapTextureRow {
    /// The picture's id in the app's list (`theater_posters_01/2`).
    pub picture: String,
    /// The user's picture (PNG or JPEG).
    pub source: Option<String>,
    /// `fill` (the default), `fit` or `stretch`.
    #[serde(default = "fill", skip_serializing_if = "is_fill")]
    pub fit: String,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub enabled: bool,
}

/// The limits of a project's rows: ids of the list's form, each picture once
/// among the switched-on rows, a picture file, a known fit.
pub fn validate_rows(rows: &[MapTextureRow]) -> Result<()> {
    if rows.len() > MAX_MAP_TEXTURES {
        return Err(Error::Validation(TOO_MANY.into()));
    }
    let mut seen = BTreeSet::new();
    for row in rows {
        let id = row.picture.trim();
        if id.is_empty() || id.len() > MAX_PICTURE_ID || id != row.picture || !id.contains('/') || id.chars().any(|c| c.is_control() || c == '\\') {
            return Err(Error::Validation(BAD_PICTURE_ID.into()));
        }
        if !["fill", "fit", "stretch"].contains(&row.fit.as_str()) {
            return Err(Error::Validation(UNKNOWN_FIT.into()));
        }
        if row.source.as_deref().is_none_or(|s| s.trim().is_empty() || s.contains('\0')) {
            return Err(Error::Validation(NO_PICTURE_FILE.into()));
        }
        if row.enabled && !seen.insert(id.to_owned()) {
            return Err(Error::Validation(PICTURE_TWICE.into()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(picture: &str) -> MapTextureRow {
        MapTextureRow { picture: picture.into(), source: Some("C:/art/a.png".into()), fit: fill(), enabled: true }
    }

    #[test]
    fn rows_keep_their_form_and_their_limits() {
        assert!(validate_rows(&[row("theater_posters_01/2"), row("theater_posters_01/3")]).is_ok());
        assert!(validate_rows(&[row("a/1"), row("a/1")]).unwrap_err().to_string().contains(PICTURE_TWICE));
        assert!(validate_rows(&[row("a/1"), MapTextureRow { enabled: false, ..row("a/1") }]).is_ok());
        assert!(validate_rows(&[row("no-sheet")]).unwrap_err().to_string().contains(BAD_PICTURE_ID));
        assert!(validate_rows(&[MapTextureRow { fit: "tile".into(), ..row("a/1") }]).unwrap_err().to_string().contains(UNKNOWN_FIT));
        assert!(validate_rows(&[MapTextureRow { source: None, ..row("a/1") }]).unwrap_err().to_string().contains(NO_PICTURE_FILE));
        // The default fit and switched-on state are not written.
        assert_eq!(serde_json::to_string(&row("a/1")).unwrap(), r#"{"picture":"a/1","source":"C:/art/a.png"}"#);
        assert!(serde_json::from_str::<MapTextureRow>(r#"{"picture":"a/1","source":"x.png","size":1}"#).is_err());
    }
}
