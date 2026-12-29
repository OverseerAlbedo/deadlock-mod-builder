import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { useState } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { modelOf, noteSameModel, sameModel } from './sameModel';
import type { PropRecord, PreparationAnalysis, PreparationOptions } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationWeaponPreview:vi.fn(),preparationHandoffCheck:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
// Blender saves one file in two forms: the app's copies of it have either checksum.
const MINE='382dc85c'.repeat(8),ONE='6b0699bb8215a32741519d71c1f5ffe41a602f3e093febdd95ca2d2b403af62a',TWO='0e58846da1b4b373b496671b7df1b9294d1b03c25a0803445332b6e1c1c5cd3e',OTHER='c'.repeat(64);
const FILE='D:\\models\\first.blend',RENAMED='D:\\models\\renamed.blend',SECOND='D:\\models\\second.blend',ROOT='C:\\work\\humanoid_preparation\\';
const READY='Ready to prepare',IN_USE='Your prepared model is in use';
const row=(name:string,type:string,status:string)=>({name,type,status,reason:status==='excluded'?'excluded by you':''});
const excluded=(options:PreparationOptions)=>Boolean(options.scene?.exclude?.includes('Hair'));
/** A check: every one has a copy in a folder of its own. */
const checkOf=(folder:string,file:string,copy:string,options:PreparationOptions={})=>({source:`${ROOT}${folder}\\source\\${file.split('\\').pop()}`,source_original:file,source_sha256:copy,source_files:[{relative:'',sha256:file===SECOND?OTHER:MINE},{relative:'skin.png',sha256:'d'.repeat(64)}],rotation:[0,0,0],target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),
  analysis:{...sourceFixture.inspection,scene:{policy:'',character_rig:'Armature',objects:[row('Armature','ARMATURE','character'),row('Hair','MESH',excluded(options)?'excluded':'included')],notes:[],warning:''}},
  target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,clothing:null,root:ROOT+folder}) as unknown as PreparationAnalysis;
