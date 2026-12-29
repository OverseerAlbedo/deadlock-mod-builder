import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { InstalledMod, MapCheck, MapPictureList, Project } from '../models';
import { resetHeroTags } from './heroTagsCheck';
import { resetItemsFile } from './itemsFileCheck';
import { forceItemsFile } from './itemsFileSwitch';
import { gameFileHeld, HELD_STEPS } from '../extras/gameFileHeld';
import { EFFECTS_UNREAD } from '../extras/effectTypes';
import { mapWrite, resetMapTexturesFile } from './mapTexturesCheck';
import { forceMapTextures } from './mapTexturesSwitch';
import { forgetMapPictureList, placesText } from './MapTexturesRow';
import { archiveUnread } from '../components/archiveUnread';
import { InstalledMods } from './InstalledMods';
import { BeyondHero, TAKEN_NOT_APPLIED } from './BeyondHero';
import { setResetGap } from './resetQuestions';

const api = vi.hoisted(() => ({
  scanInstalledMods: vi.fn(), updateInstalledMods: vi.fn(), setInstalledModLabel: vi.fn(), showInstalledMod: vi.fn(), showProjectFile: vi.fn(),
  checkHeroTags: vi.fn(), checkItemsFile: vi.fn(),
  checkMapTexturesFile: vi.fn(), rewriteMapTexturesFile: vi.fn(), takeBackMapTexture: vi.fn(), mapTexturesCounts: vi.fn(),
  resetMapTextures: vi.fn(), makeMapTexturePack: vi.fn(), mapPictureList: vi.fn(), logResetQuestion: vi.fn(),
  projectMapTexturesState: vi.fn(), projectItemsState: vi.fn(),
}));
/** How many reset questions were answered (each answer is logged, after the question). */
const answered = () => api.logResetQuestion.mock.calls.filter(call => call[2] !== 'asked').length;
const dialog = vi.hoisted(() => ({ ask: vi.fn(), save: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask: dialog.ask, save: dialog.save, open: vi.fn() }));

const ADDONS = 'G:\\Deadlock\\game\\citadel\\addons\\';
const POSTERS = 'materials/overlays/sample_posters_color_png_1.vtex_c';
const BANNER = 'materials/overlays/sample_banner_color_png_2.vtex_c';
const MAPS: InstalledMod = { path: `${ADDONS}pak98_dir.vpk`, file: 'pak98_dir.vpk', bytes: 48234496, status: 'no_hero_model', note: '', models: [], identity: 'm', map_file: true };
const HERO: InstalledMod = { path: `${ADDONS}pak30_dir.vpk`, file: 'pak30_dir.vpk', bytes: 1048576, status: 'no_hero_model', note: '', models: [], identity: 'y' };
const MB = 1048576;
const place = (where: string, count: number) => ({ where_en: where, where_zh: `${where}（中）`, count });
const LIST: MapPictureList = {
  version: 1, states: {}, sizes: { [POSTERS]: 22 * MB, [BANNER]: 22 * MB },
  sheets: [
    { texture: POSTERS, material: 'materials/overlays/sample_posters.vmat', group: 'match_map', width: 2048, height: 2048, crc32: '00000001', companions: [], pictures: [
      { id: 'sample_posters/2', label_en: 'Theater poster 2 of 8', label_zh: '剧院海报（8 张中的第 2 张）', rect: [609, 7, 1096, 840], places: [place('Times Square', 6), place('Theater', 2), place('Central Park', 1)], notes: [] },
      { id: 'sample_posters/5', label_en: 'Theater poster 5 of 8', label_zh: '剧院海报（8 张中的第 5 张）', rect: [8, 855, 695, 1378], places: [place('Theater', 2), place('Times Square', 1)], notes: [] },
    ] },
    { texture: BANNER, material: 'materials/overlays/sample_banner.vmat', group: 'match_map', width: 1024, height: 4096, crc32: '00000002', companions: [], pictures: [
      { id: 'sample_banner/1', label_en: 'Museum banner (blue)', label_zh: '博物馆横幅（蓝）', rect: [0, 0, 1024, 4096], places: [place('Uptown', 3)], notes: [] },
    ] },
  ],
};
const who = (id: string, name: string, found = true) => ({ project: id, name, found });
const CHECK: MapCheck = {
  state: 'in_line', reasons: [], file: 'pak98_dir.vpk', size: 46 * MB, holders: [{ file: 'pak50_dir.vpk' }], doubt: null, room: true,
  counts: { pictures: 4, projects: 2 },
  sheets: [{ texture: POSTERS, bytes: 22 * MB, game_bytes: 22 * MB, compressed: true }, { texture: BANNER, bytes: 88 * MB, game_bytes: 22 * MB, compressed: false, note: 'Stored uncompressed, about four times the game\'s size: no picture compiler is set up.' }],
  rows: [
    { picture: 'sample_posters/2', sha256: 'a'.repeat(64), fit: 'fill', texture: POSTERS, projects: [who('p1', 'First sample'), who('p3', 'Copied sample')], shows: true },
    { picture: 'sample_posters/5', sha256: 'b'.repeat(64), fit: 'fill', texture: POSTERS, projects: [who('p2', 'Second sample')], shows: true },
    { picture: 'sample_banner/1', sha256: 'c'.repeat(64), fit: 'fit', texture: BANNER, projects: [who('p2', 'Second sample')], shows: true },
    { picture: 'sample_banner/1', sha256: 'd'.repeat(64), fit: 'fill', texture: BANNER, projects: [who('p4', 'Gone sample', false)], shows: false, shown_by: 'Second sample' },
  ],
};

