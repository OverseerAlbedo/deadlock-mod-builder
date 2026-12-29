//! Whether the choices of a project are still the ones its prepared model was
//! made with (`check`, asked by `service::check_handoff` before Analyze and
//! Build and before a corrected scene is exported). The preparation's record
//! holds the options as the project gave them, and the inspection beside it
//! names the model file. A choice left at its default is often not written, so
//! both sides are read as the conversion reads them; a value the record cannot
//! tell, and a choice without effect in the state at hand, is not compared. The
//! gun (`weapon.rs`), the kept moving parts (`service::check_handoff`) and Model
//! fitting (`fitting::check_unchanged`) have their own comparisons.
use crate::{
    Result,
    algorithms::Bone,
    face, invalid,
    own_file::Reads,
    secondary_bones,
    service::{CheckedWith, Receipt, SHAPE_AMOUNT_CHANGED, asked_of, shape_amounts_match},
    source::ManifestEntry,
};
use deadlock_project::{ModelInputMode, PreparationOptions, Project, asset_paths, made_clip::SHAPE_BLINK_DEGREES};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub const MODEL_FILE_CHANGED: &str = "The model file or its preparation mode changed since this model was prepared.";
pub const ORIENTATION_CHANGED: &str = "The model's orientation changed since this model was prepared.";
pub const SCENE_CHANGED: &str = "The scene objects changed since this model was prepared.";
pub const SHAPE_KEYS_CHANGED: &str = "The shape key handling changed since this model was prepared.";
pub const FACE_CHANGED: &str = "The face choices changed since this model was prepared.";
pub const MOTION_CHANGED: &str = "The hair, cloth, breast or butt motion choices changed since this model was prepared.";
pub const MATCHES_CHANGED: &str = "The body roles or joint matches changed since this model was prepared.";
pub const LANDMARKS_CHANGED: &str = "The landmarks changed since this model was prepared.";
pub const FIT_DETAILS_CHANGED: &str = "The finger bend or the maximum skin influences changed since this model was prepared.";
/// Every sentence `check` refuses with.
pub const SENTENCES: [&str; 10] = [
    MODEL_FILE_CHANGED, ORIENTATION_CHANGED, SCENE_CHANGED, SHAPE_KEYS_CHANGED, FACE_CHANGED, MOTION_CHANGED, MATCHES_CHANGED, LANDMARKS_CHANGED, FIT_DETAILS_CHANGED,
    SHAPE_AMOUNT_CHANGED,
];

/// The keys of `PreparationOptions` whose change never refuses a prepared
/// model, each with the reason (`COMPARED_VALUES` aside). Every other key is compared
/// (`tests/workflow.rs` changes each one alone).
pub const NOT_COMPARED: &[(&str, &str)] = &[
    ("reviewed", "a confirmation, not a choice"),
    ("follow_motion_reviewed", "a confirmation, not a choice"),
    ("complete_mapping", "how the page asks for suggestions; a conversion does not read it"),
    ("physics_offered", "the moving parts already shown; the conversion does not read it"),
    ("physics_kinds", "Analyze reads the part types from the project"),
    ("physics_springs", "Analyze reads the source springs from the project"),
    ("face_blink", "a build reads the blink's times from the project; its angle is in COMPARED_VALUES"),
    ("face_motion", "a build reads the eyes' amount from the project; the jaw's angle is in COMPARED_VALUES"),
];
/// The values inside those keys (`key/value`) that are compared all the same:
/// the weights made from a shape key are made for them (`shape_angle_changed`).
pub const COMPARED_VALUES: [&str; 2] = ["face_blink/closed_degrees", "face_motion/jaw_degrees"];

