//! Cloth on the game's menu scenes.
//!
//! On its menu scenes the game lets a model's cloth settle once and then
//! freezes it, unless the model's own scene settings say otherwise: the game
//! data class `CitadelModelSceneData_t` holds, per scene and per entity of
//! that scene, "Don't Pre-Settle Cloth" (`m_bDontPreSettleCloth`) and
//! "Disable cloth freeze" (`m_bDisableFreezeCloth`). The game's own models
//! set both for their animated reveal scene only.
//!
//! The bones of the moving parts a build keeps from the user's model are in
//! no animation of the hero: only their cloth moves them. Frozen, they stay
//! where they settled while a menu animation moves the body away from them.
//! So a build that authors motion for such parts writes the reveal scene's
//! two settings for every menu scene too, into the hero's model source before
//! the compile. Settings a scene already has (a camera, for example) are kept.
//!
//! A compiled model keeps the same settings in its key values
//! (`m_modelInfo.m_keyValueText`), under the class's name at the top level: the
//! compiler copies the source's `game_keys` there as they are. So the same
//! change can be written into the key values of a model that is already
//! compiled ([`with_live_cloth_compiled`]): the hero's own model of the game,
//! which a build without a model of its own can carry for the cloth the game
//! gave the hero.
use crate::{compiled, fail as invalid, read, sha, Result};
use deadlock_resource::text::{Document, Edit, Node};
use deadlock_resource::{binary, container, Kind};
use deadlock_vpk::Vpk;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The switch of the app: the settings are written.
pub const SWITCH: bool = true;
/// The game data class of a model's menu scene settings.
pub const CLASS: &str = "CitadelModelSceneData_t";
/// The menu scenes that get the settings, in the order they are written.
pub const SCENES: [&str; 8] = ["hero_selection", "hero_select", "shop", "profile", "main_menu", "mainmenu", "hero_info", "matchmaking"];
/// The entity of a menu scene that shows the hero.
pub const ENTITY: &str = "hero_root";
/// The two settings, both written as `true`.
pub const SETTINGS: [&str; 2] = ["m_bDontPreSettleCloth", "m_bDisableFreezeCloth"];

/// The tabs the line that holds byte `at` starts with.
fn indent_at(text: &str, at: usize) -> String {
    let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
    text[line..].chars().take_while(|c| *c == '\t').collect()
}
/// `key = true` lines of both settings, each indented by `tabs`.
fn settings(tabs: &str) -> String {
    SETTINGS.iter().map(|key| format!("{tabs}{key} = true\n")).collect()
}
/// One entity block with both settings, indented by `tabs`.
fn entity(tabs: &str) -> String {
    format!("{tabs}{ENTITY} = \n{tabs}{{\n{}{tabs}}}\n", settings(&format!("{tabs}\t")))
}
/// One whole scene with the hero's entity and both settings, indented by `tabs`.
fn scene(tabs: &str, name: &str) -> String {
    format!("{tabs}{name} = \n{tabs}{{\n{tabs}\tm_settings = \n{tabs}\t{{\n{}{tabs}\t}}\n{tabs}}}\n", entity(&format!("{tabs}\t\t")))
}
/// Text put in front of the closing brace of the object `node`, whose lines are
/// written by `lines` for the indentation of the object's own keys.
fn before_close(text: &str, node: &Node, lines: impl Fn(&str) -> String) -> Edit {
    let tabs = indent_at(text, node.end - 1);
    let body = lines(&format!("{tabs}\t"));
    // The closing brace stands after its line's tabs: one more tab, the lines, the tabs again.
    Edit { start: node.end - 1, end: node.end - 1, replacement: format!("\t{}{tabs}", body.strip_prefix(&format!("{tabs}\t")).unwrap_or(&body)) }
}

/// The model source `text` with both settings switched on for the hero's
/// entity (and every entity a scene already lists) on each of [`SCENES`], and
/// the number of scenes written or changed. A model source without a game
/// data list, or with more than one entry of the class, is returned as it is.
///
/// The step never stops a build: a source it cannot read, or a result that
/// would no longer read as a model source, also gives the source as it is.
pub fn with_live_cloth(text: &str) -> Result<(String, usize)> {
    match written(text) {
        Ok((out, changed)) if changed > 0 && Document::parse(out.as_str()).is_ok() => Ok((out, changed)),
        _ => Ok((text.to_owned(), 0)),
    }
}

