//! Shell-free Blender process boundary with embedded, byte-identical bridge scripts.
//! Includes the qualified rest-skeleton recovery planner.
use crate::blender_answer::{self, Answer};
use crate::source::{self, BlendStager, PackedImage};
use crate::{Result, invalid, path_text, write_json};
use deadlock_core::process::{CommandSpec, ToolExecutor};
use deadlock_project::asset_paths;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
pub use deadlock_core::blender_version::SUPPORTED_DESCRIPTION;
pub fn supported_version(version: [u32; 3]) -> bool {
    deadlock_core::blender_version::supported(version)
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BlenderValidation {
    pub path: String,
    pub version: String,
    pub launch_verified: bool,
    pub conversion_certified: bool,
}
const NO_VERSION: &str = "The selected executable did not report a Blender version.";
pub fn version_report(executable: &Path, text: &str) -> Result<BlenderValidation> {
    let regex = regex::Regex::new(r"Blender (\d+)\.(\d+)\.(\d+)").unwrap();
    let found = regex
        .captures(text)
        .ok_or_else(|| invalid(NO_VERSION))?;
    let mut version = [0; 3];
    for i in 0..3 {
        version[i] = found[i + 1]
            .parse()
            .map_err(|_| invalid("Invalid Blender version."))?;
    }
    if !supported_version(version) {
        return Err(crate::Error::UnsupportedBlender(version));
    }
    Ok(BlenderValidation {
        path: path_text(&asset_paths::resolve(executable)?)?,
        version: format!("{}.{}.{}", version[0], version[1], version[2]),
        launch_verified: true,
        conversion_certified: false,
    })
}
pub fn check_executable(executable: &Path) -> Result<()> {
    if executable.as_os_str().is_empty()
        || executable
            .to_str()
            .is_some_and(|value| value.trim().is_empty())
    {
        return Err(crate::Error::BlenderNotConfigured);
    }
    if !executable.is_file() {
        return Err(crate::Error::BlenderNotFound(
            executable.display().to_string(),
        ));
    }
    Ok(())
}
pub fn validate(executable: &Path, executor: &dyn ToolExecutor) -> Result<BlenderValidation> {
    let answer = launch(executable, executor);
    if let Some(told) = told(&answer) {
        blender_answer::remember(executable, told);
    }
    answer
}
fn launch(executable: &Path, executor: &dyn ToolExecutor) -> Result<BlenderValidation> {
    check_executable(executable)?;
    let output = executor.run(
        &CommandSpec::new(executable)
            .arg("--version")
            .timeout(std::time::Duration::from_secs(20)),
    )?;
    version_report(executable, &output.read_stdout_utf8(16 * 1024 * 1024)?)
}
/// What is wrong with the program chosen as Blender.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fault {
    /// Windows does not start it, or ends it before it runs.
    NotStarted,
    /// It runs, but does not answer as Blender does.
    NotBlender,
}
/// Asked after a run failed: whether the program itself is the reason, with what it answered. None where it is
/// Blender (in any version), or where that cannot be told.
pub fn fault(executable: &Path, executor: &dyn ToolExecutor) -> Option<(Fault, crate::Error)> {
    let answer = validate(executable, executor);
    let Some(Answer::Fault(fault)) = told(&answer) else { return None };
    Some((fault, answer.err()?))
}
/// `fault`'s question for Settings, which asks without a failed run.
pub fn tell(executable: &Path, executor: &dyn ToolExecutor) -> Answer {
    told(&validate(executable, executor)).unwrap_or(Answer::Unclear)
}
/// A failure that the program itself can be the reason of: it did not run to its end, or gave no version.
pub fn may_be_the_program(error: &crate::Error) -> bool {
    use deadlock_core::CoreError;
    match error {
        crate::Error::Core(CoreError::Io { .. } | CoreError::ToolFailed { .. }) => true,
        crate::Error::Validation(said) => said == NO_VERSION,
        _ => false,
    }
}
/// What an answer to `validate` tells about the program itself. None where it was not asked to its end.
fn told(answer: &Result<BlenderValidation>) -> Option<Answer> {
    use deadlock_core::CoreError;
    Some(match answer {
        Ok(_) => Answer::Blender,
        Err(crate::Error::Core(CoreError::Io { .. })) => Answer::Fault(Fault::NotStarted),
        // A code below zero is Windows' own (a library that is missing, a program that crashed).
        Err(crate::Error::Core(CoreError::ToolFailed { code: Some(code), .. })) if *code < 0 => Answer::Fault(Fault::NotStarted),
        Err(crate::Error::Core(CoreError::ToolFailed { .. })) => Answer::Fault(Fault::NotBlender),
        Err(crate::Error::Validation(said)) if said == NO_VERSION => Answer::Fault(Fault::NotBlender),
        Err(crate::Error::UnsupportedBlender(version)) => Answer::Unsupported(*version),
        Err(crate::Error::Validation(_)) => Answer::Blender,
        Err(crate::Error::Core(CoreError::Timeout { .. })) => Answer::Unclear,
        Err(_) => return None,
    })
}
pub fn detect() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&path) {
            let file = directory.join(if cfg!(windows) {
                "blender.exe"
            } else {
                "blender"
            });
            if file.is_file() {
                return Some(file);
            }
        }
    }
    let root = PathBuf::from(
        std::env::var_os("PROGRAMFILES").unwrap_or_else(|| "C:/Program Files".into()),
    )
    .join("Blender Foundation");
    let candidates: Vec<_> = fs::read_dir(root)
        .ok()?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|s| s.starts_with("Blender "))
        })
        .map(|entry| entry.path().join("blender.exe"))
        .filter(|path| path.is_file())
        .collect();
    // By version number, highest supported first (not by folder name order).
    deadlock_core::blender_version::choose_install(candidates)
}
pub(crate) const SCRIPTS: [(&str, &[u8]); 35] = [
    // The error that is written for the user (`Status::refused`).
    ("refusals.py", include_bytes!("../resources/blender/refusals.py")),
    // Flat sheets of loose bones tied by MMD joints (sheets.rs): re-hang and rest drape.
    ("mmd_sheets.py", include_bytes!("../resources/blender/mmd_sheets.py")),
    ("sheet_rest.py", include_bytes!("../resources/blender/sheet_rest.py")),
    ("mmd_source.py", include_bytes!("../resources/blender/mmd_source.py")),
    // The fit a clip made from an animation is retargeted with (worker.py writes it at Convert).
    ("animation_fit.py", include_bytes!("../resources/blender/animation_fit.py")),
    ("made_lids.py", include_bytes!("../resources/blender/made_lids.py")),
    ("made_mouth.py", include_bytes!("../resources/blender/made_mouth.py")),
    // Clips made from an animation (its own --python entry, `execute_script`).
    ("animation_export.py", include_bytes!("../resources/blender/animation_export.py")),
    // Ability objects (its own --python entry, `execute_script`).
    ("ability_object.py", include_bytes!("../resources/blender/ability_object.py")),
    ("staged_images.py", include_bytes!("../resources/blender/staged_images.py")),
    ("source_springs.py", include_bytes!("../resources/blender/source_springs.py")),
    ("readable_names.py", include_bytes!("../resources/blender/readable_names.py")),
    // Mandarin readings for readable material names (Unicode Unihan data).
    ("cjk_readings.txt", include_bytes!("../resources/blender/cjk_readings.txt")),
    ("mesh_export.py", include_bytes!("../resources/blender/mesh_export.py")),
    ("breast_bones.py", include_bytes!("../resources/blender/breast_bones.py")),
    ("scene_isolation.py", include_bytes!("../resources/blender/scene_isolation.py")),
    ("weapon_fit.py", include_bytes!("../resources/blender/weapon_fit.py")),
    ("weapon_source.py", include_bytes!("../resources/blender/weapon_source.py")),
    ("source_compatibility.py", include_bytes!("../resources/blender/source_compatibility.py")),
    ("source_rigs.py", include_bytes!("../resources/blender/source_rigs.py")),
    ("arm_skinning.py", include_bytes!("../resources/blender/arm_skinning.py")),
    ("arm_helpers.py", include_bytes!("../resources/blender/arm_helpers.py")),
    ("secondary_bones.py", include_bytes!("../resources/blender/secondary_bones.py")),
    ("leg_chains.py", include_bytes!("../resources/blender/leg_chains.py")),
    (
        "material_textures.py",
        include_bytes!("../resources/blender/material_textures.py"),
    ),
    (
        "source_helpers.py",
        include_bytes!("../resources/blender/source_helpers.py"),
    ),
    (
        "__init__.py",
        include_bytes!("../resources/blender/__init__.py"),
    ),
    (
        "algorithms.py",
        include_bytes!("../resources/blender/algorithms.py"),
    ),
    (
        "blend_source.py",
        include_bytes!("../resources/blender/blend_source.py"),
    ),
    (
        "clothing.py",
        include_bytes!("../resources/blender/clothing.py"),
    ),
    (
        "exact_bind.py",
        include_bytes!("../resources/blender/exact_bind.py"),
    ),
    (
        "retarget.py",
        include_bytes!("../resources/blender/retarget.py"),
    ),
    (
        "rigid_props.py",
        include_bytes!("../resources/blender/rigid_props.py"),
    ),
    (
        "static_face.py",
        include_bytes!("../resources/blender/static_face.py"),
    ),
    (
        "worker.py",
        include_bytes!("../resources/blender/worker.py"),
    ),
];
/// The script with the longest name that Blender opens when it runs `script`: that one, or one it imports.
fn longest_opened(script: &str) -> &str {
    match script {
        "worker.py" => "source_compatibility.py",
        "ability_object.py" => "material_textures.py",
        other => other,
    }
}
/// Refuses a job folder whose scripts Blender could not open. The scripts have the longest names of what the app itself
/// puts into the folder. Blender 5.2 and 5.3 take a longer path in Windows' long spelling, 5.0 then cannot save a file there.
fn check_scripts(folder: &Path, script: &str) -> Result<()> {
    let path = folder.join(longest_opened(script));
    match source::too_long_for_blender(&path) {
        Some(units) if cfg!(windows) => Err(source::TooLong::own(&path, units)),
        _ => Ok(()),
    }
}
pub fn install_scripts(directory: &Path) -> Result<PathBuf> {
    fs::create_dir_all(directory)?;
    let mut manifest = BTreeMap::new();
    for (name, data) in SCRIPTS {
        let path = directory.join(name);
        if !path.is_file() || fs::read(&path)? != data {
            deadlock_core::safety::atomic_write(&path, data)?;
        }
        manifest.insert(name, format!("{:x}", Sha256::digest(data)));
    }
    write_json(&directory.join("bridge-manifest.json"), &manifest)?;
    Ok(directory.join("worker.py"))
}
#[derive(Clone)]
pub struct BlenderBridge {
    pub executable: PathBuf,
    pub executor: Arc<dyn ToolExecutor>,
}
#[derive(Serialize)]
struct Job<'a, T> {
    #[serde(flatten)]
    request: &'a T,
    result: String,
    workspace: String,
}
#[derive(Deserialize)]
struct Status {
    status: String,
    #[serde(default)]
    error: Option<String>,
    /// The error is written for the user, about their file or a choice (refusals.py `Refused`).
    #[serde(default)]
    refused: bool,
}
/// The worker's own words when it stopped with an error, from the result it wrote.
fn worker_error(result: &Path) -> Option<String> {
    failed_status(result)?.error
}
fn failed_status(result: &Path) -> Option<Status> {
    let status: Status = serde_json::from_slice(&fs::read(result).ok()?).ok()?;
    (status.status == "error").then_some(status)
}
/// The line under a refusal of the worker, before what Blender wrote. The help of an error knows a refusal by it.
pub const REFUSED: &str = "The app's Blender script refused this.";
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum Request {
    RecoverMaterials {
        source: String,
        hero_root: String,
    },
    Inspect {
        source: String,
        #[serde(default)]
        rotation: [f64; 3],
        #[serde(skip_serializing_if = "Option::is_none")]
        garment_source: Option<String>,
        /// Explicit scene-object choices (include/exclude/character rig).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scene: Option<serde_json::Value>,
        /// Add breast bones where the chest has breasts (breast motion).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        breast_bones: Option<serde_json::Value>,
        /// Add the gun file's meshes (the right hand holds them).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        weapon_source: Option<crate::weapon::GunFile>,
        /// Ask for the model's joint graph (`sheets::automatic` only).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        sheet_graph: bool,
        /// Re-hang flat sheets of loose bones by this `sheets::Plan`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sheets: Option<serde_json::Value>,
        /// Measure which bones carry what each shape key moves down (`made_mouth.measure`),
        /// asked only for a hero whose face the app moves (`face_track::moves_hero`).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        face_lips: bool,
        /// Weapon-model projects: the source may be a gun-only file.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<deadlock_project::ModelInputMode>,
    },
    StageBlend {
        source: String,
        destination: String,
    },
    /// Import an MMD model with MMD Tools and save it as a packed Blender file.
    StageMmd {
        source: String,
        destination: String,
    },
    Prepare {
        source: String,
        mode: deadlock_project::ModelInputMode,
        target: Vec<deadlock_skeleton::transforms::PreparedBone>,
        hero_root: String,
        options: deadlock_project::PreparationOptions,
        rotation: [f64; 3],
        correction: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        garment_source: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        face: Option<deadlock_project::customization::Face>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        props: Vec<deadlock_project::customization::Prop>,
        /// Fitted gun meshes: source objects, source->target transform and skinning.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        weapon: Option<crate::weapon::Plan>,
        /// Bones of the offered gun candidates (bone -> candidate ids), as the
        /// inspection marked them; charms hanging from the gun are found by them.
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        gun_bones: std::collections::BTreeMap<String, Vec<String>>,
        /// The breast-bone request the inspection used, repeated here.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        breast_bones: Option<serde_json::Value>,
        /// The gun-file request the inspection used, repeated here.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        weapon_source: Option<crate::weapon::GunFile>,
        /// The chest anchor of `cloak_rules`, always written, so the worker
        /// follows the switch in force (its own default is not used).
        #[serde(default)]
        chest_anchor: bool,
        /// The wider moving-part detection (`wider_detection`), written only
        /// when on; the worker takes its absence as off, whatever its own
        /// default.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        wider_detection: bool,
        /// Shorten the shins finds a knee without skin by its joint
        /// (`fitting::KNEES_FROM_JOINTS`), written only when on; the worker
        /// takes its absence as off.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        knees_from_joints: bool,
        /// Drape fans are kept as chains (`wider_detection::DRAPE_FANS`),
        /// written only when on; the worker takes its absence as off.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        drape_fans: bool,
        /// Thigh skin moves onto the hero's thigh twist joints
        /// (`fitting::THIGH_TWIST`), written only when on; the worker takes
        /// its absence as off.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        thigh_twist: bool,
        /// Half of the skin on a model's hip helper joints follows the thigh
        /// (the project's choice `fitting::HIP_HELPERS`, never in a
        /// correction), written only when on; the worker takes its absence as
        /// off.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        hip_helpers: bool,
        /// The thigh's share of the skin at the hip is widened and smoothed
        /// (the project's choice `fitting::HIP_BLEND`, never in a
        /// correction), written only when on; the worker takes its absence as
        /// off.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        hip_blend: bool,
        /// The surface values taken from the model's file
        /// (`deadlock_project::source_surfaces`), each written only when on;
        /// the worker takes an absent one as off.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        plain_metal: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        two_sided: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        color_alpha: bool,
        /// The sheet plan the inspection used, repeated here (absent without sheets).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sheets: Option<serde_json::Value>,
        /// A correction's Leg joints record (`rest_alignment.leg_joint_fit`) of
        /// the preparation it corrects: the corrected scene stands on the hero's
        /// own skeleton, so its own fit measures nothing (absent otherwise).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        corrected_leg_fit: Option<serde_json::Value>,
    },
}
/// What an inspection repeats besides the source and its rotation.
#[derive(Debug, Clone, Default)]
pub struct InspectInputs {
    pub garment: Option<PathBuf>,
    pub scene: Option<serde_json::Value>,
    pub breast_bones: Option<serde_json::Value>,
    pub weapon_source: Option<crate::weapon::GunFile>,
    pub weapon_model: bool,
    /// Ask for the joint graph (`sheets::automatic`).
    pub sheet_graph: bool,
    /// A `sheets::Plan` to re-hang by.
    pub sheets: Option<serde_json::Value>,
    /// Measure the lips for Face in the game (`Request::Inspect::face_lips`).
    pub face_lips: bool,
}
impl BlenderBridge {
    /// Runs one of the bridge's own scripts other than `worker.py` (its own
    /// `--python` entry) with `request` as its job. A script failure is
    /// answered with the script's own error words.
    pub fn execute_script<T: Serialize, R: DeserializeOwned>(
        &self,
        script: &str,
        request: &T,
        destination: &Path,
    ) -> Result<R> {
        if script == "worker.py" || !SCRIPTS.iter().any(|(name, _)| *name == script) {
            return Err(invalid("Unknown Blender bridge script."));
        }
        let destination = asset_paths::resolve(destination)?;
        let folder = destination.join("bridge");
        check_scripts(&folder, script)?;
        fs::create_dir_all(&destination)?;
        let result = destination.join("blender-result.json");
        if result.exists() {
            fs::remove_file(&result)?;
        }
        install_scripts(&folder)?;
        let job = destination.join("job.json");
        write_json(
            &job,
            &Job {
                request,
                result: path_text(&result)?,
                workspace: path_text(&destination)?,
            },
        )?;
        if let Err(error) = self.executor.run(
            &CommandSpec::new(&self.executable)
                .args([
                    "--background",
                    "--factory-startup",
                    "--disable-autoexec",
                    "--python-exit-code",
                    "23",
                    "--python",
                ])
                .arg(folder.join(script))
                .arg("--")
                .arg(job)
                .current_dir(&destination),
        ) {
            return Err(worker_error(&result).map_or(error.into(), invalid));
        }
        if !result.is_file() {
            return Err(invalid("Blender returned without a result. See the full Blender log."));
        }
        let bytes = fs::read(&result)?;
        let status: Status = serde_json::from_slice(&bytes)?;
        if status.status != "ok" {
            return Err(invalid(status.error.unwrap_or_else(|| "Blender stopped without saying why.".into())));
        }
        Ok(serde_json::from_slice(&bytes)?)
    }
    pub fn execute<T: Serialize, R: DeserializeOwned>(
        &self,
        request: &T,
        destination: &Path,
    ) -> Result<R> {
        let destination = asset_paths::resolve(destination)?;
        check_scripts(&destination.join("bridge"), "worker.py")?;
        fs::create_dir_all(&destination)?;
        let result = destination.join("blender-result.json");
        if result.exists() {
            fs::remove_file(&result)?;
        }
        let worker = install_scripts(&destination.join("bridge"))?;
        let job = destination.join("job.json");
        write_json(
            &job,
            &Job {
                request,
                result: path_text(&result)?,
                workspace: path_text(&destination)?,
            },
        )?;
        self.executor.run(
            &CommandSpec::new(&self.executable)
                .args([
                    "--background",
                    "--factory-startup",
                    "--disable-autoexec",
                    "--python-exit-code",
                    "23",
                    "--python",
                ])
                .arg(worker)
                .arg("--")
                .arg(job)
                .current_dir(&destination),
        ).map_err(|error| match failed_status(&result).filter(|status| status.refused).and_then(|status| status.error) {
            // The worker's own words first, then what Blender wrote.
            Some(said) => deadlock_core::CoreError::Integrity(format!("{said}\n{REFUSED}\n{error}")),
            None => error,
        })?;
        if !result.is_file() {
            return Err(invalid(
                "Blender returned without a preparation receipt. See the full Blender log.",
            ));
        }
        let bytes = fs::read(&result)?;
        let status: Status = serde_json::from_slice(&bytes)?;
        if status.status != "ok" {
            return Err(invalid(
                status
                    .error
                    .unwrap_or_else(|| "Blender preparation failed.".into()),
            ));
        }
        Ok(serde_json::from_slice(&bytes)?)
    }
    pub fn inspect<R: DeserializeOwned>(
        &self,
        source: &Path,
        destination: &Path,
        rotation: [f64; 3],
        garment: Option<&Path>,
        scene: Option<serde_json::Value>,
        breast_bones: Option<&serde_json::Value>,
    ) -> Result<R> {
        let inputs = InspectInputs {
            garment: garment.map(Path::to_path_buf),
            scene,
            breast_bones: breast_bones.cloned(),
            ..Default::default()
        };
        self.inspect_with(source, destination, rotation, &inputs)
    }
    pub fn inspect_with<R: DeserializeOwned>(
        &self,
        source: &Path,
        destination: &Path,
        rotation: [f64; 3],
        inputs: &InspectInputs,
    ) -> Result<R> {
        if !rotation.iter().all(|v| v.is_finite()) {
            return Err(invalid("Source rotation must contain finite values."));
        }
        self.execute(
            &Request::Inspect {
                source: path_text(source)?,
                rotation,
                garment_source: inputs.garment.as_deref().map(path_text).transpose()?,
                scene: inputs.scene.clone(),
                breast_bones: inputs.breast_bones.clone(),
                weapon_source: inputs.weapon_source.clone(),
                sheet_graph: inputs.sheet_graph,
                sheets: inputs.sheets.clone(),
                face_lips: inputs.face_lips,
                mode: inputs.weapon_model.then_some(deadlock_project::ModelInputMode::Weapon),
            },
            destination,
        )
    }
}
impl BlendStager for BlenderBridge {
    fn stage_blend(&self, source: &Path, destination: &Path) -> Result<Vec<PackedImage>> {
        #[derive(Deserialize)]
        struct Reply {
            #[serde(default)]
            packed_images: Vec<PackedImage>,
        }
        let destination = asset_paths::resolve(destination)?;
        // From 260 characters on Blender opens a file only in Windows' long spelling; it then finds what lies beside the
        // file by it too.
        let opened = if source::too_long_for_blender(source).is_some() { deadlock_core::safety::long_path(source) } else { source.to_path_buf() };
        let response: Reply = self.execute(
            &Request::StageBlend {
                source: path_text(&opened)?,
                destination: path_text(&destination)?,
            },
            &destination.parent().unwrap().join("blend-import"),
        )?;
        Ok(response.packed_images)
    }
    fn stage_mmd(&self, source: &Path, destination: &Path) -> Result<Vec<PackedImage>> {
        #[derive(Deserialize)]
        struct Reply {
            #[serde(default)]
            packed_images: Vec<PackedImage>,
        }
        let destination = asset_paths::resolve(destination)?;
        let job = destination.parent().unwrap().join("mmd-import");
        let response: Reply = self
            .execute(
                &Request::StageMmd {
                    source: path_text(source)?,
                    destination: path_text(&destination)?,
                },
                &job,
            )
            .map_err(|error| {
                // The worker's own words (MMD Tools missing for this Blender,
                // a file it cannot read) instead of "External tool failed";
                // the full Blender output stays in the logs.
                worker_error(&job.join("blender-result.json")).map_or(error, invalid)
            })?;
        Ok(response.packed_images)
    }
}
pub fn correction_command(executable: &Path, path: &Path, workspace: &Path) -> Result<CommandSpec> {
    let path = asset_paths::resolve(path)?;
    let workspace = asset_paths::resolve(workspace)?;
    if !path.starts_with(&workspace) || crate::source::suffix(&path) != "blend" || !path.is_file() {
        return Err(invalid(
            "Only a workspace prepared.blend may be opened for correction.",
        ));
    }
    check_executable(executable)?;
    Ok(CommandSpec::new(executable)
        .arg("--disable-autoexec")
        .arg(path))
}

#[cfg(test)]
mod longest_opened_tests {
    /// `longest_opened` follows what the scripts import when they start.
    #[test]
    fn the_longest_name_a_script_opens_is_the_one_checked() {
        let text = |name: &str| super::SCRIPTS.iter().find(|(script, _)| *script == name).map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned());
        for entry in ["worker.py", "ability_object.py", "animation_export.py"] {
            let mut opened = vec![entry.to_owned()];
            let mut at = 0;
            while at < opened.len() {
                for line in text(&opened[at]).unwrap().lines() {
                    let Some(module) = line.strip_prefix("import ").or_else(|| line.strip_prefix("from ")).and_then(|rest| rest.split_whitespace().next()) else { continue };
                    let name = format!("{module}.py");
                    if text(&name).is_some() && !opened.contains(&name) { opened.push(name); }
                }
                at += 1;
            }
            assert_eq!(opened.iter().map(String::len).max().unwrap(), super::longest_opened(entry).len(), "{entry}: {opened:?}");
        }
    }
}
