"""Executed ONLY by external Blender 4.2–4.5 / 5.0 / 5.2 / 5.3, with autoexec disabled."""
import sys
import json
import math
import re
import hashlib
import shutil
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from algorithms import identify, estimate_landmarks, normalize_weights, deformation_checks, component_count
from retarget import rest_maps, finger_siblings, finger_joints_apply, foot_turn_applies, foot_turn_record, hero_toe_out, sole_toe_out, anatomical_frames, rigid_attachment_map, NEXT, FIT_MODES, FLOOR_MODES, FLOOR_POLICY, FLOOR_TOLERANCE, floor_corrections, LEG_JOINT_MODES, LEGS_ON_HERO_JOINTS, EVENLY_SCALED, LEG_FLOOR_REFUSED, leg_fit_after_floor, ON_JOINTS_FLOORS, EARLIER_ON_JOINTS_FLOOR, SHINS_NEEDS_JOINTS, shin_corrections, default_floor, character_size
from exact_bind import rigid_display_matrix, store_bind_metadata, load_correction_bind, METADATA_KEY
from blend_source import snapshot_blend
from clothing import validate_garment_binding
from refusals import Refused
from static_face import apply_static_face, apply_static_shapes
from material_textures import texture_and_materials
import material_textures
from source_springs import source_springs
from source_helpers import mmd_helpers, helper_receipt, remove_workspace_helpers, uses_linked_libraries, physics_bone_bindings, helper_diagnostic, morph_panels
from source_rigs import resolve_modular_rigs, append_saved_notice
from source_compatibility import normalize as normalize_source_rig
from secondary_bones import selection as secondary_selection, extend_target, on_gun as secondary_on_gun, chest_carried_rest, drape_fans
from arm_skinning import plan as arm_skin_plan, redistribute as arm_skin_weights, MODES as ARM_SKIN_MODES, POLICY as ARM_SKIN_POLICY, thigh_plan as thigh_skin_plan, thigh_weights as thigh_skin_weights, THIGH_POLICY, hip_helper_plan, hip_helper_full, hip_helper_rows, HIP_POLICY, hip_blend_plan, hip_blend_rows, HIP_BLEND_POLICY
from scene_isolation import isolate, last_receipt, apply_pending_modifiers, triangulate_ngons, sampled_uv_first, world_points
import mesh_export as mx
from breast_bones import add_breast_bones
import mmd_sheets
import sheet_rest
import weapon_fit
import weapon_source
import mmd_source
import staged_images
import animation_fit
import made_lids
import made_mouth
import bpy
import numpy as np
from mathutils import Matrix, Vector, Quaternion


def matrix_list(matrix): return [list(row) for row in matrix]

# Per imported mesh (by its pointer), its shape keys' MMD morph panels (source_helpers.morph_panels), read
# before the character is isolated; describe() lists them with the morphs.
MORPH_PANELS={}

# A mesh weighted to bones whose skeleton is not in the file (deleted, or never
# saved with the mesh). Without a rig this many weighted groups is a skeleton's
# worth of weights; one to a few groups are ordinary masks (hair, cloth selections).
MISSING_SKELETON_POLICY='missing-skeleton-v1'
# The model's own arms (fit_own_arms): the refusals, equal to own_arms.rs.
OWN_ARMS_NEEDS_PRESERVE="Model fitting: the model's own arms are made with Preserve source proportions only. In Fit & review → Proportions → Model fitting, choose Preserve source proportions to keep them, or choose Arms fitted to the hero."
OWN_ARMS_NEEDS_RIG="Model fitting: your model's own arms need a model with its own skeleton. In Fit & review → Proportions → Model fitting → Arms, choose Arms fitted to the hero for a model without a skeleton."
OWN_ARMS_EXTREME_HERO="Model fitting: your model's own arms are not available on a hero with a long or uneven arm yet. In Fit & review → Proportions → Model fitting → Arms, choose Arms fitted to the hero for this hero."
MISSING_SKELETON_GROUPS=8
# The hero face bones a model's face can drive (Rust face::hero_bone; tests/face.rs keeps them equal).
HERO_FACE_BONES=('jaw_0','jaw','eye_L','eye_0_L','eye_R','eye_0_R','lid_upper_mid_pivot_L','lid_upper_mid_L','lid_upper_L','lid_upper_mid_pivot_R','lid_upper_mid_R','lid_upper_R')
_SKELETON_SIGNS={'signs':None}


def record_skeleton_signs(imported, weapon_model):
    """Before scene isolation drops armature modifiers without an object: which
    character meshes have one, and whether the file holds any armature object
    at all (in this scene, another scene or unlinked). Only for the character
    source; a gun-only weapon model has no skeleton to miss."""
    _SKELETON_SIGNS['signs']=None if weapon_model else {
        'armatures':any(o.type=='ARMATURE' for o in bpy.data.objects),
        'detached':{o.name for o in imported if o.type=='MESH' and
                    any(m.type=='ARMATURE' and m.object is None for m in o.modifiers)}}


def missing_skeleton(meshes, rigs):
    """The missing-skeleton record for an inspection, or None.

    Only when no character rig was found and the file has no armature object
    at all (a rig that was set aside or not chosen is a different situation),
    and the kept character meshes carry weights: either an armature modifier
    without its object on one of them (with at least one weighted group), or
    MISSING_SKELETON_GROUPS or more weighted groups."""
    signs=_SKELETON_SIGNS['signs']
    if rigs or signs is None or signs['armatures']:
        return None
    used=mx.used_group_names(meshes)
    detached=sorted(o.name for o in meshes if o.name in signs['detached'])
    if not used or (not detached and len(used)<MISSING_SKELETON_GROUPS):
        return None
    weighted=sorted(o.name for o in meshes if mx.used_group_names([o]) or o.name in signs['detached'])
    return {'policy':MISSING_SKELETON_POLICY,'groups':len(used),'meshes':weighted,'modifier':bool(detached)}

def select_source_rig(meshes, rigs, reports=None):
    """Resolve render bindings, not scene armature count or largest-object guesses.

    Unused authoring/control rigs do not make a second character. Multiple
    render-bound rigs may share one exact rest skeleton (separate outfit parts).
    Different bound skeletons remain explicit rather than losing any meshes.
    Only this in-memory import is adjusted; the source is never saved.
    """
    if len(rigs) <= 1:
        return rigs
    active = set()
    owners = {}
    for mesh in meshes:
        bound = {m.object for m in mesh.modifiers if m.type == 'ARMATURE' and m.object is not None}
        parent = mesh.parent
        while parent is not None:
            if parent.type == 'ARMATURE':
                bound.add(parent)
                break
            parent = parent.parent
        if any(r not in rigs for r in bound):
            raise Refused('Character mesh references a rig outside its imported scene: '+mesh.name)
        if not bound:
            used = {mesh.vertex_groups[g.group].name for v in mesh.data.vertices for g in v.groups if g.weight > 0}
            matches = [r for r in rigs if used.intersection(b.name for b in r.data.bones if b.use_deform)]
            if len(matches) > 1:
                raise Refused('Mesh '+mesh.name+' has weights matching multiple armatures but no explicit armature binding. Bind it to its intended rig before importing.')
            bound.update(matches)
        owners[mesh.name] = sorted(r.name for r in bound)
        active.update(bound)
    selected = sorted(active, key=lambda r: r.name)
    merged = []
    if len(selected) > 1:
        primary = selected[0]
        def equivalent(other):
            if set(primary.data.bones.keys()) != set(other.data.bones.keys()):
                return False
            for a in primary.data.bones:
                b = other.data.bones[a.name]
                if (a.parent.name if a.parent else None) != (b.parent.name if b.parent else None) or a.use_deform != b.use_deform:
                    return False
                if not np.allclose(np.asarray(primary.matrix_world @ a.matrix_local),
                                   np.asarray(other.matrix_world @ b.matrix_local), rtol=1e-7, atol=1e-6):
                    return False
            return True
        if not all(equivalent(r) for r in selected[1:]):
            return resolve_modular_rigs(meshes, rigs, selected, owners, reports, rest_rig_controls)
        merged = [r.name for r in selected[1:]]
        for mesh in meshes:
            world = mesh.matrix_world.copy()
            for m in mesh.modifiers:
                if m.type == 'ARMATURE' and m.object in active:
                    m.object = primary
            if mesh.parent in active:
                mesh.parent = primary
                mesh.matrix_world = world
        selected = [primary]
    ignored = [r.name for r in rigs if r not in active]
    if reports is not None:
        reports.append({'policy':'render-bound-source-rig-v1','selected_armatures':[r.name for r in selected],
            'ignored_armatures':sorted(ignored),'equivalent_armatures':merged,'mesh_bindings':owners,
            'rigid_body_meshes':0,'joint_empties':0,'objects':[],
            'warning':'Resolved character rigs from mesh bindings; ignored '+str(len(ignored))+
                      ' unused armatures and combined '+str(len(merged))+' equivalent rest rigs. All character meshes are retained.'})
    return selected

def import_source(path,clear=True,allow_shape_keys=False,helper_reports=None,scene=None,weapon_model=False,correction=False):
    if clear:bpy.ops.wm.read_factory_settings(use_empty=True)
    prior=set(bpy.context.scene.objects)
    known=material_textures.known_materials(bpy)
    suffix=Path(path).suffix.lower()
    if suffix in {'.glb','.gltf'}:
        properties = bpy.ops.import_scene.gltf.get_rna_type().properties
        optional = {'disable_bone_shape': True} if 'disable_bone_shape' in properties else {}
        staged_images.load(bpy, path, lambda: bpy.ops.import_scene.gltf(filepath=path, merge_vertices=False, **optional))
    elif suffix=='.fbx':
        staged_images.load(bpy, path, lambda: bpy.ops.import_scene.fbx(filepath=path, use_anim=False, automatic_bone_orientation=False))
    elif suffix=='.blend':
        # Both packed source snapshots and workspace corrections disable scripts.
        if clear:
            bpy.ops.wm.open_mainfile(filepath=path, load_ui=False, use_scripts=False)
            prior=set();known=set()
        else:
            # Append the single source scene as local data; use only its actual
            # objects (not unrelated orphan datablocks). No UI or scripts run.
            # The intake snapshot already checked the scene and packed images.
            with bpy.data.libraries.load(path,link=False) as (available,loaded):
                if len(available.scenes)!=1:
                    raise Refused('The fitted clothing Blender file must contain one scene.')
                loaded.scenes=list(available.scenes)
            imported_scene=loaded.scenes[0]
            for obj in list(imported_scene.objects):
                bpy.context.scene.collection.objects.link(obj)
            bpy.data.scenes.remove(imported_scene)
            # Blender 5.2 defers evaluation of appended object transforms.
            # Resolve them before reading world-space geometry or reparenting.
            bpy.context.view_layer.update()
        if uses_linked_libraries(bpy):
            raise Refused('This Blender file uses linked libraries. In a separate source copy, make the character and materials local, then import again.')
    else: raise ValueError('Unsupported format. The experimental bridge accepts GLB/glTF or FBX; native import validation is still required.')
    # A material's import format, kept on it while a surface switch needs it (material_textures);
    # a correction's prepared .blend keeps the marks of the preparation it corrects.
    if correction:material_textures.mark_earlier(bpy)
    else:material_textures.mark_import(bpy,known,suffix)
    if bpy.context.object and bpy.context.object.mode != 'OBJECT':
        bpy.ops.object.mode_set(mode='OBJECT')
    imported=[o for o in bpy.context.scene.objects if o not in prior]
    if clear:
        record_skeleton_signs(imported,weapon_model)
        MORPH_PANELS.clear()
        MORPH_PANELS.update({obj.as_pointer():panels for obj,panels in morph_panels(imported).items()})
    physics_helpers = mmd_helpers(imported)
    if helper_reports is not None and physics_helpers:
        helper_reports.append(helper_receipt(physics_helpers))
    # Keep the character; set aside cameras, lights, hidden alternates, other
    # characters and scenery; repair modifiers, transforms and missing weights.
    # Only this temporary in-memory scene changes, never the user's file.
    meshes,rigs=isolate(bpy,imported,scene,allow_shape_keys,helper_reports,
                        select_source_rig if clear else None,physics_helpers,rig_logic=clear,weapon_model=weapon_model)
    if clear:
        receipt=last_receipt()
        if helper_reports is not None and receipt and receipt['warning']:
            helper_reports.append({'policy':receipt['policy'],'warning':receipt['warning'],'objects':[],
                                   'rigid_body_meshes':0,'joint_empties':0})
    else:
        rigs=[o for o in imported if o.type=='ARMATURE']
        rigs=select_source_rig(meshes,rigs,helper_reports)
    if sum(len(o.data.vertices) for o in meshes)>5_000_000:
        raise Refused('Preparation is limited to five million imported vertices; use Prepared mode for larger validated assets.')
    if clear:
        append_saved_notice(meshes,rigs,helper_reports)
    for mesh in meshes:
        if not allow_shape_keys and mesh.data.shape_keys and len(mesh.data.shape_keys.key_blocks)>1:
            raise Refused('This model has shape keys and no choice for them. On Prepare model, open the Shape keys tab and choose Keep the saved shape (static), Use the base shape (static) or Choose an expression (static), then click Prepare model again. Preparation stopped without dropping shape keys.')
        if len([m for m in mesh.modifiers if m.type=='ARMATURE'])>1:
            raise Refused('Multiple armature modifiers are unsupported: '+mesh.name)
        if mesh.matrix_world.to_3x3().determinant()<=0:
            raise Refused('Mirrored/singular object transform: apply transforms in a source copy first.')
    if len(rigs) == 1:
        normalize_source_rig(rigs[0], meshes, helper_reports)
    return meshes,rigs


