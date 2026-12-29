// The fields of a gun, prop or garment file say that the file is gone, from one question about the disk.
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project } from '../models';
import { forgetGoneFiles } from '../extras/goneFiles';
const native = vi.hoisted(() => ({ filesGone: vi.fn(), validateAssetPath: vi.fn(), openFor: vi.fn(), preparationResume: vi.fn(), preparationInspect: vi.fn(), preparationSuggest: vi.fn(), preparationReview: vi.fn(), preparationWeaponPreview: vi.fn(), preparationHandoffCheck: vi.fn(), heroProportions: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api: native }));
vi.mock('../dialogs', async original => ({ ...await original<typeof import('../dialogs')>(), openFor: native.openFor }));
import { ProjectOverview } from './ProjectOverview';
import { openPhysicsTab, PhysicsPage } from './CustomizationPages';
import { Equipment } from './Equipment';
import { Appearance } from './Appearance';
import { PreparationPage } from '../preparation/PreparationPage';
import { inspected, reviewedProject } from '../build/testFixtures';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';

const WORD = 'File not found', FILE = 'C:\\art\\part.glb';
let gone = true;
beforeEach(() => {
  vi.clearAllMocks(); forgetGoneFiles(); gone = true;
  native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => gone));
  native.validateAssetPath.mockImplementation(async (path: string) => path);
  native.preparationHandoffCheck.mockResolvedValue({ state: 'passes' });
  native.heroProportions.mockResolvedValue(null);
  native.preparationReview.mockResolvedValue([]);
  native.preparationWeaponPreview.mockReturnValue(new Promise(() => undefined));
});
afterEach(cleanup);
const project = (changes: Partial<Project>) => ({ ...reviewedProject, ...changes }) as Project;
const settle = () => act(async () => {});
const field = () => [...document.querySelectorAll<HTMLElement>('.selected-file')].find(row => row.textContent!.includes('part.glb'))!;
const overview = { report: inspected, fresh: true, disabled: false, selectHero: vi.fn(), fail: vi.fn(), go: vi.fn(), openHelp: vi.fn(), loadOutfit: vi.fn(), saveOutfit: vi.fn(), chooseModel: vi.fn() };
const page = { disabled: false, fail: vi.fn(), summary: null };
function Kept({ start, draw }: { start: Project; draw: (project: Project, update: (next: Project) => void) => React.ReactElement }) { const [now, set] = useState(start); return draw(now, set); }
const places: [string, Project, (project: Project, update: (next: Project) => void) => React.ReactElement][] = [
  ['the gun on Character & model', project({ preparation_source: 'C:\\art\\model.blend', preparation_options: { weapon_source: FILE } as never }), (now, update) => <ProjectOverview {...overview} update={update} document={{ path: null, project: now }}/>],
  ['the added garment', project({ customization: { enabled: true, clothing: { enabled: true, source: FILE } } as never }), (now, update) => <PhysicsPage {...page} project={now} update={update}/>],
  ['an attached prop', project({ customization: { enabled: true, equipment: { enabled: true, props: [{ enabled: true, source: FILE, bone: 'hand' }] } } as never }), (now, update) => <Equipment {...page} project={now} update={update}/>],
];
it.each(places)('says so of %s until the file is back, and asks once', async (_, start, draw) => {
  render(<Kept start={start} draw={draw}/>);
  await waitFor(() => expect(field()).toHaveTextContent(WORD));
  expect(native.filesGone.mock.calls).toEqual([[[FILE]]]);
  gone = false;
  fireEvent.focus(window);
  await settle();
  expect(field()).not.toHaveTextContent(WORD);
  expect(native.filesGone).toHaveBeenCalledTimes(2);
});
it('marks the box of Accessories & props and the bar for a used prop, and keeps the count', async () => {
  const start = places[2][1], drawn = (now: Project) => <Appearance document={{ path: null, project: now }} summary={null} choose={vi.fn()} analyze={vi.fn()} busy={false} drag={null} update={vi.fn()} fail={vi.fn()} preview={null} loadPreview={vi.fn()} importPackage={vi.fn()} analyzeMaterials={vi.fn()}/>;
  render(drawn(start));
  const box = screen.getByRole('tab', { name: /^Accessories & props/ }), bar = document.querySelector('.studio-action-bar')!;
  await waitFor(() => expect(box).toHaveClass('attention'));
  expect(box).toHaveTextContent('1 change');
  expect(box).toHaveAttribute('title', WORD);
  expect(bar).toHaveClass('attention');
  expect(bar).toHaveTextContent(WORD);
  gone = false;
  fireEvent.focus(window);
  await settle();
  expect(box).toHaveClass('changed');
  expect(bar).not.toHaveTextContent(WORD);
});
it('marks a reviewed material whose texture file is gone in its row, its field, the box and the bar, and counts nothing more to review', async () => {
  const MAT = 'materials/coat.vmat', TEX = 'C:\\art\\part.glb';
  const start = project({ materials: { [MAT]: { mode: 'generate', confirmed: true, textures: { color: TEX } } } as never });
  render(<Appearance document={{ path: null, project: start }} summary={null} choose={vi.fn()} analyze={vi.fn()} busy={false} drag={null} update={vi.fn()} fail={vi.fn()} preview={null} loadPreview={vi.fn()} importPackage={vi.fn()} analyzeMaterials={vi.fn()}/>);
  const box = screen.getByRole('tab', { name: /^Materials/ }), status = () => document.querySelector('.material-list .material-status')!;
  await waitFor(() => expect(status()).toHaveTextContent(WORD));
  expect(status()).toHaveClass('attention');
  expect(box).toHaveClass('attention');
  expect(box).toHaveTextContent(WORD);
  expect(field()).toHaveTextContent(WORD);
  expect(document.querySelector('.studio-action-bar')).toHaveTextContent(WORD);
  gone = false;
  fireEvent.focus(window);
  await settle();
  expect(status()).toHaveTextContent('Reviewed');
  expect(box).toHaveTextContent('reviewed');
  expect(box).toHaveClass('ok');
});
describe('The field of a material’s missing file', () => {
  const COAT = 'materials/coat.vmat', SKIN = 'materials/skin.vmat', LOST = 'C:\\art\\glow.png';
  const start = project({ materials: { [COAT]: { mode: 'generate', confirmed: true, textures: { color: 'C:\\art\\coat.png' } }, [SKIN]: { mode: 'generate', confirmed: true, textures: { color: 'C:\\art\\skin.png', emission: LOST } } } as never });
  const drawn = () => act(async () => { for (let i = 0; i < 4; i++) await new Promise(done => requestAnimationFrame(done)); });
  let main: HTMLElement;
  // A page of 900 with a bar of 100 at its foot; the field stands at 1100 and is 60 high.
  const open = () => {
    render(<main><Kept start={start} draw={(now, update) => <Appearance document={{ path: null, project: now }} summary={null} choose={vi.fn()} analyze={vi.fn()} busy={false} drag={null} update={update} fail={vi.fn()} preview={null} loadPreview={vi.fn()} importPackage={vi.fn()} analyzeMaterials={vi.fn()}/>}/></main>);
    main = document.querySelector('main')!;
    Object.defineProperty(main, 'clientHeight', { value: 900 }); main.style.setProperty('--studio-foot-h', '100px');
  };
  const choose = (name: string) => { const row = within(document.querySelector<HTMLElement>('.material-list')!).getByRole('button', { name: new RegExp(name) }); fireEvent.pointerDown(row); fireEvent.click(row); };
  const inSight = 1100 + 60 - 800;
  beforeEach(() => {
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map(path => gone && path === LOST));
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) { const field = this.matches('.material-channel') && this.textContent!.includes('glow.png') && !this.closest('[hidden]'); return { top: field ? 1100 - main.scrollTop : 0, height: field ? 60 : 0 } as DOMRect; });
  });
  afterEach(() => vi.restoreAllMocks());
  it('comes above the bar at the foot when the material is chosen, moved no further than needed', async () => {
    open(); await drawn();
    expect(main.scrollTop).toBe(0);
    choose('skin.vmat'); await drawn();
    expect(document.querySelector<HTMLDetailsElement>('.material-more-images')!.open).toBe(true);
    expect(main.scrollTop).toBe(inSight);
    // A material whose files are there moves nothing.
    main.scrollTop = 40; choose('coat.vmat'); await drawn();
    expect(main.scrollTop).toBe(40);
  });
  it('comes into sight when the file is found missing while the material is open, and not while the user is elsewhere on the page', async () => {
    gone = false; open(); choose('skin.vmat'); await drawn();
    expect(main.scrollTop).toBe(0);
    gone = true; fireEvent.focus(window); await drawn();
    expect(main.scrollTop).toBe(inSight);
    gone = false; fireEvent.focus(window); await drawn(); main.scrollTop = 0;
    fireEvent.pointerDown(screen.getByLabelText('Search materials'));
    gone = true; fireEvent.focus(window); await drawn();
    expect(screen.getAllByText(WORD).length).toBeGreaterThan(0);
    expect(main.scrollTop).toBe(0);
  });
  it('waits while another box of the page or of the material is open', async () => {
    open(); choose('skin.vmat'); fireEvent.click(screen.getByRole('tab', { name: /^Surface/ })); await drawn();
    main.scrollTop = 0; await drawn();
    expect(main.scrollTop).toBe(0);
    fireEvent.click(screen.getByRole('tab', { name: /^Images/ })); await drawn();
    expect(main.scrollTop).toBe(inSight);
    fireEvent.click(screen.getByRole('tab', { name: /^Accessories & props/ })); main.scrollTop = 0; await drawn();
    expect(main.scrollTop).toBe(0);
    fireEvent.click(screen.getByRole('tab', { name: /^Materials/ })); await drawn();
    expect(main.scrollTop).toBe(inSight);
  });
});
it('marks the box of the garment’s tab and its closed heading', async () => {
  const [, start, draw] = places[1];
  render(<Kept start={start} draw={draw}/>);
  const box = screen.getByRole('tab', { name: /^Tested cloth setup/ });
  await waitFor(() => expect(box).toHaveClass('attention'));
  expect(box).toHaveTextContent(WORD);
  expect(document.querySelector('#added-garment > summary > small')).toHaveClass('attention');
  const bar = document.querySelector<HTMLElement>('.studio-action-bar')!;
  expect(bar).toHaveClass('attention');
  expect(bar).toHaveTextContent(`${WORD}The added garment’s file is not where it was`);
  fireEvent.click(within(bar).getByRole('button', { name: 'Open the added garment' }));
  await waitFor(() => expect(document.querySelector<HTMLDetailsElement>('#added-garment')!.open).toBe(true));
  // The tested cloth model's own line is another thing.
  expect(document.querySelector('.physics-cloth-values')).not.toHaveTextContent(WORD);
  gone = false;
  fireEvent.focus(window);
  await settle();
  expect(box).not.toHaveClass('attention');
  expect(bar).not.toHaveTextContent(WORD);
  expect(within(bar).queryByRole('button', { name: 'Open the added garment' })).toBeNull();
  expect(document.querySelector('#added-garment > summary > small')).not.toHaveClass('attention');
});
it('opens the garment’s section when it is asked for, also on the page as it is', async () => {
  const [, start, draw] = places[1], frames = () => act(async () => { await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))); await new Promise(done => requestAnimationFrame(done)); });
  openPhysicsTab('cloth', 'garment');
  render(<Kept start={start} draw={draw}/>);
  await frames();
  const section = document.querySelector<HTMLDetailsElement>('#added-garment')!, box = screen.getByRole('tab', { name: /^Tested cloth setup/ });
  expect(box).toHaveAttribute('aria-selected', 'true');
  expect(section.open).toBe(true);
  section.open = false;
  act(() => openPhysicsTab('cloth'));
  await frames();
  expect(section.open).toBe(false);
  act(() => openPhysicsTab('cloth', 'garment'));
  await frames();
  expect(section.open).toBe(true);
});
it('says nothing of a prop that is left out, nor where the question fails', async () => {
  render(<Equipment {...page} update={vi.fn()} project={project({ customization: { enabled: true, equipment: { enabled: true, props: [{ enabled: false, source: FILE }] } } as never })}/>);
  await settle();
  expect(field()).not.toHaveTextContent(WORD);
  cleanup();
  native.filesGone.mockRejectedValue(new Error('busy'));
  render(<Equipment {...page} update={vi.fn()} project={places[2][1]}/>);
  await settle();
  expect(field()).not.toHaveTextContent(WORD);
});
it('takes the word away when the same file is chosen again', async () => {
  const [, start, draw] = places[2];
  render(<Kept start={start} draw={draw}/>);
  await waitFor(() => expect(field()).toHaveTextContent(WORD));
  native.openFor.mockResolvedValue(FILE);
  fireEvent.click(screen.getByRole('button', { name: 'Browse Prop model 1' }));
  await settle();
  expect(field()).not.toHaveTextContent(WORD);
});
it('says in the bar of Prepare model that the gun file is gone before anything is prepared, and offers to choose it', async () => {
  const { analysis, start } = checkedModel();
  native.preparationInspect.mockResolvedValue(analysis);
  render(<PreparationPage active project={{ ...start, dmx: '', preparation_report: '' }} update={vi.fn()} busy={false} operate={async (_, task) => task()}/>);
  fireEvent.click(await screen.findByRole('button', { name: 'Load and check only' }));
  await screen.findByRole('tab', { name: /Gun/ });
  await settle();
  const bar = () => document.querySelector('.studio-action-bar')!;
  await waitFor(() => expect(bar()).toHaveTextContent(WORD));
  expect(bar()).toHaveClass('attention');
  expect(bar()).toHaveTextContent('Your gun file is not where it was. Choose it again first.');
  expect(screen.queryByRole('button', { name: 'Prepare model' })).toBeNull();
  native.openFor.mockResolvedValue(null);
  fireEvent.click(screen.getByRole('button', { name: 'Choose the gun file' }));
  await waitFor(() => expect(native.openFor).toHaveBeenCalledWith('gun-file', expect.anything()));
  gone = false;
  fireEvent.focus(window);
  await settle();
  expect(bar()).toHaveTextContent('Ready to prepare');
  expect(screen.getByRole('button', { name: 'Prepare model' })).toBeInTheDocument();
});
function checkedModel() {
  const fixture = sourceFixture, analysis = { source: 'C:\\source.blend', source_original: 'C:\\source.blend', source_sha256: 'a'.repeat(64), target_model: 'models/heroes/test.vmdl', target_sha256: 'b'.repeat(64), analysis: { ...fixture.inspection, weapons: [] }, target: fixture.target, target_skeleton: fixture.skeleton, target_scale_audit: fixture.scale_audit,
    suggestions: fixture.cases[1].expected, rotation: [0, 0, 0], geometry_customization: { props: [], face: null }, clothing: null };
  native.preparationSuggest.mockResolvedValue(analysis.suggestions);
  // A gun file that the check has not read yet makes the page check again by itself after a moment.
  native.preparationInspect.mockResolvedValue(analysis);
  const start = project({ original_model: analysis.target_model, preparation_source: analysis.source_original, preparation_report: 'C:\\old.json', dmx: 'C:\\old.dmx', model_input_mode: 'rigged_humanoid', preparation_options: { weapon_source: FILE } as never });
  return { analysis, start };
}
it('marks the Gun box and its field on Prepare model, not while the page is hidden', async () => {
  const { analysis, start } = checkedModel();
  native.preparationResume.mockResolvedValue({ analysis, result: { dmx: 'C:\\old.dmx', blend: 'C:\\old.blend', report: 'C:\\old.json', textures: '', target_model: analysis.target_model, warnings: [] } });
  const drawn = (active: boolean) => <PreparationPage active={active} project={start} update={vi.fn()} busy={false} operate={async (_, task) => task()}/>;
  const view = render(drawn(false));
  await settle();
  expect(native.filesGone).not.toHaveBeenCalled();
  view.rerender(drawn(true));
  fireEvent.click(await screen.findByRole('button', { name: 'Reopen the last preparation' }));
  const gun = await screen.findByRole('tab', { name: /Gun/ });
  await waitFor(() => expect(gun).toHaveClass('attention'));
  expect(gun).toHaveTextContent(WORD);
  fireEvent.click(gun);
  expect(field()).toHaveTextContent(WORD);
  gone = false;
  fireEvent.focus(window);
  await settle();
  expect(gun).not.toHaveTextContent(WORD);
  expect(field()).not.toHaveTextContent(WORD);
});