/// The edits that switch both settings on inside the scene data `keys` (the
/// object that holds `m_scenes`: a source's `game_keys`, or the class's object
/// in a compiled model's key values), and the number of scenes written or
/// changed. No edit when `m_scenes` is there and is not an object.
fn in_scene_data(text: &str, keys: &Node) -> (Vec<Edit>, usize) {
    let Some(scenes) = keys.get("m_scenes") else {
        let edit = before_close(text, keys, |tabs| format!("{tabs}m_scenes = \n{tabs}{{\n{}{tabs}}}\n", SCENES.iter().map(|name| scene(&format!("{tabs}\t"), name)).collect::<String>()));
        return (vec![edit], SCENES.len());
    };
    if scenes.object().is_none() {
        return (vec![], 0);
    }
    let mut edits = vec![];
    let mut changed = 0;
    let mut new = vec![];
    for name in SCENES {
        let Some(existing) = scenes.get(name) else {
            new.push(name);
            continue;
        };
        let before = edits.len();
        match existing.get("m_settings").filter(|s| s.object().is_some()) {
            None if existing.object().is_some() => edits.push(before_close(text, existing, |tabs| format!("{tabs}m_settings = \n{tabs}{{\n{}{tabs}}}\n", entity(&format!("{tabs}\t"))))),
            None => (),
            Some(listed) => {
                for (_, one) in listed.object().unwrap_or(&[]) {
                    if one.object().is_none() {
                        continue;
                    }
                    let missing: Vec<&str> = SETTINGS.iter().copied().filter(|key| one.get(key).is_none()).collect();
                    for key in SETTINGS {
                        if let Some(value) = one.get(key).filter(|v| v.scalar() != Some("true")) {
                            edits.push(Edit { start: value.start, end: value.end, replacement: "true".into() });
                        }
                    }
                    if !missing.is_empty() {
                        edits.push(before_close(text, one, |tabs| missing.iter().map(|key| format!("{tabs}{key} = true\n")).collect()));
                    }
                }
                if listed.get(ENTITY).is_none() {
                    edits.push(before_close(text, listed, entity));
                }
            }
        }
        if edits.len() > before {
            changed += 1;
        }
    }
    if !new.is_empty() {
        // In front of the model's own scenes, in the order of `SCENES`.
        let tabs = indent_at(text, scenes.start) + "\t";
        let added: String = new.iter().map(|name| scene(&tabs, name)).collect();
        edits.push(Edit { start: scenes.start + 1, end: scenes.start + 1, replacement: format!("\n{}", added.trim_end_matches('\n')) });
        changed += new.len();
    }
    (edits, changed)
}

/// The sections a compiled model's key values hold after its game data
/// classes: a model without scene data gets its entry in front of the first.
const AFTER_GAME_DATA: [&str; 2] = ["CPhysicsBodyGameMarkupData", "BoneConstraintList"];

/// The key values of a COMPILED model (`m_modelInfo.m_keyValueText`) with both
/// settings switched on for the hero's entity (and every entity a scene
/// already lists) on each of [`SCENES`], and the number of scenes written or
/// changed: the text the compiler leaves when [`with_live_cloth`] has written
/// the model's source. Zero scenes: every menu scene already had both, and the
/// text is returned as it is.
///
/// Three cases, as in a source. The model has the class's entry: missing scenes
/// go in front of its own, a scene it has keeps its other settings. It has
/// none: the whole entry is written after the model's game data classes (in
/// front of its physics markup or its bone rules, at the end without them).
/// Key values that do not read, or whose entry is not an object, are refused:
/// unlike the build's own step, a caller of this one must know that nothing
/// was written.
pub fn with_live_cloth_compiled(text: &str) -> Result<(String, usize)> {
    let document = Document::parse(text).map_err(|e| invalid(e.to_string()))?;
    if document.root.object().is_none() {
        return Err(invalid("The model's key values are not an object."));
    }
    let (edits, changed) = match document.root.get(CLASS) {
        Some(keys) if keys.object().is_some() => match in_scene_data(text, keys) {
            (edits, 0) if edits.is_empty() && keys.get("m_scenes").is_some_and(|s| s.object().is_none()) => return Err(invalid("The model's menu scene settings are not in the form this version knows.")),
            done => done,
        },
        Some(_) => return Err(invalid("The model's menu scene settings are not in the form this version knows.")),
        None => {
            let whole = |tabs: &str| format!("{tabs}{CLASS} = \n{tabs}{{\n{tabs}\tm_scenes = \n{tabs}\t{{\n{}{tabs}\t}}\n{tabs}}}\n", SCENES.iter().map(|name| scene(&format!("{tabs}\t\t"), name)).collect::<String>());
            // A top-level key stands one tab deep, at the start of its line.
            let at = AFTER_GAME_DATA.iter().filter(|key| document.root.get(key).is_some()).filter_map(|key| text.find(&format!("\n\t{key} = ")).map(|i| i + 1)).min();
            let edit = match at {
                Some(at) => Edit { start: at, end: at, replacement: whole("\t") },
                None => before_close(text, &document.root, whole),
            };
            (vec![edit], SCENES.len())
        }
    };
    if edits.is_empty() {
        return Ok((text.to_owned(), 0));
    }
    let out = document.apply(&edits).map_err(|e| invalid(e.to_string()))?;
    Document::parse(out.as_str()).map_err(|e| invalid(e.to_string()))?;
    Ok((out, changed))
}

/// Why the hero's own model in the game cannot take the settings
/// ([`model_with_live_cloth`]). No build stops with it: such a model stays
/// the game's file ([`carried`]), and the page says so.
pub const MODEL_FORM: &str = "The hero's model in the game is stored in a way this version of the app does not know, so its cloth cannot be set free on the menu screens.";
/// The install check, when the model a build carries is not the game's
/// current one with only the settings written in, or the choice changed.
pub const MODEL_CHANGED: &str = "The hero's model changed in the game since this build, the choice to carry it changed, or the build's copy of it is not the one the app writes. Rebuild before installing.";

