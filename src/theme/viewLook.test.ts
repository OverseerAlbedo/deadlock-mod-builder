import { describe, expect, it } from 'vitest';
import { contrast } from './colors';
import { allThemes, isLightTheme, themeById } from './themes';
import { DEFAULT_VIEW_BACKDROP, LINE_COLOURS, MIN_LINE_CONTRAST, MIN_GRID_CONTRAST, brandPlate, viewBackdropOf, viewColors, viewLook, viewStageStyle } from './viewLook';

const themes = allThemes([]);
const looks = ['dark', 'light'] as const;

describe('The backdrop of the 3D views', () => {
  it('follows the theme unless the user chose one: dark views in a dark theme, light views in a light theme', () => {
    expect(DEFAULT_VIEW_BACKDROP).toBe('');
    expect(viewLook(themeById('original'), '')).toBe('dark');
    expect(viewLook(themeById('snow-country'), '')).toBe('light');
    expect(viewLook(themeById('original'), 'light')).toBe('light');
    expect(viewLook(themeById('snow-country'), 'dark')).toBe('dark');
    expect(viewBackdropOf(undefined)).toBe('');
    expect(viewBackdropOf('light')).toBe('light');
    expect(viewBackdropOf('pink')).toBe('');
  });
  it('keeps the dark view as it was, now with a soft light in the middle and a light rim', () => {
    const dark = viewColors(themeById('original'), 'dark');
    expect(dark.edge).toBe('#111519');
    expect(contrast(dark.centre, '#000000')).toBeGreaterThan(contrast(dark.edge, '#000000'));
    expect(contrast(dark.rim, dark.edge)).toBeGreaterThan(1.5);
    expect(dark.ink('#c5d3de')).toBe('#c5d3de');
    const style = viewStageStyle(dark);
    expect(String(style.background)).toContain('radial-gradient');
    expect(String(style.boxShadow)).toContain('inset');
  });
  it('takes the light view from a light theme\'s own colours, and a neutral light from a dark theme\'s hue', () => {
    const snow = themeById('snow-country'), light = viewColors(snow, 'light');
    expect(contrast(light.edge, snow.tokens.background)).toBeLessThan(1.15);
    expect(light.text).toBe(snow.tokens.text);
    const original = viewColors(themeById('original'), 'light');
    expect(contrast(original.edge, '#ffffff')).toBeLessThan(1.4);
  });
  it('keeps the grid, the bone lines, the highlights and the text readable on both backdrops in every theme', () => {
    for (const theme of themes) for (const look of looks) {
      const colors = viewColors(theme, look), at = `${theme.id} ${look}`;
      for (const ground of [colors.edge, colors.centre]) {
        expect(contrast(colors.grid[0], ground), `${at} grid`).toBeGreaterThanOrEqual(MIN_GRID_CONTRAST);
        expect(contrast(colors.text, ground), `${at} text`).toBeGreaterThanOrEqual(4.5);
        for (const line of [...LINE_COLOURS, theme.tokens.accent, theme.tokens.text, theme.tokens.secondary]) {
          expect(contrast(colors.ink(line), ground), `${at} ${line}`).toBeGreaterThanOrEqual(MIN_LINE_CONTRAST);
        }
      }
    }
  });
  it('keeps a line colour that already reads, and only darkens the ones that do not', () => {
    const light = viewColors(themeById('original'), 'light');
    expect(light.ink('#202020')).toBe('#202020');
    expect(light.ink('#ffffff')).not.toBe('#ffffff');
  });
  it('gives the sidebar mark a light plate in a light theme', () => {
    expect(brandPlate(false).plate).toBe('#15171c');
    const light = brandPlate(true);
    expect(contrast(light.plate, '#ffffff')).toBeLessThan(1.3);
    for (const stop of light.violet) expect(contrast(stop, light.plate)).toBeGreaterThanOrEqual(3);
    for (const stop of light.mint) expect(contrast(stop, light.plate)).toBeGreaterThanOrEqual(3);
    for (const theme of themes) if (isLightTheme(theme)) expect(viewLook(theme, '')).toBe('light');
  });
});
