import { readFileSync } from 'node:fs';
import { useState } from 'react';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project } from './models';
import type { ComponentCatalog } from './components/AssetCatalog';
import { ExtrasWorkspace } from './extras/ExtrasPage';
import { clearExtraMediaCache } from './extras/media';
import { itemCatalogFixture, itemsFileAnswers } from './extras/itemFixtures';
import { forgetItemCatalog } from './extras/Items';
import { forgetObjects } from './extras/Objects';
import { hazeObjects } from './extras/objectFixtures';
import { soundCatalog } from './extras/soundFixtures';
import { forgetGoneFiles } from './extras/goneFiles';
import { forgetExtrasTabs } from './extras/extrasTabs';
import { openPageTab } from './helpPlaces';
import { askRow, failedRow, revealRow, type AskedRow } from './askedRow';
import { ROW_TITLE } from './components/errorTitles';
import reference from '../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

// A help button opens a page at the row its message names: the row is chosen, whatever the list was showing.
const native = vi.hoisted(() => ({
  filesGone: vi.fn(), validateAssetPath: vi.fn(), previewExtra: vi.fn(), previewImage: vi.fn(), preview: vi.fn(), fileStamps: vi.fn(),
  itemCatalog: vi.fn(), itemNamesState: vi.fn(), projectItemsState: vi.fn(), checkItemsFile: vi.fn(), abilityObjectCatalog: vi.fn(), abilityObjectFit: vi.fn(), prepareAbilityObject: vi.fn(), openFor: vi.fn(), soundEditPreview: vi.fn(),
}));
vi.mock('./api', async original => ({ ...await original<typeof import('./api')>(), api: native }));
vi.mock('./dialogs', async original => ({ ...await original<typeof import('./dialogs')>(), openFor: native.openFor }));

const HERO = (reference.cases[1].expected as unknown as Project).original_model;
const asset = (target: string) => ({ path: target, target, label: target.split('/').pop()!, supported: true });
const PICTURES = Array.from({ length: 60 }, (_, i) => asset(`panorama/images/heroes/picture_${i}.vtex_c`)), TRAILS = Array.from({ length: 60 }, (_, i) => asset(`particles/hero/trail_${i}.vpcf_c`));
const SOUNDS = soundCatalog.filter(entry => entry.supported && !entry.shared);
const catalog: ComponentCatalog = { hero_path: HERO, icons: PICTURES, audio: soundCatalog, effects: TRAILS, animations: [], variants: [], animation_unavailable: null, warnings: [], materials: [] };
const ITEM_CATALOG = itemCatalogFixture(), ITEMS = ITEM_CATALOG.items, SPIRIT = ITEMS.filter(item => item.category === 'spirit').at(-1)!;
const OBJECTS = hazeObjects().rows.filter(object => object.offered), LAST = OBJECTS.at(-1)!;
const row = (target: string) => ({ enabled: true, source: 'C:/art/own.png', target, allow_shared: true });
const all = { icons: [row(PICTURES[3].target), row(PICTURES[55].target), row('')], audio: SOUNDS.slice(0, 2).map(sound => row(sound.target)), effects: [row(TRAILS[0].target), row(TRAILS[57].target)],
  item_icons: [row(ITEMS[0].target), row(SPIRIT.target)], ability_objects: [OBJECTS[0], LAST].map(object => ({ target: object.target, enabled: true, source: 'C:/art/own.glb', fit: {} })) };
let writes = 0;
const reported = vi.fn();
function Page({ loaded = catalog }: { loaded?: ComponentCatalog | null }) {
  const [project, set] = useState({ ...reference.cases[1].expected, hero_name: 'One', customization: { enabled: true, model_enabled: false, ...all } } as unknown as Project);
  return <ExtrasWorkspace project={project} update={next => { writes++; set(next); }} disabled={false} catalog={loaded} discover={vi.fn()} fail={reported}/>;
}
beforeEach(() => {
  vi.clearAllMocks(); clearExtraMediaCache(); forgetItemCatalog(); forgetObjects(); forgetGoneFiles(); forgetExtrasTabs(); localStorage.clear(); writes = 0;
  native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => false));
  native.previewExtra.mockRejectedValue({ message: 'busy' });
  native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => null));
  native.preview.mockRejectedValue(new Error('No model'));
  native.itemCatalog.mockImplementation(async () => ITEM_CATALOG);
  native.itemNamesState.mockImplementation(async () => ({ found: false, names: {}, languages: [], rows: [], unknown: [] }));
  native.abilityObjectCatalog.mockImplementation(async () => ({ ...hazeObjects(), hero_path: HERO }));
  itemsFileAnswers(native);
});
afterEach(() => { askRow(null); cleanup(); });
/** What a help button does: the tab, then the row of the message. */
const help = (title: string, tab: string, view?: string, row?: AskedRow) => act(async () => { openPageTab('extras', tab, view); askRow(title, row); });
const chosen = (selector: string) => document.querySelector(selector);
const frames = () => act(async () => { for (let i = 0; i < 4; i++) await new Promise(done => requestAnimationFrame(done)); });

