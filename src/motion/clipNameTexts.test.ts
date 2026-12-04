import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { MENU_CLIP_TEXT, shownClipName } from './clipNameTexts';

afterEach(() => setLanguage('en'));

describe('Menu screen clip names', () => {
  it('the start still matches the English the Rust code writes (in lower case there)', () => {
    expect(missingInRust([MENU_CLIP_TEXT.toLowerCase()], ['src-tauri/crates/deadlock-components/src/clip_names.rs'])).toEqual([]);
  });
  it('shows a menu clip in Chinese, an unknown menu word and other clips as they come', async () => {
    await setLanguage('zh-CN');
    expect(shownClipName('Menu screen: hero select')).toBe('菜单界面：英雄选择');
    expect(shownClipName('Menu screen: dance')).toBe('菜单界面：dance');
    expect(shownClipName('Run forward')).toBe('Run forward');
    await setLanguage('en');
    expect(shownClipName('Menu screen: hero select')).toBe('Menu screen: hero select');
  });
});
