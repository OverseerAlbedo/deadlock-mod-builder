import { readFileSync } from 'node:fs';
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { setLanguage } from '../i18n';
import { PreparationPage } from './PreparationPage';
import { REFUSALS, refusalOf } from './choicesChanged';
import type { PreparationAnalysis } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native=vi.hoisted(()=>({preparationInspect:vi.fn(),openFor:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationWeaponPreview:vi.fn(),preparationHandoffCheck:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('../dialogs',async original=>({...await original<typeof import('../dialogs')>(),openFor:native.openFor}));
const PARTS='The moving-part choices changed since this model was prepared. Open Prepare model and click Prepare model again before building.';
const FIT='Model fitting changed since this model was prepared. Open Prepare model and click Prepare model again before building or exporting a corrected scene.';
const MISSING='The prepared model file is missing or cannot be read (it was moved, renamed or deleted). Open Prepare model and click Prepare model again.';
const IN_USE='Your prepared model is in use',CHANGED='Your choices changed since this model was prepared';
const refused=(message:string)=>({state:'refused',error:{kind:'validation',message,details:message}});
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const output=(name:string)=>({dmx:`C:\\${name}.dmx`,blend:`C:\\${name}.blend`,report:`C:\\${name}.json`,textures:'',target_model:analysis.target_model,warnings:[]});
const start={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,dmx:'C:\\old.dmx',preparation_blend:'C:\\old.blend',preparation_report:'C:\\old.json',preparation_options:{fit_mode:'preserve_proportions'},model_input_mode:'rigged_humanoid'} as unknown as Project;
function Harness({from=start}:{from?:Project}){const [project,setProject]=useState(from);return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()} next={()=>undefined}/>;}
const bar=()=>document.querySelector<HTMLElement>('.studio-action-bar')!;
const buttons=()=>within(bar()).getAllByRole('button').map(button=>button.textContent);
async function reopen(name='Reopen the last preparation'){render(<Harness/>);fireEvent.click(screen.getByRole('button',{name}));await vi.waitFor(()=>expect(bar()).not.toBeNull());}
beforeEach(()=>{vi.clearAllMocks();native.preparationResume.mockResolvedValue({analysis,result:output('old')});native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output('new'));native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.validateAssetPath.mockImplementation(async(path:string)=>path);
  native.preparationHandoffCheck.mockImplementation(async(project:Project)=>project.dmx==='C:\\old.dmx'?refused(PARTS):{state:'passes'});
  native.preparationAccept.mockImplementation(async(project:Project,result:ReturnType<typeof output>)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});
afterEach(()=>act(()=>setLanguage('en')));

describe('A reopened preparation whose choices changed since the model was prepared',()=>{
  it('says so in the bar, offers Prepare model, and is in use again after it',async()=>{
    await reopen();
    expect(await within(bar()).findByText(CHANGED)).toBeVisible();
    // The build stops there: no green sign.
    expect(bar()).toHaveClass('attention');
    expect(within(bar()).getByText('The moving parts changed. Prepare model makes it again with your choices and uses it.')).toBeVisible();
    expect(screen.queryByText(IN_USE)).toBeNull();
    expect(buttons().slice(-3)).toEqual(['Fit & review','Check for problems','Prepare model']);
    expect(within(bar()).queryByRole('button',{name:/Continue/})).toBeNull();
    // Fit & review does not repeat the bar's buttons.
    fireEvent.click(within(bar()).getByRole('button',{name:'Fit & review'}));
    expect(screen.getAllByRole('button',{name:'Check for problems'})).toHaveLength(1);
    expect(screen.queryByRole('button',{name:'Prepare model again'})).toBeNull();
    fireEvent.click(within(bar()).getByRole('button',{name:'Prepare model'}));
    expect(await screen.findByText(IN_USE)).toBeVisible();
    await vi.waitFor(()=>expect(native.preparationHandoffCheck.mock.calls.at(-1)![0].dmx).toBe('C:\\new.dmx'));
    await act(async()=>{});
    expect(screen.getByText(IN_USE)).toBeVisible();expect(screen.queryByText(CHANGED)).toBeNull();
    expect(bar()).toHaveClass('ok');
    expect(within(bar()).getByRole('button',{name:/Continue to Appearance/})).toBeVisible();
  });
  const card=()=>document.querySelector<HTMLElement>('.prep-done')!;
  it('says so on the card before the preparation is opened and in Prepared output, from one answer',async()=>{
    render(<Harness/>);
    expect(await within(card()).findByText(CHANGED)).toBeVisible();
    expect(card()).toHaveTextContent('The moving parts changed. Prepare model makes it again with your choices and uses it.');
    expect(card()).not.toHaveTextContent('in use');
    expect(within(card()).getAllByRole('button').map(button=>button.textContent)).toEqual(['Prepare model','Change the preparation']);
    expect(within(card()).getByRole('button',{name:'Prepare model'})).toHaveClass('prep-primary');
    fireEvent.click(within(card()).getByRole('button',{name:'Change the preparation'}));
    const output=await screen.findByRole('region',{name:'Prepared output'});
    expect(within(output).getByText('This model was made with your earlier choices.')).toBeVisible();
    expect(within(output).queryByText(/ready to preview|then use it in your project/)).toBeNull();
    expect(within(output).getByRole('button',{name:'Show the result in the 3D view'})).toBeEnabled();
    // The bar says it at once: the answer is there, and it was asked for once.
    expect(within(bar()).getByText(CHANGED)).toBeVisible();await act(async()=>{});
    expect(native.preparationHandoffCheck).toHaveBeenCalledOnce();
  });
  it('prepares again from the card, and then shows the new model as ready',async()=>{
    render(<Harness/>);await within(card()).findByText(CHANGED);
    fireEvent.click(within(card()).getByRole('button',{name:'Prepare model'}));
    expect(await screen.findByText(IN_USE)).toBeVisible();
    expect(native.preparationResume).toHaveBeenCalledOnce();expect(native.preparationConvert).toHaveBeenCalledOnce();
    expect(screen.getByText('This model is in use in your project')).toBeVisible();expect(screen.queryByText('Your converted model is ready to preview')).toBeNull();expect(screen.queryByText(/earlier choices/)).toBeNull();
  });
  it('leaves the card at in use while the check passes, and asks nothing on a hidden page',async()=>{
    native.preparationHandoffCheck.mockResolvedValue({state:'passes'});
    const view=render(<Harness/>);await vi.waitFor(()=>expect(native.preparationHandoffCheck).toHaveBeenCalled());await act(async()=>{});
    expect(card()).toHaveTextContent('old.dmx is in use.');expect(within(card()).getByRole('button',{name:/Continue to Appearance/})).toBeVisible();
    view.unmount();native.preparationHandoffCheck.mockClear();
    render(<PreparationPage active={false} project={start} update={()=>undefined} busy={false} operate={async(_,task)=>task()}/>);
    await act(async()=>{await new Promise(done=>setTimeout(done,20));});expect(native.preparationHandoffCheck).not.toHaveBeenCalled();
  });
  it('says so for a changed fit too, and in Chinese',async()=>{
    native.preparationHandoffCheck.mockResolvedValue(refused(FIT));
    await reopen();expect(await within(bar()).findByText(CHANGED)).toBeVisible();
    await act(()=>setLanguage('zh-CN'));
    expect(screen.getByText('此模型是按你之前的选择制作的。')).toBeVisible();
    expect(within(bar()).getByText('准备此模型之后，你的选择有改动')).toBeVisible();
    expect(within(bar()).getByText('“准备模型”会按你的选择重新制作并使用它。')).toBeVisible();
  });
  it('says what a check found before it says that the choices changed',async()=>{
    await reopen();await within(bar()).findByText(CHANGED);
    native.preparationReview.mockResolvedValue([{tab:'mapping',message:'Choose a target.'}]);
    fireEvent.click(within(bar()).getByRole('button',{name:'Check for problems'}));
    expect(await within(bar()).findByText('Something needs your choice')).toBeVisible();
    expect(buttons().at(-1)).toBe('Prepare model');
  });
  it('stays in use when the check passes, has nothing to say or fails',async()=>{
    for(const answer of [async()=>({state:'passes'}),async()=>({state:'nothing'}),async()=>{throw new Error('no answer');}]){
      native.preparationHandoffCheck.mockClear();native.preparationHandoffCheck.mockImplementation(answer);
      const view=render(<Harness/>);fireEvent.click(screen.getByRole('button',{name:'Reopen the last preparation'}));
      await vi.waitFor(()=>expect(native.preparationHandoffCheck).toHaveBeenCalled());await act(async()=>{});
      expect(screen.getByText(IN_USE)).toBeVisible();expect(screen.queryByText(CHANGED)).toBeNull();view.unmount();
    }
  });
});

const AGAIN='This model has to be prepared again';
describe('A model in use that the build refuses for another reason',()=>{
  const card=()=>document.querySelector<HTMLElement>('.prep-done')!;
  const named=(root:HTMLElement)=>within(root).getAllByRole('button').map(button=>button.textContent);
  /** What Rust writes for each reason (a path or a second line in places). */
  const sentence=(says:string,of='attached prop 2')=>/^A file the model was prepared from (changed|is not where)/.test(says)?`${says}: C:\\props\\my hat.v2.blend (a file of ${of}). ${says.includes('changed')?'On Prepare model, click':'Put it back, or choose it again. If you choose it again, click'} Load and check only (under Model file & orientation), then click Prepare model.`:`${says.endsWith('attached prop ')?says+'2)':says}. Something to do.\nC:\\a detail`;
  it('never says in use nor offers Continue, on the card and in the bar, for any reason',async()=>{
    for(const known of [...REFUSALS,{says:'A sentence the page does not know',reason:null,way:'choices',of:undefined}]){
      const message=sentence(known.says,known.of==='garment'?'the added garment':undefined);native.preparationHandoffCheck.mockResolvedValue(refused(message));
      const main={prepare:'Prepare model',read:'Prepare automatically',choices:'Change the preparation'}[known.way as 'prepare'|'read'|'choices'];
      const title=REFUSALS.some(choice=>choice.says===known.says&&(choice.reason===null||choice.choice))?CHANGED:AGAIN;
      const view=render(<Harness/>);
      expect(await within(card()).findByText(title),known.says).toBeVisible();
      expect(card(),known.says).not.toHaveTextContent(/in use\.|Continue|Load and check only \(under/);
      expect(card().querySelector('.prep-primary'),known.says).toHaveTextContent(main);
      if(known.reason)expect(card()).toHaveTextContent(known.reason.replace('{file}','C:\\props\\my hat.v2.blend').replace('{number}','2'));
      if(known.says.startsWith('A sentence'))expect(card()).toHaveTextContent('A sentence the page does not know. Something to do.');
      fireEvent.click(screen.getByRole('button',{name:'Reopen the last preparation'}));
      await vi.waitFor(()=>expect(bar()).not.toBeNull());await act(async()=>{});
      expect(within(bar()).getByText(title),known.says).toBeVisible();expect(screen.queryByText(IN_USE)).toBeNull();
      expect(within(bar()).queryByRole('button',{name:/Continue/})).toBeNull();
      expect(bar().querySelector('.prep-primary'),known.says).toHaveTextContent(known.way==='read'?'Prepare automatically':'Prepare model');
      expect(screen.queryByText(/ready to preview/)).toBeNull();view.unmount();
    }
  },60000);
  it('reads the model again with its saved orientation, prepares it and uses it',async()=>{
    native.preparationHandoffCheck.mockImplementation(async(project:Project)=>project.dmx==='C:\\old.dmx'?refused(sentence('Clothing selection changed')):{state:'passes'});
    native.preparationResume.mockResolvedValue({analysis:{...analysis,rotation:[90,0,0]},result:output('old')});native.preparationInspect.mockResolvedValue({...analysis,rotation:[90,0,0]});
    render(<Harness/>);await within(card()).findByText(AGAIN);await act(async()=>{});
    expect(named(card())).toEqual(['Prepare automatically','Load and check only']);
    fireEvent.click(within(card()).getByRole('button',{name:'Prepare automatically'}));
    await vi.waitFor(()=>expect(native.preparationAccept).toHaveBeenCalledOnce());
    expect(native.preparationInspect.mock.calls[0].slice(1)).toEqual(['C:\\source.blend',[90,0,0]]);
    expect(await screen.findByText(IN_USE)).toBeVisible();
  });
  it('reads the model again where the saved preparation cannot be opened',async()=>{
    native.preparationHandoffCheck.mockResolvedValue(refused(sentence('The hero changed since this model was checked and prepared')));
    native.preparationResume.mockRejectedValue(new Error('the hero changed'));native.preparationInspect.mockResolvedValue(analysis);
    render(<Harness/>);await within(card()).findByText(AGAIN);
    fireEvent.click(within(card()).getByRole('button',{name:'Prepare automatically'}));
    await vi.waitFor(()=>expect(native.preparationAccept).toHaveBeenCalledOnce());
  });
  it.each(['The gun file changed since the model was checked','The gun file is not where it was when the model was checked'])('lets a missing model file or gun file be chosen first: %s',async says=>{
    native.preparationHandoffCheck.mockResolvedValue(refused(sentence(says)));
    native.validateAssetPath.mockImplementation(async(path:string)=>{if(path==='C:\\source.blend')throw new Error('missing');return path;});
    const view=render(<Harness/>);expect(await within(card()).findByRole('button',{name:'Choose the model file'})).toBeVisible();
    expect(card()).toHaveTextContent('Your model file is not where it was. Choose it again and the app prepares it.');view.unmount();
    native.validateAssetPath.mockImplementation(async(path:string)=>{if(path==='C:\\gone.blend')throw new Error('missing');return path;});
    native.openFor.mockResolvedValue('C:\\found.blend');
    render(<Harness from={{...start,preparation_options:{...start.preparation_options,weapon_source:'C:\\gone.blend'}} as Project}/>);
    const choose=await within(card()).findByRole('button',{name:'Choose the gun file'});
    expect(card().querySelector('.hint')!.textContent).toBe('Your gun file is not where it was. Choose it again first.');
    fireEvent.click(choose);
    // Then the model can be read again.
    expect(await within(card()).findByRole('button',{name:'Prepare automatically'})).toBeVisible();
    expect(native.preparationHandoffCheck.mock.calls.at(-1)![0].preparation_options.weapon_source).toBe('C:\\found.blend');
  });
  it('says of a model file or a gun file that is there that its kind cannot be used',async()=>{
    native.preparationHandoffCheck.mockResolvedValue(refused(sentence('The gun file changed since the model was checked')));
    const other=(bad:string)=>native.validateAssetPath.mockImplementation(async(path:string)=>{if(path===bad)throw {kind:'validation',message:'Unsupported file or folder',details:`${path} is not supported for Weapon`};return path;});
    other('C:\\source.blend');const view=render(<Harness/>);await within(card()).findByRole('button',{name:'Choose the model file'});
    expect(card()).toHaveTextContent('Your model file is of a kind that cannot be used. Choose another one and the app prepares it.');view.unmount();
    other('C:\\picture.png');
    render(<Harness from={{...start,preparation_options:{...start.preparation_options,weapon_source:'C:\\picture.png'}} as Project}/>);
    await within(card()).findByRole('button',{name:'Choose the gun file'});
    expect(card().querySelector('.hint')!.textContent).toBe('Your gun file is of a kind that cannot be used. Choose another one, or clear the field, first.');
  });
  it('says so for a game model file that the project needs prepared, and asks for the model file',async()=>{
    native.preparationHandoffCheck.mockResolvedValue(refused('Prepare this humanoid and accept its review before Analyze / Build.'));
    render(<Harness from={{...start,preparation_report:'',preparation_source:''} as Project}/>);
    expect(await within(card()).findByRole('button',{name:'Choose the model file'})).toBeVisible();
    expect(card()).not.toHaveTextContent('go straight');
  });
  it('leads to the place where the prop, the expression or the garment is chosen',async()=>{
    const openPlace=vi.fn(),HAT='C:\\props\\my hat.v2.blend',props={enabled:true,props:[{enabled:true,source:HAT}]},garment=(source:string)=>({enabled:true,source}),FILE='A file the model was prepared from changed since the model was checked',GONE='A file the model was prepared from is not where it was when the model was checked';
    const cases:[string,object,string|null][]=[['Clothing selection changed',{clothing:garment('C:\\coat.fbx')},'garment'],['The attached props or the expression changed since the model was prepared',{equipment:props},'props'],['The attached props or the expression changed since the model was prepared',{equipment:{...props,enabled:false}},'expression'],['The attached props were checked by an older version of the app',{equipment:props},'props'],
      [FILE,{equipment:props,clothing:garment('C:\\props\\coat.fbx')},'props'],['garment',{equipment:props,clothing:garment('C:\\coats\\coat.fbx')},'garment'],[GONE,{equipment:props,clothing:garment('C:\\props\\coat.fbx')},'props'],['A file the model was prepared from is no longer chosen, or is now another kind of file (the file of the added garment)',{equipment:props,clothing:garment('')},'garment'],['A file the model was prepared from is no longer chosen, or is now another kind of file (the file of attached prop ',{equipment:{enabled:true,props:[{enabled:true,source:''}]},clothing:garment('C:\\coat.fbx')},'props'],['garment gone',{equipment:props,clothing:garment('C:\\coats\\coat.fbx')},'garment'],['The hero changed since this model was checked and prepared',{equipment:props},null]];
    for(const [says,customization,place] of cases){
      openPlace.mockClear();native.preparationHandoffCheck.mockResolvedValue(refused(says==='garment'?sentence(FILE,'the added garment'):says==='garment gone'?sentence(GONE,'the added garment'):sentence(says)));
      const view=render(<PreparationPage project={{...start,customization} as unknown as Project} update={vi.fn()} busy={false} operate={async(_,task)=>task()} openPlace={openPlace}/>);
      await within(card()).findByRole('button',{name:'Prepare automatically'});const lead=within(card()).queryByRole('button',{name:/^Open the /});
      if(lead)fireEvent.click(lead);expect(openPlace.mock.calls.map(call=>call[0]),says).toEqual(place?[place]:[]);
      // A check that says the prop's number leads to that prop.
      if(lead&&says===FILE)expect(openPlace.mock.calls[0][1]).toBe('2');
      view.unmount();
    }
  });
  it('says whose file changed or is gone: the added garment, or the attached prop with its number',async()=>{
    const CHANGED='A file the model was prepared from changed since the model was checked: C:\\far\\cloth.png',GONE='A file the model was prepared from is not where it was when the model was checked: C:\\far\\cloth.png';
    const says=async(message:string)=>{native.preparationHandoffCheck.mockResolvedValue(refused(message));const view=render(<Harness/>);await within(card()).findByRole('button',{name:/Prepare automatically|自动准备/});const text=card().textContent!;view.unmount();return text;};
    const again=' On Prepare model, click Load and check only.',back=' Put it back, or choose it again.';
    expect(await says(`${CHANGED} (a file of the added garment).${again}`)).toContain('A file of the added garment changed: C:\\far\\cloth.png.');
    expect(await says(`${CHANGED} (a file of attached prop 2).${again}`)).toContain('A file of attached prop 2 changed: C:\\far\\cloth.png.');
    expect(await says(`${GONE} (a file of the added garment).${back}`)).toContain('A file of the added garment is not where it was: C:\\far\\cloth.png. Put it back or choose it again first.');
    expect(await says(`${GONE} (a file of attached prop 2).${back}`)).toContain('A file of attached prop 2 is not where it was: C:\\far\\cloth.png. Put it back or choose it again first.');
    await act(()=>setLanguage('zh-CN'));
    try{
      expect(await says(`${CHANGED} (a file of the added garment).${again}`)).toContain('添加的服装的某个文件有改动：C:\\far\\cloth.png。');
      expect(await says(`${GONE} (a file of attached prop 2).${back}`)).toContain('附加的道具 2 的某个文件已不在原来的位置：C:\\far\\cloth.png。请先把它放回原处或重新选择。');
    }finally{await act(()=>setLanguage('en'));}
  });
  it('leads there from the bar too, while the checked model is open',async()=>{
    const openPlace=vi.fn(),props={enabled:true,props:[{enabled:true,source:'C:\\props\\hat.blend'}]},garment={enabled:true,source:'C:\\coat.fbx'},FILE='A file the model was prepared from changed since the model was checked',GONE='A file the model was prepared from is not where it was when the model was checked',CHOSEN='A file the model was prepared from is no longer chosen, or is now another kind of file ';
    native.preparationInspect.mockResolvedValue(analysis);
    for(const [says,of,place,name] of [[FILE,'the added garment','garment','Open the added garment'],[FILE,'attached prop 1','props','Open the attached props'],[GONE,'the added garment','garment','Open the added garment'],[GONE,'attached prop 1','props','Open the attached props'],
      [`${CHOSEN}(the file of the added garment)`,undefined,'garment','Open the added garment'],[`${CHOSEN}(the file of attached prop `,undefined,'props','Open the attached props'],
      ['Clothing selection changed',undefined,'garment','Open the added garment'],['The attached props or the expression changed since the model was prepared',undefined,'props','Open the attached props'],['The hero changed since this model was checked and prepared',undefined,null,null]] as const){
      openPlace.mockClear();native.preparationHandoffCheck.mockResolvedValue(refused(sentence(says,of)));
      const view=render(<PreparationPage project={{...start,customization:{equipment:props,clothing:garment}} as unknown as Project} update={vi.fn()} busy={false} operate={async(_,task)=>task()} openPlace={openPlace}/>);
      fireEvent.click(await within(card()).findByRole('button',{name:'Load and check only'}));
      const bar=()=>document.querySelector<HTMLElement>('.studio-action-bar')!;
      await vi.waitFor(()=>expect(bar()).not.toBeNull());await vi.waitFor(()=>expect(bar().querySelector('.prep-primary')).not.toBeNull());await act(async()=>{});
      const lead=within(bar()).queryByRole('button',{name:/^Open the /});expect(lead?.textContent??null,says).toBe(name);
      if(lead)fireEvent.click(lead);expect(openPlace.mock.calls.map(call=>call[0])).toEqual(place?[place]:[]);view.unmount();
    }
  });
  it('reads the messages the app sends',()=>{
    const crate='src-tauri/crates/deadlock-preparation/src/';
    const said=(file:string,text:string)=>expect(readFileSync(crate+file,'utf8').includes(`"${text}"`),text).toBe(true);
    said('service.rs',PARTS);said('fitting.rs',FIT);said('service.rs',MISSING);
    const written=['service.rs','fitting.rs','choices.rs','provenance.rs','own_arms.rs'].map(file=>readFileSync(crate+file,'utf8')).join('\n');
    for(const {says} of REFUSALS)expect(written.includes(`"${says}`),says).toBe(true);
    // Every sentence about a changed choice has a row of its own, which says the choice.
    const [,count,list]=/SENTENCES: \[&str; (\d+)\] = \[([^\]]+)\]/.exec(readFileSync(crate+'choices.rs','utf8'))!,names=list.match(/[A-Z_]+/g)!;
    expect(names).toHaveLength(Number(count));
    for(const name of names){
      const message=new RegExp(`^pub const ${name}: &str = "(.+)";`,'m').exec(written)?.[1]??'';expect(message,name).not.toBe('');
      // The angles of a shape-key blink or mouth: the row says shorter what changed.
      const reason=name==='SHAPE_AMOUNT_CHANGED'?'The blink or mouth angle changed.':message.replace(' since this model was prepared','');
      expect(refusalOf(message),message).toMatchObject({reason,way:'prepare',choice:true});
    }
    // The path stands where the page reads it.
    for(const of of ['the added garment','attached prop {number}'])expect(written).toContain(`format!("{SOURCE_FILE_CHANGED}: {} (a file of ${of}). {CHECK_AGAIN}", path.display())`);for(const of of ['the added garment','attached prop {number}'])expect(written).toContain(`format!("{SOURCE_FILE_GONE}: {} (a file of ${of}). {PUT_BACK}", path.display())`);expect(written).toMatch(/CHECK_AGAIN: &str = "On Prepare model, click/);
    expect([PARTS,FIT].map(message=>refusalOf(message)?.reason)).toEqual(['The moving parts changed.',null]);expect(refusalOf(MISSING)?.way).toBe('prepare');
  });
});
