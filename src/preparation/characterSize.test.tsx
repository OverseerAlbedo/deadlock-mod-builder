// Fit & review → Proportions → Character size: the card, what it writes, and what a conversion says of the size.
import { useState } from 'react';
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { CheckResults } from './panels/CheckResults';
import { FitPanel, measuredLine } from './panels/FitPanel';
import { eyesAwayBySize, jointsChoice, nearestSize, otherSizeUsed, savedSize, sizeNotes } from './characterSize';
import { conversionChoices } from './conversionChoices';
import { FLOOR_CHOICES, legFitLine, type LegFitAudit, type PreparationAnalysis, type PreparationOptions, type PreparationResult } from './models';
import { preparedNoteRows } from './preparedNotes';
import { setLanguage } from '../i18n';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const projectWith=(options:PreparationOptions)=>({...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,preparation_options:options,model_input_mode:'rigged_humanoid'}) as unknown as Project;
const own:PreparationOptions={fit_mode:'preserve_proportions',fit_own_arms:true};
const leg=(extra:Partial<LegFitAudit>={}):LegFitAudit=>({policy:'leg-joint-fit-v1',mode:'pelvis',applied:true,body_scale:1,joint_offsets_inches:{knee_L:1.5,knee_R:1.5},knee_gap_at_90_degrees_inches:0,...extra});
const output={dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:analysis.target_model,warnings:[] as string[]};
const card=()=>screen.getByRole('group',{name:/^(Character size|角色大小)$/});
const box=()=>within(card()).getByRole<HTMLInputElement>('spinbutton');
const slider=()=>within(card()).getByRole<HTMLInputElement>('slider');

/** The panel by itself, its choices kept as the page keeps them. */
function Panel({start,result=null,heard}:{start:PreparationOptions;result?:Partial<PreparationResult>|null;heard?:(values:Partial<PreparationOptions>)=>void}){
  const [options,setOptions]=useState(start);
  const change=(values:Partial<PreparationOptions>)=>{heard?.(values);setOptions(now=>({...now,...values}));};
  return <FitPanel hero="Hero" weaponOnly={false} options={options} busy={false} changeOptions={change} floorChoices={FLOOR_CHOICES} floor="ankles" floorDefaultWay="ankles" setFloorReset={()=>{}} legsOnJoints={false} floorConflict={false} floorReset={false} preserving={options.fit_mode==='preserve_proportions'} legJoints={options.fit_leg_joints??'pelvis'} changeLegJoints={value=>change({fit_leg_joints:value as LegFitAudit['mode']})} legMeasured={null} analysis={analysis} followingCount={0} project={projectWith(options)} result={result?{...output,...result}:null} review={async()=>{}} prepareModel={async()=>{}} group={null} setGroup={()=>{}}/>;
}
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});
afterEach(async()=>{cleanup();localStorage.clear();await act(()=>setLanguage('en'));});

