import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { InstalledMod, TagsCheck } from '../models';
import { firstResetQuestion, HeroTagsLine, refreshHeroTags, resetAllWhyNot, resetHeroTags } from './heroTagsCheck';
import { setResetGap } from './resetQuestions';
import { InstalledMods } from './InstalledMods';
import { MIRROR_KEY, setLanguage } from '../i18n';

// Installed mods → the app's hero tags file → Details → Reset all to default…: the two shared questions,
// the reset, and what the page says afterwards (and the one line on Select screen → Hero tags).
const api = vi.hoisted(() => ({
  scanInstalledMods: vi.fn(), updateInstalledMods: vi.fn(), setInstalledModLabel: vi.fn(), showInstalledMod: vi.fn(), showProjectFile: vi.fn(),
  checkHeroTags: vi.fn(), rebuildHeroTags: vi.fn(), resetHeroTags: vi.fn(), logResetQuestion: vi.fn(),
}));
const dialog = vi.hoisted(() => ({ ask: vi.fn() }));
vi.mock('../api', () => ({ api }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask: dialog.ask, save: vi.fn(), open: vi.fn() }));

const ADDONS = 'G:\\Deadlock\\game\\citadel\\addons\\';
const OWN: InstalledMod = { path: `${ADDONS}pak02_dir.vpk`, file: 'pak02_dir.vpk', bytes: 104857, status: 'no_hero_model', note: '', models: [], identity: 'own', own_package: true };
const MOD: InstalledMod = { path: `${ADDONS}pak30_dir.vpk`, file: 'pak30_dir.vpk', bytes: 1048576, status: 'no_hero_model', note: '', models: [], identity: 'mod' };
const check = (o: Partial<TagsCheck>): TagsCheck => ({
  state: 'in_line', reasons: [], file: 'pak02_dir.vpk', hidden: [], doubt: null, older: [], room: true, in_force: 3, taken_back: [],
  holds: [{ model: 'models/heroes_wip/sample/sample.vmdl', hero: 'Sample', source: 'First mod', words: true }], ...o,
});
const AFTER = check({ state: 'none', file: null, holds: [], in_force: 0, taken_back: [{ source: 'First mod', heroes: [], project_id: 'p1' }] });

beforeEach(() => {
  vi.clearAllMocks(); resetHeroTags(); setResetGap(0);
  api.logResetQuestion.mockResolvedValue(undefined);
  dialog.ask.mockResolvedValue(true);
  api.scanInstalledMods.mockResolvedValue([OWN, MOD]);
  api.checkHeroTags.mockResolvedValue(check({}));
});
afterEach(() => { cleanup(); setResetGap(null); });

async function details() {
  render(<InstalledMods/>);
  fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
  const list = await screen.findByRole('list', { name: 'Installed mods' });
  const row = (await within(list).findByText('The app’s hero tags file')).closest('li') as HTMLElement;
  fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
  return screen.findByRole('region', { name: 'Details of pak02_dir.vpk' });
}

