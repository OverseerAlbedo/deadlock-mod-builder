/** An error of one page stays on that page: the rest of the window, the open project and Save go on. */
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { useEffect } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import reference from '../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
import type { LogEntry, Project, Settings } from './models';

const mocks = vi.hoisted(() => ({
  sessionRecovery:vi.fn(),dismissRecovery:vi.fn(),restoreAutosave:vi.fn(),autosaveProject:vi.fn(),clearAutosaves:vi.fn(),checkSettingFields:vi.fn(),heroProportions:vi.fn(),operationDurations:vi.fn(),
  settings:vi.fn(),saveSettings:vi.fn(),newProject:vi.fn(),openProject:vi.fn(),saveProject:vi.fn(),latestTimings:vi.fn(),logs:vi.fn(),logText:vi.fn(),logPageError:vi.fn(),vpkSlots:vi.fn(),heroes:vi.fn(),open:vi.fn(),save:vi.fn(),ask:vi.fn(),
}));
/** What fails now: a page while it is drawn, or when it goes. */
const fails = vi.hoisted(() => ({draw:'', leave:'', made:[] as string[], shell:false}));
vi.mock('./api', async original => ({...await original<typeof import('./api')>(),isDesktop:() => true,api:mocks}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open:mocks.open,save:mocks.save,ask:mocks.ask}));
vi.mock('@tauri-apps/api/event', () => ({listen:vi.fn(async () => vi.fn())}));
vi.mock('@tauri-apps/api/window', () => ({getCurrentWindow:() => ({onDragDropEvent:async () => vi.fn(),onCloseRequested:async () => vi.fn(),destroy:vi.fn()})}));
function Page({name}: {name: string}) {
  useEffect(() => { fails.made.push(name); return () => { if (fails.leave === name) throw new Error(`${name} did not go`); }; }, [name]);
  if (fails.draw === name) throw new Error(`${name} could not be drawn`);
  return <div>{name} is here</div>;
}
vi.mock('./preparation/PreparationPage', () => ({PreparationPage:() => <Page name="Prepare"/>}));
vi.mock('./components/ProjectOverview', async original => { const real = await original<typeof import('./components/ProjectOverview')>(); return {...real, ProjectOverview:(props: Parameters<typeof real.ProjectOverview>[0]) => { if (fails.draw === props.document.project.name) throw new Error('This project cannot be drawn'); return <real.ProjectOverview {...props}/>; }}; });
vi.mock('./components/LogView', () => ({LogView:({entries, copy}: {entries: LogEntry[]; copy: () => void}) => <><Page name="Log"/><pre data-testid="log">{entries.map(entry => `${entry.level} ${entry.message}`).join('\n')}</pre><button onClick={copy}>Copy the log</button></>}));
vi.mock('./components/Notifications', async original => { const real = await original<typeof import('./components/Notifications')>(); return {...real, Notifications:(props: Parameters<typeof real.Notifications>[0]) => { if (fails.draw === 'sidebar') throw new Error('No sidebar'); return <real.Notifications {...props}/>; }}; });
vi.mock('./history/useProjectHistory', async original => { const real = await original<typeof import('./history/useProjectHistory')>(); return {...real, HistoryButtons:(props: Parameters<typeof real.HistoryButtons>[0]) => { if (fails.draw === 'topbar') throw new Error('No top bar'); return <real.HistoryButtons {...props}/>; }}; });
vi.mock('./theme/ThemeBackdrop', async original => ({...await original<object>(), ThemeBackdrop:() => { if (fails.shell) throw new Error('shell'); return null; }}));
import { App } from './App';
import { forgetSentPageErrors } from './pageErrorLog';
import { rootOptions } from './windowLost';

