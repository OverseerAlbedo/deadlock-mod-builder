import { readFileSync } from 'node:fs';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project, Settings } from './models';
import { PassingMessage } from './components/PassingMessage';

// What a page keeps and what it does not: an analysis stays current over a save, a page opens at its top, and the passing message leaves the foot bar free.
const mocks = vi.hoisted(() => ({
  analyzeMaterials:vi.fn(),preparationHandoffCheck:vi.fn(),sessionRecovery:vi.fn(),dismissRecovery:vi.fn(),restoreAutosave:vi.fn(),autosaveProject:vi.fn(),clearAutosaves:vi.fn(),testSetup:vi.fn(),prebuildWarnings:vi.fn(),checkSettingFields:vi.fn(),heroProportions:vi.fn(),operationDurations:vi.fn(),buildProject:vi.fn(),inspectProject:vi.fn(),installProject:vi.fn(),detectSettings:vi.fn(),setupStatus:vi.fn(),settings:vi.fn(),saveSettings:vi.fn(),newProject:vi.fn(),saveProject:vi.fn(),cancel:vi.fn(),latestTimings:vi.fn(),logs:vi.fn(),vpkSlots:vi.fn(),
  open:vi.fn(),save:vi.fn(),ask:vi.fn(),
}));
vi.mock('./api', async original => ({...await original<typeof import('./api')>(),isDesktop:() => true,api:mocks}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open:mocks.open,save:mocks.save,ask:mocks.ask}));
vi.mock('@tauri-apps/api/event', () => ({listen:vi.fn(async () => vi.fn())}));
vi.mock('@tauri-apps/api/window', () => ({getCurrentWindow:() => ({onDragDropEvent:async () => vi.fn(),onCloseRequested:async () => vi.fn(),destroy:vi.fn()})}));
import { App } from './App';
import { inspected, reviewedProject } from './build/testFixtures';

const settings = {workspace:'', deadlock:'', pak:'', source2viewer:''} as unknown as Settings;
const FOUND = {color:['D:\\own\\skin.png', 'D:\\own\\skin2.png']};
const MATERIAL = Object.keys(reviewedProject.materials)[0] ?? 'materials/own.vmat';
// A material as the native side writes it: its own keys in one order, a list of pictures only when it has one, and then what it knows no key for.
const found = (candidates?: object) => ({preset:'generic', textures:{color:''}, color:[0.5,0.5,0.5], confirmed:true, mode:'generate', roughness:null, metalness:null, existing:false, ambiguous:['color'], ...(candidates ? {candidates} : {}), source_material_name:'skin'});
// Analyze lists the pictures it found for a material; saving gives the project back without that list, and names the model's folder again.
const analyzed = {...structuredClone(reviewedProject), materials:{...structuredClone(reviewedProject.materials), [MATERIAL]:found(FOUND)}} as unknown as Project;
const asSaved = (project: Project) => ({...project, source_root:'D:\\own', materials:Object.fromEntries(Object.entries(project.materials).map(([name, {candidates: _found, ...value}]) => [name, value]))}) as unknown as Project;
beforeEach(() => {
  for (const mock of Object.values(mocks)) mock.mockReset();
  localStorage.clear(); localStorage.setItem('dmb.setupGuideSeen', '1'); localStorage.setItem('dmb.uiMode', 'expert');
  mocks.newProject.mockResolvedValue({path:'D:\\own\\mine.dmb.json', project:structuredClone(reviewedProject)});
  mocks.settings.mockResolvedValue(settings); mocks.logs.mockResolvedValue([]); mocks.latestTimings.mockResolvedValue(null);
  mocks.inspectProject.mockResolvedValue({project:analyzed, report:inspected});
  // What is written has no such list, whatever the page holds.
  mocks.saveProject.mockImplementation(async (path: string, project: Project) => ({path, project:asSaved(project)}));
});
afterEach(() => cleanup());
const settle = () => act(async () => { for (let i = 0; i < 12; i++) await Promise.resolve(); });
const nav = (name: string) => fireEvent.click(within(screen.getByRole('navigation', {name:'Main navigation'})).getByRole('button', {name}));
const save = async (times: number) => { fireEvent.click(within(document.querySelector<HTMLElement>('header.topbar')!).getByRole('button', {name:'Save'})); await waitFor(() => expect(mocks.saveProject).toHaveBeenCalledTimes(times)); await settle(); };
const workspace = () => document.querySelector<HTMLElement>('.workspace')!;
async function start() {
  render(<App/>); await screen.findByLabelText('Project name');
  nav('Build & install'); fireEvent.click(await screen.findByRole('button', {name:/^(Re-a|A)nalyze project$/}));
  await waitFor(() => expect(mocks.inspectProject).toHaveBeenCalled()); await settle();
}