describe('the Character size card',()=>{
  it('starts at 100% and holds one value in the box and the slider',()=>{
    const heard=vi.fn();render(<Panel start={own} heard={heard}/>);
    expect([box().value,slider().value]).toEqual(['100','100']);
    expect([slider().min,slider().max]).toEqual(['80','125']);
    expect(card()).toHaveTextContent('80%100%125%');
    expect(card()).toHaveTextContent('Sized by the head joint’s height above the ankles. Hair and hats are not counted.');
    expect(screen.getByRole('tab',{name:/^Proportions/})).toHaveTextContent('Preserve, own arms · 100%');
    // While it moves both show it; it is written once, when it is let go.
    fireEvent.change(slider(),{target:{value:'107'}});fireEvent.change(slider(),{target:{value:'110'}});
    expect([box().value,slider().value]).toEqual(['110','110']);
    expect(heard).not.toHaveBeenCalled();
    fireEvent.pointerUp(slider());fireEvent.blur(slider());
    expect(heard.mock.calls).toEqual([[{fit_character_size:110,reviewed:false}]]);
    expect(screen.getByRole('tab',{name:/^Proportions/})).toHaveTextContent('· 110%');
    // With the keyboard: the slider when the key is let go, the box with Enter.
    fireEvent.change(slider(),{target:{value:'111'}});fireEvent.keyUp(slider(),{key:'ArrowRight'});
    expect(box().value).toBe('111');
    fireEvent.change(box(),{target:{value:'95'}});
    expect(slider().value).toBe('95');
    fireEvent.keyDown(box(),{key:'Enter'});
    expect(heard).toHaveBeenLastCalledWith({fit_character_size:95,reviewed:false});
    // The automatic size is stored as no choice.
    fireEvent.change(box(),{target:{value:'100'}});fireEvent.blur(box());
    expect(heard).toHaveBeenLastCalledWith({fit_character_size:undefined,reviewed:false});
  });
  it('corrects what is typed to the nearest end or whole percent when the box is left, and never writes it before',()=>{
    const heard=vi.fn();render(<Panel start={own} heard={heard}/>);
    for(const [typed,size] of [['300',125],['12',80],['110.4',110]] as const){
      heard.mockClear();
      fireEvent.change(box(),{target:{value:typed}});
      expect(heard).not.toHaveBeenCalled();
      fireEvent.blur(box());
      expect(heard.mock.calls).toEqual([[{fit_character_size:size,reviewed:false}]]);
      expect(box().value).toBe(String(size));
    }
    heard.mockClear();
    fireEvent.change(box(),{target:{value:''}});fireEvent.blur(box());
    expect(box().value).toBe('110');
    fireEvent.change(box(),{target:{value:'90'}});fireEvent.keyDown(box(),{key:'Escape'});fireEvent.blur(box());
    expect(box().value).toBe('110');
    expect(heard).not.toHaveBeenCalled();
  });
  it('is greyed with the reason under Match hero proportions and keeps the saved size',()=>{
    render(<Panel start={{fit_mode:'match_target',fit_character_size:110}} result={{leg_fit:leg({body_scale:1.2})}}/>);
    expect(box()).toBeDisabled();expect(slider()).toBeDisabled();
    expect([box().value,slider().value]).toEqual(['110','110']);
    expect(card()).toHaveTextContent('Not used with Match hero proportions: the hero’s joints set the character’s height there.');
    expect(card()).not.toHaveTextContent('Sized by');
    expect(within(card()).queryByRole('note')).toBeNull();
    expect(within(card()).queryByRole('status')).toBeNull();
    expect(screen.getByRole('tab',{name:/^Proportions/})).toHaveTextContent('Match hero');
  });
  it('advises the Leg joints choice that keeps the joints on the hero’s, and chooses it',()=>{
    const heard=vi.fn();render(<Panel start={{...own,fit_character_size:110}} heard={heard}/>);
    const advice=within(card()).getByRole('note');
    expect(advice).toHaveTextContent('With this Leg joints choice, the size also moves the hips, knees and ankles against the hero’s joints; “Hip joints, and legs on the hero’s joints (no resizing)” keeps them on the joints at any size.');
    fireEvent.click(within(advice).getByRole('button'));
    expect(heard).toHaveBeenLastCalledWith({fit_leg_joints:'joints'});
    expect(within(card()).queryByRole('note')).toBeNull();
  });
  it('leaves its advice out while the check results advise the Leg joints, and shows it otherwise',()=>{
    const page=(band:object|null)=><><Panel start={{...own,fit_character_size:110}}/>{band&&<CheckResults issues={[]} reviewKey="a" currentKey="a" setMatchesOpen={()=>{}} setPanel={()=>{}} jump={()=>{}} chooseJoints={()=>{}} {...band}/>}</>;
    const advice=()=>screen.queryAllByRole('note').map(note=>note.closest('.prep-check-results')?'below':'card');
    const {rerender}=render(page(null));
    expect(advice()).toEqual(['card']);
    for(const band of [{shortLegs:true},{pelvisAway:.08}]){
      rerender(page(band));
      expect(advice()).toEqual(['below']);
      rerender(page({}));
      expect(advice()).toEqual(['card']);
    }
    rerender(page({shortLegs:true}));
    rerender(page(null));
    expect(advice()).toEqual(['card']);
  });
  it('names a choice that keeps the resizing, and none where the joints stay on the hero’s',()=>{
    const at=(extra:PreparationOptions,fitted=false)=>jointsChoice({...own,fit_character_size:110,...extra},fitted);
    expect([at({}),at({fit_leg_joints:'hips'}),at({fit_leg_joints:'scaled'})]).toEqual(['joints','joints','scaled_joints']);
    expect([at({fit_leg_joints:'joints'}),at({fit_leg_joints:'scaled_joints'}),at({fit_character_size:100}),at({fit_mode:'match_target'}),at({},true)]).toEqual([null,null,null,null,null]);
  });
  it('says the size really used only where the fit resizes the character too',()=>{
    const {unmount}=render(<Panel start={{...own,fit_leg_joints:'scaled',fit_character_size:110}} result={{leg_fit:leg({mode:'scaled',body_scale:1.2045,character_size:110})}}/>);
    expect(within(card()).getByRole('status')).toHaveTextContent('The last conversion made the character 132%: this Leg joints choice resizes it too.');
    unmount();
    const plain=render(<Panel start={{...own,fit_character_size:110}} result={{leg_fit:leg({character_size:110})}}/>);
    expect(within(card()).queryByRole('status')).toBeNull();
    plain.unmount();
    render(<Panel start={own} result={{leg_fit:leg({applied:false,body_scale:.9})}}/>);
    expect(within(card()).getByRole('status')).toHaveTextContent('90%: the fit for this hero’s unusual proportions resizes it too.');
    expect(otherSizeUsed(null)).toBeNull();
  });
  it('folds its explanation behind a “?” in Short, the reason and the advice stay',()=>{
    localStorage.setItem('dmb.explanations','short');
    const {unmount}=render(<Panel start={{...own,fit_character_size:110}}/>);
    expect(card()).not.toHaveTextContent('Sized by');
    expect(within(card()).getByRole('note')).toBeVisible();
    fireEvent.click(within(card()).getByRole('button',{name:'Character size'}));
    expect(document.querySelector('.studio-explain-pop')).toHaveTextContent('Hair and hats are not counted.');
    unmount();
    render(<Panel start={{fit_mode:'match_target'}}/>);
    expect(card()).toHaveTextContent('Not used with Match hero proportions');
    expect(within(card()).queryByRole('button')).toBeNull();
  });
  it('reads in Chinese in every state',async()=>{
    await act(()=>setLanguage('zh-CN'));
    const scaled={...own,fit_leg_joints:'scaled' as const,fit_character_size:110};
    for(const [start,result] of [[scaled,{leg_fit:leg({mode:'scaled',body_scale:1.2,character_size:110})}],[{fit_mode:'match_target' as const},null],[own,{leg_fit:leg({applied:false,body_scale:.9})}]] as const){
      const {unmount}=render(<Panel start={start} result={result}/>);
      expect(card().textContent).not.toMatch(/[A-Za-z]{3}/);
      expect(card()).toHaveTextContent('角色大小');
      unmount();
    }
  });
});