/// What a receipt keeps about the hero's own model a build carries so that
/// the hero's cloth stays live on the menu scenes ([`model_with_live_cloth`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelEntry {
    /// The model's game path (compiled).
    pub target: String,
    /// The menu scenes written or changed.
    pub scenes: usize,
    pub original_sha256: String,
    pub output_sha256: String,
}

/// Whether a build of the project carries the hero's own model for its cloth
/// when it has reason to (`motion::stage_model`): a build that keeps the
/// hero's own model, unless the project switched it off
/// (`Customization.menu_cloth_model` is false; absent is on), while the app's
/// switch for it is on (`hero_clips::TakenSwitches::menu_cloth_model`).
pub fn carry_wanted(choices: &deadlock_project::customization::Customization) -> bool {
    crate::hero_clips::taken_switches().menu_cloth_model && choices.menu_cloth_model != Some(false) && !choices.model_enabled()
}

/// Whether a compiled model has cloth: parts the game simulates, which it
/// holds still on its menu scenes.
pub fn has_cloth(raw: &[u8]) -> bool {
    container::read_blocks(raw, "PHYS").unwrap_or_default().iter().any(|block| crate::keep_blocks::cloth_controls(&block.root).is_some())
}

/// A compiled model (`raw`, the game's file) with both settings switched on
/// for every menu scene ([`with_live_cloth_compiled`]), and the number of
/// scenes written or changed: ONE value of its DATA changes, the key values
/// text; every other value and every other block is the game's own. None when
/// every menu scene already has both. Refused ([`MODEL_FORM`]) when the file
/// does not read, the key values cannot take the settings, or the written
/// file does not read back as exactly that.
pub fn model_with_live_cloth(raw: &[u8]) -> Result<Option<(Vec<u8>, usize)>> {
    let form = || invalid(MODEL_FORM);
    let payload = |bytes: &[u8], name: &str| -> Result<Vec<u8>> {
        let layout = container::layout(bytes).map_err(|_| form())?;
        let block = container::unique(&layout.blocks, name).map_err(|_| form())?;
        Ok(container::payload(bytes, block).map_err(|_| form())?.to_vec())
    };
    let doc = binary::decode(&payload(raw, "DATA")?).map_err(|_| form())?;
    let text = doc.root.get("m_modelInfo").and_then(|info| info.get("m_keyValueText")).and_then(|value| value.string().ok()).ok_or_else(form)?.to_owned();
    let (written, scenes) = with_live_cloth_compiled(&text).map_err(|_| form())?;
    if scenes == 0 {
        return Ok(None);
    }
    let mut root = doc.root.clone();
    root.get_mut("m_modelInfo").and_then(|info| info.get_mut("m_keyValueText")).ok_or_else(form)?.kind = Kind::String(written);
    let data = binary::encode(&root, doc.format_guid).map_err(|_| form())?;
    let bytes = container::rebuild(raw, &BTreeMap::from([("DATA".to_owned(), data)])).map_err(|_| form())?;
    // Read back: the data is the game's with that one text changed, and every
    // other block is the game's own bytes.
    if !binary::decode(&payload(&bytes, "DATA")?).map_err(|_| form())?.root.canonical_eq(&root) {
        return Err(form());
    }
    let (before, after) = (container::layout(raw).map_err(|_| form())?, container::layout(&bytes).map_err(|_| form())?);
    if before.blocks.len() != after.blocks.len() {
        return Err(form());
    }
    for (was, now) in before.blocks.iter().zip(&after.blocks) {
        if was.name != now.name || (was.name != "DATA" && container::payload(raw, was).map_err(|_| form())? != container::payload(&bytes, now).map_err(|_| form())?) {
            return Err(form());
        }
    }
    Ok(Some((bytes, scenes)))
}

/// The hero's own model as a build carries it (`model`: the hero's model
/// path, compiled or not), its receipt entry first. None when the model has
/// no cloth, or already keeps its cloth live on every menu scene.
///
/// None too when the model cannot be read or cannot take the settings as the
/// game stores it now ([`MODEL_FORM`]): a build carries the model without
/// being asked, so it never stops for it. The hero's model then stays the
/// game's file, and the page says that the cloth can stay behind
/// (`motion::MenuCloth::refused`).
pub fn carried(archive: &Vpk, model: &str) -> Result<Option<(ModelEntry, Vec<u8>)>> {
    let target = compiled(model)?;
    let Ok(raw) = read(archive, &target) else { return Ok(None) };
    if !has_cloth(&raw) {
        return Ok(None);
    }
    Ok(model_with_live_cloth(&raw).ok().flatten().map(|(bytes, scenes)| (ModelEntry { target, scenes, original_sha256: sha(&raw), output_sha256: sha(&bytes) }, bytes)))
}