describe('The row a message names', () => {
  it.each([
    ['icon', `Icon ${PICTURES[55].target}: This game asset changed.`, 'icons', undefined, '.extras-asset.selected', 'picture 55'],
    ['icon called by its number', 'Icon 2: Add a picture.', 'icons', undefined, '.extras-asset.selected', 'picture 55'],
    ['icon called by the file of the user', 'Icon own.png: Not a picture.', 'icons', undefined, '.extras-asset.selected', 'Unassigned replacement'],
    ['effect file', `Effect ${TRAILS[57].target}: This game asset changed.`, 'effects', 'replace', '.extras-asset.selected', 'trail 57'],
    ['item icon', `Item icon ${SPIRIT.target}: This game asset changed.`, 'items', undefined, '.items-tile.selected', SPIRIT.label],
    ['object', `Object ${LAST.target}: Prepare it again.`, 'objects', undefined, '.objects-row.selected', LAST.file],
  ])('is chosen for an %s', async (_, title, tab, view, selector, words) => {
    render(<Page/>);
    await help(title, tab, view); await frames();
    await waitFor(() => expect(chosen(selector)).toHaveTextContent(words));
    expect(writes).toBe(0);
  });
  it('is chosen for a sound, whatever the list was showing', async () => {
    render(<Page/>);
    fireEvent.click(screen.getByRole('tab', { name: /^Sounds/ }));
    fireEvent.change(screen.getByRole('textbox', { name: /Search/ }), { target: { value: 'no such sound' } });
    expect(document.querySelector('.sounds-row-main')).toBeNull();
    await help(`Sound ${SOUNDS[1].target}: This game asset changed.`, 'audio'); await frames();
    const pressed = await waitFor(() => { const found = chosen('.sounds-row-main[aria-pressed="true"]'); expect(found).not.toBeNull(); return found!; });
    expect(pressed).toBeInTheDocument(); expect(writes).toBe(0);
    expect(within(screen.getByRole('complementary')).getAllByText(new RegExp(SOUNDS[1].target.split('/').pop()!.split('.')[0])).length).toBeGreaterThan(0);
  });
  it('is chosen and brought into sight for an object whose file could not be prepared, though the message names none', async () => {
    const failure = { kind: 'validation', message: "The object's file could not be prepared", details: '' };
    native.prepareAbilityObject.mockImplementation(async () => { throw { ...failure }; }); native.abilityObjectFit.mockRejectedValue({ kind: 'validation', message: 'Not prepared' });
    const first = render(<main><Page/></main>);
    fireEvent.click(screen.getByRole('tab', { name: /^Objects/ })); await frames();
    const rowOf = (file: string) => [...document.querySelectorAll<HTMLElement>('.objects-row')].find(one => one.textContent!.includes(file))!;
    fireEvent.click(rowOf(LAST.file)); await frames();
    native.openFor.mockResolvedValue('C:/art/other.glb');
    fireEvent.click(await screen.findByRole('button', { name: 'Change file…' })); await frames();
    expect(native.prepareAbilityObject.mock.calls[0][1]).toBe(LAST.target);
    // Another object fails after it, with the same message.
    fireEvent.click(rowOf(OBJECTS[0].file)); await frames();
    fireEvent.click(await screen.findByRole('button', { name: 'Change file…' })); await frames();
    const [older, newer] = reported.mock.calls.map(call => failedRow(call[1]));
    expect([older?.name, newer?.name]).toEqual([LAST.target, OBJECTS[0].target]);
    // Another page was opened since: the list starts at its first replaced object.
    first.unmount(); writes = 0; render(<main><Page/></main>);
    const main = document.querySelector('main')!, rect = vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) { const top = this.classList.contains('objects-row') ? 1205 - main.scrollTop : 0; return { top, bottom: top + 40, height: 40 } as DOMRect; });
    Object.defineProperty(main, 'clientHeight', { value: 500 });
    try {
      await help(failure.message, 'objects', undefined, older); await frames();
      await waitFor(() => expect(chosen('.objects-row.selected')).toHaveTextContent(LAST.file)); await frames();
      expect(main.scrollTop).toBeGreaterThanOrEqual(1205 + 40 - 500); expect(main.scrollTop).toBeLessThanOrEqual(1205);
    } finally { rect.mockRestore(); }
    // Another failure leaves the list as it is.
    fireEvent.click(rowOf(OBJECTS[0].file)); await help(failure.message, 'objects'); await frames();
    expect(chosen('.objects-row.selected')).toHaveTextContent(OBJECTS[0].file);
    await help(failure.message, 'objects', undefined, older); await frames(); await help(failure.message, 'objects', undefined, newer); await frames();
    expect(chosen('.objects-row.selected')).toHaveTextContent(OBJECTS[0].file);
    expect(writes).toBe(0);
  });
  it('waits for the list, and gives up once the user does something else', async () => {
    const view = render(<Page loaded={null}/>);
    await help(`Icon ${PICTURES[55].target}: Changed.`, 'icons'); await frames();
    expect(chosen('.extras-asset.selected')).toBeNull();
    view.rerender(<Page/>); await frames();
    expect(chosen('.extras-asset.selected')).toHaveTextContent('picture 55');
    view.rerender(<Page loaded={null}/>);
    await help(`Icon ${PICTURES[3].target}: Changed.`, 'icons');
    fireEvent.pointerDown(document.body);
    view.rerender(<Page/>); await frames();
    expect(chosen('.extras-asset.selected')).toHaveTextContent('picture 55');
  });
  it('leaves the list as it is for a message that names no row, or one the project does not have', async () => {
    render(<Page/>);
    await help('Build failed', 'icons'); await help('Icon panorama/images/heroes/other.vtex_c: Changed.', 'icons'); await frames();
    expect(chosen('.extras-asset.selected')).toBeNull();
  });
});

