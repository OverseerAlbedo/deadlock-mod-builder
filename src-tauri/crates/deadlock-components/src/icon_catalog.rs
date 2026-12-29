//! Image ownership comes from the installed game's hero/ability definitions.
//! Names remain a fallback and include unused portraits and alternate versions.
use crate::{Result, fail, heroes, read};
use deadlock_core::{CancellationToken, safety, text::casefold};
use deadlock_resource::{Kind, Value, container, text::{Document, Node, NodeKind}};
use deadlock_vpk::Vpk;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Debug)]
pub struct CatalogPaths {
    /// Value is true for an explicit reference without a hero-specific name.
    pub paths: BTreeMap<String, bool>,
    pub warnings: Vec<String>,
    /// The pictures the hero select screen shows, by archive path (casefolded):
    /// `select_screen_pictures`.
    pub select_screen: BTreeMap<String, SelectScreenPicture>,
    /// What each picture is and where the game shows it, by archive path
    /// (casefolded): `picture_uses`. Display only.
    pub uses: BTreeMap<String, PictureUse>,
    /// The hero's name pictures (`name_pair`).
    pub names: Option<NamePair>,
}

/// The groups of the Icons list, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PictureGroup {
    /// The hero's own pictures (the hero definition's fields).
    Hero,
    /// An ability's pictures, by its place 1 to 4.
    Ability,
    /// The weapon's pictures.
    Weapon,
    /// Everything else the hero's definitions name.
    Other,
}

/// What a picture is and where the game shows it, from the game's data
/// (`picture_uses`). Display only: never a target, a key or an allowed list.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PictureUse {
    pub group: PictureGroup,
    /// The ability's place, 1 to 4 (abilities only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<u8>,
    /// The order inside its group.
    pub order: u32,
    /// Where the game shows the picture, or which definition names it.
    pub place: String,
    /// What the picture is; `None` keeps the label made from its file name.
    #[serde(skip)]
    pub label: Option<String>,
    /// The record whose name the label is (an ability's own picture), so a page
    /// can show that name in the interface language. Display only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_record: Option<String>,
    /// The record whose name `place` holds ("Named by the definition of …").
    /// Display only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_record: Option<String>,
}

/// The hero definition fields that name the hero's own pictures, with what
/// each picture is and where the game shows it, in the list's order.
pub const HERO_PICTURE_FIELDS: &[(&str, &str, &str)] = &[
    ("m_strTopBarVertical", "Roster picture", "The hero's card in the hero grid of the select screen"),
    ("m_strLogoImageEnglish", "Name picture", "The lettering of the hero's name on the select screen"),
    ("m_strLogoImageLocalized", "Name picture, other languages", "The lettering of the hero's name on the select screen in other languages"),
    ("m_strIconHeroCard", "Hero card", "The hero's card in the bar at the top of a match"),
    ("m_strIconHeroCardGloat", "Hero card, gloating", "The card's gloating look in the bar at the top of a match"),
    ("m_strIconHeroCardCritical", "Hero card, injured", "The card's injured look in the bar at the top of a match"),
    ("m_strIconImageSmall", "Small portrait", "The small picture of the hero in menus and lists"),
    ("m_strMinimapImage", "Minimap icon", "The hero's mark on the minimap"),
    ("m_strVoteSticker", "Vote sticker", "A sticker of the game's event voting"),
];
/// The hero definition field of the weapon's picture (inside the shop's stats).
pub const WEAPON_PICTURE_FIELD: (&str, &str, &str) = ("m_strWeaponImage", "Weapon picture", "The hero's weapon in the shop's weapon stats");
/// The stylesheet of the select screen's backgrounds: every picture it names
/// is a background behind a hero (which hero's is decided as for any picture).
pub const BACKGROUND_STYLE: &str = "panorama/styles/hero_backgrounds/hero_background_default.vcss_c";
const BACKGROUND: (&str, &str) = ("Select screen background", "The picture behind the hero on the select screen");
/// An ability's own picture in its definition.
const ABILITY_IMAGE: &str = "m_strAbilityImage";

