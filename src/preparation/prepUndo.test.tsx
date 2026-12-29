import { useState } from 'react';
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import type { PreparationAnalysis } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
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
const radios=(group:string)=>within(screen.getByRole('radiogroup',{name:group})).getAllByRole('radio') as HTMLInputElement[];
const choose=(group:string,value:string)=>fireEvent.click(radios(group).find(radio=>radio.value===value)!);
async function check(){if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
async function prepare(){render(<Harness/>);await check();fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));expect(await screen.findByText('Your prepared model is in use')).toBeVisible();}
const undo=()=>act(()=>{fireEvent.click(screen.getByRole('button',{name:'test undo'}));});
const redo=()=>act(()=>{fireEvent.click(screen.getByRole('button',{name:'test redo'}));});
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));
  native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});

describe('The last conversion after Undo',()=>{
  it('is shown again when Undo brings back the choices it was made for',async()=>{
    await prepare();
    choose('Model fitting','match_target');
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    undo();
    expect(screen.getByText('Your prepared model is in use')).toBeVisible();
    expect(screen.queryByText('Ready to prepare')).toBeNull();
    expect(native.preparationConvert).toHaveBeenCalledOnce();
  });
  it('comes back without moving the page to its check results',async()=>{
    const into=vi.fn();const own=Object.getOwnPropertyDescriptor(Element.prototype,'scrollIntoView');
    Object.defineProperty(Element.prototype,'scrollIntoView',{configurable:true,writable:true,value:into});
    try{
      native.preparationReview.mockImplementation(async()=>[]);await prepare();expect(into).toHaveBeenCalled();
      choose('Model fitting','match_target');into.mockClear();undo();
      expect(screen.getByText('Your prepared model is in use')).toBeVisible();expect(into).not.toHaveBeenCalled();
      // A check the user asks for still shows its results.
      choose('Model fitting','match_target');fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
      await vi.waitFor(()=>expect(into).toHaveBeenCalled());
    }finally{if(own)Object.defineProperty(Element.prototype,'scrollIntoView',own);else delete (Element.prototype as {scrollIntoView?:unknown}).scrollIntoView;}
  });
  it('is hidden again by Redo',async()=>{
    await prepare();
    choose('Model fitting','match_target');
    undo();
    expect(screen.getByText('Your prepared model is in use')).toBeVisible();
    redo();
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    expect(screen.queryByText('Your prepared model is in use')).toBeNull();
  });
  it('follows Undo and Redo of the Character size, in the box and the slider too',async()=>{
    await prepare();
    const size=()=>['spinbutton','slider'].map(role=>(within(screen.getByRole('group',{name:'Character size'})).getByRole(role) as HTMLInputElement).value);
    const box=within(screen.getByRole('group',{name:'Character size'})).getByRole('spinbutton');
    fireEvent.change(box,{target:{value:'110'}});fireEvent.blur(box);
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    undo();
    expect(size()).toEqual(['100','100']);
    expect(screen.getByText('Your prepared model is in use')).toBeVisible();
    redo();
    expect(size()).toEqual(['110','110']);
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    expect(native.preparationConvert).toHaveBeenCalledOnce();
  });
  it('is not shown for different choices',async()=>{
    await prepare();
    choose('Model fitting','match_target');
    undo();
    choose('Model fitting','match_target');
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    expect(screen.queryByText('Your prepared model is in use')).toBeNull();
  });
  it('is never shown again for a new model file',async()=>{
    await prepare();
    native.preparationInspect.mockResolvedValue({...analysis,source_sha256:'c'.repeat(64)});
    await check();
    expect(screen.queryByText('Your prepared model is in use')).toBeNull();
    choose('Model fitting','match_target');undo();undo();
    expect(screen.queryByText('Your prepared model is in use')).toBeNull();
  });
});

/** A project whose last preparation is in use: its choices and the prepared files, as a saved project holds them. */
const inUse={...initial,preparation_source:'C:\\workspace\\source.blend',preparation_report:output.report,preparation_blend:output.blend,dmx:output.dmx,
  preparation_options:{fit_mode:'preserve_proportions',mapping:analysis.suggestions.mapping,source_roles:analysis.suggestions.source!.roles,target_roles:analysis.suggestions.target.roles,reviewed:true}} as unknown as Project;
const hips=()=>screen.getByRole('checkbox',{name:/Smoother hips when a thigh rises high/}) as HTMLInputElement;
/** The inspection with what every choice needs: a hair chain under the head (a moving part to keep), the hero's jaw and
 * eyes (Face in the game) and shape keys. */
const richer={...analysis,target:[...analysis.target,...['jaw','eye_L','eye_R'].map(name=>({...analysis.target[4],name,parent:analysis.target[4].name}))],
  analysis:{...analysis.analysis,morphs:[{name:'Face/Smile',mesh:'Face',shape:'Smile',own:true}],bones:[...analysis.analysis.bones,{name:'hair_root',parent:'mixamorig:Head',position:[0,0,4]},{name:'hair_tip',parent:'hair_root',position:[0,0,2]}],weighted_bones:[...analysis.analysis.weighted_bones,'hair_root','hair_tip']}} as PreparationAnalysis;