def import_garment(path,meshes,rigs,helper_reports=None):
    prior=set(bpy.context.scene.objects)
    added,garment_rigs=import_source(path,clear=False,helper_reports=helper_reports)
    garment_helpers=mmd_helpers([obj for obj in bpy.context.scene.objects if obj not in prior])
    for obj in added:
        for modifier in obj.modifiers:
            if modifier.type=='ARMATURE' and modifier.object is not None and modifier.object not in garment_rigs:
                raise Refused('Clothing references an armature outside its imported scene. Include its matching rest rig in the clothing source: '+obj.name)
    if sum(len(o.data.vertices) for o in meshes+added)>5_000_000:
        raise Refused('Character and clothing together exceed the five million preparation vertex limit.')
    if rigs:
        source_info=describe(meshes,rigs)
        garment_info=describe(added,garment_rigs)
        validate_garment_binding(source_info['bones'],garment_info['bones'],garment_info['weighted_bones'])
        for obj in added:
            if any(not row for row in skin_rows(obj,skin_group_names([obj],garment_rigs)[0])):
                raise Refused('Clothing has unweighted vertices: '+obj.name+
                                 '. Weight the fitted garment to the same source rig in Blender before importing.')
            world=obj.matrix_world.copy()
            obj.parent=rigs[0];obj.matrix_world=world
            modifiers=[modifier for modifier in obj.modifiers if modifier.type=='ARMATURE']
            modifier=modifiers[0] if modifiers else obj.modifiers.new('Character clothing','ARMATURE')
            modifier.object=rigs[0]
        remove_workspace_helpers(bpy,garment_helpers)
        for rig in garment_rigs:bpy.data.objects.remove(rig,do_unlink=True)
    elif garment_rigs:
        raise Refused('The character is unrigged but clothing has an armature. Use an unrigged fitted garment for automatic weighting, or import a rigged character with its matching weighted garment.')
    return meshes+added,rigs


def skin_group_names(meshes,rigs):
    """Blender skin groups must name deform bones, not arbitrary mesh metadata."""
    deform={bone.name for rig in rigs for bone in rig.data.bones if bone.use_deform}
    return deform,sorted(mx.used_group_names(meshes)-deform)


def skin_rows(obj,deform):
    return mx.group_rows(obj,deform)


def foot_turn(meshes,rows_by_mesh,source,target,target_matrices,source_roles,target_roles,mapping,unit_scale):
    """Model fitting -> Turn the feet toward the hero's: per side, the hero's
    toe-out (its ankle bone -> the ankle's child named ball or toe) and the
    model's (the sole of the vertices whose strongest bone is matched to the
    hero's ankle), and the turn retarget.foot_turn_record gives them."""
    children={}
    for b in target:children.setdefault(b.get('parent'),[]).append(b['name'])
    sp=lambda n:np.array(source[n].translation,dtype=float)
    tp=lambda n:np.array(target_matrices[n].translation,dtype=float)
    columns=[]
    for obj in meshes:
        vindex,names,ws=mx.flat_rows(rows_by_mesh[obj.name])
        if not len(names):continue
        # Each vertex's strongest bone (the first of equal weights), in bulk.
        order=np.lexsort((np.arange(len(ws)),-ws,vindex))
        first=order[np.r_[True,vindex[order][1:]!=vindex[order][:-1]]]
        columns.append((world_points(obj)*unit_scale,vindex[first],[names[i] for i in first]))
    sides={}
    for side in 'LR':
        hero_ankle=target_roles.get('foot_'+side);model_ankle=source_roles.get('foot_'+side)
        if not hero_ankle or not model_ankle:continue
        balls=[c for c in children.get(hero_ankle,[]) if 'ball' in c.lower() or 'toe' in c.lower()]
        if not balls:
            sides[side]={'reason':'no_hero_toe_bone'};continue
        hero=hero_toe_out(tp(hero_ankle),tp(balls[0]),tp(target_roles['thigh_L']),tp(target_roles['thigh_R']),side)
        foot_bones={n for n,dest in mapping.items() if dest==hero_ankle}
        points=[world[vertices[np.fromiter((n in foot_bones for n in strongest),dtype=bool,count=len(strongest))]]
                for world,vertices,strongest in columns]
        points=np.concatenate(points) if points else np.zeros((0,3))
        model,foot,sole,reason=sole_toe_out(points,sp(model_ankle),sp(source_roles['thigh_L']),sp(source_roles['thigh_R']),side)
        sides[side]={'hero_bone':balls[0],'hero_toe_out':hero,'model_toe_out':model,'foot_vertices':foot,'sole_vertices':sole,'reason':reason}
    return foot_turn_record(sides)


FOOT_SKIPPED={'no_foot':'no foot role','no_hero_toe_bone':'the hero has no toe bone',
              'too_few_sole_vertices':'too few sole vertices to measure','not_measured':'not measured',
              'turn_too_large':'the turn would be over 45°','turn_too_small':'already within half a degree'}


def foot_turn_note(record):
    """The Turn the feet toward the hero's line, or None when there is nothing to say."""
    sides=record.get('sides') or {}
    turned=[f"{'left' if s=='L' else 'right'} {e['turn_degrees']:.1f}°" for s,e in sides.items() if e.get('applied')]
    left=[f"{'left' if s=='L' else 'right'} ({FOOT_SKIPPED.get(e.get('skipped'),e.get('skipped'))})" for s,e in sides.items()
          if not e.get('applied') and e.get('skipped')!='turn_too_small']
    if not turned and not left:return None
    line=("Feet turned toward the hero's foot direction ("+', '.join(turned)+')' if turned else "Feet not turned toward the hero's")
    if left:line+=('; not turned: ' if turned else ': ')+', '.join(left)
    return line+'.'


def non_skin_notice(names):
    return ('Excluded non-deforming vertex groups from skeletal mapping and skin weights: '+', '.join(names)+
            '. These groups do not drive deform bones; the original source file is unchanged.')


def rest_rig_controls(rig, meshes):
    """Qualify pose-only authoring controls for the existing rest-data export.

    This exporter does not request pose baking. Conversion reads data.bones
    and mesh.data directly and replaces the source armature, so pose controls
    are not exported. Controls that would move the armature object or its rest
    data are baked into the temporary scene (never the user's file): the
    current object placement is kept and the controls are dropped.
    """
    baked=[]
    if rig.constraints:
        world=rig.matrix_world.copy()
        for constraint in list(rig.constraints):
            rig.constraints.remove(constraint)
        rig.matrix_world=world
        baked.append('armature object constraints')
    if rig.data.animation_data and rig.data.animation_data.drivers:
        rig.data.animation_data_clear()
        baked.append('armature data drivers')
    drivers=list(rig.animation_data.drivers) if rig.animation_data else []
    quoted=r'"(?:[^"\\]|\\.)*"'
    pose=re.compile(r'^pose\.bones\[('+quoted+r')\]\.(.+)$')
    transform={'location','rotation_euler','rotation_quaternion','rotation_axis_angle','scale',
               'custom_shape_scale_xyz','custom_shape_translation','custom_shape_rotation_euler'}
    constraint=re.compile(r'^constraints\[('+quoted+r')\]\.[A-Za-z_][A-Za-z_0-9]*$')
    pose_drivers=0
    for driver in drivers:
        # Read the path before removing the F-curve: a removed driver's data is
        # freed, and reading it afterwards crashed Blender (object-level drivers).
        path=driver.data_path
        match=pose.fullmatch(path)
        if not match or (match[2] not in transform and not constraint.fullmatch(match[2])):
            world=rig.matrix_world.copy()
            rig.animation_data.drivers.remove(driver)
            rig.matrix_world=world
            baked.append('object driver '+path)
            continue
        pose_drivers+=1
    constraints=sum(len(b.constraints) for b in rig.pose.bones)
    return {'policy':'pose-only-rest-rig-v1','pose_drivers':pose_drivers,'pose_constraints':constraints,
            'rest_bones_and_raw_geometry':True,'source_animation_baked':False,'pose_controls_exported':False,
            'baked_object_controls':baked}


def append_link(rig, bone):
    """The bone whose rotation this bone takes, and how much of it, or None.

    An MMD rig imported by MMD Tools stores the PMX "append rotation" as a
    TRANSFORM constraint named mmd_additional_rotation (rotation to rotation)
    whose target is a _shadow_ helper that copies a _dummy_ helper parented to
    the copied bone; some links target the copied bone directly. Ratio =
    to_max_x_rot / from_max_x_rot (times the constraint's influence). Read from
    the scene alone, so the add-on is not needed. Links that also move the bone
    (mmd_additional_location) and muted links are left out.
    """
    pose=rig.pose.bones.get(bone)
    if pose is None or any(c.name=='mmd_additional_location' for c in pose.constraints):return None
    con=next((c for c in pose.constraints if c.type=='TRANSFORM' and c.name=='mmd_additional_rotation'
              and c.map_from=='ROTATION' and c.map_to=='ROTATION' and c.target==rig and not c.mute), None)
    if con is None or abs(con.from_max_x_rot)<=1e-9:return None
    current=rig.pose.bones.get(con.subtarget);seen=set()
    while current is not None and current.name not in seen:
        seen.add(current.name)
        copy=next((c for c in current.constraints if c.type=='COPY_TRANSFORMS' and c.target==rig and not c.mute), None)
        if copy is None:break
        current=rig.pose.bones.get(copy.subtarget)
    if current is None:return None
    source=current.parent.name if current.name.startswith('_dummy_') and current.parent else current.name
    if source==bone:return None
    return {'from':source,'ratio':round(con.to_max_x_rot/con.from_max_x_rot*con.influence,6)}


