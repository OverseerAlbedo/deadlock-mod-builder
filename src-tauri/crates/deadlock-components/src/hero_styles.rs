//! The colours of the hero's tags and ability icons on the select screen
//! (`Customization.hero_colors`), written into the game's two compiled
//! stylesheets that every hero shares: `TAGS_STYLE` (the box behind each tag and
//! the tag words) and `ABILITIES_STYLE` (the wash over the ability icons).
//!
//! A compiled stylesheet is three blocks, RED2, DATA and SrMa; DATA is a head of
//! six bytes (four, then `00 00`) and the stylesheet's text. The writer takes the
//! game's file as it is, keeps the head and every other block byte for byte, and
//! changes only spans of the text: the value of a named declaration in a rule
//! found by its exact selector (the text between the previous rule's `}` and its
//! `{`), or a new rule inserted right after a base rule. The text is never read
//! into a stylesheet model and written out again.
//!
//! Per hero (its class, the hero definition's key `hero_<code>`):
//! - tag background: `background-color` and the colour of `box-shadow` of
//!   `.hero_<c> CitadelHeroTags .heroTag .tagBacker`;
//! - tag words: `color` of `.hero_<c> CitadelHeroTags .heroTag Label` (a rule
//!   with that selector and a `color`; another rule with the same selector and no
//!   `color` is left alone);
//! - ability icons: `wash-color` of `CitadelHeroAbilities.hero_<c>`.
//!
//! A hero without such a rule gets one, inserted right after the base rule
//! (`CitadelHeroTags .heroTag .tagBacker`, `CitadelHeroTags .heroTag Label`,
//! `CitadelHeroAbilities`). Rules of single tags
//! (`.hero_<c> CitadelHeroTags .heroTag.Tag1 .tagBacker` and `... .heroTag.Tag1
//! Label`, the same for 2 and 3) take the hero's colours as `TagPattern` says.
//! A colour that is `None` touches nothing; no colour at all gives the game's
//! bytes back.
use crate::{Result, fail};
use deadlock_project::hero_colors::{HeroColors, is_color};
use deadlock_resource::container;
use std::collections::BTreeMap;
use std::ops::Range;

/// The game's stylesheet of the hero tags on the select screen.
pub const TAGS_STYLE: &str = "panorama/styles/citadel_hero_tags.vcss_c";
/// The game's stylesheet of the hero's ability icons.
pub const ABILITIES_STYLE: &str = "panorama/styles/citadel_hero_abilities.vcss_c";

pub const STYLE_FORM: &str = "The game's style file for the hero tags or ability icons is stored in a way this version of the app does not know, so the colors were not written.";
pub const NO_RULE: &str = "The game's style file has no rule for this hero's colors and no rule to add one after, so the colors were not written.";

/// A build of a project with colours while the app keeps them switched off.
pub const SWITCHED_OFF: &str = "This version of the app cannot apply the colors of the hero's tags and ability icons yet, so a project with them is not built or installed.";

/// The switches of the hero colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switches {
    /// Build and apply the colours of the hero's tags and ability icons.
    pub colors: bool,
}
/// The switches of the app: the colours are built and applied.
pub const SWITCHES: Switches = Switches { colors: true };
#[cfg(feature = "object-test-switches")]
static TEST_SWITCHES: std::sync::Mutex<Option<Switches>> = std::sync::Mutex::new(None);
/// Other switches for tests only (feature `object-test-switches`, never enabled
/// by the app's own build); `None` puts the app's back.
#[cfg(feature = "object-test-switches")]
pub fn open_for_test(switches: Option<Switches>) {
    *TEST_SWITCHES.lock().unwrap_or_else(|e| e.into_inner()) = switches;
}
/// The switches in force: `SWITCHES` (or a test's own, see `open_for_test`).
pub fn switches() -> Switches {
    #[cfg(feature = "object-test-switches")]
    if let Some(test) = *TEST_SWITCHES.lock().unwrap_or_else(|e| e.into_inner()) {
        return test;
    }
    SWITCHES
}

/// How the rules of single tags take the hero's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagPattern {
    /// The game's own pattern kept: a single tag's box takes the words colour
    /// and its words the background colour.
    Swapped,
    /// Every tag alike: a single tag's box takes the background colour and its
    /// words the words colour.
    Alike,
}
/// The pattern the app writes: the game's own.
pub const TAG_PATTERN: TagPattern = TagPattern::Swapped;