/// What is read of the inspection a preparation was made from (`analysis.json`).
#[derive(Deserialize)]
struct Saved {
    source: String,
    source_sha256: String,
    source_original: String,
    analysis: Rig,
    /// The orientation used.
    #[serde(default)]
    rotation: Option<[f64; 3]>,
    #[serde(default)]
    checked_with: Option<CheckedWith>,
    /// The orientation asked for (`service::asked_of`).
    #[serde(skip)]
    asked: Option<[f64; 3]>,
}
#[derive(Deserialize)]
struct Rig {
    bones: Vec<Bone>,
    #[serde(default)]
    weighted_bones: Vec<String>,
    #[serde(default)]
    warnings: Vec<String>,
    #[serde(default)]
    morphs: Vec<serde::de::IgnoredAny>,
    /// The scene objects the inspection kept or set aside (`scene_isolation.py`).
    #[serde(default)]
    scene: Value,
    #[serde(default)]
    source_helpers: Vec<Value>,
    suggested_mode: ModelInputMode,
}

/// The inspection beside the preparation of `receipt` and its path, where each can be read.
fn inspection(project: &Project, receipt: &Receipt) -> (Option<PathBuf>, Option<Saved>) {
    let folder = Path::new(&project.preparation_report).parent().unwrap_or(Path::new("."));
    let path = asset_paths::resolve(&folder.join(&receipt.analysis_path)).ok();
    let saved = path.as_deref().and_then(|path| {
        let mut saved: Saved = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        saved.asked = saved.rotation.map(|used| asked_of(path.parent().unwrap_or(folder), saved.checked_with.as_ref(), used, &saved.analysis.warnings));
        Some(saved)
    });
    (path, saved)
}

/// Refuses another model file than the one converted. Asked before every other
/// comparison: another model has other moving parts, joints and guns as well. Without a readable
/// check of the model file nothing tells which file that was: a build does not need to know.
pub(crate) fn check_model_file(project: &Project, receipt: &Receipt, reads: &Reads) -> Result<()> {
    if project.model_input_mode == ModelInputMode::Prepared || project.preparation_source.trim().is_empty() {
        return Ok(());
    }
    let (path, saved) = inspection(project, receipt);
    let another = saved.as_ref().zip(path.as_deref().and_then(Path::parent)).is_some_and(|(s, root)| another_model_file(&project.preparation_source, s, root, reads));
    if another { Err(invalid(MODEL_FILE_CHANGED)) } else { Ok(()) }
}

/// Refuses the first group of choices in `now` that is not the one the model of
/// `receipt` was made with (its file: `check_model_file`). `now`: the project's
/// options, or those a corrected scene is exported with.
pub(crate) fn check(project: &Project, receipt: &Receipt, now: &PreparationOptions) -> Result<()> {
    // A ready-made model is not converted.
    if project.model_input_mode == ModelInputMode::Prepared {
        return Ok(());
    }
    let (_, saved) = inspection(project, receipt);
    let saved = saved.as_ref();
    let was = &receipt.options;
    let mode = project.model_input_mode;
    // A weapon model takes the gun and leaves the character out.
    let body = mode != ModelInputMode::Weapon;
    let rigged = mode == ModelInputMode::RiggedHumanoid;
    let gun_only = receipt.prepared.rest_alignment.policy == crate::weapon::POLICY;
    let model_mode = body == gun_only || (body && saved.is_some_and(|s| s.analysis.suggested_mode != mode));
    let changed = [
        (model_mode, MODEL_FILE_CHANGED),
        (orientation_changed(was, now, saved), ORIENTATION_CHANGED),
        (scene_changed(was, now, saved), SCENE_CHANGED),
        (shape_keys_changed(receipt, now, saved), SHAPE_KEYS_CHANGED),
        (rigged && face_changed(receipt, now), FACE_CHANGED),
        (rigged && shape_angle_changed(receipt, now), SHAPE_AMOUNT_CHANGED),
        (rigged && motion_changed(receipt, now, saved), MOTION_CHANGED),
        (body && matches_changed(receipt, now, rigged), MATCHES_CHANGED),
        (mode == ModelInputMode::UnriggedHumanoid && landmarks(was) != landmarks(now), LANDMARKS_CHANGED),
        (influences(was) != influences(now) || (body && finger_curl_changed(receipt, now, rigged)), FIT_DETAILS_CHANGED),
    ];
    match changed.into_iter().find(|(changed, _)| *changed) {
        Some((_, sentence)) => Err(invalid(sentence)),
        None => Ok(()),
    }
}

