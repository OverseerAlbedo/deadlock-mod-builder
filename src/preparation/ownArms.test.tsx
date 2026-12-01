import { useState } from 'react';
import { fireEvent,render,screen,within } from '@testing-library/react';
import { beforeEach,describe,expect,it,vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { FitPanel } from './panels/FitPanel';
import { FLOOR_CHOICES,ownArmsExtremeHero,type PreparationAnalysis,type PreparationOptions,type PreparedBone,type Vec3 } from './models';
import { changesSince } from '../build/changes';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
// The made-up hero of the fixture has very short legs (an extreme hero for the own arms); the page
// tests use it with a shorter torso (head 0.59 above the pelvis), which gives ordinary proportions.
const page={...analysis,target:analysis.target.map(bone=>bone.name==='head'?{...bone,position:[0,0,1.59] as Vec3}:bone)} as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,preparation_options:{fit_mode:'match_target'},model_input_mode:'rigged_humanoid'} as unknown as Project;
const output={dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:analysis.target_model,warnings:[]};
function Harness(){const[project,setProject]=useState(initial);return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/>;}
const openPanel=(name:string)=>fireEvent.click(screen.getByRole('tab',{name:new RegExp(name)}));
const openGroup=(name:string)=>fireEvent.click(screen.getByRole('tab',{name:new RegExp(`^${name}`)}));
const radios=()=>within(screen.getByRole('radiogroup',{name:'Model fitting'})).getAllByRole('radio') as HTMLInputElement[];
const choose=(value:string)=>fireEvent.click(radios().find(radio=>radio.value===value)!);
async function check(){if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
const card='Preserve source proportions, own arms (new)';
const arms='Align arms to hero joints (recommended)',fingers='Put finger joints on the hero’s (recommended)';
async function prepared(){fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');return native.preparationConvert.mock.calls.at(-1)![2] as PreparationOptions;}
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(page);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});

describe('Model fitting → Preserve source proportions, own arms',()=>{
  it('is the third card, never the default, and writes the fit and the own arms in one choice',async()=>{
    render(<Harness/>);await check();openPanel('Fit & review');openGroup('Proportions');
    expect(radios().map(radio=>radio.value)).toEqual(['match_target','preserve_proportions','own_arms']);
    const third=radios()[2].closest('label')!;
    expect(third).toHaveTextContent(card);
    expect(third).toHaveTextContent('The hands follow the hero’s hands');
    expect(within(third).queryByText('default')).toBeNull();
    choose('own_arms');
    expect(radios()[2]).toBeChecked();
    expect(screen.getByRole('tab',{name:/^Proportions/})).toHaveTextContent('Preserve source, own arms');
    const sent=await prepared();
    expect(sent).toMatchObject({fit_mode:'preserve_proportions',fit_own_arms:true});
  });
  it('stays chosen when the model is checked again, as the fit does',async()=>{
    function Saved(){const[project,setProject]=useState({...initial,preparation_options:{fit_mode:'preserve_proportions',fit_own_arms:true}} as unknown as Project);return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/>;}
    render(<Saved/>);await check();openPanel('Fit & review');openGroup('Proportions');
    expect(radios()[2]).toBeChecked();
    expect(await prepared()).toMatchObject({fit_mode:'preserve_proportions',fit_own_arms:true});
  });
  it('is removed, not turned off, by choosing either other card',async()=>{
    render(<Harness/>);await check();openPanel('Fit & review');openGroup('Proportions');
    choose('own_arms');choose('preserve_proportions');
    expect(radios()[1]).toBeChecked();
    expect(screen.getByRole('tab',{name:/^Proportions/})).toHaveTextContent(/Preserve source$/);
    let sent=await prepared();
    expect(sent).toMatchObject({fit_mode:'preserve_proportions'});
    expect(sent).not.toHaveProperty('fit_own_arms');
    choose('own_arms');choose('match_target');
    sent=await prepared();
    expect(sent).toMatchObject({fit_mode:'match_target'});
    expect(sent).not.toHaveProperty('fit_own_arms');
  });
  it('shows the arm and finger joint ticks as not used, keeping their saved values',async()=>{
    render(<Harness/>);await check();openPanel('Fit & review');
    openGroup('Proportions');choose('preserve_proportions');openGroup('Arms & hands');
    // A saved choice: arms aligned, finger joints off.
    fireEvent.click(screen.getByLabelText(fingers));
    openGroup('Proportions');choose('own_arms');openGroup('Arms & hands');
    expect(screen.getByLabelText(arms)).toBeDisabled();
    expect(screen.getByLabelText(arms)).toBeChecked();
    expect(screen.getByLabelText(fingers)).toBeDisabled();
    expect(screen.getByLabelText(fingers)).not.toBeChecked();
    expect(screen.getByText('Not used with own arms: your model keeps its own arm lengths.')).toBeVisible();
    expect(screen.getByText('Not used with own arms: your model keeps its own finger joints, and they bend as the hero’s do.')).toBeVisible();
    // Nothing is written for them.
    let sent=await prepared();
    expect(sent).toMatchObject({fit_own_arms:true,fit_finger_joints:false});
    expect(sent).not.toHaveProperty('fit_arm_joints');
    // Back to Preserve source proportions: both work again with the saved values.
    openGroup('Proportions');choose('preserve_proportions');openGroup('Arms & hands');
    expect(screen.getByLabelText(arms)).toBeEnabled();
    expect(screen.getByLabelText(fingers)).toBeEnabled();
    expect(screen.getByLabelText(fingers)).not.toBeChecked();
    expect(screen.queryByText(/Not used with own arms/)).toBeNull();
    sent=await prepared();
    expect(sent).toMatchObject({fit_finger_joints:false});
  });
});

