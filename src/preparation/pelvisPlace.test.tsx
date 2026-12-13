import { useState } from 'react';
import { fireEvent,render,screen,waitFor,within } from '@testing-library/react';
import { beforeEach,describe,expect,it,vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { heroHeight, kneeSuggestion, pelvisAway, pelvisSuggestion, PELVIS_AWAY_SHARE, shortLegsHero, shortLegsSuggestion } from './pelvisPlace';
import type { LegFitAudit } from './models';
import type { PreparationAnalysis, PreparationOptions, Vec3 } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));

const fixture={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const roles=fixture.suggestions.source!.roles;
const place=(analysis:PreparationAnalysis,role:keyof typeof roles)=>analysis.analysis.bones.find(b=>b.name===roles[role])!.position;
/** The fixture's rig with the pelvis bone moved straight back by `share` of the body height from the hip joints. */
function pelvisBack(share:number):PreparationAnalysis{
  const copy=JSON.parse(JSON.stringify(fixture)) as PreparationAnalysis;
  const left=place(copy,'thigh_L'),right=place(copy,'thigh_R');
  const height=place(copy,'head')[2]-Math.min(place(copy,'foot_L')[2],place(copy,'foot_R')[2]);
  const middle:Vec3=[(left[0]+right[0])/2,(left[1]+right[1])/2,(left[2]+right[2])/2];
  copy.analysis.bones.find(b=>b.name===roles.pelvis)!.position=[middle[0],middle[1]+share*height,middle[2]];
  return copy;
}
const rigged={model_input_mode:'rigged_humanoid'} as Project;
const preserve:PreparationOptions={source_roles:roles,fit_mode:'preserve_proportions'};

describe('A pelvis bone that sits behind the hips',()=>{
  it('is measured from the pelvis to the middle of the thigh joints, as a share of the body height',()=>{
    expect(pelvisAway(pelvisBack(0.08),preserve)).toBeCloseTo(0.08,9);
    expect(pelvisAway(pelvisBack(0.08),{...preserve,source_roles:Object.fromEntries(Object.entries(roles).filter(([role])=>role!=='thigh_R'))})).toBeNull();
  });
  it('is suggested only with Preserve source proportions and Leg joints unset or "pelvis", beyond the limit',()=>{
    const far=pelvisBack(0.094),near=pelvisBack(0.03);
    expect(pelvisSuggestion(far,rigged,preserve)).toBeCloseTo(0.094,9);
    expect(pelvisSuggestion(far,rigged,{...preserve,fit_leg_joints:'pelvis'})).toBeCloseTo(0.094,9);
    expect(pelvisSuggestion(pelvisBack(PELVIS_AWAY_SHARE+1e-4),rigged,preserve)).not.toBeNull();
    expect(pelvisSuggestion(near,rigged,preserve)).toBeNull();
    for(const choice of ['hips','joints','scaled','scaled_joints'] as const)expect(pelvisSuggestion(far,rigged,{...preserve,fit_leg_joints:choice})).toBeNull();
    expect(pelvisSuggestion(far,rigged,{...preserve,fit_mode:'match_target'})).toBeNull();
    expect(pelvisSuggestion(far,rigged,{source_roles:roles})).toBeNull();
    expect(pelvisSuggestion(far,{model_input_mode:'unrigged_humanoid'} as Project,preserve)).toBeNull();
    expect(pelvisSuggestion(null,rigged,preserve)).toBeNull();
  });
});

/** Hero joints: torso 30 (pelvis to head), arms 20 each, both legs `leg` long (thigh and shin halves). */
function hero(leg:number){
  const bones:[string,Vec3][]=[['pelvis',[0,0,40]],['head',[0,0,70]],['upperarm_L',[0,10,60]],['forearm_L',[0,20,60]],['hand_L',[0,30,60]],
    ['upperarm_R',[0,-10,60]],['forearm_R',[0,-20,60]],['hand_R',[0,-30,60]],
    ['thigh_L',[0,5,40]],['shin_L',[0,5,40-leg/2]],['foot_L',[0,5,40-leg]],['thigh_R',[0,-5,40]],['shin_R',[0,-5,40-leg/2]],['foot_R',[0,-5,40-leg]]];
  return {...fixture,target:bones.map(([name,position])=>({name,position}))} as unknown as PreparationAnalysis;
}
const heroRoles=Object.fromEntries(['pelvis','head','upperarm_L','forearm_L','hand_L','upperarm_R','forearm_R','hand_R','thigh_L','shin_L','foot_L','thigh_R','shin_R','foot_R'].map(r=>[r,r]));
const ownArms:PreparationOptions={...preserve,target_roles:heroRoles,fit_own_arms:true};
const riggedHero={model_input_mode:'rigged_humanoid',original_model:'models/heroes/test.vmdl',customization:{}} as unknown as Project;

describe('A hero with short legs and the model’s own arms',()=>{
  it('is measured as the fit measures it: both legs over the torso, below 1.45',()=>{
    expect(shortLegsHero(hero(38.4).target,heroRoles)).toBe(true);
    expect(shortLegsHero(hero(43.6).target,heroRoles)).toBe(false);
    const{foot_R:_,...withoutFoot}=heroRoles;
    expect(shortLegsHero(hero(38.4).target,withoutFoot)).toBe(false);
  });
  it('gets the Leg joints suggestion only with own arms, Leg joints and Feet never chosen',()=>{
    expect(shortLegsSuggestion(hero(38.4),riggedHero,ownArms)).toBe(true);
    // A hero with ordinary legs, the arms fitted to the hero, or a choice already made: nothing.
    expect(shortLegsSuggestion(hero(60),riggedHero,ownArms)).toBe(false);
    expect(shortLegsSuggestion(hero(38.4),riggedHero,{...ownArms,fit_own_arms:false})).toBe(false);
    expect(shortLegsSuggestion(hero(38.4),riggedHero,{...ownArms,fit_own_arms:undefined})).toBe(false);
    for(const choice of ['pelvis','hips','joints','scaled','scaled_joints'] as const)expect(shortLegsSuggestion(hero(38.4),riggedHero,{...ownArms,fit_leg_joints:choice})).toBe(false);
    expect(shortLegsSuggestion(hero(38.4),riggedHero,{...ownArms,fit_floor:'ankles'})).toBe(false);
    expect(shortLegsSuggestion(hero(38.4),riggedHero,{...ownArms,fit_mode:'match_target'})).toBe(false);
    expect(shortLegsSuggestion(hero(38.4),{...riggedHero,model_input_mode:'unrigged_humanoid'} as Project,ownArms)).toBe(false);
    expect(shortLegsSuggestion(null,riggedHero,ownArms)).toBe(false);
  });
  it('is not given for a hero whose arm is also extreme (the own arms are not made there)',()=>{
    const longArm=hero(38.4);(longArm.target as unknown as {name:string;position:Vec3}[]).find(b=>b.name==='hand_L')!.position=[0,45,60];
    expect(shortLegsSuggestion(longArm,riggedHero,ownArms)).toBe(false);
  });
});

describe('Knees the last conversion left far from the hero’s',()=>{
  // The hero of `hero(60)`: head joint at 70, ankle joints at -20.
  const tall=heroHeight(hero(60).target,heroRoles)!;
  const leg=(knee:number,extra:Partial<LegFitAudit>={}):LegFitAudit=>({policy:'leg-joint-fit-v1',mode:'pelvis',applied:true,body_scale:1,joint_offsets_inches:{knee_L:knee,knee_R:knee/2},...extra});
  const fitted:PreparationOptions={...preserve,target_roles:heroRoles};
  it('measures the hero from the head joint down to the lower ankle joint',()=>{
    expect(tall).toBeCloseTo(90,9);
    const{head:_,...withoutHead}=heroRoles;
    expect(heroHeight(hero(60).target,withoutHead)).toBeNull();
  });
  it('is suggested beyond the pelvis suggestion’s share of the hero’s height, from the farther knee',()=>{
    const over=(PELVIS_AWAY_SHARE+0.001)*tall,under=(PELVIS_AWAY_SHARE-0.001)*tall;
    expect(kneeSuggestion(hero(60),riggedHero,fitted,leg(over))).toEqual({inches:over,share:over/tall});
    expect(kneeSuggestion(hero(60),riggedHero,fitted,leg(under))).toBeNull();
    expect(kneeSuggestion(hero(60),riggedHero,{...fitted,fit_leg_joints:'pelvis'},leg(over))).not.toBeNull();
    expect(kneeSuggestion(hero(60),riggedHero,{...fitted,fit_leg_joints:'hips'},leg(over,{mode:'hips'}))).not.toBeNull();
  });
  it('is not suggested when the legs are already on the joints, the measurement is of another choice or not used, or outside Preserve source proportions',()=>{
    const far=leg(20);
    for(const choice of ['joints','scaled_joints'] as const)expect(kneeSuggestion(hero(60),riggedHero,{...fitted,fit_leg_joints:choice},leg(20,{mode:choice}))).toBeNull();
    expect(kneeSuggestion(hero(60),riggedHero,{...fitted,fit_leg_joints:'hips'},far)).toBeNull();
    expect(kneeSuggestion(hero(60),riggedHero,fitted,leg(20,{ignored_reason:'extreme hero'}))).toBeNull();
    expect(kneeSuggestion(hero(60),riggedHero,fitted,leg(20,{applied:false}))).toBeNull();
    expect(kneeSuggestion(hero(60),riggedHero,{...fitted,fit_mode:'match_target'},far)).toBeNull();
    expect(kneeSuggestion(hero(60),{...riggedHero,model_input_mode:'unrigged_humanoid'} as Project,fitted,far)).toBeNull();
    expect(kneeSuggestion(hero(60),riggedHero,{...fitted,target_roles:undefined},far)).toBeNull();
    expect(kneeSuggestion(null,riggedHero,fitted,far)).toBeNull();
    expect(kneeSuggestion(hero(60),riggedHero,fitted,null)).toBeNull();
    expect(kneeSuggestion(hero(60),riggedHero,fitted,leg(20,{joint_offsets_inches:{}}))).toBeNull();
  });
});

const initial={...projectFixture.cases[0].expected,original_model:fixture.target_model,preparation_source:fixture.source_original,preparation_options:{fit_mode:'preserve_proportions'},model_input_mode:'rigged_humanoid'} as unknown as Project;
const ownArmsProject={...initial,preparation_options:{fit_mode:'preserve_proportions',fit_own_arms:true}} as Project;
function Harness({start=initial}:{start?:Project}){const[project,setProject]=useState(start);return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/>;}
async function check(){if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
const SUGGESTION=/pelvis bone sits away from its hip joints/;
const SHORT_LEGS=/hero’s legs are much shorter than your model’s/;
beforeEach(()=>{vi.clearAllMocks();native.preparationSuggest.mockResolvedValue(fixture.suggestions);native.preparationReview.mockResolvedValue([]);
  native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));});

