import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { getLanguage, setLanguage } from '../i18n';
import { shownWrite, showTagsDoubt, TAG_PARTS, WHOLE_LINES } from './writeLines';

// The lines are made here from the format strings in the back end's own sources, so words changed there fail here.
/** A Rust source without its tests. */
const rust = (path: string) => readFileSync(resolve(process.cwd(), 'src-tauri', path), 'utf8').split(/^#\[cfg\(test\)\]/m)[0];
const COMPONENTS = 'crates/deadlock-components/src/';
const ITEMS = rust('src/items_file.rs'), MAPS = rust('src/map_textures_file.rs'), TAGS = rust('src/shared_tags.rs');
const PACKAGE = rust('crates/deadlock-pipeline/src/shared_package.rs'), PICTURES = rust(COMPONENTS + 'map_pictures.rs');
const NAMES = rust(COMPONENTS + 'item_names.rs'), HERO_TAGS = rust(COMPONENTS + 'hero_tags.rs');
const constant = (source: string, name: string) => {
  const found = new RegExp(`const ${name}: &str = "([^"\\\\]+)";`).exec(source);
  expect(found, name).not.toBeNull();
  return found![1];
};
/** The line of `format`, which must stand in `source`, with `values` in its holes in their order. */
const made = (source: string, format: string, ...values: (string | number)[]) => {
  expect(source.replace(/format!\(\s+/g, 'format!(')).toContain(`format!("${format}"`);
  const holes = format.match(/\{\w*\}/g) ?? [];
  expect(holes).toHaveLength(values.length);
  let next = 0;
  return format.replace(/\{\w*\}/g, () => String(values[next++]));
};
const plural = (count: number, word: string) => count === 1 ? word : `${word}s`;
const items = (pictures: number, names: number) => made(ITEMS, "Items: the app's items file {} now holds {pictures} item {} and {renamed} item {} of {projects}.", 'pak99_dir.vpk', pictures, plural(pictures, 'picture'), names, plural(names, 'name'), 'First, Second');
const maps = (pictures: number, sheets: number) => made(MAPS, "Map textures: the app's map textures file {} now holds {} on {} of {projects}.", 'pak98_dir.vpk', `${pictures} ${plural(pictures, 'map picture')}`, `${sheets} ${plural(sheets, 'sheet')}`, 'First');
const tags = (parts: string) => made(PACKAGE, "Hero tags: the app's shared package {} now holds the {} of the installed mods.", 'pak02_dir.vpk', parts);

beforeEach(() => setLanguage('zh-CN'));
afterEach(() => setLanguage('en'));

describe('What a write of the app’s own files answers, in Chinese', () => {
  it('says what the items file holds, for one and for more', () => {
    expect(ITEMS).toContain('plural(pictures, "picture"), plural(renamed, "name")');
    for (const [pictures, names] of [[1, 1], [1, 0], [2, 1], [3, 2]])
      expect(shownWrite(items(pictures, names))).toBe(`物品：本应用的物品文件 pak99_dir.vpk 现在包含 First, Second 的 ${pictures} 张物品图片和 ${names} 个物品名称。`);
  });

  it('says what the map textures file holds, for one and for more', () => {
    expect(MAPS).toMatch(/plural\(pictures, "map picture", "map pictures"\),\s*plural\(state\.sheets\.len\(\), "sheet", "sheets"\)/);
    for (const [pictures, sheets] of [[1, 1], [1, 2], [2, 1], [3, 2]])
      expect(shownWrite(maps(pictures, sheets))).toBe(`地图纹理：本应用的地图纹理文件 pak98_dir.vpk 现在包含 First 的 ${pictures} 张地图图片，分布在 ${sheets} 张图集上。`);
  });

  it('says what the hero tags file holds, for every mix of its parts', () => {
    const code = PACKAGE.slice(PACKAGE.indexOf('let mut parts = vec![];'), PACKAGE.indexOf('&w.repairs,', PACKAGE.indexOf('let mut parts = vec![];')));
    // The seven mixes, joined as the back end joins them.
    const words = [...code.matchAll(/"([a-z ]+)"/g)].map(found => found[1]);
    expect(words).toEqual(['tag words', 'the tag and icon colors', 'tag and icon colors', 'name area', 'the name area', 'tag words']);
    expect(code).toContain('format!("{} and {}", parts[0], parts[1])');
    expect(code).toContain('format!("{}, {} and {}", parts[0], parts[1], parts[2])');
    const mixes = [words[0], words[2], words[3], `${words[0]} and ${words[1]}`, `${words[0]} and ${words[4]}`, `${words[2]} and ${words[4]}`, `${words[0]}, ${words[1]} and ${words[4]}`];
    expect([...TAG_PARTS]).toEqual(mixes);
    const shown = mixes.map(parts => shownWrite(tags(parts)));
    expect(shown[0]).toBe('英雄标签：本应用的英雄标签文件 pak02_dir.vpk 现在包含已安装模组的标签文字。');
    expect(shown[6]).toBe('英雄标签：本应用的英雄标签文件 pak02_dir.vpk 现在包含已安装模组的标签文字、标签与图标颜色以及名称区域。');
    for (const line of shown) expect(line.replace('pak02_dir.vpk', '')).not.toMatch(/[A-Za-z]/);
  });

  it('shows every sentence that can follow, each by itself and all in one line', () => {
    expect(ITEMS).toContain('format!("{} {}.", HOLDERS, w.holders.join(", "))');
    expect(MAPS).toContain('format!("{HOLDERS} {}.", w.holders.join(", "))');
    const holders = (source: string) => `${constant(source, 'HOLDERS')} pak07_dir.vpk.`;
    expect(PACKAGE).toContain('format!("{} {}.", HIDDEN, done.hidden.join(", "))');
    const changed = (name: string) => made(ITEMS, `{${name}}: {} ({}). Apply that project's item changes again.`, constant(ITEMS, name), 'panorama/a.vtex_c', 'First');
    const kept = (source: string) => made(source, '{STATE_NOT_KEPT} ({}): {error}.', constant(source, 'STATE_NOT_KEPT'), 'C:/a/b.json', 'os error 5');
    const left = (source: string, name: string) => `Left out: ${constant(source, name)}: token.`;
    const leftPicture = (source: string, name: string) => `${made(MAPS, 'Left out: {picture}: {reason}', 'poster', constant(source, name)).replace(/\.+$/, '')}.`;
    expect(ITEMS).toMatch(/format!\("Left out: \{\}: \{item\}\."/);
    expect(PACKAGE).toContain('format!("Left out: {}", d.reason)');
    expect(PACKAGE).toContain('format!("{}: {key}.", hero_tags::TAG_MISSING)');
    expect(PICTURES).toContain('format!("{STORED_UNCOMPRESSED}: {cause}.")');
    const more: [string, string][] = [
      [made(ITEMS, 'An older copy of the items file could not be removed because the game holds it ({}): close the game and apply the item changes again.', 'C:/x.vpk'), '游戏正占用物品文件的一个旧副本，无法移除（C:/x.vpk）：请关闭游戏，然后重新应用物品更改。'],
      [made(MAPS, 'An older copy of the map textures file could not be removed because the game holds it ({}): close the game and apply the map texture changes again.', 'C:/x.vpk'), '游戏正占用地图纹理文件的一个旧副本，无法移除（C:/x.vpk）：请关闭游戏，然后重新应用地图纹理更改。'],
      [made(PACKAGE, 'An older copy could not be removed because the game holds it ({}): close the game and install again.', 'C:/x.vpk'), '游戏正占用一个旧副本，无法移除（C:/x.vpk）：请关闭游戏，然后重新安装。'],
      [made(ITEMS, 'Items: a file could not go back to its name and stays at {} (its name: {}).', 'C:/p', 'C:/o'), '物品：有一个文件无法恢复原名，仍位于 C:/p（原名：C:/o）。'],
      [made(MAPS, 'Map textures: a file could not go back to its name and stays at {} (its name: {}).', 'C:/p', 'C:/o'), '地图纹理：有一个文件无法恢复原名，仍位于 C:/p（原名：C:/o）。'],
      [made(PACKAGE, 'A file could not go back to its name and stays at {} (its name: {}).', 'C:/p', 'C:/o'), '有一个文件无法恢复原名，仍位于 C:/p（原名：C:/o）。'],
      [holders(ITEMS), '以下已加载的文件与本应用的物品文件含有相同的物品文件：pak07_dir.vpk。'],
      [holders(MAPS), '以下已加载的文件与本应用的地图纹理文件含有相同的地图图片：pak07_dir.vpk。'],
      [`${constant(PACKAGE, 'HIDDEN')} pak07_dir.vpk.`, '游戏只显示一个文件中的英雄文字，现在本应用的文件排在以下文件的英雄文字之前：pak07_dir.vpk。'],
      [made(PACKAGE, 'Tag words read back from mods built by an older version of the app: {}. Build them again to keep them as they are.', 'First'), '已从旧版本应用构建的模组中读回标签文字：First。请重新构建它们，以保持其现状。'],
      [changed('PICTURE_CHANGED'), '应用更改后，游戏更改了此物品的图片，因此已将其略过：panorama/a.vtex_c（First）。请重新应用该项目的物品更改。'],
      [changed('PICTURE_NOT_KEPT'), '本应用的状态文件夹中缺少一张已存储的物品图片，因此已将其略过：panorama/a.vtex_c（First）。请重新应用该项目的物品更改。'],
      [made(ITEMS, 'Item names: {} was not written ({}).', 'names.txt', 'os error 5'), '物品名称：未写入 names.txt（os error 5）。'],
      [kept(ITEMS), '本应用无法保存它写入物品文件的内容的记录（C:/a/b.json）：os error 5。'],
      [kept(MAPS), '本应用无法保存它写入地图纹理文件的内容的记录（C:/a/b.json）：os error 5。'],
      [kept(TAGS), '本应用无法保存它写入的内容的记录（C:/a/b.json）：os error 5。'],
      [left(NAMES, 'UNKNOWN_ITEM'), '已略过：有一个已重命名的物品现在不在游戏的物品列表中：token。'],
      [left(HERO_TAGS, 'TAG_MISSING'), '已略过：有一个英雄标签现在不在游戏的英文英雄文字中：token。'],
      [leftPicture(PICTURES, 'UNKNOWN_PICTURE'), '已略过：poster：此地图图片不在此版本的地图图片列表中。'],
      [leftPicture(PICTURES, 'NOT_IN_THIS_VERSION'), '已略过：poster：此版本的应用中没有此地图图片，因此已将其略过。'],
      [leftPicture(PICTURES, 'SHEET_CHANGED'), '已略过：poster：游戏更改了此图集。此版本的应用不知道其中的图片现在位于何处。'],
      [leftPicture(MAPS, 'PICTURE_NOT_KEPT'), '已略过：poster：本应用的状态文件夹中缺少一张已存储的地图图片，因此已将其略过。'],
      [`${made(MAPS, '{}: {note}', 'materials/a_color.vtex_c', `${constant(PICTURES, 'STORED_UNCOMPRESSED')}: os error 5`)}.`, 'materials/a_color.vtex_c：以未压缩方式存储，大小约为游戏原文件的四倍：os error 5。'],
    ];
    // A later version of the back end may tell seasonal items apart; its words are known then.
    if (NAMES.includes('const SEASONAL_ITEM')) more.push([left(NAMES, 'SEASONAL_ITEM'), '已略过：本应用还不能重命名季节性物品，只能替换它们的图片：token。']);
    for (const [line, chinese] of more) {
      expect(shownWrite(line)).toBe(chinese);
      // After the head alone, when the file itself did not change.
      expect(shownWrite(`Hero tags: ${line}`)).toBe(`英雄标签：${chinese}`);
    }
    expect(shownWrite([items(1, 1), ...more.map(([line]) => line)].join(' ')))
      .toBe(['物品：本应用的物品文件 pak99_dir.vpk 现在包含 First, Second 的 1 张物品图片和 1 个物品名称。', ...more.map(([, chinese]) => chinese)].join(''));
    expect(shownWrite(`${WHOLE_LINES[0]} ${more[0][0]}`)).toBe(`物品：现在没有应用任何物品更改，因此应用的物品文件已移除。${more[0][1]}`);
  });

  it('names the game file the hero tags needed', () => {
    const left = constant(PACKAGE, 'LEFT_AS_IS');
    for (const [what, chinese] of [["The game's hero definitions", '无法读取游戏的英雄定义，因此本应用的英雄标签文件保持原样。'], ["The game's English hero text", '无法读取游戏的英文英雄文字，因此本应用的英雄标签文件保持原样。']]) {
      expect(PACKAGE).toContain(`doubt("${what}")`);
      expect(showTagsDoubt(`${what} ${left}.`)).toBe(chinese);
      expect(shownWrite(`${constant(TAGS, 'NOT_APPLIED')}: ${what} ${left}.`)).toBe(`英雄标签未应用：${chinese}`);
    }
  });

  it('leaves a sentence it does not know as it came, and in English every line', async () => {
    expect(shownWrite('Another sentence.')).toBe('Another sentence.');
    expect(shownWrite(`${items(1, 1)} Another sentence.`)).toBe(`${items(1, 1)} Another sentence.`);
    await setLanguage('en');
    expect(getLanguage()).toBe('en');
    for (const line of [items(2, 1), maps(1, 2), tags('tag words'), ...WHOLE_LINES]) expect(shownWrite(line)).toBe(line);
  });
});