/// A stored choice (null counts as never set).
fn stored<'a>(options: &'a PreparationOptions, key: &str) -> Option<&'a Value> {
    options.values.get(key).filter(|v| !v.is_null())
}
fn on(options: &PreparationOptions, key: &str) -> bool {
    stored(options, key).and_then(Value::as_bool) == Some(true)
}
fn text<'a>(options: &'a PreparationOptions, key: &str) -> &'a str {
    stored(options, key).and_then(Value::as_str).unwrap_or("")
}
/// A map of names; an empty name is a choice not made.
fn names<'a>(options: &'a PreparationOptions, key: &str) -> BTreeMap<&'a str, &'a str> {
    stored(options, key).and_then(Value::as_object).into_iter().flatten()
        .filter_map(|(name, value)| Some((name.as_str(), value.as_str().filter(|v| !v.is_empty())?))).collect()
}

/// Whether the project names another model file than the one converted: not its
/// copy in the workspace, and not a file with the same content (one that was
/// only moved or renamed), also as the user's file behind the app's copy that was
/// converted: Blender's copy of a file has other bytes than the file. A file that
/// cannot be read is told by its name; one that `reads` leaves out is not told. The
/// user's own file changed on disk is another model file only once the project
/// names it again (a new check does): the workspace copy is what was converted.
fn another_model_file(now: &str, saved: &Saved, root: &Path, reads: &Reads) -> bool {
    let now = now.trim();
    if now.is_empty() {
        return false;
    }
    let now = Path::new(now);
    let Some(name) = Path::new(&saved.source).file_name() else { return false };
    let staged = root.join("source").join(name);
    let place = |path: &Path| asset_paths::resolve(path).map(|p| p.to_string_lossy().to_lowercase()).ok();
    if place(now) == place(&staged) {
        return false;
    }
    let Some(found) = reads.digest(now) else { return false };
    let file_name = |path: &Path| path.file_name().map(|n| n.to_string_lossy().to_lowercase());
    let original = Path::new(&saved.source_original);
    let own = || crate::own_file::behind_check(root);
    let Ok(found) = found else {
        return file_name(now) != file_name(original) && file_name(now) != file_name(&staged)
            && !own().is_some_and(|own| file_name(now) == file_name(Path::new(&own.path)));
    };
    let manifest: Vec<ManifestEntry> = fs::read(root.join("source").join("source-manifest.json")).ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default();
    // Blender's copy has a record of its own, named like the user's file (an MMD model's copy has another name).
    let entry = manifest.iter().find(|e| e.transform.is_some() || Path::new(&e.relative) == Path::new(name));
    if found == saved.source_sha256 || entry.is_some_and(|e| found == e.sha256 || e.original_sha256.as_deref() == Some(found.as_str())) {
        return false;
    }
    if own().is_some_and(|own| found == own.sha256) {
        return false;
    }
    // Without the staging record nothing tells the content of the user's file.
    entry.is_some() || place(now) != place(original)
}

/// The turn given to the model file (`source_rotation`), against the one its
/// inspection was asked for and the one it used (a model lying down is turned
/// upright by itself). Without a turn in the project there is nothing to
/// compare: one saved by a version that did not write it was only opened since,
/// and zeros in it are typed ones. The record of an inspection of an earlier version can hold
/// a turn that version kept without reading it, which is then the same too.
fn orientation_changed(was: &PreparationOptions, now: &PreparationOptions, saved: Option<&Saved>) -> bool {
    let turn = |options| stored(options, "source_rotation").and_then(|turn| <[f64; 3]>::deserialize(turn).ok());
    let (Some(now), Some((used, asked, told))) = (turn(now), saved.and_then(|s| Some((s.rotation?, s.asked?, s.checked_with.is_some())))) else { return false };
    let same = |other: [f64; 3]| now.iter().zip(other).all(|(a, b)| (a - b).abs() < 1e-4);
    !same(used) && !same(asked) && (told || !turn(was).is_some_and(same))
}

