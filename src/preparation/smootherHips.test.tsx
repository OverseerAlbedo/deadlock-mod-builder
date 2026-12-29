import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { useState } from 'react';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { lookup, setLanguage, tc } from '../i18n';
import { PreparationPage } from './PreparationPage';
import { FitPanel } from './panels/FitPanel';
import { HIP_HELPERS_FOUND, PREPARED_NOTE_WORDS, preparedNote } from './preparedNotes';
import { FLOOR_CHOICES, type PreparationAnalysis } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,preparation_options:{fit_mode:'match_target'},model_input_mode:'rigged_humanoid'} as unknown as Project;
const output={dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:analysis.target_model,warnings:[]};
function Harness({start=initial}:{start?:Project}){const[project,setProject]=useState(start);return <><PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/><output data-testid="project">{JSON.stringify(project)}</output></>;}
const current=()=>JSON.parse(screen.getByTestId('project').textContent!) as Project;
async function openLegs(){
  fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));
  await screen.findByRole('tablist',{name:'Preparation review sections'});
  fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
  fireEvent.click(screen.getByRole('tab',{name:/^Legs/}));
}
const main=()=>screen.getByRole('checkbox',{name:/Smoother hips when a thigh rises high/}) as HTMLInputElement;
const fix=(name:string)=>screen.getByRole('checkbox',{name,hidden:true}) as HTMLInputElement;
const FIXES=['Hip helper joints follow the thigh','Wider skin hand-over from hips to thighs','Push-out helper at the front of the hip'];
const KEYS=['fit_hip_helpers','fit_hip_blend','fit_hip_push'];
const ADVICE='Recommended: tick Smoother hips, then prepare the model again.';
const NOTE=/Not with the current choices: choose Proportions → Arms → Your model’s own arms, or Feet → Shorten the shins\./;
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});
afterEach(async()=>{await setLanguage('en');});

