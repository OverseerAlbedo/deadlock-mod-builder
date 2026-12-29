/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { useState } from 'react';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import type { PreparationAnalysis } from './models';
import type { Project } from '../models';
import type { MorphGroup, ShapeKeyView } from '../preview/shapeView';
import { faceBox, frontView, headJoints, shapeOverrides } from '../preview/shapeView';
import { Bone, Box3, Vector3 } from 'three';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn(),previewSource:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('../preview/gltf-packet',async original=>({...await original<typeof import('../preview/gltf-packet')>(),decodeGltfPreview:()=>({metadata:{source_sha256:'a'.repeat(64),warnings:[]}})}));
// The source view, as a probe that shows what the page asks it to show.
const seen=vi.hoisted(()=>({shapes:[] as (ShapeKeyView|undefined)[]}));
vi.mock('../preview/GltfViewport',()=>({default:({shapes,overlay}:{shapes?:ShapeKeyView;overlay?:unknown})=>{seen.shapes.push(shapes);return <div data-testid="source-view">{overlay as never}</div>;}}));
const base={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
type Morph=PreparationAnalysis['analysis']['morphs'][number];
// An MMD file's keys with their panels, one key without a word and one in Latin letters.
const KEYS:Morph[]=[['怒り','brows'],['怒り左','brows'],['上','brows'],['まばたき','eyes'],['ｳｨﾝｸ２右','eyes'],['あ','mouth'],['口左','mouth'],['表情01','other'],['Key 3','other']].map(([shape,panel])=>({name:`Face/${shape}`,mesh:'Face',shape,own:true,panel:panel as Morph['panel']}));
const withMorphs=(morphs:Morph[])=>({...base,analysis:{...base.analysis,morphs}}) as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,original_model:base.target_model,preparation_source:base.source_original,preparation_options:{},model_input_mode:'rigged_humanoid'} as unknown as Project;
const withFace=(project:Project,weights:Record<string,number>)=>({...project,customization:{...project.customization,enabled:true,face:{enabled:true,mode:'static',weights}}}) as Project;
const updates=vi.fn();
function Harness({start=initial,expert}:{start?:Project;expert?:boolean}){const[project,setProject]=useState(start);return <><PreparationPage project={project} update={next=>{updates(next);setProject(next);}} busy={false} operate={async(_,task)=>task()} expert={expert}/><output data-testid="project">{JSON.stringify(project)}</output></>;}
const current=()=>JSON.parse(screen.getByTestId('project').textContent!) as Project;
const tabs=()=>within(screen.getByRole('tablist',{name:'Preparation review sections'})).getAllByRole('tab');
const shapesTab=()=>screen.getByRole('tab',{name:/^Shape keys/});
const list=()=>screen.getByRole('group',{name:'Shape keys'});
const rowNames=()=>within(list()).getAllByRole('spinbutton').map(field=>field.getAttribute('aria-label'));
async function check(){fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
async function openTab(){await check();fireEvent.click(shapesTab());}
const radios=()=>within(screen.getByRole('radiogroup',{name:'Shape key handling'})).getAllByRole('radio') as HTMLInputElement[];
const choose=(value:string)=>fireEvent.click(radios().find(radio=>radio.value===value)!);
beforeEach(()=>{vi.clearAllMocks();seen.shapes=[];native.preparationInspect.mockResolvedValue(withMorphs(KEYS));native.preparationSuggest.mockResolvedValue(base.suggestions);native.preparationReview.mockResolvedValue([]);native.previewSource.mockResolvedValue(new ArrayBuffer(8));native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));});

