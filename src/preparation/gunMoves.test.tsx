import { useState } from 'react';
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { withoutAdjustments } from './gun';
import type { PreparationAnalysis, WeaponCandidate } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationHandoffCheck:vi.fn(),preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('./WeaponViewport',()=>({default:()=><div>gun viewport</div>}));
const pistol:WeaponCandidate={id:'Pistol',objects:['Pistol'],vertices:24,bounds:[[0,0,0],[1,1,1]],sample:[[0,0,0]],attach_bone:'hand_R',attach_kind:'bone_parent',keywords:['pistol'],elongation:3};
const heroGun={policy:'weapon-fit-v1',source:'meshes',separate_model:false,meshes:['test_gun'],primary:['test_gun'],model_meshes:['test_body','test_gun'],bones:['weapon'],notes:[]};
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:{...sourceFixture.inspection,weapons:[pistol]},weapon_reference:heroGun,weapon_suggestion:{enabled:true,action:'replace',objects:['Pistol']},target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,preparation_options:{fit_mode:'preserve_proportions'},model_input_mode:'rigged_humanoid'} as unknown as Project;
const output={dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:analysis.target_model,warnings:[]};
/** The page with the app's undo history: every write is a step; Undo and Redo move through them. */
function Harness({start=initial}:{start?:Project}){
  const [history,setHistory]=useState<{steps:Project[];at:number}>({steps:[start],at:0});
  const update=(next:Project)=>setHistory(h=>({steps:[...h.steps.slice(0,h.at+1),next],at:h.at+1}));
  return <>
    <PreparationPage project={history.steps[history.at]} update={update} busy={false} operate={async(_,task)=>task()}/>
    <button type="button" onClick={()=>setHistory(h=>({...h,at:Math.max(0,h.at-1)}))}>test undo</button>
    <button type="button" onClick={()=>setHistory(h=>({...h,at:Math.min(h.steps.length-1,h.at+1)}))}>test redo</button>
  </>;
}
async function check(){if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
async function prepare(){render(<Harness/>);await check();fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));expect(await screen.findByText('Your prepared model is in use')).toBeVisible();}
const undo=()=>act(()=>{fireEvent.click(screen.getByRole('button',{name:'test undo'}));});
const redo=()=>act(()=>{fireEvent.click(screen.getByRole('button',{name:'test redo'}));});
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));
  native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});

const card=()=>document.getElementById('prep-output');
const says='Made before you adjusted the gun.';
const gun=(name:string)=>fireEvent.click(screen.getByRole('button',{name}));