def describe(meshes,rigs,weapon_model=False):
    bones=[]
    if rigs:
        rig=rigs[0]
        physics = physics_bone_bindings(bpy.context.scene.objects, rig)
        controls=rest_rig_controls(rig,meshes)
        for b in rig.data.bones:
            world=rig.matrix_world@b.matrix_local
            bones.append({'name':b.name,'parent':b.parent.name if b.parent else None,'position':list(world.translation),
                          'matrix':matrix_list(world),'deform':b.use_deform})
            if b.name in physics: bones[-1]['physics'] = physics[b.name]
            # Leg bones that take a leg joint's whole rotation are parallel leg joints (leg_chains).
            link=append_link(rig,b.name)
            if link: bones[-1]['append'] = link
    deform,ignored=skin_group_names(meshes,rigs)
    used=set();skin={};chunks=[]
    for o in meshes:
        wp=world_points(o);chunks.append(wp)
        names={g.index:g.name for g in o.vertex_groups}
        index,groups,ws=mx.flat_raw_groups(o)
        order=np.argsort(groups,kind='stable')
        for part in np.split(order,np.flatnonzero(np.diff(groups[order]))+1) if len(order) else ():
            name=names.get(int(groups[part[0]]))
            if name not in deform:continue
            used.add(name)
            pts=wp[index[part]];weight=ws[part]
            row=skin.setdefault(name,{'vertices':0,'weight_sum':0.,'sum':np.zeros(3),'lo':pts[0].copy(),'hi':pts[0].copy()})
            row['vertices']+=len(pts);row['weight_sum']+=float(weight.sum());row['sum']+=(pts*weight[:,None]).sum(axis=0)
            row['lo']=np.minimum(row['lo'],pts.min(axis=0));row['hi']=np.maximum(row['hi'],pts.max(axis=0))
    p=np.concatenate(chunks) if chunks else np.zeros((0,3));points=p
    for bone in bones:
        if bone['name'] in skin:
            row=skin[bone['name']]
            bone['skin']={'vertices':row['vertices'],'weight_sum':row['weight_sum'],
                          'centroid':(row['sum']/row['weight_sum']).tolist(),'bounds':[row['lo'].tolist(),row['hi'].tolist()]}
    result={'armatures':len(rigs),'bones':bones,'vertices':len(points), 'bounds':[p.min(axis=0).tolist(),p.max(axis=0).tolist()],
            'meshes':[{'name':o.name,'vertices':len(o.data.vertices),'polygons':len(o.data.polygons),
                       'materials':[s.material.name if s.material else '(empty)' for s in o.material_slots],
                       'disconnected_components':component_count(len(o.data.vertices),mx.edges(o.data).tolist())} for o in meshes],
            'morphs':[{'name':o.name+'/'+key.name,'mesh':o.name,'shape':key.name,
                       **({'panel':MORPH_PANELS[o.as_pointer()][key.name]} if key.name in MORPH_PANELS.get(o.as_pointer(),{}) else {})}
                      for o in meshes if o.data.shape_keys for key in list(o.data.shape_keys.key_blocks)[1:]],
            'weighted_bones':sorted(used),'suggested_mode':'rigged_humanoid' if rigs else 'unrigged_humanoid'}
    if ignored:result['warnings']=[non_skin_notice(ignored)]
    if rigs:
        result['rest_rig_controls']=controls
        if controls.get('baked_object_controls'):
            result.setdefault('warnings',[]).append('Kept the armature at its current placement and dropped controls that would move it: '+
                ', '.join(controls['baked_object_controls'][:6])+'. The source file is unchanged.')
        if controls['pose_drivers'] or controls['pose_constraints']:
            result.setdefault('warnings',[]).append('Imported the source rest skeleton and undeformed geometry. '+
                str(controls['pose_drivers'])+' pose drivers and '+str(controls['pose_constraints'])+
                ' pose constraints are authoring controls and will not be exported. Source animation is not transferred; inspect the converted rest pose.')
    receipt=last_receipt()
    if receipt:
        result['scene']=receipt
    if bones:
        recovered = normalize_source_rig(rigs[0], meshes)
        hints = recovered['roles'] if recovered else {}
        if recovered:
            for bone in bones:
                bone['parent'] = recovered['parents'].get(bone['name'], bone['parent'])
            result['rest_rig_recovery'] = recovered
        for bone in bones:
            for role,name in hints.items():
                if name == bone['name']:
                    bone['humanoid_role_hint'] = role
        result['humanoid']=identify(bones,hints)
    else:
        try:result['humanoid']=estimate_landmarks(points)
        except ValueError as ex:result['humanoid']={'status':'Unsupported','errors':[str(ex)]}
    if len(p):
        height=float(p[:,2].max()-p[:,2].min()) or 1.
        # A gun inside a body mesh is looked for below the hands: the hand roles
        # found here and bones holding finger chains (the native review keeps
        # only guns below its own hand roles).
        roles=(result['humanoid'].get('roles') or {}) if bones else {}
        hands=[roles[h] for h in ('hand_R','hand_L') if roles.get(h)]
        if rigs:hands+=[h for h in weapon_fit.finger_holders(rigs[0]) if h not in hands]
        result['weapons']=weapon_fit.candidates(meshes,rigs,height,weapon_model,hands)
    return result


def make_rig(target, fitted=None, fitted_tails=None):
    data=bpy.data.armatures.new('Deadlock target');obj=bpy.data.objects.new('Deadlock target',data)
    bpy.context.collection.objects.link(obj);bpy.context.view_layer.objects.active=obj;obj.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    for b in target:
        # EditBone strips scale. Its display frame deliberately keeps the exact
        # scaled world joint position; canonical T*R*S binds are stored separately.
        eb=data.edit_bones.new(b['name']);mat=Matrix(rigid_display_matrix(b['matrix']).tolist())
        # A fresh EditBone has zero length. Assigning its matrix before a tail
        # exists silently loses the requested orientation in Blender.
        eb.head=(0.,0.,0.);eb.tail=(0.,max(.01,float(b.get('length',1))),0.)
        eb.matrix=mat
        if fitted and b['name'] in fitted:eb.head=Vector(fitted[b['name']]);eb.tail=eb.head+mat.to_3x3()@Vector((0,eb.length,0))
        eb.use_deform=b.get('deform',True)
    for b in target:
        if b.get('parent'):data.edit_bones[b['name']].parent=data.edit_bones[b['parent']]
    if fitted:
        for b in target:
            children=[c for c in target if c.get('parent')==b['name'] and c['name'] in fitted]
            if children:
                tail=Vector(fitted[children[0]['name']]);bone=data.edit_bones[b['name']]
                if (tail-bone.head).length>.001:bone.tail=tail
    if fitted_tails:
        for name, tail in fitted_tails.items():
            data.edit_bones[name].tail = Vector(tail)
    bpy.ops.object.mode_set(mode='OBJECT');obj.select_set(False)
    return obj


def auto_weight(meshes,target,roles,landmarks):
    if set(roles)!=set(landmarks):raise ValueError('Confirm every target role and anatomical landmark before auto-weighting.')
    fitted={roles[r]:landmarks[r] for r in roles}
    byname={b['name']:b for b in target}
    target_height = (Vector(byname[roles['head']]['position']) - Vector(byname[roles['pelvis']]['position'])).length
    fitted_height = (Vector(landmarks['head']) - Vector(landmarks['pelvis'])).length
    if min(target_height, fitted_height) <= 1e-8: raise ValueError('Invalid fitted humanoid height.')
    fit_scale = fitted_height / target_height
    frames = anatomical_frames(fitted, roles)
    tails = {}
    for role, name in roles.items():
        if role in NEXT:
            tails[name] = landmarks[NEXT[role]]
        else:
            previous = 'neck' if role == 'head' else ('forearm_' if role.startswith('hand_') else 'shin_') + role[-1]
            fraction = .6 if role == 'head' else .35 if role.startswith('hand_') else .3
            length = (Vector(landmarks[role]) - Vector(landmarks[previous])).length * fraction
            tails[name] = (np.asarray(landmarks[role]) + frames[role][:3, 1] * length).tolist()
    # Non-primary controls follow their closest fitted ancestor, never become new generic bones.
    pending=list(target)
    while pending:
        progress=False
        for b in pending[:]:
            parent=b.get('parent')
            if b['name'] in fitted or parent is None or parent in fitted:
                if b['name'] not in fitted:
                    p=Vector(b['position']) * fit_scale
                    if parent:p=Vector(fitted[parent])+(Vector(b['position'])-Vector(byname[parent]['position']))*fit_scale
                    fitted[b['name']]=list(p)
                pending.remove(b);progress=True
        if not progress:raise ValueError('Invalid target hierarchy.')
    weighted=[dict(b,deform=b['name'] in roles.values(), length=float(b.get('length',1))*fit_scale) for b in target]
    rig=make_rig(weighted,fitted,tails)
    for obj in meshes:
        obj.vertex_groups.clear()
        bpy.ops.object.select_all(action='DESELECT');obj.select_set(True);rig.select_set(True)
        bpy.context.view_layer.objects.active=rig
        bpy.ops.object.parent_set(type='ARMATURE_AUTO',keep_transform=True)
    return rig



def import_props(job, meshes):
    """Attach local prop geometry with the exact canonical scaled target bind."""
    from rigid_props import attach_mesh
    exported=[];materials={};warnings=[]
    for index,prop in enumerate(job.get('props',[])):
        added,rigs=import_source(prop['source'],clear=False)
        if rigs:raise Refused('An attached prop must be a rigid mesh without an armature. Its vertices will follow the selected existing target bone.')
        if sum(len(o.data.vertices) for o in meshes+added)>5_000_000:
            raise Refused('Character and attached props exceed the five million preparation vertex limit.')
        for obj in added:
            if obj.parent and obj.parent.type=='ARMATURE':raise Refused('Attached props cannot reference another rig.')
            obj.name='prop_'+str(index+1).zfill(2)+'_'+obj.name
            sampled_uv_first(obj)
        mats,mat_paths,mw=texture_and_materials(added,Path(job['workspace'])/'textures',job['hero_root'])
        materials.update(mats);warnings+=mw
        for obj in added:
            triangulate_ngons(obj)
            mesh=obj.data
            normal_matrix=np.linalg.inv(np.asarray(obj.matrix_world.to_3x3())).T
            normals=mx.transformed_normals(mx.corner_normals(mesh),normal_matrix,'Invalid attached prop normal.',1e-12)
            raw={'name':obj.name,'positions':world_points(obj).tolist(),'normals':normals,'uvs':mx.uvs(mesh),
                 'colors':mx.colors(mesh,'prop color'),'faces':mx.faces(mesh,mx.material_paths(obj,mat_paths))}
            output=attach_mesh(raw,job['target'],prop)
            mx.set_positions(mesh,output['positions'])
            obj.parent=None;obj.matrix_parent_inverse=Matrix.Identity(4);obj.matrix_world=Matrix.Identity(4)
            obj.modifiers.clear();obj.vertex_groups.clear()
            group=obj.vertex_groups.new(name=prop['bone']);group.add(list(range(len(mesh.vertices))),1.,'REPLACE')
            if hasattr(mesh,'normals_split_custom_set'):mesh.normals_split_custom_set(output['normals'])
            if mesh.uv_layers:
                output['tangents']=mx.tangents(mesh)
            output['deformation']=[];exported.append(output)
        meshes.extend(added)
    return exported,materials,warnings