/// The scene objects: a changed exclusion or character counts, and an object
/// brought in or no longer brought in, unless the inspection says that it is
/// kept without being brought in (`kept_by_itself`).
fn scene_changed(was: &PreparationOptions, now: &PreparationOptions, saved: Option<&Saved>) -> bool {
    let (was, now) = (scene(stored(was, "scene")), scene(stored(now, "scene")));
    if was == now {
        return false;
    }
    let same_inspection = saved.filter(|s| s.checked_with.as_ref().is_none_or(|checked| scene(Some(&checked.scene)) == was));
    was.0 != now.0 || was.2 != now.2 || !was.1.is_subset(&now.1)
        || !same_inspection.is_some_and(|s| now.1.difference(&was.1).all(|name| kept_by_itself(name, &s.analysis)))
}
/// Whether an inspection that was not asked to bring `name` in kept it. Bringing
/// it in then changes nothing, except where meshes hang on more than one rig
/// (an object brought in is left out when the rigs are combined) and where every
/// mesh is hidden (the one brought in is kept alone). The list does not tell the
/// second case for the parts of a gun file; the rig of a gun file is not one of
/// the character's.
fn kept_by_itself(name: &str, inspected: &Rig) -> bool {
    let rows = || inspected.scene.get("objects").and_then(Value::as_array).into_iter().flatten();
    let field = |row: &'_ Value, key: &str| row.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
    let one_rig = rows().filter(|row| field(row, "type") == "ARMATURE" && !field(row, "reason").starts_with(GUN_FILE_RIG)).all(|row| ["character", "ignored"].contains(&field(row, "status").as_str()))
        && inspected.source_helpers.iter().all(|report| report.get("equivalent_armatures").and_then(Value::as_array).is_none_or(Vec::is_empty));
    one_rig
        && rows().all(|row| field(row, "reason") != ALL_HIDDEN)
        && rows().any(|row| field(row, "name") == name && row.get("gun_file") != Some(&Value::Bool(true)) && ["included", "repaired", "bound", "converted"].contains(&field(row, "status").as_str()))
}
/// The reason `scene_isolation.py` gives when a file has no visible mesh.
const ALL_HIDDEN: &str = "hidden from rendering, but no visible character mesh exists";
/// How `weapon_source.py` begins the reason of a gun file's rig.
const GUN_FILE_RIG: &str = "rig of the gun file ";
/// The objects set aside and brought in, and the chosen character (`scene_isolation.py`).
fn scene(scene: Option<&Value>) -> (BTreeSet<&str>, BTreeSet<&str>, &str) {
    let list = |key: &str| scene.and_then(|s| s.get(key)).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
    (list("exclude"), list("include"), scene.and_then(|s| s.get("character")).and_then(Value::as_str).unwrap_or(""))
}

/// An expression chosen in the project is baked instead (its own comparison
/// comes first), and a model without shape keys has nothing to handle.
fn shape_keys_changed(receipt: &Receipt, now: &PreparationOptions, saved: Option<&Saved>) -> bool {
    text(&receipt.options, "shape_key_mode") != text(now, "shape_key_mode")
        && receipt.geometry_customization.face.is_none()
        && saved.is_none_or(|s| !s.analysis.morphs.is_empty())
}

