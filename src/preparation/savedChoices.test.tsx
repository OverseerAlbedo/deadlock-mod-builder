import { useState } from 'react';
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { changeRole } from './mapping';
import { withKeptChoices } from './heroChange';
import { groupRowId } from './PhysicsBoneChoices';
import { physicsGroups, automaticPhysicsOptions } from './secondary-bones';
import { bodyRoots, foundSince, keepDetectedGroups, offeredGroups, physicsForRoles, refreshWithRoles, withRoleChange } from './savedChoices';
import type { Bone, EarlierLegWay, PreparationAnalysis, PreparationOptions, Role, Suggestions, Vec3 } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

// A rig whose first body guess took a rope hanging from the hips for the left leg: the real leg
// chain then looks like a long hanging part and is kept as a moving part.
const at=(name:string,parent:string|null,position:Vec3):Bone=>({name,parent,position});
const rig:Bone[]=[
  at('Hips',null,[0,0,10]),at('Spine',  'Hips',[0,0,12]),at('Chest','Spine',[0,0,14]),at('Neck','Chest',[0,0,16]),at('Head','Neck',[0,0,17]),
  at('LegA_L','Hips',[1,0,10]),at('LegB_L','LegA_L',[1,0,5]),at('LegC_L','LegB_L',[1,0,1]),at('LegD_L','LegC_L',[1,1,0]),
  at('Rope_L_0','Hips',[1,0.5,9.5]),at('Rope_L_1','Rope_L_0',[1,0.5,7]),at('Rope_L_2','Rope_L_1',[1,0.5,4.5]),
  at('Hair_0','Head',[0,-1,17]),at('Hair_1','Hair_0',[0,-1.5,15]),
];
const weighted=['Hips','Spine','Chest','Neck','Head','LegA_L','LegB_L','LegC_L','LegD_L','Rope_L_0','Rope_L_1','Rope_L_2','Hair_0','Hair_1'];
const torso={pelvis:'Hips',spine:'Spine',chest:'Chest',neck:'Neck',head:'Head'};
const wrong={...torso,thigh_L:'Rope_L_0',shin_L:'Rope_L_1',foot_L:'Rope_L_2'} as Partial<Record<Role,string>>;
const corrected={...torso,thigh_L:'LegA_L',shin_L:'LegB_L',foot_L:'LegC_L'} as Partial<Record<Role,string>>;
const hero={pelvis:'pelvis',spine:'spine',chest:'chest',neck:'neck',head:'head',thigh_L:'thigh_L',shin_L:'shin_L',foot_L:'foot_L'} as Partial<Record<Role,string>>;
const roots=(o:PreparationOptions)=>physicsGroups(rig,weighted,o).map(g=>g.root);
/** The page's path for a role edit: changeRole, then the saved moving parts follow the roles. */
const edit=(o:PreparationOptions,role:Role,name:string)=>withRoleChange(rig,weighted,o,changeRole(o,'source',role,name));
const correct=(o:PreparationOptions)=>edit(edit(edit(o,'thigh_L','LegA_L'),'shin_L','LegB_L'),'foot_L','LegC_L');
const guessed=():PreparationOptions=>automaticPhysicsOptions(rig,weighted,{source_roles:wrong,target_roles:hero,mapping:Object.fromEntries(Object.entries(wrong).map(([role,name])=>[name!,hero[role as Role]!]))});

