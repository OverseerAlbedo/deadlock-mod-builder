import { useState } from 'react';
import { fireEvent,render,screen,within } from '@testing-library/react';
import { beforeEach,describe,expect,it,vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { FitPanel } from './panels/FitPanel';
import { FLOOR_CHOICES,type PreparationAnalysis } from './models';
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
const tick='Turn the feet toward the hero’s (recommended)';
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});
describe('Turn the feet toward the hero’s',()=>{
  it('is offered with Preserve source proportions only, on by default, and sends a turned-off choice',async()=>{
    render(<Harness/>);await check();openPanel('Fit & review');openGroup('Feet');
    // Match hero proportions keeps the model's own foot direction.
    expect(screen.queryByLabelText(tick)).toBeNull();
    openGroup('Proportions');choose('Model fitting','preserve_proportions');openGroup('Feet');
    const box=screen.getByLabelText(tick);
    expect(box).toBeChecked();
    expect(box).toBeEnabled();
    expect(screen.getByText(/The hero’s animations are made for feet that point outward/)).toBeVisible();
    // It sits under the Feet on the floor cards.
    expect(screen.getByRole('radiogroup',{name:'Feet on the floor'}).compareDocumentPosition(box)&Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    fireEvent.click(box);
    expect(box).not.toBeChecked();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationConvert.mock.calls.at(-1)![2]).toMatchObject({fit_mode:'preserve_proportions',fit_foot_turn:false});
  });
  it('is unset and checked on a fresh model, and sends no value',async()=>{
    render(<Harness/>);await check();openPanel('Fit & review');
    openGroup('Proportions');choose('Model fitting','preserve_proportions');openGroup('Feet');
    expect(screen.getByLabelText(tick)).toBeChecked();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    const sent=native.preparationConvert.mock.calls.at(-1)![2];
    expect(sent).toMatchObject({fit_mode:'preserve_proportions'});
    expect(sent).not.toHaveProperty('fit_foot_turn');
  });
  it('is shown disabled for a model without a skeleton, keeping its saved value',()=>{
    const noop=()=>undefined,later=async()=>undefined;
    const props={hero:'Hero',weaponOnly:false,busy:false,changeOptions:vi.fn(),changeExpression:noop,floorChoices:FLOOR_CHOICES,floor:'ankles' as const,floorDefaultWay:'ankles' as const,setFloorReset:noop,legsOnJoints:false,floorConflict:false,floorReset:false,preserving:true,legJoints:'pelvis' as const,changeLegJoints:noop,legMeasured:null,analysis,expert:false,followingCount:0,reviewed:false,savePreset:later,savedPreset:'',presetKey:'',result:null,review:later,prepareModel:later,group:'feet' as const,setGroup:noop};
    const {unmount}=render(<FitPanel {...props} options={{fit_mode:'preserve_proportions',fit_foot_turn:false}} project={{...initial,model_input_mode:'unrigged_humanoid'} as Project}/>);
    const box=screen.getByLabelText(tick);
    expect(box).toBeDisabled();
    expect(box).not.toBeChecked();
    expect(screen.getByText('Applies to models with their own skeleton.')).toBeVisible();
    unmount();
    render(<FitPanel {...props} options={{fit_mode:'preserve_proportions'}} project={initial}/>);
    expect(screen.getByLabelText(tick)).toBeEnabled();
    expect(screen.queryByText('Applies to models with their own skeleton.')).toBeNull();
  });
});
