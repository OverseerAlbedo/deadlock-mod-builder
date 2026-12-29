import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { useState } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import type { MadeWith, PreparationAnalysis, PreparationOptions } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationWeaponPreview:vi.fn(),preparationHandoffCheck:vi.fn(),validateAssetPath:vi.fn()}));
/** What the page gives the Shape keys tab. */
const shapes=vi.hoisted(()=>({props:{} as {changeExpression:(face:object,activate:boolean)=>void}}));
vi.mock('./panels/ShapeKeysPanel',async original=>{const own=await original<typeof import('./panels/ShapeKeysPanel')>();return {...own,ShapeKeysPanel:(props:Parameters<typeof own.ShapeKeysPanel>[0])=>{shapes.props=props as unknown as typeof shapes.props;return own.ShapeKeysPanel(props);}};});
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
const FOLDER='C:\\work\\humanoid_preparation\\ab12\\';
const first={source:FOLDER+'source\\first.blend',source_original:'D:\\models\\first.blend',source_sha256:'a'.repeat(64),rotation:[90,0,0],target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,clothing:null,root:FOLDER} as unknown as PreparationAnalysis;
// The other file has one mesh more, so its counts are its own.
const second={...first,source:'C:\\work\\humanoid_preparation\\cd34\\source\\second.blend',source_original:'D:\\models\\second.blend',source_sha256:'c'.repeat(64),rotation:[0,0,0],analysis:{...first.analysis,meshes:[...first.analysis.meshes,...first.analysis.meshes.slice(0,1)]}} as unknown as PreparationAnalysis;
const output=(name:string)=>({dmx:`C:\\${name}.dmx`,blend:`C:\\${name}.blend`,report:FOLDER+'prepared-1\\report.json',textures:'',target_model:first.target_model,warnings:[]});
const prepared={...projectFixture.cases[0].expected,original_model:first.target_model,preparation_source:first.source,dmx:'C:\\old.dmx',preparation_blend:'C:\\old.blend',preparation_report:output('old').report,preparation_options:{fit_mode:'preserve_proportions'},model_input_mode:'rigged_humanoid'} as unknown as Project;
const loaded={...prepared,preparation_source:second.source_original} as Project;
const CHANGED='Your choices changed since this model was prepared',IN_USE='Your prepared model is in use',READY='Ready to prepare';
/** What the saved model was made with: the project's choices as prepared, other `options` or parts of the record in their place. */
const madeWith=(options:Partial<PreparationOptions>={},more:Partial<MadeWith>={}):MadeWith=>({options:{...prepared.preparation_options as PreparationOptions,...options},mode:'rigged_humanoid',source:first.source_original,rotation:first.rotation,asked_turn:more.checked_with?.rotation??first.rotation,...more});
const saved=(made:MadeWith|undefined,analysis=first)=>native.preparationResume.mockResolvedValue({analysis,result:output('old'),made_with:made});
const refuse=(message:string)=>native.preparationHandoffCheck.mockResolvedValue({state:'refused',error:{kind:'validation',message,details:message}});
const withChoices=(options:Partial<PreparationOptions>)=>({...prepared,preparation_options:{...prepared.preparation_options,...options}}) as unknown as Project;
function Harness({from}:{from:Project}){const [project,setProject]=useState(from);return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()} next={()=>undefined}/>;}
const head=()=>document.querySelector('.prep-head-card')!,card=()=>document.querySelector<HTMLElement>('.prep-done'),bar=()=>document.querySelector('.studio-action-bar')!;
const meshes=(value:PreparationAnalysis)=>`${value.analysis.meshes.length} mesh`;
const change=async()=>{fireEvent.click(await screen.findByRole('button',{name:'Change the preparation'}));await vi.waitFor(()=>expect(bar()).not.toBeNull());await act(async()=>{});};
beforeEach(()=>{vi.clearAllMocks();saved(madeWith());native.preparationInspect.mockImplementation(async(_:Project,file:string)=>file.includes('second')?second:first);native.preparationSuggest.mockResolvedValue(first.suggestions);
  native.preparationReview.mockResolvedValue([]);native.preparationConvert.mockResolvedValue(output('new'));native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.validateAssetPath.mockImplementation(async(path:string)=>path);
  native.preparationHandoffCheck.mockResolvedValue({state:'passes'});
  native.preparationAccept.mockImplementation(async(project:Project,result:ReturnType<typeof output>)=>({...project,dmx:result.dmx}));});

