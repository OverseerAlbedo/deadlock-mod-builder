import { readFileSync } from 'node:fs';
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { useRef, useState } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { keepStep, type ProjectStep } from './projectStep';
import type { PreparationAnalysis, PreparationOptions } from './models';
import type { Project } from '../models';
import { useProjectHistory, type HistoryControls } from '../history/useProjectHistory';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationWeaponPreview:vi.fn(),preparationHandoffCheck:vi.fn(),validateAssetPath:vi.fn(),previewSource:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('../preview/GltfViewport',()=>({default:()=><div data-testid="model-view"/>}));
vi.mock('../preview/gltf-packet',async original=>({...await original<typeof import('../preview/gltf-packet')>(),decodeGltfPreview:()=>({metadata:{source_sha256:'a'.repeat(64)}})}));
/** What the page gives Fit & review to change the face with. */
const fit=vi.hoisted(()=>({props:{} as {changeFace:(values:object)=>void}}));
vi.mock('./panels/FitPanel',async original=>{const own=await original<typeof import('./panels/FitPanel')>();return {...own,FitPanel:(props:Parameters<typeof own.FitPanel>[0])=>{fit.props=props as unknown as typeof fit.props;return own.FitPanel(props);}};});
const FILE='D:\\models\\first.blend',ROOT='C:\\work\\humanoid_preparation\\',COPY=ROOT+'made\\source\\first.blend',READY='Ready to prepare',IN_USE='Your prepared model is in use';
const suggested=sourceFixture.cases[1].expected as unknown as PreparationAnalysis['suggestions'],roles=suggested.source!.roles;
const chest=sourceFixture.inspection.bones.find(bone=>bone.name===roles.chest)!.position;
const bone=(name:string,parent:string|undefined,position:number[])=>({name,parent,position});
/** A tail, hair and a chest pair beside the body. */
const PARTS=[bone('Tail_0',roles.pelvis,[0,.12,.95]),bone('Tail_1','Tail_0',[0,.3,.8]),bone('Tail_2','Tail_1',[0,.45,.6]),bone('Hair_0',roles.head,[0,.08,1.85]),bone('Hair_1','Hair_0',[0,.12,1.7]),bone('Hair_2','Hair_1',[0,.14,1.55]),
  bone('Skn_L_Chest',roles.chest,[.09,chest[1]-.12,chest[2]]),bone('Skn_R_Chest',roles.chest,[-.09,chest[1]-.12,chest[2]])];
const row=(name:string,type:string,status:string)=>({name,type,status,reason:status==='excluded'?'excluded by you':''});
const excluded=(options:PreparationOptions)=>Boolean(options.scene?.exclude?.includes('Scarf'));
let checks:number,parts:typeof PARTS;
const checkOf=(folder:string,options:PreparationOptions={})=>({source:`${ROOT}${folder}\\source\\first.blend`,source_original:FILE,source_sha256:'a'.repeat(64),source_files:[{relative:'',sha256:'b'.repeat(64)}],rotation:[0,0,0],target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),
  analysis:{...sourceFixture.inspection,bones:[...sourceFixture.inspection.bones,...parts],weighted_bones:[...sourceFixture.inspection.weighted_bones,...parts.map(part=>part.name)],scene:{policy:'',character_rig:'Armature',objects:[row('Armature','ARMATURE','character'),row('Scarf','MESH',excluded(options)?'excluded':'included')],notes:[],warning:''}},
  target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:suggested,clothing:null,root:ROOT+folder}) as unknown as PreparationAnalysis;
const output={dmx:'C:\\old.dmx',blend:'C:\\old.blend',report:ROOT+'made\\prepared-1\\report.json',textures:'',target_model:'models/heroes/test.vmdl',warnings:[]};
/** A project as a conversion leaves it: it names the app's own copy of the model file (Rust `service.rs handoff`). */
const start={...projectFixture.cases[0].expected,original_model:'models/heroes/test.vmdl',preparation_source:COPY,dmx:output.dmx,preparation_blend:output.blend,preparation_report:output.report,model_input_mode:'rigged_humanoid'} as unknown as Project;
const choices=(project:Project)=>project.preparation_options as PreparationOptions;
const withThem=(options:Partial<PreparationOptions>)=>({...start,preparation_options:{...choices(start),...options}}) as unknown as Project;
/** A prepared project's choices: everything a check writes, as the conversion left it confirmed. */
const asPrepared=():PreparationOptions=>({fit_mode:'preserve_proportions',arm_skinning:'smooth_twist',influence_limit:4,complete_mapping:true,mapping:suggested.mapping,mapping_anchors:suggested.assistance?.anchors??{},source_roles:roles,target_roles:suggested.target.roles,
  preserve_physics_bones:true,automatic_secondary_motion:true,breast_motion:true,butt_motion:false,physics_roots:['Tail_0'],reviewed:true,follow_motion_reviewed:true}) as unknown as PreparationOptions;