beforeEach(() => {
  vi.clearAllMocks(); resetHeroTags(); resetItemsFile(); resetMapTexturesFile(); forgetMapPictureList(); forceItemsFile(false); forceMapTextures(true); setResetGap(0);
  api.logResetQuestion.mockResolvedValue(undefined);
  api.projectMapTexturesState.mockResolvedValue({ applied: [], taken_back: [], not_applied: 0 });
  api.projectItemsState.mockResolvedValue({ applied: [], taken_back: [], not_applied: 0 });
  dialog.ask.mockResolvedValue(true);
  api.scanInstalledMods.mockResolvedValue([MAPS, HERO]);
  api.checkHeroTags.mockResolvedValue({ state: 'none', reasons: [], file: null, holds: [], hidden: [], doubt: null });
  api.checkMapTexturesFile.mockResolvedValue(CHECK);
  api.mapPictureList.mockResolvedValue(LIST);
});
afterEach(() => { forceMapTextures(null); forceItemsFile(null); setResetGap(null); });

async function opened(expert = false) {
  render(<InstalledMods expert={expert}/>);
  fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
  const list = await screen.findByRole('list', { name: 'Installed mods' });
  const row = await within(list).findByText('The app’s map textures file');
  return row.closest('li') as HTMLElement;
}

