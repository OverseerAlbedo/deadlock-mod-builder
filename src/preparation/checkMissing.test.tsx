/** The check of the prepared model's file is gone: Prepare model and the gun section say so with the way to make it anew, where the saved
 * preparation is needed and not before. */
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { useState } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { ARCHIVE, archiveUnread, expectBeside, FAILURES } from '../components/archiveUnread';
import { SettingsDoor } from '../components/OpenSettings';
import { WeaponsSection } from './WeaponsSection';
import { checkMissing } from './checkMissing';
import type { PreparationAnalysis } from './models';
import type { Project } from '../models';
import { setLanguage } from '../i18n';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationWeaponPreview:vi.fn(),preparationHandoffCheck:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('./WeaponViewport',()=>({default:()=><div>gun viewport</div>}));
const SENTENCE="The check of this model's file is missing or cannot be read (its analysis.json was moved, renamed, deleted or damaged). On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.";
/** In the gun section, whose button prepares the model again from its file. */
const GUN_SENTENCE="The check of this model's file is missing or cannot be read (its analysis.json was moved, renamed, deleted or damaged). Click Prepare again with this model file: Prepare model opens, checks the file and prepares it.";
const GONE={kind:'validation',message:SENTENCE,details:'C:\\\\work\\\\analysis.json: not found',help:{cause:'x',steps:[],action:{label:'Open Prepare model',page:'prepare'}}},FILE='D:\\models\\first.blend',ROOT='C:\\work\\humanoid_preparation\\';
const suggested=sourceFixture.cases[1].expected as unknown as PreparationAnalysis['suggestions'],gun={enabled:true,action:'replace',objects:['Pistol'],scale:1};
const analysis={source:ROOT+'made\\source\\first.blend',source_original:FILE,source_sha256:'a'.repeat(64),source_files:[{relative:'',sha256:'b'.repeat(64)}],rotation:[0,0,0],target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),
  analysis:{...sourceFixture.inspection,weapons:[{id:'Pistol',objects:['Pistol'],vertices:24,bounds:[[0,0,0],[1,1,1]],sample:[[0,0,0]],attach_bone:'hand_R',attach_kind:'bone_parent',keywords:['pistol'],elongation:3}]},target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:suggested,clothing:null,root:ROOT+'made',weapon_suggestion:gun,
  weapon_reference:{policy:'weapon-fit-v1',source:'meshes',separate_model:false,meshes:['test_gun'],primary:['test_gun'],model_meshes:['test_body','test_gun'],bones:['weapon'],notes:[]}} as unknown as PreparationAnalysis;