it('an analysis stays current when the project is only saved, and not when it changed', async () => {
  await start(); nav('Mesh mapping');
  const status = () => document.querySelector('.mapping-status')!.textContent;
  expect(status()).toMatch(/^Analysis is current/);
  await save(1);
  expect(status()).toMatch(/^Analysis is current/);
  await save(2);
  expect(status()).toMatch(/^Analysis is current/);
  // Saving that finds a picture at another place changed what was analyzed.
  mocks.saveProject.mockImplementation(async (path: string, project: Project) => ({path, project:{...asSaved(project), textures:'D:\\moved'}}));
  await save(3);
  expect(status()).toMatch(/^Changed since the last analysis/);
});
it('every page opens at its top, whichever button leads to it', async () => {
  await start();
  for (const [from, button, to] of [['Mesh mapping', /^Analyze and continue|^Continue to Physics/, 'page-physics'], ['Physics & preview', /^Continue to|^Open Build & install|^Next/, 'page-build'], ['Motion', null, 'page-motion']] as const) {
    const link = button ? null : within(screen.getByRole('navigation', {name:'Main navigation'})).getByRole('button', {name:from});
    if (button) { nav(from); await settle(); }
    workspace().scrollTop = 700;
    if (button) { const own = [...document.querySelectorAll<HTMLButtonElement>('.studio-action-bar button')].filter(item => !item.closest('[hidden]') && button.test(item.textContent!.trim())); expect(own.length, from).toBeGreaterThan(0); fireEvent.click(own.at(-1)!); }
    else fireEvent.click(link!);
    await waitFor(() => expect(workspace()).toHaveClass(to));
    expect(workspace().scrollTop, to).toBe(0);
  }
});
const analyzeMaterials = async (times: number) => { nav('Appearance & weapons'); fireEvent.click(await screen.findByRole('button', {name:'Analyze materials'})); await waitFor(() => expect(mocks.analyzeMaterials).toHaveBeenCalledTimes(times)); await settle(); };
const candidates = () => [...(screen.queryByLabelText<HTMLSelectElement>(/^Base color candidates$/)?.options ?? [])].map(option => option.value).filter(value => /skin/.test(value));
const unsaved = () => screen.queryByLabelText('Unsaved project changes');
it('the pictures found for a material are still offered after a save, and the project is not unsaved for it', async () => {
  await start(); nav('Appearance & weapons'); await settle();
  expect(candidates()).toEqual(['D:\\own\\skin.png', 'D:\\own\\skin2.png']);
  for (const times of [1, 2]) {
    await save(times);
    expect(candidates(), `save ${times}`).toEqual(['D:\\own\\skin.png', 'D:\\own\\skin2.png']);
    expect(unsaved()).toBeNull();
  }
});
it('a build keeps the pictures found and the analysis too', async () => {
  mocks.prebuildWarnings.mockResolvedValue([]); mocks.preparationHandoffCheck.mockResolvedValue({state:'passes'});
  mocks.buildProject.mockImplementation(async (project: Project) => ({project:asSaved(project), path:'D:\\own\\mine.dmb.json', result:{compiled:true, vpk:'D:\\out\\pak05_dir.vpk', installed:null, manifest:null, prepared:null}}));
  await start();
  await waitFor(() => expect(screen.getByRole('button', {name:'Build mod'})).toBeEnabled());
  fireEvent.click(screen.getByRole('button', {name:'Build mod'})); await waitFor(() => expect(mocks.buildProject).toHaveBeenCalled()); await settle();
  expect(unsaved()).toBeNull();
  nav('Mesh mapping'); expect(document.querySelector('.mapping-status')!.textContent).toMatch(/^Analysis is current/);
  nav('Appearance & weapons'); await settle(); expect(candidates()).toHaveLength(2);
});
it('the pictures found are not kept where the save changed the folder they come from', async () => {
  await start(); nav('Appearance & weapons'); await settle();
  mocks.saveProject.mockImplementation(async (path: string, project: Project) => ({path, project:{...asSaved(project), textures:'D:\\moved'}}));
  await save(1);
  expect(candidates()).toEqual([]);
});
it('the analysis stays current when the materials are analyzed after a save and nothing else is found', async () => {
  // Analyze materials lists the pictures it finds, as Analyze project does.
  mocks.analyzeMaterials.mockImplementation(async (project: Project) => ({...project, materials:{...project.materials, [MATERIAL]:found(FOUND)}}));
  await start(); await save(1);
  const status = () => { nav('Mesh mapping'); return document.querySelector('.mapping-status')!.textContent; };
  for (const times of [1, 2]) {
    await analyzeMaterials(times);
    expect(status(), `analysis ${times}`).toMatch(/^Analysis is current/);
    expect(unsaved()).toBeNull();
    await save(times + 1);
    expect(status(), `save ${times}`).toMatch(/^Analysis is current/);
  }
});
it('the analysis stays current in whatever order the entries of the project come back', async () => {
  const turned = (value: unknown): unknown => Array.isArray(value) ? value.map(turned) : value && typeof value === 'object' ? Object.fromEntries(Object.entries(value).reverse().map(([key, one]) => [key, turned(one)])) : value;
  mocks.saveProject.mockImplementation(async (path: string, project: Project) => ({path, project:turned(asSaved(project))}));
  mocks.analyzeMaterials.mockImplementation(async (project: Project) => turned({...project, materials:{...project.materials, [MATERIAL]:found(FOUND)}}));
  await start();
  const status = () => { nav('Mesh mapping'); return document.querySelector('.mapping-status')!.textContent; };
  await analyzeMaterials(1); expect(status(), 'analyzed').toMatch(/^Analysis is current/);
  await save(1); expect(status(), 'saved').toMatch(/^Analysis is current/);
  await save(2); expect(status(), 'saved again').toMatch(/^Analysis is current/);
  // A value that is another one still counts.
  mocks.analyzeMaterials.mockImplementation(async (project: Project) => turned({...project, materials:{...project.materials, [MATERIAL]:{...found(FOUND), roughness:0.4}}}));
  await analyzeMaterials(2); expect(status(), 'changed').toMatch(/^Changed since the last analysis/);
});
describe('The passing message', () => {
  const frame = () => act(async () => { await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))); });
  /** The foot bar of the page: where its top and its bottom are in a window of 768 px. */
  const barAt = (bar: HTMLElement, top: number, bottom: number) => { bar.getClientRects = () => [{}] as unknown as DOMRectList; bar.getBoundingClientRect = () => ({top, bottom, height:bottom - top}) as DOMRect; };
  const page = (bar: string) => { document.querySelector('.probe')?.remove(); const area = document.createElement('main'); area.className = 'workspace probe'; area.innerHTML = bar; document.body.append(area); return area.querySelector<HTMLElement>('footer')!; };
  const BAR = '<footer class="studio-action-bar at-foot"></footer>';
  // Its own place, as the style sheet gives it.
  beforeEach(() => { const style = document.createElement('style'); style.className = 'probe-style'; style.textContent = /\.toast \{[^}]*\}/.exec(readFileSync('src/styles.css', 'utf8'))![0]; document.head.append(style); });
  afterEach(() => { document.querySelector('.probe')?.remove(); document.querySelector('.probe-style')?.remove(); });
  it('stands over the bar at the foot from its first moment, also while the page does not yet know how much room the bar takes', () => {
    barAt(page(BAR), 700, 750);
    render(<PassingMessage text="Project saved"/>);
    expect(screen.getByText('Project saved').style.bottom).toBe(`${768 - 700 + 12}px`);
  });
  it('moves over the bar of a page opened, or scrolled to its foot, while it shows, and back where there is none', async () => {
    page(''); render(<PassingMessage text="Project saved"/>);
    const bottom = () => screen.getByText('Project saved').style.bottom;
    await frame(); expect(bottom()).toBe('');
    const bar = page(BAR); barAt(bar, 700, 750);
    await frame(); expect(bottom()).toBe('80px');
    // In a low window the bar ends the page: out of sight below, and in sight once the page is scrolled there.
    barAt(bar, 900, 960); await frame(); expect(bottom()).toBe('');
    barAt(bar, 660, 760); await frame(); expect(bottom()).toBe('120px');
    page(''); await frame(); expect(bottom()).toBe('');
  });
  it('is the one the app shows', async () => {
    render(<App/>); await screen.findByLabelText('Project name');
    nav('Mesh mapping'); await settle();
    const bar = [...document.querySelectorAll<HTMLElement>('.studio-action-bar.at-foot')].at(-1)!; barAt(bar, 690, 740);
    await save(1);
    expect(screen.getByText('Project saved').style.bottom).toBe('90px');
  });
});
