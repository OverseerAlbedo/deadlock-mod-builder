/** A step whose page says "File not found" of a file of the project has no tick in the side bar, whichever page is open, until the file is back. */
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import reference from '../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
import type { Project, Settings } from './models';

const mocks = vi.hoisted(() => ({
  sessionRecovery:vi.fn(),dismissRecovery:vi.fn(),autosaveProject:vi.fn(),clearAutosaves:vi.fn(),checkSettingFields:vi.fn(),heroProportions:vi.fn(),operationDurations:vi.fn(),
  settings:vi.fn(),saveSettings:vi.fn(),newProject:vi.fn(),openProject:vi.fn(),latestTimings:vi.fn(),logs:vi.fn(),vpkSlots:vi.fn(),heroes:vi.fn(),preparationHandoffCheck:vi.fn(),validateAssetPath:vi.fn(),filesGone:vi.fn(),drop:vi.fn(),close:vi.fn(),
}));
vi.mock('./api', async original => ({...await original<typeof import('./api')>(),isDesktop:() => true,api:mocks}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open:vi.fn(),save:vi.fn(),ask:vi.fn()}));
vi.mock('@tauri-apps/api/event', () => ({listen:vi.fn(async () => vi.fn())}));
vi.mock('@tauri-apps/api/window', () => ({getCurrentWindow:() => ({onDragDropEvent:mocks.drop,onCloseRequested:mocks.close,destroy:vi.fn()})}));
import { App } from './App';
import { forgetGoneFiles } from './extras/goneFiles';

const GUN = 'D:\\own\\gun.glb', COAT = 'D:\\own\\coat.fbx', HAT = 'D:\\own\\hat.glb', SKIN = 'D:\\own\\skin.png';
const base = structuredClone(reference.cases[0].expected as unknown as Project);
const project = {...base, name:'Mine', hero_name:'Haze', original_model:'models/heroes/test.vmdl', dmx:'D:\\own\\made.dmx', preparation_source:'D:\\own\\me.fbx', preparation_options:{weapon_source:GUN},
  materials:{'materials/a.vmat':{mode:'generate', confirmed:true, textures:{color:SKIN}}},
  customization:{...base.customization, enabled:true, secondary_motion:{enabled:true}, clothing:{enabled:true, source:COAT}, equipment:{enabled:true, props:[{enabled:true, source:HAT}]}}} as unknown as Project;
const settings = {workspace:'', deadlock:'', pak:'', source2viewer:''} as unknown as Settings;
let gone: string[] = [];
beforeEach(() => {
  vi.clearAllMocks(); forgetGoneFiles(); gone = []; localStorage.clear(); localStorage.setItem('dmb.setupGuideSeen', '1');
  mocks.newProject.mockImplementation(async () => ({path:null, project:structuredClone(project)}));
  mocks.settings.mockResolvedValue(settings); mocks.logs.mockResolvedValue([]); mocks.latestTimings.mockResolvedValue(null);
  mocks.drop.mockImplementation(async () => vi.fn()); mocks.close.mockImplementation(async () => vi.fn());
  mocks.filesGone.mockImplementation(async (paths: string[]) => paths.map(path => gone.includes(path)));
});
afterEach(() => cleanup());

