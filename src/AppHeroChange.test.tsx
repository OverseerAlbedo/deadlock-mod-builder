/** Choosing another hero on a project whose model was prepared for the old hero: the prepared
 * model is not shown as the new hero's model, the user's own file is the model and waits to be
 * prepared again, and Undo brings the old hero with its prepared model back. */
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import reference from '../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
import type { Project, Settings } from './models';

const mocks = vi.hoisted(() => ({
  sessionRecovery:vi.fn(),dismissRecovery:vi.fn(),restoreAutosave:vi.fn(),autosaveProject:vi.fn(),clearAutosaves:vi.fn(),checkSettingFields:vi.fn(),heroProportions:vi.fn(),operationDurations:vi.fn(),
  settings:vi.fn(),saveSettings:vi.fn(),newProject:vi.fn(),openProject:vi.fn(),saveProject:vi.fn(),latestTimings:vi.fn(),logs:vi.fn(),
  heroes:vi.fn(),selectHero:vi.fn(),copyProjectForHero:vi.fn(),chooseFreeSlot:vi.fn(),preparationInspect:vi.fn(),
  open:vi.fn(),save:vi.fn(),ask:vi.fn(),drop:vi.fn(),close:vi.fn(),
}));
vi.mock('./api', async original => ({...await original<typeof import('./api')>(),isDesktop:() => true,api:mocks}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open:mocks.open,save:mocks.save,ask:mocks.ask}));
vi.mock('@tauri-apps/api/event', () => ({listen:vi.fn(async () => vi.fn())}));
vi.mock('@tauri-apps/api/window', () => ({getCurrentWindow:() => ({onDragDropEvent:mocks.drop,onCloseRequested:mocks.close,destroy:vi.fn()})}));
import { App } from './App';

const OLD = 'models/heroes_wip/geist/geist.vmdl', NEW = 'models/heroes_staging/haze/haze.vmdl';
const FOLDER = 'D:\\Workspace\\prepared-1';
const prepared: Project = {
  ...structuredClone(reference.cases[0].expected as unknown as Project), name:'My character', hero_name:'Lady Geist', original_model:OLD,
  preparation_source:`${FOLDER}\\source\\sample.blend`, preparation_report:`${FOLDER}\\preparation-report.json`, dmx:`${FOLDER}\\prepared.dmx`,
};
// What choosing the hero hands back: the user's own file, the prepared outputs left behind.
const changed: Project = {...structuredClone(prepared), hero_name:'Haze', original_model:NEW, preparation_source:'D:\\Characters\\sample.blend', preparation_report:'', dmx:''};
const settings = {steam:'',deadlock:'',pak:'C:\\Game\\pak01_dir.vpk',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'',last_project:'',blender:''} as Settings;
beforeEach(() => {
  vi.clearAllMocks(); localStorage.clear(); localStorage.setItem('dmb.setupGuideSeen', '1'); localStorage.setItem('dmb.uiMode', 'expert');
  mocks.newProject.mockResolvedValue({path:'C:\\Projects\\my.dmb.json', project:structuredClone(prepared)});
  mocks.settings.mockResolvedValue(settings); mocks.logs.mockResolvedValue([]); mocks.latestTimings.mockResolvedValue(null);
  mocks.drop.mockImplementation(async () => vi.fn()); mocks.close.mockImplementation(async () => vi.fn());
  mocks.heroes.mockResolvedValue([{name:'geist', path:OLD, likely_hero:true, hero:'Lady Geist'}, {name:'haze', path:NEW, likely_hero:true, hero:'Haze'}]);
  mocks.selectHero.mockResolvedValue(structuredClone(changed));
});
afterEach(() => cleanup());

const header = () => within(document.querySelector<HTMLElement>('header.topbar')!);
const model = () => within(document.getElementById('your-model')!);
const hero = () => within(document.getElementById('character-selection')!);

