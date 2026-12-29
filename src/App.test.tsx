import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import reference from '../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
import type { AnalysisResult, Project, Settings, TimingReport } from './models';

const mocks = vi.hoisted(() => ({
  sessionRecovery:vi.fn(),dismissRecovery:vi.fn(),restoreAutosave:vi.fn(),autosaveProject:vi.fn(),clearAutosaves:vi.fn(),testSetup:vi.fn(),prebuildWarnings:vi.fn(),checkSettingFields:vi.fn(),heroProportions:vi.fn(),operationDurations:vi.fn(),buildProject:vi.fn(),  inspectProject:vi.fn(),analyzeMaterials:vi.fn(),importSourcePackage:vi.fn(),detectSettings:vi.fn(),setupStatus:vi.fn(),settings:vi.fn(),saveSettings:vi.fn(),newProject:vi.fn(),openProject:vi.fn(),preparationEarlierLegWay:vi.fn(),preparationHandoffCheck:vi.fn(),saveProject:vi.fn(),saveProjectAs:vi.fn(),analyze:vi.fn(),cancel:vi.fn(),latestTimings:vi.fn(),timings:vi.fn(),logs:vi.fn(),logText:vi.fn(),saveLog:vi.fn(),
  invoke:vi.fn(),setTheme:vi.fn(),open:vi.fn(),save:vi.fn(),ask:vi.fn(),drop:vi.fn(),close:vi.fn(),desktop:true,
  discoverExtras:vi.fn(),nameAreaState:vi.fn(),preview:vi.fn(),previewExtra:vi.fn(),validateAssetPath:vi.fn(),scanInstalledMods:vi.fn(),checkHeroTags:vi.fn(),rebuildHeroTags:vi.fn(),
}));
vi.mock('./api', async original => ({...await original<typeof import('./api')>(),isDesktop:() => mocks.desktop,api:mocks}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open:mocks.open,save:mocks.save,ask:mocks.ask}));
vi.mock('@tauri-apps/api/core', async original => {
  const core=await original<typeof import('@tauri-apps/api/core')>();
  return {...core,invoke:(command:string,args:Record<string,unknown>)=>command==='validate_blender'?mocks.invoke(command,args):core.invoke(command,args)};
});
vi.mock('@tauri-apps/api/event', () => ({listen:vi.fn(async () => vi.fn())}));
vi.mock('@tauri-apps/api/window', () => ({getCurrentWindow:() => ({onDragDropEvent:mocks.drop,onCloseRequested:mocks.close,destroy:vi.fn()})}));
import { App, AUTOSAVE_MS } from './App';
import { inspected, reviewedProject } from './build/testFixtures';
import { version as APP_VERSION } from '../package.json';
import { saveBuildRecord } from './build/changes';
import { resetHeroTags } from './build/heroTagsCheck';
import { refreshTextures, TextureStore } from './preview/textures';