const output=(name:string)=>({dmx:`C:\\${name}.dmx`,blend:`C:\\${name}.blend`,report:ROOT+'made\\prepared-1\\report.json',textures:'',target_model:'models/heroes/test.vmdl',warnings:[]});
const prepared={...projectFixture.cases[0].expected,original_model:'models/heroes/test.vmdl',preparation_source:FILE,dmx:'C:\\old.dmx',preparation_blend:'C:\\old.blend',preparation_report:output('old').report,preparation_options:{fit_mode:'preserve_proportions'},model_input_mode:'rigged_humanoid'} as unknown as Project;
const choices=(project:Project)=>project.preparation_options as PreparationOptions;
/** What the prepared model was made of, and the checks made since (a copy's path with its checksum). */
let made:{file:string;options:PreparationOptions},copies:Map<string,string>,forms:string[],shown:Project,steps:{undo:()=>void;redo:()=>void};
const refused=(message:string)=>({state:'refused',error:{kind:'validation',message,details:message}});
const saysModel='The model file or its preparation mode changed since this model was prepared.';
function Harness({from}:{from:Project}){
  const [history,setHistory]=useState({all:[from],at:0});
  steps={undo:()=>setHistory(h=>({...h,at:h.at-1})),redo:()=>setHistory(h=>({...h,at:h.at+1}))};
  shown=history.all[history.at];
  return <PreparationPage project={history.all[history.at]} update={next=>setHistory(h=>({all:[...h.all.slice(0,h.at+1),next],at:h.at+1}))} busy={false} operate={async(_,task)=>task()} next={()=>undefined}/>;
}
const bar=()=>document.querySelector('.studio-action-bar')!,settled=async()=>{await act(async()=>{});await act(async()=>{});};
const change=async()=>{fireEvent.click(await screen.findByRole('button',{name:'Change the preparation'}));await vi.waitFor(()=>expect(bar()).not.toBeNull());await settled();};
const checked=async(times:number)=>{await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledTimes(times),{timeout:3000});await settled();};
const load=(file?:string)=>{
  if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/^Model file & orientation/}));
  if(file){fireEvent.change(screen.getByLabelText('Model file'),{target:{value:file}});fireEvent.blur(screen.getByLabelText('Model file'));}
  fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));
};
const hair=()=>{if(!screen.queryByRole('checkbox',{name:'Keep Hair'}))fireEvent.click(screen.getByRole('button',{name:/^Scene objects/}));fireEvent.click(screen.getByRole('checkbox',{name:'Keep Hair'}));};
beforeEach(()=>{
  vi.clearAllMocks();made={file:FILE,options:choices(prepared)};copies=new Map([[checkOf('made',FILE,ONE).source,ONE]]);forms=[];
  native.preparationResume.mockResolvedValue({analysis:checkOf('made',FILE,ONE),result:output('old'),made_with:{options:made.options,mode:'rigged_humanoid',source:FILE,rotation:[0,0,0]}});
  native.preparationInspect.mockImplementation(async(project:Project,file:string)=>{const value=checkOf(`again${copies.size}`,file,file===SECOND?OTHER:forms.shift()??ONE,choices(project));copies.set(value.source,value.source_sha256);return value;});
  native.preparationSuggest.mockResolvedValue(sourceFixture.cases[1].expected);native.preparationReview.mockResolvedValue([]);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));
  // As the conversion does: the check's own copy has to have the checksum that the check says.
  native.preparationConvert.mockImplementation(async(project:Project,value:PreparationAnalysis,options:PreparationOptions)=>{if(copies.get(value.source)!==value.source_sha256)throw new Error('Workspace source changed; import it again.');made={file:project.preparation_source,options};return output('new');});
  native.preparationAccept.mockImplementation(async(project:Project,result:ReturnType<typeof output>)=>({...project,dmx:result.dmx}));native.validateAssetPath.mockImplementation(async(path:string)=>path);
  // The same content under another name is the same model file.
  native.preparationHandoffCheck.mockImplementation(async(project:Project)=>{const now=choices(project);
    if(now.fit_mode!==made.options.fit_mode)return refused('Model fitting changed since this model was prepared.');
    if((project.preparation_source===SECOND)!==(made.file===SECOND))return refused(saysModel);
    return excluded(now)!==excluded(made.options)?refused('The scene objects changed since this model was prepared.'):{state:'passes'};});
});