/// Face in the game: the switch, the bone of each part the hero has a bone
/// for, and the shape keys a blink or a mouth is made from. Off, and on a hero
/// without face bones, none of it counts.
fn face_changed(receipt: &Receipt, now: &PreparationOptions) -> bool {
    let was = &receipt.options;
    if !face::on(was) && !face::on(now) {
        return false;
    }
    let target: Vec<Bone> = receipt.prepared.target.iter().map(Bone::from).collect();
    let parts: Vec<(face::Part, String)> = face::Part::ALL.into_iter().filter_map(|part| Some((part, face::hero_bone(&target, part)?))).collect();
    if parts.is_empty() {
        return false;
    }
    face::on(was) != face::on(now)
        || parts.iter().any(|(part, hero)| face_bone(was, *part, hero) != face_bone(now, *part, hero))
        || shape_changed(was, now, "face_blink_shape", |o| stored(o, "face_blink").is_some_and(Value::is_object), &["lid_L", "lid_R"])
        || shape_changed(was, now, "face_mouth_shape", |o| stored(o, "face_motion").and_then(|m| m.get("jaw_degrees")).is_some_and(Value::is_number), &["jaw"])
}
/// The model's bone that moves with the hero's `hero` bone: the chosen one, none
/// where the part is left out, and without a choice the one matched to it (a
/// part never chosen is found by name, which the record does not say).
fn face_bone<'a>(options: &'a PreparationOptions, part: face::Part, hero: &str) -> Option<&'a str> {
    match stored(options, face::CHOSEN).and_then(|b| b.get(part.key())).and_then(Value::as_str) {
        Some(chosen) => Some(chosen).filter(|name| !name.is_empty()),
        None => names(options, "mapping").into_iter().find(|(_, to)| *to == hero).map(|(name, _)| name),
    }
}
/// The shape key the conversion makes a part from (`made_lids.py` and
/// `made_mouth.py chosen`). A part that is not `played` now is not compared:
/// the build plays nothing with its weights, as `service::check_shape_amounts` says.
fn shape_changed(was: &PreparationOptions, now: &PreparationOptions, key: &str, played: impl Fn(&PreparationOptions) -> bool, parts: &[&str]) -> bool {
    let left_out = |o: &PreparationOptions| parts.iter().any(|part| stored(o, face::CHOSEN).and_then(|b| b.get(*part)).and_then(Value::as_str) == Some(""));
    let made = |o: &PreparationOptions| if played(o) && !left_out(o) { text(o, key).to_owned() } else { String::new() };
    played(now) && made(was) != made(now)
}

/// The angle that the weights of a blink or a mouth made from a shape key were
/// made for, as the record keeps it (nothing for a mouth whose lips already
/// followed the jaw). Compared after `face_changed`, so the shape key is the
/// same one; a part that is not played now is not compared. A build compares
/// the angles of its clips as well (`service::check_shape_amounts`).
fn shape_angle_changed(receipt: &Receipt, now: &PreparationOptions) -> bool {
    if !face::on(now) {
        return false;
    }
    let lids = stored(now, "face_blink").filter(|b| b.is_object()).map(|b| b.get("closed_degrees").and_then(Value::as_f64).unwrap_or(SHAPE_BLINK_DEGREES));
    let jaw = stored(now, "face_motion").and_then(|m| m.get("jaw_degrees")).and_then(Value::as_f64);
    !shape_amounts_match(|audit| receipt.prepared.algorithm_audits.get(audit), lids.as_slice(), jaw)
}

