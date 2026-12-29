import { useState } from 'react';
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MIRROR_KEY, setLanguage, t } from '../i18n';
import { measuredLine } from './panels/FacePanel';
import { PreparationPage } from './PreparationPage';
import { BETA, BETA_NOTE, BLINK_DEGREES, EYES, EYES_REACH_INCHES, JAW, eyesAway, LIPS_FOLLOW, SHAPE_BLINK_DEGREES, closedDegrees, faceChoices, lipsCheck, opensMouth, withMotion, faceRows, heroFace, movesHero, withoutFace } from './faceInGame';
import type { PreparationAnalysis, PreparationOptions } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));

const BILLY='models/heroes_wip/punkgoat/punkgoat.vmdl';
const target=sourceFixture.target as unknown as PreparationAnalysis['target'];
const head=target.find(bone=>bone.name==='head')??target[target.length-1];
const faceBone=(name:string)=>({...head,name,parent:head.name});
const base={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:`${BILLY}_c`,target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const withFaceBones=(names:string[])=>({...base,target:[...target,...names.map(faceBone)]}) as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,hero_name:'Billy',original_model:BILLY,preparation_source:base.source_original,preparation_options:{},model_input_mode:'rigged_humanoid'} as unknown as Project;
const updates=vi.fn();
function Harness({start=initial}:{start?:Project}){const[project,setProject]=useState(start);return <><PreparationPage project={project} update={next=>{updates(next);setProject(next);}} busy={false} operate={async(_,task)=>task()}/><output data-testid="project">{JSON.stringify(project)}</output></>;}
const current=()=>JSON.parse(screen.getByTestId('project').textContent!) as Project;
const saved=()=>current().preparation_options as PreparationOptions;
async function openFace(){
  fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));
  await screen.findByRole('tablist',{name:'Preparation review sections'});
  fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
  fireEvent.click(screen.getByRole('tab',{name:/^Face in the game/}));
}
const row=(name:string)=>screen.getByRole('region',{name});
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(withFaceBones(['jaw_0','eye_0_L','eye_0_R']));native.preparationSuggest.mockImplementation(async()=>base.suggestions);native.preparationReview.mockResolvedValue([]);
  native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));});

describe('Face in the game: the saved choices',()=>{
  it('every row off removes the three keys, so a project saves as before the feature',()=>{
    expect(faceRows({})).toEqual({jaw:false,eyes:false,blink:false});
    expect(faceChoices({face_follows_hero:true,face_bones:{jaw:'Jaw'},face_blink:{}},{jaw:false,eyes:false,blink:false})).toEqual({face_follows_hero:undefined,face_bones:undefined,face_blink:undefined});
  });
  it('a row off leaves its parts out, a row on keeps the user’s own bone, and the blink keeps its settings',()=>{
    const jaw=faceChoices({},{jaw:true,eyes:false,blink:false});
    expect(jaw).toEqual({face_follows_hero:true,face_bones:{eye_L:'',eye_R:'',lid_L:'',lid_R:''},face_blink:undefined});
    expect(faceRows(jaw as PreparationOptions)).toEqual({jaw:true,eyes:false,blink:false});
    const all=faceChoices({face_bones:{jaw:'MyJaw',eye_L:''},face_blink:{every_seconds:6}},{jaw:true,eyes:true,blink:true});
    expect(all).toEqual({face_follows_hero:true,face_bones:{jaw:'MyJaw'},face_blink:{every_seconds:6}});
    expect(faceRows(all as PreparationOptions)).toEqual({jaw:true,eyes:true,blink:true});
  });
  it('the face’s own matches are taken out before a refresh, so a part switched off goes back to the head',()=>{
    const options:PreparationOptions={mapping:{Jaw:'jaw_0',Teeth:'jaw_0',LeftEye:'eye_L',Spine:'spine_0'},mapping_anchors:{Teeth:'Jaw',Hair:'Head'}};
    expect(withoutFace(options)).toEqual({mapping:{Spine:'spine_0'},mapping_anchors:{Hair:'Head'}});
  });
  it('the facts are measured per hero: Billy’s jaw moves, his eyes do not, and he has no eyelids',()=>{
    const billy=heroFace(`${BILLY.toUpperCase()}_c`)!;
    expect(billy.hero).toBe('Billy');
    expect(billy.jaw!.clips).toBeGreaterThan(0);
    expect(billy.eyes!.clips).toBe(0);
    expect(billy.lids??null).toBeNull();
    expect(heroFace('models/heroes_staging/haze/haze.vmdl')!.jaw??null).toBeNull();
    expect(heroFace('models/not/a/hero.vmdl')).toBeNull();
  });
});

