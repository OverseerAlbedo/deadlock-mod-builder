/** The Theme Manager: every theme is one set of design tokens, applied to <html>
 * as CSS variables, and every component paints only with those variables (the
 * accent and chrome tokens, and `--hue`, which every tinted neutral in the
 * stylesheets is relative to). Success, warning and error colors are not
 * tokens: Completed stays green and an error stays red in every theme. The
 * built-in themes are below; custom themes (Settings → Appearance → Customize)
 * are `ThemePreset`s saved in settings.json, derived from three base colors
 * plus any token the user set by hand. */
// i18n-area: settings
import type { CSSProperties } from 'react';
import { m, mc } from '../i18n';
import { PALETTE_THEMES } from './paletteThemes';
import { contrast, hexToHsl, hslToHex, isHex, mix, shiftLightness, withLightness, withSaturation } from './colors';

export interface ThemeTokens {
  /** The hue every tinted neutral and shade in the stylesheets is relative to (153 = the original green-teal). */
  hue: number;
  background: string; surface: string; surfaceSecondary: string; elevated: string; selected: string;
  border: string; borderSubtle: string; hover: string;
  text: string; secondary: string; muted: string; focus: string;
  sidebarBg: string; topbarBg: string; brandMarkBorder: string;
  primaryBg: string; primaryText: string; primaryHover: string;
  accent: string; accentStrong: string; accentText: string; accentDim: string;
  accentSoft: string; accentSoftBorder: string; accentPanel: string; accentPanelBorder: string;
  accentSelected: string; accentSelectedBorder: string; accentSelectedText: string;
  accentOutline: string; accentOutlineFaint: string; accentFaint: string;
  studioBorder: string; studioCard: string;
}
/** Which window icon a theme uses (the built-in Ds). */
export type ThemeIcon = 'original' | 'violet' | 'mint';
export interface Theme {
  id: string; name: string; description: string; icon: ThemeIcon; custom?: boolean; base?: BaseColors; tokens: ThemeTokens;
  /** A light theme (dark text on light surfaces); absent means dark. */ light?: boolean;
  /** A palette theme's five gradient colours, 0 % to 100 %; the others draw theirs from their tokens (`themeStops`). */ stops?: string[];
  /** A palette theme's number on its card. */ number?: number;
  /** The pattern the theme is meant to draw and its setting: kept for a later version, not drawn. */ effect?: {name: string; parameter: string; value: string};
}
/** The three colors a custom theme starts from; everything else is derived. */
export interface BaseColors { accent: string; background: string; text: string }
/** A custom theme as saved in settings.json. */
export interface ThemePreset { id: string; name: string; icon?: string; base?: Record<string, string> | null; tokens: Record<string, string> }

