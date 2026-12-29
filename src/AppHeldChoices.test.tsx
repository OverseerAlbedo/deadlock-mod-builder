/** What is chosen on Prepare model for a check that has not read it yet is not in the project: the app counts it as unsaved,
 * says that saving does not keep it, and asks before it is lost. */
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import reference from '../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
import type { Project, Settings } from './models';
import sourceFixture from '../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';

const mocks = vi.hoisted(() => ({
  sessionRecovery:vi.fn(),dismissRecovery:vi.fn(),autosaveProject:vi.fn(),clearAutosaves:vi.fn(),checkSettingFields:vi.fn(),heroProportions:vi.fn(),operationDurations:vi.fn(),
  settings:vi.fn(),saveSettings:vi.fn(),newProject:vi.fn(),openProject:vi.fn(),saveProject:vi.fn(),latestTimings:vi.fn(),logs:vi.fn(),vpkSlots:vi.fn(),
  heroes:vi.fn(),selectHero:vi.fn(),copyProjectForHero:vi.fn(),saveProjectAs:vi.fn(),preparationResume:vi.fn(),preparationHandoffCheck:vi.fn(),preparationInspect:vi.fn(),validateAssetPath:vi.fn(),open:vi.fn(),save:vi.fn(),ask:vi.fn(),drop:vi.fn(),close:vi.fn(),
}));
vi.mock('./api', async original => ({...await original<typeof import('./api')>(),isDesktop:() => true,api:mocks}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open:mocks.open,save:mocks.save,ask:mocks.ask}));
vi.mock('@tauri-apps/api/event', () => ({listen:vi.fn(async () => vi.fn())}));
vi.mock('@tauri-apps/api/window', () => ({getCurrentWindow:() => ({onDragDropEvent:mocks.drop,onCloseRequested:mocks.close,destroy:vi.fn()})}));
import { App } from './App';

const OWN = 'D:\\Models\\own.fbx', OTHER = 'D:\\Models\\other.fbx', PATH = 'C:\\Projects\\a.dmb.json', OLD = 'models/heroes_wip/geist/geist.vmdl', NEW = 'models/heroes_staging/haze/haze.vmdl';
const project = {...structuredClone(reference.cases[0].expected as unknown as Project), name:'As saved', hero_name:'Lady Geist', original_model:OLD, preparation_source:OWN};
const settings = {steam:'',deadlock:'',pak:'C:\\Game\\pak01_dir.vpk',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'',last_project:'',blender:''} as Settings;
const FILE_NOTE = 'The model file you chose on Prepare model is not checked yet, so saving does not keep it.', TURN_NOTE = 'The orientation you typed on Prepare model is not checked yet, so saving does not keep it.',
  BOTH_NOTE = 'The model file you chose and the orientation you typed on Prepare model are not checked yet, so saving does not keep them.', DISCARD = 'This project has unsaved changes. Discard them and continue?';
beforeEach(() => {
  vi.clearAllMocks(); localStorage.clear(); localStorage.setItem('dmb.setupGuideSeen', '1'); localStorage.setItem('dmb.uiMode', 'expert');
  mocks.newProject.mockImplementation(async () => ({path:PATH, project:structuredClone(project)}));
  mocks.settings.mockResolvedValue(settings); mocks.logs.mockResolvedValue([]); mocks.latestTimings.mockResolvedValue(null);
  mocks.drop.mockImplementation(async () => vi.fn()); mocks.close.mockImplementation(async () => vi.fn());
  mocks.open.mockResolvedValue(PATH); mocks.openProject.mockImplementation(async (path: string) => ({path, project:structuredClone(project)}));
  mocks.saveProject.mockImplementation(async (path: string, value: Project) => ({path, project:value}));
  mocks.heroes.mockResolvedValue([{name:'geist', path:OLD, likely_hero:true, hero:'Lady Geist'}, {name:'haze', path:NEW, likely_hero:true, hero:'Haze'}]);
  mocks.ask.mockResolvedValue(false);
});
afterEach(() => cleanup());

