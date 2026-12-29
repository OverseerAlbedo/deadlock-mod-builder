import { act, cleanup, fireEvent, render, renderHook, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Settings } from './models';

// Where the button of a failure's help leads: the page, and the tab or part of the row the failure names (the App wiring).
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
import { forceMapTextures } from './build/mapTexturesSwitch';
import { openPageTab } from './helpPlaces';
import { rowFailed, useAskedRow } from './askedRow';
import { forgetExtrasTabs } from './extras/extrasTabs';

const settings: Settings = {steam:'',deadlock:'',pak:'',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'',last_project:'',blender:''};
const nav = (name: string) => fireEvent.click(within(screen.getByRole('navigation',{name:'Main navigation'})).getByRole('button',{name}));
beforeEach(() => {
  vi.clearAllMocks(); forgetExtrasTabs();
  for (const mock of Object.values(mocks)) mock.mockReset();
  mocks.newProject.mockResolvedValue({path:null,project:structuredClone(reviewedProject)});
  mocks.settings.mockResolvedValue(settings); mocks.logs.mockResolvedValue([]); mocks.latestTimings.mockResolvedValue(null);
  mocks.ask.mockResolvedValue(true);
  mocks.inspectProject.mockResolvedValue({project:structuredClone(reviewedProject),report:inspected});
});
afterEach(() => { cleanup(); forceMapTextures(null); });
/** Analyze ends with a refusal whose help opens `target`; the page is the one named `from`. */
async function refused(label: string, target: string, message = 'The check stopped', row?: string) {
  const error = {kind:'validation',message,details:'details',help:{cause:'A row cannot be used.',steps:['Look at it.'],action:{label,page:target}}};
  if (row) rowFailed('Probe', row, error);
  mocks.inspectProject.mockRejectedValue(error);
  render(<App/>); await screen.findByLabelText('Project name');
  nav('Build & install');
  fireEvent.click(await screen.findByRole('button',{name:/^(Re-a|A)nalyze project$/}));
  await screen.findByRole('alert');
  // The entry in Notifications opens by itself a moment after the message is on the page.
  await within(screen.getByRole('region',{name:'Notifications'})).findByRole('button',{name:label});
}
const press = (label: string) => fireEvent.click(within(screen.getByRole('region',{name:'Notifications'})).getByRole('button',{name:label}));
const tab = (id: string) => document.getElementById(id);
const selected = async (id: string) => waitFor(() => expect(tab(id)).toHaveAttribute('aria-selected','true'));