describe('Choosing another hero for a prepared model', () => {
  it('asks for the preparation again, keeps the user\'s own file as the model, and Undo brings everything back', async () => {
    render(<App/>); await screen.findByLabelText('Project name');
    expect(model().getByText('Prepared and ready')).toBeInTheDocument();
    const choose = screen.getByRole('button', {name:'Choose character…'});
    await waitFor(() => expect(choose).toBeEnabled());
    fireEvent.click(choose);
    fireEvent.click(within(await screen.findByRole('list', {name:'Available characters'})).getByRole('button', {name:/Haze/}));
    await waitFor(() => expect(mocks.selectHero).toHaveBeenCalledWith(prepared, NEW));
    // The model is the user's own file, not prepared yet, and never "game-ready".
    await waitFor(() => expect(model().getByText('Not prepared yet')).toBeInTheDocument());
    expect(model().getByText('sample.blend')).toBeInTheDocument();
    expect(screen.queryByText('Game-ready model (DMX)')).not.toBeInTheDocument();
    expect(screen.queryByText(/already game-ready/)).not.toBeInTheDocument();
    expect(hero().getByText(/Haze/)).toBeInTheDocument();
    // Prepare model offers the user's own file for the new hero (not the copy the old preparation staged).
    fireEvent.click(within(screen.getByRole('navigation', {name:'Main navigation'})).getByRole('button', {name:'Prepare model'}));
    expect(screen.getByLabelText('Model file')).toHaveValue('D:\\Characters\\sample.blend');
    fireEvent.click(within(screen.getByRole('navigation', {name:'Main navigation'})).getByRole('button', {name:'Character & model'}));
    // The hero change is a step of the history: Undo brings the old hero and its prepared model back.
    expect(header().getByRole('button', {name:'Undo'})).toBeEnabled();
    fireEvent.click(header().getByRole('button', {name:'Undo'}));
    expect(model().getByText('Prepared and ready')).toBeInTheDocument();
    expect(hero().getByText(/Lady Geist/)).toBeInTheDocument();
    fireEvent.click(header().getByRole('button', {name:'Redo'}));
    expect(model().getByText('Not prepared yet')).toBeInTheDocument();
    expect(hero().getByText(/Haze/)).toBeInTheDocument();
  });
  it('keeps the choices about the user\'s model, not those of the old hero, in the one step that Undo takes back', async () => {
    const options = {fit_mode:'preserve_proportions', physics_roots:['Hair'], mapping:{Hips:'old'}};
    mocks.newProject.mockResolvedValue({path:'C:\\Projects\\my.dmb.json', project:{...structuredClone(prepared), preparation_options:options}}); mocks.selectHero.mockResolvedValue({...structuredClone(changed), preparation_options:{source_rotation:[0, 0, 90]}});
    mocks.saveProject.mockImplementation(async (path: string, value: Project) => ({path, project:value})); const save = async (times: number) => { fireEvent.click(header().getByRole('button', {name:'Save'})); await waitFor(() => expect(mocks.saveProject).toHaveBeenCalledTimes(times)); return (mocks.saveProject.mock.lastCall![1] as Project).preparation_options; };
    render(<App/>); await screen.findByLabelText('Project name'); const choose = screen.getByRole('button', {name:'Choose character…'}); await waitFor(() => expect(choose).toBeEnabled()); fireEvent.click(choose);
    fireEvent.click(within(await screen.findByRole('list', {name:'Available characters'})).getByRole('button', {name:/Haze/})); await waitFor(() => expect(model().getByText('Not prepared yet')).toBeInTheDocument());
    expect(await save(1)).toEqual({fit_mode:'preserve_proportions', physics_roots:['Hair'], source_rotation:[0, 0, 90]});
    await waitFor(() => expect(header().getByRole('button', {name:'Undo'})).toBeEnabled()); fireEvent.click(header().getByRole('button', {name:'Undo'})); expect(await save(2)).toEqual(options);
  });
});
