//! `row_states`: for a page that opens, whether a build takes what was prepared or made for each saved row of the project:
//! its ability objects and its clips made from an animation (`deadlock_preparation::row_state`), and whether the game's clip is
//! one that can be made at all (`made_clips::refusal`), and as the row says (`made_clips::choice_refusal`). No Blender, no geometry
//! and no lease. What else a build may refuse of a row (an object the hero does not have, a held moment past the end of the
//! animation) is not told here.
use crate::app::{AppError, Application, Result};
use deadlock_components::{ability_objects::object_root, hero_clips::Lists, made_clips::{self, MadeInputs}};
use deadlock_core::CancellationToken;
use deadlock_preparation::{ability_object, clip_making, row_state::RowState};
use deadlock_project::{made_clip::MadeClip, Project};
use serde::Serialize;
use std::path::Path;

/// One saved row, switched on or off. A row without a file has no state and is left out.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SavedRow {
    /// Its place in the project's list (`ability_objects`, `animations`).
    pub index: usize,
    pub target: String,
    pub source: String,
    #[serde(flatten)]
    pub state: RowState,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RowStates {
    pub objects: Vec<SavedRow>,
    pub clips: Vec<SavedRow>,
}

impl Application {
    pub fn row_states(&self, project: &Project) -> Result<RowStates> {
        let root = deadlock_pipeline::workspace::root(&self.settings()?, project)?;
        let customization = &project.customization;
        let objects = customization.ability_objects.iter().flatten().enumerate().filter(|(_, row)| !row.source.trim().is_empty()).map(|(index, row)| {
            let target = deadlock_project::ability_objects::target_path(&row.target).map_err(|e| AppError::validation("Choose one of the hero's ability objects", e))?;
            let state = ability_object::state(&ability_object::folder(&root, &target), Path::new(&row.source), &object_root(&target));
            Ok(SavedRow { index, target: row.target.clone(), source: row.source.clone(), state })
        }).collect::<Result<_>>()?;
        let inputs = MadeInputs::for_project(root.clone(), project);
        let lists = Lists::default();
        let clips = customization.animations.iter().flatten().enumerate().filter_map(|(index, row)| {
            let (made, source) = (row.made.as_ref()?, row.source.as_ref().filter(|source| !source.trim().is_empty())?);
            let target = row.target.clone().unwrap_or_default();
            let state = match clip_making::state(&inputs.project_root, Path::new(source), &inputs.fit, made) {
                told @ (RowState::Missing { .. } | RowState::Refused { .. }) => told,
                told => self.unmakeable(project, &target, made, &lists).map_or(told, |reason| RowState::Refused { reason }),
            };
            Some(SavedRow { index, target, source: source.clone(), state })
        }).collect();
        Ok(RowStates { objects, clips })
    }
    /// Why the game's clip `target` cannot be made from an animation, or not as `made` says. A clip that cannot be read tells nothing.
    fn unmakeable(&self, project: &Project, target: &str, made: &MadeClip, lists: &Lists) -> Option<String> {
        let archive = self.clip_archive().ok()?;
        if let Some(reason) = made_clips::refusal(&archive, target).ok()? {
            return Some(reason.to_owned());
        }
        made_clips::choice_refusal(&archive, &project.original_model, target, made, lists, &CancellationToken::new()).ok()?
    }
}

