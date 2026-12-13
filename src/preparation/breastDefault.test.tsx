import { useState } from 'react';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { newBreastChoice, PreparationPage } from './PreparationPage';
import { breastBones, chestPairBones, WIDER_DETECTION } from './secondary-bones';
import type { Bone, PreparationAnalysis, PreparationOptions } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

// Settings → Breast motion for new models on Prepare model: a new model starts with Breast motion off, or on where the
// check finds a chest pair when the setting is on; a saved choice is never changed by a check.
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn(),previewSource:vi.fn(),preview:vi.fn(),cancel:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('./MappingViewport',()=>({default:()=><div data-testid="joint-view"/>}));
vi.mock('../preview/GltfViewport',()=>({default:()=><div data-testid="model-view"/>}));
vi.mock('./WeaponViewport',()=>({default:()=><div>gun viewport</div>}));

const plain={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const chest=plain.suggestions.source!.roles.chest!;
/** The same rig with a chest pair named Chest_L / Chest_R on the chest wall. */
const withPair=(()=>{
  const copy=JSON.parse(JSON.stringify(plain)) as PreparationAnalysis;
  const pair:Bone[]=[{name:'Chest_L',parent:chest,position:[0.08,-0.005,1.55]},{name:'Chest_R',parent:chest,position:[-0.08,-0.005,1.55]}];
  copy.analysis.bones=[...copy.analysis.bones,...pair];
  copy.analysis.weighted_bones=[...copy.analysis.weighted_bones,...pair.map(b=>b.name)];
  return copy;
})();
/** The same rig with a chest pair only the wider moving-part detection finds: two joints without skin on the chest
 * wall, each carrying three weighted bones. */
const withWiderPair=(()=>{
  const copy=JSON.parse(JSON.stringify(plain)) as PreparationAnalysis;
  const pads:Bone[]=[{name:'Pad_L',parent:chest,position:[0.07,-0.06,1.55]},{name:'Pad_R',parent:chest,position:[-0.07,-0.06,1.55]}];
  const carried:Bone[]=pads.flatMap(pad=>{const x=pad.position[0],s=Math.sign(x);return [
    {name:`${pad.name}_0`,parent:pad.name,position:[x-s*0.01,-0.1,1.54]},{name:`${pad.name}_1`,parent:pad.name,position:[x+s*0.02,-0.11,1.54]},{name:`${pad.name}_2`,parent:pad.name,position:[x+s*0.005,-0.1,1.57]}];});
  copy.analysis.bones=[...copy.analysis.bones,...pads,...carried];
  copy.analysis.weighted_bones=[...copy.analysis.weighted_bones,...carried.map(b=>b.name)];
  return copy;
})();
/** The same rig with a named pair Breast_L / Breast_R under a joint of its own (no body role, not on the torso's line):
 * the notices' chest-pair check finds it, the older breast check does not, and no rule makes it a moving part. */
const withJointPair=(()=>{
  const copy=JSON.parse(JSON.stringify(plain)) as PreparationAnalysis;
  const pair:Bone[]=[{name:'FrontJoint',parent:chest,position:[0,-0.05,1.55]},{name:'Breast_L',parent:'FrontJoint',position:[0.08,-0.06,1.55]},{name:'Breast_R',parent:'FrontJoint',position:[-0.08,-0.06,1.55]}];
  copy.analysis.bones=[...copy.analysis.bones,...pair];
  copy.analysis.weighted_bones=[...copy.analysis.weighted_bones,'Breast_L','Breast_R'];
  return copy;
})();
/** A project whose model is checked for the first time. */
const fresh={...projectFixture.cases[0].expected,original_model:plain.target_model,preparation_source:'',preparation_options:{},model_input_mode:'rigged_humanoid'} as unknown as Project;
/** A project checked before with another model file, without a breast motion choice (saved before the choice existed). */
const otherFile={...fresh,preparation_source:'C:\\earlier.blend',preparation_options:{fit_mode:'match_target'}} as unknown as Project;
/** A project checked before with this model file. */
const sameFile=(options:PreparationOptions)=>({...fresh,preparation_source:plain.source_original,preparation_options:options}) as unknown as Project;

let current:Project=fresh;
function Harness({start,on}:{start:Project;on:boolean}){
  const[project,setProject]=useState(start);current=project;
  return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>{try{await task();}catch{/* shown by App */}}} defaultBreastMotion={on}/>;
}
const pick=(path='C:\\source.blend')=>act(()=>{window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:path}));});
async function check(){if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
const options=()=>current.preparation_options as PreparationOptions;
const pairKept=()=>['Chest_L','Chest_R'].filter(root=>(options().physics_roots??[]).includes(root));
async function checked(start:Project,on:boolean,rig:PreparationAnalysis,file?:string){
  native.preparationInspect.mockResolvedValue(rig);native.preparationSuggest.mockResolvedValue(rig.suggestions);
  render(<Harness start={start} on={on}/>);if(file)pick(file);await check();
}
beforeEach(()=>{cleanup();vi.clearAllMocks();current=fresh;native.preparationReview.mockResolvedValue([]);
  native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));});

