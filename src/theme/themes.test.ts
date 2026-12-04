import { describe, expect, it } from 'vitest';
import { contrast, mix } from './colors';
import { MODE_VARIABLES, THEMES, TOKEN_KEYS, VARIABLES, applyTheme, deriveTokens, isLightTheme, presetToTheme, themeById, tokensStyle, tokensToMap } from './themes';
import { PALETTE_THEMES } from './paletteThemes';

describe('Theme Manager', () => {
  it('applies every token of a theme as a CSS variable and names the theme on the root', () => {
    const root = document.createElement('div');
    const theme = applyTheme('violet', [], root);
    expect(theme.id).toBe('violet');
    expect(root.dataset.theme).toBe('violet');
    for (const [key, variable] of Object.entries(VARIABLES)) {
      expect(root.style.getPropertyValue(variable)).toBe(String(theme.tokens[key as keyof typeof theme.tokens]));
    }
    expect(root.style.getPropertyValue('--hue')).toBe('252');
    // Back to the original: no data-theme, the original tokens.
    applyTheme('original', [], root);
    expect(root.dataset.theme).toBeUndefined();
    expect(root.style.getPropertyValue('--accent')).toBe('#9fe4c5');
    expect(root.style.getPropertyValue('--hue')).toBe('153');
  });
  it('derives a complete, readable theme from three colors and round-trips it through a preset', () => {
    const tokens = deriveTokens({accent: '#ff8800', background: '#141018', text: '#f4eef8'});
    for (const key of Object.keys(VARIABLES)) expect(tokens[key as keyof typeof tokens], key).toBeDefined();
    expect(tokens.hue).toBe(32);
    expect(contrast(tokens.primaryBg, tokens.primaryText)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(tokens.text, tokens.surface)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(tokens.secondary, tokens.surface)).toBeGreaterThanOrEqual(4.5);
    // Surfaces step up from the background; borders are lighter still.
    const l = (hex: string) => parseInt(hex.slice(1, 3), 16) + parseInt(hex.slice(3, 5), 16) + parseInt(hex.slice(5, 7), 16);
    expect(l(tokens.surface)).toBeGreaterThan(l(tokens.background));
    expect(l(tokens.border)).toBeGreaterThan(l(tokens.surface));
    const preset = {id: 'custom-x', name: 'Ember', icon: 'mint', tokens: tokensToMap(tokens)};
    const theme = presetToTheme(preset);
    expect(theme.tokens).toEqual(tokens);
    expect(theme.icon).toBe('mint');
    expect(themeById('custom-x', [preset]).name).toBe('Ember');
    const root = document.createElement('div');
    applyTheme('custom-x', [preset], root);
    expect(root.style.getPropertyValue('--accent')).toBe('#ff8800');
    expect(root.dataset.theme).toBe('custom-x');
  });
  it('tells the page which side a theme is on: dark as the stylesheets are written, light flipped', () => {
    const root = document.createElement('div');
    applyTheme('kelp-forest', [], root);
    expect(root.style.getPropertyValue('color-scheme')).toBe('dark');
    for (const [variable, value] of Object.entries(MODE_VARIABLES.dark)) expect(root.style.getPropertyValue(variable), variable).toBe(value);
    expect(root.dataset.side).toBe('dark');
    // A custom theme on a light background is light, from its tokens alone.
    const paper = {id: 'custom-paper', name: 'Paper', tokens: {...tokensToMap(themeById('original').tokens), background: '#f4f1ea', text: '#1d1b18'}};
    expect(isLightTheme(presetToTheme(paper))).toBe(true);
    applyTheme('custom-paper', [paper], root);
    expect(root.style.getPropertyValue('color-scheme')).toBe('light');
    expect(root.dataset.side).toBe('light');
    for (const [variable, value] of Object.entries(MODE_VARIABLES.light)) expect(root.style.getPropertyValue(variable), variable).toBe(value);
    expect(MODE_VARIABLES.light).toMatchObject({'--shade-flip': '100%', '--shade-flip-n': '100', '--shade-sign': '-1'});
    // And back.
    applyTheme('original', [], root);
    expect(root.style.getPropertyValue('--shade-sign')).toBe('1');
    expect(root.dataset.side).toBe('dark');
  });
  it('gives a preview every variable the page gets', () => {
    for (const theme of [themeById('original'), presetToTheme({id: 'custom-paper', name: 'Paper', tokens: {...tokensToMap(themeById('original').tokens), background: '#f4f1ea', text: '#1d1b18'}})]) {
      const root = document.createElement('div');
      applyTheme(theme.id, theme.custom ? [{id: theme.id, name: theme.name, tokens: tokensToMap(theme.tokens)}] : [], root);
      const style = tokensStyle(theme.tokens) as Record<string, string>;
      for (let i = 0; i < root.style.length; i++) {
        const property = root.style.item(i);
        if (property.startsWith('--')) expect(style[property], `${theme.id} ${property}`).toBe(root.style.getPropertyValue(property));
        if (property === 'color-scheme') expect(style.colorScheme, theme.id).toBe(root.style.getPropertyValue(property));
      }
    }
  });
  it('falls back to the original for an unknown theme and keeps every theme complete', () => {
    expect(themeById('nope').id).toBe('original');
    expect(themeById(undefined).id).toBe('original');
    const keys = Object.keys(VARIABLES);
    for (const theme of THEMES) {
      for (const key of keys) expect(theme.tokens[key as keyof typeof theme.tokens], `${theme.id} ${key}`).toBeDefined();
    }
  });
});