const draft = reference.cases[0].expected as unknown as Project;
const settings: Settings = {steam:'',deadlock:'',pak:'',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'',last_project:'',blender:''};
const timings: TimingReport = {schema_version:1,operation:'DMX analysis',run_id:'test',started_utc:'2026-10-06T00:00:00Z',finished_utc:'2026-10-06T00:00:01Z',status:'succeeded',total_ns:1e9,steps:[],events:[]};
const analyzed: AnalysisResult = {summary:{path:'C:\\Models\\模型.dmx',encoding:'binary 9',format:'model',format_version:22,meshes:[{name:'body',element:1,vertices:100,indexed_vertices:300,weight_values:400,joint_index_values:400,has_skin_weights:true,vertex_attributes:[]}],materials:['body'],material_identities:[],bones:['root'],elements:10},timings};
beforeEach(() => {
  vi.clearAllMocks(); mocks.desktop = true; localStorage.removeItem('dmb.declinedAutosaves'); resetHeroTags(); mocks.checkHeroTags.mockReset();
  mocks.invoke.mockReset();
  mocks.newProject.mockResolvedValue({path:null,project:structuredClone(draft)});
  mocks.settings.mockResolvedValue(settings); mocks.logs.mockResolvedValue([]); mocks.latestTimings.mockResolvedValue(null);
  mocks.drop.mockImplementation(async () => vi.fn()); mocks.close.mockImplementation(async () => vi.fn());
  mocks.ask.mockResolvedValue(true); mocks.analyze.mockResolvedValue(analyzed);
  mocks.saveSettings.mockResolvedValue(undefined);
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); });
/** Shows a section of Settings (layout A: one section at a time). */
const settingsBox = (name: string) => within(screen.getByRole('tablist',{name:'Settings sections'})).getByRole('tab',{name:new RegExp('^'+name+'(\\s|$)')});
const settingsSection = (name: string) => fireEvent.click(settingsBox(name));
describe('Connected desktop workspace', () => {
  it('keeps New and Save as available with discard protection and a separate save destination', async () => {
    const stored = {...structuredClone(draft),name:'Existing Project',customization:{future:{preserved:true}}};
    mocks.open.mockResolvedValue('C:\\Projects\\original.dmb.json');
    mocks.openProject.mockResolvedValue({path:'C:\\Projects\\original.dmb.json',project:stored});
    mocks.save.mockResolvedValue('C:\\Projects\\copy.dmb.json');
    mocks.saveProject.mockImplementation(async (path,project) => ({path,project}));
    // To another file the backend saves a copy with its own id, to be prepared again.
    mocks.saveProjectAs.mockImplementation(async (path,project) => ({document:{path,project:{...project,id:'c'.repeat(32)}},copy:true,prepare_again:true}));
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Open…'}));
    await screen.findByDisplayValue('Existing Project');
    fireEvent.click(screen.getByRole('button',{name:'Save as…'}));
    await waitFor(()=>expect(mocks.saveProjectAs).toHaveBeenCalledWith('C:\\Projects\\copy.dmb.json',stored,'C:\\Projects\\original.dmb.json'));
    expect(mocks.saveProject).not.toHaveBeenCalled();
    expect(mocks.save).toHaveBeenCalledWith(expect.objectContaining({defaultPath:'C:\\Projects\\original.dmb.json'}));
    expect(await screen.findByText('Saved as a copy. Prepare the model again for it, and its ability objects, reload door and clips made from your animation, if any.')).toBeInTheDocument();
    // The first project's autosaves go too: its unsaved changes are in the copy.
    expect(mocks.clearAutosaves).toHaveBeenCalledWith('c'.repeat(32));
    expect(mocks.clearAutosaves).toHaveBeenCalledWith(stored.id);
    // Save of the copy is a plain save to its own file.
    await waitFor(()=>expect(screen.getByRole('button',{name:'Save'})).toBeEnabled());
    fireEvent.click(screen.getByRole('button',{name:'Save'}));
    await waitFor(()=>expect(mocks.saveProject).toHaveBeenCalledWith('C:\\Projects\\copy.dmb.json',expect.objectContaining({id:'c'.repeat(32)})));
    expect(mocks.saveProjectAs).toHaveBeenCalledOnce();
    await waitFor(()=>expect(screen.getByRole('button',{name:'New'})).toBeEnabled());
    fireEvent.change(screen.getByLabelText('Project name'),{target:{value:'Unsaved changes'}});
    mocks.ask.mockResolvedValueOnce(false);
    fireEvent.click(screen.getByRole('button',{name:'New'}));
    await waitFor(()=>expect(mocks.ask).toHaveBeenCalledOnce());
    await waitFor(()=>expect(screen.getByRole('button',{name:'New'})).toBeEnabled());
    expect(mocks.newProject).toHaveBeenCalledTimes(1);
    expect(screen.getByLabelText('Project name')).toHaveValue('Unsaved changes');
    fireEvent.click(screen.getByRole('button',{name:'New'}));
    await waitFor(()=>expect(mocks.newProject).toHaveBeenCalledTimes(2));
    await waitFor(()=>expect(screen.getByLabelText('Project name')).toHaveValue(draft.name));
    expect(screen.getByRole('heading',{name:'Character & model'})).toBeInTheDocument();
  });
  it('names the gun model among what a copy makes again when it left the gun project behind', async () => {
    const stored = {...structuredClone(draft),name:'Existing Project'};
    mocks.open.mockResolvedValue('C:\\Projects\\original.dmb.json');
    mocks.openProject.mockResolvedValue({path:'C:\\Projects\\original.dmb.json',project:stored});
    mocks.save.mockResolvedValue('C:\\Projects\\copy.dmb.json');
    // Nothing prepared to leave behind, only the gun project.
    mocks.saveProjectAs.mockImplementation(async (path,project) => ({document:{path,project:{...project,id:'c'.repeat(32)}},copy:true,prepare_again:false,gun_again:true}));
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Open…'}));
    await screen.findByDisplayValue('Existing Project');
    fireEvent.click(screen.getByRole('button',{name:'Save as…'}));
    expect(await screen.findByText('Saved as a copy. Make its gun model again on Prepare model → Gun.')).toBeInTheDocument();
    // The model and the gun left behind.
    mocks.saveProjectAs.mockImplementation(async (path,project) => ({document:{path,project:{...project,id:'d'.repeat(32)}},copy:true,prepare_again:true,gun_again:true}));
    await waitFor(()=>expect(screen.getByRole('button',{name:'Save as…'})).toBeEnabled());
    fireEvent.click(screen.getByRole('button',{name:'Save as…'}));
    expect(await screen.findByText('Saved as a copy. Prepare the model and its gun model again for it, and its ability objects, reload door and clips made from your animation, if any.')).toBeInTheDocument();
  });
  it('saves a project never saved before with Save as as a plain first save', async () => {
    mocks.save.mockResolvedValue('C:\\Projects\\first.dmb.json');
    mocks.saveProject.mockImplementation(async (path,project) => ({path,project}));
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Save as…'}));
    await waitFor(()=>expect(mocks.saveProject).toHaveBeenCalledWith('C:\\Projects\\first.dmb.json',expect.objectContaining({id:draft.id})));
    expect(mocks.saveProjectAs).not.toHaveBeenCalled();
    expect(await screen.findByText('Project saved')).toBeInTheDocument();
  });
  it('retains all saved project fields while editing the name and saving', async () => {
    const stored = structuredClone(reference.cases[1].expected) as unknown as Project;
    stored.customization = {physics:{enabled:true,source:'cloth.vmdl_c'},future_extension:{values:[1,2,3]}};
    mocks.open.mockResolvedValue('C:\\Projects\\existing.json');
    mocks.openProject.mockResolvedValue({path:'C:\\Projects\\existing.json',project:stored});
    mocks.saveProject.mockImplementation(async (path,project) => ({path,project}));
    render(<App />);
    await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Open…'}));
    await screen.findByDisplayValue('vindicta');
    fireEvent.change(screen.getByLabelText('Project name'),{target:{value:'Vindicta Balanced'}});
    fireEvent.click(screen.getByRole('button',{name:'Save'}));
    await waitFor(() => expect(mocks.saveProject).toHaveBeenCalledOnce());
    expect(mocks.saveProject.mock.calls[0]).toEqual(['C:\\Projects\\existing.json',{...stored,name:'Vindicta Balanced'}]);
    expect(await screen.findByRole('status')).toHaveTextContent('Project saved');
  });
  it('saves a project named in Chinese under that name and suggests it as the file name', async () => {
    mocks.save.mockResolvedValue('C:\\Projects\\角色 2.dmb.json');
    mocks.saveProject.mockImplementation(async (path,project) => ({path,project}));
    render(<App />);
    await screen.findByLabelText('Project name');
    expect(screen.getByText('Start with a letter or a number, in any language. Up to 41 characters, none that a file name cannot hold, such as / : * ?')).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('Project name'),{target:{value:'角色 2'}});
    fireEvent.click(screen.getByRole('button',{name:'Save'}));
    await waitFor(() => expect(mocks.saveProject).toHaveBeenCalledOnce());
    // The suggestion is the name, in the last folder used when there is one.
    expect(mocks.save).toHaveBeenCalledWith(expect.objectContaining({defaultPath:expect.stringMatching(/(^|[\\/])角色 2\.dmb\.json$/)}));
    expect(mocks.saveProject.mock.calls[0]).toEqual(['C:\\Projects\\角色 2.dmb.json',{...draft,name:'角色 2'}]);
    expect(await screen.findByRole('status')).toHaveTextContent('Project saved');
  });
  it('routes native browse and drop through identical Rust analysis and exposes measured timings', async () => {
    mocks.open.mockResolvedValue(analyzed.summary.path);
    render(<App />);
    await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Appearance & weapons'}));
    fireEvent.click(screen.getByRole('button',{name:'Choose model…'}));
    await screen.findByText('✓ Model read');
    expect(mocks.analyze).toHaveBeenCalledWith(analyzed.summary.path);
    expect(screen.getByText('Compatibility validation still required')).toBeInTheDocument();
    const handler = mocks.drop.mock.calls[0][0];
    fireEvent.click(screen.getByRole('button',{name:'Character & model'}));
    act(() => handler({payload:{type:'enter',paths:[analyzed.summary.path],position:{x:1,y:1}}}));
    act(() => handler({payload:{type:'over',position:{x:2,y:2}}}));
    expect(screen.getByRole('button',{name:'Character & model'})).toHaveAttribute('aria-current','page');
    await act(async () => handler({payload:{type:'drop',paths:[analyzed.summary.path],position:{x:1,y:1}}}));
    expect(mocks.analyze).toHaveBeenCalledTimes(2);
    expect(screen.getByRole('button',{name:'Appearance & weapons'})).toHaveAttribute('aria-current','page');
    fireEvent.click(screen.getByRole('button',{name:'Step timings'}));
    expect(screen.getByRole('radio',{name:'Summary'})).toHaveAttribute('aria-checked','true');
    fireEvent.click(screen.getByRole('radio',{name:'Full list'}));
    expect(screen.getByTestId('total-duration')).toHaveTextContent('1.000 s');
    // The choice holds while the app is open: away to another page and back.
    fireEvent.click(screen.getByRole('button',{name:'Character & model'}));
    fireEvent.click(screen.getByRole('button',{name:'Step timings'}));
    expect(screen.getByRole('radio',{name:'Full list'})).toHaveAttribute('aria-checked','true');
    expect(screen.getByTestId('total-duration')).toBeInTheDocument();
  });
  it('puts a dot on the Prepare model step for a model prepared with an earlier version of the app', async () => {
    const project = {...structuredClone(reference.cases[1].expected), dmx:'C:\work\model.dmx', preparation_report:'C:\work\report.json'} as unknown as Project;
    mocks.newProject.mockResolvedValue({path:null,project});
    mocks.preparationEarlierLegWay.mockResolvedValue({prepared:'ankles',now:'shins'});
    render(<App/>);await screen.findByLabelText('Project name');
    const step = screen.getByRole('button',{name:/Prepare model/});
    expect(await within(step).findByTitle('Prepared with an earlier version of the app')).toBeInTheDocument();
    fireEvent.click(step);
    fireEvent.click(screen.getByRole('button',{name:'Keep it as it is'}));
    await waitFor(()=>expect(within(step).queryByTitle('Prepared with an earlier version of the app')).toBeNull());
  });
  it('opens Prepare model from Extras → Colors when the replacement model is not prepared yet', async () => {
    const project = {...structuredClone(reference.cases[1].expected), dmx:'', customization:{enabled:true}} as unknown as Project;
    mocks.newProject.mockResolvedValue({path:null,project});
    mocks.settings.mockResolvedValue(settings);
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Extras'}));
    fireEvent.click(screen.getByRole('tab',{name:/Colors/}));
    expect(screen.getByText('No prepared model yet')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:/Open Prepare model/}));
    expect(screen.getByRole('button',{name:'Prepare model'})).toHaveAttribute('aria-current','page');
  });
  it('asks the Select screen’s questions about the hero again once its assets were read from the game again', async () => {
    const project = structuredClone(reference.cases[1].expected) as unknown as Project;
    mocks.newProject.mockResolvedValue({path:null,project});
    mocks.settings.mockResolvedValue({...settings,pak:'C:\\Deadlock\\pak01_dir.vpk'});
    mocks.nameAreaState.mockResolvedValue({open:false,classes:[],game:{},limits:{}});
    let loaded: (catalog: unknown) => void = () => undefined;
    mocks.discoverExtras.mockReturnValue(new Promise(done => { loaded = done; }));
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Select screen'}));
    await waitFor(() => expect(mocks.discoverExtras).toHaveBeenCalledTimes(1));
    expect(mocks.nameAreaState).toHaveBeenCalledTimes(1);
    await act(async () => loaded({hero_path:project.original_model,icons:[],audio:[],effects:[],animations:[],variants:[],animation_unavailable:null,warnings:[]}));
    await waitFor(() => expect(mocks.nameAreaState).toHaveBeenCalledTimes(2));
  });
  it('keeps Extras and the selected icon mounted while a native image drag crosses the window into its replacement box', async () => {
    const project = structuredClone(reference.cases[1].expected) as unknown as Project;
    const target = 'panorama/images/heroes/hero_test.vtex_c', source = 'C:\\Art\\portrait.png';
    mocks.newProject.mockResolvedValue({path:null,project});
    mocks.settings.mockResolvedValue({...settings,pak:'C:\\Deadlock\\pak01_dir.vpk'});
    mocks.discoverExtras.mockResolvedValue({hero_path:project.original_model,icons:[{path:target,target,label:'Hero portrait',supported:true,width:128,height:128}],audio:[],effects:[],animations:[],variants:[],animation_unavailable:null,warnings:[]});
    mocks.validateAssetPath.mockImplementation(async path => path);
    const header = new TextEncoder().encode(JSON.stringify({mime_type:'image/png',details:{}}));
    const packet = new ArrayBuffer(4+header.length);
    new DataView(packet).setUint32(0,header.length,true);
    new Uint8Array(packet,4).set(header);
    mocks.previewExtra.mockResolvedValue(packet);
    vi.stubGlobal('URL', class extends URL { static createObjectURL() { return 'blob:test-icon'; } static revokeObjectURL() {} });
    vi.stubGlobal('devicePixelRatio',2);
    mocks.save.mockResolvedValue('C:\\Projects\\icon.dmb.json');
    mocks.saveProject.mockImplementation(async (path,project) => ({path,project}));
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Extras'}));
    fireEvent.click(await screen.findByRole('button',{name:/Hero portrait/}));
    const box = screen.getByText('Drop your icon here');
    const hitTest = vi.spyOn(document,'elementFromPoint').mockReturnValue(null);
    const handler = mocks.drop.mock.calls[0][0];
    // Windows sends enter before the cursor reaches the box. The page must
    // remain mounted so hit testing can still find that box on drop.
    act(() => handler({payload:{type:'enter',paths:[source],position:{x:2,y:2}}}));
    act(() => handler({payload:{type:'over',position:{x:4,y:4}}}));
    expect(screen.getByRole('button',{name:'Extras'})).toHaveAttribute('aria-current','page');
    expect(box).toBeInTheDocument();
    act(() => handler({payload:{type:'leave'}}));
    expect(box).toBeInTheDocument();
    act(() => handler({payload:{type:'enter',paths:[source],position:{x:2,y:2}}}));
    hitTest.mockReturnValue(box);
    act(() => handler({payload:{type:'over',position:{x:600,y:400}}}));
    await act(async () => handler({payload:{type:'drop',paths:[source],position:{x:600,y:400}}}));
    expect(hitTest).toHaveBeenLastCalledWith(300,200);
    expect(mocks.validateAssetPath).toHaveBeenCalledExactlyOnceWith(source,'icon');
    expect(screen.getByRole('button',{name:'Extras'})).toHaveAttribute('aria-current','page');
    expect(await screen.findByText('portrait.png',{selector:'.extra-dropzone strong'})).toBeVisible();
    expect(mocks.analyze).not.toHaveBeenCalled();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'Save'}));
    await waitFor(() => expect(mocks.saveProject).toHaveBeenCalledWith('C:\\Projects\\icon.dmb.json',expect.objectContaining({customization:expect.objectContaining({icons:[expect.objectContaining({target,source,fit:'contain'})]})})));
  });
  it('rejects unsupported drops without calling the parser', async () => {
    render(<App />); await screen.findByLabelText('Project name');
    const handler = mocks.drop.mock.calls[0][0];
    act(() => handler({payload:{type:'drop',paths:['C:\\Models\\bad.exe'],position:{x:1,y:1}}}));
    expect(mocks.analyze).not.toHaveBeenCalled();
    // One line at the top; the whole error is one click away.
    expect(screen.getByRole('alert')).toHaveTextContent('Could not import the dropped fileDetails in Notifications.');
    expect(screen.queryByText('Drop one local file with the .dmx extension, or a Blender, GLB, glTF, FBX or MMD (.pmx, .pmd) source.')).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'Show details'}));
    expect(screen.getByRole('alert')).toHaveTextContent('Drop one local file with the .dmx extension, or a Blender, GLB, glTF, FBX or MMD (.pmx, .pmd) source.');
  });
  it('keeps failed-analysis timing evidence and surfaces complete error details', async () => {
    const report = {...timings,status:'failed' as const};
    mocks.analyze.mockRejectedValue({kind:'validation',message:'Model is malformed',details:'Unexpected binary block at byte 500'});
    mocks.open.mockResolvedValue('C:\\Models\\bad.dmx');
    render(<App />); await screen.findByLabelText('Project name');
    mocks.latestTimings.mockResolvedValue(report);
    fireEvent.click(screen.getByRole('button',{name:'Appearance & weapons'}));
    fireEvent.click(screen.getByRole('button',{name:'Choose model…'}));
    await screen.findByRole('alert');
    expect(screen.getByRole('alert')).toHaveTextContent('Model is malformed');
    expect(screen.getByRole('alert')).not.toHaveTextContent('Unexpected binary block at byte 500');
    fireEvent.click(screen.getByRole('button',{name:'Show details'}));
    expect(screen.getByRole('alert')).toHaveTextContent('Unexpected binary block at byte 500');
    fireEvent.click(screen.getByRole('button',{name:'Step timings'}));
    expect(screen.getByText(/Failed/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('radio',{name:'Full list'}));
    expect(screen.getByTestId('total-duration')).toHaveTextContent('1.000 s');
  });
  it('opens the Motion page from the help of a refusal in Simple mode too, where the side bar does not list it', async () => {
    localStorage.setItem('dmb.uiMode','simple');
    mocks.analyze.mockRejectedValue({kind:'validation',message:'Choose an animation belonging to the selected hero: a.vnmclip_c',details:'',help:{cause:'Cause.',steps:['Step.'],action:{label:'Open Motion',page:'motion'}}});
    mocks.open.mockResolvedValue('C:\\Models\\bad.dmx');
    render(<App />); await screen.findByLabelText('Project name');
    expect(screen.queryByRole('button',{name:'Motion'})).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'Appearance & weapons'}));
    fireEvent.click(screen.getByRole('button',{name:'Choose model…'}));
    fireEvent.click((await screen.findAllByRole('button',{name:'Open Motion'}))[0]);
    expect(await screen.findByRole('heading',{name:'Motion',level:1})).toBeInTheDocument();
  });
  it('ends a run that starts no backend operation on its own result, not on an earlier failed operation', async () => {
    const report = {...timings,status:'failed' as const};
    // A failing operation that takes a moment, so its run shows in the status bar.
    mocks.analyze.mockImplementation(()=>new Promise((_,reject)=>setTimeout(()=>reject({kind:'validation',message:'Model is malformed',details:''}),50)));
    mocks.open.mockResolvedValue('C:\\Models\\bad.dmx');
    const { container } = render(<App />); await screen.findByLabelText('Project name');
    mocks.latestTimings.mockResolvedValue(report);
    fireEvent.click(screen.getByRole('button',{name:'Appearance & weapons'}));
    fireEvent.click(screen.getByRole('button',{name:'Choose model…'}));
    await screen.findByRole('alert');
    const status = () => container.querySelector('.statusbar-text');
    await waitFor(()=>expect(status()).toHaveTextContent('Stopped with an error'));
    // New project asks the backend for nothing that writes a timing report: the failed one stays the latest.
    fireEvent.click(screen.getByRole('button',{name:'New'}));
    await waitFor(()=>expect(mocks.newProject).toHaveBeenCalledTimes(2));
    await waitFor(()=>expect(status()).toHaveTextContent('Done'));
    expect(status()).not.toHaveTextContent('Stopped with an error');
  });
  it('imports verified source data and material plans through the native service before saving', async () => {
    const imported={...structuredClone(draft),dmx:'C:\\workspace\\source.dmx',original_model:'models/heroes/test.vmdl',source_overlay:'C:\\workspace\\overlay',expected_dmx_sha256:'a'.repeat(64),customization:{future:{retained:true}}};
    const planned={...imported,materials:{'materials/test.vmat':{preset:'cloth',mode:'generate',confirmed:false,textures:{color:'C:\\textures\\cloth.png'}}}};
    mocks.open.mockResolvedValue('C:\\source-package.zip');mocks.importSourcePackage.mockResolvedValue(imported);mocks.analyzeMaterials.mockResolvedValue(planned);
    mocks.save.mockResolvedValue('C:\\project.json');mocks.saveProject.mockImplementation(async(path,project)=>({path,project}));
    render(<App/>);await screen.findByLabelText('Project name');fireEvent.click(screen.getByRole('button',{name:'Appearance & weapons'}));
    fireEvent.click(screen.getByRole('button',{name:'Import source package…'}));await screen.findByText('Source package imported and verified');
    expect(mocks.importSourcePackage).toHaveBeenCalledWith('C:\\source-package.zip',draft);
    fireEvent.click(screen.getByRole('button',{name:'Analyze materials'}));await screen.findByText('Material analysis complete. Review assignments before building.');
    expect(mocks.analyzeMaterials).toHaveBeenCalledWith(imported);fireEvent.click(screen.getByRole('button',{name:'Save'}));
    await waitFor(()=>expect(mocks.saveProject).toHaveBeenCalledWith('C:\\project.json',planned));
  });
  it('detects real tool paths, shows presence checks, and saves only on request', async () => {
    const detected={...settings,deadlock:'C:\\Deadlock',pak:'C:\\Deadlock\\pak01_dir.vpk'};
    mocks.detectSettings.mockResolvedValue(detected);mocks.setupStatus.mockResolvedValue({files_found:{Deadlock:true,'Resource compiler':false},model_status:'model setup needed'});
    render(<App/>);await screen.findByLabelText('Project name');fireEvent.click(screen.getByRole('button',{name:'Settings'}));settingsSection('Folders and tools');fireEvent.click(screen.getByRole('button',{name:'Detect tools'}));
    await screen.findByText('Detection complete. Review and save settings.');expect(mocks.detectSettings).toHaveBeenCalledWith(settings,[]);expect(screen.getByDisplayValue('C:\\Deadlock')).toBeInTheDocument();
    expect(screen.getByText('Not found')).toBeInTheDocument();expect(mocks.saveSettings).not.toHaveBeenCalled();fireEvent.click(screen.getByRole('button',{name:'Save settings'}));await waitFor(()=>expect(mocks.saveSettings).toHaveBeenCalledWith(detected));
  });
  it('treats a successfully validated Blender path as saved immediately and clears stale validation after editing it', async () => {
    const path = 'C:\\Program Files\\Blender Foundation\\Blender 5.2\\blender.exe';
    mocks.open.mockResolvedValue(path);
    mocks.invoke.mockResolvedValue({path,version:'5.2.2',launch_verified:true,conversion_certified:false});
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));
    settingsSection('Folders and tools');
    fireEvent.click(screen.getByRole('button',{name:'Browse Blender executable'}));
    await waitFor(()=>expect(screen.getByLabelText('Blender executable')).toHaveValue(path));
    expect(screen.getByText('Settings unsaved')).toBeVisible();
    settingsSection('Advanced');
    fireEvent.click(screen.getByText('Tool diagnostics',{selector:'summary span'}));
    fireEvent.click(screen.getByRole('button',{name:'Validate Blender'}));
    await screen.findByText(/Blender 5.2.2 launched successfully and its path is saved/);
    expect(mocks.invoke).toHaveBeenCalledWith('validate_blender',{executable:path});
    await waitFor(()=>expect(screen.queryByText('Settings unsaved')).not.toBeInTheDocument());
    expect(screen.getByRole('button',{name:'Save settings'})).toBeDisabled();
    // Validation commits only Blender natively; the frontend must not write a
    // whole settings snapshot or silently overwrite other pending edits.
    expect(mocks.saveSettings).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));
    expect(screen.queryByText('Tool settings have unsaved changes')).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));
    fireEvent.click(screen.getByText('Tool diagnostics',{selector:'summary span'}));
    fireEvent.click(screen.getByRole('button',{name:'Validate Blender'}));
    await screen.findByText(/Blender 5.2.2 launched successfully and its path is saved/);
    await waitFor(()=>expect(screen.getByRole('button',{name:'Validate Blender'})).toBeEnabled());
    fireEvent.change(screen.getByLabelText('Blender executable'),{target:{value:'C:\\Other Blender\\blender.exe'}});
    expect(screen.queryByText(/Blender 5.2.2 launched successfully and its path is saved/)).not.toBeInTheDocument();
    expect(screen.getByText('Settings unsaved')).toBeVisible();
  });
  it('preserves other pending settings after Blender validation and offers saving them from preparation', async () => {
    const path = 'C:\\Blender 5.2\\blender.exe';
    mocks.invoke.mockResolvedValue({path,version:'5.2.2',launch_verified:true,conversion_certified:false});
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.change(screen.getByLabelText('Project name'),{target:{value:'Keep mapping and cloth project'}});
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));
    fireEvent.change(screen.getByLabelText('Workspace folder'),{target:{value:'C:\\Pending workspace'}});
    fireEvent.change(screen.getByLabelText('Blender executable'),{target:{value:path}});
    settingsSection('Advanced');
    fireEvent.click(screen.getByText('Tool diagnostics',{selector:'summary span'}));
    fireEvent.click(screen.getByRole('button',{name:'Validate Blender'}));
    await screen.findByText(/Blender 5.2.2 launched successfully and its path is saved/);
    expect(screen.getByText('Settings unsaved')).toBeVisible();
    expect(screen.getByLabelText('Workspace folder')).toHaveValue('C:\\Pending workspace');
    expect(mocks.saveSettings).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));
    expect(screen.getByText('Tool settings have unsaved changes')).toBeVisible();
    await waitFor(()=>expect(screen.getByRole('button',{name:'Save settings'})).toBeEnabled());
    fireEvent.click(screen.getByRole('button',{name:'Save settings'}));
    await waitFor(()=>expect(mocks.saveSettings).toHaveBeenCalledWith({...settings,blender:path,workspace:'C:\\Pending workspace'}));
    await waitFor(()=>expect(screen.queryByText('Tool settings have unsaved changes')).not.toBeInTheDocument());
    fireEvent.click(screen.getByRole('button',{name:'Character & model'}));
    expect(screen.getByLabelText('Project name')).toHaveValue('Keep mapping and cloth project');
  });
  it('loads the prepared model by itself with Load 3D previews automatically, once, and not again on either page after a failure', async () => {
    mocks.settings.mockResolvedValue({...settings,auto_previews:true});
    mocks.newProject.mockResolvedValue({path:null,project:{...structuredClone(draft),original_model:'models/heroes_wip/test/test.vmdl',dmx:'C:\\Models\\prepared.dmx'}});
    mocks.preview.mockRejectedValue({kind:'validation',message:'The prepared model could not be read'});
    render(<App/>);await screen.findByLabelText('Project name');
    await act(async()=>{await new Promise(resolve=>setTimeout(resolve,150));});
    // Nothing loads on the other pages.
    expect(mocks.preview).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button',{name:'Appearance & weapons'}));
    await waitFor(()=>expect(mocks.preview).toHaveBeenCalledWith('C:\\Models\\prepared.dmx'));
    expect(await screen.findByText('Preview could not be loaded')).toBeVisible();
    fireEvent.click(screen.getByRole('button',{name:'Physics & preview'}));
    await act(async()=>{await new Promise(resolve=>setTimeout(resolve,150));});
    fireEvent.click(screen.getByRole('button',{name:'Appearance & weapons'}));
    await act(async()=>{await new Promise(resolve=>setTimeout(resolve,150));});
    expect(mocks.preview).toHaveBeenCalledOnce();
  });
  it('saves the two Appearance preferences at once, without the unsaved tool paths', async () => {
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));
    fireEvent.change(screen.getByLabelText('Workspace folder'),{target:{value:'C:\\Pending workspace'}});
    expect(screen.getByLabelText('Default fit for new models')).toHaveValue('preserve_proportions');
    fireEvent.click(screen.getByLabelText('Load 3D previews automatically'));
    fireEvent.change(screen.getByLabelText('Default fit for new models'),{target:{value:'match_target'}});
    // Two quick changes: the second keeps the first.
    await waitFor(()=>expect(mocks.saveSettings).toHaveBeenLastCalledWith({...settings,auto_previews:true,default_fit_mode:'match_target'}));
    expect(mocks.saveSettings).toHaveBeenNthCalledWith(1,{...settings,auto_previews:true});
    expect(screen.getByLabelText('Load 3D previews automatically')).toBeChecked();
    // Only the path is still unsaved.
    expect(screen.getByLabelText('Workspace folder')).toHaveValue('C:\\Pending workspace');
    expect(screen.getByText('Settings unsaved')).toBeVisible();
  });
  it('says in About this build which version it is, its license and where its source code is', async () => {
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'About this build'}));
    const about=document.getElementById('app-about') as HTMLElement;
    expect(about).toHaveTextContent(`Deadlock Mod Builder ${APP_VERSION}`);
    expect(about).toHaveTextContent('GNU Affero General Public License v3.0 or later');
    expect(about).toHaveTextContent(`https://github.com/OverseerAlbedo/deadlock-mod-builder, tag v${APP_VERSION}`);
    expect(about).toHaveTextContent('Third-party notices are in the licenses folder beside the app.');
    expect(about).not.toHaveTextContent(/reported working|qualification/);
  });
  it('saves a new palette theme with the plain D as its window icon', async () => {
    mocks.setTheme.mockResolvedValue(undefined);
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));settingsSection('Appearance');
    fireEvent.click(screen.getByRole('button',{name:'Kelp forest theme'}));
    await waitFor(()=>expect(mocks.setTheme).toHaveBeenCalledWith('kelp-forest','original'));
    await waitFor(()=>expect(document.documentElement.dataset.theme).toBe('kelp-forest'));
    expect(screen.getByRole('button',{name:'Kelp forest theme'})).toHaveAttribute('aria-pressed','true');
  });
  it('opens About this build from the sidebar in Simple mode too', async () => {
    localStorage.setItem('dmb.uiMode','simple');
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'About this build'}));
    await waitFor(()=>expect(document.getElementById('app-about')).toBeInstanceOf(HTMLDetailsElement));
    const about=document.getElementById('app-about') as HTMLDetailsElement;
    await waitFor(()=>expect(about.open).toBe(true));
    // The link selects the section that holds About this build.
    expect(settingsBox('Shortcuts and about')).toHaveAttribute('aria-selected','true');
    expect(about).toBeVisible();
    expect(screen.getByLabelText('Workspace folder')).not.toBeVisible();
    expect(about).toHaveTextContent(`Deadlock Mod Builder ${APP_VERSION}`);
    expect(about).toHaveTextContent('GNU Affero General Public License v3.0 or later');
  });
  it('does not claim Blender is saved when validation cannot persist the path', async () => {
    const path = 'C:\\Blender 5.2\\blender.exe';
    mocks.invoke.mockRejectedValue({kind:'io',message:'Settings could not be saved',details:'The settings folder could not be written.'});
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));
    fireEvent.change(screen.getByLabelText('Blender executable'),{target:{value:path}});
    settingsSection('Advanced');
    fireEvent.click(screen.getByText('Tool diagnostics',{selector:'summary span'}));
    fireEvent.click(screen.getByRole('button',{name:'Validate Blender'}));
    expect(await screen.findByRole('alert')).toHaveTextContent('Settings could not be saved');
    expect(screen.queryByText(/launched successfully and its path is saved/)).not.toBeInTheDocument();
    expect(screen.getByText('Settings unsaved')).toBeVisible();
    expect(screen.getByLabelText('Blender executable')).toHaveValue(path);
    expect(mocks.saveSettings).not.toHaveBeenCalled();
  });
  it('opens the new-user guide from Settings and keeps the current project intact', async () => {
    render(<App/>); await screen.findByLabelText('Project name');
    fireEvent.change(screen.getByLabelText('Project name'),{target:{value:'Vindicta Balanced'}});
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));
    fireEvent.click(screen.getByRole('button',{name:'Open new-user setup'}));
    expect(screen.getByRole('heading',{name:'New-user setup'})).toBeInTheDocument();
    expect(screen.getByText('Vindicta Balanced',{selector:'dd'})).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'2. Game and tools'}));
    expect(screen.getByRole('button',{name:'Detect tools'})).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'Back to Settings'}));
    expect(screen.getAllByLabelText('Workspace folder')).toHaveLength(1);
    fireEvent.click(screen.getByRole('button',{name:'Open new-user setup'}));
    expect(screen.getByRole('button',{name:'2. Game and tools'})).toHaveAttribute('aria-current','step');
    fireEvent.click(screen.getByRole('button',{name:'4. Hair and cloth'}));
    expect(screen.getByText('Fine-tune movement',{selector:'strong'})).toBeInTheDocument();
    expect(screen.queryByText(/Vindicta R12/)).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'Open Physics'}));
    expect(screen.getByRole('heading',{name:'Physics & preview'})).toBeInTheDocument();
    // The guide stays in the sidebar while it is in progress, at the step left off.
    const guide=screen.getByRole('button',{name:'New-user setup'});
    expect(guide.closest('.nav-group')?.textContent).toContain('Getting started');
    fireEvent.click(guide);
    expect(screen.getByRole('button',{name:'4. Hair and cloth'})).toHaveAttribute('aria-current','step');
    fireEvent.click(screen.getByRole('button',{name:'5. Build'}));
    fireEvent.click(screen.getByRole('button',{name:'Done'}));
    expect(screen.getByRole('heading',{name:'Character & model'})).toBeInTheDocument();
    expect(screen.queryByRole('button',{name:'New-user setup'})).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));
    fireEvent.click(screen.getByRole('button',{name:'Open new-user setup'}));
    expect(screen.getByRole('button',{name:'New-user setup'})).toBeInTheDocument();
    expect(mocks.saveSettings).not.toHaveBeenCalled();
    expect(mocks.newProject).toHaveBeenCalledTimes(1);
  });
  it('does not load fake backend data when opened in an ordinary browser', () => {
    mocks.desktop = false;
    render(<App />);
    expect(screen.getByText('Desktop connection required')).toBeInTheDocument();
    expect(mocks.newProject).not.toHaveBeenCalled();
    expect(screen.getByRole('button',{name:'Open…'})).toBeDisabled();
    expect(screen.queryByRole('button',{name:'Build Mod'})).not.toBeInTheDocument();
  });
  it('saves and checks tools before finishing without a first project or losing the draft', async () => {
    const complete = {files_found:{Deadlock:true,'Original VPK':true,CSDK:true,'Resource compiler':true,'Source 2 Viewer CLI':true},model_status:'model files found',model_files_found:true};
    mocks.setupStatus.mockResolvedValue(complete);
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.change(screen.getByLabelText('Project name'),{target:{value:'Keep My Project'}});
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));fireEvent.click(screen.getByRole('button',{name:'Open new-user setup'}));fireEvent.click(screen.getByRole('button',{name:'2. Game and tools'}));
    fireEvent.change(screen.getByLabelText('Workspace folder'),{target:{value:'C:\\ModWorkspace'}});
    expect(screen.getByRole('button',{name:'Done for now'})).toBeDisabled();
    fireEvent.click(screen.getByRole('button',{name:'Save and check tools'}));
    await screen.findByRole('heading',{name:'Tool locations checked · settings saved'});
    expect(mocks.saveSettings).toHaveBeenCalledWith({...settings,workspace:'C:\\ModWorkspace'});
    expect(mocks.saveSettings.mock.invocationCallOrder[0]).toBeLessThan(mocks.setupStatus.mock.invocationCallOrder[0]);
    fireEvent.click(screen.getByRole('button',{name:'Done for now'}));
    expect(screen.getByLabelText('Project name')).toHaveValue('Keep My Project');
    expect(mocks.newProject).toHaveBeenCalledTimes(1);expect(mocks.analyze).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));fireEvent.click(screen.getByRole('button',{name:'Open new-user setup'}));
    fireEvent.click(screen.getByRole('button',{name:'Continue to first project'}));
    expect(screen.getByRole('button',{name:'3. Character and model'})).toHaveAttribute('aria-current','step');
    expect(screen.getByRole('heading',{name:'Choose a character and replacement model'})).toBeInTheDocument();
  });
  it('keeps unsaved tool edits in the guide when saving fails', async () => {
    mocks.saveSettings.mockRejectedValue({kind:'validation',message:'Settings are read-only',details:'Settings could not be saved.'});
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));fireEvent.click(screen.getByRole('button',{name:'Open new-user setup'}));fireEvent.click(screen.getByRole('button',{name:'2. Game and tools'}));
    fireEvent.change(screen.getByLabelText('Workspace folder'),{target:{value:'C:\\ModWorkspace'}});
    fireEvent.click(screen.getByRole('button',{name:'Save and check tools'}));await screen.findByRole('alert');
    expect(mocks.setupStatus).not.toHaveBeenCalled();
    expect(screen.getByRole('button',{name:'Done for now'})).toBeDisabled();
    expect(screen.getByRole('button',{name:'Continue to first project'})).toBeDisabled();
    expect(screen.getByLabelText('Workspace folder')).toHaveValue('C:\\ModWorkspace');
  });
  it('clears prior setup success after a failed recheck or edited path', async () => {
    mocks.settings.mockResolvedValue({...settings,workspace:'C:\\ModWorkspace'});
    mocks.setupStatus.mockResolvedValue({files_found:{Deadlock:true,'Original VPK':true,CSDK:true,'Resource compiler':true,'Source 2 Viewer CLI':true},model_status:'model files found',model_files_found:true});
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));fireEvent.click(screen.getByRole('button',{name:'Open new-user setup'}));fireEvent.click(screen.getByRole('button',{name:'2. Game and tools'}));
    fireEvent.click(screen.getByRole('button',{name:'Save and check tools'}));await screen.findByRole('heading',{name:'Tool locations checked · settings saved'});
    mocks.setupStatus.mockRejectedValue({kind:'validation',message:'Tool check unavailable',details:'Could not read tool files.'});
    fireEvent.click(screen.getByRole('button',{name:'Save and check tools'}));await screen.findByRole('alert');
    expect(screen.queryByRole('heading',{name:'Tool locations checked · settings saved'})).not.toBeInTheDocument();
    expect(screen.getByRole('heading',{name:'Check your tool locations'})).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('Source 2 Viewer CLI'),{target:{value:'C:\\AnotherReader.exe'}});
    expect(screen.getByRole('heading',{name:'Save your settings to finish this stage'})).toBeInTheDocument();
    expect(screen.getByRole('button',{name:'Done for now'})).toBeDisabled();
  });
  it('invalidates readiness after project edits and clears a prior approval when reanalysis fails', async () => {
    mocks.newProject.mockResolvedValue({path:null,project:structuredClone(reviewedProject)});
    mocks.inspectProject.mockResolvedValue({project:structuredClone(reviewedProject),report:inspected});
    render(<App/>);await screen.findByLabelText('Project name');
    const navigate=(name:string)=>fireEvent.click(within(screen.getByRole('navigation',{name:'Main navigation'})).getByRole('button',{name}));
    navigate('Build & install');fireEvent.click(screen.getByRole('button',{name:'Analyze project'}));
    await screen.findByText('Ready to build',{exact:true});
    expect(mocks.inspectProject).toHaveBeenCalledWith(reviewedProject);
    navigate('Character & model');fireEvent.change(screen.getByLabelText('Project name'),{target:{value:'Changed project'}});
    navigate('Build & install');expect(screen.queryByText('Ready to build',{exact:true})).not.toBeInTheDocument();
    mocks.inspectProject.mockRejectedValue({kind:'validation',message:'Source input changed',details:'Fresh native validation failed.'});
    fireEvent.click(screen.getByRole('button',{name:'Analyze project'}));await screen.findByRole('alert');
    expect(screen.getByRole('alert')).toHaveTextContent('Source input changed');
    fireEvent.click(screen.getByRole('button',{name:'Show details'}));
    expect(screen.getByRole('alert')).toHaveTextContent('Fresh native validation failed');
    expect(screen.queryByText('Ready to build',{exact:true})).not.toBeInTheDocument();
    expect(screen.getByText('Analyze to check compatibility')).toBeInTheDocument();
  });
  it('keeps the analysis when saved settings name the same tools, and drops it when a tool changes', async () => {
    mocks.settings.mockResolvedValue({...settings,source2viewer:'C:/Tools/Viewer/Source2Viewer-CLI.exe'});
    mocks.newProject.mockResolvedValue({path:null,project:structuredClone(reviewedProject)});
    mocks.inspectProject.mockResolvedValue({project:structuredClone(reviewedProject),report:inspected});
    render(<App/>);await screen.findByLabelText('Project name');
    const navigate=(name:string)=>fireEvent.click(within(screen.getByRole('navigation',{name:'Main navigation'})).getByRole('button',{name}));
    navigate('Build & install');fireEvent.click(screen.getByRole('button',{name:'Analyze project'}));
    await screen.findByText('Ready to build',{exact:true});
    const save=async(value:string)=>{
      fireEvent.click(screen.getByRole('button',{name:'Settings'}));settingsSection('Folders and tools');
      fireEvent.change(screen.getByLabelText('Source 2 Viewer CLI'),{target:{value}});
      await waitFor(()=>expect(screen.getByRole('button',{name:'Save settings'})).toBeEnabled());
      fireEvent.click(screen.getByRole('button',{name:'Save settings'}));
      await waitFor(()=>expect(mocks.saveSettings).toHaveBeenLastCalledWith(expect.objectContaining({source2viewer:value})));
      await waitFor(()=>expect(screen.getByRole('button',{name:'Save settings'})).toBeDisabled());
      navigate('Build & install');
    };
    // The same file written with the other slashes: nothing the analysis read has changed.
    await save('C:\\Tools\\Viewer\\Source2Viewer-CLI.exe');
    expect(await screen.findByText('Ready to build',{exact:true})).toBeInTheDocument();
    // Another tool: the analysis is out of date.
    await save('C:\\Other\\Source2Viewer-CLI.exe');
    expect(screen.queryByText('Ready to build',{exact:true})).not.toBeInTheDocument();
  });
  it('opens the project an installed mod was built from as Open… does, asking about unsaved changes first', async () => {
    const stored = {...structuredClone(draft),name:'Built project'};
    const file = 'C:\\Projects\\built.dmb.json';
    mocks.openProject.mockResolvedValue({path:file,project:stored});
    mocks.scanInstalledMods.mockResolvedValue([{path:'C:\\Game\\addons\\pak05_dir.vpk',file:'pak05_dir.vpk',bytes:1048576,status:'no_hero_model',note:'',models:[],identity:`vpk-tree-v1:${'a'.repeat(64)}`,
      contents:{files:2,kinds:{sound:2},heroes:[{name:'Haze',files:2}],every_hero:0,unattributed:0,ability_objects:[],samples:{}},shared:[],label:null,
      made:{project_id:'b'.repeat(32),project_name:'Built project',hero:'Haze',project_file:file,source:'install'}}]);
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.change(screen.getByLabelText('Project name'),{target:{value:'Unsaved changes'}});
    fireEvent.click(within(screen.getByRole('navigation',{name:'Main navigation'})).getByRole('button',{name:'Build & install'}));
    fireEvent.click(await screen.findByRole('tab',{name:/^Installed mods/}));
    fireEvent.click(await screen.findByRole('button',{name:'Check installed mods'}));
    fireEvent.click(await screen.findByRole('button',{name:/Details/}));
    // Keeping the unsaved changes opens nothing.
    mocks.ask.mockResolvedValueOnce(false);
    fireEvent.click(screen.getByRole('button',{name:'Open its project'}));
    await waitFor(()=>expect(mocks.ask).toHaveBeenCalledOnce());
    expect(mocks.ask.mock.calls[0][0]).toContain('unsaved changes');
    expect(mocks.openProject).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button',{name:'Open its project'}));
    await waitFor(()=>expect(mocks.openProject).toHaveBeenCalledWith(file));
    expect(mocks.open).not.toHaveBeenCalled();
    expect(await screen.findByDisplayValue('Built project')).toBeInTheDocument();
  });

});

