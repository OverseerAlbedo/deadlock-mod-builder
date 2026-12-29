import { useRef, useState } from 'react';
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { setLanguage, t } from '../i18n';
import type { Project } from '../models';
import type { CatalogEntry, ComponentCatalog } from '../components/AssetCatalog';
import { ExtrasWorkspace } from '../extras/ExtrasPage';
import { assetItems, assetLabel, iconGroups, searchText } from '../extras/models';
import { nameLayout, namePictureCounts, namePictureRow, pausedNamePictures, savedNameLayout, withNameLayout, withNamePictureRows } from '../extras/namePicture';
import { includedExtras } from '../build/includedExtras';
import { extensions } from '../components/FilePathInput';
import { SelectScreenPage } from './SelectScreenPage';
import { forgetHeroTagStates } from './HeroTagsEditor';
import { forgetNameAreaStates } from './NameArea';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

import { forgetGoneFiles } from '../extras/goneFiles';
const native = vi.hoisted(() => ({ motionCatalog: vi.fn(), validateAssetPath: vi.fn(), previewExtra: vi.fn(), heroTagsState: vi.fn(), namePictureSource: vi.fn(), nameAreaState: vi.fn(), fileStamps: vi.fn(), filesGone: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api: native }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));

const HERO = 'models/heroes_wip/sample/sample.vmdl_c';
const NAME = 'panorama/images/heroes/hero_names/sample.vsvg_c';
const TWIN = 'panorama/images/heroes/hero_names/sample_localized.vsvg_c';
const icon = (path: string, extra: Partial<CatalogEntry> = {}): CatalogEntry => ({ path, target: path, label: path.split('/').pop()!.replace(/_psd\.vtex_c$|\.vsvg_c$/, '').replace(/_/g, ' '), supported: true, width: 120, height: 200, original_sha256: 'aa', ...extra });
const VIEW_ONLY = { supported: false, reason: 'Vector image: preview available. Replacing compiled vector artwork is not supported yet.' };
const catalog = (names: Partial<CatalogEntry>): ComponentCatalog => ({ hero_path: HERO, animations: [], effects: [], audio: [], variants: [], animation_unavailable: null, warnings: [], icons: [
  icon('panorama/images/heroes/sample_card_psd.vtex_c', { label: 'Hero card', picture: { group: 'hero', order: 3, place: 'The hero’s card in the bar at the top of a match' } }),
  icon('panorama/images/heroes/sample_vertical_psd.vtex_c', { label: 'Roster picture', select_screen: 'roster', picture: { group: 'hero', order: 0, place: 'The hero’s card in the hero grid of the select screen' } }),
  icon(NAME, { label: 'Name picture', width: 400, height: 100, select_screen: 'name', picture: { group: 'hero', order: 1, place: 'The lettering of the hero’s name on the select screen' }, ...names }),
  icon(TWIN, { label: 'Name picture, other languages', width: 400, height: 100, select_screen: 'name', ...VIEW_ONLY, picture: { group: 'hero', order: 2, place: 'In other languages' } }),
  icon('panorama/images/hud/abilities/sample_second_psd.vtex_c', { label: 'Second Move', select_screen: 'ability', picture: { group: 'ability', slot: 2, order: 2, place: 'Ability 2 in the ability bar' } }),
  icon('panorama/images/hud/abilities/sample_first_psd.vtex_c', { label: 'Opening Move', select_screen: 'ability', picture: { group: 'ability', slot: 1, order: 1, place: 'Ability 1 in the ability bar' } }),
  icon('panorama/images/hud/abilities/weapon_damage_psd.vtex_c', { label: 'weapon damage', shared: true, picture: { group: 'weapon', order: 200, place: 'Named by the weapon’s definition' } }),
  icon('panorama/images/hud/modifiers/sample_mark_png.vtex_c', { label: 'sample mark' }),
] });
const base = { ...reference.cases[1].expected, original_model: HERO, hero_name: 'Sample' } as unknown as Project;
const project = (extra: Record<string, unknown> = {}) => ({ ...base, customization: { ...base.customization, enabled: true, animations: [], ...extra } }) as Project;

let writes = 0;
function Page({ initial, assets }: { initial: Project; assets: ComponentCatalog }) {
  const [current, setCurrent] = useState(initial);
  const ref = useRef(current);
  const update = (next: Project) => { writes++; ref.current = next; setCurrent(next); };
  return <><SelectScreenPage project={current} update={update} disabled={false} fail={vi.fn()} preview={null} load={vi.fn()} catalog={assets} discover={vi.fn()}/>
    <output data-testid="saved">{JSON.stringify(current)}</output></>;
}
const saved = () => JSON.parse(screen.getByTestId('saved').textContent!) as Project;
/** A numbered box of the page (a tab: its title, then its value), and opening its panel. */
const box = (title: string) => screen.getByRole('tab', { name: new RegExp(`^${title}`) });
const openBox = (title: string) => fireEvent.click(box(title));

beforeEach(() => {
  vi.clearAllMocks(); forgetGoneFiles(); forgetHeroTagStates(); forgetNameAreaStates(); writes = 0;
  native.nameAreaState.mockResolvedValue({ open: false });
  native.motionCatalog.mockResolvedValue({ hero_path: HERO, animations: [] });
  native.previewExtra.mockRejectedValue(new Error('Preview unavailable'));
  native.heroTagsState.mockResolvedValue({ settable: false, reason: 'No tags', keys: [], tags: [], languages: [], max_tags: 3, max_tag_chars: 24 });
  native.validateAssetPath.mockImplementation(async (path: string) => path);
});

