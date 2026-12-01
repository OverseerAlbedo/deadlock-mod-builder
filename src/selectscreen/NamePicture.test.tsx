import { useRef, useState } from 'react';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project } from '../models';
import type { CatalogEntry, ComponentCatalog } from '../components/AssetCatalog';
import { ExtrasWorkspace } from '../extras/ExtrasPage';
import { assetItems, assetLabel, iconGroups, searchText } from '../extras/models';
import { namePictureCounts, namePictureRow, pausedNamePictures, withNamePictureRows } from '../extras/namePicture';
import { includedExtras } from '../build/includedExtras';
import { SelectScreenPage } from './SelectScreenPage';
import { forgetHeroTagStates } from './HeroTagsEditor';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native = vi.hoisted(() => ({ motionCatalog: vi.fn(), validateAssetPath: vi.fn(), previewExtra: vi.fn(), heroTagsState: vi.fn() }));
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
  icon('panorama/images/hud/abilities/sample_second_psd.vtex_c', { label: 'Second Move', picture: { group: 'ability', slot: 2, order: 2, place: 'Ability 2 in the ability bar' } }),
  icon('panorama/images/hud/abilities/sample_first_psd.vtex_c', { label: 'Opening Move', picture: { group: 'ability', slot: 1, order: 1, place: 'Ability 1 in the ability bar' } }),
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

beforeEach(() => {
  vi.clearAllMocks(); forgetHeroTagStates(); writes = 0;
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

  it('Extras → Icons shows the groups with their headings and where each picture shows', () => {
    render(<ExtrasWorkspace project={project()} update={vi.fn()} disabled={false} fail={vi.fn()} catalog={catalog({ ...VIEW_ONLY })} discover={vi.fn()} openSelectScreen={vi.fn()}/>);
    const library = screen.getByRole('region', { name: 'Icons assets' });
    expect(within(library).getAllByRole('heading', { level: 3 }).map(h => h.textContent)).toEqual(['Sample’s pictures', 'Abilities', 'Weapon', 'Other pictures']);
    const abilities = within(library).getByRole('region', { name: 'Abilities' });
    expect(within(abilities).getAllByRole('listitem').map(li => li.querySelector('strong')!.textContent)).toEqual(['Opening Move', 'Second Move']);
    expect(within(abilities).getByRole('button', { name: /Opening Move/ })).toHaveTextContent('Ability 1 in the ability bar');
    // Switched off: both name pictures stay listed, view only; only the roster picture moved.
    expect(within(library).getAllByRole('button', { name: /^Name picture/ })[0]).toHaveTextContent('View only');
    expect(screen.getByRole('note')).toHaveTextContent('Sample’s roster picture (Roster picture) is on the Select screen page');
    fireEvent.change(screen.getByLabelText('Search icons'), { target: { value: 'sample_second' } });
    expect(within(library).getAllByRole('listitem')).toHaveLength(1);
    fireEvent.click(within(library).getByRole('button', { name: /Second Move/ }));
    expect(screen.getByText('Where the game shows it').parentElement).toHaveTextContent('Ability 2 in the ability bar');
  });

  it('moves both name pictures to the Select screen page only when Rust offers the English one', () => {
    render(<ExtrasWorkspace project={project()} update={vi.fn()} disabled={false} fail={vi.fn()} catalog={catalog({ method: 'name_picture' })} discover={vi.fn()} openSelectScreen={vi.fn()}/>);
    const library = screen.getByRole('region', { name: 'Icons assets' });
    expect(within(library).queryByRole('button', { name: /Name picture/ })).not.toBeInTheDocument();
    expect(screen.getByRole('tab', { name: /Icons/ })).toHaveTextContent('Icons5');
    expect(screen.getByRole('note')).toHaveTextContent('Sample’s roster picture and name picture are on the Select screen page');
  });
});

describe('Name picture', () => {
  it('stays as the game’s, without an editor, while the backend does not offer it', async () => {
    render(<Page initial={project()} assets={catalog({ ...VIEW_ONLY })}/>);
    const name = screen.getByRole('region', { name: 'Name picture' });
    expect(name).toHaveTextContent('Cannot be replaced yet');
    expect(within(name).queryByRole('button', { name: /Choose file/ })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Name picture · the lettering/ })).toHaveTextContent('cannot be replaced yet');
    await waitFor(() => expect(native.heroTagsState).toHaveBeenCalled());
    expect(writes).toBe(0);
  });

  it('offers a project that holds a row anyway its removal while switched off', () => {
    const row = { target: NAME, source: 'C:\\art\\name.svg' };
    render(<Page initial={project({ name_pictures: [row] })} assets={catalog({ ...VIEW_ONLY })}/>);
    fireEvent.click(screen.getByRole('button', { name: 'Remove it' }));
    expect(saved().customization.name_pictures).toBeUndefined();
  });

  it('is replaced with an SVG when offered: one step per choice, nothing on open', async () => {
    render(<Page initial={project()} assets={catalog({ method: 'name_picture' })}/>);
    const name = screen.getByRole('region', { name: 'Name picture' });
    expect(name).not.toHaveTextContent('Cannot be replaced yet');
    expect(name).toHaveTextContent('400 × 100');
    expect(writes).toBe(0);
    const zone = name.querySelector('.extra-dropzone')!;
    expect(zone).toHaveAttribute('data-native-drop', 'vector_picture');
    zone.dispatchEvent(new CustomEvent('dmb-file-drop', { detail: ['C:\\art\\name.svg'] }));
    await waitFor(() => expect(saved().customization.name_pictures).toEqual([{ target: NAME, source: 'C:\\art\\name.svg', original_sha256: 'aa' }]));
    expect(native.validateAssetPath).toHaveBeenCalledWith('C:\\art\\name.svg', 'vector_picture');
    expect(writes).toBe(1);
    expect(screen.getByRole('button', { name: /Name picture · the lettering/ })).toHaveTextContent('Replaced');
    await waitFor(() => expect(native.previewExtra).toHaveBeenCalledWith(expect.objectContaining({ target: NAME, kind: 'icons', source: 'C:\\art\\name.svg' })));
    fireEvent.click(within(name).getByRole('checkbox', { name: /Include in build/ }));
    expect(saved().customization.name_pictures).toEqual([{ target: NAME, enabled: false, source: 'C:\\art\\name.svg', original_sha256: 'aa' }]);
    fireEvent.click(within(name).getByRole('button', { name: /Remove replacement/ }));
    expect(saved().customization.name_pictures).toBeUndefined();
    expect(writes).toBe(3);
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
