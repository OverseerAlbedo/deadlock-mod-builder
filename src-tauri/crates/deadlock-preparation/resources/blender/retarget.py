"""Anatomical rest alignment for optional humanoid preparation.

Bone matrices are coordinate frames, not anatomical directions. Foreign rolls and
Valve authoring axes must never be baked into the replacement's rest geometry.
Use reviewed joint positions for alignment; leave the target bind matrices intact.
"""
import re
import numpy as np
from leg_chains import equivalents, arm_twins, POLICY as LEG_CHAINS_POLICY
from arm_helpers import detect as arm_matches, POLICY as ARM_POLICY
from refusals import Refused

POLICY = 'anatomical-rest-alignment-v1'
PROPORTIONS_POLICY = 'source-proportions-v1'
# Body-following bones keep their anchor's rest transform without subtracting
# their own bind offset; must equal following.rs POLICY (Rust refused "-v1",
# so Match hero proportions with body-following mappings never converted).
FOLLOWING_POLICY = 'ancestor-offset-preservation-v2'
ARM_FIT_POLICY = 'joint-centered-arm-fit-v1'
FINGER_CURL_POLICY = 'hero-finger-rest-curl-v1'
FINGER = re.compile(r'^finger_(thumb|index|middle|ring|pinky)_(\d+)_([LR])$')
# Model fitting -> Put finger joints on the hero's (`fit_finger_joints`,
# Preserve source proportions only; Match hero proportions always does it).
# Recorded as `finger_joint_fit`; must equal fitting.rs FINGER_JOINT_POLICY.
FINGER_JOINT_POLICY = 'finger-joint-fit-v1'
# Model fitting -> Turn the feet toward the hero's (`fit_foot_turn`, Preserve
# source proportions on a rigged source only). Recorded as `foot_turn`; the
# policy and the share must equal fitting.rs FOOT_TURN_POLICY / FOOT_TURN_SHARE.
FOOT_TURN_POLICY = 'foot-turn-v1'
# Each foot turns this share of the way from its own toe direction to the
# hero's (the whole way would look strong standing; two thirds keeps the
# run close to the hero's foot line).
FOOT_TURN_SHARE = 2 / 3
# A turn larger than this (degrees, the applied turn) points at a measuring
# fault (a sole read across the foot, a wrong foot role): no turn on that side.
FOOT_TURN_MAX_DEGREES = 45.
# A turn smaller than this (degrees) is not applied.
FOOT_TURN_MIN_DEGREES = 0.5
# The model's sole needs at least this many foot vertices below the ankle; its
# lowest FOOT_SOLE_PERCENT % (at least FOOT_SOLE_LEAST of them) give the axis.
FOOT_SOLE_MIN_VERTICES = 20
FOOT_SOLE_PERCENT = 15
FOOT_SOLE_LEAST = 10
# Foot vertices are taken up to this far (inches) above the model's ankle joint.
FOOT_SOLE_ABOVE_ANKLE = 0.5
# A finger turned further than this is mapped to the wrong hero finger.
FINGER_MAX_DEGREES = 100.
FIT_MODES = {'match_target', 'preserve_proportions'}
FLOOR_POLICY = 'feet-on-floor-v1'
# Model fitting -> Feet on the floor. 'ankles' (the default) keeps the fit's
# ankle alignment; the others correct it so the soles stand on the floor.
FLOOR_MODES = ('ankles', 'legs', 'lift', 'shins')
# Below this many inches between the soles and the floor nothing is corrected.
FLOOR_TOLERANCE = 0.05
LEG_JOINT_POLICY = 'leg-joint-fit-v1'
# Model fitting -> Leg joints (Preserve source proportions only); must equal
# fitting.rs LEG_JOINT_MODES and models.ts LEG_JOINT_MODES.
#   'pelvis':        the fit as before (the body placed by the pelvis role bone).
#   'hips':          the body placed and turned by the hip joints.
#   'scaled':        'hips', and the whole character scaled evenly so its legs
#                    are as long as the hero's.
#   'scaled_joints': 'scaled', and hips, knees and ankles on the hero's joints
#                    (thighs and shins scaled along their length only).
#   'joints':        'hips', and the legs on the hero's joints (no even scale).
LEG_JOINT_MODES = ('pelvis', 'hips', 'scaled', 'scaled_joints', 'joints')
# Choices that put the legs on the hero's joints. Feet on the floor -> 'legs'
# rescales the legs below the hips and 'lift' moves them up or down, so both
# would take them off again: only ON_JOINTS_FLOORS are accepted with them.
LEGS_ON_HERO_JOINTS = ('scaled_joints', 'joints')
# Must equal fitting.rs ON_JOINTS_FLOORS and models.ts ON_JOINTS_FLOORS.
ON_JOINTS_FLOORS = ('ankles', 'shins')
# The other choice version 0.14.6 prepared with them ('lift'): taken in a correction
# only, which keeps the prepared bind and has no floor step. Must equal fitting.rs
# EARLIER_ON_JOINTS_FLOOR.
EARLIER_ON_JOINTS_FLOOR = 'lift'
# Choices that scale the whole character by the leg-length ratio.
EVENLY_SCALED = ('scaled', 'scaled_joints')
# Character size (percent of the automatic size): the smallest and the largest.
# Must equal fitting.rs CHARACTER_SIZE_LIMITS and CHARACTER_SIZE_REFUSED.
CHARACTER_SIZE_LIMITS = (80, 125)
CHARACTER_SIZE_REFUSED = 'Model fitting: Character size must be a whole number from 80 to 125 percent.'
LEG_FLOOR_REFUSED = ('Feet on the floor -> Shorten or lengthen the legs and Move the whole character up or down cannot '
                     'be used with a Leg joints choice that puts the legs on the hero\'s joints: they would take them '
                     'off the joints again. Choose Line up the ankles or Shorten the shins.')
SHINS_NEEDS_JOINTS = ('Feet on the floor -> Shorten the shins works only with Preserve source proportions and a Leg joints '
                      'choice that puts the legs on the hero\'s joints. Choose another Feet on the floor option.')


def shin_corrections(sole, knee, ankle, floor=0.):
    """Feet on the floor -> 'shins': the vertical scale of each shin about its
    knee and the shift of each foot that stand the fitted soles (`sole`) on
    the floor while the hips and knees stay where the fit put them (Leg joints
    on the hero's joints): the shin (knee height `knee` to ankle height
    `ankle`, both fitted) gets shorter (or longer) by the sole's depth and the
    foot moves up (or down) by it, unscaled. The feet then turn about the
    model's own ankles (the application adds them, `own_arms.rs`).

    Returns (scale, shift); (1, 0) within the tolerance, for an unknown joint
    or a scale outside 0.2–3."""
    delta = floor - sole
    shin = knee - ankle
    if not np.isfinite(delta) or abs(delta) < FLOOR_TOLERANCE or not np.isfinite(shin) or shin <= 1e-3:
        return 1., 0.
    scale = (shin - delta) / shin
    if not 0.2 <= scale <= 3.:
        return 1., 0.
    return scale, delta


