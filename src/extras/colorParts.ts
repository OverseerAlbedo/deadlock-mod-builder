/** "This part only" for the Colors preview: which image pixels one part of the model covers, for
 * a color range with a `part` spot. The same rule as Rust `deadlock_project::color_parts` (the
 * build): a part is one connected piece of the meshes that use a material (triangles joined
 * through shared corners, corners welded by position to 1/WELD of a model unit); the pieces at a
 * spot are those with a triangle on it (within SPOT_REACH; texture coordinates repeat), all of
 * them when several show the same pixels; a range changes only pixels whose centre lies within
 * MASK_REACH pixels of a chosen triangle, at the size of the image. Only + − × ÷, square roots,
 * floor and comparisons on numbers widened from the meshes' 32-bit floats, in Rust's order, so
 * both agree bit for bit (shared fixture `src-tauri/crates/deadlock-components/tests/fixtures/color-parts.json`). */

export const WELD = 200;
export const SPOT_REACH = 1 / 1024;
export const MASK_REACH = 1;
export const MAX_REPEATS = 4;

/** One mesh of a material: positions (x, y, z), texture coordinates (u, v) and corner indices. */
export interface PartMesh { positions: Float32Array; uvs: Float32Array; indices: Uint32Array | number[] }
/** u0, v0, u1, v1, u2, v2. */
export type UvTriangle = [number, number, number, number, number, number];

/** The piece of every triangle (one list per mesh; -1: a corner index out of range). Numbered by
 * first triangle in mesh order, as Rust `color_parts::pieces`. */
export function pieces(meshes: PartMesh[]): Int32Array[] {
  const welded = new Map<string, number>();
  const cornerIds = meshes.map((mesh) => {
    const ids = new Int32Array(Math.floor(mesh.positions.length / 3));
    const key = (x: number) => Math.floor(x * WELD + 0.5);
    for (let k = 0; k < ids.length; k++) {
      const name = `${key(mesh.positions[3 * k])},${key(mesh.positions[3 * k + 1])},${key(mesh.positions[3 * k + 2])}`;
      let id = welded.get(name);
      if (id === undefined) { id = welded.size; welded.set(name, id); }
      ids[k] = id;
    }
    return ids;
  });
  const parent = new Int32Array(welded.size).map((_, k) => k);
  const find = (a: number) => { while (parent[a] !== a) { parent[a] = parent[parent[a]]; a = parent[a]; } return a; };
  const corners = (mesh: PartMesh, ids: Int32Array, t: number): [number, number, number] | null => {
    const at = (k: number) => { const i = mesh.indices[3 * t + k]; return i === undefined || i >= ids.length ? -1 : ids[i]; };
    const a = at(0), b = at(1), c = at(2);
    return a < 0 || b < 0 || c < 0 ? null : [a, b, c];
  };
  meshes.forEach((mesh, m) => {
    for (let t = 0; t < Math.floor(mesh.indices.length / 3); t++) {
      const found = corners(mesh, cornerIds[m], t);
      if (!found) continue;
      const ra = find(found[0]), rb = find(found[1]);
      parent[rb] = ra;
      const rc = find(found[2]);
      parent[rc] = find(ra);
    }
  });
  const numbers = new Map<number, number>();
  return meshes.map((mesh, m) => {
    const list = new Int32Array(Math.floor(mesh.indices.length / 3));
    for (let t = 0; t < list.length; t++) {
      const found = corners(mesh, cornerIds[m], t);
      if (!found) { list[t] = -1; continue; }
      const root = find(found[0]);
      let number = numbers.get(root);
      if (number === undefined) { number = numbers.size; numbers.set(root, number); }
      list[t] = number;
    }
    return list;
  });
}

function uvTriangle(mesh: PartMesh, t: number): UvTriangle | null {
  const out: number[] = [];
  for (let k = 0; k < 3; k++) {
    const i = mesh.indices[3 * t + k];
    if (i === undefined || 2 * i + 1 >= mesh.uvs.length) return null;
    out.push(mesh.uvs[2 * i], mesh.uvs[2 * i + 1]);
  }
  return out as UvTriangle;
}

/** Within `reach` of the edge from (x0, y0) to (x1, y1). */
function nearEdge(x0: number, y0: number, x1: number, y1: number, px: number, py: number, reach: number): boolean {
  const dx = x1 - x0, dy = y1 - y0;
  const length = dx * dx + dy * dy;
  if (length === 0) return false;
  const along = Math.min(1, Math.max(0, ((px - x0) * dx + (py - y0) * dy) / length));
  const ex = x0 + along * dx - px, ey = y0 + along * dy - py;
  return ex * ex + ey * ey <= reach * reach;
}
/** Inside the triangle, or within `reach` of one of its edges (Rust `color_parts::inside`). The
 * page asks this for every pixel a part may cover, so it makes no lists: the sums and products
 * are the rule's own, in its order. */