const nav = () => within(screen.getByRole('navigation', {name:'Main navigation'}));
const ticked = (name: string) => nav().getByRole('button', {name}).classList.contains('nav-done');
const STEPS = ['Prepare model', 'Appearance & weapons', 'Physics & preview'];
it.each([[GUN, 'Prepare model'], [SKIN, 'Appearance & weapons'], [HAT, 'Appearance & weapons'], [COAT, 'Physics & preview']])('takes the tick from the step of %s', async (file, step) => {
  render(<App/>); await screen.findByLabelText('Project name');
  await waitFor(() => expect(STEPS.filter(ticked)).toEqual(STEPS));
  gone = [file];
  fireEvent.focus(window);
  await waitFor(() => expect(STEPS.filter(ticked)).toEqual(STEPS.filter(name => name !== step)));
  expect(ticked('Character & model')).toBe(true);
  gone = [];
  fireEvent.focus(window);
  await waitFor(() => expect(STEPS.filter(ticked)).toEqual(STEPS));
});
const without = (part: object) => mocks.newProject.mockImplementation(async () => ({path:null, project:structuredClone({...project, ...part})}));
it('takes the tick from Prepare model where the gun file is of a kind that cannot be used', async () => {
  without({preparation_options:{weapon_source:'D:\\own\\picture.png'}});
  render(<App/>); await screen.findByLabelText('Project name');
  await waitFor(() => expect(STEPS.filter(ticked)).toEqual(STEPS.slice(1)));
});
it('takes the tick from Prepare model where the gun file is the model file', async () => {
  without({preparation_options:{weapon_source:'d:/own/ME.fbx'}});
  render(<App/>); await screen.findByLabelText('Project name');
  await waitFor(() => expect(STEPS.filter(ticked)).toEqual(STEPS.slice(1)));
});
it('says on Appearance & weapons which file of the prepared model changed outside the app, leads to Prepare model, and stops saying it once the file is as it was', async () => {
  let check: object = {state:'passes'};
  const refused = (message: string) => ({state:'refused', error:{kind:'validation', message, details:message}});
  mocks.preparationHandoffCheck.mockImplementation(async () => check);
  const page = () => document.querySelector<HTMLElement>('.workspace')!, TITLE = 'This model has to be prepared again';
  const back = async () => { fireEvent.focus(window); await act(async () => { for (let i = 0; i < 12; i++) await Promise.resolve(); }); };
  render(<App/>); await screen.findByLabelText('Project name');
  fireEvent.click(nav().getByRole('button', {name:'Appearance & weapons'}));
  await waitFor(() => expect(mocks.preparationHandoffCheck).toHaveBeenCalled()); await back();
  expect(page()).not.toHaveTextContent(TITLE);
  check = refused('A file the model was prepared from changed since the model was checked: D:\\own\\hat.png (a file of attached prop 1). Prepare it again.');
  await back();
  await waitFor(() => expect(page()).toHaveTextContent(TITLE));
  expect(page()).toHaveTextContent('A file of attached prop 1 changed:');
  expect(ticked('Prepare model')).toBe(false);
  check = {state:'passes'}; await back();
  await waitFor(() => expect(page()).not.toHaveTextContent(TITLE));
  expect(ticked('Prepare model')).toBe(true);
  // A choice that waits for Prepare model is said where it is made.
  check = refused('The gun choices changed since this model was prepared. Prepare it again.'); await back();
  await waitFor(() => expect(ticked('Prepare model')).toBe(false));
  expect(page()).not.toHaveTextContent(TITLE);
  check = refused('A file the model was prepared from changed since the model was checked: D:\\own\\hat.png (a file of attached prop 1). Prepare it again.'); await back();
  fireEvent.click(await within(page()).findByRole('button', {name:'Open Prepare model'}));
  expect(await screen.findByRole('heading', {name:/^Prepare model/, level:1})).toBeInTheDocument();
});
it('takes the tick from Prepare model once a page says that the model has to be prepared again, asks nothing for it on another page, and gives it back when a page says so', async () => {
  let refused = false;
  const message = 'A file the model was prepared from has changed (the file of attached prop 1). Open Prepare model.';
  mocks.preparationHandoffCheck.mockImplementation(async () => refused ? {state:'refused', error:{kind:'validation', message, details:message}} : {state:'passes'});
  const open = (name: string) => fireEvent.click(nav().getByRole('button', {name})), settle = () => act(async () => { for (let i = 0; i < 12; i++) await Promise.resolve(); });
  render(<App/>); await screen.findByLabelText('Project name');
  await waitFor(() => expect(STEPS.filter(ticked)).toEqual(STEPS));
  refused = true;
  open('Prepare model');
  await waitFor(() => expect(STEPS.filter(ticked)).toEqual(STEPS.slice(1)));
  const asked = mocks.preparationHandoffCheck.mock.calls.length;
  open('Extras'); await settle();
  expect(STEPS.filter(ticked)).toEqual(STEPS.slice(1));
  expect(mocks.preparationHandoffCheck).toHaveBeenCalledTimes(asked);
  refused = false;
  open('Character & model');
  await waitFor(() => expect(STEPS.filter(ticked)).toEqual(STEPS));
});
it('keeps the tick where the file is not used', async () => {
  gone = [GUN, COAT, HAT];
  mocks.newProject.mockImplementation(async () => ({path:null, project:structuredClone({...project, preparation_source:'', customization:{...project.customization, clothing:{enabled:false, source:COAT}, equipment:{enabled:true, props:[{enabled:false, source:HAT}]}}})}));
  render(<App/>); await screen.findByLabelText('Project name');
  await act(async () => { for (let i = 0; i < 8; i++) await Promise.resolve(); });
  expect(STEPS.filter(ticked)).toEqual(STEPS);
});