describe('The button of a help', () => {
  it.each([['icons'],['audio'],['items'],['objects'],['colors'],['effects']])('opens Extras at its tab %s', async id => {
    await refused('Open Extras',`extras:${id}`); press('Open Extras');
    expect(await screen.findByRole('heading',{name:'Extras',level:1})).toBeInTheDocument();
    await selected(`extras-tab-${id}`);
  });
  it('opens Effects at Replace a file for a row of that list', async () => {
    await refused('Open Extras','extras:effects:replace'); press('Open Extras');
    await selected('extras-tab-effects');
    await waitFor(() => expect(screen.getByRole('radio',{name:'Replace a file'})).toHaveAttribute('aria-checked','true'));
  });
  it('changes the tab of a page that is open already, and leaves the search of a tab that is shown', async () => {
    await refused('Open Extras','extras:icons'); nav('Extras');
    await screen.findByRole('heading',{name:'Extras',level:1});
    fireEvent.click(tab('extras-tab-audio')!); await selected('extras-tab-audio');
    press('Open Extras'); await selected('extras-tab-icons');
    const search = () => document.querySelector<HTMLInputElement>('.extras-search input')!;
    fireEvent.change(search(),{target:{value:'portrait'}});
    press('Open Extras');
    await act(async () => { await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))); });
    expect(search().value).toBe('portrait'); await selected('extras-tab-icons');
  });
  it('opens the page as it opens by itself when it has no such tab', async () => {
    forceMapTextures(false);
    await refused('Open Extras','extras:maps'); press('Open Extras');
    expect(await screen.findByRole('heading',{name:'Extras',level:1})).toBeInTheDocument();
    await act(async () => { await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))); });
    expect(tab('extras-tab-maps')).toBeNull(); await selected('extras-tab-icons');
  });
  it.each([['pose'],['roster'],['name'],['tags'],['abilities']])('opens Select screen at its part %s', async id => {
    await refused('Open Select screen',`select:${id}`); press('Open Select screen');
    expect(await screen.findByRole('heading',{name:'Select screen',level:1})).toBeInTheDocument();
    await selected(`ss-tab-${id}`);
    expect(document.getElementById(`ss-panel-${id}`)).toBeVisible();
  });
  it.each([['materials'],['accessories']])('opens Appearance & weapons at its tab %s', async id => {
    await refused('Open Appearance & weapons',`appearance:${id}`); press('Open Appearance & weapons');
    expect(await screen.findByRole('heading',{name:'Appearance & weapons',level:1})).toBeInTheDocument();
    await waitFor(() => expect(document.querySelector(`.appearance-places [id$="-tab-${id}"]`)).toHaveAttribute('aria-selected','true'));
  });
  it('opens Physics & preview at Tested cloth setup, where the added garment is too', async () => {
    await refused('Open Physics & preview','physics:cloth'); press('Open Physics & preview');
    expect(await screen.findByRole('heading',{name:'Physics & preview',level:1})).toBeInTheDocument();
    await waitFor(() => expect(document.querySelector('.physics-places [id$="-tab-cloth"]')).toHaveAttribute('aria-selected','true'));
  });
  it.each([['The garment file cannot be opened: C:\\files\\coat.fbx: gone', true], ['The tested cloth model cannot be opened: C:\\files\\cloth.vmdl_c: gone', false]])('opens the section of the added garment for a failure about it alone: %s', async (message, opens) => {
    await refused('Open Physics & preview','physics:cloth',message); press('Open Physics & preview');
    await waitFor(() => expect(document.querySelector('.physics-places [id$="-tab-cloth"]')).toHaveAttribute('aria-selected','true'));
    await act(async () => { await new Promise(done => setTimeout(done, 80)); });
    expect(document.querySelector<HTMLDetailsElement>('#added-garment')!.open).toBe(opens);
  });
  it('opens Prepare model as it opens by itself while its Gun tab is not there', async () => {
    await refused('Open Prepare model','prepare:weapon'); press('Open Prepare model');
    expect(await screen.findByRole('heading',{name:/^Prepare model/,level:1})).toBeInTheDocument();
    await act(async () => { await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))); });
    expect(tab('prep-tab-weapon')).toBeNull();
  });
  it('opens the Gun tab of Prepare model once it is there', async () => {
    const button = document.createElement('button'), pressed = vi.fn(); button.id = 'prep-tab-weapon'; button.onclick = pressed;
    document.body.append(button);
    openPageTab('prepare','weapon');
    await waitFor(() => expect(pressed).toHaveBeenCalledOnce()); button.remove();
  });
  it('brings the Other saved rows of Motion into view, and leaves the page at its top without such rows', async () => {
    const shown: Element[] = [];
    Element.prototype.scrollIntoView = function (this: Element) { if (this.closest('.motion-page')) shown.push(this); };
    try {
      const project = structuredClone(reviewedProject);
      project.customization = {...project.customization,animations:[{enabled:true,source:'',target:'models/heroes/a/run.vnmclip_c'}]};
      mocks.newProject.mockResolvedValue({path:null,project});
      await refused('Open Motion','motion:others'); press('Open Motion');
      expect(await screen.findByRole('heading',{name:'Motion',level:1})).toBeInTheDocument();
      const rows = screen.getByRole('heading',{name:'Other saved rows'}).closest('.motion-other-rows');
      await waitFor(() => expect(shown).toEqual([rows]));
      cleanup(); shown.length = 0;
      mocks.newProject.mockResolvedValue({path:null,project:structuredClone(reviewedProject)});
      await refused('Open Motion','motion:others'); press('Open Motion');
      expect(await screen.findByRole('heading',{name:'Motion',level:1})).toBeInTheDocument();
      await act(async () => { await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))); });
      expect(shown).toEqual([]);
    } finally { delete (Element.prototype as Partial<Element>).scrollIntoView; }
  });
  it('chooses the material whose texture the message names', async () => {
    const project = structuredClone(reviewedProject);
    project.materials = {'a/body.vmat': structuredClone(project.materials['body.vmat']), 'b/hair.vmat': structuredClone(project.materials['body.vmat'])};
    mocks.newProject.mockResolvedValue({path:null,project});
    await refused('Open Appearance & weapons','appearance:materials','The texture chosen for b/hair.vmat (color) cannot be opened: C:\\art\\hair.png: not found'); press('Open Appearance & weapons');
    await waitFor(() => expect(document.querySelector('.material-list .selected')).toHaveTextContent('hair'));
  });
  it('shows the top of the page it opens, wherever that page was scrolled before', async () => {
    await refused('Open Motion','motion:others');
    const area = document.querySelector<HTMLElement>('.workspace')!;
    for (const again of [1, 2]) { area.scrollTop = 63 * again; press('Open Motion'); await screen.findByRole('heading',{name:'Motion',level:1}); expect(area.scrollTop).toBe(0); }
  });
  it('asks for the row the failure is of where its message names none, also from the full message', async () => {
    const take = vi.fn(() => true); renderHook(() => useAskedRow('Probe', '.none', take));
    await refused('Open Extras','extras:objects','The file could not be prepared','own/row');
    expect(take).not.toHaveBeenCalled();
    press('Open Extras'); await waitFor(() => expect(take.mock.calls).toEqual([['own/row']]));
    fireEvent.click(within(screen.getByRole('region',{name:'Notifications'})).getAllByRole('button',{name:/details/i})[0]);
    const alert = await waitFor(() => { const found = document.querySelector<HTMLElement>('.error-notice'); expect(found).not.toBeNull(); return found!; });
    fireEvent.click(within(alert).getByRole('button',{name:'Open Extras'}));
    await waitFor(() => expect(take).toHaveBeenCalledTimes(2));
  });
  it.each([
    ['The program chosen as Blender in Settings could not be started', 'Blender executable'], ['The program chosen as Blender in Settings is not Blender', 'Blender executable'], ['Clips are made from an animation with Blender. Choose blender.exe in Settings', 'Blender executable'],
    ['The Workspace folder is too long for Blender: a file the app puts there would have a path of 260 characters, and Blender opens only paths shorter than 260.', 'Workspace folder'],
    ['The path of a file of attached prop 2 (hat.fbx) is too long for Blender: it would have 261 characters in the workspace, and Blender opens only paths shorter than 260.', 'Workspace folder'],
    ['The path of the model file (hero.pmx) is too long for Blender: it would have 261 characters in the workspace, and Blender opens only paths shorter than 260.', 'Workspace folder'],
    ['The model file C:\\models\\hero.fbx is too long for Blender once copied into the workspace: its path there would be 261 characters.', 'Workspace folder'],
    ["The path of hazev2_head.vmat is too long for the game's tools: it has 266 characters, and they open only paths shorter than 260.", 'Workspace folder'],
    ["The Community SDK folder is too deep for the game's tools: the path of walk.vnmclip_c there has 270 characters, and they open only paths shorter than 260.", 'Community SDK'],
    ['Could not read the game archive', 'Deadlock game archive'], ['Item changes are not applied: Could not read the game archive', 'Deadlock game archive'],
    ["Could not read the game's own archive in the Deadlock installation", 'Deadlock installation'], ["Item changes are not applied: Could not read the game's own archive in the Deadlock installation", 'Deadlock installation'],
    ["Could not read the game archive (C:\\Games\\pak01_dir.vpk: Not a supported VPK v1/v2 archive.). Check Settings → Folders and tools → Deadlock game archive (pak01_dir.vpk inside game\\citadel), and let Steam verify the game files.", 'Deadlock game archive'],
  ])('opens Settings with the field that the message is about marked and in sight (%s)', async (message, label) => {
    const rect = vi.spyOn(Element.prototype,'getBoundingClientRect').mockImplementation(function(this: Element) { const area = document.querySelector('main')!, top = this.classList.contains('settings-path-field') ? 960 - area.scrollTop : 0; return {top,bottom:top+90,height:90} as DOMRect; });
    try {
      // The row whose work failed is not what Settings can show.
      await refused('Open Settings','settings',message,'own/row');
      const area = document.querySelector('main')!; Object.defineProperty(area,'clientHeight',{value:1000}); area.style.setProperty('--studio-foot-h','66px');
      press('Open Settings');
      const field = await waitFor(() => { const found = document.querySelector<HTMLElement>('.settings-path-field.asked'); expect(found).not.toBeNull(); return found!; });
      expect(field).toBeVisible(); expect(document.querySelectorAll('.settings-path-field.asked')).toHaveLength(1);
      const path = within(field).getByLabelText(label);
      await waitFor(() => expect(area.scrollTop).toBe(960 - (1000 - 66 - 90) / 2));
      // Another path answers it.
      fireEvent.change(path,{target:{value:'C:\\tools\\blender.exe'}});
      await waitFor(() => expect(document.querySelector('.settings-path-field.asked')).toBeNull());
    } finally { rect.mockRestore(); }
  });
  it('asks for the prop, not for the Workspace folder, when an MMD file is too long where it is', async () => {
    const take = vi.fn(() => true); renderHook(() => useAskedRow('Attached prop', '.none', take));
    await refused('Open Extras','extras:objects','The path of the file of attached prop 2 (hat.pmx) is too long for Blender: it has 261 characters, and Blender opens only paths shorter than 260.');
    press('Open Extras'); await waitFor(() => expect(take.mock.calls).toEqual([['2']]));
  });
  it.each([undefined, "The Model compiler toolset folder is too deep for the game's tools: the path of walk.vnmclip_c there has 270 characters, and they open only paths shorter than 260."])('opens Settings without a mark for a message of no field (%s)', async message => {
    await refused('Open Settings','settings',message); press('Open Settings');
    await screen.findByLabelText('Blender executable');
    expect(document.querySelector('.settings-path-field.asked')).toBeNull();
  });
  it('asks from an older message for the row of that failure, not for the one that failed last', async () => {
    const take = vi.fn(() => true); renderHook(() => useAskedRow('Probe', '.none', take));
    await refused('Open Extras','extras:objects','The file could not be prepared','own/first');
    const newer = {kind:'validation',message:'The file could not be prepared',details:'details',help:{cause:'A row cannot be used.',steps:['Look at it.'],action:{label:'Open Extras',page:'extras:objects'}}};
    rowFailed('Probe', 'own/second', newer); mocks.inspectProject.mockRejectedValue(newer);
    fireEvent.click(await screen.findByRole('button',{name:/^(Re-a|A)nalyze project$/}));
    const list = within(screen.getByRole('region',{name:'Notifications'}));
    await waitFor(() => expect(list.getAllByRole('button',{name:'Open Extras'})).toHaveLength(2));
    // The newest stands first.
    fireEvent.click(list.getAllByRole('button',{name:'Open Extras'})[1]);
    await waitFor(() => expect(take.mock.calls).toEqual([['own/first']]));
    fireEvent.click(list.getAllByRole('button',{name:'Open Extras'})[0]);
    await waitFor(() => expect(take.mock.calls).toEqual([['own/first'],['own/second']]));
  });
  it('does the same from the full message at the top of the page', async () => {
    await refused('Open Select screen','select:tags');
    fireEvent.click(within(screen.getByRole('region',{name:'Notifications'})).getAllByRole('button',{name:/details/i})[0]);
    const alert = await waitFor(() => { const found = document.querySelector<HTMLElement>('.error-notice'); expect(found).not.toBeNull(); return found!; });
    fireEvent.click(within(alert).getByRole('button',{name:'Open Select screen'}));
    expect(await screen.findByRole('heading',{name:'Select screen',level:1})).toBeInTheDocument();
    await selected('ss-tab-tags');
  });
});