describe('Fit & review → Face in the game (Beta)',()=>{
  it('is one chip with the Beta label and note, every row off, and says per row what the hero’s own animations do',async()=>{
    render(<Harness/>);await openFace();
    expect(screen.getByRole('tab',{name:/^Face in the game/})).toHaveTextContent('Off');
    expect(screen.getByText(BETA)).toHaveClass('studio-badge');
    expect(screen.getByText(BETA_NOTE)).toBeVisible();
    const mouth=row('Mouth');
    expect(within(mouth).getByRole('checkbox',{name:'Mouth follows Billy’s jaw'})).not.toBeChecked();
    expect(within(mouth).getByText('Works in the game')).toBeVisible();
    expect(within(mouth).getByText(/Billy’s jaw moves in \d+ of Billy’s animations/)).toBeVisible();
    const eyes=row('Eyes');
    expect(within(eyes).getByText('Not moved by Billy’s animations')).toBeVisible();
    const blink=row('Blink');
    expect(within(blink).getByRole('checkbox',{name:'Blink'})).toBeDisabled();
    expect(within(blink).getByText('Nothing to follow')).toBeVisible();
    expect(within(blink).getByText(/Billy has no eyelid bones of its own/)).toBeVisible();
    expect(Object.keys(saved()).filter(key=>key.startsWith('face_'))).toEqual([]);
  });
  it('switching the mouth on stores the choice and refreshes the matches with it; off removes every key again',async()=>{
    render(<Harness/>);await openFace();
    native.preparationSuggest.mockClear();
    fireEvent.click(within(row('Mouth')).getByRole('checkbox',{name:'Mouth follows Billy’s jaw'}));
    await waitFor(()=>expect(native.preparationSuggest).toHaveBeenCalledOnce());
    expect(native.preparationSuggest.mock.calls[0][1]).toMatchObject({face_follows_hero:true,face_bones:{eye_L:'',eye_R:'',lid_L:'',lid_R:''}});
    await waitFor(()=>expect(saved().face_follows_hero).toBe(true));
    expect(screen.getByRole('tab',{name:/^Face in the game/})).toHaveTextContent('Jaw');
    fireEvent.click(within(row('Mouth')).getByRole('checkbox',{name:'Mouth follows Billy’s jaw'}));
    await waitFor(()=>expect(saved().face_follows_hero).toBeUndefined());
    expect(Object.keys(saved()).filter(key=>key.startsWith('face_'))).toEqual([]);
  });
  it('a hero without face bones offers nothing to follow; the shape keys stay as the expression',async()=>{
    native.preparationInspect.mockResolvedValue({...base,target_model:'models/heroes_staging/haze/haze.vmdl_c',analysis:{...base.analysis,morphs:[{name:'Face/Blink',mesh:'Face',shape:'Blink',own:true}]}});
    render(<Harness start={{...initial,hero_name:'Haze',original_model:'models/heroes_staging/haze/haze.vmdl'} as Project}/>);await openFace();
    for(const [name,label] of [['Mouth','Mouth follows Haze’s jaw'],['Eyes','Eyes follow Haze’s eyes'],['Blink','Blink']]){
      expect(within(row(name)).getByRole('checkbox',{name:label})).toBeDisabled();
      expect(within(row(name)).getByText('Nothing to follow')).toBeVisible();
    }
    expect(within(row('Shape keys during a match')).getByText('Stays as the expression')).toBeVisible();
  });
  it('a hero with eyelid bones that the app does not move offers the blink only in the animations the app makes',async()=>{
    native.preparationInspect.mockResolvedValue({...withFaceBones(['jaw','eye_L','eye_R','lid_upper_mid_pivot_L','lid_upper_mid_pivot_R']),target_model:'models/heroes_wip/mcginnis/mcginnis.vmdl_c'});
    render(<Harness start={{...initial,hero_name:'McGinnis',original_model:'models/heroes_wip/mcginnis/mcginnis.vmdl'} as Project}/>);await openFace();
    const blink=row('Blink');
    expect(within(blink).getByText('Only in animations the app makes')).toBeVisible();
    expect(within(blink).getByText(/This mod makes no animation from your own animations yet/)).toBeVisible();
    expect(screen.queryByRole('checkbox',{name:/The app moves/})).toBeNull();
    fireEvent.click(within(blink).getByRole('checkbox',{name:'Blink'}));
    await waitFor(()=>expect(saved().face_blink).toEqual({}));
    expect(saved().face_bones).toEqual({jaw:'',eye_L:'',eye_R:''});
    expect(within(row('Eyes')).getByText('Works in the game')).toBeVisible();
  });
});

describe('the badge of a part the hero’s animations do not move',()=>{
  afterEach(async()=>{await act(()=>setLanguage('en'));localStorage.removeItem(MIRROR_KEY);});
  it('reads as the English does in Chinese, without an “it” the row does not name',async()=>{
    await act(()=>setLanguage('zh-CN'));
    expect(t('Not moved by {hero}’s animations',{hero:'盖斯特夫人'})).toBe('不受盖斯特夫人的动画驱动');
  });
});

describe('the measured angle of a face part',()=>{
  afterEach(async()=>{await act(()=>setLanguage('en'));localStorage.removeItem(MIRROR_KEY);});
  const part=(widest:number)=>({bones:['jaw'],clips:3,typical_degrees:12,widest_degrees:widest,widest_clip:'clip'});
  it('gives the widest angle only below 90°, for the jaw and the eyes',async()=>{
    expect(measuredLine('jaw','works',part(40.3),'Hero')).toContain('about 12° (up to 40°).');
    expect(measuredLine('eyes','works',part(89.4),'Hero')).toContain('about 12° (up to 89°).');
    for(const widest of [90,180]){
      expect(measuredLine('jaw','works',part(widest),'Hero')).toBe('Hero’s jaw moves in 3 of Hero’s animations, about 12°. Your model’s mouth opens and closes there with it.');
      expect(measuredLine('eyes','works',part(widest),'Hero')).toBe('Hero’s eyes move in 3 of Hero’s animations, about 12°. Your model’s eyes turn there with them.');
    }
    await act(()=>setLanguage('zh-CN'));
    expect(measuredLine('jaw','works',part(40),'Hero')).toContain('（最大 40°）');
    for(const face of ['jaw','eyes'] as const){
      const line=measuredLine(face,'works',part(180),'Hero');
      expect(line).toContain('12°');
      expect(line).not.toMatch(/最大|180/);
    }
  });
  it('a part the hero leaves still but the app moves is said so, in Chinese too',async()=>{
    expect(measuredLine('jaw','still',null,'Hero')).toMatch(/mouth stays as it is/);
    await act(()=>setLanguage('zh-CN'));
    expect(measuredLine('jaw','still',null,'Hero',true)).toBe('Hero 有下颌骨骼，但 Hero 自己的动画都不会驱动它：只有应用会移动它，设置见下方。');
    expect(measuredLine('eyes','still',null,'Hero',true)).toContain('只有应用会移动它们');
  });
});

