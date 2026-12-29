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
pub const NAME_SIZE: &str = "A name picture's size is a share from 30 to 100 percent of the largest it can be.";
/// The smallest share of its largest size a placed name picture can have, in percent.
pub const MIN_NAME_SIZE: u8 = 30;
/// The largest: the picture as large as the name area allows.
pub const FULL_NAME_SIZE: u8 = 100;

/// The folder in the app's own state folder that holds the name pictures traced from a PNG.
pub const TRACED_FOLDER: &str = "name-pictures";
/// Whether `source` is a picture the app itself keeps (`TRACED_FOLDER`): it stays where it is when
/// the project is moved, so its path is never saved relative to the project.
pub fn kept_by_the_app(source: &str) -> bool {
    source.rsplit(['/', '\\']).nth(1).is_some_and(|folder| folder.eq_ignore_ascii_case(TRACED_FOLDER))
}

fn yes() -> bool {
    true
}
fn is_yes(value: &bool) -> bool {
    *value
}
/// How the picture sits in the game's name area (the area the game fits the
/// picture's page into, keeping the page's shape and centring it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NameMode {
    /// The whole drawing as large as the area allows: the page cropped to what is drawn.
    #[default]
    Fit,
    /// The drawing covers the whole area; what sticks out is cut off.
    Fill,
    /// The drawing pulled to the area's shape.
    Stretch,
    /// The user's own page with its margins.
    AsDrawn,
}
/// Where a smaller picture sits in the name area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NamePlace {
    TopLeft,
    Top,
    TopRight,
    Left,
    #[default]
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}
impl NamePlace {
    /// Where in the free room the picture sits: 0 left or top, 0.5 the middle, 1 right or bottom.
    pub fn along(self) -> (f64, f64) {
        use NamePlace::*;
        let x = match self {
            TopLeft | Left | BottomLeft => 0.,
            Top | Center | Bottom => 0.5,
            TopRight | Right | BottomRight => 1.,
        };
        let y = match self {
            TopLeft | Top | TopRight => 0.,
            Left | Center | Right => 0.5,
            BottomLeft | Bottom | BottomRight => 1.,
        };
        (x, y)
    }
}
fn full_size() -> u8 {
    FULL_NAME_SIZE
}
fn is_full_size(value: &u8) -> bool {
    *value == FULL_NAME_SIZE
}
fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}
/// The way the picture sits in the name area: a choice, a size and a place.
/// Size and place apply to Fit and As drawn; Fill and Stretch always cover the
/// whole area, so they carry neither (`normalized`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameLayout {
    #[serde(default, skip_serializing_if = "is_default")]
    pub mode: NameMode,
    /// A share of the largest size, in percent (`MIN_NAME_SIZE` to `FULL_NAME_SIZE`).
    #[serde(default = "full_size", skip_serializing_if = "is_full_size")]
    pub size: u8,
    #[serde(default, skip_serializing_if = "is_default")]
    pub place: NamePlace,
}
impl Default for NameLayout {
    fn default() -> Self {
        Self { mode: NameMode::Fit, size: FULL_NAME_SIZE, place: NamePlace::Center }
    }
}
impl NameLayout {
    /// Whether size and place change what is written for this choice.
    pub fn sized(&self) -> bool {
        matches!(self.mode, NameMode::Fit | NameMode::AsDrawn)
    }
    /// The layout as written: size and place only where they apply.
    pub fn normalized(self) -> Self {
        if self.sized() { self } else { Self { size: FULL_NAME_SIZE, place: NamePlace::Center, ..self } }
    }
    /// Fit at full size in the middle: the picture written as before there was a choice.
    pub fn is_default(&self) -> bool {
        self.normalized() == Self::default()
    }
    /// A smaller or moved picture: written on a page of the area's shape.
    pub fn placed(&self) -> bool {
        self.sized() && (self.size != FULL_NAME_SIZE || self.place != NamePlace::Center)
    }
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
    /// How the picture sits in the name area; absent means Fit at full size in the middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<NameLayout>,
}
impl NamePictureRow {
    /// The way written: the saved one (size and place only where they apply), else the default.
    pub fn way(&self) -> NameLayout {
        self.layout.map(NameLayout::normalized).unwrap_or_default()
    }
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
        if row.layout.is_some_and(|l| !(MIN_NAME_SIZE..=FULL_NAME_SIZE).contains(&l.size)) {
            return Err(error(NAME_SIZE));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const TARGET: &str = "panorama/images/heroes/hero_names/sample.vsvg_c";
    fn row(target: &str, source: &str) -> NamePictureRow {
        NamePictureRow { target: target.into(), enabled: true, source: source.into(), original_sha256: None, layout: None }
    }
    #[test]
    fn a_row_without_a_way_loads_and_saves_as_before() {
        let saved = serde_json::json!({"target": TARGET, "source": "D:/art/name.svg", "original_sha256": "a".repeat(64)});
        let row: NamePictureRow = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(row.layout, None);
        assert_eq!(row.way(), NameLayout::default());
        assert!(row.way().is_default() && !row.way().placed());
        assert_eq!(serde_json::to_value(&row).unwrap(), saved, "no new key while it is the default");
        assert_eq!(serde_json::to_string(&row).unwrap(), format!("{{\"target\":\"{TARGET}\",\"source\":\"D:/art/name.svg\",\"original_sha256\":\"{}\"}}", "a".repeat(64)));
    }
    #[test]
    fn the_way_size_and_place_round_trip_and_keep_their_limits() {
        let json = serde_json::json!({"target": TARGET, "source": "a.svg", "layout": {"mode": "as_drawn", "size": 60, "place": "bottom_left"}});
        let row: NamePictureRow = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(row.layout, Some(NameLayout { mode: NameMode::AsDrawn, size: 60, place: NamePlace::BottomLeft }));
        assert_eq!(serde_json::to_value(&row).unwrap(), json);
        validate_rows(std::slice::from_ref(&row)).unwrap();
        assert!(row.way().placed());
        // Only what differs from the default is written.
        let fill = NameLayout { mode: NameMode::Fill, ..NameLayout::default() };
        assert_eq!(serde_json::to_value(fill).unwrap(), serde_json::json!({"mode": "fill"}));
        let left = NameLayout { place: NamePlace::Left, ..NameLayout::default() };
        assert_eq!(serde_json::to_value(left).unwrap(), serde_json::json!({"place": "left"}));
        assert!(!left.is_default() && left.placed(), "a full-size picture at the left is placed");
        // Fill and Stretch always cover the area: their size and place are not used.
        let stretched = NameLayout { mode: NameMode::Stretch, size: 40, place: NamePlace::Top };
        assert_eq!(stretched.normalized(), NameLayout { mode: NameMode::Stretch, ..NameLayout::default() });
        assert!(!stretched.placed());
        assert_eq!(NamePictureRow { layout: Some(stretched), ..row.clone() }.way(), stretched.normalized());
        assert_eq!(NamePlace::TopRight.along(), (1., 0.));
        assert_eq!(NamePlace::Bottom.along(), (0.5, 1.));
        for size in [0, 29, 101, 255] {
            let bad = NamePictureRow { layout: Some(NameLayout { size, ..NameLayout::default() }), ..row.clone() };
            assert_eq!(validate_rows(&[bad]).unwrap_err().to_string(), NAME_SIZE, "{size}");
        }
        for bad in [
            serde_json::json!({"target": TARGET, "source": "a.svg", "layout": {"mode": "zoom"}}),
            serde_json::json!({"target": TARGET, "source": "a.svg", "layout": {"place": "middle"}}),
            serde_json::json!({"target": TARGET, "source": "a.svg", "layout": {"size": "big"}}),
            serde_json::json!({"target": TARGET, "source": "a.svg", "layout": {"zoom": 2}}),
        ] {
            assert!(serde_json::from_value::<NamePictureRow>(bad.clone()).is_err(), "{bad}");
        }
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
