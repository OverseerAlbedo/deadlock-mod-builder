import { act, fireEvent, render, screen } from '@testing-library/react';
import { useRef, useState } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { WeaponsSection } from './WeaponsSection';
import type { PreparationAnalysis, PreparationOptions } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationWeaponPreview:vi.fn(),preparationHandoffCheck:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('./WeaponViewport',()=>({default:()=><div>gun viewport</div>}));
const ROOT='C:\\work\\humanoid_preparation\\ab12\\',COPY=ROOT+'source\\first.blend',IN_USE='Your prepared model is in use',READY='Ready to prepare';
const gun={enabled:true,action:'replace',objects:['Pistol'],scale:1};
const analysis={source:COPY,source_original:'D:\\models\\first.blend',source_sha256:'a'.repeat(64),source_files:[{relative:'',sha256:'b'.repeat(64)}],rotation:[0,0,0],target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),
  analysis:{...sourceFixture.inspection,weapons:[{id:'Pistol',objects:['Pistol'],vertices:24,bounds:[[0,0,0],[1,1,1]],sample:[[0,0,0]],attach_bone:'hand_R',attach_kind:'bone_parent',keywords:['pistol'],elongation:3}]},
  target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,clothing:null,root:ROOT,weapon_suggestion:gun,
  weapon_reference:{policy:'weapon-fit-v1',source:'meshes',separate_model:false,meshes:['test_gun'],primary:['test_gun'],model_meshes:['test_body','test_gun'],bones:['weapon'],notes:[]}} as unknown as PreparationAnalysis;
const output=(name:string)=>({dmx:`${ROOT}${name}\\model.dmx`,blend:`${ROOT}${name}\\model.blend`,report:`${ROOT}${name}\\report.json`,textures:'',target_model:analysis.target_model,warnings:[]});
type Output=ReturnType<typeof output>;
const using=(project:Project,result:Output)=>({...project,dmx:result.dmx,preparation_blend:result.blend,preparation_report:result.report,preparation_source:COPY}) as Project;
let names:number,test=0,first:Output,made:Map<string,{result:Output;options:PreparationOptions}>,shown:Project,show:(page:'prepare'|'weapons')=>void,put:(project:Project)=>void;
/** The app: Prepare model stays mounted while another page is shown, and one operation runs at a time. */
function App({from}:{from:Project}){
  const [project,setProject]=useState(from),[page,setPage]=useState<'prepare'|'weapons'>('prepare'),[busy,setBusy]=useState(false),running=useRef(false);shown=project;show=setPage;put=setProject;
  const operate=async(_:string,task:()=>Promise<void>)=>{if(running.current)return;running.current=true;setBusy(true);try{await task();}finally{running.current=false;setBusy(false);}};
  return <><div hidden={page!=='prepare'}><PreparationPage active={page==='prepare'} project={project} update={setProject} busy={busy} operate={operate} next={()=>undefined}/></div>{page==='weapons'&&<WeaponsSection project={project} update={setProject} busy={busy} operate={operate} openPreparation={()=>undefined}/>}</>;
}
const settled=async()=>{for(let i=0;i<4;i++)await act(async()=>{});},bar=()=>document.querySelector('.studio-action-bar')!;
const choices=()=>shown.preparation_options as PreparationOptions,go=async(page:'prepare'|'weapons')=>{act(()=>show(page));await settled();};
const press=async(name:string|RegExp)=>{fireEvent.click(screen.getByRole('button',{name}));await settled();};
/** Moves the gun and applies it in Appearance & weapons. */
const applyGun=async(scale:number)=>{await go('weapons');act(()=>put({...shown,preparation_options:{...shown.preparation_options,weapon:{...gun,scale}}} as unknown as Project));await settled();await press('Apply gun changes');};
beforeEach(()=>{
  vi.clearAllMocks();names=0;test++;first=output(`prepared-${test}-0`);
  native.preparationConvert.mockImplementation(async(_:Project,__:PreparationAnalysis,options:PreparationOptions)=>{const result=output(`prepared-${test}-${++names}`);made.set(result.report,{result,options});return result;});
  native.preparationAccept.mockImplementation(async(project:Project,result:Output)=>using(project,result));
  native.preparationResume.mockImplementation(async(project:Project)=>{const {result,options}=made.get(project.preparation_report)!;return {analysis,result,made_with:{options,mode:'rigged_humanoid',source:analysis.source_original,rotation:[0,0,0]}};});
  native.preparationReview.mockResolvedValue([]);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.validateAssetPath.mockImplementation(async(path:string)=>path);
  native.preparationHandoffCheck.mockImplementation(async(project:Project)=>JSON.stringify((project.preparation_options as PreparationOptions).weapon)===JSON.stringify(made.get(project.preparation_report)?.options.weapon)?{state:'passes'}:{state:'refused',error:{kind:'validation',message:"The gun's placement changed since this model was prepared.",details:''}});
});
const suggested=analysis.suggestions;
const opened=async()=>{
  const options={fit_mode:'preserve_proportions',arm_skinning:'smooth_twist',mapping:suggested.mapping,mapping_anchors:suggested.assistance?.anchors??{},source_roles:suggested.source!.roles,target_roles:suggested.target.roles,preserve_physics_bones:false,weapon:gun,reviewed:true} as unknown as PreparationOptions;
  made=new Map([[first.report,{result:first,options}]]);
  render(<App from={using({...projectFixture.cases[0].expected,original_model:analysis.target_model,model_input_mode:'rigged_humanoid',preparation_options:options} as unknown as Project,first)}/>);
  await settled();await press('Change the preparation');expect(bar()).toHaveTextContent(IN_USE);
};
const offered=()=>screen.queryByRole('button',{name:/Use this model/});

