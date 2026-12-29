import { readFileSync } from 'node:fs';
import { act, render } from '@testing-library/react';
import { createElement, useState } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { CHOICE_DEFAULTS, conversionChoices, NOT_READ } from './conversionChoices';
import { PreparationPage } from './PreparationPage';
import type { PreparationAnalysis, PreparationOptions } from './models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import type { Project } from '../models';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native=vi.hoisted(()=>({preparationResume:vi.fn(),preparationInspect:vi.fn(),preparationSuggest:vi.fn(),preparationHandoffCheck:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
/** What the page gives Fit & review to change choices with. */
const page=vi.hoisted(()=>({props:{} as {changeOptions:(values:object)=>void;changeFace:(values:object)=>void}}));
vi.mock('./panels/FitPanel',async original=>{const own=await original<typeof import('./panels/FitPanel')>();return {...own,FitPanel:(props:Parameters<typeof own.FitPanel>[0])=>{page.props=props as unknown as typeof page.props;return own.FitPanel(props);}};});
const crates='src-tauri/crates/';
/** The names in a Rust table `pub const NAME: &[(&str, …)] = &[ … ];`. */
const table=(file:string,name:string)=>[...new RegExp(`pub const ${name}: &\\[\\(&str, [^=]+= &\\[([\\s\\S]*?)\\n\\];`).exec(readFileSync(crates+file,'utf8'))![1].matchAll(/^\s*\("(\w+)"/gm)].map(found=>found[1]);
/** Every preparation choice, and those that the saved-model check does not compare. */
const ALL=table('deadlock-project/src/hero_copy.rs','PREPARATION_KEYS'),NOT_COMPARED=table('deadlock-preparation/src/choices.rs','NOT_COMPARED');
/** A field of the page's key that is no choice: how Feet on the floor is stored, which `fitting.rs check_unchanged` compares. */
const DERIVED=['floor_as_stored'];
/** Two values of each choice that prepare differently. */
const VALUES:Record<string,[unknown,unknown]>={
  source_roles:[{head:'Head'},{head:'Neck'}],target_roles:[{head:'head'},{head:'neck_0'}],mapping:[{Head:'head'},{Head:'neck_0'}],mapping_anchors:[{},{Tail:'pelvis'}],
  landmarks:[{head:[0,0,1]},{head:[0,0,2]}],source_rotation:[[0,0,0],[0,0,90]],scene:[{},{exclude:['Lamp']}],weapon_source:['C:\\a.blend','C:\\b.blend'],weapon:[{action:'replace',objects:['Gun']},{action:'remove',objects:['Gun']}],
  physics_roots:[['Tail'],['Tail','Hair']],physics_offered:[['Tail'],['Tail','Hair']],physics_kinds:[{},{Tail:'tail'}],physics_springs:[{},{Tail:{stiffness:1}}],
  preserve_physics_bones:[true,false],shape_key_mode:['current_static','basis_static'],fit_mode:['preserve_proportions','match_target'],fit_floor:['ankles','lift'],fit_leg_joints:['pelvis','joints'],fit_character_size:[100,110],
  arm_skinning:['source','smooth_twist'],influence_limit:[4,8],face_bones:[{},{jaw:'Jaw'}],face_blink:[{every_seconds:4},{every_seconds:6}],face_motion:[{eyes_degrees:5},{eyes_degrees:8}],
  face_blink_shape:['Face/Blink','Face/Wink'],face_mouth_shape:['Face/Open','Face/Ah'],
};
const valuesOf=(name:string):[unknown,unknown]=>VALUES[name]??[false,true];
const read=(options:Record<string,unknown>)=>conversionChoices({...projectFixture.cases[0].expected,preparation_options:options} as unknown as Project);
const everything=Object.fromEntries(ALL.map(name=>[name,valuesOf(name)[0]]));
const counts=(name:string)=>JSON.stringify(read(everything))!==JSON.stringify(read({...everything,[name]:valuesOf(name)[1]}));

describe("The page's key of a conversion and the saved-model check",()=>{
  it('read the two Rust tables',()=>{
    expect(ALL.length).toBeGreaterThan(30);expect(NOT_COMPARED).toContain('reviewed');
    expect(NOT_COMPARED.filter(name=>!ALL.includes(name))).toEqual([]);expect(Object.keys(VALUES).filter(name=>!ALL.includes(name))).toEqual([]);
  });
  it('has every choice that the check compares',()=>{
    expect(ALL.filter(name=>!NOT_COMPARED.includes(name)&&!counts(name))).toEqual([]);
  });
  it('has none of the others while no face follows the hero',()=>{
    expect(NOT_COMPARED.filter(counts)).toEqual([]);
    expect(Object.keys(read(everything)).filter(name=>!ALL.includes(name))).toEqual(DERIVED);
  });
  it('has the angle a blink or a mouth is made for from a shape key, and no other number of the two',()=>{
    const face={face_follows_hero:true,face_blink_shape:'Face/Blink',face_mouth_shape:'Face/Open',face_blink:{every_seconds:4},face_motion:{jaw_degrees:12}};
    const differs=(change:Record<string,unknown>,from:Record<string,unknown>=face)=>JSON.stringify(read({...everything,...from}))!==JSON.stringify(read({...everything,...from,...change}));
    for(const change of [{face_blink:{every_seconds:4,closed_degrees:50}},{face_blink:undefined},{face_motion:{jaw_degrees:14}},{face_motion:undefined}])expect(differs(change),JSON.stringify(change)).toBe(true);
    // The angle of a blink that says none is 60.
    for(const change of [{face_blink:{every_seconds:9}},{face_blink:{every_seconds:4,closed_degrees:60}},{face_motion:{jaw_degrees:12,eyes_degrees:5}}])expect(differs(change),JSON.stringify(change)).toBe(false);
    // Nothing is made without the shape key, with the part left out, or with the face not following the hero.
    const angles={face_blink:{closed_degrees:50},face_motion:{jaw_degrees:14}};
    for(const without of [{face_blink_shape:'',face_mouth_shape:''},{face_bones:{lid_L:'',jaw:''}},{face_follows_hero:false}])expect(differs(angles,{...face,...without}),JSON.stringify(without)).toBe(false);
  });
  it('has every value that the saved-model check compares inside a choice it does not compare',()=>{
    const values=/COMPARED_VALUES: \[&str; \d+\] = \[([^\]]+)\]/.exec(readFileSync('src-tauri/crates/deadlock-preparation/src/choices.rs','utf8'))![1].match(/[a-z_]+\/[a-z_]+/g)!;
    const face={...everything,face_follows_hero:true,face_blink_shape:'Face/Blink',face_mouth_shape:'Face/Open'};
    expect(values.length).toBeGreaterThan(0);
    for(const value of values){const [key,inner]=value.split('/'),at=(degrees:number)=>JSON.stringify(read({...face,[key]:{[inner]:degrees}}));expect(at(20),value).not.toBe(at(30));}
  });
  it('has none of the others with the face following the hero either, beside the angles',()=>{
    const from={...everything,face_follows_hero:true};
    expect(NOT_COMPARED.filter(name=>JSON.stringify(read(from))!==JSON.stringify(read({...from,[name]:valuesOf(name)[1]})))).toEqual([]);
    expect(NOT_READ).toContain('complete_mapping');expect(NOT_READ.filter(name=>!NOT_COMPARED.includes(name))).toEqual([]);
  });
  it('reads an unset choice as its default, except butt motion, which unset moves the bones that off holds',()=>{
    const same=(name:string,value:unknown)=>JSON.stringify(read({[name]:value}))===JSON.stringify(read({}));
    expect(Object.entries(CHOICE_DEFAULTS).filter(([name,value])=>!same(name,value))).toEqual([]);
    expect(CHOICE_DEFAULTS).toMatchObject({breast_motion:false,arm_skinning:'source'});expect(same('arm_skinning','smooth_twist')).toBe(false);
    expect(same('breast_motion',true)).toBe(false);expect(same('butt_motion',false)).toBe(false);expect(same('butt_motion',true)).toBe(false);
  });
  it('reads an unset, a cleared and an empty choice of scene objects alike, in any order',()=>{
    const key=(scene:unknown)=>JSON.stringify(read({...everything,scene}));
    expect(new Set([undefined,null,{},{exclude:[],include:[],character:''}].map(key)).size).toBe(1);
    expect(key({exclude:['B','A']})).toBe(key({exclude:['A','B'],include:[]}));expect(key({include:['A']})).not.toBe(key({exclude:['A']}));
  });
});