describe('Picture labels and groups', () => {
  it('groups the pictures as Rust labelled them and keeps finding rows by their file name', () => {
    const items = assetItems(catalog({ ...VIEW_ONLY }).icons, []);
    const groups = iconGroups(items)!;
    expect(groups.map(g => [g.id, g.items.map(i => assetLabel(i.entry))])).toEqual([
      ['hero', ['Roster picture', 'Name picture', 'Name picture, other languages', 'Hero card']],
      ['ability', ['Opening Move', 'Second Move']],
      ['weapon', ['weapon damage']],
      ['other', ['sample mark']],
    ]);
    // Rust's label is shown as it is; an older catalog without uses keeps its list.
    expect(assetLabel(icon('a/b_c.vtex_c', { label: 'Name-picture_x', picture: { group: 'hero', order: 0, place: '' } }))).toBe('Name-picture_x');
    expect(iconGroups(assetItems([icon('a/sample_card_psd.vtex_c')], []))).toBeNull();
    const card = items.find(i => i.entry.label === 'Hero card')!;
    for (const words of ['sample card', 'sample_card', 'hero card', 'top of a match']) expect(searchText(card)).toContain(words);
  });

  it('Extras → Icons shows the groups with their headings and where each picture shows, without the ability pictures', () => {
    render(<ExtrasWorkspace project={project()} update={vi.fn()} disabled={false} fail={vi.fn()} catalog={catalog({ ...VIEW_ONLY })} discover={vi.fn()} openSelectScreen={vi.fn()}/>);
    const library = screen.getByRole('region', { name: 'Icons assets' });
    // The ability pictures are edited on the Select screen page.
    expect(within(library).getAllByRole('heading', { level: 3 }).map(h => h.textContent)).toEqual(['Sample’s pictures', 'Weapon', 'Other pictures']);
    expect(within(library).queryByRole('button', { name: /Opening Move|Second Move/ })).not.toBeInTheDocument();
    expect(within(library).getByRole('button', { name: /weapon damage/ })).toHaveTextContent('Named by the weapon’s definition');
    // Switched off: both name pictures stay listed, view only; only the roster picture moved.
    expect(within(library).getAllByRole('button', { name: /^Name picture/ })[0]).toHaveTextContent('View only');
    expect(screen.getByRole('note')).toHaveTextContent('Sample’s roster picture (Roster picture) is on the Select screen page');
    fireEvent.change(screen.getByLabelText('Search icons'), { target: { value: 'weapon_damage' } });
    expect(within(library).getAllByRole('listitem')).toHaveLength(1);
    fireEvent.click(within(library).getByRole('button', { name: /weapon damage/ }));
    expect(screen.getByText('Where the game shows it').parentElement).toHaveTextContent('Named by the weapon’s definition');
  });

  it('moves both name pictures to the Select screen page only when Rust offers the English one', () => {
    render(<ExtrasWorkspace project={project()} update={vi.fn()} disabled={false} fail={vi.fn()} catalog={catalog({ method: 'name_picture' })} discover={vi.fn()} openSelectScreen={vi.fn()}/>);
    const library = screen.getByRole('region', { name: 'Icons assets' });
    expect(within(library).queryByRole('button', { name: /Name picture/ })).not.toBeInTheDocument();
    expect(screen.getByRole('tab', { name: /Icons/ })).toHaveTextContent('Icons 3 found');
    expect(screen.getByRole('note')).toHaveTextContent('Sample’s roster picture and name picture are on the Select screen page');
  });
});

