import { act } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

// The game's own search words (pinyin, nicknames) find a hero or an item in the interface
// language; one function decides whether a hero matches a query. The words here are made up.
const api = vi.hoisted(() => ({ gameNames: vi.fn() }));
vi.mock('../api', () => ({ api }));
import { MIRROR_KEY, setLanguage } from './index';
import { currentGameNames, forgetGameNames, heroMatches, itemSearchWords, loadGameNames, type GameNames } from './gameNames';

const NAMES: GameNames = {
  language: 'zh-CN',
  heroes: { 'Sample Hero': '样本英雄' },
  items: { upgrade_sample_clip: '样本弹匣' },
  hero_search: { 'Sample Hero': '样本英雄 yangben Xiaoyang 小样', 'Other Hero': 'Other Hero qita' },
  item_search: { upgrade_sample_clip: '样本弹匣 yangben YB' },
  missing: [],
};

beforeEach(async () => {
  vi.clearAllMocks();
  api.gameNames.mockResolvedValue(structuredClone(NAMES));
  await act(() => setLanguage('zh-CN'));
  await act(() => loadGameNames('zh-CN'));
});
afterEach(async () => {
  forgetGameNames();
  await act(() => setLanguage('en'));
  localStorage.removeItem(MIRROR_KEY);
});

describe('The game’s search words', () => {
  it('a hero matches by its English name, its shown name or its search words, case and outer spaces ignored', () => {
    for (const query of ['', '  ', 'sample', 'SAMPLE HERO', '样本英雄', 'yangben', 'xiaoyang', ' 小样 ']) expect(heroMatches('Sample Hero', query), query).toBe(true);
    for (const query of ['qita', 'zzz', '弹匣']) expect(heroMatches('Sample Hero', query), query).toBe(false);
    // Search words without a shown name still count; a hero without either matches its English only.
    expect(heroMatches('Other Hero', 'qita')).toBe(true);
    expect(heroMatches('Third Hero', 'third')).toBe(true);
    expect(heroMatches('Third Hero', 'yangben')).toBe(false);
  });

  it('an item’s search words are looked up by its token, case ignored; none gives an empty text', () => {
    expect(itemSearchWords('upgrade_sample_clip')).toBe('样本弹匣 yangben YB');
    expect(itemSearchWords('Upgrade_Sample_Clip')).toBe('样本弹匣 yangben YB');
    expect(itemSearchWords('upgrade_other')).toBe('');
    expect(itemSearchWords(null)).toBe('');
  });

  it('in English, or with an answer that has no search words, only the names count', async () => {
    await act(() => setLanguage('en'));
    expect(heroMatches('Sample Hero', 'yangben')).toBe(false);
    expect(heroMatches('Sample Hero', 'sample')).toBe(true);
    expect(itemSearchWords('upgrade_sample_clip')).toBe('');
    await act(() => setLanguage('zh-CN'));
    api.gameNames.mockResolvedValue({ language: 'zh-CN', heroes: { 'Sample Hero': '样本英雄' }, items: {}, missing: [] });
    await act(() => loadGameNames('zh-CN'));
    expect(currentGameNames().hero_search).toEqual({});
    expect(currentGameNames().item_search).toEqual({});
    expect(heroMatches('Sample Hero', 'yangben')).toBe(false);
    expect(heroMatches('Sample Hero', '样本')).toBe(true);
  });
});
