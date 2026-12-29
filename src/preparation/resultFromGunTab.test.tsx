import { useState } from 'react';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import type { PreparationAnalysis, WeaponCandidate } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationHandoffCheck:vi.fn(),preparationInspect:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn(),preview:vi.fn(),previewSource:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('./WeaponViewport',()=>({default:()=><div>gun viewport</div>}));
const pistol:WeaponCandidate={id:'Pistol',objects:['Pistol'],vertices:24,bounds:[[0,0,0],[1,1,1]],sample:[[0,0,0]],attach_bone:'hand_R',attach_kind:'bone_parent',keywords:['pistol'],elongation:3};
const heroGun={policy:'weapon-fit-v1',source:'meshes',separate_model:false,meshes:['test_gun'],primary:['test_gun'],model_meshes:['test_body','test_gun'],bones:['weapon'],notes:[]};
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:{...sourceFixture.inspection,weapons:[pistol]},weapon_reference:heroGun,weapon_suggestion:{enabled:true,action:'replace',objects:['Pistol']},target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,clothing:null,root:'C:\\work'} as unknown as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,preparation_options:{fit_mode:'preserve_proportions'},model_input_mode:'rigged_humanoid'} as unknown as Project;
const output={dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:analysis.target_model,warnings:[]};
function Harness(){const [project,update]=useState(initial);return <PreparationPage project={project} update={update} busy={false} operate={async(_,task)=>task()}/>;}
const pressed=()=>within(screen.getByRole('group',{name:'What the 3D view shows'})).getAllByRole('button').filter(b=>b.getAttribute('aria-pressed')==='true').map(b=>b.textContent);
const tab=(name:RegExp)=>screen.getByRole('tab',{name});
const loadButton=()=>{if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/Model file & orientation/}));return screen.getByRole('button',{name:'Load and check only'});};
beforeEach(()=>{vi.clearAllMocks();native.preparationHandoffCheck.mockResolvedValue({state:'passes'});native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);
  for(const call of [native.preparationWeaponPreview,native.preview,native.previewSource])call.mockReturnValue(new Promise(()=>undefined));
  native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});

describe('The 3D view from the Gun tab, which shows its own view in place of it',()=>{
  it.each(['Preview the result','Show the result in the 3D view'])('"%s" shows the result, and the Gun tab keeps what it holds',async name=>{
    render(<Harness/>);fireEvent.click(loadButton());await screen.findByRole('tablist',{name:'Preparation review sections'});
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Your prepared model is in use');
    fireEvent.click(tab(/^Gun/));fireEvent.click(screen.getByRole('button',{name:'Forward ▶'}));fireEvent.click(screen.getByRole('button',{name:'◀ Back'}));
    const panel=document.getElementById('prep-panel-weapon')!,column=panel.querySelector('.prep-gun-fitcol')!,held=panel.innerHTML;expect(column).not.toBeNull();
    fireEvent.click(screen.getByRole('button',{name}));
    // The panel that hides the page's view is closed; the view is the result.
    expect(panel).not.toBeVisible();expect(tab(/^Fit & review/)).toHaveAttribute('aria-selected','true');expect(pressed()).toEqual(['Result']);
    fireEvent.click(tab(/^Gun/));
    expect(panel).toBeVisible();expect(panel.querySelector('.prep-gun-fitcol')).toBe(column);expect(panel.innerHTML).toBe(held);
  });
  it('leaves another open tab as it is',async()=>{
    render(<Harness/>);fireEvent.click(loadButton());await screen.findByRole('tablist',{name:'Preparation review sections'});
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Your prepared model is in use');
    fireEvent.click(tab(/^Moving parts/));fireEvent.click(screen.getByRole('button',{name:'Preview the result'}));
    expect(tab(/^Moving parts/)).toHaveAttribute('aria-selected','true');expect(pressed()).toEqual(['Result']);
  });
  it('shows your model too, asked for beside the model file',async()=>{
    render(<Harness/>);fireEvent.click(loadButton());await screen.findByRole('tablist',{name:'Preparation review sections'});
    fireEvent.click(tab(/^Gun/));loadButton();fireEvent.click(screen.getByRole('button',{name:/^Preview the model and/}));
    expect(document.getElementById('prep-panel-weapon')).not.toBeVisible();expect(pressed()).toEqual(['Your model']);
  });
});
