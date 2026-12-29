"""Ability object preparation: the mesh objects of a file as one neutral packet.

Executed only by the configured Blender with autoexec disabled, as its own
--python entry (never through worker.py). The staged file (source.rs staging:
manifests, shorter image copies and stand-ins through staged_images.load) is
imported, every visible mesh object is evaluated (modifiers and any pose
applied), triangulated and written in world space as
the app's prepared-mesh form: positions, corner normals, the first UV map and
each polygon's material path. Materials are read by material_textures.py
(texture_and_materials, imported, never changed): each material's colour image
and basic values, copied beside the packet. A lighter preview copy (about
PREVIEW_TRIANGLES, more where a piece would lose a part of itself) is added
when the object is larger.

The job (job.json) holds: source, root (the object's folder in the game, the
material paths' prefix), packet (where to write it), result, workspace (the
material images are copied to its textures folder), and the surface switches
that are on (plain_metal, two_sided, color_alpha; material_textures.py), the
same set a model's preparation follows.
"""
import sys
import json
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import bpy
import bmesh
import numpy as np
from mathutils.bvhtree import BVHTree
import mesh_export as mx
import staged_images
import material_textures
from material_textures import texture_and_materials

VERSION = 'ability-object-packet-v2'
PREVIEW_TRIANGLES = 20000
# A piece of at most SMALL_PIECE triangles is never thinned.
SMALL_PIECE = 200
# A thinned piece is right when no place of the full one lies further from it than
# PREVIEW_GAP of the piece's size (of a fifth of the whole object's, for a smaller
# piece) and it keeps PREVIEW_AREA of its area. If not, it is tried again with
# PREVIEW_STEP times the triangles, up to PREVIEW_MOST of them.
PREVIEW_GAP = 0.01
PREVIEW_AREA = 0.9
PREVIEW_STEP = 4
PREVIEW_MOST = 320000
# Its edges sharper than this stay creases (30 degrees).
PREVIEW_CREASE = 0.5236
# Places of the full piece that are looked at.
PREVIEW_PLACES = 20000
MAX_VERTICES = 2_000_000
DEFAULT_MATERIAL = 'dmb_object_default'


