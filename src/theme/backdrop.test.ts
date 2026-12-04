import { describe, expect, it } from 'vitest';
import { BACKDROP_THEMES, DEFAULT_THEME_EFFECT, DEFAULT_THEME_EFFECT_MOTION, DEFAULT_THEME_EFFECT_STRENGTH, DEFAULT_THEME_GRADIENT, MIN_CONTRAST, STRENGTHS, STRENGTH_ALPHA, backdropChoices, backdropMode, effectAlpha, hasBackdrop, inkOf, layerContrast, lightAt, stopAt } from './backdrop';
import { PALETTE_THEMES } from './paletteThemes';
import { BUILT_IN_THEMES, presetToTheme, themeById } from './themes';

const choices = backdropChoices(null);
describe('The layer behind the pages', () => {
  it('belongs to the twenty palette themes only', () => {
    expect(PALETTE_THEMES).toHaveLength(20);
    for (const theme of PALETTE_THEMES) expect(hasBackdrop(theme), theme.id).toBe(true);
    for (const theme of BUILT_IN_THEMES) expect(hasBackdrop(theme), theme.id).toBe(false);
    const custom = presetToTheme({id: 'custom-x', name: 'Mine', tokens: {}});
    expect(hasBackdrop(custom)).toBe(false);
    expect(Object.keys(BACKDROP_THEMES).sort()).toEqual(PALETTE_THEMES.map(theme => theme.id).sort());
  });
  it('gives every palette theme a gradient alpha and a short plain name (a name after a person stays stored only)', () => {
    for (const theme of PALETTE_THEMES) {
      const entry = BACKDROP_THEMES[theme.id];
      expect(entry.alpha, theme.id).toBeGreaterThan(0.1);
      expect(entry.alpha, theme.id).toBeLessThanOrEqual(0.22);
      expect(entry.short.length, theme.id).toBeGreaterThan(3);
    }
    expect(BACKDROP_THEMES['persimmon-haze'].short.toLowerCase()).not.toContain('bayer');
  });
  it('starts a new user with the effect on, quiet and moving, and the gradient on', () => {
    expect(choices).toEqual({effect: DEFAULT_THEME_EFFECT, strength: DEFAULT_THEME_EFFECT_STRENGTH, motion: DEFAULT_THEME_EFFECT_MOTION, gradient: DEFAULT_THEME_GRADIENT});
    expect(choices).toEqual({effect: true, strength: 'quiet', motion: true, gradient: true});
    expect(backdropChoices({theme_effect: false, theme_effect_strength: 'clear', theme_effect_motion: false, theme_gradient: false})).toEqual({effect: false, strength: 'clear', motion: false, gradient: false});
    expect(backdropChoices({theme_effect_strength: 'loud'}).strength).toBe('quiet');
  });
  it('reads the gradient from the top (0 %) to the bottom (100 %)', () => {
    const indigo = themeById('indigo-hour');
    expect(stopAt(indigo.stops!, 0).map(Math.round)).toEqual([0x23, 0x28, 0x4f]);
    expect(stopAt(indigo.stops!, 1).map(Math.round)).toEqual([0xf4, 0xc9, 0x9e]);
    expect(lightAt(indigo.stops!, 0)).toBeLessThan(lightAt(indigo.stops!, 1));
  });
  it('inks a dark theme in its lightest stop and a light theme in its text colour', () => {
    expect(inkOf(themeById('indigo-hour')).map(Math.round)).toEqual([0xf4, 0xc9, 0x9e]);
    const low = themeById('low-tide');
    expect(inkOf(low).map(Math.round)).toEqual([0x12, 0x1e, 0x26]);
  });
  it('keeps every text over the layer at 4.5:1 in all twenty themes at every strength', () => {
    const failures: string[] = [];
    for (const theme of PALETTE_THEMES) for (const strength of STRENGTHS) for (const gradient of [true, false]) {
      const alpha = effectAlpha(theme, strength, gradient);
      expect(alpha).toBeLessThanOrEqual(STRENGTH_ALPHA[strength]);
      for (const {label, ratio} of layerContrast(theme, alpha, gradient)) if (ratio < MIN_CONTRAST) failures.push(`${theme.id} ${strength} ${label} ${ratio.toFixed(2)}`);
    }
    expect(failures).toEqual([]);
  });
  it('keeps the quiet strength as written in the themes the pictures show', () => {
    for (const id of ['indigo-hour', 'kyoto-dusk', 'shrine-gate', 'kelp-forest', 'low-tide']) expect(effectAlpha(themeById(id), 'quiet'), id).toBe(STRENGTH_ALPHA.quiet);
  });
  it('draws nothing, a still picture, a paused one or a slow loop as the window, the work and Windows ask', () => {
    const indigo = themeById('indigo-hour');
    const base = {theme: indigo, choices, hidden: false, busy: false, reducedMotion: false};
    expect(backdropMode(base)).toBe('moving');
    expect(backdropMode({...base, theme: themeById('original')})).toBe('none');
    expect(backdropMode({...base, choices: {...choices, effect: false, gradient: false}})).toBe('none');
    expect(backdropMode({...base, choices: {...choices, effect: false}})).toBe('still');
    expect(backdropMode({...base, hidden: true})).toBe('paused');
    expect(backdropMode({...base, busy: true})).toBe('paused');
    expect(backdropMode({...base, reducedMotion: true})).toBe('still');
    expect(backdropMode({...base, choices: {...choices, motion: false}})).toBe('still');
  });
});