const ABRAMS='models/heroes_wip/abrams/abrams.vmdl';
const abrams={...initial,hero_name:'Abrams',original_model:ABRAMS} as Project;
describe('Face in the game: the movement the app adds to the hero’s own animations (Beta)',()=>{
  beforeEach(()=>{native.preparationInspect.mockResolvedValue({...withFaceBones(['jaw','eye_L','eye_R','lid_upper_mid_pivot_L','lid_upper_mid_pivot_R']),target_model:`${ABRAMS}_c`});});
  it('is offered for the listed heroes only, and a row switched off drops its amount',()=>{
    expect(movesHero(`${ABRAMS.toUpperCase()}_c`)).toBe(true);
    expect(movesHero(BILLY)).toBe(false);
    const options:PreparationOptions={face_follows_hero:true,face_motion:{eyes_degrees:12,jaw_degrees:6}};
    expect(faceChoices(options,{jaw:true,eyes:true,blink:false}).face_motion).toEqual({eyes_degrees:12,jaw_degrees:6});
    expect(faceChoices(options,{jaw:true,eyes:false,blink:false}).face_motion).toEqual({jaw_degrees:6});
    expect(faceChoices(options,{jaw:false,eyes:false,blink:false}).face_motion).toBeUndefined();
    expect(EYES.start).toBeGreaterThanOrEqual(EYES.min);expect(JAW.start).toBeLessThanOrEqual(JAW.max);
  });
  it('a hero the app does not move has no such choice',async()=>{
    native.preparationInspect.mockResolvedValue(withFaceBones(['jaw_0','eye_0_L','eye_0_R']));
    render(<Harness/>);await openFace();
    fireEvent.click(within(row('Mouth')).getByRole('checkbox',{name:'Mouth follows Billy’s jaw'}));
    await waitFor(()=>expect(saved().face_follows_hero).toBe(true));
    expect(screen.queryByRole('checkbox',{name:/The app moves/})).toBeNull();
    expect(screen.queryByText(/cannot be used together/)).toBeNull();
  });
  it('says plainly what the movement does, and each part starts off and keeps its amount',async()=>{
    render(<Harness start={abrams}/>);await openFace();
    expect(screen.getByText(/while moving, the face moves less than standing still/i)).toBeVisible();
    expect(screen.getByText(/a blink can show as half a blink/)).toBeVisible();
    expect(screen.getByText(/A mod that replaces Abrams’s animations cannot be used together with this/)).toBeVisible();
    expect(screen.getByText(/The mod grows by about 3 MB/)).toBeVisible();
    // Abrams’s widest eye turn is a measured outlier (180°): the line gives the usual angle only.
    expect(within(row('Eyes')).getByText(/Abrams’s eyes move in \d+ of Abrams’s animations, about \d+°\. /)).toBeVisible();
    expect(screen.queryByRole('checkbox',{name:/The app moves/})).toBeNull();
    fireEvent.click(within(row('Mouth')).getByRole('checkbox',{name:'Mouth follows Abrams’s jaw'}));
    await waitFor(()=>expect(saved().face_follows_hero).toBe(true));
    const mouth=()=>within(row('Mouth')).getByRole('checkbox',{name:'The app moves the mouth: it opens a little now and then'});
    expect(mouth()).not.toBeChecked();
    expect(saved().face_motion).toBeUndefined();
    native.preparationSuggest.mockClear();
    fireEvent.click(mouth());
    await waitFor(()=>expect(saved().face_motion).toEqual({jaw_degrees:JAW.start}));
    expect(native.preparationSuggest).not.toHaveBeenCalled();
    expect(within(row('Mouth')).getByText('Moved by the app')).toBeVisible();
    // Abrams’s own animations leave the jaw still: the row’s line says what moves it now, as the badge does.
    expect(within(row('Mouth')).queryByText(/mouth stays as it is/)).toBeNull();
    expect(within(row('Mouth')).getByText('Abrams has a jaw bone, but none of Abrams’s own animations moves it: only the app moves it, as set below.')).toBeVisible();
    expect(measuredLine('eyes','still',null,'Hero',true)).toBe('Hero has eye bones, but none of Hero’s own animations moves them: only the app moves them, as set below.');
    fireEvent.change(within(row('Mouth')).getByRole('spinbutton',{name:'How far the mouth opens (degrees)'}),{target:{value:'9'}});
    await waitFor(()=>expect(saved().face_motion).toEqual({jaw_degrees:9}));
    fireEvent.click(mouth());
    await waitFor(()=>expect(saved().face_motion).toBeUndefined());
  });
  it('the blink works in the hero’s own animations too',async()=>{
    render(<Harness start={abrams}/>);await openFace();
    const blink=row('Blink');
    expect(within(blink).getByText('Works in the game')).toBeVisible();
    expect(within(blink).getByText(/the app adds the blink to Abrams’s own animations/)).toBeVisible();
  });
});

