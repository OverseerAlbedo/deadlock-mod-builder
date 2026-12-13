import { act, cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project } from '../models';
import type { CatalogEntry } from '../components/AssetCatalog';

// Ability names and the game's hero tags in the Chinese interface, from the game's hero text by
// record and by text key: Effects groups and effect names (and its search, by either name), Objects
// headings and animation lines, Icons and Select screen picture names and "Named by the definition
// of {name}", and the hero tag placeholders, spaced as the game writes them. In English, and without
// the game's text, every one of them is the English it was given.
const api = vi.hoisted(() => ({ gameNames: vi.fn(), heroTagsState: vi.fn(), heroColorsState: vi.fn(), checkHeroTags: vi.fn(), rebuildHeroTags: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api }));
import { MIRROR_KEY, setLanguage } from './index';
import { forgetGameNames, loadGameNames, shownAbility, shownHeroTag, type GameNames } from './gameNames';
import { showEffectGroup, shownTreeName } from '../extras/effectTexts';
import { matches, treeNames } from '../extras/effectEdits';
import { effectTrees } from '../extras/effectFixtures';
import { groupTitle } from '../extras/objectCatalog';
import { clipLine } from '../extras/ObjectMoving';
import { searchText, shownAssetLabel, shownPlace } from '../extras/models';
import { forgetHeroTagStates, HeroTagsEditor } from '../selectscreen/HeroTagsEditor';
import type { HeroTagsState } from '../extras/heroTags';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

// Made-up names in the shape the command answers with.
const NAMES: GameNames = {
  language: 'zh-CN', heroes: {}, items: {}, hero_search: {}, item_search: {}, missing: [],
  abilities: { bomb: '大炸弹', gun: '测试枪', ability_sleep_dagger: '沉睡匕首', ability_first: '开场招式', ability_run: '疾行' },
  hero_tags: { citadel_sample_herotag_1: '坚  固', citadel_sample_herotag_2: '快 手 快 脚' },
};
const HERO = 'models/heroes_wip/sample/sample.vmdl_c';
const TAGS: HeroTagsState = { settable: true, keys: ['Citadel_Sample_HeroTag_1', 'Citadel_Sample_HeroTag_2', 'Citadel_Sample_HeroTag_3'], tags: ['Sturdy', 'Quick Hands', 'Plain'], languages: ['english'], max_tags: 3, max_tag_chars: 24 };
const project = { ...reference.cases[1].expected, original_model: HERO, hero_name: 'Sample', customization: { enabled: true } } as unknown as Project;
const [bomb, tracer] = effectTrees.trees;
const entry = (label: string, picture: CatalogEntry['picture']): CatalogEntry => ({ path: `panorama/images/hud/${label}.vtex_c`, target: `panorama/images/hud/${label}.vtex_c`, label, supported: true, picture });
const own = entry('Opening Move', { group: 'ability', slot: 1, order: 1, place: 'Ability 1 in the ability bar', name_record: 'ability_first' });
const apart = entry('Opening Move (hud)', { group: 'ability', slot: 1, order: 1, place: 'Ability 1 in the ability bar', name_record: 'ability_first' });
const reached = entry('future extra', { group: 'other', order: 9, place: 'Named by the definition of Swift Feet', place_record: 'ability_run' });
const clip = { file: 'a.vnmclip_c', label: 'Spin', duration: 1.5, additive: false } as unknown as Parameters<typeof clipLine>[0];

/** Everything this change shows, as the page would draw it. */
const shown = () => ({
  ability: shownAbility('ability_sleep_dagger', 'Sleep Dagger'),
  tag: shownHeroTag('Citadel_Sample_HeroTag_1', 'Sturdy'),
  group: showEffectGroup({ key: 'ability:bomb', name: 'Big Bomb' }),
  weapon: showEffectGroup({ key: 'weapon:gun', name: 'Weapon · Test Gun' }),
  tree: shownTreeName(bomb),
  heading: groupTitle({ group: 101, ability: 'ability_sleep_dagger', ability_name: 'Sleep Dagger' }, 'Sample'),
  innate: groupTitle({ group: 300, ability: 'ability_run', ability_name: 'Swift Feet' }, 'Sample'),
  line: clipLine(clip, shownAbility('ability_sleep_dagger', 'Sleep Dagger')),
  label: shownAssetLabel(own),
  apart: shownAssetLabel(apart),
  place: shownPlace(reached),
});
const ENGLISH = {
  ability: 'Sleep Dagger', tag: 'Sturdy', group: 'Big Bomb', weapon: 'Weapon · Test Gun', tree: 'Big Bomb · explode',
  heading: '1 · Sleep Dagger', innate: 'Innate · Swift Feet', line: 'Spin (1.5 s): the game plays it while Sleep Dagger runs.',
  label: 'Opening Move', apart: 'Opening Move (hud)', place: 'Named by the definition of Swift Feet',
};

beforeEach(async () => {
  vi.clearAllMocks();
  api.gameNames.mockResolvedValue(NAMES);
  api.heroTagsState.mockResolvedValue(TAGS);
  api.heroColorsState.mockResolvedValue({ settable: false, reason: 'Not here.', colors: [] });
  api.checkHeroTags.mockResolvedValue(null);
});
afterEach(async () => {
  cleanup();
  forgetGameNames();
  forgetHeroTagStates();
  await act(() => setLanguage('en'));
  localStorage.removeItem(MIRROR_KEY);
});