describe('Phase 1 helpers in the app', () => {
  it('opens the setup guide on first start, and once per session when a required path is wrong', async () => {
    localStorage.removeItem('dmb.setupGuideSeen');
    render(<App/>);
    expect(await screen.findByRole('heading',{name:'New-user setup'})).toBeInTheDocument();
    expect(localStorage.getItem('dmb.setupGuideSeen')).toBe('1');
    cleanup(); sessionStorage.clear();
    mocks.checkSettingFields.mockResolvedValue([{field:'csdk',state:'problem',message:'Nested'}]);
    render(<App/>);
    expect(await screen.findByRole('heading',{name:'New-user setup'})).toBeInTheDocument();
    expect(screen.getByRole('button',{name:'2. Game and tools'})).toHaveAttribute('aria-current','step');
    cleanup();
    render(<App/>);await screen.findByLabelText('Project name');
    expect(screen.queryByRole('heading',{name:'New-user setup'})).not.toBeInTheDocument();
  });
  it('opens the six steps with Ctrl+1 to Ctrl+6, Mesh mapping fourth', async () => {
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.keyDown(window,{key:'6',ctrlKey:true});
    expect(await screen.findByRole('heading',{name:'Build & install'})).toBeInTheDocument();
    fireEvent.keyDown(window,{key:'4',ctrlKey:true});
    expect(await screen.findByRole('heading',{name:'Mesh mapping'})).toBeInTheDocument();
    expect(screen.getByText('Step 4 of 6')).toBeVisible();
    fireEvent.keyDown(window,{key:'5',ctrlKey:true});
    expect(await screen.findByRole('heading',{name:'Physics & preview'})).toBeInTheDocument();
    fireEvent.keyDown(window,{key:'1',ctrlKey:true});
    expect(await screen.findByRole('heading',{name:'Character & model'})).toBeInTheDocument();
  });
  it('shows the proportion notice when the hero has extreme proportions', async () => {
    mocks.heroProportions.mockResolvedValue({extremes:['arms'],arm_left:0.955,arm_right:1.19,legs:1.825});
    mocks.newProject.mockResolvedValue({path:null,project:{...structuredClone(draft),original_model:'models/heroes_staging/shiv/shiv.vmdl_c',hero_name:'shiv'}});
    render(<App/>);
    expect(await screen.findByRole('note')).toHaveTextContent('a long right arm');
  });
});