def floor_fit(fit_floor,maps,anchors,meshes,rows_by_mesh,source,parents,source_roles,unit_scale,leg_fit=None,extra=None,parallel=None,knees_from_joints=False):
    """Model fitting -> Feet on the floor: measure where the fitted soles stand
    (the 1st percentile height of the vertices mostly weighted to the feet,
    under the rest maps as fitted) and apply retarget.floor_corrections to every
    rest map and to the anchors the kept moving-part bones hang from, so they
    stay with their mesh. Leg joints' offsets (`leg_fit`) are measured again
    when the maps change. `extra` (rest maps of unweighted bones, never
    measured) gets the same correction. 'shins' (retarget.shin_corrections)
    scales each shin vertically about its knee and moves its foot by the
    sole's depth; `parallel` (source bone -> the leg joint bone it copies)
    puts a leg joint's parallel bones with it. A knee or ankle joint without
    skin of its own has no rest map in `maps`: 'shins' then skips and the
    receipt says why (`reason` 'no_knee' or 'no_ankle'), unless
    `knees_from_joints` (the app's switch, fitting::KNEES_FROM_JOINTS, off)
    takes that joint's own fitted place from `extra`. Returns the receipt."""
    children={}
    for name,parent in parents.items():
        if parent:children.setdefault(parent,[]).append(name)
    def subtree(roots):
        found=set();pending=[r for r in roots if r]
        while pending:
            name=pending.pop()
            if name not in found:
                found.add(name);pending.extend(children.get(name,[]))
        return found
    feet=subtree(source_roles.get('foot_'+s) for s in 'LR')
    legs=subtree(source_roles.get('thigh_'+s) for s in 'LR')
    audit={'policy':FLOOR_POLICY,'mode':fit_floor,'floor_inches':0.,'measured':False}
    if not feet or not legs:return audit
    heights=[]
    for obj in meshes:
        vindex,names,ws=mx.flat_rows(rows_by_mesh[obj.name])
        known=np.fromiter((n in maps for n in names),dtype=bool,count=len(names))
        vindex,ws=vindex[known],ws[known];names=[n for n,k in zip(names,known) if k]
        if not len(names):continue
        count=len(obj.data.vertices)
        total=np.bincount(vindex,weights=ws,minlength=count)
        on_feet=np.bincount(vindex,weights=ws*np.fromiter((n in feet for n in names),dtype=float,count=len(names)),minlength=count)
        if not (on_feet>=0.5*np.maximum(total,1e-12)).any():continue
        points=np.c_[world_points(obj)*unit_scale,np.ones(count)]
        rows=np.array([np.asarray(maps[n],dtype=float)[2] for n in names])
        share=ws/np.maximum(total[vindex],1e-12)
        z=np.bincount(vindex,weights=share*np.einsum('ij,ij->i',rows,points[vindex]),minlength=count)
        heights.extend(z[(total>0)&(on_feet>=0.5*total)].tolist())
    if len(heights)<4:return audit
    sole=float(np.percentile(heights,1))
    def joint(role):
        # Fitted height of the joint (an unweighted joint has no rest map: NaN).
        z=[(np.asarray(maps[source_roles[role+'_'+s]],dtype=float)@np.r_[np.asarray(source[source_roles[role+'_'+s]])[:3,3],1.])[2]
           for s in 'LR' if source_roles.get(role+'_'+s) in maps]
        return float(np.mean(z)) if z else float('nan')
    hip,ankle=joint('thigh'),joint('foot')
    inches=lambda v:round(v,3) if np.isfinite(v) else None
    below=None;roles=None;shift=0.
    if fit_floor=='shins':
        # Per side: the shin scaled vertically about its knee, the foot moved by the depth.
        every,leg=np.eye(4),np.eye(4)
        partners={}
        for other,joint_bone in (parallel or {}).items():partners.setdefault(joint_bone,[]).append(other)
        def side_tree(role,s):
            root=source_roles.get(role+'_'+s)
            return subtree([root]+partners.get(root,[])) if root else set()
        # A joint without skin of its own has no rest map in maps; with the
        # switch its own fitted place (extra, the rest maps of unweighted bones).
        joints=extra if knees_from_joints and extra is not None else {}
        def point(role,s):
            name=source_roles.get(role+'_'+s)
            table=maps if name in maps else joints if name in joints else None
            if table is None:return None
            return (np.asarray(table[name],dtype=float)@np.r_[np.asarray(source[name])[:3,3],1.])[:3]
        knees=[k for k in (point('shin',s) for s in 'LR') if k is not None]
        knee=float(np.mean([k[2] for k in knees])) if knees else float('nan')
        if not np.isfinite(ankle) and joints:
            ankles=[a for a in (point('foot',s) for s in 'LR') if a is not None]
            ankle=float(np.mean([a[2] for a in ankles])) if ankles else float('nan')
        # Why the shins could not be corrected: no knee (or ankle) joint found.
        if not knees:audit['reason']='no_knee'
        elif not np.isfinite(ankle):audit['reason']='no_ankle'
        scale,shift=shin_corrections(sole,knee,ankle)
        below={};roles={}
        if shift:
            for s in 'LR':
                k=point('shin',s)
                if k is None:continue
                shin_m=np.eye(4);shin_m[2,2]=scale;shin_m[2,3]=k[2]*(1.-scale)
                foot_m=np.eye(4);foot_m[2,3]=shift
                foot_set=side_tree('foot',s)
                for name in side_tree('shin',s):below[name]=foot_m if name in foot_set else shin_m
                roles['shin_'+s]=shin_m;roles['foot_'+s]=foot_m
        if below:
            audit.update(knee_inches=round(knee,3),shin_inches_before=round(knee-ankle,3),shin_inches_after=round(knee-ankle-shift,3),
                         shoe_inches_before=round(ankle-sole,3),shoe_inches_after=round(ankle-sole,3))
        else:scale,shift=1.,0.
        applied=bool(below)
    else:
        every,leg,scale=floor_corrections(fit_floor,sole,hip)
        applied=not (np.array_equal(every,np.eye(4)) and np.array_equal(leg,np.eye(4)))
    def corrected(name,matrix):
        m=np.asarray(matrix,dtype=float)
        if below is not None:return below[name]@m if name in below else m
        if name in legs:m=leg@m
        return every@m
    if applied:  # 'ankles' (and anything within tolerance) leaves every map untouched
        for table in (maps,anchors)+((extra,) if extra is not None else ()):
            for name in list(table):
                table[name]=corrected(name,table[name])
        leg_fit_after_floor(leg_fit,every,leg,roles)
    lift=float(every[2,3]) if below is None else float(shift)
    audit.update(measured=True,sole_inches=round(sole,3),hip_inches=inches(hip),ankle_inches=inches(ankle),
                 applied=bool(applied),vertical_scale=round(float(scale),4),lift_inches=round(lift,3))
    return audit

def size_used(audit):
    """The character's size as the fit left it, in percent of the automatic size: the
    chosen Character size times the scale of the Leg joints choice (or of a hero
    with extreme proportions)."""
    return f"{audit.get('body_scale',1.)*audit.get('character_size',100):.0f}%"


def sized_record(percent,rest,source,maps_audit,**fit):
    """The record of a Character size that is not the automatic one: the percent and
    `offset_inches`, which gives the place a point of the head, the torso or an own arm
    would have at the automatic size: its fitted place / size + offset (above the hips
    the fit is one even size about one point; None when that fit cannot be made).
    `rest` is retarget.rest_maps' bone arguments after the source."""
    size=percent/100.
    head=lambda audit:np.asarray(next(o['fitted_position'] for o in audit['joint_offsets'] if o['role']=='head'),dtype=float)
    automatic={}
    for name,matrix in source.items():
        automatic[name]=matrix.copy();automatic[name].translation=matrix.translation/size
    try:offset=(head(rest_maps(automatic,*rest,**fit)[1])-head(maps_audit)/size).tolist()
    except ValueError:offset=None
    return {'percent':percent,'offset_inches':offset}


def sized_after_lift(record,floor,target_matrices,target_roles):
    """`record` (sized_record) after Feet on the floor moved the whole character: the
    feet grow with the size about the hero's ankles, so at the automatic size the soles
    stood elsewhere and the move was another one."""
    if not record or record['offset_inches'] is None or floor.get('mode')!='lift' or not floor.get('measured'):return
    size=record['percent']/100.
    ankle=min(target_matrices[target_roles['foot_'+s]].translation.z for s in 'LR')
    sole=ankle-(ankle-floor['sole_inches'])/size
    moved=float(floor_corrections('lift',sole,float('nan'))[0][2,3])
    record['offset_inches'][2]+=moved-floor['lift_inches']/size


def leg_fit_intro(audit):
    """The first sentence of the Preserve source proportions note for the Leg joints choice."""
    mode=audit.get('mode','pelvis') if audit.get('applied') else 'pelvis'
    size=size_used(audit)
    # With another Character size the legs are not as long as the hero's; the size is in leg_fit_note.
    if mode=='scaled' and audit.get('character_size',100)!=100:mode='hips'
    return {'pelvis':'Source torso, head and leg proportions retained after overall scale and alignment. ',
            'hips':'Source torso, head and leg proportions retained; the body was placed by its hip joints. ',
            'scaled':f"Source proportions retained; the whole character was scaled to {size} so its legs are as long as the hero's. ",
            'scaled_joints':f"Source torso and head proportions retained at {size}; the hips, knees and ankles were put on the hero's joints, so the thighs and shins changed length. ",
            'joints':"Source torso and head proportions retained; the hips, knees and ankles were put on the hero's joints, so the thighs and shins changed length. "}[mode]


def kept_size_note(alignment):
    """Whether Leg joints or Character size scaled the whole character (the arm note then says so)."""
    leg=alignment.get('leg_joint_fit') or {}
    return (bool(leg.get('applied')) and leg.get('mode') in EVENLY_SCALED) or leg.get('character_size',100)!=100


def leg_fit_note(audit):
    """The measured Leg joints line, or None."""
    offsets=audit.get('joint_offsets_inches') or {}
    knees=[offsets[k] for k in ('knee_L','knee_R') if k in offsets]
    if not knees:return None
    note=''
    if audit.get('ignored_reason'):
        note='Leg joints is not used for this hero (its unusual proportions have their own fit). '
    gap=audit.get('knee_gap_at_90_degrees_inches') or 0.
    return (note+f"Leg joints: the knees sit {max(knees):.1f} in from the hero's knee joints"+
            (f' (about {gap:.1f} in of stretch in a 90° bend)' if gap>=.05 and max(knees)>=.05 else '')+
            f"; character size {size_used(audit)}.")


def finger_joint_note(audit):
    """The Put finger joints on the hero's line, or None when no joint moved."""
    hands=[h for h in (audit.get('hands') or {}).values() if h.get('joints')]
    if not hands:return None
    hand=max(hands,key=lambda h:h.get('largest_move_inches',0.))
    palm=(f"; palm {hand['model_palm_inches']:.1f} in to the hero's {hand['hero_palm_inches']:.1f} in"
          if 'model_palm_inches' in hand and 'hero_palm_inches' in hand else '')
    return f"Finger joints placed on the hero's finger joints (moved up to {hand['largest_move_inches']:.1f} in{palm})."


def floor_note(audit):
    """The warning for the Feet on the floor receipt, or None."""
    if not audit.get('measured'):return None
    sole=audit['sole_inches'];depth=abs(sole)
    where=f'{depth:.1f} in below the floor' if sole<0 else f'{depth:.1f} in above the floor'
    if audit['mode']=='ankles':
        if depth<0.5:return None
        return (f'The feet reach {where} (the hero\'s own soles stand at height 0): the fit lines up the ankles and these feet are '
                f'{"taller" if sole<0 else "shorter"} than the hero\'s. Fit & review → Feet → Feet on the floor can stand them on the floor.')
    if not audit.get('applied'):
        if depth<FLOOR_TOLERANCE:return None
        # Shorten the shins found no knee or ankle: the model's leg joints carry no skin of their own.
        if audit['mode']=='shins' and audit.get('reason')=='no_knee':
            return f'Feet on the floor: the feet reach {where}, but Shorten the shins found no knee: the model\'s knee joints carry no skin of their own.'
        if audit['mode']=='shins' and audit.get('reason')=='no_ankle':
            return f'Feet on the floor: the feet reach {where}, but Shorten the shins found no ankle: the model\'s ankle joints carry no skin of their own.'
        return f'Feet on the floor: the feet reach {where}, but they could not be corrected this way (the hips are too close to the floor).'
    done={'legs':f'the legs were {"shortened" if audit["vertical_scale"]<1 else "lengthened"} to {audit["vertical_scale"]*100:.0f}% below the hips',
          'lift':f'the whole character was moved {"up" if audit["lift_inches"]>0 else "down"} {abs(audit["lift_inches"]):.1f} in (the body and arms leave the hero\'s joints by that much)',
          'shins':f'the shins were {"shortened" if audit["vertical_scale"]<1 else "lengthened"} by {abs(audit["lift_inches"]):.1f} in (the hips and knees stay where they were) and the feet turn about the model\'s own ankles'}[audit['mode']]
    return f'Feet on the floor: the feet reached {where}; {done}. Check the walk and the ankles in game.'

def texture_notes(uv_first,shared):
    """Notes for UV maps put first and gun materials joined before export."""
    notes=[]
    if uv_first:notes.append(f'{len(uv_first)} object(s) use their textures with another UV map than the first one; that UV map is exported first so the textures line up in game.')
    for kept,folded in shared:notes.append(f'{len(folded)+1} gun materials use the same textures and became one material, {kept} ('+', '.join(folded[:4])+(' ...' if len(folded)>4 else '')+').')
    return notes