/** The app's document with its own history (`App.tsx updateProject`). */
let history:HistoryControls,shown:Project;const next=vi.fn(),tell=vi.fn();
function App({from}:{from:Project}){
  const [project,setProject]=useState(from),[busy,setBusy]=useState(false),current=useRef(from),active=useRef(false);shown=project;
  const write=(next:Project)=>{current.current=next;setProject(next);return true;};
  const kept=useProjectHistory({read:()=>current.current,write,blocked:busy});history=kept.controls;
  const update=(next:Project,step?:ProjectStep)=>{const before=current.current;write(next);keepStep(kept,before,next,active.current,step);};
  return <PreparationPage expert project={project} update={update} busy={busy} operate={async(_,task)=>{active.current=true;setBusy(true);try{await task();}catch{/* the app shows the error */}finally{active.current=false;setBusy(false);}}} next={next} tell={tell}/>;
}
const bar=()=>document.querySelector('.studio-action-bar')!,settled=async()=>{await act(async()=>{});await act(async()=>{});};
const change=async()=>{fireEvent.click(await screen.findByRole('button',{name:'Change the preparation'}));await vi.waitFor(()=>expect(bar()).not.toBeNull());await settled();};
const load=async()=>{if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/^Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await settled();await settled();};
const checked=async(times:number)=>{await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledTimes(times),{timeout:3000});await settled();await settled();};
const sorted=(roots?:string[])=>JSON.stringify([...(roots??[])].sort());
let made:PreparationOptions;
let named:string;
const from=()=>({...withThem(made),preparation_source:named}) as Project;
const checkedFile=(project:Project,path:string,rotation:number[])=>({...checkOf(`again${++checks}`,choices(project)),source_original:path,rotation}) as PreparationAnalysis;
/** What accepting a conversion leaves of the project, as `handoff` writes it: the names of the results, and the own copy of the check it was made from. */
const accept=(result:typeof output)=>native.preparationAccept.mockImplementation(async(project:Project)=>({...project,dmx:result.dmx,preparation_blend:result.blend,preparation_report:result.report,preparation_source:(native.preparationConvert.mock.lastCall![1] as PreparationAnalysis).source}));
beforeEach(()=>{
  vi.clearAllMocks();checks=0;named=COPY;parts=PARTS;made=asPrepared();
  native.preparationResume.mockImplementation(async()=>({analysis:checkOf('made'),result:output,made_with:{options:made,mode:'rigged_humanoid',source:FILE,rotation:[0,0,0]}}));
  // As the back end does: the check names the file it was asked to read, also one of the app's own copies.
  native.preparationInspect.mockImplementation(async(project:Project,path:string,rotation:number[])=>checkedFile(project,path,rotation));
  native.preparationSuggest.mockResolvedValue(suggested);native.preparationReview.mockResolvedValue([]);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.validateAssetPath.mockImplementation(async(path:string)=>path);
  native.preparationHandoffCheck.mockImplementation(async(project:Project)=>{const now=choices(project),says=sorted(now.physics_roots)!==sorted(made.physics_roots)?'The moving-part choices changed since this model was prepared.':excluded(now)!==excluded(made)?'The scene objects changed since this model was prepared.':'';
    return says?{state:'refused',error:{kind:'validation',message:says,details:says}}:{state:'passes'};});
});

