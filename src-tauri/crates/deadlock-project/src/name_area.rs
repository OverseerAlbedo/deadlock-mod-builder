//! The saved form of the hero's name area on the select screen
//! (`Customization.name_area`): the box the game fits the name picture into,
//! made larger or moved. Each value is in the game's layout pixels, or absent,
//! which keeps the game's own value for the hero:
//! - `height`: the area's height (the name grows upward over the hero);
//! - `width`: the area's widest (the game's is 500);
//! - `bottom`: the space under the area (less moves the name down, under the
//!   tags, which the game draws on top);
//! - `left`: the space at its left (more moves the name to the right).
//!
//! The ends of each value are the ones known to work (`LIMITS`). The area
//! belongs to the project's hero, so it is emptied when the hero changes. The
//! game's stylesheets the build changes live in `deadlock-components`
//! (`name_area`); this is the plain data and its form.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};

/// A value outside its ends.
pub const AREA_FORM: &str = "A name area value is outside what the game is known to show: height 140 to 320, width 500 to 600, up or down -60 to 20, left or right 0 to 120.";

/// The ends of each value (inclusive), in the game's layout pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Limits {
    pub height: (i32, i32),
    pub width: (i32, i32),
    pub bottom: (i32, i32),
    pub left: (i32, i32),
}
/// The ends known to work: the game's own heroes' values (heights 140 to 270,
/// bottom space -30 to 20, left space 0 to 40) and the largest and moved areas
/// known to show (320 high, 600 wide, 120 to the right, 60 down).
pub const LIMITS: Limits = Limits { height: (140, 320), width: (500, 600), bottom: (-60, 20), left: (0, 120) };

/// The hero's name area as the project sets it; `None` keeps the game's value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameArea {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<i32>,
}
impl NameArea {
    /// No value is set: the game's area stays.
    pub fn is_empty(&self) -> bool {
        self.values().iter().all(Option::is_none)
    }
    /// The four values in the order height, width, bottom, left.
    pub fn values(&self) -> [Option<i32>; 4] {
        [self.height, self.width, self.bottom, self.left]
    }
    /// Every set value lies within `LIMITS`.
    pub fn validate(&self) -> Result<()> {
        let ends = [LIMITS.height, LIMITS.width, LIMITS.bottom, LIMITS.left];
        if self.values().into_iter().zip(ends).any(|(value, (low, high))| value.is_some_and(|v| v < low || v > high)) {
            return Err(Error::Validation(AREA_FORM.into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_area_keeps_only_set_values_within_the_known_ends() {
        let area: NameArea = serde_json::from_value(serde_json::json!({"height": 300, "left": 120})).unwrap();
        area.validate().unwrap();
        assert_eq!(serde_json::to_value(area).unwrap(), serde_json::json!({"height": 300, "left": 120}), "absent values are not saved");
        assert!(serde_json::from_value::<NameArea>(serde_json::json!({})).unwrap().is_empty());
        assert!(serde_json::from_value::<NameArea>(serde_json::json!({"top": 10})).is_err(), "unknown fields");
        for (low, high) in [LIMITS.height, LIMITS.width, LIMITS.bottom, LIMITS.left] {
            assert!(low < high);
        }
        let ends = [
            NameArea { height: Some(140), width: Some(600), bottom: Some(-60), left: Some(0) },
            NameArea { height: Some(320), width: Some(500), bottom: Some(20), left: Some(120) },
        ];
        for area in ends {
            area.validate().unwrap();
        }
        for bad in [
            NameArea { height: Some(139), ..Default::default() },
            NameArea { height: Some(321), ..Default::default() },
            NameArea { width: Some(499), ..Default::default() },
            NameArea { width: Some(601), ..Default::default() },
            NameArea { bottom: Some(-61), ..Default::default() },
            NameArea { bottom: Some(21), ..Default::default() },
            NameArea { left: Some(-1), ..Default::default() },
            NameArea { left: Some(121), ..Default::default() },
        ] {
            assert_eq!(bad.validate().unwrap_err().to_string(), AREA_FORM, "{bad:?}");
        }
    }
}