def import_file(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    known = material_textures.known_materials(bpy)
    suffix = Path(path).suffix.lower()
    if suffix in {'.glb', '.gltf'}:
        staged_images.load(bpy, path, lambda: bpy.ops.import_scene.gltf(filepath=path, merge_vertices=False))
    elif suffix == '.fbx':
        staged_images.load(bpy, path, lambda: bpy.ops.import_scene.fbx(filepath=path, use_anim=False))
    elif suffix == '.blend':
        bpy.ops.wm.open_mainfile(filepath=path, load_ui=False, use_scripts=False)
        if any(lib for lib in bpy.data.libraries):
            raise ValueError('This Blender file uses linked libraries. In a separate copy, make the object and its materials local, then choose it again.')
    else:
        raise ValueError('An ability object comes from a Blender, FBX, GLB or glTF file.')
    # A material's import format, kept on it while a surface switch needs it (material_textures).
    material_textures.mark_import(bpy, known, suffix)
    if bpy.context.object and bpy.context.object.mode != 'OBJECT':
        bpy.ops.object.mode_set(mode='OBJECT')


def baked_objects():
    """Each visible mesh object as a new object holding its evaluated,
    triangulated mesh in world space (modifiers and pose applied)."""
    sources = [o for o in bpy.context.scene.objects if o.type == 'MESH' and o.visible_get() and not o.hide_render]
    if not sources:
        raise ValueError('The file has no visible mesh object to use as the ability object.')
    # Armatures deforming the meshes: their bone names and the meshes' weights on them are kept
    # (for a game object with several bones). The meshes are evaluated as before (pose applied):
    # a file for the same-skeleton way should hold its armature at rest.
    rigs = []
    for obj in sources:
        for modifier in obj.modifiers:
            if modifier.type == 'ARMATURE' and modifier.object is not None and modifier.object.type == 'ARMATURE' and modifier.object not in rigs:
                rigs.append(modifier.object)
    graph = bpy.context.evaluated_depsgraph_get()
    bone_names = {b.name for rig in rigs for b in rig.data.bones}
    baked = []
    notes = []
    fallback = None
    for obj in sources:
        mesh = bpy.data.meshes.new_from_object(obj.evaluated_get(graph), preserve_all_data_layers=True, depsgraph=graph)
        if not mesh.polygons:
            bpy.data.meshes.remove(mesh)
            continue
        matrix = obj.matrix_world.copy()
        if matrix.to_3x3().determinant() <= 0:
            raise ValueError('Mirrored or flat object transform on ' + obj.name + ': apply its transforms in a copy of the file first.')
        mesh.transform(matrix)
        bm = bmesh.new()
        bm.from_mesh(mesh)
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
        bm.to_mesh(mesh)
        bm.free()
        # The object's own slot materials (object-linked slots too); empty slots get one plain material.
        slots = [s.material for s in obj.material_slots]
        if not slots:
            slots = [None]
        # Clearing the materials sets every polygon's material index to 0: keep
        # them, clamped to the last slot (a one-slot file stays all 0).
        indices = [min(p.material_index, len(slots) - 1) for p in mesh.polygons]
        mesh.materials.clear()
        for material in slots:
            if material is None:
                if fallback is None:
                    fallback = bpy.data.materials.get(DEFAULT_MATERIAL) or bpy.data.materials.new(DEFAULT_MATERIAL)
                    fallback.diffuse_color = (0.8, 0.8, 0.8, 1.0)
                    notes.append('Polygons without a material use a plain grey one.')
                material = fallback
            mesh.materials.append(material)
        mesh.polygons.foreach_set('material_index', indices)
        copy = bpy.data.objects.new(obj.name, mesh)
        # The copy's name gets a suffix beside its source; the part keeps the source's own name.
        copy['dmb_part'] = obj.name
        if bone_names:
            names = [g.name for g in obj.vertex_groups]
            copy['dmb_weights'] = json.dumps([[[names[g.group], g.weight] for g in v.groups if g.group < len(names) and names[g.group] in bone_names and g.weight > 0] for v in mesh.vertices])
        bpy.context.scene.collection.objects.link(copy)
        baked.append(copy)
    if not baked:
        raise ValueError('The file has no polygons to use as the ability object.')
    if sum(len(o.data.vertices) for o in baked) > MAX_VERTICES:
        raise ValueError('An ability object is limited to two million vertices.')
    if len(rigs) > 1:
        notes.append('The file has several armatures; their bones are listed together.')
    armature = [{'name': b.name, 'parent': b.parent.name if b.parent else None} for rig in rigs for b in rig.data.bones]
    return baked, notes, armature


def directed(mesh, normals):
    """The corner normals, with the face's own for a corner that has none: a
    small closed piece made lighter ends as two faces back to back, whose
    directions cancel out at the points they share."""
    without = np.flatnonzero(np.linalg.norm(normals, axis=1) <= 0.)
    if len(without):
        own = np.empty(len(mesh.polygons) * 3)
        mesh.polygons.foreach_get('normal', own)
        totals = np.empty(len(mesh.polygons), dtype=np.int32)
        mesh.polygons.foreach_get('loop_total', totals)
        normals[without] = np.repeat(own.reshape(-1, 3), totals, axis=0)[without]
    return normals


def exported(objects, paths, lighter=False):
    """`lighter`: the preview copy, without weights and with `directed` normals."""
    out = []
    for obj in objects:
        mesh = obj.data
        normals = mx.corner_normals(mesh)
        if lighter:
            normals = directed(mesh, normals)
        # Named as in the user's file: the copy's own name has another number at its end.
        normals = mx.transformed_normals(normals, np.eye(3), 'Invalid normal on ' + obj.get('dmb_part', obj.name), 0.)
        uvs = mx.uvs(mesh)[:1]
        entry = {'name': obj.name, 'positions': mx.positions(mesh).tolist(), 'normals': normals,
                 'uvs': uvs, 'faces': mx.faces(mesh, mx.material_paths(obj, paths))}
        if 'dmb_part' in obj:
            entry['part'] = obj['dmb_part']
        if 'dmb_weights' in obj and not lighter:
            entry['weights'] = json.loads(obj['dmb_weights'])
        out.append(entry)
    return out


def triangles(objects):
    return sum(len(o.data.polygons) for o in objects)


def shares(counts):
    """How many triangles of the lighter copy each piece gets: a small piece all
    of its own; of the rest, or of a quarter of the copy where small pieces fill
    it, one half is shared equally, the other by size."""
    out = [n if n <= SMALL_PIECE else 0 for n in counts]
    while True:
        left = max(PREVIEW_TRIANGLES - sum(out), PREVIEW_TRIANGLES / 4)
        large = [i for i, n in enumerate(out) if not n]
        total = sum(counts[i] for i in large)
        share = {i: left / 2 / len(large) + left / 2 * counts[i] / total for i in large}
        whole = [i for i in large if share[i] >= counts[i]]
        if not whole:
            return [share.get(i, n) for i, n in enumerate(out)]
        for i in whole:
            out[i] = counts[i]


def corners_of(mesh):
    out = np.empty(len(mesh.loops), dtype=np.int32)
    mesh.loops.foreach_get('vertex_index', out)
    return out.reshape(-1, 3)


def joined(mesh):
    """The triangulated mesh with one point where several lie on the same place.
    A file keeps a point apart for each face where its shading or its image
    breaks, and thinning takes faces that hang together with no other out whole.
    The back of a sheet drawn from both sides keeps points of its own."""
    points = mx.positions(mesh)
    step = float(np.ptp(points, axis=0).max()) * 1e-6 or 1.
    _, place = np.unique(np.round(points / step), axis=0, return_inverse=True)
    corners = place.reshape(-1)[corners_of(mesh)]
    real = (corners[:, 0] != corners[:, 1]) & (corners[:, 1] != corners[:, 2]) & (corners[:, 2] != corners[:, 0])
    slots = np.empty(len(mesh.polygons), dtype=np.int32)
    mesh.polygons.foreach_get('material_index', slots)
    corners, slots = corners[real], slots[real]
    if not len(corners):
        return None
    _, first = np.unique(np.sort(corners, axis=1), axis=0, return_index=True)
    second = np.ones(len(corners), dtype=bool)
    second[first] = False
    corners[second] += len(points)
    used, corners = np.unique(corners, return_inverse=True)
    where = np.zeros(2 * len(points), dtype=np.int64)
    where[place.reshape(-1)] = np.arange(len(points))
    where[place.reshape(-1) + len(points)] = np.arange(len(points))
    out = bpy.data.meshes.new(mesh.name + ' joined')
    out.from_pydata(points[where[used]].tolist(), [], corners.reshape(-1, 3).tolist())
    for material in mesh.materials:
        out.materials.append(material)
    out.polygons.foreach_set('material_index', slots)
    # The picture's places stay with the corners, so that the view can draw the object's own pictures.
    for uv in mx.uvs(mesh)[:1]:
        out.uv_layers.new(name='UVMap').data.foreach_set('uv', np.asarray(uv, dtype=np.float32).reshape(-1, 3, 2)[real].ravel())
    return out


def area(mesh):
    a, b, c = np.moveaxis(mx.positions(mesh)[corners_of(mesh)], 1, 0)
    return float(np.linalg.norm(np.cross(b - a, c - a), axis=1).sum())


def span(points):
    return float(np.linalg.norm(np.ptp(points, axis=0)))


def keeps(places, size, full, mesh):
    """Whether the thinned mesh has nearly the full piece's area and lies beside every one of its places."""
    if not mesh.polygons or area(mesh) < PREVIEW_AREA * area(full):
        return False
    tree = BVHTree.FromPolygons(mx.positions(mesh).tolist(), corners_of(mesh).tolist())
    return all(tree.find_nearest(p, size)[0] is not None for p in places)


def thinned(obj, share, stage, least):
    """`obj`'s mesh with about `share` triangles, or more where that many leave a
    part of it out; None when it needs its own. `stage`: a scene without other
    objects, so that each step evaluates this piece alone."""
    count = len(obj.data.polygons)
    full = joined(obj.data)
    if full is None:
        return None
    points = mx.positions(full)
    size = max(span(points), least) * PREVIEW_GAP
    places = np.concatenate([points, points[corners_of(full)].mean(axis=1)])
    places = places[np.linspace(0, len(places) - 1, min(len(places), PREVIEW_PLACES)).astype(int)].tolist()
    part = bpy.data.objects.new(obj.name + ' joined', full)
    stage.collection.objects.link(part)
    layer = stage.view_layers[0]
    modifier = part.modifiers.new('dmb preview', 'DECIMATE')
    modifier.use_collapse_triangulate = True
    mesh = None
    while share < count:
        modifier.ratio = min(share / len(full.polygons), 1.)
        layer.update()
        graph = layer.depsgraph
        mesh = bpy.data.meshes.new_from_object(part.evaluated_get(graph), depsgraph=graph)
        if keeps(places, size, full, mesh) or mesh.polygons and count > PREVIEW_MOST < share * PREVIEW_STEP:
            break
        bpy.data.meshes.remove(mesh)
        mesh = None
        share *= PREVIEW_STEP
    bpy.data.objects.remove(part)
    bpy.data.meshes.remove(full)
    return mesh


def preview(objects, paths):
    """A lighter copy for the fit view, when the object is large: each piece
    whole enough to judge its place, size and turn."""
    if triangles(objects) <= PREVIEW_TRIANGLES:
        return None
    light = []
    stage = bpy.data.scenes.new('dmb preview')
    counts = [len(o.data.polygons) for o in objects]
    least = span(np.concatenate([mx.positions(o.data) for o in objects])) / 5
    for obj, count, share in zip(objects, counts, shares(counts)):
        mesh = thinned(obj, share, stage, least) if share < count else None
        if mesh is None:
            light.append(obj)
            continue
        mesh.polygons.foreach_set('use_smooth', np.ones(len(mesh.polygons), dtype=bool))
        mesh.set_sharp_from_angle(angle=PREVIEW_CREASE)
        light.append(bpy.data.objects.new(obj.name + ' preview', mesh))
    # No piece could be made lighter: the object itself is drawn.
    if all(a is b for a, b in zip(light, objects)):
        return None
    return exported(light, paths, lighter=True)


def main():
    job = json.loads(Path(sys.argv[sys.argv.index('--') + 1]).read_text(encoding='utf-8'))
    # The surface values taken from the file follow the app's switches, as for a model.
    material_textures.set_switches(job)
    try:
        import_file(job['source'])
        unit = float(bpy.context.scene.unit_settings.scale_length or 1.0)
        objects, notes, armature = baked_objects()
        materials, paths, warnings = texture_and_materials(objects, Path(job['workspace']) / 'textures', job['root'])
        packet = {'version': VERSION, 'unit_metres': unit, 'meshes': exported(objects, paths), 'materials': materials,
                  'warnings': notes + warnings}
        if armature:
            packet['armature'] = armature
        light = preview(objects, paths)
        if light is not None:
            packet['preview'] = light
        Path(job['packet']).write_text(json.dumps(packet, allow_nan=False), encoding='utf-8')
        Path(job['result']).write_text(json.dumps({'status': 'ok', 'version': VERSION, 'meshes': len(objects),
                                                   'vertices': sum(len(o.data.vertices) for o in objects),
                                                   'triangles': triangles(objects), 'materials': len(materials),
                                                   'warnings': packet['warnings']}, allow_nan=False), encoding='utf-8')
    except Exception as error:
        Path(job['result']).write_text(json.dumps({'status': 'error', 'error': str(error)}), encoding='utf-8')
        raise


main()
