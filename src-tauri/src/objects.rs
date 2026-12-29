//! Extras → Objects (ability objects): the commands a page uses.
//!
//! * `ability_object_catalog`: the hero's ability objects
//!   (`deadlock_components::ability_objects::catalog`). Read-only and
//!   lease-free; kept per game archive (path, size, modification time) and
//!   hero, so opening the page again is instant. Nothing about objects runs at
//!   project open or in `discover_extras`.
//! * `prepare_ability_object`: stages the user's file and runs Blender
//!   (`deadlock_preparation::ability_object::prepare`) under the operation
//!   lease; a current preparation is reused without Blender.
//! * `ability_object_fit`: the fit view's data in one response: the game
//!   object's meshes and the user's prepared preview mesh, both as preview
//!   packets in the game object's frame, and the fit's transform. The game's
//!   object is decompiled once (under the operation lease); after that the
//!   command takes no lease, so moving a fit slider never waits for a build.
use crate::app::{AppError, Application, Result};
use deadlock_components::ability_objects::{self as objects, ObjectCatalog};
use deadlock_core::CancellationToken;
use deadlock_pipeline::ability_objects as build;
use deadlock_preparation::ability_object as preparation;
use deadlock_project::{ability_objects::ObjectFit, Project};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Messages of the Objects commands (matched by `troubleshooting.rs`; the page compares them).
pub const OBJECTS_NO_GAME: &str = "Choose the current Deadlock pak01_dir.vpk in Settings to see the hero's ability objects";
pub const OBJECTS_NO_BLENDER: &str = "Ability objects are prepared with Blender. Choose blender.exe in Settings";

type Stamp = (u64, u128);
fn stamp(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    Some((meta.len(), modified))
}
struct Kept {
    pak: String,
    stamp: Stamp,
    archive: Arc<deadlock_vpk::Vpk>,
    /// Casefolded hero model → its catalog.
    catalogs: BTreeMap<String, Arc<ObjectCatalog>>,
}
fn kept() -> &'static Mutex<Option<Kept>> {
    static KEPT: OnceLock<Mutex<Option<Kept>>> = OnceLock::new();
    KEPT.get_or_init(|| Mutex::new(None))
}
/// Whether any object catalog is kept (tests: nothing about objects runs at project open).
pub fn loaded() -> bool {
    kept().lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|k| !k.catalogs.is_empty())
}
/// What `prepare_ability_object` answers.
#[derive(Debug, Clone, Serialize)]
pub struct PreparedObject {
    /// The game model (`.vmdl`).
    pub target: String,
    pub source: String,
    /// The object's own folder in the game (its materials' prefix).
    pub root: String,
    pub prepared: preparation::Prepared,
}
/// The fit view's details (the JSON header of `ability_object_fit`'s answer).
#[derive(Debug, Clone, Serialize)]
pub struct FitView {
    pub target: String,
    /// Each preview packet in the answer's data: `game` (the game object's
    /// meshes, one packet per mesh file) or `yours` (the user's preview mesh,
    /// already through the fit), with its byte range.
    pub packets: Vec<FitPacket>,
    /// The fit's map from the prepared file's coordinates into the game
    /// object's frame, row-major (`p' = M·[p, 1]`).
    pub transform: [[f64; 4]; 4],
    /// The game object's bounds (model space, inches).
    pub game_bounds: objects::Bounds,
    /// The user's object's bounds after the fit (none before a preparation).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yours_bounds: Option<objects::Bounds>,
    /// The user's object is drawn as its lighter copy (`Packet::preview`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub yours_lighter: bool,
    /// That copy was made by another version of the scripts (`Prepared::by_these_scripts`): the page makes it anew.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub yours_older: bool,
    /// How the user's object is drawn: per material of its packet's meshes, as the build makes that material.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub yours_materials: BTreeMap<String, DrawnMaterial>,
    pub fit: ObjectFit,
    /// The game DMX's axis system (upAxis, forwardParity, coordSys), copied to the user's mesh.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis: Option<(i32, i32, i32)>,
    /// The game object's collision shapes (model space, inches), for an object
    /// with collision a switch opened (absent otherwise).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collision: Option<Vec<objects::CollisionShape>>,
    /// How far the user's fitted object sticks out of that collision, with the page's line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collision_fit: Option<objects::CollisionFit>,
    /// An object with several bones a switch opened: what the user's model can follow
    /// and what each part follows (absent otherwise).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moving: Option<MovingView>,
}
/// A material of the user's object as the view draws it: its colour image, multiplied by its colour.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DrawnMaterial {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    pub color: [f64; 3],
}
/// The materials `names` of a prepared object, with the image and the colour its build uses (`build::material_plans`).
fn drawn_materials<'a>(packet: &preparation::Packet, names: impl Iterator<Item = &'a str>) -> BTreeMap<String, DrawnMaterial> {
    let key = |name: &str| deadlock_core::text::casefold(name).trim_end_matches(".vmat").to_owned();
    let plans: BTreeMap<_, _> = build::material_plans(packet).into_iter().map(|(name, plan)| (key(&name), plan)).collect();
    names
        .filter_map(|name| {
            let plan = plans.get(&key(name))?;
            let image = plan.textures.as_ref().and_then(|t| t.get("color")).cloned();
            Some((name.to_owned(), DrawnMaterial { image, color: plan.color.unwrap_or([1.; 3]) }))
        })
        .collect()
}
/// The fit view's part for an object with several bones (`object_follow`).
#[derive(Debug, Clone, Serialize)]
pub struct MovingView {
    pub carriers: Vec<deadlock_components::object_follow::Carrier>,
    pub default_bone: String,
    /// The file's separate objects, in file order.
    pub parts: Vec<String>,
    pub armature: Vec<String>,
    pub way: deadlock_project::ability_objects::FollowWay,
    pub bound: BTreeMap<String, String>,
    pub suggested: BTreeMap<String, String>,
    /// Why the row's way cannot be built (the engine's sentence).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    pub same_skeleton_open: bool,
    /// Your model is drawn without its binding (its lighter preview copy does not
    /// pair with its meshes), so the player shows it at rest.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub still: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct FitPacket {
    pub role: String,
    pub name: String,
    pub offset: usize,
    pub length: usize,
}

