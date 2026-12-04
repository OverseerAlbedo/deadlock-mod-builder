// i18n-area: settings
/** The layer behind the pages: a palette theme's gradient and its effect (the pattern of the
 * theme's card), drawn faintly behind the workspace. This file holds the data and the rules
 * (strengths, the safe alphas, the defaults); `ThemeBackdrop.tsx` draws, `backdropEffects.ts`
 * holds the twenty patterns. */
import { m } from '../i18n';
import { contrast, hexToRgb, luminance, rgbToHex } from './colors';
import type { Theme } from './themes';

/** The defaults a new user gets (each one constant, easy to change). */
export const DEFAULT_THEME_EFFECT = true;
export const DEFAULT_THEME_EFFECT_STRENGTH: Strength = 'quiet';
export const DEFAULT_THEME_EFFECT_MOTION = true;
export const DEFAULT_THEME_GRADIENT = true;

export type Strength = 'quiet' | 'medium' | 'clear';
export const STRENGTHS: Strength[] = ['quiet', 'medium', 'clear'];
/** How strongly the pattern is drawn (its layer's opacity), before the safety cap below. */
export const STRENGTH_ALPHA: Record<Strength, number> = {quiet: 0.06, medium: 0.12, clear: 0.22};
export const strengthOf = (value: string | undefined): Strength => (STRENGTHS as string[]).includes(value ?? '') ? value as Strength : DEFAULT_THEME_EFFECT_STRENGTH;

/** The layout: the workspace lets the layer show through; the big studio frame keeps this
 * share of its own fill (cards, lists, inputs and buttons inside it stay solid); the pattern
 * fades in over `EFFECT_FADE_PX` below the page title, so the title sits on the gradient only. */
export const FRAME_FILL = 0.72;
export const EFFECT_FADE_PX = 120;
/** How fast the patterns move (1 = the pace written in each pattern). */
export const MOTION_SPEED = 0.5;
/** The most frames a second the pattern is drawn; fewer while a 3D view is on screen. */
export const FRAME_MS = 50;
export const FRAME_MS_WITH_3D = 200;

/** Per palette theme: the gradient's alpha over the surface (the highest at which text,
 * secondary text and the accent keep 4.5:1 over every stop) and the pattern in a few words. */
export const BACKDROP_THEMES: Record<string, {alpha: number; short: string}> = {
  'indigo-hour': {alpha: 0.22, short: m('Fine diagonal lines')},
  'cedar-smoke': {alpha: 0.2, short: m('Wavy smoke lines')},
  'moon-haze': {alpha: 0.22, short: m('Soft grain')},
  'kyoto-dusk': {alpha: 0.22, short: m('Small digits')},
  'harbor-dawn': {alpha: 0.22, short: m('Small rings')},
  'moss-light': {alpha: 0.12, short: m('Engraved lines')},
  'yuzu-grove': {alpha: 0.19, short: m('Small triangles')},
  'aurora-field': {alpha: 0.12, short: m('LED dots')},
  'sage-horizon': {alpha: 0.22, short: m('Honeycomb dots')},
  'kelp-forest': {alpha: 0.22, short: m('Glass ribs')},
  'low-tide': {alpha: 0.14, short: m('Wave lines')},
  'fuji-morning': {alpha: 0.22, short: m('Contour lines')},
  'snow-country': {alpha: 0.17, short: m('Text characters')},
  'lantern-dusk': {alpha: 0.22, short: m('Braille dots')},
  'tottori-dunes': {alpha: 0.22, short: m('Sand grain')},
  'autumn-ridge': {alpha: 0.2, short: m('Diamond dots')},
  'persimmon-haze': {alpha: 0.22, short: m('Stepped dither')},
  'plum-ember': {alpha: 0.18, short: m('Coloured pixels')},
  'shrine-gate': {alpha: 0.18, short: m('Screen lines')},
  'red-horizon': {alpha: 0.2, short: m('Halftone dots')},
};
/** A theme has a backdrop when it has stops, an effect and an entry above (the palette themes). */
export const hasBackdrop = (theme: Theme) => Boolean(theme.stops?.length === 5 && theme.effect && BACKDROP_THEMES[theme.id]);
/** The layer is drawn (and the workspace lets it show through) for such a theme with the effect or the gradient on. */
export const backdropShown = (theme: Theme, choices: BackdropChoices) => hasBackdrop(theme) && (choices.effect || choices.gradient);

export interface BackdropChoices { effect: boolean; strength: Strength; motion: boolean; gradient: boolean }
/** The saved choices with the defaults for absent fields. */
export function backdropChoices(settings: {theme_effect?: boolean; theme_effect_strength?: string; theme_effect_motion?: boolean; theme_gradient?: boolean} | null | undefined): BackdropChoices {
  return {
    effect: settings?.theme_effect ?? DEFAULT_THEME_EFFECT,
    strength: strengthOf(settings?.theme_effect_strength),
    motion: settings?.theme_effect_motion ?? DEFAULT_THEME_EFFECT_MOTION,
    gradient: settings?.theme_gradient ?? DEFAULT_THEME_GRADIENT,
  };
}

