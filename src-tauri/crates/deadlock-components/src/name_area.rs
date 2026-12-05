//! The hero's name area on the select screen (`Customization.name_area`),
//! written into the game's two compiled stylesheets that every hero shares:
//! the name picture's (`LOGO_STYLE`) and the select screen's (`ROSTER_STYLE`).
//! The same rule places the name before and after a match too: the game has
//! one name area per hero.
//!
//! Per hero (its class, the hero definition's key `hero_<code>`), in
//! `.hero_<c> :not(.DisablePerHeroAdjustments) #LogoImage`: `height`,
//! `max-width` (the widest), `margin-bottom` (the space under it) and
//! `margin-left`. A value of that rule is changed where the rule has it and
//! added to the rule where it does not; a rule of the same selector under a
//! language (`.Language_english .hero_<c> …`) gets the values it already has.
//! A hero without a rule gets one at the end of the text. A width also sets the
//! select screen's own limit for the hero,
//! `.hero_<c> #HeroInfo .HeroNameContainer #HeroLogo{max-width: …}`, inserted
//! after the select screen's base rule.
//!
//! The writer is the colours' (`hero_styles`): the game's file is taken as it
//! is, the DATA head (with the table of files a stylesheet refers to) and every
//! other block are kept byte for byte, and only spans of the text change.
use crate::hero_styles::{self, Spans};
use crate::name_pictures::{LOGO_STYLE, ROSTER_STYLE};
use crate::{Result, fail};
use deadlock_project::name_area::NameArea;
use serde::Serialize;

pub const STYLE_FORM: &str = "The game's style file for the hero's name is stored in a way this version of the app does not know, so the name area was not written.";
pub const NO_RULE: &str = "The game's style file for the hero's name has no rule to add this hero's name area after, so the name area was not written.";
/// A build of a project with a name area while the switch is off: reachable only
/// with a test's own switches (`open_for_test`), never in this version's app,
/// whose switch is on; kept with its help for a version that turns it off again.
pub const SWITCHED_OFF: &str = "This version of the app cannot apply a larger or moved name area yet, so a project with one is not built or installed.";

/// The switches of the name area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switches {
    /// Build and apply a larger or moved name area.
    pub area: bool,
}
/// The switches of the app: the name area is built and applied.
pub const SWITCHES: Switches = Switches { area: true };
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

/// The hero's name area as the game has it, in layout pixels: what the page
/// shows under each value. `space` is the width of the select screen's info
/// box (`#HeroInfo`), which holds the hero badge and the name side by side:
/// the most the game gives the name, whatever the area asks. `read` is false
/// when the stylesheets could not be read and the usual area (500 × 160, no
/// spaces, a space of 600) is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct GameArea {
    pub height: i32,
    pub width: i32,
    pub bottom: i32,
    pub left: i32,
    pub space: i32,
    pub read: bool,
    /// How the game fades the hero's name towards its right end, when it does.
    pub fade: Option<Fade>,
}
/// A fade the game draws over the hero's name (`opacity-brush` of a linear
/// gradient on the hero's `#LogoImage`): full until `start` percent of the
/// name's width, then fainter until `end`, where `opacity` percent is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Fade {
    pub start: u8,
    pub end: u8,
    pub opacity: u8,
}
/// The info box's width when the select screen's rule has none.
const USUAL_SPACE: i32 = 600;
const USUAL: GameArea = GameArea { height: 160, width: 500, bottom: 0, left: 0, space: USUAL_SPACE, read: false, fade: None };

const BASE_LOGO: &str = "#LogoImage";
const BASE_ROSTER: &str = "#HeroInfo .HeroNameContainer #HeroLogo";
const INFO_BOX: &str = "#HeroInfo";
fn own_rule(class: &str) -> String {
    format!(".{class} :not(.DisablePerHeroAdjustments) {BASE_LOGO}")
}
/// The stylesheet's text (`STYLE_FORM` when it is not laid out as the game's are).
pub fn style_text(raw: &[u8]) -> Result<String> {
    Ok(hero_styles::parts_as(raw, STYLE_FORM)?.1.to_owned())
}
/// The last value in whole pixels of `name` in the rules `selector` (any sign).
fn pixels(text: &str, selector: &str, name: &str) -> Option<i32> {
    let rules = hero_styles::rules(text);
    let value = rules.iter().filter(|r| r.selector == selector).flat_map(|r| hero_styles::values(text, r, name)).last()?;
    let number: f64 = text[value].strip_suffix("px")?.trim().parse().ok()?;
    number.is_finite().then(|| number.round() as i32)
}