def default_floor(fit_mode, leg_joints, own_ankles):
    """Feet on the floor when none was ever chosen (Rust fitting::default_floor,
    models.ts floorDefault): Shorten the shins with Preserve source proportions
    and the legs on the hero's joints when the model's own ankles can be added
    (Line up the ankles would put taller shoes through the floor there), Line up
    the ankles everywhere else."""
    return 'shins' if fit_mode == 'preserve_proportions' and leg_joints in LEGS_ON_HERO_JOINTS and own_ankles else 'ankles'

def floor_corrections(mode, sole, hip, floor=0.):
    """The correction that stands the fitted soles (`sole`, the height of the
    lowest foot points) on the hero's floor (the heroes' own soles are at height
    0 in their bind pose: Haze -0.27 in, Vindicta 0.30, Lash -0.09). The fit
    lines up the ankles, so a character whose feet are taller than the hero's
    (heels, platform soles) sinks in and one with shorter feet floats.

    Returns (every_bone, leg_bones, scale): 4x4 matrices applied on the left of
    each bone's rest map (leg bones include the feet) and the vertical scale
    used (1 for none or a lift).
      'ankles': nothing (the fit as before).
      'legs':   everything below the hips scales vertically about `hip`, so the
                hips, body and arms stay on the hero's joints; the legs get
                shorter (or longer), so the mesh's knees and ankles move off
                the hero's joints (up for shorter legs; on one model the ankle
                4.5 in above the hero's) and the feet turn about a point
                inside the heel.
      'lift':   the whole character moves up (or down); the body and arms leave
                the hero's joints by that much.
    (Scaling only the feet about the ankles is not offered; 'shins' is per
    side, `shin_corrections`.) A scale outside 0.2–3 (a hip at the floor)
    corrects nothing."""
    none = np.eye(4)
    delta = floor - sole
    if mode == 'ankles' or not np.isfinite(delta) or abs(delta) < FLOOR_TOLERANCE:
        return none, none, 1.
    if mode == 'lift':
        lift = np.eye(4)
        lift[2, 3] = delta
        return lift, none, 1.
    if mode == 'legs':
        if not np.isfinite(hip) or hip - sole <= 1e-3:
            return none, none, 1.
        scale = (hip - floor) / (hip - sole)
        if not 0.2 <= scale <= 3.:
            return none, none, 1.
        m = np.eye(4)
        m[2, 2] = scale
        m[2, 3] = hip * (1. - scale)
        return none, m, scale
    raise ValueError('Choose a supported Feet on the floor option.')


NEXT = {'pelvis': 'spine', 'spine': 'chest', 'chest': 'neck', 'neck': 'head',
        **{a+'_'+s: b+'_'+s for s in ('L', 'R') for a, b in
           (('upperarm', 'forearm'), ('forearm', 'hand'), ('thigh', 'shin'), ('shin', 'foot'))}}


def rigid_attachment_map(transform, pivot, scale=1.):
    """Move a retained decoration with a fitted limb without stretching its rig.

    Its attachment point follows the full limb fit, while internal distances
    and fabric shape retain the source's rigid mapping, at the body's even
    `scale` (Leg joints can scale the whole character; 1 otherwise).
    """
    matrix = np.asarray(transform, dtype=float)
    if np.allclose(matrix[:3,:3].T@matrix[:3,:3], scale*scale*np.eye(3), atol=1e-10, rtol=0):
        return matrix
    u, _, vh = np.linalg.svd(matrix[:3,:3])
    rotation = u@vh
    if np.linalg.det(rotation) <= 0:
        raise ValueError('Cannot fit a mirrored secondary attachment.')
    point = np.asarray(pivot, dtype=float)
    result = np.eye(4); result[:3,:3] = rotation if scale == 1. else scale*rotation
    result[:3,3] = (matrix@np.r_[point,1.])[:3]-result[:3,:3]@point
    return result


def unit(value, label):
    value = np.asarray(value, dtype=float)
    length = np.linalg.norm(value)
    if not np.isfinite(value).all() or length < 1e-7:
        raise Refused('Cannot align humanoid: degenerate ' + label + '. Review the joint landmarks.')
    return value / length


def _base(p, hips):
    """The lower end of the body's up direction: the pelvis role bone, or (hips)
    the midpoint of the two hip joints."""
    return (p['thigh_L'] + p['thigh_R']) / 2. if hips else p['pelvis']


def anatomical_frames(positions, roles, hips=False):
    p = {role: np.asarray(positions[name], dtype=float) for role, name in roles.items()}
    up = unit(p['head'] - _base(p, hips), 'body height')
    lateral = p['thigh_L'] - p['thigh_R']
    lateral = unit(lateral - up * np.dot(lateral, up), 'left/right hips')
    forward = unit(np.cross(lateral, up), 'body facing')
    frames = {}
    for role, origin in p.items():
        if role in NEXT:
            direction = p[NEXT[role]] - origin
            reference = forward
        elif role.startswith('hand_'):
            direction = origin - p['forearm_' + role[-1]]
            reference = forward
        elif role.startswith('foot_'):
            direction, reference = forward, up
        else:  # head: upright relative to the reviewed neck
            direction, reference = origin - p['neck'], forward
        y = unit(direction, role + ' segment')
        z = reference - y * np.dot(reference, y)
        # A limb aimed straight forward has no stable roll from these landmarks.
        # Stop for review instead of inventing a discontinuous local frame.
        if np.linalg.norm(z) < .05:
            raise Refused('Cannot align humanoid role ' + role +
                             ': pose is ambiguous along the facing axis. Use a neutral T/A pose.')
        z = unit(z, role + ' facing'); x = unit(np.cross(y, z), role + ' lateral')
        frame = np.eye(4); frame[:3, :3] = np.column_stack((x, y, z)); frame[:3, 3] = origin
        frames[role] = frame
    return frames


def body_basis(positions, roles, hips=False):
    """A rigid body frame from reviewed landmarks, independent of bone roll."""
    p = {role: np.asarray(positions[name], dtype=float) for role, name in roles.items()}
    up = unit(p['head'] - _base(p, hips), 'body height')
    lateral = p['thigh_L'] - p['thigh_R']
    lateral = unit(lateral - up * np.dot(lateral, up), 'left/right hips')
    return np.column_stack((lateral, up, unit(np.cross(lateral, up), 'body facing')))


HERO_FIT_POLICY = 'extreme-hero-body-fit-v1'
# Normal heroes: arms 0.80-0.96 and legs 1.49-1.82 of the pelvis-to-head length.
# Shiv's right arm is 1.19 (left 0.96) and Wraith's legs are 1.37.
LONG_ARM, ARM_ASYMMETRY, SHORT_LEGS = 1.05, 0.10, 1.45
# Spread arm stretch: the fitted elbow may sit this share of the arm's length
# away from the hero's elbow.
ELBOW_SPREAD = 0.08


def _length(points, a, b):
    return float(np.linalg.norm(np.asarray(points[a], dtype=float) - np.asarray(points[b], dtype=float)))