const options={fit_mode:'preserve_proportions',arm_skinning:'smooth_twist',complete_mapping:true,mapping:suggested.mapping,mapping_anchors:suggested.assistance?.anchors??{},source_roles:suggested.source!.roles,target_roles:suggested.target.roles,preserve_physics_bones:false,breast_motion:false,butt_motion:false,weapon:gun,reviewed:true,follow_motion_reviewed:true};
let reports=0;const output={dmx:'C:\\new.dmx',blend:'C:\\new.blend',report:ROOT+'new\\report.json',textures:'',target_model:'models/heroes/test.vmdl',warnings:[]};
const project=()=>({...projectFixture.cases[0].expected,original_model:'models/heroes/test.vmdl',preparation_source:FILE,dmx:'C:\\old.dmx',preparation_blend:'C:\\old.blend',preparation_report:`${ROOT}gone-${++reports}\\report.json`,model_input_mode:'rigged_humanoid',preparation_options:options}) as unknown as Project;
let failed:unknown[],put:(next:Project)=>void;const operate=async(_:string,task:()=>Promise<void>)=>{try{await task();}catch(error){failed.push(error);}};
function App({from}:{from:Project}){const [value,setValue]=useState(from);return <PreparationPage expert project={value} update={setValue} busy={false} operate={operate} next={()=>undefined}/>;}
const settled=async()=>{for(let i=0;i<8;i++)await act(async()=>{});},notice=()=>document.getElementById('prep-check-missing');
beforeEach(()=>{
  vi.clearAllMocks();failed=[];native.preparationResume.mockRejectedValue(GONE);native.preparationHandoffCheck.mockResolvedValue({state:'passes'});native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(suggested);
  native.preparationReview.mockResolvedValue([]);native.preparationConvert.mockResolvedValue(output);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.validateAssetPath.mockImplementation(async(path:string)=>path);
});
afterEach(()=>{cleanup();return act(()=>setLanguage('en'));});
it('knows only that error',()=>{expect(checkMissing(GONE)?.message).toBe(SENTENCE);for(const other of [null,'text',new Error('other'),{message:3},{message:'The record of this model\'s preparation is missing'}])expect(checkMissing(other)).toBeNull();});
describe('Prepare model without the check of its file',()=>{
  it('says nothing on a project only opened, and names it with Load and check only where the preparation is opened',async()=>{
    render(<App from={project()}/>);await settled();expect(notice()).toBeNull();expect(document.querySelector('.prep-done')).toHaveTextContent('Your model is prepared.');expect(native.preparationResume).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));await settled();expect(notice()).toHaveTextContent(SENTENCE);expect(failed).toEqual([GONE]);expect(document.querySelector('.prep-done')).toHaveTextContent('Your model is prepared.');
    await act(()=>setLanguage('zh-CN'));expect(notice()).toHaveTextContent('此模型文件的检查结果缺失或无法读取');await act(()=>setLanguage('en'));
    fireEvent.click(notice()!.querySelector('button')!);await waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledOnce());await settled();expect(notice()).toBeNull();expect(screen.getByText('Ready to prepare')).toBeInTheDocument();expect(failed).toHaveLength(1);
  });
  it('checks the file without a word of it where Load and check only is clicked at once',async()=>{
    render(<App from={project()}/>);await settled();fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await settled();expect(native.preparationResume).toHaveBeenCalled();expect(native.preparationInspect).toHaveBeenCalledOnce();expect(notice()).toBeNull();expect(failed).toEqual([]);
  });
  it('goes away again where scrollIntoView returns a Promise, by its button and with its project',async()=>{
    const own=Object.getOwnPropertyDescriptor(Element.prototype,'scrollIntoView'),into=vi.fn(()=>Promise.resolve());Object.defineProperty(Element.prototype,'scrollIntoView',{configurable:true,writable:true,value:into});
    try{
      for(const leave of [()=>fireEvent.click(notice()!.querySelector('button')!),cleanup]){
        into.mockClear();render(<App from={project()}/>);await settled();fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));await settled();expect(into.mock.contexts).toContain(notice());
        leave();await settled();expect(notice()).toBeNull();if(leave!==cleanup)expect(screen.getByText('Ready to prepare')).toBeInTheDocument();cleanup();
      }
    }finally{if(own)Object.defineProperty(Element.prototype,'scrollIntoView',own);else delete (Element.prototype as {scrollIntoView?:unknown}).scrollIntoView;}
  });
  it('names it where a new preparation cannot be taken',async()=>{
    native.preparationAccept.mockRejectedValue(GONE);render(<App from={project()}/>);await settled();fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await settled();
    fireEvent.click(document.querySelector('.studio-action-bar')!.querySelector('.prep-primary')!);await settled();expect(native.preparationAccept).toHaveBeenCalledOnce();expect(notice()).toHaveTextContent(SENTENCE);
  });
});
describe('The gun section without the check of the model file',()=>{
  const go=vi.fn();
  function Gun({from}:{from:Project}){const [value,setValue]=useState(from);put=setValue;return <WeaponsSection project={value} update={setValue} busy={false} operate={operate} openPreparation={go}/>;}
  it('says it in place of the gun, leads to preparing again, and opens once the check is back',async()=>{
    render(<Gun from={project()}/>);await settled();expect(screen.getByText(GUN_SENTENCE)).toBeVisible();expect(failed).toEqual([]);
    await act(()=>setLanguage('zh-CN'));expect(screen.getByText(/^此模型文件的检查结果缺失或无法读取.*请点击“用此模型文件重新准备”/)).toBeVisible();expect(screen.getByRole('button',{name:'用此模型文件重新准备'})).toBeVisible();await act(()=>setLanguage('en'));
    fireEvent.click(screen.getByRole('button',{name:'Prepare again with this model file'}));expect(go).toHaveBeenCalledOnce();
    native.preparationResume.mockResolvedValue({analysis});fireEvent.click(screen.getByRole('button',{name:'Try again'}));await settled();expect(screen.queryByText(GUN_SENTENCE)).toBeNull();expect(screen.getByText(/gun is part of .*model/)).toBeVisible();
  });
  it('says it where Apply gun changes cannot take the new model',async()=>{
    native.preparationResume.mockResolvedValue({analysis});native.preparationAccept.mockRejectedValue(GONE);const from=project();render(<Gun from={from}/>);await settled();
    act(()=>put({...from,preparation_options:{...options,weapon:{...gun,scale:2}}} as unknown as Project));await settled();fireEvent.click(screen.getByRole('button',{name:'Apply gun changes'}));await settled();expect(screen.getByText(GUN_SENTENCE)).toBeVisible();expect(failed).toEqual([]);
  });
});

describe('The error of a missing check, as the backend writes it',()=>{
  const rust=(file:string)=>readFileSync(resolve(__dirname,'../../src-tauri/src',file),'utf8');
  it('has the turn that check was asked for in the field the page reads, beside details as text',()=>{
    const body=/pub struct AppError \{\r?\n([\s\S]*?)\r?\n\}/.exec(rust('app.rs'))![1],fields=new Map([...body.matchAll(/^\s+pub (\w+): (.+),\r?$/gm)].map(([,name,type])=>[name,type]));
    expect(body).not.toMatch(/rename/);expect(fields.get('details')).toBe('String');
    const turns=[...fields].filter(([,type])=>type==='Option<[f64; 3]>').map(([name])=>name);expect(turns).toHaveLength(1);
    expect(checkMissing({...GONE,[turns[0]]:[0,0,90]})?.askedTurn).toEqual([0,0,90]);expect(checkMissing(GONE)?.askedTurn).toBeUndefined();
    // Both that need the check fill it: opening the saved preparation and taking a new one.
    const commands=rust('preparation.rs');expect(commands).toContain(`error.${turns[0]} = service::turn_of_check(`);
    for(const read of ['service::resume(&project)','service::handoff(&project,&result)'])expect(commands.split(read)[1]).toMatch(/^\.map_err\(\|e\| ?failure_of\(/);
  });
});

it.each(FAILURES)('the gun section names what refused the saved preparation, and offers Settings beside Try again where the help %s',async(_,page,there)=>{
  native.preparationResume.mockRejectedValue(archiveUnread(page));const go=vi.fn();
  render(<SettingsDoor value={go}><WeaponsSection project={project()} update={vi.fn()} busy={false} operate={operate} openPreparation={vi.fn()}/></SettingsDoor>);await settled();
  const line=screen.getByText(`The saved preparation could not be opened: ${ARCHIVE}`),button=expectBeside(line.parentElement!,there);
  if(button){fireEvent.click(button);expect(go).toHaveBeenCalledOnce();}
});