async function reopened(inspected:PreparationAnalysis=analysis,start:Project=inUse){
  native.preparationResume.mockResolvedValue({analysis:{...inspected},result:output,report:{}});
  render(<Harness start={start}/>);
  fireEvent.click(await screen.findByRole('button',{name:'Reopen the last preparation'}));
  expect(await screen.findByText('Your prepared model is in use')).toBeVisible();
  fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
  fireEvent.click(within(screen.getByRole('tablist',{name:'Fit groups'})).getByRole('tab',{name:/^Legs/}));
}
describe('A reopened preparation after Undo',()=>{
  it('is shown again by Undo, hidden by Redo',async()=>{
    await reopened();
    const was=hips().checked;
    fireEvent.click(hips());
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    undo();
    expect(hips().checked).toBe(was);
    expect(screen.getByText('Your prepared model is in use')).toBeVisible();
    redo();
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    expect(native.preparationConvert).not.toHaveBeenCalled();
  });
  it('is shown again when the choice is changed back by hand',async()=>{
    await reopened();
    fireEvent.click(hips());
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    fireEvent.click(hips());
    expect(screen.getByText('Your prepared model is in use')).toBeVisible();
  });
  // Every choice the conversion reads, on a project whose saved file holds none of them: change it, then
  // change it back by hand (which writes its default out), and the conversion is in use again. With no moving parts kept
  // the breast and butt switches are left out: turning one on also keeps the moving parts, which turning it off leaves
  // kept; a second project keeps them, with the switches an inspection writes.
  const oneWay=/breast bones|butt bones/;
  const places:[string,string|null,boolean][]=[['Fit & review','Proportions',false],['Fit & review','Feet',false],['Fit & review','Legs',false],['Fit & review','Arms & hands',false],['Fit & review','Face in the game',false],['Shape keys',null,false],['Moving parts',null,false],['Moving parts',null,true]];
  /** Every control each place offers, changed and changed back (a radio group once per choice it can take). */
  const roundTrips:Record<string,string[]>={
    'Fit & review Proportions':['Model fitting: match_target','Arms: own','Character size in percent: 99'],
    'Fit & review Feet':['Turn the feet toward the hero’s (recommended)','Feet on the floor: legs','Feet on the floor: lift'],
    'Fit & review Legs':['Smoother hips when a thigh rises highrecommended','Hip helper joints follow the thigh','Wider skin hand-over from hips to thighs','Push-out helper at the front of the hip','Leg joints: joints','Leg joints: hips','Leg joints: scaled','Leg joints: scaled_joints'],
    'Fit & review Arms & hands':['Align arms to hero joints (recommended)','Bend fingers like the hero (recommended)','Put finger joints on the hero’s (recommended)','Arm skinning: smooth_twist','Maximum skin influences: 3'],
    'Fit & review Face in the game':['Mouth follows test’s jaw','Eyes follow test’s eyes'],
    'Shape keys ':['Shape key handling: current_static','Shape key handling: expression'],
    'Moving parts ':['Keep existing physics bones (rig only)'],
    'Moving parts  kept':['Keep or add breast bones (for breast motion)','Keep existing physics bones (rig only)','Automatically add hair, cloth and tail motion when using the prepared model','hair_root · 2 bones → head'],
  };
  it.each(places)('is shown again after each choice in %s %s (moving parts kept: %s) is changed back by hand',async(tab,group,kept)=>{
    // Choices a converted project always holds: Shape keys has no default (a model with shape keys is converted
    // with one chosen), and an inspection writes Keep existing physics bones and the breast and butt switches.
    const moving=kept?{preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:['hair_root'],breast_motion:false,butt_motion:false}:{preserve_physics_bones:false};
    await reopened(richer,{...inUse,preparation_options:{...inUse.preparation_options,shape_key_mode:'basis_static',...moving}} as Project);
    const open=()=>{
      const place=within(screen.getByRole('tablist',{name:'Preparation review sections'})).getByRole('tab',{name:new RegExp(`^${tab}`)});
      fireEvent.click(place);
      const chip=group?within(screen.getByRole('tablist',{name:'Fit groups'})).getByRole('tab',{name:new RegExp(`^${group}`)}):place;
      fireEvent.click(chip);
      return document.getElementById(chip.getAttribute('aria-controls')!)!;
    };
    const nameOf=(el:Element)=>el.getAttribute('aria-label')||(el.id&&document.querySelector(`label[for="${el.id}"]`)?.textContent)||el.closest('label')?.textContent||document.getElementById(el.getAttribute('aria-labelledby')??'')?.textContent||'';
    const enabled=(el:Element)=>!(el as HTMLInputElement).disabled;
    const find=(role:string,name:string)=>within(open()).queryAllByRole(role).find(el=>nameOf(el)===name) as HTMLInputElement&HTMLSelectElement|undefined;
    const listed=(role:string)=>within(open()).queryAllByRole(role).filter(enabled).map(nameOf).filter(name=>kept||!oneWay.test(name));
    const tried:string[]=[];
    const roundTrip=async(label:string,change:()=>void,back:()=>void)=>{
      await act(async()=>{change();});
      if(!screen.queryByText('Ready to prepare'))return;
      await act(async()=>{back();});
      expect(screen.queryByText('Your prepared model is in use'),label).not.toBeNull();
      tried.push(label);
    };
    for(const name of listed('checkbox'))await roundTrip(name,()=>fireEvent.click(find('checkbox',name)!),()=>fireEvent.click(find('checkbox',name)!));
    for(const name of listed('radiogroup')){
      const radios=()=>{const all=within(find('radiogroup',name)!).getAllByRole('radio') as HTMLInputElement[];return all.filter(radio=>radio.name===all[0].name);};
      const was=radios().find(radio=>radio.checked)?.value;
      if(was===undefined)continue;
      for(const other of radios().filter(radio=>!radio.checked&&!radio.disabled).map(radio=>radio.value))
        await roundTrip(`${name}: ${other}`,()=>fireEvent.click(radios().find(radio=>radio.value===other)!),()=>fireEvent.click(radios().find(radio=>radio.value===was)!));
    }
    for(const name of listed('combobox')){
      const was=find('combobox',name)!.value,other=[...find('combobox',name)!.options].find(option=>option.value!==was&&!option.disabled)?.value;
      if(other!==undefined)await roundTrip(`${name}: ${other}`,()=>fireEvent.change(find('combobox',name)!,{target:{value:other}}),()=>fireEvent.change(find('combobox',name)!,{target:{value:was}}));
    }
    for(const name of listed('spinbutton')){
      const was=find('spinbutton',name)!.value,other=String(Number(was)-1);
      await roundTrip(`${name}: ${other}`,()=>{fireEvent.change(find('spinbutton',name)!,{target:{value:other}});fireEvent.blur(find('spinbutton',name)!);},()=>{fireEvent.change(find('spinbutton',name)!,{target:{value:was}});fireEvent.blur(find('spinbutton',name)!);});
    }
    expect(tried,`${tab} ${group}`).toEqual(roundTrips[`${tab} ${group??''}${kept?' kept':''}`]);
  });
  it('is shown again when breast bones, never chosen before, are switched on and off',async()=>{
    await reopened(richer,{...inUse,preparation_options:{...inUse.preparation_options,shape_key_mode:'basis_static',preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:['hair_root']}} as Project);
    fireEvent.click(within(screen.getByRole('tablist',{name:'Preparation review sections'})).getByRole('tab',{name:/^Moving parts/}));
    const box=()=>screen.getByRole('checkbox',{name:'Keep or add breast bones (for breast motion)'});
    fireEvent.click(box());expect(box()).toBeChecked();expect(screen.getByText('Ready to prepare')).toBeVisible();
    fireEvent.click(box());expect(box()).not.toBeChecked();expect(screen.getByText('Your prepared model is in use')).toBeVisible();
  });
  // Feet on the floor never chosen: the conversion used the default way, while the saved-model check before a
  // preview or a build reads the choice as stored (Line up the ankles when none). In use only where both agree.
  // (The table above starts with the legs placed by the pelvis bone, where the default is Line up the ankles.)
  async function feet(legs?:string){
    await reopened(analysis,legs?{...inUse,preparation_options:{...inUse.preparation_options,fit_leg_joints:legs}} as Project:inUse);
    fireEvent.click(within(screen.getByRole('tablist',{name:'Fit groups'})).getByRole('tab',{name:/^Feet/}));
  }
  const floorTo=(value:string)=>act(()=>{choose('Feet on the floor',value);});
  it('is in use again when Line up the ankles, the default never chosen, is chosen back by hand',async()=>{
    await feet();
    expect(radios('Feet on the floor').find(radio=>radio.checked)?.value).toBe('ankles');
    floorTo('legs');
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    floorTo('ankles');
    expect(screen.getByText('Your prepared model is in use')).toBeVisible();
  });
  it('is not in use when Shorten the shins, the default never chosen, is chosen back by hand (the build would refuse), and Undo brings it back',async()=>{
    await feet('joints');
    expect(radios('Feet on the floor').find(radio=>radio.checked)?.value).toBe('shins');
    floorTo('ankles');
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    floorTo('shins');
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    expect(screen.queryByText('Your prepared model is in use')).toBeNull();
    undo();undo();
    expect(screen.getByText('Your prepared model is in use')).toBeVisible();
  });
  it('is not in use when Line up the ankles is chosen where Shorten the shins was the default',async()=>{
    await feet('joints');
    floorTo('ankles');
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    expect(screen.queryByText('Your prepared model is in use')).toBeNull();
  });
  it('is not brought back for another inspection of another file',async()=>{
    await reopened();
    fireEvent.click(hips());
    native.preparationInspect.mockResolvedValue({...analysis,source_sha256:'d'.repeat(64)});
    await check();
    undo();undo();
    expect(screen.queryByText('Your prepared model is in use')).toBeNull();
  });
});