describe('Prepare model → Shape keys tab',()=>{
  it('sits between Gun and Moving parts and says the choice made; Fit & review has no Shape keys chip',async()=>{
    render(<Harness/>);await check();
    expect(tabs().map(tab=>tab.textContent!.split(' ')[0])).toEqual(['Gun','Shape','Moving','Fit','Body','Joint']);
    expect(shapesTab()).toHaveTextContent('Shape keys Needs your choice');
    expect(screen.getByRole('tab',{name:/Fit & review/})).not.toHaveTextContent('Needs your choice');
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    expect(within(screen.getByRole('tablist',{name:'Fit groups'})).queryByRole('tab',{name:/Shape keys/})).toBeNull();
    fireEvent.click(shapesTab());
    choose('current_static');expect(shapesTab()).toHaveTextContent('Saved shape');
    choose('basis_static');expect(shapesTab()).toHaveTextContent('Base shape');
    choose('expression');expect(shapesTab()).toHaveTextContent('Expression');
  });
  it('has no tab for a model without shape keys',async()=>{
    native.preparationInspect.mockResolvedValue(withMorphs([]));
    render(<Harness/>);await check();
    expect(screen.queryByRole('tab',{name:/^Shape keys/})).toBeNull();
  });
  it('opens by itself in Simple mode while its choice is needed',async()=>{
    render(<Harness expert={false}/>);await check();
    expect(shapesTab()).toHaveAttribute('aria-selected','true');
  });
  it('opens a saved project with the same choice and weights, and writes nothing on opening',async()=>{
    const saved=withFace(initial,{'Face/怒り':.6,'Face/あ':.12});
    render(<Harness start={saved}/>);await openTab();
    expect(radios().find(radio=>radio.checked)?.value).toBe('expression');
    expect(screen.getByRole('spinbutton',{name:'Angry (怒り)'})).toHaveValue(.6);
    expect(screen.getByRole('spinbutton',{name:'Mouth A (あ)'})).toHaveValue(.12);
    expect(current().customization).toEqual(saved.customization);
    expect('shape_key_mode' in current().preparation_options).toBe(false);
  });
  it('shows each key by its readable name with the file’s name beside it, in groups from the file’s panels',async()=>{
    render(<Harness start={withFace(initial,{})}/>);await openTab();
    expect(rowNames()).toEqual(['Angry (怒り)','Angry, left (怒り左)','Brows up (上)','Eyes closed (まばたき)','Wink (right) 2 (ｳｨﾝｸ２右)','Mouth A (あ)','Mouth to the left (口左)','Key 3','表情01']);
    const groups=within(list()).getAllByRole('region').map(region=>region.getAttribute('aria-label'));
    expect(groups).toEqual(['Brows','Eyes','Mouth','Other']);
    expect(within(screen.getByRole('group',{name:'Groups of shape keys'})).getAllByRole('button').map(button=>button.textContent)).toEqual(['All 9','Brows 3','Eyes 2','Mouth 2','Other 2']);
    // A name without a word keeps its own name and the mark; a name in Latin letters has no mark.
    expect(within(list()).getAllByText('not translated')).toHaveLength(1);
    fireEvent.click(screen.getByRole('button',{name:/^Eyes/}));
    expect(rowNames()).toEqual(['Eyes closed (まばたき)','Wink (right) 2 (ｳｨﾝｸ２右)']);
  });
  it('finds a key by either name, folded',async()=>{
    render(<Harness start={withFace(initial,{})}/>);await openTab();
    const search=screen.getByRole('searchbox',{name:'Find a key by its name or the file’s name'});
    expect(search).toHaveAttribute('placeholder','Name or file’s name… (9)');
    fireEvent.change(search,{target:{value:'wink'}});expect(rowNames()).toEqual(['Wink (right) 2 (ｳｨﾝｸ２右)']);
    fireEvent.change(search,{target:{value:'ウィンク'}});expect(rowNames()).toEqual(['Wink (right) 2 (ｳｨﾝｸ２右)']);
    fireEvent.change(search,{target:{value:'怒り'}});expect(rowNames()).toEqual(['Angry (怒り)','Angry, left (怒り左)']);
    fireEvent.change(search,{target:{value:'nothing'}});expect(screen.getByText('No key matches this search.')).toBeVisible();
  });
  it('Changed only, the reset of one key and Reset all',async()=>{
    render(<Harness start={withFace(initial,{'Face/怒り':.6,'Face/あ':.12})}/>);await openTab();
    const changed=screen.getByRole('button',{name:/^Changed only/});
    expect(changed).toHaveTextContent('Changed only 2');
    fireEvent.click(changed);expect(changed).toHaveAttribute('aria-pressed','true');
    expect(rowNames()).toEqual(['Angry (怒り)','Mouth A (あ)']);
    fireEvent.click(screen.getByRole('button',{name:'Back to 0: Angry (怒り)'}));
    expect(current().customization.face!.weights).toEqual({'Face/あ':.12});
    expect(rowNames()).toEqual(['Mouth A (あ)']);
    fireEvent.click(changed);
    fireEvent.change(screen.getByRole('slider',{name:'Eyes closed (まばたき) slider'}),{target:{value:'0.5'}});
    expect(current().customization.face!.weights).toEqual({'Face/あ':.12,'Face/まばたき':.5});
    expect(screen.queryByRole('button',{name:'Back to 0: Angry (怒り)'})).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'Reset all'}));
    expect(current().customization.face).toEqual({enabled:true,mode:'static',weights:{}});
    expect(screen.getByRole('button',{name:'Reset all'})).toBeDisabled();
  });
  it('sends Open section of a shape key issue to the tab',async()=>{
    native.preparationReview.mockResolvedValue([{tab:'shape keys',message:'This source has 9 shape keys.'}]);
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
    const results=await screen.findByRole('region',{name:'Review results'});
    expect(within(results).getByText('Shape keys')).toBeVisible();
    fireEvent.click(within(results).getByRole('button',{name:/Open section/}));
    expect(shapesTab()).toHaveAttribute('aria-selected','true');
  });
});