describe('Installed mods: the app’s map textures file', () => {
  it('while game files cannot be read: the check says why, a refused Apply and pack are failures with what to do', async () => {
    const doubt = `${EFFECTS_UNREAD}. The app's map textures file was left as it is.`;
    api.checkMapTexturesFile.mockResolvedValue({ ...CHECK, state: 'unknown', reasons: [], doubt });
    const row = await opened();
    expect(document.body).toHaveTextContent('The map textures file could not be checked: Some of the game’s files could not be read, for example because the game is being updated. The app’s map textures file was left as it is.');
    api.rewriteMapTexturesFile.mockResolvedValue(`Map texture changes are not applied: ${doubt}`);
    fireEvent.click(within(row).getByRole('button', { name: 'Apply map texture changes' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('The map texture changes are not applied yet. Some of the game’s files could not be read');
    expect(screen.getByText(HELD_STEPS[0])).toBeVisible();
    // The reason stands once: the check's line has the same one.
    expect(document.body).not.toHaveTextContent('could not be checked');
    api.makeMapTexturePack.mockRejectedValue(gameFileHeld());
    await act(async () => { await mapWrite(() => api.makeMapTexturePack('x')); });
    expect(screen.getByRole('alert')).toHaveTextContent(EFFECTS_UNREAD);
    expect(screen.getByText(HELD_STEPS[1])).toBeVisible();
    expect(document.querySelector('.ok-text')).toBeNull();
  });

  it('is its own row, never an ordinary mod, says what it holds and has the fix button', async () => {
    api.rewriteMapTexturesFile.mockResolvedValue('Map textures: written again.');
    const row = await opened();
    expect(within(row).getByText('pak98_dir.vpk')).toBeVisible();
    expect(within(row).getByText('4 map pictures from 2 projects')).toBeVisible();
    expect(within(row).getByText('Up to date')).toBeVisible();
    expect(screen.getAllByText('pak98_dir.vpk')).toHaveLength(1);
    const fix = within(row).getByRole('button', { name: 'Apply map texture changes' });
    expect(fix).toHaveAttribute('title', 'Writes the map textures file again from the map texture changes applied on this PC and the game as it is now.');
    // Up to date: nothing to apply, so its Apply is not the emphasised button.
    expect(fix).not.toHaveClass('primary');
    expect(within(row).getByRole('button', { name: 'Make a map texture pack…' })).not.toHaveAttribute('title');
    fireEvent.click(fix);
    await waitFor(() => expect(api.rewriteMapTexturesFile).toHaveBeenCalledTimes(1));
    expect(await screen.findByText('Map textures: written again.')).toBeVisible();
  });

  it('its table stands also when the list of map pictures cannot be read, with the pictures by their ids', async () => {
    api.mapPictureList.mockRejectedValue(archiveUnread());
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    const details = await screen.findByRole('region', { name: /^Details of/ });
    expect(await within(details).findAllByRole('button', { name: new RegExp(`^Use the game’s own: ${CHECK.rows[0].picture}`) })).not.toHaveLength(0);
    expect(details).not.toHaveTextContent(/Reading|Loading/);
  });

  it('opens as a table: one row per picture, its places, project, size and what shows; goes back for all its projects', async () => {
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    const table = await screen.findByRole('table');
    const rows = within(table).getAllByRole('row').slice(1);
    expect(rows).toHaveLength(4);
    await waitFor(() => expect(within(rows[0]).getByText('Theater poster 2 of 8')).toBeVisible());
    expect(within(rows[0]).getByText('Times Square ×6, Theater ×2 +1')).toBeVisible();
    expect(within(rows[0]).getByText('First sample, Copied sample')).toBeVisible();
    expect(within(rows[0]).getByText('22 MB (its sheet)')).toBeVisible();
    expect(within(rows[0]).getByText('Shows')).toBeVisible();
    expect(within(rows[1]).getByText('+0 MB (same sheet)')).toBeVisible();
    expect(within(rows[2]).getByText('Shows now (applied later)')).toBeVisible();
    expect(within(rows[3]).getByText('Gone sample · project not found')).toBeVisible();
    expect(within(rows[3]).getByText('Not shown: Second sample’s picture shows')).toBeVisible();
    expect(within(rows[3]).getByText('—')).toBeVisible();
    expect(screen.getByText('Two projects changed pictures of one sheet: the app paints both into the one sheet it writes.')).toBeVisible();
    expect(screen.getByText('pak50_dir.vpk (not made by this app) changes some of the same map pictures as the map textures file.')).toBeVisible();
    // Only an uncompressed sheet says so, with its size.
    expect(screen.getByText(/sample_banner_color_png_2\.vtex_c: 88 MB\. Stored uncompressed, about four times the game’s size: no picture compiler is set up\./)).toBeVisible();
    expect(screen.queryByText(/sample_posters_color_png_1\.vtex_c: 22 MB/)).toBeNull();
    api.takeBackMapTexture.mockResolvedValue('Map textures: taken back.');
    fireEvent.click(within(rows[0]).getByRole('button', { name: /Use the game’s own/ }));
    await waitFor(() => expect(api.takeBackMapTexture).toHaveBeenCalledWith(['p1', 'p3'], 'sample_posters/2'));
    expect(await screen.findByText('Map textures: taken back.')).toBeVisible();
    // The list is read again by itself after the app's own write.
    await waitFor(() => expect(api.scanInstalledMods).toHaveBeenCalledTimes(2));
  });

  it('Expert adds each row’s texture and rectangle', async () => {
    const row = await opened(true);
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    const table = await screen.findByRole('table');
    expect(await within(table).findByText(`${POSTERS} · x 609–1096, y 7–840`)).toBeInTheDocument();
  });

  it('asks the second question with the verb for one picture', async () => {
    api.mapTexturesCounts.mockResolvedValue({ pictures: 1, projects: 1 });
    dialog.ask.mockResolvedValueOnce(true).mockResolvedValueOnce(false);
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    fireEvent.click(await screen.findByRole('button', { name: 'Reset all to default…' }));
    await waitFor(() => expect(dialog.ask).toHaveBeenCalledTimes(2));
    expect(dialog.ask.mock.calls[1][0]).toBe('Are you sure? 1 map picture from 1 project goes back to the game’s own.');
  });

  it('resets all to default only after two questions, the second counted just now, as the items file does', async () => {
    api.mapTexturesCounts.mockResolvedValue({ pictures: 4, projects: 2 });
    api.resetMapTextures.mockResolvedValue([{ pictures: 4, projects: 2 }, 'Map textures: the file was removed.']);
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    fireEvent.click(await screen.findByRole('button', { name: 'Reset all to default…' }));
    await waitFor(() => expect(api.resetMapTextures).toHaveBeenCalledTimes(1));
    expect(dialog.ask).toHaveBeenCalledTimes(2);
    expect(dialog.ask.mock.calls[0][0]).toBe('Every changed picture goes back to the game’s own, in every match and in the hideout, and the app removes its map textures file. Your projects keep their map texture changes, marked as taken back: each can be applied again from its Map textures tab.');
    expect(dialog.ask.mock.calls[0][1].title).toBe('Reset all to default');
    expect(dialog.ask.mock.calls[1][0]).toBe('Are you sure? 4 map pictures from 2 projects go back to the game’s own.');
    expect(dialog.ask.mock.calls[1][1].title).toBe('Reset all to default: are you sure?');
    expect(api.logResetQuestion.mock.calls.map(call => call.join(' '))).toEqual(['map first asked', 'map first yes', 'map second asked', 'map second yes']);
  });

  it('stops at either question: a no, a closed dialog, any other answer or no dialog', async () => {
    api.mapTexturesCounts.mockResolvedValue({ pictures: 4, projects: 2 });
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: /Details/ }));
    const reset = await screen.findByRole('button', { name: 'Reset all to default…' });
    for (const second of [false, null, 'yes']) {
      const before = dialog.ask.mock.calls.length;
      const done = answered();
      dialog.ask.mockResolvedValueOnce(true).mockResolvedValueOnce(second);
      fireEvent.click(reset);
      await waitFor(() => expect(answered()).toBe(done + 2));
      expect(dialog.ask.mock.calls.length).toBe(before + 2);
    }
    dialog.ask.mockClear();
    dialog.ask.mockResolvedValueOnce(false);
    let done = answered();
    fireEvent.click(reset);
    await waitFor(() => expect(answered()).toBe(done + 1));
    dialog.ask.mockRejectedValueOnce(new Error('no dialog'));
    done = answered();
    fireEvent.click(reset);
    await waitFor(() => expect(answered()).toBe(done + 1));
    expect(dialog.ask).toHaveBeenCalledTimes(2);
    expect(api.logResetQuestion).toHaveBeenLastCalledWith('map', 'first', 'not_shown');
    expect(api.resetMapTextures).not.toHaveBeenCalled();
  });

  it('makes a map texture pack at the place chosen, its note with the real size', async () => {
    dialog.save.mockResolvedValue('C:\\Give\\pak50_dir.vpk');
    api.makeMapTexturePack.mockResolvedValue({ path: 'C:\\Give\\pak50_dir.vpk', size: 10, sha256: '', entries: ['a', 'b'] });
    const row = await opened();
    fireEvent.click(within(row).getByRole('button', { name: 'Make a map texture pack…' }));
    const panel = await screen.findByRole('group', { name: 'Make a map texture pack…' });
    expect(within(panel).getByText(/Packs every map texture change applied on this PC into one mod file to give away: about 46 MB, as large as the app’s map textures file\./)).toBeVisible();
    expect(within(panel).getByText(/the app there never changes or removes it/)).toBeVisible();
    fireEvent.click(within(panel).getByRole('button', { name: 'Save the pack…' }));
    await waitFor(() => expect(api.makeMapTexturePack).toHaveBeenCalledWith('C:\\Give\\pak50_dir.vpk'));
    expect(dialog.save.mock.calls[0][0].defaultPath).toBe('pak50_dir.vpk');
    expect(await screen.findByText('The map texture pack was saved as C:\\Give\\pak50_dir.vpk (2 files).')).toBeVisible();
  });

  it('names a game update in a notice with the one click that fixes it; never rewrites by itself', async () => {
    api.checkMapTexturesFile.mockResolvedValue({ ...CHECK, state: 'out_of_line', reasons: [{ kind: 'game_updated', sheets: [POSTERS] }] });
    api.rewriteMapTexturesFile.mockResolvedValue('Map textures: written again.');
    await opened();
    expect(screen.getByText('The map textures file is out of date')).toBeVisible();
    expect(screen.getByText(/Deadlock was updated and changed 1 picture sheet the map textures file holds/)).toBeVisible();
    expect(api.rewriteMapTexturesFile).not.toHaveBeenCalled();
    const notice = screen.getByText('The map textures file is out of date').closest('.tags-notice') as HTMLElement;
    fireEvent.click(within(notice).getByRole('button', { name: 'Apply map texture changes' }));
    await waitFor(() => expect(api.rewriteMapTexturesFile).toHaveBeenCalledTimes(1));
  });

  it('says that a sheet the game changed can be painted again', async () => {
    api.checkMapTexturesFile.mockResolvedValue({ ...CHECK, state: 'out_of_line', reasons: [{ kind: 'sheets_ready', sheets: [POSTERS] }] });
    await opened();
    expect(screen.getByText(/The game changed 1 picture sheet .* paints yours on it\./)).toBeVisible();
    expect(screen.queryByText(/does not know where its pictures are now/)).toBeNull();
  });
});