describe('Character size as a choice of the conversion',()=>{
  function Page({start}:{start:Project}){const [project,setProject]=useState(start);return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/>;}
  const convert=async()=>{fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');};
  it('is sent with the conversion; another size asks for a new one and the same size brings the last one back',async()=>{
    render(<Page start={projectWith(own)}/>);
    fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    const to=async(size:string)=>{await act(async()=>{fireEvent.change(box(),{target:{value:size}});fireEvent.blur(box());});};
    await convert();
    expect(native.preparationConvert.mock.calls.at(-1)![2].fit_character_size).toBeUndefined();
    await to('110');
    expect(screen.queryByText('Prepared output')).toBeNull();
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    await to('100');
    expect(screen.getByText('Prepared output')).toBeVisible();
    await to('110');await convert();
    expect(native.preparationConvert.mock.calls.at(-1)![2]).toMatchObject({fit_character_size:110});
  });
  it('reads as 100 when never chosen and under Match hero proportions',()=>{
    const size=(options:PreparationOptions)=>conversionChoices(projectWith(options)).fit_character_size;
    expect([size(own),size({...own,fit_character_size:100}),size({...own,fit_character_size:110}),size({fit_mode:'match_target',fit_character_size:110}),size({fit_character_size:110})]).toEqual([100,100,110,100,100]);
    expect([savedSize({}),savedSize({fit_character_size:110}),nearestSize(79.6),nearestSize(126)]).toEqual([100,110,80,125]);
  });
});

describe('what a conversion says of the size',()=>{
  it('shows the size really used in the lines of the last conversion',()=>{
    expect(legFitLine(leg({character_size:110}))).toContain('Character size 110%.');
    expect(legFitLine(leg({mode:'scaled',body_scale:1.2045,character_size:110}))).toContain('Character size 132%.');
    expect(legFitLine(leg())).toContain('Character size 100%.');
    const lines={knees:'Knees.',shoulders:'Shoulders.',size:132};
    expect(measuredLine('proportions',lines)?.text).toBe('Shoulders. Character size 132%.');
    expect(measuredLine('arms',lines)?.text).toBe('Shoulders.');
    expect(measuredLine('proportions',{...lines,shoulders:null})?.text).toBe('Knees.');
  });
  const far={eyes_inches:6.7,up_inches:6.7,character_size:115,eyes_inches_at_100:2.1};
  it('names the size for own arms and eyes only where it alone is the cause',()=>{
    expect(eyesAwayBySize(far)).toBe(115);
    expect([eyesAwayBySize({...far,eyes_inches_at_100:5.4}),eyesAwayBySize({...far,eyes_inches_at_100:null}),eyesAwayBySize({...far,eyes_inches:3}),eyesAwayBySize({eyes_inches:6.7,up_inches:6.7}),eyesAwayBySize(null)]).toEqual([null,null,null,null,null]);
    const face:PreparationOptions={...own,face_follows_hero:true};
    const result={...output,own_arms_fallback:{reason:'reach' as const,character_size:115},face_reach:far};
    const notes=sizeNotes(result,face,'Hero');
    expect(notes).toEqual(['Character size 115% kept your model’s own arms from reaching the hero’s hands, so the app fitted the arms to the hero. At 100% they reach.',
      'Your character’s eyes sit about 7 in from Hero’s, so the eyes and the blink were left out. Character size 115% is the cause: at 100% they sit near enough.']);
    // Worth a look, one row each; eyes that were not asked to follow are not named.
    expect(preparedNoteRows(notes).map(row=>[row.group,row.note])).toEqual(notes.map(note=>['look',note]));
    expect(sizeNotes(result,own,'Hero')).toHaveLength(1);
    expect(sizeNotes({...output,own_arms_fallback:{reason:'reach'},face_reach:{...far,character_size:undefined}},face,'Hero')).toEqual([]);
  });
  it('shows them under Arms and in Prepared output, in Chinese too',async()=>{
    render(<Panel start={{...own,fit_character_size:115}} result={{own_arms_fallback:{reason:'reach',character_size:115}}}/>);
    expect(document.querySelector('.prep-fit-arms-notice')).toHaveTextContent('Character size 115% kept your model’s own arms');
    cleanup();
    native.preparationConvert.mockResolvedValue({...output,own_arms_fallback:{reason:'reach',character_size:115}});
    function Page(){const [project,setProject]=useState(projectWith({...own,fit_character_size:115}));return <PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()}/>;}
    render(<Page/>);
    fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(screen.getByRole('region',{name:'Worth a look'})).toHaveTextContent('Character size 115% kept your model’s own arms');
    await act(()=>setLanguage('zh-CN'));
    expect(document.querySelector('.prep-output-look')).toHaveTextContent('角色大小为 115% 时');
    expect(sizeNotes({...output,own_arms_fallback:{reason:'reach',character_size:115},face_reach:far},{...own,face_follows_hero:true},'英雄').join('')).not.toMatch(/[A-Za-z]{3}/);
  });
});
