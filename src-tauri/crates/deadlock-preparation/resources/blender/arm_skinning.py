"""Distribute existing arm influence over qualified hero twist joints.

No geometry or skeleton edits. This is optional skinning, after anatomical
fitting and before the existing influence-limit/normalization pass. Body,
finger and retained physics influences are kept outside the redistribution.
"""
import numpy as np

POLICY = 'spatial-arm-twist-skinning-v1'
MODES = {'source', 'smooth_twist'}


def plan(target, roles, source_roles, mapping, matched):
    bones = {b['name']: b for b in target}
    primary = set(roles.values())
    result = []
    for side in ('L', 'R'):
        for start, end in (('upperarm', 'forearm'), ('forearm', 'hand')):
            role = start+'_'+side
            a, b = roles[role], roles[end+'_'+side]
            origin = np.asarray(bones[a]['matrix'], dtype=float)[:3, 3]
            axis = np.asarray(bones[b]['matrix'], dtype=float)[:3, 3]-origin
            length2 = float(axis@axis)
            if not np.isfinite(length2) or length2 < 1e-12:
                continue
            helpers = []
            for name, bone in bones.items():
                compact = ''.join(c.lower() for c in name if c.isalnum())
                # Only side branches on the reviewed segment. End markers,
                # unrelated controls and the next anatomical joint cannot act
                # as extra deformation joints merely because of their names.
                if (name in primary or bone.get('parent') != a or bone.get('deform') is False
                        or not ('twist' in compact or '捩' in compact or compact.endswith('roll'))
                        or any(x in compact for x in ('end', 'notwist', 'weapon', 'prop', 'cloth', 'hair', 'ctrl', 'control'))):
                    continue
                delta = np.asarray(bone['matrix'], dtype=float)[:3, 3]-origin
                t = float(delta@axis)/length2
                if .1 <= t <= .9 and float((delta-axis*t)@(delta-axis*t))/length2 <= .08**2:
                    helpers.append((t, name))
            helpers.sort()
            if not helpers or any(y[0]-x[0] < 1e-4 for x, y in zip(helpers, helpers[1:])):
                continue
            names = {a, *(n for _, n in helpers)}
            eligible = {source_roles[role]} if mapping.get(source_roles[role]) == a else set()
            eligible.update(n for n, item in matched.items() if item['kind'] == 'twist'
                            and item['role'] == role and mapping.get(n) in names)
            if eligible:
                result.append({'role': role, 'base': a, 'origin': origin, 'axis': axis,
                               'length2': length2, 'helpers': helpers, 'sources': eligible,
                               'upper': start == 'upperarm'})
    return result


def distribution(segment, t):
    """Continuous weights in normalized segment coordinates, not bone indices."""
    base = segment['base']
    helpers = segment['helpers']
    # The upper arm keeps its shoulder rotation as the dominant influence.
    # The forearm transitions to the distal twist joint near the wrist, as in
    # the supplied reference; existing hand/finger weights remain untouched.
    anchors = [(0., base), *helpers, (1., base if segment['upper'] else helpers[-1][1])]
    for (left, a), (right, b) in zip(anchors, anchors[1:]):
        if t <= right:
            u = min(1., max(0., (t-left)/(right-left)))
            u = u*u*(3.-2.*u)
            values = {a: 1.-u}
            values[b] = values.get(b, 0.)+u
            if segment['upper']:
                values = {n: w*.35 for n, w in values.items()}
                values[base] = values.get(base, 0.)+.65
            return {n: w for n, w in values.items() if w > 1e-12}
    return {base: 1.}