describe('saved moving parts follow the body roles',()=>{
  it('keeps the real leg as a moving part under the wrong guess (the case being repaired)',()=>{
    expect(roots({source_roles:wrong,target_roles:hero})).toEqual(['Hair_0','LegA_L']);
    expect(roots({source_roles:corrected,target_roles:hero})).toEqual(['Hair_0','Rope_L_0']);
    expect(guessed()).toMatchObject({preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:['Hair_0','LegA_L']});
  });
  it('drops a kept root that a role change made part of the body and keeps the roles as chosen',()=>{
    const first=edit(guessed(),'thigh_L','LegA_L');
    expect(first.physics_roots).toEqual(['Hair_0']);
    expect(first.source_roles).toMatchObject({thigh_L:'LegA_L',shin_L:'Rope_L_1'});
    expect(bodyRoots(rig,{...first,physics_roots:['LegA_L','LegB_L','Hips','Hair_0','not a bone']})).toEqual(['LegA_L','Hips']);
    const done=correct(guessed());
    expect(done.source_roles).toEqual(corrected);
    // The rope is a hanging part now; it was never shown, so it is added like any new group.
    expect(done.physics_roots).toEqual(['Hair_0','Rope_L_0']);
    expect(roots(done)).toEqual(expect.arrayContaining(done.physics_roots!));
    // A root that is not a bone of this rig (another source file) is left to the review.
    expect(physicsForRoles(rig,weighted,{...done,physics_roots:[...done.physics_roots!,'saved branch']}).physics_roots).toContain('saved branch');
  });
  it('adds newly detected groups only when they were not offered before',()=>{
    const shown={...guessed(),physics_offered:['Hair_0','LegA_L','Rope_L_0'],physics_kinds:{LegA_L:'cloth'}};
    const done=correct(shown);
    expect(done.physics_roots).toEqual(['Hair_0']);
    expect(done.physics_offered).toEqual(['Hair_0','Rope_L_0']);
    expect(done.physics_kinds).toEqual({});
    // Turned off by hand: nothing is added either.
    expect(correct({...guessed(),automatic_secondary_motion:false}).physics_roots).toEqual(['Hair_0']);
  });
  it('lets a root dropped on the way come back when the roles return to it',()=>{
    const start={...correct(guessed()),physics_offered:['Hair_0','Rope_L_0']};
    const back=edit(edit(edit(start,'thigh_L','Rope_L_0'),'shin_L','Rope_L_1'),'foot_L','Rope_L_2');
    expect(back.physics_roots).toEqual(['Hair_0','LegA_L']);
    const again=correct(back);
    expect(again.physics_roots).toEqual(['Hair_0','Rope_L_0']);
  });
  it('drops a kept part that hung from the wrongly chosen leg once the freed chain is kept, and only then',()=>{
    // The chain taken for the leg is a named sash here, so once freed it is a moving part with the tassel inside it.
    const sash=(n:string)=>n.replace('Rope_','Sash_'),wrongSash=Object.fromEntries(Object.entries(wrong).map(([r,n])=>[r,sash(n!)]));
    const tassel=[...rig.map(b=>({...b,name:sash(b.name),parent:b.parent&&sash(b.parent)})),at('Tassel_0','Sash_L_1',[1.2,0.5,7]),at('Tassel_1','Tassel_0',[1.2,0.5,6])],weights=[...weighted.map(sash),'Tassel_0','Tassel_1'];
    const first=automaticPhysicsOptions(tassel,weights,{source_roles:wrongSash,target_roles:hero});
    expect(first.physics_roots).toEqual(['Hair_0','LegA_L','Tassel_0']);
    const step=(o:PreparationOptions,role:Role,name:string)=>withRoleChange(tassel,weights,o,changeRole(o,'source',role,name));
    const fix=(o:PreparationOptions)=>step(step(step(o,'thigh_L','LegA_L'),'shin_L','LegB_L'),'foot_L','LegC_L');
    expect(physicsGroups(tassel,weights,{source_roles:corrected,target_roles:hero}).map(g=>g.root)).toEqual(['Hair_0','Sash_L_0']);
    expect(fix(first).physics_roots).toEqual(['Hair_0','Sash_L_0']);
    // The freed chain was shown and left off: the part is not silently dropped (the review reports it).
    expect(fix({...first,physics_offered:['Hair_0','LegA_L','Tassel_0','Sash_L_0']}).physics_roots).toEqual(['Hair_0','Tassel_0']);
  });
  it('changes nothing when an option change leaves the roles alone',()=>{
    const saved={...guessed(),source_roles:corrected};
    expect(withRoleChange(rig,weighted,saved,{...saved,fit_mode:'preserve_proportions'})).toEqual({...saved,fit_mode:'preserve_proportions'});
  });
  it('refreshes the matches with the user roles and keeps every role bone on its target',()=>{
    const options:PreparationOptions={source_roles:corrected,target_roles:hero,mapping:{LegA_L:'thigh_L',Hair_1:'chest'},mapping_anchors:{}};
    const reply:Suggestions={source:{roles:{...corrected,thigh_L:'Rope_L_0'},missing:[],errors:[],status:'',evidence:''},target:{roles:hero,missing:[],errors:[],status:'',evidence:''},mapping:{LegA_L:'pelvis',Hair_1:'chest',LegD_L:'foot_L'},assistance:{policy:'test',entries:[],labels:{},warnings:[],anchors:{LegA_L:'Hips',LegD_L:'LegC_L'}}};
    const {options:next,suggestions}=refreshWithRoles(options,reply);
    expect(next.source_roles).toEqual(corrected);
    expect(next.mapping).toMatchObject({LegA_L:'thigh_L',Hair_1:'chest',LegD_L:'foot_L',LegB_L:'shin_L'});
    expect(next.mapping_anchors).toEqual({LegD_L:'LegC_L'});
    expect(suggestions.source!.roles).toEqual(corrected);
  });
  it('uses the detected groups: undetected saved roots go, the others stay',()=>{
    const groups=physicsGroups(rig,weighted,{source_roles:corrected,target_roles:hero});
    expect(keepDetectedGroups(groups,{physics_roots:['Hair_0','LegA_L']})).toEqual({physics_roots:['Hair_0'],physics_offered:['Hair_0'],reviewed:false});
    expect(keepDetectedGroups(groups,{physics_roots:['LegA_L']})).toEqual({physics_roots:['Hair_0','Rope_L_0'],physics_offered:['Hair_0','Rope_L_0'],reviewed:false});
    // None left: a group offered before and left off stays off.
    expect(keepDetectedGroups(groups,{physics_roots:['LegA_L'],physics_offered:['LegA_L','Rope_L_0']}).physics_roots).toEqual(['Hair_0']);
  });
});

// A gun file with a charm on each of its two guns.
const armed=(...sides:('R'|'L')[]):Bone[]=>[...rig,...sides.flatMap(side=>[
  {...at(`gun_file_Body_${side}`,'Chest',[side==='R'?-3:3,-1,12]),weapon:[`gun_file_${side}`]},
  at(`gun_file_tag_${side}`,`gun_file_Body_${side}`,[side==='R'?-3:3,-1,11.5]),at(`gun_file_tag_${side}_1`,`gun_file_tag_${side}`,[side==='R'?-3:3,-1,10.5])])] as Bone[];
const armedWeights=(...sides:string[])=>[...weighted,...sides.flatMap(side=>[`gun_file_Body_${side}`,`gun_file_tag_${side}`,`gun_file_tag_${side}_1`])];
describe('the moving parts of a gun file',()=>{
  const start:PreparationOptions={source_roles:corrected,target_roles:hero,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:['Hair_0']};
  const right={enabled:true,action:'replace' as const,objects:['gun_file_R']};
  it('are kept only for the guns in use, and go when the file does',()=>{
    const both=armed('R','L'),weights=armedWeights('R','L');
    const one=physicsForRoles(both,weights,{...start,weapon:right});
    expect(one.physics_roots).toContain('gun_file_tag_R');expect(one.physics_roots).not.toContain('gun_file_tag_L');
    // Both saved, and the left gun is not used.
    const saved={...start,weapon:right,physics_roots:['Hair_0','gun_file_tag_R','gun_file_tag_L'],physics_kinds:{gun_file_tag_L:'charm'}};
    const now=physicsForRoles(both,weights,saved);
    expect(now.physics_roots).toContain('gun_file_tag_R');expect(now.physics_roots).not.toContain('gun_file_tag_L');expect(now.physics_kinds).toEqual({gun_file_tag_R:'charm'});
    // No gun file any more. A part of the character that is gone is still kept, and reported.
    const none=physicsForRoles(rig,weighted,{...saved,physics_roots:[...saved.physics_roots,'Lost_A'],weapon:undefined});
    expect(none.physics_roots!.filter(root=>root.startsWith('gun_file_'))).toEqual([]);expect(none.physics_roots).toContain('Lost_A');
  });
});