/// The name area of the hero class `class` from the game's stylesheets `logo`
/// (`LOGO_STYLE`) and `roster` (`ROSTER_STYLE`): the hero's rule over the base
/// rule; the space under it as the English rule sets it when there is one; the
/// width the narrower of the widest and the select screen's limit; the space
/// the info box's width.
pub fn game_area(logo: &[u8], roster: &[u8], class: &str) -> GameArea {
    let (Ok((_, logo)), Ok((_, roster))) = (hero_styles::parts_as(logo, STYLE_FORM), hero_styles::parts_as(roster, STYLE_FORM)) else {
        return USUAL;
    };
    let own = own_rule(class);
    let (Some(base_height), Some(limit)) = (pixels(logo, BASE_LOGO, "height"), pixels(roster, BASE_ROSTER, "max-width")) else {
        return USUAL;
    };
    let limit = pixels(roster, &format!(".{class} {BASE_ROSTER}"), "max-width").unwrap_or(limit);
    let widest = pixels(logo, &own, "max-width").or_else(|| pixels(logo, BASE_LOGO, "max-width")).unwrap_or(limit);
    let english = format!(".Language_english {own}");
    GameArea {
        height: pixels(logo, &own, "height").unwrap_or(base_height),
        width: widest.min(limit),
        bottom: pixels(logo, &english, "margin-bottom").or_else(|| pixels(logo, &own, "margin-bottom")).unwrap_or(0),
        left: pixels(logo, &own, "margin-left").unwrap_or(0),
        space: pixels(roster, INFO_BOX, "width").unwrap_or(USUAL_SPACE),
        read: true,
        fade: fade(logo, class),
    }
}
/// The fade of the hero's name in the hero's own `.hero_<c> #LogoImage` rule,
/// when it is the form the game uses: `gradient( linear, S% 0%, E% 0%, from(
/// #rrggbb ), to( #rrggbbaa ) )`, left to right. Any other brush: none.
fn fade(text: &str, class: &str) -> Option<Fade> {
    let selector = format!(".{class} {BASE_LOGO}");
    let rules = hero_styles::rules(text);
    let value = rules.iter().filter(|r| r.selector == selector).flat_map(|r| hero_styles::values(text, r, "opacity-brush")).last()?;
    let brush = text[value].trim();
    let inner = brush.strip_prefix("gradient(")?.trim_start().strip_prefix("linear,")?;
    let percents: Vec<f64> = inner.split([',', ' ']).filter_map(|t| t.strip_suffix('%')?.parse().ok()).collect();
    let [start, 0.0, end, 0.0] = percents[..] else { return None };
    let to = inner.split("to(").nth(1)?.trim_start().strip_prefix('#')?;
    let alpha = u8::from_str_radix(to.get(6..8)?, 16).ok()?;
    let whole = |p: f64| (0.0..=100.0).contains(&p).then(|| p.round() as u8);
    let (start, end) = (whole(start)?, whole(end)?);
    (start < end).then(|| Fade { start, end, opacity: (f64::from(alpha) * 100.0 / 255.0).round() as u8 })
}
/// The game's area of the hero class `class`, read from the game's archive.
pub fn game_area_in(archive: &deadlock_vpk::Vpk, class: &str) -> GameArea {
    let style = |path: &str| archive.entries.contains_key(path).then(|| archive.read(path).ok()).flatten();
    match (style(LOGO_STYLE), style(ROSTER_STYLE)) {
        (Some(logo), Some(roster)) => game_area(&logo, &roster, class),
        _ => USUAL,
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
fn declarations(area: &NameArea) -> Vec<(&'static str, i32)> {
    [("height", area.height), ("max-width", area.width), ("margin-left", area.left), ("margin-bottom", area.bottom)]
        .into_iter()
        .filter_map(|(name, value)| value.map(|v| (name, v)))
        .collect()
}
fn written(raw: &[u8], head: &[u8], text: &str, spans: Spans) -> Result<Vec<u8>> {
    let text = spans.apply(text).map_err(|_| fail(STYLE_FORM))?;
    hero_styles::with_text(raw, head, &text).map_err(|_| fail(STYLE_FORM))
}

/// The game's name stylesheet `raw` (`LOGO_STYLE`) with the areas of `edits`
/// (hero class, area). No value at all gives the game's bytes back.
pub fn restyle_logo(raw: &[u8], edits: &[(String, NameArea)]) -> Result<Vec<u8>> {
    let (head, text) = hero_styles::parts_as(raw, STYLE_FORM)?;
    let rules = hero_styles::rules(text);
    let mut spans = Spans::default();
    let mut added = String::new();
    for (class, area) in edits {
        let values = declarations(area);
        if values.is_empty() {
            continue;
        }
        let own = own_rule(checked_class(class)?);
        let language = format!(" {own}");
        let mut found = false;
        for rule in rules.iter().filter(|r| r.selector == own || (r.selector.starts_with(".Language_") && r.selector.ends_with(&language))) {
            let main = rule.selector == own;
            found |= main;
            let mut missing = String::new();
            for (name, value) in &values {
                let spots = hero_styles::values(text, rule, name);
                if spots.is_empty() && main {
                    missing.push_str(&format!("{name}: {value}px;"));
                }
                for spot in spots {
                    spans.0.push((spot, format!("{value}px")));
                }
            }
            if !missing.is_empty() {
                let close = rule.body.end;
                let lead = if text[rule.body.clone()].trim_end().ends_with(';') || text[rule.body.clone()].trim().is_empty() { "" } else { ";" };
                spans.0.push((close..close, format!("{lead}{missing}")));
            }
        }
        if !found {
            let body: String = values.iter().map(|(name, value)| format!("{name}: {value}px;")).collect();
            added.push_str(&format!("{own}{{{body}}}"));
        }
    }
    if spans.0.is_empty() && added.is_empty() {
        return Ok(raw.to_vec());
    }
    if !added.is_empty() {
        let end = rules.last().map_or(text.len(), |r| r.end);
        spans.0.push((end..end, added));
    }
    written(raw, head, text, spans)
}

/// The game's select screen stylesheet `raw` (`ROSTER_STYLE`) with the widths
/// of `edits` as the hero's own limit. No width gives the game's bytes back.
pub fn restyle_roster(raw: &[u8], edits: &[(String, NameArea)]) -> Result<Vec<u8>> {
    let (head, text) = hero_styles::parts_as(raw, STYLE_FORM)?;
    let rules = hero_styles::rules(text);
    let mut spans = Spans::default();
    let mut added = String::new();
    for (class, area) in edits {
        let Some(width) = area.width else { continue };
        let selector = format!(".{} {BASE_ROSTER}", checked_class(class)?);
        let mut found = false;
        for rule in rules.iter().filter(|r| r.selector == selector) {
            for spot in hero_styles::values(text, rule, "max-width") {
                found = true;
                spans.0.push((spot, format!("{width}px")));
            }
        }
        if !found {
            added.push_str(&format!("{selector}{{max-width: {width}px;}}"));
        }
    }
    if spans.0.is_empty() && added.is_empty() {
        return Ok(raw.to_vec());
    }
    if !added.is_empty() {
        let at = rules.iter().find(|r| r.selector == BASE_ROSTER).map(|r| r.end).ok_or_else(|| fail(NO_RULE))?;
        spans.0.push((at..at, added));
    }
    written(raw, head, text, spans)
}

/// The game's stylesheets in `archive` that `edits` change, with the areas
/// written in: (package path, bytes), only the files an area changes. Errors:
/// `STYLE_FORM`, `NO_RULE`, or a file the archive lacks (`STYLE_FORM`).
pub fn restyle_archive(archive: &deadlock_vpk::Vpk, edits: &[(String, NameArea)]) -> Result<Vec<(String, Vec<u8>)>> {
    let logo = edits.iter().any(|(_, a)| !a.is_empty());
    let roster = edits.iter().any(|(_, a)| a.width.is_some());
    let mut out = vec![];
    for (wanted, path) in [(logo, LOGO_STYLE), (roster, ROSTER_STYLE)] {
        if !wanted {
            continue;
        }
        if !archive.entries.contains_key(path) {
            return Err(fail(STYLE_FORM));
        }
        let raw = archive.read(path).map_err(|_| fail(STYLE_FORM))?;
        let written = if path == LOGO_STYLE { restyle_logo(&raw, edits)? } else { restyle_roster(&raw, edits)? };
        if written != raw {
            out.push((path.to_owned(), written));
        }
    }
    Ok(out)
}
