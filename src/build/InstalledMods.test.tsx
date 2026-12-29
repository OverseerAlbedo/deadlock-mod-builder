import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { InstalledMod, TagsCheck, VpkContents } from '../models';
import { MIRROR_KEY, setLanguage } from '../i18n';
import { EFFECTS_UNREAD } from '../extras/effectTypes';
import { resetHeroTags } from './heroTagsCheck';
import { InstalledMods } from './InstalledMods';
import { fromText, heroText, modBadges, sharedFact, sharedText, stateOf, summary } from './installedModsText';

const api = vi.hoisted(() => ({ scanInstalledMods: vi.fn(), updateInstalledMods: vi.fn(), setInstalledModLabel: vi.fn(), showInstalledMod: vi.fn(), showProjectFile: vi.fn(), checkHeroTags: vi.fn(), rebuildHeroTags: vi.fn() }));
const dialog = vi.hoisted(() => ({ ask: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask: dialog.ask }));

const contents = (o: Partial<VpkContents>): VpkContents => ({ files: 0, kinds: {}, heroes: [], every_hero: 0, unattributed: 0, ability_objects: [], samples: {}, ...o });
const id = (n: number) => `vpk-tree-v1:${String(n).repeat(64).slice(0, 64)}`;
const ADDONS = 'G:\\Deadlock\\game\\citadel\\addons\\';
const mods: InstalledMod[] = [
  { path: `${ADDONS}Sample_pak03_dir.vpk`, file: 'Sample_pak03_dir.vpk', bytes: 132644291, status: 'needs_update', note: 'Built before the game\'s October 16, 2026 update: camera pivots are rotated in a match.', models: [{ path: 'models/heroes_staging/haze/haze.vmdl_c', hero: 'Haze', convention: 'previous' }],
    identity: id(1), contents: contents({ files: 40, kinds: { character_model: 1, gun: 1, material: 14, texture: 24 }, heroes: [{ name: 'Haze', files: 40 }], samples: { material: ['materials/models/heroes/haze/body.vmat_c'] } }),
    shared: [{ file: 'pak09_dir.vpk', path: `${ADDONS}pak09_dir.vpk`, count: 1, paths: ['models/heroes_staging/haze/haze.vmdl_c'] }],
    made: { project_id: 'a'.repeat(32), project_name: 'Sample', hero: 'Haze', project_file: 'C:\\Projects\\Sample.dmb.json', source: 'install' }, label: 'Main skin' },
  { path: `${ADDONS}pak06_dir.vpk`, file: 'pak06_dir.vpk', bytes: 45102280, status: 'no_hero_model', note: '', models: [], identity: id(2),
    contents: contents({ files: 17, kinds: { sound: 12, icon: 3, effect: 2 }, heroes: [{ name: 'Haze', files: 15 }, { name: 'Lady Geist', files: 2 }] }),
    made: { project_id: 'b'.repeat(32), project_name: 'Second', hero: 'Haze', project_file: null, source: 'output' } },
  { path: `${ADDONS}pak09_dir.vpk`, file: 'pak09_dir.vpk', bytes: 178717543, status: 'up_to_date', note: '', models: [{ path: 'models/heroes_wip/geist/geist.vmdl_c', hero: 'Lady Geist', convention: 'current' }], identity: id(3),
    contents: contents({ files: 10, kinds: { character_model: 1, material: 9 }, heroes: [{ name: 'Lady Geist', files: 10 }] }),
    shared: [{ file: 'Sample_pak03_dir.vpk', path: `${ADDONS}Sample_pak03_dir.vpk`, count: 1, paths: ['models/heroes_staging/haze/haze.vmdl_c'] }] },
  { path: `${ADDONS}pak05_dir.vpk`, file: 'pak05_dir.vpk', bytes: 1887436, status: 'no_hero_model', note: '', models: [], identity: id(4),
    contents: contents({ files: 14, kinds: { item_icon: 14 }, every_hero: 14 }) },
  { path: `${ADDONS}pak07_dir.vpk`, file: 'pak07_dir.vpk', bytes: 12582912, status: 'no_hero_model', note: '', models: [], identity: id(5),
    contents: contents({ files: 38, kinds: { map: 30, menu: 8 }, unattributed: 38 }) },
  { path: `${ADDONS}pak08_dir.vpk`, file: 'pak08_dir.vpk', bytes: 16, status: 'unknown', note: 'Not readable as a VPK: Not a supported VPK v1/v2 archive.', models: [], identity: '', unreadable: 'Not a supported VPK v1/v2 archive.' },
];
beforeEach(() => { vi.clearAllMocks(); dialog.ask.mockResolvedValue(true); });
const row = (file: string) => screen.getByText((_, el) => !!el?.matches('.installed-file b') && el.textContent === file).closest('li') as HTMLElement;
async function scanned() {
  api.scanInstalledMods.mockResolvedValue(mods);
  render(<InstalledMods />);
  fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
  await screen.findByRole('list', { name: 'Installed mods' });
}

