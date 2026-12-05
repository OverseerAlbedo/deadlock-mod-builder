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
use crate::invalid;
use deadlock_core::Result;
use deadlock_resource::text::{Document, Edit, Node};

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
            let Some(scenes) = keys.get("m_scenes") else {
                let edit = before_close(text, keys, |tabs| format!("{tabs}m_scenes = \n{tabs}{{\n{}{tabs}}}\n", SCENES.iter().map(|name| scene(&format!("{tabs}\t"), name)).collect::<String>()));
                return Ok((document.apply(&[edit]).map_err(|e| invalid(e.to_string()))?, SCENES.len()));
            };
            if scenes.object().is_none() {
                return Ok((text.to_owned(), 0));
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