describe('A prepared model on the page, after a choice is changed',()=>{
  const FILE='C:\\source.blend',suggested=sourceFixture.cases[1].expected as unknown as PreparationAnalysis['suggestions'];
  const analysis={source:FILE,source_original:FILE,source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:suggested,rotation:[0,0,0],clothing:null,root:'C:\\work'};
  const face={face_follows_hero:true,face_bones:{lid_L:'L',lid_R:'R'},face_blink:{every_seconds:4},face_motion:{eyes_degrees:5,jaw_degrees:5}};
  const base:Record<string,unknown>={fit_mode:'preserve_proportions',arm_skinning:'smooth_twist',complete_mapping:true,mapping:suggested.mapping,source_roles:suggested.source!.roles,target_roles:suggested.target.roles,preserve_physics_bones:false,breast_motion:false,butt_motion:false,reviewed:true};
  const says=()=>/Your prepared model is in use|Ready to prepare/.exec(document.querySelector('.studio-action-bar')!.textContent!)?.[0],USED='Your prepared model is in use',READY='Ready to prepare';
  let now:Project;
  async function opened(options:Record<string,unknown>,more:{result?:object;made_with?:object}={}){
    const from={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:FILE,dmx:'C:\\old.dmx',preparation_report:'C:\\old.json',preparation_blend:'C:\\old.blend',model_input_mode:'rigged_humanoid',preparation_options:options} as unknown as Project;
    native.preparationResume.mockResolvedValue({analysis,result:{dmx:'C:\\old.dmx',blend:'C:\\old.blend',report:'C:\\old.json',textures:'',target_model:analysis.target_model,warnings:[],...more.result},...(more.made_with?{made_with:{options,mode:'rigged_humanoid',source:FILE,rotation:[0,0,0],...more.made_with}}:{})});
    function Shown(){const [project,update]=useState(from);now=project;return createElement(PreparationPage,{project,update,busy:false,operate:async(_:unknown,task:()=>Promise<void>)=>{await task();}} as unknown as Parameters<typeof PreparationPage>[0]);}
    const view=render(createElement(Shown));
    await act(async()=>{view.getByRole('button',{name:'Change the preparation'}).click();});await act(async()=>{});expect(says()).toBe(USED);
    return view;
  }
  const change=(values:object)=>act(async()=>page.props.changeOptions(values)),stored=(name:string)=>(now.preparation_options as Record<string,unknown>)[name];
  beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockReturnValue(new Promise(()=>undefined));native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.preparationHandoffCheck.mockResolvedValue({state:'passes'});native.preparationSuggest.mockResolvedValue(suggested);native.validateAssetPath.mockImplementation(async(path:string)=>path);});
  /** Another value than the saved one. */
  const other=(name:string,from:Record<string,unknown>)=>valuesOf(name).find(value=>JSON.stringify(value)!==JSON.stringify(from[name]??valuesOf(name)[0]));
  it.each([['no face following the hero',base],['the face following the hero',{...base,...face}]] as [string,Record<string,unknown>][])('stays in use for every value its key leaves out, and is in use again once any other is changed back, with %s',async(_,from)=>{
    const leftOut:string[]=[];
    for(const name of ALL){
      const value=other(name,from),view=await opened(from),before=stored(name);
      const same=JSON.stringify(read({...from,[name]:value}))===JSON.stringify(read(from));
      await change({[name]:value});expect(JSON.stringify(stored(name)),name).toBe(JSON.stringify(value));expect(says(),name).toBe(same?USED:READY);
      await change({[name]:before});expect(says(),name).toBe(USED);
      if(same)leftOut.push(name);
      view.unmount();
    }
    expect(leftOut).toEqual(expect.arrayContaining(NOT_READ));expect(leftOut).toEqual(expect.arrayContaining(['face_blink','face_motion']));expect(ALL.length-leftOut.length).toBeGreaterThan(15);
  },60000);
  it('stays in use at any jaw angle where the conversion kept the mouth\'s weights, and for nothing else of the mouth',async()=>{
    const from={...base,...face,face_mouth_shape:'Face/Open'},kept={result:{mouth_kept:true},made_with:{mouth_kept:true}},moved={face_motion:{eyes_degrees:5,jaw_degrees:9}};
    let view=await opened(from);await change(moved);expect(says()).toBe(READY);await change({face_motion:face.face_motion});expect(says()).toBe(USED);view.unmount();
    view=await opened(from,kept);await change(moved);expect(says()).toBe(USED);
    for(const [name,value] of [['face_mouth_shape','Face/Ah'],['face_bones',{...face.face_bones,jaw:''}],['face_follows_hero',false]] as const){
      const before=stored(name);await change({[name]:value});expect(says(),name).toBe(READY);await change({[name]:before});expect(says(),name).toBe(USED);
    }
    view.unmount();
    // Opened again at another angle than the one it was made with.
    native.preparationHandoffCheck.mockResolvedValue(null);await opened({...from,...moved},{result:kept.result,made_with:{...kept.made_with,options:from}});
  });
  it('matches no joint again for the times of the blink, and does for a part of the face',async()=>{
    await opened({...base,...face});
    await act(async()=>page.props.changeFace({face_blink:{every_seconds:5}}));expect(says()).toBe(USED);expect((stored('face_blink') as PreparationOptions['face_blink'])).toEqual({every_seconds:5});expect(native.preparationSuggest).not.toHaveBeenCalled();
    await act(async()=>page.props.changeFace({face_bones:{lid_L:'L',lid_R:'Other'}}));expect(native.preparationSuggest).toHaveBeenCalledOnce();
  });
});
