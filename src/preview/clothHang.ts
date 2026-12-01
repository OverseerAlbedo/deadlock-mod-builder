/** Where a hanging hem piece hangs (Rust `deadlock_cloth::generated::hang`, which
 * this must equal; shared fixture `deadlock-cloth/tests/fixtures/hang-settle.json`).
 * A joint hanging below the last linked row of a long skirt with no transverse link
 * of its own swings down standing as far as the values in effect let it, so its
 * base's fixed turn is taken where the cloth hangs settled at its bind pose: the
 * connected cloth is settled with the solver step of `clothSolver.ts` (no
 * colliders, a fixed damping, a fixed number of ticks, rods in a fixed order), and
 * the piece is drawn, settled, as it is modelled against the row it hangs from. The
 * page computes it again whenever the Fine-tune values change. */

/** Ticks per second, constraint passes per tick, ticks and damping per second of the settle. */
export const SETTLE_HZ = 60, SETTLE_PASSES = 4, SETTLE_TICKS = 1000, SETTLE_DAMPING = 10;

export interface HangRod {a: number; b: number; min: number; max: number; weight0: number}
/** Nodes below `static_nodes` stay at their bind positions; the others carry the
 * game's values (attraction per step, gravity in in/s², travel in inches, 0 = free). */
export interface HangModel {static_nodes: number; positions: number[][]; attraction: number[]; gravity: number[]; travel: number[]; rods: HangRod[]}
/** A compact base's nodes: x from X0 to X1, y from Y0 to Y1. */
export interface HangNodes {x: number[]; y: number[]}
type M3 = number[][];

/** Node positions after settling the cloth connected to `from` at its bind pose. */
export function settle(m: HangModel, from: number[]): number[][] {
  const n = m.positions.length;
  const adjacent: number[][] = Array.from({length: n}, () => []);
  for (const r of m.rods) if (r.a < n && r.b < n) { adjacent[r.a].push(r.b); adjacent[r.b].push(r.a); }
  const inside = new Array<boolean>(n).fill(false);
  const todo = from.filter(i => i < n);
  while (todo.length) {
    const i = todo.pop()!;
    if (inside[i]) continue;
    inside[i] = true;
    if (i >= m.static_nodes) todo.push(...adjacent[i]);
  }
  const nodes: number[] = [];
  for (let i = m.static_nodes; i < n; i++) if (inside[i]) nodes.push(i);
  const lo = (r: HangRod) => Math.min(r.a, r.b), hi = (r: HangRod) => Math.max(r.a, r.b);
  const rods = m.rods.filter(r => r.a < n && r.b < n && inside[r.a] && inside[r.b])
    .sort((p, q) => (lo(p) - lo(q)) || (hi(p) - hi(q)) || (p.a - q.a) || (p.min - q.min) || (p.max - q.max) || (p.weight0 - q.weight0));
  const dt = 1 / SETTLE_HZ, g = dt * dt, keep = Math.max(0, 1 - SETTLE_DAMPING * dt);
  // Flat arrays for speed; the arithmetic is Rust's, step for step.
  const rest = Float64Array.from(m.positions.flat()), x = Float64Array.from(rest), prev = Float64Array.from(rest);
  const ra = Int32Array.from(rods, r => r.a * 3), rb = Int32Array.from(rods, r => r.b * 3);
  const rmin = Float64Array.from(rods, r => r.min), rmax = Float64Array.from(rods, r => r.max), rw = Float64Array.from(rods, r => r.weight0);
  for (let tick = 0; tick < SETTLE_TICKS; tick++) {
    for (const i of nodes) {
      const k = i * 3;
      const v0 = (x[k] - prev[k]) * keep, v1 = (x[k + 1] - prev[k + 1]) * keep, v2 = (x[k + 2] - prev[k + 2]) * keep;
      prev[k] = x[k]; prev[k + 1] = x[k + 1]; prev[k + 2] = x[k + 2];
      x[k] = x[k] + v0; x[k + 1] = x[k + 1] + v1; x[k + 2] = x[k + 2] + v2 - m.gravity[i] * g;
    }
    for (const i of nodes) {
      const a = m.attraction[i];
      if (a <= 0) continue;
      const k = i * 3;
      x[k] += a * (rest[k] - x[k]); x[k + 1] += a * (rest[k + 1] - x[k + 1]); x[k + 2] += a * (rest[k + 2] - x[k + 2]);
    }
    for (let pass = 0; pass < SETTLE_PASSES; pass++) {
      for (let r = 0; r < ra.length; r++) {
        const a = ra[r], b = rb[r];
        const d0 = x[b] - x[a], d1 = x[b + 1] - x[a + 1], d2 = x[b + 2] - x[a + 2];
        const l = Math.sqrt(d0 * d0 + d1 * d1 + d2 * d2);
        if (l < 1e-9) continue;
        let goal: number;
        if (l > rmax[r]) goal = rmax[r]; else if (l < rmin[r]) goal = rmin[r]; else continue;
        const c = (l - goal) / l, w = rw[r], w1 = 1 - w;
        x[a] += d0 * c * w; x[a + 1] += d1 * c * w; x[a + 2] += d2 * c * w;
        x[b] -= d0 * c * w1; x[b + 1] -= d1 * c * w1; x[b + 2] -= d2 * c * w1;
      }
      for (const i of nodes) {
        const t = m.travel[i];
        if (t <= 0) continue;
        const k = i * 3, d0 = x[k] - rest[k], d1 = x[k + 1] - rest[k + 1], d2 = x[k + 2] - rest[k + 2];
        const l = Math.sqrt(d0 * d0 + d1 * d1 + d2 * d2);
        if (l > t) { const f = t / l; x[k] = rest[k] + d0 * f; x[k + 1] = rest[k + 1] + d1 * f; x[k + 2] = rest[k + 2] + d2 * f; }
      }
    }
  }
  return Array.from({length: n}, (_, i) => [x[i * 3], x[i * 3 + 1], x[i * 3 + 2]]);
}