describe('The check results on Prepare model',()=>{
  it('suggest the Leg joints choice "joints" without counting it as a problem, and choose it on request',async()=>{
    native.preparationInspect.mockResolvedValue(pelvisBack(0.094));
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
    const results=await screen.findByRole('region',{name:'Review results'});
    expect(within(results).getByText('No problems found.')).toBeVisible();
    expect(within(results).getByText(SUGGESTION)).toHaveTextContent('(9.4% of its height)');
    expect(within(results).getByText(SUGGESTION)).toHaveTextContent('“Hip joints, and legs on the hero’s joints (no resizing)” puts the legs on the hero’s joints instead.');
    // Showing it writes nothing; the button chooses "joints" and opens Fit & review → Legs.
    expect(native.preparationConvert).not.toHaveBeenCalled();
    fireEvent.click(within(results).getByRole('button',{name:/Choose it in Fit & review → Legs/}));
    const joints=(within(screen.getByRole('radiogroup',{name:'Leg joints'})).getAllByRole('radio') as HTMLInputElement[]).find(radio=>radio.value==='joints')!;
    expect(joints).toBeChecked();
    expect(screen.queryByText(SUGGESTION)).toBeNull();
  });
  it('suggest "joints" for a hero with short legs when the model keeps its own arms, and choose it on request',async()=>{
    // The fixture's hero has short legs (legs 1.04 of its torso); the model keeps its own arms.
    native.preparationInspect.mockResolvedValue(pelvisBack(0.02));
    render(<Harness start={ownArmsProject}/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
    const results=await screen.findByRole('region',{name:'Review results'});
    expect(within(results).getByText('No problems found.')).toBeVisible();
    expect(within(results).getByText(SHORT_LEGS)).toHaveTextContent('“Hip joints, and legs on the hero’s joints (no resizing)” keeps the knees on the hero’s joints and shortens the shins instead.');
    expect(native.preparationConvert).not.toHaveBeenCalled();
    fireEvent.click(within(results).getByRole('button',{name:/Choose it in Fit & review → Legs/}));
    const joints=(within(screen.getByRole('radiogroup',{name:'Leg joints'})).getAllByRole('radio') as HTMLInputElement[]).find(radio=>radio.value==='joints')!;
    expect(joints).toBeChecked();
    // Feet on the floor stays unchosen, so its default with the legs on the joints applies: Shorten the shins.
    fireEvent.click(within(screen.getByRole('tablist',{name:'Fit groups'})).getByRole('tab',{name:/Feet/}));
    const shins=(within(screen.getByRole('radiogroup',{name:'Feet on the floor'})).getAllByRole('radio') as HTMLInputElement[]).find(radio=>radio.value==='shins')!;
    expect(shins).toBeChecked();
    expect(screen.queryByText(SHORT_LEGS)).toBeNull();
  });
  it('choosing the suggestion checks again: an item still to fix stays listed and the bar still asks for it',async()=>{
    native.preparationInspect.mockResolvedValue(pelvisBack(0.02));
    native.preparationReview.mockResolvedValue([{tab:'shape keys',message:'This source has 9 shape keys.'}]);
    render(<Harness start={ownArmsProject}/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
    const results=await screen.findByRole('region',{name:'Review results'});
    expect(within(results).getByText('This source has 9 shape keys.')).toBeVisible();
    expect(screen.getByText('Something needs your choice')).toBeVisible();
    const checks=native.preparationReview.mock.calls.length;
    fireEvent.click(within(results).getByRole('button',{name:/Choose it in Fit & review → Legs/}));
    await waitFor(()=>expect(native.preparationReview.mock.calls.length).toBe(checks+1));
    expect((native.preparationReview.mock.calls.at(-1)![2] as PreparationOptions).fit_leg_joints).toBe('joints');
    const again=await screen.findByRole('region',{name:'Review results'});
    expect(within(again).getByText('This source has 9 shape keys.')).toBeVisible();
    expect(screen.getByText('Something needs your choice')).toBeVisible();
    expect(screen.queryByText('Ready to prepare')).toBeNull();
    expect(screen.queryByText(SHORT_LEGS)).toBeNull();
  });
  it('say nothing about short legs when the arms are fitted to the hero',async()=>{
    native.preparationInspect.mockResolvedValue(pelvisBack(0.02));
    render(<Harness start={{...initial,preparation_options:{fit_mode:'preserve_proportions',fit_own_arms:false}} as Project}/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
    await screen.findByRole('region',{name:'Review results'});
    expect(screen.queryByText(SHORT_LEGS)).toBeNull();
  });
  it('say nothing when the pelvis bone sits by the hips',async()=>{
    native.preparationInspect.mockResolvedValue(pelvisBack(0.02));
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
    const results=await screen.findByRole('region',{name:'Review results'});
    expect(within(results).getByText('No problems found.')).toBeVisible();
    expect(screen.queryByText(SUGGESTION)).toBeNull();
  });
});