describe('A model prepared again in Appearance & weapons',()=>{
  it.each([['was only opened',false],['had converted before',true]])('is the one in use on the Prepare model page that %s, and the one before is not offered',async(_,converted)=>{
    await opened();
    if(converted){act(()=>put({...shown,preparation_options:{...shown.preparation_options,weapon:{...gun,scale:1.2}}} as unknown as Project));await settled();await press(/^Prepare model/);expect(names).toBe(1);expect(bar()).toHaveTextContent(IN_USE);}
    for(const scale of [1.5,2]){
      await applyGun(scale);const newest=output(`prepared-${test}-${names}`);expect(shown.dmx).toBe(newest.dmx);
      // While the page is not shown it reads nothing, and it offers nothing older either.
      expect(offered()).toBeNull();const reads=native.preparationResume.mock.calls.length;await settled();expect(native.preparationResume).toHaveBeenCalledTimes(reads);
      await go('prepare');expect(bar()).toHaveTextContent(IN_USE);expect(offered()).toBeNull();
      expect(shown.dmx).toBe(newest.dmx);expect(choices().weapon).toMatchObject({scale});expect(native.preparationResume.mock.lastCall![0].preparation_report).toBe(newest.report);
    }
    expect(native.preparationAccept).toHaveBeenCalledTimes(converted?3:2);
  });
  it('is told from choices changed on the page afterwards',async()=>{
    await opened();await applyGun(1.5);await go('prepare');
    const weapon=(scale:number)=>act(()=>put({...shown,preparation_options:{...shown.preparation_options,weapon:{...gun,scale}}} as unknown as Project));
    weapon(1);await vi.waitFor(()=>expect(bar()).not.toHaveTextContent(IN_USE),{timeout:3000});expect(offered()).toBeNull();
    weapon(1.5);await vi.waitFor(()=>expect(bar()).toHaveTextContent(IN_USE),{timeout:3000});
  });
  it('puts the result away too where the project takes a ready-made model',async()=>{
    await opened();act(()=>put({...shown,dmx:'D:\\ready.dmx',preparation_report:'',preparation_blend:''} as Project));await settled();
    expect(offered()).toBeNull();expect(bar()).toHaveTextContent(READY);expect(native.preparationResume).toHaveBeenCalledOnce();
  });
});