/// [`with_live_cloth`], with the faults of reading and writing the source.
fn written(text: &str) -> Result<(String, usize)> {
    let document = Document::parse(text).map_err(|e| invalid(e.to_string()))?;
    let entries: Vec<&Node> = document.objects(Some("GenericGameData")).into_iter().filter(|n| n.get("game_class").and_then(Node::scalar) == Some(CLASS)).collect();
    let (edits, changed) = match entries.as_slice() {
        [] => {
            let lists = document.objects(Some("GameDataList"));
            let [list] = lists.as_slice() else { return Ok((text.to_owned(), 0)) };
            let Some(children) = list.get("children") else { return Ok((text.to_owned(), 0)) };
            let Some(items) = children.array() else { return Ok((text.to_owned(), 0)) };
            let tabs = indent_at(text, list.start) + "\t";
            let mut out: String = items.iter().map(|i| format!("{tabs}\t{},\n", &text[i.start..i.end])).collect();
            let scenes: String = SCENES.iter().map(|name| scene(&format!("{tabs}\t\t\t\t"), name)).collect();
            out.push_str(&format!("{tabs}\t{{\n{tabs}\t\t_class = \"GenericGameData\"\n{tabs}\t\tname = \"\"\n{tabs}\t\tgame_class = \"{CLASS}\"\n{tabs}\t\tgame_keys = \n{tabs}\t\t{{\n{tabs}\t\t\tm_scenes = \n{tabs}\t\t\t{{\n{scenes}{tabs}\t\t\t}}\n{tabs}\t\t}}\n{tabs}\t}},\n"));
            (vec![Edit { start: children.start, end: children.end, replacement: format!("\n{tabs}[\n{out}{tabs}]") }], SCENES.len())
        }
        [entry] => {
            let Some(keys) = entry.get("game_keys").filter(|k| k.object().is_some()) else { return Ok((text.to_owned(), 0)) };
            in_scene_data(text, keys)
        }
        _ => return Ok((text.to_owned(), 0)),
    };
    if edits.is_empty() {
        return Ok((text.to_owned(), 0));
    }
    Ok((document.apply(&edits).map_err(|e| invalid(e.to_string()))?, changed))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "<!-- kv3 encoding:text:version{e21c7f3c-8a33-41c5-9977-a76d3a32aa0d} format:modeldoc29:version{3cec427c-1b0e-4d48-a90a-0436f33a6041} -->\n{\n\trootNode = \n\t{\n\t\t_class = \"RootNode\"\n\t\tchildren = \n\t\t[\n";
    const TAIL: &str = "\t\t]\n\t}\n}\n";
    const OTHER: &str = "\t\t\t\t\t{\n\t\t\t\t\t\t_class = \"GenericGameData\"\n\t\t\t\t\t\tname = \"\"\n\t\t\t\t\t\tgame_class = \"prop_data\"\n\t\t\t\t\t\tgame_keys = \n\t\t\t\t\t\t{\n\t\t\t\t\t\t\thealth = 100.0\n\t\t\t\t\t\t}\n\t\t\t\t\t},\n";

    /// A model source whose game data list holds `OTHER` and a scene entry with `scenes` as its `m_scenes` rows.
    fn model(scenes: Option<&str>) -> String {
        let entry = scenes.map(|rows| format!("\t\t\t\t\t{{\n\t\t\t\t\t\t_class = \"GenericGameData\"\n\t\t\t\t\t\tname = \"\"\n\t\t\t\t\t\tgame_class = \"{CLASS}\"\n\t\t\t\t\t\tgame_keys = \n\t\t\t\t\t\t{{\n\t\t\t\t\t\t\tm_scenes = \n\t\t\t\t\t\t\t{{\n{rows}\t\t\t\t\t\t\t}}\n\t\t\t\t\t\t}}\n\t\t\t\t\t}},\n")).unwrap_or_default();
        format!("{HEAD}\t\t\t{{\n\t\t\t\t_class = \"GameDataList\"\n\t\t\t\tchildren = \n\t\t\t\t[\n{OTHER}{entry}\t\t\t\t]\n\t\t\t}},\n{TAIL}")
    }
    const REVEAL: &str = "\t\t\t\t\t\t\t\thero_reveal = \n\t\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t\tm_settings = \n\t\t\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t\t\thero_root = \n\t\t\t\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t\t\t\tm_bDontPreSettleCloth = true\n\t\t\t\t\t\t\t\t\t\t\tm_bDisableFreezeCloth = true\n\t\t\t\t\t\t\t\t\t\t}\n\t\t\t\t\t\t\t\t\t}\n\t\t\t\t\t\t\t\t}\n";

    /// The scene names of the one scene entry of `text`, in order, and a reader of `scene.entity.key`.
    fn read(text: &str) -> (Vec<String>, impl Fn(&str, &str, &str) -> Option<String>) {
        let document = Document::parse(text).unwrap();
        let rows: Vec<(String, Vec<(String, Vec<(String, String)>)>)> = {
            let entries: Vec<&Node> = document.objects(Some("GenericGameData")).into_iter().filter(|n| n.get("game_class").and_then(Node::scalar) == Some(CLASS)).collect();
            assert_eq!(entries.len(), 1, "{text}");
            let scenes = entries[0].get("game_keys").unwrap().get("m_scenes").unwrap().object().unwrap();
            scenes
                .iter()
                .map(|(name, node)| {
                    let listed = node.get("m_settings").unwrap().object().unwrap();
                    (name.clone(), listed.iter().map(|(entity, keys)| (entity.clone(), keys.object().unwrap().iter().map(|(k, v)| (k.clone(), v.scalar().unwrap_or_default().to_owned())).collect())).collect())
                })
                .collect()
        };
        let names = rows.iter().map(|(name, _)| name.clone()).collect();
        (names, move |scene: &str, entity: &str, key: &str| rows.iter().find(|(n, _)| n == scene)?.1.iter().find(|(e, _)| e == entity)?.1.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
    }
    fn all_live(text: &str) {
        let (_, value) = read(text);
        for name in SCENES {
            for key in SETTINGS {
                assert_eq!(value(name, ENTITY, key).as_deref(), Some("true"), "{name} {key}\n{text}");
            }
        }
    }

    #[test]
    fn every_menu_scene_is_written_in_front_of_the_models_own_scenes() {
        let source = model(Some(REVEAL));
        let (out, changed) = with_live_cloth(&source).unwrap();
        assert_eq!(changed, SCENES.len());
        let (names, _) = read(&out);
        assert_eq!(names, SCENES.iter().copied().chain(["hero_reveal"]).collect::<Vec<_>>());
        all_live(&out);
        // The model's own scene and the other game data are as they were.
        assert!(out.contains(REVEAL) && out.contains(OTHER), "{out}");
        // The written text is laid out like the model's own.
        assert!(out.contains("\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\thero_selection = \n\t\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t\tm_settings = \n"), "{out}");
        assert!(out.contains("\t\t\t\t\t\t\t\t}\n\t\t\t\t\t\t\t\thero_reveal = \n"), "{out}");
        // A second run changes nothing.
        assert_eq!(with_live_cloth(&out).unwrap(), (out.clone(), 0));
    }

    #[test]
    fn a_scene_the_model_already_has_keeps_its_other_settings() {
        let own = "\t\t\t\t\t\t\t\thero_selection = \n\t\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t\tm_settings = \n\t\t\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t\t\thero_root = \n\t\t\t\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t\t\t\tm_bDontPreSettleCloth = false\n\t\t\t\t\t\t\t\t\t\t\tm_bDisableFreezeCloth = false\n\t\t\t\t\t\t\t\t\t\t}\n\t\t\t\t\t\t\t\t\t}\n\t\t\t\t\t\t\t\t}\n\t\t\t\t\t\t\t\tmainmenu = \n\t\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t\tm_settings = \n\t\t\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t\t\thero_mid = \n\t\t\t\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t\t\t\tm_strAttachmentName = \"\"\n\t\t\t\t\t\t\t\t\t\t\tm_flFOV = 31.5\n\t\t\t\t\t\t\t\t\t\t}\n\t\t\t\t\t\t\t\t\t}\n\t\t\t\t\t\t\t\t}\n";
        let source = model(Some(&format!("{own}{REVEAL}")));
        let (out, changed) = with_live_cloth(&source).unwrap();
        assert_eq!(changed, SCENES.len());
        all_live(&out);
        let (names, value) = read(&out);
        // The six new ones first, then the model's own in their order.
        assert_eq!(names, ["hero_select", "shop", "profile", "main_menu", "hero_info", "matchmaking", "hero_selection", "mainmenu", "hero_reveal"]);
        // The other entity of the scene gets the settings too and keeps its camera.
        assert_eq!(value("mainmenu", "hero_mid", "m_flFOV").as_deref(), Some("31.5"));
        assert_eq!(value("mainmenu", "hero_mid", "m_strAttachmentName").as_deref(), Some(""));
        for key in SETTINGS {
            assert_eq!(value("mainmenu", "hero_mid", key).as_deref(), Some("true"));
        }
        assert!(out.contains("\t\t\t\t\t\t\t\t\t\t\tm_flFOV = 31.5\n\t\t\t\t\t\t\t\t\t\t\tm_bDontPreSettleCloth = true\n\t\t\t\t\t\t\t\t\t\t\tm_bDisableFreezeCloth = true\n\t\t\t\t\t\t\t\t\t\t}\n\t\t\t\t\t\t\t\t\t\thero_root = \n"), "{out}");
        assert_eq!(with_live_cloth(&out).unwrap(), (out.clone(), 0));
    }

    #[test]
    fn a_model_without_scene_settings_gets_the_whole_entry() {
        let source = model(None);
        let (out, changed) = with_live_cloth(&source).unwrap();
        assert_eq!(changed, SCENES.len());
        let (names, _) = read(&out);
        assert_eq!(names, SCENES);
        all_live(&out);
        // After the list's other entries, which are as they were.
        assert!(out.contains(&format!("{OTHER}\t\t\t\t\t{{\n\t\t\t\t\t\t_class = \"GenericGameData\"\n\t\t\t\t\t\tname = \"\"\n\t\t\t\t\t\tgame_class = \"{CLASS}\"\n")), "{out}");
        assert_eq!(with_live_cloth(&out).unwrap(), (out.clone(), 0));
        // An entry without scenes gets them.
        let bare = source.replace(OTHER, &format!("{OTHER}\t\t\t\t\t{{\n\t\t\t\t\t\t_class = \"GenericGameData\"\n\t\t\t\t\t\tname = \"\"\n\t\t\t\t\t\tgame_class = \"{CLASS}\"\n\t\t\t\t\t\tgame_keys = \n\t\t\t\t\t\t{{\n\t\t\t\t\t\t\tm_other = 1\n\t\t\t\t\t\t}}\n\t\t\t\t\t}},\n"));
        let (out, changed) = with_live_cloth(&bare).unwrap();
        assert_eq!(changed, SCENES.len());
        all_live(&out);
        assert!(out.contains("\t\t\t\t\t\t\tm_other = 1\n\t\t\t\t\t\t\tm_scenes = \n\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\thero_selection = \n"), "{out}");
    }

    const KEYS_HEAD: &str = "<!-- kv3 encoding:text:version{e21c7f3c-8a33-41c5-9977-a76d3a32aa0d} format:vmdlkeys4:version{9f5c1002-f19f-470c-bd42-c3e1c0a8f3f5} -->\n{\n\tAttachmentCameraData = \n\t[\n\t]\n\tTaggedSoundSettings_t = \n\t{\n\t\tm_flVolume = 1.0\n\t}\n";
    const KEYS_REVEAL: &str = "\t\t\thero_reveal = \n\t\t\t{\n\t\t\t\tm_settings = \n\t\t\t\t{\n\t\t\t\t\thero_root = \n\t\t\t\t\t{\n\t\t\t\t\t\tm_bDontPreSettleCloth = true\n\t\t\t\t\t\tm_bDisableFreezeCloth = true\n\t\t\t\t\t\tm_strAttachmentName = \"portrait_camera_attach\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n";
    const KEYS_RULES: &str = "\tBoneConstraintList = \n\t[\n\t]\n";
    /// A compiled model's key values: `scenes` are the rows of its scene data (none: no entry), `tail` its last sections.
    fn keys(scenes: Option<&str>, tail: &str) -> String {
        let entry = scenes.map(|rows| format!("\t{CLASS} = \n\t{{\n\t\tm_scenes = \n\t\t{{\n{rows}\t\t}}\n\t}}\n")).unwrap_or_default();
        format!("{KEYS_HEAD}{entry}{tail}}}\n")
    }
    /// The same change written into a source: its `game_keys`, one tab deep as in compiled key values.
    fn compiled_from_source(scenes: Option<&str>) -> String {
        // Source rows stand five tabs deeper than compiled ones.
        let deeper = |rows: &str| rows.lines().map(|line| format!("\t\t\t\t\t{line}\n")).collect::<String>();
        let (out, _) = with_live_cloth(&model(scenes.map(deeper).as_deref())).unwrap();
        let document = Document::parse(out.as_str()).unwrap();
        let entry = document.objects(Some("GenericGameData")).into_iter().find(|n| n.get("game_class").and_then(Node::scalar) == Some(CLASS)).unwrap();
        let keys = entry.get("game_keys").unwrap();
        // The object's own lines, five tabs shallower.
        let body: String = out[keys.start..keys.end].lines().map(|line| format!("{}\n", line.strip_prefix("\t\t\t\t\t").unwrap_or(line))).collect();
        format!("\t{CLASS} = \n\t{}", body.trim_start_matches('\t'))
    }

    #[test]
    fn a_compiled_models_key_values_get_what_the_compiler_leaves_of_the_written_source() {
        // The hero's entry with its reveal scene only: the eight scenes in front, the reveal as it was.
        let source = keys(Some(KEYS_REVEAL), KEYS_RULES);
        let (out, changed) = with_live_cloth_compiled(&source).unwrap();
        assert_eq!(changed, SCENES.len());
        assert_eq!(out, keys(Some(&format!("{}{KEYS_REVEAL}", SCENES.iter().map(|name| scene("\t\t\t", name)).collect::<String>())), KEYS_RULES));
        // The very object a source's `game_keys` holds after the build's own step.
        assert!(out.contains(&compiled_from_source(Some(KEYS_REVEAL))), "{out}");
        assert!(out.contains("\t\t{\n\t\t\thero_selection = \n\t\t\t{\n\t\t\t\tm_settings = \n\t\t\t\t{\n\t\t\t\t\thero_root = \n\t\t\t\t\t{\n\t\t\t\t\t\tm_bDontPreSettleCloth = true\n"), "{out}");
        // A second run changes nothing.
        assert_eq!(with_live_cloth_compiled(&out).unwrap(), (out.clone(), 0));

        // A scene the model has, switched off there, with a camera on another one.
        let own = "\t\t\thero_selection = \n\t\t\t{\n\t\t\t\tm_settings = \n\t\t\t\t{\n\t\t\t\t\thero_root = \n\t\t\t\t\t{\n\t\t\t\t\t\tm_bDontPreSettleCloth = false\n\t\t\t\t\t\tm_bDisableFreezeCloth = false\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t\tmainmenu = \n\t\t\t{\n\t\t\t\tm_settings = \n\t\t\t\t{\n\t\t\t\t\thero_mid = \n\t\t\t\t\t{\n\t\t\t\t\t\tm_flFOV = 31.5\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n";
        let rows = format!("{own}{KEYS_REVEAL}");
        let (out, changed) = with_live_cloth_compiled(&keys(Some(&rows), "")).unwrap();
        assert_eq!(changed, SCENES.len());
        assert!(out.contains(&compiled_from_source(Some(&rows))), "{out}");
        assert!(out.contains("\t\t\t\t\t\tm_flFOV = 31.5\n\t\t\t\t\t\tm_bDontPreSettleCloth = true\n\t\t\t\t\t\tm_bDisableFreezeCloth = true\n\t\t\t\t\t}\n\t\t\t\t\thero_root = \n") && out.contains(KEYS_REVEAL), "{out}");
        assert_eq!(with_live_cloth_compiled(&out).unwrap(), (out.clone(), 0));
    }

    #[test]
    fn a_compiled_model_without_scene_data_gets_the_whole_entry_after_its_game_data() {
        let whole = compiled_from_source(None);
        assert!(whole.starts_with(&format!("\t{CLASS} = \n\t{{\n\t\tm_scenes = \n\t\t{{\n\t\t\thero_selection = \n")) && whole.ends_with("\t\t}\n\t}\n"), "{whole}");
        // In front of the bone rules; in front of the physics markup when the model has it; at the end without both.
        let markup = "\tCPhysicsBodyGameMarkupData = \n\t{\n\t}\n";
        for (tail, before) in [(KEYS_RULES.to_owned(), KEYS_RULES), (format!("{markup}{KEYS_RULES}"), markup), (String::new(), "}\n")] {
            let (out, changed) = with_live_cloth_compiled(&keys(None, &tail)).unwrap();
            assert_eq!(changed, SCENES.len());
            assert_eq!(out, format!("{KEYS_HEAD}{whole}{tail}}}\n"), "{tail:?}");
            assert!(out.contains(&format!("{whole}{before}")));
            assert_eq!(with_live_cloth_compiled(&out).unwrap(), (out.clone(), 0));
        }
    }

    #[test]
    fn compiled_key_values_that_cannot_take_the_settings_are_refused() {
        assert!(with_live_cloth_compiled("not key values").is_err());
        assert!(with_live_cloth_compiled(&keys(Some(KEYS_REVEAL), KEYS_RULES)[..120]).is_err());
        // The entry, or its scenes, in another form.
        let odd = keys(None, &format!("\t{CLASS} = 3\n"));
        assert!(with_live_cloth_compiled(&odd).is_err(), "{odd}");
        let odd = keys(None, &format!("\t{CLASS} = \n\t{{\n\t\tm_scenes = 3\n\t}}\n"));
        assert!(with_live_cloth_compiled(&odd).is_err(), "{odd}");
    }

    const GUID: [u8; 16] = [0x7c, 0x16, 0x12, 0x74, 0xe9, 0x06, 0x98, 0x46, 0xaf, 0xf2, 0xe6, 0x3e, 0xb5, 0x90, 0x37, 0xe7];
    fn value(kind: Kind) -> deadlock_resource::Value {
        deadlock_resource::Value::new(kind)
    }
    fn object(rows: Vec<(&str, deadlock_resource::Value)>) -> deadlock_resource::Value {
        value(Kind::Object(rows.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()))
    }
    /// A compiled resource holding `blocks` in order (16-byte aligned payloads).
    fn container_of(blocks: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut out = vec![0u8; 16 + 12 * blocks.len()];
        out[4..6].copy_from_slice(&12u16.to_le_bytes());
        out[8..12].copy_from_slice(&8u32.to_le_bytes());
        out[12..16].copy_from_slice(&(blocks.len() as u32).to_le_bytes());
        for (n, (name, bytes)) in blocks.iter().enumerate() {
            out.resize((out.len() + 15) & !15, 0);
            let start = out.len();
            out.extend_from_slice(bytes);
            let entry = 16 + 12 * n;
            out[entry..entry + 4].copy_from_slice(name.as_bytes());
            out[entry + 4..entry + 8].copy_from_slice(&((start - entry - 4) as u32).to_le_bytes());
            out[entry + 8..entry + 12].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        }
        let size = out.len() as u32;
        out[..4].copy_from_slice(&size.to_le_bytes());
        out
    }
    /// A compiled model: references, physics (with one cloth piece, or none), its data (with `text` as the
    /// key values of its model info, or without a model info) and a buffer of every byte value.
    fn compiled_model(text: Option<&str>, cloth: bool) -> Vec<u8> {
        let piece = if cloth { object(vec![("m_CtrlName", value(Kind::Array(vec![value(Kind::String("strap_0".into()))])))]) } else { value(Kind::Null) };
        let mut data = vec![("m_name", value(Kind::String("models/heroes/test/test.vmdl".into())))];
        if let Some(text) = text {
            data.push(("m_modelInfo", object(vec![("m_flMaxEyeDeflection", value(Kind::F64(0.5))), ("m_keyValueText", value(Kind::String(text.into()))), ("m_nFlags", value(Kind::I64(7)))])));
        }
        data.push(("m_refMeshes", value(Kind::Array(vec![value(Kind::String("a".into()))]))));
        container_of(&[
            ("RERL", vec![7; 23]),
            ("PHYS", binary::encode(&object(vec![("m_pFeModel", piece)]), GUID).unwrap()),
            ("DATA", binary::encode(&object(data), GUID).unwrap()),
            ("MBUF", (0..=255).collect()),
        ])
    }
    fn data_of(raw: &[u8]) -> deadlock_resource::Value {
        let layout = container::layout(raw).unwrap();
        binary::decode(container::payload(raw, container::unique(&layout.blocks, "DATA").unwrap()).unwrap()).unwrap().root
    }

    #[test]
    fn a_compiled_model_changes_in_its_key_values_text_only() {
        let text = keys(Some(KEYS_REVEAL), KEYS_RULES);
        let game = compiled_model(Some(&text), true);
        assert!(has_cloth(&game) && !has_cloth(&compiled_model(Some(&text), false)));
        let (ours, scenes) = model_with_live_cloth(&game).unwrap().unwrap();
        assert_eq!(scenes, SCENES.len());
        // The text is the one the writer of key values gives; every other value of the data is the game's.
        let (before, after) = (data_of(&game), data_of(&ours));
        let read = |data: &deadlock_resource::Value| data.get("m_modelInfo").unwrap().get("m_keyValueText").unwrap().string().unwrap().to_owned();
        assert_eq!(read(&after), with_live_cloth_compiled(&text).unwrap().0);
        let mut same = after.clone();
        same.get_mut("m_modelInfo").unwrap().get_mut("m_keyValueText").unwrap().kind = Kind::String(text.clone());
        assert!(same.canonical_eq(&before));
        // Every other block is the game's own bytes, in the game's order.
        let (was, now) = (container::layout(&game).unwrap(), container::layout(&ours).unwrap());
        assert_eq!(was.blocks.iter().map(|b| &b.name).collect::<Vec<_>>(), now.blocks.iter().map(|b| &b.name).collect::<Vec<_>>());
        for (a, b) in was.blocks.iter().zip(&now.blocks).filter(|(a, _)| a.name != "DATA") {
            assert_eq!(container::payload(&game, a).unwrap(), container::payload(&ours, b).unwrap(), "{}", a.name);
        }
        // Written twice it is the same file, and a model that has them all is left alone.
        assert_eq!(model_with_live_cloth(&game).unwrap().unwrap().0, ours);
        assert_eq!(model_with_live_cloth(&ours).unwrap(), None);
    }

    #[test]
    fn a_compiled_model_the_settings_cannot_be_written_into_is_refused() {
        let refused = |raw: &[u8]| model_with_live_cloth(raw).err().map(|e| e.to_string()).unwrap_or_default();
        // Not a compiled resource; no model info; key values that do not read, or whose scene data is not the known shape.
        assert!(refused(b"not a model").contains(MODEL_FORM));
        assert!(refused(&compiled_model(None, true)).contains(MODEL_FORM));
        assert!(refused(&compiled_model(Some("not key values"), true)).contains(MODEL_FORM));
        let odd = keys(None, &format!("\t{CLASS} = \n\t{{\n\t\tm_scenes = 3\n\t}}\n"));
        assert!(refused(&compiled_model(Some(&odd), true)).contains(MODEL_FORM));
        // Two data blocks: which one the game reads is not known.
        let twice = container_of(&[("DATA", binary::encode(&object(vec![]), GUID).unwrap()), ("DATA", binary::encode(&object(vec![]), GUID).unwrap())]);
        assert!(refused(&twice).contains(MODEL_FORM));
    }

    #[test]
    fn a_model_source_the_step_cannot_place_them_in_is_left_as_it_is() {
        // No game data list.
        let none = format!("{HEAD}{TAIL}");
        assert_eq!(with_live_cloth(&none).unwrap(), (none.clone(), 0));
        // Two entries of the class.
        let twice = model(Some(REVEAL)).replace(OTHER, &format!("\t\t\t\t\t{{\n\t\t\t\t\t\t_class = \"GenericGameData\"\n\t\t\t\t\t\tname = \"\"\n\t\t\t\t\t\tgame_class = \"{CLASS}\"\n\t\t\t\t\t\tgame_keys = \n\t\t\t\t\t\t{{\n\t\t\t\t\t\t}}\n\t\t\t\t\t}},\n"));
        assert_eq!(with_live_cloth(&twice).unwrap(), (twice.clone(), 0));
        // Not a model source at all, or one cut off: left alone, and the build goes on.
        assert_eq!(with_live_cloth("not a model").unwrap(), ("not a model".to_owned(), 0));
        let cut = &model(Some(REVEAL))[..400];
        assert_eq!(with_live_cloth(cut).unwrap(), (cut.to_owned(), 0));
    }
}