describe('The map textures switched off', () => {
  it('asks the backend nothing and shows no map row', async () => {
    forceMapTextures(false);
    render(<InstalledMods/>);
    fireEvent.click(screen.getByRole('button', { name: 'Check installed mods' }));
    await screen.findByRole('list', { name: 'Installed mods' });
    expect(api.checkMapTexturesFile).not.toHaveBeenCalled();
    expect(screen.queryByText('The app’s map textures file')).toBeNull();
  });
});

describe('Build & install → Beyond this hero: map pictures', () => {
  const withMaps = { customization: { enabled: true, map_textures: [{ picture: 'sample_posters/2', source: 'a.png' }, { picture: 'sample_banner/1', source: 'b.png' }, { picture: 'sample_posters/5', source: 'c.png', enabled: false }] } } as unknown as Project;
  it('says the map pictures are not in this mod file, under the Every match badge; Expert adds where they go', () => {
    const { rerender } = render(<BeyondHero project={withMaps} expert={false}/>);
    const list = screen.getByRole('region', { name: 'Beyond this hero' });
    expect(list.querySelector('[data-reach="every-match"]')).not.toBeNull();
    // The same look as the items entry: the count in the head, the plain line under it.
    const head = screen.getByText('2 map pictures');
    expect(head.closest('.beyond-head')).not.toBeNull();
    const note = screen.getByText('Not in this mod file. Apply map texture changes, or installing it, puts them into the app’s map textures file.');
    expect(note).toHaveClass('beyond-note');
    expect(screen.queryByText(/→ the app’s map textures file/)).toBeNull();
    rerender(<BeyondHero project={withMaps} expert/>);
    expect(screen.getByText('materials/…, models/hideout/materials/… (.vtex_c) → the app’s map textures file')).toBeVisible();
  });
  it('leaves pictures taken back on Installed mods out of the count: an install leaves them out', async () => {
    api.projectMapTexturesState.mockResolvedValue({ applied: [], taken_back: ['sample_posters/2'], not_applied: 0 });
    const { unmount } = render(<BeyondHero project={withMaps} expert={false}/>);
    expect(await screen.findByText('1 map picture')).toBeVisible();
    unmount();
    api.projectMapTexturesState.mockResolvedValue({ applied: [], taken_back: ['sample_posters/2', 'sample_banner/1'], not_applied: 0 });
    render(<BeyondHero project={withMaps} expert={false}/>);
    expect(await screen.findByText('2 map pictures taken back on Installed mods')).toBeVisible();
    expect(screen.getByText(TAKEN_NOT_APPLIED)).toHaveClass('beyond-note');
    expect(screen.queryByText(/Apply map texture changes, or installing it/)).toBeNull();
  });
  it('says why its pack button is greyed with nothing applied, and emphasises Apply only while there is something to apply', async () => {
    api.checkMapTexturesFile.mockResolvedValue({ ...CHECK, state: 'out_of_line', reasons: [{ kind: 'missing_or_changed' }], rows: [], counts: { pictures: 0, projects: 0 } });
    const row = await opened();
    const pack = within(row).getByRole('button', { name: 'Make a map texture pack…' });
    expect(pack).toBeDisabled();
    expect(pack).toHaveAttribute('title', 'Nothing is applied now, so there is nothing to pack.');
    expect(within(row).getByRole('button', { name: 'Apply map texture changes' })).toHaveClass('primary');
  });
  it('follows a take back on Installed mods at once, on the same page', async () => {
    render(<BeyondHero project={withMaps} expert={false}/>);
    expect(await screen.findByText('2 map pictures')).toBeVisible();
    api.projectMapTexturesState.mockResolvedValue({ applied: ['sample_banner/1'], taken_back: ['sample_posters/2'], not_applied: 0 });
    await act(async () => { await mapWrite(async () => 'Map textures: taken back.'); });
    expect(await screen.findByText('1 map picture')).toBeVisible();
  });
  it('shows no map line while the switch is off', () => {
    forceMapTextures(false);
    render(<BeyondHero project={withMaps} expert/>);
    expect(screen.queryByText(/map pictures/)).toBeNull();
  });
});

describe('the list of places', () => {
  const at = (where_en: string, where_zh: string, count = 1) => ({ where_en, where_zh, count });
  const mixed = [
    at('Match map: Greenwich: Campus', '对局地图：格林威治：校园'),
    at('Hideout, main hall: near the piano', '藏身处大厅：钢琴附近', 2),
    at('Match map: Greenwich: Brownstones', '对局地图：格林威治：褐石建筑'),
    at('Hideout, a room', '藏身处的房间'),
  ];

  it('names each group once, in the order of its first place, in both languages', () => {
    expect(placesText(mixed, true)).toBe('对局地图：格林威治·校园、格林威治·褐石建筑；藏身处大厅：钢琴附近 ×2；藏身处的房间');
    expect(placesText(mixed, false)).toBe('Match map: Greenwich: Campus, Greenwich: Brownstones; Hideout, main hall: near the piano ×2; Hideout, a room');
  });

  it('keeps a list of places without a group as it was', () => {
    const plain = [at('Times Square', '时代广场', 6), at('Theater', '剧院', 2)];
    expect(placesText(plain, false)).toBe('Times Square ×6, Theater ×2');
    expect(placesText(plain, true)).toBe('时代广场 ×6、剧院 ×2');
  });
});