/// The hero's name pictures: the hero definition's English one and the one for
/// other languages (`m_strLogoImageEnglish`, `m_strLogoImageLocalized`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NamePair {
    pub english: String,
    pub localized: Option<String>,
    /// The hero definition that names them (`hero_<code>`, the class the game's
    /// stylesheets give the hero's name area). Not saved.
    #[serde(skip)]
    pub hero: String,
}

/// The hero's name pictures (casefolded archive paths), from the first of the
/// hero's definitions that names an English one.
pub fn name_pair(heroes_doc: &Value, model: &str) -> Result<Option<NamePair>> {
    for (key, hero) in hero_definitions(heroes_doc, model)? {
        let path = |field: &str| hero.get(field).and_then(|v| v.string().ok()).and_then(image_path);
        if let Some(english) = path("m_strLogoImageEnglish") {
            return Ok(Some(NamePair { english, localized: path("m_strLogoImageLocalized"), hero: key.clone() }));
        }
    }
    Ok(None)
}

/// Every image string of `value` with the key that holds it.
fn keyed_images(value: &Value, key: &str, out: &mut Vec<(String, String)>) {
    match &value.kind {
        Kind::String(s) => { if let Some(p) = image_path(s) { out.push((key.to_owned(), p)); } },
        Kind::Object(rows) => for (k, v) in rows { keyed_images(v, k, out); },
        Kind::Array(rows) => for v in rows { keyed_images(v, key, out); },
        _ => {},
    }
}

/// The abilities the hero's definitions bind, (slot, ability record), in the
/// list's order.
fn bound_abilities(definitions: &[&(String, Value)]) -> Vec<(String, String)> {
    let mut slots: Vec<(String, String)> = definitions.iter()
        .filter_map(|(_, hero)| hero.get("m_mapBoundAbilities").and_then(|v| v.object().ok()))
        .flat_map(|bound| bound.iter().filter_map(|(slot, v)| Some((slot.clone(), v.string().ok()?.to_owned()))))
        .collect();
    slots.sort_by_key(|(slot, _)| crate::effect_catalog::slot_order(slot));
    slots
}

/// The place 1 to 4 of an ability slot (`ESlot_Signature_<n>`).
fn signature(slot: &str) -> Option<u8> {
    slot.strip_prefix("ESlot_Signature_").and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=4).contains(n))
}

/// An ability record's own pictures (`ABILITY_IMAGE`), as archive paths.
fn own_pictures(record: &Value) -> Vec<String> {
    let mut found = vec![];
    keyed_images(record, "", &mut found);
    found.into_iter().filter(|(key, _)| key == ABILITY_IMAGE).map(|(_, path)| path).collect()
}