describe('Name picture', () => {
  it('a file window for a name picture offers the same files the backend takes: SVG and PNG', () => {
    expect(extensions.vector_picture).toEqual(['svg', 'png']);
  });
  it('stays as the game’s, without an editor, while the backend does not offer it', async () => {
    render(<Page initial={project()} assets={catalog({ ...VIEW_ONLY })}/>);
    openBox('Name picture');
    const name = screen.getByRole('region', { name: 'Name picture' });
    expect(name).toHaveTextContent('Cannot be replaced yet');
    expect(within(name).queryByRole('button', { name: /Choose file/ })).not.toBeInTheDocument();
    expect(box('Name picture')).toHaveTextContent('cannot be replaced yet');
    await waitFor(() => expect(native.heroTagsState).toHaveBeenCalled());
    expect(writes).toBe(0);
  });

  it('says that its file is gone on the box and in the editor, with what to do, until it is back; a paused one stays paused', async () => {
    let gone = true;
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => gone));
    native.previewExtra.mockImplementation((request: { source?: string }) => request.source ? Promise.reject({ message: 'Unsupported replacement file' }) : Promise.reject({ message: 'busy' }));
    const row = { target: NAME, source: 'C:\\art\\name.svg', original_sha256: 'bb' };
    render(<Page initial={project({ name_pictures: [row] })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    const name = screen.getByRole('region', { name: 'Name picture' });
    await waitFor(() => expect(box('Name picture')).toHaveTextContent('File not found'));
    expect(native.filesGone).toHaveBeenCalledWith(['C:\\art\\name.svg']);
    expect(box('Name picture')).toHaveClass('attention');
    expect(name).toHaveTextContent('Put it back, or click Change file and choose it where it is now.');
    expect(within(name).getByRole('button', { name: 'Change file' })).toBeEnabled();
    await act(async () => {});
    expect(name).not.toHaveTextContent('Unsupported replacement file');
    expect(within(name).queryByRole('button', { name: 'Keep my replacement' })).toBeNull();
    gone = false; native.previewExtra.mockClear();
    fireEvent.focus(window);
    await waitFor(() => expect(box('Name picture')).toHaveTextContent('Changed by a game update'));
    await waitFor(() => expect(native.previewExtra).toHaveBeenCalledWith(expect.objectContaining({ source: 'C:\\art\\name.svg' })));
    expect(writes).toBe(0);
    gone = true;
    fireEvent.click(within(name).getByRole('checkbox', { name: 'Include in build' }));
    fireEvent.focus(window);
    await act(async () => {});
    expect(box('Name picture')).toHaveTextContent('Paused');
  });

  it('says in the overview that the name picture loads with the hero’s pictures until they are loaded', async () => {
    render(<Page initial={project()} assets={null as unknown as ComponentCatalog}/>);
    const row = box('Name picture');
    expect(row).toHaveTextContent('loads with the hero’s pictures');
    expect(row).not.toHaveTextContent('cannot be replaced');
    await waitFor(() => expect(native.heroTagsState).toHaveBeenCalled());
  });

  it('offers a project that holds a row anyway its removal while switched off', () => {
    const row = { target: NAME, source: 'C:\\art\\name.svg' };
    render(<Page initial={project({ name_pictures: [row] })} assets={catalog({ ...VIEW_ONLY })}/>);
    openBox('Name picture');
    fireEvent.click(screen.getByRole('button', { name: 'Remove it' }));
    expect(saved().customization.name_pictures).toBeUndefined();
  });

  it('is replaced with an SVG when offered: one step per choice, nothing on open', async () => {
    render(<Page initial={project()} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    const name = screen.getByRole('region', { name: 'Name picture' });
    expect(name).not.toHaveTextContent('Cannot be replaced yet');
    expect(name).toHaveTextContent('400 × 100');
    // The game draws the picture's own page in the name's area, not in the game picture's box.
    expect(name).toHaveTextContent('The game fits your picture into the name’s area, keeping its shape and centring it: a wide, flat picture is drawn wide and low, a tall one narrow.');
    expect(name).not.toHaveTextContent('game picture’s box');
    expect(writes).toBe(0);
    const zone = name.querySelector('.extra-dropzone')!;
    expect(zone).toHaveAttribute('data-native-drop', 'vector_picture');
    zone.dispatchEvent(new CustomEvent('dmb-file-drop', { detail: ['C:\\art\\name.svg'] }));
    await waitFor(() => expect(saved().customization.name_pictures).toEqual([{ target: NAME, source: 'C:\\art\\name.svg', original_sha256: 'aa' }]));
    expect(native.validateAssetPath).toHaveBeenCalledWith('C:\\art\\name.svg', 'vector_picture');
    expect(writes).toBe(1);
    expect(box('Name picture')).toHaveTextContent('Replaced');
    await waitFor(() => expect(native.previewExtra).toHaveBeenCalledWith(expect.objectContaining({ target: NAME, kind: 'icons', source: 'C:\\art\\name.svg' })));
    fireEvent.click(within(name).getByRole('checkbox', { name: /Include in build/ }));
    expect(saved().customization.name_pictures).toEqual([{ target: NAME, enabled: false, source: 'C:\\art\\name.svg', original_sha256: 'aa' }]);
    fireEvent.click(within(name).getByRole('button', { name: /Remove replacement/ }));
    expect(saved().customization.name_pictures).toBeUndefined();
    expect(writes).toBe(3);
  });

  it('an SVG is not traced', async () => {
    render(<Page initial={project()} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    const zone = screen.getByRole('region', { name: 'Name picture' }).querySelector('.extra-dropzone')!;
    zone.dispatchEvent(new CustomEvent('dmb-file-drop', { detail: ['C:\\art\\name.SVG'] }));
    await waitFor(() => expect(saved().customization.name_pictures).toEqual([{ target: NAME, source: 'C:\\art\\name.SVG', original_sha256: 'aa' }]));
    expect(native.namePictureSource).not.toHaveBeenCalled();
    expect(writes).toBe(1);
  });

  it('offers SVG and PNG, and a PNG is traced into the SVG the row names, with a notice when it was made smaller', async () => {
    const { open } = await import('@tauri-apps/plugin-dialog');
    render(<Page initial={project()} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    const name = screen.getByRole('region', { name: 'Name picture' });
    expect(name).toHaveTextContent('Drop your SVG or PNG here');
    expect(name).toHaveTextContent('SVG · PNG');
    expect(name).toHaveTextContent('A PNG is traced into vector shapes when you choose it');
    vi.mocked(open).mockResolvedValue(null);
    fireEvent.click(within(name).getByRole('button', { name: /Choose file/ }));
    await waitFor(() => expect(open).toHaveBeenCalledWith(expect.objectContaining({ filters: [{ name: 'SVG · PNG', extensions: ['svg', 'png'] }] })));
    const traced = 'C:\\app\\name-pictures\\logo-0123456789ab.svg';
    native.namePictureSource.mockResolvedValue({ source: traced, traced: true, size: [4096, 2048], shrunk_from: [8000, 4000] });
    name.querySelector('.extra-dropzone')!.dispatchEvent(new CustomEvent('dmb-file-drop', { detail: ['C:\\art\\logo.png'] }));
    await waitFor(() => expect(saved().customization.name_pictures).toEqual([{ target: NAME, source: traced, original_sha256: 'aa' }]));
    expect(native.validateAssetPath).toHaveBeenCalledWith('C:\\art\\logo.png', 'vector_picture');
    expect(native.namePictureSource).toHaveBeenCalledTimes(1);
    expect(native.namePictureSource).toHaveBeenCalledWith('C:\\art\\logo.png');
    expect(writes).toBe(1);
    expect(name).toHaveTextContent('The PNG is 8000 × 4000 pixels: it was traced at 4096 × 2048 pixels.');
    // A refusal is shown on the drop zone and nothing is written.
    native.namePictureSource.mockRejectedValue({ kind: 'validation', message: 'The PNG has no lettering the app can trace', details: '' });
    name.querySelector('.extra-dropzone')!.dispatchEvent(new CustomEvent('dmb-file-drop', { detail: ['C:\\art\\empty.png'] }));
    await waitFor(() => expect(name).toHaveTextContent('The PNG has no lettering the app can trace'));
    expect(name).not.toHaveTextContent('it was traced at');
    expect(writes).toBe(1);
  });

  it('row helpers: the row, pausing, counts and the build line', () => {
    const entry = icon(NAME);
    const row = namePictureRow(entry, 'C:\\a.svg');
    expect(row).toEqual({ target: NAME, source: 'C:\\a.svg', original_sha256: 'aa' });
    expect(namePictureRow(entry, 'C:\\b.svg', { ...row, enabled: false }).enabled).toBe(false);
    expect(pausedNamePictures([row], false)).toEqual([{ ...row, enabled: false }]);
    expect(pausedNamePictures([{ ...row, enabled: false }], true)).toEqual([row]);
    const withRow = withNamePictureRows(project(), [row], true);
    expect(namePictureCounts(withRow)).toEqual({ saved: 1, enabled: 1 });
    expect(includedExtras(withRow, false)).toBe('1 name picture');
    expect('name_pictures' in withNamePictureRows(withRow, [], false).customization).toBe(false);
  });
});

/** A preview answer as the backend sends it: the header, then the written SVG. */
function svgMedia(details: Record<string, unknown>) {
  const head = new TextEncoder().encode(JSON.stringify({ mime_type: 'image/svg+xml', details }));
  const body = new TextEncoder().encode('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"/>');
  const out = new Uint8Array(4 + head.length + body.length);
  new DataView(out.buffer).setUint32(0, head.length, true);
  out.set(head, 4); out.set(body, 4 + head.length);
  return out.buffer;
}
const AREA = { width: 832, height: 432, area_width: 480, area_height: 210, area_read: true, measurable: true };
const ROW = { target: NAME, source: 'C:\\art\\name.svg', original_sha256: 'aa' };
const ways = () => screen.getByRole('radiogroup', { name: 'How the picture sits in the name area' });
const placeGrid = () => screen.getByRole('radiogroup', { name: 'Place in the name area' });
const UNMEASURED_NOTE = 'The app cannot measure this picture: it has text, styles, transforms, effects, reused shapes or a drawing program’s own data in it. It is drawn as it is, with its own margins. To use Fit, Fill and Stretch, turn text into shapes, apply the transforms and save as plain SVG in your drawing program.';

describe('Name picture options', () => {
  beforeEach(() => {
    vi.stubGlobal('URL', Object.assign(URL, { createObjectURL: vi.fn(() => 'blob:test'), revokeObjectURL: vi.fn() }));
  });

  it('offers Fit, Fill, Stretch and As drawn with a size and a place, and saves only what differs', async () => {
    native.previewExtra.mockResolvedValue(svgMedia(AREA));
    render(<Page initial={project({ name_pictures: [ROW] })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    const choices = within(ways()).getAllByRole('radio');
    expect(choices.map(c => c.textContent)).toEqual([
      'FitThe whole drawing, as large as the area allows', 'FillCovers the area; what sticks out is cut off',
      'StretchPulled to the area’s shape', 'As drawnYour page with its margins',
    ]);
    expect(within(ways()).getByRole('radio', { name: /^Fit/ })).toHaveAttribute('aria-checked', 'true');
    expect(within(placeGrid()).getByRole('radio', { name: 'Middle' })).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByRole('slider', { name: 'Size' })).toHaveValue('100');
    await waitFor(() => expect(native.previewExtra).toHaveBeenCalledWith(expect.objectContaining({ source: ROW.source, name_layout: { mode: 'fill' } })));
    expect(writes).toBe(0);
    // Fill and Stretch cover the whole area: size and place are greyed out, with the reason.
    fireEvent.click(within(ways()).getByRole('radio', { name: /^Fill/ }));
    expect(saved().customization.name_pictures).toEqual([{ ...ROW, layout: { mode: 'fill' } }]);
    expect(screen.getByRole('slider', { name: 'Size' })).toBeDisabled();
    expect(within(placeGrid()).getByRole('radio', { name: 'Top left' })).toBeDisabled();
    expect(screen.getByText('Fill and Stretch always cover the whole name area, so Size and Place do not apply.')).toBeInTheDocument();
    // The replacement is previewed as the build writes it (at full size: the small drawing's answer, not sent again).
    expect(native.previewExtra.mock.calls.filter(([request]) => request.name_layout?.mode === 'fill')).toHaveLength(1);
    await waitFor(() => expect(screen.getByRole('img', { name: 'Name area 480 × 210' }).querySelector('image')).toHaveAttribute('href', 'blob:test'));
    // As drawn, smaller, in the bottom left corner.
    fireEvent.click(within(ways()).getByRole('radio', { name: /^As drawn/ }));
    expect(screen.queryByText('Fill and Stretch always cover the whole name area, so Size and Place do not apply.')).not.toBeInTheDocument();
    fireEvent.click(within(placeGrid()).getByRole('radio', { name: 'Bottom left' }));
    const size = screen.getByRole('textbox', { name: 'Size value' });
    fireEvent.focus(size); fireEvent.change(size, { target: { value: '60%' } }); fireEvent.keyDown(size, { key: 'Enter' });
    expect(saved().customization.name_pictures).toEqual([{ ...ROW, layout: { mode: 'as_drawn', size: 60, place: 'bottom_left' } }]);
    // Back to Fit in the middle at full size: no layout key at all.
    fireEvent.click(within(ways()).getByRole('radio', { name: /^Fit/ }));
    fireEvent.click(within(placeGrid()).getByRole('radio', { name: 'Middle' }));
    fireEvent.focus(size); fireEvent.change(size, { target: { value: '100%' } }); fireEvent.keyDown(size, { key: 'Enter' });
    expect(saved().customization.name_pictures).toEqual([ROW]);
  });

  it('saves a dragged size once, when the drag ends', async () => {
    native.previewExtra.mockResolvedValue(svgMedia(AREA));
    render(<Page initial={project({ name_pictures: [{ ...ROW, layout: { mode: 'as_drawn' } }] })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    const slider = screen.getByRole('slider', { name: 'Size' });
    fireEvent.pointerDown(slider);
    fireEvent.change(slider, { target: { value: '70' } });
    fireEvent.change(slider, { target: { value: '60' } });
    expect(writes).toBe(0);
    expect(slider).toHaveValue('60');
    fireEvent.pointerUp(window);
    expect(writes).toBe(1);
    expect(saved().customization.name_pictures).toEqual([{ ...ROW, layout: { mode: 'as_drawn', size: 60 } }]);
  });

  it('draws the hero’s name area in its own shape with the written picture, the tags and the ability icons under it', async () => {
    native.previewExtra.mockResolvedValue(svgMedia(AREA));
    render(<Page initial={project({ name_pictures: [{ ...ROW, layout: { size: 50, place: 'top_right' } }] })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    const stage = await screen.findByRole('img', { name: 'Name area 480 × 210' });
    await waitFor(() => expect(stage.querySelector('image')).toHaveAttribute('href', 'blob:test'));
    // One drawing in the game's layout units, scaled as a whole (0.6 px a unit at most).
    const n = (element: Element, name: string) => Number(element.getAttribute(name));
    const area = stage.querySelector('.ss-name-area')!;
    expect([n(area, 'width'), n(area, 'height')]).toEqual([480, 210]);
    const [, , viewWidth] = stage.getAttribute('viewBox')!.split(' ').map(Number);
    expect(stage).toHaveStyle({ width: `${viewWidth * 0.6}px` });
    // The tags and ability icons at the game's sizes against the area: three tags about 180 wide, 11 apart,
    // the middle one 10 lower, together wider than the area; four icons 76 across, 99 apart; all centred.
    const tags = [...stage.querySelectorAll('.ss-name-tag')];
    const icons = [...stage.querySelectorAll('.ss-name-icon')];
    expect(tags).toHaveLength(3);
    expect(icons).toHaveLength(4);
    const centre = n(area, 'x') + 240;
    expect(tags.map(tag => n(tag, 'width'))).toEqual([180, 180, 180]);
    expect(n(tags[1], 'x') - n(tags[0], 'x')).toBe(191);
    expect(n(tags[0], 'x') + (n(tags[2], 'x') + 180 - n(tags[0], 'x')) / 2).toBe(centre);
    expect(n(tags[0], 'y')).toBe(n(area, 'y') + 210 + 6);
    expect(n(tags[1], 'y') - n(tags[0], 'y')).toBe(10);
    expect(icons.map(icon => n(icon, 'r'))).toEqual([38, 38, 38, 38]);
    expect(n(icons[1], 'cx') - n(icons[0], 'cx')).toBe(99);
    expect((n(icons[0], 'cx') + n(icons[3], 'cx')) / 2).toBe(centre);
    expect(n(icons[0], 'cy') - 38).toBe(n(tags[0], 'y') + 82);
    expect(screen.queryByText(/could not be read/)).not.toBeInTheDocument();
    expect(native.previewExtra).toHaveBeenCalledWith(expect.objectContaining({ source: ROW.source, name_layout: { size: 50, place: 'top_right' } }));
    expect(within(placeGrid()).getByRole('radio', { name: 'Top right' })).toHaveAttribute('aria-checked', 'true');
    expect(writes).toBe(0);
  });

  it('with a larger name area, previews the picture in the project’s area and draws it in the area to drag', async () => {
    native.previewExtra.mockResolvedValue(svgMedia({ ...AREA, area_width: 600, area_height: 300 }));
    native.nameAreaState.mockResolvedValue({ open: true, classes: ['hero_sample'], game: { height: 210, width: 480, bottom: 0, left: 0, read: true }, limits: { height: [140, 320], width: [500, 600], bottom: [-60, 20], left: [0, 120] } });
    render(<Page initial={project({ name_pictures: [{ ...ROW, layout: { mode: 'fill' } }], name_area: { height: 300, width: 600 } })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    const drawing = await screen.findByRole('group', { name: 'Name area 600 × 300' });
    await waitFor(() => expect(native.previewExtra).toHaveBeenCalledWith(expect.objectContaining({ source: ROW.source, name_layout: { mode: 'fill' }, name_area: { height: 300, width: 600 } })));
    await waitFor(() => expect(drawing.querySelector('image')).toHaveAttribute('href', 'blob:test'));
    // The area's own drawing takes the place of the plain one.
    expect(document.querySelector('.ss-name-stage')).toBeNull();
    expect(screen.getByText('2 changes')).toBeInTheDocument();
    expect(writes).toBe(0);
  });

  it('with the name area applied, the Size goes past 100 and grows the area with the picture, to what the game’s box draws', async () => {
    // The picture's own page (Fit's full-size answer) is 832 × 432; the hero's name is 140 high in a box of 600.
    native.previewExtra.mockResolvedValue(svgMedia(AREA));
    const LIMITS = { height: [140, 320], width: [500, 600], bottom: [-60, 20], left: [0, 120] };
    native.nameAreaState.mockResolvedValue({ open: true, classes: ['hero_sample'], game: { height: 140, width: 500, bottom: 0, left: 0, space: 600, read: true }, limits: LIMITS });
    // Until the picture is read, the sentence under Size keeps its place without being seen.
    let read = () => {}; const answer = svgMedia(AREA);
    native.previewExtra.mockImplementation(() => new Promise(resolve => { const before = read; read = () => { before(); resolve(answer); }; }));
    render(<Page initial={project({ name_pictures: [ROW], name_area: { bottom: -40 } })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    const slider = await screen.findByRole('slider', { name: 'Size' });
    await waitFor(() => expect(document.querySelector('.ss-name-size > .hint.waiting')).toHaveAttribute('aria-hidden', 'true'));
    native.previewExtra.mockResolvedValue(answer); await act(async () => read());
    await waitFor(() => expect(slider).toHaveAttribute('max', '223'));
    expect(document.querySelector('.hint.waiting')).toBeNull();
    expect(slider).toHaveValue('100');
    expect(screen.getByText('Past 100% the name area grows with the picture, up to 600 × 312: the largest area the game’s box holds where the area is now. Beside the hero badge the game may squeeze the name a little narrower.')).toBeInTheDocument();
    // To the end: the picture at full size, the area 600 wide in the picture's shape, its place kept, in one step.
    const size = screen.getByRole('textbox', { name: 'Size value' });
    fireEvent.focus(size); fireEvent.change(size, { target: { value: '223%' } }); fireEvent.keyDown(size, { key: 'Enter' });
    expect(writes).toBe(1);
    expect(saved().customization.name_area).toEqual({ height: 312, width: 600, bottom: -40 });
    expect(saved().customization.name_pictures).toEqual([ROW]);
    await waitFor(() => expect(screen.getByRole('slider', { name: 'Size' })).toHaveValue('223'));
    // Halfway: an area between, read back as the same number.
    fireEvent.focus(size); fireEvent.change(size, { target: { value: '150%' } }); fireEvent.keyDown(size, { key: 'Enter' });
    expect(saved().customization.name_area).toEqual({ height: 210, bottom: -40 });
    await waitFor(() => expect(screen.getByRole('slider', { name: 'Size' })).toHaveValue('150'));
    // Back under 100: the game's height and width, the picture smaller inside it; the place stays.
    fireEvent.focus(size); fireEvent.change(size, { target: { value: '80%' } }); fireEvent.keyDown(size, { key: 'Enter' });
    expect(saved().customization.name_area).toEqual({ bottom: -40 });
    expect(saved().customization.name_pictures).toEqual([{ ...ROW, layout: { size: 80 } }]);
    // Fill covers the area: no Size past it, no line.
    fireEvent.click(within(ways()).getByRole('radio', { name: /^Fill/ }));
    expect(screen.queryByText(/Past 100%/)).toBeNull();
  });

  it('says when the hero’s area could not be read from the game’s files', async () => {
    native.previewExtra.mockResolvedValue(svgMedia({ ...AREA, area_width: 500, area_height: 160, area_read: false }));
    render(<Page initial={project({ name_pictures: [ROW] })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    expect(await screen.findByText('The game’s name area for this hero could not be read, so the usual 500 × 160 is used.')).toBeInTheDocument();
    const area = screen.getByRole('img', { name: 'Name area 500 × 160' }).querySelector('.ss-name-area')!;
    expect([area.getAttribute('width'), area.getAttribute('height')]).toEqual(['500', '160']);
  });

  it('offers only As drawn, with its size and place, for a picture the app cannot measure', async () => {
    native.previewExtra.mockResolvedValue(svgMedia({ ...AREA, measurable: false }));
    render(<Page initial={project({ name_pictures: [ROW] })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    expect(await screen.findByText(UNMEASURED_NOTE)).toBeInTheDocument();
    for (const name of [/^Fit/, /^Fill/, /^Stretch/]) expect(within(ways()).getByRole('radio', { name })).toBeDisabled();
    // A Fit that cannot be measured is drawn as it is.
    expect(within(ways()).getByRole('radio', { name: /^As drawn/ })).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByRole('slider', { name: 'Size' })).toBeEnabled();
    expect(within(placeGrid()).getByRole('radio', { name: 'Top' })).toBeEnabled();
    expect(writes).toBe(0);
  });

  it('says that a picture cannot be measured under the name area’s drawing, whose column and the line under Size stand from the start', async () => {
    let answer = (_: unknown) => {};
    native.previewExtra.mockResolvedValue(svgMedia({ ...AREA, measurable: false }));
    native.nameAreaState.mockImplementation(() => new Promise(resolve => { answer = resolve; }));
    render(<Page initial={project({ name_pictures: [ROW] })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    await waitFor(() => expect(within(ways()).getByRole('radio', { name: /^Fit/ })).toBeDisabled());
    const column = document.querySelector('.ss-name-view')!;
    // On its way: the drawing keeps its place, unseen and out of reach, and neither the plain drawing nor the note stands on the card.
    const place = column.querySelector('.ss-area-view.awaited')!; expect(place).toHaveAttribute('aria-hidden', 'true'); expect(place).toHaveAttribute('inert');
    expect(place.querySelector('.ss-area-drawing svg')).not.toBeNull(); const parts = place.querySelectorAll('*').length, enabled = place.querySelectorAll('button:not(:disabled), [tabindex="0"]').length; expect(enabled).toBe(0);
    expect(native.nameAreaState).toHaveBeenCalledOnce();
    expect(document.querySelector('.ss-name-stage')).toBeNull();
    expect(document.querySelector('.ss-name-size > .hint.waiting')).not.toBeNull();
    expect(screen.queryByText(UNMEASURED_NOTE)).toBeNull();
    await act(async () => answer({ open: true, classes: ['hero_sample'], game: { height: 140, width: 500, bottom: 0, left: 0, space: 600, read: true }, limits: { height: [140, 320], width: [500, 600], bottom: [-60, 20], left: [0, 120] } }));
    const note = await within(column as HTMLElement).findByText(UNMEASURED_NOTE);
    // The same parts in the same place, so that it is as high. The note's second place, after the last field, is the one seen in one column.
    expect(column.querySelector('.awaited')).toBeNull(); expect(column.querySelector('.ss-area-view')).not.toHaveAttribute('inert');
    expect(column.querySelectorAll('.ss-area-view *').length - note.querySelectorAll('*').length - 1 - column.querySelectorAll('.ss-area-handle').length - 1).toBe(parts);
    const [, last] = screen.getAllByText(UNMEASURED_NOTE); expect(last.parentElement).toHaveClass('ss-name-last-note'); expect(last.parentElement!.nextElementSibling).toBeNull(); expect(last).not.toHaveAttribute('id');
    expect(within(ways()).getByRole('radio', { name: /^Fit/ })).toHaveAttribute('aria-describedby', note.id);
    expect(writes).toBe(0);
  });

  it('shows a picture saved again under its name when the window comes back, and keeps the one shown otherwise', async () => {
    let stamp: { len: number; modified_ms: number } | null = null, made = 0;
    native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => stamp));
    native.previewExtra.mockImplementation(async () => svgMedia({ ...AREA, measurable: true }));
    const url = vi.spyOn(URL, 'createObjectURL').mockImplementation(() => `blob:name-${++made}`);
    try {
      render(<Page initial={project({ name_pictures: [ROW] })} assets={catalog({ method: 'name_picture' })}/>);
      openBox('Name picture');
      const shown = () => screen.getByAltText('Replacement icon preview').getAttribute('src');
      const before = (await screen.findByAltText('Replacement icon preview')).getAttribute('src');
      const back = async () => { await act(async () => { window.dispatchEvent(new Event('focus')); await new Promise(done => setTimeout(done, 20)); }); };
      // Its time is not known: read again, the same picture.
      native.previewExtra.mockClear(); await back(); expect(native.previewExtra).toHaveBeenCalled(); expect(native.previewExtra.mock.calls.every(([request]) => request.source)).toBe(true); expect(shown()).toBe(before);
      native.previewExtra.mockRejectedValue(new Error('in use')); await back(); expect(shown()).toBe(before);
      native.previewExtra.mockImplementation(async () => svgMedia({ ...AREA, measurable: false })); stamp = { len: 1, modified_ms: 1 }; await back();
      expect(shown()).not.toBe(before); expect(within(ways()).getByRole('radio', { name: /^Fit/ })).toBeDisabled();
      // Its size and time are the same as then: nothing is read.
      native.previewExtra.mockClear(); await back(); expect(native.previewExtra).not.toHaveBeenCalled(); expect(writes).toBe(0);
    } finally { url.mockRestore(); }
  });
  it('keeps the plain drawing and the note on the card when the name area could not be asked for', async () => {
    native.previewExtra.mockResolvedValue(svgMedia({ ...AREA, measurable: false }));
    native.nameAreaState.mockRejectedValue(new Error('none'));
    render(<Page initial={project({ name_pictures: [ROW] })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    expect(await screen.findByText(UNMEASURED_NOTE)).toBeInTheDocument();
    expect(document.querySelector('.ss-name-stage')).not.toBeNull();
    // The place kept for the drawing goes.
    expect(document.querySelector('.ss-name-view')).toBeEmptyDOMElement();
  });

  it('shows a saved Fill as As drawn for a picture the app cannot measure, without rewriting the row', async () => {
    native.previewExtra.mockResolvedValue(svgMedia({ ...AREA, measurable: false }));
    render(<Page initial={project({ name_pictures: [{ ...ROW, layout: { mode: 'fill' } }] })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    expect(await screen.findByText(UNMEASURED_NOTE)).toBeInTheDocument();
    expect(within(ways()).getByRole('radio', { name: /^As drawn/ })).toHaveAttribute('aria-checked', 'true');
    for (const name of [/^Fit/, /^Fill/, /^Stretch/]) expect(within(ways()).getByRole('radio', { name })).toBeDisabled();
    // The way shown is already selected: a click writes nothing, and the saved row stays Fill.
    fireEvent.click(within(ways()).getByRole('radio', { name: /^As drawn/ }));
    expect(writes).toBe(0);
    expect(saved().customization.name_pictures).toEqual([{ ...ROW, layout: { mode: 'fill' } }]);
    expect(screen.queryByText('Preview unavailable')).not.toBeInTheDocument();
  });

  it('sends each different preview once: the replacement, the stage and the small drawings share identical answers', async () => {
    native.previewExtra.mockResolvedValue(svgMedia(AREA));
    render(<Page initial={project({ name_pictures: [ROW] })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    // The replacement's requests (the game's own picture is previewed apart).
    const sent = () => native.previewExtra.mock.calls.filter(([request]) => request.source === ROW.source).map(([request]) => JSON.stringify(request));
    // The default way: the replacement, the stage and Fit are one request; Fill, Stretch and As drawn one each.
    await waitFor(() => expect(sent()).toHaveLength(4));
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)); });
    expect(sent()).toHaveLength(4);
    expect(new Set(sent()).size).toBe(4);
    // A full-size way reuses its small drawing's answer.
    fireEvent.click(within(ways()).getByRole('radio', { name: /^Fill/ }));
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)); });
    expect(new Set(sent()).size).toBe(sent().length);
    expect(writes).toBe(1);
  });

  it('writes nothing for a click on the way, size or place already selected', async () => {
    native.previewExtra.mockResolvedValue(svgMedia(AREA));
    render(<Page initial={project({ name_pictures: [ROW] })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    fireEvent.click(within(ways()).getByRole('radio', { name: /^Fit/ }));
    fireEvent.click(within(placeGrid()).getByRole('radio', { name: 'Middle' }));
    const size = screen.getByRole('textbox', { name: 'Size value' });
    fireEvent.focus(size); fireEvent.change(size, { target: { value: '100%' } }); fireEvent.keyDown(size, { key: 'Enter' });
    const slider = screen.getByRole('slider', { name: 'Size' });
    fireEvent.pointerDown(slider);
    fireEvent.change(slider, { target: { value: '70' } });
    fireEvent.change(slider, { target: { value: '100' } });
    fireEvent.pointerUp(window);
    expect(writes).toBe(0);
    expect(saved().customization.name_pictures).toEqual([ROW]);
  });

  it('keeps the way when another file is chosen, and the row helpers save only what applies', async () => {
    native.previewExtra.mockResolvedValue(svgMedia(AREA));
    render(<Page initial={project({ name_pictures: [{ ...ROW, layout: { mode: 'stretch' } }] })} assets={catalog({ method: 'name_picture' })}/>);
    openBox('Name picture');
    const zone = screen.getByRole('region', { name: 'Name picture' }).querySelector('.extra-dropzone')!;
    zone.dispatchEvent(new CustomEvent('dmb-file-drop', { detail: ['C:\\art\\other.svg'] }));
    await waitFor(() => expect(saved().customization.name_pictures).toEqual([{ ...ROW, source: 'C:\\art\\other.svg', layout: { mode: 'stretch' } }]));
    expect(nameLayout(null)).toEqual({ mode: 'fit', size: 100, place: 'center' });
    expect(savedNameLayout({ mode: 'fit', size: 100, place: 'center' })).toBeUndefined();
    expect(savedNameLayout({ mode: 'fill', size: 40, place: 'top' })).toEqual({ mode: 'fill' });
    expect(savedNameLayout({ mode: 'fit', size: 100, place: 'left' })).toEqual({ place: 'left' });
    expect(savedNameLayout({ mode: 'as_drawn', size: 12, place: 'center' })).toEqual({ mode: 'as_drawn', size: 30 });
    expect(withNameLayout([{ ...ROW, layout: { mode: 'fill' } }], { mode: 'fit', size: 100, place: 'center' })).toEqual([ROW]);
  });
});

describe('Picture names in Chinese', () => {
  afterEach(async () => { await act(() => setLanguage('en')); });
  it('the Select screen heads the roster picture with its Chinese name; Extras → Icons shows and finds the pictures by their Chinese names', async () => {
    await act(() => setLanguage('zh-CN'));
    const { unmount } = render(<Page initial={project()} assets={catalog({ ...VIEW_ONLY })}/>);
    openBox(t('Roster picture'));
    const roster = screen.getByRole('region', { name: t('Roster picture') });
    expect(within(roster).getByRole('heading', { level: 2 })).toHaveTextContent(t('Roster picture'));
    expect(screen.queryByText('Roster picture')).not.toBeInTheDocument();
    await waitFor(() => expect(native.heroTagsState).toHaveBeenCalled());
    unmount();
    render(<ExtrasWorkspace project={project()} update={vi.fn()} disabled={false} fail={vi.fn()} catalog={catalog({ ...VIEW_ONLY })} discover={vi.fn()} openSelectScreen={vi.fn()}/>);
    const library = screen.getByRole('region', { name: t('Icons assets') });
    const card = within(library).getByRole('button', { name: new RegExp(t('Hero card')) });
    const moved = screen.getByRole('note');
    expect(moved.textContent).toContain(`。${t('The ability pictures are there too.')}`);
    expect(card).not.toHaveTextContent('Hero card');
    expect(writes).toBe(0);
  });
});

describe('A picture whose game file a game update changed', () => {
  const MARK = 'Changed by a game update', OLD = 'b'.repeat(64);
  it('is marked for the name picture and kept with one click: only the fingerprint is written', async () => {
    const row = { target: NAME, source: 'C:\\art\\name.svg', original_sha256: OLD, layout: { mode: 'fill' } };
    render(<Page initial={project({ name_pictures: [row] })} assets={catalog({ method: 'name_picture' })}/>);
    expect(box('Name picture')).toHaveTextContent(MARK);
    expect(box('Name picture')).toHaveClass('attention');
    expect(document.querySelector('.studio-action-bar')).toHaveTextContent(`1 change · Name picture ${MARK}`);
    openBox('Name picture');
    expect(writes).toBe(0);
    fireEvent.click(screen.getByRole('button', { name: 'Keep my replacement' }));
    expect(saved().customization.name_pictures).toEqual([{ ...row, original_sha256: 'aa' }]);
    expect(writes).toBe(1);
    expect(box('Name picture')).toHaveTextContent('Replaced');
    await waitFor(() => expect(native.heroTagsState).toHaveBeenCalled());
  });

  it('is marked for the roster picture and the ability pictures, and all ability pictures are kept in one step', async () => {
    const assets = catalog({ method: 'name_picture' });
    for (const entry of assets.icons) entry.original_sha256 = 'aa';
    const pictures = assets.icons.filter(entry => entry.select_screen === 'roster' || entry.select_screen === 'ability');
    const icons = pictures.map(entry => ({ enabled: true, source: 'C:/art/a.png', target: entry.target, original_sha256: OLD, fit: 'cover' }));
    render(<Page initial={project({ icons })} assets={assets}/>);
    expect(box('Roster picture')).toHaveTextContent(MARK);
    expect(box('Ability pictures')).toHaveTextContent('2 of 2 replaced');
    expect(box('Ability pictures')).toHaveAttribute('title', MARK);
    // A marked picture is still replaced: it is counted, named at the foot, and its box asks for a look.
    for (const name of ['Roster picture', 'Ability pictures']) expect(box(name)).toHaveClass('attention');
    expect(document.querySelector('.studio-action-bar')).toHaveTextContent(`3 changes · Roster picture ${MARK} · Ability pictures 2 of 2 replaced`);
    const abilities = document.querySelector('[data-section="abilities"]')!;
    expect(abilities.querySelector('.ss-count')).toHaveTextContent('2 of 2 replaced');
    expect([...abilities.querySelectorAll('.ss-ab-state')].map(state => [state.textContent, state.classList.contains('attention')])).toEqual([[MARK, true], [MARK, true]]);
    openBox('Roster picture');
    fireEvent.click(within(screen.getByRole('region', { name: 'Roster picture' })).getByRole('button', { name: 'Keep my replacement' }));
    const roster = pictures.findIndex(entry => entry.select_screen === 'roster');
    expect(saved().customization.icons).toEqual(icons.map((row, i) => i === roster ? { ...row, original_sha256: 'aa' } : row));
    openBox('Ability pictures');
    fireEvent.click(screen.getByRole('button', { name: 'Keep my 2 replacements' }));
    expect(saved().customization.icons).toEqual(icons.map(row => ({ ...row, original_sha256: 'aa' })));
    expect(writes).toBe(2);
    await waitFor(() => expect(native.heroTagsState).toHaveBeenCalled());
  });
});