describe('Custom themes from three colors', () => {
  const TEXT_SURFACES = ['background', 'surface', 'surfaceSecondary', 'elevated', 'selected', 'hover', 'studioCard', 'sidebarBg', 'topbarBg', 'accentSoft', 'accentPanel'] as const;
  it('derive a dark theme exactly as before', () => {
    expect(deriveTokens({accent: '#ff8800', background: '#141018', text: '#f4eef8'})).toEqual({hue: 32, background: '#141018', surface: '#19141e', surfaceSecondary: '#1d1723', elevated: '#221b29', selected: '#282030', border: '#382d43', borderSubtle: '#2e2437', hover: '#2e2437', text: '#f4eef8', secondary: '#b5b0b9', muted: '#8f8a93', focus: '#ff8800', sidebarBg: '#17121c', topbarBg: '#19141e', brandMarkBorder: '#68537d', primaryBg: '#ff8800', primaryText: '#291f14', primaryHover: '#ff9b29', accent: '#ff8800', accentStrong: '#ffa033', accentText: '#291f14', accentDim: '#6a5339', accentSoft: '#31271c', accentSoftBorder: '#856847', accentPanel: '#2d241b', accentPanelBorder: '#584632', accentSelected: '#42362a', accentSelectedBorder: '#92724e', accentSelectedText: '#f3e2ce', accentOutline: '#ff8800', accentOutlineFaint: '#ff880022', accentFaint: '#ff880030', studioBorder: '#42354f', studioCard: '#1f1926'});
    expect(deriveTokens({accent: '#9fe4c5', background: '#0d0f11', text: '#f1f3f5'})).toEqual({hue: 153, background: '#0d0f11', surface: '#111417', surfaceSecondary: '#15181b', elevated: '#191d21', selected: '#1f2328', border: '#2c3339', borderSubtle: '#23292e', hover: '#23292e', text: '#f1f3f5', secondary: '#b1b3b5', muted: '#8a8c8e', focus: '#9fe4c5', sidebarBg: '#101214', topbarBg: '#111417', brandMarkBorder: '#566370', primaryBg: '#9fe4c5', primaryText: '#142920', primaryHover: '#bfedd8', accent: '#9fe4c5', accentStrong: '#c7efdd', accentText: '#142920', accentDim: '#396a54', accentSoft: '#1b3127', accentSoftBorder: '#478568', accentPanel: '#1b2d25', accentPanelBorder: '#315847', accentSelected: '#2a4137', accentSelectedBorder: '#4e9273', accentSelectedText: '#cef3e2', accentOutline: '#9fe4c5', accentOutlineFaint: '#9fe4c522', accentFaint: '#9fe4c530', studioBorder: '#353d45', studioCard: '#171a1e'});
    // A background darker than mid-grey stays on the dark side, however light the text.
    expect(deriveTokens({accent: '#5ff2c0', background: '#3a3f44', text: '#ffffff'})).toMatchObject({surface: '#3f444a', secondary: '#c8c9cb', muted: '#a6a9ab', accentSoft: '#1b312a', studioCard: '#454a50'});
  });
  it('derive a readable light theme from a light background', () => {
    for (const base of [{accent: '#3f6727', background: '#eceee5', text: '#17211a'}, {accent: '#f2a03d', background: '#f7f3ea', text: '#2a2118'}, {accent: '#9fe4c5', background: '#ffffff', text: '#000000'}, {accent: '#5b4bd6', background: '#d9dde3', text: '#30343a'}]) {
      const tokens = deriveTokens(base);
      const theme = presetToTheme({id: 'custom-light', name: 'Light', tokens: tokensToMap(tokens)});
      expect(isLightTheme(theme), base.background).toBe(true);
      expect(theme.light, base.background).toBe(true);
      for (const text of ['text', 'secondary', 'muted'] as const) for (const surface of TEXT_SURFACES) expect(contrast(tokens[text], tokens[surface]), `${base.background} ${text} on ${surface}`).toBeGreaterThanOrEqual(4.5);
      expect(contrast(tokens.primaryText, tokens.primaryBg), base.background).toBeGreaterThanOrEqual(4.5);
      expect(contrast(tokens.primaryText, tokens.primaryHover), base.background).toBeGreaterThanOrEqual(4.5);
      for (const surface of [tokens.surface, tokens.studioCard]) expect(contrast(tokens.accent, surface), `${base.background} accent`).toBeGreaterThanOrEqual(4.5);
      expect(contrast(tokens.accentSelectedText, tokens.accentSelected), base.background).toBeGreaterThanOrEqual(4.5);
      // Surfaces step down from the paper; borders are darker still.
      const l = (hex: string) => parseInt(hex.slice(1, 3), 16) + parseInt(hex.slice(3, 5), 16) + parseInt(hex.slice(5, 7), 16);
      expect(l(tokens.elevated), base.background).toBeLessThan(l(tokens.background));
      expect(l(tokens.border), base.background).toBeLessThan(l(tokens.elevated));
    }
  });
});

