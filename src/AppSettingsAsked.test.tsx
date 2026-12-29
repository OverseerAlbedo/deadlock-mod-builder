import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { FieldCheck, Settings } from './models';

// When Settings asks what is at its paths: on opening, after its checks, and once per change (the App wiring).
const mocks = vi.hoisted(() => ({
  sessionRecovery:vi.fn(),dismissRecovery:vi.fn(),restoreAutosave:vi.fn(),autosaveProject:vi.fn(),clearAutosaves:vi.fn(),testSetup:vi.fn(),prebuildWarnings:vi.fn(),checkSettingFields:vi.fn(),heroProportions:vi.fn(),operationDurations:vi.fn(),buildProject:vi.fn(),inspectProject:vi.fn(),installProject:vi.fn(),detectSettings:vi.fn(),setupStatus:vi.fn(),settings:vi.fn(),saveSettings:vi.fn(),newProject:vi.fn(),saveProject:vi.fn(),cancel:vi.fn(),latestTimings:vi.fn(),logs:vi.fn(),vpkSlots:vi.fn(),
  open:vi.fn(),save:vi.fn(),ask:vi.fn(),
}));
vi.mock('./api', async original => ({...await original<typeof import('./api')>(),isDesktop:() => true,api:mocks}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open:mocks.open,save:mocks.save,ask:mocks.ask}));
vi.mock('@tauri-apps/api/event', () => ({listen:vi.fn(async () => vi.fn())}));
vi.mock('@tauri-apps/api/window', () => ({getCurrentWindow:() => ({onDragDropEvent:async () => vi.fn(),onCloseRequested:async () => vi.fn(),destroy:vi.fn()})}));
import { App } from './App';
import { inspected, reviewedProject } from './build/testFixtures';
import { forgetExtrasTabs } from './extras/extrasTabs';

const settings: Settings = {steam:'',deadlock:'',pak:'',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'C:\\Work',last_project:'',blender:'C:\\tools\\blender.exe'};
const right: FieldCheck[] = [{field:'blender',state:'ok',message:'Blender found.'}];
const wrong: FieldCheck[] = [{field:'blender',state:'problem',message:'This is not Blender.'}];
const found = {files_found:{Deadlock:true},model_status:'',model_files_found:true};
const GOOD = 'All required paths look right.', BAD = '1 path needs fixing. Each one says what is wrong.';
const nav = (name: string) => fireEvent.click(within(screen.getByRole('navigation',{name:'Main navigation'})).getByRole('button',{name}));
const later = (ms = 400) => act(async () => { await new Promise(done => setTimeout(done, ms)); });
const summary = () => document.querySelector('.settings-check-summary')?.textContent;
const asked = () => mocks.checkSettingFields.mock.calls.length;
const path = () => screen.getByLabelText('Blender executable');
beforeEach(() => {
  vi.clearAllMocks(); forgetExtrasTabs();
  for (const mock of Object.values(mocks)) mock.mockReset();
  mocks.newProject.mockResolvedValue({path:null,project:structuredClone(reviewedProject)});
  mocks.settings.mockResolvedValue(settings); mocks.logs.mockResolvedValue([]); mocks.latestTimings.mockResolvedValue(null);
  mocks.inspectProject.mockResolvedValue({project:structuredClone(reviewedProject),report:inspected});
  mocks.checkSettingFields.mockResolvedValue(right); mocks.setupStatus.mockResolvedValue({...found,fields:right});
});
afterEach(() => { cleanup(); });
/** Settings at Folders and tools, with every path right. */
async function openTools() {
  render(<App/>); await screen.findByLabelText('Project name');
  nav('Settings'); fireEvent.click(document.getElementById('settings-section-tab-tools')!);
  await waitFor(() => expect(summary()).toBe(GOOD)); await later();
}

