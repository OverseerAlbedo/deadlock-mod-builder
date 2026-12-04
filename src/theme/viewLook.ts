/** The backdrop of the 3D views. A dark theme shows them dark and framed (a soft light in the
 * middle, a light rim); a light theme shows them on a light backdrop taken from its own colours.
 * The user can turn every 3D view dark or light whatever the theme (the button in each view's
 * bar, or Settings → Appearance); `''` follows the theme. Line colours written for the dark view
 * (bones, highlights, arrows) go through `ink`, which darkens only the ones that would not read. */
import type { CSSProperties } from 'react';
import { contrast, hslToHex, mix, shiftLightness } from './colors';
import { isLightTheme, type Theme } from './themes';

export type ViewLook = 'dark' | 'light';
/** The saved choice: follow the theme (`''`), or always dark or light. */
export type ViewBackdrop = '' | ViewLook;
export const DEFAULT_VIEW_BACKDROP: ViewBackdrop = '';
export const viewBackdropOf = (value: string | null | undefined): ViewBackdrop => value === 'dark' || value === 'light' ? value : DEFAULT_VIEW_BACKDROP;
export const viewLook = (theme: Theme, choice: ViewBackdrop): ViewLook => choice || (isLightTheme(theme) ? 'light' : 'dark');

/** The line colours the 3D views draw with (bones, mapping roles, the gun-fit hands and arrow). */
export const LINE_COLOURS = ['#c5d3de', '#a6bbcb', '#64d5c2', '#89adff', '#f4b975', '#ffffff', '#ff71d7', '#ffb02e', '#4fd1c5', '#eef3f6', '#8fa3b3', '#9aa3ab'];
/** Lines and highlights against either part of the backdrop (WCAG's figure for graphics). */
export const MIN_LINE_CONTRAST = 3;
/** The floor grid is a quiet guide: it reads, but stays behind the model. */
export const MIN_GRID_CONTRAST = 1.6;

export interface ViewColors {
  look: ViewLook;
  /** The backdrop at its edge and in its middle (the soft light). */ edge: string; centre: string;
  /** The rim around the view. */ rim: string;
  /** Text drawn in the view (messages, legends without a chip). */ text: string;
  /** The floor grid: its main lines and its fine lines. */ grid: [string, string];
  /** The light from below (a hemisphere light's ground colour). */ ground: string;
  /** A line colour as it reads on this backdrop. */ ink: (hex: string) => string;
}

/** Darken (on a light backdrop) or lighten (on a dark one) until the colour reads on both parts. */
function readable(hex: string, grounds: string[], light: boolean): string {
  let colour = hex;
  for (let step = 0; step < 100 && grounds.some(ground => contrast(colour, ground) < MIN_LINE_CONTRAST); step++) colour = shiftLightness(colour, light ? -0.02 : 0.02);
  return colour;
}

const DARK = {edge: '#111519', centre: '#1a2127', rim: '#4a545d', text: '#f1f3f5', grid: ['#4a545d', '#2a3137'] as [string, string], ground: '#20272c'};

export function viewColors(theme: Theme, look: ViewLook): ViewColors {
  if (look === 'dark') {
    const grounds = [DARK.edge, DARK.centre];
    return {look, ...DARK, ink: hex => readable(hex, grounds, false)};
  }
  // A light theme's own paper and ink; a dark theme gets a neutral light in its hue.
  const light = isLightTheme(theme), hue = theme.tokens.hue;
  const paper = light ? theme.tokens.background : hslToHex(hue, 0.12, 0.91);
  const text = light ? theme.tokens.text : hslToHex(hue, 0.16, 0.13);
  const edge = paper, centre = mix('#ffffff', paper, 0.55);
  let major = mix(text, paper, 0.38);
  for (let step = 0; step < 40 && contrast(major, edge) < MIN_GRID_CONTRAST + 0.1; step++) major = mix(text, major, 0.15);
  const grounds = [edge, centre];
  return {look, edge, centre, rim: mix(text, paper, 0.3), text, grid: [major, mix(text, paper, 0.18)], ground: mix(text, paper, 0.22), ink: hex => readable(hex, grounds, true)};
}

/** The style of the element that holds a 3D view (the canvas itself is see-through). */
export function viewStageStyle(colors: ViewColors): CSSProperties {
  const glow = colors.look === 'dark' ? 'rgb(255 255 255 / 0.10)' : 'rgb(0 0 0 / 0.10)';
  return {
    background: `radial-gradient(ellipse at 50% 42%, ${colors.centre} 0%, ${colors.edge} 72%)`,
    boxShadow: `inset 0 0 0 1px ${colors.rim}, inset 0 0 24px ${glow}`,
    color: colors.text,
  };
}

/** The sidebar mark's plate and its two gradients: dark as before, light in a light theme. */
export function brandPlate(light: boolean): {plate: string; violet: [string, string, string]; mint: [string, string, string]} {
  return light
    ? {plate: '#f3f4f8', violet: ['#7b3fc9', '#3149d6', '#14708f'], mint: ['#0e7a57', '#1667a3', '#4a3cc0']}
    : {plate: '#15171c', violet: ['#c98cff', '#4a6cff', '#7fe4ff'], mint: ['#5ff2c0', '#39b8ff', '#6c5cff']};
}
