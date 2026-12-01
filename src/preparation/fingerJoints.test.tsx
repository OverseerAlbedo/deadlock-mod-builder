import { useState } from 'react';
import { fireEvent,render,screen,within } from '@testing-library/react';
import { beforeEach,describe,expect,it,vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import type { PreparationAnalysis } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,preparation_options:{fit_mode:'match_target'},model_input_mode:'rigged_humanoid'} as unknown as Project;
const output={dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:analysis.target_model,warnings:[]};
function Harness(){const[project,setProject]=useState(initial);return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/>;}
const openPanel=(name:string)=>fireEvent.click(screen.getByRole('tab',{name:new RegExp(name)}));
const openGroup=(name:string)=>fireEvent.click(screen.getByRole('tab',{name:new RegExp(`^${name}`)}));
const choose=(group:string,value:string)=>fireEvent.click((within(screen.getByRole('radiogroup',{name:group})).getAllByRole('radio') as HTMLInputElement[]).find(radio=>radio.value===value)!);
async function check(){if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
const tick='Put finger joints on the hero’s (recommended)';
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});
describe('Put finger joints on the hero’s',()=>{
  it('is offered with Preserve source proportions only, on by default, and sends a turned-off choice',async()=>{
    render(<Harness/>);await check();openPanel('Fit & review');openGroup('Arms & hands');
    // Match hero proportions always places the finger joints on the hero's.
    expect(screen.queryByLabelText(tick)).toBeNull();
    openGroup('Proportions');choose('Model fitting','preserve_proportions');openGroup('Arms & hands');
    const box=screen.getByLabelText(tick);
    expect(box).toBeChecked();
    expect(screen.getByText(/Fingers then bend at the hero’s knuckles and wrap the gun\./)).toBeVisible();
    // It sits directly under Bend fingers like the hero.
    const order=Array.from(document.querySelectorAll('input[type="checkbox"]')).map(input=>input.closest('label')?.textContent??'');
    expect(order.findIndex(text=>text.includes('Put finger joints'))).toBe(order.findIndex(text=>text.includes('Bend fingers like the hero'))+1);
    fireEvent.click(box);
    expect(box).not.toBeChecked();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationConvert.mock.calls.at(-1)![2]).toMatchObject({fit_mode:'preserve_proportions',fit_finger_joints:false});
  });
  it('is shown disabled while the arms are not aligned to the hero’s joints, and keeps its saved value',async()=>{
    render(<Harness/>);await check();openPanel('Fit & review');
    openGroup('Proportions');choose('Model fitting','preserve_proportions');openGroup('Arms & hands');
    const arms=screen.getByLabelText('Align arms to hero joints (recommended)');
    // A saved off choice, then the arms switched off.
    fireEvent.click(screen.getByLabelText(tick));
    expect(screen.getByLabelText(tick)).not.toBeChecked();
    expect(screen.queryByText('Applies when the arms are aligned to the hero’s joints.')).toBeNull();
    fireEvent.click(arms);
    const box=screen.getByLabelText(tick);
    expect(box).toBeDisabled();
    expect(box).not.toBeChecked();
    expect(screen.getByText('Applies when the arms are aligned to the hero’s joints.')).toBeVisible();
    // Aligning the arms again brings the saved choice back, unchanged.
    fireEvent.click(arms);
    expect(screen.getByLabelText(tick)).toBeEnabled();
    expect(screen.getByLabelText(tick)).not.toBeChecked();
    expect(screen.queryByText('Applies when the arms are aligned to the hero’s joints.')).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationConvert.mock.calls.at(-1)![2]).toMatchObject({fit_arm_joints:true,fit_finger_joints:false});
  });
  it('is unset and checked on a fresh model with the arms switched off, and sends no value',async()=>{
    render(<Harness/>);await check();openPanel('Fit & review');
    openGroup('Proportions');choose('Model fitting','preserve_proportions');openGroup('Arms & hands');
    fireEvent.click(screen.getByLabelText('Align arms to hero joints (recommended)'));
    expect(screen.getByLabelText(tick)).toBeDisabled();
    expect(screen.getByLabelText(tick)).toBeChecked();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    const sent=native.preparationConvert.mock.calls.at(-1)![2];
    expect(sent).toMatchObject({fit_arm_joints:false});
    expect(sent).not.toHaveProperty('fit_finger_joints');
  });
});