def prepare(job,meshes,rigs,blink_moves=None,mouth_moves=None):
    physics_helpers = mmd_helpers(bpy.context.scene.objects)
    mode=job['mode'];target=job['target'];options=job.get('options',{})
    weapon_plan=None if job.get('correction') else job.get('weapon')
    # A chosen gun inside a body mesh is first moved into an object of its own;
    # an object whose faces all went into the gun is gone (named in the receipt).
    meshes,emptied=weapon_fit.separate_bone_parts(bpy,meshes,rigs,weapon_plan)
    # Each hand's gun (a dual-wield hero has two); left-out guns are removed.
    meshes,gun_hands=weapon_fit.split_hands(bpy,meshes,weapon_plan)
    removed_hands=[hand for hand,_ in gun_hands if hand.get('action')=='remove']
    for hand,objects in gun_hands:
        if hand.get('action')=='remove':
            for obj in objects:bpy.data.objects.remove(obj,do_unlink=True)
    gun_hands=[(hand,objects) for hand,objects in gun_hands if hand.get('action')!='remove']
    weapon_meshes=[obj for _,objects in gun_hands for obj in objects]
    if not meshes:raise Refused('Only the gun is left after setting it aside. Choose the character objects in Scene objects.')
    # The game textures with the first UV map; gun parts that read the same
    # textures share one material (a baked gun is otherwise one per part colour).
    uv_first=[obj.name for obj in meshes+weapon_meshes if sampled_uv_first(obj)]
    shared=weapon_fit.share_materials(weapon_meshes)
    fit_mode=options.get('fit_mode','match_target')
    fit_arm_joints=options.get('fit_arm_joints',True)
    fit_finger_curl=options.get('fit_finger_curl',True)
    fit_finger_joints=options.get('fit_finger_joints',True)
    fit_foot_turn=options.get('fit_foot_turn',True)
    fit_leg_joints=options.get('fit_leg_joints','pelvis')
    # A way never chosen is the default (the app sends the way in use).
    fit_floor=options['fit_floor'] if 'fit_floor' in options else default_floor(fit_mode,fit_leg_joints,mode=='rigged_humanoid')
    arm_skinning=options.get('arm_skinning','source')
    if not isinstance(arm_skinning,str) or arm_skinning not in ARM_SKIN_MODES:
        raise ValueError('Choose a supported Arm skinning option before conversion.')
    if not isinstance(fit_arm_joints,bool):
        raise ValueError('Align arms to hero joints must be enabled or disabled.')
    if not isinstance(fit_finger_curl,bool):
        raise ValueError('Bend fingers like the hero must be enabled or disabled.')
    if not isinstance(fit_finger_joints,bool):
        raise ValueError("Put finger joints on the hero's must be enabled or disabled.")
    if not isinstance(fit_foot_turn,bool):
        raise ValueError("Turn the feet toward the hero's must be enabled or disabled.")
    # Keep the model's own arms (own_arms.rs): the arms are fitted as with Align
    # arms to hero joints off, and the arm bones are added after this worker.
    fit_own_arms=options.get('fit_own_arms',False)
    if not isinstance(fit_own_arms,bool):
        raise ValueError("Model fitting: the own-arms choice must be on or off.")
    if fit_own_arms:
        if fit_mode!='preserve_proportions':raise Refused(OWN_ARMS_NEEDS_PRESERVE)
        if mode!='rigged_humanoid':raise Refused(OWN_ARMS_NEEDS_RIG)
        fit_arm_joints=False
    if not isinstance(fit_mode,str) or fit_mode not in FIT_MODES:
        raise ValueError('Choose a supported Model fitting option before conversion.')
    if not isinstance(fit_floor,str) or fit_floor not in FLOOR_MODES:
        raise ValueError('Choose a supported Feet on the floor option in Model fitting before conversion.')
    if not isinstance(fit_leg_joints,str) or fit_leg_joints not in LEG_JOINT_MODES:
        raise ValueError('Choose a supported Leg joints option in Model fitting before conversion.')
    # Character size: a percent on top of the automatic size (1 where it is not used).
    size=character_size(options,fit_mode,bool(job.get('correction',False)))
    sized={'character_size':size/100.} if size!=100 else {}
    # Leg joints applies to Preserve source proportions only (Match hero proportions ignores it).
    on_joints=fit_mode=='preserve_proportions' and fit_leg_joints in LEGS_ON_HERO_JOINTS
    # A correction of a model version 0.14.6 prepared with Move the whole character up or
    # down keeps that choice: it has no floor step (below), so the choice moves nothing.
    if on_joints and fit_floor not in ON_JOINTS_FLOORS and not (job.get('correction',False) and fit_floor==EARLIER_ON_JOINTS_FLOOR):
        raise Refused(LEG_FLOOR_REFUSED)
    if fit_floor=='shins' and not on_joints:
        raise Refused(SHINS_NEEDS_JOINTS)
    if mode=='rigged_humanoid' and not rigs:raise Refused('No armature: switch to Unrigged Humanoid.')
    if mode=='unrigged_humanoid' and rigs:raise Refused('Armature found: switch to Rigged Humanoid.')
    if not options.get('reviewed'):raise ValueError('Confirm bone mapping/landmarks and orientation before preparation.')
    target_check=identify(target,options.get('target_roles'))
    if target_check['errors']:raise ValueError('Target hero needs humanoid role review: '+'; '.join(target_check['errors']))
    if mode=='unrigged_humanoid':
        points=[list(o.matrix_world@v.co) for o in meshes for v in o.data.vertices]
        estimate_landmarks(points) # unsupported geometry never bypassed just by checking a box
        rig=auto_weight(meshes,target,target_check['roles'],options['landmarks'])
        mapping={b['name']:b['name'] for b in target}
    else:
        rig=rigs[0];mapping=dict(options['mapping'])
        source_info=describe(meshes,[rig])
        source_check=identify(source_info['bones'],options.get('source_roles'))
        if source_check['errors']:raise ValueError('Source skeleton needs review: '+'; '.join(source_check['errors']))
        # Prevent a user mapping left arm to right foot while satisfying names alone.
        for role,name in source_check['roles'].items():
            if mapping.get(name)!=target_check['roles'][role]:raise ValueError('Mapping contradicts reviewed humanoid role: '+role)
    correction_bind = None
    if job.get('correction', False):
        restored, correction_bind = load_correction_bind(rig, target)
        source = {name: Matrix(matrix.tolist()) for name, matrix in restored.items()}
    else:
        source={b.name:rig.matrix_world@b.matrix_local for b in rig.data.bones}
    target_matrices={b['name']:Matrix(b['matrix']) for b in target}
    source_roles = target_check['roles'] if mode=='unrigged_humanoid' else source_check['roles']
    target_roles = target_check['roles']
    source_height=source[source_roles['head']].translation.z-min(source[source_roles['foot_L']].translation.z,source[source_roles['foot_R']].translation.z)
    target_height=target_matrices[target_roles['head']].translation.z-min(target_matrices[target_roles['foot_L']].translation.z,target_matrices[target_roles['foot_R']].translation.z)
    if min(source_height,target_height)<=1e-8:raise ValueError('Invalid upright height for unit normalization.')
    # The model's own size: its head joint as high above its ankles as the hero's, times Character size.
    unit_scale=target_height/source_height*(size/100.)
    if correction_bind is None:
        # Existing foreign-source unit conversion only. A prepared correction's
        # exact target bind is reconstructed from metadata and never normalized.
        for name,matrix in source.items():
            scales=matrix.to_scale()
            if min(scales)<=0 or max(scales)/min(scales)>1.0001:raise Refused('Nonuniform source bone scale requires manual preparation: '+name)
            normalized=matrix.to_quaternion().to_matrix().to_4x4()
            normalized.translation=matrix.translation*unit_scale
            source[name]=normalized
    deform,ignored=skin_group_names(meshes,[rig])
    rows_by_mesh={obj.name:skin_rows(obj,deform) for obj in meshes}
    weighted_names = {name for rows in rows_by_mesh.values() for row in rows for name,_ in row}
    # Turn the feet toward the hero's: measured before kept moving parts leave
    # the mapping, and given to every rest_maps call below. Corrections keep
    # their exact prepared bind.
    feet=(foot_turn(meshes,rows_by_mesh,source,target,target_matrices,source_roles,target_roles,mapping,unit_scale)
          if foot_turn_applies(fit_foot_turn,fit_mode,mode=='rigged_humanoid') and not job.get('correction',False) else None)
    following =dict(options.get('mapping_anchors',{})) if not job.get('correction',False) else {}
    # Face follows the hero (off unless chosen): the model's bones mapped onto
    # the hero's face bones keep the head's place in the fit.
    face=({n for n,d in mapping.items() if d in HERO_FACE_BONES} if options.get('face_follows_hero') is True and not job.get('correction',False) else set())
    face_fit={'face_bones':face} if face else {}
    parents = {b['name']:b.get('parent') for b in source_info['bones']} if mode == 'rigged_humanoid' else {b.name:b.parent.name if b.parent else None for b in rig.data.bones}
    kept = None
    kept_parents = parents
    if options.get('preserve_physics_bones') and mode != 'rigged_humanoid':
        raise ValueError('Keeping existing physics bones requires an already rigged source.')
    # Charm groups on a fitted gun, with the hand plan that carries them.
    gun_groups = {}
    if mode == 'rigged_humanoid' and not job.get('correction', False):
        # Charms hanging from the gun are found as at inspection: by the gun-bone
        # marks of the inspection and with the gun objects' own weights.
        for bone in source_info['bones']:
            if bone['name'] in (job.get('gun_bones') or {}):
                bone['weapon'] = list(job['gun_bones'][bone['name']])
        gun_weighted = {name for obj in weapon_meshes for row in skin_rows(obj, deform) for name, _ in row}
        # The wider detection and drape fans follow the app's switches: absent from the job means off.
        kept = secondary_selection(options, source_info['bones'], weighted_names | gun_weighted, source_roles, target_roles, target, weapon_plan, job.get('chest_anchor'),
                                   bool(job.get('wider_detection', False)), bool(job.get('drape_fans', False)))
        # Kept bones hang from their parents in the kept chain: a drape fan's joints as one chain
        # (secondary_bones.drape_fans); every other step keeps the model's own parents.
        if kept and job.get('drape_fans', False):
            kept_parents = {**parents, **drape_fans(source_info['bones'], weighted_names | gun_weighted, source_roles)}
        if kept:
            for hand, _ in gun_hands:
                # A copied gun's charms stay with the original gun.
                if hand.get('action') != 'replace' or hand.get('copy'):
                    continue
                hand_id = '+'.join(hand['objects'])
                for group in kept['groups']:
                    if secondary_on_gun(group['root'], source_info['bones'], source_roles, hand_id):
                        gun_groups[group['root']] = hand
    anchor_transforms = {}
    source_bones = source_info['bones'] if mode == 'rigged_humanoid' else None
    if kept:
        for group in kept['groups']:
            anchor, destination = group['source_anchor'], group['target_anchor']
            if group['root'] not in gun_groups:
                anchor_transforms.update(rest_maps(source, target_matrices, {anchor: destination}, source_roles, target_roles, parents, fit_mode=fit_mode, source_bones=source_bones, target_bones=target, fit_arm_joints=fit_arm_joints, fit_finger_curl=fit_finger_curl, fit_leg_joints=fit_leg_joints, fit_finger_joints=fit_finger_joints, **sized, foot_turn=feet, own_arms=fit_own_arms)[0])
            for name in group['source_bones']:
                following.pop(name, None)
                mapping.pop(name, None)
    # Fingers beside the hero's one finger chain take its motion: nothing is lost.
    reviewed = {n: a for n, a in following.items() if n not in finger_siblings(following, parents, mapping)}
    if reviewed and options.get('follow_motion_reviewed') is not True:
        raise ValueError('Review body-following mappings and their loss of independent motion before preparation.')
    maps, alignment_audit = rest_maps(source, target_matrices,
                                      {n: d for n, d in mapping.items() if n in weighted_names}, source_roles, target_roles,
                                      parents, following, mapping, fit_mode=fit_mode, source_bones=source_bones, target_bones=target, fit_arm_joints=fit_arm_joints, fit_finger_curl=fit_finger_curl, fit_leg_joints=fit_leg_joints, fit_finger_joints=fit_finger_joints, **face_fit, **sized, foot_turn=feet, own_arms=fit_own_arms)
    if sized:
        alignment_audit['character_size']=sized_record(size,(target_matrices,{n:d for n,d in mapping.items() if n in weighted_names},source_roles,target_roles,parents,following,mapping),
                                                       source,alignment_audit,fit_mode=fit_mode,source_bones=source_bones,target_bones=target,fit_arm_joints=fit_arm_joints,fit_finger_curl=fit_finger_curl,
                                                       fit_leg_joints=fit_leg_joints,fit_finger_joints=fit_finger_joints, **face_fit, foot_turn=feet, own_arms=fit_own_arms)
    # A corrected scene stands on the hero's own skeleton, so its fit measures nothing:
    # it keeps the measurements (and the size) of the preparation it corrects.
    if job.get('correction',False) and job.get('corrected_leg_fit') and fit_mode=='preserve_proportions':
        alignment_audit['leg_joint_fit']=job['corrected_leg_fit']
    # With the model's own arms a hero with only short legs is fitted as an ordinary hero (rest_maps own_arms);
    # a long or uneven arm is refused (the application then fits the arms to the hero).
    if fit_own_arms and (alignment_audit.get('hero_fit') or {}).get('extremes'):raise Refused(OWN_ARMS_EXTREME_HERO)
    # Making clips from an animation needs this fit saved (animation_fit.py);
    # guarded, so a failure only leaves the fit file out.
    fit_extra=None
    if mode=='rigged_humanoid' and not job.get('correction',False):
        try:fit_extra=animation_fit.extra_maps(rest_maps,source,target_matrices,mapping,maps,source_roles,target_roles,parents,following,fit_mode=fit_mode,source_bones=source_bones,target_bones=target,fit_arm_joints=fit_arm_joints,fit_finger_curl=fit_finger_curl,fit_leg_joints=fit_leg_joints,fit_finger_joints=fit_finger_joints, **face_fit, **sized, foot_turn=feet, own_arms=fit_own_arms)
        except Exception:fit_extra=None
    # Corrections keep their exact prepared bind (no floor step).
    if not job.get('correction',False):
        alignment_audit['floor']=floor_fit(fit_floor,maps,anchor_transforms,meshes,rows_by_mesh,source,parents,source_roles,unit_scale,alignment_audit.get('leg_joint_fit'),fit_extra,alignment_audit.get('parallel_leg_joints'),
                                           knees_from_joints=bool(job.get('knees_from_joints',False)))
    if sized:sized_after_lift(alignment_audit.get('character_size'),alignment_audit['floor'],target_matrices,target_roles)
    if fit_extra is not None:
        try:animation_fit.write(job,rig,source,parents,source_roles,target_roles,mapping,following,maps,fit_extra,weighted_names,unit_scale,alignment_audit,target)
        except Exception:pass
    if kept:
        group_transforms = {}

        def gun_transform(hand):
            # Charms move with their fitted gun. The fit maps raw source points;
            # the source matrices here already carry the unit scale.
            transform = np.asarray(hand['matrix'], dtype=float).copy()
            transform[:3, :3] /= unit_scale
            return transform
        # Feet on the floor squashed or stretched a leg: kept parts on it stay
        # rigid (orthonormal bones) and follow their attachment point.
        floor_scaled = (alignment_audit.get('floor') or {}).get('vertical_scale', 1.) != 1.
        # Leg joints: kept parts take the body's even scale and, on a leg
        # scaled along its length only, stay rigid at that scale.
        leg_fit = alignment_audit.get('leg_joint_fit') or {}
        leg_fitted = fit_mode == 'preserve_proportions' and leg_fit.get('applied') and leg_fit.get('mode', 'pelvis') != 'pelvis'
        kept_scale = (float(np.linalg.norm(np.asarray(alignment_audit['body_alignment'], dtype=float)[:3, 0]))
                      if leg_fitted and leg_fit['mode'] in EVENLY_SCALED else 1.)
        for group in kept['groups']:
            if group['root'] in gun_groups:
                transform = gun_transform(gun_groups[group['root']])
            else:
                transform = anchor_transforms[group['source_anchor']]
                if (fit_mode == 'preserve_proportions' and (fit_arm_joints or leg_fitted)) or floor_scaled:
                    transform = rigid_attachment_map(transform, np.asarray(source[group['root']])[:3,3], kept_scale)
                # A long piece the chest carries instead of an arm keeps its own hang (cloak_rules.rs).
                if job.get('chest_anchor'):
                    transform = chest_carried_rest(group, transform, maps, source, source_roles, target_roles, kept_scale, kept_parents)
            group_transforms[group['root']] = transform
            for name in group['source_bones']:
                maps[name] = transform
                mapping[name] = kept['exported_bones'][name]
        # Flat sheets (sheets.rs) hang as cloth at rest instead of where their groups carry them.
        bone_transforms = None
        if job.get('sheets') and not job.get('correction'):
            bone_transforms, alignment_audit['sheet_rest'] = sheet_rest.drape(job['sheets'], source, maps, unit_scale)
            maps.update(bone_transforms)
        target = extend_target(target, source, kept_parents, kept, anchor_transforms, group_transforms, bone_transforms)
        target_matrices = {b['name']: Matrix(b['matrix']) for b in target}
    exported=[];totals=[];blink_receipts=[];mouth_receipts=[];eye_points={};warnings=['Secondary-motion geometry may require manual setup. Existing hero cloth preservation is unchanged.',
                               'Automatic pose probes do not establish artistic quality or in-game acceptance.']
    if mode=='rigged_humanoid':warnings.extend(source_info.get('warnings',[]))
    if fit_mode=='preserve_proportions':
        warnings.append(leg_fit_intro(alignment_audit.get('leg_joint_fit') or {})+
                        ('Arms fitted to the hero shoulder, elbow and wrist pivots while retaining limb width'+(' (at the character\'s size)' if kept_size_note(alignment_audit) else '')+'. Arm lengths can change. ' if fit_arm_joints else
                         'Arm lengths retained; source elbows and wrists can differ from hero animation pivots. ')+
                        'Check joint movement, weapon grip and clothing clearance in game.')
    if ignored:warnings.append(non_skin_notice(ignored))
    if reviewed:warnings.append(f'{len(reviewed)} source bones follow mapped body joints with their rest offsets preserved. Their independent source twist, corrective, facial or physics motion is not transferred.')
    if kept:warnings.append(f"Kept {len(kept['exported_bones'])} existing physics bones in {len(kept['groups'])} groups with their skin weights. This preserves independent rigging only; Source 2 simulation, gravity, spring motion and collisions are not generated.")
    legs=leg_fit_note(alignment_audit.get('leg_joint_fit') or {}) if fit_mode=='preserve_proportions' else None
    if legs:warnings.append(legs)
    floor=floor_note(alignment_audit.get('floor') or {})
    if floor:warnings.append(floor)
    warnings+=texture_notes(uv_first,shared)
    hero_fit=alignment_audit.get('hero_fit') or {}
    if hero_fit.get('extremes'):
        what={'arms':'a long or uneven arm','legs':'short legs'}
        percent=(alignment_audit.get('leg_joint_fit') or {}).get('character_size',100)
        hips="the hero's hips and shoulders" if percent==100 else f"{percent}% of the hero's hips and shoulders"
        warnings.append('This hero has unusual proportions ('+' and '.join(what[e] for e in hero_fit['extremes'])+
                        '). Preserve source proportions scaled the body to '+hips+', fitted the legs to the hero and spread the arm length over the whole arm. Some stretching or clipping can remain; check the arms in game.')
    finger_line=(finger_joint_note(alignment_audit.get('finger_joint_fit') or {})
                 if fit_mode=='preserve_proportions' and finger_joints_apply(fit_finger_joints,fit_arm_joints,fit_own_arms) else None)
    if finger_line:warnings.append(finger_line)
    feet_line=foot_turn_note(feet) if feet is not None else None
    if feet_line:warnings.append(feet_line)
    curl=alignment_audit.get('finger_curl') or {}
    if curl.get('segments'):warnings.append(f"Fingers bent to the hero's resting curl ({len(curl['segments'])} finger segments), so the hero's grip closes them around the gun.")
    if curl.get('skipped'):warnings.append('Finger segments not bent because they point far from their hero finger (check the finger mapping): '+', '.join(s['bone'] for s in curl['skipped'][:6])+'.')
    mats,mat_paths,mw=texture_and_materials(meshes+weapon_meshes,Path(job['workspace'])/'textures',job['hero_root']);warnings+=mw
    skin_plan = arm_skin_plan(target, target_roles, source_roles, mapping, alignment_audit.get('arm_deformation',{})) if arm_skinning=='smooth_twist' and not job.get('correction',False) else []
    arm_skin_audit={'policy':ARM_SKIN_POLICY,'mode':arm_skinning,'correction_weights_preserved':bool(job.get('correction',False)),
                   'segments':[{'role':s['role'],'twist_joints':[n for _,n in s['helpers']]} for s in skin_plan],'meshes':[]}
    # Thigh twist skinning follows the app's switch (fitting::THIGH_TWIST): absent from the job means off.
    thigh_plan = thigh_skin_plan(target, target_roles) if job.get('thigh_twist', False) and not job.get('correction',False) else []
    thigh_skin_audit={'policy':THIGH_POLICY,'segments':[{'role':s['role'],'twist_joints':s['helpers']} for s in thigh_plan],'meshes':[]}
    kept_skin=set(kept['exported_bones'])|set(kept['exported_bones'].values()) if kept else set()
    # Hip helper skinning follows the app's switch (fitting::HIP_HELPERS): absent from the job means off.
    hip_plan = (hip_helper_plan({n:tuple(m.translation) for n,m in source.items()},parents,mapping,source_roles,target_roles,kept_skin)
                if job.get('hip_helpers', False) and mode=='rigged_humanoid' and not job.get('correction',False) else {})
    # Helpers hung below a lower-body joint give all of their skin to the thigh (named in the receipt).
    hip_full=hip_helper_full(hip_plan,parents,source_roles)
    hip_skin_audit={'policy':HIP_POLICY,'helpers':dict(sorted(hip_plan.items())),'meshes':[],**({'full_share':sorted(hip_full)} if hip_full else {})}
    # Hip blend skinning follows the app's switch (fitting::HIP_BLEND): absent from the job means off.
    hip_blend = (hip_blend_plan(target,target_roles,source_roles,mapping)
                 if job.get('hip_blend', False) and mode=='rigged_humanoid' and not job.get('correction',False) else [])
    hip_blend_audit={'policy':HIP_BLEND_POLICY,'sides':[s['role'] for s in hip_blend],'meshes':[]}
    mx.clear_raw_groups()
    for obj in meshes:
        triangulate_ngons(obj)  # tangents need triangles and quads; vertices and weights are unchanged
        mesh=obj.data
        rows=rows_by_mesh[obj.name]
        # The skin's weights take the hip helpers' share on the thighs; the rest shape below keeps the model's own rows.
        skin=rows
        if hip_plan:
            skin,hip_audit=hip_helper_rows(rows,hip_plan,hip_full)
            hip_skin_audit['meshes'].append({'mesh':obj.name,**hip_audit})
        weights,stats=normalize_weights(skin,mapping,target_matrices,options.get('influence_limit',4))
        # Geometry follows original weights; normalization/pruning for the final skin is separately reported.
        # Each vertex's blend matrix is the weight-share sum of its bones' rest maps (one bincount per cell).
        count=len(mesh.vertices)
        vindex,names,ws=mx.flat_rows(rows)
        totals_per_vertex=np.bincount(vindex,weights=ws,minlength=count)
        if (totals_per_vertex<=0).any():raise Refused('Unweighted vertex in '+obj.name)
        bone_names=sorted(set(names));bone_index={n:i for i,n in enumerate(bone_names)}
        bone_maps=np.array([np.asarray(maps[n],dtype=float) for n in bone_names],dtype=float).reshape(-1,4,4)
        share=ws/totals_per_vertex[vindex];bi=np.fromiter((bone_index[n] for n in names),dtype=np.int64,count=len(names))
        blend=np.empty((count,4,4))
        for r in range(4):
            for c in range(4):
                blend[:,r,c]=np.bincount(vindex,weights=share*bone_maps[bi,r,c],minlength=count)
        if (np.linalg.det(blend[:,:3,:3])<1e-8).any():raise ValueError('Retarget collapsed a transform in '+obj.name)
        wp=world_points(obj)*unit_scale
        point_array=np.einsum('vij,vj->vi',blend[:,:3,:3],wp)+blend[:,:3,3]
        normal_maps=np.linalg.inv(blend[:,:3,:3]@np.asarray(obj.matrix_world.to_3x3(),dtype=float)*unit_scale).transpose(0,2,1)
        points=point_array.tolist()
        if hip_blend:
            # The thigh's share at the hip is widened on the skin's weights; the rest shape above keeps the model's own rows.
            skin,blend_audit=hip_blend_rows(skin,point_array,mapping,hip_blend,options.get('influence_limit',4),kept_skin)
            weights,stats=normalize_weights(skin,mapping,target_matrices,options.get('influence_limit',4))
            hip_blend_audit['meshes'].append({'mesh':obj.name,**blend_audit})
        if skin_plan:
            fitted_rows,skin_audit=arm_skin_weights(skin,points,mapping,skin_plan,options.get('influence_limit',4),kept['exported_bones'] if kept else ())
            weights,stats=normalize_weights(fitted_rows,{n:n for n in target_matrices},target_matrices,options.get('influence_limit',4))
            arm_skin_audit['meshes'].append({'mesh':obj.name,**skin_audit})
        if thigh_plan:
            identity={n:n for n in target_matrices}
            thigh_rows,thigh_audit=thigh_skin_weights(fitted_rows if skin_plan else skin,point_array,identity if skin_plan else mapping,thigh_plan,options.get('influence_limit',4),kept_skin)
            weights,stats=normalize_weights(thigh_rows,identity,target_matrices,options.get('influence_limit',4))
            thigh_skin_audit['meshes'].append({'mesh':obj.name,**thigh_audit})
        if mouth_moves and obj.name==mouth_moves['mesh']:
            # Face in the game: the mouth from a shape key (made_mouth.py), on the hero's jaw.
            weights,mouth_receipt=made_mouth.add(weights,point_array,blend,mouth_moves,obj.matrix_world.to_3x3(),unit_scale,target_matrices,
                                                 made_mouth.amount(options),options.get('influence_limit',4))
            mouth_receipts.append(mouth_receipt)
        if blink_moves and obj.name==blink_moves['mesh']:
            # Face in the game: the blink from a shape key (made_lids.py), on the hero's upper eyelids.
            weights,lid_receipt=made_lids.add(weights,point_array,blend,blink_moves,obj.matrix_world.to_3x3(),unit_scale,target_matrices,
                                               float(options['face_blink'].get('closed_degrees',made_lids.SHAPE_BLINK_DEGREES)),options.get('influence_limit',4))
            blink_receipts.append(lid_receipt)
        if options.get('face_follows_hero') is True:
            # Face in the game: where the model's eyes sit against the hero's eye bones (made_lids.reach).
            made_lids.eye_sums(eye_points,weights,point_array)
        totals.append(stats)
        normals=mx.transformed_normals(mx.corner_normals(mesh),normal_maps[mx.loop_vertices(mesh)],'Invalid normal.',1e-8)
        uvs=mx.uvs(mesh)
        colors=mx.colors(mesh)
        polygons=mx.faces(mesh,mx.material_paths(obj,mat_paths))
        # Bake the converted rest shape and replace the foreign rig, preserving topology and slots.
        mx.set_positions(mesh,point_array)
        obj.parent=None;obj.matrix_parent_inverse=Matrix.Identity(4);obj.matrix_world=Matrix.Identity(4);obj.modifiers.clear()
        mx.assign_weights(obj,list(target_matrices),weights)
        if hasattr(mesh,'normals_split_custom_set'):mesh.normals_split_custom_set(normals)
        tangents=mx.tangents(mesh)
        probes={}
        for role in ('forearm_L','upperarm_L','shin_L','thigh_L','head','hand_L','forearm_R','shin_R'):
            name=target_check['roles'][role];m=target_matrices[name]
            branch={name}
            while True:
                expanded=branch|{b['name'] for b in target if b.get('parent') in branch}
                if expanded==branch:break
                branch=expanded
            delta=matrix_list(m@Matrix.Rotation(math.radians(35),4,'X')@m.inverted())
            probes[name]={child:delta for child in branch}
        checks=deformation_checks(points,[p['vertices'] for p in polygons],weights,probes)
        if any(not x['finite'] for x in checks):raise ValueError('Non-finite deformation.')
        severe=sum(x['severe_edge_strain'] for x in checks)
        if severe:warnings.append(f'{obj.name}: movement probes found {severe} severe edge-strain observations. Review the converted model before accepting; these are diagnostics, not proof of a broken mesh.')
        exported.append({'name':obj.name,'positions':points,'normals':normals,'uvs':uvs,'colors':colors,
                         'weights':weights,'faces':polygons,'deformation':checks,'tangents':tangents})
    if mouth_moves and not mouth_receipts:
        raise Refused(made_mouth.CANNOT+mouth_moves['shape']+': its mesh is not part of the converted model.'+made_mouth.WAY_OUT)
    if blink_moves and not blink_receipts:
        raise Refused(made_lids.CANNOT+blink_moves['shape']+': its mesh is not part of the converted model.'+made_lids.WAY_OUT)
    weapon_receipt=None
    def parts(names):
        return ', '.join(names) if len(names)<=3 else ', '.join(names[:2])+' and '+str(len(names)-2)+' more parts'
    if gun_hands:
        fitted_hands=[];all_fitted=[];fitted_objects=[]
        for hand,objects in gun_hands:
            # Charm vertices on the gun keep their charm bones; the rest follows the plan.
            charms={n:kept['exported_bones'][n] for g in kept['groups'] if gun_groups.get(g['root']) is hand for n in g['source_bones']} if gun_groups else {}
            fitted=weapon_fit.apply(bpy,objects,hand,[b['name'] for b in target],mat_paths,charms,deform)
            for mesh in fitted:
                weights,stats=normalize_weights(mesh['weights'],{n:n for n in target_matrices},target_matrices,options.get('influence_limit',4))
                mesh['weights']=weights;totals.append(stats)
            # Merged parts are new objects: keep the ones the export names.
            fitted_objects.extend(bpy.data.objects[m['name']] for m in fitted)
            fitted_hands.append({'side':hand.get('side',''),'meshes':[m['name'] for m in fitted],'objects':hand['objects'],'copy':bool(hand.get('copy'))})
            all_fitted.extend(fitted)
            which={'right':'right-hand ','left':'left-hand '}.get(hand.get('side',''),'')
            warnings.append('The '+which+'gun ('+parts(hand['objects'])+(', a copy of the right-hand gun' if hand.get('copy') else '')+
                            ') was fitted to the hero\'s '+which+'gun and skinned to '+(hand['skin'].get('bone') or 'the original weapon bones')+
                            ('; its parts were joined into '+str(len(fitted))+' mesh'+('es' if len(fitted)!=1 else '') if hand.get('merge') and len(objects)>len(fitted) else '')+
                            '. Check grip, aim and muzzle position in game.')
        exported.extend(all_fitted)
        meshes=meshes+fitted_objects
        weapon_receipt={'policy':weapon_fit.POLICY,'meshes':[m['name'] for m in all_fitted],'objects':weapon_plan['objects'],
                        'action':'replace' if weapon_plan.get('action')!='remove' else 'remove','skin':weapon_plan['skin']['kind'],'charms':sorted(gun_groups)}
        if len(fitted_hands)>1:
            weapon_receipt['hands']=fitted_hands
        if gun_groups:
            warnings.append('Moving parts on the gun ('+', '.join(sorted(gun_groups))+') hang from '+
                            ', '.join(sorted({hand['anchor'] for hand in gun_groups.values()}))+
                            ' and keep their own bones for gun charm motion. Check how much they swing in game.')
    elif removed_hands:
        removed=[name for hand in removed_hands for name in hand['objects']]
        weapon_receipt={'policy':weapon_fit.POLICY,'meshes':[],'objects':removed,'action':'remove'}
        warnings.append('The gun ('+parts(removed)+') was left out of the converted character.')
    if weapon_receipt is not None and emptied:
        weapon_receipt['emptied']=sorted(emptied)
    remove_workspace_helpers(bpy, physics_helpers)
    bpy.data.objects.remove(rig,do_unlink=True)
    if job.get('props'):
        props,prop_materials,prop_warnings=import_props(job,meshes)
        exported.extend(props);mats.update(prop_materials);warnings.extend(prop_warnings)
        warnings.append('Attached props follow existing bones rigidly. Their offsets are bone-local Source 2 model units; inspect fit before building.')
    final=make_rig(target)
    for obj in meshes:
        mod=obj.modifiers.new('Deadlock skin','ARMATURE');mod.object=final;obj.parent=final
        obj.matrix_parent_inverse=Matrix.Identity(4)
    exact_bind = store_bind_metadata(final, target)
    bpy.context.scene.unit_settings.system='METRIC'
    bpy.context.scene.unit_settings.scale_length=.0254  # Source 2 skeletal translations are inches.
    bpy.ops.wm.save_as_mainfile(filepath=str(Path(job['workspace'])/'prepared.blend'))
    return {'status':'ok','meshes':exported,'materials':mats,'weights':totals,'warnings':warnings,
            'blend':str(Path(job['workspace'])/'prepared.blend'),'target':target,'review_required':True,
            'unit_scale':unit_scale,'rest_alignment':alignment_audit,'arm_skinning':arm_skin_audit,'preserved_physics_bones':kept,'bone_mapping':{'mapped_source_bones':len(mapping),'unused_source_bones':sorted(set(source)-set(mapping)),
                            'final_target_bones':len(target)},'exact_bind':exact_bind,'correction_bind':correction_bind,
            'deformation_status':'WARNING' if any(c['status']=='WARNING' for m in exported for c in m['deformation']) else 'PASS',
            'weapon':weapon_receipt,**({'blink_from_shape_key':blink_receipts[0]} if blink_receipts else {}),
            **({'mouth_from_shape_key':mouth_receipts[0]} if mouth_receipts else {}),
            **({'thigh_skinning':thigh_skin_audit} if job.get('thigh_twist', False) else {}),
            **({'hip_helper_skinning':hip_skin_audit} if job.get('hip_helpers', False) else {}),
            **({'hip_blend_skinning':hip_blend_audit} if job.get('hip_blend', False) else {}),
            **({'face_reach':face_reach} if (face_reach:=made_lids.reach(eye_points,target_matrices,alignment_audit.get('character_size'))) else {})}


