import { useState } from 'react';
import { act,fireEvent,render,screen,within } from '@testing-library/react';
import { beforeEach,describe,expect,it,vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { FitPanel, ownArmsMadeLine } from './panels/FitPanel';
import { FLOOR_CHOICES,ownArmsBlocked,ownArmsFallbackLine,ownArmsExtremeHero,type PreparationAnalysis,type PreparationOptions,type PreparedBone,type Vec3 } from './models';
import { changesSince } from '../build/changes';
import { MIRROR_KEY,setLanguage } from '../i18n';
import type { DefaultArms, Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
// The made-up hero of the fixture, with a shorter torso (head 0.59 above the pelvis) for ordinary proportions.
const page={...analysis,target:analysis.target.map(bone=>bone.name==='head'?{...bone,position:[0,0,1.59] as Vec3}:bone)} as PreparationAnalysis;
/** A project checked before (its model file is recorded) with Preserve source proportions and no arms chosen. */
const checkedBefore={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,preparation_options:{fit_mode:'preserve_proportions'},model_input_mode:'rigged_humanoid'} as unknown as Project;
/** A project whose model is checked for the first time. */
const fresh={...checkedBefore,preparation_source:'',preparation_options:{}} as unknown as Project;
const output={dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:analysis.target_model,warnings:[]};
function Harness({start=fresh,defaultArms}:{start?:Project;defaultArms?:DefaultArms}){const[project,setProject]=useState(start);return <><PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()} defaultArms={defaultArms}/><output data-testid="project">{JSON.stringify(project)}</output></>;}
const current=()=>(JSON.parse(screen.getByTestId('project').textContent!) as Project).preparation_options;
const openPanel=(name:string)=>fireEvent.click(screen.getByRole('tab',{name:new RegExp(name)}));
const openGroup=(name:string)=>fireEvent.click(screen.getByRole('tab',{name:new RegExp(`^${name}`)}));
/** The radios of one group, without those of a group inside it (the Arms rows inside a card). */
const radios=(group='Model fitting')=>{const box=screen.getByRole('radiogroup',{name:group});return (within(box).getAllByRole('radio') as HTMLInputElement[]).filter(radio=>radio.parentElement!.closest('[role=radiogroup]')===box);};
const chosen=(group='Model fitting')=>radios(group).find(radio=>radio.checked)?.value??'';
const choose=(value:string,group='Model fitting')=>fireEvent.click(radios(group).find(radio=>radio.value===value)!);
const pick=()=>act(()=>{window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:'C:\\source.blend'}));});
async function check(){if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
const arms='Align arms to hero joints (recommended)',fingers='Put finger joints on the hero’s (recommended)';
const ownLine='Arm lengths and finger joints: your model keeps its own (Proportions → Arms → Your model’s own arms).';
async function prepared(){fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');return native.preparationConvert.mock.calls.at(-1)![2] as PreparationOptions;}
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(page);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});