describe('Face in the game: a blink from the model’s shape key (Beta)',()=>{
  const lidless={...withFaceBones(['jaw','eye_L','eye_R','lid_upper_mid_pivot_L','lid_upper_mid_pivot_R']),target_model:`${ABRAMS}_c`,analysis:{...base.analysis,morphs:[{name:'Face/Blink',mesh:'Face',shape:'Blink',own:true},{name:'Gun/Fold',mesh:'Gun',shape:'Fold',own:false}]}} as PreparationAnalysis;
  it('is offered on a listed hero when the model has no eyelid bones, off until chosen, and leaves with the blink',async()=>{
    native.preparationInspect.mockResolvedValue(lidless);
    render(<Harness start={abrams}/>);await openFace();
    expect(screen.queryByRole('combobox',{name:'Blink from your model’s shape key'})).toBeNull();
    fireEvent.click(within(row('Blink')).getByRole('checkbox',{name:'Blink'}));
    await waitFor(()=>expect(saved().face_blink).toEqual({}));
    const choice=within(row('Blink')).getByRole('combobox',{name:'Blink from your model’s shape key'});
    expect(saved().face_blink_shape).toBeUndefined();
    expect(within(choice).getAllByRole('option').map(o=>o.textContent)).toEqual(['None','Face/Blink']);
    expect(within(row('Blink')).getByText(/Only the upper lids move, and up close the lid turns as one piece/)).toBeVisible();
    const degrees=()=>within(row('Blink')).getByLabelText('How far the lids close (degrees)') as HTMLInputElement;
    expect(degrees().value).toBe(String(BLINK_DEGREES));
    fireEvent.change(choice,{target:{value:'Face/Blink'}});
    await waitFor(()=>expect(saved().face_blink_shape).toBe('Face/Blink'));
    expect(degrees().value).toBe(String(SHAPE_BLINK_DEGREES));
    expect(saved().face_blink).toEqual({});
    expect(within(row('Blink')).getByText(/starts at 60 degrees, the most it allows/)).toBeVisible();
    expect(saved().reviewed).toBe(false);
    expect(within(row('Blink')).queryByRole('combobox',{name:'Your model’s left upper eyelid bone'})).toBeNull();
    fireEvent.click(within(row('Blink')).getByRole('checkbox',{name:'Blink'}));
    await waitFor(()=>expect(saved().face_blink_shape).toBeUndefined());
  });
  it('is not offered on a hero the app does not move',async()=>{
    native.preparationInspect.mockResolvedValue({...lidless,target_model:'models/heroes_wip/mcginnis/mcginnis.vmdl_c'});
    render(<Harness start={{...initial,hero_name:'McGinnis',original_model:'models/heroes_wip/mcginnis/mcginnis.vmdl'} as Project}/>);await openFace();
    fireEvent.click(within(row('Blink')).getByRole('checkbox',{name:'Blink'}));
    await waitFor(()=>expect(saved().face_blink).toEqual({}));
    expect(screen.queryByRole('combobox',{name:'Blink from your model’s shape key'})).toBeNull();
  });
  it('closes by 60 degrees unless an angle is saved; a blink on eyelid bones keeps 30',()=>{
    const shape={face_follows_hero:true,face_blink:{},face_blink_shape:'Face/Blink'} as PreparationOptions;
    expect(SHAPE_BLINK_DEGREES).toBe(60);expect(BLINK_DEGREES).toBe(30);
    expect(closedDegrees(shape)).toBe(60);
    expect(closedDegrees({...shape,face_blink:{closed_degrees:45}})).toBe(45);
    expect(closedDegrees({...shape,face_blink_shape:undefined})).toBe(30);
    expect(closedDegrees({...shape,face_bones:{lid_L:''}})).toBe(30);
    expect(closedDegrees({} as PreparationOptions)).toBe(30);
  });
});

