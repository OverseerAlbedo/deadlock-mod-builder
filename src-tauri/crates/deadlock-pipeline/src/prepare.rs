//! Prepare only builder-owned source trees from a fresh inspection receipt.
use crate::{
    inspect::{hash, map_error, material_error, InspectionReport, ModelPipeline},
    invalid,
    sources::{files, read_text},
    vpk_error,
};
use deadlock_core::{safety, CancellationToken, Result};
use deadlock_dmx::{split, Dmx};
use deadlock_model::{self as model, SourcePaths};
use deadlock_project::{LodStrategy, Project};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize)]
pub struct PreparedModel {
    pub content: PathBuf,
    pub game: PathBuf,
    pub model: String,
    pub generated_materials: Vec<String>,
    pub mesh_sources: BTreeMap<String, String>,
    pub dmx_sha256: String,
    pub automatic_split: Option<split::SplitReport>,
    pub tested_physics: Option<crate::motion::TestedContract>,
}
impl ModelPipeline<'_> {
    pub fn managed_addon(&self, p: &Project) -> Result<(PathBuf, PathBuf)> {
        if self.settings.csdk.is_empty() || !Path::new(&self.settings.csdk).is_dir() {
            return Err(invalid("Choose the Community SDK folder (Reduced CSDK 13) in Settings."));
        }
        deadlock_vpk::check_unlinked_path(Path::new(&self.settings.csdk), false)
            .map_err(vpk_error)?;
        let csdk = safety::resolve_path(Path::new(&self.settings.csdk))?;
        if !self.settings.deadlock.is_empty()
            && csdk.starts_with(safety::resolve_path(Path::new(&self.settings.deadlock))?)
        {
            return Err(invalid(
                "CSDK must be a separate installation from the original Deadlock game.",
            ));
        }
        p.validate_action().map_err(map_error)?;
        let addon = format!("dmb_{}", &p.id[..16]);
        Ok((
            safety::inside(&csdk, &format!("content/citadel_addons/{addon}"))?,
            safety::inside(&csdk, &format!("game/citadel_addons/{addon}"))?,
        ))
    }
    /// Caller holds the workspace lease for the encompassing operation. This
    /// method never approves a deserialized inspection or modifies source inputs.
    pub fn prepare(
        &self,
        p: &mut Project,
        report: &InspectionReport,
        offline: bool,
    ) -> Result<PreparedModel> {
        self.clock.measure("Prepare model and materials",None,|parent|{
            report.verify_inputs(p,self.cancel)?;
            if report.needs_review{return Err(invalid("Review mesh mappings, material confirmations, LOD choices and unskinned meshes before building. See inspection.json."));}
            if !p.customization.model_enabled(){return Err(invalid("Use component preparation for an assets-only project."));}
            let root=self.root(p)?;
            let dmx=self.clock.measure("Read and verify replacement DMX",Some(parent.id()),|_|{
                let dmx=Dmx::load_with_cancel(Path::new(&p.dmx),self.cancel).map_err(deadlock_dmx::DmxError::into_core)?;
                if hash(dmx.bytes())!=report.source_sha256{return Err(invalid("Replacement DMX changed after analysis."));}
                // The model the build compiles: without the separate parts switched off (as Analyze cut it).
                let (dmx,cut)=crate::own_parts::apply(dmx,&report.own_found,&p.own_parts,self.cancel)?;
                if cut.as_ref().map(|c|&c.bytes)!=report.own_cut.as_ref().map(|c|&c.bytes){return Err(invalid(crate::own_parts::CHANGED_AFTER_ANALYSIS));}
                Ok(dmx)
            })?;            if let Some(selected)=crate::motion::selection(p)?{
                let expected=report.original.tested_physics.as_ref().ok_or_else(||invalid("Analyze the matching rigged replacement and tested cloth before preparing output."))?;
                if expected.source_sha256!=report.source_sha256||selected!=expected.reference{return Err(invalid("Tested cloth selection changed after analysis."));}
                if safety::digest_with_cancel(&selected,self.cancel)?!=expected.selection.qualification.reference_sha256{return Err(invalid("Tested cloth reference changed after analysis."));}
            }
            let mut generated=BTreeMap::new();let mut template_targets=BTreeMap::new();
            if let Some(split)=&report.automatic_split{
                let folder=split.directory.as_deref().ok_or_else(||invalid("Generated mesh split has no qualified source directory."))?;
                self.clock.measure("Validate generated mesh split",Some(parent.id()),|_|split::validate_bundle(&dmx,split,folder,self.cancel).map_err(deadlock_dmx::DmxError::into_core))?;
                for group in &split.groups{for piece in &group.pieces{
                    generated.insert(piece.name.clone(),safety::inside(folder,&piece.file)?);
                    template_targets.insert(piece.name.clone(),group.source_mesh.clone());
                }}
            }else{self.clock.skip_step("Validate generated mesh split",Some(parent.id()),"No generated mesh split")?;}
            let(content,game)=if offline{(root.join("prepared-content"),root.join("prepared-game"))}else{self.managed_addon(p)?};
            crate::compilation::reject_generated_inputs(p,&[content.clone(),game.clone()])?;
            let mut paths=BTreeMap::new();let mut own_door_materials:Vec<String>=vec![];
            self.clock.measure("Prepare source trees and ModelDoc",Some(parent.id()),|span|{
                crate::compilation::clear_owned(p,&[content.clone(),game.clone()],self.cancel)?;
                self.clock.measure("Copy original source tree",Some(span.id()),|_|copy_tree_verified(&report.effective_sources,&content,self.cancel))?;
                let source=safety::inside(&content,p.source_model())?;let original_text=report.original.verified_source(self.cancel)?;
                // Newer decompiles leave the hero's cloth to its cloth definitions. The
                // compiler's own cloth bones are listed as plain bones instead (as older
                // decompiles had them) and the definitions are left out: the game's
                // compiled cloth is restored after compiling, as before.
                let original_text={
                    let (text,added,aligned)=match report.original.source_audit().runtime_motion.skeleton.as_ref(){
                        Some(compiled)=>{
                            let (text,added)=model::modeldoc::with_compiled_cloth_bones(&original_text,compiled).map_err(map_error)?;
                            let (text,aligned)=model::modeldoc::with_compiled_bone_transforms(&text,compiled).map_err(map_error)?;
                            (text,added,aligned)
                        }
                        None=>(original_text,0,0),
                    };
                    let (text,removed)=model::modeldoc::without_decompiled_cloth(&text).map_err(map_error)?;
                    if added>0||aligned>0||removed>0{(self.log)(&format!("Hero skeleton in the source: {added} compiled cloth bones listed, {aligned} bone transforms taken from the game's model, {removed} cloth definitions left out; the game's compiled cloth is restored after compiling."));}
                    text
                };
                // The user's own object in the reload door's place (`reload_door_build`).
                let own_door=crate::reload_door_build::wanted(p);
                let patched=if !p.mesh_template.is_empty(){
                    // The own object first points the door's nodes at its own mesh files; the
                    // template merge then keeps those nodes as they are.
                    let mut own_paths=BTreeMap::new();
                    let(original_text,merged_mappings)=match own_door{
                        Some(door)=>{
                            let skeleton=report.original.source_audit().runtime_motion.skeleton.clone().ok_or_else(||invalid("The hero's compiled skeleton could not be read for the reload door."))?;
                            let(own,materials)=crate::reload_door_build::write(p,door,&root,&content,&original_text,&skeleton,self.cancel,&|line|(self.log)(line))?;
                            own_door_materials=materials;
                            let(door_only,rest)=crate::reload_door_build::split_mappings(p,&report.mappings);
                            let text=model::patch(&original_text,&door_only,&own).map_err(map_error)?;own_paths=own;
                            (text,rest)
                        }
                        None=>(original_text.clone(),report.mappings.clone()),
                    };
                    let name=Path::new(&p.dmx).file_name().and_then(|n|n.to_str()).ok_or_else(||invalid("Replacement DMX filename is not Unicode."))?;
                    let source_path=safety::relative_asset(&format!("{}/dmx/{name}",p.hero_root()))?;
                    safety::atomic_write(&safety::inside(&content,&source_path)?,dmx.bytes())?;
                    for target in model::selected_meshes(&merged_mappings).map_err(map_error)?{paths.insert(target,source_path.clone());}
                    for(target,file)in &generated{
                        let name=file.file_name().and_then(|n|n.to_str()).ok_or_else(||invalid("Generated DMX filename is not Unicode."))?;
                        let path=safety::relative_asset(&format!("{}/dmx/generated/{name}",p.hero_root()))?;
                        copy_file_verified(file,&safety::inside(&content,&path)?,self.cancel)?;paths.insert(target.clone(),path);
                    }
                    let template=read_text(Path::new(&p.mesh_template))?;
                    let merged=model::merge_template(&original_text,&template,&merged_mappings,&SourcePaths::PerMesh(paths.clone()),p.lod_strategy,Some(&template_targets),Some(&report.original.source_audit())).map_err(map_error)?;
                    paths.extend(own_paths);merged
                }else{
                    if p.lod_strategy==LodStrategy::Single{return Err(invalid("Single LOD requires a filtered source-package template. Choose a supported strategy."));}
                    for target in model::selected_meshes(&report.mappings).map_err(map_error)?{
                        self.cancel.check()?;let path=model::isolated_filename(&p.hero_root(),&target).map_err(map_error)?;let destination=safety::inside(&content,&path)?;
                        if let Some(file)=generated.get(&target){copy_file_verified(file,&destination,self.cancel)?;}else{
                            let bytes=self.clock.measure(format!("Isolate replacement mesh: {target}"),Some(span.id()),|_|dmx.single_mesh(&target).map_err(deadlock_dmx::DmxError::into_core))?;
                            safety::atomic_write(&destination,&bytes)?;
                        }paths.insert(target,path);
                    }
                    let mappings=crate::reload_door_build::mappings(p,&report.mappings);
                    if let Some(door)=own_door{
                        let skeleton=report.original.source_audit().runtime_motion.skeleton.clone().ok_or_else(||invalid("The hero's compiled skeleton could not be read for the reload door."))?;
                        let(own,materials)=crate::reload_door_build::write(p,door,&root,&content,&original_text,&skeleton,self.cancel,&|line|(self.log)(line))?;
                        paths.extend(own);own_door_materials=materials;
                    }
                    model::patch(&original_text,&mappings,&paths).map_err(map_error)?
                };
                // The hero's own pieces kept beside the user's meshes (a weapon built into its body mesh).
                let kept=report.kept_meshes(p,self.cancel)?;
                let patched=crate::built_in::add_to_model(&original_text,&patched,&content,&kept)?;
                for k in &kept{(self.log)(&format!("Kept from the hero beside {}: {} ({} triangles) as {}.",k.beside,k.pieces.join(", "),k.triangles.values().sum::<usize>(),k.name));}
                // A gun node kept whole without the pieces switched off (a hose on the gun).
                let cuts=report.gun_cuts(p,self.cancel)?;
                let patched=crate::built_in::cut_kept_guns(&patched,&content,&cuts)?;
                for c in &cuts{(self.log)(&format!("Left out of the hero's {}: {}; it keeps {} triangles, from {}.",c.name,c.pieces.join(", "),c.triangles.values().sum::<usize>(),c.file));}
                let patched=self.author_secondary(p,report,&content,&source,&patched)?;
                // The roots of the kept moving parts follow the bones they hang from
                // (`kept_parts_follow`, switched off in this version). Written before the
                // own arms' constraints, which go first: a twin is placed before a part on it.
                let patched=match(&report.secondary_motion,crate::kept_parts_follow::switched_on()){
                    (Some(setup),true)=>{
                        let binding=report.source_binding().ok_or_else(||invalid("The kept moving parts' skeleton is missing."))?;
                        let(text,count)=crate::kept_parts_follow::with_constraints(&patched,true,&crate::kept_parts_follow::chains_of(setup),&binding.skeleton)?;
                        if count>0{(self.log)(&format!("Kept moving parts: {count} bone constraints hold each moving chain's root at its rest place under the bone it hangs from."));}
                        text
                    }
                    _=>patched,
                };
                // The cloth of the moving parts stays live on the game's menu scenes (`menu_cloth`):
                // their bones are in no animation, so frozen cloth would leave them behind.
                let patched=match(&report.secondary_motion,crate::menu_cloth::SWITCH){
                    (Some(_),true)=>{
                        let(text,count)=crate::menu_cloth::with_live_cloth(&patched)?;
                        if count>0{(self.log)(&format!("Menu scenes: the moving parts' cloth stays live on {count} of the game's menu scenes, so the parts follow a menu animation."));}
                        text
                    }
                    _=>patched,
                };
                // The model's own arms: the constraints stored at preparation (never fitted here).
                let patched=match deadlock_preparation::service::own_arms_plan(p).map_err(map_error)?{
                    Some(plan)=>{let(text,count)=crate::own_arms_build::with_constraints(&patched,&plan)?;(self.log)(&format!("Own arms: {count} bone constraints of the prepared model written into the hero's model source."));text}
                    None=>patched,
                };
                safety::atomic_write(&source,patched.as_bytes())?;Ok(())
            })?;
            self.clock.measure("Save source provenance",Some(parent.id()),|_|{
                let mut provenance=BTreeMap::new();
                for(key,value)in [("material_mapping",&p.material_mapping),("material_remap",&p.material_remap),("mesh_template",&p.mesh_template),("skeleton_reference",&p.skeleton_reference)]{
                    if value.is_empty(){continue;}
                    let file=Path::new(value);let extension=file.extension().and_then(|s|s.to_str()).map(|s|format!(".{s}")).unwrap_or_default();
                    let destination=root.join("source-provenance").join(format!("{key}{extension}"));
                    copy_file_verified(file,&destination,self.cancel)?;
                    provenance.insert(key,serde_json::json!({"source":file,"sha256":safety::digest_with_cancel(&destination,self.cancel)?}));
                }
                safety::write_json(&root.join("source-provenance/manifest.json"),&provenance)
            })?;
            let mut created=own_door_materials.clone();created.extend(if p.generate_materials{self.clock.measure("Generate material sources and textures",Some(parent.id()),|_|{
                // Materials that face inward are written without the outline (`deadlock_materials::INWARD_FACING_SHARE`).
                let inward:BTreeSet<String>=report.inward_materials.keys().cloned().collect();
                for (material,share) in &report.inward_materials{(self.log)(&format!("Faces inward: {material} is drawn without an outline ({:.0}% of its corners have normals pointing against their faces).",share*100.));}
                deadlock_materials::generate_with(&report.materials,&content,&p.hero_root(),&inward,self.cancel).map_err(material_error)
            })?}
            else{
                for material in report.materials.keys(){if !safety::inside(&content,material)?.is_file(){return Err(invalid(format!("Missing material: {material}")));}}
                self.clock.skip_step("Generate material sources and textures",Some(parent.id()),"Existing material sources selected")?;vec![]
            });
            for changed in self.clock.measure("Apply material customization",Some(parent.id()),|_|{/* Color ranges for one part read the prepared model's meshes (only when there are some). */let parts=crate::hero_meshes::PreparedPartMeshes::new(&p.dmx,self.cancel);deadlock_materials::patch_materials_with(&content,&report.materials,&p.customization,Some(&parts),self.cancel).map_err(material_error)})?{if !created.contains(&changed){created.push(changed);}}
            // Face layers the source keeps transparent (blush, tears): hidden
            // unless shown in Appearance & weapons → Face → Face details.
            let face_layers=self.clock.measure("Apply face layers",Some(parent.id()),|_|deadlock_materials::patch_face_layers(&content,&report.materials,&p.customization,self.cancel).map_err(material_error))?;
            if !face_layers.is_empty(){(self.log)(&format!("Face layers: {} hidden or shown as chosen in Appearance & weapons → Face → Face details.",face_layers.len()));}
            for changed in face_layers{if !created.contains(&changed){created.push(changed);}}
            // Surfaces from the model's file (each behind its switch: deadlock_project::source_surfaces).
            let surfaces=deadlock_project::source_surfaces::switches();
            if p.generate_materials&&(surfaces.two_sided||surfaces.color_alpha){
                let inward:BTreeSet<String>=report.inward_materials.keys().cloned().collect();
                let written=self.clock.measure("Apply surfaces from the model's file",Some(parent.id()),|_|deadlock_materials::patch_source_surfaces(&content,&report.materials,&inward,self.cancel).map_err(material_error))?;
                if !written.materials.is_empty(){(self.log)(&format!("Surfaces from the model's file: {} materials drawn from both sides or with their colour picture's transparency.",written.materials.len()));}
                // The transparency pictures are pictures, not materials: listed here, compiled through the materials that name them.
                if !written.masks.is_empty(){(self.log)(&format!("Surfaces from the model's file: {} transparency pictures written: {}.",written.masks.len(),written.masks.join(", ")));}
                for changed in written.materials{if !created.contains(&changed){created.push(changed);}}
            }
            let texture_sizes=self.clock.measure("Adapt texture dimensions",Some(parent.id()),|_|deadlock_materials::normalize_staged_textures(&content,&report.materials.keys().cloned().collect::<Vec<_>>(),self.cancel).map_err(material_error))?;
            safety::write_json(&root.join("texture-dimensions.json"),&texture_sizes)?;
            if !texture_sizes.resized.is_empty(){(self.log)(&format!("Resized {} copied textures to power-of-two dimensions for the native compiler; original images and UVs are unchanged.",texture_sizes.resized.len()));}
            // Textures the compiler makes are named after their material; a
            // path past the Windows limit fails late and cryptically otherwise.
            self.clock.measure("Check compiler path lengths",Some(parent.id()),|_|deadlock_materials::check_native_paths(&content,&report.materials.keys().cloned().collect::<Vec<_>>()).map_err(material_error))?;
            // Recheck all original evidence after copying and generated writes.
            // A cancellation or changed source cannot publish a prepared receipt.
            self.clock.measure("Verify preparation source stability",Some(parent.id()),|_|report.verify_sources(self.cancel))?;
            p.meshes=model::equipment::project_mappings(&report.model,&report.source_mappings,&report.project_mappings,&p.customization).map_err(map_error)?;
            // Choices for pieces the hero's model no longer has are dropped (Analyze noted them).
            crate::built_in::drop_unknown_choices(&report.model,&mut p.mesh_pieces);
            crate::own_parts::drop_unknown_choices(&report.own_found,&mut p.own_parts);
            // A material only the switched-off parts use keeps its choices for when they are switched on again.
            let mut materials=report.materials.clone();
            if let Some(cut)=&report.own_cut{for(name,choice)in &p.materials{if !materials.contains_key(name)&&crate::own_parts::left_out_material(cut,name){materials.insert(name.clone(),choice.clone());}}}
            p.materials=materials;
            p.save(&root.join("last-project.dmb.json")).map_err(map_error)?;
            let prepared=PreparedModel{content,game,model:p.source_model().into(),generated_materials:created,mesh_sources:paths,dmx_sha256:report.source_sha256.clone(),automatic_split:report.automatic_split.clone(),tested_physics:report.original.tested_physics.clone()};
            safety::write_json(&root.join("prepared.json"),&prepared)?;
            (self.log)("Model patched; skeleton, attachment, collision and animation source definitions retained. Runtime cloth is validated separately.");
            (self.log)(&format!("{} material sources generated",prepared.generated_materials.len()));Ok(prepared)
        })
    }
}