def prepare_weapon_model(job,meshes,rigs):
    """A separate weapon model: export only the fitted gun against its own skeleton."""
    physics_helpers = mmd_helpers(bpy.context.scene.objects)
    target=job['target'];options=job.get('options',{})
    if not options.get('reviewed'):raise ValueError('Confirm the weapon fit before preparation.')
    target_matrices={b['name']:Matrix(b['matrix']) for b in target}
    names=[b['name'] for b in target]
    warnings=[]
    if job.get('correction'):
        # The prepared scene already holds the gun in weapon-model space.
        weapon_meshes=list(meshes)
        mats,mat_paths,mw=texture_and_materials(weapon_meshes,Path(job['workspace'])/'textures',job['hero_root']);warnings+=mw
        exported=[]
        for obj in weapon_meshes:
            triangulate_ngons(obj)
            mesh=obj.data
            rows=skin_rows(obj,set(names))
            if any(not row for row in rows):raise Refused('Every corrected weapon vertex must stay weighted to a weapon bone: '+obj.name)
            to_world=np.linalg.inv(np.asarray(obj.matrix_world.to_3x3())).T
            normals=mx.transformed_normals(mx.corner_normals(mesh),to_world,'Invalid weapon normal on '+obj.name,0.)
            exported.append({'name':obj.name,'positions':world_points(obj).tolist(),'normals':normals,
                             'uvs':mx.uvs(mesh),'colors':mx.colors(mesh),'weights':rows,
                             'faces':mx.faces(mesh,mx.material_paths(obj,mat_paths)),'deformation':[],'tangents':mx.tangents(mesh)})
        plan_objects=[m.name for m in weapon_meshes]
    else:
        plan=job.get('weapon')
        if not plan:raise ValueError('Choose the gun in the Gun tab before converting.')
        body,weapon_meshes=weapon_fit.split(meshes,plan)
        for obj in body:bpy.data.objects.remove(obj,do_unlink=True)
        warnings+=texture_notes([obj.name for obj in weapon_meshes if sampled_uv_first(obj)],weapon_fit.share_materials(weapon_meshes))
        mats,mat_paths,mw=texture_and_materials(weapon_meshes,Path(job['workspace'])/'textures',job['hero_root']);warnings+=mw
        exported=weapon_fit.apply(bpy,weapon_meshes,plan,names,mat_paths)
        plan_objects=plan['objects']
        warnings.append('Only the gun ('+', '.join(plan_objects)+') is exported for this weapon model; the character is ignored here. Check grip, aim and muzzle position in game.')
    totals=[]
    for mesh in exported:
        weights,stats=normalize_weights(mesh['weights'],{n:n for n in names},target_matrices,options.get('influence_limit',4))
        mesh['weights']=weights;totals.append(stats)
    remove_workspace_helpers(bpy, physics_helpers)
    for rig in rigs:
        if rig.name in bpy.context.scene.objects:bpy.data.objects.remove(rig,do_unlink=True)
    final=make_rig(target)
    for obj in weapon_meshes:
        for m in [m for m in obj.modifiers if m.type=='ARMATURE']:obj.modifiers.remove(m)
        mod=obj.modifiers.new('Deadlock skin','ARMATURE');mod.object=final;obj.parent=final
        obj.matrix_parent_inverse=Matrix.Identity(4)
    exact_bind = store_bind_metadata(final, target)
    bpy.context.scene.unit_settings.system='METRIC'
    bpy.context.scene.unit_settings.scale_length=.0254
    bpy.ops.wm.save_as_mainfile(filepath=str(Path(job['workspace'])/'prepared.blend'))
    return {'status':'ok','meshes':exported,'materials':mats,'weights':totals,'warnings':warnings,
            'blend':str(Path(job['workspace'])/'prepared.blend'),'target':target,'review_required':True,'unit_scale':1.,
            'rest_alignment':{'policy':weapon_fit.POLICY,'weapon_model':True,'target_bind_matrices_modified':False},
            'bone_mapping':{'mapped_source_bones':0,'unused_source_bones':[],'final_target_bones':len(target)},
            'exact_bind':exact_bind,'correction_bind':None,'deformation_status':'PASS',
            'weapon':{'policy':weapon_fit.POLICY,'meshes':[m['name'] for m in exported],'objects':plan_objects,'action':'weapon_model'}}


