import { useState } from 'react';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { expressionOf, offeredKeys } from './expression';
import { StaticExpression } from '../components/MaterialEditor';
import type { PreparationAnalysis } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
const base={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
type Morph=PreparationAnalysis['analysis']['morphs'][number];
const withMorphs=(morphs:Morph[])=>({...base,analysis:{...base.analysis,morphs}}) as PreparationAnalysis;
// Two keys on the model's own mesh and one on a mesh joined later (a garment).
const ONE_MESH:Morph[]=[{name:'Face/Smile',mesh:'Face',shape:'Smile',own:true},{name:'Face/Blink',mesh:'Face',shape:'Blink',own:true},{name:'Cloth/Fold',mesh:'Cloth',shape:'Fold',own:false}];
const initial={...projectFixture.cases[0].expected,original_model:base.target_model,preparation_source:base.source_original,preparation_options:{},model_input_mode:'rigged_humanoid'} as unknown as Project;
const withFace=(project:Project,weights:Record<string,number>,enabled=true)=>({...project,customization:{...project.customization,enabled:true,face:{enabled,mode:'static',weights}}}) as Project;
const output={dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:base.target_model,warnings:[]};
const updates=vi.fn();
/** `outside`: a button that changes the project from outside the page (as Appearance & weapons does). */
function Harness({start=initial,outside}:{start?:Project;outside?:(project:Project)=>Project}){const[project,setProject]=useState(start);return <><PreparationPage project={project} update={next=>{updates(next);setProject(next);}} busy={false} operate={async(_,task)=>task()}/><output data-testid="project">{JSON.stringify(project)}</output>{outside&&<button type="button" onClick={()=>setProject(outside(project))}>Change from outside</button>}</>;}
const current=()=>JSON.parse(screen.getByTestId('project').textContent!) as Project;
const radios=()=>within(screen.getByRole('radiogroup',{name:'Shape key handling'})).getAllByRole('radio') as HTMLInputElement[];
const chosen=()=>radios().find(radio=>radio.checked)?.value??'';
const choose=(value:string)=>fireEvent.click(radios().find(radio=>radio.value===value)!);
async function check(){fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});fireEvent.click(screen.getByRole('tab',{name:/^Shape keys/}));}
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(withMorphs(ONE_MESH));native.preparationSuggest.mockResolvedValue(base.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});

describe('expressionOf and offeredKeys',()=>{
  it('reads the expression as the conversion does: customization and the face both on',()=>{
    expect(expressionOf(withFace(initial,{'Face/Smile':.5}))).toEqual({'Face/Smile':.5});
    expect(expressionOf(withFace(initial,{'Face/Smile':.5},false))).toBeNull();
    expect(expressionOf({...withFace(initial,{'Face/Smile':.5}),customization:{...withFace(initial,{}).customization,enabled:false}} as Project)).toBeNull();
    expect(expressionOf(initial)).toBeNull();
    expect(expressionOf({...initial,customization:{enabled:true,face:{enabled:true}}} as Project)).toEqual({});
  });
  it('offers the model file’s own keys, by key on one mesh and by full name on several; an older check offers every key',()=>{
    expect(offeredKeys(withMorphs(ONE_MESH))).toEqual([{name:'Face/Smile',label:'Smile'},{name:'Face/Blink',label:'Blink'}]);
    expect(offeredKeys(withMorphs([{name:'Face/Smile',mesh:'Face',shape:'Smile',own:true},{name:'Head/Blink',mesh:'Head',shape:'Blink',own:true}]))).toEqual([{name:'Face/Smile',label:'Face/Smile'},{name:'Head/Blink',label:'Head/Blink'}]);
    expect(offeredKeys(withMorphs([{name:'Face/Smile',mesh:'Face',shape:'Smile'},{name:'Cloth/Fold',mesh:'Cloth',shape:'Fold'}])).map(key=>key.name)).toEqual(['Face/Smile','Cloth/Fold']);
  });
});