const ORIGINAL: ThemeTokens = {
  hue: 153,
  background: '#0d0f11', surface: '#121518', surfaceSecondary: '#171a1e', elevated: '#1c2024', selected: '#22272d',
  border: '#30363d', borderSubtle: '#24292f', hover: '#282e34',
  text: '#f1f3f5', secondary: '#afb7bf', muted: '#919ba6', focus: '#9fe4c5',
  sidebarBg: '#101214', topbarBg: '#111417', brandMarkBorder: '#636d78',
  primaryBg: '#ebedf0', primaryText: '#171a1e', primaryHover: '#ffffff',
  accent: '#9fe4c5', accentStrong: '#c1f4dc', accentText: '#14291f', accentDim: '#3b6553',
  accentSoft: '#1d3028', accentSoftBorder: '#477762', accentPanel: '#1b2d25', accentPanelBorder: '#365647',
  accentSelected: '#2a3e36', accentSelectedBorder: '#5b7b6d', accentSelectedText: '#cbefde',
  accentOutline: '#73b992', accentOutlineFaint: '#73b99222', accentFaint: '#9fe4c530',
  studioBorder: '#303c44', studioCard: '#171d22',
};
const VIOLET: ThemeTokens = {
  hue: 252,
  background: '#0c0e15', surface: '#12151f', surfaceSecondary: '#171b27', elevated: '#1c2131', selected: '#262c40',
  border: '#323a55', borderSubtle: '#252b3d', hover: '#2b3249',
  text: '#eef0fa', secondary: '#b4bbd3', muted: '#959db8', focus: '#a394ff',
  sidebarBg: '#0e1019', topbarBg: '#10131c', brandMarkBorder: 'transparent',
  primaryBg: '#9d8bff', primaryText: '#150f33', primaryHover: '#b7a9ff',
  accent: '#9d8bff', accentStrong: '#b7a9ff', accentText: '#150f33', accentDim: '#564b9e',
  accentSoft: '#231f3f', accentSoftBorder: '#5a50a8', accentPanel: '#1c1a35', accentPanelBorder: '#3d3870',
  accentSelected: '#2b2754', accentSelectedBorder: '#6a60bd', accentSelectedText: '#ddd6ff',
  accentOutline: '#9d8bff', accentOutlineFaint: '#9d8bff22', accentFaint: '#9d8bff30',
  studioBorder: '#353e5c', studioCard: '#161a27',
};
const MINT: ThemeTokens = {
  hue: 162,
  background: '#0b1213', surface: '#10191a', surfaceSecondary: '#151f20', elevated: '#1a2628', selected: '#223134',
  border: '#2d4044', borderSubtle: '#233235', hover: '#27383b',
  text: '#eef5f3', secondary: '#b2c4be', muted: '#91a5a0', focus: '#39b8ff',
  sidebarBg: '#0d1516', topbarBg: '#0f1819', brandMarkBorder: 'transparent',
  primaryBg: '#5ff2c0', primaryText: '#06302a', primaryHover: '#93f7d6',
  accent: '#5ff2c0', accentStrong: '#93f7d6', accentText: '#06302a', accentDim: '#2f8a74',
  accentSoft: '#163229', accentSoftBorder: '#2f7a66', accentPanel: '#142b26', accentPanelBorder: '#2a5a4e',
  accentSelected: '#1d4038', accentSelectedBorder: '#3f8a77', accentSelectedText: '#cafff1',
  accentOutline: '#5ff2c0', accentOutlineFaint: '#5ff2c022', accentFaint: '#5ff2c030',
  studioBorder: '#2f4448', studioCard: '#141e20',
};

/** The three themes the app has had from the start; their icons are the editor's window-icon choices. */
export const BUILT_IN_THEMES: Theme[] = [
  {id: 'original', name: mc('theme name', 'Original'), description: m('The app as released: grey chrome, green-teal accents.'), icon: 'original', tokens: ORIGINAL},
  {id: 'violet', name: mc('theme name', 'Violet D'), description: m('After the violet D icon: blue-black surfaces, violet accents.'), icon: 'violet', tokens: VIOLET},
  {id: 'mint', name: mc('theme name', 'Mint D'), description: m('After the mint D icon: teal-black surfaces, mint accents, sky focus.'), icon: 'mint', tokens: MINT},
];
export const THEMES: Theme[] = [...BUILT_IN_THEMES, ...PALETTE_THEMES];

/** A theme's five gradient colours: its own stops, or for a theme without them background → card → dim accent → accent → strong accent. */
export function themeStops(theme: Theme): string[] {
  const {background, studioCard, accentDim, accent, accentStrong} = theme.tokens;
  return theme.stops ?? [background, studioCard, accentDim, accent, accentStrong];
}