/// What the hero's pictures are and where the game shows them, by casefolded
/// archive path, from the game's data only: the hero definition's fields
/// (`HERO_PICTURE_FIELDS`, `WEAPON_PICTURE_FIELD`), the pictures of the
/// abilities it binds (an ability's own picture is named after the ability,
/// from the game's text `names`, at its place 1 to 4), the weapon's and other
/// bound records' pictures (named by which definition names them), and the
/// select screen's backgrounds (`backgrounds`: what `BACKGROUND_STYLE` names).
/// A picture none of these names is absent. When two uses name one picture,
/// the first of that order wins.
pub fn picture_uses(heroes_doc: &Value, abilities_doc: Option<&Value>, model: &str, names: &crate::effect_catalog::Names, backgrounds: &BTreeSet<String>) -> Result<BTreeMap<String, PictureUse>> {
    let mut out: BTreeMap<String, PictureUse> = BTreeMap::new();
    let mut add = |path: String, group: PictureGroup, slot: Option<u8>, order: u32, label: Option<String>, place: String, records: (Option<&String>, Option<&String>)| {
        out.entry(path).or_insert(PictureUse { group, slot, order, place, label, name_record: records.0.cloned(), place_record: records.1.cloned() });
    };
    let shown = |record: &str| names.get(record).map(str::to_owned).unwrap_or_else(|| crate::effect_catalog::readable_internal(record, &[]));
    let definitions = hero_definitions(heroes_doc, model)?;
    // 1. The hero definition's fields.
    for (_, hero) in &definitions {
        let mut found = vec![];
        keyed_images(hero, "", &mut found);
        for (index, (field, label, place)) in HERO_PICTURE_FIELDS.iter().enumerate() {
            for (_, path) in found.iter().filter(|(key, _)| key == field) {
                add(path.clone(), PictureGroup::Hero, None, index as u32, Some((*label).into()), (*place).into(), (None, None));
            }
        }
        let (field, label, place) = WEAPON_PICTURE_FIELD;
        for (_, path) in found.iter().filter(|(key, _)| key == field) {
            add(path.clone(), PictureGroup::Weapon, None, 0, Some(label.into()), place.into(), (None, None));
        }
    }
    // The bound abilities in their list order, each with what it reaches.
    let records: BTreeMap<&str, &Value> = match abilities_doc {
        Some(doc) => doc.object().map_err(fail)?.iter().map(|(k, v)| (k.as_str(), v)).collect(),
        None => BTreeMap::new(),
    };
    let slots = bound_abilities(&definitions);
    // 2. Each ability's own picture, named after the ability.
    for (slot, root) in &slots {
        let (Some(n), Some(record)) = (signature(slot), records.get(root.as_str())) else { continue };
        for path in own_pictures(record) {
            add(path, PictureGroup::Ability, Some(n), u32::from(n), Some(shown(root)), format!("Ability {n} in the ability bar"), (Some(root), None));
        }
    }
    // 3. The select screen's backgrounds.
    for path in backgrounds {
        add(path.clone(), PictureGroup::Hero, None, HERO_PICTURE_FIELDS.len() as u32, Some(BACKGROUND.0.into()), BACKGROUND.1.into(), (None, None));
    }
    // 4. Everything else a bound record reaches, by the definition that binds it.
    for (slot, root) in &slots {
        let (group, slot_number, order) = match signature(slot) {
            Some(n) => (PictureGroup::Ability, Some(n), u32::from(n)),
            None if slot.starts_with("ESlot_Weapon_") => (PictureGroup::Weapon, None, crate::effect_catalog::slot_order(slot)),
            None => (PictureGroup::Other, None, crate::effect_catalog::slot_order(slot)),
        };
        let place = match slot.as_str() {
            "ESlot_Weapon_Primary" | "ESlot_Weapon_Secondary" => "Named by the weapon's definition".to_owned(),
            "ESlot_Weapon_Melee" => "Named by the melee attack's definition".to_owned(),
            _ => format!("Named by the definition of {}", shown(root)),
        };
        let named_by = (!matches!(slot.as_str(), "ESlot_Weapon_Primary" | "ESlot_Weapon_Secondary" | "ESlot_Weapon_Melee")).then_some(root);
        let mut seen = BTreeSet::new();
        let mut pending = vec![root.clone()];
        while let Some(name) = pending.pop() {
            if !seen.insert(name.clone()) || seen.len() > 4096 { continue; }
            let Some(record) = records.get(name.as_str()) else { continue };
            let mut found = BTreeSet::new();
            image_strings(record, &mut found);
            for path in found {
                add(path, group, slot_number, order, None, place.clone(), (None, named_by));
            }
            let mut next = vec![];
            ability_links(record, &records, &mut next);
            pending.extend(next);
        }
    }
    Ok(out)
}

/// The ability records `value` names.
fn ability_links(value: &Value, records: &BTreeMap<&str, &Value>, out: &mut Vec<String>) {
    match &value.kind {
        Kind::String(s) if records.contains_key(s.as_str()) => out.push(s.clone()),
        Kind::Object(rows) => for (_, v) in rows { ability_links(v, records, out); },
        Kind::Array(rows) => for v in rows { ability_links(v, records, out); },
        _ => {},
    }
}