describe('What Settings says of a program', () => {
  it('is what a step learned of it, when Folders and tools opens', async () => {
    render(<App/>); await screen.findByLabelText('Project name'); await later();
    nav('Settings'); await later(); const before = asked();
    mocks.checkSettingFields.mockResolvedValue(wrong);
    fireEvent.click(document.getElementById('settings-section-tab-tools')!);
    await waitFor(() => expect(summary()).toBe(BAD));
    expect(within(path().closest<HTMLElement>('.settings-path-field')!).getByRole('alert')).toHaveTextContent('This is not Blender.');
    // One question, not a row of them.
    await later(); expect(asked()).toBe(before + 1);
  });
  it('is asked again by Open Settings of a message, also while Settings is open', async () => {
    const message = 'The program chosen as Blender in Settings is not Blender';
    mocks.inspectProject.mockRejectedValue({kind:'validation',message,details:'',help:{cause:'It is another program.',steps:['Choose blender.exe.'],action:{label:'Open Settings',page:'settings'}}});
    render(<App/>); await screen.findByLabelText('Project name');
    nav('Build & install'); fireEvent.click(await screen.findByRole('button',{name:/^(Re-a|A)nalyze project$/}));
    const press = async () => fireEvent.click(await within(screen.getByRole('region',{name:'Notifications'})).findByRole('button',{name:'Open Settings'}));
    await later(); mocks.checkSettingFields.mockResolvedValue(wrong);
    await press(); await waitFor(() => expect(summary()).toBe(BAD));
    expect(path().closest('.settings-path-field')).toHaveClass('asked');
    mocks.checkSettingFields.mockResolvedValue(right);
    await press(); await waitFor(() => expect(summary()).toBe(GOOD));
  });
  it.each([['Check paths', () => mocks.setupStatus], ['Detect tools', () => mocks.setupStatus], ['Test my setup', () => mocks.testSetup]])('is asked again after %s', async (name, call) => {
    await openTools(); const before = asked();
    mocks.detectSettings.mockResolvedValue(settings);
    call().mockImplementation(async () => { mocks.checkSettingFields.mockResolvedValue(wrong); return name === 'Test my setup' ? {passed:false,steps:[{name:'Paths in Settings',passed:false,detail:'Settings has a wrong path.'}]} : {...found,fields:wrong}; });
    fireEvent.click(screen.getByRole('button',{name}));
    await waitFor(() => expect(summary()).toBe(BAD));
    await later(); expect(asked()).toBe(before + 1);
  });
  it('is asked again after Save and check tools of the setup guide', async () => {
    await openTools();
    fireEvent.click(document.getElementById('settings-section-tab-general')!);
    fireEvent.click(screen.getByRole('button',{name:'Open new-user setup'})); fireEvent.click(screen.getByRole('button',{name:'2. Game and tools'}));
    mocks.setupStatus.mockImplementation(async () => { mocks.checkSettingFields.mockResolvedValue(wrong); return {...found,fields:wrong}; });
    fireEvent.click(screen.getByRole('button',{name:'Save and check tools'}));
    await waitFor(() => expect(summary()).toBe(BAD));
  });
  it('is shown at the paths by Open Settings of a failed check in the setup guide; Settings itself has no such button', async () => {
    const step = {name:'Paths in Settings',passed:false,detail:'Settings has a wrong path.',error:{kind:'validation',message:'x',details:'',help:{cause:'A path is wrong.',steps:['Fix it.'],action:{label:'Open Settings',page:'settings'}}}};
    mocks.testSetup.mockResolvedValue({passed:false,steps:[step]});
    const failed = async () => { fireEvent.click(screen.getByRole('button',{name:'Test my setup'})); await screen.findByText('Fix it.'); return within(document.querySelector<HTMLElement>('.setup-test-steps')!).queryByRole('button',{name:'Open Settings'}); };
    render(<App/>); await screen.findByLabelText('Project name');
    nav('Settings'); fireEvent.click(screen.getByRole('button',{name:'Open new-user setup'})); fireEvent.click(screen.getByRole('button',{name:'2. Game and tools'}));
    fireEvent.click((await failed())!);
    await waitFor(() => expect(document.getElementById('settings-section-tab-tools')).toHaveAttribute('aria-selected','true'));
    expect(path().closest('.settings-path-field')).toBeVisible();
    expect(await failed()).toBeNull();
  });
  it('leads from the notification of a failed setup test back up to the paths, also while Folders and tools is open', async () => {
    mocks.testSetup.mockResolvedValue({passed:false,steps:[{name:'Paths in Settings',passed:false,detail:'Settings has a wrong path.',error:{kind:'validation',message:'x',details:'',help:{cause:'A path is wrong.',steps:['Fix it.'],action:{label:'Open Settings',page:'settings'}}}}]});
    await openTools();
    // Test my setup stands under the paths.
    const button = screen.getByRole('button',{name:'Test my setup'}), page = document.querySelector('main')!;
    expect(path().compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    page.scrollTop = 321; fireEvent.click(button);
    const open = await within(screen.getByRole('region',{name:'Notifications'})).findByRole('button',{name:'Open Settings'});
    expect(page.scrollTop).toBe(321);
    fireEvent.click(open);
    expect(page.scrollTop).toBe(0); expect(path().closest('.settings-path-field')).toBeVisible();
  });
  it('is asked once for a path that is typed, and an answer for an older path is not used', async () => {
    let late = (_: FieldCheck[]) => {};
    mocks.checkSettingFields.mockImplementation((value: Settings) => value.blender.endsWith('new.exe') ? Promise.resolve(right) : new Promise(done => { late = done; }));
    render(<App/>); await screen.findByLabelText('Project name'); await later();
    nav('Settings'); fireEvent.click(document.getElementById('settings-section-tab-tools')!); await later(50);
    const before = asked();
    for (const value of ['C:\\n', 'C:\\ne', 'C:\\new.exe']) fireEvent.change(path(),{target:{value}});
    await waitFor(() => expect(summary()).toBe(GOOD));
    expect(asked()).toBe(before + 1);
    await act(async () => { late(wrong); }); await later(50);
    expect(summary()).toBe(GOOD);
  });
});

describe('A check of the paths that fails', () => {
  const unhandled = vi.fn();
  beforeEach(() => { unhandled.mockReset(); process.on('unhandledRejection', unhandled); });
  afterEach(() => { process.off('unhandledRejection', unhandled); });
  it.each([['Check paths','Could not check tool paths'],['Detect tools','Tool detection did not complete']])('%s says so and keeps the page, without the answer for the paths before', async (name, title) => {
    await openTools();
    fireEvent.click(screen.getByRole('button',{name:'Check paths'}));
    expect(await screen.findByRole('heading',{name:'Path check'})).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole('button',{name})).toBeEnabled());
    mocks.detectSettings.mockResolvedValue({...settings,blender:'C:\\other\\blender.exe'});
    mocks.setupStatus.mockRejectedValue({kind:'io',message:'The check stopped',details:''});
    fireEvent.click(screen.getByRole('button',{name}));
    expect((await screen.findAllByText(new RegExp(title))).length).toBeGreaterThan(0);
    expect(path().closest('.settings-path-field')).toBeVisible();
    expect(screen.queryByRole('heading',{name:'Path check'})).toBeNull();
    await later(50); expect(unhandled).not.toHaveBeenCalled();
  });
});