export function inside(t: UvTriangle, px: number, py: number, reach: number): boolean {
  const ax = t[0], ay = t[1], bx = t[2], by = t[3], cx = t[4], cy = t[5];
  const area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
  if (area === 0 || !Number.isFinite(area)) return false;
  const sign = area > 0 ? 1 : -1;
  if (((bx - ax) * (py - ay) - (by - ay) * (px - ax)) * sign >= 0
    && ((cx - bx) * (py - by) - (cy - by) * (px - bx)) * sign >= 0
    && ((ax - cx) * (py - cy) - (ay - cy) * (px - cx)) * sign >= 0) return true;
  if (reach <= 0) return false;
  return nearEdge(ax, ay, bx, by, px, py, reach) || nearEdge(bx, by, cx, cy, px, py, reach) || nearEdge(cx, cy, ax, ay, px, py, reach);
}

/** The pieces with a triangle on the spot (u, v) (Rust `color_parts::at_spot`), ascending. */
export function atSpot(meshes: PartMesh[], numbers: Int32Array[], u: number, v: number): number[] {
  const pu = u - Math.floor(u), pv = v - Math.floor(v);
  const found = new Set<number>();
  const w: UvTriangle = [0, 0, 0, 0, 0, 0];
  meshes.forEach((mesh, m) => {
    const list = numbers[m];
    for (let t = 0; t < list.length; t++) {
      const piece = list[t];
      if (piece < 0 || found.has(piece)) continue;
      const a = mesh.indices[3 * t], b = mesh.indices[3 * t + 1], c = mesh.indices[3 * t + 2];
      if (a === undefined || b === undefined || c === undefined || 2 * a + 1 >= mesh.uvs.length || 2 * b + 1 >= mesh.uvs.length || 2 * c + 1 >= mesh.uvs.length) continue;
      w[0] = mesh.uvs[2 * a]; w[1] = mesh.uvs[2 * a + 1]; w[2] = mesh.uvs[2 * b]; w[3] = mesh.uvs[2 * b + 1]; w[4] = mesh.uvs[2 * c]; w[5] = mesh.uvs[2 * c + 1];
      const loU = Math.min(w[0], w[2], w[4]), hiU = Math.max(w[0], w[2], w[4]);
      const loV = Math.min(w[1], w[3], w[5]), hiV = Math.max(w[1], w[3], w[5]);
      if (!(Number.isFinite(loU) && Number.isFinite(hiU) && Number.isFinite(loV) && Number.isFinite(hiV))) continue;
      const firstU = Math.floor(loU - SPOT_REACH), lastU = Math.min(Math.floor(hiU + SPOT_REACH), firstU + MAX_REPEATS);
      const firstV = Math.floor(loV - SPOT_REACH), lastV = Math.min(Math.floor(hiV + SPOT_REACH), firstV + MAX_REPEATS);
      search: for (let ku = firstU; ku <= lastU; ku++) for (let kv = firstV; kv <= lastV; kv++) {
        if (inside(w, pu + ku, pv + kv, SPOT_REACH)) { found.add(piece); break search; }
      }
    }
  });
  return [...found].sort((a, b) => a - b);
}

/** The texture coordinates of every triangle of the chosen pieces, in mesh order. */
export function area(meshes: PartMesh[], numbers: Int32Array[], chosen: number[]): UvTriangle[] {
  const wanted = new Set(chosen);
  const out: UvTriangle[] = [];
  meshes.forEach((mesh, m) => numbers[m].forEach((piece, t) => {
    if (!wanted.has(piece)) return;
    const triangle = uvTriangle(mesh, t);
    if (triangle) out.push(triangle);
  }));
  return out;
}

const remEuclid = (x: number, m: number) => { const r = x % m; return r < 0 ? r + m : r; };
/** The part's image area at width × height: 1 where the range may change a pixel (rows top first). */
export function mask(triangles: UvTriangle[], width: number, height: number): Uint8Array {
  const out = new Uint8Array(width * height);
  if (!width || !height) return out;
  const p: UvTriangle = [0, 0, 0, 0, 0, 0];
  for (const t of triangles) {
    p[0] = t[0] * width; p[1] = t[1] * height; p[2] = t[2] * width; p[3] = t[3] * height; p[4] = t[4] * width; p[5] = t[5] * height;
    if (!(Number.isFinite(p[0]) && Number.isFinite(p[1]) && Number.isFinite(p[2]) && Number.isFinite(p[3]) && Number.isFinite(p[4]) && Number.isFinite(p[5]))) continue;
    const x0 = Math.floor(Math.min(p[0], p[2], p[4]) - MASK_REACH);
    const x1 = Math.min(Math.floor(Math.max(p[0], p[2], p[4]) + MASK_REACH), x0 + MAX_REPEATS * width);
    const y0 = Math.floor(Math.min(p[1], p[3], p[5]) - MASK_REACH);
    const y1 = Math.min(Math.floor(Math.max(p[1], p[3], p[5]) + MASK_REACH), y0 + MAX_REPEATS * height);
    for (let y = y0; y <= y1; y++) {
      // The rule tests every pixel of the triangle's box. Only the columns the triangle and its
      // reach can touch in this row are tested here, and a pixel already marked is not tested
      // again: the marks are the same, in far less time for a large or slanted triangle.
      if (!rowColumns(p, y + 0.5)) continue;
      const row = remEuclid(y, height) * width;
      const last = Math.min(x1, columnsTo);
      for (let x = Math.max(x0, columnsFrom); x <= last; x++) {
        const at = row + remEuclid(x, width);
        if (!out[at] && inside(p, x + 0.5, y + 0.5, MASK_REACH)) out[at] = 1;
      }
    }
  }
  return out;
}
/** The columns of the row whose pixel centres lie at `py` that `inside(p, …, MASK_REACH)` can
 * accept, into `columnsFrom` … `columnsTo` (false: none). A pixel is accepted inside the triangle,
 * where the row's line crosses two of its edges, or within the reach of an edge, whose nearest
 * point then lies within the reach above or below the row: so the edges are cut to that band, and
 * the columns from the leftmost to the rightmost cut point, widened by the reach and by one more
 * pixel for rounding, hold every accepted pixel. */