const header = () => within(document.querySelector<HTMLElement>('header.topbar')!), mark = () => screen.queryByLabelText('Unsaved project changes');
const press = async (name: RegExp) => { fireEvent.click(header().getByRole('button', {name})); await act(async () => {}); await act(async () => {}); };
const settled = async () => { for (let i = 0; i < 4; i++) await act(async () => {}); };
const nav = (name: string) => fireEvent.click(within(screen.getByRole('navigation', {name:'Main navigation'})).getByRole('button', {name}));
const file = () => screen.getByLabelText<HTMLInputElement>('Model file');
const pick = async (path: string) => { if (!screen.queryByLabelText('Model file')) fireEvent.click(screen.getByRole('button', {name:'Edit path'})); fireEvent.change(file(), {target:{value:path}}); fireEvent.blur(file()); await settled(); };
const axis = () => screen.getByLabelText<HTMLInputElement>('Source rotation Z (degrees)');
const turn = async (value: number) => { if (!screen.queryByLabelText('Source rotation Z (degrees)')) fireEvent.click(screen.getByText('Model orientation')); fireEvent.change(axis(), {target:{value:String(value)}}); fireEvent.blur(axis()); await settled(); };
const start = async (from: Partial<Project> = {}) => { mocks.newProject.mockImplementation(async () => ({path:PATH, project:structuredClone({...project, ...from})})); mocks.openProject.mockImplementation(async (path: string) => ({path, project:structuredClone({...project, ...from})})); render(<App/>); await screen.findByLabelText('Project name'); nav('Prepare model'); await settled(); };
const asked = () => mocks.ask.mock.lastCall?.[0] as string;
const closing = async () => { mocks.ask.mockClear(); const event = {preventDefault:vi.fn()}; await mocks.close.mock.calls.at(-1)![0](event); expect(event.preventDefault).toHaveBeenCalledTimes(mocks.ask.mock.calls.length); return asked(); };

