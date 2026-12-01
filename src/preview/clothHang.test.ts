import { describe, expect, it } from 'vitest';
import fixture from '../../src-tauri/crates/deadlock-cloth/tests/fixtures/hang-settle.json';
import { hangAdjust, quatOf, settle, type HangModel } from './clothHang';

const rows = (q: number[]) => {
  const [x, y, z, w] = q;
  return [[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
    [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
    [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]];
};

describe('hanging hem pieces (shared with Rust hang.rs)', () => {
  const model = fixture.model as HangModel;
  const settled = settle(model, fixture.from);

  it('settles the cloth exactly as the build does', () => {
    expect(settled.length).toBe(fixture.settled.length);
    settled.forEach((p, i) => p.forEach((v, k) => expect(Math.abs(v - fixture.settled[i][k])).toBeLessThan(1e-12)));
    // The hem pieces really moved, the waist did not.
    expect(Math.hypot(...[0, 1, 2].map(k => settled[32][k] - model.positions[32][k]))).toBeGreaterThan(0.5);
    expect(settled[0]).toEqual(model.positions[0]);
  });

  it('gives the build adjustment and turn for each piece', () => {
    for (const c of fixture.cases) {
      const result = hangAdjust(model.positions, settled, c.own, c.row, rows(c.orientation));
      expect(result).not.toBeNull();
      quatOf(result!.adjust).forEach((v, k) => expect(Math.abs(v - c.adjust[k])).toBeLessThan(1e-7));
      quatOf(result!.turn).forEach((v, k) => expect(Math.abs(v - c.turn[k])).toBeLessThan(1e-7));
    }
  });

  it('keeps the base when a frame collapses', () => {
    const own = {x: [4, 4], y: [4, 5]};
    expect(hangAdjust(model.positions, settled, own, fixture.cases[0].row, rows([0, 0, 0, 1]))).toBeNull();
  });
});
