//! Independent component staging, native compilation and frozen/install revalidation.
use crate::{
    row_names,
    CancellationToken, Result, compiled, fail, icons, materials, motion, read, read_file,
    resources::{self, ResourceEntry, ResourceKind, ResourceReceipt},
    sha, texture_recolor,
};
use deadlock_core::{TimingRecorder, process::ToolExecutor, safety, text::casefold};
use deadlock_project::{
    ModelInputMode, Project, Settings,
    customization::{HeroMaterial, ResourceReplacement},
};
use deadlock_tools::{compiler, toolchain};
use deadlock_vpk::{Hashes, Vpk, resource_references};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClothingReadiness {
    pub ready: bool,
    pub mode: String,
    pub message: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentReceipt {
    pub schema: u32,
    pub hero_path: String,
    pub model_enabled: bool,
    pub icons: icons::IconReceipt,
    /// Item icons (Extras → Items): the game's item pictures, the same for every hero.
    #[serde(default = "crate::item_icons::empty_receipt")]
    pub item_icons: icons::IconReceipt,
    pub animations: motion::AnimationReceipt,
    pub effects: ResourceReceipt,
    pub audio: ResourceReceipt,
    /// Hero colors: the hero's own materials recolored in place.
    #[serde(default)]
    pub materials: materials::MaterialReceipt,
    /// Effect edits (Extras → Effects): the edited parts of the hero's effect trees.
    #[serde(default)]
    pub effect_edits: crate::effect_build::EffectEditReceipt,
    /// Ability objects (Extras → Objects): game objects with only their mesh
    /// replaced. Absent from the JSON when there are none, so other receipts
    /// stay byte for byte.
    #[serde(default, skip_serializing_if = "crate::ability_objects::ObjectReceipt::is_empty")]
    pub ability_objects: crate::ability_objects::ObjectReceipt,
    /// Renamed shop items (Extras → Items): the language files written and the
    /// game files they were made from. Absent from the JSON when there are none.
    #[serde(default, skip_serializing_if = "crate::item_names::NamesReceipt::is_empty")]
    pub item_names: crate::item_names::NamesReceipt,
    /// The hero's tags on the select screen: the heroes text files written and
    /// the game files they were made from. Absent from the JSON when there are none.
    #[serde(default, skip_serializing_if = "crate::hero_tags::TagsReceipt::is_empty")]
    pub hero_tags: crate::hero_tags::TagsReceipt,
    /// The hero's name picture: the game's two name pictures written with the
    /// user's SVG. Absent from the JSON when there is none.
    #[serde(default, skip_serializing_if = "crate::name_pictures::NameReceipt::is_empty")]
    pub name_pictures: crate::name_pictures::NameReceipt,
    /// Item changes left out of the mod for the app's items file (switch
    /// `items_file::on`). Absent from the JSON when there are none.
    #[serde(default, skip_serializing_if = "crate::items_file::LeftOut::is_empty")]
    pub items_file: crate::items_file::LeftOut,
    pub files: Hashes,
    pub original_resources: Hashes,
    pub prepared_content: PathBuf,
    pub clothing: Option<ClothingReadiness>,
    pub native_validated: bool,
    pub in_game_validated: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentInspection {
    pub model_enabled: bool,
    pub icons: Vec<icons::IconEntry>,
    #[serde(default)]
    pub item_icons: Vec<icons::IconEntry>,
    pub animations: Vec<motion::AnimationEntry>,
    pub effects: Vec<ResourceEntry>,
    pub audio: Vec<ResourceEntry>,
    #[serde(default)]
    pub materials: Vec<materials::MaterialEntry>,
    /// Effect edits: every enabled row with each part's outcome (written,
    /// unchanged, left out, the user's own file, another effect's edit).
    #[serde(default)]
    pub effect_edits: Vec<crate::effect_build::EditedTree>,
    /// Ability objects whose rows were checked (offered, prepared and current).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ability_objects: Vec<String>,
    /// Renamed shop items: what a build would write, and rows whose item the
    /// game does not have (`unknown`, also among the warnings).
    #[serde(default, skip_serializing_if = "crate::item_names::NamesReceipt::is_empty")]
    pub item_names: crate::item_names::NamesReceipt,
    /// The hero's tags: what a build would write, and why it cannot when it
    /// cannot (`unknown`, also among the warnings).
    #[serde(default, skip_serializing_if = "crate::hero_tags::TagsReceipt::is_empty")]
    pub hero_tags: crate::hero_tags::TagsReceipt,
    /// The hero's name picture: what a build would write.
    #[serde(default, skip_serializing_if = "crate::name_pictures::NameReceipt::is_empty")]
    pub name_pictures: crate::name_pictures::NameReceipt,
    pub clothing: Option<ClothingReadiness>,
    pub native_compile_required: bool,
    pub warnings: Vec<String>,
    pub native_validated: bool,
    pub in_game_validated: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimationDiscovery {
    #[serde(flatten)]
    pub row: motion::AnimationRow,
    /// The readable name, group, graph naming and derived-copy parent (Motion page).
    #[serde(flatten)]
    pub details: motion::ClipDetails,
    pub path: String,
    pub supported: bool,
    /// Other heroes whose own animation graphs play this clip (`motion::clip_users`); absent when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_used_by: Vec<String>,
}
impl AnimationDiscovery {
    /// The Motion rows of `clips`, each with the other heroes the game data names for it.
    pub fn listed(archive: &Vpk, model: &str, clips: Vec<motion::CatalogClip>, cancel: &crate::CancellationToken) -> Vec<Self> {
        let mut users = motion::clip_users(archive, model, &clips, cancel);
        clips
            .into_iter()
            .map(|clip| AnimationDiscovery {
                path: clip.row.target.clone(),
                also_used_by: users.remove(&casefold(&clip.row.target)).unwrap_or_default(),
                row: clip.row,
                details: clip.details,
                supported: true,
            })
            .collect()
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentCatalog {
    pub hero_path: String,
    pub icons: Vec<icons::IconDiscovery>,
    pub animations: Vec<AnimationDiscovery>,
    pub effects: Vec<resources::CatalogRow>,
    pub audio: Vec<resources::CatalogRow>,
    /// The hero's own materials for Hero colors.
    pub materials: Vec<materials::MaterialRow>,
    pub variants: Vec<crate::variants::Variant>,
    pub animation_unavailable: Option<String>,
    pub warnings: Vec<String>,
    pub includes_animations: bool,
    /// How many reads of the game's files failed while this was made (`unread`; a warning names
    /// the parts): the app does not answer later calls from such a catalog, and the page asks
    /// `extras_readable` whether the lists can be read again.
    #[serde(default)]
    pub unread: usize,
}
/// The pipeline's reader of the hero's own meshes (from its decompiled
/// sources), for hero colors whose color ranges change one part
/// (`deadlock_project::color_parts`). Asked only when such a range exists.
pub trait HeroMeshes {
    /// The meshes of `project`'s hero that use `material` (a `.vmat` path).
    fn hero_meshes(&self, project: &Project, material: &str) -> std::result::Result<Vec<deadlock_project::color_parts::PartMesh>, String>;
}
struct BoundMeshes<'a> {
    meshes: &'a dyn HeroMeshes,
    project: &'a Project,
}
impl deadlock_project::color_parts::PartMeshes for BoundMeshes<'_> {
    fn part_meshes(&self, material: &str) -> std::result::Result<Vec<deadlock_project::color_parts::PartMesh>, String> {
        self.meshes.hero_meshes(self.project, material)
    }
}
pub struct ComponentService<'a> {
    pub settings: &'a Settings,
    pub runner: &'a dyn ToolExecutor,
    pub cancel: &'a CancellationToken,
    pub clock: &'a TimingRecorder,
    pub log: &'a dyn Fn(&str),
}
#[derive(Default)]
struct Selection {
    icons: Vec<ResourceReplacement>,
    item_icons: Vec<ResourceReplacement>,
    animations: Vec<ResourceReplacement>,
    effects: Vec<ResourceReplacement>,
    audio: Vec<ResourceReplacement>,
    materials: Vec<HeroMaterial>,
    effect_edits: Vec<deadlock_project::effect_edit::EffectEditRow>,
    /// The rows the app adds by itself (`part_effects::default_rows`: the hidden
    /// outline of a reload prop the mapping switches off, the hidden effects on
    /// hero parts), built after `effect_edits` when the game
    /// has the effect; a row of the user's on the same effect takes the hidden
    /// parts instead.
    door_rows: Vec<deadlock_project::effect_edit::EffectEditRow>,
    ability_objects: Vec<deadlock_project::ability_objects::AbilityObjectRow>,
    item_names: Vec<deadlock_project::item_names::ItemNameRow>,
    hero_tags: Vec<deadlock_project::hero_tags::HeroTagRow>,
    /// The colours of the hero's tags and ability icons (absent when none is set).
    hero_colors: Option<deadlock_project::hero_colors::HeroColors>,
    /// The hero's name area (absent when none is set).
    name_area: Option<deadlock_project::name_area::NameArea>,
    name_pictures: Vec<deadlock_project::name_pictures::NamePictureRow>,
    /// Item changes the items file applies instead of the mod (switch on).
    items_out: crate::items_file::LeftOut,
    clothing: Option<ClothingReadiness>,
}
impl Selection {
    fn any(&self) -> bool {
        !self.items_out.is_empty()
            || !self.icons.is_empty()
            || !self.item_icons.is_empty()
            || !self.animations.is_empty()
            || !self.effects.is_empty()
            || !self.audio.is_empty()
            || !self.materials.is_empty()
            || !self.effect_edits.is_empty()
            || !self.door_rows.is_empty()
            || !self.ability_objects.is_empty()
            || !self.item_names.is_empty()
            || !self.hero_tags.is_empty()
            || self.hero_colors.is_some()
            || self.name_area.is_some()
            || !self.name_pictures.is_empty()
    }
    /// The effect rows a build stages: the user's, then the reload prop's rows
    /// whose effect `present` finds (a game without the effect builds without it).
    fn built_effect_rows(&self, present: impl Fn(&str) -> bool) -> Vec<deadlock_project::effect_edit::EffectEditRow> {
        self.effect_edits.iter().cloned().chain(self.door_rows.iter().filter(|r| present(&r.target)).cloned()).collect()
    }
    /// The casefolded targets of the user's own effect files (they win over an edit).
    fn effect_files(&self) -> BTreeSet<String> {
        self.effects.iter().map(|r| casefold(r.target.as_deref().unwrap_or_default())).collect()
    }
    fn rows(&self) -> impl Iterator<Item = &ResourceReplacement> {
        self.icons
            .iter()
            .chain(&self.animations)
            .chain(&self.effects)
            .chain(&self.audio)
    }
    /// Every packaged game path, casefolded.
    fn targets(&self) -> BTreeSet<String> {
        self.rows()
            .chain(&self.item_icons)
            .map(|r| casefold(r.target.as_deref().unwrap_or_default()))
            .chain(self.materials.iter().map(|m| casefold(m.target.as_deref().unwrap_or_default())))
            .chain(self.ability_objects.iter().map(|r| casefold(&r.compiled_target().unwrap_or_default())))
            .chain(self.name_pictures.iter().map(|r| casefold(&r.target)))
            .collect()
    }
}
pub fn clothing_readiness(mode: &str) -> Result<ClothingReadiness> {
    if !["preserve", "weighted", "simulated"].contains(&mode) {
        return Err(fail("Unknown clothing motion choice."));
    }
    let ready = mode != "simulated";
    Ok(ClothingReadiness{ready,mode:mode.into(),message:if ready{"Existing cloth preservation remains enabled. Weighted garments move with the model skeleton; they do not gain independent simulation."}else{"New dynamic cloth authoring is not ready for packaging. It needs a Source 2 cloth proxy, pinned vertices, solver controls, render bindings and collision shapes, followed by native compiler and in-game validation. Use weighted clothing while this exporter is being developed."}.into()})
}
/// The casefolded targets of the project's own effect replacement files, as
/// a build passes them to `effect_build::stage` (the effect player uses it).
/// A project a build would refuse as having nothing to build has none.
pub fn effect_files(project: &Project) -> Result<BTreeSet<String>> {
    Ok(chosen(project)?.effect_files())
}
/// The project's own effect replacement files (Extras → Effects file rows)
/// a build stages with `resources::stage`, in project order. A project a
/// build would refuse as having nothing to build has none.
pub fn effect_replacements(project: &Project) -> Result<Vec<ResourceReplacement>> {
    Ok(chosen(project)?.effects)
}
/// What a build includes, refused when it would include nothing.
fn selection(project: &Project) -> Result<Selection> {
    let chosen = chosen(project)?;
    if !project.customization.model_enabled() && !chosen.any() {
        return Err(fail(NOTHING_TO_BUILD));
    }
    Ok(chosen)
}
/// Analyze: every picture the build would stage (icons and item icons) must read
/// as a picture. A project whose rows do not pass `chosen` is left to the build.
/// `pak`: the game's archive, read only to name the row a refusal is about.
pub fn check_pictures(project: &Project, pak: &Path, cancel: &CancellationToken) -> Result<()> {
    let Ok(chosen) = chosen(project) else { return Ok(()) };
    icons::check_pictures(row_names::ICON, &chosen.icons, cancel).map_err(|error| match Vpk::open(pak) {
        Ok(archive) => icons::of_select_screen(&archive, &project.original_model, &chosen.icons, error, cancel),
        Err(_) => error,
    })?;
    icons::check_pictures(row_names::ITEM_ICON, &chosen.item_icons, cancel)
}
/// The refusal of a row without a file of the user's.
pub const NO_FILE: &str = "Add a source file for each enabled character replacement, or remove its empty row.";
/// The refusal of a row that says nothing of what it replaces.
pub const NO_DESTINATION: &str = "Choose which hero asset to replace. Find character assets first.";
/// The build's refusal of a project without a replacement model and without extras.
pub const NOTHING_TO_BUILD: &str = "Add an icon, item icon, animation, effect or audio replacement, an effect edit or a hero color, or include a replacement model before building.";
/// What a build includes, with every check of `selection` except the one for
/// a project with nothing to build (then every list is empty).
fn chosen(project: &Project) -> Result<Selection> {
    project.customization.validate().map_err(fail)?;
    let value = &project.customization;
    let mut chosen = Selection::default();
    if value.active() {
        for (destination, source) in [
            (&mut chosen.icons, &value.icons),
            (&mut chosen.item_icons, &value.item_icons),
            (&mut chosen.animations, &value.animations),
            (&mut chosen.effects, &value.effects),
            (&mut chosen.audio, &value.audio),
        ] {
            destination.extend(
                source
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .filter(|row| row.enabled.unwrap_or(true))
                    .cloned(),
            );
        }
        if let Some(colors) = value.hero_materials.as_ref().filter(|c| c.enabled.unwrap_or(true)) {
            chosen.materials.extend(
                colors
                    .materials
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .filter(|row| row.enabled.unwrap_or(true))
                    .cloned(),
            );
        }
        chosen.effect_edits.extend(value.effect_edits.as_deref().unwrap_or_default().iter().filter(|r| r.enabled).cloned());
        chosen.ability_objects.extend(value.ability_objects.as_deref().unwrap_or_default().iter().filter(|r| r.enabled).cloned());
        chosen.item_names.extend(value.item_names.as_deref().unwrap_or_default().iter().filter(|r| r.enabled).cloned());
        chosen.hero_tags.extend(value.hero_tags.as_deref().unwrap_or_default().iter().filter(|r| r.enabled).cloned());
        chosen.hero_colors = value.hero_colors.clone().filter(|c| !c.is_empty());
        chosen.name_area = value.name_area.filter(|a| !a.is_empty());
        chosen.name_pictures.extend(value.name_pictures.as_deref().unwrap_or_default().iter().filter(|r| r.enabled).cloned());
    }
    // With extras paused too: the hidden outline and the hidden effects on hero parts belong to the replacement model.
    chosen.door_rows = crate::reload_doors::merge(&mut chosen.effect_edits, crate::part_effects::default_rows(project));
    for row in &chosen.ability_objects {
        if row.source.trim().is_empty() {
            return Err(row_names::of_row(row_names::OBJECT, &row.target, fail(crate::ability_objects::EMPTY_ROW)));
        }
    }
    if !chosen.materials.is_empty() {
        // A separate mode: the game's own model keeps its meshes and only these
        // compiled materials change. A replacement model has its own materials.
        if value.model_enabled() {
            return Err(fail(
                "Hero colors change the game's own model. Turn off Include replacement model and textures in Extras → Build options, or recolor your replacement model in Appearance → Surface changes.",
            ));
        }
        for row in &chosen.materials {
            if row.target.as_deref().unwrap_or_default().trim().is_empty() {
                return Err(fail(
                    "Choose a material for each hero color, or remove the empty row.",
                ));
            }
        }
    }
    if value.active() {
        for (kind, rows) in [
            (row_names::ICON, &value.icons),
            (row_names::ANIMATION, &value.animations),
            (row_names::EFFECT, &value.effects),
            (row_names::SOUND, &value.audio),
            (row_names::ITEM_ICON, &value.item_icons),
        ] {
            for (index, row) in rows.as_deref().unwrap_or_default().iter().enumerate().filter(|(_, row)| row.enabled.unwrap_or(true)) {
                let empty = |text: &Option<String>| text.as_deref().unwrap_or_default().trim().is_empty();
                let refused = |why: &str| Err(row_names::of_row(kind, &row_names::replacement(row, index), fail(why)));
                if kind == row_names::ITEM_ICON {
                    if empty(&row.source) || empty(&row.target) {
                        return refused(crate::item_icons::EMPTY_ROW);
                    }
                    continue;
                }
                // A silenced sound has no file (validate refuses silence on other kinds),
                // nor has a clip taken from another hero (validate refuses one with a file).
                if empty(&row.source) && !row.silenced() && row.taken.is_none() {
                    return refused(NO_FILE);
                }
                if empty(&row.target) {
                    return refused(NO_DESTINATION);
                }
            }
        }
        let equipment = value.equipment.as_ref();
        if value
            .physics
            .as_ref()
            .is_some_and(|p| p.enabled.unwrap_or(false))
            && equipment.is_some_and(|e| {
                e.variants
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .any(|v| v.enabled.unwrap_or(true))
            })
        {
            return Err(fail(
                "Build tested cloth physics for one replacement model at a time. Disable alternate model projects for this build.",
            ));
        }
        if let Some(garment) = value
            .clothing
            .as_ref()
            .filter(|c| c.enabled.unwrap_or(false))
        {
            if !value.model_enabled() {
                return Err(fail(
                    "Include a replacement model to add clothing. Clothing is prepared with that model.",
                ));
            }
            let readiness = clothing_readiness(garment.mode.as_deref().unwrap_or("weighted"))?;
            if !readiness.ready {
                return Err(fail(&readiness.message));
            }
            if project.model_input_mode == ModelInputMode::Prepared {
                return Err(fail(
                    "Use Prepare with your Blender, GLB, glTF or FBX model to add this garment. If clothing is already included in your DMX, turn off Add clothing.",
                ));
            }
            deadlock_preparation::service::check_handoff(project).map_err(fail)?;
            chosen.clothing = Some(readiness);
        }
        let geometry = equipment.is_some_and(|e| {
            e.enabled.unwrap_or(false)
                && e.props
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .any(|p| p.enabled.unwrap_or(true))
        }) || value.face.as_ref().is_some_and(|f| {
            f.enabled.unwrap_or(false) && f.weights.as_ref().is_some_and(|w| !w.is_empty())
        });
        let mesh = equipment.is_some_and(|e| {
            e.enabled.unwrap_or(false) && e.meshes.as_ref().is_some_and(|m| !m.is_empty())
        });
        let appearance = value.appearance.as_ref().is_some_and(|a| {
            a.enabled.unwrap_or(false)
                && a.materials
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .any(|m| m.enabled.unwrap_or(true))
        });
        if geometry || mesh || appearance {
            if !value.model_enabled() {
                return Err(fail(
                    "Include a replacement model to use Appearance, Equipment or a static facial expression. To recolor the hero's own model instead, use Extras → Colors.",
                ));
            }
            if geometry {
                deadlock_preparation::service::check_handoff(project).map_err(fail)?;
            }
        }
    }
    // With the items file on, item changes never go into the mod: the app's items file applies them.
    if crate::items_file::on() {
        chosen.items_out.pictures = std::mem::take(&mut chosen.item_icons).into_iter().filter_map(|r| r.target).collect();
        chosen.items_out.names = std::mem::take(&mut chosen.item_names);
    }
    crate::face_clips::check_made_for(project, &chosen.animations)?;
    Ok(chosen)
}
pub fn input_paths(project: &Project) -> Result<Vec<PathBuf>> {
    let value = &project.customization;
    let mut paths = vec![];
    for rows in [
        &value.icons,
        &value.item_icons,
        &value.animations,
        &value.effects,
        &value.audio,
    ] {
        paths.extend(
            rows.as_deref()
                .unwrap_or_default()
                .iter()
                .filter_map(|r| r.source.as_ref())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
        );
    }
    if let Some(source) = value
        .clothing
        .as_ref()
        .and_then(|v| v.source.as_ref())
        .filter(|s| !s.is_empty())
    {
        paths.push(source.into());
    }
    if let Some(source) = value
        .physics
        .as_ref()
        .and_then(|v| v.source.as_ref())
        .filter(|s| !s.is_empty())
    {
        paths.push(source.into());
    }
    if let Some(e) = &value.equipment {
        paths.extend(
            e.props
                .as_deref()
                .unwrap_or_default()
                .iter()
                .filter_map(|p| p.source.as_ref())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
        );
        paths.extend(
            e.variants
                .as_deref()
                .unwrap_or_default()
                .iter()
                .filter_map(|v| v.project.as_ref())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
        );
    }
    paths.extend(
        value
            .name_pictures
            .as_deref()
            .unwrap_or_default()
            .iter()
            .filter(|r| !r.source.is_empty())
            .map(|r| PathBuf::from(&r.source)),
    );
    paths.extend(
        value
            .ability_objects
            .as_deref()
            .unwrap_or_default()
            .iter()
            .filter(|r| !r.source.is_empty())
            .map(|r| PathBuf::from(&r.source)),
    );
    for path in paths.clone() {
        if let Some(dependency) = motion::source_dependency(&path)? {
            paths.push(dependency);
        }
    }
    Ok(paths)
}
fn targets(receipt: &ComponentReceipt) -> Result<Vec<String>> {
    let targets: Vec<String> = receipt
        .icons
        .entries
        .iter()
        .map(|e| e.target.clone())
        .chain(receipt.item_icons.entries.iter().map(|e| e.target.clone()))
        .chain(
            receipt
                .animations
                .replacements
                .iter()
                .map(|e| e.target.clone()),
        )
        // The hero's menu graph of a row that repeats while the hero is hovered.
        .chain(receipt.animations.graphs.iter().map(|e| e.target.clone()))
        // The hero's own model, carried with its cloth set free on the menu scenes.
        .chain(receipt.animations.models.iter().map(|e| e.target.clone()))
        .chain(receipt.effects.entries.iter().map(|e| e.target.clone()))
        .chain(receipt.audio.entries.iter().map(|e| e.target.clone()))
        .chain(receipt.materials.entries.iter().map(|e| e.target.clone()))
        .chain(receipt.effect_edits.entries.iter().map(|e| e.target.clone()))
        .chain(receipt.ability_objects.entries.iter().map(|e| e.target.clone()))
        .chain(receipt.name_pictures.files.iter().map(|e| e.target.clone()))
        .collect();
    let mut seen = BTreeSet::new();
    for target in &targets {
        safety::relative_asset(target)?;
        if !seen.insert(casefold(target)) {
            return Err(fail(
                "Character component target is duplicated across categories.",
            ));
        }
    }
    Ok(targets)
}
/// Every packaged file: the replaced game files (`targets`) and the new files
/// they name, the recolored textures of hero colors, which the game does not
/// have (so they are not in the dependency closure).
fn packaged(receipt: &ComponentReceipt) -> Result<Vec<String>> {
    let mut files = targets(receipt)?;
    let mut seen: BTreeSet<_> = files.iter().map(|p| casefold(p)).collect();
    for texture in materials::packaged_textures(&receipt.materials) {
        let key = casefold(&safety::relative_asset(&texture)?);
        if !key.starts_with(&format!("{}/", texture_recolor::TEXTURE_FOLDER)) || !key.ends_with(".vtex_c") || !seen.insert(key) {
            return Err(fail("A recolored hero texture is outside its folder or duplicated."));
        }
        files.push(texture);
    }
    // Ability objects: their own materials, textures and mesh outputs, new files of the mod.
    for file in receipt.ability_objects.own_files() {
        let key = casefold(&safety::relative_asset(&file)?);
        if !crate::ability_objects::own_file(&key) || !seen.insert(key) {
            return Err(fail("An ability object's file is outside its folder or duplicated."));
        }
        files.push(file);
    }
    // Renamed items: whole language files of the game's names, loose files the
    // archive does not hold (so never in the closure or the original hashes).
    for file in receipt.item_names.packaged() {
        let key = casefold(&safety::relative_asset(&file)?);
        if !crate::item_names::is_names_file(&key) || !seen.insert(key) {
            return Err(fail("An item names file is outside its folder or duplicated."));
        }
        files.push(file);
    }
    // Hero tags: an older build's heroes text files, or the marker of a build of only tag words.
    for file in receipt.hero_tags.packaged() {
        let key = casefold(&safety::relative_asset(&file)?);
        if !crate::hero_tags::is_packaged_file(&key) || !seen.insert(key) {
            return Err(fail("A hero text file is outside its folder or duplicated."));
        }
        files.push(file);
    }
    Ok(files)
}
fn original_hashes(receipt: &ComponentReceipt) -> Result<Hashes> {
    let mut result = Hashes::new();
    for (target, hash) in receipt
        .icons
        .entries
        .iter()
        .map(|e| (&e.target, &e.original_sha256))
        .chain(receipt.item_icons.entries.iter().map(|e| (&e.target, &e.original_sha256)))
        .chain(
            receipt
                .animations
                .replacements
                .iter()
                .map(|e| (&e.target, &e.original_sha256)),
        )
        .chain(receipt.animations.graphs.iter().map(|e| (&e.target, &e.original_sha256)))
        .chain(receipt.animations.models.iter().map(|e| (&e.target, &e.original_sha256)))
        .chain(
            receipt
                .effects
                .entries
                .iter()
                .map(|e| (&e.target, &e.original_sha256)),
        )
        .chain(
            receipt
                .audio
                .entries
                .iter()
                .map(|e| (&e.target, &e.original_sha256)),
        )
        .chain(
            receipt
                .materials
                .entries
                .iter()
                .map(|e| (&e.target, &e.original_sha256)),
        )
        .chain(receipt.effect_edits.entries.iter().map(|e| (&e.target, &e.original_sha256)))
        .chain(receipt.ability_objects.entries.iter().map(|e| (&e.target, &e.original_sha256)))
        .chain(receipt.name_pictures.files.iter().map(|e| (&e.target, &e.original_sha256)))
    {
        if result.insert(target.clone(), hash.clone()).is_some() {
            return Err(fail("Duplicate character component target."));
        }
    }
    Ok(result)
}

/// Whether `receipt` was built from the effect rows `selected` builds.
fn effect_rows_match(selected: &Selection, receipt: &crate::effect_build::EffectEditReceipt) -> bool {
    // A default row is left out only when the build found no such effect in the game.
    receipt.same_rows(&selected.built_effect_rows(|target| !receipt.absent.iter().any(|a| casefold(a) == casefold(target))))
}
fn verify_audio_choices(project: &Project, receipt: &ComponentReceipt) -> Result<()> {
    // With the items file on, a build that still carries item pictures or names is built again.
    if crate::items_file::on() && (!receipt.item_icons.entries.is_empty() || !receipt.item_names.is_empty()) {
        return Err(fail(crate::items_file::OLD_BUILD));
    }
    let selected = selection(project)?;
    if selected.audio.len() != receipt.audio.entries.len() {
        return Err(fail("Sound replacements changed. Rebuild before installing."));
    }
    for row in &selected.audio {
        let entry = receipt.audio.entries.iter().find(|entry| casefold(&entry.target)==casefold(row.target.as_deref().unwrap_or_default()))
            .ok_or_else(|| fail("Sound destination changed. Rebuild before installing."))?;
        if row.volume_percent.unwrap_or(100) != entry.volume_percent.unwrap_or(100)
            || row.audio_fit.as_deref().unwrap_or("exact") != entry.audio_fit.as_deref().unwrap_or("exact") {
            return Err(fail("Replacement sound volume or timing changed. Rebuild before installing."));
        }
        if row.silenced() != entry.silenced {
            return Err(fail("A sound was silenced or given a file since this build. Rebuild before installing."));
        }
        // Within 1e-9: the receipt's numbers went through JSON once more than the project's.
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-9;
        let same = match (row.sound_edit(), entry.sound_edit) {
            (None, None) => true,
            (Some(a), Some(b)) => near(a.start_seconds, b.start_seconds) && near(a.volume_db, b.volume_db)
                && near(a.fade_in_seconds, b.fade_in_seconds) && near(a.fade_out_seconds, b.fade_out_seconds),
            _ => false,
        };
        if !same {
            return Err(fail("A sound's part, volume or fades changed since this build. Rebuild before installing."));
        }
    }
    if !materials::same_choices(&selected.materials, &receipt.materials) {
        return Err(fail("Hero colors changed. Rebuild before installing."));
    }
    if !effect_rows_match(&selected, &receipt.effect_edits) {
        return Err(fail("Effect edits changed. Rebuild before installing."));
    }
    if !receipt.ability_objects.same_rows(&selected.ability_objects) {
        return Err(fail("Ability objects changed. Rebuild before installing."));
    }
    if !receipt.item_names.same_rows(&selected.item_names) {
        return Err(fail(crate::item_names::ITEM_NAMES_CHANGED));
    }
    if !receipt.hero_tags.same_rows(&selected.hero_tags) {
        return Err(fail(crate::hero_tags::HERO_TAGS_CHANGED));
    }
    if !receipt.hero_tags.same_colors(selected.hero_colors.as_ref()) {
        return Err(fail(crate::hero_tags::HERO_COLORS_CHANGED));
    }
    if !receipt.hero_tags.same_area(selected.name_area.as_ref()) {
        return Err(fail(crate::hero_tags::AREA_CHANGED));
    }
    if !receipt.name_pictures.same_rows(&selected.name_pictures) {
        return Err(fail(crate::name_pictures::NAME_CHANGED));
    }
    if !crate::made_clips::same_rows(&selected.animations, &receipt.animations.replacements, crate::made_clips::project_blink(&crate::face_clips::played_options(project)), crate::made_clips::project_jaw_at_rest(project)) {
        return Err(fail(crate::made_clips::CHANGED_SINCE_BUILD));
    }
    if !crate::hero_clips::same_rows(&selected.animations, &receipt.animations.replacements) {
        return Err(fail(crate::hero_clips::CHANGED_SINCE_BUILD));
    }
    if !crate::face_clips::same_choice(crate::face_clips::chosen(project)?.as_ref(), &receipt.animations.replacements) {
        return Err(fail(crate::face_clips::CHANGED_SINCE_BUILD));
    }
    Ok(())
}
fn closure(archive: &Vpk, targets: &[String], cancel: &CancellationToken) -> Result<Hashes> {
    // A target (named by a row or a receipt) must exist. A file that only another GAME file
    // names and the game itself does not ship is the game's own loose end, not the mod's:
    // some hero models name clips the archive lacks, and an effect that draws such a model
    // must still build. There is nothing to hash for it, at build and at install alike.
    let mut pending: Vec<(String, bool)> = targets.iter().map(|target| (target.clone(), true)).collect();
    let mut hashes = Hashes::new();
    // Game files also reference the engine's own assets (game/core), which no mod replaces.
    let engine = crate::engine_archive(&archive.path);
    while let Some((path, target)) = pending.pop() {
        cancel.check()?;
        let wanted = compiled(&path)?;
        let Some(entry) = archive.entries.get(&casefold(&wanted)) else {
            if !target || engine.as_ref().is_some_and(|e| e.entries.contains_key(&casefold(&wanted))) {
                continue;
            }
            return Err(fail(format!(
                "Character component dependency is missing from this game VPK: {wanted}"
            )));
        };
        if hashes.contains_key(&entry.path) {
            continue;
        }
        if hashes.len() >= 20000 {
            return Err(fail(
                "Character component dependency graph exceeds 20,000 resources.",
            ));
        }
        let raw = read(archive, &entry.path)?;
        hashes.insert(entry.path.clone(), sha(&raw));
        pending.extend(resource_references(&raw).map_err(fail)?.into_iter().map(|named| (named, false)));
    }
    Ok(hashes)
}
pub(crate) fn inventory(root: &Path, cancel: &CancellationToken) -> Result<Hashes> {
    fn walk(root: &Path, path: &Path, cancel: &CancellationToken, out: &mut Hashes) -> Result<()> {
        deadlock_vpk::check_unlinked_path(path, false).map_err(fail)?;
        for entry in fs::read_dir(path).map_err(fail)? {
            cancel.check()?;
            let entry = entry.map_err(fail)?;
            let path = entry.path();
            deadlock_vpk::check_unlinked_path(&path, false).map_err(fail)?;
            if path.is_dir() {
                walk(root, &path, cancel, out)?;
            } else if path.is_file() {
                if path
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().ends_with("_c"))
                {
                    let relative = path
                        .strip_prefix(root)
                        .map_err(fail)?
                        .to_string_lossy()
                        .replace('\\', "/");
                    out.insert(relative, safety::digest_with_cancel(&path, cancel)?);
                }
            } else {
                return Err(fail("Special file in component output tree."));
            }
        }
        Ok(())
    }
    let mut out = Hashes::new();
    if root.exists() {
        walk(root, root, cancel, &mut out)?;
    }
    Ok(out)
}
fn verify_outputs(
    archive: &Vpk,
    receipt: &mut ComponentReceipt,
    game: &Path,
    cancel: &CancellationToken,
    expected: Option<&Hashes>,
) -> Result<Hashes> {
    let targets = packaged(receipt)?;
    let target_keys: BTreeSet<_> = targets.iter().map(|p| casefold(p)).collect();
    if let Some(expected) = expected {
        if expected.keys().cloned().collect::<BTreeSet<_>>() != targets.iter().cloned().collect() {
            return Err(fail(
                "Component receipt file allowlist differs from its selected entries.",
            ));
        }
    }
    let engine = crate::engine_archive(&archive.path);
    // The hero's menu graph keeps the game's own list of files, block for block
    // (`motion::verify_graphs` compares the whole file below), and a game graph
    // may name a clip the game does not ship: the game's loose end, not the mod's.
    let graph_keys: BTreeSet<String> = receipt.animations.graphs.iter().map(|e| casefold(&e.target)).collect();
    for target in &targets {
        cancel.check()?;
        let raw = read_file(&safety::inside(game, target)?)?;
        if expected.is_some_and(|m| m.get(target) != Some(&sha(&raw))) {
            return Err(fail(format!(
                "Character component changed after compilation: {target}"
            )));
        }
        // A names or heroes text file is text, not a compiled resource: it names nothing.
        if crate::item_names::is_names_file(target) || crate::hero_tags::is_packaged_file(target) {
            continue;
        }
        if graph_keys.contains(&casefold(target)) {
            continue;
        }
        for dependency in resource_references(&raw).map_err(fail)? {
            let path = casefold(&compiled(&dependency)?);
            if !crate::provided(archive, engine.as_ref(), &path) && !target_keys.contains(&path) {
                return Err(fail(format!(
                    "Character component references an unprovided game asset: {dependency}"
                )));
            }
        }
    }
    icons::verify_compiled(&mut receipt.icons, game, cancel)?;
    icons::verify_compiled(&mut receipt.item_icons, game, cancel)?;
    motion::verify_compiled(archive, &receipt.animations, game, cancel)?;
    motion::verify_graphs(archive, &receipt.hero_path, &receipt.animations, game, cancel)?;
    motion::verify_models(archive, &receipt.hero_path, &receipt.animations, !receipt.model_enabled, game, cancel)?;
    resources::verify_compiled(archive, &receipt.effects, game, cancel)?;
    resources::verify_compiled(archive, &receipt.audio, game, cancel)?;
    materials::verify_compiled(archive, &receipt.materials, game, cancel)?;
    crate::effect_build::verify_compiled(archive, &receipt.effect_edits, game, cancel)?;
    crate::ability_objects::verify_compiled(archive, &receipt.ability_objects, game, cancel)?;
    targets
        .into_iter()
        .map(|p| {
            Ok((
                p.clone(),
                safety::digest_with_cancel(&safety::inside(game, &p)?, cancel)?,
            ))
        })
        .collect()
}
pub fn verify_snapshot(
    archive: &Vpk,
    receipt: &ComponentReceipt,
    directory: &Path,
    cancel: &CancellationToken,
) -> Result<()> {
    if !archive
        .entries
        .contains_key(&casefold(&compiled(&receipt.hero_path)?))
    {
        return Err(fail(
            "The selected hero is missing from this game installation.",
        ));
    }
    let current = closure(archive, &targets(receipt)?, cancel)?;
    if current != receipt.original_resources {
        return Err(fail(
            "Original character component dependencies changed or the receipt closure is incomplete. Rebuild against this installation.",
        ));
    }
    for (path, hash) in original_hashes(receipt)? {
        if current.get(&path) != Some(&hash) {
            return Err(fail(format!(
                "Character component original fingerprints disagree: {path}"
            )));
        }
    }
    // Re-run hero target ownership from actual current resources, never only saved receipt flags.
    let icon_allowed: std::collections::BTreeMap<_,_> = icons::discover(archive, &receipt.hero_path, cancel)?
        .into_iter()
        .map(|row| (casefold(&row.target),row.shared))
        .collect();
    if receipt
        .icons
        .entries
        .iter()
        .any(|e| !icon_allowed.contains_key(&casefold(&e.target)))
    {
        return Err(fail("An icon no longer belongs to the selected hero."));
    }
    for item in &receipt.icons.entries {
        if icon_allowed[&casefold(&item.target)] && !item.allow_shared {
            return Err(fail("A shared icon replacement no longer has explicit shared-resource confirmation."));
        }
        let original = read(archive, &item.target)?;
        if icons::texture_metadata(&original)? != item.original_metadata {
            return Err(fail(
                "Saved icon metadata differs from the actual original game resource.",
            ));
        }
    }
    // Item icons: still the game's item pictures (read only when there are some).
    crate::item_icons::verify_entries(archive, &receipt.item_icons, cancel)?;
    if !receipt.animations.replacements.is_empty() {
        let allowed: BTreeSet<_> = motion::discover(archive, &receipt.hero_path, cancel, |_| {})?
            .into_iter()
            .map(|row| casefold(&row.target))
            .collect();
        if receipt
            .animations
            .replacements
            .iter()
            .any(|e| !allowed.contains(&casefold(&e.target)))
        {
            return Err(fail("An animation no longer belongs to the selected hero."));
        }
        // Clips taken from another hero: that hero's clip and both skeletons
        // are the ones the build read (read only when there are some).
        crate::hero_clips::verify_entries(archive, &receipt.animations.replacements, cancel)?;
    }
    // Effect edits: the same trees and bytes when edited again from the current game.
    let user_effects: BTreeSet<String> = receipt.effects.entries.iter().map(|e| casefold(&e.target)).collect();
    if !receipt.effect_edits.trees.is_empty() && receipt.effect_edits.hero_path != receipt.hero_path {
        return Err(fail("Component hero identities disagree."));
    }
    crate::effect_build::verify_entries(archive, &receipt.effect_edits, &user_effects, cancel)?;
    // Ability objects: still offered for the hero (the catalog is read only when there are some).
    if !receipt.ability_objects.is_empty() && receipt.ability_objects.hero_path != receipt.hero_path {
        return Err(fail("Component hero identities disagree."));
    }
    crate::ability_objects::verify_entries(archive, &receipt.ability_objects, cancel)?;
    // Renamed items: the game's names files are the ones the build read (read only when there are some).
    crate::item_names::verify_entries(&archive.path, &receipt.item_names, directory)?;
    // Hero tags: the game's heroes text files and the hero's keys are the ones the build read (read only when there are some).
    crate::hero_tags::verify_entries(archive, &receipt.hero_path, &receipt.hero_tags, directory)?;
    // The name picture: still the hero's, from the game's current files, only its SVG text replaced (read only when there is one).
    crate::name_pictures::verify_entries(archive, &receipt.hero_path, &receipt.name_pictures, directory, cancel)?;
    if receipt.effects.hero_path != receipt.hero_path
        || receipt.audio.hero_path != receipt.hero_path
        || (!receipt.materials.entries.is_empty() && receipt.materials.hero_path != receipt.hero_path)
    {
        return Err(fail("Component hero identities disagree."));
    }
    let mut fresh = receipt.clone();
    verify_outputs(archive, &mut fresh, directory, cancel, Some(&receipt.files))?;
    Ok(())
}
pub(crate) struct OwnedMounts<'a> {
    paths: Vec<PathBuf>,
    executor: Option<&'a dyn ToolExecutor>,
}
impl Drop for OwnedMounts<'_> {
    fn drop(&mut self) {
        // Do not delete a compiler tree until ownership establishes quiescence.
        let _barrier = if let Some(executor) = self.executor {
            match executor.quiescent() {
                Ok(guard) => Some(guard),
                Err(_) => return,
            }
        } else {
            None
        };
        for path in self.paths.iter().rev() {
            let _ = fs::remove_dir_all(path);
        }
    }
}
impl<'a> ComponentService<'a> {
    pub fn discover(&self, project: &Project) -> Result<ComponentCatalog> {
        self.discover_selected(project, true)
    }
    pub fn discover_extras(&self, project: &Project) -> Result<ComponentCatalog> {
        self.discover_selected(project, false)
    }
    fn discover_selected(&self, project: &Project, include_motion: bool) -> Result<ComponentCatalog> {
        self.clock
            .measure("Discover character components", None, |span| {
                let archive = self.archive(project)?;
                let since = crate::unread::Since::now(Some(&archive));
                let files = crate::unread::Files::new(self.log);
                let (mut unread, mut half) = (0, vec![]);
                // The parts of the catalog with files that could not be read.
                let mut part = |name: &'static str| {
                    let now = since.count(Some(&archive));
                    if now > unread {
                        half.push(name);
                    }
                    unread = now;
                };
                let (icons,icon_warnings) =
                    self.clock
                        .measure("Discover character images", Some(span.id()), |_| {
                            icons::discover_with_warnings(&archive, &project.original_model, self.cancel)
                        })?;
                let shown = |reason: &mut String| *reason = files.shown(std::mem::take(reason));
                let mut icons = icons;
                icons.iter_mut().for_each(|row| shown(&mut row.reason));
                let mut catalog = ComponentCatalog {
                    hero_path: project.original_model.clone(),
                    icons,
                    animations: vec![],
                    effects: vec![],
                    audio: vec![],
                    materials: vec![],
                    variants: vec![],
                    animation_unavailable: None,
                    warnings: icon_warnings.into_iter().map(|note| files.shown(note)).collect(),
                    includes_animations: include_motion,
                    unread: 0,
                };
                part("images");
                if include_motion {
                match self.clock.measure(
                    "Discover character animations",
                    Some(span.id()),
                    |_| {
                        let result = motion::catalog(
                            &archive,
                            &project.original_model,
                            self.cancel,
                            self.log,
                        );
                        self.cancel.check()?;
                        Ok(result)
                    },
                )? {
                    Ok(rows) => {
                        catalog.animations = AnimationDiscovery::listed(&archive, &project.original_model, rows, self.cancel)
                    }
                    Err(error) => {
                        self.cancel.check()?;
                        let note = files.shown(crate::unread::note_of("{}", &error));
                        catalog.animation_unavailable = Some(note.clone());
                        catalog.warnings.push(note);
                    }
                }
                }
                part("animations");
                for kind in [ResourceKind::Effects, ResourceKind::Audio] {
                    match self.clock.measure(
                        format!("Discover character {}", kind.name()),
                        Some(span.id()),
                        |_| {
                            let result = resources::discover(
                                &archive,
                                &project.original_model,
                                kind,
                                self.cancel,
                            );
                            self.cancel.check()?;
                            Ok(result)
                        },
                    )? {
                        Ok(mut rows) => {
                            rows.iter_mut().for_each(|row| shown(&mut row.reason));
                            if kind == ResourceKind::Effects {
                                catalog.effects = rows;
                            } else {
                                catalog.audio = rows;
                            }
                        }
                        Err(error) => {
                            self.cancel.check()?;
                            catalog
                                .warnings
                                .push(files.shown(crate::unread::note_of(&format!("{} discovery: {{}}", kind.name()), &error)));
                        }
                    }
                    part(if kind == ResourceKind::Effects { "effects" } else { "sounds" });
                }
                match self.clock.measure("Discover hero materials", Some(span.id()), |_| {
                    let result = materials::discover(&archive, &project.original_model, self.cancel);
                    self.cancel.check()?;
                    Ok(result)
                })? {
                    Ok(rows) => catalog.materials = rows,
                    Err(error) => {
                        self.cancel.check()?;
                        catalog.warnings.push(files.shown(crate::unread::note_of("hero colors discovery: {}", &error)));
                    }
                }
                part("colors");
                catalog.unread = unread;
                if !half.is_empty() {
                    catalog.warnings.push(crate::unread::warning(&half));
                }
                catalog.variants =
                    self.clock
                        .measure("Discover alternate forms", Some(span.id()), |_| {
                            crate::variants::discover_variants(&archive, &project.original_model)
                        })?;
                Ok(catalog)
            })
    }
    fn archive(&self, project: &Project) -> Result<Vpk> {
        project.validate(true).map_err(fail)?;
        let path = Path::new(&self.settings.pak);
        if self.settings.pak.is_empty() || !path.is_file() {
            return Err(fail(
                "Choose the current Deadlock pak01_dir.vpk in Settings to find and verify character extras.",
            ));
        }
        let archive = crate::unread::open_game(path)?;
        if !archive
            .entries
            .contains_key(&casefold(&compiled(&project.original_model)?))
        {
            return Err(fail("The selected hero is missing from this game VPK."));
        }
        Ok(archive)
    }
    fn root(&self, project: &Project) -> Result<PathBuf> {
        project.validate(true).map_err(fail)?;
        if self.settings.workspace.is_empty() {
            return Err(fail("Select a workspace for character components."));
        }
        deadlock_vpk::check_unlinked_path(Path::new(&self.settings.workspace), true)
            .map_err(fail)?;
        let root = safety::inside(Path::new(&self.settings.workspace), &project.id)?;
        for installation in [
            &self.settings.deadlock,
            &self.settings.csdk,
            &self.settings.cswin,
        ] {
            if !installation.is_empty()
                && root.starts_with(safety::resolve_path(Path::new(installation))?)
            {
                return Err(fail(
                    "Workspace must be outside the Deadlock, CSDK and selected model-tool installations.",
                ));
            }
        }
        fs::create_dir_all(&root).map_err(fail)?;
        Ok(root)
    }
    fn folders(&self, project: &Project, label: &str) -> Result<(PathBuf, PathBuf)> {
        let root = self
            .root(project)?
            .join(format!("{label}-{}", uuid::Uuid::new_v4().simple()));
        deadlock_vpk::check_unlinked_path(&root, true).map_err(fail)?;
        let content = root.join("content");
        let game = root.join("game");
        for path in [&content, &game] {
            fs::create_dir_all(path).map_err(fail)?;
        }
        Ok((content, game))
    }
    fn stage(
        &self,
        project: &Project,
        archive: &Vpk,
        selected: &Selection,
        content: &Path,
        game: &Path,
        parent: Option<&str>,
        meshes: Option<&dyn HeroMeshes>,
        face: bool,
    ) -> Result<ComponentReceipt> {
        self.clock
            .measure("Stage selected character assets", parent, |span| {
                let icons =
                    self.clock
                        .measure("Stage character images", Some(span.id()), |_| {
                            icons::stage(
                                archive,
                                &selected.icons,
                                content,
                                &project.original_model,
                                self.cancel,
                            )
                        })?;
                // The item list is read only for projects with item icon rows.
                let item_icons = if selected.item_icons.is_empty() {
                    crate::item_icons::empty_receipt()
                } else {
                    self.clock.measure("Stage item icons", Some(span.id()), |_| {
                        crate::item_icons::stage(archive, &selected.item_icons, content, self.cancel)
                    })?
                };
                // Clips made from an animation find their packets under the
                // project's workspace (only looked up when there are some).
                let made = if selected.animations.iter().any(|r| r.made.is_some()) {
                    Some(crate::made_clips::MadeInputs::for_project(self.root(project)?, project))
                } else {
                    None
                };
                let mut animations =
                    self.clock
                        .measure("Stage character animations", Some(span.id()), |_| {
                            motion::stage_with(
                                archive,
                                &project.original_model,
                                &selected.animations,
                                content,
                                game,
                                self.cancel,
                                false,
                                made.as_ref(),
                            )
                        })?;
                // Face in the game (Beta): the face movement in the hero's own clips
                // (only when chosen; a clip another row replaces is left to that row).
                if let Some(moves) = if face { crate::face_clips::chosen(project)? } else { None } {
                    let skip: BTreeSet<String> = animations.replacements.iter().map(|e| casefold(&e.target)).collect();
                    let face = self.clock.measure("Add face movement to the hero's animations", Some(span.id()), |_| {
                        crate::face_clips::stage(archive, &project.original_model, &moves, &skip, game, self.cancel, false)
                    })?;
                    animations.files.extend(face.iter().map(|e| e.target.clone()));
                    animations.replacements.extend(face);
                }
                // A project that keeps the hero's own model: that model with its cloth
                // set free on the menu scenes, for a menu animation replaced by one that
                // moves the body (unless the project switched it off).
                if crate::menu_cloth::carry_wanted(&project.customization) && !animations.replacements.is_empty() {
                    self.clock.measure("Keep the hero's cloth moving on the menu screens", Some(span.id()), |_| {
                        motion::stage_model(archive, &project.original_model, &mut animations, true, game, self.cancel, false)
                    })?;
                }
                let effects =
                    self.clock
                        .measure("Stage character effects", Some(span.id()), |_| {
                            resources::stage(
                                archive,
                                &project.original_model,
                                &selected.effects,
                                game,
                                ResourceKind::Effects,
                                self.cancel,
                            )
                        })?;
                let audio = self
                    .clock
                    .measure("Stage character audio", Some(span.id()), |_| {
                        resources::stage(
                            archive,
                            &project.original_model,
                            &selected.audio,
                            game,
                            ResourceKind::Audio,
                            self.cancel,
                        )
                    })?;
                let materials = if selected.materials.is_empty() {
                    materials::MaterialReceipt {
                        schema: 1,
                        policy: materials::RECOLOR_POLICY.into(),
                        hero_path: project.original_model.clone(),
                        entries: vec![],
                    }
                } else {
                    self.clock.measure("Recolor hero materials", Some(span.id()), |_| {
                        let bound = meshes.map(|meshes| BoundMeshes { meshes, project });
                        materials::stage_with(
                            archive,
                            &project.original_model,
                            &selected.materials,
                            game,
                            bound.as_ref().map(|b| b as &dyn deadlock_project::color_parts::PartMeshes),
                            self.cancel,
                        )
                    })?
                };
                // The effect trees are read only for projects with effect edits.
                let effect_rows = selected.built_effect_rows(|target| archive.entries.contains_key(&casefold(target)));
                let mut effect_edits = if effect_rows.is_empty() {
                    crate::effect_build::EffectEditReceipt::empty(&project.original_model)
                } else {
                    self.clock.measure("Edit effects", Some(span.id()), |_| {
                        let defaults = selected.door_rows.iter().map(|r| casefold(&r.target)).collect();
                        crate::effect_build::stage_with_defaults(archive, &project.original_model, &effect_rows, &defaults, &selected.effect_files(), game, self.cancel)
                    })?
                };
                // Default rows whose effect the game does not have (or not as one of the hero's), so the checks before installing know.
                effect_edits.absent.extend(selected.door_rows.iter().filter(|r| !archive.entries.contains_key(&casefold(&r.target))).map(|r| r.target.clone()));
                Ok(ComponentReceipt {
                    schema: 1,
                    hero_path: project.original_model.clone(),
                    model_enabled: project.customization.model_enabled(),
                    icons,
                    item_icons,
                    animations,
                    effects,
                    audio,
                    materials,
                    effect_edits,
                    ability_objects: crate::ability_objects::ObjectReceipt::empty(&project.original_model),
                    item_names: Default::default(),
                    hero_tags: Default::default(),
                    name_pictures: Default::default(),
                    items_file: selected.items_out.clone(),
                    files: Hashes::new(),
                    original_resources: Hashes::new(),
                    prepared_content: content.into(),
                    clothing: selected.clothing.clone(),
                    native_validated: false,
                    in_game_validated: false,
                })
            })
    }
    pub fn inspect(&self, project: &Project) -> Result<ComponentInspection> {
        self.inspect_with(project, None)
    }
    /// `inspect`, with the reader of the hero's meshes that color ranges for one part need.
    pub fn inspect_with(&self, project: &Project, meshes: Option<&dyn HeroMeshes>) -> Result<ComponentInspection> {
        self.clock.measure("Analyze character components",None,|span|{let selected=selection(project)?;let mut result=ComponentInspection{model_enabled:project.customization.model_enabled(),icons:vec![],item_icons:vec![],animations:vec![],effects:vec![],audio:vec![],materials:vec![],effect_edits:vec![],ability_objects:vec![],item_names:Default::default(),hero_tags:Default::default(),name_pictures:Default::default(),clothing:selected.clothing.clone(),native_compile_required:false,warnings:vec![],native_validated:false,in_game_validated:false};if selected.any(){let archive=self.archive(project)?;crate::unread::whole(&archive,||{let(content,game)=self.folders(project,"customization-analysis")?;let receipt=self.stage(project,&archive,&selected,&content,&game,Some(span.id()),meshes,true)?;
 /* Ability objects: offered for the hero and prepared (no Blender, no compiler). */ if !selected.ability_objects.is_empty(){self.clock.measure("Check ability objects",Some(span.id()),|_|crate::ability_objects::check_rows(&archive,&project.original_model,&selected.ability_objects,&self.root(project)?,self.cancel))?;result.ability_objects=selected.ability_objects.iter().map(|r|r.target.clone()).collect();}
 /* Renamed items: read from the game's names files beside the archive, unknown items listed (a build refuses them). */ if !selected.item_names.is_empty(){result.item_names=self.clock.measure("Check item names",Some(span.id()),|_|crate::item_names::inspect(&archive.path,&selected.item_names))?;result.warnings.extend(result.item_names.notes());}
 /* Hero tags: keys from the game's definitions, read from the heroes text files beside the archive (a build refuses what cannot be written). */ if !selected.hero_tags.is_empty(){result.hero_tags=self.clock.measure("Check hero tags",Some(span.id()),|_|crate::hero_tags::inspect(&archive,&project.original_model,&selected.hero_tags))?;result.warnings.extend(result.hero_tags.notes());} /* Tag and icon colours (only with the switch on). */ if let Some(colors)=selected.hero_colors.as_ref().filter(|_|crate::hero_styles::switches().colors){crate::hero_tags::inspect_colors(&archive,&project.original_model,colors,&mut result.hero_tags);if let Some(reason)=result.hero_tags.unknown.clone().filter(|r|!result.warnings.contains(r)){result.warnings.push(reason);}} /* The name area (only with its switch on). */ if let Some(area)=selected.name_area.as_ref().filter(|_|crate::name_area::switches().area){crate::hero_tags::inspect_area(&archive,&project.original_model,area,&mut result.hero_tags);if let Some(reason)=result.hero_tags.unknown.clone().filter(|r|!result.warnings.contains(r)){result.warnings.push(reason);}}
 /* The name picture: written from the user's SVG into the analysis folder, so a build's refusal shows here first. */ if !selected.name_pictures.is_empty(){result.name_pictures=self.clock.measure("Check the name picture",Some(span.id()),|_|crate::name_pictures::stage_for(&archive,&project.original_model,&selected.name_pictures,selected.name_area.as_ref().filter(|_|crate::name_area::switches().area),&game,self.cancel))?;}
result.native_compile_required=!selected.ability_objects.is_empty()||!receipt.animations.compile_sources.is_empty()||receipt.icons.entries.iter().chain(&receipt.item_icons.entries).any(|e|e.method=="native_vtex");result.icons=receipt.icons.entries;result.item_icons=receipt.item_icons.entries;result.animations=receipt.animations.replacements;result.effects=receipt.effects.entries;result.audio=receipt.audio.entries;result.materials=receipt.materials.entries;result.warnings.extend(receipt.effect_edits.notes());result.warnings.extend(receipt.animations.unturned);result.effect_edits=receipt.effect_edits.trees;if result.materials.iter().any(|m|!m.used_by.is_empty()){result.warnings.push("A recolored hero material is also used by other game models; they change color too.".into());}if !result.animations.is_empty(){result.warnings.push("Animation replacement changes bone poses only. Original timing, events, root motion and skeleton remain required; test movement in game.".into());}if result.native_compile_required{result.warnings.push("Selected image or animation sources need the configured native compiler. Output contracts are checked before packaging.".into());}Ok(())})?;}
 safety::write_json(&self.root(project)?.join("customization-analysis.json"),&result)?;Ok(result)})
    }
    /// The project check of a project with a replacement model: its build makes the extras after
    /// the model is compiled, so an extra it refuses is refused here first, with the same reason.
    /// These are the build's own steps up to the native compilers (`stage`, `stage_texts` and the
    /// objects' `check_rows`), written into a folder of the workspace that is removed again.
    /// Returns the build's notes about animations it does not turn (`AnimationReceipt::unturned`).
    /// `parent` is the step the check is timed in.
    /// The rows the app adds by itself and the face movement are left to the build: neither is an
    /// extra of the user's. Without such an extra no file of the game is read.
    pub fn check_extras(&self, project: &Project, parent: Option<&str>) -> Result<Vec<String>> {
        if !project.customization.active() {
            return Ok(vec![]);
        }
        let selected = Selection { door_rows: vec![], items_out: Default::default(), ..selection(project)? };
        if !selected.any() {
            return Ok(vec![]);
        }
        self.clock.measure("Analyze character components", parent, |span| {
            self.cancel.check()?;
            let archive = self.archive(project)?;
            crate::unread::whole(&archive, || {
                let (content, game) = self.folders(project, "customization-build")?;
                let _removed = OwnedMounts { paths: content.parent().map(Path::to_path_buf).into_iter().collect(), executor: None };
                let mut receipt = self.stage(project, &archive, &selected, &content, &game, Some(span.id()), None, false)?;
                if !selected.ability_objects.is_empty() {
                    self.clock.measure("Check ability objects", Some(span.id()), |_| {
                        crate::ability_objects::check_rows(&archive, &project.original_model, &selected.ability_objects, &self.root(project)?, self.cancel)
                    })?;
                }
                self.stage_texts(project, &archive, &selected, &game, span.id(), &mut receipt)?;
                self.cancel.check()?;
                Ok(receipt.animations.unturned)
            })
        })
    }
    /// The extras a build writes after the ability objects: item names, hero tags with their
    /// colours and name area, and the name picture. Each refuses what it cannot write.
    fn stage_texts(&self, project: &Project, archive: &Vpk, selected: &Selection, game: &Path, parent: &str, receipt: &mut ComponentReceipt) -> Result<()> {
        // Renamed items: whole language files written from the game's (only with rows).
        if !selected.item_names.is_empty() {
            receipt.item_names = self.clock.measure("Write item names", Some(parent), |_| {
                crate::item_names::stage(&archive.path, &selected.item_names, game)
            })?;
        }
        // Hero tags: the rows checked against the game's text; the app writes the text at install (only with rows).
        if !selected.hero_tags.is_empty() {
            receipt.hero_tags = self.clock.measure("Check hero tags", Some(parent), |_| {
                crate::hero_tags::stage(archive, &project.original_model, &selected.hero_tags)
            })?;
        }
        // Tag and icon colours: the hero's classes read and the game's stylesheets checked; the app writes them at install.
        if let Some(colors) = &selected.hero_colors {
            if !crate::hero_styles::switches().colors {
                return Err(fail(crate::hero_styles::SWITCHED_OFF));
            }
            self.clock.measure("Check hero colors", Some(parent), |_| crate::hero_tags::stage_colors(archive, &project.original_model, colors, &mut receipt.hero_tags))?;
        }
        // The name area: the hero's classes read and the game's stylesheets checked; the app writes it at install.
        if let Some(area) = &selected.name_area {
            if !crate::name_area::switches().area {
                return Err(fail(crate::name_area::SWITCHED_OFF));
            }
            self.clock.measure("Check the name area", Some(parent), |_| crate::hero_tags::stage_area(archive, &project.original_model, area, &mut receipt.hero_tags))?;
        }
        // The name picture: the game's two name pictures with the user's SVG (only with a row).
        if !selected.name_pictures.is_empty() {
            receipt.name_pictures = self.clock.measure("Write the name picture", Some(parent), |_| {
                crate::name_pictures::stage_for(archive, &project.original_model, &selected.name_pictures, selected.name_area.as_ref().filter(|_| crate::name_area::switches().area), game, self.cancel)
            })?;
        }
        Ok(())
    }
    pub(crate) fn mount(
        &self,
        root: &Path,
        target: &str,
        label: &str,
    ) -> Result<(OwnedMounts<'_>, PathBuf, PathBuf)> {
        let addon = format!("dmb_{}_{}", uuid::Uuid::new_v4().simple(), label);
        let content = safety::inside(root, &format!("content/{target}_addons/{addon}"))?;
        let game = safety::inside(root, &format!("game/{target}_addons/{addon}"))?;
        let mut owner = OwnedMounts {
            paths: vec![],
            executor: Some(self.runner),
        };
        for path in [&content, &game] {
            deadlock_vpk::check_unlinked_path(path, true).map_err(fail)?;
            safety::require_native_path(path)?;
            fs::create_dir_all(path.parent().unwrap()).map_err(fail)?;
            fs::create_dir(path).map_err(fail)?;
            owner.paths.push(path.clone());
        }
        Ok((owner, content, game))
    }
    fn native_icons(
        &self,
        receipt: &mut icons::IconReceipt,
        step: &str,
        content: &Path,
        game: &Path,
        parent: Option<&str>,
    ) -> Result<()> {
        self.clock
            .measure(step, parent, |span| {
                let native = receipt
                    .entries
                    .iter()
                    .any(|e| e.method == "native_vtex");
                if !native {
                    icons::compile_entries(
                        receipt,
                        content,
                        game,
                        &mut |_, _| Err(fail("Unexpected native image job")),
                        self.cancel,
                    )?;
                    return Ok(());
                }
                let root = safety::resolve_path(Path::new(&self.settings.csdk))?;
                let target_game = deadlock_tools::toolchain::sdk_game(self.settings)?;
                if self.settings.csdk.is_empty() || !root.is_dir() {
                    return Err(fail(
                        "Choose the Community SDK folder (Reduced CSDK 13) in Settings to compile these image formats.",
                    ));
                }
                if !self.settings.deadlock.is_empty()
                    && root.starts_with(safety::resolve_path(Path::new(&self.settings.deadlock))?)
                {
                    return Err(fail(
                        "CSDK must be separate from the original Deadlock installation.",
                    ));
                }
                let (_owner, mounted_content, mounted_game) =
                    self.mount(&root, "citadel", "custom")?;
                for item in &receipt.entries {
                    let mut names = vec![item.prepared_image.as_str(), item.source_vtex.as_str()];
                    if let Some(resource) = &item.prepared_resource {
                        names.push(resource);
                    }
                    for name in names.into_iter().filter(|s| !s.is_empty()) {
                        let output = safety::inside(&mounted_content, name)?;
                        safety::require_native_path(&output)?;
                        safety::atomic_copy(&safety::inside(content, name)?, &output, self.cancel)?;
                    }
                }
                icons::compile_entries(
                    receipt,
                    &mounted_content,
                    &mounted_game,
                    &mut |source, output| {
                        compiler::compile_resource(
                            self.runner,
                            Path::new(&self.settings.resourcecompiler),
                            source,
                            output,
                            Some(&target_game),
                            self.clock,
                            Some(span.id()),
                            self.cancel,
                        )?;
                        Ok(())
                    },
                    self.cancel,
                )?;
                let targets: BTreeSet<_> = receipt
                    .entries
                    .iter()
                    .map(|e| e.target.clone())
                    .collect();
                if inventory(&mounted_game, self.cancel)?
                    .keys()
                    .any(|p| !targets.contains(p))
                {
                    return Err(fail("Image compiler produced unreviewed extra resources."));
                }
                let _barrier = self.runner.quiescent()?;
                for target in targets {
                    safety::atomic_copy(
                        &safety::inside(&mounted_game, &target)?,
                        &safety::inside(game, &target)?,
                        self.cancel,
                    )?;
                }
                Ok(())
            })
    }
    fn native_animations(
        &self,
        receipt: &ComponentReceipt,
        archive: &Vpk,
        content: &Path,
        game: &Path,
        parent: Option<&str>,
    ) -> Result<()> {
        if receipt.animations.compile_sources.is_empty() {
            self.clock.skip_step(
                "Compile character animations",
                parent,
                "No animation source requires compilation",
            )?;
            return Ok(());
        }
        self.clock.measure("Compile character animations",parent,|span|{let tool=toolchain::select(self.settings,true)?;let target=tool.game.file_name().and_then(|v|v.to_str()).ok_or_else(||fail("Invalid model game name"))?;let(_owner,mounted_content,mounted_game)=self.mount(&tool.root,target,"custommotion")?;
 fn copy_sources(source:&Path,root:&Path,destination:&Path,cancel:&CancellationToken)->Result<()>{for entry in fs::read_dir(source).map_err(fail)?{cancel.check()?;let path=entry.map_err(fail)?.path();deadlock_vpk::check_unlinked_path(&path,false).map_err(fail)?;if path.is_dir(){copy_sources(&path,root,destination,cancel)?;}else if path.extension().and_then(|x|x.to_str()).is_some_and(|x|["vnmclip","dmx"].contains(&x.to_ascii_lowercase().as_str())){let relative=path.strip_prefix(root).map_err(fail)?.to_string_lossy().replace('\\',"/");let output=safety::inside(destination,&relative)?;safety::require_native_path(&output)?;safety::atomic_copy(&path,&output,cancel)?;}}Ok(())}copy_sources(content,content,&mounted_content,self.cancel)?;
 let targets:BTreeSet<_>=receipt.animations.compile_sources.iter().map(|s|format!("{s}_c")).collect();let dependencies:Hashes=receipt.original_resources.iter().filter(|(p,_)|!targets.contains(*p)).map(|(p,h)|(p.clone(),h.clone())).collect();for(path,expected)in &dependencies{self.cancel.check()?;let raw=read(archive,path)?;if sha(&raw)!=*expected{return Err(fail("Original animation dependencies changed during compilation."));}let output=safety::inside(&mounted_game,path)?;safety::require_native_path(&output)?;safety::atomic_write(&output,raw)?;}
 for source in &receipt.animations.compile_sources{compiler::compile_resource(self.runner,&tool.compiler,&safety::inside(&mounted_content,source)?,&safety::inside(&mounted_game,&format!("{source}_c"))?,Some(&tool.game),self.clock,Some(span.id()),self.cancel)?;}
 let _barrier=self.runner.quiescent()?;let after=inventory(&mounted_game,self.cancel)?;if after.iter().any(|(p,h)|!targets.contains(p)&&dependencies.get(p)!=Some(h))||dependencies.iter().any(|(p,h)|after.get(p)!=Some(h)){return Err(fail("Animation compiler changed unreviewed resources or dependencies; no replacements were packaged."));}for target in targets{safety::atomic_copy(&safety::inside(&mounted_game,&target)?,&safety::inside(game,&target)?,self.cancel)?;}Ok(())})
    }
    pub fn compile(
        &self,
        project: &Project,
        destination: &Path,
    ) -> Result<Option<ComponentReceipt>> {
        self.compile_with(project, destination, None)
    }
    /// `compile`, with the builder of ability objects (the pipeline's); without
    /// one, a project with ability object rows is refused (`NO_BUILDER`).
    pub fn compile_with(
        &self,
        project: &Project,
        destination: &Path,
        objects: Option<&dyn crate::ability_objects::Builder>,
    ) -> Result<Option<ComponentReceipt>> {
        self.compile_full(project, destination, objects, None)
    }
    /// `compile_with`, with the reader of the hero's meshes that color ranges
    /// for one part need (the pipeline's; without one such a range is refused).
    pub fn compile_full(
        &self,
        project: &Project,
        destination: &Path,
        objects: Option<&dyn crate::ability_objects::Builder>,
        meshes: Option<&dyn HeroMeshes>,
    ) -> Result<Option<ComponentReceipt>> {
        let selected = selection(project)?;
        // Face in the game (Beta) adds clips of its own, with or without other rows.
        let face = crate::face_clips::chosen(project)?.is_some();
        if !selected.any() && !face {
            self.clock.skip_step(
                "Build optional character components",
                None,
                "No character assets selected",
            )?;
            return Ok(None);
        }
        self.clock
            .measure("Build optional character components", None, |span| {
                let archive = self.archive(project)?;
                let receipt = crate::unread::whole(&archive, || {
                let (content, game) = self.folders(project, "customization-build")?;
                (self.log)("Checking selected character assets");
                let mut receipt = self.stage(
                    project,
                    &archive,
                    &selected,
                    &content,
                    &game,
                    Some(span.id()),
                    meshes,
                    true,
                )?;
                // Ability objects compile before the dependency closure, which covers their targets.
                if !selected.ability_objects.is_empty() {
                    let builder = objects.ok_or_else(|| fail(crate::ability_objects::NO_BUILDER))?;
                    receipt.ability_objects = builder.build(project, &selected.ability_objects, &archive, &game)?;
                }
                self.stage_texts(project, &archive, &selected, &game, span.id(), &mut receipt)?;
                // Only tag words or colours: the package would be empty, so it gets the project's small marker file.
                if (!receipt.hero_tags.rows.is_empty() || receipt.hero_tags.colors.is_some() || receipt.hero_tags.name_area.is_some()) && !project.customization.model_enabled() && packaged(&receipt)?.is_empty() {
                    crate::hero_tags::mark(&mut receipt.hero_tags, &project.id, &game)?;
                } else if !receipt.items_file.is_empty() && !project.customization.model_enabled() && packaged(&receipt)?.is_empty() {
                    // Only item changes (the items file applies them): the same small marker, with its own words.
                    crate::hero_tags::mark_with(&mut receipt.hero_tags, &project.id, &game, crate::items_file::MARKER_TEXT)?;
                }
                receipt.original_resources = self.clock.measure(
                    "Hash character asset dependencies",
                    Some(span.id()),
                    |_| closure(&archive, &targets(&receipt)?, self.cancel),
                )?;
                for (path, hash) in original_hashes(&receipt)? {
                    if receipt.original_resources.get(&path) != Some(&hash) {
                        return Err(fail(
                            "A game asset changed while importing character extras. Analyze again.",
                        ));
                    }
                }
                self.native_icons(&mut receipt.icons, "Compile character images", &content, &game, Some(span.id()))?;
                if !receipt.item_icons.entries.is_empty() {
                    self.native_icons(&mut receipt.item_icons, "Compile item icons", &content, &game, Some(span.id()))?;
                }
                self.native_animations(&receipt, &archive, &content, &game, Some(span.id()))?;
                self.clock
                    .measure("Verify and stage character assets", Some(span.id()), |_| {
                        let _barrier = self.runner.quiescent()?;
                        receipt.files =
                            verify_outputs(&archive, &mut receipt, &game, self.cancel, None)?;
                        for (target, expected) in &receipt.files {
                            let output = safety::inside(destination, target)?;
                            safety::atomic_copy(
                                &safety::inside(&game, target)?,
                                &output,
                                self.cancel,
                            )?;
                            if safety::digest_with_cancel(&output, self.cancel)? != *expected {
                                return Err(fail(
                                    "Character component changed while staging for packaging.",
                                ));
                            }
                        }
                        Ok(())
                    })?;
                Ok(receipt)
                })?;
                safety::write_json(
                    &self.root(project)?.join("customization-build.json"),
                    &receipt,
                )?;
                (self.log)(&format!(
                    "{} character asset replacements verified",
                    receipt.files.len()
                ));
                Ok(Some(receipt))
            })
    }
    pub fn verify_snapshot(
        &self,
        project: &Project,
        receipt: &ComponentReceipt,
        directory: &Path,
    ) -> Result<()> {
        self.clock
            .measure("Verify frozen character components", None, |_| {
                verify_audio_choices(project, receipt)?;
                if casefold(&compiled(&project.original_model)?)
                    != casefold(&compiled(&receipt.hero_path)?)
                {
                    return Err(fail("Component receipt is for a different hero."));
                }
                let archive = self.archive(project)?;
                crate::unread::whole(&archive, || verify_snapshot(&archive, receipt, directory, self.cancel))
            })
    }
    pub fn verify_install(
        &self,
        project: &Project,
        receipt: &ComponentReceipt,
        candidate: &Vpk,
        current_game: &Vpk,
    ) -> Result<()> {
        verify_audio_choices(project, receipt)?;
        self.clock.measure("Validate installed character components",None,|_|{let selected=selection(project)?;let mut wanted=selected.targets();/* Recolored hero textures are named by the receipt, whose choices verify_audio_choices bound to the project. */wanted.extend(materials::packaged_textures(&receipt.materials).iter().map(|p|casefold(p)));/* Edited effect parts are named by the receipt, whose rows verify_audio_choices bound to the project. */wanted.extend(receipt.effect_edits.entries.iter().map(|e|casefold(&e.target)));/* Ability objects' own files are named by the receipt, whose rows verify_audio_choices bound to the project. */wanted.extend(receipt.ability_objects.own_files().iter().map(|p|casefold(p)));/* Item names files are named by the receipt, whose rows verify_audio_choices bound to the project. */wanted.extend(receipt.item_names.packaged().iter().map(|p|casefold(p)));/* Heroes text files likewise (rows bound by verify_audio_choices). */wanted.extend(receipt.hero_tags.packaged().iter().map(|p|casefold(p)));/* The menu graph of an animation that repeats while the hero is hovered is named by the receipt; verify_outputs computes it again from the rows and the game (motion::verify_graphs). */wanted.extend(receipt.animations.graphs.iter().map(|g|casefold(&g.target)));/* The hero's own model, carried for its cloth on the menu scenes, is named by the receipt; verify_outputs writes it again from the game's model (motion::verify_models), and the choice is compared below. */wanted.extend(receipt.animations.models.iter().map(|m|casefold(&m.target)));/* The name picture's twin for other languages is named by the receipt (rows bound by verify_audio_choices). */wanted.extend(receipt.name_pictures.packaged().iter().map(|p|casefold(p)));if wanted!=receipt.files.keys().map(|p|casefold(p)).collect()||casefold(&compiled(&project.original_model)?)!=casefold(&compiled(&receipt.hero_path)?)||receipt.model_enabled!=project.customization.model_enabled(){return Err(fail("Character extras changed since this VPK was built. Rebuild before installing."));}/* The hero's own model for its cloth: what a build of this project would carry now against what the receipt names (motion::carries_model), not a flag against a choice, so a package from a version that carried no model installs whenever a build would hold the same today. */if motion::carries_model(current_game,&project.original_model,&receipt.animations.replacements,crate::menu_cloth::carry_wanted(&project.customization),self.cancel)?==receipt.animations.models.is_empty(){return Err(fail("Character extras changed since this VPK was built. Rebuild before installing."));}if !receipt.model_enabled&&candidate.entries.keys().cloned().collect::<BTreeSet<_>>()!=wanted{return Err(fail("An asset-only VPK must contain exactly its reviewed character extras."));}let root=self.root(project)?.join(format!("install-customization-{}",uuid::Uuid::new_v4().simple()));deadlock_vpk::check_unlinked_path(&root,true).map_err(fail)?;fs::create_dir_all(&root).map_err(fail)?;let _owner=OwnedMounts{paths:vec![root.clone()],executor:None};for(path,hash)in &receipt.files{self.cancel.check()?;let raw=read(candidate,path)?;if sha(&raw)!=*hash{return Err(fail("Character component package hash differs from its build receipt."));}safety::atomic_write(&safety::inside(&root,path)?,raw)?;}verify_snapshot(current_game,receipt,&root,self.cancel)})
    }
}