it.each([['with its own model file', {}], ['whose model file and prepared model are gone', {preparation_source:'D:\\gone\\model.fbx', dmx:'D:\\gone\\model.dmx', preparation_report:'D:\\gone\\report.json'}], ['with a typed orientation', {preparation_options:{source_rotation:[0, 0, 90]}}], ['with an orientation and no model file', {preparation_source:'', preparation_options:{source_rotation:[0, 0, 90]}}]] as [string, Partial<Project>][])('a project only opened holds nothing (%s): no mark and no question', async (_, from) => {
  await start(from); expect(mark()).toBeNull(); expect(await closing()).toBeUndefined(); await press(/^New/); await press(/^Open/); expect(mocks.ask).not.toHaveBeenCalled(); expect(mark()).toBeNull();
});
it.each([['another model file', {}, () => pick(OTHER), FILE_NOTE], ['an orientation where the project names no model file', {preparation_source:''}, () => turn(90), TURN_NOTE], ['both', {}, async () => { await pick(OTHER); await turn(90); }, BOTH_NOTE]] as const)('%s chosen for the next check is marked, and New, Open and closing ask', async (_, from, choose, note) => {
  await start(from); await choose(); expect(mark()).toHaveAttribute('title', note);
  expect(await closing()).toBe(`${note}\n\nClose anyway?`);
  for (const name of [/^New/, /^Open/]) { mocks.ask.mockClear(); await press(name); expect(asked()).toBe(`${note}\n\nDiscard this and continue?`); }
  expect(mocks.newProject).toHaveBeenCalledOnce(); expect(mocks.openProject).not.toHaveBeenCalled(); expect(mark()).not.toBeNull();
  // Saving keeps the project as it is, says so, and the mark and the choice stay.
  await press(/^Save$/); await waitFor(() => expect(mocks.saveProject).toHaveBeenCalledOnce()); await settled();
  const sent = mocks.saveProject.mock.calls[0][1] as Project; expect(sent.preparation_source).toBe({...project, ...from}.preparation_source); expect(sent.preparation_options).toEqual(project.preparation_options);
  expect(screen.getByText(`Project saved. ${note}`)).toBeInTheDocument(); expect(mark()).not.toBeNull();
  // It stays to read in Notifications, opened and only once, also when the message is gone.
  const kept = () => screen.queryAllByText(note).filter(line => line.closest('.sidebar-notifications')); expect(kept()).toHaveLength(1); expect(kept()[0]).toBeVisible();
  await press(/^Save$/); await waitFor(() => expect(mocks.saveProject).toHaveBeenCalledTimes(2)); await settled(); expect(kept()).toHaveLength(1);
  // The same project opened again, once the question is answered: nothing is held any more.
  mocks.ask.mockResolvedValue(true); await press(/^Open/); await waitFor(() => expect(mocks.openProject).toHaveBeenCalledOnce()); await settled(); expect(mark()).toBeNull(); expect(kept()).toHaveLength(0); expect(await closing()).toBeUndefined();
});
it('with changes of the project as well, the questions say both', async () => {
  await start(); await pick(OTHER); nav('Character & model'); fireEvent.change(screen.getByLabelText('Project name'), {target:{value:'Edited'}});
  expect(await closing()).toBe(`${FILE_NOTE}\n\nThere are unsaved changes. Close without saving?`); await press(/^New/); expect(asked()).toBe(`${FILE_NOTE}\n\n${DISCARD}`);
});
it('the choice taken back is no change', async () => {
  await start(); await pick(OTHER); await turn(90); expect(mark()).not.toBeNull(); await pick(OWN); expect(mark()).toBeNull(); expect(await closing()).toBeUndefined();
});
it('an orientation typed and typed back is no change; until then the page says what saving does', async () => {
  await start({preparation_source:''}); const line = 'The project takes this orientation once the model file is checked. Until then saving does not keep it.';
  expect(screen.queryByText(line)).toBeNull(); await turn(90); expect(screen.getByText(line)).toBeVisible(); await turn(0); expect(screen.queryByText(line)).toBeNull(); expect(mark()).toBeNull();
});
it('another hero for the project keeps what was chosen', async () => {
  mocks.selectHero.mockImplementation(async (value: Project) => ({...value, original_model:NEW, hero_name:'Haze'}));
  await start(); await pick(OTHER); await turn(90); nav('Character & model'); fireEvent.click(await screen.findByRole('button', {name:'Choose character…'})); fireEvent.click(await screen.findByRole('button', {name:/^Haze/})); await waitFor(() => expect(mocks.selectHero).toHaveBeenCalled()); await settled();
  nav('Prepare model'); expect(mark()).toHaveAttribute('title', BOTH_NOTE); expect(screen.getByTitle(OTHER)).toBeInTheDocument(); if (!screen.queryByLabelText('Source rotation Z (degrees)')) fireEvent.click(screen.getByText('Model orientation')); expect(axis()).toHaveValue(90);
});
it('a copy for another hero asks first, and says that it does not get what was chosen', async () => {
  await start(); await pick(OTHER); nav('Character & model'); fireEvent.click(await screen.findByRole('button', {name:'Make a copy for another hero…'})); fireEvent.click(await screen.findByRole('button', {name:/^Haze/}));
  await waitFor(() => expect(asked()).toBe(`${FILE_NOTE} The copy does not get this either.\n\nMake the copy anyway?`)); await settled(); expect(mocks.copyProjectForHero).not.toHaveBeenCalled(); expect(mark()).not.toBeNull();
});
it('stays marked where the check of the file fails', async () => {
  mocks.preparationInspect.mockRejectedValue({kind:'validation', message:'unreadable'});
  await start(); await pick(OTHER); fireEvent.click(screen.getByRole('button', {name:'Load and check only'})); await waitFor(() => expect(mocks.preparationInspect).toHaveBeenCalled()); await settled(); expect(mark()).toHaveAttribute('title', FILE_NOTE);
});
it('Save as copy keeps what was chosen, marked, for the copy', async () => {
  mocks.save.mockResolvedValue('C:\\Projects\\copy.dmb.json');
  mocks.saveProjectAs.mockImplementation(async (path: string, value: Project) => ({document:{path, project:{...value, id:'c'.repeat(32)}}, copy:true, prepare_again:false}));
  await start(); await pick(OTHER); await turn(90); fireEvent.click(screen.getByRole('button', {name:'Save as…'})); await waitFor(() => expect(mocks.saveProjectAs).toHaveBeenCalledOnce()); await settled();
  expect(screen.getAllByText(BOTH_NOTE).filter(line => line.closest('.sidebar-notifications'))).toHaveLength(1); expect(screen.getByText(`Project saved. ${BOTH_NOTE}`)).toBeInTheDocument();
  expect(mocks.saveProjectAs.mock.calls[0][1].preparation_source).toBe(OWN); expect(mark()).toHaveAttribute('title', BOTH_NOTE); expect(screen.getByTitle(OTHER)).toBeInTheDocument();
  if (!screen.queryByLabelText('Source rotation Z (degrees)')) fireEvent.click(screen.getByText('Model orientation')); expect(axis()).toHaveValue(90);
  await press(/^New/); expect(asked()).toBe(`${BOTH_NOTE}\n\nDiscard this and continue?`);
});
it('a missing check of the model file is said once on the page, with its button brought into sight, and in Notifications, not above the page too', async () => {
  const sentence = "The check of this model's file is missing or cannot be read (its analysis.json was moved, renamed, deleted or damaged).", seen = vi.fn(); Element.prototype.scrollIntoView = seen;
  try {
    mocks.preparationHandoffCheck.mockResolvedValue({state:'passes'}); mocks.preparationResume.mockRejectedValue({kind:'validation', message:sentence, details:'analysis.json: not found'});
    await start({dmx:'D:\\made\\model.dmx', preparation_report:'D:\\made\\report.json', model_input_mode:'rigged_humanoid'}); fireEvent.click(screen.getByRole('button', {name:'Change the preparation'})); await settled();
    const notice = document.getElementById('prep-check-missing')!; expect(notice).toHaveTextContent(sentence); expect(seen.mock.contexts).toContain(notice); expect(notice.compareDocumentPosition(document.querySelector('.prep-done')!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(document.querySelector('.error-line')).toBeNull(); expect(document.querySelector('.sidebar-notifications')).toHaveTextContent('Saved preparation could not be resumed');
    // Any other failure keeps its line at the top.
    mocks.preparationResume.mockRejectedValue({kind:'validation', message:'unreadable', details:''}); fireEvent.click(screen.getByRole('button', {name:'Change the preparation'})); await settled(); expect(document.querySelector('.error-line')).not.toBeNull();
  } finally { delete (Element.prototype as {scrollIntoView?: unknown}).scrollIntoView; }
});
it.each([['the check is made again', async () => { fireEvent.click(document.getElementById('prep-check-missing')!.querySelector('button')!); await waitFor(() => expect(screen.getByText('Ready to prepare')).toBeInTheDocument()); }], ['a project is opened', () => press(/^Open/)], ['a new project is started', () => press(/^New/)]] as [string, () => Promise<void>][])('the notification of a missing check goes when %s; that of another failure stays', async (_, leave) => {
  mocks.preparationHandoffCheck.mockResolvedValue({state:'passes'}); mocks.preparationInspect.mockImplementation(async (value: Project, path: string, rotation: number[]) => ({source:'C:\\work\\source\\own.fbx', source_original:path, source_sha256:'a'.repeat(64), source_files:[{relative:'', sha256:'b'.repeat(64)}], rotation, target_model:value.original_model, target_sha256:'b'.repeat(64),
    analysis:sourceFixture.inspection, target:sourceFixture.target, target_skeleton:sourceFixture.skeleton, target_scale_audit:sourceFixture.scale_audit, suggestions:sourceFixture.cases[1].expected, clothing:null, root:'C:\\work'}));
  const rows = () => within(document.querySelector<HTMLElement>('.sidebar-notifications')!).queryAllByText('Saved preparation could not be resumed'), change = async (message: string) => { mocks.preparationResume.mockRejectedValue({kind:'validation', message, details:''}); fireEvent.click(screen.getByRole('button', {name:'Change the preparation'})); await settled(); };
  await start({dmx:'D:\\made\\model.dmx', preparation_report:'D:\\made\\report.json', model_input_mode:'rigged_humanoid'}); await change('unreadable'); await change("The check of this model's file is missing or cannot be read."); await change("The check of this model's file is missing or cannot be read.");
  const before = rows().length; expect(before).toBeGreaterThan(1); mocks.ask.mockResolvedValue(true); await leave(); await settled();
  expect(document.getElementById('prep-check-missing')).toBeNull(); expect(rows()).toHaveLength(1); expect(document.querySelector('.sidebar-notifications')).toHaveTextContent('unreadable'); expect(before).toBe(3);
});
it('Change the preparation asks before it goes back to the project\'s own file, which is then checked in its own orientation', async () => {
  mocks.preparationHandoffCheck.mockResolvedValue({state:'passes'}); mocks.preparationResume.mockRejectedValue({kind:'validation', message:'unreadable'});
  await start({dmx:'D:\\made\\model.dmx', preparation_report:'D:\\made\\report.json', model_input_mode:'rigged_humanoid'}); const change = () => fireEvent.click(screen.getByRole('button', {name:'Change the preparation'}));
  await pick(OTHER); await turn(90); change(); await settled(); expect(asked()).toBe(`${BOTH_NOTE}\n\nDiscard this and continue?`);
  expect(mocks.preparationResume).not.toHaveBeenCalled(); expect(mark()).toHaveAttribute('title', BOTH_NOTE); expect(screen.getByTitle(OTHER)).toBeInTheDocument(); expect(axis()).toHaveValue(90);
  mocks.ask.mockResolvedValue(true); change(); await waitFor(() => expect(mocks.preparationResume).toHaveBeenCalledOnce()); await settled(); expect(mark()).toBeNull(); expect(screen.queryByTitle(OTHER)).toBeNull();
  // With nothing chosen there is no question.
  mocks.ask.mockClear(); change(); await waitFor(() => expect(mocks.preparationResume).toHaveBeenCalledTimes(2)); expect(mocks.ask).not.toHaveBeenCalled();
});
it.each([['Clothing selection changed. Import and prepare the garment again.', 'Open the added garment', 'cloth setup'], ['The attached props were checked by an older version of the app.', 'Open the attached props', 'Accessories'], ['The attached props or the expression changed since the model was prepared.', 'Open the expression', 'Face']])('the card of Prepare model opens the page that it names: %s', async (message, button, place) => {
  mocks.preparationHandoffCheck.mockResolvedValue({state:'refused', error:{kind:'validation', message, details:message}});
  await start({dmx:'D:\\made\\model.dmx', preparation_report:'D:\\made\\report.json', model_input_mode:'rigged_humanoid'});
  fireEvent.click(await screen.findByRole('button', {name:button})); await settled(); await act(async () => { await new Promise(resolve => setTimeout(resolve, 40)); });
  expect(screen.getAllByRole('tab', {selected:true}).map(tab => tab.textContent).some(text => text?.includes(place))).toBe(true); expect(screen.queryByRole('button', {name:button})).toBeNull();
});
it('a project whose prepared orientation only its saved-model check tells shows it without a mark, also typed over and back', async () => {
  mocks.preparationHandoffCheck.mockImplementation(async (value: Project) => ({state:'passes', ...value.preparation_options.source_rotation ? {} : {asked_turn:[0, 0, 90]}}));
  await start({dmx:'C:\\made\\model.dmx', preparation_report:'C:\\made\\report.json'}); if (!screen.queryByLabelText('Source rotation Z (degrees)')) fireEvent.click(screen.getByText('Model orientation'));
  await waitFor(() => expect(axis()).toHaveValue(90)); expect(mark()).toBeNull(); expect(await closing()).toBeUndefined();
  await turn(45); expect(mark()).not.toBeNull(); await turn(90); expect(axis()).toHaveValue(90); expect(mark()).toBeNull(); expect(await closing()).toBeUndefined();
});
it.each([['opened', /^Open/], ['new', /^New/]] as [string, RegExp][])('a check that took another file is given up with the changes: the same project %s again starts from its own file', async (_, button) => {
  mocks.preparationInspect.mockImplementation(async (value: Project, path: string, rotation: number[]) => ({source:`C:\\work\\source\\${path.split('\\').pop()}`, source_original:path, source_sha256:'a'.repeat(64), source_files:[{relative:'', sha256:'b'.repeat(64)}], rotation, target_model:value.original_model, target_sha256:'b'.repeat(64),
    analysis:sourceFixture.inspection, target:sourceFixture.target, target_skeleton:sourceFixture.skeleton, target_scale_audit:sourceFixture.scale_audit, suggestions:sourceFixture.cases[1].expected, clothing:null, root:'C:\\work'}));
  await start(); await pick(OTHER); fireEvent.click(screen.getByRole('button', {name:'Load and check only'})); await waitFor(() => expect(screen.getByText('Ready to prepare')).toBeInTheDocument()); await settled(); expect(screen.getByText('Checked')).toBeInTheDocument(); expect(mark()).not.toBeNull(); expect(mark()).not.toHaveAttribute('title');
  mocks.ask.mockResolvedValue(true); mocks.ask.mockClear(); await press(button); await settled(); expect(asked()).toBe(DISCARD); expect(mark()).toBeNull(); nav('Prepare model'); await settled();
  expect(screen.queryByText('Ready to prepare')).toBeNull(); expect(screen.queryByText('Checked')).toBeNull(); expect(screen.queryByText('other.fbx')).toBeNull(); expect(screen.getByTitle(OWN)).toBeInTheDocument();
});
