import { useState } from 'react';
import { act,cleanup,fireEvent,render,screen,waitFor,within } from '@testing-library/react';
import { afterEach,beforeEach,describe,expect,it,vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import type { Bone, PreparationAnalysis, PreparationOptions } from './models';
import type { Project } from '../models';
import { MIRROR_KEY, setLanguage } from '../i18n';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));

const base={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const chest=base.suggestions.source!.roles.chest!;
/** A rig whose breast bones are named Chest_L / Chest_R and sit on the chest wall; `added`: the inspection also added
 * the app's own breast bones under the breasts (what a project prepared with them inspects to). */
function inspection(added:boolean):PreparationAnalysis{
  const copy=JSON.parse(JSON.stringify(base)) as PreparationAnalysis;
  const extra:Bone[]=[{name:'Chest_L',parent:chest,position:[0.08,-0.005,1.55]},{name:'Chest_R',parent:chest,position:[-0.08,-0.005,1.55]}];
  if(added)extra.push({name:'DMB_Breast_L',parent:chest,position:[0.07,-0.06,1.45]},{name:'DMB_Breast_R',parent:chest,position:[-0.07,-0.06,1.45]});
  copy.analysis.bones=[...copy.analysis.bones,...extra];
  copy.analysis.weighted_bones=[...copy.analysis.weighted_bones,...extra.map(b=>b.name)];
  if(added)copy.breast_generation={chest} as PreparationAnalysis['breast_generation'];
  return copy;
}
const saved:PreparationOptions={fit_mode:'preserve_proportions',breast_motion:true,preserve_physics_bones:true,automatic_secondary_motion:true,
  physics_roots:['DMB_Breast_L','DMB_Breast_R'],physics_offered:['DMB_Breast_L','DMB_Breast_R'],mapping:{DMB_Breast_L:'spine_3',DMB_Breast_R:'spine_3'}};
const initial={...projectFixture.cases[0].expected,original_model:base.target_model,preparation_source:base.source_original,preparation_options:saved,model_input_mode:'rigged_humanoid',
  customization:{...projectFixture.cases[0].expected.customization,secondary_motion:{enabled:true,preset:'automatic',profiles:{DMB_Breast_L:'soft',DMB_Breast_R:'soft'}}}} as unknown as Project;
let current:Project=initial;const writes=vi.fn();
function Harness({start=initial}:{start?:Project}){const[project,setProject]=useState(start);current=project;return <PreparationPage project={project} update={next=>{writes(next);setProject(next);}} busy={false} operate={async(_,task)=>task()}/>;}
async function check(){if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
const SUGGESTION=/Your model has breast bones of its own: Chest_L, Chest_R/;
beforeEach(()=>{vi.clearAllMocks();current=initial;native.preparationSuggest.mockResolvedValue(base.suggestions);native.preparationReview.mockResolvedValue([]);
  native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));});

describe('A project that uses the added breast bones on a model with its own',()=>{
  it('is suggested the own pair without a problem and without any change, and switches in one write',async()=>{
    native.preparationInspect.mockResolvedValueOnce(inspection(true)).mockResolvedValue(inspection(false));
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
    const results=await screen.findByRole('region',{name:'Review results'});
    expect(within(results).getByText('No problems found.')).toBeVisible();
    expect(within(results).getByText(SUGGESTION)).toBeVisible();
    // Checking changed nothing of the breast choices: the added bones stay kept.
    const kept=current.preparation_options as PreparationOptions;
    expect(kept.physics_roots).toEqual(['DMB_Breast_L','DMB_Breast_R']);
    expect(kept.physics_kinds?.Chest_L).toBeUndefined();
    writes.mockClear();
    fireEvent.click(within(results).getByRole('button',{name:'Use my model’s breast bones'}));
    expect(writes).toHaveBeenCalledTimes(1);
    const switched=current.preparation_options as PreparationOptions;
    expect(switched.physics_roots).toEqual(['Chest_L','Chest_R']);
    expect(switched.physics_kinds).toMatchObject({Chest_L:'breast',Chest_R:'breast'});
    expect(Object.keys(switched.mapping??{})).not.toContain('DMB_Breast_L');
    expect(current.customization.secondary_motion?.profiles).toEqual({Chest_L:'soft',Chest_R:'soft'});
    expect(screen.queryByText(SUGGESTION)).toBeNull();
    // The check list stays and says the choices changed.
    expect(within(screen.getByRole('region',{name:'Review results'})).getByText('Choices changed. Check again.')).toBeVisible();
    expect(native.preparationInspect).toHaveBeenCalledTimes(1);
    // The next check inspects the source again (no bones are added now) before it checks.
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
    await waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledTimes(2));
    await screen.findByRole('region',{name:'Review results'});
    expect(screen.queryByText(SUGGESTION)).toBeNull();
    expect((current.preparation_options as PreparationOptions).physics_roots).toEqual(['Chest_L','Chest_R']);
  });
  it('is not suggested anything once it uses the own pair, or on a model without one',async()=>{
    native.preparationInspect.mockResolvedValue(inspection(false));
    const own={...initial,preparation_options:{...saved,physics_roots:['Chest_L','Chest_R'],physics_offered:['Chest_L','Chest_R'],physics_kinds:{Chest_L:'breast',Chest_R:'breast'},mapping:{}}} as unknown as Project;
    const {unmount}=render(<Harness start={own}/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
    await screen.findByRole('region',{name:'Review results'});
    expect(screen.queryByText(SUGGESTION)).toBeNull();
    unmount();
    // Added bones on a rig whose own pair sits behind the chest bone: not breasts, nothing to suggest.
    const behind=inspection(true);
    for(const bone of behind.analysis.bones)if(bone.name.startsWith('Chest_'))bone.position=[bone.position[0],0.03,bone.position[2]];
    native.preparationInspect.mockResolvedValue(behind);
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
    await screen.findByRole('region',{name:'Review results'});
    expect(screen.queryByText(SUGGESTION)).toBeNull();
  });
});
describe('The own breast bones suggestion in Chinese',()=>{
  afterEach(async()=>{cleanup();await act(()=>setLanguage('en'));localStorage.removeItem(MIRROR_KEY);});
  it('names the bones with the Chinese list mark, and with ", " in English',async()=>{
    native.preparationInspect.mockResolvedValue(inspection(true));
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
    const results=await screen.findByRole('region',{name:'Review results'});
    expect(within(results).getByText(SUGGESTION)).toBeVisible();
    await act(()=>setLanguage('zh-CN'));
    expect(within(results).getByText(/Chest_L、Chest_R/)).toBeVisible();
    expect(within(results).queryByText(/Chest_L, Chest_R/)).toBeNull();
  });
});