describe('Breast motion for new models',()=>{
  it('off (the default): a new project starts with Breast motion off and its chest pair follows the chest',async()=>{
    await checked(fresh,false,withPair,'C:\\source.blend');
    expect(options().breast_motion).toBe(false);
    expect(pairKept()).toEqual([]);
    expect(Object.keys(options().physics_kinds??{})).not.toContain('Chest_L');
    fireEvent.click(screen.getByRole('tab',{name:/Moving parts/}));
    expect(screen.getByLabelText('Keep or add breast bones (for breast motion)')).not.toBeChecked();
    expect(screen.getByText('Chest pair found')).toHaveClass('chest-pair-notice','found');
  });
  it('on: a new project where the check finds a chest pair starts with Breast motion on, the pair kept as breasts',async()=>{
    await checked(fresh,true,withPair,'C:\\source.blend');
    expect(options().breast_motion).toBe(true);
    expect(pairKept()).toEqual(['Chest_L','Chest_R']);
    expect(options().physics_kinds).toMatchObject({Chest_L:'breast',Chest_R:'breast'});
    expect(native.preparationInspect).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole('tab',{name:/Moving parts/}));
    expect(screen.getByLabelText('Keep or add breast bones (for breast motion)')).toBeChecked();
    expect(screen.getByText('Chest pair found')).toHaveClass('found');
  });
  it('on: decides by the chest pair the notices report, so a pair they show as found gets Breast motion on',async()=>{
    const roles=withJointPair.suggestions.source!.roles;
    expect(chestPairBones(withJointPair.analysis.bones,withJointPair.analysis.weighted_bones,roles)).toEqual(['Breast_L','Breast_R']);
    expect(breastBones(withJointPair.analysis.bones,withJointPair.analysis.weighted_bones,roles)).toEqual([]);
    await checked(fresh,true,withJointPair,'C:\\source.blend');
    expect(options().breast_motion).toBe(true);
    fireEvent.click(screen.getByRole('tab',{name:/Moving parts/}));
    expect(screen.getByText('Chest pair found')).toHaveClass('found');
    // No rule moves this pair, so the hint does not say it is kept.
    expect(screen.queryByText(/Kept: \d+ breast bone/)).toBeNull();
    expect(screen.getByText('The chest pair that was found is not a part that can move, so Breast motion changes nothing for this model.')).toBeVisible();
  });
  it('either way: a new project where the check finds no chest pair starts off and shows the red notice',async()=>{
    for(const on of [false,true]){
      cleanup();
      await checked(fresh,on,plain,'C:\\source.blend');
      expect(options().breast_motion).toBe(false);
      expect(native.preparationInspect).toHaveBeenCalledTimes(1);native.preparationInspect.mockClear();
      fireEvent.click(screen.getByRole('tab',{name:/Moving parts/}));
      expect(screen.getByText('No chest pair found')).toHaveClass('chest-pair-notice','none');
      expect(screen.queryByText('Chest pair found')).toBeNull();
    }
  });
  it('takes the setting for another model file in a project that never had the choice',async()=>{
    await checked(otherFile,false,withPair,'C:\\source.blend');
    expect(options().breast_motion).toBe(false);expect(pairKept()).toEqual([]);
    cleanup();
    await checked(otherFile,true,withPair,'C:\\source.blend');
    expect(options().breast_motion).toBe(true);expect(pairKept()).toEqual(['Chest_L','Chest_R']);
  });
  it('never changes a saved choice, on or off, with either setting, for the same or another model file',async()=>{
    for(const saved of [true,false])for(const on of [false,true])for(const start of [sameFile({breast_motion:saved}),{...otherFile,preparation_options:{breast_motion:saved}} as unknown as Project]){
      cleanup();
      await checked(start,on,withPair,start.preparation_source==='C:\\earlier.blend'?'C:\\source.blend':undefined);
      expect(options().breast_motion).toBe(saved);
    }
  });
  it('leaves a project checked before with this model file as it was: no choice is written, whatever the setting',async()=>{
    for(const on of [false,true]){
      cleanup();
      await checked(sameFile({fit_mode:'match_target'}),on,withPair);
      expect(options().breast_motion).toBeUndefined();
      expect(Object.keys(options().physics_kinds??{})).not.toContain('Chest_L');
    }
  });
  it('with the wider moving-part detection on: a chest pair only it finds still starts off unless the setting is on',async()=>{
    expect(WIDER_DETECTION).toBe(true);
    const roles=withWiderPair.suggestions.source!.roles;
    expect(breastBones(withWiderPair.analysis.bones,withWiderPair.analysis.weighted_bones,roles,false)).toEqual([]);
    expect(breastBones(withWiderPair.analysis.bones,withWiderPair.analysis.weighted_bones,roles)).toEqual(expect.arrayContaining(['Pad_L','Pad_R']));
    const pads=()=>['Pad_L','Pad_R'].filter(root=>(options().physics_roots??[]).includes(root));
    for(const start of [fresh,otherFile]){
      cleanup();
      await checked(start,false,withWiderPair,'C:\\source.blend');
      expect(options().breast_motion).toBe(false);
      expect(pads()).toEqual([]);
      expect(Object.values(options().physics_kinds??{})).not.toContain('breast');
      cleanup();
      await checked(start,true,withWiderPair,'C:\\source.blend');
      expect(options().breast_motion).toBe(true);
      expect(options().physics_kinds).toMatchObject({Pad_L:'breast',Pad_R:'breast'});
    }
  });
  it('is decided only for a model new to the project without a saved choice, never for a gun project',()=>{
    expect(newBreastChoice(fresh,{},true)).toBe(true);
    expect(newBreastChoice(otherFile,{},false)).toBe(true);
    expect(newBreastChoice(otherFile,{},true)).toBe(false);
    expect(newBreastChoice(fresh,{breast_motion:false},false)).toBe(false);
    expect(newBreastChoice(fresh,{breast_motion:true},false)).toBe(false);
    expect(newBreastChoice({...fresh,model_input_mode:'weapon'} as Project,{},false)).toBe(false);
  });
});