const PATH = 'C:\\Projects\\a.dmb.json', project = {...structuredClone(reference.cases[0].expected as unknown as Project), name:'As saved'};
const settings = {steam:'',deadlock:'',pak:'',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'',last_project:'',blender:''} as Settings;
beforeEach(() => {
  for (const mock of Object.values(mocks)) mock.mockReset(); forgetSentPageErrors(); localStorage.clear(); localStorage.setItem('dmb.setupGuideSeen', '1'); localStorage.setItem('dmb.uiMode', 'expert');
  Object.assign(fails, {draw:'', leave:'', made:[], shell:false}); vi.spyOn(console, 'error').mockImplementation(() => undefined);
  mocks.newProject.mockImplementation(async () => ({path:PATH, project:structuredClone(project)})); mocks.settings.mockResolvedValue(settings); mocks.logs.mockResolvedValue([]); mocks.latestTimings.mockResolvedValue(null);
  mocks.open.mockResolvedValue(PATH); mocks.openProject.mockImplementation(async (path: string) => ({path, project:{...structuredClone(project), id:'d'.repeat(32), name:'Another'}}));
  mocks.saveProject.mockImplementation(async (path: string, value: Project) => ({path, project:value})); mocks.ask.mockResolvedValue(true);
});
afterEach(() => cleanup());
const settled = async () => { for (let i = 0; i < 4; i++) await act(async () => {}); };
const nav = async (name: string) => { fireEvent.click(within(screen.getByRole('navigation', {name:'Main navigation'})).getByRole('button', {name})); await settled(); };
const top = async (name: RegExp) => { fireEvent.click(within(document.querySelector<HTMLElement>('header.topbar')!).getByRole('button', {name})); await settled(); };
const start = async () => { render(<App/>); await screen.findByLabelText('Project name'); await settled(); };
const rename = async (name: string) => { fireEvent.change(screen.getByLabelText('Project name'), {target:{value:name}}); await settled(); };
const stopped = () => screen.queryByText('This page stopped because of an error.'), again = () => screen.getByRole('button', {name:'Try the page again'});
const listed = (title = 'A page stopped because of an error') => within(document.querySelector<HTMLElement>('.sidebar-notifications')!).queryAllByText(title);