#[cfg(test)]
mod default_effect_rows_tests {
    use super::*;
    use crate::effect_build::{EditedTree, EffectEditReceipt};

    /// A receipt whose trees are exactly `rows`, as a build of them writes it.
    fn receipt(rows: &[deadlock_project::effect_edit::EffectEditRow], absent: &[&str]) -> EffectEditReceipt {
        let mut receipt = EffectEditReceipt::empty("models/heroes_wip/deadpack/deadpack.vmdl");
        receipt.trees = rows.iter().map(|r| EditedTree { target: r.target.clone(), edit: r.edit.clone(), parts: vec![] }).collect();
        receipt.absent = absent.iter().map(|s| s.to_string()).collect();
        receipt
    }
    fn project(shown: &[String]) -> Project {
        let mut p = Project::default();
        p.original_model = "models/heroes_wip/deadpack/deadpack.vmdl".into();
        if !shown.is_empty() {
            p.customization.part_effects = Some(deadlock_project::part_effects::PartEffects { shown: shown.to_vec() });
        }
        p
    }

    #[test]
    fn turning_an_effect_on_a_hero_part_on_or_off_after_a_build_needs_a_new_build() {
        let tops: Vec<String> = crate::part_effects::of("models/heroes_wip/deadpack/deadpack.vmdl")[0].effects.iter().map(|e| e.top.clone()).collect();
        let hidden = project(&[]);
        let shown = project(&tops);
        let built_hidden = receipt(&chosen(&hidden).unwrap().built_effect_rows(|_| true), &[]);
        let built_shown = receipt(&chosen(&shown).unwrap().built_effect_rows(|_| true), &[]);
        assert_eq!(built_hidden.trees.len(), tops.len(), "one row for each effect of the group");
        assert!(built_shown.trees.is_empty());
        // The same choice: no new build.
        assert!(effect_rows_match(&chosen(&hidden).unwrap(), &built_hidden));
        assert!(effect_rows_match(&chosen(&shown).unwrap(), &built_shown));
        // Built with them shown, now hidden; and the reverse.
        assert!(!effect_rows_match(&chosen(&hidden).unwrap(), &built_shown), "built shown, now hidden");
        assert!(!effect_rows_match(&chosen(&shown).unwrap(), &built_hidden), "built hidden, now shown");
        // One effect turned on after the build.
        assert!(!effect_rows_match(&chosen(&project(&tops[..1])).unwrap(), &built_hidden));
        // A default row the game had no effect for was left out of the build, and the receipt says so.
        let rows = chosen(&hidden).unwrap().built_effect_rows(|t| t != tops[0]);
        assert!(effect_rows_match(&chosen(&hidden).unwrap(), &receipt(&rows, &[&tops[0]])));
    }

    #[test]
    fn a_build_record_without_the_absent_list_still_matches_when_every_default_row_was_built() {
        let hidden = project(&[]);
        let built = receipt(&chosen(&hidden).unwrap().built_effect_rows(|_| true), &[]);
        // A record of a version that did not know the list has no such key; an empty list is not written either.
        let json = serde_json::to_value(&built).unwrap();
        assert!(json.get("absent").is_none());
        let read: EffectEditReceipt = serde_json::from_value(json).unwrap();
        assert!(read.absent.is_empty());
        assert!(effect_rows_match(&chosen(&hidden).unwrap(), &read));
    }
}
