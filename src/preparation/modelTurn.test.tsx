import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { useRef, useState } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { WeaponsSection } from './WeaponsSection';
import { keepStep, type ProjectStep } from './projectStep';
import { conversionChoices } from './conversionChoices';
import { askedTurnOf, turnChanged, turnOf, turnsOf } from './modelTurn';
import { checkMissing } from './checkMissing';
import { projectAsMade } from './madeWith';
import type { HeldChoices } from './heldChoices';
import type { MadeWith, PreparationAnalysis, PreparationOptions, ResumedPreparation, Vec3 } from './models';
import type { Project } from '../models';
import { useProjectHistory, type HistoryControls } from '../history/useProjectHistory';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationWeaponPreview:vi.fn(),preparationHandoffCheck:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('./WeaponViewport',()=>({default:()=><div>gun viewport</div>}));
const FILE='D:\\models\\first.blend',OTHER='D:\\models\\second.blend',ROOT='C:\\work\\humanoid_preparation\\',COPY=ROOT+'made\\source\\first.blend';
const READY='Ready to prepare',IN_USE='Your prepared model is in use',CHANGED="The model's orientation changed.",SAYS="The model's orientation changed since this model was prepared.";
const ZERO:Vec3=[0,0,0],SIDE:Vec3=[0,0,90],UPRIGHT:Vec3=[90,0,0];
const suggested=sourceFixture.cases[1].expected as unknown as PreparationAnalysis['suggestions'],gun={enabled:true,action:'replace',objects:['Pistol'],scale:1};
/** A check of `file`: its own copy each time. A model lying down (`lying`) is turned upright by itself where no turn is asked for. */
let checks:number,lying:boolean;
const checkOf=(folder:string,file:string,asked:Vec3)=>({source:`${ROOT}${folder}\\source\\${file.split('\\').pop()}`,source_original:file,source_sha256:'a'.repeat(64),source_files:[{relative:'',sha256:(file===OTHER?'c':'b').repeat(64)}],rotation:lying&&!asked.some(Boolean)?UPRIGHT:asked,target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),
  analysis:{...sourceFixture.inspection,weapons:[{id:'Pistol',objects:['Pistol'],vertices:24,bounds:[[0,0,0],[1,1,1]],sample:[[0,0,0]],attach_bone:'hand_R',attach_kind:'bone_parent',keywords:['pistol'],elongation:3}]},target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:suggested,clothing:null,root:ROOT+folder,weapon_suggestion:gun,
  weapon_reference:{policy:'weapon-fit-v1',source:'meshes',separate_model:false,meshes:['test_gun'],primary:['test_gun'],model_meshes:['test_body','test_gun'],bones:['weapon'],notes:[]}}) as unknown as PreparationAnalysis;