describe('Simple and Expert interface', () => {
  it('starts Simple with the six steps and Extras, and the top bar switches to Expert', async () => {
    localStorage.removeItem('dmb.uiMode');
    render(<App/>);await screen.findByLabelText('Project name');
    for (const name of ['Motion','Step timings']) expect(screen.queryByRole('button',{name})).not.toBeInTheDocument();
    // Extras and Select screen (and their section) stay in Simple; Motion is Expert only.
    expect(screen.getByRole('button',{name:'Extras'})).toBeInTheDocument();
    expect(screen.getByRole('button',{name:'Select screen'})).toBeInTheDocument();
    expect(screen.getByText('More customization')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));
    expect(screen.queryByText('Tool diagnostics',{selector:'summary span'})).not.toBeInTheDocument();
    fireEvent.click(within(screen.getByRole('radiogroup',{name:'Interface mode'})).getByRole('radio',{name:'Expert'}));
    expect(screen.getByRole('button',{name:'Extras'})).toBeInTheDocument();
    expect(screen.getByRole('button',{name:'Motion'})).toBeInTheDocument();
    expect(screen.getByText('More customization')).toBeInTheDocument();
    expect(screen.getByText('Tool diagnostics',{selector:'summary span'})).toBeInTheDocument();
    expect(localStorage.getItem('dmb.uiMode')).toBe('expert');
  });
});