/// The game's stylesheets in `archive` that `colors` change, with the colours
/// of `classes` written in: (package path, bytes), only the files a colour
/// changes. Errors: `STYLE_FORM`, `NO_RULE`, or a file the archive lacks
/// (`STYLE_FORM`).
pub fn restyle_archive(archive: &deadlock_vpk::Vpk, edits: &[(String, HeroColors)]) -> Result<Vec<(String, Vec<u8>)>> {
    let tags = edits.iter().any(|(_, c)| c.tag_background.is_some() || c.tag_words.is_some());
    let icons = edits.iter().any(|(_, c)| c.ability_icons.is_some());
    let mut out = vec![];
    for (wanted, path) in [(tags, TAGS_STYLE), (icons, ABILITIES_STYLE)] {
        if !wanted {
            continue;
        }
        if !archive.entries.contains_key(path) {
            return Err(fail(STYLE_FORM));
        }
        let raw = archive.read(path).map_err(|_| fail(STYLE_FORM))?;
        let written = if path == TAGS_STYLE { restyle_tags(&raw, edits, TAG_PATTERN)? } else { restyle_abilities(&raw, edits)? };
        if written != raw {
            out.push((path.to_owned(), written));
        }
    }
    Ok(out)
}

const BASE_BACKER: &str = "CitadelHeroTags .heroTag .tagBacker";
const BASE_LABEL: &str = "CitadelHeroTags .heroTag Label";
const BASE_ABILITIES: &str = "CitadelHeroAbilities";

/// The stylesheet's DATA head and text, after checking that the file is laid
/// out as the game's are (`STYLE_FORM` otherwise).
fn parts(raw: &[u8]) -> Result<(&[u8], &str)> {
    parts_as(raw, STYLE_FORM)
}
/// The DATA head (four bytes, the number of files the stylesheet refers to,
/// each file's name ended by a zero byte and followed by eight bytes) and the
/// text, after checking that the file is laid out as the game's are (`form`
/// otherwise).
pub(crate) fn parts_as<'a>(raw: &'a [u8], message: &'static str) -> Result<(&'a [u8], &'a str)> {
    let form = || fail(message);
    let layout = container::layout(raw).map_err(|_| form())?;
    let mut names: Vec<&str> = layout.blocks.iter().map(|b| b.name.as_str()).collect();
    names.sort_unstable();
    // RERL: the files a stylesheet that refers to files names (kept byte for byte).
    if names != ["DATA", "RED2", "SrMa"] && names != ["DATA", "RED2", "RERL", "SrMa"] {
        return Err(form());
    }
    let data = container::payload(raw, container::unique(&layout.blocks, "DATA").map_err(|_| form())?).map_err(|_| form())?;
    if container::rebuild(raw, &BTreeMap::from([("DATA".to_owned(), data.to_vec())])).ok().as_deref() != Some(raw) {
        return Err(form());
    }
    if data.len() < 6 {
        return Err(form());
    }
    let mut at = 6;
    for _ in 0..u16::from_le_bytes([data[4], data[5]]) {
        let name = data.get(at..).and_then(|rest| rest.iter().position(|&b| b == 0)).ok_or_else(form)?;
        if name == 0 || !data[at..at + name].iter().all(|b| b.is_ascii_graphic()) {
            return Err(form());
        }
        at += name + 1 + 8;
        if at > data.len() {
            return Err(form());
        }
    }
    let (head, text) = data.split_at(at);
    Ok((head, std::str::from_utf8(text).map_err(|_| form())?))
}
/// The stylesheet's text (`STYLE_FORM` when the file is not laid out as the game's are).
pub fn style_text(raw: &[u8]) -> Result<&str> {
    Ok(parts(raw)?.1)
}

/// One top-level rule of the text: its selector (trimmed), where its body is
/// (between the braces) and where the rule ends (after its `}`).
pub(crate) struct Rule<'a> {
    pub(crate) selector: &'a str,
    pub(crate) body: Range<usize>,
    pub(crate) end: usize,
}
/// The top-level rules. A block with blocks inside it (`@keyframes`) is one
/// rule whose selector starts with `@`, never one the writer looks for.
pub(crate) fn rules(text: &str) -> Vec<Rule<'_>> {
    let mut found = Vec::new();
    let (mut depth, mut start, mut open) = (0usize, 0usize, 0usize);
    for (i, c) in text.char_indices() {
        match c {
            '{' => {
                if depth == 0 {
                    open = i;
                }
                depth += 1;
            }
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    found.push(Rule { selector: text[start..open].trim(), body: open + 1..i, end: i + 1 });
                    start = i + 1;
                }
            }
            _ => {}
        }
    }
    found
}
/// The value spans (trimmed) of the declarations named `name` in `rule`.
pub(crate) fn values(text: &str, rule: &Rule, name: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut at = rule.body.start;
    for declaration in text[rule.body.clone()].split(';') {
        if let Some((key, value)) = declaration.split_once(':') {
            if key.trim() == name {
                let value_start = at + key.len() + 1;
                let lead = value.len() - value.trim_start().len();
                found.push(value_start + lead..value_start + lead + value.trim().len());
            }
        }
        at += declaration.len() + 1;
    }
    found.into_iter().filter(|r| !r.is_empty()).collect()
}

