//! "Save as…" to another file: a copy of the project with its own project id.
//!
//! The copy is for the same hero, so it keeps every choice of the project (a linked gun project
//! is the one exception: `leave_gun_projects` keeps the gun model choice, not the link). It does not share
//! the project's prepared files: they live in the project's own workspace folder, which is
//! named by its id, and every path into that folder is cleared (the prepared model, its
//! reports and textures, the hero's extracted files), so the copy is prepared again in its own
//! folder, as a copy for another hero is (`hero_copy`). The first project and its files are
//! never changed: nothing here writes a file.
//!
//! Two kinds of path may still name the first project's folder until the copy's first
//! preparation, and are only read: `copied_report` (the first project's preparation report,
//! read once so material choices carry over, as for a copy for another hero) and the images of
//! a material that the first preparation picked by itself (the copy's first preparation tells
//! them from the user's picks by that report and replaces them). The model file stays the
//! staged copy only when the user's own file is not known.
//!
//! `copy_for_save_as` takes the source apart without `..`, so a field added to `Project` stops
//! the build until it is decided here.
use crate::{asset_paths, Project};
use serde::Serialize;
use std::path::{Component, Path};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SavedCopy {
    pub project: Project,
    /// Something prepared was left behind: the copy must be prepared again.
    pub prepare_again: bool,
}

/// Whether `path` lies in the workspace folder of the project `id` (a folder of that name).
pub fn in_project_folder(path: &str, id: &str) -> bool {
    !path.is_empty()
        && !id.is_empty()
        && Path::new(path).components().any(|part| match part {
            Component::Normal(name) => name.to_str().is_some_and(|name| name.eq_ignore_ascii_case(id)),
            _ => false,
        })
}

/// Leaves behind the gun projects the copy's equipment links (`equipment.variants[].project` of a
/// row whose model `is_gun`): they belong to the first project (Prepare model → Gun makes one
/// beside its file, as `<name>.gun-<model>.dmb.json`, and prepares and saves over the linked
/// one), so a copy keeping the link would change the first project's gun. The row keeps which
/// gun model it replaces, without the link and unticked, so the copy's build neither stops on
/// it nor uses the first project's gun; the gun is made again in the copy, as its model,
/// ability objects and made clips are. An alternate form of another kind stays linked (nothing
/// in the copy writes to it). Returns whether a link was left behind.
pub fn leave_gun_projects(project: &mut Project, is_gun: impl Fn(&str) -> bool) -> bool {
    let mut left = false;
    let rows = project.customization.equipment.as_mut().and_then(|equipment| equipment.variants.as_mut());
    for row in rows.into_iter().flatten() {
        if row.project.as_deref().is_some_and(|path| !path.is_empty()) && is_gun(row.model.as_deref().unwrap_or_default()) {
            row.project = None;
            row.enabled = Some(false);
            left = true;
        }
    }
    left
}

/// The copy of `source` that Save as writes to another file. `original_source`: the user's own
/// model file the project was prepared from, when it is known (a prepared project points at the
/// staged copy in its own folder).
pub fn copy_for_save_as(source: &Project, original_source: Option<String>) -> SavedCopy {
    let Project {
        model_input_mode, preparation_source, preparation_blend, preparation_report, preparation_options,
        customization, schema, id, name, hero_name, original_model, dmx, textures, source_root,
        imported_source, original_compiled, source_overlay, mesh_template, material_mapping, material_remap,
        skeleton_reference, expected_dmx_sha256, meshes, mesh_pieces, own_parts, mut materials, lod_strategy,
        ag2_mode, animation_policy, vpk_number, auto_decompile, auto_map, generate_materials, compile_model,
        build_vpk, install, review_lods, allow_unskinned, auto_split, split_target, copied_report,
        resolved_source: _, resolved_textures: _, rebase_log: _,
    } = source.clone();
    let mut cleared = false;
    let mut own = |path: String| {
        if in_project_folder(&path, &id) {
            cleared = true;
            String::new()
        } else {
            path
        }
    };
    // Images named from the prepared folders become full paths before those folders are cleared.
    for material in materials.values_mut() {
        for value in material.textures.iter_mut().flat_map(|textures| textures.values_mut()) {
            let (root, rest) = if let Some(rest) = value.strip_prefix("@source/") {
                (&source_root, rest)
            } else if let Some(rest) = value.strip_prefix("@textures/") {
                (&textures, rest)
            } else {
                continue;
            };
            if let Ok(full) = asset_paths::under(root, rest) { *value = full; }
        }
        material.candidates = None;
    }
    let report_kept = preparation_report.clone();
    let preparation_blend = own(preparation_blend);
    let preparation_report = own(preparation_report);
    let dmx_kept = !dmx.is_empty() && !in_project_folder(&dmx, &id);
    let dmx = own(dmx);
    let textures = own(textures);
    let source_root = own(source_root);
    let imported_source = own(imported_source);
    let original_compiled = own(original_compiled);
    let source_overlay = own(source_overlay);
    let mesh_template = own(mesh_template);
    let material_mapping = own(material_mapping);
    let material_remap = own(material_remap);
    let skeleton_reference = own(skeleton_reference);
    // The model: the user's own file when the project points at the staged copy.
    let preparation_source = if in_project_folder(&preparation_source, &id) {
        original_source.filter(|path| !path.is_empty() && Path::new(path).is_file()).unwrap_or(preparation_source)
    } else {
        preparation_source
    };
    // The prepared model's report, read once by the copy's first preparation.
    let copied_report = if preparation_report.is_empty() && !report_kept.is_empty() { report_kept } else { copied_report };
    // The mesh mapping and the review choices name the prepared model's meshes.
    let prepared_dropped = cleared && !dmx_kept;
    let base = Project::default();
    let new_id = base.id.clone();
    let project = Project {
        model_input_mode, preparation_source, preparation_blend, preparation_report, preparation_options,
        customization, schema,
        id: new_id,
        name, hero_name, original_model, dmx, textures, source_root, imported_source, original_compiled,
        source_overlay, mesh_template, material_mapping, material_remap, skeleton_reference,
        expected_dmx_sha256: if prepared_dropped { String::new() } else { expected_dmx_sha256 },
        meshes: if prepared_dropped { Default::default() } else { meshes },
        mesh_pieces, own_parts, materials, lod_strategy, ag2_mode, animation_policy, vpk_number,
        auto_decompile, auto_map, generate_materials, compile_model, build_vpk, install,
        review_lods: review_lods && !prepared_dropped,
        allow_unskinned: allow_unskinned && !prepared_dropped,
        auto_split, split_target, copied_report,
        ..base
    };
    SavedCopy { project, prepare_again: cleared }
}