// The page, with the same rig and the fixture's hero.
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),preparationHandoffCheck:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
const identity=(roles:Partial<Record<Role,string>>)=>({roles,missing:[],errors:[],status:'Supported Humanoid',evidence:''});
const guessMapping=Object.fromEntries(Object.entries(wrong).map(([role,name])=>[name,hero[role as Role]!]));
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),
  analysis:{...sourceFixture.inspection,bones:rig,weighted_bones:weighted,morphs:[],weapons:[]},target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,
  suggestions:{source:identity(wrong),target:identity(hero),mapping:guessMapping,assistance:{policy:'test',entries:[],labels:{},warnings:[],anchors:{}}},
  rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,preparation_options:{},model_input_mode:'rigged_humanoid'} as unknown as Project;
const output={dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:analysis.target_model,warnings:[]};
function Harness({start=initial,next,expert,earlier}:{start?:Project;next?:()=>void;expert?:boolean;earlier?:EarlierLegWay}){const[project,setProject]=useState(start);return <><PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()} next={next} expert={expert} earlier={earlier}/><output data-testid="project">{JSON.stringify(project)}</output></>;}
const current=()=>JSON.parse(screen.getByTestId('project').textContent!) as Project;
const saved=()=>current().preparation_options as PreparationOptions;
/** What the backend's suggest gives back: the roles it was sent, the mapping it was sent plus role targets. */
const echo=async(_analysis:PreparationAnalysis,options:PreparationOptions):Promise<Suggestions>=>({source:identity(options.source_roles??{}),target:identity(options.target_roles??{}),mapping:{...options.mapping},assistance:{policy:'test',entries:[],labels:{},warnings:[],anchors:{...options.mapping_anchors}}});
async function check(){if(!screen.queryByRole('button',{name:'Load and check only'}))fireEvent.click(screen.getByRole('button',{name:/Model file & orientation/}));fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
function correctOnPage(){for(const [role,name] of [['thigh_L','LegA_L'],['shin_L','LegB_L'],['foot_L','LegC_L']])fireEvent.change(screen.getByLabelText(`Source ${role}`),{target:{value:name}});}
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockImplementation(echo);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});

