"""The rest of flat sheets (`deadlock-preparation/src/sheets.rs`): each re-hung sheet is draped as cloth.

From where the fit carries each bone, the sheet hangs from its pinned rows under gravity and comes to rest on the
body: rods are the model's joints at their source length times the fit's scale (the joints are locked in the source,
so the cloth does not stretch), solved by Jacobi passes in sorted order (the same result in every run), with a fixed
gravity step per iteration and then a finish without it. The body is the model's own pinned (kinematic) rigid bodies,
each carried to the hero by its bone's fit; a sheet bone never collides with a body it starts inside in the source.
Bend limits along each column AND across each row keep a sleeve's tube from folding flat (creases). Each bone then
turns with its neighbourhood (the rotation that best maps its source neighbour offsets onto the settled ones).

drape(plan, source, maps, unit_scale) -> (rest maps of the sheet bones, audit)
"""
import numpy as np

# The drape's settings (they balance creases, link strain and the bodies reached).
OPTIONS = {'gravity_step': 0.02, 'iterations': 1500, 'finish_iterations': 2000, 'passes': 8, 'margin': 0.3,
           'bend_degrees': 25., 'bend_across_degrees': 15.}
POLICY = 'flat-joint-sheet-drape-v1'


def _kabsch(a, b):
    h = a.T @ b
    u, _, vt = np.linalg.svd(h)
    d = np.sign(np.linalg.det(vt.T @ u.T)) or 1.0
    return vt.T @ np.diag([1., 1., d]) @ u.T


def _scale(m):
    return abs(np.linalg.det(np.asarray(m, dtype=float)[:3, :3])) ** (1. / 3.)


def drape(plan, source, maps, unit_scale):
    src = lambda n: np.asarray(source[n], dtype=float)[:3, 3]
    sheet, pins, links = set(), set(), set()
    for s in plan['sheets']:
        for x, p in s['parents'].items():
            links.add(tuple(sorted((x, p))))
        for a, b in s['cross_links']:
            links.add(tuple(sorted((a, b))))
        for x, p in s['pin_links']:
            links.add(tuple(sorted((x, p))))
            pins.add(p)
        sheet.update(s['bones'])
    # Released pins start fixed here; the drape frees them (they are sheet bones at Analyze).
    released = set(plan.get('released_pins', []))
    sheet -= released
    pins |= released
    sheet = {n for n in sheet if n in maps and n in source}
    pins = {n for n in pins if n in maps and n in source}
    # Sorted, so the settle is the same in every run (a set's order is not).
    links = [(a, b) for a, b in sorted(links) if (a in sheet or a in pins) and (b in sheet or b in pins) and (a in sheet or b in sheet)]
    names = sorted(sheet | pins)
    index = {n: i for i, n in enumerate(names)}
    P = np.array([src(n) for n in names])
    X = np.array([(np.asarray(maps[n], dtype=float) @ np.r_[src(n), 1.])[:3] for n in names])
    fixed = np.array([n not in sheet for n in names])
    return _drape(plan, maps, names, index, P, X, fixed, sheet, pins, released, links, unit_scale, OPTIONS)


def _bodies(maps, unit_scale):
    import bpy
    import source_helpers
    _, bindings = source_helpers._classify(list(bpy.data.objects))
    out, skipped = [], []
    for obj, (rig, bone) in sorted(bindings.items(), key=lambda kv: kv[0].name):
        rb = obj.rigid_body
        if rb is None or (rb.type == 'ACTIVE' and not rb.kinematic) or bone not in maps:
            continue
        mw = np.array(obj.matrix_world, dtype=float)
        dims = np.array(obj.dimensions, dtype=float) * unit_scale
        c = mw[:3, 3] * unit_scale
        axis = mw[:3, 2] / (np.linalg.norm(mw[:3, 2]) or 1.)
        if rb.collision_shape == 'SPHERE':
            r, half = dims.max() / 2., 0.
        elif rb.collision_shape == 'CAPSULE':
            r = max(dims[0], dims[1]) / 2.; half = max(dims[2] / 2. - r, 0.)
        else:
            skipped.append(obj.name); continue
        out.append({'name': obj.name, 'bone': bone, 'c': c, 'axis': axis, 'half': half, 'r': r})
    return out, skipped


def _segment_distance(X, c, axis, half):
    d = X - c
    t = np.clip(d @ axis, -half, half)
    return np.linalg.norm(d - t[:, None] * axis[None, :], axis=1), t