/// The use of `path`: its own, or for a copy with the compiler's hash suffix
/// (`…_1234abcd.vtex_c`), its base picture's.
pub fn use_of<'a>(uses: &'a BTreeMap<String, PictureUse>, path: &str) -> Option<&'a PictureUse> {
    let key = casefold(path);
    uses.get(&key).or_else(|| {
        let (stem, ext) = key.rsplit_once('.')?;
        let (base, hash) = stem.rsplit_once('_')?;
        (hash.len() == 8 && hash.bytes().all(|c| c.is_ascii_hexdigit())).then(|| uses.get(&format!("{base}.{ext}"))).flatten()
    })
}

/// What a picture is on the game's hero select screen (the Select screen
/// page shows these; Extras → Icons lists every other picture).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectScreenPicture {
    /// The hero's picture in the hero grid: the definition's
    /// `m_strTopBarVertical`: the hero grid of the select screen shows this
    /// field's picture.
    Roster,
    /// The lettering of the hero's name: `m_strLogoImageEnglish` and
    /// `m_strLogoImageLocalized`.
    Name,
    /// An ability's own picture (its definition's `m_strAbilityImage`), for the
    /// abilities at the hero's places 1 to 4. Other pictures an ability reaches
    /// are not marked.
    Ability,
}

/// The definition fields of the select-screen pictures (the one rule).
pub const SELECT_SCREEN_FIELDS: &[(&str, SelectScreenPicture)] = &[
    ("m_strTopBarVertical", SelectScreenPicture::Roster),
    ("m_strLogoImageEnglish", SelectScreenPicture::Name),
    ("m_strLogoImageLocalized", SelectScreenPicture::Name),
];

fn from_text(node: &Node) -> Value {
    Value::new(match &node.kind {
        NodeKind::Object(rows) => Kind::Object(rows.iter().map(|(k,v)|(k.clone(),from_text(v))).collect()),
        NodeKind::Array(rows) => Kind::Array(rows.iter().map(from_text).collect()),
        NodeKind::Typed { value, .. } => return from_text(value),
        NodeKind::Scalar { value, .. } => Kind::String(value.clone()),
        NodeKind::Blob(value) => Kind::Blob(value.clone()),
    })
}

pub fn definition(raw: &[u8]) -> Result<Value> {
    if let Ok(text) = std::str::from_utf8(raw) {
        let text = text.trim_start_matches('\u{feff}').trim_start();
        if text.starts_with("<!--") || text.starts_with('{') {
            return Ok(from_text(&Document::parse(text).map_err(fail)?.root));
        }
    }
    let mut documents = container::read_blocks(raw, "DATA").map_err(fail)?;
    if documents.len() != 1 { return Err(fail("Expected one game definition DATA block.")); }
    Ok(documents.remove(0).root)
}

fn model_key(path: &str) -> String { casefold(path).trim_end_matches("_c").to_string() }

/// Translate a game Panorama URI into the exact compiled archive name.
pub fn image_path(value: &str) -> Option<String> {
    let value = value.strip_prefix("file://{images}/")
        .map(|tail|format!("panorama/images/{tail}"))
        .or_else(||value.strip_prefix("s2r://panorama/images/").map(|tail|format!("panorama/images/{tail}")))
        .or_else(||value.starts_with("panorama/images/").then(||value.to_string()))?;
    let value = casefold(&safety::relative_asset(&value).ok()?);
    if value.ends_with(".vtex_c") || value.ends_with(".vsvg_c") { return Some(value); }
    let (stem, extension) = value.rsplit_once('.')?;
    Some(match extension {
        "svg" | "vsvg" => format!("{stem}.vsvg_c"),
        "vtex" => format!("{stem}.vtex_c"),
        "png" | "psd" | "tga" | "jpg" | "jpeg" | "webp" => format!("{stem}_{extension}.vtex_c"),
        _ => return None,
    })
}

fn image_strings(value: &Value, images: &mut BTreeSet<String>) {
    match &value.kind {
        Kind::String(s) => { if let Some(p) = image_path(s) { images.insert(p); } },
        Kind::Object(rows) => for (_,v) in rows { image_strings(v,images); },
        Kind::Array(rows) => for v in rows { image_strings(v,images); },
        _ => {},
    }
}