impl Application {
    fn object_archive(&self) -> Result<(String, Stamp, Arc<deadlock_vpk::Vpk>)> {
        let settings = self.settings()?;
        let current = stamp(Path::new(&settings.pak)).filter(|_| !settings.pak.is_empty()).ok_or_else(|| AppError::validation(OBJECTS_NO_GAME, "No game archive is configured."))?;
        let mut kept = kept().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(k) = kept.as_ref().filter(|k| k.pak == settings.pak && k.stamp == current) {
            return Ok((k.pak.clone(), k.stamp, k.archive.clone()));
        }
        // Kept between calls, so released (the kept archive must not hold the game's file).
        let archive = Arc::new(deadlock_vpk::Vpk::open(Path::new(&settings.pak)).map_err(|e| AppError::game_archive(&settings.pak, e))?.released());
        *kept = Some(Kept { pak: settings.pak.clone(), stamp: current, archive: archive.clone(), catalogs: BTreeMap::new() });
        Ok((settings.pak, current, archive))
    }

    /// The hero's ability objects (lease-free, kept per game archive and hero).
    pub fn ability_object_catalog(&self, project: Project, reload: bool) -> Result<ObjectCatalog> {
        let hero = deadlock_core::text::casefold(&project.original_model);
        let (pak, current, archive) = self.object_archive()?;
        let held = || {
            kept().lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|k| k.pak == pak && k.stamp == current).and_then(|k| k.catalogs.get(&hero).cloned())
        };
        if !reload {
            if let Some(catalog) = held() {
                return Ok((*catalog).clone());
            }
        }
        static READING: Mutex<()> = Mutex::new(());
        let _reading = READING.lock().unwrap_or_else(|e| e.into_inner());
        if !reload {
            if let Some(catalog) = held() {
                return Ok((*catalog).clone());
            }
        }
        let started = std::time::Instant::now();
        let since = deadlock_components::unread::Since::now(Some(&archive));
        let catalog = Arc::new(objects::catalog(&archive, &project.original_model, &CancellationToken::new())?);
        let _ = self.append_log(
            "info",
            &format!("Ability objects: {} listed, {} offered ({} generic shapes left out) in {:.0} ms", catalog.counts.listed, catalog.counts.offered, catalog.counts.shared_shapes, started.elapsed().as_secs_f64() * 1000.),
        );
        // A list made while some of the game's files could not be read is not kept.
        let whole = since.count(Some(&archive)) == 0;
        if let Some(k) = kept().lock().unwrap_or_else(|e| e.into_inner()).as_mut().filter(|k| whole && k.pak == pak && k.stamp == current) {
            k.catalogs.insert(hero, catalog.clone());
        }
        Ok((*catalog).clone())
    }

    fn offered_target(&self, project: &Project, target: &str) -> Result<String> {
        let target = deadlock_project::ability_objects::target_path(target).map_err(|e| AppError::validation("Choose one of the hero's ability objects", e))?;
        let catalog = self.ability_object_catalog(project.clone(), false)?;
        if !objects::allowed_in(&catalog).contains(&deadlock_core::text::casefold(&target)) {
            // Only a list made from all of the game's files is kept: without a kept one the object
            // may be missing from the list for a file that could not be read.
            let whole = kept().lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|k| k.catalogs.contains_key(&deadlock_core::text::casefold(&project.original_model)));
            return Err(AppError::validation(if whole { objects::NOT_OFFERED } else { crate::catalogs::EFFECTS_UNREAD }, &target));
        }
        Ok(target)
    }

    /// The part that both kinds of object share: the user's file, prepared with Blender for `target`.
    fn prepare_object_file(&self, clock: &deadlock_core::TimingRecorder, cancel: &CancellationToken, project: &Project, target: &str, source: &str, object_root: &str) -> Result<PreparedObject> {
        let settings = self.settings()?;
        if settings.blender.is_empty() || !Path::new(&settings.blender).is_file() {
            return Err(AppError::validation(OBJECTS_NO_BLENDER, "No Blender is configured."));
        }
        let path = PathBuf::from(source);
        deadlock_vpk::check_unlinked_path(&path, false).map_err(|e| AppError::validation("Unsupported object file", e))?;
        preparation::check_source(&path).map_err(|e| AppError::validation(preparation::UNSUPPORTED_FILE, e))?;
        let (runner, _observer) = self.create_runner(clock, cancel)?;
        let bridge = deadlock_preparation::blender::BlenderBridge { executable: PathBuf::from(&settings.blender), executor: Arc::new(runner) };
        let root = deadlock_pipeline::workspace::root(&settings, project)?;
        let folder = preparation::folder(&root, target);
        let prepared = self.step(clock, "Prepare the object's file with Blender", || {
            preparation::prepare(&bridge, &path, &folder, object_root, cancel).map_err(|e| crate::preparation::blender_step_failed("The object's file could not be prepared", e, &bridge, cancel))
        })?;
        for warning in &prepared.warnings {
            self.append_log("warning", warning)?;
        }
        Ok(PreparedObject { target: target.into(), source: prepared.source.clone(), root: object_root.into(), prepared })
    }

    /// Prepares the user's file for one ability object (Blender, under the operation lease).
    pub fn prepare_ability_object(&self, project: Project, target: String, source: String) -> Result<PreparedObject> {
        project.validate_action().map_err(|e| AppError::validation("Select a valid character project", e))?;
        let target = self.offered_target(&project, &target)?;
        let (prepared, _) = self.operation("Prepare an ability object", |clock, cancel| {
            self.prepare_object_file(clock, cancel, &project, &target, &source, &objects::object_root(&target))
        })?;
        Ok(prepared)
    }

    /// Prepares the user's file for the reload door's place (`reload_door_build`): as an
    /// ability object, under its own id, only while the reload door's swap is offered.
    pub fn prepare_reload_door(&self, project: Project, source: String) -> Result<PreparedObject> {
        project.validate_action().map_err(|e| AppError::validation("Select a valid character project", e))?;
        use deadlock_components::reload_doors;
        if !(reload_doors::on() && reload_doors::swap_on()) || reload_doors::of(&project.original_model).is_none() {
            return Err(AppError::validation(objects::NOT_OFFERED, &project.original_model));
        }
        let target = deadlock_pipeline::reload_door_build::target(&project);
        let (prepared, _) = self.operation("Prepare an ability object", |clock, cancel| {
            self.prepare_object_file(clock, cancel, &project, &target, &source, &deadlock_pipeline::reload_door_build::material_root(&project))
        })?;
        Ok(prepared)
    }

    /// The fit view's data: see the module header. `source` empty: the game object alone.
    pub fn ability_object_fit(&self, project: Project, target: String, source: Option<String>, fit: ObjectFit) -> Result<Vec<u8>> {
        project.validate_action().map_err(|e| AppError::validation("Select a valid character project", e))?;
        fit.validate().map_err(|e| AppError::validation("Invalid ability object fit", e))?;
        let target = self.offered_target(&project, &target)?;
        let settings = self.settings()?;
        let (_, _, archive) = self.object_archive()?;
        let original = match build::cached_original(&settings, &archive, &target)? {
            Some(original) => original,
            None => {
                self.operation("Read the game's ability object", |clock, cancel| {
                    let (runner, _observer) = self.create_runner(clock, cancel)?;
                    Ok(self.step(clock, "Decompile the game's ability object", || Ok(build::original(&settings, &runner, &archive, &target, cancel)?))?)
                })?
                .0
            }
        };
        let cancel = CancellationToken::new();
        let carried = build::carried(&original);
        // The row's frame choice, as the build takes it: only with its switch open and where its rule finds the object.
        let saved = project.customization.ability_objects.iter().flatten().find(|r| deadlock_core::text::casefold(&r.target) == deadlock_core::text::casefold(&target)).cloned();
        let frame_offered = objects::switches().frame_parts && deadlock_components::object_parts::frame_parts(&original.facts).is_some();
        let asks_frame = saved.as_ref().is_some_and(|r| r.with_frame);
        let with_frame = carried && asks_frame && frame_offered;
        let game_bounds = build::fit_bounds_for(&original, with_frame)?;
        let mut data = vec![];
        let mut packets = vec![];
        let mut push = |role: &str, name: &str, bytes: Vec<u8>, packets: &mut Vec<FitPacket>| {
            packets.push(FitPacket { role: role.into(), name: name.into(), offset: data.len(), length: bytes.len() });
            data.extend(bytes);
        };
        // A carried object with levels of detail shows its first level only; parts kept as the
        // game's own (`kept_parts`) are not what the user's object stands in for and are not shown.
        let mut shown = build::replaced_mesh_files_for(&original, with_frame)?;
        if carried {
            let text = deadlock_pipeline::sources::read_text(&original.vmdl_path()?)?;
            if let Some(first) = build::lod_groups(&text)?.into_iter().next() {
                let nodes = build::mesh_nodes(&text)?;
                shown = nodes.into_iter().filter(|n| first.contains(&n.name)).map(|n| n.filename).collect();
            }
            // Body-group states: the object as it normally shows, its default state (the one
            // the fit is made to and the one drawn bound below).
            if let Some(file) = deadlock_pipeline::object_states::default_state_file(&original)? {
                shown = vec![file];
            }
        }
        let collision = if carried {
            let raw = archive.read(&format!("{}_c", deadlock_core::text::casefold(&target))).map_err(|e| AppError::validation("Could not read the game's ability object", e))?;
            Some(objects::collision_shapes(&raw)).filter(|s| !s.is_empty())
        } else {
            None
        };
        let shell = original.facts.shell_material();
        let mut game_points = vec![];
        for mesh in &shown {
            let path = deadlock_core::safety::inside(&original.folder, mesh)?;
            let dmx = deadlock_dmx::Dmx::load(&path).map_err(|e| AppError::validation("The game's ability object mesh could not be read", e))?;
            if collision.is_some() && shell.as_ref().is_none_or(|m| build::dmx_materials(&dmx) != std::collections::BTreeSet::from([m.clone()])) {
                game_points.extend(build::dmx_points(&dmx)?);
            }
            let preview = deadlock_preview::from_dmx(&dmx, mesh.clone(), &cancel)?;
            push("game", mesh, preview.packet(&cancel)?, &mut packets);
        }
        // Several bones: the bones carrying the game's mesh, and the row's binding.
        let several = carried && original.facts.several_bones();
        let game_raw = if several { Some(archive.read(&format!("{}_c", deadlock_core::text::casefold(&target))).map_err(|e| AppError::validation("Could not read the game's ability object", e))?) } else { None };
        let mut moving = match &game_raw {
            Some(raw) => {
                let skeleton = build::game_skeleton(raw)?;
                let carriers = build::game_carriers_for(&original, &skeleton.names, with_frame)?;
                let default_bone = deadlock_components::object_follow::default_bone(&carriers).unwrap_or_default().to_owned();
                // A frame chosen where the build would refuse it says so (the build's own sentence).
                let refused = (asks_frame && !with_frame).then(|| deadlock_components::object_parts::FRAME_NOT_OFFERED.to_owned());
                Some(MovingView { carriers, default_bone, parts: vec![], armature: vec![], way: deadlock_project::ability_objects::FollowWay::OnePiece, bound: BTreeMap::new(), suggested: BTreeMap::new(), refused, same_skeleton_open: objects::switches().same_skeleton, still: false })
            }
            None => None,
        };
        let follow = saved.as_ref().and_then(|r| r.follow.clone());
        let mut transform = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]];
        let mut yours_bounds = None;
        let (mut yours_lighter, mut yours_older) = (false, false);
        let mut collision_fit = None;
        let mut yours_materials = BTreeMap::new();
        if let Some(source) = source.filter(|s| !s.trim().is_empty()) {
            let root = deadlock_pipeline::workspace::root(&settings, &project)?;
            let (prepared, packet) = preparation::load(&preparation::folder(&root, &target), Path::new(&source), &objects::object_root(&target), &cancel)
                .map_err(|e| AppError::validation(preparation::NOT_PREPARED, e))?;
            let (meshes, affine) = build::fitted_meshes(&packet, &fit, &game_bounds, packet.preview_meshes())?;
            transform = affine.matrix();
            yours_lighter = !packet.preview.is_empty();
            yours_older = yours_lighter && !prepared.by_these_scripts();
            yours_bounds = deadlock_components::object_fit::bounds_of(meshes.iter().flat_map(|m| m.positions.iter().copied()));
            if let Some(shapes) = &collision {
                // Measured on the full mesh, as the build writes it (the preview may be lighter).
                let (full, _) = build::fitted_meshes(&packet, &fit, &game_bounds, &packet.meshes)?;
                let game_own = objects::sticks_out(game_points.iter().copied(), shapes).unwrap_or(0.);
                collision_fit = objects::sticks_out(full.iter().flat_map(|m| m.positions.iter().copied()), shapes).map(|mine| objects::collision_fit(mine, game_own));
            }
            // Several bones: the model bound as the build binds it (so the player can move it).
            let mut bound = None;
            if let (Some(view), Some(raw)) = (moving.as_mut(), &game_raw) {
                view.parts = packet.meshes.iter().map(|m| build::part_name(m).to_owned()).collect();
                view.armature = packet.armature.iter().map(|b| b.name.clone()).collect();
                let (full, _) = build::fitted_meshes(&packet, &fit, &game_bounds, &packet.meshes)?;
                // Body-group states: every state bound as the build binds it (so a refusal is the
                // build's), the default state drawn, with that state's own carriers.
                // The frame chosen too: bound as its build binds it (`object_frame::bound`).
                let states = if with_frame { Ok(None) } else { deadlock_pipeline::object_states::bound_states(&packet, &original, raw, follow.as_ref(), &full) };
                let bound_model = match states {
                    Ok(None) if with_frame => deadlock_pipeline::object_frame::bound(&packet, follow.as_ref(), &original, raw, &full).map(|b| (b.skeleton, b.meshes, b.binding)),
                    Ok(Some(states)) => match states.into_iter().find(|s| s.state.default) {
                        Some(deadlock_pipeline::object_states::BoundState { skeleton: Some(skeleton), meshes, carriers, binding: Some(binding), .. }) => {
                            view.default_bone = deadlock_components::object_follow::default_bone(&carriers).unwrap_or_default().to_owned();
                            view.carriers = carriers;
                            Ok((skeleton, meshes, binding))
                        }
                        _ => Err(deadlock_core::CoreError::Integrity("The default state of the game's object follows no bone of its own.".into())),
                    },
                    Ok(None) => build::moving_meshes(&packet, follow.as_ref(), &original, raw, &full),
                    Err(error) => Err(error),
                };
                match bound_model {
                    Ok((skeleton, bound_meshes, binding)) => {
                        view.way = binding.way;
                        view.bound = binding.parts.clone();
                        // The lighter preview copy (a large file) is bound like the full meshes.
                        let drawn = if packet.preview.is_empty() { Some(bound_meshes) } else { build::bound_preview(&packet, &binding, &bound_meshes, &meshes) };
                        view.suggested = binding.suggested;
                        if let Some(drawn) = drawn {
                            let report = deadlock_skeleton::export::PreparedReport { meshes: drawn, extra: BTreeMap::new() };
                            bound = Some(deadlock_skeleton::export::export_bytes_with_axis(&report, &skeleton, original.axis).map_err(|e| AppError::validation("Your object could not be drawn", e))?.0);
                        } else {
                            view.still = true;
                        }
                    }
                    Err(error) => {
                        view.way = follow.as_ref().map_or_else(|| deadlock_components::object_follow::default_way(view.parts.len()), |f| f.way);
                        view.refused = Some(error.to_string().trim_start_matches("Integrity check failed: ").to_owned());
                    }
                }
            }
            let raw = match bound {
                Some(bytes) => bytes,
                None => deadlock_skeleton::export::export_rigid_bytes(&meshes, original.axis).map_err(|e| AppError::validation("Your object could not be drawn", e))?,
            };
            let dmx = deadlock_dmx::Dmx::parse(raw).map_err(|e| AppError::validation("Your object could not be drawn", e))?;
            let preview = deadlock_preview::from_dmx(&dmx, "yours".into(), &cancel)?;
            yours_materials = drawn_materials(&packet, preview.metadata.meshes.iter().map(|m| m.material.as_str()));
            push("yours", "yours", preview.packet(&cancel)?, &mut packets);
        }
        let details = FitView { target, packets, transform, game_bounds, yours_bounds, yours_lighter, yours_older, yours_materials, fit, axis: original.axis, collision, collision_fit, moving };
        crate::catalogs::media("application/x-dmb-object-fit", serde_json::to_value(details).map_err(|e| AppError::new("internal", "Could not encode the fit view", e))?, data)
    }
}