/** The made-up hero joints of the Rust test (`own_arms.rs`): torso 20 in, arms and legs of the given lengths. */
function joints(arm:number,leg:number):{name:string;position:Vec3}[]{
  const out:{name:string;position:Vec3}[]=[{name:'pelvis',position:[0,0,40]},{name:'head',position:[0,0,60]}];
  for(const [s,y] of [['L',5],['R',-5]] as const){
    out.push({name:`upper_${s}`,position:[0,y,55]},{name:`lower_${s}`,position:[0,y*(1+arm/5),55]},{name:`hand_${s}`,position:[0,y*(1+2*arm/5),55]});
    out.push({name:`thigh_${s}`,position:[0,y/2,40]},{name:`shin_${s}`,position:[0,y/2,40-leg]},{name:`foot_${s}`,position:[0,y/2,40-2*leg]});
  }
  return out;
}
const roles:Record<string,string>={pelvis:'pelvis',head:'head'};
for(const s of ['L','R'])for(const [role,bone] of [['upperarm','upper'],['forearm','lower'],['hand','hand'],['thigh','thigh'],['shin','shin'],['foot','foot']])roles[`${role}_${s}`]=`${bone}_${s}`;

describe('The own arms on the page before converting',()=>{
  it('knows a hero with extreme proportions as Rust does',()=>{
    expect(ownArmsExtremeHero(joints(9,16),roles)).toBe(false);
    expect(ownArmsExtremeHero(joints(9,12),roles)).toBe(true);
    expect(ownArmsExtremeHero(joints(11,16),roles)).toBe(true);
    const {head:_,...without}=roles;
    expect(ownArmsExtremeHero(joints(9,12),without)).toBe(false);
  });
  const noop=()=>undefined,later=async()=>undefined;
  const props={hero:'Hero',weaponOnly:false,busy:false,floorChoices:FLOOR_CHOICES,setFloorReset:noop,legsOnJoints:false,floorConflict:false,floorReset:false,preserving:true,legJoints:'pelvis' as const,changeLegJoints:noop,legMeasured:null,expert:false,followingCount:0,reviewed:false,savePreset:later,savedPreset:'',presetKey:'',review:later,prepareModel:later,group:'proportions' as const,setGroup:noop};
  it('does not offer the card for a model without a skeleton or a hero with extreme proportions, and says why',()=>{
    const changeOptions=vi.fn();
    const {unmount}=render(<FitPanel {...props} changeOptions={changeOptions} analysis={analysis} result={null} options={{fit_mode:'preserve_proportions'}} project={{...initial,model_input_mode:'unrigged_humanoid'} as Project}/>);
    expect(radios()[2]).toBeDisabled();
    expect(radios()[0]).toBeEnabled();
    expect(screen.getByText('Needs a model with its own skeleton.')).toBeVisible();
    unmount();
    const extreme={...analysis,target:joints(9,12) as unknown as PreparedBone[]} as PreparationAnalysis;
    render(<FitPanel {...props} changeOptions={changeOptions} analysis={extreme} result={null} options={{fit_mode:'preserve_proportions',target_roles:roles}} project={initial}/>);
    expect(radios()[2]).toBeDisabled();
    expect(screen.getByText('Not available for Hero yet: this hero has unusual proportions.')).toBeVisible();
    fireEvent.click(radios()[2]);
    expect(changeOptions).not.toHaveBeenCalled();
  });
  it('says so when a saved choice can no longer be used, and keeps the other cards open',()=>{
    render(<FitPanel {...props} changeOptions={vi.fn()} analysis={analysis} result={null} options={{fit_mode:'preserve_proportions',fit_own_arms:true}} project={{...initial,model_input_mode:'unrigged_humanoid'} as Project}/>);
    expect(radios()[2]).toBeChecked();
    expect(screen.getByRole('alert')).toHaveTextContent('Needs a model with its own skeleton. Choose another Model fitting card.');
    expect(radios()[1]).toBeEnabled();
  });
  it('tells what the last conversion made',()=>{
    const result={...output,own_arms:{shoulders_inches:10.3,hero_shoulders_inches:14.2,parts_on_arms:8}};
    const {unmount}=render(<FitPanel {...props} changeOptions={vi.fn()} analysis={analysis} result={result} options={{fit_mode:'preserve_proportions',fit_own_arms:true}} project={initial}/>);
    expect(screen.getByRole('status',{name:'Own arms made'})).toHaveTextContent('This conversion: your model’s shoulders are 10.3 in apart (14.2 in on the hero), and its own arms follow the hero’s hands. 8 moving parts hang from them.');
    unmount();
    // Not shown once another card is chosen (the result is then from another choice).
    render(<FitPanel {...props} changeOptions={vi.fn()} analysis={analysis} result={result} options={{fit_mode:'preserve_proportions'}} project={initial}/>);
    expect(screen.queryByRole('status',{name:'Own arms made'})).toBeNull();
  });
  it('is one Model fitting change in the undo and changes wording',()=>{
    const before={...initial,preparation_options:{fit_mode:'match_target'}} as unknown as Project;
    const after={...initial,preparation_options:{fit_mode:'preserve_proportions',fit_own_arms:true}} as unknown as Project;
    expect(changesSince(before,after)).toEqual(['Model fitting']);
  });
});
