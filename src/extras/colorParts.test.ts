import { describe, expect, it } from "vitest";
import fixture from "../../src-tauri/crates/deadlock-components/tests/fixtures/color-parts.json";
import { area, atSpot, inside as insideNow, mask, MASK_REACH, MaterialParts, MAX_REPEATS, pieces, rangeMasks, type PartMesh, type UvTriangle } from "./colorParts";
import { applyRecipe, selectionPixels } from "./colorPixels";
import { selectionOutline } from "./ColorTextureView";
import { rangeCoverage } from "./colorCoverage";
import { recolorTexel, withDefaults } from "./heroColorRanges";

const meshes: PartMesh[] = fixture.meshes.map((m) => ({ positions: new Float32Array(m.positions), uvs: new Float32Array(m.uvs), indices: new Uint32Array(m.indices) }));
const rows = (data: Uint8Array, width: number) => Array.from({ length: data.length / width }, (_, y) => [...data.slice(y * width, (y + 1) * width)].join(""));

describe("Colors: the part rule", () => {
  it("matches the Rust build on the shared fixture, bit for bit", () => {
    const numbers = pieces(meshes);
    expect(numbers.map((list) => [...list])).toEqual(fixture.pieces);
    for (const spot of fixture.spots) {
      const chosen = atSpot(meshes, numbers, spot.u, spot.v);
      expect(chosen, `${spot.u},${spot.v}`).toEqual(spot.pieces);
      const triangles = area(meshes, numbers, chosen);
      expect(triangles.length).toBe(spot.triangles);
      for (const size of spot.masks) expect(rows(mask(triangles, size.width, size.height), size.width), `${spot.u},${spot.v} ${size.width}x${size.height}`).toEqual(size.rows);
    }
  });
  it("draws, lights, outlines and measures a range for one part only inside its part", () => {
    // 16 × 16 pixels of one blue; the part at (0.25, 0.25) is the two joined quads' area.
    const parts = new MaterialParts(meshes);
    const image = () => { const data = new Uint8ClampedArray(16 * 16 * 4); for (let i = 0; i < data.length; i += 4) data.set([61, 111, 214, 255], i); return data; };
    const range = withDefaults({ hue: 220, hue_width: 20, saturation_range: [0.3, 1], hue_shift: 180, part: { u: 0.25, v: 0.25 } });
    const inside = mask(area(meshes, pieces(meshes), atSpot(meshes, pieces(meshes), 0.25, 0.25)), 16, 16);
    const turned = recolorTexel([range], [61, 111, 214, 255]);
    // The recolor (as the 3D view and the Texture view draw it).
    const drawn = image();
    applyRecipe(drawn, { ranges: [range], adjust: null, approximate: null }, undefined, rangeMasks([range], parts, 16, 16));
    for (let p = 0; p < 256; p++) expect([...drawn.slice(p * 4, p * 4 + 4)], `pixel ${p}`).toEqual(inside[p] ? turned : [61, 111, 214, 255]);
    // The same pass with the selection glow's map, at step 1.
    const lit = new Uint8ClampedArray(16 * 16 * 4);
    const both = image();
    applyRecipe(both, { ranges: [range], adjust: null, approximate: null }, { range, out: lit, width: 16, step: 1, mask: rangeMasks([range], parts, 16, 16)![0] }, rangeMasks([range], parts, 16, 16));
    expect(both).toEqual(drawn);
    for (let p = 0; p < 256; p++) expect(lit[p * 4], `glow ${p}`).toBe(inside[p] ? 255 : 0);
    const alone = new Uint8ClampedArray(16 * 16 * 4);
    selectionPixels({ range, out: alone, width: 16, step: 1, mask: rangeMasks([range], parts, 16, 16)![0] }, image());
    expect(alone).toEqual(lit);
    // The Texture view's outline: only inside the part.
    const outline = new Uint8ClampedArray(16 * 16 * 4);
    selectionOutline({ data: image(), width: 16, height: 16 }, range, [0, 1, 1], outline, rangeMasks([range], parts, 16, 16)![0]);
    for (let p = 0; p < 256; p++) if (!inside[p]) expect(outline[p * 4 + 3], `outline ${p}`).toBe(0);
    expect(outline.some((v, i) => i % 4 === 3 && v > 0)).toBe(true);
    // "selects N%": the part's share; without the model's parts a part range selects nothing.
    const shown = { data: image(), width: 16, height: 16 };
    const share = inside.reduce((sum, v) => sum + v, 0) / 256;
    expect(rangeCoverage(range, shown, parts).fraction).toBeCloseTo(share, 10);
    expect(rangeCoverage(range, { ...shown }, null).fraction).toBe(0);
    const { part: _part, ...everywhere } = range;
    expect(rangeCoverage(everywhere, { ...shown }, parts).fraction).toBe(1);
  });
  it("keeps a material's pieces and masks for the page", () => {
    const parts = new MaterialParts(meshes);
    expect(parts.at(0.5, 0.52)).toBeNull();
    expect(parts.at(0.25, 0.75)?.pieces).toEqual([1, 2]);
    const first = parts.mask(0.25, 0.25, 16, 16)!;
    expect(parts.mask(0.25, 0.25, 16, 16)).toBe(first);
    expect(rows(first, 16)).toEqual(fixture.spots[0].masks[0].rows);
    // Another spot on the same pieces has the same mask, and it is made once.
    expect(parts.piecesAt(0.26, 0.24)).toEqual(parts.piecesAt(0.25, 0.25));
    expect(parts.mask(0.26, 0.24, 16, 16)).toBe(first);
  });
  it("marks exactly the pixels the rule marks when every pixel of each triangle's box is tested", () => {
    // The rule as written: every pixel of the box, each asked whether it is inside or within reach.
    const asWritten = (t: UvTriangle, px: number, py: number, reach: number) => {
      const [ax, ay, bx, by, cx, cy] = t;
      const size = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
      if (size === 0 || !Number.isFinite(size)) return false;
      const sign = size > 0 ? 1 : -1;
      const edges: [number, number, number, number][] = [[ax, ay, bx, by], [bx, by, cx, cy], [cx, cy, ax, ay]];
      if (edges.every(([x0, y0, x1, y1]) => ((x1 - x0) * (py - y0) - (y1 - y0) * (px - x0)) * sign >= 0)) return true;
      return edges.some(([x0, y0, x1, y1]) => {
        const dx = x1 - x0, dy = y1 - y0, length = dx * dx + dy * dy;
        if (length === 0) return false;
        const along = Math.min(1, Math.max(0, ((px - x0) * dx + (py - y0) * dy) / length));
        const ex = x0 + along * dx - px, ey = y0 + along * dy - py;
        return ex * ex + ey * ey <= reach * reach;
      });
    };
    const inside = (t: UvTriangle, px: number, py: number, reach: number) => { const answer = asWritten(t, px, py, reach); expect(insideNow(t, px, py, reach)).toBe(answer); return answer; };
    const byTheBox = (triangles: UvTriangle[], width: number, height: number) => {
      const out = new Uint8Array(width * height);
      const wrap = (x: number, size: number) => ((x % size) + size) % size;
      for (const t of triangles) {
        const p: UvTriangle = [t[0] * width, t[1] * height, t[2] * width, t[3] * height, t[4] * width, t[5] * height];
        if (!p.every(Number.isFinite)) continue;
        const x0 = Math.floor(Math.min(p[0], p[2], p[4]) - MASK_REACH), x1 = Math.min(Math.floor(Math.max(p[0], p[2], p[4]) + MASK_REACH), x0 + MAX_REPEATS * width);
        const y0 = Math.floor(Math.min(p[1], p[3], p[5]) - MASK_REACH), y1 = Math.min(Math.floor(Math.max(p[1], p[3], p[5]) + MASK_REACH), y0 + MAX_REPEATS * height);
        for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) if (inside(p, x + 0.5, y + 0.5, MASK_REACH)) out[wrap(y, height) * width + wrap(x, width)] = 1;
      }
      return out;
    };
    // A fixed sequence of numbers in 0..1 (the same on every run).
    let seed = 12345;
    const next = () => { seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff; return seed / 0x7fffffff; };
    const cases: UvTriangle[][] = [
      // Small triangles, as most of a model's are.
      Array.from({ length: 60 }, () => { const u = next(), v = next(); return [u, v, u + next() * 0.06, v + next() * 0.06, u + next() * 0.06, v - next() * 0.06] as UvTriangle; }),
      // Large and slanted ones, some reaching past the image's edges and some far outside it.
      Array.from({ length: 24 }, () => [next() * 3 - 1, next() * 3 - 1, next() * 3 - 1, next() * 3 - 1, next() * 3 - 1, next() * 3 - 1] as UvTriangle),
      // Slivers, flat edges, a triangle with no area, one of a single point and one that is not a number.
      [[0.1, 0.5, 0.9, 0.5, 0.5, 0.5001], [0.2, 0.2, 0.8, 0.2, 0.5, 0.6], [0.3, 0.1, 0.3, 0.9, 0.31, 0.5], [0.4, 0.4, 0.6, 0.6, 0.8, 0.8], [0.5, 0.5, 0.5, 0.5, 0.5, 0.5], [0.1, 0.1, Number.NaN, 0.2, 0.3, 0.3], [-5.2, 7.9, 9.4, -3.1, 0.5, 0.5]],
    ];
    for (const triangles of cases) for (const [width, height] of [[64, 64], [37, 21], [8, 128]]) {
      expect([...mask(triangles, width, height)], `${triangles.length} triangles at ${width}x${height}`).toEqual([...byTheBox(triangles, width, height)]);
    }
    // One triangle at a time too, so no mark of one hides a missing mark of another.
    for (const triangle of [...cases[1], ...cases[2]]) expect([...mask([triangle], 48, 40)]).toEqual([...byTheBox([triangle], 48, 40)]);
  });
});
