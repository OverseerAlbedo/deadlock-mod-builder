import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { KEYS_DIFFERENT, KEYS_DISABLED, KEYS_NO_DEFINITIONS, KEYS_NOT_LOADED, KEYS_NOT_THREE, TEXT_MISSING } from '../extras/heroTags';
import type { Project } from '../models';
import { HERO_REASONS, showHeroReason } from './heroReasons';
import { TagColors, forgetHeroColorStates } from './TagColors';

const native = vi.hoisted(() => ({ heroColorsState: vi.fn() }));
vi.mock('../api', async (original) => ({ ...(await original<typeof import('../api')>()), api: native }));

afterEach(async () => { cleanup(); forgetHeroColorStates(); await act(() => setLanguage('en')); });

const COLORS_UNKNOWN = "The colors of this project's hero cannot be set: no enabled hero of the installed game loads its model, or the game's hero definitions could not be read.";

describe('why a hero’s tags, colors or name area cannot be set', () => {
  it('are the sentences Rust writes, and the page’s own constants are among them', () => {
    expect(missingInRust(HERO_REASONS, ['src-tauri/crates/deadlock-components/src/hero_tags.rs', 'src-tauri/crates/deadlock-components/src/unread.rs'])).toEqual([]);
    for (const reason of [KEYS_NO_DEFINITIONS, KEYS_NOT_LOADED, KEYS_DISABLED, KEYS_NOT_THREE, KEYS_DIFFERENT, TEXT_MISSING, COLORS_UNKNOWN]) {
      expect(HERO_REASONS).toContain(reason);
    }
  });

  it('read in Chinese in the Chinese interface, and stay as they came in English or when unknown', async () => {
    expect(showHeroReason(KEYS_NOT_LOADED)).toBe(KEYS_NOT_LOADED);
    await act(() => setLanguage('zh-CN'));
    for (const reason of HERO_REASONS) expect(showHeroReason(reason)).not.toBe(reason);
    expect(showHeroReason(KEYS_NOT_LOADED)).toBe('已安装的游戏中没有英雄使用此项目的英雄模型，因此无法得知它的标签。');
    expect(showHeroReason('Something else.')).toBe('Something else.');
  });

  it('the colors card shows the reason in Chinese', async () => {
    await act(() => setLanguage('zh-CN'));
    native.heroColorsState.mockResolvedValue({ open: true, classes: [], game: {}, reason: COLORS_UNKNOWN });
    const project = { id: 'p1', name: 'Mine', original_model: 'models/heroes/sample/sample.vmdl', customization: { enabled: true } } as unknown as Project;
    render(<TagColors project={project} update={vi.fn()} disabled={false}/>);
    expect(await screen.findByText('无法设置此项目英雄的颜色：已安装的游戏中没有启用的英雄使用它的模型，或无法读取游戏的英雄定义。')).toBeInTheDocument();
  });
});
