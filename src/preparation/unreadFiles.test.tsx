/** The saved-model check leaves files unread that are only online: Prepare model and the gun section say neither that the model
 * changed nor remember the choices as proven, and one line names the files. */
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { WeaponsSection } from './WeaponsSection';
import type { PreparationAnalysis, PreparationOptions, Vec3 } from './models';
import type { Project } from '../models';
import { setLanguage } from '../i18n';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationWeaponPreview:vi.fn(),preparationHandoffCheck:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
const openFile=vi.hoisted(()=>vi.fn());vi.mock('../dialogs',async original=>({...await original<typeof import('../dialogs')>(),openFor:openFile}));
vi.mock('./WeaponViewport',()=>({default:()=><div>gun viewport</div>}));
const FILE='D:\\models\\first.blend',OTHER='D:\\models\\second.blend',GUN='D:\\guns\\gun.fbx',ROOT='C:\\work\\humanoid_preparation\\',COPY=ROOT+'made\\source\\first.blend';
const READY='Ready to prepare',IN_USE='Your prepared model is in use',ONLINE='is only online, so the app did not check it. A build downloads and checks it.';
const suggested=sourceFixture.cases[1].expected as unknown as PreparationAnalysis['suggestions'],gun={enabled:true,action:'replace',objects:['Pistol'],scale:1};
const checkOf=(folder:string,file:string,rotation:Vec3=[0,0,0])=>({source:`${ROOT}${folder}\\source\\first.blend`,source_original:file,source_sha256:'a'.repeat(64),source_files:[{relative:'',sha256:'b'.repeat(64)}],rotation,target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),
  analysis:{...sourceFixture.inspection,weapons:[{id:'Pistol',objects:['Pistol'],vertices:24,bounds:[[0,0,0],[1,1,1]],sample:[[0,0,0]],attach_bone:'hand_R',attach_kind:'bone_parent',keywords:['pistol'],elongation:3}]},target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:suggested,clothing:null,root:ROOT+folder,weapon_suggestion:gun,
  weapon_reference:{policy:'weapon-fit-v1',source:'meshes',separate_model:false,meshes:['test_gun'],primary:['test_gun'],model_meshes:['test_body','test_gun'],bones:['weapon'],notes:[]}}) as unknown as PreparationAnalysis;
const base={fit_mode:'preserve_proportions',arm_skinning:'smooth_twist',complete_mapping:true,mapping:suggested.mapping,mapping_anchors:suggested.assistance?.anchors??{},source_roles:suggested.source!.roles,target_roles:suggested.target.roles,preserve_physics_bones:false,breast_motion:false,butt_motion:false,weapon:gun,reviewed:true,follow_motion_reviewed:true} as unknown as PreparationOptions;
/** Reads otherwise than `base` and prepares the same. */
const written={...base,weapon:{...gun,fit:'match'}} as unknown as PreparationOptions;
let reports=0,turn:Vec3;
const project=(options:PreparationOptions=base,source=COPY)=>({...projectFixture.cases[0].expected,original_model:'models/heroes/test.vmdl',preparation_source:source,dmx:'C:\\old.dmx',preparation_blend:'C:\\old.blend',preparation_report:`${ROOT}made\\prepared-${++reports}\\report.json`,model_input_mode:'rigged_humanoid',preparation_options:options}) as unknown as Project;
const unread=(files:string[]=[GUN],more:object={})=>({state:'unread',files,count:files.length,...more}),refused=(message:string)=>({state:'refused',error:{kind:'validation',message,details:message}});
const answer=(value:unknown)=>native.preparationHandoffCheck.mockResolvedValue(value);
let put:(next:Project)=>void,shown:Project;
function App({from}:{from:Project}){const [value,setValue]=useState(from);put=setValue;shown=value;return <PreparationPage expert project={value} update={setValue} busy={false} operate={async(_,task)=>{await task();}} next={()=>undefined}/>;}
function Gun({from}:{from:Project}){const [value,setValue]=useState(from);put=setValue;return <WeaponsSection project={value} update={setValue} busy={false} operate={async(_,run)=>{await run();}} openPreparation={vi.fn()}/>;}
const settled=async()=>{for(let i=0;i<6;i++)await act(async()=>{});},pause=async(ms=400)=>{await act(async()=>{await new Promise(resolve=>setTimeout(resolve,ms));});await settled();};
const focus=async()=>{await act(async()=>{window.dispatchEvent(new Event('focus'));});await pause();};
const bar=()=>document.querySelector('.studio-action-bar')!,card=()=>document.querySelector<HTMLElement>('.prep-done')!;
const change=async()=>{fireEvent.click(await screen.findByRole('button',{name:'Change the preparation'}));await vi.waitFor(()=>expect(bar()).not.toBeNull());await settled();};
const load=async()=>{if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/^Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await settled();await settled();};
beforeEach(()=>{
  vi.clearAllMocks();turn=[0,0,0];answer(unread());
  native.preparationResume.mockImplementation(async()=>({analysis:checkOf('made',FILE,turn),result:{dmx:'C:\\old.dmx',blend:'C:\\old.blend',report:ROOT+'made\\report.json',textures:'',target_model:'models/heroes/test.vmdl',warnings:[]},made_with:{options:base,mode:'rigged_humanoid',source:FILE,rotation:turn,checked_with:{scene:null,breast_motion:false,mode:'rigged_humanoid',rotation:turn}}}));
  native.preparationInspect.mockImplementation(async(_:Project,file:string,rotation:Vec3)=>checkOf('again',file,rotation));
  native.preparationSuggest.mockResolvedValue(suggested);native.preparationReview.mockResolvedValue([]);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.validateAssetPath.mockImplementation(async(path:string)=>path);
});
afterEach(()=>{cleanup();return act(()=>setLanguage('en'));});

