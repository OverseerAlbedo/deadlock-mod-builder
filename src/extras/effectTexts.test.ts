import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { EFFECT_TEXTS, showEffectGroup, showStripRole } from './effectTexts';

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