describe('Build & install and the check of the prepared model', () => {
  const FIT='Model fitting changed since this model was prepared. Open Prepare model and click Prepare model again before building or exporting a corrected scene.';
  const refused={state:'refused',error:{kind:'validation',message:FIT,details:'',help:null}};
  const step=()=>within(screen.getByRole('navigation',{name:'Main navigation'})).getByRole('button',{name:'Build & install'});
  async function analyzedProject() {
    mocks.newProject.mockResolvedValue({path:null,project:structuredClone(reviewedProject)});
    mocks.inspectProject.mockResolvedValue({project:structuredClone(reviewedProject),report:inspected});
    mocks.preparationHandoffCheck.mockResolvedValue({state:'passes'});mocks.prebuildWarnings.mockResolvedValue([]);
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(step());fireEvent.click(screen.getByRole('button',{name:'Analyze project'}));
    await screen.findByText('Ready to build',{exact:true});
  }
  afterEach(()=>{localStorage.removeItem('dmb.lastBuild.'+reviewedProject.id);mocks.preparationHandoffCheck.mockReset();mocks.inspectProject.mockReset();mocks.buildProject.mockReset();mocks.prebuildWarnings.mockReset();});
  it('starts no build on Ctrl+B from another page when the check then refuses, and one when it passes', async () => {
    await analyzedProject();
    for(const answer of [refused,{state:'passes'}]){
      fireEvent.click(within(screen.getByRole('navigation',{name:'Main navigation'})).getByRole('button',{name:'Prepare model'}));
      let reply:(value:unknown)=>void=()=>undefined;
      mocks.preparationHandoffCheck.mockImplementation(()=>new Promise(resolve=>{reply=resolve;}));
      const asked=mocks.preparationHandoffCheck.mock.calls.length;
      fireEvent.keyDown(window,{key:'b',ctrlKey:true});
      await waitFor(()=>expect(mocks.preparationHandoffCheck.mock.calls.length).toBeGreaterThan(asked));
      await act(async()=>{await new Promise(done=>setTimeout(done,20));});
      expect(screen.getByRole('button',{name:'Build mod'})).toBeDisabled();
      expect(mocks.buildProject).not.toHaveBeenCalled();
      await act(async()=>{reply(answer);await new Promise(done=>setTimeout(done,20));});
      if(answer===refused)expect(mocks.buildProject).not.toHaveBeenCalled();
      else await waitFor(()=>expect(mocks.buildProject).toHaveBeenCalledOnce());
    }
  });
  it('gives Mesh mapping no done mark while no part shows an attached prop', async () => {
    const mapping = () => within(screen.getByRole('navigation',{name:'Main navigation'})).getByRole('button',{name:/Mesh mapping/});
    await analyzedProject();
    await waitFor(()=>expect(mapping()).toHaveClass('nav-done'));
    mocks.inspectProject.mockResolvedValue({project:structuredClone(reviewedProject),report:{...inspected,needs_review:true,attached_props:['prop_01_Hat'],attached_props_left_out:['prop_01_Hat']}});
    fireEvent.click(screen.getByRole('button',{name:/^Re-analyze project$/}));
    expect((await screen.findAllByText(/No part of the hero shows your attached prop: prop_01_Hat/)).length).toBeGreaterThan(0);
    expect(mapping()).not.toHaveClass('nav-done');
  });
  it('takes the done mark off the step while a build would refuse the prepared model', async () => {
    await analyzedProject();
    mocks.buildProject.mockResolvedValue({project:structuredClone(reviewedProject),result:{compiled:true,vpk:'C:\\out\\pak05_dir.vpk',installed:null,manifest:null,prepared:null}});
    await waitFor(()=>expect(screen.getByRole('button',{name:'Build mod'})).toBeEnabled());
    fireEvent.click(screen.getByRole('button',{name:'Build mod'}));
    await waitFor(()=>expect(step()).toHaveClass('nav-done'));
    mocks.preparationHandoffCheck.mockResolvedValue(refused);
    fireEvent.click(within(screen.getByRole('navigation',{name:'Main navigation'})).getByRole('button',{name:'Character & model'}));
    fireEvent.change(screen.getByLabelText('Project name'),{target:{value:'Changed'}});
    await waitFor(()=>expect(step()).not.toHaveClass('nav-done'));
    mocks.preparationHandoffCheck.mockResolvedValue({state:'passes'});
    fireEvent.change(screen.getByLabelText('Project name'),{target:{value:'Changed back'}});
    await waitFor(()=>expect(step()).toHaveClass('nav-done'));
  });
  it('marks the step done from the build kept on this PC while nothing changed since it, whichever session built it', async () => {
    const stored={...structuredClone(reviewedProject),build_vpk:true};
    mocks.preparationHandoffCheck.mockResolvedValue({state:'passes'});
    mocks.newProject.mockResolvedValue({path:null,project:stored});
    mocks.open.mockResolvedValue('C:\\Projects\\built.dmb.json');
    mocks.openProject.mockResolvedValue({path:'C:\\Projects\\built.dmb.json',project:structuredClone(stored)});
    render(<App/>);await screen.findByLabelText('Project name');
    expect(step()).not.toHaveClass('nav-done');
    saveBuildRecord(structuredClone(stored));
    fireEvent.click(screen.getByRole('button',{name:'Open…'}));
    await waitFor(()=>expect(step()).toHaveClass('nav-done'));
    cleanup();
    // Built from other choices: not this project as it is now.
    saveBuildRecord({...structuredClone(stored),vpk_number:stored.vpk_number+1});
    render(<App/>);await screen.findByLabelText('Project name');
    expect(step()).not.toHaveClass('nav-done');
    cleanup();
    // The last build made no VPK.
    saveBuildRecord({...structuredClone(stored),build_vpk:false});
    mocks.newProject.mockResolvedValue({path:null,project:{...stored,build_vpk:false}});
    render(<App/>);await screen.findByLabelText('Project name');
    expect(step()).not.toHaveClass('nav-done');
  });
});