/// The changes to one stylesheet's text: spans replaced (an empty span inserts).
#[derive(Default)]
pub(crate) struct Spans(pub(crate) Vec<(Range<usize>, String)>);
impl Spans {
    /// Every declaration `name` of every rule `selector` set to `value`;
    /// `with_shadow` also sets the colour of its `box-shadow` (the value's last
    /// word). False when no such rule holds the declaration.
    pub(crate) fn set(&mut self, text: &str, selector: &str, name: &str, value: &str, with_shadow: bool) -> bool {
        let mut any = false;
        for rule in rules(text).iter().filter(|r| r.selector == selector) {
            let found = values(text, rule, name);
            if found.is_empty() {
                continue;
            }
            any = true;
            for span in found {
                self.0.push((span, value.to_owned()));
            }
            if with_shadow {
                for span in values(text, rule, "box-shadow") {
                    let shadow = &text[span.clone()];
                    let last = shadow.rfind(char::is_whitespace).map_or(0, |i| i + 1);
                    self.0.push((span.start + last..span.end, value.to_owned()));
                }
            }
        }
        any
    }
    /// `rule` inserted right after the first rule `base` (`NO_RULE` without one).
    pub(crate) fn insert_after(&mut self, text: &str, base: &str, rule: String) -> Result<()> {
        let at = rules(text).iter().find(|r| r.selector == base).map(|r| r.end).ok_or_else(|| fail(NO_RULE))?;
        self.0.push((at..at, rule));
        Ok(())
    }
    /// The text with every span replaced (inserts at one place keep their order).
    pub(crate) fn apply(mut self, text: &str) -> Result<String> {
        self.0.sort_by_key(|(span, _)| span.start);
        let mut out = String::with_capacity(text.len() + 64 * self.0.len());
        let mut last = 0;
        for (span, value) in &self.0 {
            if span.start < last {
                return Err(fail(STYLE_FORM));
            }
            out.push_str(&text[last..span.start]);
            out.push_str(value);
            last = span.end;
        }
        out.push_str(&text[last..]);
        Ok(out)
    }
}

/// A hero class the writer may put into a selector: `hero_` and letters, digits or `_`.
fn checked_class(class: &str) -> Result<&str> {
    let code = class.strip_prefix("hero_").ok_or_else(|| fail(NO_RULE))?;
    if code.is_empty() || !code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(fail(NO_RULE));
    }
    Ok(class)
}
/// A set colour in lower case (the project's check, again: `COLOR_FORM`).
fn colour(value: Option<&String>) -> Result<Option<String>> {
    match value {
        Some(v) if !is_color(v) => Err(fail(deadlock_project::hero_colors::COLOR_FORM)),
        v => Ok(v.map(|v| v.to_ascii_lowercase())),
    }
}
/// `raw` with the DATA text `text` (the head and every other block kept).
pub(crate) fn with_text(raw: &[u8], head: &[u8], text: &str) -> Result<Vec<u8>> {
    let mut data = head.to_vec();
    data.extend(text.as_bytes());
    container::rebuild(raw, &BTreeMap::from([("DATA".to_owned(), data)])).map_err(|_| fail(STYLE_FORM))
}

/// The game's tag stylesheet `raw` (`TAGS_STYLE`) with the tag background and
/// words colours of `edits` (hero class, colours).
pub fn restyle_tags(raw: &[u8], edits: &[(String, HeroColors)], pattern: TagPattern) -> Result<Vec<u8>> {
    let (head, text) = parts(raw)?;
    let mut spans = Spans::default();
    let mut changed = false;
    for (class, colors) in edits {
        let (background, words) = (colour(colors.tag_background.as_ref())?, colour(colors.tag_words.as_ref())?);
        if background.is_none() && words.is_none() {
            continue;
        }
        let class = checked_class(class)?;
        changed = true;
        if let Some(value) = &background {
            let selector = format!(".{class} {BASE_BACKER}");
            if !spans.set(text, &selector, "background-color", value, true) {
                spans.insert_after(text, BASE_BACKER, format!("{selector}{{background-color: {value};box-shadow: 0px 0px 1px {value};}}"))?;
            }
        }
        if let Some(value) = &words {
            let selector = format!(".{class} {BASE_LABEL}");
            if !spans.set(text, &selector, "color", value, false) {
                spans.insert_after(text, BASE_LABEL, format!("{selector}{{color: {value};}}"))?;
            }
        }
        let (box_value, words_value) = match pattern {
            TagPattern::Swapped => (&words, &background),
            TagPattern::Alike => (&background, &words),
        };
        for tag in 1..=3 {
            if let Some(value) = box_value {
                spans.set(text, &format!(".{class} CitadelHeroTags .heroTag.Tag{tag} .tagBacker"), "background-color", value, true);
            }
            if let Some(value) = words_value {
                spans.set(text, &format!(".{class} CitadelHeroTags .heroTag.Tag{tag} Label"), "color", value, false);
            }
        }
    }
    if !changed {
        return Ok(raw.to_vec());
    }
    with_text(raw, head, &spans.apply(text)?)
}

