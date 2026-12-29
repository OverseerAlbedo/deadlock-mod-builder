/** The choices of a clip's card while the app reads the hero's assets, which Select screen starts when it opens. */
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import reference from '../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
import type { Project, Settings } from './models';

const mocks = vi.hoisted(() => ({
  sessionRecovery:vi.fn(),dismissRecovery:vi.fn(),restoreAutosave:vi.fn(),autosaveProject:vi.fn(),clearAutosaves:vi.fn(),checkSettingFields:vi.fn(),heroProportions:vi.fn(),operationDurations:vi.fn(),
  inspectProject:vi.fn(),settings:vi.fn(),saveSettings:vi.fn(),newProject:vi.fn(),openProject:vi.fn(),saveProject:vi.fn(),latestTimings:vi.fn(),logs:vi.fn(),vpkSlots:vi.fn(),
  discoverExtras:vi.fn(),motionCatalog:vi.fn(),takenClipCheck:vi.fn(),takenClipHeroes:vi.fn(),takenClipSources:vi.fn(),takenClipReport:vi.fn(),takenClipPreview:vi.fn(),clipPreview:vi.fn(),
}));
vi.mock('./api', async original => ({...await original<typeof import('./api')>(),isDesktop:() => true,api:mocks}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open:vi.fn(),save:vi.fn(),ask:vi.fn()}));
vi.mock('@tauri-apps/api/event', () => ({listen:vi.fn(async () => vi.fn())}));
vi.mock('@tauri-apps/api/window', () => ({getCurrentWindow:() => ({onDragDropEvent:vi.fn(async () => vi.fn()),onCloseRequested:vi.fn(async () => vi.fn()),destroy:vi.fn()})}));
import { App } from './App';
import { forgetTakenState } from './motion/TakeClip';

const HERO = 'models/heroes_wip/sample/sample.vmdl_c', OTHER = 'models/heroes_wip/other/other.vmdl', THEIRS = 'models/heroes_wip/other/clips/wave.vnmclip_c';
const TARGET = 'models/heroes_wip/sample/clips/ui_hero_select.vnmclip_c';
const ENTRY = {path:TARGET,target:TARGET,label:'ui_hero_select',supported:true,skeleton:'models/heroes_wip/sample/sample.vnmskel',frames:11,duration:0.3333,tracks:72,events:0,additive:false,
  name:'Menu screen: hero select',group:'other',graph_named:true,menu_screen:'held'};
const DASH = TARGET.replace('ui_hero_select','dash_ground');
const taken = (target: string) => ({enabled:true,target,allow_shared:false,taken:{hero:OTHER,clip:THEIRS,timing:'stretched',arms:'source',way:'hold'}});
const settings = {steam:'',deadlock:'',pak:'C:\\Deadlock\\pak01_dir.vpk',csdk:'',workspace:'',language:'en'} as unknown as Settings;
const draft = structuredClone(reference.cases[1].expected) as unknown as Project;
const project = {...draft,original_model:HERO,hero_name:'Sample',customization:{...draft.customization,enabled:true,animations:[taken(TARGET),taken(DASH)]}} as unknown as Project;
let loaded: (catalog: unknown) => void = () => undefined;
beforeEach(() => {
  vi.clearAllMocks(); forgetTakenState(); localStorage.clear(); localStorage.setItem('dmb.setupGuideSeen','1'); localStorage.setItem('dmb.uiMode','expert');
  mocks.newProject.mockResolvedValue({path:null,project:structuredClone(project)});
  mocks.settings.mockResolvedValue(settings); mocks.logs.mockResolvedValue([]); mocks.latestTimings.mockResolvedValue(null);
  mocks.discoverExtras.mockReturnValue(new Promise(done => { loaded = done; }));
  mocks.motionCatalog.mockResolvedValue({hero_path:HERO,animations:[ENTRY,{...ENTRY,path:DASH,target:DASH,label:'dash_ground',name:'Dash ground',group:'movement',menu_screen:undefined}]});
  mocks.takenClipCheck.mockResolvedValue({target:TARGET,refusal:null,ways:['once','loop','hold'],places:['hover']});
  mocks.takenClipHeroes.mockResolvedValue([{hero:OTHER,name:'Other',usable:true}]);
  mocks.takenClipSources.mockResolvedValue({target:TARGET,hero:OTHER,clips:[{clip:THEIRS,label:'wave',name:'Wave',group:'other',seconds:1.5,frames:46,rank:0,usable:true}]});
  mocks.takenClipReport.mockReturnValue(new Promise(() => undefined)); mocks.takenClipPreview.mockReturnValue(new Promise(() => undefined));
});
afterEach(cleanup);
const go = (name: string) => fireEvent.click(within(screen.getByRole('navigation',{name:'Main navigation'})).getByRole('button',{name}));
const undo = () => within(document.querySelector<HTMLElement>('header.topbar')!).getByRole('button',{name:'Undo'});
const way = (name: string) => screen.getByRole('button',{name});

describe('A clip’s card while the hero’s assets are read', () => {
  it.each(['Select screen','Motion'])('lets a way of playing and the moment be chosen on %s, and Undo takes them back afterwards', async page => {
    render(<App/>); await screen.findByLabelText('Project name');
    go('Select screen');
    await waitFor(() => expect(mocks.discoverExtras).toHaveBeenCalledTimes(1));
    if (page === 'Motion') { go('Motion'); fireEvent.click(await screen.findByRole('button',{name:/Dash ground/})); }
    const moment = await screen.findByRole('slider',{name:'The moment held (seconds)'});
    await waitFor(() => expect(moment).toBeEnabled());
    fireEvent.change(moment,{target:{value:'0.5'}}); fireEvent.keyUp(moment,{key:'ArrowRight'});
    expect(moment).toHaveValue('0.5');
    const fit = way('Fit it to this animation’s length');
    expect(fit).toBeEnabled();
    fireEvent.click(fit);
    expect(fit).toHaveAttribute('aria-pressed','true');
    // The reading still runs: nothing is taken back until it is over.
    expect(undo()).toBeDisabled();
    await act(async () => loaded({hero_path:HERO,icons:[],audio:[],effects:[],animations:[],variants:[],animation_unavailable:null,warnings:[]}));
    await waitFor(() => expect(undo()).toBeEnabled());
    expect(fit).toHaveAttribute('aria-pressed','true');
    fireEvent.click(undo());
    expect(way('Fit it to this animation’s length')).toHaveAttribute('aria-pressed','false');
    while (!undo().hasAttribute('disabled')) fireEvent.click(undo());
    expect(screen.getByRole('slider',{name:'The moment held (seconds)'})).toHaveValue('0');
    expect(mocks.discoverExtras).toHaveBeenCalledTimes(1);
  });
});