impl Application {
    /// The game's own animations of an object with several bones, for the fit view's
    /// player (`deadlock_pipeline::object_motion`): lease-free; the page keeps only the
    /// newest answer.
    pub fn ability_object_motion(&self, project: Project, target: String, clip: Option<String>) -> Result<Vec<u8>> {
        project.validate_action().map_err(|e| AppError::validation("Select a valid character project", e))?;
        let target = self.offered_target(&project, &target)?;
        let (_, _, archive) = self.object_archive()?;
        let raw = archive.read(&format!("{}_c", deadlock_core::text::casefold(&target))).map_err(|e| AppError::validation(crate::catalogs::EFFECTS_UNREAD, e))?;
        let (header, data) = deadlock_components::unread::whole(&archive, || deadlock_pipeline::object_motion::motion(&archive, &target, &raw, clip.as_deref().filter(|c| !c.is_empty())))?;
        crate::catalogs::media("application/x-dmb-object-motion", serde_json::to_value(header).map_err(|e| AppError::new("internal", "Could not encode the animation", e))?, data)
    }
}

#[cfg(feature = "desktop")]
pub mod commands {
    use super::*;
    type State<'a> = tauri::State<'a, Arc<Application>>;
    async fn background<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
        tauri::async_runtime::spawn_blocking(work).await.map_err(|e| AppError::new("internal", "The ability object worker stopped", e))?
    }
    #[tauri::command]
    pub async fn ability_object_catalog(state: State<'_>, project: Project, reload: Option<bool>) -> Result<ObjectCatalog> {
        let app = state.inner().clone();
        use deadlock_components::reload_doors;
        let door = reload_doors::on() && reload_doors::swap_on() && reload_doors::of(&project.original_model).is_some();
        background(move || app.ability_object_catalog(project, reload.unwrap_or(false)).map(|catalog| ObjectCatalog { reload_door: door, ..catalog })).await
    }
    #[tauri::command]
    pub async fn prepare_ability_object(state: State<'_>, project: Project, target: String, source: String) -> Result<PreparedObject> {
        let app = state.inner().clone();
        background(move || app.prepare_ability_object(project, target, source)).await
    }
    #[tauri::command]
    pub async fn prepare_reload_door(state: State<'_>, project: Project, source: String) -> Result<PreparedObject> {
        let app = state.inner().clone();
        background(move || app.prepare_reload_door(project, source)).await
    }
    #[tauri::command]
    pub async fn ability_object_motion(state: State<'_>, project: Project, target: String, clip: Option<String>) -> Result<tauri::ipc::Response> {
        let app = state.inner().clone();
        background(move || app.ability_object_motion(project, target, clip)).await.map(tauri::ipc::Response::new)
    }
    #[tauri::command]
    pub async fn ability_object_fit(state: State<'_>, project: Project, target: String, source: Option<String>, fit: Option<ObjectFit>) -> Result<tauri::ipc::Response> {
        let app = state.inner().clone();
        background(move || app.ability_object_fit(project, target, source, fit.unwrap_or_default())).await.map(tauri::ipc::Response::new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preparation as preparation_words;

    /// A game archive in Settings that is no archive, or a damaged one, leads to its field.
    #[test]
    fn a_game_archive_that_cannot_be_read_leads_to_settings() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = app.settings().unwrap();
        settings.workspace = temp.path().join("workspace").display().to_string();
        let pak = temp.path().join("pak01_dir.vpk");
        settings.pak = pak.display().to_string();
        let header = |size: u32| [0x55aa_1234_u32, 2, size, 0, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let mut found = vec![];
        for (case, bytes) in [("empty", vec![]), ("another file", b"this is no archive, only a text".to_vec()), ("cut off", header(5000)), ("tree cut off", [header(4), b"vmdl".to_vec()].concat())] {
            std::fs::write(&pak, bytes).unwrap();
            app.save_settings(&settings).unwrap();
            let mut project = Project::default();
            project.original_model = "models/heroes_staging/haze/haze.vmdl_c".into();
            let error = app.ability_object_catalog(project, false).unwrap_err();
            println!("{case}: {} | {} | {:?}", error.message, error.details, error.help);
            found.push((case, error));
        }
        found.push(("list of models", app.heroes(true).unwrap_err()));
        for (case, error) in found {
            assert_eq!(error.message, "Could not read the game archive", "{case}");
            assert!(error.details.contains("Could not read the game archive\n") && error.details.contains(&pak.display().to_string()), "{case}: {}", error.details);
            let help = error.help.as_ref().unwrap_or_else(|| panic!("{case}: no help"));
            assert_eq!(help.action.as_ref().map(|action| action.page.as_str()), Some("settings"), "{case}");
            assert!(help.steps[0].contains("Deadlock game archive") && !help.cause.contains("installed mods"), "{case}: {help:?}");
            assert!(error.translations["zh-CN"].help.as_ref().unwrap().steps.iter().all(|step| !step.is_ascii()), "{case}");
        }
    }

    /// The same for every other place that opens the archive of Settings: the lists of Extras, the forms and
    /// guns, a hero's measures, the map pictures, the clips, the tags, Analyze and a build's steps.
    #[test]
    fn every_place_that_opens_the_archive_of_settings_says_that_it_could_not_be_read() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = app.settings().unwrap();
        settings.workspace = temp.path().join("workspace").display().to_string();
        let citadel = temp.path().join("Deadlock").join("game").join("citadel");
        std::fs::create_dir_all(citadel.join("addons")).unwrap();
        settings.deadlock = temp.path().join("Deadlock").display().to_string();
        let pak = citadel.join("pak01_dir.vpk");
        settings.pak = pak.display().to_string();
        std::fs::write(&pak, b"this is no archive, only a text").unwrap();
        app.save_settings(&settings).unwrap();
        let picture = temp.path().join("a.png");
        std::fs::write(&picture, b"picture").unwrap();
        const HERO: &str = "models/heroes_staging/haze/haze.vmdl_c";
        let mut project = Project::default();
        project.original_model = HERO.into();
        let mut wrong = vec![];
        let reason = format!("Could not read the game archive\n{}: Not a supported VPK v1/v2 archive.", pak.display());
        let mut said = |place: &str, error: AppError| {
            let page = error.help.as_ref().and_then(|help| help.action.as_ref()).map(|action| action.page.as_str());
            let field = error.help.as_ref().is_some_and(|help| help.steps[0].contains("Deadlock game archive"));
            if !field || (error.kind.as_str(), error.message.as_str(), page) != ("validation", "Could not read the game archive", Some("settings")) || !error.details.ends_with(&reason) || error.translations["zh-CN"].message.is_none() {
                wrong.push(format!("{place}: {} | {} | {page:?}", error.message, error.details));
            }
        };
        said("Extras, Sounds and Effects", app.discover_extras(project.clone()).err().unwrap());
        said("Character & model, the hero's files", app.discover_components(project.clone()).err().unwrap());
        said("alternate forms", app.discover_variants(project.clone()).err().unwrap());
        said("separate weapon models", app.discover_weapon_models(project.clone()).err().unwrap());
        said("Choose character", app.heroes(true).err().unwrap());
        said("the clips of the preview", app.clip_archive().err().unwrap());
        said("Objects", app.ability_object_catalog(project.clone(), false).err().unwrap());
        said("the test sound of App volume", app.app_volume_sample().err().unwrap());
        said("a hero's proportions", app.hero_proportions(HERO).err().unwrap());
        said("the list of map pictures", app.map_picture_list(true, true).err().unwrap());
        said("Write map pictures", app.write_map_pictures(true, &[]).err().unwrap());
        said("Motion", app.motion_catalog(project.clone(), true).err().unwrap());
        said("Hero tags", app.hero_tags_state(HERO).err().unwrap());
        said("Items", app.item_catalog(true).err().unwrap());
        said("Analyze", app.inspect_project(project.clone()).err().unwrap());
        project.name = "Sample".into();
        said("Prepare", app.prepare_project(project.clone(), true).err().unwrap());
        said("Build of a model", app.build_project(project.clone(), true, false, None).err().unwrap());
        let row = |target: &str| deadlock_project::customization::ResourceReplacement { target: Some(target.into()), source: Some(picture.display().to_string()), ..Default::default() };
        let mut extras = project.clone();
        extras.customization.enabled = Some(true);
        extras.customization.model_enabled = Some(false);
        extras.customization.icons = Some(vec![row("panorama/images/heroes/haze_card_psd.vtex_c")]);
        said("Build of extras only", app.build_project(extras, true, false, None).err().unwrap());
        said("Apply map texture changes", app.apply_project_map_textures(project.clone(), None, vec![]).err().unwrap());
        said("Write the map textures file", app.rewrite_map_textures_file().err().unwrap());
        project.auto_decompile = false;
        said("Analyze without the game's sources kept", app.inspect_project(project.clone()).err().unwrap());
        assert!(wrong.is_empty(), "{wrong:#?}");
        let _switch = crate::hero_tags::COLOR_SWITCH.lock().unwrap_or_else(|e| e.into_inner());
        // A build's step that finds the file gone says so, not that it is another kind of file.
        let gone = AppError::from(deadlock_components::unread::open_game(citadel.join("gone_dir.vpk")).unwrap_err());
        assert_eq!(gone.message, "Could not read the game archive");
        assert!(!gone.help.as_ref().unwrap().cause.contains("another kind of file"), "{:?}", gone.help);
        for (place, reason) in [("the tag colors", app.hero_colors_state(HERO, "").unwrap().reason), ("the name area", app.name_area_state(HERO, "").unwrap().reason)] {
            assert_eq!(reason.as_deref(), Some("Could not read the game archive"), "{place}");
        }
    }

    /// Build & install → Installed mods shows only its message, so that one keeps what to do in it; it begins as every other.
    #[test]
    fn the_list_of_installed_mods_names_the_archive_as_every_page_does() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = app.settings().unwrap();
        settings.workspace = temp.path().join("workspace").display().to_string();
        let citadel = temp.path().join("Deadlock").join("game").join("citadel");
        let addon = citadel.join("addons").join("pak05_dir.vpk");
        std::fs::create_dir_all(addon.parent().unwrap()).unwrap();
        std::fs::write(&addon, b"a mod").unwrap();
        settings.deadlock = temp.path().join("Deadlock").display().to_string();
        let pak = citadel.join("pak01_dir.vpk");
        settings.pak = pak.display().to_string();
        std::fs::write(&pak, b"this is no archive, only a text").unwrap();
        app.save_settings(&settings).unwrap();
        let sentence = format!("Could not read the game archive ({}: Not a supported VPK v1/v2 archive.). Check Settings → Folders and tools → Deadlock game archive (pak01_dir.vpk inside game\\citadel), and let Steam verify the game files.", pak.display());
        for error in [app.installed_mods().err().unwrap(), app.update_installed_mods(vec![addon]).err().unwrap()] {
            assert_eq!((error.kind.as_str(), &error.message), ("validation", &sentence));
            let help = error.help.unwrap();
            assert!(help.cause.contains("installed mods") && help.steps[0].contains("Deadlock game archive"), "{help:?}");
            assert_eq!(help.action.unwrap().page, "settings");
            assert!(error.translations["zh-CN"].help.is_some());
        }
    }
    /// An archive that another program holds keeps the system's text, under the title of its page.
    #[cfg(windows)]
    #[test]
    fn a_game_archive_that_another_program_holds_keeps_the_text_of_the_system() {
        use std::os::windows::fs::OpenOptionsExt;
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = app.settings().unwrap();
        settings.workspace = temp.path().join("workspace").display().to_string();
        let citadel = temp.path().join("game").join("citadel");
        std::fs::create_dir_all(citadel.join("addons")).unwrap();
        settings.deadlock = temp.path().display().to_string();
        let pak = citadel.join("pak01_dir.vpk");
        settings.pak = pak.display().to_string();
        std::fs::write(&pak, b"held").unwrap();
        app.save_settings(&settings).unwrap();
        let _held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&pak).unwrap();
        for error in [app.heroes(true).err().unwrap(), app.clip_archive().err().unwrap(), app.app_volume_sample().err().unwrap()] {
            assert_eq!(error.message, "Could not read the game archive");
            assert!(error.details.starts_with(&pak.display().to_string()) && error.details.contains("(os error 32)"), "{}", error.details);
            assert!(error.help.unwrap().cause.contains("Another program has a file open"));
        }
        // The list of installed mods says of it what the build's steps say.
        let error = app.installed_mods().err().unwrap();
        assert_eq!(error.message, crate::catalogs::EFFECTS_UNREAD);
        assert!(error.details.contains(&pak.display().to_string()) && error.details.contains("(os error 32)"), "{}", error.details);
    }

    /// The items file is made from the archive of the Deadlock installation, whether or not the field of the game
    /// archive holds the same file: the message names that one, and its help leads to the folder.
    #[test]
    fn the_archive_of_the_installation_is_named_as_that() {
        const TITLE: &str = "Could not read the game's own archive in the Deadlock installation";
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = app.settings().unwrap();
        settings.workspace = temp.path().join("workspace").display().to_string();
        let citadel = temp.path().join("Deadlock").join("game").join("citadel");
        std::fs::create_dir_all(citadel.join("addons")).unwrap();
        settings.deadlock = temp.path().join("Deadlock").display().to_string();
        let installed = citadel.join("pak01_dir.vpk");
        std::fs::write(&installed, b"this is no archive, only a text").unwrap();
        let picture = temp.path().join("a.png");
        std::fs::write(&picture, b"picture").unwrap();
        let mut project = Project::default();
        project.original_model = "models/heroes_staging/haze/haze.vmdl_c".into();
        project.customization.enabled = Some(true);
        project.customization.item_icons = Some(vec![deadlock_project::customization::ResourceReplacement { target: Some("panorama/images/items/weapon/sample_psd.vtex_c".into()), source: Some(picture.display().to_string()), ..Default::default() }]);
        let other = temp.path().join("other").join("pak01_dir.vpk");
        for field in [&installed, &other] {
            settings.pak = field.display().to_string();
            app.save_settings(&settings).unwrap();
            let error = app.apply_project_items(project.clone(), None, vec![]).err().unwrap();
            assert_eq!((error.kind.as_str(), error.message.as_str()), ("validation", TITLE), "{}", error.details);
            assert!(error.details.contains(&installed.display().to_string()) && error.details.contains("Not a supported VPK v1/v2 archive."), "{}", error.details);
            let help = error.help.unwrap();
            assert_eq!(help.action.unwrap().page, "settings");
            assert!(help.steps[0].contains("Steam verify the game files") && help.steps[1].contains("Deadlock installation"), "{:?}", help.steps);
            assert!(!help.cause.contains("chosen in Settings") && !help.steps.iter().any(|step| step.contains("Deadlock game archive")), "{} {:?}", help.cause, help.steps);
            let chinese = &error.translations["zh-CN"];
            assert!(chinese.message.is_some() && chinese.help.is_some());
        }
        // The line of an install keeps the title and leaves the reader's words to the log.
        let line = crate::items_file::apply_project(&crate::items_file::Place::of(&temp.path().join("state"), &settings).unwrap(), &project, None, &[], &CancellationToken::new());
        assert_eq!(crate::shared_tags::archive_line(line).unwrap(), format!("Item changes are not applied: {TITLE}"));
    }

    /// Where the app opens a package itself, by file. A new place says whose package it is: the archive of
    /// Settings is opened by `unread::open_game`, or named by its own title.
    #[test]
    fn a_new_place_that_opens_a_package_is_looked_at() {
        fn walk(folder: &Path, root: &Path, found: &mut BTreeMap<String, usize>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if path.file_name().is_none_or(|n| n != "tests" && n != "target") { walk(&path, root, found); }
                    continue;
                }
                if path.extension().is_none_or(|e| e != "rs") || path.file_stem().is_some_and(|n| n.to_string_lossy().ends_with("tests")) { continue; }
                let text = std::fs::read_to_string(&path).unwrap();
                let text = text.split("\n#[cfg(test)]\nmod ").next().unwrap();
                let count = text.lines().filter(|l| !l.trim_start().starts_with("//")).map(|l| l.matches("Vpk::open(").count()).sum::<usize>();
                if count > 0 { found.insert(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), count); }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut found = BTreeMap::new();
        walk(&root.join("src"), root, &mut found);
        for entry in std::fs::read_dir(root.join("crates")).unwrap() {
            let entry = entry.unwrap();
            // The reader itself, and a tool of the developers that is not in the app.
            if !["deadlock-vpk", "deadlock-playback-test"].contains(&entry.file_name().to_str().unwrap()) { walk(&entry.path().join("src"), root, &mut found); }
        }
        let known: BTreeMap<String, usize> = OPENED.iter().map(|(file, count)| (file.to_string(), *count)).collect();
        assert_eq!(found, known, "{found:#?}");
    }
    const OPENED: &[(&str, usize)] = &[
        ("crates/deadlock-components/src/lib.rs", 1),
        ("crates/deadlock-components/src/service.rs", 1),
        ("crates/deadlock-components/src/unread.rs", 2),
        ("crates/deadlock-pipeline/src/built_in.rs", 1),
        ("crates/deadlock-pipeline/src/bundle.rs", 2),
        ("crates/deadlock-pipeline/src/map_package.rs", 1),
        ("crates/deadlock-pipeline/src/mod_size.rs", 2),
        ("crates/deadlock-pipeline/src/mod_update.rs", 5),
        ("crates/deadlock-pipeline/src/motion_preview.rs", 1),
        ("crates/deadlock-pipeline/src/own_arms_poses.rs", 1),
        ("crates/deadlock-pipeline/src/package.rs", 2),
        ("crates/deadlock-pipeline/src/shared_package.rs", 6),
        ("src/app.rs", 2),
        ("src/catalogs.rs", 4),
        ("src/clips.rs", 1),
        ("src/hero_fit.rs", 1),
        ("src/hero_tags.rs", 3),
        ("src/installed_mods.rs", 2),
        ("src/items.rs", 2),
        ("src/items_file.rs", 2),
        ("src/map_pictures.rs", 1),
        ("src/map_textures_file.rs", 2),
        ("src/objects.rs", 1),
        ("src/shared_tags.rs", 1),
    ];

    /// A path that is not Blender's is the reason itself, not only that the object could not be prepared.
    #[cfg(windows)]
    #[test]
    fn an_object_that_a_wrong_blender_path_stops_says_so() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = app.settings().unwrap();
        settings.workspace = temp.path().join("workspace").display().to_string();
        let source = temp.path().join("shape.fbx");
        std::fs::write(&source, b"shape").unwrap();
        // A file that is no program, and a program of Windows that is not Blender.
        let no_program = temp.path().join("blender.exe");
        std::fs::write(&no_program, b"no program").unwrap();
        let other = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32").join("where.exe");
        let mut project = Project::default();
        project.original_model = "models/heroes/a/a.vmdl_c".into();
        for (blender, words, chinese) in [(&no_program, preparation_words::BLENDER_NOT_STARTED, "无法启动设置中选择的 Blender 程序"), (&other, preparation_words::NOT_BLENDER, "设置中选择的 Blender 程序不是 Blender")] {
            settings.blender = blender.display().to_string();
            app.save_settings(&settings).unwrap();
            let error = app.operation("Prepare an ability object", |clock, cancel| app.prepare_object_file(clock, cancel, &project, "models/abilities/a.vmdl", source.to_str().unwrap(), "models/abilities")).unwrap_err();
            assert_eq!((error.kind.as_str(), error.message.as_str()), ("validation", words));
            assert!(error.details.contains(&settings.blender) && error.details.contains("The object's file could not be prepared"), "{}", error.details);
            assert_eq!(error.translations["zh-CN"].message.as_deref(), Some(chinese));
            let help = error.help.unwrap();
            assert_eq!(help.action.unwrap().page, "settings");
            assert!(help.steps.iter().any(|step| step.contains("blender.exe")), "{:?}", help.steps);
        }
    }

    /// A Workspace folder too deep for Blender stops an object before Blender is started, with the reason as the message.
    #[cfg(windows)]
    #[test]
    fn an_object_in_a_workspace_too_deep_for_blender_says_so() {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::new(temp.path().join("state")).unwrap();
        let mut settings = app.settings().unwrap();
        // Started, it would answer that it is not Blender.
        let program = temp.path().join("blender.exe");
        std::fs::copy(PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32").join("where.exe"), &program).unwrap();
        settings.blender = program.display().to_string();
        let mut project = Project::default();
        project.original_model = "models/heroes/a/a.vmdl_c".into();
        let target = "models/abilities/a.vmdl";
        let home = deadlock_project::asset_paths::resolve(temp.path()).unwrap();
        let mut run = |file: &str, length: usize| {
            settings.workspace = home.join("w").display().to_string();
            let short = preparation::folder(&deadlock_pipeline::workspace::root(&settings, &project).unwrap(), target).display().to_string().encode_utf16().count();
            settings.workspace += &"w".repeat(length - short);
            app.save_settings(&settings).unwrap();
            let source = temp.path().join(file);
            std::fs::write(&source, b"BLENDER-v").unwrap();
            app.operation("Prepare an ability object", |clock, cancel| app.prepare_object_file(clock, cancel, &project, target, source.to_str().unwrap(), "models/abilities")).unwrap_err()
        };
        // The app's own scripts; the longest name that the object's script needs has 36 characters below the folder.
        let own = |units: usize| format!("The Workspace folder is too long for Blender: a file the app puts there would have a path of {units} characters, and Blender opens only paths shorter than 260.");
        let copy = |name: &str, units: usize| format!("The path of the object's file ({name}) is too long for Blender: it would have {units} characters in the workspace, and Blender opens only paths shorter than 260.");
        let long = format!("{}.fbx", "n".repeat(60));
        for (file, length, words) in [("shape.fbx", 224, own(260)), ("shape.blend", 210, own(261)), (&long, 200, copy(&long, 272))] {
            let error = run(file, length);
            assert_eq!((error.kind.as_str(), &error.message), ("validation", &words), "{}", error.details);
            assert!(error.details.contains("Blender can only open paths shorter than 260"), "{}", error.details);
            let help = error.help.unwrap();
            assert_eq!(help.action.as_ref().unwrap().page, "settings");
            assert!(help.steps[0].contains("shorter Workspace folder") && !help.cause.contains("your model"), "{help:?}");
            assert_eq!(help.steps.iter().any(|step| step.contains("Extras → Objects")), file == long, "{:?}", help.steps);
            assert!(error.translations["zh-CN"].help.is_some());
        }
        // One character less, and Blender is asked.
        assert_eq!(run("shape.fbx", 223).message, preparation_words::NOT_BLENDER);
    }

    /// A prepared mesh as the view gets it: its material is found by the name the mesh has there, and its place on the
    /// picture is counted from the picture's top, as the page's textures are.
    #[test]
    fn a_drawn_mesh_keeps_its_material_and_its_place_on_the_picture() {
        let packet: preparation::Packet = serde_json::from_value(serde_json::json!({
            "version": preparation::PACKET_VERSION, "unit_metres": 1.,
            "meshes": [{"name": "m", "positions": [[0, 0, 0], [1, 0, 0], [0, 1, 0]], "normals": [[0, 0, 1], [0, 0, 1], [0, 0, 1]],
                "uvs": [[[0., 0.], [1., 0.25], [0.5, 1.]]], "faces": [{"vertices": [0, 1, 2], "corners": [0, 1, 2], "material": "models/x/Wood_1.vmat"}]}],
            "materials": {"models/x/Wood_1.vmat": {"textures": {"color": "C:/p/wood.png"}, "color": [1., 1., 1.]}}
        })).unwrap();
        let raw = deadlock_skeleton::export::export_rigid_bytes(&packet.meshes, None).unwrap();
        let preview = deadlock_preview::from_dmx(&deadlock_dmx::Dmx::parse(raw).unwrap(), "yours".into(), &CancellationToken::new()).unwrap();
        let mesh = &preview.metadata.meshes[0];
        let drawn = drawn_materials(&packet, [mesh.material.as_str()].into_iter());
        assert_eq!(drawn[&mesh.material].image.as_deref(), Some("C:/p/wood.png"));
        let at = mesh.uvs.as_ref().unwrap();
        let mut places: Vec<_> = preview.data[at.offset..at.offset + at.count * 4].chunks_exact(8)
            .map(|b| [0, 4].map(|i| f32::from_le_bytes(b[i..i + 4].try_into().unwrap()))).collect();
        places.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(places, [[0., 1.], [0.5, 0.], [1., 0.75]]);
    }
    /// The view names the image and the colour the build uses, whatever the case of a material's name.
    #[test]
    fn the_view_draws_a_material_with_the_image_and_the_colour_the_build_uses() {
        let packet: preparation::Packet = serde_json::from_value(serde_json::json!({
            "version": preparation::PACKET_VERSION, "unit_metres": 1., "meshes": [],
            "materials": {
                "models/x/Wood.vmat": {"textures": {"color": "C:/p/wood.png", "roughness": "C:/p/r.png"}, "color": [1., 1., 1.]},
                "models/x/plain.vmat": {"textures": {}, "color": [0.25, 0.5, 2.]},
                "models/x/several.vmat": {"textures": {}, "candidates": {"color": ["C:/p/b.png", "C:/p/a.png"]}}
            }
        })).unwrap();
        let drawn = drawn_materials(&packet, ["models/x/wood.vmat", "models/x/plain", "models/x/several.vmat", "models/x/none.vmat"].into_iter());
        assert_eq!(serde_json::to_value(drawn).unwrap(), serde_json::json!({
            "models/x/wood.vmat": {"image": "C:/p/wood.png", "color": [1., 1., 1.]},
            "models/x/plain": {"color": [0.25, 0.5, 1.]},
            "models/x/several.vmat": {"image": "C:/p/a.png", "color": [1., 1., 1.]}
        }));
    }
}