describe('Prepare model page after a role correction',()=>{
  it('drops the leg from the moving parts as the roles are corrected, and Check for problems refreshes the matches first',async()=>{
    render(<Harness/>);await check();
    expect(saved().physics_roots).toEqual(['Hair_0','LegA_L']);
    correctOnPage();
    expect(saved().source_roles).toMatchObject(corrected);
    expect(saved().physics_roots).toEqual(['Hair_0','Rope_L_0']);
    expect(native.preparationSuggest).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('tab',{name:/Joint matches/}));
    expect(screen.getByText('Body roles changed. Refresh suggestions to use your current choices.')).toBeVisible();
    // A direct match made by hand goes into the refresh and comes back.
    fireEvent.change(screen.getByLabelText('Map LegD_L'),{target:{value:'shin_L'}});
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('No problems found.');
    expect(native.preparationSuggest).toHaveBeenCalledOnce();
    expect(native.preparationSuggest.mock.calls[0][1]).toMatchObject({source_roles:corrected,mapping:expect.objectContaining({LegD_L:'shin_L'})});
    const reviewed=native.preparationReview.mock.calls.at(-1)![2] as PreparationOptions;
    expect(reviewed.source_roles).toMatchObject(corrected);
    expect(reviewed.mapping).toMatchObject({LegD_L:'shin_L',LegA_L:'thigh_L',LegB_L:'shin_L',LegC_L:'foot_L'});
    expect(reviewed.physics_roots).toEqual(['Hair_0','Rope_L_0']);
    // The roles now match the suggestions: no prompt, and Prepare model does not refresh again.
    expect(screen.queryByText('Body roles changed. Refresh suggestions to use your current choices.')).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationSuggest).toHaveBeenCalledOnce();
    expect(native.preparationConvert.mock.calls.at(-1)![2]).toMatchObject({source_roles:corrected,physics_roots:['Hair_0','Rope_L_0']});
  });
  it('Prepare model refreshes the matches by itself after a role change',async()=>{
    render(<Harness/>);await check();correctOnPage();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationSuggest).toHaveBeenCalledOnce();
    expect(native.preparationReview.mock.calls.at(-1)![2]).toMatchObject({source_roles:corrected,reviewed:true});
  });
  it('a saved project with the stale leg root is repaired when it is checked',async()=>{
    // Roles corrected in an earlier session, the leg still saved as a moving part.
    const options={...guessed(),source_roles:corrected,mapping:{...guessMapping,LegA_L:'thigh_L',LegB_L:'shin_L',LegC_L:'foot_L'}};
    native.preparationResume.mockResolvedValue({analysis:{...analysis,suggestions:{...analysis.suggestions,source:identity(corrected)}},result:{...output,dmx:'C:\\old.dmx'}});
    render(<Harness start={{...initial,preparation_report:'C:\\report.json',preparation_options:options}}/>);
    fireEvent.click(screen.getByRole('button',{name:'Reopen the last preparation'}));await screen.findByText('Prepared output');
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('No problems found.');
    expect(native.preparationSuggest).not.toHaveBeenCalled();
    expect((native.preparationReview.mock.calls.at(-1)![2] as PreparationOptions).physics_roots).not.toContain('LegA_L');
  });
  it('after Reopen the last preparation, a refresh that changes nothing keeps the result',async()=>{
    // The reopened inspection still holds the first guess; the saved choices are corrected and consistent.
    const options={...correct(guessed()),mapping_anchors:{},influence_limit:4,complete_mapping:true};
    native.preparationResume.mockResolvedValue({analysis,result:{...output,dmx:'C:\\old.dmx'}});
    render(<Harness start={{...initial,preparation_report:'C:\\report.json',preparation_options:options}}/>);
    fireEvent.click(screen.getByRole('button',{name:'Reopen the last preparation'}));await screen.findByText('Prepared output');
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('No problems found.');
    expect(native.preparationSuggest).toHaveBeenCalledOnce();
    expect(screen.getByText('Prepared output')).toBeInTheDocument();
    expect(saved()).toEqual(options);
    fireEvent.click(screen.getByRole('tab',{name:/Joint matches/}));
    expect(screen.queryByText('Body roles changed. Refresh suggestions to use your current choices.')).not.toBeInTheDocument();
  });
  it('does not apply a refresh made for roles with errors',async()=>{
    native.preparationSuggest.mockImplementation(async(a:PreparationAnalysis,o:PreparationOptions)=>{const reply=await echo(a,o);return {...reply,source:{...reply.source!,errors:['Implausible segment: shin_L → foot_L']}};});
    render(<Harness/>);await check();correctOnPage();
    const before=saved();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('No problems found.');
    expect(native.preparationSuggest).toHaveBeenCalledOnce();
    expect(saved()).toEqual(before);
    expect(native.preparationReview.mock.calls.at(-1)![2]).toEqual(before);
  });
  it('lists stale matches as one item with a button that refreshes them and checks again',async()=>{
    const bones=Array.from({length:20},(_,i)=>`bone_${i}`);
    native.preparationReview.mockResolvedValueOnce([{tab:'mapping',kind:'stale_following',bones,message:'20 body-following matches no longer fit your body roles (bone_0, bone_1, bone_2, bone_3, bone_4 and 15 more). On the Joint matches tab, press Refresh suggestions using my roles, or choose targets for these bones.'}]).mockResolvedValue([]);
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('1 thing to fix before preparing');
    expect(native.preparationConvert).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('tab',{name:/Joint matches/}));
    expect(screen.getByText(/20 body-following matches no longer fit your body roles\. Refresh suggestions/)).toBeVisible();
    const results=screen.getByRole('region',{name:'Review results'});
    fireEvent.click(within(results).getByRole('button',{name:'Refresh the matches'}));
    await screen.findByText('No problems found.');
    expect(native.preparationSuggest).toHaveBeenCalledOnce();
    expect(native.preparationReview).toHaveBeenCalledTimes(2);
  });
  it('offers Refresh the matches for twins of the arm bones that follow another joint',async()=>{
    const message='These bones carry the skin of the arms but follow another joint, so the arms would stay behind while the hands go with the hero\'s: sleeve_upper_L → clavicle_L, sleeve_lower_L → clavicle_L. Each starts at an arm joint beside the arm bone. On the Joint matches tab, press Refresh suggestions using my roles so they follow the arms.';
    native.preparationReview.mockResolvedValueOnce([{tab:'mapping',kind:'arm_twins',bones:['sleeve_upper_L','sleeve_lower_L'],message}]).mockResolvedValue([]);
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('1 thing to fix before preparing');
    expect(native.preparationConvert).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('tab',{name:/Joint matches/}));
    expect(screen.getByText('2 bones carry the skin of the arms but follow another joint, such as the shoulder. Refresh suggestions so they follow the arms.')).toBeVisible();
    const results=screen.getByRole('region',{name:'Review results'});
    expect(within(results).getByText(message)).toBeVisible();
    fireEvent.click(within(results).getByRole('button',{name:'Refresh the matches'}));
    await screen.findByText('No problems found.');
    expect(native.preparationSuggest).toHaveBeenCalledOnce();
    expect(native.preparationReview).toHaveBeenCalledTimes(2);
  });
  it('offers Use the detected groups for saved groups that are not detected, in the results and on Moving parts',async()=>{
    const message='Some saved moving parts are no longer found in your model. On the Moving parts tab, press Use the detected groups (or Load and check only if you changed the model file).';
    native.preparationReview.mockResolvedValueOnce([{tab:'physics bones',kind:'stale_physics_groups',message}]).mockResolvedValue([]);
    const options={...guessed(),physics_roots:['Hair_0','LegA_L','gone_root']};
    native.preparationResume.mockResolvedValue({analysis,result:{...output,dmx:'C:\\old.dmx'}});
    render(<Harness start={{...initial,preparation_report:'C:\\report.json',preparation_options:options}}/>);
    fireEvent.click(screen.getByRole('button',{name:'Reopen the last preparation'}));await screen.findByText('Prepared output');
    fireEvent.click(screen.getByRole('tab',{name:/Moving parts/}));
    expect(screen.getByText(/A saved group is no longer detected: gone_root\. Press Use the detected groups/)).toBeVisible();
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('1 thing to fix before preparing');
    expect(screen.getByText(message)).toBeVisible();
    fireEvent.click(within(screen.getByRole('region',{name:'Review results'})).getByRole('button',{name:'Use the detected groups'}));
    await screen.findByText('No problems found.');
    expect(saved().physics_roots).toEqual(['Hair_0','LegA_L']);
    expect((native.preparationReview.mock.calls.at(-1)![2] as PreparationOptions).physics_roots).toEqual(['Hair_0','LegA_L']);
    expect(screen.queryByText(/no longer detected/)).not.toBeInTheDocument();
  });
});