/// Automatic hair and cloth motion (it counts while moving parts are kept, and
/// only what the project states), breast motion and butt motion. The model has
/// or lacks the bones: turned on needs a conversion unless the model already
/// moves such bones, turned off only when it does. A check can add breast bones
/// to a model without them; butt motion on a model without such bones does nothing.
fn motion_changed(receipt: &Receipt, now: &PreparationOptions, saved: Option<&Saved>) -> bool {
    let was = &receipt.options;
    let keeps = |o: &PreparationOptions| on(o, "preserve_physics_bones") && stored(o, "physics_roots").and_then(Value::as_array).is_some_and(|r| !r.is_empty());
    const AUTOMATIC: &str = "automatic_secondary_motion";
    if keeps(was) && keeps(now) && stored(now, AUTOMATIC).is_some() && on(was, AUTOMATIC) != on(now, AUTOMATIC) {
        return true;
    }
    // Breast motion off and never chosen both keep the chest still.
    let breasts = (on(was, "breast_motion"), on(now, "breast_motion"));
    // Butt motion never chosen moves the butt bones the model gives physics.
    let butts = (stored(was, "butt_motion").and_then(Value::as_bool), stored(now, "butt_motion").and_then(Value::as_bool));
    if breasts.0 == breasts.1 && butts.0 == butts.1 {
        return false;
    }
    let plan: Option<secondary_bones::PreservationPlan> = receipt.prepared.algorithm_audits.get("preserved_physics_bones").and_then(|v| serde_json::from_value(v.clone()).ok());
    let roots: Vec<String> = plan.map(|plan| plan.groups.into_iter().map(|g| g.root).collect()).unwrap_or_default();
    // Which of the model's kept parts are breasts or butts, by its saved inspection.
    let moves = |bones: fn(&[Bone], &[String], &BTreeMap<String, String>) -> Vec<String>| -> Option<bool> {
        if roots.is_empty() {
            return Some(false);
        }
        let saved = saved?;
        let found = bones(&saved.analysis.bones, &saved.analysis.weighted_bones, &crate::following::map(was, "source_roles"));
        Some(roots.iter().any(|root| found.contains(root)))
    };
    let has_butts = || saved.is_some_and(|s| !secondary_bones::butt_bones(&s.analysis.bones, &s.analysis.weighted_bones, &crate::following::map(was, "source_roles")).is_empty());
    // The bones added in Blender are breasts by their name.
    let added = roots.iter().any(|root| secondary_bones::GENERATED_BREAST_BONES.contains(&root.as_str()));
    (breasts.0 != breasts.1 && (if added { Some(true) } else { moves(secondary_bones::still_breast_bones) }).is_some_and(|has| has != breasts.1))
        || (butts.0 != butts.1 && moves(secondary_bones::butt_bones).is_some_and(|has| if has { butts.1 == Some(false) } else { butts.1 == Some(true) && has_butts() }))
}

/// The body roles and, for a model with its own skeleton, the joint matches. The
/// matches of the bones kept as moving parts stay saved without being used.
fn matches_changed(receipt: &Receipt, now: &PreparationOptions, rigged: bool) -> bool {
    let was = &receipt.options;
    if names(was, "target_roles") != names(now, "target_roles") {
        return true;
    }
    if !rigged {
        return false;
    }
    let kept = receipt.prepared.algorithm_audits.get("preserved_physics_bones").and_then(|plan| plan.get("exported_bones")).and_then(Value::as_object);
    let used = |options, key| {
        let mut matches = names(options, key);
        matches.retain(|name, _| kept.is_none_or(|kept| !kept.contains_key(*name)));
        matches
    };
    names(was, "source_roles") != names(now, "source_roles") || ["mapping", "mapping_anchors"].iter().any(|key| used(was, key) != used(now, key))
}

/// The points an unrigged model is skinned from (numbers, also written as text).
fn landmarks(options: &PreparationOptions) -> BTreeMap<&str, Vec<Option<f64>>> {
    let number = |v: &Value| v.as_f64().or_else(|| v.as_str().and_then(|v| v.trim().parse().ok()));
    stored(options, "landmarks").and_then(Value::as_object).into_iter().flatten()
        .filter_map(|(role, point)| Some((role.as_str(), point.as_array()?.iter().map(number).collect()))).collect()
}

/// Maximum skin influences: 4 in every version when none was chosen.
fn influences(options: &PreparationOptions) -> f64 {
    stored(options, "influence_limit").and_then(Value::as_f64).unwrap_or(4.)
}

/// Bend the fingers to the hero's resting curl, on when never chosen. The choice
/// is younger than the first records: without an entry, the record of the bend
/// itself (`rest_alignment.finger_curl`) says that the version knew it.
fn finger_curl_changed(receipt: &Receipt, now: &PreparationOptions, rigged: bool) -> bool {
    const KEY: &str = "fit_finger_curl";
    let was = match stored(&receipt.options, KEY).and_then(Value::as_bool) {
        Some(chosen) => chosen,
        None if receipt.prepared.rest_alignment.values.contains_key("finger_curl") => true,
        None => return false,
    };
    let fingers = !rigged || names(&receipt.options, "mapping").values().any(|hero| hero.starts_with("finger_"));
    fingers && was != stored(now, KEY).and_then(Value::as_bool).unwrap_or(true)
}