describe('Gun file before automatic preparation', () => {
  it('asks for a separate gun file first, so it is prepared together with the character', async () => {
    mocks.newProject.mockResolvedValue({path:null,project:{...structuredClone(draft),original_model:'models/heroes_staging/haze/haze.vmdl_c',hero_name:'haze'}});
    mocks.open.mockResolvedValueOnce('C:\Models\hero.blend').mockResolvedValueOnce('C:\Models\gun.blend');
    mocks.validateAssetPath.mockImplementation(async (path:string) => path);
    const seen:string[] = [];const listener=(event:Event)=>seen.push((event as CustomEvent<{path:string}>).detail.path);
    window.addEventListener('dmb-model-source', listener);
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getAllByRole('button',{name:'Choose model file…'})[0]);
    await waitFor(()=>expect(seen).toEqual(['C:\Models\hero.blend']));
    // Three paragraphs: the gun in the character's file, the gun in its own file, and where to change it later.
    expect(mocks.ask).toHaveBeenCalledWith(['Gun in the same file as your character? Click “Continue”: the app finds it by itself.','Gun in a file of its own? Click “Choose gun file…” and it is prepared together with your character.','You can check, add or change the gun later on the Gun tab.'].join('\n\n'),expect.objectContaining({title:'Your gun',okLabel:'Choose gun file…',cancelLabel:'Continue'}));
    expect(mocks.validateAssetPath).toHaveBeenCalledWith('C:\Models\gun.blend','weapon');
    window.removeEventListener('dmb-model-source', listener);
  });
  it('ignores further clicks on Choose model file… while its gun question is open', async () => {
    mocks.newProject.mockResolvedValue({path:null,project:{...structuredClone(draft),original_model:'models/heroes_staging/haze/haze.vmdl_c',hero_name:'haze'}});
    mocks.open.mockResolvedValueOnce('C:\\Models\\hero.blend');
    let answer:(value:boolean)=>void = () => undefined;
    mocks.ask.mockImplementationOnce(() => new Promise<boolean>(resolve => { answer = resolve; }));
    const seen:string[] = [];const listener=(event:Event)=>seen.push((event as CustomEvent<{path:string}>).detail.path);
    window.addEventListener('dmb-model-source', listener);
    render(<App/>);await screen.findByLabelText('Project name');
    const button = screen.getAllByRole('button',{name:'Choose model file…'})[0];
    fireEvent.click(button);
    await waitFor(()=>expect(mocks.ask).toHaveBeenCalledOnce());
    fireEvent.click(button);fireEvent.click(button);
    await act(async () => { await Promise.resolve(); });
    expect(mocks.open).toHaveBeenCalledOnce();
    expect(mocks.ask).toHaveBeenCalledOnce();
    await act(async () => { answer(false); });
    await waitFor(()=>expect(seen).toEqual(['C:\\Models\\hero.blend']));
    window.removeEventListener('dmb-model-source', listener);
  });
  it('takes a dropped MMD model like any other source, and offers MMD files in the pickers', async () => {
    mocks.newProject.mockResolvedValue({path:null,project:{...structuredClone(draft),original_model:'models/heroes_staging/haze/haze.vmdl_c',hero_name:'haze'}});
    mocks.ask.mockResolvedValue(false);
    const seen:string[] = [];const listener=(event:Event)=>seen.push((event as CustomEvent<{path:string}>).detail.path);
    window.addEventListener('dmb-model-source', listener);
    render(<App/>);await screen.findByLabelText('Project name');
    // The model picker and the gun picker list .pmx and .pmd.
    mocks.ask.mockResolvedValueOnce(true);
    mocks.open.mockResolvedValueOnce('C:\\Models\\hero.pmx').mockResolvedValueOnce(null);
    fireEvent.click(screen.getAllByRole('button',{name:'Choose model file…'})[0]);
    await waitFor(()=>expect(seen).toEqual(['C:\\Models\\hero.pmx']));
    expect(mocks.open).toHaveBeenCalledTimes(2);
    for (const [options] of mocks.open.mock.calls) expect(options.filters[0].extensions).toEqual(expect.arrayContaining(['pmx','pmd']));
    // Dropped anywhere, an MMD model starts preparation like a Blender file.
    const handler = mocks.drop.mock.calls[0][0];
    act(() => handler({payload:{type:'drop',paths:['C:\\Models\\キャラ.PMX'],position:{x:1,y:1}}}));
    await waitFor(()=>expect(seen).toEqual(['C:\\Models\\hero.pmx','C:\\Models\\キャラ.PMX']));
    act(() => handler({payload:{type:'drop',paths:['C:\\Models\\old.pmd'],position:{x:1,y:1}}}));
    await waitFor(()=>expect(seen).toEqual(['C:\\Models\\hero.pmx','C:\\Models\\キャラ.PMX','C:\\Models\\old.pmd']));
    expect(mocks.analyze).not.toHaveBeenCalled();
    window.removeEventListener('dmb-model-source', listener);
  });
});

describe('Autosave and recovery', () => {
  it('offers the newest autosave after a crash and restores it as unsaved changes', async () => {
    mocks.sessionRecovery.mockResolvedValue({unclean:true,autosaves:[{file:'1760000000000.json',id:draft.id,name:'Crashed Sample',path:'C:\Projects\sample.dmb.json',saved_ms:1760000000000}]});
    mocks.restoreAutosave.mockResolvedValue({path:'C:\Projects\sample.dmb.json',project:{...structuredClone(draft),name:'Crashed Sample'}});
    render(<App/>);
    await waitFor(()=>expect(screen.getByLabelText('Project name')).toHaveValue('Crashed Sample'));
    expect(mocks.ask).toHaveBeenCalledWith(expect.stringContaining('did not close normally'),expect.objectContaining({okLabel:'Restore'}));
    expect(mocks.restoreAutosave).toHaveBeenCalledWith(draft.id,'1760000000000.json');
    expect(mocks.dismissRecovery).toHaveBeenCalled();
    expect(screen.getByLabelText('Unsaved project changes')).toBeInTheDocument();
  });
  it('says that a request for memory failed, in the offer of the autosave or, without one, as a notification', async () => {
    const line = /request for memory failed/, autosave = {file:'1760000000000.json',id:draft.id,name:'Sample',path:null,saved_ms:1760000000000};
    mocks.ask.mockResolvedValue(false);
    mocks.sessionRecovery.mockResolvedValue({unclean:true,memory_refused:true,autosaves:[autosave]});
    render(<App/>);
    await waitFor(()=>expect(mocks.ask).toHaveBeenCalledWith(expect.stringMatching(/did not close normally\. A request for memory failed before that; the PC may have been out of memory\. Restore the unsaved changes to “Sample”/),expect.objectContaining({okLabel:'Restore'})));
    await waitFor(()=>expect(mocks.dismissRecovery).toHaveBeenCalledTimes(1));
    expect(screen.queryAllByText(line)).toHaveLength(0);
    cleanup(); mocks.ask.mockClear();
    let answer!: (value: unknown) => void;
    mocks.sessionRecovery.mockReturnValue(new Promise(done => { answer = done; }));
    render(<App/>);
    await waitFor(()=>expect(screen.getByLabelText('Project name')).toHaveValue(draft.name));
    await act(async () => answer({unclean:true,memory_refused:true,autosaves:[]}));
    expect((await screen.findAllByText(line))[0]).toHaveTextContent('A request for memory failed in the last session, and nothing was recorded after it. The PC may have been out of memory.');
    // It is about the app, not about the empty new project of this start: no project's name over the line.
    const entry = screen.getByRole('button', {name: /The app did not close normally/}); fireEvent.click(entry);
    expect(entry.closest('li')!.querySelector('.notice-body')!.textContent).toMatch(/^A request for memory failed/);
    expect(mocks.ask).not.toHaveBeenCalled(); await waitFor(()=>expect(mocks.dismissRecovery).toHaveBeenCalledTimes(2));
    // Any other crash without unsaved work says nothing, as before.
    cleanup(); localStorage.clear();
    mocks.sessionRecovery.mockResolvedValue({unclean:true,memory_refused:false,autosaves:[]});
    render(<App/>); await waitFor(()=>expect(mocks.dismissRecovery).toHaveBeenCalledTimes(3));
    expect(screen.queryAllByText(line)).toHaveLength(0);
  });
  it('autosaves only unsaved changes and forgets autosaves after saving', async () => {
    const intervals = vi.spyOn(window,'setInterval');
    mocks.save.mockResolvedValue('C:\Projects\sample.dmb.json');
    mocks.saveProject.mockImplementation(async (path,project) => ({path,project}));
    render(<App/>);await screen.findByLabelText('Project name');
    const tick = () => { for (const call of intervals.mock.calls) if (call[1] === AUTOSAVE_MS) (call[0] as () => void)(); };
    tick();
    expect(mocks.autosaveProject).not.toHaveBeenCalled();
    fireEvent.change(screen.getByLabelText('Project name'),{target:{value:'Autosaved'}});
    tick();
    await waitFor(()=>expect(mocks.autosaveProject).toHaveBeenCalledWith(expect.objectContaining({project:expect.objectContaining({name:'Autosaved'})})));
    fireEvent.click(screen.getByRole('button',{name:'Save'}));
    await waitFor(()=>expect(mocks.clearAutosaves).toHaveBeenCalledWith(draft.id));
    intervals.mockRestore();
  });
});