describe('A model that has no moving part left',()=>{
  // The object that carried the hair is set aside: its bones have no skin any more, and the real leg is a body part.
  const body=weighted.filter(name=>!/^(Hair|Rope)/.test(name)),bald={...analysis,analysis:{...analysis.analysis,bones:rig.filter(b=>!/^(Hair|Rope)/.test(b.name)),weighted_bones:body},suggestions:{...analysis.suggestions,source:identity(corrected),mapping:Object.fromEntries(Object.entries(corrected).map(([role,name])=>[name,hero[role as Role]!]))}} as unknown as PreparationAnalysis;
  const options={source_roles:corrected,target_roles:hero,mapping:bald.suggestions.mapping,mapping_anchors:{},preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:['Hair_0'],physics_offered:['Hair_0','Rope_L_0']} as PreparationOptions;
  // What Rust answers (`secondary_bones::selection_for`).
  const review=async(_:Project,__:PreparationAnalysis,sent:PreparationOptions)=>!sent.preserve_physics_bones?[]:sent.physics_roots?.length?[{tab:'physics bones',kind:'stale_physics_groups',message:'Some saved moving parts are no longer found in your model. On the Moving parts tab, press Use the detected groups (or Load and check only if you changed the model file).'}]:[{tab:'physics bones',message:'Choose the detected physics groups to keep.'}];
  const open=async(start:PreparationOptions)=>{native.preparationReview.mockImplementation(review);native.preparationResume.mockResolvedValue({analysis:bald,result:{...output,dmx:'C:\\old.dmx'}});
    const view=render(<Harness start={{...initial,preparation_report:'C:\\report.json',preparation_options:start as unknown as Project['preparation_options']}}/>);fireEvent.click(screen.getByRole('button',{name:'Reopen the last preparation'}));await screen.findByText('Prepared output');return view;};
  it('is prepared without moving parts by one press on the first stop, also where a project kept an empty choice',async()=>{
    for(const physics_roots of [['Hair_0'],[]]){
      const view=await open({...options,physics_roots});fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('1 thing to fix before preparing');const results=within(screen.getByRole('region',{name:'Review results'}));
      expect(results.getByText('No moving parts are found in your model any more. Prepare without moving parts switches “Keep existing physics bones (rig only)” off and prepares your model.')).toBeVisible();
      expect(results.queryByRole('button',{name:'Use the detected groups'})).toBeNull();fireEvent.click(results.getByRole('button',{name:'Prepare without moving parts'}));
      await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledOnce());expect((native.preparationConvert.mock.calls[0][2] as PreparationOptions).preserve_physics_bones).toBe(false);
      await vi.waitFor(()=>expect(current().dmx).toBe(output.dmx));expect(saved()).toMatchObject({preserve_physics_bones:false,physics_roots});view.unmount();native.preparationConvert.mockClear();
    }
  });
  it('goes on without them from the Moving parts tab too',async()=>{
    await open(options);fireEvent.click(screen.getByRole('tab',{name:/Moving parts/}));
    const alert=screen.getByRole('alert');expect(alert).toHaveTextContent('No moving parts are found in your model any more. Go on without moving parts switches “Keep existing physics bones (rig only)” off.');
    fireEvent.click(within(alert).getByRole('button',{name:'Go on without moving parts'}));expect(saved().preserve_physics_bones).toBe(false);expect(screen.queryByRole('alert')).toBeNull();
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('No problems found.');
  });
});

describe('Automatic preparation in Simple mode',()=>{
  it('still prepares without any clicks and without an extra refresh',async()=>{
    const next=vi.fn();
    render(<Harness start={{...initial,preparation_source:''}} next={next} expert={false}/>);
    act(()=>{window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:{path:'C:\\models\\mine.blend',auto:true}}));});
    await vi.waitFor(()=>expect(next).toHaveBeenCalledOnce());
    expect(native.preparationSuggest).not.toHaveBeenCalled();
    expect(native.preparationConvert.mock.calls[0][2]).toMatchObject({reviewed:true,source_roles:wrong,physics_roots:['Hair_0','LegA_L']});
    expect(current().dmx).toBe(output.dmx);
  });
});

describe('A copy made for another hero',()=>{
  it('makes the matches again from the carried body roles and keeps every carried choice at its first preparation',async()=>{
    const next=vi.fn();
    const carried={source_roles:corrected,physics_roots:['Hair_0'],physics_kinds:{Hair_0:'hair'},physics_offered:['Hair_0','Rope_L_0'],preserve_physics_bones:true,automatic_secondary_motion:true,
      fit_mode:'preserve_proportions',fit_floor:'legs',shape_key_mode:'basis_static'} as PreparationOptions;
    render(<Harness start={{...initial,copied_report:'C:\\first\\preparation-report.json',preparation_options:carried as unknown as Project['preparation_options']}} next={next} expert={false}/>);
    act(()=>{window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:{path:initial.preparation_source,auto:true}}));});
    await vi.waitFor(()=>expect(next).toHaveBeenCalledOnce());
    // The matches are made from the user's roles, not from the fresh guess (which took the rope for the leg).
    expect(native.preparationSuggest.mock.calls[0][1]).toMatchObject({source_roles:corrected,fit_floor:'legs'});
    expect(native.preparationConvert.mock.calls[0][2]).toMatchObject({reviewed:true,source_roles:corrected,physics_roots:['Hair_0'],physics_kinds:{Hair_0:'hair'},
      fit_mode:'preserve_proportions',fit_floor:'legs',shape_key_mode:'basis_static'});
  });
  it('and a project given another hero do so: the matches are made from the kept roles, the other choices stay',async()=>{
    const next=vi.fn(),before={...initial,original_model:'models/heroes/before.vmdl',preparation_options:{source_roles:corrected,target_roles:{pelvis:'old'},mapping:{Hips:'old'},physics_roots:['Hair_0'],physics_offered:['Hair_0','Rope_L_0'],preserve_physics_bones:true,automatic_secondary_motion:true,fit_mode:'preserve_proportions',fit_floor:'legs'}} as unknown as Project;
    const given=withKeptChoices(before,{...initial,preparation_options:{}});expect(given.preparation_options).not.toHaveProperty('mapping');
    render(<Harness start={given} next={next} expert={false}/>);act(()=>{window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:{path:initial.preparation_source,auto:true}}));});await vi.waitFor(()=>expect(next).toHaveBeenCalledOnce());
    expect(native.preparationConvert.mock.calls[0][2]).toMatchObject({source_roles:corrected,physics_roots:['Hair_0'],fit_mode:'preserve_proportions',fit_floor:'legs'});
  });
  it('leaves an ordinary project without matches to the fresh guess, as before',async()=>{
    const next=vi.fn();
    render(<Harness start={{...initial,preparation_options:{source_roles:corrected} as unknown as Project['preparation_options']}} next={next} expert={false}/>);
    act(()=>{window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:{path:initial.preparation_source,auto:true}}));});
    await vi.waitFor(()=>expect(next).toHaveBeenCalledOnce());
    expect(native.preparationConvert.mock.calls[0][2]).toMatchObject({source_roles:wrong});
  });
});