describe('A project that names another model file than its model was made of',()=>{
  beforeEach(()=>{refuse('The model file or its preparation mode changed since this model was prepared.');});
  it('is a changed choice, and Prepare model checks and prepares the file the project names',async()=>{
    render(<Harness from={loaded}/>);
    expect(await within(card()!).findByText(CHANGED)).toBeVisible();expect(card()).toHaveTextContent('The model file or its preparation mode changed. Prepare model makes it again with your choices and uses it.');
    expect(head()).toHaveTextContent('second.blend');expect(head()).toHaveTextContent('Not checked yet');
    fireEvent.click(within(card()!).getByRole('button',{name:'Prepare model'}));
    await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledOnce());expect(native.preparationConvert.mock.calls[0][1].source_original).toBe(second.source_original);
  });
  it('never shows the check of the file before it',async()=>{
    for(const name of ['Change the preparation','Reopen the last preparation']){
      const view=render(<Harness from={loaded}/>);fireEvent.click(await screen.findByRole('button',{name}));
      await vi.waitFor(()=>expect(head()).toHaveTextContent(meshes(second)));await act(async()=>{});
      expect(head()).toHaveTextContent('second.blend');expect(native.preparationInspect.mock.calls.at(-1)!.slice(1)).toEqual([second.source_original,[0,0,0]]);
      expect(bar()).toHaveTextContent(READY);expect(screen.queryByText('Prepared output')).toBeNull();view.unmount();
    }
  });
});
it('opens the saved check for the same model under another path, by the name the project has',async()=>{
  render(<Harness from={{...prepared,preparation_source:'E:\\moved\\renamed.blend'} as Project}/>);await act(async()=>{});
  expect(card()).toHaveTextContent('Your model is prepared.');await change();
  expect(head()).toHaveTextContent('renamed.blend');expect(head()).toHaveTextContent(meshes(first));expect(bar()).toHaveTextContent(IN_USE);expect(native.preparationInspect).not.toHaveBeenCalled();
});
it('is in use after Load and check only on the same model, under its own or another path, where the saved-model check passes',async()=>{
  const moved='E:\\moved\\renamed.blend',load=()=>{fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));};
  native.preparationInspect.mockImplementation(async(_:Project,path:string)=>path.includes('second')?second:{...first,source_original:path});
  for(const [path,passes,bars] of [[first.source_original,true,IN_USE],[moved,true,IN_USE],[moved,false,READY],[second.source_original,true,READY]] as const){
    const view=render(<Harness from={prepared}/>);await change();expect(bar()).toHaveTextContent(IN_USE);native.preparationHandoffCheck.mockClear();native.preparationInspect.mockClear();
    if(!passes)refuse('Model fitting changed since this model was prepared.');
    fireEvent.click(screen.getByRole('button',{name:/^Model file & orientation/}));fireEvent.change(screen.getByLabelText('Model file'),{target:{value:path}});fireEvent.blur(screen.getByLabelText('Model file'));load();
    await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledOnce());await act(async()=>{});await act(async()=>{});expect(bar(),path).toHaveTextContent(bars);
    // Another file is not asked about; the refused one is asked about once.
    if(!passes)expect(native.preparationHandoffCheck).toHaveBeenCalledOnce();if(path===second.source_original)expect(native.preparationHandoffCheck.mock.calls.filter(([asked])=>asked.preparation_source===path)).toEqual([]);
    native.preparationHandoffCheck.mockResolvedValue({state:'passes'});view.unmount();
  }
});
describe('A preparation opened again',()=>{
  const fit=(name:RegExp)=>{fireEvent.click(screen.getByRole('tab',{name:/^Fit & review/}));fireEvent.click(screen.getByRole('radio',{name}));};
  const HERO=/^Match hero proportions/,OWN=/^Preserve source proportions/;
  it('is in use again once a changed choice is brought back to what the model was made with',async()=>{
    native.preparationHandoffCheck.mockImplementation(async(project:Project)=>(project.preparation_options as PreparationOptions).fit_mode==='preserve_proportions'?{state:'passes'}:{state:'refused',error:{kind:'validation',message:'Model fitting changed since this model was prepared.',details:''}});
    render(<Harness from={withChoices({fit_mode:'match_target'})}/>);await change();expect(bar()).toHaveTextContent(CHANGED);
    fit(OWN);await act(async()=>{});expect(bar()).toHaveTextContent(IN_USE);
    fit(HERO);await act(async()=>{});expect(bar()).toHaveTextContent(READY);expect(screen.queryByText('Prepared output')).toBeNull();
    fit(OWN);await act(async()=>{});expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is in use where the check calls other values the same, also after a change and back',async()=>{
    for(const [made,now] of [[madeWith({physics_kinds:{tail:'tail'}}),{}],[madeWith({complete_mapping:true}),{fit_finger_curl:true}]] as const){
      saved(made);const view=render(<Harness from={withChoices(now)}/>);await change();expect(bar()).toHaveTextContent(IN_USE);
      fit(HERO);await act(async()=>{});expect(bar()).toHaveTextContent(READY);fit(OWN);await act(async()=>{});expect(bar()).toHaveTextContent(IN_USE);view.unmount();
    }
  });
  it('takes the bend of the fingers as it is where the record does not say it',async()=>{
    refuse('Model fitting changed since this model was prepared.');
    render(<Harness from={withChoices({fit_mode:'match_target',fit_finger_curl:false})}/>);await change();
    native.preparationHandoffCheck.mockResolvedValue({state:'passes'});fit(OWN);await act(async()=>{});expect(bar()).toHaveTextContent(IN_USE);
  });
});
it('says at a chosen file that the project keeps the one before until the check',async()=>{
  const FIRST='The project takes this file once it is checked. Until then it keeps first.blend, also when you save.',COPY='This file is read once you check it. Until then the project keeps the model it was prepared from, also when you save.';
  const view=render(<Harness from={{...prepared,preparation_source:first.source_original} as Project}/>),field=()=>screen.getByLabelText('Model file');
  const choose=(path:string)=>{fireEvent.change(field(),{target:{value:path}});fireEvent.blur(field());};
  expect(screen.queryByText(/The project takes this file/)).toBeNull();
  choose(second.source_original);expect(screen.getByText(FIRST)).toBeVisible();
  choose(first.source_original);expect(screen.queryByText(FIRST)).toBeNull();
  choose(second.source_original);fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));
  await vi.waitFor(()=>expect(head()).toHaveTextContent(meshes(second)));expect(screen.queryByText(/The project takes this file/)).toBeNull();
  view.unmount();
  // A project that names the app's own copy keeps its model, also where the chosen file is the one the copy is of.
  const own=render(<Harness from={prepared}/>);expect(screen.queryByText(COPY)).toBeNull();
  for(const file of [first.source_original,second.source_original]){choose(file);expect(screen.getByText(COPY)).toBeVisible();expect(screen.queryByText(FIRST)).toBeNull();}
  own.unmount();render(<Harness from={{...prepared,preparation_source:'',preparation_report:'',dmx:''} as Project}/>);
  choose(second.source_original);expect(screen.getByText('The project takes this file once it is checked. Until then saving does not keep it.')).toBeVisible();
});
describe('A choice that only a check of the model file brings into the model',()=>{
  const row=(name:string,type:string,status:string)=>({name,type,status,reason:status==='excluded'?'excluded by you':''});
  const scened=(status:string)=>({...first,analysis:{...first.analysis,scene:{policy:'',character_rig:'Armature',objects:[row('Armature','ARMATURE','character'),row('Hair','MESH',status)],notes:[],warning:''}}}) as unknown as PreparationAnalysis;
  const hidden={scene:{exclude:['Hair']}},file=first.source_original,turned=[90,0,0];
  beforeEach(()=>{native.preparationInspect.mockImplementation(async(project:Project)=>scened((project.preparation_options as PreparationOptions).scene?.exclude?.includes('Hair')?'excluded':'included'));});
  const prepare=async()=>{fireEvent.click(await screen.findByRole('button',{name:'Prepare model'}));await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledOnce());};
  const converted=()=>native.preparationConvert.mock.calls[0][1].analysis.scene.objects[1].status;
  /** The choices as a preparation leaves them. */
  const asLeft=async()=>{
    const view=render(<Harness from={{...prepared,preparation_source:'',preparation_report:'',dmx:''} as Project}/>);fireEvent.change(screen.getByLabelText('Model file'),{target:{value:file}});fireEvent.blur(screen.getByLabelText('Model file'));
    fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await prepare();const options=native.preparationConvert.mock.calls[0][2] as PreparationOptions;view.unmount();native.preparationInspect.mockClear();return options;
  };
  it('is read from the file before Prepare model on the card converts',async()=>{
    refuse('The scene objects changed since this model was prepared.');
    for(const made of [madeWith({},{checked_with:{scene:null,breast_motion:null,mode:'rigged_humanoid',rotation:[0,0,0]}}),madeWith()]){
      saved(made,scened('included'));const view=render(<Harness from={withChoices(hidden)}/>);await prepare();
      expect(native.preparationInspect).toHaveBeenCalledOnce();expect(native.preparationInspect.mock.calls[0].slice(1)).toEqual([file,made.checked_with?.rotation??turned]);
      expect(native.preparationInspect.mock.calls[0][0].preparation_options.scene).toEqual(hidden.scene);expect(converted()).toBe('excluded');
      view.unmount();native.preparationInspect.mockClear();native.preparationConvert.mockClear();
    }
  });
  it("reads the app's copy where the user's file is gone",async()=>{
    refuse('The scene objects changed since this model was prepared.');saved(madeWith(),scened('included'));native.validateAssetPath.mockRejectedValue(new Error('gone'));
    render(<Harness from={withChoices(hidden)}/>);await prepare();
    expect(native.preparationInspect.mock.calls[0][1]).toBe(first.source);expect(native.preparationInspect.mock.calls[0][0].preparation_options.scene).toEqual(hidden.scene);expect(converted()).toBe('excluded');
  });
  it('is read by itself in an opened preparation, and the model is in use again once it is brought back',async()=>{
    native.preparationHandoffCheck.mockImplementation(async(project:Project)=>(project.preparation_options as PreparationOptions).scene?.exclude?.length?{state:'refused',error:{kind:'validation',message:'The scene objects changed since this model was prepared.',details:''}}:{state:'passes'});
    const options=await asLeft();
    saved(madeWith(options),scened('included'));render(<Harness from={withChoices({...options,...hidden})}/>);await change();
    await vi.waitFor(()=>expect(head()).toHaveTextContent('1 kept, 1 set aside'),{timeout:3000});expect(bar()).toHaveTextContent(READY);
    fireEvent.click(screen.getByRole('button',{name:/^Scene objects/}));fireEvent.click(screen.getByRole('button',{name:'Reset choices'}));
    await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledTimes(2),{timeout:3000});await act(async()=>{});
    expect(head()).toHaveTextContent('2 kept, 0 set aside');expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is in use for an object brought in that is kept anyway, where the saved-model check passes',async()=>{
    // Set aside, checked, and ticked again as an earlier version stored it.
    const again={...await asLeft(),scene:{exclude:[],include:['Hair']}};saved(madeWith({...again,scene:undefined},{checked_with:{scene:null,breast_motion:null,mode:'rigged_humanoid',rotation:[0,0,0]}}),scened('included'));
    render(<Harness from={withChoices(again)}/>);await act(async()=>{});expect(card()).toHaveTextContent('Your model is prepared.');
    native.preparationHandoffCheck.mockClear();await change();expect(bar()).toHaveTextContent(IN_USE);expect(native.preparationHandoffCheck.mock.calls[0][0].preparation_options.scene).toEqual(again.scene);
    // That answer covers the list, so the file is not checked for it; a choice changed after that is.
    await act(async()=>{await new Promise(done=>setTimeout(done,1500));});expect(native.preparationInspect).not.toHaveBeenCalled();expect(bar()).toHaveTextContent(IN_USE);
    fireEvent.click(screen.getByRole('button',{name:/^Scene objects/}));fireEvent.click(screen.getByLabelText('Keep Hair'));await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledOnce(),{timeout:3000});await act(async()=>{});
  });
  it('is brought back by ticking an object set aside again, before and after the check of it',async()=>{
    const options=await asLeft();saved(madeWith(options),scened('included'));const from=withChoices(options);let stored=from;
    function Page(){const [project,setProject]=useState(from);stored=project;return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/>;}
    render(<Page/>);await change();fireEvent.click(screen.getByRole('button',{name:/^Scene objects/}));const hair=()=>screen.getByLabelText('Keep Hair'),scene=()=>(stored.preparation_options as PreparationOptions).scene;
    fireEvent.click(hair());expect(scene()).toEqual({exclude:['Hair'],include:[]});await act(async()=>{});expect(bar()).toHaveTextContent(READY);
    fireEvent.click(hair());await act(async()=>{});expect(scene()).toEqual({exclude:[],include:[]});expect(bar()).toHaveTextContent(IN_USE);
    fireEvent.click(hair());await vi.waitFor(()=>expect(head()).toHaveTextContent('1 kept, 1 set aside'),{timeout:3000});
    fireEvent.click(hair());expect(hair()).toBeChecked();expect(scene()).toEqual({exclude:[],include:[]});
    await vi.waitFor(()=>expect(head()).toHaveTextContent('2 kept, 0 set aside'),{timeout:3000});await act(async()=>{});expect(hair()).toBeChecked();expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is as before once an object that the check sets aside by itself is ticked and unticked again',async()=>{
    const options=await asLeft(),lamp=(on:boolean,reason='not attached to the character')=>({...first,analysis:{...first.analysis,scene:{policy:'',character_rig:'Armature',objects:[row('Armature','ARMATURE','character'),{name:'Hair',type:'MESH',status:on?'included':'excluded',reason:on?'character geometry':reason}],notes:[],warning:''}}}) as unknown as PreparationAnalysis;
    native.preparationInspect.mockImplementation(async(project:Project)=>{const scene=(project.preparation_options as PreparationOptions).scene;return scene?.exclude?.includes('Hair')?lamp(false,'excluded by you'):lamp(Boolean(scene?.include?.includes('Hair')));});
    saved(madeWith(options),lamp(false));native.preparationHandoffCheck.mockImplementation(async(project:Project)=>(project.preparation_options as PreparationOptions).scene?.include?.length?{state:'refused',error:{kind:'validation',message:'The scene objects changed since this model was prepared.',details:''}}:{state:'passes'});
    const from=withChoices(options);let stored=from;
    function Page(){const [project,setProject]=useState(from);stored=project;return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/>;}
    render(<Page/>);await change();fireEvent.click(screen.getByRole('button',{name:/^Scene objects/}));const box=()=>screen.getByLabelText('Keep Hair'),scene=()=>(stored.preparation_options as PreparationOptions).scene;
    const times=async(count:number)=>{await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledTimes(count),{timeout:3000});await act(async()=>{});await act(async()=>{});};
    expect(box()).not.toBeChecked();fireEvent.click(box());expect(scene()).toEqual({exclude:[],include:['Hair']});await times(1);expect(box()).toBeChecked();expect(bar()).toHaveTextContent(READY);
    // Unticked at once, and ticked and unticked before the next check.
    for(const on of [false,true,false]){fireEvent.click(box());if(on)expect(box()).toBeChecked();else expect(box()).not.toBeChecked();expect(scene()).toEqual({exclude:[],include:on?['Hair']:[]});}
    await times(2);expect(box()).not.toBeChecked();expect(bar()).toHaveTextContent(IN_USE);
  });
  it('is checked in the saved orientation on arrival, also as a renamed copy, and not another file',async()=>{
    native.preparationHandoffCheck.mockImplementation(async(project:Project)=>project.preparation_source===second.source_original?{state:'refused',error:{kind:'validation',message:'The model file or its preparation mode changed since this model was prepared.',details:''}}:{state:'passes'});
    const copy='D:\\models\\copy.blend';
    for(const [typed,from,turn] of [[file,prepared,turned],[copy,prepared,turned],['',{...prepared,preparation_source:copy} as Project,turned],[second.source_original,prepared,[0,0,0]]] as [string,Project,number[]][]){
      native.preparationInspect.mockClear();const view=render(<Harness from={from}/>);await act(async()=>{});
      if(typed){fireEvent.change(screen.getByLabelText('Model file'),{target:{value:typed}});fireEvent.blur(screen.getByLabelText('Model file'));}
      fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledOnce());await act(async()=>{});
      expect(native.preparationInspect.mock.calls[0].slice(1)).toEqual([typed||copy,turn]);view.unmount();
    }
  });
  it('is not read again where the check already had it',async()=>{
    saved(madeWith(hidden,{checked_with:{scene:{...hidden.scene,include:[]},breast_motion:null,mode:'rigged_humanoid',rotation:[0,0,0]}}),scened('excluded'));
    render(<Harness from={withChoices(hidden)}/>);await change();expect(bar()).toHaveTextContent(IN_USE);
    fireEvent.click(screen.getByRole('tab',{name:/^Fit & review/}));fireEvent.click(screen.getByRole('radio',{name:/^Match hero proportions/}));await prepare();
    expect(native.preparationInspect).not.toHaveBeenCalled();
  });
  it('is read once for breast motion on a model without breast bones, in the same session too; butt motion needs no check',async()=>{
    const toggle=(name:RegExp)=>{fireEvent.click(screen.getByRole('tab',{name:/^Moving parts/}));fireEvent.click(screen.getByRole('checkbox',{name}));};
    for(const opened of [false,true]){
      const view=render(<Harness from={opened?withChoices({breast_motion:true}):prepared}/>);await change();
      if(!opened)toggle(/breast bones/);else{fireEvent.click(screen.getByRole('tab',{name:/^Fit & review/}));fireEvent.click(screen.getByRole('radio',{name:/^Match hero proportions/}));}
      await prepare();expect(native.preparationInspect).toHaveBeenCalledOnce();expect(native.preparationInspect.mock.calls[0][0].preparation_options.breast_motion).toBe(true);
      native.preparationInspect.mockClear();native.preparationConvert.mockClear();view.unmount();
    }
    render(<Harness from={withChoices({butt_motion:true})}/>);await change();fireEvent.click(screen.getByRole('tab',{name:/^Fit & review/}));fireEvent.click(screen.getByRole('radio',{name:/^Match hero proportions/}));await prepare();
    expect(native.preparationConvert.mock.calls[0][2].butt_motion).toBe(true);expect(native.preparationInspect).not.toHaveBeenCalled();
  });
});
describe('The expression that a saved preparation was made with',()=>{
  const face=(weights:Record<string,number>,enabled=true)=>({enabled,mode:'static',weights}),baked=face({Joy:0.5,Smile:1});
  const withFace=(value:ReturnType<typeof face>|undefined)=>({...prepared,customization:{...prepared.customization,enabled:true,face:value}}) as unknown as Project;
  /** Changes the expression as the Shape keys tab does. */
  const choose=(value:ReturnType<typeof face>|undefined)=>act(async()=>shapes.props.changeExpression(value??face({},false),true));
  it('is told from a changed one, and brings the model back in use once chosen again, in any order of its shape keys',async()=>{
    for(const [made,changed,again] of [[baked,face({Joy:0.5}),face({Smile:1,Joy:0.5})],[baked,face({Joy:0.5,Smile:1},false),baked],[undefined,baked,face({Smile:1},false)],[undefined,baked,undefined]] as const){
      saved(madeWith({},made?{expression:made}:{}),{...first,analysis:{...first.analysis,morphs:['Joy','Smile'].map(name=>({name,mesh:'Body',shape:name,own:true}))}} as unknown as typeof first);
      native.preparationHandoffCheck.mockImplementation(async(project:Project)=>JSON.stringify(project.customization.face)===JSON.stringify(changed)?{state:'refused',error:{kind:'validation',message:'The attached props or the expression changed since the model was prepared. Open Prepare model.',details:''}}:{state:'passes'});
      const view=render(<Harness from={withFace(changed)}/>);await act(async()=>{});fireEvent.click(screen.getByRole('button',{name:'Reopen the last preparation'}));await act(async()=>{});expect(bar()).not.toHaveTextContent(IN_USE);
      await choose(again);expect(bar(),JSON.stringify([made,again])).toHaveTextContent(IN_USE);
      await choose(changed);expect(bar()).toHaveTextContent(READY);await choose(again);expect(bar()).toHaveTextContent(IN_USE);view.unmount();
    }
  });
  it('stays in use after Load and check only although the check before it was made without the expression',async()=>{
    saved(madeWith({},{expression:baked}));native.preparationInspect.mockResolvedValue({...first,geometry_customization:{props:[],face:baked}});
    render(<Harness from={withFace(baked)}/>);await change();expect(bar()).toHaveTextContent(IN_USE);
    fireEvent.click(screen.getByRole('button',{name:/^Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await act(async()=>{});expect(native.preparationInspect).toHaveBeenCalledOnce();await act(async()=>{});
    expect(bar()).toHaveTextContent(IN_USE);
  });
});