def _drape(plan, maps, names, index, P, X, fixed, sheet, pins, released, links, unit_scale, options):
    gravity = float(options.get('gravity_step', 0.05))
    iterations = int(options.get('iterations', 1500))
    finish = int(options.get('finish_iterations', 300))
    passes = int(options.get('passes', 2))
    margin = float(options.get('margin', 0.3))
    omega = float(options.get('omega', 1.0))
    slack = float(options.get('slack', 0.0))
    scale = float(np.median([_scale(maps[n]) for n in sheet]))
    X = X.copy(); X0 = X.copy()
    # Released pins hang as cloth here (they are sheet nodes at Analyze).
    for n in released:
        if n in index:
            fixed[index[n]] = False
    free = ~fixed
    L = np.array([np.linalg.norm(P[index[a]] - P[index[b]]) * scale for a, b in links])
    A = np.array([index[a] for a, _ in links]); B = np.array([index[b] for _, b in links])

    def strain(Y):
        d = np.linalg.norm(Y[A] - Y[B], axis=1)
        r = np.abs(d / np.maximum(L, 1e-9) - 1.)
        return float(np.percentile(r, 95)), float(r.max())
    before = strain(X)
    bodies, skipped = _bodies(maps, unit_scale)
    cloth_bones = set(names)
    bodies = [b for b in bodies if b['bone'] not in cloth_bones]
    # Which sheet each node belongs to.
    member = np.full(len(names), -1)
    for k, s in enumerate(plan['sheets']):
        for n in list(s['bones']) + [p for _, p in s['pin_links']]:
            if n in index:
                member[index[n]] = k
    source_dynamic = np.array([n in sheet for n in names])  # before the released pins were freed here
    for n in released:
        if n in index:
            source_dynamic[index[n]] = False
    hero = []
    for b in bodies:
        M = np.asarray(maps[b['bone']], dtype=float); s = _scale(M); R = M[:3, :3] / s
        a = R @ b['axis']; a /= (np.linalg.norm(a) or 1.)
        hero.append({'c': (M @ np.r_[b['c'], 1.])[:3], 'axis': a, 'half': b['half'] * s, 'r': b['r'] * s, 'name': b['name'], 'bone': b['bone']})
    mask = np.zeros((len(names), len(hero)), dtype=bool)
    # A node skips only the bodies it starts inside in the source pose (the author's sleeves sit inside the arm
    # bodies, so in MMD they never collide with them).
    excluded = []
    for j, b in enumerate(bodies):
        dist, _ = _segment_distance(P, b['c'], b['axis'], b['half'])
        inside = (dist < b['r']) & source_dynamic
        mask[:, j] = free & (member >= 0) & ~inside
        if inside.any():
            excluded.append(['nodes', int(inside.sum()), b['name'], b['bone']])
    touched = np.zeros(len(names), dtype=bool)
    # Bend limits along each column (the MMD joints are locked with angular springs): grandparent to child no
    # shorter than the chord at the rest bend plus bend_degrees, no longer than both links laid straight.
    bend = float(options.get('bend_degrees', 0.))
    hinges = []
    if bend > 0:
        tree = {}
        for s in plan['sheets']:
            tree.update(s['parents'])
        for c, p in sorted(tree.items()):
            g = tree.get(p)
            if g is None or c not in index or p not in index or g not in index or not free[index[c]]:
                continue
            u = (P[index[p]] - P[index[g]]) * scale; v = (P[index[c]] - P[index[p]]) * scale
            a, b = np.linalg.norm(u), np.linalg.norm(v)
            if a < 1e-9 or b < 1e-9:
                continue
            rest = np.arccos(np.clip(u @ v / (a * b), -1., 1.))
            lim = min(rest + np.radians(bend), np.pi - 0.05)
            lo = min(np.sqrt(max(a * a + b * b + 2 * a * b * np.cos(lim), 0.)), np.linalg.norm(u + v))
            hinges.append((index[g], index[c], lo, a + b))
    # Bend limits ACROSS each row as well. The rows of a sleeve close into a tube; with rods alone the tube folds flat
    # under gravity (creases, and a strip that motion then turns over). Each sheet bone with a same-row cross neighbour on both sides
    # (the pair most nearly opposite in the source) gets the same kind of limit as along its column: the two
    # neighbours no closer than the chord at the source turn plus bend_across_degrees, no further than laid straight.
    across = float(options.get('bend_across_degrees', 0.))
    row_hinges = 0
    if across > 0:
        for s in plan['sheets']:
            hops = s.get('hops', {})
            near = {}
            for a, b in s['cross_links']:
                if a in index and b in index and hops.get(a) is not None and hops.get(a) == hops.get(b):
                    near.setdefault(a, []).append(b); near.setdefault(b, []).append(a)
            for c in sorted(near):
                if not free[index[c]]:
                    continue
                best = None
                ns = sorted(near[c])
                for i, a in enumerate(ns):
                    for b in ns[i + 1:]:
                        u = (P[index[a]] - P[index[c]]) * scale; v = (P[index[b]] - P[index[c]]) * scale
                        la, lb = np.linalg.norm(u), np.linalg.norm(v)
                        if la < 1e-9 or lb < 1e-9:
                            continue
                        opening = np.arccos(np.clip(u @ v / (la * lb), -1., 1.))  # pi = straight on
                        if best is None or opening > best[0]:
                            best = (opening, a, b, la, lb, u, v)
                if best is None or best[0] < np.radians(90.):
                    continue
                opening, a, b, la, lb, u, v = best
                lim = max(opening - np.radians(across), 0.05)
                lo = min(np.sqrt(max(la * la + lb * lb - 2 * la * lb * np.cos(lim), 0.)), np.linalg.norm(u - v))
                hinges.append((index[a], index[b], lo, la + lb)); row_hinges += 1
    HA = np.array([h[0] for h in hinges], dtype=int); HB = np.array([h[1] for h in hinges], dtype=int)
    HL = np.array([h[2] for h in hinges]); HU = np.array([h[3] for h in hinges])
    for step in range(iterations + finish):
        if step < iterations:
            X[free, 2] -= gravity
        for _ in range(passes):
            d = X[A] - X[B]; dist = np.linalg.norm(d, axis=1)
            lo = L * (1. - slack)
            target = np.where(dist > L, L, np.where(dist < lo, lo, dist))
            corr = ((dist - target) / np.maximum(dist, 1e-9))[:, None] * d
            fa, fb = fixed[A], fixed[B]
            wa = np.where(fa, 0., np.where(fb, 1., 0.5)); wb = np.where(fb, 0., np.where(fa, 1., 0.5))
            delta = np.zeros_like(X); cnt = np.zeros(len(names))
            np.add.at(delta, A, -wa[:, None] * corr); np.add.at(delta, B, wb[:, None] * corr)
            np.add.at(cnt, A, (wa > 0).astype(float)); np.add.at(cnt, B, (wb > 0).astype(float))
            if len(HA):
                d = X[HA] - X[HB]; dist = np.linalg.norm(d, axis=1)
                target = np.clip(dist, HL, HU)
                corr = ((dist - target) / np.maximum(dist, 1e-9))[:, None] * d
                fa, fb = fixed[HA], fixed[HB]
                wa = np.where(fa, 0., np.where(fb, 1., 0.5)); wb = np.where(fb, 0., np.where(fa, 1., 0.5))
                np.add.at(delta, HA, -wa[:, None] * corr); np.add.at(delta, HB, wb[:, None] * corr)
                np.add.at(cnt, HA, (wa > 0).astype(float)); np.add.at(cnt, HB, (wb > 0).astype(float))
            X += omega * delta / np.maximum(cnt, 1.)[:, None]
        for j, h in enumerate(hero):
            rows = np.where(mask[:, j])[0]
            if not len(rows):
                continue
            dist, t = _segment_distance(X[rows], h['c'], h['axis'], h['half'])
            inside = dist < h['r'] + margin
            if not inside.any():
                continue
            r = rows[inside]; q = h['c'] + t[inside, None] * h['axis']
            v = X[r] - q; n = np.linalg.norm(v, axis=1)
            v = v / np.maximum(n, 1e-9)[:, None]
            X[r] = q + v * (h['r'] + margin)
            touched[r] = True
    after = strain(X)
    inside_after = 0
    for j, h in enumerate(hero):
        rows = np.where(mask[:, j])[0]
        if len(rows):
            dist, _ = _segment_distance(X[rows], h['c'], h['axis'], h['half'])
            inside_after += int((dist < h['r']).sum())
    moving = sorted(n for n in names if free[index[n]])
    nbrs = {n: [] for n in moving}
    for a, b in links:
        if a in nbrs: nbrs[a].append(b)
        if b in nbrs: nbrs[b].append(a)
    out, fallback = {}, 0
    for n in moving:
        i = index[n]
        m0 = np.asarray(maps[n], dtype=float)
        rot0 = m0[:3, :3] / _scale(m0)
        js = [index[o] for o in nbrs[n]]
        a = np.array([(P[j] - P[i]) * scale for j in js]) if js else np.zeros((0, 3))
        b = np.array([X[j] - X[i] for j in js]) if js else np.zeros((0, 3))
        if len(js) >= 2 and np.linalg.matrix_rank(a, tol=1e-6 * max(1e-9, np.abs(a).max())) >= 2:
            R = _kabsch(a, b)
        else:
            R = rot0; fallback += 1
        m = np.eye(4); m[:3, :3] = R * scale; m[:3, 3] = X[i] - (R * scale) @ P[i]
        out[n] = m
    moved = np.linalg.norm(X - X0, axis=1)[free]
    audit = {'policy': POLICY, 'options': {'gravity_step': gravity, 'iterations': iterations,
             'finish_iterations': finish, 'passes': passes, 'margin': margin, 'omega': omega, 'slack': slack},
             'bones': int(free.sum()), 'pins': int(fixed.sum()), 'links': len(links), 'scale': scale,
             'bodies': len(hero), 'bodies_skipped_shape': skipped, 'excluded_sheet_body_pairs': excluded,
             'strain_before_p95_max': before, 'strain_after_p95_max': after,
             'moved_mean_max_in': [float(moved.mean()), float(moved.max())] if len(moved) else [0., 0.],
             'touched_by_body': int(touched.sum()), 'inside_bodies_after': inside_after, 'row_hinges': row_hinges, 'column_hinges': len(hinges) - row_hinges, 'rotation_fallbacks': fallback}
    return out, audit