const output=(name:string)=>({dmx:`C:\\${name}.dmx`,blend:`C:\\${name}.blend`,report:`${ROOT}${name}\\report.json`,textures:'',target_model:'models/heroes/test.vmdl',warnings:[]});
/** The preparation in use: its check, what that was asked for, and its choices. `earlier`: made before a check kept what it was asked for. */
let made:{analysis:PreparationAnalysis;asked:Vec3;options:PreparationOptions;result:ReturnType<typeof output>;earlier?:boolean};
const base={fit_mode:'preserve_proportions',arm_skinning:'smooth_twist',complete_mapping:true,mapping:suggested.mapping,mapping_anchors:suggested.assistance?.anchors??{},source_roles:suggested.source!.roles,target_roles:suggested.target.roles,preserve_physics_bones:false,breast_motion:false,butt_motion:false,weapon:gun,reviewed:true,follow_motion_reviewed:true} as unknown as PreparationOptions;
const resumed=():ResumedPreparation=>({analysis:made.analysis,result:made.result,made_with:{options:made.options,mode:'rigged_humanoid',source:made.analysis.source_original,rotation:made.analysis.rotation,asked_turn:made.asked,...(made.earlier?{}:{checked_with:{scene:null,breast_motion:false,mode:'rigged_humanoid',rotation:made.asked}})}}) as unknown as ResumedPreparation;
const project=(options:Partial<PreparationOptions>={},more:Partial<Project>={})=>({...projectFixture.cases[0].expected,original_model:'models/heroes/test.vmdl',preparation_source:COPY,dmx:made.result.dmx,preparation_blend:made.result.blend,preparation_report:made.result.report,model_input_mode:'rigged_humanoid',preparation_options:{...made.options,...options},...more}) as unknown as Project;
let held:HeldChoices|null,shown:Project,history:HistoryControls,put:(next:Project)=>void;
function App({from}:{from:Project}){
  const [value,setValue]=useState(from),[busy,setBusy]=useState(false),current=useRef(from),active=useRef(false);shown=value;
  const write=(next:Project)=>{current.current=next;setValue(next);return true;};
  const kept=useProjectHistory({read:()=>current.current,write,blocked:busy});history=kept.controls;
  const update=(next:Project,step?:ProjectStep)=>{const before=current.current;write(next);keepStep(kept,before,next,active.current,step);};put=update;
  return <PreparationPage expert project={value} update={update} busy={busy} operate={async(_,task)=>{active.current=true;setBusy(true);try{await task();}catch(error){if(!checkMissing(error))throw error;}finally{active.current=false;setBusy(false);}}} next={()=>undefined} hold={next=>{held=next;}}/>;
}
const settled=async()=>{for(let i=0;i<4;i++)await act(async()=>{});},bar=()=>document.querySelector('.studio-action-bar')!,card=()=>document.querySelector<HTMLElement>('.prep-done')!;
const field=(axis:string)=>{if(!screen.queryByLabelText(`Source rotation ${axis} (degrees)`)){if(!screen.queryAllByRole('button',{name:'Load and check only'}).length)fireEvent.click(screen.getByRole('button',{name:/^Model file & orientation/}));if(!screen.queryByLabelText(`Source rotation ${axis} (degrees)`))fireEvent.click(screen.getByText('Model orientation'));}return screen.getByLabelText<HTMLInputElement>(`Source rotation ${axis} (degrees)`);};
const type=async(axis:string,value:number)=>{const input=field(axis);fireEvent.change(input,{target:{value:String(value)}});fireEvent.blur(input);await settled();};
/** The last of these buttons is the file card's: the notice of a missing check has one too. */
const load=async()=>{const button=()=>screen.queryAllByRole('button',{name:'Load and check only'}).at(-1);if(!button())fireEvent.click(screen.getByRole('button',{name:/^Model file & orientation/}));fireEvent.click(button()!);await settled();await settled();};
const choose=async(path:string)=>{const input=screen.getByLabelText('Model file');fireEvent.change(input,{target:{value:path}});fireEvent.blur(input);await settled();};
const turn=()=>turnOf(shown.preparation_options as PreparationOptions),asked=()=>native.preparationInspect.mock.lastCall!.slice(1);
const open=async(from:Project)=>{const view=render(<App from={JSON.parse(JSON.stringify(from)) as Project}/>);await settled();return view;};
beforeEach(()=>{
  vi.clearAllMocks();checks=0;lying=false;made={analysis:checkOf('made',FILE,ZERO),asked:ZERO,options:base,result:output('old')};
  native.preparationResume.mockImplementation(async()=>resumed());
  native.preparationInspect.mockImplementation(async(_:Project,file:string,rotation:Vec3)=>checkOf(`again${++checks}`,file,rotation));
  native.preparationSuggest.mockResolvedValue(suggested);native.preparationReview.mockResolvedValue([]);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.validateAssetPath.mockImplementation(async(path:string)=>path);
  native.preparationConvert.mockImplementation(async(_:Project,analysis:PreparationAnalysis,options:PreparationOptions)=>{const from=native.preparationInspect.mock.lastCall;made={analysis,asked:(from?.[2]??made.asked) as Vec3,options,result:output(`new${checks}`)};return made.result;});
  native.preparationAccept.mockImplementation(async(value:Project,result:ReturnType<typeof output>)=>({...value,dmx:result.dmx,preparation_blend:result.blend,preparation_report:result.report,preparation_source:made.analysis.source}));
  // The model file, then the turn, as Rust `choices.rs` compares them.
  native.preparationHandoffCheck.mockImplementation(async(value:Project)=>{const message=value.preparation_source===OTHER?'The model file or its preparation mode changed since this model was prepared.':turnChanged(value.preparation_options as PreparationOptions,turnsOf(resumed()))?SAYS:'';return message?{state:'refused',error:{kind:'validation',message,details:message}}:{state:'passes'};});
});