/** Token name → CSS variable the stylesheets read. */
export const VARIABLES: Record<keyof ThemeTokens, string> = {
  hue: '--hue',
  background: '--background', surface: '--surface', surfaceSecondary: '--surface-secondary', elevated: '--elevated', selected: '--selected',
  border: '--border', borderSubtle: '--border-subtle', hover: '--hover',
  text: '--text', secondary: '--secondary', muted: '--muted', focus: '--focus',
  sidebarBg: '--sidebar-bg', topbarBg: '--topbar-bg', brandMarkBorder: '--brand-mark-border',
  primaryBg: '--primary-bg', primaryText: '--primary-text', primaryHover: '--primary-hover',
  accent: '--accent', accentStrong: '--accent-strong', accentText: '--accent-text', accentDim: '--accent-dim',
  accentSoft: '--accent-soft', accentSoftBorder: '--accent-soft-border', accentPanel: '--accent-panel', accentPanelBorder: '--accent-panel-border',
  accentSelected: '--accent-selected', accentSelectedBorder: '--accent-selected-border', accentSelectedText: '--accent-selected-text',
  accentOutline: '--accent-outline', accentOutlineFaint: '--accent-outline-faint', accentFaint: '--accent-faint',
  studioBorder: '--studio-border', studioCard: '--studio-card',
};
export const TOKEN_KEYS = Object.keys(VARIABLES) as (keyof ThemeTokens)[];

/** A whole theme from three colors: surfaces step up from the background,
 * text greys mix toward it, the accent family keeps the accent's hue, and the
 * primary button is the accent with whichever text reads on it. */
export function deriveTokens(base: BaseColors): ThemeTokens {
  const accent = isHex(base.accent) ? base.accent : ORIGINAL.accent;
  const background = isHex(base.background) ? base.background : ORIGINAL.background;
  const text = isHex(base.text) ? base.text : ORIGINAL.text;
  if (contrast(background, '#000000') > contrast(background, '#ffffff')) return deriveLightTokens(accent, background, text);
  const bg = (delta: number) => shiftLightness(background, delta);
  const tint = (s: number, l: number) => withLightness(withSaturation(accent, s), l);
  const dark = tint(.35, .12);
  const accentText = contrast(accent, dark) >= contrast(accent, '#ffffff') ? dark : '#ffffff';
  return {
    hue: Math.round(hexToHsl(accent)[0]),
    background, surface: bg(.02), surfaceSecondary: bg(.035), elevated: bg(.055), selected: bg(.08),
    border: bg(.14), borderSubtle: bg(.10), hover: bg(.10),
    text, secondary: mix(text, background, .72), muted: mix(text, background, .55), focus: accent,
    sidebarBg: bg(.012), topbarBg: bg(.02), brandMarkBorder: bg(.33),
    primaryBg: accent, primaryText: accentText, primaryHover: shiftLightness(accent, .08),
    accent, accentStrong: shiftLightness(accent, .1), accentText, accentDim: tint(.3, .32),
    accentSoft: tint(.28, .15), accentSoftBorder: tint(.3, .4), accentPanel: tint(.25, .14), accentPanelBorder: tint(.28, .27),
    accentSelected: tint(.22, .21), accentSelectedBorder: tint(.3, .44), accentSelectedText: tint(.6, .88),
    accentOutline: accent, accentOutlineFaint: `${accent}22`, accentFaint: `${accent}30`,
    studioBorder: bg(.18), studioCard: bg(.045),
  };
}

/** Moves a colour's lightness one way (+1 lighter, −1 darker) until it reaches `ratio` against every colour in `against`. */
function untilContrast(hex: string, against: string[], ratio: number, direction: 1 | -1): string {
  let out = hex;
  for (let step = 0; step < 100 && against.some(other => contrast(out, other) < ratio); step++) out = shiftLightness(out, direction * .01);
  return out;
}

/** The light side of `deriveTokens` (a background lighter than mid-grey), as the light palette
 * themes are made: surfaces step DOWN in lightness from the paper, the text is dark, and the
 * accent is moved darker until it reads as text on the surfaces and on its own soft fills. */