def hero_extremes(tp, target_roles):
    """Which of the hero's proportions are far outside ordinary humans: 'arms'
    (a long or uneven arm, Shiv) and 'legs' (short legs, Wraith)."""
    p = {role: tp[name] for role, name in target_roles.items() if name in tp}
    if not all(r in p for r in ('pelvis', 'head', 'upperarm_L', 'forearm_L', 'hand_L', 'upperarm_R', 'forearm_R', 'hand_R',
                                'thigh_L', 'shin_L', 'foot_L', 'thigh_R', 'shin_R', 'foot_R')):
        return [], {}
    torso = _length(p, 'pelvis', 'head')
    if torso < 1e-6:
        return [], {}
    arms = {s: (_length(p, 'upperarm_'+s, 'forearm_'+s) + _length(p, 'forearm_'+s, 'hand_'+s)) / torso for s in 'LR'}
    legs = sum(_length(p, 'thigh_'+s, 'shin_'+s) + _length(p, 'shin_'+s, 'foot_'+s) for s in 'LR') / (2 * torso)
    found = []
    if max(arms.values()) > LONG_ARM or abs(arms['L'] - arms['R']) / max(min(arms.values()), 1e-6) > ARM_ASYMMETRY:
        found.append('arms')
    if legs < SHORT_LEGS:
        found.append('legs')
    return found, {'arm_to_torso': {s: round(v, 3) for s, v in arms.items()}, 'leg_to_torso': round(legs, 3)}


def _leg_length(points, roles):
    """Thigh plus shin length of both legs together."""
    return sum(_length(points, roles['thigh_'+s], roles['shin_'+s]) + _length(points, roles['shin_'+s], roles['foot_'+s])
               for s in 'LR')


LEG_REPORT = {'hip': 'thigh', 'knee': 'shin', 'ankle': 'foot'}
BODY_REPORT = ('spine', 'chest', 'neck', 'head')


def leg_joint_offsets(fitted, target_points):
    """Inches between each fitted joint and the hero's (hip, knee and ankle per
    side; spine, chest, neck, head), and the knee gap a 90 degree bend opens
    between the mesh's knee and the hero's (2 x offset x sin 45 degrees)."""
    offsets = {}
    for label, role in LEG_REPORT.items():
        for side in 'LR':
            if role+'_'+side in fitted:
                offsets[label+'_'+side] = round(float(np.linalg.norm(fitted[role+'_'+side] - target_points[role+'_'+side])), 4)
    for role in BODY_REPORT:
        if role in fitted:
            offsets[role] = round(float(np.linalg.norm(fitted[role] - target_points[role])), 4)
    knees = [offsets[k] for k in ('knee_L', 'knee_R') if k in offsets]
    return offsets, round(2. * max(knees) * np.sin(np.radians(45.)), 4) if knees else None


def leg_fit_after_floor(audit, every, leg, roles=None):
    """Measure the leg-joint offsets again after Feet on the floor changed the
    maps (`every` on every bone, `leg` on the leg bones first, or one matrix
    per joint role in `roles`, e.g. 'shin_L', for the shortened shins)."""
    if not audit or 'fitted' not in audit:
        return
    moved = {}
    for role, point in audit['fitted'].items():
        if roles is not None:
            m = roles.get(role, np.eye(4))
        else:
            m = every @ leg if role.split('_')[0] in ('thigh', 'shin', 'foot') else every
        moved[role] = (m @ np.r_[np.asarray(point, dtype=float), 1.])[:3]
    targets = {role: np.asarray(p, dtype=float) for role, p in audit['hero_joints'].items()}
    audit['joint_offsets_inches'], audit['knee_gap_at_90_degrees_inches'] = leg_joint_offsets(moved, targets)
    audit['fitted'] = {role: p.tolist() for role, p in moved.items()}
    audit['measured_after_floor'] = True


def foot_turn_applies(fit_foot_turn, fit_mode, rigged):
    """Whether Turn the feet toward the hero's takes effect: the choice is on,
    the fit is Preserve source proportions and the source has its own rig
    (Match hero proportions and unrigged sources keep their foot direction)."""
    return bool(fit_foot_turn) and fit_mode == 'preserve_proportions' and bool(rigged)


def _toe_out(direction, forward, left, side):
    """Degrees a horizontal direction turns outward from the body's forward
    (+ toward the foot's own side)."""
    lateral = 1. if side == 'L' else -1.
    return float(np.degrees(np.arctan2(lateral * (direction @ left), direction @ forward)))


def _ground_frame(left_point, right_point):
    """The body's forward and left in the ground plane, from its thigh joints."""
    left = np.asarray(left_point, dtype=float) - np.asarray(right_point, dtype=float)
    left[2] = 0.
    left /= np.linalg.norm(left)
    return np.cross(left, np.array([0., 0., 1.])), left


def hero_toe_out(ankle, ball, thigh_l, thigh_r, side):
    """The hero's toe-out: its ankle -> ball line in the ground plane against the
    body's forward (from the thigh joints), degrees."""
    forward, left = _ground_frame(thigh_l, thigh_r)
    return _toe_out(np.asarray(ball, dtype=float) - np.asarray(ankle, dtype=float), forward, left, side)