def redistribute(rows, points, mapping, segments, limit=4, protected_sources=()):
    """Move arm-only weight mass; source data and unrelated weights are read-only."""
    if len(rows) != len(points) or not np.isfinite(points).all():
        raise ValueError('Arm skinning requires one finite position per skin row.')
    by_source = {name: i for i, segment in enumerate(segments) for name in segment['sources']}
    protected_sources = set(protected_sources)
    result, changed, outside, protected, limited = [], 0, 0, 0, 0
    per_segment = {segment['role']: 0 for segment in segments}
    for row, point in zip(rows, points):
        merged, groups = {}, {}
        for name, weight in row:
            if weight <= 0:
                continue
            dest = mapping[name]
            merged[dest] = merged.get(dest, 0.)+weight
            if name in by_source:
                group = groups.setdefault(by_source[name], {})
                group[dest] = group.get(dest, 0.)+weight
        before = merged.copy()
        if any(n in protected_sources and w > 0 for n, w in row):
            protected += 1
            result.append(list(before.items()))
            continue
        if len(before) > limit:
            limited += 1
            result.append(list(before.items()))
            continue
        total = sum(merged.values())
        adjusted = []
        for index, group in groups.items():
            segment = segments[index]
            mass = sum(group.values())
            if mass < .25*total:
                continue
            delta = np.asarray(point)-segment['origin']
            t = float(delta@segment['axis'])/segment['length2']
            radial2 = float((delta-t*segment['axis'])@(delta-t*segment['axis']))/segment['length2']
            # Do not turn remote arm-following cloth/attachments into arm skin.
            if not 0. <= t <= 1. or radial2 > .30**2:
                outside += 1
                continue
            for name, weight in group.items():
                merged[name] -= weight
            # Fade into the authored wrist crease. This keeps the spatial
            # boundary continuous when a vertex lies just beyond the segment.
            fade = min(1., (1.-t)/.08)
            fade = fade*fade*(3.-2.*fade)
            for name, weight in group.items():
                merged[name] = merged.get(name, 0.)+(1.-fade)*weight
            for name, weight in distribution(segment, t).items():
                merged[name] = merged.get(name, 0.)+fade*mass*weight
            adjusted.append(segment['role'])
        merged = {n: max(0., w) for n, w in merged.items() if w > 1e-12}
        # Keep the existing seam when smoothing would exceed its influence
        # budget. Never prune a finger/torso/other-region influence to make
        # room for extra arm helpers, or renormalize that unrelated weight.
        if len(merged) > limit:
            limited += 1
            result.append(list(before.items()))
            continue
        if abs(sum(merged.values())-total) > max(1., total)*1e-10:
            raise ValueError('Arm skinning changed total vertex influence.')
        changed += any(abs(merged.get(n, 0.)-before.get(n, 0.)) > 1e-8 for n in set(merged)|set(before))
        for role in adjusted:
            per_segment[role] += 1
        result.append(list(merged.items()))
    return result, {'policy': POLICY, 'adjusted_vertices': changed,
                    'segment_vertices': per_segment, 'outside_limb_skipped': outside,
                    'physics_vertices_preserved': protected, 'influence_budget_preserved': limited,
                    'target_binds_modified': False, 'geometry_modified': False}


# Thigh twist skinning (deadlock-preparation fitting.rs THIGH_TWIST, switched
# off; the job says it with thigh_twist, absent means off). The hero's thighs
# carry two twist joints that the hero's own model turns back against the
# thigh's twist (TWIST fully, TWIST1 half) while the leg swings, and the hero's
# skin near the hip sits mostly on the first of them. A model's thigh skin
# moves the same way: near the hip most of it onto the first twist joint, then
# onto the second, back to the thigh at the knee (thigh_shares). Only where the
# hero has exactly that layout; kept moving-part skin and the influence budget
# are left as they are.
THIGH_POLICY = 'thigh-twist-skinning-v1'


