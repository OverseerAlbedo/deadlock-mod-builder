import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Settings } from './models';

// A setting chosen while an operation runs is shown at once and saved when its turn comes (the App wiring).
const mocks = vi.hoisted(() => ({
  sessionRecovery:vi.fn(),dismissRecovery:vi.fn(),restoreAutosave:vi.fn(),autosaveProject:vi.fn(),clearAutosaves:vi.fn(),testSetup:vi.fn(),prebuildWarnings:vi.fn(),checkSettingFields:vi.fn(),heroProportions:vi.fn(),operationDurations:vi.fn(),inspectProject:vi.fn(),detectSettings:vi.fn(),setupStatus:vi.fn(),settings:vi.fn(),saveSettings:vi.fn(),newProject:vi.fn(),saveProject:vi.fn(),cancel:vi.fn(),latestTimings:vi.fn(),logs:vi.fn(),vpkSlots:vi.fn(),
  open:vi.fn(),save:vi.fn(),ask:vi.fn(),
}));
const work = vi.hoisted(() => ({ finish: () => {} }));
vi.mock('./api', async original => ({...await original<typeof import('./api')>(),isDesktop:() => true,api:mocks}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open:mocks.open,save:mocks.save,ask:mocks.ask}));
vi.mock('@tauri-apps/api/event', () => ({listen:vi.fn(async () => vi.fn())}));
vi.mock('@tauri-apps/api/window', () => ({getCurrentWindow:() => ({onDragDropEvent:async () => vi.fn(),onCloseRequested:async () => vi.fn(),destroy:vi.fn()})}));
// A page with a 3D view's button and an operation that runs until the test ends it.
vi.mock('./preparation/PreparationPage', async () => {
  const { ViewLookButton } = await import('./theme/ViewBackdrop');
  return {PreparationPage:({operate}:{operate:(label:string,operation:()=>Promise<unknown>)=>Promise<unknown>}) => <div>
    <ViewLookButton/>
    <button onClick={() => void operate('Stub work failed',() => new Promise<void>(resolve => { work.finish = resolve; }))}>Stub work</button>
  </div>};
});
import { App } from './App';
import { reviewedProject } from './build/testFixtures';

const settings: Settings = {steam:'',deadlock:'',pak:'',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'',last_project:'',blender:''};
const busy = {kind:'busy',message:'Another operation is running',details:'Cancel it or wait for it to finish.'};
const light = () => screen.getByText('Light backdrop').closest('button')!;
const pressed = () => light().getAttribute('aria-pressed');
const nav = (name: string) => fireEvent.click(within(screen.getByRole('navigation',{name:'Main navigation'})).getByRole('button',{name}));
const pause = (ms: number) => act(async () => { await new Promise(resolve => setTimeout(resolve,ms)); });
const finish = () => act(async () => { work.finish(); });

beforeEach(() => {
  for (const mock of Object.values(mocks)) mock.mockReset();
  mocks.newProject.mockResolvedValue({path:null,project:structuredClone(reviewedProject)});
  mocks.settings.mockResolvedValue(settings); mocks.logs.mockResolvedValue([]); mocks.latestTimings.mockResolvedValue(null);
  mocks.ask.mockResolvedValue(true); mocks.saveSettings.mockResolvedValue(undefined);
});
afterEach(() => { cleanup(); });
async function start() { render(<App/>); await screen.findByLabelText('Project name'); await waitFor(() => expect(light()).toBeInTheDocument()); mocks.saveSettings.mockClear(); }

describe('The Light backdrop button while an operation runs', () => {
  it('changes the views at once and is saved when the operation is over, with no message', async () => {
    await start();
    fireEvent.click(screen.getByText('Stub work'));
    // As the backend answers while the operation holds its turn.
    mocks.saveSettings.mockRejectedValue(busy);
    fireEvent.click(light());
    expect(pressed()).toBe('true');
    await pause(400);
    expect(mocks.saveSettings).not.toHaveBeenCalled();
    mocks.saveSettings.mockResolvedValue(undefined);
    await finish();
    await waitFor(() => expect(mocks.saveSettings).toHaveBeenCalledWith(expect.objectContaining({view_backdrop:'light'})));
    await pause(50);
    expect(mocks.saveSettings).toHaveBeenCalledOnce();
    expect(pressed()).toBe('true');
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('asks again when the backend is busy with something the page does not run', async () => {
    await start();
    mocks.saveSettings.mockRejectedValueOnce(busy).mockRejectedValueOnce(busy);
    fireEvent.click(light());
    await waitFor(() => expect(mocks.saveSettings).toHaveBeenCalledTimes(3));
    await pause(400);
    expect(mocks.saveSettings).toHaveBeenCalledTimes(3);
    expect(pressed()).toBe('true');
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('saves only the last of several choices, once', async () => {
    await start();
    fireEvent.click(screen.getByText('Stub work'));
    for (const look of ['true','false','true']) { fireEvent.click(light()); expect(pressed()).toBe(look); }
    await finish();
    await waitFor(() => expect(mocks.saveSettings).toHaveBeenCalled());
    await pause(400);
    expect(mocks.saveSettings).toHaveBeenCalledOnce();
    expect(mocks.saveSettings.mock.calls[0][0].view_backdrop).toBe('light');
    expect(pressed()).toBe('true');
  });

  it('keeps the choice beside the tool paths that are being saved, and leaves nothing unsaved', async () => {
    await start();
    nav('Settings');
    fireEvent.change(await screen.findByLabelText('Workspace folder'),{target:{value:'C:\\Workspace'}});
    let saved = () => {};
    mocks.saveSettings.mockImplementationOnce(() => new Promise<void>(resolve => { saved = resolve; }));
    fireEvent.click(screen.getAllByRole('button',{name:'Save settings'})[0]);
    await waitFor(() => expect(mocks.saveSettings).toHaveBeenCalledOnce());
    fireEvent.click(light());
    await act(async () => { saved(); });
    await waitFor(() => expect(mocks.saveSettings).toHaveBeenCalledTimes(2));
    expect(mocks.saveSettings).toHaveBeenLastCalledWith({...settings,workspace:'C:\\Workspace',view_backdrop:'light'});
    await waitFor(() => expect(screen.queryByText('Settings unsaved')).toBeNull());
    expect(pressed()).toBe('true');
  });

  it('says so and switches back when the settings cannot be written after all', async () => {
    await start();
    fireEvent.click(screen.getByText('Stub work'));
    mocks.saveSettings.mockRejectedValue({kind:'io',message:'Settings could not be saved',details:'Access is denied.'});
    fireEvent.click(light());
    await finish();
    expect(await screen.findByRole('alert')).toHaveTextContent('Settings could not be saved');
    expect(pressed()).toBe('false');
  });
});
