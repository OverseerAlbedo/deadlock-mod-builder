import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { InstalledMod, ItemsCheck } from '../models';
import { resetHeroTags } from './heroTagsCheck';
import { refreshItemsFile, resetItemsFile } from './itemsFileCheck';
import { forceItemsFile } from './itemsFileSwitch';
import { MIRROR_KEY, setLanguage } from '../i18n';
import { gameFileHeld, HELD_CHINESE, HELD_DETAILS, HELD_STEPS, HELD_STEPS_CHINESE } from '../extras/gameFileHeld';
import { EFFECTS_UNREAD } from '../extras/effectTypes';
import { forgetItemsFileCatalog } from './ItemsFileRow';
import { setResetGap } from './resetQuestions';
import { InstalledMods } from './InstalledMods';
import { BeyondHero } from './BeyondHero';
import type { Project } from '../models';

const api = vi.hoisted(() => ({
  scanInstalledMods: vi.fn(), updateInstalledMods: vi.fn(), setInstalledModLabel: vi.fn(), showInstalledMod: vi.fn(), showProjectFile: vi.fn(),
  checkHeroTags: vi.fn(), rebuildHeroTags: vi.fn(), checkItemsFile: vi.fn(), rewriteItemsFile: vi.fn(), takeBackItem: vi.fn(), itemsCounts: vi.fn(),
  resetItems: vi.fn(), makeItemPack: vi.fn(), itemCatalog: vi.fn(), logResetQuestion: vi.fn(),
}));
/** How many reset questions were answered (each answer is logged, after the question). */
const answered = () => api.logResetQuestion.mock.calls.filter(call => call[2] !== 'asked').length;
const dialog = vi.hoisted(() => ({ ask: vi.fn(), save: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask: dialog.ask, save: dialog.save, open: vi.fn() }));

const ADDONS = 'G:\\Deadlock\\game\\citadel\\addons\\';
const PICTURE = 'panorama/images/items/weapon/sample_rounds_psd.vtex_c';
const ITEMS: InstalledMod = { path: `${ADDONS}pak99_dir.vpk`, file: 'pak99_dir.vpk', bytes: 3040870, status: 'no_hero_model', note: '', models: [], identity: 'x', items_file: true };
const HERO: InstalledMod = { path: `${ADDONS}pak30_dir.vpk`, file: 'pak30_dir.vpk', bytes: 1048576, status: 'no_hero_model', note: '', models: [], identity: 'y' };
const project = (id: string, name: string, found = true) => ({ project: id, name, found });
const CHECK: ItemsCheck = {
  state: 'in_line', reasons: [], file: 'pak99_dir.vpk', holders: [{ file: 'pak50_dir.vpk', older: null, pictures: true, names: false }], doubt: null, room: true,
  counts: { pictures: 1, names: 2, projects: 3 },
  rows: [
    { kind: 'picture', key: PICTURE, value: 'a'.repeat(64), projects: [project('p1', 'Copied sample'), project('p2', 'First sample')], shows: true },
    { kind: 'name', key: 'upgrade_sample', value: 'Long Breath', projects: [project('p3', 'Second sample')], shows: true },
    { kind: 'name', key: 'upgrade_sample', value: 'Deep Lungs', projects: [project('p4', 'Gone sample', false)], shows: false, shown_by: 'Second sample' },
  ],
};
const CATALOG = { items: [{ target: PICTURE, label: 'Sample Rounds', items: ['upgrade_sample'], names: ['Sample Rounds'] }], prices: [], names_found: true, warnings: [] };

beforeEach(() => {
  vi.clearAllMocks(); resetHeroTags(); resetItemsFile(); forgetItemsFileCatalog(); forceItemsFile(true); setResetGap(0);
  api.logResetQuestion.mockResolvedValue(undefined);
  dialog.ask.mockResolvedValue(true);
  api.scanInstalledMods.mockResolvedValue([ITEMS, HERO]);
  api.checkHeroTags.mockResolvedValue({ state: 'none', reasons: [], file: null, holds: [], hidden: [], doubt: null });
  api.checkItemsFile.mockResolvedValue(CHECK);
  api.itemCatalog.mockResolvedValue(CATALOG);
});
afterEach(() => { forceItemsFile(null); setResetGap(null); });