describe('A gun file chosen on the page',()=>{
  const gunFile=(...sides:('R'|'L')[])=>({...analysis,suggestions:{...analysis.suggestions,source:identity(corrected)},analysis:{...analysis.analysis,bones:armed(...sides),weighted_bones:armedWeights(...sides),
    weapons:sides.map(side=>({id:`gun_file_${side}`,objects:[`gun_file_${side}`],vertices:24,bounds:[[0,0,0],[1,1,1]],sample:[[0,0,0]],attach_bone:'Chest',attach_kind:'placed',keywords:[],elongation:3,gun_file:true}))},
    weapon_suggestion:sides.length?{enabled:true,action:'replace',objects:['gun_file_R']}:null}) as unknown as PreparationAnalysis;
  it('with two guns for a hero with one reports no lost group, nor does taking it away again',async()=>{
    native.preparationInspect.mockResolvedValue(gunFile('R','L'));
    const options={source_roles:corrected,target_roles:hero,mapping:{Hips:'pelvis'},preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:['Hair_0'],physics_offered:['Hair_0','Rope_L_0']} as PreparationOptions;
    render(<Harness start={{...initial,preparation_options:options as unknown as Project['preparation_options']}}/>);await check();
    expect(saved().weapon).toMatchObject({objects:['gun_file_R']});expect(saved().physics_roots).toEqual(['Hair_0','gun_file_tag_R']);
    fireEvent.click(screen.getByRole('tab',{name:/Moving parts/}));
    expect(screen.queryByText(/no longer detected/)).not.toBeInTheDocument();expect(screen.queryByText(/found since your choices were saved/)).not.toBeInTheDocument();
    native.preparationInspect.mockResolvedValue(gunFile());await check();
    expect(saved().physics_roots).toEqual(['Hair_0']);expect(screen.queryByText(/no longer detected/)).not.toBeInTheDocument();
  });
});