describe('Smoother hips (Fit & review → Legs)',()=>{
  it('stays unticked in a project saved before, with its recommended mark, help and line, and Hip details closed',async()=>{
    render(<Harness/>);await openLegs();
    expect(main()).not.toBeChecked();
    expect(main()).not.toBePartiallyChecked();
    expect(main().closest('label')).not.toHaveClass('selected');
    expect(screen.getByRole('heading',{name:'Smoother hips'})).toBeVisible();
    expect(screen.getByText('recommended',{selector:'.prep-fit-hips-main small'})).toHaveClass('studio-option-badge','ok');
    expect(screen.getByText('Keeps the shape of the top of the thigh by the hip when the thigh is raised; without it, that part can stand out or dent in. Prepare the model again after changing it.')).toBeVisible();
    expect(screen.getByText(ADVICE)).toHaveClass('prep-fit-note');
    expect(screen.getByRole('tab',{name:/^Legs/})).toHaveTextContent(/^Legs Smoother hips off$/);
    const details=screen.getByText('Hip details').closest('details')!;
    expect(details.open).toBe(false);
    for(const name of FIXES){expect(fix(name)).not.toBeVisible();expect(fix(name)).not.toBeChecked();}
    // Opening it and checking the model again stores nothing: none stored is off.
    for(const key of KEYS)expect(current().preparation_options[key]).toBeUndefined();
  });

  it('ticks and unticks all three from the main box and shows a partly-on state',async()=>{
    render(<Harness/>);await openLegs();
    fireEvent.click(main());
    expect(main()).toBeChecked();
    for(const key of KEYS)expect(current().preparation_options[key]).toBe(true);
    expect(current().preparation_options.reviewed).toBe(false);
    fireEvent.click(screen.getByText('Hip details'));
    for(const name of FIXES)expect(fix(name)).toBeChecked();
    // One unticked: partly on; the main box then ticks all three again.
    fireEvent.click(fix('Wider skin hand-over from hips to thighs'));
    expect(current().preparation_options.fit_hip_blend).toBe(false);
    expect(main()).not.toBeChecked();
    expect(main()).toBePartiallyChecked();
    fireEvent.click(main());
    for(const key of KEYS)expect(current().preparation_options[key]).toBe(true);
    expect(main()).not.toBePartiallyChecked();
    expect(main().closest('label')).toHaveClass('selected');
    expect(screen.queryByText(ADVICE)).toBeNull();
    // Unticking the main box unticks all three and stores each as off, so the choice stays as made.
    fireEvent.click(main());
    for(const key of KEYS)expect(current().preparation_options[key]).toBe(false);
    expect(screen.getByText(ADVICE)).toBeVisible();
    for(const name of FIXES)expect(fix(name)).not.toBeChecked();
    expect(main()).not.toBePartiallyChecked();
  });

  it('says why the push-out helper is not made while the choices give no own arm or ankle bones',async()=>{
    render(<Harness/>);await openLegs();
    fireEvent.click(screen.getByText('Hip details'));
    const push=fix('Push-out helper at the front of the hip').closest('.prep-fit-hip-fix') as HTMLElement;
    expect(within(push).getByText('Only for models that get their own arm or ankle bones.')).toBeVisible();
    expect(within(push).getByText(NOTE)).toBeVisible();
  });

  it('gives no such note with Shorten the shins in use, and none on a model without its own skeleton',async()=>{
    const shins={...initial,preparation_options:{mapping:analysis.suggestions.mapping,source_roles:analysis.suggestions.source!.roles,target_roles:analysis.suggestions.target.roles,fit_mode:'preserve_proportions',fit_leg_joints:'joints',fit_floor:'shins'}} as unknown as Project;
    const {unmount}=render(<Harness start={shins}/>);await openLegs();
    fireEvent.click(screen.getByText('Hip details'));
    expect(screen.queryByText(NOTE)).toBeNull();
    unmount();
    const noop=()=>undefined,later=async()=>undefined;
    const props={hero:'Hero',weaponOnly:false,busy:false,changeOptions:vi.fn(),floorChoices:FLOOR_CHOICES,floor:'ankles' as const,floorDefaultWay:'ankles' as const,setFloorReset:noop,legsOnJoints:false,floorConflict:false,floorReset:false,preserving:false,legJoints:'pelvis' as const,changeLegJoints:noop,legMeasured:null,analysis,expert:false,followingCount:0,reviewed:false,savePreset:later,savedPreset:'',presetKey:'',result:null,review:later,prepareModel:later,group:'legs' as const,setGroup:noop};
    render(<FitPanel {...props} options={{fit_hip_blend:true}} project={{...initial,model_input_mode:'unrigged_humanoid'} as Project}/>);
    expect(main()).toBeDisabled();
    expect(main()).toBePartiallyChecked();
    expect(screen.getAllByText('Applies to models with their own skeleton.').length).toBeGreaterThan(0);
    expect(screen.queryByText(NOTE)).toBeNull();
  });

  it('sends the chosen fixes with the conversion and shows them again from the saved project',async()=>{
    const {unmount}=render(<Harness/>);await openLegs();
    fireEvent.click(screen.getByText('Hip details'));
    fireEvent.click(fix('Push-out helper at the front of the hip'));
    expect(main()).toBePartiallyChecked();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));
    await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalled());
    const sent=native.preparationConvert.mock.calls.at(-1)![2];
    expect(sent.fit_hip_push).toBe(true);
    expect('fit_hip_helpers' in sent||'fit_hip_blend' in sent).toBe(false);
    const saved=JSON.parse(JSON.stringify(current())) as Project;
    unmount();
    render(<Harness start={saved}/>);await openLegs();
    expect(main()).toBePartiallyChecked();
    fireEvent.click(screen.getByText('Hip details'));
    expect(fix('Push-out helper at the front of the hip')).toBeChecked();
    expect(fix('Hip helper joints follow the thigh')).not.toBeChecked();
  });

  it('knows every part of the prepared note the preparation writes',async()=>{
    const rust=readFileSync(join(__dirname,'..','..','src-tauri','crates','deadlock-preparation','src','service.rs'),'utf8');
    const block=rust.slice(rust.indexOf('pub const HIP_NOTE_PARTS'),rust.indexOf('pub fn hip_fixes_note'));
    const parts=[...block.matchAll(/^\s*(?:pub const HIP_NOTE_NO_SKELETON: &str = )?"([^"]+)"/gm)].map(match=>match[1]);
    expect(parts).toHaveLength(8);
    await setLanguage('zh-CN');
    for(const part of parts){
      if(part.includes('{count}')){
        // The hip-helper part names how many were found: a template of its own.
        expect(HIP_HELPERS_FOUND,part).toContain(part);
        expect(lookup(part,'').replace('{count}',''),part).not.toMatch(/^$|[A-Za-z]{3}/);
        continue;
      }
      expect(PREPARED_NOTE_WORDS,part).toContain(part);
      expect(tc('hip fix',part),part).not.toMatch(/[A-Za-z]{3}/);
    }
  });

  it('reads in Chinese, the prepared note too',async()=>{
    await setLanguage('zh-CN');
    render(<Harness/>);
    fireEvent.click(screen.getByRole('button',{name:'仅加载并检查'}));
    await screen.findByRole('tablist',{name:'准备检查分区'});
    fireEvent.click(screen.getByRole('tab',{name:/适配与检查/}));
    fireEvent.click(screen.getByRole('tab',{name:/^腿部/}));
    expect(screen.getByRole('checkbox',{name:/大腿抬高时让髋部更平滑/})).not.toBeChecked();
    expect(screen.getByText('推荐',{selector:'.prep-fit-hips-main small'})).toHaveClass('ok');
    expect(screen.getByText('推荐：勾选“更平滑的髋部”，然后重新准备模型。')).toBeVisible();
    expect(screen.getByRole('tab',{name:/^腿部/})).toHaveTextContent(/更平滑的髋部：关闭$/);
    fireEvent.click(screen.getByRole('checkbox',{name:/大腿抬高时让髋部更平滑/}));
    expect(screen.getByRole('tab',{name:/^腿部/})).toHaveTextContent(/更平滑的髋部$/);
    expect(screen.getByText('髋部细节')).toBeInTheDocument();
    const note=preparedNote("Smoother hips: hip helper joints follow the thighs (6 found); wider skin hand-over found no skin to change; no push-out helpers (they need your model's own arm or ankle bones).");
    expect(note).toBe('更平滑的髋部：髋部辅助关节跟随大腿（找到 6 个）；更宽的蒙皮过渡没有找到需要更改的蒙皮；没有外推辅助骨骼（需要你的模型自带的手臂或脚踝骨骼）。');
  });
});