// ---------------------------------------------------------------- colours
export type Rgb = [number, number, number];
/** The gradient's colour at `p` (0 = the 0 % stop at the top, 1 = the 100 % stop at the bottom). */
export function stopAt(stops: string[], p: number): Rgb {
  const x = Math.max(0, Math.min(1, p)) * (stops.length - 1), i = Math.min(stops.length - 2, Math.floor(x)), f = x - i;
  const a = hexToRgb(stops[i]), b = hexToRgb(stops[i + 1]);
  return [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f];
}
const hex = (c: Rgb) => rgbToHex(c[0], c[1], c[2]);
const over = (base: Rgb, top: Rgb, alpha: number): Rgb => [base[0] + (top[0] - base[0]) * alpha, base[1] + (top[1] - base[1]) * alpha, base[2] + (top[2] - base[2]) * alpha];
/** How light the gradient is at `p`, 0–1 (relative luminance, square-rooted so mid tones spread). */
export const lightAt = (stops: string[], p: number) => Math.sqrt(luminance(hex(stopAt(stops, p))));
/** The pattern's ink: a dark theme draws in its lightest stop, a light theme in its text colour. */
export function inkOf(theme: Theme): Rgb {
  if (theme.light) return hexToRgb(theme.tokens.text);
  const stops = theme.stops ?? [theme.tokens.text];
  return hexToRgb(stops.reduce((a, b) => luminance(b) > luminance(a) ? b : a));
}
/** The gradient's alpha over the surface (the theme's own from the table above). */
export const gradientAlpha = (theme: Theme) => BACKDROP_THEMES[theme.id]?.alpha ?? 0;

// ---------------------------------------------------------------- the safety cap
/** The texts that sit over the layer, and what lies under each. The page title group (eyebrow,
 * title, hint) sits on the gradient only: the pattern fades in below it. Everything further down a
 * page sits on a surface of its own while the layer is drawn: the studio frame (or the page's
 * own panel) keeps `FRAME_FILL` of its fill over the gradient and the pattern. */
export function textsOnLayer(theme: Theme): {label: string; color: string; frame: boolean; pattern: boolean}[] {
  const {text, secondary, muted, accent} = theme.tokens;
  return [
    {label: 'title', color: text, frame: false, pattern: false},
    {label: 'hint', color: secondary, frame: false, pattern: false},
    {label: 'eyebrow', color: accent, frame: false, pattern: false},
    {label: 'frame text', color: text, frame: true, pattern: true},
    {label: 'frame secondary text', color: secondary, frame: true, pattern: true},
    {label: 'frame muted text', color: muted, frame: true, pattern: true},
  ];
}
const SAMPLES = 41;
/** The lowest contrast of each text over the layer, assuming the pattern's ink covers a pixel fully
 * (the worst case) at `effectAlpha`. */
export function layerContrast(theme: Theme, effectAlpha: number, gradientOn = true): {label: string; ratio: number}[] {
  return layerContrastAt(theme, gradientOn ? gradientAlpha(theme) : 0, effectAlpha);
}
function layerContrastAt(theme: Theme, a: number, effectAlpha: number): {label: string; ratio: number}[] {
  const surface = hexToRgb(theme.tokens.surface), card = hexToRgb(theme.tokens.studioCard), ink = inkOf(theme);
  const stops = theme.stops ?? [theme.tokens.surface, theme.tokens.surface];
  return textsOnLayer(theme).map(({label, color, frame, pattern}) => {
    let worst = Infinity;
    for (let i = 0; i < SAMPLES; i++) {
      const ground = over(surface, stopAt(stops, i / (SAMPLES - 1)), a);
      const under = pattern ? [ground, over(ground, ink, effectAlpha)] : [ground];
      for (const pixel of under) {
        const shown = frame ? over(pixel, card, FRAME_FILL) : pixel;
        worst = Math.min(worst, contrast(color, hex(shown)));
      }
    }
    return {label, ratio: worst};
  });
}
export const MIN_CONTRAST = 4.5;
/** The pattern's opacity for a theme and a strength: the strength's alpha, lowered (never raised)
 * until every text over the layer keeps 4.5:1. */
export function effectAlpha(theme: Theme, strength: Strength, gradientOn = true): number {
  const wanted = STRENGTH_ALPHA[strength];
  const safe = (alpha: number) => layerContrast(theme, alpha, gradientOn).every(({ratio}) => ratio >= MIN_CONTRAST);
  if (safe(wanted)) return wanted;
  let low = 0, high = wanted;
  for (let i = 0; i < 20; i++) { const mid = (low + high) / 2; if (safe(mid)) low = mid; else high = mid; }
  return Math.floor(low * 1000) / 1000;
}

// ---------------------------------------------------------------- when it draws and moves
export interface BackdropState { theme: Theme; choices: BackdropChoices; hidden: boolean; busy: boolean; reducedMotion: boolean }
/** What the layer does now: nothing, a still picture, or a slow loop. */
export function backdropMode(state: BackdropState): 'none' | 'still' | 'paused' | 'moving' {
  const {theme, choices} = state;
  if (!hasBackdrop(theme) || (!choices.effect && !choices.gradient)) return 'none';
  if (!choices.effect) return 'still';
  if (state.hidden || state.busy) return 'paused';
  if (state.reducedMotion || !choices.motion) return 'still';
  return 'moving';
}
