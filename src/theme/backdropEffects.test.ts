import { describe, expect, it } from 'vitest';
import { CellField, PATTERNS, makeEnv, parseParams, type CellPattern } from './backdropEffects';
import { PALETTE_THEMES } from './paletteThemes';
import { themeById } from './themes';
import { recordingPen, type Call } from './recordingPen.testkit';

const W = 320, H = 240;
const POINT_CALLS = new Set(['moveTo', 'lineTo', 'arc', 'fillRect', 'fillText', 'rect']);
function points(calls: Call[]) {
  return calls.filter(call => POINT_CALLS.has(call.name)).map(call => call.name === 'fillText' ? call.args.slice(1, 3) as number[] : call.args.slice(0, 2) as number[]);
}
function drawn(id: string, time: number) {
  const theme = themeById(id), pattern = PATTERNS[theme.effect!.name], env = makeEnv(theme, W, H), params = parseParams(theme.effect!.value);
  const {pen, calls} = recordingPen();
  if (pattern.kind === 'whole') pattern.draw(pen, env, params, time);
  else new CellField(pattern, env, params).drawAll(pen);
  return calls;
}

describe('The twenty patterns', () => {
  it('have one drawing for every palette theme effect', () => {
    for (const theme of PALETTE_THEMES) expect(PATTERNS[theme.effect!.name], theme.effect!.name).toBeDefined();
    expect(Object.keys(PATTERNS)).toHaveLength(20);
  });
  it('read their parameter from the theme card', () => {
    expect(parseParams('11 px').numbers).toEqual([11]);
    expect(parseParams('8×8 at 5 px').numbers).toEqual([8, 8, 5]);
    expect(parseParams('14 px at 45°').numbers).toEqual([14, 45]);
    expect(parseParams('5.5% lightness').numbers).toEqual([5.5]);
    expect(parseParams('.:-=+*#%@')).toEqual({numbers: [], text: '.:-=+*#%@'});
  });
  it('each draw inside the area', () => {
    for (const theme of PALETTE_THEMES) {
      const at = points(drawn(theme.id, 3));
      expect(at.length, theme.id).toBeGreaterThan(10);
      const inside = at.filter(([x, y]) => x >= -40 && y >= -40 && x <= W + 40 && y <= H + 40);
      expect(inside.length, theme.id).toBeGreaterThan(5);
    }
  });
  it('keep grain and stepped dither still, and move the others with time', () => {
    for (const theme of PALETTE_THEMES) {
      const pattern = PATTERNS[theme.effect!.name];
      if (!pattern.moves) { expect(['film grain', 'Bayer dither']).toContain(theme.effect!.name); expect(drawn(theme.id, 0)).toEqual(drawn(theme.id, 30)); }
      else if (pattern.kind === 'whole') expect(JSON.stringify(drawn(theme.id, 0)), theme.id).not.toEqual(JSON.stringify(drawn(theme.id, 7)));
    }
  });
  it('follow the gradient: digits are low where it is dark and high where it is light', () => {
    const theme = themeById('kyoto-dusk'), env = makeEnv(theme, W, H), field = new CellField(PATTERNS.digits as CellPattern, env, parseParams('16 px'));
    const top = field.values.slice(0, field.cols), bottom = field.values.slice(-field.cols);
    const mean = (v: number[]) => v.reduce((a, b) => a + b, 0) / v.length;
    expect(mean(top)).toBeLessThan(mean(bottom));
  });
  it('change only a few cells at a time, each cleared and painted again', () => {
    const theme = themeById('kyoto-dusk'), env = makeEnv(theme, W, H), field = new CellField(PATTERNS.digits as CellPattern, env, parseParams('16 px'));
    const {pen, calls} = recordingPen();
    expect(field.step(pen, 0.05)).toBe(0);
    const changed = field.step(pen, 1);
    expect(changed).toBe(18);
    expect(calls.filter(call => call.name === 'clearRect')).toHaveLength(18);
    for (const call of calls.filter(c => c.name === 'clearRect')) expect(call.args.slice(2)).toEqual([16, 16]);
    expect(calls.filter(call => call.name === 'fillText')).toHaveLength(18);
  });
});