describe('A project saved when fewer moving parts were found',()=>{
  // 27 strands hang from the head; the project was saved with 9 of them and 2 groups that are not found now.
  const strands=Array.from({length:27},(_,i)=>`Hair_s${String(i+1).padStart(2,'0')}_0`);
  const bones=[...rig.filter(b=>!b.name.startsWith('Hair')),...strands.flatMap((name,i)=>{const x=(i-13)*0.4;return [at(name,'Head',[x,-1,17]),at(name.replace(/_0$/,'_1'),name,[x,-1.5,15])];})];
  const roles={...corrected},weights=['Hips','Spine','Chest','Neck','Head','LegA_L','LegB_L','LegC_L','LegD_L',...bones.filter(b=>b.name.startsWith('Hair')).map(b=>b.name)];
  const base={source_roles:roles,target_roles:hero,mapping:Object.fromEntries(Object.entries(roles).map(([role,name])=>[name,hero[role as Role]!])),mapping_anchors:{},influence_limit:4,complete_mapping:true,arm_skinning:'smooth_twist',preserve_physics_bones:true,automatic_secondary_motion:true} as PreparationOptions;
  const found=physicsGroups(bones,weights,base).map(g=>g.root),before=found.slice(0,9),gone=['Lost_A','Lost_B'];
  const wide={...analysis,analysis:{...analysis.analysis,bones,weighted_bones:weights,springs:{[found[20]]:{source:'VRM',goal:0.5,drag:0.4,gravity:0}}},
    suggestions:{...analysis.suggestions,source:identity(roles),mapping:base.mapping}} as unknown as PreparationAnalysis;
  const open=(options:PreparationOptions,props:{next?:()=>void;earlier?:EarlierLegWay}={})=>{
    native.preparationInspect.mockResolvedValue(wide);native.preparationResume.mockResolvedValue({analysis:wide,result:{...output,dmx:'C:\\old.dmx'}});
    return render(<Harness {...props} start={{...initial,...(props.earlier?{dmx:'C:\\old.dmx'}:{}),preparation_report:'C:\\report.json',preparation_options:options as unknown as Project['preparation_options']}}/>);
  };
  const reopen=async()=>{fireEvent.click(screen.getByRole('button',{name:'Reopen the last preparation'}));await screen.findByText('Prepared output');};
  const parts=()=>fireEvent.click(screen.getByRole('tab',{name:/Moving parts/}));
  const use=()=>fireEvent.click(within(screen.getByRole('alert')).getByRole('button',{name:'Use the detected groups'}));
  /** The saved choices after the button: `checked` by Load and check only, or on the reopened preparation. */
  async function after(options:PreparationOptions,checked:boolean){
    const view=open(options);if(checked)await check();else await reopen();
    parts();const message=screen.getByRole('alert').textContent!;use();
    const result=saved();view.unmount();return {result,message};
  }
  const chosen=({physics_roots,physics_offered,physics_kinds,physics_springs}:PreparationOptions)=>({physics_roots,physics_offered,physics_kinds,physics_springs});
  const oldSprings={Lost_A:{source:'VRM',goal:1,drag:1,gravity:0}} as unknown as PreparationOptions[string];

  it('ends with the same moving parts on a reopened preparation as after a check, and the message counts the added ones',async()=>{
    expect(found).toHaveLength(27);
    const options={...base,physics_roots:[...before,...gone]};
    const a=await after(options,true),b=await after(options,false);
    expect(a.result.physics_roots).toEqual(found);expect(a.result.physics_offered).toEqual(found);
    expect(chosen(b.result)).toEqual(chosen(a.result));
    expect(b.result.physics_springs).toHaveProperty(found[20]);
    expect(b.message).toContain('2 saved groups are no longer detected: Lost_A, Lost_B. Press Use the detected groups to keep only the groups found now, or Load and check only if you changed the model file. Use the detected groups also adds 18 groups found since your choices were saved.');
    // The check had added them already.
    expect(a.message).toContain('2 saved groups are no longer detected');expect(a.message).not.toContain('also adds');
  });
  it('counts one added group',async()=>{
    expect((await after({...base,physics_roots:[...found.slice(0,26),...gone]},false)).message).toContain('Use the detected groups also adds 1 group found since your choices were saved.');
  });
  it('adds them with the button in the review results too',async()=>{
    native.preparationReview.mockResolvedValueOnce([{tab:'physics bones',kind:'stale_physics_groups',message:'Some saved moving parts are no longer found in your model.'}]).mockResolvedValue([]);
    open({...base,physics_roots:[...before,...gone]});await reopen();
    fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('1 thing to fix before preparing');
    const results=within(screen.getByRole('region',{name:'Review results'}));
    expect(results.getByText('Some saved moving parts are no longer found in your model. Use the detected groups also adds 18 groups found since your choices were saved.')).toBeVisible();
    fireEvent.click(results.getByRole('button',{name:'Use the detected groups'}));
    await screen.findByText('No problems found.');
    expect(saved().physics_roots).toEqual(found);expect(saved().physics_offered).toEqual(found);
    expect((native.preparationReview.mock.calls.at(-1)![2] as PreparationOptions).physics_roots).toEqual(found);
  });
  it('leaves unticked parts unticked with and without a check',async()=>{
    const options={...base,physics_roots:[...before,...gone],physics_offered:[...found,...gone],physics_springs:oldSprings};
    for(const checked of [true,false]){
      const {result,message}=await after(options,checked);
      expect(result.physics_roots).toEqual(before);expect(result.physics_offered).toEqual(found);
      expect(result).not.toHaveProperty('physics_springs');
      expect(message).not.toContain('also adds');
    }
  });
  it('leaves unticked parts off when every ticked part is gone',async()=>{
    const options={...base,physics_offered:[...found,...gone]};
    // Every ticked part is gone and the others were unticked: nothing comes back.
    for(const checked of [true,false])expect((await after({...options,physics_roots:gone},checked)).result.physics_roots).toEqual([]);
  });
  it('records a part as offered only when it was added or acted on: a tick on a reopened preparation leaves the others new',async()=>{
    open({...base,physics_roots:before});await reopen();parts();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    const box=(root:string)=>document.getElementById(`${groupRowId(root)}-check`)!;
    fireEvent.click(box(before[0]));fireEvent.click(box(found[10]));fireEvent.click(box(found[10]));
    expect(saved().physics_roots).toEqual(before.slice(1));
    expect(saved().physics_offered).toEqual([...before,found[10]]);
    // The next check adds the parts never offered; the two unticked ones stay off.
    await check();
    expect([...saved().physics_roots!].sort()).toEqual(found.filter(root=>root!==before[0]&&root!==found[10]).sort());
    // Clear group selection acts on every group.
    parts();fireEvent.click(screen.getByRole('button',{name:'Clear group selection'}));
    expect(saved()).toMatchObject({physics_roots:[],physics_offered:found});
  });
  const prepare=async()=>{fireEvent.click(screen.getByRole('tab',{name:/Fit & review/}));fireEvent.click(screen.getAllByRole('button',{name:/^Prepare model( again)?$/}).at(-1)!);await vi.waitFor(()=>expect(native.preparationAccept).toHaveBeenCalled());await screen.findByText('Prepared output');};
  const converted=()=>native.preparationConvert.mock.calls.at(-1)![2] as PreparationOptions;
  const word=/found since your choices were saved/;
  it('Prepare model on a reopened preparation adds the parts found since, as a check does, and says how many',async()=>{
    const options={...base,physics_roots:before};
    const view=open(options);await check();const checked=chosen(saved());view.unmount();
    const again=open(options);await reopen();parts();
    expect(screen.getByText('18 groups were found since your choices were saved. Press Add now to add them, then untick any you do not want.')).toBeVisible();
    expect(saved()).toEqual(options);
    await prepare();
    expect(chosen(converted())).toEqual(checked);expect(converted().physics_roots).toEqual(found);
    expect(saved().physics_roots).toEqual(found);
    parts();expect(screen.getByText('18 groups found since your choices were saved were added. Untick any you do not want.')).toBeVisible();
    // A part unticked now stays off when the preparation is reopened and made again, and there is nothing to say.
    fireEvent.click(document.getElementById(`${groupRowId(found[20])}-check`)!);
    expect(screen.queryByText(word)).not.toBeInTheDocument();
    const kept=found.filter(root=>root!==found[20]),later=saved();
    expect(later).toMatchObject({physics_roots:kept,physics_offered:found});
    again.unmount();native.preparationAccept.mockClear();
    open(later);await reopen();parts();expect(screen.queryByText(word)).not.toBeInTheDocument();
    await prepare();expect(converted().physics_roots).toEqual(kept);
    parts();expect(screen.queryByText(word)).not.toBeInTheDocument();
  });
  it('Prepare model again on the card of an earlier version adds them too',async()=>{
    const next=vi.fn();
    open({...base,physics_roots:before},{next,earlier:{prepared:'ankles',now:'shins'}});
    fireEvent.click(screen.getByRole('button',{name:'Prepare model again'}));
    await vi.waitFor(()=>expect(next).toHaveBeenCalledOnce());
    expect(native.preparationInspect).not.toHaveBeenCalled();
    expect(converted().physics_roots).toEqual(found);expect(saved().physics_roots).toEqual(found);
    parts();expect(screen.getByText('18 groups found since your choices were saved were added. Untick any you do not want.')).toBeVisible();
  });
  it('Add now adds them before preparing, so that some can be unticked first',async()=>{
    open({...base,physics_roots:found.slice(0,26)});await reopen();parts();
    expect(screen.getByText('1 group was found since your choices were saved. Press Add now to add it, then untick it if you do not want it.')).toBeVisible();
    fireEvent.click(screen.getByRole('button',{name:'Add now'}));
    expect(saved().physics_roots).toEqual(found);
    expect(screen.getByText('1 group found since your choices were saved was added. Untick it if you do not want it.')).toBeVisible();
    fireEvent.click(document.getElementById(`${groupRowId(found[26])}-check`)!);
    expect(screen.queryByText(word)).not.toBeInTheDocument();
    await prepare();expect(converted().physics_roots).toEqual(found.slice(0,26));
  });
  it('names Prepare model only while the bar at the foot offers it',async()=>{
    native.preparationHandoffCheck.mockResolvedValue({state:'passes'});
    const bar=()=>[...document.querySelectorAll('.studio-action-bar button')].map(button=>button.textContent),box=(root:string)=>document.getElementById(`${groupRowId(root)}-check`)!;
    const line=()=>document.querySelector('.prep-physics-found p')!.textContent;
    const alone='Press Add now to add them, then untick any you do not want.',both='Prepare model adds them, or press Add now and untick any you do not want.';
    const start={...initial,dmx:'C:\\old.dmx',preparation_report:'C:\\report.json',preparation_options:{...base,physics_roots:before} as unknown as Project['preparation_options']};
    native.preparationResume.mockResolvedValue({analysis:wide,result:{...output,dmx:'C:\\old.dmx'}});
    // In use: the bar offers no Prepare model.
    let view=render(<Harness start={start} next={()=>undefined}/>);await reopen();parts();
    expect(screen.getByText('Your prepared model is in use')).toBeVisible();expect(bar()).not.toContain('Prepare model');expect(line()).toContain(alone);
    // A group changed: ready to prepare, with 18 still not added.
    fireEvent.click(box(before[0]));
    expect(screen.getByText('Ready to prepare')).toBeVisible();expect(bar()).toContain('Prepare model');expect(line()).toBe(`18 groups were found since your choices were saved. ${both}`);view.unmount();
    // A prepared model that is not used yet.
    view=render(<Harness start={{...start,dmx:'C:\\other.dmx'}}/>);await reopen();parts();
    expect(screen.getByText('Prepared model available')).toBeVisible();expect(bar()).not.toContain('Prepare model');expect(line()).toContain(alone);view.unmount();
    // The choices changed since the model in use was prepared.
    native.preparationHandoffCheck.mockResolvedValue({state:'refused',error:{kind:'validation',message:'The moving-part choices changed since this model was prepared.',details:''}});
    render(<Harness start={start}/>);await reopen();parts();
    await screen.findByText('Your choices changed since this model was prepared');expect(bar()).toContain('Prepare model');expect(line()).toContain(both);
  });
  it('says how many Load and check only added to the saved choices',async()=>{
    const added='18 groups found since your choices were saved were added. Untick any you do not want.';
    let view=open({...base,physics_roots:before});await check();parts();
    expect(saved().physics_roots).toEqual(found);expect(screen.getByText(added)).toBeVisible();
    fireEvent.click(document.getElementById(`${groupRowId(found[20])}-check`)!);expect(screen.queryByText(word)).not.toBeInTheDocument();
    // Checked again: the part stays off and nothing is new.
    await check();expect(saved().physics_roots).not.toContain(found[20]);parts();expect(screen.queryByText(word)).not.toBeInTheDocument();view.unmount();
    // A model checked for the first time, and one whose parts are all saved.
    for(const options of [{},{...base,physics_roots:found}]){view=open(options as PreparationOptions);await check();parts();expect(screen.queryByText(word)).not.toBeInTheDocument();view.unmount();}
  });
  it('says that they were added until the groups are changed',async()=>{
    open({...base,physics_roots:before});await reopen();parts();
    const added='18 groups found since your choices were saved were added. Untick any you do not want.',box=(root:string)=>document.getElementById(`${groupRowId(root)}-check`)!;
    fireEvent.click(screen.getByRole('button',{name:'Add now'}));expect(screen.getByText(added)).toBeVisible();
    // Another choice is no change of the groups.
    fireEvent.click(screen.getByRole('checkbox',{name:/^Automatically add hair, cloth and tail motion/}));
    expect(saved().automatic_secondary_motion).toBe(false);expect(screen.getByText(added)).toBeVisible();
    fireEvent.click(box(found[20]));expect(screen.queryByText(word)).not.toBeInTheDocument();
    // Ticking it again does not bring the line back.
    fireEvent.click(box(found[20]));expect([...saved().physics_roots!].sort()).toEqual([...found].sort());
    expect(screen.queryByText(word)).not.toBeInTheDocument();
  });
  it('says and changes nothing when nothing new was found, or the other parts were offered before',async()=>{
    for(const options of [{...base,physics_roots:found},{...base,physics_roots:before,physics_offered:found}]){
      native.preparationAccept.mockClear();
      const view=open(options);await reopen();parts();expect(screen.queryByText(word)).not.toBeInTheDocument();
      await prepare();expect(converted()).toEqual({...options,reviewed:true});
      parts();expect(screen.queryByText(word)).not.toBeInTheDocument();view.unmount();
    }
    // Automatic motion or the kept bones off: a check adds nothing either.
    for(const off of [{automatic_secondary_motion:false},{preserve_physics_bones:false}]){const options={...base,physics_roots:before,...off};expect(foundSince(wide,options)).toEqual({options,added:[]});}
  });
  it('changes nothing on reopening, and reports no lost group, when every saved part is still found',async()=>{
    const options={...base,physics_roots:before};
    open(options);await reopen();parts();
    expect(saved()).toEqual(options);expect(screen.queryByText(/no longer detected|also adds/)).not.toBeInTheDocument();
  });
  it('keeps no empty record while groups are detected (an empty one says that none were)',()=>{
    const groups=physicsGroups(bones,weights,base);
    expect(offeredGroups(groups,{},{})).toBeUndefined();expect(offeredGroups([],{},{})).toEqual([]);
  });
});