describe('A turn typed for the model file of a prepared project',()=>{
  it('is kept by save and open although it was not prepared, and Prepare model prepares with it',async()=>{
    const view=await open(project());await type('Z',90);expect(turn()).toEqual(SIDE);await vi.waitFor(()=>expect(card()).toHaveTextContent(CHANGED));view.unmount();
    await open(shown);await vi.waitFor(()=>expect(card()).toHaveTextContent(CHANGED));expect(field('Z')).toHaveValue(90);
    fireEvent.click(within(card()).getByRole('button',{name:'Change the preparation'}));await settled();await vi.waitFor(()=>expect(bar()).toHaveTextContent('Your choices changed since this model was prepared'));expect(bar()).toHaveTextContent(CHANGED);expect(field('Z')).toHaveValue(90);
    fireEvent.click(within(bar() as HTMLElement).getByRole('button',{name:/^Prepare model/}));await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledOnce());await settled();
    expect(asked()).toEqual([FILE,SIDE]);expect(turn()).toEqual(SIDE);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is the one that Load and check only on a project just opened asks for, also none at all',async()=>{
    let view=await open(project({source_rotation:SIDE}));await load();expect(asked()).toEqual([FILE,SIDE]);expect(bar()).toHaveTextContent(READY);expect(turn()).toEqual(SIDE);view.unmount();
    // Taken back: none is asked for, not the turn of the saved preparation.
    made={...made,analysis:checkOf('made',FILE,SIDE),asked:SIDE};
    view=await open(project());expect(field('Z')).toHaveValue(0);await load();expect(asked()).toEqual([FILE,SIDE]);view.unmount();
    view=await open(project({source_rotation:ZERO}));await load();expect(asked()).toEqual([FILE,ZERO]);expect(bar()).toHaveTextContent(READY);
  });
  it('is no change once it is the prepared one again, before and after a check',async()=>{
    made={...made,analysis:checkOf('made',FILE,SIDE),asked:SIDE};
    await open(project());await load();expect(bar()).toHaveTextContent(IN_USE);expect(turn()).toBeUndefined();
    await type('Z',0);expect(turn()).toEqual(ZERO);await vi.waitFor(()=>expect(card()).toHaveTextContent(CHANGED));await load();expect(asked()).toEqual([FILE,ZERO]);expect(bar()).toHaveTextContent(READY);
    await type('Z',90);await vi.waitFor(()=>expect(card()).toHaveTextContent('Your model is prepared.'));await load();expect(asked()).toEqual([FILE,SIDE]);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is taken back by Undo, with the check made for it, and brought again by Redo',async()=>{
    await open(project());await load();await type('Z',90);await load();expect(bar()).toHaveTextContent(READY);
    act(()=>history.undo());await settled();expect(turn()).toBeUndefined();expect(field('Z')).toHaveValue(0);await vi.waitFor(()=>expect(card()).toHaveTextContent('Your model is prepared.'));
    act(()=>history.redo());await settled();expect(turn()).toEqual(SIDE);expect(field('Z')).toHaveValue(90);await load();expect(asked()).toEqual([FILE,SIDE]);
  });
  it('leads from Apply gun changes to Prepare model, which checks the file with it',async()=>{
    const openPreparation=vi.fn(),turned=project({source_rotation:SIDE});
    function Step(){const [value,update]=useState(turned);put=update;return <WeaponsSection project={value} update={update} busy={false} operate={async(_,run)=>{await run();}} openPreparation={openPreparation}/>;}
    // On opening, before the gun is touched.
    render(<Step/>);await settled();expect(screen.getByText(CHANGED)).toBeVisible();expect(screen.getByText('Prepare model checks your model file in the new orientation and prepares it with your gun.')).toBeVisible();expect(screen.getByRole('button',{name:'Prepare again with this model file'})).toBeVisible();const move=(scale:number,more:Partial<PreparationOptions>={})=>act(()=>put({...turned,preparation_options:{...turned.preparation_options,...more,weapon:{...gun,scale}}} as unknown as Project));
    move(1.5);await settled();expect(screen.getByText(CHANGED)).toBeVisible();fireEvent.click(screen.getByRole('button',{name:'Prepare again with this model file'}));expect(openPreparation).toHaveBeenCalledOnce();
    move(1.5,{source_rotation:ZERO});await settled();expect(screen.getByRole('button',{name:'Apply gun changes'})).toBeVisible();
    move(1,{source_rotation:ZERO});await settled();expect(screen.queryByText(CHANGED)).toBeNull();expect(screen.queryByRole('button',{name:'Apply gun changes'})).toBeNull();
  });
});
describe('A project saved without a turn',()=>{
  it.each([['as it stands',ZERO,ZERO,false],['in a turn typed then',SIDE,SIDE,true],['lying down and turned upright by itself',UPRIGHT,ZERO,true],['lying down and turned upright by itself, by a check that says so',UPRIGHT,ZERO,false]] as [string,Vec3,Vec3,boolean][])('is in use where its model was prepared %s, and opening or checking writes none',async(_,used,wanted,earlier)=>{
    made={...made,analysis:{...checkOf('made',FILE,ZERO),rotation:used},asked:wanted,earlier};lying=used===UPRIGHT;
    const view=await open(project()),before=shown;expect(card()).toHaveTextContent('Your model is prepared.');
    fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));await settled();expect(bar()).toHaveTextContent(IN_USE);
    await act(async()=>{await new Promise(resolve=>setTimeout(resolve,1400));});expect(native.preparationInspect).not.toHaveBeenCalled();expect(shown).toBe(before);view.unmount();
    await open(project());await load();expect(asked()).toEqual([FILE,wanted]);expect(bar()).toHaveTextContent(IN_USE);expect(turn()).toBeUndefined();expect('source_rotation' in (shown.preparation_options as object)).toBe(false);
  });
});
describe('A project saved without a turn, whose saved-model check tells the prepared one',()=>{
  const told=(earlier=false)=>{
    made={...made,analysis:checkOf('made',FILE,SIDE),asked:SIDE,earlier};const answer=native.preparationHandoffCheck.getMockImplementation()!;
    native.preparationHandoffCheck.mockImplementation(async(value:Project)=>{const check=await answer(value) as {state:string;error?:{message:string}};
      return turnOf(value.preparation_options as PreparationOptions)||check.error?.message.startsWith('The model file')?check:{...check,asked_turn:made.asked};});
  };
  const shows=(...turn:Vec3)=>{expect(['X','Y','Z'].map(axis=>field(axis).valueAsNumber)).toEqual(turn);};
  it.each([['passes'],['unread'],['refused']])('shows it in the fields without a change of the project (%s)',async state=>{
    told();const gun='The gun choices changed since this model was prepared.';
    native.preparationHandoffCheck.mockResolvedValue({state,asked_turn:SIDE,...(state==='unread'?{files:['D:\\models\\gun.fbx'],count:1}:{}),...(state==='refused'?{error:{kind:'validation',message:gun,details:gun}}:{})});
    await open(project());const before=shown;await vi.waitFor(()=>shows(...SIDE));
    expect(shown).toBe(before);expect(held).toBeNull();expect(screen.queryByText(CHANGED)).toBeNull();expect(native.preparationInspect).not.toHaveBeenCalled();
    if(state!=='refused')expect(card()).toHaveTextContent('Your model is prepared.');
    fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));await settled();shows(...SIDE);expect(shown).toBe(before);if(state!=='refused')expect(bar()).toHaveTextContent(IN_USE);
  });
  it.each([[false],[true]])('takes another one typed over it, and none once it is typed back (made by an earlier version: %s)',async earlier=>{
    told(earlier);await open(project());const before=JSON.stringify(shown);await vi.waitFor(()=>shows(...SIDE));
    await type('X',15);expect(turn()).toEqual([15,0,90]);shows(15,0,90);expect(held).toBeNull();await vi.waitFor(()=>expect(card()).toHaveTextContent(CHANGED));
    await type('X',0);expect(JSON.stringify(shown)).toBe(before);shows(...SIDE);await vi.waitFor(()=>expect(card()).toHaveTextContent('Your model is prepared.'));
    await type('X',15);await load();expect(asked()).toEqual([FILE,[15,0,90]]);expect(turn()).toEqual([15,0,90]);expect(bar()).toHaveTextContent(READY);
    // Typed back after that check the project keeps the turn it now holds.
    await type('X',0);expect(turn()).toEqual(SIDE);
  });
  it('is checked with it, and holds it from then on; Undo takes it out again and shows it still',async()=>{
    told();await open(project());await vi.waitFor(()=>shows(...SIDE));await load();
    expect(asked()).toEqual([FILE,SIDE]);expect(turn()).toEqual(SIDE);expect(bar()).toHaveTextContent(IN_USE);
    act(()=>history.undo());await settled();expect(turn()).toBeUndefined();shows(...SIDE);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('holds it once the preparation opened again is prepared, without another check of the file',async()=>{
    told();await open(project());await vi.waitFor(()=>shows(...SIDE));fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));await settled();
    fireEvent.click(screen.getByRole('tab',{name:/^Fit & review/}));fireEvent.click(screen.getAllByRole('button',{name:/^Prepare model/}).at(-1)!);await vi.waitFor(()=>expect(native.preparationAccept).toHaveBeenCalledOnce());await settled();
    expect(native.preparationInspect).not.toHaveBeenCalled();expect((native.preparationConvert.mock.lastCall![2] as PreparationOptions).source_rotation).toEqual(SIDE);expect(turn()).toEqual(SIDE);expect(bar()).toHaveTextContent(IN_USE);shows(...SIDE);
  });
  it('holds it once corrections of its Blender file are used',async()=>{
    told();await open(project());await vi.waitFor(()=>shows(...SIDE));fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));await settled();
    fireEvent.click(screen.getByRole('button',{name:'Re-export corrections',hidden:true}));await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledOnce());await settled();
    expect((native.preparationConvert.mock.lastCall![2] as PreparationOptions).source_rotation).toEqual(SIDE);expect(turn()).toBeUndefined();
    fireEvent.click(within(bar() as HTMLElement).getByRole('button',{name:/^Use this model/}));await settled();expect(turn()).toEqual(SIDE);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('belongs to that preparation: another one that tells none shows none',async()=>{
    told();await open(project());await vi.waitFor(()=>shows(...SIDE));native.preparationHandoffCheck.mockResolvedValue({state:'passes'});
    act(()=>put({...shown,dmx:'C:\\other.dmx',preparation_report:ROOT+'other\\report.json'}));await settled();shows(...ZERO);
  });
  it('is the turn to check a file in that is no longer the prepared one, after another choice was given up for it',async()=>{
    const moved='D:\\moved\\first.blend';told();await open(project({},{preparation_source:moved}));await vi.waitFor(()=>shows(...SIDE));await choose(OTHER);
    const message='The model file or its preparation mode changed since this model was prepared.';native.preparationHandoffCheck.mockResolvedValue({state:'refused',error:{kind:'validation',message,details:message}});
    fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledOnce());await settled();expect(asked()).toEqual([moved,SIDE]);
  });
  it.each([['standing, 0, 0, 90 typed',SIDE,SIDE],['lying, none typed',UPRIGHT,ZERO],['lying on its back, none typed',[-90,0,0],ZERO],['lying, 90, 0, 0 typed',UPRIGHT,UPRIGHT],['lying on its back, -90, 0, 90 typed',[-90,0,90],[-90,0,90]],['standing, none typed',ZERO,ZERO]] as [string,Vec3,Vec3][])('tells zeros typed over it from none (made by an earlier version, %s)',async(_,used,shownTurn)=>{
    told(true);made={...made,asked:shownTurn,analysis:checkOf('made',FILE,used)};
    const answer=native.preparationHandoffCheck.getMockImplementation()!;native.preparationHandoffCheck.mockImplementation(async(value:Project)=>{const check=await answer(value) as {asked_turn?:Vec3};if(check.asked_turn&&!check.asked_turn.some(Boolean))delete check.asked_turn;return check;});
    let view=await open(project());const before=JSON.stringify(shown);await vi.waitFor(()=>shows(...shownTurn));expect(held).toBeNull();expect(card()).toHaveTextContent('Your model is prepared.');
    fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));await settled();shows(...shownTurn);expect(bar()).toHaveTextContent(IN_USE);expect(JSON.stringify(shown)).toBe(before);view.unmount();
    view=await open(project());await vi.waitFor(()=>shows(...shownTurn));
    if(!shownTurn.some(Boolean)){
      // Zeros where zeros were shown: nothing is stored.
      await type('X',5);expect(turn()).toEqual([5,0,0]);await vi.waitFor(()=>expect(card()).toHaveTextContent(CHANGED));await type('X',0);expect(JSON.stringify(shown)).toBe(before);await vi.waitFor(()=>expect(card()).toHaveTextContent('Your model is prepared.'));
      // The turn that the check used, typed: the same model.
      if(used.some(Boolean)){await type('X',used[0]);expect(turn()).toEqual(used);await vi.waitFor(()=>expect(card()).toHaveTextContent('Your model is prepared.'));await settled();expect(card()).not.toHaveTextContent(CHANGED);}view.unmount();
      await open(project({source_rotation:ZERO}));await settled();expect(card()).toHaveTextContent('Your model is prepared.');return;
    }
    if(shownTurn[0])await type('X',0);if(shownTurn[2])await type('Z',0);expect(turn()).toEqual(ZERO);await vi.waitFor(()=>expect(card()).toHaveTextContent(CHANGED));view.unmount();
    // Saved and opened: the zeros reach the check, the conversion and the project that takes the model.
    await open(shown);await vi.waitFor(()=>expect(card()).toHaveTextContent(CHANGED));shows(...ZERO);fireEvent.click(within(card()).getByRole('button',{name:'Change the preparation'}));await settled();await vi.waitFor(()=>expect(bar()).toHaveTextContent(CHANGED));
    fireEvent.click(within(bar() as HTMLElement).getByRole('button',{name:/^Prepare model/}));await vi.waitFor(()=>expect(native.preparationAccept).toHaveBeenCalledOnce());await settled();
    expect(asked()).toEqual([FILE,ZERO]);const [sent,,chosen]=native.preparationConvert.mock.lastCall as [Project,unknown,PreparationOptions];expect([chosen.source_rotation,sent.preparation_options.source_rotation,turn()]).toEqual([ZERO,ZERO,ZERO]);expect(bar()).toHaveTextContent(IN_USE);
  });
  const lost=(asked?:Vec3,inside=false)=>{const message="The check of this model's file is missing or cannot be read (its analysis.json was moved, renamed, deleted or damaged).";
    native.preparationResume.mockRejectedValue({kind:'validation',message,details:inside?{asked_turn:asked}:'analysis.json: not found',...(asked&&!inside?{asked_turn:asked}:{})});};
  it.each([['inside its details',true],['beside its text',false]])('shows the turn that the error of a missing check tells %s, and checks and holds it',async(_,inside)=>{
    lost(SIDE,inside);await open(project());const before=JSON.stringify(shown);shows(...ZERO);fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));await settled();
    shows(...SIDE);expect(JSON.stringify(shown)).toBe(before);expect(held).toBeNull();expect(screen.getByText('Turned 0, 0, 90° (X, Y, Z)')).toBeInTheDocument();
    await type('X',15);expect(turn()).toEqual([15,0,90]);await type('X',0);expect(JSON.stringify(shown)).toBe(before);shows(...SIDE);
    fireEvent.click(document.querySelector('#prep-check-missing button')!);await settled();await settled();expect(asked()).toEqual([COPY,SIDE]);expect(turn()).toEqual(SIDE);expect(document.getElementById('prep-check-missing')).toBeNull();
  });
  it('checks with the turn that the error of a missing check tells where Load and check only is clicked at once',async()=>{
    lost(SIDE);await open(project());await load();expect(asked()).toEqual([COPY,SIDE]);expect(turn()).toEqual(SIDE);shows(...SIDE);
  });
  it.each([['none',undefined],['zeros',ZERO]] as [string,Vec3|undefined][])('stays without a turn where the error of a missing check tells %s, and keeps the project\'s own',async(_,said)=>{
    lost(said);let view=await open(project());fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));await settled();shows(...ZERO);await load();expect(asked()).toEqual([COPY,ZERO]);expect(turn()).toBeUndefined();view.unmount();
    lost(SIDE);view=await open(project({source_rotation:UPRIGHT}));fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));await settled();shows(...UPRIGHT);await load();expect(asked()).toEqual([COPY,UPRIGHT]);view.unmount();
    // Zeros that the project holds are its own too.
    lost(SIDE);await open(project({source_rotation:ZERO}));await load();expect(asked()).toEqual([COPY,ZERO]);expect(turn()).toEqual(ZERO);shows(...ZERO);
  });
  it('keeps no turn where one typed for a file just chosen was typed back',async()=>{
    told();await open(project());await choose(OTHER);await type('Z',90);await type('Z',0);expect(held).toEqual({file:OTHER});await load();expect(asked()).toEqual([OTHER,ZERO]);expect('source_rotation' in (shown.preparation_options as object)).toBe(false);
  });
  it('shows none for another file chosen, and it again for its own',async()=>{
    told();await open(project());const before=shown;await vi.waitFor(()=>shows(...SIDE));
    await choose(OTHER);shows(...ZERO);expect(held).toEqual({file:OTHER});await choose(COPY);shows(...SIDE);expect(held).toBeNull();expect(shown).toBe(before);
    await choose(OTHER);await load();expect(asked()).toEqual([OTHER,ZERO]);expect(turn()).toBeUndefined();shows(...ZERO);
  });
});
describe('A model checked, prepared and opened twice',()=>{
  const prepareIt=async(times:number)=>{await load();expect(bar()).toHaveTextContent(times>1?IN_USE:READY);fireEvent.click(screen.getByRole('tab',{name:/^Fit & review/}));fireEvent.click(screen.getAllByRole('button',{name:/^Prepare model/}).at(-1)!);await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledTimes(times));await settled();expect(bar()).toHaveTextContent(IN_USE);};
  const first=()=>({...project(),preparation_source:'',preparation_report:'',preparation_blend:'',dmx:'',preparation_options:{}}) as unknown as Project;
  it('is in use after a turn typed and taken back, where it was turned upright by itself',async()=>{
    lying=true;let view=await open(first());await choose(FILE);await prepareIt(1);view.unmount();view=await open(shown);await prepareIt(2);expect(asked()).toEqual([FILE,ZERO]);expect([made.asked,made.analysis.rotation]).toEqual([ZERO,UPRIGHT]);view.unmount();
    await open(shown);await type('Z',90);await vi.waitFor(()=>expect(card()).toHaveTextContent(CHANGED));await type('Z',0);expect(turn()).toBeUndefined();
    await vi.waitFor(()=>expect(card()).toHaveTextContent('Your model is prepared.'));expect(screen.queryByText(CHANGED)).toBeNull();await load();expect(asked()).toEqual([FILE,ZERO]);expect(bar()).toHaveTextContent(IN_USE);
  });
  it('stays in the turn typed for it',async()=>{
    lying=true;let view=await open(first());await choose(FILE);await type('Z',90);await prepareIt(1);view.unmount();view=await open(shown);await prepareIt(2);expect([made.asked,made.analysis.rotation]).toEqual([SIDE,SIDE]);view.unmount();
    // Also where the project does not hold the turn.
    const {source_rotation:_,...options}=shown.preparation_options;await open({...shown,preparation_options:options});await load();expect(asked()).toEqual([FILE,SIDE]);expect(bar()).toHaveTextContent(IN_USE);
  });
});
describe('The line of the source views',()=>{
  it.each([['a lying model with a typed turn',SIDE,[-90,0,90],'This view shows the model as it lies in your file. The app stood it upright: the conversion turns it by -90, 0, 90°.'],['a lying model with none',ZERO,UPRIGHT,'This view shows the model as it lies in your file. The app stood it upright: the conversion turns it by 90, 0, 0°.'],
    ['a standing model with a typed turn',SIDE,SIDE,'The viewer shows the source’s original orientation. Conversion uses the inspected rotation: 0, 0, 90°.'],['a standing model with none',ZERO,ZERO,'']] as [string,Vec3,Vec3,string][])('names the turn that was used for %s',async(_,typed,used,text)=>{
    native.preparationInspect.mockImplementation(async(_project:Project,file:string,turn:Vec3)=>({...checkOf(`again${++checks}`,file,turn),rotation:used}));
    await open(project(typed.some(Boolean)?{source_rotation:typed}:{}));await load();expect(asked()).toEqual([FILE,typed]);expect(field('Z')).toHaveValue(typed[2]);
    const line=()=>[...document.querySelectorAll('.prep-view .hint')].map(hint=>hint.textContent??'').filter(hint=>/orientation|upright/.test(hint));
    for(const view of ['Your model','Joint check']){fireEvent.click(screen.getByRole('button',{name:view}));await settled();expect(line()).toEqual(text?[text]:[]);}
  });
});
describe('A turn and another model file',()=>{
  it('is taken out of the project by the check of the other file, which is made without it',async()=>{
    await open(project({source_rotation:SIDE}));await choose(OTHER);expect(field('Z')).toHaveValue(0);expect(turn()).toEqual(SIDE);
    await load();expect(asked()).toEqual([OTHER,ZERO]);expect(shown.preparation_source).toBe(OTHER);expect(turn()).toBeUndefined();
  });
  it('comes into the project with the check where it was typed for the file just chosen, and not for one chosen after',async()=>{
    let view=await open(project());await choose(OTHER);await type('Z',90);expect(turn()).toBeUndefined();expect(field('Z')).toHaveValue(90);
    await load();expect(asked()).toEqual([OTHER,SIDE]);expect(shown.preparation_source).toBe(OTHER);expect(turn()).toEqual(SIDE);view.unmount();
    view=await open(project());await choose('D:\\models\\third.blend');await type('Z',90);await choose(OTHER);await load();expect(asked()).toEqual([OTHER,ZERO]);expect(turn()).toBeUndefined();view.unmount();
    // A project's first model, the turn typed after it was chosen and before.
    const empty={...project(),preparation_source:'',preparation_report:'',preparation_blend:'',dmx:'',preparation_options:{}} as Project;
    view=await open(empty);await type('Z',90);expect(turn()).toBeUndefined();await choose(FILE);expect(field('Z')).toHaveValue(90);await load();expect(asked()).toEqual([FILE,SIDE]);expect(turn()).toEqual(SIDE);view.unmount();
    await open(empty);await choose(FILE);await type('Z',90);await load();expect(asked()).toEqual([FILE,SIDE]);expect(turn()).toEqual(SIDE);
  });
});
it('compares a turn as the saved-model check does',()=>{
  const value=(used:Vec3,asked?:Vec3,recorded?:unknown,told=false)=>({analysis:{rotation:used,analysis:{warnings:['The source was not standing upright, so it was rotated 90, 0, 0° (X, Y, Z) before inspection.']}},made_with:{options:{source_rotation:recorded},rotation:used,...(asked?{asked_turn:asked}:{}),...(told?{checked_with:{rotation:asked}}:{})} as unknown as MadeWith}) as unknown as ResumedPreparation;
  const changed=(now:unknown,of:ResumedPreparation)=>turnChanged({source_rotation:now} as PreparationOptions,turnsOf(of));
  // The same for a check that says what it was asked for and for one of an earlier version.
  for(const told of [true,false]){
    expect([ZERO,UPRIGHT,[90.00001,0,0],undefined,null,'90',[0,0]].map(now=>changed(now,value(UPRIGHT,ZERO,undefined,told)))).toEqual(Array(7).fill(false));
    expect([SIDE,[90,0,0.5]].map(now=>changed(now,value(UPRIGHT,ZERO,undefined,told)))).toEqual([true,true]);expect(changed(ZERO,value(UPRIGHT,UPRIGHT,undefined,told))).toBe(true);
    // A turn that the record holds and its check did not use counts only for an earlier version.
    expect(changed(SIDE,value(UPRIGHT,ZERO,SIDE,told))).toBe(told);
  }
  // An answer that does not say the turn asked for: the one its check kept, else the one it used. The note is not read.
  const checked={...value(UPRIGHT),made_with:{options:{},rotation:UPRIGHT,checked_with:{rotation:SIDE}}} as unknown as ResumedPreparation;
  expect([value(UPRIGHT,ZERO),value(UPRIGHT,UPRIGHT),checked,value(UPRIGHT),{...value(UPRIGHT),made_with:undefined}].map(askedTurnOf)).toEqual([ZERO,UPRIGHT,SIDE,UPRIGHT,UPRIGHT]);
  expect([ZERO,UPRIGHT,SIDE,undefined].map(now=>changed(now,value(UPRIGHT)))).toEqual([true,false,true,false]);
  const key=(now:unknown,turns:Vec3[])=>JSON.stringify(conversionChoices(project({source_rotation:now} as Partial<PreparationOptions>),false,turns));
  // A turn that the record holds and its check did not use is not what the model was made with.
  const madeOf={...resumed().made_with!,options:{...base,source_rotation:SIDE}},asMade=conversionChoices(projectAsMade(project({source_rotation:SIDE}),madeOf),false,[ZERO]);
  expect(JSON.stringify(asMade)).toBe(key(undefined,[ZERO]));expect(JSON.stringify(asMade)).not.toBe(key(SIDE,[ZERO]));
  expect(key(UPRIGHT,[UPRIGHT])).toBe(key(undefined,[]));expect(key(SIDE,[UPRIGHT])).not.toBe(key(undefined,[]));
});
describe('What waits for a check of its file',()=>{
  it('is told until the check takes it into the project, and leaves the prepared model as it is until then',async()=>{
    await open(project());expect(held).toBeNull();expect(card()).toHaveTextContent('Your model is prepared.');const before=shown;
    await choose(OTHER);expect(held).toEqual({file:OTHER});await type('Z',90);expect(held).toEqual({file:OTHER,turn:SIDE});expect(shown).toBe(before);expect(screen.queryByText(CHANGED)).toBeNull();
    await load();expect(held).toBeNull();expect(shown.preparation_source).toBe(OTHER);expect(turn()).toEqual(SIDE);
  });
  it('is nothing for the project\'s own file, whose turn the project takes at once, also after Undo',async()=>{
    await open(project());await type('Z',90);expect(turn()).toEqual(SIDE);expect(held).toBeNull();
    act(()=>history.undo());await settled();expect(turn()).toBeUndefined();expect(held).toBeNull();
  });
});
describe('Rigid gun skinning of the prepared model',()=>{
  it.each([[true,IN_USE],[false,READY]] as [boolean,string][])('is the same model only where the saved-model check says so (%s)',async(same,words)=>{
    await open(project());await load();expect(bar()).toHaveTextContent(IN_USE);const before=shown,weapon=(value:object)=>({...before,preparation_options:{...before.preparation_options,weapon:{...(before.preparation_options.weapon as object),...value}}}) as unknown as Project;
    native.preparationHandoffCheck.mockImplementation(async(value:Project)=>same||(value.preparation_options.weapon as {skin?:string}).skin!=='rigid'?{state:'passes'}:{state:'refused',error:{kind:'validation',message:'The gun choices changed since this model was prepared.',details:''}});
    act(()=>put(weapon({skin:'rigid',bone:''})));await settled();expect(bar()).toHaveTextContent(words);
    act(()=>put(weapon({skin:'auto',bone:''})));await settled();expect(bar()).toHaveTextContent(IN_USE);
    act(()=>put(weapon({skin:'rigid',bone:'hand_R'})));await settled();expect(bar()).toHaveTextContent(READY);
  });
});