it('a page that cannot be drawn leaves the window, the project and Save; the page is made anew by its button', async () => {
  await start(); await rename('Typed name'); fails.draw = 'Log'; await nav('Logs');
  expect(stopped()).toBeVisible(); expect(screen.getByRole('alert')).toHaveTextContent('Your project is still open. Save it now, then try the page again. Details in Notifications.');
  expect(mocks.autosaveProject).toHaveBeenCalledOnce(); expect(mocks.autosaveProject.mock.calls[0][0]).toMatchObject({path:PATH, project:{name:'Typed name'}});
  expect(listed().length).toBeGreaterThan(0); expect(screen.getAllByText('Log could not be drawn').length).toBeGreaterThan(0);
  // Still broken: the message stays. The other pages open, and the project is as it was.
  fireEvent.click(again()); await settled(); expect(stopped()).toBeVisible();
  await nav('Character & model'); expect(stopped()).toBeNull(); expect(screen.getByLabelText('Project name')).toHaveValue('Typed name');
  await nav('Logs'); expect(stopped()).toBeVisible();
  await top(/^Save$/); expect(mocks.saveProject).toHaveBeenCalledWith(PATH, expect.objectContaining({name:'Typed name'})); expect(screen.getByRole('alert')).toHaveTextContent('Your project is still open and has no unsaved changes.');
  fails.draw = ''; fireEvent.click(again()); await settled(); expect(screen.getByText('Log is here')).toBeVisible(); expect(stopped()).toBeNull();
});
it('a page opened again after an error is made anew without its button', async () => {
  await start(); fails.draw = 'Log'; await nav('Logs'); expect(stopped()).toBeVisible(); expect(mocks.autosaveProject).not.toHaveBeenCalled();
  await nav('Character & model'); fails.draw = ''; await nav('Logs'); expect(screen.getByText('Log is here')).toBeVisible();
});
it('a page whose clean-up fails when it is left does not hold up the page opened next', async () => {
  await start(); await nav('Logs'); fails.leave = 'Log'; await nav('Character & model');
  expect(stopped()).toBeNull(); expect(screen.getByLabelText('Project name')).toHaveValue('As saved'); expect(listed().length).toBeGreaterThan(0);
  fails.leave = ''; await nav('Logs'); expect(screen.getByText('Log is here')).toBeVisible();
});
it('a page that stays made while hidden, and whose clean-up fails as another project opens, leaves that project open', async () => {
  await start(); await nav('Prepare model'); fails.leave = 'Prepare'; await top(/^Open/);
  expect(screen.getByLabelText('Project name')).toHaveValue('Another'); expect(listed().length).toBeGreaterThan(0);
  fails.leave = ''; await nav('Prepare model'); expect(screen.getByText('Prepare is here')).toBeVisible();
});
it('a page that cannot be drawn for one project is made anew for another', async () => {
  await start(); fails.draw = 'As saved'; await nav('Logs'); await nav('Character & model'); expect(stopped()).toBeVisible();
  await top(/^Open/); expect(stopped()).toBeNull(); expect(screen.getByLabelText('Project name')).toHaveValue('Another');
});
it('a hidden page that cannot be drawn is said on that page only', async () => {
  fails.draw = 'Prepare'; await start(); expect(stopped()).toBeNull(); expect(listed().length).toBeGreaterThan(0);
  await nav('Prepare model'); expect(stopped()).toBeVisible(); fails.draw = ''; fireEvent.click(again()); await settled(); expect(screen.getByText('Prepare is here')).toBeVisible();
});
it('writes the error into Logs once, with the components and nothing of the project, and into the copied log', async () => {
  mocks.logs.mockResolvedValue([{sequence:0, timestamp_utc:'t', level:'info', message:'Started'}]); mocks.logText.mockResolvedValue('t  Started\n');
  const written = vi.fn(async () => undefined); Object.defineProperty(navigator, 'clipboard', {configurable:true, value:{writeText:written}});
  try {
    await start(); await rename('Typed name'); fails.draw = 'Prepare'; await nav('Prepare model'); fireEvent.click(again()); await settled(); await nav('Logs');
    const text = screen.getByTestId('log').textContent!;
    expect(text).toMatch(/^info Started\nerror Stopped because of an error \(prepare\): Prepare could not be drawn\n\s+at Page/); expect(text.split('Prepare could not be drawn')).toHaveLength(2);
    expect(text).not.toContain('Typed name'); expect(text).not.toContain(PATH);
    // The back end's log gets the same words, once: "Save complete log…" saves them.
    expect(mocks.logPageError).toHaveBeenCalledOnce(); const sent = mocks.logPageError.mock.calls[0][0] as string; expect(text).toContain(`error ${sent}`);
    fireEvent.click(screen.getByText('Copy the log')); await settled(); expect(written).toHaveBeenCalledWith(expect.stringMatching(/^t {2}Started\n\S+ {2}Stopped because of an error \(prepare\)/));
  } finally { Reflect.deleteProperty(navigator, 'clipboard'); }
});
it('a log that cannot be written stops nothing more', async () => {
  mocks.logPageError.mockRejectedValueOnce(new Error('No log')).mockImplementationOnce(() => { throw new Error('No log'); });
  await start(); fails.draw = 'Prepare'; await nav('Prepare model'); expect(stopped()).toBeVisible(); fails.draw = 'sidebar'; await nav('Logs');
  expect(mocks.logPageError).toHaveBeenCalledTimes(2); expect(screen.getByTestId('log')).toHaveTextContent('Prepare could not be drawn'); expect(screen.getByTestId('log')).toHaveTextContent('No sidebar');
});
it('an error in the sidebar leaves the pages, a plain way to each of them, and Save', async () => {
  await start(); await rename('Typed name'); fails.draw = 'sidebar'; await rename('Typed again');
  expect(screen.getByText('The sidebar stopped because of an error')).toBeVisible(); expect(mocks.autosaveProject).toHaveBeenCalledOnce(); expect(mocks.autosaveProject.mock.calls[0][0]).toMatchObject({project:{name:'Typed again'}});
  expect(screen.getByLabelText('Project name')).toHaveValue('Typed again'); await nav('Logs'); expect(screen.getByTestId('log')).toHaveTextContent('Stopped because of an error (sidebar): No sidebar');
  await top(/^Save$/); expect(mocks.saveProject).toHaveBeenCalledWith(PATH, expect.objectContaining({name:'Typed again'}));
  fails.draw = ''; fireEvent.click(screen.getByRole('button', {name:'Try again'})); await settled(); expect(document.querySelector('.sidebar-notifications')).not.toBeNull(); expect(listed('The sidebar stopped because of an error').length).toBeGreaterThan(0);
});
it('an error in the top bar leaves the pages and the sidebar, and Save in its place', async () => {
  await start(); fails.draw = 'topbar'; await rename('Typed name');
  expect(screen.getByText('The top bar stopped because of an error', {selector:'.bar-stopped strong'})).toBeVisible(); expect(mocks.autosaveProject).toHaveBeenCalledOnce(); expect(mocks.autosaveProject.mock.calls[0][0]).toMatchObject({project:{name:'Typed name'}});
  expect(listed('The top bar stopped because of an error').length).toBeGreaterThan(0); await nav('Character & model'); expect(screen.getByLabelText('Project name')).toHaveValue('Typed name');
  await top(/^Save$/); expect(mocks.saveProject).toHaveBeenCalledWith(PATH, expect.objectContaining({name:'Typed name'}));
  fails.draw = ''; await top(/^Try again$/); expect(screen.queryByText('The top bar stopped because of an error', {selector:'.bar-stopped strong'})).toBeNull(); expect(within(document.querySelector<HTMLElement>('header.topbar')!).getByRole('button', {name:/^Open/})).toBeVisible();
  // Undo and Redo stand in the bar again, and undo the name typed before the error.
  expect(within(document.querySelector<HTMLElement>('header.topbar')!).getByRole('button', {name:/^Redo/})).toBeInTheDocument(); await top(/^Undo/); expect(screen.getByLabelText('Project name')).toHaveValue('As saved');
});
it('an error outside the pages autosaves what is unsaved, which the next start offers though the window closed like any other', async () => {
  const box = document.body.appendChild(document.createElement('div')), root = createRoot(box, rootOptions);
  await act(async () => { root.render(<App/>); }); await waitFor(() => expect(screen.getByLabelText('Project name')).toBeInTheDocument()); await settled(); await rename('Typed name');
  // Outside act, which would keep the error for the test in place of the root's own handling.
  const env = globalThis as {IS_REACT_ACT_ENVIRONMENT?: boolean}, acts = env.IS_REACT_ACT_ENVIRONMENT; env.IS_REACT_ACT_ENVIRONMENT = false; fails.shell = true;
  try { within(screen.getByRole('navigation', {name:'Main navigation'})).getByRole('button', {name:'Logs'}).click(); await vi.waitFor(() => expect(box).toBeEmptyDOMElement()); await new Promise(done => setTimeout(done)); } finally { env.IS_REACT_ACT_ENVIRONMENT = acts; }
  expect(box).toBeEmptyDOMElement(); expect(mocks.autosaveProject).toHaveBeenCalledOnce(); expect(mocks.autosaveProject.mock.calls[0][0]).toMatchObject({project:{name:'Typed name'}}); box.remove();
  fails.shell = false; const autosave = {file:'1.json', id:project.id, name:'Typed name', path:PATH, saved_ms:Date.now() + 1000};
  mocks.sessionRecovery.mockResolvedValue({unclean:false, autosaves:[autosave]}); mocks.restoreAutosave.mockResolvedValue({path:PATH, project:{...structuredClone(project), name:'Typed name'}});
  await start(); expect(mocks.restoreAutosave).toHaveBeenCalledWith(project.id, '1.json'); expect(screen.getByLabelText('Project name')).toHaveValue('Typed name');
  // Once only.
  cleanup(); mocks.ask.mockClear(); await start(); expect(mocks.ask).not.toHaveBeenCalled();
});