let columnsFrom = 0, columnsTo = 0;
function rowColumns(p: UvTriangle, py: number): boolean {
  const top = py - MASK_REACH, bottom = py + MASK_REACH;
  let lo = Infinity, hi = -Infinity;
  for (let k = 0; k < 3; k++) {
    const x0 = p[2 * k], y0 = p[2 * k + 1], x1 = p[(2 * k + 2) % 6], y1 = p[(2 * k + 3) % 6];
    const upper = Math.min(y0, y1), lower = Math.max(y0, y1);
    if (lower < top || upper > bottom) continue;
    let a = x0, b = x1;
    if (y0 !== y1) {
      a = x0 + ((Math.max(top, upper) - y0) / (y1 - y0)) * (x1 - x0);
      b = x0 + ((Math.min(bottom, lower) - y0) / (y1 - y0)) * (x1 - x0);
    }
    lo = Math.min(lo, a, b);
    hi = Math.max(hi, a, b);
  }
  if (!(lo <= hi)) return false;
  columnsFrom = Math.floor(lo - MASK_REACH) - 1;
  columnsTo = Math.ceil(hi + MASK_REACH) + 1;
  return true;
}

/** Each range's mask at one image size (null: the range reaches everywhere), or undefined when no
 * range is for one part. A part range without the model's parts reaches nothing: the build
 * refuses it rather than recolor the whole material, so the preview never shows that either. */
export function rangeMasks(ranges: { part?: { u: number; v: number } }[], parts: MaterialParts | null | undefined, width: number, height: number): (Uint8Array | null)[] | undefined {
  if (!ranges.some((range) => range.part)) return undefined;
  return ranges.map((range) => (range.part ? parts?.mask(range.part.u, range.part.v, width, height) ?? new Uint8Array(width * height) : null));
}
/** The part of a material at one spot: its pieces, their triangles and how many pieces it joins. */
export interface PartArea { pieces: number[]; triangles: UvTriangle[] }
/** The meshes of one material, with their pieces worked out once (the page keeps one per material). */
export class MaterialParts {
  readonly numbers: Int32Array[];
  /** Masks by their pieces and size (every spot on the same pieces has the same mask), and the
   * pieces of the spots asked for. */
  private readonly masks = new Map<string, Uint8Array>();
  private readonly spots = new Map<string, number[]>();
  constructor(readonly meshes: PartMesh[]) { this.numbers = pieces(meshes); }
  /** The pieces at (u, v), ascending (none: the spot is on no part). */
  piecesAt(u: number, v: number): number[] {
    const key = `${u},${v}`;
    let known = this.spots.get(key);
    if (!known) {
      known = atSpot(this.meshes, this.numbers, u, v);
      if (this.spots.size > 256) this.spots.delete(this.spots.keys().next().value!);
      this.spots.set(key, known);
    }
    return known;
  }
  /** The part at (u, v); null when the spot is on no part. */
  at(u: number, v: number): PartArea | null {
    const chosen = this.piecesAt(u, v);
    return chosen.length ? { pieces: chosen, triangles: area(this.meshes, this.numbers, chosen) } : null;
  }
  /** The mask of the part at (u, v) at one size. */
  mask(u: number, v: number, width: number, height: number): Uint8Array | null {
    const chosen = this.piecesAt(u, v);
    if (!chosen.length) return null;
    const key = `${chosen.join(",")}|${width},${height}`;
    const known = this.masks.get(key);
    if (known) return known;
    const made = mask(area(this.meshes, this.numbers, chosen), width, height);
    if (this.masks.size > 64) this.masks.delete(this.masks.keys().next().value!);
    this.masks.set(key, made);
    return made;
  }
}
