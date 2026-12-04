/** The twenty patterns of the palette themes, drawn by canvas from each theme's effect
 * (name and parameter in `paletteThemes.ts`). No pictures: every pattern is a few lines
 * of drawing. Each follows the gradient's light (dots grow, digits rise, characters
 * thicken) as the themes' cards show. Times are seconds, already slowed by `MOTION_SPEED`. */
import { inkOf, lightAt, stopAt, type Rgb } from './backdrop';
import type { Theme } from './themes';

export type Pen = CanvasRenderingContext2D;
export interface EffectEnv { w: number; h: number; ink: Rgb; stops: string[]; light: boolean; lightAt: (y: number) => number }
export interface EffectParams { numbers: number[]; text: string }
/** A pattern drawn whole for each frame (or once when it does not move). */
export interface WholePattern { kind: 'whole'; moves: boolean; draw(pen: Pen, env: EffectEnv, params: EffectParams, time: number): void }
/** A pattern of cells (digits, characters, dots): drawn once, then a few cells change each second. */
export interface CellPattern {
  kind: 'cells'; moves: true;
  cell(params: EffectParams): {w: number; h: number};
  /** Cell changes a second (spread over the whole field). */
  rate: number;
  value(env: EffectEnv, params: EffectParams, y: number, random: () => number): number;
  paint(pen: Pen, env: EffectEnv, params: EffectParams, value: number, x: number, y: number, w: number, h: number): void;
}
export type Pattern = WholePattern | CellPattern;

export const rgba = (c: Rgb, a = 1) => `rgba(${Math.round(c[0])},${Math.round(c[1])},${Math.round(c[2])},${a})`;
export function seeded(seed: number): () => number { let s = seed % 2147483647 || 1; return () => (s = (s * 16807) % 2147483647) / 2147483647; }
/** The numbers and the text of a parameter: "11 px" → [11]; "8×8 at 5 px" → [8, 8, 5]; "14 px at 45°" → [14, 45]. */
export function parseParams(value: string): EffectParams {
  return {numbers: (value.match(/\d+(\.\d+)?/g) ?? []).map(Number), text: value};
}
export function makeEnv(theme: Theme, w: number, h: number): EffectEnv {
  const stops = theme.stops ?? [theme.tokens.surface, theme.tokens.surface];
  const rows = new Float32Array(Math.max(1, Math.ceil(h / 4) + 1));
  for (let i = 0; i < rows.length; i++) rows[i] = lightAt(stops, (i * 4) / Math.max(1, h));
  return {w, h, ink: inkOf(theme), stops, light: Boolean(theme.light), lightAt: y => rows[Math.max(0, Math.min(rows.length - 1, Math.round(y / 4)))]};
}
const first = (p: EffectParams, fallback: number) => p.numbers[0] || fallback;
const clamp = (v: number, a = 0, b = 1) => Math.max(a, Math.min(b, v));

/** Parallel lines across a rectangle at `angle` degrees, `gap` apart, moved `offset` along their normal. */
function lines(pen: Pen, x: number, y: number, w: number, h: number, angle: number, gap: number, offset: number) {
  const r = (angle * Math.PI) / 180, dx = Math.cos(r), dy = Math.sin(r), nx = -dy, ny = dx;
  const cx = x + w / 2, cy = y + h / 2, reach = Math.hypot(w, h) / 2 + gap;
  const start = -reach + (((offset % gap) + gap) % gap);
  pen.beginPath();
  for (let s = start; s <= reach; s += gap) {
    const px = cx + nx * s, py = cy + ny * s;
    pen.moveTo(px - dx * reach, py - dy * reach); pen.lineTo(px + dx * reach, py + dy * reach);
  }
  pen.stroke();
}
function dot(pen: Pen, x: number, y: number, r: number) { pen.moveTo(x + r, y); pen.arc(x, y, r, 0, Math.PI * 2); }
function wavy(pen: Pen, env: EffectEnv, y: number, wave: (x: number) => number) {
  for (let x = 0; x <= env.w + 8; x += 8) { const yy = y + wave(x); if (x === 0) pen.moveTo(x, yy); else pen.lineTo(x, yy); }
}
const BAYER = [[0, 32, 8, 40, 2, 34, 10, 42], [48, 16, 56, 24, 50, 18, 58, 26], [12, 44, 4, 36, 14, 46, 6, 38], [60, 28, 52, 20, 62, 30, 54, 22], [3, 35, 11, 43, 1, 33, 9, 41], [51, 19, 59, 27, 49, 17, 57, 25], [15, 47, 7, 39, 13, 45, 5, 37], [63, 31, 55, 23, 61, 29, 53, 21]];