/// Public for the reproducible, independent whole-roster inventory audit.
/// The hero definitions that own this model's pictures.
fn hero_definitions<'a>(heroes_doc: &'a Value, model: &str) -> Result<Vec<&'a (String, Value)>> {
    let tokens = heroes::tokens(model)?;
    let rows = heroes_doc.object().map_err(fail)?;
    let exact: Vec<_> = rows.iter().filter(|(_,v)|v.get("m_strModelName").and_then(|v|v.string().ok())
        .is_some_and(|p|model_key(p)==model_key(model))).collect();
    let named: Vec<_> = exact.iter().copied().filter(|(key,_)|tokens.contains(key.strip_prefix("hero_").unwrap_or(key))).collect();
    Ok(if !named.is_empty() { named } else if exact.is_empty() {
        rows.iter().filter(|(key,_)|tokens.contains(key.strip_prefix("hero_").unwrap_or(key))).collect()
    } else if exact.len()==1 { exact } else {
        return Err(fail("Multiple hero definitions use this model, so their image ownership is ambiguous."));
    })
}

/// The pictures this hero's definitions name for the hero select screen
/// (`SELECT_SCREEN_FIELDS`) and the own pictures of the abilities it binds at
/// the places 1 to 4 (`abilities_doc`; none without it), by casefolded archive
/// path. The one place that decides which Icons rows are the roster picture,
/// the name pictures and the ability pictures. A picture two of them name
/// keeps the first mark.
pub fn select_screen_pictures(heroes_doc: &Value, abilities_doc: Option<&Value>, model: &str) -> Result<BTreeMap<String, SelectScreenPicture>> {
    let mut out = BTreeMap::new();
    let definitions = hero_definitions(heroes_doc, model)?;
    for (_, hero) in &definitions {
        for (field, kind) in SELECT_SCREEN_FIELDS {
            if let Some(path) = hero.get(field).and_then(|v| v.string().ok()).and_then(image_path) {
                out.entry(path).or_insert(*kind);
            }
        }
    }
    if let Some(records) = abilities_doc.and_then(|doc| doc.object().ok()) {
        for (slot, root) in bound_abilities(&definitions) {
            if signature(&slot).is_none() { continue; }
            let Some((_, record)) = records.iter().find(|(name, _)| *name == root) else { continue };
            for path in own_pictures(record) {
                out.entry(path).or_insert(SelectScreenPicture::Ability);
            }
        }
    }
    Ok(out)
}

pub fn referenced_images(heroes_doc: &Value, abilities_doc: Option<&Value>, model: &str) -> Result<BTreeSet<String>> {
    let selected = hero_definitions(heroes_doc, model)?;
    let mut images = BTreeSet::new();
    let mut pending = Vec::new();
    for (_,hero) in selected {
        image_strings(hero,&mut images);
        if let Some(bound) = hero.get("m_mapBoundAbilities").and_then(|v|v.object().ok()) {
            pending.extend(bound.iter().filter_map(|(_,v)|v.string().ok()).map(str::to_owned));
        }
    }
    // Follow only named ability records reachable from this hero, including
    // sub-abilities/weapon sets. Do not collect every ability in the game.
    let mut visited = BTreeSet::new();
    if let Some(abilities) = abilities_doc {
        let records: BTreeMap<_,_> = abilities.object().map_err(fail)?.iter().map(|(k,v)|(k.as_str(),v)).collect();
        fn links(value: &Value, records: &BTreeMap<&str,&Value>, pending: &mut Vec<String>) {
            match &value.kind {
                Kind::String(s) if records.contains_key(s.as_str()) => pending.push(s.clone()),
                Kind::Object(rows) => for (_,v) in rows { links(v,records,pending); },
                Kind::Array(rows) => for v in rows { links(v,records,pending); },
                _ => {},
            }
        }
        while let Some(key) = pending.pop() {
            if !visited.insert(key.clone()) { continue; }
            if visited.len()>4096 { return Err(fail("Hero image references exceed 4,096 ability records.")); }
            if let Some(value) = records.get(key.as_str()) {
                image_strings(value,&mut images);
                links(value,&records,&mut pending);
            }
        }
    }
    Ok(images)
}

