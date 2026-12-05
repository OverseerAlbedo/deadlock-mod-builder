import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { EFFECT_TEXTS, showEffectGroup, showPartEffectText, showPartKind, showPartNote, showStripRole } from './effectTexts';

const TREES = 'src-tauri/crates/deadlock-components/src/effect_trees.rs';
const COLORS = 'src-tauri/crates/deadlock-components/src/effect_colors.rs';

afterEach(() => setLanguage('en'));

describe('Extras → Effects: the group headings and colour roles Rust writes', () => {
  it('every template still matches the English the Rust code writes', () => {
    expect(missingInRust(EFFECT_TEXTS.trees, [TREES])).toEqual([]);
    expect(missingInRust(EFFECT_TEXTS.colors, [COLORS])).toEqual([]);
    expect(missingInRust(EFFECT_TEXTS.drivers.map((d) => `"${d}"`), [COLORS])).toEqual([]);
  });

  it('shows the headings in Chinese, the weapon name and the hero name as the interface has them', async () => {
    await setLanguage('zh-CN');
    expect(showEffectGroup({ key: 'weapon:x', name: "Weapon · Johann's Gift" })).toBe("武器 · Johann's Gift");
    expect(showEffectGroup({ key: 'elsewhere', name: 'Used elsewhere in the game' })).toBe('游戏中其他地方也使用');
    expect(showEffectGroup({ key: 'unlinked', name: "Other files in Sample's folders" })).toBe('Sample 文件夹中的其他文件');
    expect(showEffectGroup({ key: 'hero:hero_sample', name: 'Sample' })).toBe('Sample');
    expect(showEffectGroup({ key: 'ability:x', name: 'Essence Bomb' })).toBe('Essence Bomb');
  });

  it('shows the colour roles in Chinese', async () => {
    await setLanguage('zh-CN');
    expect(showStripRole("the part's own color")).toBe('部件自身的颜色');
    expect(showStripRole('color over its life')).toBe('随生命周期变化的颜色');
    expect(showStripRole('color across its particles')).not.toMatch(/[A-Za-z]/);
    expect(showStripRole('tint applied when drawn, changing over its life')).not.toMatch(/[A-Za-z]/);
  });

  it('shows English as it came', async () => {
    expect(showEffectGroup({ key: 'unlinked', name: "Other files in Sample's folders" })).toBe("Other files in Sample's folders");
    expect(showStripRole("the part's own color")).toBe("the part's own color");
  });
});

describe('Extras → Effects: what a part draws and why it keeps its colors (Advanced)', () => {
  const EDIT = 'src-tauri/crates/deadlock-components/src/effect_edit.rs';
  it('every template still matches the English the Rust code writes', () => {
    expect(missingInRust(EFFECT_TEXTS.kinds.map((k) => `"${k}"`), [TREES])).toEqual([]);
    expect(missingInRust([...EFFECT_TEXTS.notes, ...EFFECT_TEXTS.noteValues], [TREES, EDIT])).toEqual([]);
  });

  it('shows the kinds, the kind notes and the reasons in Chinese, file names and colors as they came', async () => {
    await setLanguage('zh-CN');
    // "3D" stays as it is in Chinese too.
    const latin = (text: string) => text.replace(/3D/g, '');
    for (const kind of EFFECT_TEXTS.kinds) expect(latin(showPartKind(kind))).not.toMatch(/[A-Za-z]/);
    expect(showPartKind('Glow sprites + Light')).not.toMatch(/[A-Za-z]/);
    for (const note of EFFECT_TEXTS.notes.filter((n) => !n.includes('{'))) expect(latin(showPartNote(note)), note).not.toMatch(/[A-Za-z]/);
    const texture = showPartNote("the texture uv_warp_01.vtex has a color of its own (#A08060): the part's color changes, but that tint stays mixed in");
    expect(texture).toContain('uv_warp_01.vtex');
    expect(texture).toContain('#A08060');
    expect(texture.replace('uv_warp_01.vtex', '').replace('#A08060', '')).not.toMatch(/[A-Za-z]/);
    expect(showPartNote('the texture a.vtex is not in the game files, so its colors were not checked; if it is colored, that tint stays').replace('a.vtex', '')).not.toMatch(/[A-Za-z]/);
    expect(showPartNote('the color comes from an input this editor does not change (color from a PF_TYPE_X input)').replace('PF_TYPE_X', '')).not.toMatch(/[A-Za-z]/);
    await setLanguage('en');
    expect(showPartKind('Glow sprites + Light')).toBe('Glow sprites + Light');
  });
});

describe('Extras → Effects: the names of the effects on hero parts (resources/catalog/part_effects.json)', () => {
  it('every group and effect name of the table is marked for translation, and shown in Chinese', async () => {
    const table = (await import('../../resources/catalog/part_effects.json')).default as { name: string; effects: { label: string }[] }[];
    const names = table.flatMap((g) => [g.name, ...g.effects.map((e) => e.label)]);
    expect(names.length).toBeGreaterThan(0);
    expect(names.filter((n) => !EFFECT_TEXTS.partEffects.includes(n))).toEqual([]);
    await setLanguage('zh-CN');
    for (const name of names) expect(showPartEffectText(name)).not.toMatch(/[A-Za-z]/);
    await setLanguage('en');
    expect(showPartEffectText('Jetpack effects')).toBe('Jetpack effects');
  });
});