export const PATTERNS: Record<string, Pattern> = {
  // Fine diagonal lines that drift slowly along their slant.
  'hatching': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const period = first(p, 11);
    pen.strokeStyle = rgba(env.ink); pen.lineWidth = period * 0.2;
    lines(pen, 0, 0, env.w, env.h, -45, period, time * 1.6);
  }},
  // Thin wavy horizontal lines, like smoke, that sway very slowly.
  'flow lines': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const spacing = first(p, 12);
    pen.strokeStyle = rgba(env.ink); pen.lineWidth = 1.1; pen.beginPath();
    for (let y = 0; y <= env.h + spacing; y += spacing) wavy(pen, env, y, x => 3 * Math.sin(x * 0.012 + y * 0.07 + time * 0.25) + 2 * Math.sin(x * 0.031 - y * 0.05 - time * 0.15));
    pen.stroke();
  }},
  // Soft film grain; still (moving grain flickers).
  'film grain': {kind: 'whole', moves: false, draw(pen, env, p) {
    const random = seeded(3), amount = clamp(first(p, 5) / 100 * 7, 0.1, 0.6), size = 2;
    pen.fillStyle = rgba(env.ink);
    for (let y = 0; y < env.h; y += size) for (let x = 0; x < env.w; x += size) {
      const v = random(); if (v > amount) continue;
      pen.globalAlpha = 0.25 + v / amount * 0.75; pen.fillRect(x, y, size, size);
    }
    pen.globalAlpha = 1;
  }},
  // A grid of small digits: low where the gradient is dark, high where it is light.
  'digits': {kind: 'cells', moves: true, rate: 18, cell: p => ({w: first(p, 16), h: first(p, 16)}),
    value: (env, _p, y, random) => clamp(Math.round(env.lightAt(y) * 9 + (random() * 3 - 1)), 0, 9),
    paint(pen, env, p, value, x, y, w, h) {
      pen.fillStyle = rgba(env.ink); pen.font = `${Math.round(first(p, 16) * 0.7)}px Consolas, monospace`; pen.textAlign = 'center'; pen.textBaseline = 'middle';
      pen.fillText(String(value), x + w / 2, y + h / 2);
    }},
  // Small rings that grow with the light and breathe slowly.
  'ring halftone': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const cell = first(p, 13); pen.strokeStyle = rgba(env.ink); pen.lineWidth = cell * 0.1; pen.beginPath();
    for (let y = cell / 2; y < env.h; y += cell) for (let x = cell / 2; x < env.w; x += cell) {
      const r = cell * (0.12 + 0.26 * env.lightAt(y)) * (1 + 0.08 * Math.sin(time * 0.6 + (x + y) * 0.02)); dot(pen, x, y, r);
    }
    pen.stroke();
  }},
  // Engraved crossing lines in layers: more layers where the gradient is dark.
  'engraving': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const layers = p.numbers[0] || 3, gap = p.numbers[1] || 9, angles = [30, -30, 90], band = 24;
    pen.strokeStyle = rgba(env.ink); pen.lineWidth = 1;
    for (let y = 0; y < env.h; y += band) {
      const dark = 1 - env.lightAt(y + band / 2);
      for (let k = 0; k < Math.min(layers, angles.length); k++) {
        if (dark < 0.15 + (k * 0.75) / layers) continue;
        pen.save(); pen.beginPath(); pen.rect(0, y, env.w, band); pen.clip();
        lines(pen, 0, y, env.w, band, angles[k], gap, time * 0.3); pen.restore();
      }
    }
  }},
  // Small triangles in rows that drift slowly upwards.
  'triangle dots': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const cell = first(p, 18), lift = (time * 3) % cell; pen.fillStyle = rgba(env.ink); pen.beginPath();
    for (let row = -1, y = -lift; y < env.h + cell; row++, y += cell) for (let x = (row % 2) * cell / 2; x < env.w + cell; x += cell) {
      const s = cell * (0.16 + 0.14 * env.lightAt(y)); pen.moveTo(x, y - s); pen.lineTo(x + s, y + s * 0.8); pen.lineTo(x - s, y + s * 0.8); pen.closePath();
    }
    pen.fill();
  }},
  // Round light dots like an LED board; a soft wave of brightness passes now and then.
  'LED matrix': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const pitch = first(p, 13), r = pitch * 0.34, wave = ((time * 50) % (env.w + 900)) - 450;
    pen.fillStyle = rgba(env.ink);
    for (let x = pitch / 2; x < env.w; x += pitch) {
      const boost = 0.5 * Math.max(0, Math.cos(clamp((x - wave) / 260, -Math.PI / 2, Math.PI / 2)));
      for (let y = pitch / 2; y < env.h; y += pitch * 4) {
        pen.beginPath();
        for (let yy = y; yy < Math.min(env.h, y + pitch * 4); yy += pitch) dot(pen, x, yy, r);
        pen.globalAlpha = clamp(0.3 + 0.5 * env.lightAt(y) + boost); pen.fill();
      }
    }
    pen.globalAlpha = 1;
  }},
  // Dots on a honeycomb, bigger in the light, breathing slowly.
  'hex dots': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const pitch = first(p, 13), row = pitch * 0.866; pen.fillStyle = rgba(env.ink); pen.beginPath();
    for (let i = 0, y = row / 2; y < env.h; i++, y += row) for (let x = (i % 2) * pitch / 2; x < env.w + pitch; x += pitch)
      dot(pen, x, y, pitch * (0.12 + 0.26 * env.lightAt(y)) * (1 + 0.06 * Math.sin(time * 0.5 + i * 0.3)));
    pen.fill();
  }},
  // Vertical fluted-glass ribs; a soft light sweeps across them.
  'fluted glass': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const rib = first(p, 14);
    for (let x = 0; x < env.w; x += rib) {
      const g = pen.createLinearGradient(x, 0, x + rib, 0);
      g.addColorStop(0, rgba(env.ink, 0.9)); g.addColorStop(0.25, rgba(env.ink, 0.15)); g.addColorStop(0.8, 'rgba(0,0,0,0)'); g.addColorStop(1, 'rgba(0,0,0,0.9)');
      pen.fillStyle = g; pen.fillRect(x, 0, rib, env.h);
    }
    const sweep = ((time / 18) % 1) * (env.w + 600) - 300, s = pen.createLinearGradient(sweep - 300, 0, sweep + 300, 0);
    s.addColorStop(0, 'rgba(0,0,0,0)'); s.addColorStop(0.5, rgba(env.ink, 0.9)); s.addColorStop(1, 'rgba(0,0,0,0)');
    pen.globalCompositeOperation = 'source-atop'; pen.fillStyle = s; pen.fillRect(0, 0, env.w, env.h); pen.globalCompositeOperation = 'source-over';
  }},
  // Fine wavy horizontal lines that drift sideways.
  'wave lines': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const pitch = first(p, 14); pen.strokeStyle = rgba(env.ink); pen.lineWidth = 1.2; pen.beginPath();
    for (let y = 0; y < env.h + pitch; y += pitch) { const phase = y * 0.045 + time * 0.35; wavy(pen, env, y, x => Math.sin(x * 0.028 + phase) * 3 + Math.sin(x * 0.011 - phase * 0.6) * 2); }
    pen.stroke();
  }},
  // A few wide soft contour lines where the gradient crosses a step of lightness.
  'contour bands': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const band = (p.numbers[0] || 5.5) / 100; pen.strokeStyle = rgba(env.ink); pen.lineWidth = 1.3; pen.beginPath();
    let level = Math.floor(env.lightAt(0) / band);
    for (let y = 4; y < env.h; y += 4) {
      const now = Math.floor(env.lightAt(y) / band);
      if (now !== level) { level = now; wavy(pen, env, y, x => 10 * Math.sin(x * 0.006 + y * 0.01 + time * 0.08) + 5 * Math.sin(x * 0.017 - time * 0.05)); }
    }
    pen.stroke();
  }},
  // Text characters from light to dense; a character changes now and then.
  'ascii': {kind: 'cells', moves: true, rate: 6, cell: () => ({w: 9, h: 14}),
    value: (env, p, y, random) => { const n = Math.max(1, rampOf(p).length - 1); return clamp(Math.round(env.lightAt(y) * n + (random() * 2 - 1)), 0, n); },
    paint(pen, env, p, value, x, y, w, h) {
      pen.fillStyle = rgba(env.ink); pen.font = '11px Consolas, monospace'; pen.textAlign = 'center'; pen.textBaseline = 'middle';
      pen.fillText(rampOf(p)[value] ?? '.', x + w / 2, y + h / 2);
    }},
  // Small braille cells whose dots twinkle rarely.
  'braille': {kind: 'cells', moves: true, rate: 3, cell: p => ({w: first(p, 7) * 3, h: first(p, 7) * 4}),
    value: (env, _p, y, random) => { let bits = 0; for (let i = 0; i < 6; i++) if (random() < 0.2 + 0.45 * env.lightAt(y)) bits |= 1 << i; return bits; },
    paint(pen, env, p, value, x, y) {
      const pitch = first(p, 7); pen.fillStyle = rgba(env.ink); pen.beginPath();
      for (let i = 0; i < 6; i++) if (value & (1 << i)) dot(pen, x + pitch * (0.75 + (i % 2)), y + pitch * (0.75 + Math.floor(i / 2)), pitch * 0.18);
      pen.fill();
    }},
  // Coarse grain like sand, drifting very slowly sideways.
  'mezzotint': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const grain = first(p, 4), random = seeded(15), count = Math.round((env.w * env.h) / (grain * grain) * 0.12), shift = time * 1.5;
    pen.fillStyle = rgba(env.ink);
    for (let i = 0; i < count; i++) {
      const x = (random() * env.w + shift) % env.w, y = random() * env.h, keep = random(), size = grain * (0.6 + 0.8 * random());
      if (keep < 0.25 + 0.6 * env.lightAt(y)) pen.fillRect(x, y, size, size * 0.8);
    }
  }},
  // Diamond dots, bigger in the light, breathing slowly.
  'diamond dots': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const cell = first(p, 13); pen.fillStyle = rgba(env.ink); pen.beginPath();
    for (let y = cell / 2; y < env.h; y += cell) for (let x = cell / 2; x < env.w; x += cell) {
      const s = cell * (0.1 + 0.3 * env.lightAt(y)) * (1 + 0.06 * Math.sin(time * 0.5 + (x - y) * 0.015));
      pen.moveTo(x, y - s); pen.lineTo(x + s, y); pen.lineTo(x, y + s); pen.lineTo(x - s, y); pen.closePath();
    }
    pen.fill();
  }},
  // A stepped dither of small squares; still (stepped patterns flicker).
  'Bayer dither': {kind: 'whole', moves: false, draw(pen, env, p) {
    const cell = p.numbers[2] || 5; pen.fillStyle = rgba(env.ink);
    for (let j = 0, y = 0; y < env.h; j++, y += cell) {
      const level = 0.15 + 0.55 * env.lightAt(y);
      for (let i = 0, x = 0; x < env.w; i++, x += cell) if (BAYER[j % 8][i % 8] / 64 < level) pen.fillRect(x, y, cell - 1, cell - 1);
    }
  }},
  // Small squares in the gradient's own colours; a few change colour each second.
  'pixel dither': {kind: 'cells', moves: true, rate: 8, cell: p => ({w: first(p, 10), h: first(p, 10)}),
    value: (env, _p, y, random) => clamp(y / Math.max(1, env.h) + (random() - 0.5) * 0.3),
    paint(pen, env, _p, value, x, y, w, h) { pen.fillStyle = rgba(stopAt(env.stops, value)); pen.fillRect(x + 0.5, y + 0.5, w - 1.5, h - 1.5); }},
  // An old screen: red, green and blue stripes with dark lines; a soft bright band rolls down.
  'CRT scanlines': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const triad = first(p, 18), column = triad / 3, colours: Rgb[] = [[255, 60, 60], [60, 255, 110], [80, 110, 255]];
    for (let i = 0, x = 0; x < env.w; i++, x += column) { pen.fillStyle = rgba(colours[i % 3], 0.55); pen.fillRect(x, 0, column - 1.5, env.h); }
    pen.globalCompositeOperation = 'destination-out'; pen.fillStyle = 'rgba(0,0,0,0.75)';
    for (let y = 0; y < env.h; y += 4) pen.fillRect(0, y, env.w, 1.6);
    pen.globalCompositeOperation = 'source-over';
    const at = ((time / 14) % 1) * (env.h + 240) - 120, g = pen.createLinearGradient(0, at - 120, 0, at + 120);
    g.addColorStop(0, 'rgba(0,0,0,0)'); g.addColorStop(0.5, rgba(env.ink, 0.9)); g.addColorStop(1, 'rgba(0,0,0,0)');
    pen.fillStyle = g; pen.fillRect(0, at - 120, env.w, 240);
  }},
  // Halftone dots on a turned screen, bigger in the dark, breathing slowly.
  'halftone': {kind: 'whole', moves: true, draw(pen, env, p, time) {
    const screen = p.numbers[0] || 14, angle = ((p.numbers[1] ?? 45) * Math.PI) / 180, c = Math.cos(angle), s = Math.sin(angle);
    const reach = Math.hypot(env.w, env.h) / 2 + screen, cx = env.w / 2, cy = env.h / 2;
    pen.fillStyle = rgba(env.ink); pen.beginPath();
    for (let u = -reach; u <= reach; u += screen) for (let v = -reach; v <= reach; v += screen) {
      const x = cx + u * c - v * s, y = cy + u * s + v * c;
      if (x < -screen || y < -screen || x > env.w + screen || y > env.h + screen) continue;
      dot(pen, x, y, screen * (0.08 + 0.3 * (1 - env.lightAt(y))) * (1 + 0.05 * Math.sin(time * 0.5 + (u + v) * 0.01)));
    }
    pen.fill();
  }},
};
function rampOf(p: EffectParams) { const ramp = p.text.replace(/\s+/g, ''); return ramp.length > 1 ? ramp : '.:-=+*#%@'; }