describe.each([['the form it was prepared from',ONE],['the other form',TWO]])('The same model checked again, its copy saved in %s',(_,form)=>{
  it('stays in use after Load and check only, under its own and another name',async()=>{
    for(const file of [undefined,RENAMED]){
      forms=[form];native.preparationInspect.mockClear();const view=render(<Harness from={prepared}/>);await change();expect(bar()).toHaveTextContent(IN_USE);
      load(file);await checked(1);expect(bar()).toHaveTextContent(IN_USE);view.unmount();
    }
  });
  it('is in use again once a scene object set aside is ticked again, each time checked by itself',async()=>{
    forms=[form,form];render(<Harness from={prepared}/>);await change();
    hair();await checked(1);expect(bar()).toHaveTextContent(READY);
    hair();await checked(2);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is in use when the preparation is opened with a choice to check, and that choice is taken back',async()=>{
    forms=[form,form];render(<Harness from={{...prepared,preparation_options:{...prepared.preparation_options,scene:{exclude:['Hair']}}} as unknown as Project}/>);await change();
    await checked(1);expect(bar()).not.toHaveTextContent(IN_USE);hair();await checked(2);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is in use again when a choice changed before the check is changed back after it',async()=>{
    const fit=async(name:RegExp)=>{fireEvent.click(screen.getByRole('tab',{name:/^Fit & review/}));fireEvent.click(screen.getByRole('radio',{name}));await settled();};
    forms=[ONE,form];render(<Harness from={{...prepared,dmx:'',preparation_report:'',preparation_blend:''} as Project}/>);load(FILE);await checked(1);
    fireEvent.click(within(bar() as HTMLElement).getByRole('button',{name:/^Prepare model/}));await vi.waitFor(()=>expect(native.preparationAccept).toHaveBeenCalledOnce());await settled();expect(bar()).toHaveTextContent(IN_USE);
    await fit(/^Match hero proportions/);load();await checked(2);expect(bar()).toHaveTextContent(READY);
    await fit(/^Preserve source proportions/);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is checked again before it is converted where Undo brought back what the check on the page did not read',async()=>{
    forms=[form,form];made.options={fit_mode:'match_target'};render(<Harness from={prepared}/>);await change();expect(bar()).not.toHaveTextContent(IN_USE);
    hair();await checked(1);
    const prepare=async(times:number)=>{
      await settled();fireEvent.click(within(bar() as HTMLElement).getByRole('button',{name:/^Prepare model/}));await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledOnce());await settled();
      const [project,value,options]=native.preparationConvert.mock.calls[0] as [Project,PreparationAnalysis,PreparationOptions];native.preparationConvert.mockClear();
      expect(native.preparationInspect).toHaveBeenCalledTimes(times);expect(value.source).toContain(`again${times}`);expect(copies.get(value.source)).toBe(value.source_sha256);
      expect(excluded(options)).toBe(excluded(choices(project)));expect(value.analysis.scene!.objects[1].status).toBe(excluded(options)?'excluded':'included');return excluded(options);
    };
    // The check wrote a step of its own after the choice's.
    while(excluded(choices(shown)))act(()=>steps.undo());
    expect(await prepare(2)).toBe(false);
  });
  it('is converted from the check on the page after Undo and Redo, which that check did read',async()=>{
    forms=[form];made.options={fit_mode:'match_target'};render(<Harness from={prepared}/>);await change();hair();await checked(1);
    act(()=>steps.undo());act(()=>steps.redo());await settled();expect(excluded(choices(shown))).toBe(true);
    fireEvent.click(within(bar() as HTMLElement).getByRole('button',{name:/^Prepare model/}));await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledOnce());await settled();
    const [,value,options]=native.preparationConvert.mock.calls[0] as [Project,PreparationAnalysis,PreparationOptions];
    expect(native.preparationInspect).toHaveBeenCalledOnce();expect(value.source).toContain('again1');expect(value.analysis.scene!.objects[1].status).toBe('excluded');expect(excluded(options)).toBe(true);
  });
});
it('another model file is another model, with the same counts and the same choices',async()=>{
  render(<Harness from={prepared}/>);await change();load(SECOND);await checked(1);expect(bar()).toHaveTextContent(READY);expect(screen.queryByText('Prepared output')).toBeNull();
});
it('is in use after Load and check only with attached props, whose copies are in the folder of each check',async()=>{
  const prop=(folder:string,copy:string)=>({selection:{source:'D:\\models\\hat.blend',mode:'rigid',source_files:[{relative:'',sha256:'e'.repeat(64)}]},source:`${ROOT}${folder}\\props\\0\\hat.blend`,source_sha256:copy,analysis:sourceFixture.inspection}) as unknown as PropRecord;
  const withProp=(folder:string,value:PreparationAnalysis,copy:string)=>({...value,geometry_customization:{props:[prop(folder,copy)],face:null}});
  native.preparationResume.mockResolvedValue({analysis:withProp('made',checkOf('made',FILE,ONE),ONE),result:output('old'),made_with:{options:made.options,mode:'rigged_humanoid',source:FILE,rotation:[0,0,0]}});
  native.preparationInspect.mockImplementation(async()=>withProp('again1',checkOf('again1',FILE,ONE),TWO));
  render(<Harness from={prepared}/>);await change();expect(bar()).toHaveTextContent(IN_USE);load();await checked(1);expect(bar()).toHaveTextContent(IN_USE);
});
it.each([['garment','clothing'],['gun file','weapon_file'],['prop','props']])('is in use after Load and check only where only the folder of a file outside that of the %s is another one',async(_,part)=>{
  const added=(value:PreparationAnalysis,folder:string,sum:string)=>{const file={selection:{source:'D:\\models\\part.pmx',mode:'fitted',source_files:[{relative:'',sha256:'e'.repeat(64)},{relative:`${folder}toon01.bmp`,sha256:sum}]},source:value.root+'part.blend',source_sha256:value.source_sha256,analysis:sourceFixture.inspection};
    return {...value,...(part==='props'?{geometry_customization:{props:[file],face:null}}:{[part]:file})} as unknown as PreparationAnalysis;};
  const from=(part==='weapon_file'?{...prepared,preparation_options:{...prepared.preparation_options,weapon_source:'D:\\models\\part.pmx'}}:prepared) as unknown as Project;
  native.preparationResume.mockResolvedValue({analysis:added(checkOf('made',FILE,ONE),'..\\..\\5.2\\','1'),result:output('old'),made_with:{options:choices(from),mode:'rigged_humanoid',source:FILE,rotation:[0,0,0]}});
  for(const [sum,says] of [['1',IN_USE],['2',READY]]){
    native.preparationInspect.mockClear();native.preparationInspect.mockImplementation(async()=>added(checkOf('again1',FILE,TWO),'..\\..\\5.3\\',sum));
    const view=render(<Harness from={from}/>);await settled();load();await checked(1);expect(bar()).toHaveTextContent(says);view.unmount();
  }
});
it('is checked again before it is converted where a later check was not taken by the page',async()=>{
  made.options={fit_mode:'match_target'};render(<Harness from={prepared}/>);await change();
  // The bar offers it once the saved-model check has answered.
  const press=async()=>{fireEvent.click(await within(bar() as HTMLElement).findByRole('button',{name:/^Prepare model/}));await settled();};
  // The later check ends after a choice was changed, so the page keeps the one before it.
  let end=()=>{};const answer=native.preparationInspect.getMockImplementation()!;
  native.preparationInspect.mockImplementationOnce(async(...given)=>{await new Promise<void>(done=>{end=done;});return answer(...given);});
  load();await settled();fireEvent.click(screen.getByRole('tab',{name:/^Fit & review/}));fireEvent.click(screen.getByRole('radio',{name:/^Match hero proportions/}));fireEvent.click(screen.getByRole('radio',{name:/^Preserve source proportions/}));
  await act(async()=>end());await settled();expect(native.preparationInspect).toHaveBeenCalledOnce();
  await press();await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledOnce());await settled();
  expect(native.preparationInspect).toHaveBeenCalledTimes(2);expect(native.preparationConvert.mock.calls[0][1].source).toContain('again2');
});
it("sends the shown model's own check with its corrections where a later check was not taken by the page",async()=>{
  render(<Harness from={prepared}/>);await change();load();await checked(1);expect(bar()).toHaveTextContent(IN_USE);
  const correct=async()=>{fireEvent.click(screen.getByRole('button',{name:'Re-export corrections',hidden:true}));await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalled());await settled();const [,value,,correction]=native.preparationConvert.mock.lastCall!;expect(correction).toBe(true);return (value as PreparationAnalysis).source;};
  let end=()=>{};const answer=native.preparationInspect.getMockImplementation()!;
  native.preparationInspect.mockImplementationOnce(async(...given)=>{await new Promise<void>(done=>{end=done;});return answer(...given);});
  load();await settled();fireEvent.click(screen.getByRole('tab',{name:/^Fit & review/}));
  for(const name of [/^Match hero proportions/,/^Preserve source proportions/]){fireEvent.click(screen.getByRole('radio',{name}));await settled();}
  await act(async()=>end());await settled();expect(bar()).toHaveTextContent(IN_USE);
  expect(await correct()).toContain('\\made\\');expect(native.preparationReview.mock.lastCall![1].source).toContain('\\made\\');
});
describe('Load and check only on a project just opened',()=>{
  const card=()=>document.querySelector('.prep-done')!,open=async(from=prepared)=>{const view=render(<Harness from={from}/>);await settled();return view;};
  it.each([['its own file',undefined,ONE],['its own file, the copy in the other form',undefined,TWO],['the file under another name',RENAMED,ONE],['the file under another name, the copy in the other form',RENAMED,TWO]])('stays in use with %s',async(_,file,form)=>{
    forms=[form];await open();expect(card()).toHaveTextContent('Your model is prepared.');load(file);await checked(1);
    expect(bar()).toHaveTextContent(IN_USE);
    // And again, and with a choice changed and changed back.
    forms=[ONE,form,TWO];load();await checked(2);expect(bar()).toHaveTextContent(IN_USE);
    hair();await checked(3);expect(bar()).toHaveTextContent(READY);hair();await checked(4);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is ready to prepare with another model, and in use with its own again',async()=>{
    await open();load(SECOND);await checked(1);expect(bar()).toHaveTextContent(READY);expect(screen.queryByText('Prepared output')).toBeNull();
    load(FILE);await checked(2);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('says that the choices changed on the card, and is not in use after the check',async()=>{
    for(const [options,says] of [[{scene:{exclude:['Hair']}},'The scene objects changed.'],[{fit_mode:'match_target'},'Prepare model makes it again with your choices']] as const){
      native.preparationInspect.mockClear();const view=await open({...prepared,preparation_options:{...prepared.preparation_options,...options}} as unknown as Project);
      await vi.waitFor(()=>expect(card()).toHaveTextContent('Your choices changed since this model was prepared'));expect(card()).toHaveTextContent(says);
      load();await checked(1);expect(bar()).toHaveTextContent(READY);view.unmount();
    }
  });
  it('checks its own file in the orientation it was prepared in',async()=>{
    const turned={...checkOf('made',FILE,ONE),rotation:[0,0,180]};native.preparationResume.mockResolvedValue({analysis:turned,result:output('old'),made_with:{options:made.options,mode:'rigged_humanoid',source:FILE,rotation:[0,0,180]}});
    const answer=native.preparationInspect.getMockImplementation()!;native.preparationInspect.mockImplementation(async(project:Project,file:string,rotation:number[])=>({...await answer(project,file,rotation),rotation}));
    await open();load();await checked(1);expect(native.preparationInspect.mock.lastCall![2]).toEqual([0,0,180]);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is checked as before where the saved preparation cannot be read',async()=>{
    native.preparationResume.mockRejectedValue(new Error('gone'));await open();load();await checked(1);expect(bar()).toHaveTextContent(READY);
  });
});
describe('Prepare model again',()=>{
  const press=async()=>{fireEvent.click(screen.getByRole('tab',{name:/^Fit & review/}));fireEvent.click(screen.getByRole('button',{name:'Prepare model again'}));await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledOnce());await settled();return native.preparationConvert.mock.calls[0][1] as PreparationAnalysis;};
  it('converts from the check on the page where Undo came before another one began',async()=>{
    render(<Harness from={prepared}/>);await change();hair();await settled();expect(bar()).toHaveTextContent(READY);
    act(()=>steps.undo());await settled();expect(bar()).toHaveTextContent(IN_USE);
    const value=await press();expect(native.preparationInspect).not.toHaveBeenCalled();expect(value.source).toContain('\\made\\');expect(value.analysis.scene!.objects[1].status).toBe('included');
  });
  it('checks again first where a later check was not taken by the page',async()=>{
    render(<Harness from={prepared}/>);await change();load();await checked(1);
    let end=()=>{};const answer=native.preparationInspect.getMockImplementation()!;
    native.preparationInspect.mockImplementationOnce(async(...given)=>{await new Promise<void>(done=>{end=done;});return answer(...given);});
    load();await settled();hair();act(()=>steps.undo());await settled();await act(async()=>end());await settled();expect(bar()).toHaveTextContent(IN_USE);
    const value=await press();expect(native.preparationInspect).toHaveBeenCalledTimes(3);expect(value.source).toContain('again3');
  });
});
describe('Two checks',()=>{
  const files=(model:string,...beside:[string,string][])=>[{relative:'',sha256:model},...beside.map(([relative,sha256])=>({relative,sha256}))];
  const check=(folder:string,file:string,copy:string,source_files?:ReturnType<typeof files>)=>({...checkOf(folder,file,copy),source_files}) as PreparationAnalysis;
  const same=(a:PreparationAnalysis,b:PreparationAnalysis)=>{const says=sameModel(a,b);noteSameModel(a,b);expect(modelOf(a)===modelOf(b)).toBe(says);return says;};
  it('are of the same model where the files they read are the same, in any order and with one listed twice',()=>{
    expect(same(check('a',FILE,ONE,files(MINE,['skin.png','1'],['..\\eye.png','2'])),check('b',RENAMED,TWO,[...files(MINE,['..\\eye.png','2'],['skin.png','1']).reverse(),{relative:'skin.png',sha256:'1'}]))).toBe(true);
  });
  it('are of another model where a file beside it changed, also when the copy has the checksum of the file',()=>{
    expect(same(check('a',FILE,ONE,files(MINE,['skin.png','1'])),check('b',FILE,ONE,files(MINE,['skin.png','2'])))).toBe(false);
    const glb='D:\\models\\first.glb',sum='f'.repeat(64);
    expect(same(check('a',glb,sum,files(sum,['skin.png','1'])),check('b',glb,sum,files(sum,['skin.png','2'])))).toBe(false);
  });
  it('compare a file outside the folder of the model by its name and checksum, one inside it by its path',()=>{
    const outside=['..\\..\\Blender 5.2\\toons\\toon01.bmp','../../blender 5.3/toons/Toon01.bmp','E:\\Blender\\toon01.bmp','\\\\server\\share\\toon01.bmp'];
    for(const path of outside){
      expect(same(check('a',FILE,ONE,files(MINE,[outside[0],'1'])),check('b',FILE,TWO,files(MINE,[path,'1'])))).toBe(true);
      expect(same(check('a',FILE,ONE,files(MINE,[outside[0],'1'])),check('b',FILE,ONE,files(MINE,[path,'2'])))).toBe(false);
      expect(same(check('a',FILE,ONE,files(MINE,[outside[0],'1'])),check('b',FILE,ONE,files(MINE,[path.replace(/toon01/i,'toon02'),'1'])))).toBe(false);
    }
    for(const path of ['b\\skin.png','skin.png','A\\skin.png'])expect(same(check('a',FILE,ONE,files(MINE,['a\\skin.png','1'])),check('b',FILE,ONE,files(MINE,[path,'1'])))).toBe(false);
  });
  it("are of the same model where the later one read the app's copy of the earlier one's file",()=>{
    const first=check('a',FILE,TWO,files(MINE,['skin.png','1'])),copy=check('b',first.source,ONE,files(TWO));
    expect(same(first,copy)).toBe(true);
    // And the copy of that copy.
    expect(same(copy,check('c',copy.source,TWO,files(ONE)))).toBe(true);
    expect(same(first,check('d',first.source,ONE,files('9'.repeat(64))))).toBe(false);
  });
  it('are told by the checksum of the copy where one does not say its files',()=>{
    expect(same(check('a',FILE,ONE),check('b',FILE,ONE,files('7'.repeat(64))))).toBe(true);expect(same(check('a',FILE,ONE),check('b',FILE,TWO))).toBe(false);
  });
});