async function opened() {
  render(<InstalledMods/>);
  fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
  const list = await screen.findByRole('list', { name: 'Installed mods' });
  const row = await within(list).findByText('The app’s items file');
  return row.closest('li') as HTMLElement;
}

describe('Installed mods: the app’s items file', () => {
  it('is its own row, never an ordinary mod, and says what it holds', async () => {
    const row = await opened();
    expect(within(row).getByText('pak99_dir.vpk')).toBeVisible();
    expect(within(row).getByText('1 item picture and 2 item names from 3 projects')).toBeVisible();
    expect(within(row).getByText('Up to date')).toBeVisible();
    expect(screen.getAllByText('pak99_dir.vpk')).toHaveLength(1);
    // Up to date: nothing to apply, so its Apply is not the emphasised button.
    expect(within(row).getByRole('button', { name: 'Apply item changes' })).not.toHaveClass('primary');
  });

  it('says why it could not be checked while game files cannot be read, in both languages', async () => {
    api.checkItemsFile.mockResolvedValue({ ...CHECK, state: 'unknown', reasons: [], doubt: `${EFFECTS_UNREAD}. The app's items file was left as it is.` });
    const row = await opened();
    expect(within(row).getByText('Not checked')).toBeVisible();
    const page = document.body;
    expect(page).toHaveTextContent('The items file could not be checked: Some of the game’s files could not be read, for example because the game is being updated. The app’s items file was left as it is.');
    expect(page).not.toHaveTextContent(/Deadlock was updated after|Up to date/);
    await act(async () => { await setLanguage('zh-CN'); });
    try { expect(page).toHaveTextContent(HELD_CHINESE); expect(page).not.toHaveTextContent(/could not be read|left as it is/); }
    finally { await act(async () => { await setLanguage('en'); }); localStorage.removeItem(MIRROR_KEY); }
  });

  it('a refused Apply is a failure with what to do, also while the file is out of date', async () => {
    api.checkItemsFile.mockResolvedValue({ ...CHECK, state: 'out_of_line', reasons: [{ kind: 'missing_or_changed' }] });
    api.rewriteItemsFile.mockResolvedValue(`Item changes are not applied: ${EFFECTS_UNREAD}. The app's items file was left as it is.`);
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: 'Apply item changes' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('The item changes are not applied yet. Some of the game’s files could not be read');
    expect(screen.getByText(HELD_STEPS[0])).toBeVisible();
    expect(document.querySelector('.ok-text')).toBeNull();
    // Another reason stands as the backend gives it, after the same first sentence, without these steps.
    api.rewriteItemsFile.mockResolvedValue('Item changes are not applied: The disk is full.');
    await waitFor(() => expect(within(row).getByRole('button', { name: 'Apply item changes' })).toBeEnabled());
    fireEvent.click(within(row).getByRole('button', { name: 'Apply item changes' }));
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('The item changes are not applied yet. The disk is full.'));
    expect(screen.queryByText(HELD_STEPS[0])).toBeNull();
  });

  it('an item pack that could not be made says why and what to do, in both languages', async () => {
    api.makeItemPack.mockRejectedValue(gameFileHeld());
    dialog.save.mockResolvedValue('pak50_dir.vpk');
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: /^Make an item pack/ }));
    fireEvent.click(within(await screen.findByRole('group', { name: /^Make an item pack/ })).getAllByRole('button')[0]);
    expect(await screen.findByRole('alert')).toHaveTextContent(EFFECTS_UNREAD);
    for (const step of HELD_STEPS) expect(screen.getByText(step)).toBeVisible();
    expect(document.querySelector('.ok-text')).toBeNull();
    expect(screen.getByRole('alert').parentElement).not.toHaveTextContent(HELD_DETAILS);
    await act(async () => { await setLanguage('zh-CN'); });
    try { expect(screen.getByRole('alert')).toHaveTextContent(HELD_CHINESE); for (const step of HELD_STEPS_CHINESE) expect(screen.getByText(step)).toBeVisible(); }
    finally { await act(async () => { await setLanguage('en'); }); localStorage.removeItem(MIRROR_KEY); }
  });

  it('emphasises its Apply only while there is something to apply', async () => {
    api.checkItemsFile.mockResolvedValue({ ...CHECK, state: 'out_of_line', reasons: [{ kind: 'game_updated' }] });
    const row = await opened();
    expect(within(row).getByRole('button', { name: 'Apply item changes' })).toHaveClass('primary');
  });

  it('opens as a table: the same change from several projects is one row naming them all, and goes back for all', async () => {
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    const table = await screen.findByRole('table');
    const rows = within(table).getAllByRole('row').slice(1);
    expect(rows).toHaveLength(3);
    await waitFor(() => expect(within(rows[0]).getByText('Sample Rounds')).toBeVisible());
    expect(within(rows[0]).getByText('Copied sample, First sample')).toBeVisible();
    expect(within(rows[0]).getByText('Shows')).toBeVisible();
    expect(within(rows[1]).getByText('name “Long Breath”')).toBeVisible();
    expect(within(rows[1]).getByText('Shows now (applied later)')).toBeVisible();
    expect(within(rows[2]).getByText('Gone sample · project not found')).toBeVisible();
    expect(within(rows[2]).getByText('Not shown: Second sample’s name shows')).toBeVisible();
    expect(screen.getByText('pak50_dir.vpk (not made by this app) holds the same files as the items file: item pictures.')).toBeVisible();
    // The three answers about game updates are on the page.
    expect(screen.getByText(/an item the game adds shows the game’s own picture/)).toBeVisible();
    expect(screen.getByText(/after an update that adds or renames items it is behind/)).toBeVisible();
    expect(screen.getByText(/An item pack you gave away cannot bring itself up to date/)).toBeVisible();
    api.takeBackItem.mockResolvedValue('Items: taken back.');
    fireEvent.click(within(rows[0]).getByRole('button', { name: /Back to the game’s own/ }));
    await waitFor(() => expect(api.takeBackItem).toHaveBeenCalledWith(['p1', 'p2'], 'picture', PICTURE));
    expect(await screen.findByText('Items: taken back.')).toBeVisible();
  });

  it('names each item as the Items page does, never by its file name: asked when the row shows, a wait while it loads', async () => {
    let answer: (value: unknown) => void = () => undefined;
    api.itemCatalog.mockImplementationOnce(() => new Promise(resolve => { answer = resolve; }));
    const row = await opened();
    // Asked as soon as the row is there, before Details opens.
    expect(api.itemCatalog).toHaveBeenCalledTimes(1);
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    const table = await screen.findByRole('table');
    expect(within(table).queryByText('sample_rounds')).toBeNull();
    expect(within(table).getAllByRole('row')[1]).toHaveTextContent(/^…/);
    answer(CATALOG);
    expect(await within(within(table).getAllByRole('row')[1]).findByText('Sample Rounds')).toBeVisible();
  });

  it('asks for the game’s items again after a failed read, and only then shows the file name', async () => {
    api.itemCatalog.mockRejectedValueOnce(new Error('busy')).mockResolvedValue(CATALOG);
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    const table = await screen.findByRole('table');
    expect(await within(within(table).getAllByRole('row')[1]).findByText('Sample Rounds')).toBeVisible();
    expect(api.itemCatalog).toHaveBeenCalledTimes(2);
  });

  it('names an item that an earlier read lacked, once Details opens again', async () => {
    api.itemCatalog.mockResolvedValueOnce({ ...CATALOG, items: [] }).mockResolvedValueOnce({ ...CATALOG, items: [] }).mockResolvedValue(CATALOG);
    const row = await opened();
    const details = () => within(row).getByRole('button', { name: /Details/ });
    fireEvent.click(details());
    await waitFor(() => expect(within(screen.getByRole('table')).getAllByRole('row')[1]).toHaveTextContent('sample_rounds'));
    await waitFor(() => expect(api.itemCatalog).toHaveBeenCalledTimes(2));
    fireEvent.click(details());
    await waitFor(() => expect(screen.queryByRole('table')).toBeNull());
    fireEvent.click(details());
    await waitFor(() => expect(within(screen.getByRole('table')).getAllByRole('row')[1]).toHaveTextContent('Sample Rounds'));
  });

  it('asks the second question with the verb for one change', async () => {
    api.itemsCounts.mockResolvedValue({ pictures: 1, names: 0, projects: 1 });
    dialog.ask.mockResolvedValueOnce(true).mockResolvedValueOnce(false);
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    fireEvent.click(await screen.findByRole('button', { name: 'Reset all to default…' }));
    await waitFor(() => expect(dialog.ask).toHaveBeenCalledTimes(2));
    expect(dialog.ask.mock.calls[1][0]).toBe('Are you sure? 1 item picture from 1 project goes back to the game’s own.');
  });

  it('resets all to default only after two warnings, the second counted just now', async () => {
    api.itemsCounts.mockResolvedValue({ pictures: 1, names: 2, projects: 3 });
    api.resetItems.mockResolvedValue([{ pictures: 1, names: 2, projects: 3 }, 'Items: the file was removed.']);
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    fireEvent.click(await screen.findByRole('button', { name: 'Reset all to default…' }));
    await waitFor(() => expect(api.resetItems).toHaveBeenCalledTimes(1));
    expect(dialog.ask).toHaveBeenCalledTimes(2);
    expect(dialog.ask.mock.calls[0][0]).toMatch(/Your projects keep their item changes, marked as taken back/);
    expect(dialog.ask.mock.calls[1][0]).toBe('Are you sure? 1 item picture and 2 item names from 3 projects go back to the game’s own.');
    expect(dialog.ask.mock.calls.map(call => call[1].title)).toEqual(['Reset all to default', 'Reset all to default: are you sure?']);
    expect(api.logResetQuestion.mock.calls.map(call => call.join(' '))).toEqual(['items first asked', 'items first yes', 'items second asked', 'items second yes']);
  });

  it('stops at either warning, and when a warning cannot be shown', async () => {
    api.itemsCounts.mockResolvedValue({ pictures: 1, names: 2, projects: 3 });
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    const reset = await screen.findByRole('button', { name: 'Reset all to default…' });
    dialog.ask.mockResolvedValueOnce(true).mockResolvedValueOnce(false);
    fireEvent.click(reset);
    await waitFor(() => expect(answered()).toBe(2));
    expect(dialog.ask).toHaveBeenCalledTimes(2);
    dialog.ask.mockRejectedValueOnce(new Error('no dialog'));
    fireEvent.click(reset);
    await waitFor(() => expect(answered()).toBe(3));
    expect(dialog.ask).toHaveBeenCalledTimes(3);
    expect(api.logResetQuestion).toHaveBeenLastCalledWith('items', 'first', 'not_shown');
    expect(api.resetItems).not.toHaveBeenCalled();
  });

  it('never resets on one yes: a closed or missing second question cancels too', async () => {
    api.itemsCounts.mockResolvedValue({ pictures: 1, names: 2, projects: 3 });
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    const reset = await screen.findByRole('button', { name: 'Reset all to default…' });
    for (const second of [null, undefined, 'yes']) {
      dialog.ask.mockResolvedValueOnce(true).mockResolvedValueOnce(second);
      const before = dialog.ask.mock.calls.length;
      const done = answered();
      fireEvent.click(reset);
      await waitFor(() => expect(answered()).toBe(done + 2));
      expect(dialog.ask.mock.calls.length).toBe(before + 2);
    }
    dialog.ask.mockResolvedValueOnce(true).mockRejectedValueOnce(new Error('no dialog'));
    const done = answered();
    fireEvent.click(reset);
    await waitFor(() => expect(answered()).toBe(done + 2));
    expect(api.logResetQuestion).toHaveBeenLastCalledWith('items', 'second', 'not_shown');
    expect(api.resetItems).not.toHaveBeenCalled();
  });

  it('reads the list again by itself after its own writes: Reset, the fix and a take back', async () => {
    api.itemsCounts.mockResolvedValue({ pictures: 1, names: 2, projects: 3 });
    api.resetItems.mockResolvedValue([{ pictures: 1, names: 2, projects: 3 }, 'Items: the file was removed.']);
    const row = await opened();
    expect(api.scanInstalledMods).toHaveBeenCalledTimes(1);
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    api.takeBackItem.mockResolvedValue('Items: taken back.');
    const table = await screen.findByRole('table');
    fireEvent.click(within(within(table).getAllByRole('row')[1]).getByRole('button', { name: /Back to the game’s own/ }));
    await waitFor(() => expect(api.scanInstalledMods).toHaveBeenCalledTimes(2));
    // Reset removes the file: the scan no longer lists it, and neither does the page.
    api.scanInstalledMods.mockResolvedValue([HERO]);
    api.checkItemsFile.mockResolvedValue({ ...CHECK, state: 'none', file: null, rows: [], counts: { pictures: 0, names: 0, projects: 0 } });
    fireEvent.click(screen.getByRole('button', { name: 'Reset all to default…' }));
    await waitFor(() => expect(api.scanInstalledMods).toHaveBeenCalledTimes(3));
    await waitFor(() => expect(screen.queryByText('The app’s items file')).toBeNull());
    // The fix writes it again: listed again without a new click on Scan again.
    api.rewriteItemsFile.mockResolvedValue('Items: written again.');
    api.scanInstalledMods.mockResolvedValue([ITEMS, HERO]);
    api.checkItemsFile.mockResolvedValue({ ...CHECK, state: 'out_of_line', reasons: [{ kind: 'missing_or_changed' }] });
    await act(async () => { await refreshItemsFile(); });
    const notice = (await screen.findByText('The items file is missing or was changed')).closest('.tags-notice') as HTMLElement;
    api.checkItemsFile.mockResolvedValue(CHECK);
    fireEvent.click(within(notice).getByRole('button', { name: 'Apply item changes' }));
    await waitFor(() => expect(api.scanInstalledMods).toHaveBeenCalledTimes(4));
    expect(await screen.findByText('The app’s items file')).toBeVisible();
  });

  it('makes an item pack of pictures only at the place chosen, with its note', async () => {
    dialog.save.mockResolvedValue('C:\\Give\\pak50_dir.vpk');
    api.makeItemPack.mockResolvedValue([{ path: 'C:\\Give\\pak50_dir.vpk', size: 10, entries: ['a', 'b'] }, []]);
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: 'Make an item pack…' }));
    const panel = await screen.findByRole('group', { name: 'Make an item pack…' });
    expect(within(panel).getByText(/Its names files hold the game’s whole item list as it is now/)).toBeVisible();
    fireEvent.click(within(panel).getByLabelText('Pictures only'));
    expect(within(panel).getByText(/without any names file, so nothing in it falls behind/)).toBeVisible();
    expect(within(panel).getByText(/the app there never changes or removes it/)).toBeVisible();
    fireEvent.click(within(panel).getByRole('button', { name: 'Save the pack…' }));
    await waitFor(() => expect(api.makeItemPack).toHaveBeenCalledWith('C:\\Give\\pak50_dir.vpk', 'pictures_only'));
    expect(dialog.save.mock.calls[0][0].defaultPath).toBe('pak50_dir.vpk');
    expect(await screen.findByText('The item pack was saved as C:\\Give\\pak50_dir.vpk (2 files).')).toBeVisible();
  });

  it('names a game update in a notice with the one click that fixes it; never rewrites by itself', async () => {
    api.checkItemsFile.mockResolvedValue({ ...CHECK, state: 'out_of_line', reasons: [{ kind: 'game_updated' }] });
    api.rewriteItemsFile.mockResolvedValue('Items: written again.');
    await opened();
    expect(screen.getByText('The items file is out of date')).toBeVisible();
    expect(screen.getByText(/items the game added or renamed show without their new names/)).toBeVisible();
    expect(api.rewriteItemsFile).not.toHaveBeenCalled();
    const notice = screen.getByText('The items file is out of date').closest('.tags-notice') as HTMLElement;
    fireEvent.click(within(notice).getByRole('button', { name: 'Apply item changes' }));
    await waitFor(() => expect(api.rewriteItemsFile).toHaveBeenCalledTimes(1));
  });
});