def main():
    job=json.loads(Path(sys.argv[sys.argv.index('--')+1]).read_text(encoding='utf-8'))
    # The surface values taken from the model's file follow the app's switches.
    material_textures.set_switches(job)
    try:
        helper_reports=[]
        shape_mode=job.get('options',{}).get('shape_key_mode','')
        if shape_mode not in {'','current_static','basis_static'}:
            raise ValueError('Unsupported Shape key handling choice.')
        if job['operation']=='stage_blend':
            # Snapshot the file exactly as saved. Character isolation runs on
            # every later inspection/preparation, so it is never baked into
            # the workspace copy (and never applied twice).
            bpy.ops.wm.open_mainfile(filepath=job['source'], load_ui=False, use_scripts=False)
            if len(bpy.data.scenes)!=1:
                helper_reports.append({'policy':'active-scene-only-v1','rigid_body_meshes':0,'joint_empties':0,'objects':[],
                    'warning':'This Blender file has '+str(len(bpy.data.scenes))+' scenes. Only the active scene ('+bpy.context.scene.name+') is used.'})
            if any(METADATA_KEY in o for o in bpy.context.scene.objects if o.type=='ARMATURE'):
                raise Refused('This is an already prepared Deadlock correction file. Use Re-export corrected Blender file for this project, or select the original replacement source for a new preparation.')
            helpers=mmd_helpers(list(bpy.context.scene.objects))
            if helpers:helper_reports.append(helper_receipt(helpers))
            report=snapshot_blend(bpy,job['source'],job['destination'])
            report['source_helpers']=helper_reports
            Path(job['result']).write_text(json.dumps(report,allow_nan=False),encoding='utf-8')
            return
        if job['operation']=='stage_mmd':
            # An MMD model becomes the packed Blender file a user would save
            # after importing it with MMD Tools (the add-on's defaults); every
            # later step reads that file like any other Blender source.
            bpy.ops.wm.read_factory_settings(use_empty=True)
            mmd_source.enable(bpy,job['workspace'])
            mmd_source.import_model(bpy,job['source'])
            helpers=mmd_helpers(list(bpy.context.scene.objects))
            if helpers:helper_reports.append(helper_receipt(helpers))
            report=snapshot_blend(bpy,job['source'],job['destination'])
            report['source_helpers']=helper_reports
            report['importer']={'addon':mmd_source.ADDON_ID,'settings':{k:sorted(v) if isinstance(v,set) else v for k,v in mmd_source.IMPORT_SETTINGS.items()}}
            Path(job['result']).write_text(json.dumps(report,allow_nan=False),encoding='utf-8')
            return
        scene_choices=job.get('scene') if job['operation']=='inspect' else job.get('options',{}).get('scene')
        if job.get('correction'):
            scene_choices=None
        weapon_model=job.get('mode')=='weapon'
        meshes,rigs=import_source(job['source'],allow_shape_keys=job['operation'] in {'inspect','recover_materials'} or bool(job.get('face')) or shape_mode in {'current_static','basis_static'},helper_reports=helper_reports,scene=scene_choices,weapon_model=weapon_model,correction=bool(job.get('correction')))
        if job['operation']=='recover_materials':
            materials,_,warnings=texture_and_materials(meshes,Path(job['workspace'])/'textures',job['hero_root'])
            Path(job['result']).write_text(json.dumps({'status':'ok','materials':materials,'warnings':warnings},allow_nan=False),encoding='utf-8')
            return
        # Measured on the character meshes alone, before clothing or a gun file joins them.
        skeleton_gap=missing_skeleton(meshes,rigs) if job['operation']=='inspect' else None
        # The model file's own meshes by the names a preparation bakes an expression on (right after this import).
        model_meshes={o.name for o in meshes}
        face_receipt=[];shape_receipt=[]
        # Face in the game: the blink shape key is read before an expression is baked (made_lids.py).
        blink_shape=made_lids.chosen(job.get('options',{})) if job['operation']=='prepare' and job.get('mode')!='weapon' and not job.get('correction') else None
        blink_moves=made_lids.capture(meshes,blink_shape) if blink_shape else None
        mouth_shape=made_mouth.chosen(job.get('options',{})) if job['operation']=='prepare' and job.get('mode')!='weapon' and not job.get('correction') else None
        mouth_moves=made_mouth.capture(meshes,mouth_shape) if mouth_shape else None
        if job['operation']=='prepare' and job.get('face'):
            face_receipt=apply_static_face(meshes,job['face'])
        elif job['operation']=='prepare' and shape_mode:
            shape_receipt=apply_static_shapes(meshes,shape_mode)
        if job['operation']=='prepare':
            # Generative modifiers on shape-keyed meshes wait for static baking.
            apply_pending_modifiers(bpy,meshes)
        if job.get('garment_source'):
            meshes,rigs=import_garment(job['garment_source'],meshes,rigs,helper_reports)
        if job.get('rotation'):
            # Explicit input orientation, applied to root objects once.
            from mathutils import Euler
            rot=Euler(tuple(math.radians(v) for v in job['rotation']),'XYZ').to_matrix().to_4x4()
            for obj in bpy.context.scene.objects:
                if not obj.parent:obj.matrix_world=rot@obj.matrix_world
            bpy.context.view_layer.update()
        # Flat sheets of loose bones (sheets.rs): the plan the inspection made is
        # applied the same way at inspection and conversion (corrections already hold it).
        sheet_receipt=None
        if job.get('sheets') and not job.get('correction') and rigs:
            sheet_receipt=mmd_sheets.rehang(rigs[0],job['sheets'])
        # Optional breast bones for breast motion. Inspection and conversion
        # repeat the same request on the same scene, so both see the same bones.
        breast_receipt=None
        if job.get('breast_bones') and not job.get('correction') and rigs:
            breast_receipt=add_breast_bones(rigs[0],meshes,job['breast_bones'])
        # A gun from its own file joins the finished character scene, in the
        # same place at inspection and conversion (corrections already hold it).
        gun_receipt=None
        if job.get('weapon_source') and not job.get('correction'):
            meshes,gun_receipt=weapon_source.append(bpy,job['weapon_source'],meshes,rigs,scene_choices)
        if job['operation']=='inspect':
            report=describe(meshes,rigs,weapon_model)
            # Only the model file's own shape keys can make an expression (clothing and gun-file meshes join later).
            for morph in report['morphs']:morph['own']=morph['mesh'] in model_meshes
            # Face in the game: which bones carry what each key moves down (made_mouth.py), so the
            # page can tell whether the lips follow the jaw bone. Asked only for a hero whose face
            # the app moves (face_track::moves_hero); every other inspection skips it.
            down=made_mouth.measure(meshes,model_meshes,{b.name for rig in rigs for b in rig.data.bones}) if job.get('face_lips') else {}
            for morph in report['morphs']:
                if down.get(morph['name']):morph['down_weights']=down[morph['name']]
            # MMD/VRM spring settings, offered as starting values on the Physics tab.
            if rigs:
                report['springs']=source_springs(list(bpy.context.scene.objects),rigs[0],job.get('source'))
            if skeleton_gap:
                report['missing_skeleton']=skeleton_gap
            # The joint graph, only when the inspection asks for it (sheets.rs `automatic`).
            if job.get('sheet_graph') and rigs:
                report['sheet_graph']=mmd_sheets.graph(bpy.context.scene.objects,rigs[0])
        elif job.get('mode')=='weapon':
            report=prepare_weapon_model(job,meshes,rigs)
        else:
            report=prepare(job,meshes,rigs,blink_moves,mouth_moves)
        report['status']='ok'
        if breast_receipt:
            report['breast_bones']=breast_receipt
        if sheet_receipt:
            report['sheet_rehang']=sheet_receipt
        if job.get('sheets') and job['operation']=='prepare':
            # Analyze moves the sheets by this plan (sheets.rs `Plan`).
            report['sheets']=job['sheets']
        if gun_receipt:
            report['weapon_file']=gun_receipt
        report['source_helpers']=helper_reports
        report.setdefault('warnings',[]).extend(item['warning'] for item in helper_reports if item['warning'])
        if face_receipt:
            report['static_face']=face_receipt
            report.setdefault('warnings',[]).append('Facial shapes were baked into the static rest shape. Runtime facial morphs/expressions are not exported; surface normals were recomputed.')
        if shape_receipt:
            report['static_shapes']=shape_receipt
            report.setdefault('warnings',[]).append('Shape keys were baked into one static rest shape using the reviewed setting. Animated morphs/expressions are not exported; the original source file retains its shape keys. Surface normals were recomputed.')
        Path(job['result']).write_text(json.dumps(report,allow_nan=False),encoding='utf-8')
    except Exception as ex:
        Path(job['result']).write_text(json.dumps({'status':'error','error':str(ex),'refused':isinstance(ex,Refused)}),encoding='utf-8')
        raise

if __name__=='__main__': main()
