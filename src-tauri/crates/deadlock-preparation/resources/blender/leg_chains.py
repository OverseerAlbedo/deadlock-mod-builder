"""Parallel deform-leg equivalence, mirrored by the Rust suggestion/review gate.

Every joint must match a complete same-side chain within 0.5% of leg length.
Unrelated helper, IK, shadow and secondary names do not qualify. A weighted
bone that takes a leg joint's whole rotation in the source rig (`append`,
ratio 1) is parallel to that joint wherever it sits.
"""
from algorithms import name_role
import numpy as np

POLICY = 'parallel-leg-skin-chains-v1'
PARTS = ('thigh', 'shin', 'foot')


_ROLES = {}


def _role(name):
    name = name.rsplit(':', 1)[-1].removeprefix('DEF-')
    found = name_role(name)
    if found and found.split('_')[0] in PARTS:
        return found
    compact = ''.join(c.lower() if c.isascii() else c for c in name if c.isalnum())
    for side in ('L', 'R'):
        for part, base in zip(PARTS, ('足', 'ひざ', '足首')):
            for suffix in ('', 'd'):
                if compact in (base + suffix + side.lower(), ('左' if side == 'L' else '右') + base + suffix):
                    return part + '_' + side
    return None


def role(name):
    """_role, remembered per name."""
    try:
        return _ROLES[name]
    except KeyError:
        found = _ROLES[name] = _role(name)
        return found


WHOLE_COPY = 1e-3


def _copied(bone):
    """(copied bone, ratio) from the inspection's `append` record, or None."""
    link = bone.get('append')
    if not isinstance(link, dict) or not isinstance(link.get('from'), str):
        return None
    ratio = link.get('ratio')
    if isinstance(ratio, bool) or not isinstance(ratio, (int, float)) or not np.isfinite(ratio):
        return None
    return link['from'], float(ratio)


def equivalents(bones, roles, weighted):
    """Parallel joints of whole chains, then bones that take the whole rotation
    of a leg joint (or of a joint already parallel to one) when their parent
    moves like the copied joint's parent. Keep in sync with leg_chains.rs."""
    result = equivalent_chains(bones, roles)
    if not roles.get('pelvis'):
        return result
    names = {b['name']: b for b in bones}
    weighted = set(weighted)
    legs = [roles[p + '_' + side] for side in ('L', 'R') for p in PARTS if roles.get(p + '_' + side)]
    role_bones = set(roles.values())

    def whole(bone):
        link = _copied(bone)
        return link[0] if link and abs(link[1] - 1.) <= WHOLE_COPY else None

    def moves_like(name):
        if name is None:
            return None
        current = name
        for _ in range(len(bones) + 1):
            if current in result:
                return result[current]
            source = whole(names[current]) if current in names else None
            if source is None or source not in names:
                break
            current = source
        return current
    while True:
        changed = False
        for bone in bones:
            name = bone['name']
            if (name in result or name in role_bones or bone.get('deform', True) is False
                    or name not in weighted):
                continue
            source = whole(bone)
            if source is None or source not in names:
                continue
            if source in legs:
                primary = source
            elif result.get(source) in legs:
                primary = result[source]
            else:
                continue
            if moves_like(bone.get('parent')) != moves_like(names[source].get('parent')):
                continue
            result[name] = primary
            changed = True
        if not changed:
            return result


def equivalent_chains(bones, roles):
    names = {b['name']: b for b in bones}
    def ancestor(parent, child):
        seen = set()
        while child in names and child not in seen:
            if child == parent:
                return True
            seen.add(child)
            child = names[child].get('parent')
        return False
    def distance(a, b):
        return float(np.linalg.norm(np.asarray(a['position']) - b['position']))
    result = {}
    pelvis = roles.get('pelvis')
    if not pelvis:
        return result
    for side in ('L', 'R'):
        selected = [names.get(roles.get(p + '_' + side)) for p in PARTS]
        if any(b is None for b in selected):
            continue
        if not all(ancestor(a['name'], b['name']) for a, b in zip(selected, selected[1:])):
            continue
        length = sum(distance(a, b) for a, b in zip(selected, selected[1:]))
        if not np.isfinite(length) or length < 1e-7:
            continue
        choices = [[b for b in bones if b.get('deform', True) is not False
                    and role(b['name']) == p + '_' + side
                    and np.isfinite(b['position']).all()
                    and ancestor(pelvis, b['name'])] for p in PARTS]
        if any(len(c) > 16 for c in choices):
            continue
        for a in choices[0]:
            for b in choices[1]:
                for c in choices[2]:
                    chain = (a, b, c)
                    if not all(ancestor(x['name'], y['name']) and distance(x, y) > 1e-7
                               for x, y in zip(chain, chain[1:])):
                        continue
                    if all(distance(x, y) <= length * .005 for x, y in zip(chain, selected)):
                        result.update((x['name'], y['name']) for x, y in zip(chain, selected) if x['name'] != y['name'])
    return result