describe('A mod that holds only the project’s note', () => {
  it('says plainly in one line that its changes are in the app’s own files, with the hero its install record knows', async () => {
    const NOTE: InstalledMod = { ...HERO, path: `${ADDONS}pak31_dir.vpk`, file: 'pak31_dir.vpk', bytes: 512, identity: 'n',
      contents: { files: 1, kinds: { text: 1 }, heroes: [], every_hero: 0, unattributed: 1, ability_objects: [], samples: { text: ['resource/deadlock_mod_builder/0123456789abcdef.txt'] } },
      made: { project_id: 'p1', project_name: 'First sample', hero: 'Haze', source: 'install', project_file: 'C:\\Projects\\first.dmbproj' } };
    api.scanInstalledMods.mockResolvedValue([NOTE]);
    render(<InstalledMods/>);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    const list = await screen.findByRole('list', { name: 'Installed mods' });
    const row = within(list).getByText('pak31_dir.vpk').closest('li') as HTMLElement;
    expect(within(row).getByText('Holds no game file: this project’s changes are in the app’s own files')).toBeVisible();
    expect(within(row).getByText('Haze')).toBeVisible();
    expect(within(row).queryByText(/Text files/)).toBeNull();
    expect(within(row).queryByText('No hero')).toBeNull();
    expect(within(row).queryByText('Not checked: no character model')).toBeNull();
  });
});

