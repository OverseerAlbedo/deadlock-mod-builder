import { useState } from 'react';
import { act, cleanup, fireEvent, render, renderHook, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import type { EarlierLegWay, PreparationAnalysis } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationHandoffCheck:vi.fn(),preparationEarlierLegWay:vi.fn(),preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
import { earlierLines, useEarlierVersion } from './earlierVersion';

const prepared={...projectFixture.cases[0].expected,id:'p1',dmx:'C:\work\my_model.dmx',preparation_report:'C:\work\report.json',model_input_mode:'rigged_humanoid',preparation_options:{fit_mode:'preserve_proportions',fit_leg_joints:'joints'}} as unknown as Project;
const shins:EarlierLegWay={prepared:'ankles',now:'shins'};
function Harness({earlier,keep,next}:{earlier:EarlierLegWay|null;keep?:()=>void;next?:()=>void}){const[project,setProject]=useState(prepared);return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()} next={next} earlier={earlier} keepEarlier={keep}/>;}
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const reopened={...prepared,original_model:analysis.target_model,preparation_source:analysis.source_original} as Project;
const output={dmx:'C:\\new\\prepared.dmx',blend:'C:\\new\\prepared.blend',report:'C:\\new\\report.json',textures:'',target_model:analysis.target_model,warnings:[]};
/** The app's wiring: the mark from the hook drives the card and the sidebar dot (here a stand-in with the title "dot"). */
function Live({next}:{next?:()=>void}){const[project,setProject]=useState(reopened);const earlier=useEarlierVersion(project);return <><PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>{try{await task();}catch{/* the app shows the error */}}} next={next} earlier={earlier.mark} keepEarlier={earlier.keep}/>{earlier.mark&&<span title="dot"/>}</>;}
/** A new preparation writes a new receipt: the app then finds no mark. */
function live(){
  vi.clearAllMocks();
  native.preparationEarlierLegWay.mockImplementation(async(project:Project)=>project.preparation_report===output.report?null:shins);
  native.preparationResume.mockResolvedValue({analysis,result:{...output,dmx:'C:\\old\\prepared.dmx',report:'C:\\work\\report.json'}});
  native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));
  native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));
}
beforeEach(()=>{vi.clearAllMocks();try{localStorage.clear();}catch{/* no storage */}});
afterEach(()=>cleanup());