describe('Autosaves that are no unsaved work any more', () => {
  const path = 'C:\\Projects\\sample.dmb.json';
  let intervals: ReturnType<typeof vi.spyOn>;
  const tick = () => { for (const call of intervals.mock.calls) if (call[1] === AUTOSAVE_MS) (call[0] as () => void)(); };
  const name = () => screen.getByLabelText('Project name'), rename = (value: string) => fireEvent.change(name(),{target:{value}});
  const press = (label: string | RegExp) => fireEvent.click(within(document.querySelector<HTMLElement>('header.topbar')!).getByRole('button',{name:label}));
  const settled = async () => { for (let i = 0; i < 6; i++) await act(async () => {}); };
  beforeEach(() => { intervals = vi.spyOn(window,'setInterval'); mocks.newProject.mockResolvedValue({path,project:structuredClone(draft)}); });
  afterEach(() => intervals.mockRestore());
  it('are forgotten where Undo leads back to the saved project, after one being written, and Redo makes a new one', async () => {
    const order: string[] = []; let written = () => {};
    mocks.autosaveProject.mockImplementation(async () => { order.push('write'); await new Promise<void>(resolve => { written = resolve; }); order.push('written'); });
    mocks.clearAutosaves.mockImplementation(async (id: string) => { order.push(`forget ${id === draft.id}`); });
    render(<App/>); await screen.findByLabelText('Project name'); rename('Changed'); tick(); await settled();
    press('Undo'); await settled(); expect(screen.queryByLabelText('Unsaved project changes')).toBeNull(); expect(order).toEqual(['write']);
    await act(async () => written()); await settled(); expect(order).toEqual(['write','written','forget true']);
    tick(); await settled(); expect(order).toHaveLength(3);
    press('Redo'); await settled(); tick(); await settled(); expect(order.slice(3)).toEqual(['write']); await act(async () => written());
    press('Undo'); await settled(); expect(order.at(-1)).toBe('forget true');
  });
  it('are not touched by Undo where this session wrote none: they may be unsaved work of an earlier one', async () => {
    render(<App/>); await screen.findByLabelText('Project name'); rename('Changed'); press('Undo'); await settled(); expect(screen.queryByLabelText('Unsaved project changes')).toBeNull(); expect(mocks.clearAutosaves).not.toHaveBeenCalled();
  });
  it('declined, are offered again until their project was opened and left with nothing unsaved; a newer one still is', async () => {
    const autosave = {file:'1760000000000.json',id:draft.id,name:'Sample',path,saved_ms:1760000000000}, offered = () => mocks.ask.mock.calls.filter(call => String(call[0]).includes('did not close normally')).length;
    const start = async (saved_ms = autosave.saved_ms) => { cleanup(); mocks.ask.mockClear(); mocks.close.mockClear(); mocks.sessionRecovery.mockResolvedValue({unclean:true,autosaves:[{...autosave,saved_ms}]}); render(<App/>); await screen.findByLabelText('Project name'); await settled(); return offered(); };
    const close = async () => { await mocks.close.mock.calls.at(-1)![0]({preventDefault:vi.fn()}); await settled(); };
    const other = {path:null,project:{...structuredClone(draft),id:'e'.repeat(32)}};
    mocks.newProject.mockResolvedValue(other); mocks.ask.mockResolvedValue(false); mocks.open.mockResolvedValue(path); mocks.openProject.mockResolvedValue({path,project:structuredClone(draft)});
    expect(await start()).toBe(1); await close();
    // Its project was not opened: offered again.
    expect(await start()).toBe(1); press(/^Open/); await waitFor(() => expect(mocks.openProject).toHaveBeenCalledTimes(1)); await settled(); rename('Changed'); await settled(); await close();
    // Closing was not confirmed: nothing was given up.
    expect(await start()).toBe(1); press(/^Open/); await waitFor(() => expect(mocks.openProject).toHaveBeenCalledTimes(2)); await settled(); await close();
    expect(await start()).toBe(0); expect(mocks.clearAutosaves).not.toHaveBeenCalled();
    expect(await start(autosave.saved_ms + 1)).toBe(1);
  });
  it.each(['New', 'Open', 'close'] as const)('given up in words with %s, are not offered again and stay on disk; a newer one is offered', async way => {
    const offer = async (saved_ms: number) => { cleanup(); mocks.ask.mockClear(); mocks.sessionRecovery.mockResolvedValue({unclean:true,autosaves:[{file:`${saved_ms}.json`,id:draft.id,name:'Sample',path,saved_ms}]}); render(<App/>); await screen.findByLabelText('Project name'); await settled(); return mocks.ask.mock.calls.filter(call => String(call[0]).includes('did not close normally')).length; };
    const go = async () => { if (way === 'close') await mocks.close.mock.calls.at(-1)![0]({preventDefault:vi.fn()}); else press(new RegExp(`^${way}`)); await settled(); };
    mocks.open.mockResolvedValue(null); mocks.openProject.mockResolvedValue({path,project:structuredClone(draft)}); mocks.ask.mockResolvedValue(false);
    render(<App/>); await screen.findByLabelText('Project name'); rename('Changed'); tick(); await settled(); const written = Date.now();
    // Kept editing, or no file chosen: nothing is given up.
    await go(); if (way === 'Open') { mocks.ask.mockResolvedValue(true); await go(); mocks.ask.mockResolvedValue(false); }
    expect(localStorage.getItem('dmb.declinedAutosaves')).toBeNull();
    mocks.open.mockResolvedValue(path); mocks.ask.mockResolvedValue(true); await go(); mocks.ask.mockResolvedValue(false);
    expect(await offer(written)).toBe(0); expect(await offer(Date.now() + 60_000)).toBe(1); expect(mocks.clearAutosaves).not.toHaveBeenCalled();
  });
  it.each([['on disk since an earlier session and never offered', false], ['declined at this start', true]])('%s, stay there where a change is autosaved and taken back; Save clears them', async (_, unclean) => {
    mocks.ask.mockResolvedValue(false); mocks.saveProject.mockImplementation(async (to, project) => ({path:to,project}));
    mocks.sessionRecovery.mockResolvedValue({unclean,autosaves:[{file:'1760000000000.json',id:draft.id,name:'Sample',path,saved_ms:1760000000000}]});
    render(<App/>); await screen.findByLabelText('Project name'); await settled(); rename('Changed'); tick(); await settled(); press('Undo'); await settled();
    expect(mocks.autosaveProject).toHaveBeenCalledOnce(); expect(mocks.clearAutosaves).not.toHaveBeenCalled(); expect(JSON.parse(localStorage.getItem('dmb.declinedAutosaves')!)[draft.id].old).toBe(true);
    rename('Kept'); press('Save'); await waitFor(() => expect(mocks.clearAutosaves).toHaveBeenCalledWith(draft.id));
  });
  it('given up before stay on disk where a later change is autosaved and taken back', async () => {
    mocks.ask.mockResolvedValue(true); mocks.open.mockResolvedValue(path); mocks.openProject.mockResolvedValue({path,project:structuredClone(draft)});
    render(<App/>); await screen.findByLabelText('Project name'); rename('Changed'); tick(); await settled(); press(/^Open/); await waitFor(() => expect(name()).toHaveValue(draft.name)); await settled();
    rename('Again'); tick(); await settled(); press('Undo'); await settled(); expect(mocks.autosaveProject).toHaveBeenCalledTimes(2); expect(mocks.clearAutosaves).not.toHaveBeenCalled();
    expect(JSON.parse(localStorage.getItem('dmb.declinedAutosaves')!)[draft.id].old).toBe(true);
  });
});