describe('Face in the game: the mouth from the model’s shape key (Beta)',()=>{
  const morph=(shape:string,down?:Record<string,number>)=>({name:`Face/${shape}`,mesh:'Face',shape,own:true,...(down?{down_weights:down}:{})});
  const measured=(morphs:object[])=>({...withFaceBones(['jaw','eye_L','eye_R','lid_upper_mid_pivot_L','lid_upper_mid_pivot_R']),target_model:`${ABRAMS}_c`,analysis:{...base.analysis,morphs}}) as PreparationAnalysis;
  // The model bone that stands for the jaw here (any bone of the fixture, chosen on the row).
  const JAW_BONE='mixamorig:Neck';
  async function mouthMoving(){
    render(<Harness start={abrams}/>);await openFace();
    fireEvent.click(within(row('Mouth')).getByRole('checkbox',{name:'Mouth follows Abrams’s jaw'}));
    await waitFor(()=>expect(saved().face_follows_hero).toBe(true));
    fireEvent.change(within(row('Mouth')).getByRole('combobox',{name:'Your model’s jaw bone'}),{target:{value:JAW_BONE}});
    await waitFor(()=>expect((saved().face_bones as Record<string,string>).jaw).toBe(JAW_BONE));
    fireEvent.click(within(row('Mouth')).getByRole('checkbox',{name:'The app moves the mouth: it opens a little now and then'}));
    await waitFor(()=>expect(saved().face_motion).toEqual({jaw_degrees:JAW.start}));
  }
  it('measures with the chosen key or one that opens the mouth by name; old analyses cannot tell',()=>{
    expect(opensMouth('あ')).toBe(true);expect(opensMouth('MouthOpen')).toBe(true);expect(opensMouth('jawOpen')).toBe(true);expect(opensMouth('まばたき')).toBe(false);
    const morphs=[morph('まばたき',{Head:0.9}),morph('あ',{Jaw:0.01,Head:0.95})];
    expect(lipsCheck(morphs,'Jaw')).toEqual({state:'apart',key:'Face/あ',share:0.01});
    expect(lipsCheck([morph('まばたき',{Head:0.9}),morph('あ',{Jaw:0.8})],'Jaw')).toEqual({state:'follow',key:'Face/あ',share:0.8});
    expect(lipsCheck(morphs,'Jaw','Face/まばたき').key).toBe('Face/まばたき');
    expect(lipsCheck([morph('Smile',{Head:1})],'Jaw')).toEqual({state:'unknown',key:null,share:null});
    expect(lipsCheck([morph('あ')],'Jaw').state).toBe('unknown');
    expect(LIPS_FOLLOW).toBe(0.3);
  });
  it('goes with the mouth’s movement and with the jaw row',()=>{
    const options:PreparationOptions={face_follows_hero:true,face_motion:{jaw_degrees:7},face_mouth_shape:'Face/あ'};
    expect(withMotion(options,'jaw_degrees',null)).toEqual({face_motion:undefined,face_mouth_shape:undefined});
    expect(withMotion(options,'jaw_degrees',9)).toEqual({face_motion:{jaw_degrees:9}});
    expect(faceChoices(options,{jaw:true,eyes:false,blink:false}).face_mouth_shape).toBe('Face/あ');
    expect(faceChoices(options,{jaw:false,eyes:true,blink:false}).face_mouth_shape).toBeUndefined();
  });
  it('lips that do not follow: the row says only the chin moves and offers the key; the amount then needs a new conversion',async()=>{
    native.preparationInspect.mockResolvedValue(measured([morph('まばたき',{Head:0.9}),morph('あ',{[JAW_BONE]:0.004,Head:0.9})]));
    await mouthMoving();
    const mouth=row('Mouth');
    expect(within(mouth).getByText('Moves the chin only')).toBeVisible();
    expect(within(mouth).getByText(/lips do not follow its jaw bone \(measured with the shape key Face\/あ\): when the jaw moves, only the chin moves/)).toBeVisible();
    const choice=within(mouth).getByRole('combobox',{name:'Mouth from your model’s shape key'});
    expect(saved().face_mouth_shape).toBeUndefined();
    fireEvent.change(choice,{target:{value:'Face/あ'}});
    await waitFor(()=>expect(saved().face_mouth_shape).toBe('Face/あ'));
    expect(saved().reviewed).toBe(false);
    expect(within(mouth).getByText(/The mouth is made from the shape key Face\/あ: the lower lip opens, the upper lip stays/)).toBeVisible();
    expect(within(mouth).getByText('Moved by the app')).toBeVisible();
    native.preparationSuggest.mockClear();
    fireEvent.change(within(mouth).getByRole('spinbutton',{name:'How far the mouth opens (degrees)'}),{target:{value:'9'}});
    await waitFor(()=>expect(saved().face_motion).toEqual({jaw_degrees:9}));
    expect(native.preparationSuggest).toHaveBeenCalled();
    fireEvent.click(within(mouth).getByRole('checkbox',{name:'The app moves the mouth: it opens a little now and then'}));
    await waitFor(()=>expect(saved().face_motion).toBeUndefined());
    expect(saved().face_mouth_shape).toBeUndefined();
  });
  it('lips that follow the jaw: nothing changes, no key is offered and the amount stays a build choice',async()=>{
    native.preparationInspect.mockResolvedValue(measured([morph('あ',{[JAW_BONE]:0.85,Head:0.1})]));
    await mouthMoving();
    const mouth=row('Mouth');
    expect(within(mouth).getByText('Moved by the app')).toBeVisible();
    expect(within(mouth).queryByRole('combobox',{name:'Mouth from your model’s shape key'})).toBeNull();
    expect(within(mouth).queryByText(/lips/)).toBeNull();
    native.preparationSuggest.mockClear();
    fireEvent.change(within(mouth).getByRole('spinbutton',{name:'How far the mouth opens (degrees)'}),{target:{value:'9'}});
    await waitFor(()=>expect(saved().face_motion).toEqual({jaw_degrees:9}));
    expect(native.preparationSuggest).not.toHaveBeenCalled();
    expect(saved().face_mouth_shape).toBeUndefined();
  });
  it('the weights are made for one angle: after Prepare model, another mouth or blink angle marks the model as not prepared',async()=>{
    const output={dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:`${ABRAMS}_c`,warnings:[]};
    native.preparationConvert.mockResolvedValue(output);
    native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));
    native.preparationInspect.mockResolvedValue({...measured([morph('まばたき',{Head:0.9}),morph('あ',{[JAW_BONE]:0.004,Head:0.9})]),target:[...target,...['jaw','eye_L','eye_R','lid_upper_mid_pivot_L','lid_upper_mid_pivot_R'].map(faceBone)]} as PreparationAnalysis);
    await mouthMoving();
    fireEvent.change(within(row('Mouth')).getByRole('combobox',{name:'Mouth from your model’s shape key'}),{target:{value:'Face/あ'}});
    await waitFor(()=>expect(saved().face_mouth_shape).toBe('Face/あ'));
    const prepared=async()=>{fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Your prepared model is in use');};
    await prepared();
    fireEvent.change(within(row('Mouth')).getByRole('spinbutton',{name:'How far the mouth opens (degrees)'}),{target:{value:'9'}});
    await waitFor(()=>expect(saved().face_motion).toEqual({jaw_degrees:9}));
    expect(screen.queryByText('Your prepared model is in use')).toBeNull();
    expect(screen.getByText('Ready to prepare')).toBeVisible();
    expect(saved().reviewed).toBe(false);
    fireEvent.click(within(row('Blink')).getByRole('checkbox',{name:'Blink'}));
    await waitFor(()=>expect(saved().face_blink).toEqual({}));
    fireEvent.change(within(row('Blink')).getByRole('combobox',{name:'Blink from your model’s shape key'}),{target:{value:'Face/まばたき'}});
    await waitFor(()=>expect(saved().face_blink_shape).toBe('Face/まばたき'));
    await prepared();
    fireEvent.change(within(row('Blink')).getByLabelText('How far the lids close (degrees)'),{target:{value:'45'}});
    await waitFor(()=>expect(saved().face_blink).toEqual({closed_degrees:45}));
    expect(screen.queryByText('Your prepared model is in use')).toBeNull();
    expect(screen.getByText('Ready to prepare')).toBeVisible();
  });
  it('eyes far from the hero’s after Prepare model: the eyes and the blink are not offered and say why; the mouth stays',async()=>{
    const output=(reach:object|null)=>({dmx:'C:\prepared.dmx',blend:'C:\prepared.blend',report:'C:\report.json',textures:'',target_model:`${ABRAMS}_c`,warnings:[],face_reach:reach});
    native.preparationAccept.mockImplementation(async(project:Project,result:{dmx:string;report:string;blend:string})=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));
    native.preparationInspect.mockResolvedValue({...measured([morph('あ',{[JAW_BONE]:0.004,Head:0.9})]),target:[...target,...['jaw','eye_L','eye_R','lid_upper_mid_pivot_L','lid_upper_mid_pivot_R'].map(faceBone)]} as PreparationAnalysis);
    await mouthMoving();
    fireEvent.click(within(row('Eyes')).getByRole('checkbox',{name:'Eyes follow Abrams’s eyes'}));
    await waitFor(()=>expect(saved().face_bones).toBeDefined());
    const eyes=()=>within(row('Eyes')).getByRole('checkbox',{name:'The app moves the eyes: they look around a little now and then'});
    fireEvent.click(eyes());
    await waitFor(()=>expect((saved().face_motion as {eyes_degrees?:number}).eyes_degrees).toBe(EYES.start));
    fireEvent.click(within(row('Blink')).getByRole('checkbox',{name:'Blink'}));
    await waitFor(()=>expect(saved().face_blink).toEqual({}));
    const prepared=async(reach:object|null)=>{native.preparationConvert.mockResolvedValue(output(reach));fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Your prepared model is in use');};
    // Below the limit: nothing changes.
    await prepared({eyes_inches:EYES_REACH_INCHES-1.2,up_inches:3.1});
    expect(eyesAway({eyes_inches:EYES_REACH_INCHES-1.2,up_inches:3.1})).toBeNull();
    expect(screen.queryByText(/the eyes and the blink cannot follow there/)).toBeNull();
    expect(eyes()).toBeChecked();
    expect(within(row('Blink')).getByRole('checkbox',{name:'Blink'})).toBeChecked();
    // Above it (prepared again): about 7 in below; both rows say so, the
    // eyes and the blink are shown as not used and cannot be ticked.
    fireEvent.change(within(row('Mouth')).getByRole('spinbutton',{name:'How far the mouth opens (degrees)'}),{target:{value:'9'}});
    // The mouth's amount alone is read by a build: the model stays in use, until a choice that the conversion reads is changed.
    expect(screen.getByText('Your prepared model is in use')).toBeVisible();
    fireEvent.click(screen.getByRole('tab',{name:/^Arms & hands/}));fireEvent.click(screen.getByRole('checkbox',{name:/^Bend fingers like the hero/}));fireEvent.click(screen.getByRole('tab',{name:/^Face in the game/}));
    await screen.findByText('Ready to prepare');
    await prepared({eyes_inches:6.72,up_inches:-6.51});
    const line='Your character’s eyes sit about 7 in below Abrams’s: the eyes and the blink cannot follow there. The mouth still can.';
    expect(within(row('Eyes')).getByText(line)).toBeVisible();
    expect(within(row('Blink')).getByText(line)).toBeVisible();
    expect(within(row('Eyes')).getByText('Not used')).toBeVisible();
    expect(within(row('Blink')).getByText('Not used')).toBeVisible();
    expect(eyes()).not.toBeChecked();
    expect(eyes()).toBeDisabled();
    // The Eyes row itself reads as the Blink row: unticked, greyed, not tickable, its bone pickers greyed.
    const follow=()=>within(row('Eyes')).getByRole('checkbox',{name:'Eyes follow Abrams’s eyes'});
    expect(follow()).not.toBeChecked();
    expect(follow()).toBeDisabled();
    expect(within(row('Eyes')).queryByText('Works in the game')).toBeNull();
    expect(within(row('Eyes')).queryByText('Moved by the app')).toBeNull();
    expect(within(row('Eyes')).getAllByRole('combobox')).toHaveLength(2);
    for(const picker of within(row('Eyes')).getAllByRole('combobox'))expect(picker).toBeDisabled();
    expect(saved().face_bones).not.toMatchObject({eye_L:''});
    // The chip names only what is used.
    expect(screen.getByRole('tab',{name:/^Face in the game/})).toHaveTextContent(/Jaw$/);
    const blink=within(row('Blink')).getByRole('checkbox',{name:'Blink'});
    expect(blink).not.toBeChecked();
    expect(blink).toBeDisabled();
    const mouth=within(row('Mouth')).getByRole('checkbox',{name:'The app moves the mouth: it opens a little now and then'});
    expect(mouth).toBeChecked();
    expect(mouth).toBeEnabled();
    expect(within(row('Mouth')).queryByText(line)).toBeNull();
    // The saved choices stay; the build leaves the parts out.
    expect(saved().face_blink).toEqual({});
    expect((saved().face_motion as {eyes_degrees?:number}).eyes_degrees).toBe(EYES.start);
    // Near again after another conversion: the rows are as the user left them.
    fireEvent.change(within(row('Mouth')).getByRole('spinbutton',{name:'How far the mouth opens (degrees)'}),{target:{value:'8'}});
    fireEvent.click(screen.getByRole('tab',{name:/^Arms & hands/}));fireEvent.click(screen.getByRole('checkbox',{name:/^Bend fingers like the hero/}));fireEvent.click(screen.getByRole('tab',{name:/^Face in the game/}));
    await screen.findByText('Ready to prepare');
    await prepared({eyes_inches:EYES_REACH_INCHES-1.2,up_inches:3.1});
    expect(follow()).toBeChecked();
    expect(follow()).toBeEnabled();
    expect(eyes()).toBeChecked();
    expect(within(row('Blink')).getByRole('checkbox',{name:'Blink'})).toBeChecked();
    expect(screen.getByRole('tab',{name:/^Face in the game/})).toHaveTextContent(/Jaw, Eyes, Blink$/);
    expect(eyesAway({eyes_inches:6,up_inches:5})).toEqual({inches:6,place:'above'});
    expect(eyesAway({eyes_inches:6,up_inches:1})).toEqual({inches:6,place:'away'});
  });
  it('no key that opens the mouth: the row says it could not be checked',async()=>{
    native.preparationInspect.mockResolvedValue(measured([morph('Smile',{Head:1})]));
    await mouthMoving();
    expect(within(row('Mouth')).getByText(/Whether your model’s lips follow its jaw bone could not be checked/)).toBeVisible();
    expect(within(row('Mouth')).getByRole('combobox',{name:'Mouth from your model’s shape key'})).toBeVisible();
  });
  const badge=(name:string)=>row(name).querySelector('.studio-badge[data-state]')!.textContent;
  const mouthBox=()=>within(row('Mouth')).getByRole('checkbox',{name:'Mouth follows Abrams’s jaw'});
  const chooseJaw=async()=>{fireEvent.change(within(row('Mouth')).getByRole('combobox',{name:'Your model’s jaw bone'}),{target:{value:JAW_BONE}});await waitFor(()=>expect((saved().face_bones as Record<string,string>).jaw).toBe(JAW_BONE));};
  it('lips that do not follow, on a jaw the hero’s animations leave still: badge and line agree after unticking and ticking again',async()=>{
    native.preparationInspect.mockResolvedValue(measured([morph('あ',{[JAW_BONE]:0.004,Head:0.9})]));
    render(<Harness start={abrams}/>);await openFace();
    const still='Abrams has a jaw bone, but none of Abrams’s animations moves it: your model’s mouth stays as it is.';
    const agree=()=>{expect(badge('Mouth')).toBe('Not moved by Abrams’s animations');expect(within(row('Mouth')).getByText(still)).toBeVisible();};
    agree();
    fireEvent.click(mouthBox());await waitFor(()=>expect(mouthBox()).toBeChecked());
    await chooseJaw();
    agree();
    fireEvent.click(mouthBox());await waitFor(()=>expect(mouthBox()).not.toBeChecked());
    agree();
    fireEvent.click(mouthBox());await waitFor(()=>expect(mouthBox()).toBeChecked());
    agree();
    await chooseJaw();
    agree();
    // The app moves the mouth: now only the chin moves, and the line says only the app moves the jaw.
    fireEvent.click(within(row('Mouth')).getByRole('checkbox',{name:'The app moves the mouth: it opens a little now and then'}));
    await waitFor(()=>expect(saved().face_motion).toEqual({jaw_degrees:JAW.start}));
    expect(badge('Mouth')).toBe('Moves the chin only');
    expect(within(row('Mouth')).getByText(/only the app moves it, as set below/)).toBeVisible();
    expect(within(row('Mouth')).queryByText(/mouth stays as it is|mouth opens and closes|mouth moves wherever/)).toBeNull();
  });
  it('lips that do not follow, on a jaw the hero’s animations move: the line says the chin moves, as the badge does',async()=>{
    native.preparationInspect.mockResolvedValue({...withFaceBones(['jaw_0','eye_0_L','eye_0_R']),analysis:{...base.analysis,morphs:[morph('あ',{[JAW_BONE]:0.004,Head:0.9})]}} as PreparationAnalysis);
    render(<Harness/>);await openFace();
    const box=within(row('Mouth')).getByRole('checkbox',{name:'Mouth follows Billy’s jaw'});
    expect(badge('Mouth')).toBe('Works in the game');
    expect(within(row('Mouth')).getByText(/Your model’s mouth opens and closes there with it/)).toBeVisible();
    fireEvent.click(box);await waitFor(()=>expect(box).toBeChecked());
    await chooseJaw();
    expect(badge('Mouth')).toBe('Moves the chin only');
    expect(within(row('Mouth')).getByText(/^Billy’s jaw moves in \d+ of Billy’s animations, about \d+°.*Your model’s chin moves there with it\./)).toBeVisible();
    expect(within(row('Mouth')).queryByText(/mouth opens and closes/)).toBeNull();
    expect(measuredLine('jaw','unmeasured',null,'Hero',false,true)).toBe('How far Hero’s jaw moves is not measured. Your model’s chin moves wherever Hero’s own animations move the jaw.');
    await act(()=>setLanguage('zh-CN'));
    try{
      const part={bones:['jaw'],clips:3,typical_degrees:12,widest_degrees:40,widest_clip:'clip'};
      for(const widest of [40,180])expect(measuredLine('jaw','works',{...part,widest_degrees:widest},'Hero',false,true)).toMatch(/下巴/);
      expect(measuredLine('jaw','unmeasured',null,'Hero',false,true)).toMatch(/下巴/);
    }finally{await act(()=>setLanguage('en'));localStorage.removeItem(MIRROR_KEY);}
  });
  it('eyes far from the hero’s: ticking the mouth off and on again changes neither the eyes nor the blink',async()=>{
    native.preparationAccept.mockImplementation(async(project:Project,result:{dmx:string;report:string;blend:string})=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));
    native.preparationInspect.mockResolvedValue({...measured([morph('あ',{[JAW_BONE]:0.004,Head:0.9})]),target:[...target,...['jaw','eye_L','eye_R','lid_upper_mid_pivot_L','lid_upper_mid_pivot_R'].map(faceBone)]} as PreparationAnalysis);
    await mouthMoving();
    fireEvent.click(within(row('Eyes')).getByRole('checkbox',{name:'Eyes follow Abrams’s eyes'}));
    await waitFor(()=>expect(saved().face_bones).toBeDefined());
    fireEvent.click(within(row('Blink')).getByRole('checkbox',{name:'Blink'}));
    await waitFor(()=>expect(saved().face_blink).toEqual({}));
    native.preparationConvert.mockResolvedValue({dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:`${ABRAMS}_c`,warnings:[],face_reach:{eyes_inches:6.72,up_inches:-6.51}});
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Your prepared model is in use');
    const line='Your character’s eyes sit about 7 in below Abrams’s: the eyes and the blink cannot follow there. The mouth still can.';
    const eyes=()=>within(row('Eyes')).getByRole('checkbox',{name:'Eyes follow Abrams’s eyes'});
    const blink=()=>within(row('Blink')).getByRole('checkbox',{name:'Blink'});
    const asLeft=()=>{
      expect(eyes()).not.toBeChecked();expect(eyes()).toBeDisabled();
      expect(blink()).not.toBeChecked();expect(blink()).toBeDisabled();
      expect(within(row('Eyes')).getByText(line)).toBeVisible();
      expect(badge('Eyes')).toBe('Not used');expect(badge('Blink')).toBe('Not used');
    };
    asLeft();
    fireEvent.click(mouthBox());await waitFor(()=>expect(mouthBox()).not.toBeChecked());
    asLeft();
    expect(screen.getByRole('tab',{name:/^Face in the game/})).toHaveTextContent(/Off$/);
    fireEvent.click(mouthBox());await waitFor(()=>expect(mouthBox()).toBeChecked());
    asLeft();
    expect(screen.getByRole('tab',{name:/^Face in the game/})).toHaveTextContent(/Jaw$/);
  });
  it('eyes far from the hero’s in a reopened preparation: unticking the mouth leaves the eyes and the blink as they are',async()=>{
    const analysis={...measured([morph('あ',{[JAW_BONE]:0.004,Head:0.9})]),target:[...target,...['jaw','eye_L','eye_R','lid_upper_mid_pivot_L','lid_upper_mid_pivot_R'].map(faceBone)]} as PreparationAnalysis;
    native.preparationResume.mockResolvedValue({analysis,result:{dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:`${ABRAMS}_c`,warnings:[],face_reach:{eyes_inches:6.72,up_inches:-6.51}}});
    const options:PreparationOptions={...analysis.suggestions.mapping?{mapping:analysis.suggestions.mapping}:{},face_follows_hero:true,face_bones:{jaw:JAW_BONE},face_blink:{}};
    // The project names another copy of the source than the reopened analysis: the page takes the analysis's.
    render(<Harness start={{...abrams,preparation_source:'C:\\workspace\\source.blend',preparation_report:'C:\\report.json',preparation_options:options} as Project}/>);
    fireEvent.click(screen.getByRole('button',{name:'Reopen the last preparation'}));
    await screen.findByRole('tablist',{name:'Preparation review sections'});
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    fireEvent.click(screen.getByRole('tab',{name:/^Face in the game/}));
    const eyes=()=>within(row('Eyes')).getByRole('checkbox',{name:'Eyes follow Abrams’s eyes'});
    const blink=()=>within(row('Blink')).getByRole('checkbox',{name:'Blink'});
    const asLeft=()=>{expect(eyes()).not.toBeChecked();expect(eyes()).toBeDisabled();expect(blink()).not.toBeChecked();expect(blink()).toBeDisabled();};
    await waitFor(()=>expect(eyes()).toBeDisabled());
    asLeft();
    fireEvent.click(mouthBox());await waitFor(()=>expect(mouthBox()).not.toBeChecked());
    asLeft();
    expect(within(row('Eyes')).getByText(/Your character’s eyes sit about 7 in below Abrams’s/)).toBeVisible();
  });
});