/** The cells of a cell pattern: their values, drawn whole once, then a few at a time. */
export class CellField {
  readonly cols: number; readonly rows: number; readonly values: number[];
  private due = 0; private readonly random: () => number; private readonly size: {w: number; h: number};
  constructor(readonly pattern: CellPattern, readonly env: EffectEnv, readonly params: EffectParams, seed = 4) {
    this.random = seeded(seed); this.size = pattern.cell(params);
    this.cols = Math.ceil(env.w / this.size.w); this.rows = Math.ceil(env.h / this.size.h);
    this.values = [];
    for (let row = 0; row < this.rows; row++) for (let col = 0; col < this.cols; col++) this.values.push(pattern.value(env, params, row * this.size.h + this.size.h / 2, this.random));
  }
  private paintCell(pen: Pen, index: number) {
    const col = index % this.cols, row = Math.floor(index / this.cols), {w, h} = this.size;
    this.pattern.paint(pen, this.env, this.params, this.values[index], col * w, row * h, w, h);
  }
  drawAll(pen: Pen) { pen.clearRect(0, 0, this.env.w, this.env.h); for (let i = 0; i < this.values.length; i++) this.paintCell(pen, i); }
  /** Change the cells due after `seconds`; returns how many changed. */
  step(pen: Pen, seconds: number): number {
    this.due += seconds * this.pattern.rate; let changed = 0;
    while (this.due >= 1) {
      this.due -= 1; changed++;
      const index = Math.floor(this.random() * this.values.length), {w, h} = this.size, col = index % this.cols, row = Math.floor(index / this.cols);
      this.values[index] = this.pattern.value(this.env, this.params, row * h + h / 2, this.random);
      pen.clearRect(col * w, row * h, w, h); this.paintCell(pen, index);
    }
    return changed;
  }
}