describe('Reset all to default… of the hero tags file', () => {
  it('is enabled only while a loaded mod’s tags or colors are in force', async () => {
    api.checkHeroTags.mockResolvedValue(check({ in_force: 0 }));
    let region = await details();
    expect(within(region).getByRole('button', { name: 'Reset all to default…' })).toBeDisabled();
    cleanup(); resetHeroTags();
    api.checkHeroTags.mockResolvedValue(check({ in_force: 1 }));
    region = await details();
    await waitFor(() => expect(within(region).getByRole('button', { name: 'Reset all to default…' })).toBeEnabled());
  });

  it('says why it is greyed, in each greyed state', async () => {
    const NOTHING = 'No mod of this app has tag words or colors in force now, so there is nothing to reset.';
    const button = (region: HTMLElement) => within(region).getByRole('button', { name: 'Reset all to default…' });
    const greyed = async (state: Partial<TagsCheck>, why: string) => {
      cleanup(); resetHeroTags();
      api.checkHeroTags.mockResolvedValue(check(state));
      const region = await details();
      await waitFor(() => expect(button(region)).toHaveAttribute('title', why));
      expect(button(region)).toBeDisabled();
      expect(button(region)).toHaveAccessibleDescription(why);
      // The same words stand visibly under the button too.
      expect(within(region).getByText(why, { selector: '.installed-reset-why' })).toBeVisible();
    };
    await greyed({ in_force: 0 }, NOTHING);
    await greyed({ state: 'out_of_line', in_force: 0, holds: [], reasons: [{ kind: 'missing_or_changed' }] },
      `${NOTHING} The file is missing or was changed: Rebuild the tags file writes it again.`);
    await greyed({ in_force: 0, older: [{ source: 'Older mod', heroes: [], file: 'pak05_dir.vpk', shows: true }] },
      `${NOTHING} 1 mod built by an earlier version of the app keeps its tag words until it is built again or removed.`);
    // Live: no reason; busy: greyed with its reason.
    cleanup(); resetHeroTags();
    api.checkHeroTags.mockResolvedValue(check({}));
    const { rerender } = render(<InstalledMods/>);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    const row = (await within(await screen.findByRole('list', { name: 'Installed mods' })).findByText('The app’s hero tags file')).closest('li') as HTMLElement;
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    const region = await screen.findByRole('region', { name: 'Details of pak02_dir.vpk' });
    await waitFor(() => expect(button(region)).toBeEnabled());
    expect(button(region)).not.toHaveAttribute('title');
    expect(region.querySelector('.installed-reset-why')).toBeNull();
    rerender(<InstalledMods busy/>);
    expect(button(region)).toBeDisabled();
    expect(button(region)).toHaveAttribute('title', 'Another task is running: wait until it finishes.');
  });

  it('counts the mods in the first question, and says what mods of an earlier version keep', () => {
    expect(firstResetQuestion(1, 0)).toBe('The tag words and colors of 1 mod go back to the game’s on this PC. Your projects keep them; a mod’s tags and colors come back when you install it again.');
    expect(firstResetQuestion(3, 0)).toBe('The tag words and colors of 3 mods go back to the game’s on this PC. Your projects keep them; a mod’s tags and colors come back when you install it again.');
    expect(firstResetQuestion(3, 2)).toMatch(/come back when you install it again\. 2 mods built by an earlier version of the app keep their tag words until they are built again or removed\.$/);
  });

  it('a yes and a no do nothing', async () => {
    const region = await details();
    dialog.ask.mockResolvedValueOnce(true).mockResolvedValueOnce(false);
    fireEvent.click(await within(region).findByRole('button', { name: 'Reset all to default…' }));
    await waitFor(() => expect(dialog.ask).toHaveBeenCalledTimes(2));
    expect(dialog.ask.mock.calls.map(call => call[1].title)).toEqual(['Reset all to default', 'Reset all to default: are you sure?']);
    expect(dialog.ask.mock.calls[0][0]).toMatch(/^The tag words and colors of 3 mods go back/);
    expect(dialog.ask.mock.calls[1][0]).toBe('Are you sure? The tag words and colors of 3 mods go back to the game’s.');
    expect(api.logResetQuestion).toHaveBeenCalledWith('tags', 'second', 'no');
    expect(api.resetHeroTags).not.toHaveBeenCalled();
  });

  it('a yes and a yes reset once; the list follows and says which mods are taken back', async () => {
    const region = await details();
    const scans = api.scanInstalledMods.mock.calls.length;
    api.resetHeroTags.mockImplementation(async () => {
      api.scanInstalledMods.mockResolvedValue([MOD]);
      api.checkHeroTags.mockResolvedValue(AFTER);
      return { marked: 3, line: 'Hero tags: no installed mod sets tag words or colors now, so the app’s shared package was removed.' };
    });
    fireEvent.click(await within(region).findByRole('button', { name: 'Reset all to default…' }));
    await waitFor(() => expect(api.resetHeroTags).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(api.scanInstalledMods.mock.calls.length).toBe(scans + 1));
    await waitFor(() => expect(screen.queryByText('The app’s hero tags file')).toBeNull());
    expect(await screen.findByText('Taken back: the tags and colors of First mod are the game’s on this PC. Installing it again brings them back.')).toBeTruthy();
    expect(screen.getByText(/the app’s shared package was removed/)).toBeTruthy();
    // The mod is installed again (the file written again) and the list scanned again: the line is no longer true.
    api.scanInstalledMods.mockResolvedValue([OWN, MOD]);
    api.checkHeroTags.mockResolvedValue(check({}));
    await act(() => refreshHeroTags());
    await waitFor(() => expect(screen.queryByText(/the app’s shared package was removed/)).toBeNull());
  });

  it('a reset whose write stopped shows its own line beside the true reason', async () => {
    const region = await details();
    const stopped = 'Hero tags are not applied: The app’s shared package could not be replaced because the file is in use; close the game and try again.';
    api.resetHeroTags.mockImplementation(async () => {
      api.checkHeroTags.mockResolvedValue(check({ state: 'out_of_line', in_force: 0, holds: [], reasons: [{ kind: 'taken_back', mods: [{ source: 'First mod', heroes: [] }] }],
        taken_back: [{ source: 'First mod', heroes: [], project_id: 'p1' }] }));
      return { marked: 3, line: stopped };
    });
    fireEvent.click(await within(region).findByRole('button', { name: 'Reset all to default…' }));
    expect(await screen.findByText('First mod was reset to the game’s, but the reset could not finish and the file still holds its tags or colors. Rebuild takes them out.')).toBeTruthy();
    const shown = screen.getByText(stopped);
    expect(shown.className).not.toMatch(/ok-text/);
    expect(screen.queryByText(/were removed or switched off|was removed or switched off/)).toBeNull();
  });

  it('nothing left to reset when asked the second time cancels', async () => {
    const region = await details();
    api.checkHeroTags.mockResolvedValue(check({ in_force: 0 }));
    fireEvent.click(await within(region).findByRole('button', { name: 'Reset all to default…' }));
    await waitFor(() => expect(dialog.ask).toHaveBeenCalledTimes(1));
    await act(async () => { await Promise.resolve(); });
    expect(api.resetHeroTags).not.toHaveBeenCalled();
  });

  it('Details names the taken-back mods while the file stays for a mod of an earlier version', async () => {
    api.checkHeroTags.mockResolvedValue(check({ in_force: 0, taken_back: [{ source: 'First mod', heroes: [], project_id: 'p1' }, { source: 'Second mod', heroes: [], project_id: 'p2' }],
      older: [{ source: 'Older mod', heroes: [], file: 'pak05_dir.vpk', shows: true }] }));
    const region = await details();
    expect(await within(region).findByText('Taken back: the tags and colors of First mod, Second mod are the game’s on this PC. Installing one of them again brings its own back. 1 mod built by an earlier version of the app keeps its tag words until it is built again or removed.')).toBeTruthy();
    expect(within(region).getByRole('button', { name: 'Reset all to default…' })).toBeDisabled();
  });

  it('Select screen → Hero tags says it for the project whose mod is taken back', async () => {
    api.checkHeroTags.mockResolvedValue(AFTER);
    await refreshHeroTags();
    const { rerender } = render(<HeroTagsLine project="p1"/>);
    expect(screen.getByText('This mod’s tags and colors were taken back on Installed mods, so the game shows its own. Installing the mod again applies them.')).toBeTruthy();
    rerender(<HeroTagsLine project="p9"/>);
    expect(screen.queryByText(/were taken back on Installed mods/)).toBeNull();
  });

  describe('in Chinese', () => {
    beforeEach(async () => { await act(() => setLanguage('zh-CN')); });
    afterEach(async () => { cleanup(); await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); });
    it('asks and says it in Chinese', async () => {
      render(<InstalledMods/>);
      fireEvent.click(screen.getByRole('button', { name: '检查已安装的模组' }));
      const list = await screen.findByRole('list', { name: '已安装的模组' });
      const row = (await within(list).findByText('本应用的英雄标签文件')).closest('li') as HTMLElement;
      fireEvent.click(within(row).getByRole('button', { name: /详细信息|详情/ }));
      dialog.ask.mockResolvedValueOnce(false);
      fireEvent.click(await screen.findByRole('button', { name: '全部重置为默认…' }));
      await waitFor(() => expect(dialog.ask).toHaveBeenCalledTimes(1));
      expect(dialog.ask.mock.calls[0][0]).toBe('3 个模组的标签文字和颜色将在这台电脑上恢复为游戏原版。你的项目会保留它们；重新安装某个模组时，它的标签和颜色会回来。');
      expect(dialog.ask.mock.calls[0][1].title).toBe('全部重置为默认');
      cleanup(); resetHeroTags();
      api.checkHeroTags.mockResolvedValue(AFTER);
      await refreshHeroTags();
      render(<HeroTagsLine project="p1"/>);
      expect(screen.getByText('此模组的标签和颜色已在“已安装的模组”中撤回，因此游戏显示原版。重新安装此模组即可应用它们。')).toBeTruthy();
    });
    it('says why the reset is greyed in Chinese', () => {
      for (const why of [resetAllWhyNot(check({ in_force: 0, reasons: [{ kind: 'missing_or_changed' }] }), false), resetAllWhyNot(check({}), true), resetAllWhyNot(null, false)]) {
        expect(why).toMatch(/[一-鿿]/);
        expect(why).not.toMatch(/[A-Za-z]{3}/);
        // Two Chinese sentences follow each other without a space.
        expect(why).not.toMatch(/。 /);
      }
    });
  });
});

describe('Rebuild of the hero tags file', () => {
  it('reads the list again by itself: a file the rebuild removed leaves no row reading up to date', async () => {
    render(<InstalledMods/>);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    const list = await screen.findByRole('list', { name: 'Installed mods' });
    const row = (await within(list).findByText('The app’s hero tags file')).closest('li') as HTMLElement;
    const scans = api.scanInstalledMods.mock.calls.length;
    api.rebuildHeroTags.mockImplementation(async () => {
      api.scanInstalledMods.mockResolvedValue([MOD]);
      api.checkHeroTags.mockResolvedValue(check({ state: 'none', file: null, holds: [], in_force: 0 }));
      return 'Hero tags: no installed mod sets tag words or colors now, so the app’s shared package was removed.';
    });
    fireEvent.click(await within(row).findByRole('button', { name: 'Rebuild' }));
    await waitFor(() => expect(api.rebuildHeroTags).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(api.scanInstalledMods.mock.calls.length).toBe(scans + 1));
    await waitFor(() => expect(screen.queryByText('The app’s hero tags file')).toBeNull());
    expect(screen.queryByText('Up to date')).toBeNull();
  });
});
