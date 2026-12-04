import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import type { PreparationAnalysis } from './models';
import type { Project } from '../models';
import { MIRROR_KEY, setLanguage } from '../i18n';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

// Joint matches → the search box: a row is found by what it shows (the role label in the interface
// language) as well as by its bone name and its English label.
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('./WeaponViewport',()=>({default:()=><div>gun viewport</div>}));

const bone=sourceFixture.inspection.weighted_bones[0];
const suggestions={...(sourceFixture.cases[1].expected as object),mapping:{},assistance:{policy:'test',entries:[{source:bone,target:null,group:'Body',label:'pelvis',reason:'Choose and review a target bone.',automatic:false}],labels:{[bone]:'pelvis'},warnings:[]}};
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,preparation_options:{fit_mode:'match_target'},model_input_mode:'rigged_humanoid'} as unknown as Project;
const operate=vi.fn(async(_label:string,task:()=>Promise<void>)=>task());

async function openJointMatches(load:RegExp,check:string,tab:RegExp){
  render(<PreparationPage project={initial} update={()=>undefined} busy={false} operate={operate}/>);
  if(!screen.queryByRole('button',{name:check}))fireEvent.click(screen.getByRole('button',{name:load}));
  fireEvent.click(screen.getByRole('button',{name:check}));
  fireEvent.click(await screen.findByRole('tab',{name:tab}));
}
const rows=()=>screen.queryAllByRole('button',{name:new RegExp(bone)});

beforeEach(()=>{
  vi.clearAllMocks();
  native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(suggestions);native.preparationReview.mockResolvedValue([]);
  native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));
});
afterEach(async()=>{cleanup();await act(()=>setLanguage('en'));localStorage.removeItem(MIRROR_KEY);});

describe('Joint matches search',()=>{
  it('finds a row in Chinese by its shown role label, its English label and its bone name',async()=>{
    await act(()=>setLanguage('zh-CN'));
    await openJointMatches(/模型文件与朝向/,'仅加载并检查',/关节匹配/);
    const search=screen.getByRole('searchbox',{name:'查找骨骼'});
    expect(within(screen.getByText(bone,{selector:'button'}).closest('div')!).getByText(/骨盆/)).toBeInTheDocument();
    for(const value of ['骨盆','髋部','pelvis',bone.slice(-4)]){
      fireEvent.change(search,{target:{value}});
      expect(rows().length,value).toBeGreaterThan(0);
    }
    fireEvent.change(search,{target:{value:'左手拇指'}});
    expect(rows()).toHaveLength(0);
    expect(screen.getByText('没有符合此筛选的骨骼。')).toBeInTheDocument();
  });
  it('in English a row is found by its label and bone name as before',async()=>{
    await openJointMatches(/Model file & orientation/,'Load and check only',/Joint matches/);
    const search=screen.getByRole('searchbox',{name:'Find bone'});
    fireEvent.change(search,{target:{value:'pelvis'}});
    expect(rows().length).toBeGreaterThan(0);
    fireEvent.change(search,{target:{value:'骨盆'}});
    expect(rows()).toHaveLength(0);
  });
});