describe('The items file switched off', () => {
  it('asks the backend nothing and shows the file as before', async () => {
    forceItemsFile(false);
    render(<InstalledMods/>);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    await screen.findByRole('list', { name: 'Installed mods' });
    expect(api.checkItemsFile).not.toHaveBeenCalled();
    expect(screen.queryByText('The app’s items file')).toBeNull();
  });
});

describe('Build & install → Beyond this hero', () => {
  const withItems = { customization: { enabled: true, item_icons: [{ enabled: true, target: PICTURE, source: 'a.png' }], item_names: [{ item: 'upgrade_sample', enabled: true, name: 'Long Breath' }] } } as unknown as Project;
  it('says the item changes are not in this mod file while the items file is on', () => {
    render(<BeyondHero project={withItems} expert/>);
    expect(screen.getByText('Not in this mod file. Apply item changes, or installing it, puts them into the app’s items file.')).toBeVisible();
    expect(screen.queryByText(/only one mod’s names show/)).toBeNull();
    expect(screen.getByText(/the app applies them on this PC in its items file/)).toBeInTheDocument();
  });
  it('keeps today’s words while it is off', () => {
    forceItemsFile(false);
    render(<BeyondHero project={withItems} expert/>);
    expect(screen.getByText(/only one mod’s names show/)).toBeVisible();
  });
});