/// Stable checked copies reused by model compilation. Inputs and outputs are
/// hashed, and complete source inventory is checked before and after tree copy.
/// Copy one file and return its SHA-256 (the copy is verified against it).
pub(crate) fn copy_file_verified(
    source: &Path,
    destination: &Path,
    cancel: &CancellationToken,
) -> Result<String> {
    deadlock_vpk::check_unlinked_path(source, false).map_err(vpk_error)?;
    deadlock_vpk::check_unlinked_path(destination, true).map_err(vpk_error)?;
    safety::require_native_path(destination)?;
    copy_unchanged(source, destination, "Source changed while staging generated output.", cancel)
}
/// Copy one file and return its SHA-256; `changed` is the refusal of a copy
/// that is not what the file holds.
pub(crate) fn copy_unchanged(source: &Path, destination: &Path, changed: &str, cancel: &CancellationToken) -> Result<String> {
    safety::copy_verified(source, destination, cancel).map_err(|_| cancel.cancelled_or(invalid(changed)))
}
/// Copy a source tree; every file is read while it is copied and the tree is
/// hashed once afterwards, so a file that changed during the copy is caught.
pub(crate) fn copy_tree_verified(
    source: &Path,
    destination: &Path,
    cancel: &CancellationToken,
) -> Result<()> {
    let mut copied = BTreeMap::new();
    for file in files(source, cancel)? {
        let relative = file
            .strip_prefix(source)
            .map_err(map_error)?
            .to_str()
            .ok_or_else(|| invalid("Source path is not Unicode."))?
            .replace('\\', "/");
        if relative == ".deadlock-builder.json" {
            continue;
        }
        let hash = copy_file_verified(&file, &safety::inside(destination, &relative)?, cancel)?;
        copied.insert(relative, hash);
    }
    let mut after = crate::sources::inventory(source, cancel)?;
    after.remove(".deadlock-builder.json");
    if after != copied {
        return Err(invalid("Source tree changed during preparation."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Copying a source file for a build: stopped, it says so and not that the
    /// file changed.
    #[test]
    fn a_copy_stopped_on_its_way_is_cancelled() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("a.png");
        std::fs::write(&source, b"a texture").unwrap();
        let cancel = CancellationToken::new();
        let copied = copy_file_verified(&source, &dir.path().join("one/a.png"), &cancel).unwrap();
        assert_eq!(copied, safety::digest_with_cancel(&source, &cancel).unwrap());
        let missing = copy_file_verified(&dir.path().join("gone.png"), &dir.path().join("two/a.png"), &cancel).unwrap_err();
        assert!(!matches!(missing, deadlock_core::CoreError::Cancelled), "{missing:?}");
        cancel.cancel();
        let stopped = copy_file_verified(&source, &dir.path().join("three/a.png"), &cancel).unwrap_err();
        assert!(matches!(stopped, deadlock_core::CoreError::Cancelled), "{stopped:?}");
    }
}