def thigh_plan(target, roles):
    """Each thigh with exactly two twist joints along it, in order down the thigh."""
    bones = {b['name']: b for b in target}
    result = []
    for side in ('L', 'R'):
        role = 'thigh_'+side
        a, b = roles.get(role), roles.get('shin_'+side)
        if a not in bones or b not in bones:
            continue
        origin = np.asarray(bones[a]['matrix'], dtype=float)[:3, 3]
        axis = np.asarray(bones[b]['matrix'], dtype=float)[:3, 3]-origin
        length2 = float(axis@axis)
        if not np.isfinite(length2) or length2 < 1e-12:
            continue
        helpers = []
        for name, bone in bones.items():
            compact = ''.join(c.lower() for c in name if c.isalnum())
            if (bone.get('parent') != a or bone.get('deform') is False or 'twist' not in compact
                    or any(x in compact for x in ('end', 'notwist', 'cloth', 'ctrl', 'control'))):
                continue
            delta = np.asarray(bone['matrix'], dtype=float)[:3, 3]-origin
            t = float(delta@axis)/length2
            if .1 <= t <= .9 and float((delta-axis*t)@(delta-axis*t))/length2 <= .08**2:
                helpers.append((t, name))
        helpers.sort()
        if len(helpers) != 2 or helpers[1][0]-helpers[0][0] < 1e-4:
            continue
        result.append({'role': role, 'base': a, 'origin': origin, 'axis': axis, 'length2': length2,
                       'helpers': [n for _, n in helpers]})
    return result


def thigh_shares(t):
    """The shares of a vertex's thigh weight that move to the first and second
    twist joint at t along the thigh (0 at the hip joint, 1 at the knee; above
    the hip counts as 0): 0.9 to the first down to halfway, then falling to 0
    at three quarters; the second rising from halfway to 0.6 at three quarters
    and falling to 0 at the knee."""
    t = min(1., max(0., t))
    first = .9 if t < .5 else min(.9, max(0., .9-(t-.5)*3.6))
    second = 0. if t < .5 else ((t-.5)*2.4 if t < .75 else min(.6, max(0., .6-(t-.75)*2.4)))
    return first, second


def thigh_weights(rows, points, mapping, segments, limit=4, protected=()):
    """Move thigh weight onto the thigh's twist joints (thigh_shares). Rows come
    in any bone names that mapping turns into the hero's; the result is in the
    hero's names."""
    if len(rows) != len(points) or not np.isfinite(points).all():
        raise ValueError('Thigh skinning requires one finite position per skin row.')
    protected = set(protected)
    result, changed, kept_parts, limited = [], 0, 0, 0
    per_segment = {segment['role']: 0 for segment in segments}
    for row, point in zip(rows, points):
        merged = {}
        for name, weight in row:
            if weight > 0:
                merged[mapping[name]] = merged.get(mapping[name], 0.)+weight
        before = merged.copy()
        if any(weight > 0 and (name in protected or mapping[name] in protected) for name, weight in row):
            kept_parts += any(before.get(s['base'], 0.) > 0 for s in segments)
            result.append(list(before.items()))
            continue
        total = sum(merged.values())
        moved = []
        for segment in segments:
            mass = merged.get(segment['base'], 0.)
            if mass <= 0:
                continue
            delta = np.asarray(point)-segment['origin']
            first, second = thigh_shares(float(delta@segment['axis'])/segment['length2'])
            if first+second <= 0:
                continue
            upper, lower = segment['helpers']
            merged[segment['base']] = mass*(1.-first-second)
            merged[upper] = merged.get(upper, 0.)+mass*first
            merged[lower] = merged.get(lower, 0.)+mass*second
            moved.append(segment['role'])
        merged = {n: w for n, w in merged.items() if w > 1e-12}
        if len(merged) > limit:
            limited += bool(moved)
            result.append(list(before.items()))
            continue
        if abs(sum(merged.values())-total) > max(1., total)*1e-10:
            raise ValueError('Thigh skinning changed total vertex influence.')
        if moved:
            changed += 1
            for role in moved:
                per_segment[role] += 1
        result.append(list(merged.items()))
    return result, {'policy': THIGH_POLICY, 'adjusted_vertices': changed, 'segment_vertices': per_segment,
                    'physics_vertices_preserved': kept_parts, 'influence_budget_preserved': limited,
                    'target_binds_modified': False, 'geometry_modified': False}


