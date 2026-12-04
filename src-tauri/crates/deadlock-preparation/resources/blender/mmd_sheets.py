"""Flat sheets of loose bones tied by MMD rigid-body joints (`deadlock-preparation/src/sheets.rs`).

`graph` reads the model's physics as bones (each verified rigid body's bone, dynamic or pinned, and each joint's
two bones) for the Rust side to find the flat sheets in; `rehang` gives every sheet bone the new parent the plan
names, in memory (positions, rolls and weights unchanged; the user's file is never changed).
"""
import bpy
from source_helpers import _classify


def graph(objects, rig):
    """The rigid bodies bound to `rig`'s bones and the joints between them, by bone name, in name order."""
    helpers, bindings = _classify(list(objects))
    bone_of, bodies = {}, {}
    for obj, (bound, name) in bindings.items():
        if bound != rig or not name:
            continue
        bone_of[obj] = name
        dynamic = obj.rigid_body.type == 'ACTIVE' and not obj.rigid_body.kinematic
        bodies[name] = bodies.get(name, False) or dynamic
    joints = set()
    for obj, kind in helpers.items():
        if kind != 'mmd_joint':
            continue
        joint = obj.rigid_body_constraint
        a, b = bone_of.get(joint.object1), bone_of.get(joint.object2)
        if a and b and a != b:
            joints.add((a, b) if a <= b else (b, a))
    return {'bodies': [{'bone': name, 'dynamic': bodies[name]} for name in sorted(bodies)],
            'joints': [list(pair) for pair in sorted(joints)]}


def rehang(rig, plan):
    """Give each sheet bone its new parent (in edit mode, unconnected). Returns a receipt."""
    parents = {}
    for sheet in plan.get('sheets', []):
        parents.update(sheet.get('parents', {}))
    names = set(rig.data.bones.keys())
    parents = {bone: parent for bone, parent in parents.items() if bone in names and parent in names}
    if not parents:
        return {'policy': plan.get('policy', ''), 'status': 'none', 'rehung': 0}
    bpy.context.view_layer.objects.active = rig
    for obj in bpy.context.view_layer.objects:
        obj.select_set(obj == rig)
    bpy.ops.object.mode_set(mode='EDIT')
    try:
        edit = rig.data.edit_bones
        for bone, parent in sorted(parents.items()):
            b = edit[bone]
            head, tail, roll = b.head.copy(), b.tail.copy(), b.roll
            b.use_connect = False
            b.parent = edit[parent]
            b.head, b.tail, b.roll = head, tail, roll
    finally:
        bpy.ops.object.mode_set(mode='OBJECT')
    return {'policy': plan.get('policy', ''), 'status': 'rehung', 'rehung': len(parents),
            'released_pins': list(plan.get('released_pins', []))}