describe('The line of the files left unread',()=>{
  it.each([[[GUN],1,`gun.fbx ${ONLINE}`,GUN],[[GUN,OTHER],2,'gun.fbx and second.blend are only online, so the app did not check them. A build downloads and checks them.',`${GUN}\n${OTHER}`],[[GUN,OTHER],25,'gun.fbx, second.blend and 23 more are only online, so the app did not check them. A build downloads and checks them.',`${GUN}\n${OTHER}\nand 23 more`]] as [string[],number,string,string][])('names at most two (%s, %i)',async(files,count,text,paths)=>{
    answer({...unread(files),count});render(<App from={project()}/>);const line=await screen.findByText(text);expect(line).toHaveAttribute('title',paths);
    expect(card()).toHaveTextContent('Your model is prepared.');expect(card().querySelector('.prep-file-changed button')).toBeNull();
    await change();expect(bar()).toHaveTextContent(IN_USE);expect(bar()).toHaveTextContent(text);
  });
  it('stands beside the changes of the user\'s own files, and is in Chinese',async()=>{
    answer(unread([GUN],{own_model_file_changed:FILE}));render(<App from={project()}/>);await screen.findByText(`gun.fbx ${ONLINE}`);expect(card()).toHaveTextContent('Your model file first.blend has changed since this model was prepared.');
    await change();expect(bar()).toHaveTextContent(`has changed since this model was prepared. gun.fbx ${ONLINE}`);
    await act(()=>setLanguage('zh-CN'));expect(bar()).toHaveTextContent('gun.fbx 仅在云端，因此应用没有检查它。');
  });
  it('goes when the file was downloaded, and a change in it is then told',async()=>{
    render(<App from={project()}/>);await screen.findByText(`gun.fbx ${ONLINE}`);answer({state:'passes'});await focus();expect(screen.queryByText(`gun.fbx ${ONLINE}`)).toBeNull();expect(card()).toHaveTextContent('Your model is prepared.');cleanup();
    answer(unread());render(<App from={project()}/>);await screen.findByText(`gun.fbx ${ONLINE}`);answer(refused('The gun file changed since the model was checked.'));await focus();expect(card()).toHaveTextContent('The gun file changed since this model was prepared.');
  });
});
describe('Prepare model with files left unread',()=>{
  it.each([['another path of the model file',base,OTHER,[OTHER]],['choices that read otherwise',written,COPY,[GUN]],['scene objects that prepare the same',{...base,scene:{exclude:['Lamp']}} as PreparationOptions,COPY,[GUN]]] as [string,PreparationOptions,string,string[]][])('opens the preparation as in use with %s, and checks no file by itself',async(_,options,source,files)=>{
    answer(unread(files));render(<App from={project(options,source)}/>);await change();expect(bar()).toHaveTextContent(IN_USE);expect(shown.preparation_source).toBe(source);
    await pause(1500);expect(native.preparationInspect).not.toHaveBeenCalled();expect(bar()).toHaveTextContent(IN_USE);
  });
  it.each([['unread',unread(),READY],['passes',{state:'passes'},IN_USE]])('remembers choices as the prepared ones only from a pass (%s)',async(_,first,then)=>{
    answer(first);const from=project(written);render(<App from={from}/>);await load();expect(bar()).toHaveTextContent(IN_USE);
    native.preparationHandoffCheck.mockRejectedValue(new Error('none'));act(()=>put({...from,preparation_options:{...from.preparation_options,influence_limit:8}} as Project));await settled();expect(bar()).toHaveTextContent(READY);
    act(()=>put(from));await settled();expect(bar()).toHaveTextContent(then);
  });
  it.each([['unread',unread(),IN_USE],['refused',refused('The gun choices changed since this model was prepared.'),READY]])('after a check of the file: %s',async(_,check,words)=>{
    answer(check);render(<App from={project(written)}/>);await load();expect(native.preparationInspect).toHaveBeenCalledOnce();expect(bar()).toHaveTextContent(words);
  });
  it.each([['was not read',[OTHER],[0,0,0]],['was read',[GUN],[0,0,90]]] as [string,string[],Vec3][])('takes the saved turn for the model file under another path only where that file %s',async(_,files,asked)=>{
    turn=[0,0,90];answer(unread(files));render(<App from={project(base,OTHER)}/>);await load();expect(native.preparationInspect.mock.lastCall!.slice(1)).toEqual([OTHER,asked]);
  });
  it('keeps Rigid gun skinning in use',async()=>{
    answer({state:'passes'});const from=project({...base,weapon:{...gun,fit:'match'}} as unknown as PreparationOptions);render(<App from={from}/>);await load();expect(bar()).toHaveTextContent(IN_USE);answer(unread());act(()=>put({...from,preparation_options:{...from.preparation_options,weapon:{...gun,fit:'match',skin:'rigid'}}} as unknown as Project));await settled();expect(bar()).toHaveTextContent(IN_USE);
  });
});
describe('The gun section with files left unread',()=>{
  const offered=()=>Boolean(screen.queryByRole('button',{name:'Apply gun changes'})),other=()=>Boolean(screen.queryByText('Your project names another model file now.')),opened=async()=>{await screen.findByText(/gun is part of .*model/);await settled();};
  it('offers no change on opening, also a second time, and judges the file once it was downloaded',async()=>{
    const from=project(written),view=render(<Gun from={from}/>);await opened();expect(offered()).toBe(false);view.unmount();
    native.preparationHandoffCheck.mockRejectedValueOnce(new Error('none'));const again=render(<Gun from={from}/>);await opened();expect(offered()).toBe(false);expect(native.preparationResume).toHaveBeenCalledOnce();
    // A moved gun is a change of the user's.
    act(()=>put({...from,preparation_options:{...written,weapon:{...gun,scale:2}}} as unknown as Project));await settled();expect(offered()).toBe(true);act(()=>put(from));await settled();expect(offered()).toBe(false);
    answer(refused('The gun choices changed since this model was prepared.'));await focus();expect(offered()).toBe(true);again.unmount();
    answer({state:'passes'});render(<Gun from={from}/>);await opened();expect(offered()).toBe(true);
  });
  it('asks a check that failed again, at once, on coming back and where the section opens again, and then offers no change that is none',async()=>{
    const from=project(written);native.preparationHandoffCheck.mockRejectedValue(new Error('held'));let view=render(<Gun from={from}/>);await opened();expect(offered()).toBe(true);
    answer({state:'passes'});await focus();expect(offered()).toBe(false);view.unmount();
    const other=project(written);native.preparationHandoffCheck.mockRejectedValue(new Error('held'));view=render(<Gun from={other}/>);await opened();expect(offered()).toBe(true);view.unmount();
    answer({state:'passes'});view=render(<Gun from={other}/>);await opened();expect(offered()).toBe(false);view.unmount();
    // A real change stays offered.
    const third=project(written);native.preparationHandoffCheck.mockRejectedValueOnce(new Error('held'));answer(refused('The gun choices changed since this model was prepared.'));render(<Gun from={third}/>);await opened();expect(offered()).toBe(true);
  });
  it('says nothing of another model file until it was read',async()=>{
    answer(unread([OTHER]));render(<Gun from={project(base,OTHER)}/>);await opened();expect(other()).toBe(false);await focus();expect(other()).toBe(false);
    answer(refused('The model file or its preparation mode changed since this model was prepared.'));await focus();expect(other()).toBe(true);
  });
  it('offers no change for Rigid gun skinning',async()=>{
    const from=project();render(<Gun from={from}/>);await opened();act(()=>put({...from,preparation_options:{...base,weapon:{...gun,skin:'rigid'}}} as unknown as Project));await settled();expect(offered()).toBe(false);
    answer({state:'passes'});await focus();expect(offered()).toBe(false);
  });
});
describe('The gun section with a gun file changed on disk',()=>{
  const CHANGED='Your gun file changed.',GONE='Your gun file is not where it was. Choose it again first.',refusal=refused('The gun file changed since the model was checked. On Prepare model, click Load and check only (under Model file & orientation), then prepare the model again.');
  const withFile=()=>project({...base,weapon_source:GUN}),opened=async()=>{await screen.findByText(/gun is part of .*model/);await settled();await pause();};
  const Section=({from,go}:{from:Project;go:()=>void})=>{const [value,setValue]=useState(from);put=setValue;shown=value;return <WeaponsSection project={value} update={setValue} busy={false} operate={async(_,run)=>{await run();}} openPreparation={go}/>;};
  beforeEach(()=>{const made=native.preparationResume.getMockImplementation()!;native.preparationResume.mockImplementation(async()=>{const value=await made();return {...value,analysis:{...value.analysis,weapon_file:{selection:{source:GUN},source:ROOT+'gun.fbx',source_sha256:'c'.repeat(64)}},made_with:{...value.made_with,options:{...base,weapon_source:GUN}}};});});
  it('says so on opening and leads to preparing with it, also while the gun is moved',async()=>{
    const go=vi.fn(),from=withFile();answer(refusal);render(<Section from={from} go={go}/>);await opened();expect(screen.getByText(CHANGED)).toBeVisible();
    act(()=>put({...from,preparation_options:{...from.preparation_options,weapon:{...gun,scale:2}}} as unknown as Project));expect(screen.getByText(CHANGED)).toBeVisible();await pause();expect(screen.queryByRole('button',{name:'Apply gun changes'})).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'Prepare again with this gun file'}));expect(go).toHaveBeenCalledOnce();
    answer({state:'passes'});await focus();expect(screen.queryByText(CHANGED)).toBeNull();
  });
  it.each([['passes',{state:'passes'}],['unread',unread()],['another refusal',refused('Model fitting changed since this model was prepared.')],['no answer',null]] as [string,unknown][])('says nothing of the file with %s, until it is refused',async(_,first)=>{
    answer(first);render(<Section from={withFile()} go={vi.fn()}/>);await opened();expect(screen.queryByText(CHANGED)).toBeNull();expect(screen.queryByRole('button',{name:'Prepare again with this gun file'})).toBeNull();
    if(_==='passes'||_==='unread'){answer(refusal);await focus();expect(screen.getByText(CHANGED)).toBeVisible();}
  });
  it('says of a file that is there that its kind cannot be used',async()=>{
    native.validateAssetPath.mockImplementation(async(path:string)=>{if(path===GUN)throw {kind:'validation',message:'Unsupported file or folder'};return path;});
    answer(refusal);render(<Section from={withFile()} go={vi.fn()}/>);await opened();
    expect(screen.getByText('Your gun file is of a kind that cannot be used. Choose another one, or clear the field, first.')).toBeVisible();expect(screen.queryByText(GONE)).toBeNull();
    expect(screen.getByRole('button',{name:'Choose the gun file'})).toBeEnabled();
  });
  it.each([refusal,refused('The gun file is not where it was when the model was checked: C:\\gun.fbx. Put it back, or choose it again.')])('has a file that is gone chosen again (%#)',async answered=>{
    const go=vi.fn(),again='D:\\new\\gun.fbx';native.validateAssetPath.mockImplementation(async(path:string)=>{if(path===GUN)throw new Error('missing');return path;});openFile.mockResolvedValue(again);
    answer(answered);render(<Section from={withFile()} go={go}/>);await opened();expect(screen.getByText(GONE)).toBeVisible();expect(screen.queryByRole('button',{name:'Prepare again with this gun file'})).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'Choose the gun file'}));await settled();expect(shown.preparation_options.weapon_source).toBe(again);expect(screen.queryByText(GONE)).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'Prepare again with this gun file'}));expect(go).toHaveBeenCalledOnce();
  });
});
