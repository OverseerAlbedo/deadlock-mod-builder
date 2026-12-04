import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import type { CatalogEntry } from '../components/AssetCatalog';
import { PICTURE_TEXTS } from './pictureTexts';
import { assetItems, assetLabel, searchText, shownAssetLabel, shownPlace } from './models';

const RUST = ['src-tauri/crates/deadlock-components/src/icon_catalog.rs', 'src-tauri/crates/deadlock-components/src/icons.rs'];

const picture = (label: string, place: string): CatalogEntry => ({
  path: 'panorama/images/heroes/sample_card_psd.vtex_c', target: 'panorama/images/heroes/sample_card_psd.vtex_c',
  label, supported: true, width: 128, height: 128, picture: { group: 'hero', order: 3, place },
});

afterEach(() => setLanguage('en'));

describe('Extras → Icons: the names and places Rust writes', () => {
  it('every template still matches the English the Rust code writes', () => {
    expect(missingInRust(PICTURE_TEXTS, RUST)).toEqual([]);
  });

  it('shows the names and places in Chinese, the hash or folder after a name kept', async () => {
    await setLanguage('zh-CN');
    expect(shownAssetLabel(picture('Small portrait', 'The small picture of the hero in menus and lists'))).toBe('小头像');
    expect(shownAssetLabel(picture('Small portrait (f08fb1f3)', ''))).toBe('小头像（f08fb1f3）');
    expect(shownAssetLabel(picture('Hero card, injured', ''))).not.toMatch(/[A-Za-z]/);
    expect(shownPlace(picture('Minimap icon', 'The hero\'s mark on the minimap'))).toBe('英雄在小地图上的标记');
    expect(shownPlace(picture('x', 'Ability 3 in the ability bar'))).toBe('技能栏中的技能 3');
  });

  it('keeps a name made from a file name, and the saved label, as they are', async () => {
    await setLanguage('zh-CN');
    const fromFile: CatalogEntry = { path: 'panorama/images/minimap_icon.vtex_c', target: 'panorama/images/minimap_icon.vtex_c', label: 'Minimap icon', supported: true };
    expect(shownAssetLabel(fromFile)).toBe('Minimap icon');
    const entry = picture('Small portrait', 'The small picture of the hero in menus and lists');
    shownAssetLabel(entry);
    expect(entry.label).toBe('Small portrait');
    expect(assetLabel(entry)).toBe('Small portrait');
  });

  it('is found by its name in either language', async () => {
    await setLanguage('zh-CN');
    const [item] = assetItems([picture('Small portrait', 'The small picture of the hero in menus and lists')], []);
    expect(searchText(item)).toContain('小头像');
    expect(searchText(item)).toContain('small portrait');
    expect(searchText(item)).toContain('菜单');
  });

  it('shows English as it came', async () => {
    await setLanguage('en');
    expect(shownAssetLabel(picture('Small portrait (f08fb1f3)', ''))).toBe('Small portrait (f08fb1f3)');
    expect(shownPlace(picture('x', 'Ability 3 in the ability bar'))).toBe('Ability 3 in the ability bar');
  });
});