# Hip helper skinning (deadlock-preparation fitting.rs HIP_HELPERS, a project's
# choice; the job says it with hip_helpers, absent means off). Some models carry
# helper joints by each hip, hung from their own pelvis, that their own rig
# turns along with the thigh. The hero has none, so the mapping folds them into
# the pelvis, and the skin they hold at the top of the thigh stays with the
# pelvis when the thigh rises, which dents the leg there. A hip helper is a
# joint with no children hung straight from the model's pelvis, mapped to the
# hero's pelvis, not a kept moving part, within HIP_HELPER_REACH of a thigh's
# length from that thigh's joint and on that thigh's side of the body's middle
# (hip_helper_plan); HIP_HELPER_SHARE of its skin follows that thigh instead,
# as a helper turning halfway with it would (hip_helper_rows). Some rigs hang
# their hip helpers one joint lower, from a lower-body joint that hangs straight
# from the pelvis and is itself folded into the hero's pelvis. Such a helper is
# taken only when it sits at a thigh's joint (within HIP_HELPER_NEAR of the
# thigh's length), so that buttock, skirt and other joints near the hip are
# not; all of its skin follows the thigh (hip_helper_full). Weights only: the
# rest shape is still made from the model's own weights.
HIP_POLICY = 'hip-helper-skinning-v1'
HIP_HELPER_SHARE = .5
HIP_HELPER_REACH = .35
HIP_HELPER_NEAR = .05


def hip_helper_plan(points, parents, mapping, source_roles, target_roles, kept=()):
    """Each hip helper's name with the model's thigh bone it follows. points
    gives each model bone's rest position."""
    pelvis, hero_pelvis = source_roles.get('pelvis'), target_roles.get('pelvis')
    if pelvis is None or hero_pelvis is None:
        return {}
    hips = {}
    for side in ('L', 'R'):
        thigh, shin = source_roles.get('thigh_'+side), source_roles.get('shin_'+side)
        if thigh not in points or shin not in points:
            return {}
        joint = np.asarray(points[thigh], dtype=float)
        hips[side] = (thigh, joint, float(np.linalg.norm(np.asarray(points[shin], dtype=float)-joint)))
    middle = (hips['L'][1]+hips['R'][1])/2.
    with_children = {parent for parent in parents.values() if parent}
    kept = set(kept)
    # Lower-body joints: hung straight from the pelvis and folded into the hero's pelvis.
    lower = {name for name, parent in parents.items() if parent == pelvis and mapping.get(name) == hero_pelvis}
    plan = {}
    for name, parent in sorted(parents.items()):
        if ((parent != pelvis and parent not in lower) or name in with_children or name in kept or name not in points
                or mapping.get(name) != hero_pelvis):
            continue
        reach = HIP_HELPER_REACH if parent == pelvis else HIP_HELPER_NEAR
        at = np.asarray(points[name], dtype=float)
        for thigh, joint, length in hips.values():
            out = joint-middle
            half2 = float(out@out)
            if not np.isfinite(length) or length <= 1e-9 or half2 <= 1e-12:
                continue
            if np.linalg.norm(at-joint) <= reach*length and float((at-middle)@out) >= .5*half2:
                plan[name] = thigh
    return plan


def hip_helper_full(plan, parents, source_roles):
    """The hip helpers of the plan hung below a lower-body joint, not straight
    from the pelvis: all of their skin follows the thigh."""
    pelvis = source_roles.get('pelvis')
    return {name for name in plan if parents.get(name) != pelvis}