describe('The messages as the app writes them', () => {
  const rust = (path: string) => readFileSync(`src-tauri/crates/${path}`, 'utf8');
  it('names every kind of row', () => {
    const names = rust('deadlock-components/src/row_names.rs');
    const kinds = /KINDS: \[&str; \d+\] = \[([^\]]+)\]/.exec(names)![1].split(',').map(name => new RegExp(`pub const ${name.trim()}: &str = "(.+)";`).exec(names)![1]);
    expect(kinds).toHaveLength(8);
    for (const kind of kinds) expect(ROW_TITLE.exec(`${kind} a/b.c_d: It changed.`)?.slice(1), kind).toEqual([kind, 'a/b.c_d', 'It changed.']);
  });
  it('names the material of a texture', () => expect(rust('deadlock-pipeline/src/inspect.rs')).toContain('"The texture chosen for {name} ({channel}) cannot be opened: '));
});

describe('Bringing a row into sight', () => {
  /** `main` is 600 px high with a bar of 66 px at its foot; the list in it shows 300 px from y 100. */
  function page(at: number) {
    document.body.innerHTML = '<main class="workspace" style="--studio-foot-h: 66px"><div class="list" style="overflow-y: auto"><button class="row"></button></div></main>';
    const main = document.querySelector('main')!, list = document.querySelector<HTMLElement>('.list')!, row = document.querySelector<HTMLElement>('.row')!;
    main.style.overflowY = 'auto';
    const size = (element: HTMLElement, height: number, full: number) => { Object.defineProperty(element, 'clientHeight', { value: height }); Object.defineProperty(element, 'scrollHeight', { value: full }); };
    size(main, 600, 2000); size(list, 300, 3000);
    const rect = (top: number, height: number) => ({ top, bottom: top + height, height } as DOMRect);
    main.getBoundingClientRect = () => rect(0, 600);
    list.getBoundingClientRect = () => rect(at - main.scrollTop, 300);
    row.getBoundingClientRect = () => rect(at - main.scrollTop + 1000 - list.scrollTop, 50);
    return { main, list, row };
  }
  afterEach(() => { document.body.innerHTML = ''; });
  it('shows the start of what is taller than its list, clear of the strip at the edge of the list', () => {
    const { list, row } = page(100), rect = (height: number) => (() => { const top = 100 + 1000 - list.scrollTop; return { top, bottom: top + height, height } as DOMRect; });
    row.getBoundingClientRect = rect(400); revealRow('.row', true);
    expect(list.scrollTop).toBe(1000);
    list.scrollTop = 0; list.style.setProperty('--part-rest', '40px'); row.getBoundingClientRect = rect(200); revealRow('.row', true);
    expect(list.scrollTop).toBe(1000 + 200 - (300 - 40));
  });
  it('scrolls its own list, and the page only as far as the row needs, above the bar at the foot', () => {
    const near = page(100); revealRow('.row');
    expect(near.list.scrollTop).toBe(750); expect(near.main.scrollTop).toBe(0);
    const far = page(900); revealRow('.row');
    const { top, bottom } = far.row.getBoundingClientRect();
    expect(far.list.scrollTop).toBe(750); expect(top).toBeGreaterThanOrEqual(0); expect(bottom).toBeLessThanOrEqual(600 - 66);
  });
});