def sole_toe_out(foot_points, ankle, thigh_l, thigh_r, side):
    """The model's toe-out from its skin: the main horizontal axis of the sole
    (the lowest FOOT_SOLE_PERCENT % of the foot vertices below the ankle joint plus
    FOOT_SOLE_ABOVE_ANKLE), against the body's forward from its thigh joints.
    A model's toe bone can point off its own foot, so the bones are not used.
    Returns (degrees or None, foot vertices, sole vertices, reason or None)."""
    forward, left = _ground_frame(thigh_l, thigh_r)
    points = np.asarray(foot_points, dtype=float).reshape(-1, 3)
    points = points[points[:, 2] < float(np.asarray(ankle, dtype=float)[2]) + FOOT_SOLE_ABOVE_ANKLE]
    if len(points) < FOOT_SOLE_MIN_VERTICES:
        return None, int(len(points)), 0, 'too_few_sole_vertices'
    sole = points[np.argsort(points[:, 2])[:max(FOOT_SOLE_LEAST, len(points) * FOOT_SOLE_PERCENT // 100)]]
    xy = sole[:, :2] - sole[:, :2].mean(0)
    _, vectors = np.linalg.eigh(xy.T @ xy)
    axis = np.r_[vectors[:, -1], 0.]
    if axis @ forward < 0:
        axis = -axis
    return _toe_out(axis, forward, left, side), int(len(points)), int(len(sole)), None


def foot_turn_record(sides):
    """The `foot_turn` record and the turn applied per side, from the measured
    toe-outs. `sides`: side -> {'hero_bone', 'hero_toe_out', 'model_toe_out',
    'foot_vertices', 'sole_vertices', 'reason'} (a toe-out of None: not
    measured, with its reason). The turn is FOOT_TURN_SHARE of the hero's
    toe-out minus the model's (degrees, + = toes outward), rounded to 0.001°;
    a side is left as it is when it was not measured, when the turn is larger
    than FOOT_TURN_MAX_DEGREES or smaller than FOOT_TURN_MIN_DEGREES."""
    record = {'policy': FOOT_TURN_POLICY, 'enabled': True, 'share': FOOT_TURN_SHARE,
              'max_turn_degrees': FOOT_TURN_MAX_DEGREES, 'min_turn_degrees': FOOT_TURN_MIN_DEGREES, 'sides': {}}
    for side in ('L', 'R'):
        found = sides.get(side) or {'reason': 'no_foot'}
        entry = {'hero_bone': found.get('hero_bone'), 'foot_vertices': int(found.get('foot_vertices', 0)),
                 'sole_vertices': int(found.get('sole_vertices', 0)), 'turn_degrees': 0., 'applied': False}
        hero, model = found.get('hero_toe_out'), found.get('model_toe_out')
        # A degenerate measurement (zero-length lines) is not measured.
        hero = hero if hero is not None and np.isfinite(hero) else None
        model = model if model is not None and np.isfinite(model) else None
        if hero is not None:
            entry['hero_toe_out_degrees'] = round(hero, 3)
        if model is not None:
            entry['model_toe_out_degrees'] = round(model, 3)
        reason = found.get('reason')
        if reason is None and (hero is None or model is None):
            reason = 'not_measured'
        if reason is None:
            turn = round((hero - model) * FOOT_TURN_SHARE, 3)
            entry['turn_degrees'] = turn
            if abs(turn) > FOOT_TURN_MAX_DEGREES:
                reason = 'turn_too_large'
            elif abs(turn) < FOOT_TURN_MIN_DEGREES:
                reason = 'turn_too_small'
            else:
                entry['applied'] = True
        if reason is not None:
            entry['skipped'] = reason
        record['sides'][side] = entry
    return record


def turn_feet(role_maps, sp, source_roles, foot_turn):
    """Turn each foot role's rest map about the vertical through the model's own
    fitted ankle joint, toes outward, by the record's applied turn. Everything
    that follows the foot role takes this map; the ankle stays where it is."""
    for side, entry in ((foot_turn or {}).get('sides') or {}).items():
        if not entry.get('applied'):
            continue
        role = 'foot_' + side
        angle = np.radians(entry['turn_degrees']) * (1. if side == 'L' else -1.)
        spin = np.eye(4)
        spin[:2, :2] = [[np.cos(angle), -np.sin(angle)], [np.sin(angle), np.cos(angle)]]
        pivot = (role_maps[role] @ np.r_[sp[source_roles[role]], 1.])[:3]
        to_pivot, from_pivot = np.eye(4), np.eye(4)
        to_pivot[:3, 3], from_pivot[:3, 3] = pivot, -pivot
        role_maps[role] = to_pivot @ spin @ from_pivot @ role_maps[role]


def proportion_maps(source, target, mapping, source_roles, target_roles, source_parents,
                    follow_anchors, sf, tf, parallel, matched, fit_arm_joints, fit_leg_joints='pelvis', foot_turn=None, own_arms=False, character_size=1.):
    """Retain source torso/legs, with optional joint-centered arm fitting.

    Torso, neck and head share one rigid transform. Each limb starts at its
    source shoulder/hip and initially uses source segment lengths with target
    directions. Optional arm fitting then reconciles those animation pivots. Secondary geometry inherits its reviewed anchor's entire map;
    target finger/helper pivots must not independently pull the source mesh.
    Target bind matrices are read-only. The final vertical translation aligns
    the lowest reviewed ankle, rather than stretching legs to reach the floor.
    Leg joints (`fit_leg_joints`, LEG_JOINT_MODES) can place the body by its
    hip joints, scale it evenly to the hero's leg length and put the legs on
    the hero's joints; 'pelvis' (the default) is the fit as before.
    `own_arms` (the model's own arms are added after this fit, own_arms.rs):
    a hero with only short legs is fitted as an ordinary hero, so the model
    keeps its own lengths.
    `character_size` (Character size, 1 for the automatic size): `source`
    already has it. The fits that make the body as long as the hero's part of
    the body (below) would divide it out again, so they take it as well.
    """
    sp = {name: np.asarray(matrix)[:3, 3] for name, matrix in source.items()}
    tp = {name: np.asarray(matrix)[:3, 3] for name, matrix in target.items()}
    # Heroes with extreme proportions (Shiv's long right arm, Wraith's short
    # legs): fitting the source by its own leg length lifts the body away from
    # the hero's shoulders and the arms stretch to reach the hero's hands. For
    # those heroes the torso is scaled evenly so the hips and neck land on the
    # hero's, the legs follow the hero's leg joints, and any arm difference is
    # spread over the whole arm (below). Other heroes keep the source fit, and
    # so do short legs with the model's own arms (its hands follow the hero's).
    extremes, measured = hero_extremes(tp, target_roles)
    own_lengths = [e for e in extremes if own_arms and e == 'legs']
    extremes = [e for e in extremes if e not in own_lengths]
    # Leg joints is ignored for these heroes: their own path already puts the
    # legs on the hero's joints.
    legs_mode = 'pelvis' if extremes else fit_leg_joints
    hips = legs_mode != 'pelvis'
    on_joints = legs_mode in LEGS_ON_HERO_JOINTS
    if hips:
        # The limb frames turn with the body: the same hip-based up direction.
        sf = anatomical_frames(sp, source_roles, hips=True)
        tf = anatomical_frames(tp, target_roles, hips=True)
    scale = 1.
    if extremes:
        top = 'neck' if 'neck' in source_roles and 'neck' in target_roles else 'head'
        span_source = _length(sp, source_roles['pelvis'], source_roles[top])
        if span_source > 1e-6:
            scale = _length(tp, target_roles['pelvis'], target_roles[top]) / span_source * character_size
    elif legs_mode in EVENLY_SCALED:
        legs_source = _leg_length(sp, source_roles)
        if legs_source > 1e-6:
            scale = _leg_length(tp, target_roles) / legs_source * character_size
    body = np.eye(4)
    if hips:
        body[:3, :3] = scale * (body_basis(tp, target_roles, hips=True) @ body_basis(sp, source_roles, hips=True).T)
        hero_hips = (tp[target_roles['thigh_L']] + tp[target_roles['thigh_R']]) / 2.
        source_hips = (sp[source_roles['thigh_L']] + sp[source_roles['thigh_R']]) / 2.
        body[:3, 3] = hero_hips - body[:3, :3] @ source_hips
    else:
        body[:3, :3] = scale * (body_basis(tp, target_roles) @ body_basis(sp, source_roles).T)
        body[:3, 3] = tp[target_roles['pelvis']] - body[:3, :3] @ sp[source_roles['pelvis']]
    role_maps = {role: body.copy() for role in source_roles}
    for side in ('L', 'R'):
        for chain in (('upperarm', 'forearm', 'hand'), ('thigh', 'shin', 'foot')):
            parent_map = body
            for part in chain:
                role = part + '_' + side
                origin = sp[source_roles[role]]
                pivot = (parent_map @ np.r_[origin, 1.])[:3]
                transform = np.eye(4)
                transform[:3, :3] = scale * (tf[role][:3, :3] @ sf[role][:3, :3].T)
                if (extremes or on_joints) and part in ('thigh', 'shin', 'foot'):
                    # Legs follow the hero's leg joints, keeping the source's
                    # (evenly scaled) cross-section, so the hips stay on the hero's.
                    pivot = tp[target_roles[role]]
                    ratio = scale
                    if part != 'foot':
                        ratio = (np.linalg.norm(tp[target_roles[NEXT[role]]] - pivot) /
                                 max(np.linalg.norm(sp[source_roles[NEXT[role]]] - origin), 1e-9))
                    transform[:3, :3] = tf[role][:3, :3] @ np.diag([scale, ratio, scale]) @ sf[role][:3, :3].T
                transform[:3, 3] = pivot - transform[:3, :3] @ origin
                role_maps[role] = transform
                parent_map = transform
    # Turn the feet toward the hero's (`foot_turn`, foot_turn_record): a turn
    # about the vertical keeps every height, so the floor step below is unchanged.
    turn_feet(role_maps, sp, source_roles, foot_turn)
    floor = min(tp[target_roles['foot_' + side]][2] for side in ('L', 'R'))
    fitted_floor = min((role_maps['foot_' + side] @ np.r_[sp[source_roles['foot_' + side]], 1.])[2]
                       for side in ('L', 'R'))
    # Legs on the hero's joints already put the ankles on the hero's.
    if not extremes and not on_joints:
        for transform in role_maps.values():
            transform[2, 3] += floor - fitted_floor
        body[2, 3] += floor - fitted_floor
    arm_spread = {}
    arm_fit = {'policy': ARM_FIT_POLICY, 'enabled': fit_arm_joints, 'joints': [],
               'width_preserved': True, 'target_bind_matrices_modified': False}
    shoulder_maps = {}
    if fit_arm_joints:
        # Source-length arms rotate around displaced hero pivots in game. Fit
        # the reviewed joint chain, scaling only along each segment. Keep the
        # source cross-section, torso, head, legs and cloth anchors unchanged.
        for side in ('L', 'R'):
            # Spread a large arm difference over the whole arm: the elbow may
            # move a little along the hero's upper arm, so the forearm is not
            # stretched alone (Shiv's long right forearm). The hand still
            # lands on the hero's hand.
            elbow = None
            if extremes:
                shoulder, hero_elbow, hand = (tp[target_roles[r+'_'+side]] for r in ('upperarm', 'forearm', 'hand'))
                upper_h, fore_h = np.linalg.norm(hero_elbow - shoulder), np.linalg.norm(hand - hero_elbow)
                upper_s = np.linalg.norm(sp[source_roles['forearm_'+side]] - sp[source_roles['upperarm_'+side]])
                fore_s = np.linalg.norm(sp[source_roles['hand_'+side]] - sp[source_roles['forearm_'+side]])
                total = upper_h + fore_h
                if upper_s + fore_s > 1e-9 and upper_h > 1e-9:
                    even = upper_s * total / (upper_s + fore_s)
                    upper = float(np.clip(even, upper_h - ELBOW_SPREAD * total, upper_h + ELBOW_SPREAD * total))
                    elbow = shoulder + (hero_elbow - shoulder) / upper_h * upper
                    arm_spread[side] = {'upper_scale': round(float(upper / upper_s), 4),
                                        'forearm_scale': round(float(np.linalg.norm(hand - elbow) / fore_s), 4),
                                        'per_segment_upper_scale': round(float(upper_h / upper_s), 4),
                                        'per_segment_forearm_scale': round(float(fore_h / fore_s), 4),
                                        'elbow_shift_mm': round(float(abs(upper - upper_h) * 25.4), 1)}
            for part in ('upperarm', 'forearm', 'hand'):
                role = part+'_'+side
                origin = sp[source_roles[role]]
                before = (role_maps[role] @ np.r_[origin,1.])[:3]
                destination = tp[target_roles[role]]
                turn = np.eye(3)
                if elbow is not None and part == 'forearm':
                    destination = elbow
                    turn = _turn(tp[target_roles[NEXT[role]]] - tp[target_roles[role]], tp[target_roles[NEXT[role]]] - elbow)
                    turn = np.eye(3) if turn is None else turn
                # The body's even scale (1 unless the hero is extreme or Leg
                # joints scales the character) sets the arm's width and hand.
                evenly = extremes or legs_mode in EVENLY_SCALED
                ratio = 1. if not evenly else scale
                if part != 'hand':
                    next_role = NEXT[role]
                    end = elbow if (elbow is not None and part == 'upperarm') else tp[target_roles[next_role]]
                    ratio = (np.linalg.norm(end-destination) /
                             np.linalg.norm(sp[source_roles[next_role]]-origin))
                width = scale if evenly else 1.
                transform = np.eye(4)
                transform[:3,:3] = turn @ tf[role][:3,:3] @ np.diag([width,ratio,width]) @ sf[role][:3,:3].T
                transform[:3,3] = destination-transform[:3,:3]@origin
                role_maps[role] = transform
                arm_fit['joints'].append({'role': role, 'before_offset_mm': float(np.linalg.norm(before-destination)*25.4),
                    'after_offset_mm': float(np.linalg.norm((transform@np.r_[origin,1.])[:3]-destination)*25.4),
                    'length_scale': float(ratio)})
            # Blend the shoulder into the retained torso. Hold the source
            # clavicle root at its existing fitted location, and move its arm
            # endpoint to the hero shoulder; never copy a foreign bone roll.
            for name, helper in matched.items():
                if helper['kind'] != 'shoulder' or name not in sp:
                    continue
                endpoint = source_roles['upperarm_'+side]
                seen, at = set(), endpoint
                while at is not None and at != name and at not in seen:
                    seen.add(at); at = source_parents.get(at)
                if at != name:
                    continue
                axis = sp[endpoint]-sp[name]
                length2 = float(axis@axis)
                if length2 < 1e-12:
                    continue
                delta = tp[target_roles['upperarm_'+side]]-(body@np.r_[sp[endpoint],1.])[:3]
                transform = body.copy()
                transform[:3,:3] += np.outer(delta,axis)/length2
                transform[:3,3] -= (transform[:3,:3]-body[:3,:3])@sp[name]
                if np.linalg.det(transform[:3,:3]) <= 1e-8:
                    raise Refused('Arm fitting folds the shoulder bridge. Review shoulder landmarks or disable Align arms to hero joints.')
                shoulder_maps[name] = transform
    source_role = {name: role for role, name in source_roles.items()}
    source_role.update({name: source_role[primary] for name, primary in parallel.items()})
    result, inherited = {}, []
    for name, dest in mapping.items():
        if name not in source or dest not in target:
            continue
        anchor, seen = follow_anchors.get(name, name), set()
        while anchor not in source_role and anchor not in shoulder_maps:
            if anchor is None or anchor in seen:
                if np.allclose(np.asarray(source[name]), np.asarray(target[dest]), rtol=0, atol=1e-6):
                    anchor = None  # Already at its target bind (re-exported correction).
                    break
                raise Refused('Mapped bone ' + name + ' has no reviewed humanoid ancestor. Review its mapping.')
            seen.add(anchor)
            anchor = source_parents.get(anchor)
        if anchor is None:
            result[name] = np.eye(4)
            continue
        role = source_role.get(anchor, 'chest')
        result[name] = (shoulder_maps[anchor] if anchor in shoulder_maps else role_maps[role]).copy()
        if anchor != name:
            inherited.append({'bone': name, 'target': dest, 'rotation_from_role': role})
    offsets = []
    for role, name in source_roles.items():
        fitted = (role_maps[role] @ np.r_[sp[name], 1.])[:3]
        actual = tp[target_roles[role]]
        offsets.append({'role': role, 'fitted_position': fitted.tolist(),
                        'target_position': actual.tolist(), 'distance_mm': float(np.linalg.norm(fitted - actual) * 25.4)})
    # Leg joints: what this fit did and how far the model's joints sit from
    # the hero's (inches; before Feet on the floor, which measures it again).
    report_roles = [r+'_'+s for r in LEG_REPORT.values() for s in 'LR'] + list(BODY_REPORT)
    fitted_joints = {r: (role_maps[r] @ np.r_[sp[source_roles[r]], 1.])[:3] for r in report_roles if r in source_roles and r in target_roles}
    hero_joints = {r: tp[target_roles[r]] for r in fitted_joints}
    joint_offsets, knee_gap = leg_joint_offsets(fitted_joints, hero_joints)
    turn = body[:3, :3] / scale
    lengths = {}
    for side in 'LR':
        for part in ('thigh', 'shin'):
            role = part+'_'+side
            source_length = _length(sp, source_roles[role], source_roles[NEXT[role]])
            if source_length > 1e-9:
                lengths[role] = round(float(np.linalg.norm(fitted_joints[NEXT[role]] - fitted_joints[role]) / source_length * character_size), 4)
    # `body_scale` is this fit's own scale, on top of the Character size `source`
    # has: the size used is the two multiplied. The length scales are of the
    # model's lengths at the automatic size. Character size is recorded only when
    # it is not the automatic one.
    leg_fit = {'policy': LEG_JOINT_POLICY, 'mode': fit_leg_joints, 'applied': not extremes,
               'ignored_reason': 'extreme_hero_proportions' if extremes and fit_leg_joints != 'pelvis' else None,
               'body_placed_by': 'hip_joints' if hips else 'pelvis_bone', 'legs_on_hero_joints': bool(on_joints or 'legs' in extremes),
               'body_scale': round(float(scale), 4), 'length_scale': lengths,
               'lean_degrees': round(float(np.degrees(np.arccos(np.clip(turn[2, 2] / max(np.linalg.norm(turn[:, 2]), 1e-12), -1., 1.)))), 3),
               'joint_offsets_inches': joint_offsets, 'knee_gap_at_90_degrees_inches': knee_gap,
               'fitted': {r: p.tolist() for r, p in fitted_joints.items()},
               'hero_joints': {r: p.tolist() for r, p in hero_joints.items()}, 'measured_after_floor': False,
               **({'character_size': round(character_size * 100)} if character_size != 1. else {})}
    return result, {'policy': PROPORTIONS_POLICY, 'fit_mode': 'preserve_proportions',
                    'parallel_leg_policy': LEG_CHAINS_POLICY, 'parallel_leg_joints': parallel,
                    'following_anchors': dict(follow_anchors),
                    'foreign_bone_axes_used_for_geometry': False, 'target_bind_matrices_modified': False,
                    'body_alignment': body.tolist(), 'source_limb_lengths_preserved': not fit_arm_joints and not extremes and legs_mode in ('pelvis', 'hips'),
                    'source_leg_lengths_preserved': not extremes and legs_mode in ('pelvis', 'hips'), 'arm_joint_fit': arm_fit,
                    'leg_joint_fit': leg_fit,
                    'hero_fit': {'policy': HERO_FIT_POLICY, 'extremes': extremes, 'measured': measured,
                                 'torso_scale': round(float(scale), 4), 'arm_spread': arm_spread,
                                 **({'own_lengths_kept': own_lengths} if own_lengths else {})},
                    'joint_offsets': offsets, 'max_joint_offset_mm': max(x['distance_mm'] for x in offsets),
                    'inherited_secondary_rotations': inherited}


def _turn(a, b):
    """The smallest rotation taking direction a onto direction b (None when opposite)."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    axis, cos = np.cross(a, b), float(np.clip(a @ b, -1., 1.))
    sin = float(np.linalg.norm(axis))
    if sin < 1e-9:
        return np.eye(3) if cos > 0 else None
    k = axis / sin
    cross = np.array([[0., -k[2], k[1]], [k[2], 0., -k[0]], [-k[1], k[0], 0.]])
    return np.eye(3) + sin * cross + (1. - cos) * cross @ cross


def finger_curl(result, source, target, mapping, source_parents, follow_anchors, snapped):
    """Bend each mapped finger segment to the hero's rest direction.

    Fingers otherwise take the hand's rotation, so straight source fingers stay
    straight while the hero's bind bones are bent; the game adds the hero's grip
    to its bent rest pose, and the fingers stay open around a gun. Each segment
    keeps its source length and turns about its joint: the hero joint when
    joints are snapped to the hero (match_target), otherwise where the bent
    parent segment puts it. Target bind matrices are unchanged."""
    inverse = {}
    for name, dest in mapping.items():
        if name in result and name not in follow_anchors:
            inverse.setdefault(dest, name)
    children = {}
    for name, parent in source_parents.items():
        children.setdefault(parent, []).append(name)
    sp = {n: np.asarray(m, dtype=float)[:3, 3] for n, m in source.items()}
    tp = {n: np.asarray(m, dtype=float)[:3, 3] for n, m in target.items()}
    fingers = []
    for dest in inverse:
        match = FINGER.match(dest)
        if match:
            fingers.append((match.group(3), match.group(1), int(match.group(2)), dest))
    turns, fitted, segments, skipped = {}, {}, [], []
    for side, finger, index, dest in sorted(fingers):
        name = inverse[dest]
        matrix = np.asarray(result[name], dtype=float)
        rotation = matrix[:3, :3]
        parent = inverse.get(f'finger_{finger}_{index - 1}_{side}')
        if parent in fitted and not snapped:
            pivot = (fitted[parent] @ np.r_[sp[name], 1.])[:3]
        else:
            pivot = (matrix @ np.r_[sp[name], 1.])[:3]
        following = next((t for t in (f'finger_{finger}_{index + 1}_{side}', f'finger_{finger}_end_{side}') if t in tp), None)
        turn = None
        if following:
            if following in inverse:
                tip = sp[inverse[following]]
            else:
                axis = np.asarray(source[name], dtype=float)[:3, 1]
                kids = [sp[c] for c in children.get(name, ()) if c in sp and (sp[c] - sp[name]) @ axis > 1e-6]
                tip = max(kids, key=lambda p: (p - sp[name]) @ axis) if kids else sp[name] + axis
            segment, goal = rotation @ (tip - sp[name]), tp[following] - tp[dest]
            if np.linalg.norm(segment) > 1e-7 and np.linalg.norm(goal) > 1e-7:
                degrees = float(np.degrees(np.arccos(np.clip(segment @ goal / np.linalg.norm(segment) / np.linalg.norm(goal), -1., 1.))))
                turn = _turn(segment, goal)
                if turn is None or degrees > FINGER_MAX_DEGREES:
                    skipped.append({'bone': name, 'target': dest, 'degrees': round(degrees, 1)})
                    turn = None
                elif degrees >= .5:
                    segments.append({'bone': name, 'target': dest, 'degrees': round(degrees, 1)})
        if turn is None:
            # No hero direction: keep the bent parent's turn so the tip stays in line.
            turn = turns.get(parent)
        if turn is None:
            continue
        bent = np.eye(4)
        bent[:3, :3] = turn @ rotation
        bent[:3, 3] = pivot - bent[:3, :3] @ sp[name]
        turns[name], fitted[name] = turn, bent
    result.update(fitted)
    return {'policy': FINGER_CURL_POLICY, 'segments': segments, 'skipped': skipped}


def finger_siblings(follow_anchors, source_parents, mapping):
    """The fingers that follow the finger beside them (automap.rs finger_sibling,
    a hero hand with one finger chain): a following anchor that is not an
    ancestor, both mapped to the same hero finger bone. Such a finger takes the
    hero finger's motion and needs no review of lost motion."""
    out = {}
    for name, anchor in follow_anchors.items():
        dest = mapping.get(name)
        if not dest or not FINGER.match(dest) or mapping.get(anchor) != dest:
            continue
        seen, parent = {name}, source_parents.get(name)
        while parent is not None and parent != anchor and parent not in seen:
            seen.add(parent); parent = source_parents.get(parent)
        if parent != anchor:
            out[name] = anchor
    return out


def share_finger_maps(result, siblings, audit):
    """Each finger beside its anchor takes the anchor's final rest map (its rest
    curl and its joint move as well), so it keeps its place beside that finger
    and bends with it; recorded as `finger_siblings`."""
    shared = {name: anchor for name, anchor in siblings.items() if name in result and anchor in result}
    for name, anchor in shared.items():
        result[name] = np.array(result[anchor], dtype=float, copy=True)
    if shared:
        audit['finger_siblings'] = shared


def character_size(options, fit_mode, correction=False):
    """Model fitting -> Character size in use: a whole percent of the automatic
    size (the hero's head joint height above the ankles), CHARACTER_SIZE_LIMITS;
    100 when never chosen. Used with Preserve source proportions only (Match
    hero proportions takes its height from the hero's joints), and never in a
    correction, whose scene already has its size. Must equal fitting.rs
    character_size and character_size_in_use."""
    size = options.get('fit_character_size', 100)
    if type(size) is not int or not CHARACTER_SIZE_LIMITS[0] <= size <= CHARACTER_SIZE_LIMITS[1]:
        raise ValueError(CHARACTER_SIZE_REFUSED)
    return size if fit_mode == 'preserve_proportions' and not correction else 100


def finger_joints_apply(fit_finger_joints, fit_arm_joints, fit_own_arms=False):
    """Whether Put finger joints on the hero's takes effect under Preserve source
    proportions: the choice is on AND the arms are aligned to the hero's joints
    (only then does the hand sit on the hero's hand joint) AND the model's own
    arms are off (they keep the model's own finger joints). Must equal
    fitting.rs finger_joints_apply."""
    return bool(fit_finger_joints) and bool(fit_arm_joints) and not fit_own_arms


def finger_joint_fit(result, source, target, mapping, follow_anchors, source_roles, target_roles, before=None):
    """Put each mapped finger joint on its hero finger joint (Preserve source
    proportions; Match hero proportions places every joint so already).

    The fit otherwise carries the fingers rigidly with the hand. A model whose
    palm is shorter or longer than the hero's then has its finger joints away
    from the hero's, by up to a whole finger segment, and the hero's grip bends
    the finger skin in the wrong places. Each directly mapped finger bone keeps
    its rest map's rotation (the hand's) and is moved so the model's joint lands
    on the hero's; the skin between the palm and the first finger joints
    stretches or shortens to reach them. Target bind matrices are unchanged.
    Returns the `finger_joint_fit` record: per hand the joints moved, the
    largest move and the palm lengths (wrist to middle knuckle) before the move,
    in inches. A move is measured from where the joint would be without this
    choice: `before`, the maps with the finger bend applied about the model's
    own joints, when given."""
    sp = lambda n: np.asarray(source[n], dtype=float)[:3, 3]
    tp = lambda n: np.asarray(target[n], dtype=float)[:3, 3]
    placed = lambda n, maps=result: np.asarray(maps[n], dtype=float)[:3, :3] @ sp(n) + np.asarray(maps[n], dtype=float)[:3, 3]
    first = {}
    for name, dest in mapping.items():
        if name in result and name not in follow_anchors and FINGER.match(dest) and dest in target and name in source:
            first.setdefault(dest, name)
    hands = {}
    for side in 'LR':
        model_hand, hero_hand = source_roles.get('hand_' + side), target_roles.get('hand_' + side)
        middle = first.get(f'finger_middle_0_{side}')
        if middle and model_hand in result and model_hand in source and hero_hand in target:
            hands[side] = {'joints': 0, 'largest_move_inches': 0.,
                           'model_palm_inches': round(float(np.linalg.norm(placed(middle) - placed(model_hand))), 4),
                           'hero_palm_inches': round(float(np.linalg.norm(tp(f'finger_middle_0_{side}') - tp(hero_hand))), 4)}
    for dest, name in first.items():
        matrix = np.asarray(result[name], dtype=float).copy()
        moved_from = placed(name, before if before is not None and name in before else result)
        matrix[:3, 3] = tp(dest) - matrix[:3, :3] @ sp(name)
        result[name] = matrix
        side = FINGER.match(dest).group(3)
        hand = hands.setdefault(side, {'joints': 0, 'largest_move_inches': 0.})
        hand['joints'] += 1
        hand['largest_move_inches'] = max(hand['largest_move_inches'], round(float(np.linalg.norm(tp(dest) - moved_from)), 4))
    return {'policy': FINGER_JOINT_POLICY, 'enabled': True, 'hands': hands}


def rest_maps(source, target, mapping, source_roles, target_roles, source_parents, follow_anchors=None, anchor_mapping=None, fit_mode='match_target', source_bones=None, target_bones=None, fit_arm_joints=True, fit_finger_curl=True,
              foot_turn=None, fit_leg_joints='pelvis', fit_finger_joints=True, own_arms=False, face_bones=None, character_size=1.):
    """Return rigid anatomical transforms; never copy foreign bone roll.

    Non-primary weighted bones inherit the closest reviewed ancestor's rotation
    and retain their own mapped joint pivot. Unanchored bones are rejected.
    `foot_turn` (Preserve source proportions only): the foot_turn_record whose
    applied turns are given to the feet; None leaves the feet as fitted.
    `own_arms`: the model's own arms are added after this fit (proportion_maps).
    `character_size`: the Character size `source` already has (proportion_maps).
    """
    if not isinstance(fit_mode, str) or fit_mode not in FIT_MODES:
        raise ValueError('Choose a supported Model fitting option before conversion.')
    if not isinstance(fit_leg_joints, str) or fit_leg_joints not in LEG_JOINT_MODES:
        raise ValueError('Choose a supported Leg joints option in Model fitting before conversion.')
    follow_anchors = follow_anchors or {}
    anchor_mapping = mapping if anchor_mapping is None else anchor_mapping
    # Production supplies deform flags from inspection. Non-deforming control
    # rigs must not become anatomical anchors for otherwise unrelated weights.
    # Weighted bones are those the inspection found skin for (a bone list
    # without skin records, as built here, has no whole-rotation links either).
    bones = (source_bones if source_bones is not None else
             [{'name': n, 'position': np.asarray(m)[:3, 3], 'parent': source_parents.get(n)} for n, m in source.items()])
    parallel = equivalents(bones, source_roles, [b['name'] for b in bones if b.get('skin')])
    for name, primary in parallel.items():
        if name in mapping and (anchor_mapping.get(name) != anchor_mapping.get(primary)
                                or name in follow_anchors):
            raise Refused('Parallel leg joint ' + name + ' must use the same joint as ' + primary +
                             '. Re-detect body mapping before preparation.')
    # Twins of the arm bones (leg_chains.arm_twins) take their arm bone's rest
    # map, as parallel leg joints do; the review refuses one on another joint.
    twins = {name: primary for name, primary in
             arm_twins(bones, source_roles, [b['name'] for b in bones if b.get('skin')]).items() if name in mapping}
    for name, primary in twins.items():
        if primary in anchor_mapping and (anchor_mapping.get(name) != anchor_mapping[primary] or name in follow_anchors):
            raise Refused('These bones carry the skin of the arms but follow another joint: ' + name +
                             '. On the Joint matches tab, press Refresh suggestions using my roles so they follow the arms.')
    legs_only = parallel
    parallel = {**parallel, **twins}
    role_bones = set(source_roles.values())
    def role_orphan(name):
        seen, parent = {name}, source_parents.get(name)
        while parent is not None and parent not in seen:
            if parent in role_bones:
                return False
            seen.add(parent); parent = source_parents.get(parent)
        return True
    siblings = finger_siblings(follow_anchors, source_parents, anchor_mapping)
    for name, anchor in follow_anchors.items():
        if name == anchor or name not in source or anchor not in source or anchor in follow_anchors or name in source_roles.values():
            raise ValueError('Invalid body-following anchor for ' + name)
        if name in siblings:
            continue  # A finger beside its anchor (finger_siblings).
        # A bone with no body joint above it (root-level prop/accessory bones)
        # may follow a reviewed body joint directly, keeping its rest offset.
        if anchor in role_bones and role_orphan(name):
            if name not in anchor_mapping or anchor_mapping.get(name) != anchor_mapping.get(anchor):
                raise ValueError('Body-following target no longer matches its anchor: ' + name)
            continue
        seen, parent = {name}, source_parents.get(name)
        while parent != anchor:
            if parent is None or parent in seen:
                raise ValueError('Body-following anchor is not an ancestor: ' + name)
            seen.add(parent); parent = source_parents.get(parent)
        if name not in anchor_mapping or anchor_mapping.get(name) != anchor_mapping.get(anchor):
            raise ValueError('Body-following target no longer matches its anchor: ' + name)
    sf = anatomical_frames({n: np.asarray(m)[:3, 3] for n, m in source.items()}, source_roles)
    tf = anatomical_frames({n: np.asarray(m)[:3, 3] for n, m in target.items()}, target_roles)
    matched = arm_matches(source_bones or [], target_bones or [], source_roles, target_roles)
    matched = {n: m for n, m in matched.items() if anchor_mapping.get(n) == m['target'] and n not in follow_anchors}
    if fit_mode == 'preserve_proportions':
        result, audit = proportion_maps(source, target, mapping, source_roles, target_roles, source_parents,
                               follow_anchors, sf, tf, parallel, matched, fit_arm_joints, fit_leg_joints, foot_turn, own_arms, character_size)
        audit.update(arm_deformation_policy=ARM_POLICY, arm_deformation=matched, parallel_leg_joints=legs_only)
        if twins:
            audit['arm_twins'] = twins
        if foot_turn is not None:
            audit['foot_turn'] = foot_turn
        # The finger joints go onto the hero's only where the hand itself sits on
        # the hero's hand joint: with Align arms to hero joints (proportion_maps
        # then places every hand, also on heroes with extreme proportions, on the
        # hero's hand). Without it the hand keeps the model's own place and the
        # choice does nothing.
        fingers_on_joints = finger_joints_apply(fit_finger_joints, fit_arm_joints)
        if fingers_on_joints:
            # Where the joints would be without this choice, for the record only.
            today = None
            if fit_finger_curl:
                today = dict(result)
                finger_curl(today, source, target, mapping, source_parents, follow_anchors, snapped=False)
            audit['finger_joint_fit'] = finger_joint_fit(result, source, target, mapping, follow_anchors, source_roles, target_roles, today)
        if fit_finger_curl:
            # With the joints on the hero's, each segment turns about its hero joint.
            audit['finger_curl'] = finger_curl(result, source, target, mapping, source_parents, follow_anchors, snapped=fingers_on_joints)
        share_finger_maps(result, siblings, audit)
        return result, audit
    source_role = {name: role for role, name in source_roles.items()}
    source_role.update({name: source_role[primary] for name, primary in parallel.items()})
    rotations = {r: tf[r][:3, :3] @ sf[r][:3, :3].T for r in sf}
    # Arm helper weights can use existing hero twist joints while geometry
    # retains the whole segment's rest transform. Snapping each helper to its
    # new twist pivot would pinch skin whenever proportions differ.
    result, inherited = {}, []
    for name, dest in mapping.items():
        if name not in source or dest not in target:
            continue  # Existing weight validator reports invalid weighted mappings.
        anchor, seen = follow_anchors.get(name, name), set()
        while anchor not in source_role:
            if anchor is None or anchor in seen:
                if np.allclose(np.asarray(source[name]), np.asarray(target[dest]), rtol=0, atol=1e-6):
                    anchor = None  # Already at its target bind (re-exported correction).
                    break
                raise Refused('Mapped bone ' + name + ' has no reviewed humanoid ancestor. Review its mapping.')
            seen.add(anchor); anchor = source_parents.get(anchor)
        if anchor is None:
            result[name] = np.eye(4)
            continue
        role = source_role[anchor]
        rotation = rotations[role]
        matrix = np.eye(4); matrix[:3, :3] = rotation
        # A many-to-one helper shares the parent's rest transform. Its own bind
        # offset must not be subtracted: doing so collapses the weighted mesh
        # toward the shared joint. Direct joint matches retain the old behavior.
        geometry_anchor = follow_anchors.get(name, parallel.get(name, name))
        geometry_dest = dest
        helper = matched.get(geometry_anchor)
        if helper and helper['kind'] == 'twist':
            geometry_anchor = source_roles[helper['role']]
            geometry_dest = target_roles[helper['role']]
        # Face follows the hero: a face bone (and what follows it) keeps the
        # head's place, so the face is not pulled toward the hero's jaw or eye
        # pivots; it only turns with them.
        if face_bones and geometry_anchor in face_bones and 'head' in source_roles and 'head' in target_roles:
            geometry_anchor = source_roles['head']
            geometry_dest = target_roles['head']
        matrix[:3, 3] = np.asarray(target[geometry_dest])[:3, 3] - rotation @ np.asarray(source[geometry_anchor])[:3, 3]
        result[name] = matrix
        if anchor != name: inherited.append({'bone': name, 'target': dest, 'rotation_from_role': role})
    audit = {'policy': FOLLOWING_POLICY if follow_anchors else POLICY,
             'arm_deformation_policy': ARM_POLICY, 'arm_deformation': matched,
             'parallel_leg_policy': LEG_CHAINS_POLICY, 'parallel_leg_joints': legs_only,
             'following_anchors': dict(follow_anchors), 'foreign_bone_axes_used_for_geometry': False,
             'target_bind_matrices_modified': False, 'inherited_secondary_rotations': inherited}
    if twins:
        audit['arm_twins'] = twins
    if fit_finger_curl:
        audit['finger_curl'] = finger_curl(result, source, target, mapping, source_parents, follow_anchors, snapped=True)
    share_finger_maps(result, siblings, audit)
    return result, audit