describe('The palette themes', () => {
  const DARK = ['Indigo hour', 'Cedar smoke', 'Moon haze', 'Kyoto dusk', 'Harbor dawn', 'Sage horizon', 'Kelp forest', 'Lantern dusk', 'Tottori dunes', 'Autumn ridge', 'Plum ember', 'Shrine gate', 'Red horizon'];
  const LIGHT = ['Moss light', 'Yuzu grove', 'Aurora field', 'Low tide', 'Fuji morning', 'Snow country', 'Persimmon haze'];
  const isColor = (value: string) => /^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(value) || value === 'transparent';
  it('adds the seven light themes, light and with the plain window icon', () => {
    const light = THEMES.filter(theme => theme.light);
    expect(light.map(theme => theme.name)).toEqual(LIGHT);
    expect(light.map(theme => theme.id)).toEqual(LIGHT.map(name => name.toLowerCase().replace(/ /g, '-')));
    for (const theme of light) {
      expect(theme.icon, theme.id).toBe('original');
      expect(theme.stops, theme.id).toHaveLength(5);
      expect(theme.effect?.name, theme.id).toBeTruthy();
      expect(isLightTheme(theme), theme.id).toBe(true);
    }
    expect(THEMES.filter(theme => !theme.light)).toHaveLength(16);
    const root = document.createElement('div');
    applyTheme('low-tide', [], root);
    expect(root.style.getPropertyValue('color-scheme')).toBe('light');
    expect(root.style.getPropertyValue('--shade-sign')).toBe('-1');
  });
  it('keeps the status texts readable on their tints in the light themes (4.5:1)', () => {
    const v = MODE_VARIABLES.light;
    const rgb = (list: string) => { const [r, g, b] = list.split(',').map(Number); return `#${[r, g, b].map(c => c.toString(16).padStart(2, '0')).join('')}`; };
    const tint = (value: string) => { const match = value.match(/rgba\((\d+), (\d+), (\d+), ([.\d]+)\)/)!; return {color: rgb(`${match[1]},${match[2]},${match[3]}`), alpha: Number(match[4])}; };
    let worst = Infinity;
    for (const {id, tokens} of THEMES.filter(theme => theme.light)) for (const under of [tokens.surface, tokens.studioCard, tokens.surfaceSecondary, tokens.accentPanel]) {
      const good = tint(v['--good-soft']);
      for (const [text, fill] of [[v['--good-text'], mix(good.color, under, good.alpha)], [v['--good-text'], under], [v['--warn-text'], mix(rgb(v['--warn-rgb']), under, .08)], [v['--problem-text'], mix(rgb(v['--problem-rgb']), under, .1)]]) {
        const ratio = contrast(text, fill);
        worst = Math.min(worst, ratio);
        expect(ratio, `${id}: ${text} on ${fill}`).toBeGreaterThanOrEqual(4.5);
      }
    }
    expect(worst).toBeGreaterThanOrEqual(4.6);
  });
  it('adds the thirteen dark themes after the three built in, each with its stops, number and stored effect', () => {
    expect(THEMES.slice(0, 3).map(theme => theme.id)).toEqual(['original', 'violet', 'mint']);
    const palette = THEMES.slice(3).filter(theme => !theme.light);
    expect(palette.map(theme => theme.name)).toEqual(DARK);
    expect(palette.map(theme => theme.id)).toEqual(DARK.map(name => name.toLowerCase().replace(/ /g, '-')));
    for (const theme of palette) {
      expect(theme.light, theme.id).toBe(false);
      expect(theme.icon, theme.id).toBe('original');
      expect(theme.stops, theme.id).toHaveLength(5);
      expect(theme.stops!.every(isColor), theme.id).toBe(true);
      expect(theme.number, theme.id).toBeGreaterThan(0);
      expect(theme.effect?.name, theme.id).toBeTruthy();
    }
    expect(themeById('kelp-forest').tokens.accent).toBe('#e3d7a4');
  });
  it('gives every theme every token as a valid color and a unique id', () => {
    expect(new Set(THEMES.map(theme => theme.id)).size).toBe(THEMES.length);
    for (const theme of THEMES) for (const key of TOKEN_KEYS) {
      const value = theme.tokens[key];
      if (key === 'hue') expect(Number.isFinite(value), `${theme.id} hue`).toBe(true);
      else expect(isColor(String(value)), `${theme.id} ${key} ${value}`).toBe(true);
    }
  });
  it('keeps text readable in every theme (4.5:1)', () => {
    const TEXT_SURFACES = ['background', 'surface', 'surfaceSecondary', 'elevated', 'selected', 'hover', 'studioCard', 'sidebarBg', 'topbarBg', 'accentSoft', 'accentPanel'] as const;
    let worst = {ratio: Infinity, where: ''};
    const check = (id: string, fg: string, bg: string, where: string) => {
      const ratio = contrast(fg, bg);
      if (ratio < worst.ratio) worst = {ratio, where: `${id}: ${where}`};
      expect(ratio, `${id}: ${where}`).toBeGreaterThanOrEqual(4.5);
    };
    for (const {id, tokens} of THEMES) {
      for (const text of ['text', 'secondary', 'muted'] as const) for (const surface of TEXT_SURFACES) check(id, tokens[text], tokens[surface], `${text} on ${surface}`);
      check(id, tokens.primaryText, tokens.primaryBg, 'primary text on primary');
      check(id, tokens.primaryText, tokens.primaryHover, 'primary text on primary hover');
      check(id, tokens.accent, tokens.surface, 'accent on surface');
      check(id, tokens.accent, tokens.studioCard, 'accent on card');
      check(id, tokens.accentSelectedText, tokens.accentSelected, 'pressed text');
    }
    expect(worst.ratio).toBeGreaterThanOrEqual(4.7);
  });
});

describe('theme descriptions', () => {
  it('say in plain words how each theme looks: light or dark first, no gradient stops or percentages', () => {
    for (const theme of PALETTE_THEMES) {
      expect(theme.description, theme.id).toMatch(theme.light ? /^Light: / : /^Dark: /);
      expect(theme.description, theme.id).not.toMatch(/stop|%/);
    }
  });
  it('are each the theme’s own', () => {
    expect(new Set(THEMES.map(theme => theme.description)).size).toBe(THEMES.length);
  });
});