#[cfg(feature = "desktop")]
pub mod commands {
    use super::*;
    #[tauri::command]
    pub async fn row_states(state: tauri::State<'_, std::sync::Arc<Application>>, project: Project) -> Result<RowStates> {
        let app = state.inner().clone();
        tauri::async_runtime::spawn_blocking(move || app.row_states(&project)).await.map_err(|e| AppError::new("internal", "The native catalog worker stopped", e))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadlock_core::process::{CommandSpec, ProcessResult, ToolExecutor};
    use serde_json::{json, Value};
    use std::fs;

    /// Blender's part of a preparation: one triangle.
    struct Triangle;
    impl ToolExecutor for Triangle {
        fn run(&self, spec: &CommandSpec) -> deadlock_core::Result<ProcessResult> {
            let job: Value = serde_json::from_slice(&fs::read(spec.args.last().unwrap()).unwrap()).unwrap();
            let packet = json!({"version": ability_object::PACKET_VERSION, "unit_metres": 1., "materials": {},
                "meshes": [{"name": "m", "positions": [[1, 0, 0], [0, 0, 0], [0, 1, 0]], "normals": [[0, 0, 1], [0, 0, 1], [0, 0, 1]], "faces": []}]});
            fs::write(job["packet"].as_str().unwrap(), packet.to_string()).unwrap();
            fs::write(job["result"].as_str().unwrap(), json!({"status": "ok", "meshes": 1, "vertices": 3, "triangles": 1, "materials": 0}).to_string()).unwrap();
            Ok(ProcessResult { command_id: "fixture".into(), code: Some(0), success: true, stdout_path: "".into(), stderr_path: "".into(), receipt_path: "".into(),
                elapsed_ns: 1, stdout_bytes: 0, stderr_bytes: 0, dropped_live_events: 0 })
        }
    }
    /// A clip of the game, added on top of others when `additive`.
    fn game_clip(additive: bool) -> Vec<u8> {
        use deadlock_resource::{binary, container, Kind, Value};
        let archive = deadlock_vpk::Vpk::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures/components_dir.vpk")).unwrap();
        let raw = archive.read("models/heroes_wip/test/idle.vnmclip_c").unwrap();
        let layout = container::layout(&raw).unwrap();
        let mut doc = binary::decode(container::payload(&raw, container::unique(&layout.blocks, "DATA").unwrap()).unwrap()).unwrap();
        let guid = doc.format_guid;
        let Kind::Object(rows) = &mut doc.root.kind else { panic!() };
        rows.iter_mut().find(|(k, _)| k == "m_bIsAdditive").unwrap().1 = Value::new(Kind::Bool(additive));
        container::rebuild(&raw, &std::collections::BTreeMap::from([("DATA".to_string(), binary::encode(&doc.root, guid).unwrap())])).unwrap()
    }
    /// One question tells every saved row, each by its place in the project.
    #[test]
    fn one_question_tells_the_state_of_every_saved_row() {
        let temp = tempfile::tempdir().unwrap();
        let home = deadlock_project::asset_paths::resolve(temp.path()).unwrap();
        let app = Application::new(home.join("app")).unwrap();
        let [wand, bin, lost, moves] = ["wand.gltf", "wand.bin", "lost.fbx", "moves.blend"].map(|name| home.join(name));
        for (file, content) in [(&wand, r#"{"buffers":[{"uri":"wand.bin"}]}"#), (&bin, "points"), (&moves, "moves")] { fs::write(file, content).unwrap(); }
        let prepared = home.join("prepared");
        fs::create_dir(&prepared).unwrap();
        let fit = prepared.join(clip_making::FIT_FILE);
        fs::write(&fit, json!({"policy": clip_making::FIT_POLICY}).to_string()).unwrap();
        let object = |name: &str, source: &str, enabled: bool| json!({"target": format!("models/abilities/{name}.vmdl"), "source": source, "enabled": enabled});
        let made = |action: &str, source: &Path| json!({"target": format!("models/heroes/a/{action}.vnmclip_c"), "source": source, "made": {"action": action}});
        let mut project = Project::default();
        project.original_model = "models/heroes/a/a.vmdl_c".into();
        project.preparation_report = prepared.join("preparation-report.json").display().to_string();
        project.dmx = prepared.join("prepared.dmx").display().to_string();
        project.customization = serde_json::from_value(json!({"enabled": true,
            "ability_objects": [object("empty", "", true), object("wand", wand.to_str().unwrap(), true), object("lost", lost.to_str().unwrap(), true), object("off", wand.to_str().unwrap(), false)],
            "animations": [{"target": "models/heroes/a/idle.vnmclip_c", "source": home.join("idle.vnmclip_c")}, made("wave", &moves), made("run", &moves), made("jump", &lost.with_extension("blend"))]})).unwrap();
        assert!(app.row_states(&project).is_err(), "no workspace is chosen");
        let mut settings = app.settings().unwrap();
        settings.workspace = home.join("workspace").display().to_string();
        app.save_settings(&settings).unwrap();
        let root = deadlock_pipeline::workspace::root(&settings, &project).unwrap();
        let bridge = deadlock_preparation::blender::BlenderBridge { executable: home.join("blender.exe"), executor: std::sync::Arc::new(Triangle) };
        let (target, cancel) = ("models/abilities/wand.vmdl", CancellationToken::new());
        ability_object::prepare(&bridge, &wand, &ability_object::folder(&root, target), &object_root(target), &cancel).unwrap();
        let export = serde_json::from_value(json!({"policy": clip_making::PACKET_POLICY, "action": "wave", "fps": 30., "length": 1., "bones": [], "samples": [{"time": 0., "bones": {}}]})).unwrap();
        clip_making::store_packet(&root, &moves, &fit, &deadlock_project::made_clip::MadeClip::new("wave"), &export, &cancel).unwrap();
        // As the page gets it: the row's place, then its state, and a path or a reason.
        let asked = |project: &Project| {
            let answer = serde_json::to_value(app.row_states(project).unwrap()).unwrap();
            ["objects", "clips"].map(|list| answer[list].as_array().unwrap().iter().map(|row| {
                let more = row.get("file").or(row.get("reason")).and_then(Value::as_str).unwrap_or_default();
                format!("{} {} {more}", row["index"], row["state"].as_str().unwrap()).trim_end().to_owned()
            }).collect::<Vec<_>>())
        };
        let [objects, clips] = asked(&project);
        assert_eq!(objects, ["1 fine".to_owned(), format!("2 missing {}", lost.display()), "3 again".to_owned()]);
        assert_eq!(clips, ["1 fine".to_owned(), "2 again".to_owned(), format!("3 missing {}", lost.with_extension("blend").display())]);
        // The game adds the wave on top of other clips: no animation can make it. The other clip is one that can be made.
        let tree = home.join("game");
        fs::create_dir_all(tree.join("models/heroes/a")).unwrap();
        for (action, additive) in [("wave", true), ("run", false)] {
            fs::write(tree.join(format!("models/heroes/a/{action}.vnmclip_c")), game_clip(additive)).unwrap();
        }
        let fixture = deadlock_vpk::Vpk::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/deadlock-components/tests/fixtures/components_dir.vpk")).unwrap();
        fs::write(tree.join("models/heroes/a/a.vmdl_c"), fixture.read("models/heroes_wip/test/test.vmdl_c").unwrap()).unwrap();
        settings.pak = home.join("pak02_dir.vpk").display().to_string();
        deadlock_vpk::write_vpk(&tree, &["wave.vnmclip_c", "run.vnmclip_c", "a.vmdl_c"].map(|file| format!("models/heroes/a/{file}")), Path::new(&settings.pak), None, 2, &mut || Ok(())).unwrap();
        app.save_settings(&settings).unwrap();
        let [_, clips] = asked(&project);
        assert_eq!(clips, [format!("1 refused {}", clip_making::ADDITIVE), "2 again".to_owned(), format!("3 missing {}", lost.with_extension("blend").display())]);
        // Also where nothing was made for it: to make it again would not help, and its own report says so.
        let mut other = project.clone();
        other.customization.animations.as_mut().unwrap()[1].made = Some(deadlock_project::made_clip::MadeClip::new("another"));
        assert_eq!(asked(&other)[1][0], format!("1 refused {}", clip_making::ADDITIVE));
        let mut looped = project.clone();
        looped.customization.animations.as_mut().unwrap()[1].made.as_mut().unwrap().way = Some(deadlock_project::taken_clip::TakenWay::Loop);
        assert_eq!(asked(&looped)[1][0], format!("1 refused {}", clip_making::ADDITIVE), "a way of playing changes nothing");
        // This one can be made, but the game plays it on no menu screen: a way of playing, or a height of the pose, is refused as the build refuses
        // it, also before it is made.
        let choice = |set: &dyn Fn(&mut deadlock_project::made_clip::MadeClip)| {
            let mut project = project.clone();
            set(project.customization.animations.as_mut().unwrap()[2].made.as_mut().unwrap());
            project
        };
        let on_a_menu = choice(&|made| made.way = Some(deadlock_project::taken_clip::TakenWay::Once));
        let raised = choice(&|made| made.pose_height = Some(deadlock_project::made_clip::PoseHeight::Feet));
        for (project, words) in [(&on_a_menu, made_clips::WAY_NOT_HERE), (&raised, made_clips::HEIGHT_NOT_HELD)] {
            let told = asked(project)[1][1].clone();
            assert!(told.starts_with(&format!("2 refused {words}")), "{told}");
            let row = project.customization.animations.as_ref().unwrap()[2].clone();
            let card = app.made_clip_report(project.clone(), row.target.clone().unwrap(), row).unwrap_err();
            assert_eq!(format!("2 refused {}", card.message), told, "its own report says the same");
        }
        for project in [&project, &other, &looped] {
            let row = project.customization.animations.as_ref().unwrap()[1].clone();
            let told = app.made_clip_report(project.clone(), row.target.clone().unwrap(), row).unwrap_err();
            assert_eq!(told.message, clip_making::ADDITIVE);
        }
        // Without the game's archive nothing is said about its clips.
        fs::remove_file(&settings.pak).unwrap();
        assert_eq!(asked(&project)[1][0], "1 fine");
        fs::remove_file(&bin).unwrap();
        fs::write(&moves, "another file").unwrap();
        let [objects, clips] = asked(&project);
        assert_eq!((&objects[0], &clips[0]), (&format!("1 missing {}", bin.display()), &"1 again".to_owned()));
        // The model was prepared again without what clips are made from.
        fs::remove_file(&fit).unwrap();
        assert_eq!(asked(&project)[1][0], format!("1 refused {}", clip_making::NO_FIT));
    }
}
