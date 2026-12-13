import { useState } from 'react';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { newHipChoice, PreparationPage } from './PreparationPage';
import type { PreparationAnalysis, PreparationOptions } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

// Smoother hips for a new model: a model new to its project starts with the three hip fixes ticked; a project saved
// before keeps what it has (none stored is off); an unticked box is stored as false and stays unticked.
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn(),previewSource:vi.fn(),preview:vi.fn(),cancel:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('./MappingViewport',()=>({default:()=><div data-testid="joint-view"/>}));
vi.mock('../preview/GltfViewport',()=>({default:()=><div data-testid="model-view"/>}));
vi.mock('./WeaponViewport',()=>({default:()=><div>gun viewport</div>}));

const rigged={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
/** The same file read as a model without a skeleton of its own. */
const unrigged={...rigged,analysis:{...rigged.analysis,suggested_mode:'unrigged_humanoid'}} as unknown as PreparationAnalysis;
const KEYS=['fit_hip_helpers','fit_hip_blend','fit_hip_push'] as const;
/** A project whose model is checked for the first time. */
const fresh={...projectFixture.cases[0].expected,original_model:rigged.target_model,preparation_source:'',preparation_options:{},model_input_mode:'rigged_humanoid'} as unknown as Project;
/** A project checked before with another model file, saved before Smoother hips was ticked for a new model. */
const otherFile={...fresh,preparation_source:'C:\\earlier.blend',preparation_options:{fit_mode:'match_target'}} as unknown as Project;
/** A project checked before with this model file. */
const sameFile=(options:PreparationOptions)=>({...fresh,preparation_source:rigged.source_original,preparation_options:options}) as unknown as Project;

let current:Project=fresh;
function Harness({start}:{start:Project}){
  const[project,setProject]=useState(start);current=project;
  return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>{try{await task();}catch{/* shown by App */}}}/>;
}
const pick=(path='C:\\source.blend')=>act(()=>{window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:path}));});
async function check(){if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
async function checked(start:Project,file?:string,model=rigged){
  native.preparationInspect.mockResolvedValue(model);native.preparationSuggest.mockResolvedValue(model.suggestions);
  render(<Harness start={start}/>);if(file)pick(file);await check();
}
const hips=()=>KEYS.map(key=>(current.preparation_options as PreparationOptions)[key]);
function openLegs(){fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));fireEvent.click(screen.getByRole('tab',{name:/^Legs/}));}
const main=()=>screen.getByRole('checkbox',{name:/Smoother hips when a thigh rises high/}) as HTMLInputElement;
const ADVICE='Recommended: tick Smoother hips, then prepare the model again.';
beforeEach(()=>{cleanup();vi.clearAllMocks();current=fresh;native.preparationReview.mockResolvedValue([]);
  native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));});

describe('Smoother hips for a new model',()=>{
  it('a model checked for the first time in a project starts with all three hip fixes ticked, marked recommended',async()=>{
    await checked(fresh,'C:\\source.blend');
    expect(hips()).toEqual([true,true,true]);
    openLegs();
    expect(main()).toBeChecked();
    expect(main().closest('label')).toHaveClass('selected');
    expect(screen.getByText('recommended',{selector:'.prep-fit-hips-main small'})).toHaveClass('studio-option-badge','ok');
    expect(screen.queryByText(ADVICE)).toBeNull();
    // Its state is on the Legs chip, without opening the section.
    expect(screen.getByRole('tab',{name:/^Legs/})).toHaveTextContent(/Smoother hips$/);
  });
  it('unticked in a new project, it is stored as off and stays unticked after saving, opening again and checking again',async()=>{
    await checked(fresh,'C:\\source.blend');
    openLegs();
    fireEvent.click(main());
    expect(hips()).toEqual([false,false,false]);
    expect(main()).not.toBeChecked();
    expect(screen.getByText(ADVICE)).toBeVisible();
    // Saved and opened again: the project file holds the choice.
    const saved=JSON.parse(JSON.stringify(current)) as Project;
    for(const key of KEYS)expect((saved.preparation_options as PreparationOptions)[key]).toBe(false);
    cleanup();
    await checked(saved);
    expect(hips()).toEqual([false,false,false]);
    openLegs();
    expect(main()).not.toBeChecked();
    expect(screen.getByRole('tab',{name:/^Legs/})).toHaveTextContent(/Smoother hips off$/);
    // Another model file keeps the choice too.
    cleanup();
    await checked(saved,'C:\\other.blend');
    expect(hips()).toEqual([false,false,false]);
  });
  it('one fix unticked in Hip details is stored as off and kept by a new check; the chip says partly on',async()=>{
    await checked(fresh,'C:\\source.blend');
    openLegs();
    fireEvent.click(screen.getByText('Hip details'));
    fireEvent.click(screen.getByRole('checkbox',{name:'Wider skin hand-over from hips to thighs'}));
    expect(hips()).toEqual([true,false,true]);
    expect(screen.getByRole('tab',{name:/^Legs/})).toHaveTextContent(/Smoother hips partly on$/);
    const saved=JSON.parse(JSON.stringify(current)) as Project;
    cleanup();
    await checked(saved);
    expect(hips()).toEqual([true,false,true]);
  });
  it('a project saved before keeps it unticked when opened and checked again with its model file: nothing is written',async()=>{
    await checked(sameFile({fit_mode:'match_target'}));
    expect(hips()).toEqual([undefined,undefined,undefined]);
    openLegs();
    expect(main()).not.toBeChecked();
    expect(screen.getByText(ADVICE)).toBeVisible();
  });
  it('another model file in a project that never had the choice starts ticked, as a new model; a stored choice is kept',async()=>{
    await checked(otherFile,'C:\\source.blend');
    expect(hips()).toEqual([true,true,true]);
    for(const saved of [true,false]){
      cleanup();
      await checked({...otherFile,preparation_options:{fit_mode:'match_target',...Object.fromEntries(KEYS.map(key=>[key,saved]))}} as unknown as Project,'C:\\source.blend');
      expect(hips()).toEqual([saved,saved,saved]);
    }
  });
  it('a new model without a skeleton of its own gets nothing stored (the box is not used for it)',async()=>{
    await checked(fresh,'C:\\source.blend',unrigged);
    expect(hips()).toEqual([undefined,undefined,undefined]);
  });
  it('is decided only for a model new to the project without a stored hip choice, never for a gun project',()=>{
    expect(newHipChoice(fresh,{},true)).toBe(true);
    expect(newHipChoice(otherFile,{},false)).toBe(true);
    expect(newHipChoice(otherFile,{},true)).toBe(false);
    for(const key of KEYS)for(const value of [true,false])expect(newHipChoice(fresh,{[key]:value},false)).toBe(false);
    expect(newHipChoice({...fresh,model_input_mode:'weapon'} as Project,{},false)).toBe(false);
  });
});