describe('Model fitting → Arms',()=>{
  it('gives a model checked for the first time its own arms, inside the first card, Preserve source proportions',async()=>{
    render(<Harness/>);pick();await check();
    expect(current()).toMatchObject({fit_mode:'preserve_proportions',fit_own_arms:true});
    openPanel('Fit & review');openGroup('Proportions');
    expect(radios().map(radio=>radio.value)).toEqual(['preserve_proportions','match_target']);
    expect(radios()[0].closest('.studio-option')).toHaveTextContent('Keeps the source torso, neck, head and leg proportions after overall scale and alignment.');
    expect(radios('Arms').map(radio=>radio.value)).toEqual(['own','fitted']);
    expect(chosen('Arms')).toBe('own');
    expect(screen.getByRole('radio',{name:/Your model’s own arms\s*default/})).toBeInTheDocument();
    expect(screen.getByText('Keeps your model’s shoulders and arm lengths. Its hands follow the hero’s hands, so guns sit in its palms.')).toBeVisible();
    expect(screen.getByRole('tab',{name:/^Proportions/})).toHaveTextContent('Preserve, own arms');
    expect(await prepared()).toMatchObject({fit_mode:'preserve_proportions',fit_own_arms:true});
  });
  it('gives arms fitted to the hero when Settings → Arms for new models says so, with the badge on that row',async()=>{
    render(<Harness defaultArms="fitted"/>);pick();await check();
    expect(current()).toMatchObject({fit_own_arms:false});
    openPanel('Fit & review');openGroup('Proportions');
    expect(chosen('Arms')).toBe('fitted');
    expect(screen.getByRole('radio',{name:/Arms fitted to the hero\s*default/})).toBeInTheDocument();
    expect(screen.getByRole('tab',{name:/^Proportions/})).toHaveTextContent('Preserve, arms fitted');
  });
  it('keeps a project checked before as it was saved: arms fitted to the hero, nothing written, the own arms recommended',async()=>{
    render(<Harness start={checkedBefore}/>);await check();
    expect(current()).not.toHaveProperty('fit_own_arms');
    openPanel('Fit & review');openGroup('Proportions');
    expect(chosen('Arms')).toBe('fitted');
    expect(screen.getByText(/Your model’s own arms are recommended/)).toBeVisible();
    expect(await prepared()).not.toHaveProperty('fit_own_arms');
    // Choosing the own arms writes them; the recommendation goes.
    choose('own','Arms');
    expect(current()).toMatchObject({fit_own_arms:true});
    expect(screen.queryByText(/Your model’s own arms are recommended/)).toBeNull();
  });
  it('keeps a saved choice of either arms when the model is checked again',async()=>{
    for(const value of [true,false]){
      const view=render(<Harness start={{...checkedBefore,preparation_options:{fit_mode:'preserve_proportions',fit_own_arms:value}} as unknown as Project}/>);await check();
      expect(current()).toMatchObject({fit_own_arms:value});
      openPanel('Fit & review');openGroup('Proportions');
      expect(chosen('Arms')).toBe(value?'own':'fitted');
      view.unmount();
    }
  });
  it('keeps the arms while Match hero proportions is chosen, which does not use them',async()=>{
    render(<Harness/>);pick();await check();openPanel('Fit & review');openGroup('Proportions');
    choose('match_target');
    expect(current()).toMatchObject({fit_mode:'match_target',fit_own_arms:true});
    expect(screen.queryByRole('radiogroup',{name:'Arms'})).toBeNull();
    expect(radios()[0].closest('.studio-option')).toHaveTextContent('Keeps your model’s torso, neck, head, leg and arm proportions.');
    expect(screen.getByRole('tab',{name:/^Proportions/})).toHaveTextContent('Match hero');
    choose('preserve_proportions');
    expect(chosen('Arms')).toBe('own');
  });
  it('shows one line instead of the arm and finger joint switches while the own arms are chosen, keeping their saved values',async()=>{
    render(<Harness start={{...checkedBefore,preparation_options:{fit_mode:'preserve_proportions',fit_own_arms:false}} as unknown as Project}/>);await check();openPanel('Fit & review');
    openGroup('Arms & hands');
    fireEvent.click(screen.getByLabelText(fingers));
    expect(screen.queryByText(ownLine)).toBeNull();
    openGroup('Proportions');choose('own','Arms');openGroup('Arms & hands');
    expect(screen.queryByLabelText(arms)).toBeNull();
    expect(screen.queryByLabelText(fingers)).toBeNull();
    expect(screen.getByText(ownLine)).toBeVisible();
    expect(await prepared()).toMatchObject({fit_own_arms:true,fit_finger_joints:false});
    openGroup('Proportions');choose('fitted','Arms');openGroup('Arms & hands');
    expect(screen.getByLabelText(arms)).toBeEnabled();
    expect(screen.getByLabelText(fingers)).not.toBeChecked();
    expect(screen.queryByText(ownLine)).toBeNull();
  });
});

/** The made-up hero joints of the Rust test (`own_arms.rs`): torso 20 in, arms and legs of the given lengths. */
function joints(arm:number,leg:number):{name:string;position:Vec3}[]{
  const out:{name:string;position:Vec3}[]=[{name:'pelvis',position:[0,0,40]},{name:'head',position:[0,0,60]}];
  for(const [s,y] of [['L',5],['R',-5]] as const){
    out.push({name:`upper_${s}`,position:[0,y,55]},{name:`lower_${s}`,position:[0,y*(1+arm/5),55]},{name:`hand_${s}`,position:[0,y*(1+2*arm/5),55]});
    out.push({name:`thigh_${s}`,position:[0,y/2,40]},{name:`shin_${s}`,position:[0,y/2,40-leg]},{name:`foot_${s}`,position:[0,y/2,40-2*leg]});
  }
  return out;
}
const roles:Record<string,string>={pelvis:'pelvis',head:'head'};
for(const s of ['L','R'])for(const [role,bone] of [['upperarm','upper'],['forearm','lower'],['hand','hand'],['thigh','thigh'],['shin','shin'],['foot','foot']])roles[`${role}_${s}`]=`${bone}_${s}`;