describe('Installed mods: a mod whose hero models could not all be compared', () => {
  const sentence = `${EFFECTS_UNREAD}, so its hero models were not all compared with the game's.`;
  // As the scan answers them (mod_update.rs): the sentence stands alone or after another note.
  const alone: InstalledMod = { ...mods[2], status: 'unknown', note: sentence, unread: true, shared: [] };
  const known: InstalledMod = { ...mods[0], note: `${mods[0].note} ${sentence}`, unread: true, shared: [] };
  const shown = 'Some of the game’s files could not be read, for example because the game is being updated, so its hero models were not all compared with the game’s.';
  async function listed(rows: InstalledMod[]) {
    api.scanInstalledMods.mockResolvedValue(rows);
    render(<InstalledMods />);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    await screen.findByRole('list', { name: 'Installed mods' });
  }
  const back = () => act(async () => { window.dispatchEvent(new Event('focus')); await Promise.resolve(); });

  it('has a state of its own and the reason in the interface language, in the row and in Details', async () => {
    await listed([alone]);
    const at = within(row(alone.file));
    expect(at.getByText('Could not be checked')).toBeVisible();
    expect(at.queryByText('Left alone')).toBeNull();
    expect(at.getByText(shown)).toBeVisible();
    fireEvent.click(at.getByRole('button', { name: /Details/ }));
    expect(screen.getByText(`Could not be checked · ${shown}`)).toBeVisible();
    await act(async () => { await setLanguage('zh-CN'); });
    try { expect(row(alone.file)).toHaveTextContent('无法读取游戏的某些文件，例如因为游戏正在更新'); expect(document.body).not.toHaveTextContent(/could not be read|Could not be checked/); }
    finally { await act(async () => { await setLanguage('en'); }); localStorage.removeItem(MIRROR_KEY); }
    // Without the mark an unknown state reads as before.
    expect(stateOf({ ...alone, unread: undefined }).label).toBe('Left alone');
  });

  it('is not offered an update, which the app would refuse, and does not stop the update of the others', async () => {
    await listed([known]);
    expect(within(row(known.file)).getByText('Needs an update for the current game')).toBeVisible();
    expect(within(row(known.file)).getByText(shown)).toBeVisible();
    expect(screen.queryByRole('button', { name: /^Update/ })).toBeNull();
    const other = { ...mods[0], path: `${ADDONS}pak11_dir.vpk`, file: 'pak11_dir.vpk', identity: id(7) };
    api.scanInstalledMods.mockResolvedValue([known, other]);
    api.updateInstalledMods.mockResolvedValue([]);
    fireEvent.click(screen.getByRole('button', { name: 'Scan again' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Update 1 mod' }));
    await waitFor(() => expect(api.updateInstalledMods).toHaveBeenCalledWith([other.path]));
  });

  it('is asked for again when the window comes back, the list staying meanwhile, and only while one is left', async () => {
    await listed([alone]);
    expect(api.scanInstalledMods).toHaveBeenCalledTimes(1);
    let answer: (rows: InstalledMod[]) => void = () => undefined;
    api.scanInstalledMods.mockImplementation(() => new Promise(done => { answer = done; }));
    await back(); await back();
    expect(api.scanInstalledMods).toHaveBeenCalledTimes(2);
    expect(within(row(alone.file)).getByText('Could not be checked')).toBeVisible();
    await act(async () => { answer([mods[2]]); });
    expect(within(row(alone.file)).getByText('Up to date')).toBeVisible();
    await back();
    expect(api.scanInstalledMods).toHaveBeenCalledTimes(2);
  });

  it('stays as it is, without an error, when the folder cannot be read at the return', async () => {
    await listed([alone]);
    api.scanInstalledMods.mockRejectedValue({ kind: 'busy', message: 'Another operation is running', details: '' });
    await back();
    expect(within(row(alone.file)).getByText('Could not be checked')).toBeVisible();
    expect(screen.queryByRole('alert')).toBeNull();
  });
});

describe('Installed mods: what every VPK is', () => {
  it('scans only on request and names each file by its contents', async () => {
    api.scanInstalledMods.mockResolvedValue(mods);
    render(<InstalledMods />);
    expect(api.scanInstalledMods).not.toHaveBeenCalled();
    expect(screen.queryByRole('button', { name: /Update/ })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    await screen.findByRole('list', { name: 'Installed mods' });
    expect(screen.getByText(/6 files · /)).toBeVisible();
    expect(screen.getByText(/1 needs an update · 2 change the same game files/)).toBeVisible();
    const first = within(row('Sample_pak03_dir.vpk'));
    expect(first.getByText('Haze')).toBeVisible();
    expect(first.getByText('Character model · gun · 14 materials')).toBeVisible();
    expect(first.getByText('Made here · Sample')).toBeVisible();
    expect(first.getByText('Changes 1 of the same game file as pak09_dir.vpk')).toBeVisible();
    expect(first.getByText('Needs an update for the current game')).toBeVisible();
    expect(first.getByText('Main skin')).toBeVisible();
    const extras = within(row('pak06_dir.vpk'));
    expect(extras.getByText('Haze, Lady Geist')).toBeVisible();
    expect(extras.getByText('12 sounds · 3 icons · 2 effects')).toBeVisible();
    expect(extras.getByText('Made here · Second (extras only) · project not on this PC')).toBeVisible();
    expect(extras.getByText('Not checked: no character model')).toBeVisible();
    // Files for every hero: the "Every hero" badge in place of the words; a hero mod has no badge.
    expect(row('pak05_dir.vpk').querySelector('.installed-hero [data-reach="every-hero"]')).toHaveTextContent(/^Every hero/);
    expect(row('pak05_dir.vpk').querySelector('.installed-hero b')).toBeNull();
    expect(row('Sample_pak03_dir.vpk').querySelector('[data-reach]')).toBeNull();
    expect(row('pak06_dir.vpk').querySelector('[data-reach]')).toBeNull();
    expect(within(row('pak05_dir.vpk')).getByText('14 item icons')).toBeVisible();
    expect(within(row('pak07_dir.vpk')).getByText('No hero')).toBeVisible();
    expect(within(row('pak07_dir.vpk')).getByText('Map and menu files (38 files)')).toBeVisible();
    expect(within(row('pak07_dir.vpk')).getByText('Not made by this app')).toBeVisible();
    expect(within(row('pak09_dir.vpk')).getByText('Up to date')).toBeVisible();
    // An unreadable file is listed with its reason, never dropped.
    expect(within(row('pak08_dir.vpk')).getByText('Could not be read', { selector: 'b' })).toBeVisible();
    expect(within(row('pak08_dir.vpk')).getByText('Not readable as a VPK')).toBeVisible();
    expect(screen.getByRole('button', { name: 'Update 1 mod' })).toBeEnabled();
    expect(screen.getByRole('button', { name: 'Scan again' })).toBeEnabled();
  });

  it('filters by hero, by where the file comes from and by a search over hero, file and label', async () => {
    await scanned();
    const heroes = within(screen.getByRole('group', { name: 'Hero' }));
    expect(heroes.getAllByRole('button').map(b => b.textContent)).toEqual(['All 6', 'Haze 2', 'Lady Geist 2', 'Items 1', 'Other 2']);
    const files = () => within(screen.getByRole('list', { name: 'Installed mods' })).getAllByRole('listitem').map(li => li.querySelector('.installed-file b')?.textContent);
    fireEvent.click(heroes.getByRole('button', { name: /^Lady Geist/ }));
    expect(files()).toEqual(['pak06_dir.vpk', 'pak09_dir.vpk']);
    fireEvent.click(within(screen.getByRole('group', { name: 'Made by' })).getByRole('button', { name: 'From elsewhere' }));
    expect(files()).toEqual(['pak09_dir.vpk']);
    fireEvent.click(heroes.getByRole('button', { name: /^All/ }));
    fireEvent.click(within(screen.getByRole('group', { name: 'Made by' })).getByRole('button', { name: 'Made here' }));
    expect(files()).toEqual(['Sample_pak03_dir.vpk', 'pak06_dir.vpk']);
    fireEvent.click(within(screen.getByRole('group', { name: 'Made by' })).getByRole('button', { name: 'All' }));
    fireEvent.change(screen.getByRole('searchbox', { name: 'Search hero, file or label' }), { target: { value: 'main sk' } });
    expect(files()).toEqual(['Sample_pak03_dir.vpk']);
    fireEvent.change(screen.getByRole('searchbox', { name: 'Search hero, file or label' }), { target: { value: 'geist' } });
    expect(files()).toEqual(['pak06_dir.vpk', 'pak09_dir.vpk']);
    fireEvent.change(screen.getByRole('searchbox', { name: 'Search hero, file or label' }), { target: { value: 'pak07' } });
    expect(files()).toEqual(['pak07_dir.vpk']);
    fireEvent.click(heroes.getByRole('button', { name: /^Items/ }));
    expect(screen.getByText('No installed file matches these filters.')).toBeVisible();
  });

  it('shows the details of a file and keeps a label against its contents', async () => {
    const onOpenProject = vi.fn();
    api.scanInstalledMods.mockResolvedValue(mods);
    api.setInstalledModLabel.mockResolvedValue('Friend skin');
    render(<InstalledMods onOpenProject={onOpenProject} />);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    await screen.findByRole('list', { name: 'Installed mods' });
    fireEvent.click(within(row('Sample_pak03_dir.vpk')).getByRole('button', { name: /Details/ }));
    const details = within(screen.getByRole('region', { name: 'Details of Sample_pak03_dir.vpk' }));
    // Right under its own row, not after the whole list.
    expect(row('Sample_pak03_dir.vpk').nextElementSibling).toContainElement(screen.getByRole('region', { name: 'Details of Sample_pak03_dir.vpk' }));
    expect(details.getByText('Made here')).toBeVisible();
    expect(details.getByText('1 character model, 1 gun, 14 materials, 24 textures · 40 files')).toBeVisible();
    expect(details.getByText(/by this app from the project Sample for Haze/)).toBeVisible();
    expect(details.getByText('1 file also in pak09_dir.vpk')).toBeVisible();
    expect(details.getByText(/Which version a match uses is not decided here/)).toBeVisible();
    expect(details.getByRole('textbox', { name: 'Your label' })).toHaveValue('Main skin');
    fireEvent.click(details.getByRole('button', { name: 'Open its project' }));
    expect(onOpenProject).toHaveBeenCalledWith('C:\\Projects\\Sample.dmb.json');
    fireEvent.click(details.getByRole('button', { name: 'Show its project file' }));
    expect(api.showProjectFile).toHaveBeenCalledWith('C:\\Projects\\Sample.dmb.json');
    fireEvent.click(details.getByRole('button', { name: 'Show in folder' }));
    expect(api.showInstalledMod).toHaveBeenCalledWith(mods[0].path);
    // A file from elsewhere: no project buttons, and a label typed for it is saved by identity.
    fireEvent.click(within(row('pak09_dir.vpk')).getByRole('button', { name: 'Add a label to pak09_dir.vpk' }));
    const other = within(screen.getByRole('region', { name: 'Details of pak09_dir.vpk' }));
    expect(other.getByText('From elsewhere')).toBeVisible();
    expect(other.queryByRole('button', { name: 'Open its project' })).toBeNull();
    const input = other.getByRole('textbox', { name: 'Your label' });
    await waitFor(() => expect(input).toHaveFocus());
    fireEvent.change(input, { target: { value: '  Friend skin ' } });
    fireEvent.keyDown(input, { key: 'Enter' });
    await waitFor(() => expect(api.setInstalledModLabel).toHaveBeenCalledWith(id(3), 'pak09_dir.vpk', '  Friend skin '));
    expect(await within(row('pak09_dir.vpk')).findByText('Friend skin')).toBeVisible();
    expect(other.getByText(/Saved\. Kept with the file's contents/)).toBeVisible();
    // An unreadable file cannot be labelled.
    fireEvent.click(within(row('pak08_dir.vpk')).getByRole('button', { name: /Details/ }));
    expect(screen.getByText('A file that cannot be read cannot be labelled.')).toBeVisible();
    fireEvent.click(screen.getByRole('button', { name: 'Open the addons folder' }));
    expect(api.showInstalledMod).toHaveBeenLastCalledWith(undefined);
  });

  it('keeps a late label answer out of another file opened meanwhile', async () => {
    await scanned();
    let answer: (value: string | null) => void = () => undefined;
    api.setInstalledModLabel.mockReturnValueOnce(new Promise(resolve => { answer = resolve; }));
    fireEvent.click(within(row('pak09_dir.vpk')).getByRole('button', { name: 'Add a label to pak09_dir.vpk' }));
    const input = screen.getByRole('textbox', { name: 'Your label' });
    fireEvent.change(input, { target: { value: 'First' } });
    fireEvent.blur(input);
    await waitFor(() => expect(api.setInstalledModLabel).toHaveBeenCalledOnce());
    // Another file is opened before the answer comes back.
    fireEvent.click(within(row('pak05_dir.vpk')).getByRole('button', { name: /Details/ }));
    answer('First');
    expect(await within(row('pak09_dir.vpk')).findByText('First')).toBeVisible();
    const other = within(screen.getByRole('region', { name: 'Details of pak05_dir.vpk' }));
    expect(other.getByRole('textbox', { name: 'Your label' })).toHaveValue('');
    expect(other.queryByText(/Saved\./)).toBeNull();
  });

  it('updates one file from its row or the affected ones together after confirmation, and rescans', async () => {
    api.scanInstalledMods.mockResolvedValueOnce(mods).mockResolvedValueOnce(mods.map(mod => mod.status === 'needs_update' ? { ...mod, status: 'up_to_date' as const, note: '' } : mod));
    api.updateInstalledMods.mockResolvedValue([{ path: mods[0].path, file: mods[0].file, updated: ['models/heroes_staging/haze/haze.vmdl_c'], converted: [], backup: 'C:\\backups\\Sample_pak03_dir.vpk.bak' }]);
    render(<InstalledMods />);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Update Sample_pak03_dir.vpk' }));
    await waitFor(() => expect(api.updateInstalledMods).toHaveBeenCalledWith([mods[0].path]));
    expect(dialog.ask).toHaveBeenCalledOnce();
    expect(await screen.findByRole('status')).toHaveTextContent('Updated Sample_pak03_dir.vpk (1 model)');
    await waitFor(() => expect(screen.queryByRole('button', { name: /Update 1 mod/ })).toBeNull());
    expect(api.scanInstalledMods).toHaveBeenCalledTimes(2);
  });

  describe('several mods, the second refused', () => {
    const three = ['first.vpk', 'second.vpk', 'third.vpk'].map((file, i): InstalledMod => ({ ...mods[0], path: `${ADDONS}${file}`, file, identity: id(i + 1), shared: [], made: undefined, label: undefined }));
    const refusal = { message: "Some of the game's files could not be read", details: 'sample.vmdl_c: in use', help: { cause: 'Another program has it open.', steps: ['Wait until Steam has finished.', 'Then do the same again.'], action: null },
      translations: { 'zh-CN': { message: '无法读取部分游戏文件', help: { cause: '另一个程序打开了它。', steps: ['请等待 Steam 完成。'], action: null } } } };
    const update = async () => { render(<InstalledMods />); fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' })); fireEvent.click(await screen.findByRole('button', { name: 'Update 3 mods' })); await waitFor(() => expect(api.updateInstalledMods).toHaveBeenCalledOnce()); };
    it('scans again, says which were updated and which were not, and keeps the refusal with its help', async () => {
      // The refused one may read as anything but updated afterwards.
      api.scanInstalledMods.mockResolvedValueOnce(three).mockResolvedValueOnce([{ ...three[0], status: 'up_to_date', note: '' }, { ...three[1], status: 'unknown' }, three[2]]);
      api.updateInstalledMods.mockRejectedValue(refusal);
      await update();
      expect(await screen.findByText(/Updated before it stopped: first\.vpk\./)).toHaveTextContent("Updated before it stopped: first.vpk. The previous files are in the app's backups folder.Not updated: second.vpk, third.vpk.");
      expect(screen.getByRole('alert')).toHaveTextContent(/^Some of the game's files could not be read$/);
      expect(screen.getByText('Another program has it open.')).toBeVisible(); expect(screen.getByText('Then do the same again.')).toBeVisible();
      expect(api.scanInstalledMods).toHaveBeenCalledTimes(2); expect(within(row('first.vpk')).getByText('Up to date')).toBeVisible(); expect(screen.getByRole('button', { name: 'Update 1 mod' })).toBeEnabled();
      try {
        await act(() => setLanguage('zh-CN'));
        expect(screen.getByRole('alert')).toHaveTextContent('无法读取部分游戏文件'); expect(screen.getByText('请等待 Steam 完成。')).toBeVisible(); expect(screen.getByText(/停止前已更新：first\.vpk。/)).toHaveTextContent('未更新：second.vpk、third.vpk。');
      } finally { await act(() => setLanguage('en')); }
      // The next check of the folder ends it.
      api.scanInstalledMods.mockResolvedValue(three); fireEvent.click(screen.getByRole('button', { name: 'Scan again' })); await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
    });
    it('keeps the refusal and claims nothing when the folder cannot be read afterwards', async () => {
      api.scanInstalledMods.mockResolvedValueOnce(three).mockRejectedValue({ message: 'No folder' }); api.updateInstalledMods.mockRejectedValue(refusal);
      await update();
      await waitFor(() => expect(screen.getByRole('button', { name: 'Update 3 mods' })).toBeEnabled());
      expect(screen.getByRole('alert')).toHaveTextContent("Some of the game's files could not be read"); expect(screen.queryByText(/pdated.*: /)).toBeNull();
    });
  });

  it('does nothing when the confirmation is declined and shows backend errors', async () => {
    api.scanInstalledMods.mockResolvedValue(mods);
    dialog.ask.mockResolvedValueOnce(false);
    render(<InstalledMods />);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Update 1 mod' }));
    await waitFor(() => expect(dialog.ask).toHaveBeenCalledOnce());
    expect(api.updateInstalledMods).not.toHaveBeenCalled();
    api.updateInstalledMods.mockRejectedValue({ message: 'Sample_pak03_dir.vpk is split into several files; rebuild the mod instead.' });
    fireEvent.click(screen.getByRole('button', { name: 'Update 1 mod' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('split into several files');
  });
});

describe('Installed mods wording', () => {
  const base = mods[3];
  it('names ability objects, several heroes and replies of an older backend', () => {
    const dagger = { ...base, contents: contents({ files: 3, kinds: { ability_object: 1, material: 1, texture: 1 }, heroes: [{ name: 'Haze', files: 3 }, { name: 'Vyper', files: 3 }, { name: 'Mina', files: 3 }], ability_objects: [{ path: 'models/abilities/sleep_dagger.vmdl_c', heroes: ['Haze', 'Mina', 'Vyper'], every_hero: false, known: true }] }) };
    expect(summary(dagger)).toBe('Ability object: sleep dagger (shared by 3 heroes)');
    expect(heroText(dagger)).toBe('Haze, Vyper, Mina');
    const many = { ...base, contents: contents({ files: 5, kinds: { icon: 5 }, heroes: ['A', 'B', 'C', 'D', 'E'].map(name => ({ name, files: 1 })) }) };
    expect(heroText(many)).toBe('A, B, C + 2 more');
    const menus = { ...base, contents: contents({ files: 2266, kinds: { menu: 2191, icon: 60 }, heroes: ['A', 'B', 'C', 'D', 'E'].map(name => ({ name, files: 2 })) }) };
    expect(heroText(menus)).toBe('A few files each for 5 heroes');
    const older = { ...mods[2], contents: undefined };
    expect(heroText(older)).toBe('Lady Geist');
    expect(summary({ ...base, contents: contents({ files: 2, kinds: { other: 2 }, unattributed: 2 }) })).toBe('Other files (2)');
    expect(fromText({ ...mods[0], made: { ...mods[0].made!, project_name: '' } })).toBe('Made here · a project of this app');
    expect(fromText({ ...mods[0], made: { project_id: '', project_name: '', hero: '', project_file: null, source: 'output', several: true } })).toBe('Made here · the same files as builds of several projects');
    expect(sharedText({ ...base, shared: [mods[0].shared![0], mods[2].shared![0]] })).toBe('Changes some of the same game files as 2 other files');
    expect(stateOf({ ...base, status: 'cannot_update' }).label).toBe('Rebuild needed');
  });
});

describe('Installed mods: hero text files', () => {
  it('names the hero text files and counts them for every hero, not under Items', () => {
    const tags: InstalledMod = {
      path: `${ADDONS}pak21_dir.vpk`, file: 'pak21_dir.vpk', bytes: 5000000, status: 'no_hero_model', note: '', models: [], identity: id(8),
      contents: contents({ files: 17, kinds: { hero_text: 17 }, every_hero: 17, samples: { hero_text: ['resource/localization/citadel_heroes/citadel_heroes_english.txt'] } }),
    };
    expect(summary(tags)).toBe('17 hero text files');
    expect(heroText(tags)).toBe('Every hero');
  });
});

describe('Installed mods: item names files', () => {
  const names = (files: string[], note = ''): InstalledMod => ({
    path: `${ADDONS}pak20_dir.vpk`, file: 'pak20_dir.vpk', bytes: 30000, status: 'no_hero_model', note, models: [], identity: id(7),
    contents: contents({ files: files.length, kinds: { item_names: files.length }, every_hero: files.length, samples: { item_names: files.map(f => `resource/localization/citadel_gc_mod_names/citadel_gc_mod_names_${f}.txt`) } }),
  });
  it('names the item names files, counts them for every hero and under Items', async () => {
    expect(summary(names(['english']))).toBe('Item names (english)');
    expect(summary(names(['english', 'german', 'french']))).toBe('Item names · 3 languages');
    expect(heroText(names(['english']))).toBe('Every hero');
    const outdated = names(['english'], "1 of the game's item names is missing from this file (english): those items show without a name until the mod is built again.");
    api.scanInstalledMods.mockResolvedValue([outdated, mods[4]]);
    render(<InstalledMods />);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    await screen.findByRole('list', { name: 'Installed mods' });
    const heroes = within(screen.getByRole('group', { name: 'Hero' }));
    expect(heroes.getAllByRole('button').map(b => b.textContent)).toEqual(['All 2', 'Items 1', 'Other 1']);
    fireEvent.click(within(row('pak20_dir.vpk')).getByRole('button', { name: /Details/ }));
    const details = within(screen.getByRole('region', { name: 'Details of pak20_dir.vpk' }));
    expect(details.getByText(/1 of the game's item names is missing from this file \(english\)/)).toBeVisible();
    expect(details.getByText('1 item names file · 1 file')).toBeVisible();
  });
});

describe('Installed mods: the shared hero tags file', () => {
  const OWN: InstalledMod = { path: `${ADDONS}pak02_dir.vpk`, file: 'pak02_dir.vpk', bytes: 104857, status: 'no_hero_model', note: '', models: [], identity: id(6), own_package: true,
    contents: contents({ files: 2, kinds: { hero_text: 1, text: 1 }, every_hero: 1, unattributed: 1 }),
    shared: [] };
  const OTHER: InstalledMod = { path: `${ADDONS}pak11_dir.vpk`, file: 'pak11_dir.vpk', bytes: 400000, status: 'no_hero_model', note: 'It carries the game\'s hero text file.', models: [], identity: id(7),
    contents: contents({ files: 1, kinds: { hero_text: 1 }, every_hero: 1 }) };
  const check = (o: Partial<TagsCheck>): TagsCheck => ({ state: 'in_line', reasons: [], file: 'pak02_dir.vpk', holds: [{ model: 'models/heroes_staging/haze/haze.vmdl', hero: 'Haze', source: 'Sample mod' }], hidden: [], doubt: null, ...o });
  beforeEach(() => { resetHeroTags(); api.rebuildHeroTags.mockResolvedValue("Hero tags: the app's shared package pak02_dir.vpk now holds the tag words of the installed mods."); });

  it('names the game file that could not be read, for the check and for a rebuild that stopped, in both languages', async () => {
    const doubt = "The game's hero definitions could not be read, so the app's shared package was left as it is.";
    const shown = async (english: string, chinese: string) => {
      expect(await screen.findByText(english)).toBeVisible();
      await act(async () => { await setLanguage('zh-CN'); });
      try { expect(screen.getByText(chinese)).toBeVisible(); }
      finally { await act(async () => { await setLanguage('en'); }); localStorage.removeItem(MIRROR_KEY); }
    };
    api.checkHeroTags.mockResolvedValue(check({ state: 'unknown', doubt }));
    const { unmount } = render(<InstalledMods />);
    await shown(`The hero tags file could not be checked: ${doubt}`, '无法检查英雄标签文件：无法读取游戏的英雄定义，因此本应用的英雄标签文件保持原样。');
    unmount(); resetHeroTags();
    api.checkHeroTags.mockResolvedValue(check({ state: 'out_of_line', reasons: [{ kind: 'game_updated' }] }));
    // A stopped write is kept on the page where the file is not out of line afterwards.
    api.rebuildHeroTags.mockImplementation(async () => { api.checkHeroTags.mockResolvedValue(check({})); return `Hero tags are not applied: ${doubt}`; });
    render(<InstalledMods />);
    fireEvent.click(await screen.findByRole('button', { name: 'Rebuild the tags file' }));
    await shown(`Hero tags are not applied: ${doubt}`, '英雄标签未应用：无法读取游戏的英雄定义，因此本应用的英雄标签文件保持原样。');
  });

  it('checks when the page opens, says why the file is out of date before any scan, and rebuilds on request', async () => {
    api.checkHeroTags.mockResolvedValueOnce(check({ state: 'out_of_line', reasons: [{ kind: 'game_updated' }, { kind: 'mod_removed', mods: [{ source: 'Sample mod B', heroes: ['Lady Geist'] }] }] })).mockResolvedValue(check({}));
    render(<InstalledMods />);
    expect(await screen.findByText('The hero tags file is out of date')).toBeVisible();
    expect(screen.getByText(/Deadlock was updated after this file was written/)).toBeVisible();
    expect(screen.getByText('Sample mod B (Lady Geist) was removed or switched off, but its tag words are still in the file, so they still show in the game until you rebuild it.')).toBeVisible();
    expect(screen.getByText(/It never rewrites the file by itself/)).toBeVisible();
    expect(api.scanInstalledMods).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Rebuild the tags file' }));
    expect(await screen.findByText("Hero tags: the app's shared package pak02_dir.vpk now holds the tag words of the installed mods.")).toBeVisible();
    await act(async () => { await setLanguage('zh-CN'); });
    try { expect(screen.getByText('英雄标签：本应用的英雄标签文件 pak02_dir.vpk 现在包含已安装模组的标签文字。')).toBeVisible(); }
    finally { await act(async () => { await setLanguage('en'); }); localStorage.removeItem(MIRROR_KEY); }
    expect(api.rebuildHeroTags).toHaveBeenCalledTimes(1);
    expect(api.checkHeroTags).toHaveBeenCalledTimes(2);
    expect(screen.queryByText('The hero tags file is out of date')).toBeNull();
  });

  it('says when a file with a lower number carries the name’s style files, on both rows', async () => {
    const FRONT: InstalledMod = { ...OTHER, path: `${ADDONS}pak01_dir.vpk`, file: 'pak01_dir.vpk', identity: id(8) };
    api.checkHeroTags.mockResolvedValue(check({ area_lost_to: ['pak01_dir.vpk'], holds: [{ model: 'models/heroes_staging/haze/haze.vmdl', hero: 'Haze', source: 'Sample mod', area: true }] }));
    api.scanInstalledMods.mockResolvedValue([FRONT, OWN]);
    render(<InstalledMods />);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    const list = await screen.findByRole('list', { name: 'Installed mods' });
    const first = within(within(list).getAllByRole('listitem')[0]);
    expect(first.getByText('The name area does not show: pak01_dir.vpk has a lower number and also changes the game’s style files for the hero’s name, so the game reads its copy first.')).toBeVisible();
    expect(within(row('pak01_dir.vpk')).getByText('It changes the game’s style files for the hero’s name and has a lower number than this app’s hero tags file, so the name area of your mods does not show while it is installed.')).toBeVisible();
  });

  it('says when a file of another maker with a lower number carries the hero text, on both rows', async () => {
    const FRONT: InstalledMod = { ...OTHER, path: `${ADDONS}pak01_dir.vpk`, file: 'pak01_dir.vpk', identity: id(8) };
    api.checkHeroTags.mockResolvedValue(check({ text_lost_to: ['pak01_dir.vpk'] }));
    api.scanInstalledMods.mockResolvedValue([FRONT, OWN]);
    render(<InstalledMods />);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    const list = await screen.findByRole('list', { name: 'Installed mods' });
    const first = within(within(list).getAllByRole('listitem')[0]);
    expect(first.getByText('The tag words do not show: pak01_dir.vpk has a lower number and also changes the game’s hero text, so the game reads its copy first.')).toBeVisible();
    expect(within(row('pak01_dir.vpk')).getByText('It changes the game’s hero text and has a lower number than this app’s hero tags file, so the tag words of your mods do not show while it is installed.')).toBeVisible();
    expect(screen.queryByText(/The name area does not show/)).toBeNull();
  });

  it('names a stopped install and a missing file, and leaves a switched-off file alone', async () => {
    api.checkHeroTags.mockResolvedValue(check({ state: 'out_of_line', reasons: [{ kind: 'missing_or_changed' }, { kind: 'install_stopped', mods: [{ source: 'Sample mod C', heroes: ['Vindicta'] }] }] }));
    const { unmount } = render(<InstalledMods />);
    expect(await screen.findByText('The hero tags file is missing or was changed')).toBeVisible();
    expect(screen.getByText(/Sample mod C \(Vindicta\) is installed, but its tag words are not in the file yet/)).toBeVisible();
    unmount(); resetHeroTags();
    api.checkHeroTags.mockResolvedValue(check({ state: 'switched_off', file: 'pak02_dir_off.vpk' }));
    render(<InstalledMods />);
    expect(await screen.findByText('The hero tags file is switched off')).toBeVisible();
    expect(screen.getByText(/It is switched off in your mod manager/)).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Rebuild the tags file' })).toBeNull();
  });

  it('lists the app’s own file first, as its own, and marks the hero text it hides', async () => {
    api.checkHeroTags.mockResolvedValue(check({ hidden: ['pak11_dir.vpk'] }));
    api.scanInstalledMods.mockResolvedValue([mods[0], OTHER, OWN]);
    render(<InstalledMods />);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    const list = await screen.findByRole('list', { name: 'Installed mods' });
    const first = within(within(list).getAllByRole('listitem')[0]);
    expect(first.getByText('pak02_dir.vpk')).toBeVisible();
    // Named by what it is, as the items file and the map textures file are, with the same own-file chip.
    expect(first.getByText('The app’s hero tags file').tagName).toBe('B');
    expect(first.getByText('This app’s own file')).toHaveClass('installed-badge');
    expect(within(list).getAllByRole('listitem')[0].querySelector('[data-reach="all-mods"]')).not.toBeNull();
    expect(first.getByText('Tag words: Haze')).toBeVisible();
    expect(first.getByText('Up to date')).toBeVisible();
    expect(first.queryByText('Add a label')).toBeNull();
    expect(first.queryByText(/Not made by this app/)).toBeNull();
    expect(first.queryByRole('button', { name: /^Update/ })).toBeNull();
    expect(within(row('pak11_dir.vpk')).getByText(/Its hero text does not show while this app’s hero tags file is installed/)).toBeVisible();
    fireEvent.click(first.getByRole('button', { name: /Details/ }));
    const details = within(screen.getByRole('region', { name: 'Details of pak02_dir.vpk' }));
    expect(details.getByText('What all your mods from this app change in the files every hero shares.')).toBeVisible();
    expect(details.getByText('Tag words')).toBeVisible();
    expect(details.getByText('Haze')).toBeVisible();
    expect(details.getByText('Sample mod')).toBeVisible();
    expect(details.queryByText(/Your label/)).toBeNull();
    // Expert names the game files it holds.
    expect(details.getByText(/citadel_hero_tags\.vcss_c/)).toBeVisible();
  });

  it('names what the app’s own file really holds: a mod with colors only brings no tag words', async () => {
    api.checkHeroTags.mockResolvedValue(check({ holds: [
      { model: 'models/heroes_staging/haze/haze.vmdl', hero: 'Haze', source: 'Words mod', words: true, colors: false, area: false },
      { model: 'models/heroes_staging/bebop/bebop.vmdl', hero: 'Bebop', source: 'Colors mod', words: false, colors: true, area: false },
    ] }));
    api.scanInstalledMods.mockResolvedValue([mods[0], OWN]);
    render(<InstalledMods expert={false}/>);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    const list = await screen.findByRole('list', { name: 'Installed mods' });
    const first = within(within(list).getAllByRole('listitem')[0]);
    expect(first.getByText('Tag words: Haze · Tag and icon colors: Bebop')).toBeVisible();
    fireEvent.click(first.getByRole('button', { name: /Details/ }));
    const details = within(screen.getByRole('region', { name: 'Details of pak02_dir.vpk' }));
    expect(details.getByText('Tag and icon colors').nextElementSibling).toHaveTextContent(/^BebopColors mod$/);
    expect(details.getByText('Tag words').nextElementSibling).toHaveTextContent(/^HazeWords mod$/);
    expect(details.queryByText('Name area')).toBeNull();
    // Good to know names what it holds, not only tag words.
    expect(details.getByText('Several mods can change the tag words and the tag and icon colors; the game would show only one of them. This one file holds the tag words and the tag and icon colors of every mod this app installed, so all of them show.')).toBeVisible();
    // Simple shows no game files.
    expect(details.queryByText(/citadel_hero_tags\.vcss_c/)).toBeNull();
  });

  it('shows each measured mod’s size with a thin bar, and "Large textures" only for a mod made here', async () => {
    const MB = 1048576;
    const size = { total: 120 * MB, groups: { textures: 100 * MB, model: 20 * MB, sounds: 0, animations: 0, other: 0 }, textures: 24, largest: [],
      hero: 'Haze', hero_side: 2048, hint: { count: 4, bytes: 90 * MB, hero_side: 2048, saving: 67 * MB } };
    api.scanInstalledMods.mockResolvedValue([{ ...mods[0], size }, { ...mods[2], size }, mods[3]]);
    render(<InstalledMods />);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    await screen.findByRole('list', { name: 'Installed mods' });
    const made = within(row('Sample_pak03_dir.vpk'));
    expect(made.getByText('120 MB')).toBeVisible();
    expect(made.getByTestId('mod-size-bar')).toHaveClass('thin');
    expect(made.getByText('Large textures')).toBeVisible();
    const elsewhere = within(row('pak09_dir.vpk'));
    expect(elsewhere.getByTestId('mod-size-bar')).toBeInTheDocument();
    expect(elsewhere.queryByText('Large textures')).toBeNull();
    expect(within(row('pak05_dir.vpk')).getByText('1.8 MB')).toBeVisible();
    fireEvent.click(made.getByRole('button', { name: /Details/ }));
    const details = within(screen.getByRole('region', { name: 'Details of Sample_pak03_dir.vpk' }));
    expect(details.getByText('Size')).toBeVisible();
    expect(details.getByRole('note')).toHaveTextContent('4 of its textures are larger than the hero’s own textures in the game (2048 px): 90 MB together.');
    fireEvent.click(elsewhere.getByRole('button', { name: /Details/ }));
    const other = within(screen.getByRole('region', { name: 'Details of pak09_dir.vpk' }));
    expect(other.getByText('Size')).toBeVisible();
    expect(other.queryByRole('note')).toBeNull();
  });

  it('shows a missing file as the first row from the check, and does not check while busy', async () => {
    api.checkHeroTags.mockResolvedValue(check({ state: 'out_of_line', reasons: [{ kind: 'missing_or_changed' }] }));
    api.scanInstalledMods.mockResolvedValue([mods[0]]);
    const { rerender } = render(<InstalledMods busy/>);
    await Promise.resolve();
    expect(api.checkHeroTags).not.toHaveBeenCalled();
    rerender(<InstalledMods />);
    await screen.findByText('The hero tags file is missing or was changed');
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    const list = await screen.findByRole('list', { name: 'Installed mods' });
    const first = within(within(list).getAllByRole('listitem')[0]);
    expect(first.getByText('pak02_dir.vpk')).toBeVisible();
    expect(first.getByText('Not found in the addons folder')).toBeVisible();
    expect(first.getByText('Missing or changed')).toBeVisible();
  });
});

describe('Installed mods: the reach badges of a mod', () => {
  const mod = (c: Partial<VpkContents>): InstalledMod => ({ ...mods[1], contents: contents(c) });
  const object = (heroes: string[], every_hero = false) => ({ path: 'models/abilities/sample_dagger.vmdl_c', heroes, every_hero, known: true });
  it('gives "Every hero" for files every hero uses and "Also used" only for an object the game data names for several heroes', () => {
    expect(modBadges(mod({ every_hero: 2 }))).toEqual(['every-hero']);
    expect(modBadges(mod({ ability_objects: [object(['Haze', 'Bebop'])] }))).toEqual(['also-used']);
    expect(modBadges(mod({ ability_objects: [object(['Haze'])] }))).toEqual([]);
    expect(modBadges(mod({ every_hero: 1, ability_objects: [object([], true)] }))).toEqual(['every-hero']);
    expect(modBadges(mods[5])).toEqual([]);
  });
});

describe('Installed mods: the hero tags file’s first fact', () => {
  it('names each kind the file holds; the tag words alone keep the plain sentence', () => {
    const plain = 'Several mods can change hero tags; the game would show only one of them. This one file holds the tag words of every mod this app installed, so all of them show.';
    expect(sharedFact([])).toBe(plain);
    expect(sharedFact(['words'])).toBe(plain);
    expect(sharedFact(['area'])).toBe('Several mods can change the name area; the game would show only one of them. This one file holds the name area of every mod this app installed, so all of them show.');
    expect(sharedFact(['words', 'colors', 'area'])).toBe('Several mods can change the tag words, the tag and icon colors and the name area; the game would show only one of them. This one file holds the tag words, the tag and icon colors and the name area of every mod this app installed, so all of them show.');
  });
});

describe('Installed mods: what the build record of a mod made here says', () => {
  const cloth: InstalledMod = { ...mods[1], path: `${ADDONS}pak12_dir.vpk`, file: 'pak12_dir.vpk', identity: id(9), status: 'up_to_date',
    models: [{ path: 'models/heroes_staging/haze/haze.vmdl_c', hero: 'Haze', convention: 'current' }],
    contents: contents({ files: 6, kinds: { character_model: 1, animation: 4, menu: 1 }, heroes: [{ name: 'Haze', files: 6 }] }),
    made: { project_id: 'c'.repeat(32), project_name: 'Menu wave', hero: 'Haze', project_file: null, source: 'install' },
    build: { cloth_models: ['models/heroes_staging/haze/haze.vmdl_c'], old_menu_files: ['animation/graphs/haze/haze_menu.vnmgraph_c'], old_models: ['models/heroes_staging/haze/haze.vmdl_c'] } };

  it('names the hero’s own model carried for its cloth, and says when a game update changed what it carries', async () => {
    expect(summary(cloth)).toBe('The hero’s own model (to keep its cloth moving) · 4 animations · 1 menu file');
    expect(fromText(cloth)).toBe('Made here · Menu wave (extras only) · project not on this PC');
    // Without the record's word, a character model stays a character model.
    expect(summary({ ...cloth, build: null })).toBe('Character model · 4 animations · 1 menu file');
    api.scanInstalledMods.mockResolvedValue([cloth]);
    render(<InstalledMods />);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    await screen.findByRole('list', { name: 'Installed mods' });
    const line = within(row('pak12_dir.vpk'));
    expect(line.getByText('A game update changed the hero’s menu file this mod carries: build the mod again and install it.')).toBeVisible();
    expect(line.getByText('A game update changed the hero’s model this mod carries to keep its cloth moving: build the mod again and install it.')).toBeVisible();
    fireEvent.click(line.getByRole('button', { name: /Details/ }));
    const details = within(screen.getByRole('region', { name: 'Details of pak12_dir.vpk' }));
    expect(details.getByText(/the hero’s own model \(to keep its cloth moving\), 4 animations, 1 menu file · 6 files/)).toBeVisible();
    expect(details.getByText(/Up to date · A game update changed the hero’s menu file this mod carries/)).toBeVisible();
  });
});