/// The game's ability stylesheet `raw` (`ABILITIES_STYLE`) with the ability
/// icon colours of `edits` (hero class, colours).
pub fn restyle_abilities(raw: &[u8], edits: &[(String, HeroColors)]) -> Result<Vec<u8>> {
    let (head, text) = parts(raw)?;
    let mut spans = Spans::default();
    let mut changed = false;
    for (class, colors) in edits {
        let Some(value) = colour(colors.ability_icons.as_ref())? else { continue };
        let class = checked_class(class)?;
        changed = true;
        let selector = format!("{BASE_ABILITIES}.{class}");
        if !spans.set(text, &selector, "wash-color", &value, false) {
            spans.insert_after(text, BASE_ABILITIES, format!("{selector}{{wash-color: {value};}}"))?;
        }
    }
    if !changed {
        return Ok(raw.to_vec());
    }
    with_text(raw, head, &spans.apply(text)?)
}

/// The game's stylesheet that defines the colour names the other stylesheets use.
pub const BASE_STYLE: &str = "panorama/styles/citadel_base_styles.vcss_c";

/// The text of any compiled stylesheet's DATA block (after its six head bytes), read leniently.
fn loose_text(raw: &[u8]) -> Option<String> {
    let layout = container::layout(raw).ok()?;
    let data = container::payload(raw, container::unique(&layout.blocks, "DATA").ok()?).ok()?;
    Some(String::from_utf8_lossy(data.get(6..)?).into_owned())
}
/// A plain colour as `#rrggbb` (lower case): `#rgb`, `#rrggbb`, `black` or `white`.
fn plain_colour(value: &str) -> Option<String> {
    let value = value.trim().to_ascii_lowercase();
    match value.as_str() {
        "black" => return Some("#000000".into()),
        "white" => return Some("#ffffff".into()),
        _ => {}
    }
    let digits = value.strip_prefix('#').filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()))?;
    match digits.len() {
        6 => Some(value.clone()),
        3 => Some(format!("#{}", digits.chars().flat_map(|c| [c, c]).collect::<String>())),
        _ => None,
    }
}
/// The game's own colours of hero `class` (for the page's swatches): the value
/// of each of its rules (the base rule's for tags without its own), resolved
/// through the `@define` constants of `base` (`BASE_STYLE`). A colour that is
/// not a plain `#rgb` / `#rrggbb` in the end, or a file that cannot be read,
/// is not known (`None`). Never an error.
pub fn game_colors(tags: &[u8], abilities: &[u8], base: Option<&[u8]>, class: &str) -> HeroColors {
    let defines: BTreeMap<String, String> = base
        .and_then(loose_text)
        .map(|text| {
            text.split(';')
                .filter_map(|part| part.trim().strip_prefix("@define"))
                .filter_map(|rest| rest.split_once(':'))
                .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()))
                .collect()
        })
        .unwrap_or_default();
    let resolve = |value: &str| {
        let mut value = value.to_owned();
        for _ in 0..8 {
            if let Some(colour) = plain_colour(&value) {
                return Some(colour);
            }
            value = defines.get(value.trim())?.clone();
        }
        None
    };
    // The value of `name` in the last rule `selector` that holds it.
    let value = |text: &str, selector: &str, name: &str| -> Option<String> {
        rules(text).iter().rev().filter(|r| r.selector == selector).find_map(|r| values(text, r, name).first().map(|span| text[span.clone()].to_owned()))
    };
    let tags = style_text(tags).ok();
    let abilities = style_text(abilities).ok();
    let of_tags = |selector: String, base_selector: &str, name: &str| {
        let text = tags?;
        value(text, &selector, name).or_else(|| value(text, base_selector, name)).and_then(|v| resolve(&v))
    };
    HeroColors {
        tag_background: of_tags(format!(".{class} {BASE_BACKER}"), BASE_BACKER, "background-color"),
        tag_words: of_tags(format!(".{class} {BASE_LABEL}"), BASE_LABEL, "color"),
        ability_icons: abilities.and_then(|text| value(text, &format!("{BASE_ABILITIES}.{class}"), "wash-color")).and_then(|v| resolve(&v)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_applies_the_tag_and_icon_colors() {
        assert_eq!(SWITCHES, Switches { colors: true });
    }

    /// A compiled stylesheet laid out as the game's: RED2, DATA (a head of four
    /// bytes and `00 00`, then `text`), SrMa.
    pub(crate) fn compiled(text: &str) -> Vec<u8> {
        compiled_bytes(text.as_bytes())
    }
    fn compiled_bytes(text: &[u8]) -> Vec<u8> {
        let mut data = vec![0x5a, 0x21, 0x07, 0x00, 0, 0];
        data.extend(text);
        let blocks: [(&str, Vec<u8>); 3] = [("RED2", b"compiler input".to_vec()), ("DATA", data), ("SrMa", b"source map".to_vec())];
        let mut out = vec![0u8; 16];
        out[4..6].copy_from_slice(&12u16.to_le_bytes());
        out[6..8].copy_from_slice(&2u16.to_le_bytes());
        out[8..12].copy_from_slice(&8u32.to_le_bytes());
        out[12..16].copy_from_slice(&(blocks.len() as u32).to_le_bytes());
        out.resize(16 + 12 * blocks.len(), 0);
        for (i, (name, data)) in blocks.iter().enumerate() {
            out.resize((out.len() + 15) & !15, 0);
            let start = out.len();
            out.extend(data);
            let entry = 16 + 12 * i;
            out[entry..entry + 4].copy_from_slice(name.as_bytes());
            out[entry + 4..entry + 8].copy_from_slice(&((start - entry - 4) as u32).to_le_bytes());
            out[entry + 8..entry + 12].copy_from_slice(&(data.len() as u32).to_le_bytes());
        }
        let size = out.len() as u32;
        out[..4].copy_from_slice(&size.to_le_bytes());
        out
    }
    /// A short tag stylesheet in the game's shapes (one rule per line).
    const TAGS: &str = "CitadelHeroTags{flow-children: right;}\n\
CitadelHeroTags .heroTag .tagBacker{width: 100%;background-color: black;margin: 1px;}\n\
.hero_alpha CitadelHeroTags .heroTag .tagBacker{background-color: alphaColor;box-shadow: 0px 0px 1px alphaColor;}\n\
.hero_beta CitadelHeroTags .heroTag .tagBacker{background-color: offBlack;box-shadow: 0px 0px 1px offBlack;}\n\
.hero_gamma CitadelHeroTags .heroTag .tagBacker{background-color: gammaColorDk;box-shadow: 0px 0px 1px gammaColorDk;}\n\
.hero_delta CitadelHeroTags .heroTag .tagBacker{background-color: deltaColor;box-shadow: 0px 0px 1px deltaColor;}\n\
.hero_wolf CitadelHeroTags .heroTag .tagBacker{background-color: wolfColor;box-shadow: 0px 0px 1px wolfColor;}\n\
CitadelHeroTags .heroTag Label{font-size: 30px;color: offWhite;max-width: 200px;}\n\
.hero_beta CitadelHeroTags .heroTag Label{color: betaAltColor;}\n\
.hero_gamma CitadelHeroTags .heroTag Label{color: gammaColor;}\n\
.hero_wolf CitadelHeroTags .heroTag Label{color: offBlack;}\n\
.hero_wolf CitadelHeroTags .heroTag Label{max-width: 250px;}\n\
.hero_delta CitadelHeroTags .heroTag Label{color: offBlack;}\n\
.Tag2 .hero_delta CitadelHeroTags .heroTag Label{color: deltaColor;}\n\
.hero_delta CitadelHeroTags .heroTag.Tag1 .tagBacker{background-color: offBlack;box-shadow: 0px 0px 1px offBlack;}\n\
.hero_delta CitadelHeroTags .heroTag.Tag1 Label{color: deltaColor;}\n\
.hero_gamma CitadelHeroTags .heroTag.Tag2{y: 40px;}\n\
.hero_delta CitadelHeroTags .heroTag.Tag3 .tagBacker{background-color: offBlack;box-shadow: 0px 0px 1px offBlack;}\n\
.hero_delta CitadelHeroTags .heroTag.Tag3 Label{color: deltaColor;}\n\
@keyframes 'Groove1'{0%{transform: rotateZ(-3deg);}\n50%{transform: rotateZ(3deg);}\n}\n";
    const ABILITIES: &str = "CitadelHeroAbilities{width: 450px;opacity: 1;}\n\
CitadelHeroAbilities.hero_alpha{wash-color: alphaColor;}\n\
CitadelHeroAbilities.hero_beta{wash-color: betaAltColor;}\n\
CitadelHeroAbilities CitadelAbilityIcon{overflow: noclip;}\n";

    fn colors(background: Option<&str>, words: Option<&str>, icons: Option<&str>) -> HeroColors {
        HeroColors { tag_background: background.map(Into::into), tag_words: words.map(Into::into), ability_icons: icons.map(Into::into) }
    }
    fn one(class: &str, c: HeroColors) -> Vec<(String, HeroColors)> {
        vec![(class.to_owned(), c)]
    }
    /// The DATA text of a written file, after checking that every other block
    /// and the DATA head are the game's, byte for byte.
    fn text_of(game: &[u8], written: &[u8]) -> String {
        let (old, new) = (container::layout(game).unwrap(), container::layout(written).unwrap());
        assert_eq!(game[4..16], written[4..16], "the header");
        assert_eq!(old.blocks.len(), new.blocks.len());
        for (a, b) in old.blocks.iter().zip(&new.blocks) {
            assert_eq!(a.name, b.name);
            let (before, after) = (container::payload(game, a).unwrap(), container::payload(written, b).unwrap());
            if a.name == "DATA" {
                assert_eq!(before[..6], after[..6], "the DATA head is kept");
            } else {
                assert_eq!(before, after, "{} byte for byte", a.name);
            }
        }
        style_text(written).unwrap().to_owned()
    }
    /// `after` is `before` with exactly the (old, new) pieces changed, in order:
    /// equal outside them.
    fn only_changed(before: &str, after: &str, pieces: &[(&str, &str)]) {
        let mut expected = String::new();
        let mut rest = before;
        for (old, new) in pieces {
            let at = rest.find(old).unwrap_or_else(|| panic!("{old} not found in what is left"));
            expected.push_str(&rest[..at]);
            expected.push_str(new);
            rest = &rest[at + old.len()..];
        }
        expected.push_str(rest);
        assert_eq!(after, expected);
    }

    #[test]
    fn a_regular_hero_s_three_colours_are_replaced_in_place() {
        let (tags, abilities) = (compiled(TAGS), compiled(ABILITIES));
        let edit = one("hero_alpha", colors(Some("#00FF00"), None, Some("#112233")));
        let written = restyle_tags(&tags, &edit, TagPattern::Swapped).unwrap();
        only_changed(TAGS, &text_of(&tags, &written), &[(
            ".hero_alpha CitadelHeroTags .heroTag .tagBacker{background-color: alphaColor;box-shadow: 0px 0px 1px alphaColor;}",
            ".hero_alpha CitadelHeroTags .heroTag .tagBacker{background-color: #00ff00;box-shadow: 0px 0px 1px #00ff00;}",
        )]);
        let written = restyle_abilities(&abilities, &edit).unwrap();
        only_changed(ABILITIES, &text_of(&abilities, &written), &[("CitadelHeroAbilities.hero_alpha{wash-color: alphaColor;}", "CitadelHeroAbilities.hero_alpha{wash-color: #112233;}")]);
    }

    #[test]
    fn a_words_rule_is_inserted_right_after_the_base_rule() {
        let tags = compiled(TAGS);
        let written = restyle_tags(&tags, &one("hero_alpha", colors(None, Some("#ff00ff"), None)), TagPattern::Swapped).unwrap();
        let base = "CitadelHeroTags .heroTag Label{font-size: 30px;color: offWhite;max-width: 200px;}";
        only_changed(TAGS, &text_of(&tags, &written), &[(base, &format!("{base}.hero_alpha CitadelHeroTags .heroTag Label{{color: #ff00ff;}}"))]);
        // A hero with no background or icon rule (a hero newer than the file) gets one too.
        let written = restyle_tags(&tags, &one("hero_new", colors(Some("#010203"), None, None)), TagPattern::Swapped).unwrap();
        let base = "CitadelHeroTags .heroTag .tagBacker{width: 100%;background-color: black;margin: 1px;}";
        only_changed(TAGS, &text_of(&tags, &written), &[(base, &format!("{base}.hero_new CitadelHeroTags .heroTag .tagBacker{{background-color: #010203;box-shadow: 0px 0px 1px #010203;}}"))]);
        let abilities = compiled(ABILITIES);
        let written = restyle_abilities(&abilities, &one("hero_new", colors(None, None, Some("#0a0b0c")))).unwrap();
        let base = "CitadelHeroAbilities{width: 450px;opacity: 1;}";
        only_changed(ABILITIES, &text_of(&abilities, &written), &[(base, &format!("{base}CitadelHeroAbilities.hero_new{{wash-color: #0a0b0c;}}"))]);
    }

    #[test]
    fn a_second_words_rule_without_a_colour_is_left_alone() {
        let tags = compiled(TAGS);
        let written = restyle_tags(&tags, &one("hero_wolf", colors(None, Some("#123456"), None)), TagPattern::Swapped).unwrap();
        only_changed(TAGS, &text_of(&tags, &written), &[(".hero_wolf CitadelHeroTags .heroTag Label{color: offBlack;}", ".hero_wolf CitadelHeroTags .heroTag Label{color: #123456;}")]);
        assert!(text_of(&tags, &written).contains(".hero_wolf CitadelHeroTags .heroTag Label{max-width: 250px;}"));
        // A hero whose only words rule has no colour gets an inserted one.
        let text = TAGS.replace(".hero_wolf CitadelHeroTags .heroTag Label{color: offBlack;}\n", "");
        let tags = compiled(&text);
        let written = restyle_tags(&tags, &one("hero_wolf", colors(None, Some("#123456"), None)), TagPattern::Swapped).unwrap();
        let base = "CitadelHeroTags .heroTag Label{font-size: 30px;color: offWhite;max-width: 200px;}";
        only_changed(&text, &text_of(&tags, &written), &[(base, &format!("{base}.hero_wolf CitadelHeroTags .heroTag Label{{color: #123456;}}"))]);
    }

    #[test]
    fn heroes_with_their_own_colour_names_are_replaced_like_any_other() {
        let (tags, abilities) = (compiled(TAGS), compiled(ABILITIES));
        let edits = vec![
            ("hero_beta".to_owned(), colors(Some("#000001"), Some("#000002"), Some("#000003"))),
            ("hero_gamma".to_owned(), colors(Some("#000004"), Some("#000005"), None)),
        ];
        let written = restyle_tags(&tags, &edits, TagPattern::Swapped).unwrap();
        only_changed(TAGS, &text_of(&tags, &written), &[
            ("background-color: offBlack;box-shadow: 0px 0px 1px offBlack;}\n.hero_gamma", "background-color: #000001;box-shadow: 0px 0px 1px #000001;}\n.hero_gamma"),
            ("background-color: gammaColorDk;box-shadow: 0px 0px 1px gammaColorDk;", "background-color: #000004;box-shadow: 0px 0px 1px #000004;"),
            (".hero_beta CitadelHeroTags .heroTag Label{color: betaAltColor;}", ".hero_beta CitadelHeroTags .heroTag Label{color: #000002;}"),
            (".hero_gamma CitadelHeroTags .heroTag Label{color: gammaColor;}", ".hero_gamma CitadelHeroTags .heroTag Label{color: #000005;}"),
        ]);
        let written = restyle_abilities(&abilities, &edits).unwrap();
        only_changed(ABILITIES, &text_of(&abilities, &written), &[("wash-color: betaAltColor;", "wash-color: #000003;")]);
    }

    #[test]
    fn single_tag_rules_take_the_colours_as_the_pattern_says() {
        let tags = compiled(TAGS);
        let edit = one("hero_delta", colors(Some("#aa0000"), Some("#00bb00"), None));
        let hero = [
            (".hero_delta CitadelHeroTags .heroTag .tagBacker{background-color: deltaColor;box-shadow: 0px 0px 1px deltaColor;}", ".hero_delta CitadelHeroTags .heroTag .tagBacker{background-color: #aa0000;box-shadow: 0px 0px 1px #aa0000;}"),
            (".hero_delta CitadelHeroTags .heroTag Label{color: offBlack;}", ".hero_delta CitadelHeroTags .heroTag Label{color: #00bb00;}"),
        ];
        let single = |tag: u8, backer: &str, words: &str| {
            [
                (format!(".hero_delta CitadelHeroTags .heroTag.Tag{tag} .tagBacker{{background-color: offBlack;box-shadow: 0px 0px 1px offBlack;}}"), format!(".hero_delta CitadelHeroTags .heroTag.Tag{tag} .tagBacker{{background-color: {backer};box-shadow: 0px 0px 1px {backer};}}")),
                (format!(".hero_delta CitadelHeroTags .heroTag.Tag{tag} Label{{color: deltaColor;}}"), format!(".hero_delta CitadelHeroTags .heroTag.Tag{tag} Label{{color: {words};}}")),
            ]
        };
        for (pattern, backer, words) in [(TagPattern::Swapped, "#00bb00", "#aa0000"), (TagPattern::Alike, "#aa0000", "#00bb00")] {
            let written = restyle_tags(&tags, &edit, pattern).unwrap();
            let (one, three) = (single(1, backer, words), single(3, backer, words));
            let mut pieces: Vec<(&str, &str)> = hero.to_vec();
            pieces.extend(one.iter().chain(&three).map(|(a, b)| (a.as_str(), b.as_str())));
            only_changed(TAGS, &text_of(&tags, &written), &pieces);
            // The rule under an ancestor `.Tag2` is not the hero's rule: left alone.
            assert!(text_of(&tags, &written).contains(".Tag2 .hero_delta CitadelHeroTags .heroTag Label{color: deltaColor;}"), "{pattern:?}");
        }
        // Words only: the single tags' boxes (Swapped) change, their words do not.
        let written = restyle_tags(&tags, &one("hero_delta", colors(None, Some("#00bb00"), None)), TagPattern::Swapped).unwrap();
        let text = text_of(&tags, &written);
        assert!(text.contains(".hero_delta CitadelHeroTags .heroTag.Tag1 .tagBacker{background-color: #00bb00;box-shadow: 0px 0px 1px #00bb00;}"));
        assert!(text.contains(".hero_delta CitadelHeroTags .heroTag.Tag1 Label{color: deltaColor;}"));
        assert!(text.contains(".hero_delta CitadelHeroTags .heroTag .tagBacker{background-color: deltaColor;"));
    }

    #[test]
    fn no_colour_gives_the_game_s_bytes() {
        let (tags, abilities) = (compiled(TAGS), compiled(ABILITIES));
        for edits in [vec![], one("hero_alpha", HeroColors::default()), one("not a class", HeroColors::default())] {
            assert_eq!(restyle_tags(&tags, &edits, TagPattern::Swapped).unwrap(), tags);
            assert_eq!(restyle_abilities(&abilities, &edits).unwrap(), abilities);
        }
        // Icons only: the tag file is the game's; tags only: the ability file is.
        assert_eq!(restyle_tags(&tags, &one("hero_alpha", colors(None, None, Some("#111111"))), TagPattern::Alike).unwrap(), tags);
        assert_eq!(restyle_abilities(&abilities, &one("hero_alpha", colors(Some("#111111"), Some("#222222"), None))).unwrap(), abilities);
    }

    #[test]
    fn two_heroes_change_together_and_a_longer_text_moves_the_blocks() {
        let tags = compiled(TAGS);
        let edits = vec![("hero_alpha".to_owned(), colors(Some("#111111"), Some("#222222"), None)), ("hero_new".to_owned(), colors(None, Some("#333333"), None))];
        let written = restyle_tags(&tags, &edits, TagPattern::Swapped).unwrap();
        let text = text_of(&tags, &written);
        let base = "CitadelHeroTags .heroTag Label{font-size: 30px;color: offWhite;max-width: 200px;}";
        assert!(text.contains(&format!("{base}.hero_alpha CitadelHeroTags .heroTag Label{{color: #222222;}}.hero_new CitadelHeroTags .heroTag Label{{color: #333333;}}\n")), "{text}");
        assert!(text.contains("background-color: #111111;box-shadow: 0px 0px 1px #111111;"));
        assert!(written.len() > tags.len());
    }

    #[test]
    fn refusals_are_plain() {
        let (tags, abilities) = (compiled(TAGS), compiled(ABILITIES));
        // No hero rule and no base rule to add one after.
        let bare = compiled(".hero_alpha CitadelHeroTags .heroTag .tagBacker{background-color: alphaColor;}\n");
        let message = restyle_tags(&bare, &one("hero_new", colors(Some("#111111"), None, None)), TagPattern::Swapped).unwrap_err().to_string();
        assert!(message.contains(NO_RULE), "{message}");
        let message = restyle_tags(&bare, &one("hero_alpha", colors(None, Some("#111111"), None)), TagPattern::Swapped).unwrap_err().to_string();
        assert!(message.contains(NO_RULE), "{message}");
        let message = restyle_abilities(&compiled("CitadelHeroAbilities CitadelAbilityIcon{overflow: noclip;}"), &one("hero_new", colors(None, None, Some("#111111")))).unwrap_err().to_string();
        assert!(message.contains(NO_RULE), "{message}");
        // A class that is not a hero class never reaches a selector.
        for class in ["hero_", "alpha", "hero_a{color: red;}", "hero_a b"] {
            let message = restyle_tags(&tags, &one(class, colors(Some("#111111"), None, None)), TagPattern::Swapped).unwrap_err().to_string();
            assert!(message.contains(NO_RULE), "{class}: {message}");
        }
        // A colour that is not #rrggbb.
        let message = restyle_abilities(&abilities, &one("hero_alpha", colors(None, None, Some("red")))).unwrap_err().to_string();
        assert!(message.contains(deadlock_project::hero_colors::COLOR_FORM), "{message}");
        // Files not laid out as the game's stylesheets.
        let mut head = compiled(TAGS);
        let data = container::unique(&container::layout(&head).unwrap().blocks, "DATA").unwrap().offset;
        head[data + 4] = 1;
        let latin = compiled_bytes(b"CitadelHeroTags .heroTag .tagBacker{content: \xff;}");
        // Only RED2 and DATA.
        let mut two_blocks = compiled(TAGS);
        two_blocks[12..16].copy_from_slice(&2u32.to_le_bytes());
        for raw in [b"not a resource".to_vec(), head, latin, two_blocks] {
            let message = restyle_tags(&raw, &one("hero_alpha", colors(Some("#111111"), None, None)), TagPattern::Swapped).unwrap_err().to_string();
            assert!(message.contains(STYLE_FORM), "{message}");
            // Checked even when nothing would change.
            assert!(restyle_tags(&raw, &[], TagPattern::Swapped).unwrap_err().to_string().contains(STYLE_FORM));
        }
    }

    #[test]
    fn the_game_s_colours_of_a_hero_come_from_its_rules_and_the_base_constants() {
        let base = compiled("@define alphaColor: #A2C7E5;\n@define offWhite: #FFEFD7;\n@define offBlack: #10130D;\n@define betaAltColor: deltaColor;\n@define deltaColor: #abc;\n@define gammaColorDk: rgba(1, 2, 3, 0.5);\n");
        let (tags, abilities) = (compiled(TAGS), compiled(ABILITIES));
        let of = |class: &str| game_colors(&tags, &abilities, Some(&base), class);
        // The hero's own rules; words from the base rule when the hero has none.
        assert_eq!(of("hero_alpha"), colors(Some("#a2c7e5"), Some("#ffefd7"), Some("#a2c7e5")));
        // A constant naming another, and a three-digit colour.
        assert_eq!(of("hero_beta"), colors(Some("#10130d"), Some("#aabbcc"), Some("#aabbcc")));
        // Not a plain colour, or not defined, or no rule: not known.
        assert_eq!(of("hero_gamma"), colors(None, None, None));
        assert_eq!(of("hero_nobody"), colors(Some("#000000"), Some("#ffefd7"), None), "the base rules, `black` as the colour it names");
        // Without the base constants only literal colours are known.
        assert_eq!(game_colors(&tags, &abilities, None, "hero_alpha"), colors(None, None, None));
        assert_eq!(game_colors(b"x", b"y", Some(&base), "hero_alpha"), colors(None, None, None));
    }
}