function deriveLightTokens(accentBase: string, background: string, textBase: string): ThemeTokens {
  const bg = (delta: number) => shiftLightness(background, delta);
  const [accentHue, accentSaturation, accentLightness] = hexToHsl(accentBase);
  const tint = (s: number, l: number) => hslToHex(accentHue, s, l);
  const surfaces = {surface: bg(.025), surfaceSecondary: bg(-.02), elevated: bg(-.035), selected: bg(-.065), hover: bg(-.05), sidebarBg: bg(-.025), topbarBg: bg(-.012), studioCard: bg(.045)};
  const accentSoft = tint(Math.min(accentSaturation, .5), .90), accentSelected = tint(.42, .86);
  const all = [background, ...Object.values(surfaces), accentSoft];
  const text = untilContrast(textBase, all, 7, -1);
  let k = .74, secondary = mix(text, background, k);
  while (all.some(surface => contrast(secondary, surface) < 6) && k < 1) { k += .01; secondary = mix(text, background, k); }
  k = .58; let muted = mix(text, background, k);
  while (all.some(surface => contrast(muted, surface) < 4.75) && k < 1) { k += .01; muted = mix(text, background, k); }
  let accent = untilContrast(hslToHex(accentHue, Math.max(accentSaturation, .45), Math.min(accentLightness, .42)), [surfaces.surface, surfaces.studioCard, surfaces.elevated, surfaces.selected], 4.8, -1);
  accent = untilContrast(accent, [accentSoft, accentSelected], 4.5, -1);
  const accentStrong = shiftLightness(accent, -.07), dark = tint(.35, .1);
  const accentText = contrast(accent, '#ffffff') >= contrast(accent, dark) ? '#ffffff' : dark;
  return {
    hue: Math.round(accentHue),
    background, ...surfaces,
    border: bg(-.22), borderSubtle: bg(-.12),
    text, secondary, muted, focus: accent,
    brandMarkBorder: bg(-.4),
    primaryBg: accent, primaryText: accentText, primaryHover: accentStrong,
    accent, accentStrong, accentText, accentDim: tint(.3, .62),
    accentSoft, accentSoftBorder: tint(.4, .66), accentPanel: tint(.35, .93), accentPanelBorder: tint(.32, .80),
    accentSelected, accentSelectedBorder: tint(.4, .55), accentSelectedText: tint(.6, .2),
    accentOutline: accent, accentOutlineFaint: `${accent}22`, accentFaint: `${accent}30`,
    studioBorder: bg(-.16),
  };
}

const ICONS: ThemeIcon[] = ['original', 'violet', 'mint'];
export const iconOf = (value: string | undefined): ThemeIcon => (ICONS as string[]).includes(value ?? '') ? value as ThemeIcon : 'original';

/** A saved custom theme as a Theme (missing tokens fall back to the original's). */
export function presetToTheme(preset: ThemePreset): Theme {
  const tokens = {...ORIGINAL} as ThemeTokens;
  for (const key of TOKEN_KEYS) {
    const value = preset.tokens[key];
    if (value === undefined) continue;
    if (key === 'hue') { const hue = Number(value); if (Number.isFinite(hue)) tokens.hue = hue; }
    else (tokens as unknown as Record<string, string>)[key] = value;
  }
  const base = preset.base && isHex(preset.base.accent ?? '') && isHex(preset.base.background ?? '') && isHex(preset.base.text ?? '')
    ? {accent: preset.base.accent, background: preset.base.background, text: preset.base.text} : undefined;
  return {id: preset.id, name: preset.name, description: m('Your theme.'), icon: iconOf(preset.icon), custom: true, base, tokens, light: tokensAreLight(tokens)};
}
export function tokensToMap(tokens: ThemeTokens): Record<string, string> {
  return Object.fromEntries(TOKEN_KEYS.map(key => [key, String(tokens[key])]));
}
export const newPresetId = () => `custom-${Date.now().toString(36)}-${Math.floor(Math.random() * 1e6).toString(36)}`;

