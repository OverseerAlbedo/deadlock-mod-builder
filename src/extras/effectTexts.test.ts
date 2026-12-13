import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { EFFECT_TEXTS, showEffectGroup, showPartEffectText, showPartKind, showPartNote, showPickText, showPlayerText, showStripRole, shownTreeName } from './effectTexts';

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

  it('starts the names of weapon and melee effects with their group name in Chinese, the part as it came', async () => {
    const tree = (group: string, groupName: string, name: string) => ({ name, label: '', group, group_name: groupName });
    expect(shownTreeName(tree('weapon:gun', 'Weapon', 'Weapon · tracer'))).toBe('Weapon · tracer');
    await setLanguage('zh-CN');
    expect(shownTreeName(tree('weapon:gun', 'Weapon', 'Weapon · tracer'))).toBe('武器 · tracer');
    expect(shownTreeName(tree('melee:fists', 'Melee', 'Melee · swing'))).toMatch(/^[^A-Za-z]+ · swing$/);
    expect(shownTreeName(tree('weapon:alt', 'Second weapon', 'Second weapon · shot'))).toMatch(/^[^A-Za-z]+ · shot$/);
    expect(shownTreeName(tree('unlinked', "Other files in Sample's folders", 'Weapon · tracer'))).toBe('Weapon · tracer');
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

describe("Extras → Effects: why a part's own setting is left, the light notes, the main color pick and the preview's notes", () => {
  const EDIT = 'src-tauri/crates/deadlock-components/src/effect_edit.rs';
  const PLAYER = 'tools/effect-player/Serve.cs';
  it('every template still matches the English the back end writes', () => {
    expect(missingInRust(EFFECT_TEXTS.reasons, [TREES, EDIT])).toEqual([]);
    expect(missingInRust(EFFECT_TEXTS.pick, [COLORS])).toEqual([]);
    expect(missingInRust(EFFECT_TEXTS.player, [PLAYER])).toEqual([]);
  });

  it('shows them in Chinese, names and paths as they came', async () => {
    await setLanguage('zh-CN');
    const latin = (text: string) => text.replace(/3D/g, '');
    for (const reason of EFFECT_TEXTS.reasons.filter((r) => !r.includes('{'))) expect(latin(showPartNote(reason)), reason).not.toMatch(/[A-Za-z]/);
    expect(latin(showPartNote('only 3D model parts have a size of their own'))).not.toMatch(/[A-Za-z]/);
    expect(showPartNote('the game sets its opacity while the effect plays')).not.toMatch(/[A-Za-z]/);
    expect(showPartNote('this kind of part (a model) has no brightness setting to change')).not.toMatch(/[A-Za-z]/);
    expect(showPartNote('the game sets m_flRadiusScale while the effect plays (PF_TYPE_X)').replace('m_flRadiusScale', '').replace('PF_TYPE_X', '')).not.toMatch(/[A-Za-z]/);
    const light = showPartNote("A light on nearby surfaces. It takes the effect's colors. Its brightness stays as it is: this kind of light cannot be changed yet.");
    expect(light).toBe('照亮附近表面的光源。它采用特效的颜色。其亮度保持不变：这类光源暂时无法更改。');
    expect(showPartNote("Its light takes the effect's colors. Its brightness stays as it is: this light has no brightness value in its file.")).not.toMatch(/[A-Za-z]/);
    expect(showPartNote('1 of its 2 lights stays as it is: this light has no brightness value in its file')).not.toMatch(/[A-Za-z]/);
    expect(showPartNote("3 of its 4 lights stay as they are: this kind of light cannot be changed yet; the game sets this light's brightness while it plays")).not.toMatch(/[A-Za-z]/);
    for (const text of EFFECT_TEXTS.pick) expect(showPickText(text)).not.toMatch(/[A-Za-z]/);
    for (const text of EFFECT_TEXTS.player.filter((p) => !p.includes('{'))) expect(showPlayerText(text)).not.toMatch(/[A-Za-z]/);
    const model = showPlayerText('Parts of this effect are placed on a character model (models/heroes/sample/sample.vmdl), and the preview has no model to place them on.');
    expect(model.replace('models/heroes/sample/sample.vmdl', '')).not.toMatch(/[A-Za-z]/);
    await setLanguage('en');
    expect(showPartNote('1 of its 2 lights stays as it is: this light has no brightness value in its file')).toBe('1 of its 2 lights stays as it is: this light has no brightness value in its file');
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