describe('The last conversion while the gun is moved',()=>{
  it('keeps its card, which says the result is from before, until the gun is back or a new conversion is made',async()=>{
    await prepare();fireEvent.click(screen.getByRole('tab',{name:/^Gun/}));
    expect(card()).toHaveTextContent('This model is in use in your project');expect(screen.getByText('No problems found.')).toBeVisible();
    gun('Forward ▶');
    expect(card()).toHaveTextContent(says);expect(card()).toHaveTextContent('Prepare model makes it again with the gun as it is.');
    expect(card()).not.toHaveTextContent('in use');
    // Showing and re-exporting wait for the next conversion; the bar offers that one.
    for(const name of ['Show the result in the 3D view','Re-export corrections'])expect(within(card()!).getByRole('button',{name})).toBeDisabled();
    expect(document.querySelector('.studio-action-bar')).toHaveTextContent('Ready to prepare');
    // The check's card stays too and says the choices changed.
    expect(screen.getByText('Choices changed. Check again.')).toBeVisible();expect(screen.queryByText('No problems found.')).toBeNull();
    gun('◀ Back');
    expect(card()).not.toHaveTextContent(says);expect(screen.getByText('Your prepared model is in use')).toBeVisible();expect(screen.getByText('No problems found.')).toBeVisible();
    // Undo and Redo of a step do the same.
    undo();expect(card()).toHaveTextContent(says);redo();expect(card()).not.toHaveTextContent(says);
    gun('Forward ▶');fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));
    await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledTimes(2));await screen.findByText('Your prepared model is in use');
    expect(card()).not.toHaveTextContent(says);
  });
  it('never leaves the page on the way back, by Back, Undo or Redo',async()=>{
    await prepare();fireEvent.click(screen.getByRole('tab',{name:/^Gun/}));
    // Every change of the page is seen by the observer, those between two renders too.
    const shown=card()!;let gone=0;const watch=new MutationObserver(list=>{for(const change of list)for(const node of change.removedNodes)if(node===shown||node.contains(shown))gone++;});
    watch.observe(document.body,{childList:true,subtree:true});
    const settle=()=>act(async()=>{await new Promise(done=>setTimeout(done,0));});
    gun('Forward ▶');await settle();gun('◀ Back');await settle();undo();await settle();redo();await settle();undo();undo();await settle();
    expect(gone).toBe(0);expect(card()).toBe(shown);expect(card()).not.toHaveTextContent(says);watch.disconnect();
  });
  it('is one thing on the page while it is open, and a changed choice when the project is opened again',async()=>{
    // The check's answer for a project whose gun is not where the conversion had it.
    const says2="The gun's placement changed since this model was prepared.";
    native.preparationHandoffCheck.mockImplementation(async(project:Project)=>((project.preparation_options as {weapon?:{offset?:number[]}}).weapon?.offset??[]).some(v=>v!==0)?{state:'refused',error:{kind:'validation',message:says2,details:says2}}:{state:'passes'});
    const bar=()=>document.querySelector('.studio-action-bar')!,CHANGED='Your choices changed since this model was prepared';
    await prepare();fireEvent.click(screen.getByRole('tab',{name:/^Gun/}));gun('Forward ▶');await act(async()=>{});
    expect(bar()).toHaveTextContent('Ready to prepare');expect(card()).toHaveTextContent(says);expect(screen.queryByText(CHANGED)).toBeNull();
    gun('◀ Back');await act(async()=>{});expect(bar()).toHaveTextContent('Your prepared model is in use');expect(card()).toHaveTextContent('This model is in use in your project');
    cleanup();
    const saved={...initial,dmx:output.dmx,preparation_report:output.report,preparation_blend:output.blend,preparation_options:{...initial.preparation_options,weapon:{enabled:true,action:'replace',objects:['Pistol'],offset:[.25,0,0]}}} as unknown as Project;
    native.preparationResume.mockResolvedValue({analysis,result:output});render(<Harness start={saved}/>);
    const again=(await screen.findByText(CHANGED)).closest('section')!;
    expect(again).toHaveTextContent('Prepare model makes it again with your choices and uses it.');expect(again).not.toHaveTextContent(/in use|Continue/);
    expect(again.querySelector('.prep-primary')).toHaveTextContent('Prepare model');
    fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));await vi.waitFor(()=>expect(bar()).not.toBeNull());await act(async()=>{});
    expect(bar()).toHaveTextContent(CHANGED);expect(card()).toHaveTextContent('This model was made with your earlier choices.');expect(card()).not.toHaveTextContent(says);
    // Moved once more, the page says it as in the session before.
    fireEvent.click(screen.getByRole('tab',{name:/^Gun/}));gun('Forward ▶');await act(async()=>{});
    expect(bar()).toHaveTextContent('Ready to prepare');expect(card()).toHaveTextContent(says);expect(screen.queryByText(CHANGED)).toBeNull();
  });
  it('goes with every other choice of the gun, as before',async()=>{
    await prepare();fireEvent.click(screen.getByRole('tab',{name:/^Gun/}));
    fireEvent.click(screen.getByLabelText(/Join each gun's parts into one mesh/));
    expect(card()).toBeNull();expect(screen.queryByText('Choices changed. Check again.')).toBeNull();
  });
  it('compares two choices without either hand’s adjustments',()=>{
    expect(withoutAdjustments({objects:['a'],flip:true,offset:[1,0,0],left:{objects:['b'],roll:5}})).toEqual({objects:['a'],left:{objects:['b']}});
    expect(withoutAdjustments({objects:['a'],left:{scale:2}})).toEqual({objects:['a']});expect(withoutAdjustments(undefined)).toEqual({});
  });
});
