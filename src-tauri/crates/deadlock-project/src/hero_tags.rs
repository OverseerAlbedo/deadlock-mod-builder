//! The saved form of the hero's tags on the select screen
//! (`Customization.hero_tags`): the three short words shown under the hero's
//! name in the hero grid. One row per tag the user renames, naming the tag by
//! its place (1, 2 or 3) and the text the game shows instead; a tag without a
//! row keeps the game's text. The tags belong to the project's hero, so they
//! are emptied when the hero changes. Which text keys the tags are, and the
//! files the build writes, live in `deadlock-components` (`hero_tags`); this is
//! the plain data and its limits, here so the project file can hold and check it.
//!
//! Loading never depends on the game: a hero the game gives no tags is refused
//! by the build (with help), never by load.
use crate::item_names::REFUSED_CHARS;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How many tags a hero shows (so the most rows a project holds).
pub const MAX_HERO_TAGS: usize = 3;
/// The longest tag, in characters, after trimming.
pub const MAX_TAG_CHARS: usize = 24;

pub const TAG_EMPTY: &str = "Type a tag for the hero.";
pub const TAG_TOO_LONG: &str = "A hero tag is at most 24 characters.";
pub const TAG_ONE_LINE: &str = "A hero tag is one line without control characters.";
pub const TAG_REFUSED_CHAR: &str =
    "A hero tag cannot hold \" \\ < > { } or %: the game's text file and text display read them as their own codes.";
pub const TAG_LEADING_HASH: &str = "A hero tag cannot start with #: the game's text file reads that as a reference to another text.";
/// A saved tag with spaces around it (the page and `clean_tag` trim them).
pub const TAG_UNTRIMMED: &str = "A hero tag has no spaces at its start or end.";
pub const TAG_SLOT: &str = "A hero tag row names tag 1, 2 or 3.";

fn yes() -> bool {
    true
}
/// One renamed tag of the project's hero.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeroTagRow {
    /// Which tag: 1, 2 or 3, in the order the game shows them.
    pub slot: u8,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// The text the select screen shows; trimmed by `clean_tag` when saved.
    pub text: String,
}
fn error(text: impl Into<String>) -> Error {
    Error::Validation(text.into())
}
/// The tag as it is written: trimmed, then checked against the limits. The
/// same rules (and messages) as `src/extras/heroTags.ts cleanTag`.
pub fn clean_tag(text: &str) -> Result<String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(error(TAG_EMPTY));
    }
    if text.chars().any(char::is_control) {
        return Err(error(TAG_ONE_LINE));
    }
    if text.chars().count() > MAX_TAG_CHARS {
        return Err(error(TAG_TOO_LONG));
    }
    if text.contains(REFUSED_CHARS) {
        return Err(error(TAG_REFUSED_CHAR));
    }
    if text.starts_with('#') {
        return Err(error(TAG_LEADING_HASH));
    }
    Ok(text.to_owned())
}
/// Rows: at most `MAX_HERO_TAGS`, one per tag 1 to 3, each with a text
/// `clean_tag` accepts as saved (already trimmed).
pub fn validate_rows(rows: &[HeroTagRow]) -> Result<()> {
    if rows.len() > MAX_HERO_TAGS {
        return Err(error(format!("A hero has at most {MAX_HERO_TAGS} tags.")));
    }
    let mut seen = BTreeSet::new();
    for row in rows {
        if !(1..=MAX_HERO_TAGS as u8).contains(&row.slot) {
            return Err(error(TAG_SLOT));
        }
        if !seen.insert(row.slot) {
            return Err(error(format!("Two hero tag rows name the same tag: {}", row.slot)));
        }
        if clean_tag(&row.text)? != row.text {
            return Err(error(TAG_UNTRIMMED));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(slot: u8, text: &str) -> HeroTagRow {
        HeroTagRow { slot, enabled: true, text: text.into() }
    }
    #[test]
    fn rows_round_trip_and_keep_their_limits() {
        let rows: Vec<HeroTagRow> = serde_json::from_value(serde_json::json!([
            {"slot": 1, "text": "Sample"},
            {"slot": 3, "enabled": false, "text": "Zweites Wort"}
        ]))
        .unwrap();
        assert!(rows[0].enabled, "enabled by default");
        validate_rows(&rows).unwrap();
        assert_eq!(serde_json::from_value::<Vec<HeroTagRow>>(serde_json::to_value(&rows).unwrap()).unwrap(), rows);
        for bad in [
            serde_json::json!({"slot": 1, "text": "A", "colour": 1}),
            serde_json::json!({"slot": 1}),
            serde_json::json!({"text": "A"}),
            serde_json::json!({"slot": -1, "text": "A"}),
            serde_json::json!({"slot": "1", "text": "A"}),
        ] {
            assert!(serde_json::from_value::<HeroTagRow>(bad.clone()).is_err(), "{bad}");
        }
        assert!(validate_rows(&[row(2, "A"), row(2, "B")]).is_err(), "one row per tag");
        for slot in [0, 4, 255] {
            assert!(validate_rows(&[row(slot, "A")]).unwrap_err().to_string().contains(TAG_SLOT), "{slot}");
        }
        assert!(validate_rows(&[row(1, "A"), row(2, "B"), row(3, "C")]).is_ok());
        assert!(validate_rows(&[row(1, "A"), row(2, "B"), row(3, "C"), row(1, "D")]).is_err());
        assert!(validate_rows(&[row(1, " A")]).unwrap_err().to_string().contains(TAG_UNTRIMMED));
    }
    #[test]
    fn tags_are_one_trimmed_line_without_the_format_s_own_characters() {
        assert_eq!(clean_tag("  Brawler  ").unwrap(), "Brawler");
        assert_eq!(clean_tag(&"é".repeat(MAX_TAG_CHARS)).unwrap().chars().count(), MAX_TAG_CHARS, "characters, not bytes");
        assert_eq!(clean_tag("狙击手").unwrap(), "狙击手");
        assert_eq!(clean_tag("Mid # sign").unwrap(), "Mid # sign");
        let message = |text: &str| clean_tag(text).unwrap_err().to_string();
        assert!(message("   ").contains(TAG_EMPTY));
        assert!(message(&"a".repeat(MAX_TAG_CHARS + 1)).contains(TAG_TOO_LONG));
        for text in ["two\nlines", "tab\there", "bell\u{7}"] {
            assert!(message(text).contains(TAG_ONE_LINE), "{text:?}");
        }
        for c in REFUSED_CHARS {
            assert!(message(&format!("a{c}b")).contains(TAG_REFUSED_CHAR), "{c}");
        }
        assert!(message("#Sample_HeroTag_1").contains(TAG_LEADING_HASH));
        assert!(message("  #a").contains(TAG_LEADING_HASH), "after trimming");
    }
}