describe('Prepare model → Shape keys: Choose an expression (static)',()=>{
  it('offers a third card that turns the expression on in one update and needs no other choice',async()=>{
    render(<Harness/>);await check();
    expect(radios().map(radio=>radio.value)).toEqual(['current_static','basis_static','expression']);
    expect(screen.getByRole('tab',{name:/^Shape keys/})).toHaveTextContent('Needs your choice');
    updates.mockClear();
    choose('expression');
    expect(updates).toHaveBeenCalledOnce();
    expect(current().customization.enabled).toBe(true);
    expect(current().customization.face).toEqual({enabled:true,mode:'static',weights:{}});
    expect('shape_key_mode' in current().preparation_options).toBe(false);
    expect(chosen()).toBe('expression');
    expect(screen.getByRole('tab',{name:/^Shape keys/})).toHaveTextContent('Expression');
    expect(screen.getByRole('tab',{name:/^Shape keys/})).not.toHaveTextContent('Needs your choice');
    expect(screen.queryByRole('button',{name:'Clear this choice'})).toBeNull();
    // Under the 3D view beside the list, and under the list when the frame is narrow (the CSS shows one).
    expect(screen.getAllByText(/The expression starts from the base shape/)).toHaveLength(2);
  });
  it('draws sliders only for the offered keys; a moved slider stores, 0 removes and Reset all clears',async()=>{
    render(<Harness start={withFace(initial,{})}/>);await check();
    expect(screen.getByLabelText('Smile')).toBeVisible();
    expect(screen.getByLabelText('Blink')).toBeVisible();
    expect(screen.queryByLabelText('Fold')).toBeNull();
    expect(screen.queryByLabelText('Cloth/Fold')).toBeNull();
    updates.mockClear();
    fireEvent.change(screen.getByLabelText('Smile'),{target:{value:'0.4'}});
    expect(updates).toHaveBeenCalledOnce();
    expect(current().customization.face!.weights).toEqual({'Face/Smile':.4});
    fireEvent.change(screen.getByLabelText('Blink slider'),{target:{value:'1'}});
    expect(current().customization.face!.weights).toEqual({'Face/Smile':.4,'Face/Blink':1});
    fireEvent.change(screen.getByLabelText('Smile'),{target:{value:'0'}});
    expect(current().customization.face!.weights).toEqual({'Face/Blink':1});
    fireEvent.click(screen.getByRole('button',{name:'Reset all'}));
    expect(current().customization.face).toEqual({enabled:true,mode:'static',weights:{}});
    expect(screen.getByRole('button',{name:'Reset all'})).toBeDisabled();
  });
  it('labels the sliders by the full name when the keys are on several meshes',async()=>{
    native.preparationInspect.mockResolvedValue(withMorphs([{name:'Face/Smile',mesh:'Face',shape:'Smile',own:true},{name:'Head/Blink',mesh:'Head',shape:'Blink',own:true}]));
    render(<Harness start={withFace(initial,{'Head/Blink':.5})}/>);await check();
    expect(screen.getByLabelText('Face/Smile')).toHaveValue(0);
    expect(screen.getByLabelText('Head/Blink')).toHaveValue(.5);
    fireEvent.change(screen.getByLabelText('Face/Smile'),{target:{value:'0.2'}});
    expect(current().customization.face!.weights).toEqual({'Head/Blink':.5,'Face/Smile':.2});
  });
  it('says how many saved keys the model does not offer and removes them on request',async()=>{
    render(<Harness start={withFace(initial,{'Face/Smile':.5,'Cloth/Fold':.3,'Old/Gone':1})}/>);await check();
    expect(screen.queryByLabelText('Fold')).toBeNull();
    expect(screen.getByText('2 shape keys of this expression are not in this model, and Prepare model stops while they are saved.')).toBeVisible();
    fireEvent.click(screen.getByRole('button',{name:'Remove them'}));
    expect(current().customization.face!.weights).toEqual({'Face/Smile':.5});
    expect(screen.queryByRole('button',{name:'Remove them'})).toBeNull();
  });
  it('a plain card without an expression stores the mode only, leaving customization as it is',async()=>{
    render(<Harness/>);await check();
    updates.mockClear();
    choose('basis_static');
    expect(updates).toHaveBeenCalledOnce();
    expect(current().preparation_options.shape_key_mode).toBe('basis_static');
    expect(current().customization).toEqual(initial.customization);
  });
  it('a plain card with an expression turns it off (weights kept) and stores the mode in one update',async()=>{
    render(<Harness start={withFace(initial,{'Face/Smile':.5})}/>);await check();
    expect(chosen()).toBe('expression');
    updates.mockClear();
    choose('current_static');
    expect(updates).toHaveBeenCalledOnce();
    expect(current().preparation_options.shape_key_mode).toBe('current_static');
    expect(current().customization.face).toEqual({enabled:false,mode:'static',weights:{'Face/Smile':.5}});
    expect(chosen()).toBe('current_static');
    expect(screen.getByRole('button',{name:'Clear this choice'})).toBeVisible();
    expect(screen.queryByLabelText('Smile')).toBeNull();
  });
  it('a plain card does not switch customization on, and turning the expression off does not either',async()=>{
    // The expression's face is saved, but the project's customization is off: no expression is active.
    const off={...withFace(initial,{'Face/Smile':.5}),customization:{enabled:false,face:{enabled:true,mode:'static',weights:{'Face/Smile':.5}}}} as Project;
    render(<Harness start={off}/>);await check();
    expect(chosen()).toBe('');
    choose('basis_static');
    expect(current().customization).toEqual(off.customization);
  });
  it('a changed expression after a preparation is no longer prepared, and Prepare model converts without a new check',async()=>{
    render(<Harness start={withFace(initial,{'Face/Smile':.5})}/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Your prepared model is in use');
    expect(native.preparationConvert.mock.calls.at(-1)![0].customization.face.weights).toEqual({'Face/Smile':.5});
    fireEvent.change(screen.getByLabelText('Smile'),{target:{value:'0.8'}});
    expect(screen.queryByText('Your prepared model is in use')).toBeNull();
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Your prepared model is in use');
    expect(native.preparationConvert).toHaveBeenCalledTimes(2);
    expect(native.preparationConvert.mock.calls.at(-1)![0].customization.face.weights).toEqual({'Face/Smile':.8});
    // A new preparation, not a correction of the last one (a correction keeps the expression it was made with).
    expect(native.preparationConvert.mock.calls.at(-1)![3]).toBe(false);
    expect(native.preparationInspect).toHaveBeenCalledOnce();
  });
  it('an expression changed outside the page after a preparation no longer counts as prepared with these choices',async()=>{
    render(<Harness start={withFace(initial,{'Face/Smile':.5})} outside={project=>withFace(project,{'Face/Smile':.9})}/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Your prepared model is in use');
    expect(screen.getByText('No problems found.')).toBeVisible();
    fireEvent.click(screen.getByRole('button',{name:'Change from outside'}));
    expect(screen.getByText('Choices changed. Check again.')).toBeVisible();
    expect(screen.queryByText('No problems found.')).toBeNull();
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    fireEvent.click(screen.getByRole('button',{name:'Prepare model again'}));
    await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledTimes(2));
    expect(native.preparationConvert.mock.calls.at(-1)![0].customization.face.weights).toEqual({'Face/Smile':.9});
    // A new preparation, not a correction of the last one (a correction keeps the expression it was made with).
    expect(native.preparationConvert.mock.calls.at(-1)![3]).toBe(false);
    expect(native.preparationInspect).toHaveBeenCalledOnce();
  });
  it('a changed expression makes a passed check no longer hold for the current choices',async()=>{
    render(<Harness start={withFace(initial,{'Face/Smile':.5})}/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('No problems found.');
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    fireEvent.change(screen.getByLabelText('Smile'),{target:{value:'0.6'}});
    expect(screen.queryByText('No problems found.')).toBeNull();
  });
});

describe('Appearance & weapons → Static expression',()=>{
  it('still draws the saved weights by their names, keeps zeros and resets them to 0',()=>{
    let project=withFace(initial,{'Face/Smile':.3,'Face/Blink':0});
    const {rerender}=render(<StaticExpression project={project} update={next=>{project=next;}} disabled={false}/>);
    expect(screen.getByLabelText('Face/Smile')).toHaveValue(.3);
    expect(screen.getByLabelText('Face/Blink')).toHaveValue(0);
    // A key's value with two decimals, as on Prepare model → Shape keys.
    expect((screen.getByLabelText('Face/Smile') as HTMLInputElement).value).toBe('0.30');
    expect((screen.getByLabelText('Face/Blink') as HTMLInputElement).value).toBe('0.00');
    fireEvent.change(screen.getByLabelText('Face/Blink'),{target:{value:'0'}});
    expect(project.customization.face!.weights).toEqual({'Face/Smile':.3,'Face/Blink':0});
    fireEvent.click(screen.getByRole('button',{name:'Reset all'}));
    expect(project.customization.face!.weights).toEqual({'Face/Smile':0,'Face/Blink':0});
    rerender(<StaticExpression project={withFace(initial,{})} update={()=>undefined} disabled={false}/>);
    expect(screen.getByText(/Choose them on Prepare model → Shape keys → Choose an expression/)).toBeVisible();
  });
});
