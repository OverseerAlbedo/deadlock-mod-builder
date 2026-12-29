import { useState } from 'react';
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import type { PreparationAnalysis } from './models';
import type { Project } from '../models';
import { setLanguage } from '../i18n';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
const base={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,original_model:base.target_model,preparation_source:base.source_original,preparation_options:{},model_input_mode:'rigged_humanoid'} as unknown as Project;
function Harness(){const[project,setProject]=useState(initial);return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/>;}
const [arm,other]=[base.target[0].name,base.target[1].name];
// A twin of an arm bone (a sleeve part starting at the arm joint, carrying the arm's skin beside it).
const reason='Twin of the arm bone 腕.R: starts at its joint and carries the arm\'s skin beside it, so it takes the same hero bone';
const analysis={...base,analysis:{...base.analysis,weighted_bones:['腕袖.R','腕.R']},suggestions:{...base.suggestions,mapping:{'腕袖.R':arm,'腕.R':arm},assistance:{policy:'test',labels:{},warnings:[],anchors:{},entries:[
  {source:'腕袖.R',target:arm,group:'Arms',label:'腕袖.R',reason,automatic:true,twin:'腕.R'},
  {source:'腕.R',target:arm,group:'Arms',label:'腕.R',reason:'Corresponding humanoid role',automatic:true}]}}} as unknown as PreparationAnalysis;
const note=()=>within(screen.getByRole('combobox',{name:'Map 腕袖.R'}).closest('.prep-match-row')!.querySelector('.prep-match-reason') as HTMLElement).getByText(/腕\.R/);
async function openMatches(){fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});
  fireEvent.click(screen.getByRole('tab',{name:/Joint matches/}));fireEvent.click(screen.getByRole('button',{name:/^All/}));}
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));});

describe('Joint matches: the row of a twin of an arm bone says what is',()=>{
  it('says it takes the arm bone’s hero bone while it does, and that it should, naming that bone, while it is set elsewhere',async()=>{
    render(<Harness/>);await openMatches();
    expect(note()).toHaveTextContent(/^Twin of the arm bone 腕\.R: starts at its joint and carries the arm’s skin beside it, so it takes the same hero bone$/);
    fireEvent.change(screen.getByRole('combobox',{name:'Map 腕袖.R'}),{target:{value:other}});
    expect(note()).toHaveTextContent(`Twin of the arm bone 腕.R: it carries the arm’s skin beside it, so it should take the same hero bone, ${arm}.`);
    // A narrow row lets the reason go off its line: the target's hover text keeps it.
    expect(screen.getByRole('combobox',{name:'Map 腕袖.R'})).toHaveAttribute('title',`${other} · ${note().textContent}`);
  });
  it('reads the arm bone from the reason of an analysis saved before the row named it',async()=>{
    const saved={...analysis,suggestions:{...analysis.suggestions,assistance:{...analysis.suggestions.assistance!,entries:analysis.suggestions.assistance!.entries.map(({twin:_,...entry})=>entry)}}} as unknown as PreparationAnalysis;
    native.preparationInspect.mockResolvedValue(saved);
    render(<Harness/>);await openMatches();
    fireEvent.change(screen.getByRole('combobox',{name:'Map 腕袖.R'}),{target:{value:other}});
    expect(note()).toHaveTextContent(`Twin of the arm bone 腕.R: it carries the arm’s skin beside it, so it should take the same hero bone, ${arm}.`);
  });
  it('says it in Chinese',async()=>{
    await act(()=>setLanguage('zh-CN'));
    render(<Harness/>);
    fireEvent.click(screen.getByRole('button',{name:'仅加载并检查'}));await screen.findByRole('tablist',{name:'准备检查分区'});
    fireEvent.click(screen.getByRole('tab',{name:/关节匹配/}));fireEvent.click(within(screen.getByRole('group',{name:'显示'})).getByRole('button',{name:/^全部/}));
    const select=screen.getAllByRole('combobox').find(box=>box.getAttribute('aria-label')?.includes('腕袖.R'))!;
    fireEvent.change(select,{target:{value:other}});
    expect(within(select.closest('.prep-match-row')!.querySelector('.prep-match-reason') as HTMLElement).getByText(/腕\.R/).textContent).toBe(`手臂骨骼腕.R 的孪生骨骼：它在手臂骨骼旁承载手臂的蒙皮，所以应使用同一根英雄骨骼 ${arm}。`);
  });
});
afterEach(async()=>{await act(()=>setLanguage('en'));});
