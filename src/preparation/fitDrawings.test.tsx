import { useState } from 'react';
import { fireEvent, render, screen, within } from '@testing-library/react';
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
function Harness(){const[project,setProject]=useState(initial);return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/>;}
async function check(){fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));});

describe('The Fit & review choices',()=>{
  it('each card carries the small drawing of its choice, hidden from assistive technology',async()=>{
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    for(const [chip,group] of [['Proportions','Model fitting'],['Feet','Feet on the floor'],['Legs','Leg joints'],['Arms','Arm skinning']] as const){
      fireEvent.click(within(screen.getByRole('tablist',{name:'Fit groups'})).getByRole('tab',{name:new RegExp(`^${chip}`)}));
      const cards=within(screen.getByRole('radiogroup',{name:group})).getAllByRole('radio',{hidden:true});
      expect(cards.length).toBeGreaterThan(1);
      for(const radio of cards){
        const pic=radio.closest('.studio-option-boxed')?.querySelector('svg.prep-fit-pic');
        expect(pic,`${group} ${(radio as HTMLInputElement).value}`).toBeTruthy();
        expect(pic).toHaveAttribute('aria-hidden','true');
      }
    }
  });
  it('Hip details says how many of its fixes are on',async()=>{
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    fireEvent.click(within(screen.getByRole('tablist',{name:'Fit groups'})).getByRole('tab',{name:/^Legs/}));
    expect(screen.getByText('Hip details').closest('summary')).toHaveTextContent(/\d of 3 on/);
  });
});