describe('The own arms on the page before and after converting',()=>{
  it('knows a hero with a long or uneven arm as Rust does; short legs alone are an ordinary hero',()=>{
    expect(ownArmsExtremeHero(joints(9,16),roles)).toBe(false);
    expect(ownArmsExtremeHero(joints(9,12),roles)).toBe(false);
    expect(ownArmsExtremeHero(joints(11,16),roles)).toBe(true);
    const {head:_,...without}=roles;
    expect(ownArmsExtremeHero(joints(11,16),without)).toBe(false);
  });
  it('knows which projects cannot have them before converting',()=>{
    const cloth={...checkedBefore,customization:{enabled:true,physics:{enabled:true,hero_path:checkedBefore.original_model}}} as unknown as Project;
    expect([ownArmsBlocked(checkedBefore,false),ownArmsBlocked(checkedBefore,true),ownArmsBlocked({...checkedBefore,model_input_mode:'unrigged_humanoid'},false),ownArmsBlocked(cloth,false)]).toEqual([null,'hero','no_skeleton','cloth']);
  });
  const noop=()=>undefined,later=async()=>undefined;
  const props={hero:'Hero',weaponOnly:false,busy:false,changeExpression:noop,floorChoices:FLOOR_CHOICES,floor:'ankles' as const,floorDefaultWay:'ankles' as const,setFloorReset:noop,legsOnJoints:false,floorConflict:false,floorReset:false,preserving:true,legJoints:'pelvis' as const,changeLegJoints:noop,legMeasured:null,expert:false,followingCount:0,reviewed:false,savePreset:later,savedPreset:'',presetKey:'',review:later,prepareModel:later,group:'proportions' as const,setGroup:noop};
  it('does not say that a model has no skeleton where the preparation mode leaves it out',()=>{
    render(<FitPanel {...props} changeOptions={noop as never} analysis={analysis} result={null} options={{fit_mode:'preserve_proportions',fit_own_arms:true}} project={{...checkedBefore,model_input_mode:'unrigged_humanoid'} as Project}/>);
    expect(analysis.analysis.bones.length).toBeGreaterThan(0);
    expect(screen.getByRole('status')).toHaveTextContent('Your model’s own arms need its skeleton, and the Preparation mode in use leaves it out, so the app fits the arms to the hero.');
  });
  it('fits the arms to the hero where the own arms cannot be made, says why, and keeps the choice',()=>{
    const changeOptions=vi.fn();
    const own={fit_mode:'preserve_proportions' as const,fit_own_arms:true};
    const bare={...analysis,analysis:{...analysis.analysis,bones:[]}} as PreparationAnalysis;
    const {unmount}=render(<FitPanel {...props} changeOptions={changeOptions} analysis={bare} result={null} options={own} project={{...checkedBefore,model_input_mode:'unrigged_humanoid'} as Project}/>);
    expect(radios('Arms')[0]).toBeDisabled();
    expect(chosen('Arms')).toBe('fitted');
    expect(screen.getByRole('status')).toHaveTextContent('Your model’s own arms need a skeleton, and this model has none, so the app fits the arms to the hero.');
    expect(screen.getByRole('tab',{name:/^Proportions/})).toHaveTextContent('Preserve, arms fitted');
    fireEvent.click(radios('Arms')[0]);
    expect(changeOptions).not.toHaveBeenCalled();
    unmount();
    const extreme={...analysis,target:joints(11,16) as unknown as PreparedBone[]} as PreparationAnalysis;
    render(<FitPanel {...props} changeOptions={changeOptions} analysis={extreme} result={null} options={{...own,target_roles:roles}} project={checkedBefore}/>);
    expect(screen.getByRole('status')).toHaveTextContent('Your model’s own arms are not ready for Hero yet, so the app fits the arms to the hero.');
    // The switches the fitted arms use are shown again.
    fireEvent.click(screen.getByRole('tab',{name:/^Arms & hands/}));
  });
  it('greys the own arms where they cannot be made also when none were chosen, without recommending them',()=>{
    render(<FitPanel {...props} changeOptions={vi.fn()} analysis={analysis} result={null} options={{fit_mode:'preserve_proportions'}} project={{...checkedBefore,model_input_mode:'unrigged_humanoid'} as Project}/>);
    expect(radios('Arms')[0]).toBeDisabled();
    expect(chosen('Arms')).toBe('fitted');
    expect(screen.queryByText(/Your model’s own arms are recommended/)).toBeNull();
  });
  it('shows the switches the fitted arms use where the own arms cannot be made',()=>{
    render(<FitPanel {...props} group="arms" changeOptions={vi.fn()} analysis={analysis} result={null} options={{fit_mode:'preserve_proportions',fit_own_arms:true}} project={{...checkedBefore,model_input_mode:'unrigged_humanoid'} as Project}/>);
    expect(screen.getByLabelText(arms)).toBeEnabled();
    expect(screen.queryByText(ownLine)).toBeNull();
  });
  it('says why the last conversion fitted the arms to the hero',()=>{
    const result={...output,own_arms_fallback:{reason:'poses' as const}};
    render(<FitPanel {...props} changeOptions={vi.fn()} analysis={analysis} result={result} options={{fit_mode:'preserve_proportions',fit_own_arms:true}} project={checkedBefore}/>);
    expect(chosen('Arms')).toBe('own');
    expect(screen.getByRole('status')).toHaveTextContent('Your model’s own arms need the hero’s animations, and they could not be read, so the app fitted the arms to the hero.');
    // That conversion's arms are the fitted ones: the chip says so.
    expect(screen.getByRole('tab',{name:/^Proportions/})).toHaveTextContent('Preserve, arms fitted');
  });
  it('says that game files could not be read, and not to check Settings',async()=>{
    const result={...output,own_arms_fallback:{reason:'game_unread' as const,detail:null}};
    render(<FitPanel {...props} changeOptions={vi.fn()} analysis={analysis} result={result} options={{fit_mode:'preserve_proportions',fit_own_arms:true}} project={checkedBefore}/>);
    expect(screen.getByRole('status')).toHaveTextContent('Some of the game’s files could not be read, for example because the game is being updated, so your model’s own arms could not be made and the app fitted the arms to the hero. Prepare the model again when the game is ready.');
    expect(screen.getByRole('status')).not.toHaveTextContent('Settings');
    await act(()=>setLanguage('zh-CN'));
    try{expect(ownArmsFallbackLine('game_unread','the hero')).toMatch(/^无法读取游戏的某些文件，例如因为游戏正在更新/);}
    finally{await act(()=>setLanguage('en'));localStorage.removeItem(MIRROR_KEY);}
  });
  it('says when the own hands could not reach the hero’s hands',()=>{
    const result={...output,own_arms_fallback:{reason:'reach' as const,detail:'left 8.2 in, right 5.4 in'}};
    render(<FitPanel {...props} changeOptions={vi.fn()} analysis={analysis} result={result} options={{fit_mode:'preserve_proportions',fit_own_arms:true}} project={checkedBefore}/>);
    expect(screen.getByRole('status')).toHaveTextContent('Your model’s own arms could not reach the hero’s hands in its animations (a hand stayed more than 4 in away), so the app fitted the arms to the hero.');
    expect(ownArmsFallbackLine('reach','the hero')).toContain('more than 4 in');
  });
  it('says what saved fitted arms with Align arms to hero joints off do',()=>{
    render(<FitPanel {...props} changeOptions={vi.fn()} analysis={analysis} result={null} options={{fit_mode:'preserve_proportions',fit_arm_joints:false}} project={checkedBefore}/>);
    expect(screen.getByText('As saved: your model’s arm lengths, with Align arms to hero joints off (Arms & hands). The hands do not follow the hero’s hands.')).toBeVisible();
  });
  it('tells what the last conversion made, in the bottom bar with Proportions and Arms & hands',async()=>{
    native.preparationConvert.mockResolvedValue({...output,own_arms:{shoulders_inches:10.3,hero_shoulders_inches:14.2,parts_on_arms:8}});
    render(<Harness/>);pick();await check();openPanel('Fit & review');
    expect(current()).toMatchObject({fit_mode:'preserve_proportions',fit_own_arms:true});
    await prepared();
    const line='This conversion: your model’s shoulders are 10.3 in apart (14.2 in on the hero), and its own arms follow the hero’s hands. 8 moving parts hang from them.';
    expect(screen.getAllByRole('status',{name:'Own arms made'})).toHaveLength(1);
    expect(screen.getByRole('status',{name:'Own arms made'})).toHaveTextContent(line);
    openGroup('Arms & hands');
    expect(screen.getByRole('status',{name:'Own arms made'})).toHaveTextContent(line);
    // Not shown once the fitted arms are chosen (the result is then from another choice).
    expect(ownArmsMadeLine(checkedBefore,page,{fit_mode:'preserve_proportions',fit_own_arms:false},{...output,own_arms:{shoulders_inches:10.3,hero_shoulders_inches:14.2,parts_on_arms:8}} as never)).toBeNull();
    openGroup('Proportions');choose('fitted','Arms');
    expect(screen.queryByRole('status',{name:'Own arms made'})).toBeNull();
  });
  it('is one Model fitting change in the undo and changes wording',()=>{
    const before={...checkedBefore,preparation_options:{fit_mode:'preserve_proportions',fit_own_arms:false}} as unknown as Project;
    const after={...checkedBefore,preparation_options:{fit_mode:'preserve_proportions',fit_own_arms:true}} as unknown as Project;
    expect(changesSince(before,after)).toEqual(['Model fitting']);
  });
});