export function allThemes(customs: ThemePreset[] = []): Theme[] {
  return [...THEMES, ...customs.map(presetToTheme)];
}
export function themeById(id: string | undefined, customs: ThemePreset[] = []): Theme {
  return allThemes(customs).find(theme => theme.id === id) ?? THEMES[0];
}
/** Light or dark, from the tokens alone (a saved custom theme has no other mark): dark text reads better on the background. */
export const tokensAreLight = (tokens: ThemeTokens) => isHex(tokens.background) && contrast(tokens.background, '#000000') > contrast(tokens.background, '#ffffff');
export const isLightTheme = (theme: Theme) => theme.light ?? tokensAreLight(theme.tokens);

/** The variables that tell the stylesheets which side a theme is on. The stylesheets are
 * written dark: a tinted shade's lightness is `calc(var(--shade-flip) + var(--shade-sign) * L%)`
 * and a fixed colour's `hsl(from #… h s calc(var(--shade-flip-n) + var(--shade-sign) * l))`, so on
 * the dark side (the values in styles.css :root) every colour is exactly as written, and on the
 * light side its lightness is turned over (L → 100 − L). The status texts get their own light values. */
export const MODE_VARIABLES: Record<'dark' | 'light', Record<string, string>> = {
  dark: {'--shade-flip': '0%', '--shade-flip-n': '0', '--shade-sign': '1',
    '--good-text': '#9fd4b0', '--good-soft': 'rgba(76, 160, 104, .08)', '--good-border': 'rgba(76, 160, 104, .22)',
    '--warn-text': '#ecd28f', '--warn-rgb': '214, 170, 64', '--problem-text': '#f2b8bc', '--problem-rgb': '214, 84, 96', '--ok-text': '#7fe0b0'},
  light: {'--shade-flip': '100%', '--shade-flip-n': '100', '--shade-sign': '-1',
    '--good-text': '#1c6a43', '--good-soft': 'rgba(40, 140, 80, .10)', '--good-border': 'rgba(40, 140, 80, .32)',
    '--warn-text': '#6e5208', '--warn-rgb': '190, 140, 20', '--problem-text': '#a01d2c', '--problem-rgb': '200, 50, 64', '--ok-text': '#1c6a43'},
};
const sideOf = (tokens: ThemeTokens, light?: boolean) => (light ?? tokensAreLight(tokens)) ? 'light' : 'dark';

/** The tokens as inline CSS variables, for a preview that must not change the app (the side's variables included). */
export function tokensStyle(tokens: ThemeTokens, light?: boolean): CSSProperties {
  const side = sideOf(tokens, light);
  const style: Record<string, string> = {...MODE_VARIABLES[side], colorScheme: side};
  for (const key of TOKEN_KEYS) style[VARIABLES[key]] = String(tokens[key]);
  return style as CSSProperties;
}

/** Apply a theme: its tokens and its side's variables become the CSS variables of `root`
 * (the document element), `color-scheme` follows the side, `data-side` names the side and
 * `data-theme` the theme (absent for the original). */
export function applyTheme(id: string | undefined, customs: ThemePreset[] = [], root: HTMLElement = document.documentElement): Theme {
  const theme = themeById(id, customs);
  const side = sideOf(theme.tokens, theme.light);
  for (const key of TOKEN_KEYS) root.style.setProperty(VARIABLES[key], String(theme.tokens[key]));
  for (const [variable, value] of Object.entries(MODE_VARIABLES[side])) root.style.setProperty(variable, value);
  root.style.setProperty('color-scheme', side);
  root.style.setProperty('color', theme.tokens.text);
  root.style.setProperty('background', theme.tokens.background);
  root.dataset.side = side;
  if (theme.id === 'original') delete root.dataset.theme; else root.dataset.theme = theme.id;
  return theme;
}