describe('A check that adds the moving parts found since the choices were saved',()=>{
  const parts=()=>fireEvent.click(screen.getByRole('tab',{name:/^Moving parts/}));
  const untick=async(names:string[])=>{for(const name of names)await act(async()=>{fireEvent.click(document.getElementById(document.querySelector(`[id$="${name}-check"]`)!.id)!);});await settled();};
  it.each([['on a project just opened',false],['after Change the preparation',true]])('is ready to prepare, and in use again once they are unticked, %s',async(_,open)=>{
    render(<App from={from()}/>);await settled();if(open)await change();await load();
    const added=choices(shown).physics_roots!.filter(root=>root!=='Tail_0');expect(added.sort()).toEqual(['Hair_0','Skn_L_Chest','Skn_R_Chest']);expect(choices(shown).physics_kinds).toEqual({Skn_L_Chest:'breast',Skn_R_Chest:'breast'});
    expect(bar()).toHaveTextContent(READY);parts();
    await untick(added.slice(1));expect(bar()).toHaveTextContent(READY);await untick(added.slice(0,1));
    expect(choices(shown).physics_roots).toEqual(['Tail_0']);expect(choices(shown).physics_kinds).toBeDefined();expect(bar()).toHaveTextContent(IN_USE);
    await untick(['Hair_0']);expect(bar()).toHaveTextContent(READY);await untick(['Hair_0']);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is in use again where the choices as opened read otherwise than those the model was made with',async()=>{
    render(<App from={withThem({...made,fit_floor:'ankles',scene:{exclude:[],include:['Scarf']}})}/>);await settled();await load();expect(bar()).toHaveTextContent(READY);
    parts();await untick(['Hair_0','Skn_L_Chest','Skn_R_Chest']);expect(bar()).toHaveTextContent(IN_USE);
  });
});
describe.each([['the app\'s own copy, as a conversion leaves it',COPY],['the user\'s own file',FILE]])('Undo after a check, on a prepared project that names %s',(_,file)=>{
  beforeEach(()=>{named=file;});
  const scarf=()=>{if(!screen.queryByRole('checkbox',{name:'Keep Scarf'}))fireEvent.click(screen.getByRole('button',{name:/^Scene objects/}));fireEvent.click(screen.getByRole('checkbox',{name:'Keep Scarf'}));};
  it('gives the object back, and the page checks again; Redo sets it aside again',async()=>{
    parts=PARTS.slice(0,3);render(<App from={from()}/>);await settled();await change();expect(history.canUndo).toBe(false);
    scarf();await settled();await checked(1);expect(excluded(choices(shown))).toBe(true);expect(bar()).toHaveTextContent(READY);
    expect(history.canUndo).toBe(true);act(()=>history.undo());await settled();expect(excluded(choices(shown))).toBe(false);expect(bar()).toHaveTextContent(IN_USE);
    await checked(2);expect(excluded(choices(native.preparationInspect.mock.lastCall![0]))).toBe(false);expect(bar()).toHaveTextContent(IN_USE);
    expect(history.canRedo).toBe(true);act(()=>history.redo());await checked(3);expect(excluded(choices(native.preparationInspect.mock.lastCall![0]))).toBe(true);expect(bar()).toHaveTextContent(READY);expect(history.canUndo).toBe(true);
  });
  it('takes back the user\'s change together with what the check added, in one step',async()=>{
    render(<App from={from()}/>);await settled();await change();scarf();await settled();await checked(1);
    expect(choices(shown).physics_roots).toContain('Hair_0');expect(bar()).toHaveTextContent(READY);expect(history.canUndo).toBe(true);
    act(()=>history.undo());await settled();expect(excluded(choices(shown))).toBe(false);expect(choices(shown).physics_roots).toEqual(['Tail_0']);expect(bar()).toHaveTextContent(IN_USE);expect(history.canUndo).toBe(false);
    // The check after it adds nothing again: the model stays in use, and Redo is there.
    await checked(2);expect(choices(shown).physics_roots).toEqual(['Tail_0']);expect(bar()).toHaveTextContent(IN_USE);expect(history.canRedo).toBe(true);
    act(()=>history.redo());await checked(3);expect(excluded(choices(shown))).toBe(true);expect(choices(shown).physics_roots).toContain('Hair_0');expect(bar()).toHaveTextContent(READY);
    act(()=>history.undo());await settled();expect(bar()).toHaveTextContent(IN_USE);await checked(4);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('takes back what Load and check only added, in a step of its own',async()=>{
    render(<App from={from()}/>);await settled();await change();await load();expect(choices(shown).physics_roots).toContain('Hair_0');expect(bar()).toHaveTextContent(READY);
    act(()=>history.undo());await settled();expect(choices(shown).physics_roots).toEqual(['Tail_0']);expect(bar()).toHaveTextContent(IN_USE);expect(history.canUndo).toBe(false);
  });
  it('takes back a part of the face, with its joint matches',async()=>{
    parts=PARTS.slice(0,3);const more={...suggested,mapping:{...suggested.mapping,Tail_2:'head'}};native.preparationSuggest.mockResolvedValue(more);
    render(<App from={from()}/>);await settled();await change();const before=choices(shown);
    await act(async()=>fit.props.changeFace({face_follows_hero:true,face_bones:{eye_L:'',eye_R:''}}));await settled();
    expect(choices(shown)).toMatchObject({face_follows_hero:true,mapping:{Tail_2:'head'}});expect(bar()).toHaveTextContent(READY);expect(history.canUndo).toBe(true);
    act(()=>history.undo());await settled();expect(choices(shown)).toBe(before);expect(bar()).toHaveTextContent(IN_USE);
    act(()=>history.redo());await settled();expect(choices(shown).face_follows_hero).toBe(true);expect(bar()).toHaveTextContent(READY);
  });
  it('starts afresh once a model is prepared, and at the first check of a model file',async()=>{
    parts=PARTS.slice(0,3);native.preparationConvert.mockResolvedValue({...output,dmx:'C:\\new.dmx'});accept({...output,dmx:'C:\\new.dmx'});
    const view=render(<App from={from()}/>);await settled();await change();scarf();await settled();await checked(1);expect(history.canUndo).toBe(true);
    fireEvent.click(within(bar() as HTMLElement).getByRole('button',{name:/^Prepare model/}));await vi.waitFor(()=>expect(shown.dmx).toBe('C:\\new.dmx'));await settled();expect(history.canUndo).toBe(false);
    // The first change after the conversion, whose check has a copy of its own again.
    expect(shown.preparation_source).toBe(`${ROOT}again1\\source\\first.blend`);scarf();await settled();await checked(2);expect(history.canUndo).toBe(true);act(()=>history.undo());await settled();expect(excluded(choices(shown))).toBe(true);expect(bar()).toHaveTextContent(IN_USE);view.unmount();
    native.preparationInspect.mockClear();render(<App from={{...start,preparation_source:FILE,dmx:'',preparation_report:'',preparation_blend:'',preparation_options:{}} as unknown as Project}/>);await settled();await load();await checked(1);
    expect(choices(shown).physics_roots).toContain('Tail_0');expect(history.canUndo).toBe(false);
  });
  it('takes back what a check of a project just opened added, and checks again in the orientation it was prepared in',async()=>{
    native.preparationResume.mockImplementation(async()=>({analysis:{...checkOf('made'),rotation:[0,0,90]},result:output,made_with:{options:made,mode:'rigged_humanoid',source:FILE,rotation:[0,0,90]}}));
    render(<App from={from()}/>);await settled();await load();await checked(1);expect(choices(shown).physics_roots).toContain('Hair_0');expect(history.canUndo).toBe(true);
    act(()=>history.undo());await settled();expect(choices(shown).physics_roots).toEqual(['Tail_0']);expect(bar()).toHaveTextContent(IN_USE);
    scarf();await settled();await checked(2);expect(native.preparationInspect.mock.lastCall!.slice(1)).toEqual([FILE,[0,0,90]]);
  });
  it('makes no step of a check that finds nothing new',async()=>{
    parts=PARTS.slice(0,3);render(<App from={from()}/>);await settled();await change();const before=choices(shown);await load();await checked(1);
    expect(choices(shown)).toBe(before);expect(history.canUndo).toBe(false);expect(bar()).toHaveTextContent(IN_USE);
  });
  /** Another model file, chosen on the page and checked. */
  const another=async()=>{
    native.preparationInspect.mockImplementation(async(project:Project,path:string,rotation:number[])=>({...checkedFile(project,path,rotation),source_files:[{relative:'',sha256:(path===SECOND?'c':'b').repeat(64)}]}));
    await pick(SECOND);await load();
  };
  const SECOND='D:\\models\\second.blend',modelFile=()=>{if(!screen.queryByLabelText('Model file'))fireEvent.click(screen.getByRole('button',{name:/^Model file & orientation/}));return screen.getByLabelText<HTMLInputElement>('Model file');};
  const pick=async(path:string)=>{fireEvent.change(modelFile(),{target:{value:path}});fireEvent.blur(screen.getByLabelText('Model file'));await settled();};
  it('keeps the steps before another model file, and Undo goes back to the file before, whose prepared model is in use again',async()=>{
    parts=PARTS.slice(0,3);render(<App from={from()}/>);await settled();await change();const before=shown;scarf();await settled();await checked(1);const changed=shown;
    await another();await checked(2);expect(shown.preparation_source).toBe(SECOND);expect(bar()).toHaveTextContent(READY);expect(history.canUndo).toBe(true);
    act(()=>history.undo());await settled();expect(shown).toBe(changed);expect(document.querySelector('.studio-action-bar')).toBeNull();expect(modelFile().value).toBe(file);expect(native.preparationInspect).toHaveBeenCalledTimes(2);
    act(()=>history.undo());await settled();expect(shown).toBe(before);expect(history.canUndo).toBe(false);await change();expect(bar()).toHaveTextContent(IN_USE);
    // Redo leads to the other file again, which waits for its check with its choices.
    act(()=>history.redo());await settled();act(()=>history.redo());await settled();expect(shown.preparation_source).toBe(SECOND);expect(modelFile().value).toBe(SECOND);const again=choices(shown);
    await load();await checked(3);expect(native.preparationInspect.mock.lastCall![1]).toBe(SECOND);expect(choices(shown)).toEqual(again);expect(bar()).toHaveTextContent(READY);
  });
  it('leaves a file just chosen in its place when Undo leads past the check of another one',async()=>{
    parts=PARTS.slice(0,3);render(<App from={from()}/>);await settled();await change();await another();await checked(1);const third='D:\\models\\third.blend';await pick(third);
    act(()=>history.undo());await settled();expect(shown.preparation_source).toBe(file);expect(modelFile().value).toBe(third);
  });
  it('keeps the scene objects and matches where the user\'s own file is chosen again',async()=>{
    made={...made,scene:{exclude:['Scarf']}};render(<App from={from()}/>);await settled();
    fireEvent.change(screen.getByLabelText('Model file'),{target:{value:FILE}});fireEvent.blur(screen.getByLabelText('Model file'));await load();await checked(1);
    expect(excluded(choices(native.preparationInspect.mock.lastCall![0]))).toBe(true);expect(excluded(choices(shown))).toBe(true);
  });
});
describe('Load and check only on a project just opened, which names the app\'s own copy',()=>{
  /** The user's file with a change made since: its content is not the one that was prepared. */
  const edited=()=>native.preparationInspect.mockImplementation(async(project:Project,path:string,rotation:number[])=>{const value=checkedFile(project,path,rotation);return path===FILE?{...value,source_files:[{relative:'',sha256:'e'.repeat(64)}]}:value;});
  beforeEach(()=>{parts=PARTS.slice(0,3);edited();});
  it('reads the user\'s own file, with a change made to it since',async()=>{
    render(<App from={from()}/>);await settled();expect(screen.getByText('Your model is prepared.')).toBeVisible();await load();await checked(1);
    expect(native.preparationInspect.mock.lastCall![1]).toBe(FILE);expect(shown.preparation_source).toBe(FILE);expect(bar()).toHaveTextContent(READY);
    // Changed content is another model: Undo does not lead back past it.
    expect(history.canUndo).toBe(false);await load();await checked(2);expect(native.preparationInspect.mock.lastCall![1]).toBe(FILE);
  });
  it('reads the copy only where the user\'s file cannot be read',async()=>{
    native.validateAssetPath.mockImplementation(async(path:string)=>{if(path===FILE)throw new Error('missing');return path;});
    render(<App from={from()}/>);await settled();await load();await checked(1);
    expect(native.preparationInspect.mock.lastCall![1]).toBe(COPY);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('reads another chosen file as it is',async()=>{
    render(<App from={from()}/>);await settled();fireEvent.change(screen.getByLabelText('Model file'),{target:{value:'D:\\models\\second.blend'}});fireEvent.blur(screen.getByLabelText('Model file'));await load();await checked(1);
    expect(native.preparationInspect.mock.lastCall![1]).toBe('D:\\models\\second.blend');
  });
});
describe('A model prepared automatically in a project that was prepared from it and names the app\'s own copy',()=>{
  const TURN=[0,0,90],pistol={enabled:true,action:'keep',objects:['Gun']};
  beforeEach(()=>{
    parts=PARTS.slice(0,3);made={...made,scene:{exclude:['Scarf']},weapon:pistol} as unknown as PreparationOptions;
    native.preparationResume.mockImplementation(async()=>({analysis:{...checkOf('made',made),rotation:TURN},result:output,made_with:{options:made,mode:'rigged_humanoid',source:FILE,rotation:TURN}}));
    native.preparationConvert.mockResolvedValue({...output,dmx:'C:\\new.dmx'});accept({...output,dmx:'C:\\new.dmx'});
  });
  const chosen=async(path:string)=>{render(<App from={from()}/>);await settled();act(()=>{window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:{path,auto:true}}));});await checked(1);await vi.waitFor(()=>expect(shown.dmx).toBe('C:\\new.dmx'));const [sent,read,turn]=native.preparationInspect.mock.lastCall!;return {sent:choices(sent),read,turn};};
  it.each([['the user\'s own file is chosen again in step 1',FILE],['it is read again as the project names it',COPY]])('keeps the choices and the orientation where %s',async(_,path)=>{
    const {sent,read,turn}=await chosen(path);expect([read,turn]).toEqual([FILE,TURN]);
    expect(excluded(sent)).toBe(true);expect(sent.weapon).toMatchObject(pistol);expect(excluded(choices(shown))).toBe(true);expect(choices(shown).mapping).toEqual(made.mapping);
  });
  it('starts another model without the choices of one file, and as it stands',async()=>{
    native.preparationHandoffCheck.mockResolvedValue({state:'refused',error:{kind:'validation',message:'The model file or its preparation mode changed since this model was prepared.',details:''}});
    const {sent,read,turn}=await chosen('D:\\models\\second.blend');expect([read,turn]).toEqual(['D:\\models\\second.blend',[0,0,0]]);expect(excluded(sent)).toBe(false);expect(sent.weapon).toBeUndefined();
  });
});
describe('A project prepared from the app\'s copy while the user\'s file was away',()=>{
  /** As the back end does: a check of the app's copy names it, and the user's file behind it (Rust `own_file.rs`). */
  let away:boolean,last:PreparationAnalysis;
  beforeEach(()=>{
    away=false;parts=PARTS.slice(0,3);last=checkOf('made');
    native.validateAssetPath.mockImplementation(async(path:string)=>{if(path===FILE&&away)throw new Error('missing');return path;});
    native.preparationInspect.mockImplementation(async(project:Project,path:string,rotation:number[])=>({...checkedFile(project,path,rotation),...(path.startsWith(ROOT)?{own_model_file:{path:FILE,sha256:'b'.repeat(64)}}:{})}));
    native.preparationConvert.mockImplementation(async(_:Project,value:PreparationAnalysis,options:PreparationOptions)=>{last=value;made=options;const result={...output,dmx:'C:\\again.dmx',report:ROOT+'again1\\prepared-1\\report.json'};accept(result);return result;});
    native.preparationResume.mockImplementation(async()=>({analysis:last,result:last.source_original===FILE?output:{...output,dmx:'C:\\again.dmx',report:ROOT+'again1\\prepared-1\\report.json'},made_with:{options:made,mode:'rigged_humanoid',source:last.source_original,rotation:[0,0,0]}}));
  });
  const read=()=>native.preparationInspect.mock.lastCall![1],line=()=>screen.queryByText('Your model file was not found at '+FILE+'. The copy the app kept of it was checked.');
  const awayAndPrepared=async()=>{
    away=true;const view=render(<App from={from()}/>);await settled();await load();await checked(1);expect(read()).toBe(COPY);expect(line()).toBeVisible();expect(line()!.closest('[role=alert]')).toBeNull();
    fireEvent.click(screen.getByRole('tab',{name:/^Fit & review/}));fireEvent.click(screen.getByRole('button',{name:'Prepare model again'}));await vi.waitFor(()=>expect(shown.dmx).toBe('C:\\again.dmx'));await settled();
    expect(shown.preparation_source).toBe(last.source);expect(last.source_original).toBe(COPY);view.unmount();away=false;
  };
  it('reads the user\'s file again once it is back, on the project saved and opened',async()=>{
    await awayAndPrepared();render(<App from={shown}/>);await settled();const before=choices(shown);await load();await checked(2);
    expect(line()).toBeNull();expect(read()).toBe(FILE);expect(choices(shown)).toBe(before);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('previews the user\'s file on the project saved and opened, and the copy with a line where it is away',async()=>{
    const button=/^Preview the model and animation/,lines=()=>screen.queryByText('Your model file was not found at '+FILE+'. The copy the app kept of it is shown.');
    const preview=async(times:number)=>{fireEvent.click(screen.getByRole('button',{name:button}));await vi.waitFor(()=>expect(native.previewSource).toHaveBeenCalledTimes(times));await settled();return native.previewSource.mock.lastCall![0];};
    await awayAndPrepared();const view=render(<App from={shown}/>);await settled();const before=shown;if(!screen.queryByRole('button',{name:button}))fireEvent.click(screen.getByRole('button',{name:/^Model file & orientation/}));
    expect(await preview(1)).toBe(FILE);expect(lines()).toBeNull();
    away=true;expect(await preview(2)).toBe(last.source);expect(lines()).toBeVisible();expect(line()).toBeNull();
    away=false;expect(await preview(3)).toBe(FILE);expect(lines()).toBeNull();expect(shown).toBe(before);
    // Another file chosen by the user is shown as it is.
    const field=screen.getByLabelText('Model file');fireEvent.change(field,{target:{value:'D:\\models\\second.blend'}});fireEvent.blur(field);expect(await preview(4)).toBe('D:\\models\\second.blend');view.unmount();
  });
  it('reads a change made to it meanwhile',async()=>{
    await awayAndPrepared();const inspect=native.preparationInspect.getMockImplementation()!;native.preparationInspect.mockImplementation(async(...asked:unknown[])=>{const value=await inspect(...asked);return asked[1]===FILE?{...value,source_files:[{relative:'',sha256:'e'.repeat(64)}]}:value;});
    render(<App from={shown}/>);await settled();const {mapping}=choices(shown);await load();await checked(2);expect(read()).toBe(FILE);expect(shown.preparation_source).toBe(FILE);expect(choices(shown).mapping).toEqual(mapping);expect(bar()).toHaveTextContent(READY);
  });
  it('says it as long as the check on the page is one of the copy, also after a check the page makes by itself',async()=>{
    away=true;render(<App from={from()}/>);await settled();expect(line()).toBeNull();await load();await checked(1);expect(line()).toBeVisible();
    act(()=>fit.props.changeFace({}));await load();await checked(2);expect(line()).toBeVisible();away=false;await load();await checked(3);expect(read()).toBe(FILE);expect(line()).toBeNull();
  });
  it('names no file where the user\'s is not known',async()=>{
    const first=ROOT+'first\\source\\first.blend';last={...last,source_original:first};native.validateAssetPath.mockImplementation(async(path:string)=>{if(path===first)throw new Error('missing');return path;});native.preparationInspect.mockImplementation(async(project:Project,path:string,rotation:number[])=>checkedFile(project,path,rotation));
    render(<App from={from()}/>);await settled();await load();await checked(1);expect(read()).toBe(COPY);expect(document.querySelector('.prep-file-note')).toBeNull();
  });
  it('reads it too after Change the preparation, and reads the copy as long as the file is away',async()=>{
    await awayAndPrepared();away=true;const from=shown;const view=render(<App from={from}/>);await settled();await change();await load();await checked(2);expect(read()).toBe(last.source);expect(line()).toBeVisible();view.unmount();
    away=false;render(<App from={from}/>);await settled();await change();await load();await checked(3);expect(read()).toBe(FILE);expect(line()).toBeNull();
  });
});
describe('A new model file without a gun, in a project whose gun was part of the file before',()=>{
  const SECOND='D:\\models\\second.blend',NONE=/No gun was found in this model file; your gun was part of the file before\./,pistol={enabled:true,action:'replace',objects:['Gun']};
  const notice=()=>document.getElementById('prep-no-gun'),result={...output,dmx:'C:\\new.dmx'};
  const automatic=async()=>{render(<App from={from()}/>);await settled();act(()=>{window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:{path:SECOND,auto:true}}));});await vi.waitFor(()=>expect(shown.dmx).toBe(result.dmx));await settled();};
  beforeEach(()=>{
    parts=PARTS.slice(0,3);made={...made,weapon:pistol} as unknown as PreparationOptions;native.preparationConvert.mockResolvedValue(result);accept(result);
    native.preparationHandoffCheck.mockImplementation(async(project:Project)=>project.dmx===result.dmx?{state:'passes'}:{state:'refused',error:{kind:'validation',message:'The model file or its preparation mode changed since this model was prepared.',details:''}});
  });
  it('is said on the page, which stays there after preparing it by itself and leads to the Gun tab',async()=>{
    await automatic();expect(notice()).toHaveTextContent(NONE);expect(choices(shown).weapon).toBeUndefined();expect(next).not.toHaveBeenCalled();expect(tell).toHaveBeenCalledExactlyOnceWith(result.warnings);expect(bar()).toHaveTextContent(IN_USE);
    fireEvent.click(within(notice()!).getByRole('button',{name:'Open the Gun tab'}));expect(screen.getByRole('tab',{name:/^Gun/})).toHaveAttribute('aria-selected','true');expect(screen.getByRole('tab',{name:/^Gun/})).toHaveTextContent('None found');
    expect(screen.getByLabelText('Gun from another file (optional)')).toBeVisible();
  });
  it('is said after Load and check only, and Prepare model then goes on',async()=>{
    render(<App from={from()}/>);await settled();const field=screen.getByLabelText('Model file');fireEvent.change(field,{target:{value:SECOND}});fireEvent.blur(field);await load();expect(notice()).toHaveTextContent(NONE);
    fireEvent.click(within(bar() as HTMLElement).getByRole('button',{name:/^Prepare model/}));await vi.waitFor(()=>expect(next).toHaveBeenCalledOnce());
  });
  it.each([['the new file has a gun',{},true],['the gun is in a file of its own',{weapon_source:'D:\\models\\gun.fbx'},false],['the gun was left out',{weapon:{...pistol,action:'remove'}},false],['there was none',{weapon:undefined},false]])('is not said where %s',async(_,values,holds)=>{
    made={...made,...values} as PreparationOptions;if(holds)native.preparationInspect.mockImplementation(async(project:Project,path:string,rotation:number[])=>{const value=checkedFile(project,path,rotation);return {...value,weapon_suggestion:pistol,analysis:{...value.analysis,weapons:[{id:'Gun',objects:['Gun'],vertices:24,bounds:[[0,0,0],[1,1,1]],sample:[[0,0,0]],attach_bone:'hand_R',attach_kind:'bone_parent',keywords:['pistol'],elongation:3}]}} as unknown as PreparationAnalysis;});
    await automatic();expect(notice()).toBeNull();expect(next).toHaveBeenCalledOnce();expect(tell).not.toHaveBeenCalled();
  });
});
it('knows what the back end leaves the project naming after a conversion',()=>{
  const handoff=/pub fn handoff\(([\s\S]*?)\n\}/.exec(readFileSync('src-tauri/crates/deadlock-preparation/src/service.rs','utf8'))![1];
  expect(handoff.replace(/\s+/g,'')).toContain('p.preparation_source=path_text(&analysis_path.parent().unwrap().join("source")');
});
describe('The user\'s own model file, edited since the model in use was prepared from it',()=>{
  const LINE='Your model file first.blend has changed since this model was prepared.',NEXT='Continue with materials and weapons, or preview the result above.',FROM_COPY=ROOT+'first\\source\\first.blend';
  const card=()=>document.querySelector<HTMLElement>('.prep-done')!,focus=()=>act(async()=>{window.dispatchEvent(new Event('focus'));}),pause=()=>act(async()=>{await new Promise(resolve=>setTimeout(resolve,400));});
  const told=(where:()=>Element)=>vi.waitFor(()=>{const line=within(where() as HTMLElement).getByText(LINE);expect(line).toBeVisible();return line;});
  /** The back end's answer: the model in use passes, and the file prepared for it is another one now, until it is prepared again. */
  let edited:boolean;
  beforeEach(()=>{
    parts=PARTS.slice(0,3);edited=true;
    native.preparationInspect.mockImplementation(async(project:Project,path:string,rotation:number[])=>{const value=checkedFile(project,path,rotation);return path===FILE&&edited?{...value,source_files:[{relative:'',sha256:'e'.repeat(64)}]}:value;});
    native.preparationHandoffCheck.mockImplementation(async(project:Project)=>edited&&project.preparation_report===output.report?{state:'passes',own_model_file_changed:FILE}:{state:'passes'});
  });
  it('is told on the card of the model in use, whose button checks that file; after Prepare model nothing is told',async()=>{
    const view=render(<App from={from()}/>);await settled();expect(card()).toHaveTextContent('Your model is prepared.');expect(await told(card)).toHaveAttribute('title',FILE);
    fireEvent.click(within(card()).getByRole('button',{name:'Load and check only'}));await checked(1);
    expect(native.preparationInspect.mock.lastCall![1]).toBe(FILE);expect(bar()).toHaveTextContent(READY);expect(screen.queryByText(LINE)).toBeNull();
    const result={...output,dmx:'C:\\new.dmx',report:ROOT+'again1\\prepared-1\\report.json'};native.preparationConvert.mockResolvedValue(result);accept(result);
    fireEvent.click(within(bar() as HTMLElement).getByRole('button',{name:/^Prepare model/}));await vi.waitFor(()=>expect(shown.dmx).toBe(result.dmx));await pause();
    expect(bar()).toHaveTextContent(IN_USE);expect(bar()).toHaveTextContent(NEXT);expect(screen.queryByText(LINE)).toBeNull();view.unmount();
    render(<App from={shown}/>);await settled();expect(card()).toHaveTextContent('Your model is prepared.');expect(screen.queryByText(LINE)).toBeNull();
  });
  describe('and images beside it, which a build has as they were at the check',()=>{
    const DIR='D:\\models\\tex\\',images=(...names:string[])=>({files:names.map(name=>DIR+name),count:names.length}),HOOD=images('hood.png');
    const noticed=()=>[...document.querySelectorAll<HTMLElement>('.prep-file-changed-line')],sums=(edited:boolean)=>[{relative:'',sha256:'b'.repeat(64)},{relative:'tex/hood.png',sha256:(edited?'f':'d').repeat(64)}];
    /** The back end's answer until the images are prepared: `own_images_changed`, with the model file's own change where it has one. */
    let answer:object,taken:boolean;
    beforeEach(()=>{
      answer={own_images_changed:HOOD};taken=false;
      native.preparationResume.mockImplementation(async()=>({analysis:{...checkOf('made'),source_files:sums(taken)},result:taken?{...output,dmx:shown.dmx,report:shown.preparation_report}:output,made_with:{options:made,mode:'rigged_humanoid',source:FILE,rotation:[0,0,0]}}));
      // Only a check of the user's own file reads the images as they are now.
      native.preparationInspect.mockImplementation(async(project:Project,path:string,rotation:number[])=>({...checkedFile(project,path,rotation),source_files:sums(path===FILE)}));
      native.preparationHandoffCheck.mockImplementation(async(project:Project)=>({state:'passes',...project.preparation_report===output.report&&answer}));
    });
    it.each([['on the card of a project just opened',false],['in the bar after Change the preparation',true]])('is told %s; its button checks the user\'s own file, which is then ready to prepare, and after Prepare model nothing is told',async(_,open)=>{
      const view=render(<App from={from()}/>);await settled();if(open)await change();const where=()=>(open?bar():card()) as HTMLElement;await vi.waitFor(()=>expect(noticed()).toHaveLength(1));
      expect(where()).toContainElement(noticed()[0]);expect(noticed()[0]).toHaveTextContent('1 image file of your model has changed since this model was prepared: hood.png.');expect(noticed()[0]).toHaveAttribute('title',DIR+'hood.png');
      const buttons=within(where()).getAllByRole('button',{name:'Load and check only'});expect(buttons).toHaveLength(1);fireEvent.click(buttons[0]);await checked(1);await pause();
      expect(native.preparationInspect.mock.lastCall![1]).toBe(FILE);expect(bar()).toHaveTextContent(READY);expect(bar()).not.toHaveTextContent(IN_USE);expect(noticed()).toHaveLength(0);
      const result={...output,dmx:'C:\\new.dmx',report:ROOT+'again1\\prepared-1\\report.json'};native.preparationConvert.mockResolvedValue(result);accept(result);taken=true;
      fireEvent.click(within(bar() as HTMLElement).getByRole('button',{name:/^Prepare model/}));await vi.waitFor(()=>expect(shown.dmx).toBe(result.dmx));await pause();expect(bar()).toHaveTextContent(IN_USE);expect(noticed()).toHaveLength(0);
      const saved=shown;view.unmount();render(<App from={saved}/>);await settled();await pause();expect(card()).toHaveTextContent('Your model is prepared.');expect(noticed()).toHaveLength(0);
    });
    it('is one line that names at most two images, or the model file, with every path on hover',async()=>{
      const twenty=Array.from({length:20},(_,i)=>`t${10+i}.png`);
      for(const [told,text,title] of [
        [{own_images_changed:images('a.png','b.png')},'2 image files of your model have changed since this model was prepared: a.png, b.png.',[DIR+'a.png',DIR+'b.png']],
        [{own_images_changed:{...images(...twenty),count:23}},'23 image files of your model have changed since this model was prepared: t10.png, t11.png and 21 more.',[...twenty.map(name=>DIR+name),'and 3 more']],
        [{own_model_file_changed:FILE,own_images_changed:HOOD},'Your model file first.blend and 1 image file of it have changed since this model was prepared.',[FILE,DIR+'hood.png']],
        [{own_model_file_changed:FILE,own_images_changed:images('a.png','b.png')},'Your model file first.blend and 2 image files of it have changed since this model was prepared.',[FILE,DIR+'a.png',DIR+'b.png']],
      ] as const){answer=told;const view=render(<App from={from()}/>);await vi.waitFor(()=>expect(noticed()).toHaveLength(1));expect(noticed()[0].textContent).toBe(text);expect(noticed()[0].title.split('\n')).toEqual(title);expect(within(card()).getAllByRole('button',{name:'Load and check only'})).toHaveLength(1);view.unmount();}
    });
    it('is not told where the answer does not: also with an image picked by hand on Materials; nor with a refusal or another model file chosen',async()=>{
      answer={};const picked={...from(),materials:{Hood:{target:'hood',textures:{color:DIR+'mine.png'}}}} as unknown as Project;
      let view=render(<App from={picked}/>);await settled();await pause();expect(card()).toHaveTextContent('Your model is prepared.');expect(noticed()).toHaveLength(0);await change();await pause();expect(noticed()).toHaveLength(0);view.unmount();
      native.preparationHandoffCheck.mockResolvedValue({state:'refused',error:{kind:'validation',message:'The scene objects changed since this model was prepared.',details:''},own_images_changed:HOOD});
      view=render(<App from={from()}/>);await vi.waitFor(()=>expect(card()).toHaveTextContent('The scene objects changed.'));expect(noticed()).toHaveLength(0);view.unmount();
      native.preparationHandoffCheck.mockResolvedValue({state:'passes',own_images_changed:HOOD});render(<App from={from()}/>);await vi.waitFor(()=>expect(noticed()).toHaveLength(1));
      if(!screen.queryByLabelText('Model file'))fireEvent.click(screen.getByRole('button',{name:/^Model file & orientation/}));const field=screen.getByLabelText('Model file');fireEvent.change(field,{target:{value:'D:\\models\\second.blend'}});fireEvent.blur(field);await settled();expect(noticed()).toHaveLength(0);
    });
  });
  it('is told in the bar after Change the preparation, with the same button',async()=>{
    render(<App from={from()}/>);await settled();await change();expect(bar()).toHaveTextContent(IN_USE);expect(await told(bar)).toHaveAttribute('title',FILE);expect(bar()).not.toHaveTextContent(NEXT);
    fireEvent.click(within(bar() as HTMLElement).getByRole('button',{name:'Load and check only'}));await checked(1);expect(native.preparationInspect.mock.lastCall![1]).toBe(FILE);expect(bar()).toHaveTextContent(READY);expect(screen.queryByText(LINE)).toBeNull();
  });
  it.each([['on a project just opened',false],['after Change the preparation',true]])('is checked with the choices kept where the saved check had read an app\'s copy, %s',async(_,open)=>{
    made={...made,scene:{exclude:['Scarf']}};native.preparationResume.mockImplementation(async()=>({analysis:{...checkOf('made',made),source_original:FROM_COPY},result:output,made_with:{options:made,mode:'rigged_humanoid',source:FROM_COPY,rotation:[0,0,0]}}));
    render(<App from={from()}/>);await settled();if(open)await change();await told(open?bar:card);fireEvent.click(within((open?bar():card()) as HTMLElement).getByRole('button',{name:'Load and check only'}));await checked(1);
    expect(native.preparationInspect.mock.lastCall![1]).toBe(FILE);expect(excluded(choices(native.preparationInspect.mock.lastCall![0]))).toBe(true);expect(excluded(choices(shown))).toBe(true);expect(shown.preparation_source).toBe(FILE);expect(bar()).toHaveTextContent(READY);
  });
  it('is asked for again when the user comes back to the app, once each time, and nothing is told without it',async()=>{
    edited=false;render(<App from={from()}/>);await settled();expect(card()).toHaveTextContent('Your model is prepared.');expect(document.querySelector('.prep-file-changed-line')).toBeNull();expect(within(card()).queryByRole('button',{name:'Load and check only'})).toBeNull();
    await pause();expect(native.preparationHandoffCheck).toHaveBeenCalledOnce();
    edited=true;await focus();await focus();await told(card);expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(2);
    edited=false;await focus();await pause();expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(3);expect(screen.queryByText(LINE)).toBeNull();
    await change();expect(bar()).toHaveTextContent(NEXT);expect(within(bar() as HTMLElement).queryByRole('button',{name:'Load and check only'})).toBeNull();
  });
  it.each([['from the card of a project just opened',false],['with the preparation open',true]])('leaves a running conversion alone when the user leaves the window and comes back, %s',async(_,open)=>{
    render(<App from={from()}/>);await settled();await told(card);if(open){await change();await told(bar);}
    fireEvent.click(within((open?bar():card()) as HTMLElement).getByRole('button',{name:'Load and check only'}));await checked(1);
    let finish=(_:typeof output)=>{};native.preparationConvert.mockImplementation(()=>new Promise(resolve=>{finish=resolve;}));const result={...output,dmx:'C:\\new.dmx',report:ROOT+'again1\\prepared-1\\report.json'};accept(result);
    fireEvent.click(within(bar() as HTMLElement).getByRole('button',{name:/^Prepare model/}));await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledOnce());await settled();
    const answer=native.preparationHandoffCheck.getMockImplementation()!,asks=native.preparationHandoffCheck.mock.calls.length,page=document.body.innerHTML,message='The scene objects changed since this model was prepared.';
    native.preparationHandoffCheck.mockResolvedValue({state:'refused',error:{kind:'validation',message,details:message}});await focus();await pause();await focus();await pause();
    expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(asks);expect(document.body.innerHTML).toBe(page);
    native.preparationHandoffCheck.mockImplementation(answer);await act(async()=>finish(result));await vi.waitFor(()=>expect(shown.dmx).toBe(result.dmx));await pause();
    expect(native.preparationConvert).toHaveBeenCalledOnce();expect(native.preparationInspect).toHaveBeenCalledOnce();expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is asked for again only after an operation that leaves the card on the page',async()=>{
    let finish=()=>{};render(<App from={from()}/>);await settled();await told(card);const before=card().textContent,asks=native.preparationHandoffCheck.mock.calls.length;
    native.preparationInspect.mockImplementation(()=>new Promise((_,reject)=>{finish=()=>reject(new Error('stopped'));}));native.preparationHandoffCheck.mockResolvedValue({state:'refused',error:{kind:'validation',message:'The scene objects changed since this model was prepared.',details:''}});
    fireEvent.click(within(card()).getByRole('button',{name:'Load and check only'}));await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledOnce());
    await focus();await pause();expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(asks);expect(card().textContent).toBe(before);
    await act(async()=>finish());await vi.waitFor(()=>expect(card()).toHaveTextContent('The scene objects changed.'));expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(asks+1);
  });
  it('is not told beside a refusal, nor while another model file is chosen',async()=>{
    render(<App from={from()}/>);await settled();await told(card);const passes=native.preparationHandoffCheck.getMockImplementation()!;
    const message='The scene objects changed since this model was prepared.';native.preparationHandoffCheck.mockResolvedValue({state:'refused',error:{kind:'validation',message,details:message}});
    await focus();await pause();expect(card()).toHaveTextContent('The scene objects changed.');expect(screen.queryByText(LINE)).toBeNull();
    native.preparationHandoffCheck.mockImplementation(passes);await focus();await pause();await told(card);
    const field=screen.getByLabelText('Model file');fireEvent.change(field,{target:{value:'D:\\models\\second.blend'}});fireEvent.blur(field);await settled();expect(screen.queryByText(LINE)).toBeNull();
  });
});