describe('Your model follows the Shape keys tab',()=>{
  const last=()=>seen.shapes.at(-1);
  it('offers the load before the preview is loaded; the sliders work without it',async()=>{
    render(<Harness start={withFace(initial,{})}/>);await openTab();
    expect(screen.getByRole('heading',{name:'See the expression on your model'})).toBeVisible();
    fireEvent.change(screen.getByRole('slider',{name:'Angry (怒り) slider'}),{target:{value:'0.3'}});
    expect(current().customization.face!.weights).toEqual({'Face/怒り':.3});
  });
  it('sets the view’s weights from the slider, the base shape and the saved shape, and its framing',async()=>{
    render(<Harness start={withFace(initial,{'Face/怒り':.6})}/>);await openTab();
    fireEvent.click(screen.getByRole('button',{name:'Load your model'}));
    await screen.findByTestId('source-view');
    // Face frames the head role's source bone.
    const head=(current().preparation_options.source_roles as Record<string,string>).head;
    expect(head).toBeTruthy();
    expect(last()).toEqual({weights:{'Face/怒り':.6},frame:'face',head});
    expect(screen.getByText('Follows the sliders')).toBeVisible();
    fireEvent.change(screen.getByRole('slider',{name:'Eyes closed (まばたき) slider'}),{target:{value:'0.25'}});
    expect(last()!.weights).toEqual({'Face/怒り':.6,'Face/まばたき':.25});
    fireEvent.click(screen.getByRole('radio',{name:'Whole model'}));
    expect(last()!.frame).toBe('whole');
    choose('basis_static');
    expect(last()!.weights).toEqual({});
    expect(screen.getByText('Base shape: every key at 0')).toBeVisible();
    choose('current_static');
    expect(last()!.weights).toBeNull();
    expect(screen.getByText('As saved in your file')).toBeVisible();
    // Another tab: the view shows the file as it is, without the page's weights.
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    expect(last()).toBeUndefined();
  });
  it('says what Joint check and Result show while the tab is open',async()=>{
    render(<Harness start={withFace(initial,{})}/>);await openTab();
    fireEvent.click(screen.getByRole('button',{name:'Joint check'}));
    expect(screen.getByText(/Joint check shows the shape saved in your file: only Your model follows/)).toBeVisible();
  });
});

