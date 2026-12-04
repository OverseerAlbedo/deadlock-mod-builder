//! The saved form of the hero's colours on the select screen
//! (`Customization.hero_colors`): the box behind the hero's three tags, the
//! tag words and the ability icons. Each is a colour `#rrggbb` (saved in lower
//! case) or absent, which keeps the game's own colour. The colours belong to the
//! project's hero, so they are emptied when the hero changes. The game's style
//! files the build changes live in `deadlock-components` (`hero_styles`); this is
//! the plain data and its form, here so the project file can hold and check it.
use crate::{Error, Result};
use serde::{Deserialize, Serialize, Serializer};

/// A colour that is not `#` and six hexadecimal digits.
pub const COLOR_FORM: &str = "A tag or icon color is # followed by six hexadecimal digits (0 to 9 and a to f), such as #1a2b3c.";

/// The three colours of one hero; `None` keeps the game's colour.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeroColors {
    /// The box behind each tag (its background and its thin glow).
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "lower")]
    pub tag_background: Option<String>,
    /// The tag words.
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "lower")]
    pub tag_words: Option<String>,
    /// The ability icons.
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "lower")]
    pub ability_icons: Option<String>,
}
fn lower<S: Serializer>(value: &Option<String>, serializer: S) -> std::result::Result<S::Ok, S::Error> {
    value.as_ref().map(|v| v.to_ascii_lowercase()).serialize(serializer)
}
/// Whether `value` is `#` and six hexadecimal digits (either case).
pub fn is_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}
impl HeroColors {
    /// No colour is set: the game's colours stay.
    pub fn is_empty(&self) -> bool {
        self.values().iter().all(Option::is_none)
    }
    /// The three values in the order background, words, icons.
    pub fn values(&self) -> [Option<&str>; 3] {
        [self.tag_background.as_deref(), self.tag_words.as_deref(), self.ability_icons.as_deref()]
    }
    /// Every set value is `#rrggbb`.
    pub fn validate(&self) -> Result<()> {
        if self.values().into_iter().flatten().any(|v| !is_color(v)) {
            return Err(Error::Validation(COLOR_FORM.into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colors_are_six_hex_digits_saved_in_lower_case() {
        let colors: HeroColors = serde_json::from_value(serde_json::json!({"tag_words": "#A2C7E5"})).unwrap();
        colors.validate().unwrap();
        assert_eq!(serde_json::to_value(&colors).unwrap(), serde_json::json!({"tag_words": "#a2c7e5"}), "absent values are not saved");
        assert!(serde_json::from_value::<HeroColors>(serde_json::json!({})).unwrap().is_empty());
        assert!(!colors.is_empty());
        assert!(serde_json::from_value::<HeroColors>(serde_json::json!({"tag_text": "#000000"})).is_err(), "unknown fields");
        for bad in ["#abc", "red", "#GGGGGG", "a2c7e5", "#a2c7e5 ", "#a2c7e5ff", "", "#ａ2c7e5"] {
            let colors = HeroColors { ability_icons: Some(bad.into()), ..Default::default() };
            assert_eq!(colors.validate().unwrap_err().to_string(), COLOR_FORM, "{bad:?}");
        }
    }
}