describe('A model prepared with an earlier version of the app',()=>{
  it('names only the changes the app can tell, one line each',()=>{
    expect(earlierLines(shins)).toEqual(['Feet: with the legs on the hero’s joints, only the shins get shorter now, so shoes taller than the hero’s feet stand on the floor (Shorten the shins).']);
    expect(earlierLines({prepared:'shins',now:'ankles'})).toEqual([]);
  });
  it('shows the card with its badge, the change and three buttons',()=>{
    const keep=vi.fn(),next=vi.fn();
    render(<Harness earlier={shins} keep={keep} next={next}/>);
    const card=screen.getByRole('status',{name:'Your model was prepared with an earlier version of the app.'});
    expect(card).toHaveTextContent('Prepare model again');
    expect(card.querySelector('.prep-earlier-badge')).toHaveTextContent('Earlier version');
    expect(card).toHaveTextContent('my_model.dmx still works and builds as it is. Since then the app prepares a model like yours better:');
    expect(card).toHaveTextContent('Feet: with the legs on the hero’s joints, only the shins get shorter now');
    expect(card).toHaveTextContent('Click Prepare model again to use them. Your other choices stay as they are.');
    expect(card.textContent).not.toMatch(/earlier way/);
    expect(screen.queryByText('Your model is prepared.')).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'Keep it as it is'}));
    expect(keep).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole('button',{name:/Continue to Appearance & weapons/}));
    expect(next).toHaveBeenCalledOnce();
    native.preparationResume.mockReturnValue(new Promise(()=>{}));
    fireEvent.click(screen.getByRole('button',{name:'Prepare model again'}));
    expect(native.preparationResume).toHaveBeenCalledOnce();
  });
  it('prepares again with the current choices from the card’s Prepare model again, then the card and the dot are gone',async()=>{
    live();const next=vi.fn();
    render(<Live next={next}/>);
    expect(await screen.findByRole('status',{name:'Your model was prepared with an earlier version of the app.'})).toBeVisible();
    expect(screen.getByTitle('dot')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model again'}));
    await waitFor(()=>expect(native.preparationAccept).toHaveBeenCalledOnce());
    expect(native.preparationResume).toHaveBeenCalledOnce();
    expect(native.preparationResume.mock.invocationCallOrder[0]).toBeLessThan(native.preparationConvert.mock.invocationCallOrder[0]);
    // The choices the project holds, confirmed by the click (no Feet way stored: the new default is used).
    expect(native.preparationConvert.mock.calls[0][2]).toMatchObject({fit_mode:'preserve_proportions',fit_leg_joints:'joints',reviewed:true});
    expect(native.preparationConvert.mock.calls[0][2]).not.toHaveProperty('fit_floor');
    expect(next).toHaveBeenCalledOnce();
    await waitFor(()=>expect(screen.queryByTitle('dot')).toBeNull());
    expect(screen.queryByRole('status',{name:'Your model was prepared with an earlier version of the app.'})).toBeNull();
  });
  it('is one card with the reason where the build refuses the model too, and its button resolves both',async()=>{
    live();const says={value:'The moving-part choices changed since this model was prepared. Open Prepare model and click Prepare model again before building.'};
    native.preparationHandoffCheck.mockImplementation(async(project:Project)=>project.preparation_report===output.report?{state:'passes'}:{state:'refused',error:{kind:'validation',message:says.value,details:says.value}});
    native.preparationResume.mockImplementation(async(project:Project)=>({analysis,result:{...output,dmx:project.dmx,report:project.preparation_report}}));
    const view=render(<Live next={vi.fn()}/>);
    const card=(await screen.findByText('Your choices changed since this model was prepared')).closest('section')!;
    expect(document.querySelectorAll('.prep-done')).toHaveLength(1);expect(card.querySelector('.prep-earlier-badge')).toHaveTextContent('Earlier version');
    expect(card.querySelector('.hint')!.textContent).toBe('The moving parts changed. An earlier version of the app made it, so the new one also gets the improvements since then.');
    expect(card).not.toHaveTextContent(/still works|Continue|Keep it as it is/);
    // With the preparation open the bar says both, and no card offers to continue.
    fireEvent.click(screen.getByRole('button',{name:'Change the preparation'}));
    await vi.waitFor(()=>expect(document.querySelector('.studio-action-bar')).toHaveTextContent('An earlier version of the app made it'));
    expect(document.querySelector('.prep-done')).toBeNull();expect(screen.queryByRole('button',{name:/Continue/})).toBeNull();
    fireEvent.click(document.querySelector<HTMLElement>('.studio-action-bar .prep-primary')!);
    await waitFor(()=>expect(native.preparationAccept).toHaveBeenCalledOnce());await waitFor(()=>expect(screen.queryByTitle('dot')).toBeNull());
    view.unmount();cleanup();
    // Another reason: the reason and the earlier version, in two sentences.
    live();says.value='The hero changed since this model was checked and prepared. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.';
    render(<Live/>);const other=(await screen.findByText('This model has to be prepared again')).closest('section')!;
    expect(other.querySelector('.hint')!.textContent).toBe('The hero changed since this model was prepared. An earlier version of the app made it, so the new one also gets the improvements since then.');
    expect(other.querySelector('.prep-primary')).toHaveTextContent('Prepare automatically');
  });
  it('tells on its card too that the user\'s own model file has changed since',async()=>{
    live();native.preparationHandoffCheck.mockResolvedValue({state:'passes',own_model_file_changed:'D:\\models\\hero.blend'});render(<Live/>);
    const line=await screen.findByText('Your model file hero.blend has changed since this model was prepared.');expect(line.closest('section')).toHaveClass('prep-earlier');
    expect(document.querySelectorAll('.prep-done')).toHaveLength(1);expect([...line.closest('section')!.querySelectorAll('button')].map(button=>button.textContent)).toContain('Load and check only');
  });
  it('tells there of changed images the same way',async()=>{
    live();native.preparationHandoffCheck.mockResolvedValue({state:'passes',own_images_changed:{files:['D:\\models\\tex\\hood.png'],count:1}});render(<Live/>);
    const line=await screen.findByText('1 image file of your model has changed since this model was prepared: hood.png.');expect(line.closest('section')).toHaveClass('prep-earlier');expect([...line.closest('section')!.querySelectorAll('button')].map(button=>button.textContent)).toContain('Load and check only');
  });
  it('keeps the card and the dot when the preparation stops at a question or fails',async()=>{
    live();native.preparationReview.mockResolvedValue([{tab:'Mapping',message:'Map weighted source bone mixamorig:Hips.'}]);
    const view=render(<Live/>);
    fireEvent.click(await screen.findByRole('button',{name:'Prepare model again'}));
    expect(await screen.findByText(/Map weighted source bone mixamorig:Hips\./)).toBeVisible();
    expect(native.preparationConvert).not.toHaveBeenCalled();
    expect(screen.getByRole('status',{name:'Your model was prepared with an earlier version of the app.'})).toBeVisible();
    expect(screen.getByTitle('dot')).toBeInTheDocument();
    view.unmount();
    live();native.preparationConvert.mockRejectedValue(new Error('Blender stopped'));
    render(<Live/>);
    fireEvent.click(await screen.findByRole('button',{name:'Prepare model again'}));
    await waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledOnce());
    await act(async()=>{await Promise.resolve();});
    expect(native.preparationAccept).not.toHaveBeenCalled();
    expect(screen.getByRole('status',{name:'Your model was prepared with an earlier version of the app.'})).toBeVisible();
    expect(screen.getByTitle('dot')).toBeInTheDocument();
  });
  it('names the moving parts that a new preparation hangs from the chest, alone or beside the Feet line',()=>{
    const panels={prepared:'shins',now:'shins',moving_parts:['front_L','front_R']} as EarlierLegWay;
    expect(earlierLines(panels)).toEqual(['Moving parts: long panels that hang from the upper arm ({names}) are now carried by the chest, so they swing with the body instead of with the arm.']);
    expect(earlierLines({...shins,moving_parts:['front_L']})).toHaveLength(2);
    render(<Harness earlier={{...shins,moving_parts:['front_L','front_R']}}/>);
    const card=screen.getByRole('status',{name:'Your model was prepared with an earlier version of the app.'});
    const lines=[...card.querySelectorAll('li')].map(li=>li.textContent);
    expect(lines).toEqual(['Feet: with the legs on the hero’s joints, only the shins get shorter now, so shoes taller than the hero’s feet stand on the floor (Shorten the shins).',
      'Moving parts: long panels that hang from the upper arm (front_L, front_R) are now carried by the chest, so they swing with the body instead of with the arm.']);
    expect(card).toHaveTextContent('my_model.dmx still works and builds as it is. Since then the app prepares a model like yours better:');
    expect(card).toHaveTextContent('Click Prepare model again to use them. Your other choices stay as they are.');
    for(const name of ['Prepare model again','Keep it as it is']) expect(screen.getByRole('button',{name})).toBeVisible();
  });
  it('Keep it as it is holds the moving parts too: other parts bring the mark back',async()=>{
    const panels={...shins,moving_parts:['front_L']};
    native.preparationEarlierLegWay.mockResolvedValue(panels);
    const first=renderHook(()=>useEarlierVersion(prepared));
    await waitFor(()=>expect(first.result.current.mark).toEqual(panels));
    act(()=>first.result.current.keep());
    first.unmount();
    const again=renderHook(()=>useEarlierVersion(prepared));
    await waitFor(()=>expect(native.preparationEarlierLegWay).toHaveBeenCalledTimes(2));
    await act(async()=>{await Promise.resolve();});
    expect(again.result.current.mark).toBeNull();
    again.unmount();
    const more={...shins,moving_parts:['front_L','front_R']};
    native.preparationEarlierLegWay.mockResolvedValue(more);
    const later=renderHook(()=>useEarlierVersion(prepared));
    await waitFor(()=>expect(later.result.current.mark).toEqual(more));
    // A mark kept before moving parts were named (the Feet line alone) still counts as kept for the Feet line alone.
    try{localStorage.clear();}catch{/* no storage */}
    try{localStorage.setItem('dmb.keptPrepared.p1','ankles>shins');}catch{/* no storage */}
    native.preparationEarlierLegWay.mockResolvedValue(shins);
    const old=renderHook(()=>useEarlierVersion(prepared));
    await waitFor(()=>expect(native.preparationEarlierLegWay).toHaveBeenCalledTimes(4));
    await act(async()=>{await Promise.resolve();});
    expect(old.result.current.mark).toBeNull();
  });
  it('shows today’s card without a mark',()=>{
    render(<Harness earlier={null}/>);
    expect(screen.getByText('Your model is prepared.')).toBeVisible();
    expect(screen.queryByText(/earlier version of the app/)).toBeNull();
  });
  it('asks the app, and Keep it as it is clears the mark until another default changes',async()=>{
    native.preparationEarlierLegWay.mockResolvedValue(shins);
    const first=renderHook(()=>useEarlierVersion(prepared));
    await waitFor(()=>expect(first.result.current.mark).toEqual(shins));
    expect(native.preparationEarlierLegWay).toHaveBeenCalledWith(prepared);
    act(()=>first.result.current.keep());
    expect(first.result.current.mark).toBeNull();
    first.unmount();
    // The same project opened again: still kept.
    const again=renderHook(()=>useEarlierVersion(prepared));
    await waitFor(()=>expect(native.preparationEarlierLegWay).toHaveBeenCalledTimes(2));
    await act(async()=>{await Promise.resolve();});
    expect(again.result.current.mark).toBeNull();
    again.unmount();
    // Another default change gives another mark: it comes back.
    native.preparationEarlierLegWay.mockResolvedValue({prepared:'legs',now:'shins'});
    const later=renderHook(()=>useEarlierVersion(prepared));
    await waitFor(()=>expect(later.result.current.mark).toEqual({prepared:'legs',now:'shins'}));
  });
  it('asks nothing for a model that is not prepared, and shows no mark when the check fails',async()=>{
    const fresh={...prepared,preparation_report:''} as Project;
    const {result}=renderHook(()=>useEarlierVersion(fresh));
    expect(result.current.mark).toBeNull();
    expect(native.preparationEarlierLegWay).not.toHaveBeenCalled();
    native.preparationEarlierLegWay.mockRejectedValue(new Error('unreadable'));
    const failing=renderHook(()=>useEarlierVersion(prepared));
    await waitFor(()=>expect(native.preparationEarlierLegWay).toHaveBeenCalled());
    expect(failing.result.current.mark).toBeNull();
  });
});
