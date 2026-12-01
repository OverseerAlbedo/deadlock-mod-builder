import { useState } from 'react';
import { fireEvent,render,screen,within } from '@testing-library/react';
import { beforeEach,describe,expect,it,vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { pelvisAway, pelvisSuggestion, PELVIS_AWAY_SHARE } from './pelvisPlace';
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

const initial={...projectFixture.cases[0].expected,original_model:fixture.target_model,preparation_source:fixture.source_original,preparation_options:{fit_mode:'preserve_proportions'},model_input_mode:'rigged_humanoid'} as unknown as Project;
function Harness(){const[project,setProject]=useState(initial);return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/>;}
async function check(){if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
const SUGGESTION=/pelvis bone sits away from its hip joints/;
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
  it('say nothing when the pelvis bone sits by the hips',async()=>{
    native.preparationInspect.mockResolvedValue(pelvisBack(0.02));
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
    const results=await screen.findByRole('region',{name:'Review results'});
    expect(within(results).getByText('No problems found.')).toBeVisible();
    expect(screen.queryByText(SUGGESTION)).toBeNull();
  });
});