def hip_helper_rows(rows, plan, full=()):
    """Rows (model bone names) with HIP_HELPER_SHARE of each hip helper's
    weight moved onto the thigh it follows, all of it for a helper in full;
    the total weight is unchanged."""
    result, changed = [], 0
    for row in rows:
        if not any(name in plan and weight > 0 for name, weight in row):
            result.append(row)
            continue
        moved = []
        for name, weight in row:
            if name in plan and weight > 0 and name in full:
                moved.append((plan[name], weight))
            elif name in plan and weight > 0:
                moved.append((name, weight*(1.-HIP_HELPER_SHARE)))
                moved.append((plan[name], weight*HIP_HELPER_SHARE))
            else:
                moved.append((name, weight))
        changed += 1
        result.append(moved)
    return result, {'policy': HIP_POLICY, 'adjusted_vertices': changed,
                    'target_binds_modified': False, 'geometry_modified': False}


# Hip blend skinning (deadlock-preparation fitting.rs HIP_BLEND, a project's
# choice; the job says it with hip_blend, absent means off). Where a model's own skin
# passes from the pelvis to the thigh in a narrow band at the hip, the top of
# the thigh stays with the pelvis when the thigh rises high and the hip dents.
# The hero's own skin shares the hip between pelvis and thigh over a wider,
# smoother band. On a vertex held by the pelvis and one thigh (the thigh and
# its twist joints) alone, near that thigh (within HIP_BLEND_REACH thigh
# lengths of its line, not below its knee) and on its side of the body's
# middle, the thigh's share is raised to at least HIP_BLEND_SHARES at its
# height above the hip joint (in thigh lengths; between the knots it is read
# along a straight line), faded out toward the body's middle between
# HIP_BLEND_MIDDLE (in half the width between the hip joints, from the hip
# joint toward the middle). A share is never lowered, kept moving parts keep
# their weights, and a vertex that would need more joints than the influence
# limit keeps its own. Weights only: the rest shape is still made from the
# model's own weights. Works with or without hip helper joints.
HIP_BLEND_POLICY = 'hip-blend-skinning-v1'
HIP_BLEND_SHARES = ((-.45, .9), (-.2, .75), (0., .45), (.12, .15), (.2, 0.))
HIP_BLEND_MIDDLE = (-.9, -.4)
HIP_BLEND_REACH = .6


def hip_blend_plan(target, target_roles, source_roles, mapping):
    """Each thigh's hip blend: the hero's pelvis, the thigh's joints in the
    hero, the model's thigh bone, and the hip's frame (the hip joint, up as
    against both thighs, outward from the body's middle)."""
    bones = {b['name']: b for b in target}
    pelvis = target_roles.get('pelvis')
    if pelvis not in bones:
        return []
    hips = {}
    for side in ('L', 'R'):
        thigh, shin = target_roles.get('thigh_'+side), target_roles.get('shin_'+side)
        own = source_roles.get('thigh_'+side)
        if thigh not in bones or shin not in bones or own is None or mapping.get(own) != thigh:
            return []
        origin = np.asarray(bones[thigh]['matrix'], dtype=float)[:3, 3]
        knee = np.asarray(bones[shin]['matrix'], dtype=float)[:3, 3]
        length = float(np.linalg.norm(knee-origin))
        if not np.isfinite(length) or length < 1e-9:
            return []
        hips[side] = (thigh, own, origin, (knee-origin)/length, length)
    up = -(hips['L'][3]+hips['R'][3])
    half = float(np.linalg.norm(hips['L'][2]-hips['R'][2]))/2.
    if float(np.linalg.norm(up)) < 1e-9 or half < 1e-9:
        return []
    up = up/np.linalg.norm(up)
    middle = (hips['L'][2]+hips['R'][2])/2.
    result = []
    for side, (thigh, own, origin, axis, length) in hips.items():
        out = origin-middle
        out = out-up*float(out@up)
        if float(np.linalg.norm(out)) < 1e-9:
            return []
        chain = {thigh}
        for name, bone in bones.items():
            compact = ''.join(c.lower() for c in name if c.isalnum())
            if bone.get('parent') == thigh and 'twist' in compact:
                chain.add(name)
        result.append({'role': 'thigh_'+side, 'pelvis': pelvis, 'chain': chain, 'own': own, 'origin': origin,
                       'axis': axis, 'length': length, 'up': up, 'out': out/np.linalg.norm(out), 'half': half})
    return result