async function chinese(names: GameNames | null = NAMES) {
  api.gameNames.mockResolvedValue(names);
  await act(() => setLanguage('zh-CN'));
  await act(() => loadGameNames('zh-CN'));
}

describe('Ability names and hero tags from the game’s hero text', () => {
  it('shows them in Chinese at every place, by record and text key', async () => {
    await chinese();
    const now = shown();
    expect(now.ability).toBe('沉睡匕首');
    expect(now.tag).toBe('坚  固');
    expect(now.group).toBe('大炸弹');
    expect(now.weapon).toBe('武器 · 测试枪');
    expect(now.tree).toBe('大炸弹 · explode');
    expect(now.heading).toBe('1 · 沉睡匕首');
    expect(now.innate).toMatch(/疾行/);
    expect(now.line).toMatch(/沉睡匕首/);
    expect(now.line).not.toMatch(/Sleep Dagger/);
    expect(now.label).toBe('开场招式');
    expect(now.apart).toMatch(/^开场招式/);
    // The spaces around the placeholder close up against a Chinese name.
    expect(now.place).toBe('由疾行的定义指定');
    // A weapon effect's name starts with its group's word as the page shows it; the part keeps its name.
    expect(shownTreeName(tracer)).toBe('武器 · tracer');
    // The effect names other effects list are the shown ones.
    expect(treeNames(effectTrees).get(bomb.target)).toBe('大炸弹 · explode');
    // Not in the game's text: the English as given.
    expect(shownAbility('ability_unknown', 'Unknown One')).toBe('Unknown One');
    expect(shownHeroTag('Citadel_Sample_HeroTag_3', 'Plain')).toBe('Plain');
    expect(shownAbility(undefined, 'No Record')).toBe('No Record');
  });

  it('finds an ability by its Chinese name and by its English name', async () => {
    await chinese();
    const filter = (query: string) => ({ query, tags: [], changedOnly: false });
    for (const query of ['大炸弹', 'big bomb', 'Explode']) expect(matches(bomb, filter(query), []), query).toBe(true);
    expect(matches(tracer, filter('大炸弹'), [])).toBe(false);
    // Icons and the Select screen search the shown and the English name and place.
    expect(searchText({ entry: own } as never)).toMatch(/开场招式/);
    expect(searchText({ entry: own } as never)).toMatch(/opening move/);
    expect(searchText({ entry: reached } as never)).toMatch(/疾行/);
    expect(searchText({ entry: reached } as never)).toMatch(/swift feet/);
  });

  it('puts the game’s Chinese tags in the empty tag fields as the game writes them; the counter counts what is typed', async () => {
    await chinese();
    render(<HeroTagsEditor project={project} update={vi.fn()} disabled={false} heroName="Sample"/>);
    await waitFor(() => expect(document.getElementById('ss-tag-1')).toHaveAttribute('placeholder', '坚  固'));
    expect(document.getElementById('ss-tag-2')).toHaveAttribute('placeholder', '快 手 快 脚');
    // A tag the game's text does not translate keeps its English.
    expect(document.getElementById('ss-tag-3')).toHaveAttribute('placeholder', 'Plain');
    fireEvent.change(document.getElementById('ss-tag-1')!, { target: { value: '坚 固' } });
    expect(document.getElementById('ss-tag-1-count')).toHaveTextContent('3 / 24');
  });

  it('names Sprint and the zipline abilities in Chinese by the app’s own words when the game’s names have none', async () => {
    expect(shownAbility('citadel_ability_sprint', 'Sprint')).toBe('Sprint');
    await chinese();
    expect(shownAbility('citadel_ability_sprint', 'Sprint')).toBe('冲刺');
    expect(shownAbility('Citadel_Ability_Zip_Line', 'Zip Line')).toBe('滑索');
    expect(showEffectGroup({ key: 'innate:citadel_ability_zipline_boost', name: 'Zipline Boost' })).toBe('滑索加速');
    // The game's own name wins where it has one.
    await chinese({ ...NAMES, abilities: { ...NAMES.abilities, citadel_ability_sprint: '游戏冲刺' } });
    expect(shownAbility('citadel_ability_sprint', 'Sprint')).toBe('游戏冲刺');
    await act(() => setLanguage('en'));
    expect(shownAbility('citadel_ability_zip_line', 'Zip Line')).toBe('Zip Line');
  });

  it('stays English in the English interface, with Chinese names held, and without the game’s text', async () => {
    expect(shown()).toEqual(ENGLISH);
    await chinese();
    // Back to English while the Chinese answer is still held.
    await act(() => setLanguage('en'));
    expect(shown()).toEqual(ENGLISH);
    render(<HeroTagsEditor project={project} update={vi.fn()} disabled={false} heroName="Sample"/>);
    await waitFor(() => expect(document.getElementById('ss-tag-1')).toHaveAttribute('placeholder', 'Sturdy'));
    expect(document.getElementById('ss-tag-2')).toHaveAttribute('placeholder', 'Quick Hands');
    cleanup();
    // Chinese without the game's hero text (an answer without the two maps, or no answer at all).
    for (const names of [{ ...NAMES, abilities: undefined, hero_tags: undefined }, null]) {
      await chinese(names);
      const now = shown();
      for (const key of ['ability', 'tag', 'group', 'tree', 'label'] as const) expect(now[key], key).toBe(ENGLISH[key]);
      expect(now.heading).toBe('1 · Sleep Dagger');
    }
  });
});