const subtract = (a: number[], b: number[]) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a: number[], b: number[]) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
function unit(a: number[]): number[] | null {
  const l = Math.sqrt(dot(a, a));
  return Number.isFinite(l) && l > 1e-12 ? a.map(v => v / l) : null;
}
/** A base's frame (columns x, y, z; rows of a 3x3), or null when it collapses. */
export function frame(p: number[][], b: HangNodes): M3 | null {
  const y = unit(subtract(p[b.y[1]], p[b.y[0]]));
  if (!y) return null;
  const raw = subtract(p[b.x[1]], p[b.x[0]]), along = dot(raw, y);
  const x = unit(raw.map((v, k) => v - y[k] * along));
  if (!x) return null;
  const z = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
  return [0, 1, 2].map(r => [x[r], y[r], z[r]]);
}
const mul = (a: M3, b: M3): M3 => [0, 1, 2].map(r => [0, 1, 2].map(c => a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c]));
const transpose = (a: M3): M3 => [0, 1, 2].map(r => [0, 1, 2].map(c => a[c][r]));

/** A hanging piece's adjustment and turn (3x3, rows), as Rust `hang::adjust`:
 * settled, it is drawn rotated as its parent row's base frame is from rest. */
export function hangAdjust(rest: number[][], settled: number[][], own: HangNodes, parent: HangNodes, orientation: M3): {adjust: M3; turn: M3} | null {
  const ownRest = frame(rest, own), ownSettled = frame(settled, own), parentRest = frame(rest, parent), parentSettled = frame(settled, parent);
  if (!ownRest || !ownSettled || !parentRest || !parentSettled) return null;
  const row = mul(parentSettled, transpose(parentRest));
  const adjust = mul(transpose(ownSettled), mul(row, orientation)), turn = mul(ownRest, mul(transpose(ownSettled), row));
  return [...adjust, ...turn].flat().every(Number.isFinite) ? {adjust, turn} : null;
}

/** Rotation matrix (rows) to a unit quaternion x, y, z, w rounded to float32, as the
 * build stores it (Rust `roll_lock::quat`; on a tie the last largest diagonal). */
export function quatOf(m: M3): number[] {
  const t = m[0][0] + m[1][1] + m[2][2];
  let q: number[];
  if (t > 0) {
    const s = Math.sqrt(t + 1) * 2;
    q = [(m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s, s / 4];
  } else {
    let i = 0;
    for (const k of [1, 2]) if (m[k][k] >= m[i][i]) i = k;
    const j = (i + 1) % 3, k = (i + 2) % 3;
    const s = Math.sqrt(Math.max(0, 1 + m[i][i] - m[j][j] - m[k][k])) * 2;
    q = [0, 0, 0, 0];
    q[i] = s / 4; q[j] = (m[j][i] + m[i][j]) / s; q[k] = (m[k][i] + m[i][k]) / s; q[3] = (m[k][j] - m[j][k]) / s;
  }
  const n = Math.sqrt(q.reduce((a, v) => a + v * v, 0));
  return q.map(v => Math.fround(v / n));
}