def hip_blend_share(height, middle):
    """The least thigh share at a height above the hip joint (in thigh
    lengths) and a place toward the body's middle (in half hip widths)."""
    xs = [x for x, _ in HIP_BLEND_SHARES]
    ys = [y for _, y in HIP_BLEND_SHARES]
    fade = min(1., max(0., (middle-HIP_BLEND_MIDDLE[0])/(HIP_BLEND_MIDDLE[1]-HIP_BLEND_MIDDLE[0])))
    return float(np.interp(height, xs, ys))*fade*fade*(3.-2.*fade)


def hip_blend_rows(rows, points, mapping, plan, limit=4, protected=()):
    """Rows (model bone names) with each thigh's share at the hip raised to
    hip_blend_share; the weight comes from the bones the pelvis holds and goes
    to the thigh's bones in proportion (to the model's thigh bone when the
    thigh holds none); the total weight is unchanged."""
    if len(rows) != len(points) or not np.isfinite(points).all():
        raise ValueError('Hip blend skinning requires one finite position per skin row.')
    protected = set(protected)
    result, changed, kept_parts, limited = [], 0, 0, 0
    per_side = {segment['role']: 0 for segment in plan}
    for row, point in zip(rows, points):
        if any(weight > 0 and (name in protected or mapping[name] in protected) for name, weight in row):
            kept_parts += 1
            result.append(row)
            continue
        weights = {}
        for name, weight in row:
            if weight > 0:
                weights[name] = weights.get(name, 0.)+weight
        total = sum(weights.values())
        moved = None
        for segment in plan:
            rel = np.asarray(point, dtype=float)-segment['origin']
            along = float(rel@segment['axis'])
            if float(np.linalg.norm(rel-segment['axis']*along)) >= HIP_BLEND_REACH*segment['length']:
                continue
            if along > segment['length']:
                continue  # below the knee is not near the thigh
            middle = float(rel@segment['out'])/segment['half']
            if middle <= HIP_BLEND_MIDDLE[0]:
                continue
            pelvis = [n for n in weights if mapping[n] == segment['pelvis']]
            chain = [n for n in weights if mapping[n] in segment['chain']]
            held, thigh = sum(weights[n] for n in pelvis), sum(weights[n] for n in chain)
            if held+thigh <= 0 or held+thigh < .98*total:
                continue
            want = hip_blend_share(float(rel@segment['up'])/segment['length'], middle)
            add = min(held, (want-thigh/(held+thigh))*(held+thigh))
            if add <= 1e-12:
                continue
            moved = dict(weights)
            for n in pelvis:
                moved[n] -= add*weights[n]/held
            if thigh > 0:
                for n in chain:
                    moved[n] += add*weights[n]/thigh
            else:
                moved[segment['own']] = moved.get(segment['own'], 0.)+add
            moved = {n: w for n, w in moved.items() if w > 1e-12}
            if len({mapping[n] for n in moved}) > limit:
                limited += 1
                moved = None
                break
            if abs(sum(moved.values())-total) > max(1., total)*1e-10:
                raise ValueError('Hip blend skinning changed total vertex influence.')
            per_side[segment['role']] += 1
            break
        if moved is None:
            result.append(row)
            continue
        changed += 1
        result.append(list(moved.items()))
    return result, {'policy': HIP_BLEND_POLICY, 'adjusted_vertices': changed, 'side_vertices': per_side,
                    'physics_vertices_preserved': kept_parts, 'influence_budget_preserved': limited,
                    'target_binds_modified': False, 'geometry_modified': False}