pub fn image_resource(path: &str) -> bool {
    path.starts_with("panorama/images/") && (path.ends_with(".vtex_c") || path.ends_with(".vsvg_c"))
}

fn variant(path: &str, references: &BTreeSet<String>) -> bool {
    let Some((stem,ext)) = path.rsplit_once('.') else { return false; };
    let Some((base,hash)) = stem.rsplit_once('_') else { return false; };
    hash.len()==8 && hash.bytes().all(|c|c.is_ascii_hexdigit()) && references.contains(&format!("{base}.{ext}"))
}

pub fn select_paths<'a>(paths: impl IntoIterator<Item=&'a str>, model: &str, references: &BTreeSet<String>) -> Result<BTreeMap<String,bool>> {
    let tokens = heroes::tokens(model)?;
    let mut result = BTreeMap::new();
    for path in paths {
        let key = casefold(path);
        if !image_resource(&key) { continue; }
        let named = heroes::matches(path,&tokens);
        if named || references.contains(&key) || variant(&key,references) {
            result.insert(path.to_string(),!named);
        }
    }
    Ok(result)
}

pub fn discover(archive: &Vpk, model: &str, cancel: &CancellationToken) -> Result<CatalogPaths> {
    let mut result = CatalogPaths::default();
    let mut load = |name: &str| -> Result<Option<Value>> {
        cancel.check()?;
        let key = [format!("scripts/{name}.vdata_c"),format!("scripts/{name}.vdata")]
            .into_iter().find(|p|archive.entries.contains_key(p));
        let Some(key) = key else { return Ok(None); };
        match read(archive,&key).and_then(|raw|definition(&raw)) {
            Ok(value) => Ok(Some(value)),
            Err(deadlock_core::CoreError::Cancelled) => Err(deadlock_core::CoreError::Cancelled),
            Err(e) => { result.warnings.push(crate::unread::note_of(&format!("Could not read {name} image references: {{}}. Name-based images are still shown."), &e)); Ok(None) },
        }
    };
    let heroes_doc = load("heroes")?;
    let abilities_doc = if heroes_doc.is_some() { load("abilities")? } else { None };
    let references = if let Some(doc) = &heroes_doc {
        match referenced_images(doc,abilities_doc.as_ref(),model) {
            Ok(value) => value,
            Err(e) => { result.warnings.push(format!("Could not resolve this hero's image references: {e}. Name-based images are still shown.")); BTreeSet::new() },
        }
    } else { BTreeSet::new() };
    if let Some(doc) = &heroes_doc {
        result.select_screen = select_screen_pictures(doc, abilities_doc.as_ref(), model).unwrap_or_default();
        result.names = name_pair(doc, model).unwrap_or_default();
        // Labels only: the game's text beside the archive (optional) and the
        // backgrounds' stylesheet; nothing here may fail the discovery.
        let names = crate::effect_catalog::Names::beside(&archive.path);
        let backgrounds: BTreeSet<String> = read(archive, BACKGROUND_STYLE).ok()
            .and_then(|raw| deadlock_vpk::resource_references(&raw).ok())
            .map(|refs| refs.iter().filter_map(|r| crate::compiled(r).ok()).map(|p| casefold(&p)).collect())
            .unwrap_or_default();
        result.uses = picture_uses(doc, abilities_doc.as_ref(), model, &names, &backgrounds).unwrap_or_default();
    }
    result.paths =select_paths(archive.entries.values().map(|e|e.path.as_str()),model,&references)?;
    for path in &references {
        if !archive.entries.contains_key(path) {
            result.warnings.push(format!("The game definition references an image absent from this archive: {path}. No replacement destination was invented."));
        }
    }
    cancel.check()?;
    Ok(result)
}