describe('Sidebar notifications', () => {
  const sdk12 = 'C:\\CSDK12', sdk13 = 'C:\\CSDK13';
  const checks = async (value: Settings) => value.csdk === sdk12
    ? [{field:'csdk',state:'warning',message:'Reduced CSDK 12 found. Reduced CSDK 13 replaces it and also compiles hero models.',layout:'older'}]
    : value.csdk ? [{field:'csdk',state:'ok',message:'Reduced CSDK 13 found. It compiles materials and hero models.',layout:'current'}] : [];
  const region = () => screen.getByRole('region',{name:'Notifications'});
  const inList = () => within(region());
  const navNames = () => [...document.querySelectorAll('aside.sidebar nav button')].map(button => button.textContent);
  const csdkItem = () => inList().queryByRole('button',{name:/Reduced CSDK 12 in use/});
  async function withCsdk12(backend = 'auto') {
    mocks.checkSettingFields.mockImplementation(checks);
    mocks.settings.mockResolvedValue({...settings,csdk:sdk12,model_backend:backend});
    render(<App/>);await screen.findByLabelText('Project name');
    await waitFor(()=>expect(csdkItem()).toBeInTheDocument());
  }
  const setSdk = (value: string) => { fireEvent.click(screen.getByRole('button',{name:'Settings'})); fireEvent.change(screen.getByLabelText('Community SDK'),{target:{value}}); };
  beforeEach(() => { localStorage.removeItem('dmb.ignoredNotifications'); mocks.checkSettingFields.mockReset(); mocks.prebuildWarnings.mockReset(); mocks.inspectProject.mockReset(); mocks.buildProject.mockReset(); });
  afterEach(() => { vi.restoreAllMocks(); });

  it('sits between the navigation and the version, outside the navigation, and starts empty', async () => {
    render(<App/>);await screen.findByLabelText('Project name');
    expect(navNames()).toEqual(['New-user setup','1Character & model','2Prepare model','3Appearance & weapons','4Mesh mapping','5Physics & preview','6Build & install','Motion','Select screen','Extras','Step timings','Logs','Settings']);
    expect(region().closest('nav')).toBeNull();
    expect(region().parentElement).toHaveClass('sidebar');
    expect(region().previousElementSibling?.tagName).toBe('NAV');
    expect(region().nextElementSibling).toHaveClass('sidebar-bottom');
    expect(inList().getByText('No notifications')).toBeInTheDocument();
    expect(inList().queryByRole('button',{name:'Clear'})).toBeNull();
    // With empty settings the sidebar names none of the older tools.
    expect(document.querySelector('aside.sidebar')!.textContent).not.toMatch(/CSDK 12|Counter-Strike|DepotDownloader|Set up model compiler/);
  });
  it('keeps a picture the 3D preview could not load until it is dismissed, once while it is listed', async () => {
    render(<App/>);await screen.findByLabelText('Project name');
    // The mocked back end has no picture reader: the picture fails to load.
    const failing = () => act(async () => { await refreshTextures('p1', [{material:'body',path:'C:\\Models\\body.tga',edit:null}], undefined, undefined, new TextureStore()); });
    await failing();
    const row = await waitFor(()=>inList().getByRole('button',{name:/Pictures did not load in the 3D preview/}));
    expect(row.textContent).toContain('Warning');
    fireEvent.click(row);
    // A short line naming the picture; the loader's own words only behind Details.
    expect(inList().getByText('The picture body.tga of body could not be loaded.')).toBeInTheDocument();
    const details = inList().getByText('Details').closest('details')!;
    expect(details).not.toHaveAttribute('open');
    expect(details.textContent).toMatch(/^Detailsbody: /);
    expect(inList().getByRole('button',{name:'Open Appearance & weapons'})).toBeInTheDocument();
    await failing();
    expect(inList().getAllByRole('button',{name:/Pictures did not load in the 3D preview/})).toHaveLength(1);
    // Nothing takes it away but its own Dismiss.
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 50)); });
    expect(inList().getByRole('button',{name:/Pictures did not load in the 3D preview/})).toBeInTheDocument();
  });
  it('shows the section in Simple mode too', async () => {
    localStorage.setItem('dmb.uiMode','simple');
    render(<App/>);await screen.findByLabelText('Project name');
    expect(inList().getByText('No notifications')).toBeInTheDocument();
  });
  it('lists the hero tags file when the app starts and finds it out of date, and rebuilds it from the row', async () => {
    const out = {state:'out_of_line',reasons:[{kind:'mod_removed',mods:[{source:'Sample mod B',heroes:['Lady Geist']}]}],file:'pak02_dir.vpk',holds:[],hidden:[],doubt:null};
    mocks.checkHeroTags.mockResolvedValueOnce(out).mockResolvedValue({...out,state:'in_line',reasons:[]});
    mocks.rebuildHeroTags.mockResolvedValue("Hero tags: the app's shared package pak02_dir.vpk now holds the tag words of the installed mods.");
    render(<App/>);await screen.findByLabelText('Project name');
    const row = await waitFor(()=>inList().getByRole('button',{name:/Rebuild hero tags/}));
    expect(row.textContent).toContain('Warning');
    fireEvent.click(row);
    expect(inList().getByText('Sample mod B (Lady Geist) was removed or switched off, but its tag words are still in the file, so they still show in the game until you rebuild it.')).toBeInTheDocument();
    expect(inList().getByRole('button',{name:'Open Installed mods'})).toBeInTheDocument();
    fireEvent.click(inList().getByRole('button',{name:'Rebuild the tags file'}));
    await waitFor(()=>expect(inList().queryByRole('button',{name:/Rebuild hero tags/})).toBeNull());
    expect(mocks.rebuildHeroTags).toHaveBeenCalledTimes(1);
  });
  it('says once, at the first start that finds mods of an earlier version with hero tags, that the tags are in one file now', async () => {
    localStorage.removeItem('dmb.heroTagsOneFile');
    const older = (file: string, source: string, heroes: string[], shows: boolean) => ({source, heroes, file, shows});
    const check = {state:'none',reasons:[],file:null,holds:[],hidden:[],doubt:null,room:true,build_again:null,
      older:[older('pak22_dir.vpk','Sample mod A',['Haze'],true),older('pak41_dir.vpk','Sample mod B',['Vindicta'],false)]};
    mocks.checkHeroTags.mockReset();mocks.checkHeroTags.mockResolvedValue(check);
    mocks.rebuildHeroTags.mockResolvedValue("Hero tags: the app's shared package pak02_dir.vpk now holds the tag words of the installed mods.");
    const first = render(<App/>);await screen.findByLabelText('Project name');
    const row = await waitFor(()=>inList().getByRole('button',{name:/Hero tags: one file now/}));
    fireEvent.click(row);
    expect(inList().getByText('This version keeps the hero tags of all your mods in one file, so the tag words of every mod show at once.')).toBeInTheDocument();
    expect(inList().getByText('2 mods from an earlier version carry their own copy: pak22 (Haze), pak41 (Vindicta).')).toBeInTheDocument();
    expect(inList().getByText('The tag words of pak41 (Vindicta) do not show today, because the game reads only one copy. Their tag words go into the new file when it is written.')).toBeInTheDocument();
    expect(inList().getByText('Nothing in the addons folder changes until you click, or until your next install.')).toBeInTheDocument();
    expect(inList().getByRole('button',{name:'Open Installed mods'})).toBeInTheDocument();
    fireEvent.click(inList().getByRole('button',{name:'Rebuild the tags file'}));
    await waitFor(()=>expect(mocks.rebuildHeroTags).toHaveBeenCalledTimes(1));
    // The notice stays and shows what Rebuild did (also when it could not apply the tags).
    expect(await waitFor(()=>inList().getByText("Hero tags: the app's shared package pak02_dir.vpk now holds the tag words of the installed mods."))).toBeInTheDocument();
    expect(inList().getByRole('button',{name:/Hero tags: one file now/})).toBeInTheDocument();
    first.unmount();
    // The next start: not again.
    const calls = mocks.checkHeroTags.mock.calls.length;
    render(<App/>);await screen.findByLabelText('Project name');
    await waitFor(()=>expect(mocks.checkHeroTags.mock.calls.length).toBeGreaterThan(calls));
    expect(inList().queryByRole('button',{name:/Hero tags: one file now/})).toBeNull();
  });
  it('says what keeps showing, without a Rebuild button, when no number is free in front of the earlier mod', async () => {
    localStorage.removeItem('dmb.heroTagsOneFile');
    mocks.checkHeroTags.mockReset();mocks.checkHeroTags.mockResolvedValue({state:'none',reasons:[],file:null,holds:[],hidden:[],doubt:null,room:false,build_again:null,
      older:[{source:'Sample mod A',heroes:['Haze'],file:'pak02_dir.vpk',shows:true}]});
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(await waitFor(()=>inList().getByRole('button',{name:/Hero tags: one file now/})));
    expect(inList().getByText('pak02 (Haze) is from an earlier version and carries its own copy.')).toBeInTheDocument();
    expect(inList().getByText('Its own copy keeps showing its tag words, and nothing changes. To show the tag words of another hero as well, build Sample mod A again first.')).toBeInTheDocument();
    expect(inList().queryByRole('button',{name:'Rebuild the tags file'})).toBeNull();
    expect(inList().getByRole('button',{name:'Open Installed mods'})).toBeInTheDocument();
  });
  it('does not claim the earlier mod shows its words when another file with the hero text comes first', async () => {
    localStorage.removeItem('dmb.heroTagsOneFile');
    mocks.checkHeroTags.mockReset();mocks.checkHeroTags.mockResolvedValue({state:'none',reasons:[],file:null,holds:[],hidden:[],doubt:null,room:false,build_again:null,
      older:[{source:'Sample mod A',heroes:['Haze'],file:'pak05_dir.vpk',shows:false}]});
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(await waitFor(()=>inList().getByRole('button',{name:/Hero tags: one file now/})));
    expect(inList().getByText('Another mod with the hero text has a lower number, so the new file cannot go before it and these tag words do not show.')).toBeInTheDocument();
    expect(inList().queryByText(/keeps showing/)).toBeNull();
  });
  it('names the earlier mod to build again when it stands in the way of the new file', async () => {
    localStorage.removeItem('dmb.heroTagsOneFile');
    const front = {source:'Sample mod A',heroes:['Haze'],file:'pak02_dir.vpk',shows:true};
    mocks.checkHeroTags.mockReset();mocks.checkHeroTags.mockResolvedValue({state:'none',reasons:[],file:null,holds:[],hidden:[],doubt:null,room:false,build_again:front,older:[front]});
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(await waitFor(()=>inList().getByRole('button',{name:/Hero tags: one file now/})));
    expect(inList().getByText('No number is free in front of pak02, so the new file cannot go before it. Build Sample mod A again and install it over pak02; then the tag words of every mod show.')).toBeInTheDocument();
    expect(inList().queryByRole('button',{name:'Rebuild the tags file'})).toBeNull();
  });
  it('lists Reduced CSDK 12 while the draft settings choose it, collapsed, with the steps on click', async () => {
    await withCsdk12();
    const row = csdkItem()!;
    expect(row).toHaveAttribute('aria-expanded','false');
    expect(row.textContent).toContain('Warning');
    expect(region().querySelector('.notification-summary')?.textContent).toBe('!1 warning');
    expect(inList().queryByRole('button',{name:'Find Reduced CSDK 13'})).toBeNull();
    fireEvent.click(row);
    expect(row).toHaveAttribute('aria-expanded','true');
    expect(region().querySelectorAll('.notice-body ol > li')).toHaveLength(3);
    expect(inList().getByRole('button',{name:'Find Reduced CSDK 13'})).toBeInTheDocument();
    // Settings keeps the one-line check and no longer shows the steps.
    fireEvent.click(inList().getByRole('button',{name:'Open Settings'}));
    expect(screen.getByRole('heading',{name:'Settings'})).toBeInTheDocument();
    expect(screen.getByText('Reduced CSDK 12 found. Reduced CSDK 13 replaces it and also compiles hero models.')).toBeVisible();
    expect(screen.queryByRole('note',{name:'Moving to Reduced CSDK 13'})).toBeNull();
    // Draft settings drive it: an unsaved switch to CSDK 13 removes it, back to 12 brings it back.
    setSdk(sdk13);
    await waitFor(()=>expect(csdkItem()).toBeNull());
    expect(inList().getByText('No notifications')).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('Community SDK'),{target:{value:sdk12}});
    await waitFor(()=>expect(csdkItem()).toBeInTheDocument());
  });
  it('adds the toolset step only for a cswin backend', async () => {
    await withCsdk12('cswin');
    fireEvent.click(csdkItem()!);
    expect(region().querySelectorAll('.notice-body ol > li')).toHaveLength(4);
    expect(region().querySelector('.notice-body')!.textContent).toContain('Compile models with Reduced CSDK 13');
  });
  it('Find Reduced CSDK 13 fills the draft and opens Settings when one is found', async () => {
    await withCsdk12();
    mocks.detectSettings.mockImplementation(async (value: Settings) => ({...value,csdk:sdk13,resourcecompiler:'C:\\CSDK13\\game\\bin\\win64\\resourcecompiler.exe',workspace:'ignored'}));
    fireEvent.click(csdkItem()!);
    fireEvent.click(inList().getByRole('button',{name:'Find Reduced CSDK 13'}));
    expect(await screen.findByRole('heading',{name:'Settings'})).toBeInTheDocument();
    expect(mocks.detectSettings).toHaveBeenCalledWith({...settings,csdk:'',resourcecompiler:''});
    expect(screen.getByLabelText('Community SDK')).toHaveValue(sdk13);
    expect(screen.getByLabelText('Workspace folder')).toHaveValue('');
    expect(screen.getByText('Unsaved changes')).toBeInTheDocument();
    await waitFor(()=>expect(csdkItem()).toBeNull());
    expect(mocks.saveSettings).not.toHaveBeenCalled();
  });
  it('Find Reduced CSDK 13 says so inside the item when none is found', async () => {
    await withCsdk12();
    mocks.detectSettings.mockImplementation(async (value: Settings) => ({...value,csdk:sdk12}));
    fireEvent.click(csdkItem()!);
    fireEvent.click(inList().getByRole('button',{name:'Find Reduced CSDK 13'}));
    expect(await inList().findByText(/No extracted Reduced CSDK 13 was found/)).toBeInTheDocument();
    expect(screen.queryByRole('heading',{name:'Settings'})).toBeNull();
  });
  it('Clear hides the state for this session while it holds; it comes back with the condition and after a restart', async () => {
    await withCsdk12();
    fireEvent.click(inList().getByRole('button',{name:'Clear'}));
    expect(csdkItem()).toBeNull();
    expect(inList().getByText('No notifications')).toBeInTheDocument();
    expect(region().querySelector('.notification-summary')).toBeNull();
    // Still CSDK 12 (a new check of changed settings): stays hidden.
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));
    fireEvent.change(screen.getByLabelText('Workspace folder'),{target:{value:'C:\\W'}});
    await waitFor(()=>expect(mocks.checkSettingFields).toHaveBeenCalledWith(expect.objectContaining({workspace:'C:\\W'})));
    expect(csdkItem()).toBeNull();
    setSdk(sdk13);
    await waitFor(()=>expect(mocks.checkSettingFields).toHaveBeenCalledWith(expect.objectContaining({csdk:sdk13})));
    fireEvent.change(screen.getByLabelText('Community SDK'),{target:{value:sdk12}});
    await waitFor(()=>expect(csdkItem()).toBeInTheDocument());
    expect(localStorage.getItem('dmb.ignoredNotifications')).toBeNull();
    // Dismiss on the state item does the same for that item.
    fireEvent.click(inList().getByRole('button',{name:'Dismiss'}));
    expect(csdkItem()).toBeNull();
    // A restart shows a cleared state again.
    cleanup();
    render(<App/>);await screen.findByLabelText('Project name');
    await waitFor(()=>expect(csdkItem()).toBeInTheDocument());
  });
  it('Ignore keeps the choice across restarts until Settings shows ignored notifications again', async () => {
    await withCsdk12();
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));
    expect(screen.queryByRole('button',{name:'Show ignored notifications again'})).toBeNull();
    fireEvent.click(csdkItem()!);
    fireEvent.click(inList().getByRole('button',{name:'Ignore'}));
    expect(csdkItem()).toBeNull();
    expect(JSON.parse(localStorage.getItem('dmb.ignoredNotifications')!)).toEqual(['csdk12']);
    // The check under the field stays.
    settingsSection('Folders and tools');
    expect(screen.getByText('Reduced CSDK 12 found. Reduced CSDK 13 replaces it and also compiles hero models.')).toBeVisible();
    cleanup();
    mocks.checkSettingFields.mockClear();
    render(<App/>);await screen.findByLabelText('Project name');
    await waitFor(()=>expect(mocks.checkSettingFields).toHaveBeenCalledTimes(2));
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 50)); });
    expect(csdkItem()).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));
    fireEvent.click(screen.getByRole('button',{name:'Show ignored notifications again'}));
    expect(localStorage.getItem('dmb.ignoredNotifications')).toBeNull();
    expect(csdkItem()).toBeInTheDocument();
    expect(screen.queryByRole('button',{name:'Show ignored notifications again'})).toBeNull();
  });
  it('checks the draft settings once per change: Settings and the guide use the app\'s checks', async () => {
    mocks.checkSettingFields.mockImplementation(checks);
    render(<App/>);await screen.findByLabelText('Project name');
    fireEvent.click(screen.getByRole('button',{name:'Settings'}));
    fireEvent.change(screen.getByLabelText('Workspace folder'),{target:{value:'C:\\One'}});
    await waitFor(()=>expect(mocks.checkSettingFields).toHaveBeenCalledWith(expect.objectContaining({workspace:'C:\\One'})));
    fireEvent.click(screen.getByRole('button',{name:'Open new-user setup'}));
    fireEvent.click(screen.getByRole('button',{name:'2. Game and tools'}));
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 400)); });
    expect(mocks.checkSettingFields.mock.calls.filter(([value]) => value.workspace === 'C:\\One')).toHaveLength(1);
  });
  it('renders when the storage throws', async () => {
    mocks.checkSettingFields.mockImplementation(checks);
    mocks.settings.mockResolvedValue({...settings,csdk:sdk12});
    vi.spyOn(Storage.prototype,'getItem').mockImplementation(() => { throw new Error('blocked'); });
    vi.spyOn(Storage.prototype,'setItem').mockImplementation(() => { throw new Error('blocked'); });
    render(<App/>);await screen.findByLabelText('Project name');
    await waitFor(()=>expect(csdkItem()).toBeInTheDocument());
    fireEvent.click(csdkItem()!);
    fireEvent.click(inList().getByRole('button',{name:'Ignore'}));
    expect(csdkItem()).toBeNull();
  });

});
