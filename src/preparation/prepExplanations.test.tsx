import { useState } from 'react';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { StudioModeProvider } from '../studio/Explanations';
import type { PreparationAnalysis } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn(),previewSource:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('./MappingViewport',()=>({default:()=><div data-testid="joint-view">joint view</div>}));
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,preparation_options:{fit_mode:'preserve_proportions'},model_input_mode:'rigged_humanoid'} as unknown as Project;
function Harness(){const[project,setProject]=useState(initial);return <StudioModeProvider expert><PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/></StudioModeProvider>;}
async function check(){fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
const FOOT='each foot is turned two thirds of the way toward the hero’s';
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));});

describe('Prepare model explanations',()=>{
  it('offers Explanations in the page head and shows every explanation in Full',async()=>{
    render(<Harness/>);await check();
    const box=screen.getByRole('radiogroup',{name:'Explanations'});
    expect(within(box).getByRole('radio',{name:'Full'})).toHaveAttribute('aria-checked','true');
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));fireEvent.click(screen.getByRole('tab',{name:/^Feet/}));
    expect(screen.getByText(new RegExp(FOOT))).toBeVisible();
  });
  it('opens each heading’s own sentence: what Prepare model confirms, and what the groups are for',async()=>{
    localStorage.setItem('dmb.explanations','short');
    render(<Harness/>);await check();fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    const open=(name:string)=>{const mark=screen.getByRole('button',{name});fireEvent.click(mark);const text=document.querySelector('.studio-explain-pop')!.textContent;fireEvent.click(mark);return text;};
    expect(open('What Prepare model confirms')).toBe('Clicking Prepare model confirms the joint matches, the orientation and the moving parts shown in these tabs.');
    expect(open('Fit groups')).toMatch(/^Choose how your model fits .+ Prepare model checks everything, converts and uses the result\.$/);
  });
  it('folds the explanations behind a “?” in Short, the notes and the choices stay',async()=>{
    localStorage.setItem('dmb.explanations','short');
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));fireEvent.click(screen.getByRole('tab',{name:/^Feet/}));
    expect(screen.queryByText(new RegExp(FOOT))).toBeNull();
    // The choice itself still shows.
    expect(screen.getByRole('checkbox',{name:'Turn the feet toward the hero’s (recommended)'})).toBeVisible();
    // The "?" beside the choice shows the same explanation.
    fireEvent.click(screen.getByRole('button',{name:'Turn the feet toward the hero’s (recommended)'}));
    expect(screen.getByRole('note')).toHaveTextContent(FOOT);
    // Full brings every explanation back.
    fireEvent.click(screen.getByRole('radio',{name:'Full'}));
    expect(screen.getByText(new RegExp(FOOT))).toBeVisible();
  });
  it('explains each group of Fit & review at its own heading in Short, with the sentence Full shows there',async()=>{
    localStorage.setItem('dmb.explanations','short');
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    const said=(group:RegExp,heading:string)=>{
      fireEvent.click(screen.getByRole('tab',{name:group}));
      const line=screen.getByRole('heading',{level:4,name:new RegExp('^'+heading)}).parentElement!,mark=within(line).queryByRole('button');
      if(!mark)return null;
      fireEvent.click(mark);return document.querySelector('.studio-explain-pop')!.textContent;
    };
    expect(said(/^Proportions/,'Model fitting')).toMatch(/^How your model is fitted to .*Changing this needs a new conversion\.$/);
    expect(said(/^Feet/,'Feet on the floor')).toMatch(/^Prepare model reports how far the soles were from the floor\./);
    expect(said(/^Legs/,'Leg joints')).toMatch(/^For knees that stretch in deep bends\./);
    // No sentence of its own: no "?".
    expect(said(/^Arms & hands/,'Arm skinning')).toBeNull();
    expect(said(/^Face in the game/,'Face in the game')).toMatch(/^What can move on your model’s face during a match\./);
  });
});
