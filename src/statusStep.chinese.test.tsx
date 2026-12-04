import { act, cleanup, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Settings, TimingReport } from './models';

// The status bar names the running step of a back-end operation in the interface language; the
// timing record keeps the English name.
const mocks = vi.hoisted(() => ({
  sessionRecovery:vi.fn(),dismissRecovery:vi.fn(),autosaveProject:vi.fn(),clearAutosaves:vi.fn(),testSetup:vi.fn(),checkSettingFields:vi.fn(),operationDurations:vi.fn(),detectSettings:vi.fn(),setupStatus:vi.fn(),settings:vi.fn(),saveSettings:vi.fn(),newProject:vi.fn(),saveProject:vi.fn(),openProject:vi.fn(),latestTimings:vi.fn(),logs:vi.fn(),vpkSlots:vi.fn(),setTheme:vi.fn(),saveThemePresets:vi.fn(),
  open:vi.fn(),save:vi.fn(),ask:vi.fn(),
}));
vi.mock('./api', async original => ({...await original<typeof import('./api')>(),isDesktop:() => true,api:mocks}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open:mocks.open,save:mocks.save,ask:mocks.ask}));
vi.mock('@tauri-apps/plugin-opener', () => ({openUrl:vi.fn()}));
vi.mock('@tauri-apps/api/event', () => ({listen:vi.fn(async () => vi.fn())}));
vi.mock('@tauri-apps/api/window', () => ({getCurrentWindow:() => ({onDragDropEvent:async () => vi.fn(),onCloseRequested:async () => vi.fn(),destroy:vi.fn()})}));
vi.mock('./preparation/PreparationPage', () => ({PreparationPage:() => <div/>}));
import { App } from './App';
import { reviewedProject } from './build/testFixtures';
import { setLanguage } from './i18n';

const blank: Settings = {steam:'',deadlock:'',pak:'',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'C:\\Work',last_project:'',blender:''};
const running: TimingReport = {schema_version:1,operation:'Prepare model',run_id:'run',started_utc:new Date().toISOString(),finished_utc:null,status:'running',total_ns:0,events:[],steps:[
  {id:'a',name:'Verify Blender launch',parent_id:null,status:'running',started_utc:new Date().toISOString(),finished_utc:null,inclusive_ns:0,exclusive_ns:0,error:null,reason:null},
]};
const statusText = () => document.querySelector('.statusbar-text')?.textContent ?? '';

beforeEach(() => {
  for (const mock of Object.values(mocks)) mock.mockReset();
  mocks.newProject.mockResolvedValue({path:null,project:structuredClone(reviewedProject)});
  mocks.logs.mockResolvedValue([]); mocks.latestTimings.mockResolvedValue(structuredClone(running));
  mocks.saveSettings.mockResolvedValue(undefined); mocks.operationDurations.mockResolvedValue({});
});
afterEach(async () => { cleanup(); await act(() => setLanguage('en')); });

describe('The status bar step', () => {
  it('names the running step in Chinese', async () => {
    mocks.settings.mockResolvedValue({...blank, language:'zh-CN'});
    await act(() => setLanguage('zh-CN'));
    render(<App/>);
    await screen.findByRole('region',{name:'项目概要'});
    await waitFor(() => expect(statusText()).toContain('检查 Blender 能否启动'));
    expect(running.steps[0].name).toBe('Verify Blender launch');
  });

  it('names it as it came in English', async () => {
    mocks.settings.mockResolvedValue(blank);
    render(<App/>);
    await waitFor(() => expect(statusText()).toContain('Verify Blender launch'));
  });
});