describe('Shape keys tab: values, columns, group counts and the open tab',()=>{
  const field=(name:string)=>screen.getByRole('spinbutton',{name}) as HTMLInputElement;
  it('shows every value with two decimals, and keeps what is typed while the box has the focus',async()=>{
    render(<Harness start={withFace(initial,{'Face/怒り':.6,'Face/あ':1})}/>);await openTab();
    expect(field('Angry (怒り)').value).toBe('0.60');
    expect(field('Mouth A (あ)').value).toBe('1.00');
    expect(field('Eyes closed (まばたき)').value).toBe('0.00');
    const blink=field('Eyes closed (まばたき)');
    fireEvent.focus(blink);fireEvent.change(blink,{target:{value:'0.5'}});
    expect(current().customization.face!.weights!['Face/まばたき']).toBe(.5);
    expect(blink.value).toBe('0.5');
    fireEvent.blur(blink);
    expect(blink.value).toBe('0.50');
  });
  it('holds the slider, number and reset columns whatever the name, the file’s own name wrapping under the readable one',async()=>{
    render(<Harness start={withFace(initial,{})}/>);await openTab();
    const name=within(list()).getByText('Wink (right) 2').closest('.sk-name')!;
    expect(name).toHaveAttribute('title','Wink (right) 2 (ｳｨﾝｸ２右)');
    const css=readFileSync('src/preparation/panels/shapeKeys.css','utf8');
    const row=css.match(/\.sk-row \{[^}]*grid-template-columns:([^;]+);/)![1];
    // No column follows the row's own width or content: the slider column is a share of the list.
    expect(row).not.toMatch(/%|auto|min-content|max-content/);
    // Nor the number of rows: the scroll bar's place stays when a search leaves few of them.
    expect(css).toMatch(/\.sk-list \{[^}]*overflow-y: auto;[^}]*scrollbar-gutter: stable;/);
    // The file's own name stays beside the readable one, on a second line when it does not fit.
    expect(css).toMatch(/\.sk-name \{[^}]*flex-wrap: wrap;/);
    expect(css).not.toMatch(/\.sk-name[^{]*\{[^}]*(white-space: nowrap|text-overflow)/);
  });
  it('stacks the choices in every language, one rule for all of them',()=>{
    const css=readFileSync('src/preparation/panels/shapeKeys.css','utf8');
    // A rule for one language would win over the stacked cards and make the page wider than its window.
    expect(css).not.toMatch(/:lang\([^)]*\)[^{]*\{[^}]*grid-template-columns/);
    expect(css.match(/\.sk-choices \.studio-options \{[^}]*grid-template-columns:[^;]+;/g)).toEqual(['.sk-choices .studio-options { grid-template-columns: minmax(0, 1fr);']);
  });
  it('holds the view over the list only while it shows the model that follows the sliders, as wide as the list',()=>{
    const css=readFileSync('src/preparation/panels/shapeKeys.css','utf8'),narrow=css.slice(css.indexOf('@container prep-studio (max-width: 960px)'));
    expect(narrow).toMatch(/:has\(\.shape-keys-view\) > \.prep-studio-view \{ position: sticky; max-width: none;/);
    expect(css.match(/position: sticky/g)).toHaveLength(2);
    expect(narrow).toMatch(/\n  \.sk-group-head \{ top: calc\(-1px - /);expect(narrow).toMatch(/:has\(\.shape-keys-view\) \.sk-group-head \{ top: calc\(var\(--sk-view-h/);
  });
  it('counts in a group head what it shows while a search or Changed only is on',async()=>{
    render(<Harness start={withFace(initial,{'Face/怒り':.6})}/>);await openTab();
    const head=(group:string)=>within(within(list()).getByRole('region',{name:group})).getByText(group).closest('.sk-group-head')!;
    expect(head('Brows')).toHaveTextContent(/^Brows 3/);
    fireEvent.change(screen.getByRole('searchbox'),{target:{value:'怒り'}});
    expect(head('Brows')).toHaveTextContent(/^Brows 2 of 3/);
    fireEvent.change(screen.getByRole('searchbox'),{target:{value:''}});
    fireEvent.click(screen.getByRole('button',{name:/^Changed only/}));
    expect(head('Brows')).toHaveTextContent(/^Brows 1 of 3/);
  });
  it('keeps the tab where it is when a choice is made, also when the page opened on it by itself',async()=>{
    render(<Harness expert={false}/>);await check();
    expect(shapesTab()).toHaveAttribute('aria-selected','true');
    choose('expression');
    expect(shapesTab()).toHaveAttribute('aria-selected','true');
    choose('current_static');
    expect(shapesTab()).toHaveAttribute('aria-selected','true');
  });
  it('keeps the tab where it is with an open shape key item in the check list, opened by the page or by Open section',async()=>{
    native.preparationReview.mockResolvedValue([{tab:'shape keys',message:'This source has 9 shape keys.'}]);
    for(const how of ['page','open section']){
      const {unmount}=render(<Harness expert={false}/>);await check();
      fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));
      const results=await screen.findByRole('region',{name:'Review results'});
      if(how==='open section')fireEvent.click(within(results).getByRole('button',{name:/Open section/}));
      expect(shapesTab()).toHaveAttribute('aria-selected','true');
      choose('expression');
      expect(shapesTab()).toHaveAttribute('aria-selected','true');
      choose('current_static');
      expect(shapesTab()).toHaveAttribute('aria-selected','true');
      unmount();
    }
  });
});

describe('the view’s weights and framing',()=>{
  it('frames the face in the middle of the view: eyes to chin inside it, the hair may be cut',()=>{
    // A model with 70 shape keys: 17.75 tall, the head bone at 14.815, the eyes at 15.438, the chin at 14.477.
    const bounds=new Box3(new Vector3(-4,0,-2),new Vector3(4,17.75,2)),head=new Vector3(0,14.815,.17);
    const {top,bottom}=frontView(faceBox(bounds,head));
    const from=(y:number)=>(top-y)/(top-bottom);
    expect(from(15.438)).toBeGreaterThan(.25);
    expect(from(14.477)).toBeLessThan(.75);
    expect((from(15.438)+from(14.477))/2).toBeGreaterThan(.45);
    expect((from(15.438)+from(14.477))/2).toBeLessThan(.55);
  });
  const groups:MorphGroup[]=[{id:'node-1',node:'Face.001',dictionary:{'怒り':0,'あ':1}},{id:'node-2',node:'Teeth',dictionary:{'あ':0}}];
  it('sets every key of a mesh by its node’s own name, 0 when not listed; nothing for the saved shape',()=>{
    expect(shapeOverrides(groups,{'Face.001/あ':.4,'Teeth/あ':1})).toEqual({'node-1':{0:0,1:.4},'node-2':{0:1}});
    expect(shapeOverrides(groups,{})).toEqual({'node-1':{0:0,1:0},'node-2':{0:0}});
    expect(shapeOverrides(groups,null)).toEqual({});
  });
  it('frames the face around the head bone, else at the top of the model',()=>{
    const bounds=new Box3(new Vector3(-1,0,-1),new Vector3(1,10,1));
    const around=faceBox(bounds,new Vector3(0,8,.2)).getCenter(new Vector3());
    expect(around.toArray().map(v=>+v.toFixed(3))).toEqual([0,8.1,.2]);
    const top=faceBox(bounds,null).getCenter(new Vector3());
    expect(top.toArray().map(v=>+v.toFixed(3))).toEqual([0,8.8,0]);
  });
  it('reaches up to the head’s own joints when the head bone sits at the neck, so the eyes stay in the view',()=>{
    // 10 tall, the head bone at the neck (8), the eyes 0.9 above it, the head's tip 1.4 above it.
    const bounds=new Box3(new Vector3(-1,0,-1),new Vector3(1,10,1)),head=new Vector3(0,8,0);
    const joints=[new Vector3(.2,8.9,.3),new Vector3(-.2,8.9,.3),new Vector3(0,9.4,0)];
    const before=faceBox(bounds,head),box=faceBox(bounds,head,joints);
    expect(before.max.y).toBeLessThan(8.9);
    expect(box.min.y).toBeCloseTo(before.min.y);
    expect(box.max.y).toBeCloseTo(9.6);
    const size=box.getSize(new Vector3());
    expect(size.x).toBeCloseTo(size.y);expect(size.z).toBeCloseTo(size.y);
    const {top,bottom}=frontView(box);
    expect(top).toBeGreaterThan(9.4);expect(bottom).toBeLessThan(head.y);
    // Joints below the bone (hair hanging down) or far above it (a raised prop) change nothing; nor do none.
    for(const others of [[],[new Vector3(0,6,0)],[new Vector3(0,9.8,0)]])expect(faceBox(bounds,head,others)).toEqual(before);
    // A head bone near the jaw whose joints stay inside the usual box keeps the usual box.
    expect(faceBox(bounds,head,[new Vector3(0,8.3,.2)])).toEqual(before);
  });
  it('frames the face of a head with a tall hat: from the head bone and its joints, not from the top of the mesh',()=>{
    // 20 tall with a hat up to 20: the body ends at 17.6. Head bone at the neck (15.6), eyes 0.8 above
    // it, the head's tip 1.9 above it, and a bone of the hat at 19.4 (too far above to be the face).
    const neck=new Bone(),eyeL=new Bone(),eyeR=new Bone(),tip=new Bone(),hat=new Bone();
    neck.position.set(0,15.6,0);eyeL.position.set(.3,.8,.5);eyeR.position.set(-.3,.8,.5);tip.position.set(0,1.9,0);hat.position.set(0,1.9,0);
    neck.add(eyeL,eyeR,tip);tip.add(hat);
    const joints=headJoints(neck);
    expect(joints.map(p=>+p.y.toFixed(3))).toEqual([16.4,16.4,17.5,19.4]);
    const bounds=new Box3(new Vector3(-2,0,-2),new Vector3(2,20,2)),head=neck.getWorldPosition(new Vector3());
    const box=faceBox(bounds,head,joints),{top,bottom}=frontView(box);
    // Eyes, brows and mouth (from just under the bone up to the head's tip) are in the view; the hat's top is not.
    expect(top).toBeGreaterThan(17.5);expect(bottom).toBeLessThan(15.4);
    expect(box.max.y).toBeLessThan(19.4);
    expect(box.max.y).toBeCloseTo(17.5+.4);
    // Without its joints, the box near the top of the mesh (the old way) would miss the eyes.
    const old=faceBox(bounds,null);
    expect(old.min.y).toBeGreaterThan(16.4);
  });
});
