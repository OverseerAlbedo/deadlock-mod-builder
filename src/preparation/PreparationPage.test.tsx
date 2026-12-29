import { useState } from 'react';
import { act, fireEvent,render,screen,within } from '@testing-library/react';
import { beforeEach,describe,expect,it,vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { PREPARED_NOTES } from './preparedNotes';
import { preparedEvent } from '../components/preparedEvent';
import type { PreparationAnalysis } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const initial={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,preparation_options:{},model_input_mode:'rigged_humanoid'} as unknown as Project;
const output={dmx:'C:\\prepared.dmx',blend:'C:\\prepared.blend',report:'C:\\report.json',textures:'',target_model:analysis.target_model,warnings:[]};
function Harness({start=initial,next,expert}:{start?:Project;next?:(notes?:readonly string[])=>void;expert?:boolean}){const[project,setProject]=useState(start);return <><PreparationPage project={project} update={setProject} busy={false} operate={async(_,task)=>task()} next={next} expert={expert}/><output data-testid="project">{JSON.stringify(project)}</output></>;}
const current=()=>JSON.parse(screen.getByTestId('project').textContent!) as Project;
const openPanel=(name:string)=>fireEvent.click(screen.getByRole('tab',{name:new RegExp(name)}));
/** Opens a top-bar menu (Model file & orientation, Preparation mode, Scene objects, Notes). */
const openMenu=(name:RegExp)=>fireEvent.click(screen.getByRole('button',{name}));
/** Opens a Fit & review group by its chip (Proportions, Feet, Legs, Arms & hands, Face in the game). */
const openGroup=(name:string)=>fireEvent.click(screen.getByRole('tab',{name:new RegExp(`^${name}`)}));
/** The option cards of a radio group (what were drop-downs): their values and the checked one. */
const radios=(group:string)=>within(screen.getByRole('radiogroup',{name:group})).getAllByRole('radio') as HTMLInputElement[];
const chosen=(group:string)=>radios(group).find(radio=>radio.checked)?.value??'';
const choose=(group:string,value:string)=>fireEvent.click(radios(group).find(radio=>radio.value===value)!);
/** Inspect without preparing (the review tabs are then shown). After a check the button is in the
 * Model file & orientation menu. */
async function check(){if(!screen.queryByRole('button',{name:'Load and check only'}))openMenu(/Model file & orientation/);fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});}
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);
  native.preparationConvert.mockResolvedValue(output);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.preparationWeaponPreview.mockReturnValue(new Promise(()=>undefined));native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>({...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend}));});
describe('Native preparation review boundary',()=>{
  it('keeps bulk tools visible and explains the missing body-role dependency',async()=>{
    native.preparationInspect.mockResolvedValue({...analysis,suggestions:{...analysis.suggestions,
      source:{...analysis.suggestions.source,errors:['Assign humanoid roles: neck'],missing:['neck']},
      assistance:{policy:'test',labels:{},warnings:[],anchors:{},entries:[]}}});
    render(<Harness/>);await check();openPanel('Joint matches');
    expect(screen.getByRole('button',{name:'Follow pelvis, keep offset for all (0)'})).toBeDisabled();
    expect(screen.getByRole('button',{name:'Follow suggested joints, keep offsets for all (0)'})).toBeDisabled();
    // Each fix is a box with its own sentence, also with nothing to apply; the text about both stands once beside them.
    expect(screen.getByRole('button',{name:'Follow pelvis, keep offset for all (0)'})).toHaveTextContent('Every remaining pelvis suggestion.');
    expect(screen.getByRole('button',{name:'Follow suggested joints, keep offsets for all (0)'})).toHaveTextContent('Each bone follows its suggested joint.');
    expect(document.querySelectorAll('.prep-quickfixes > .studio-note')).toHaveLength(1);
    expect(document.querySelector('.prep-quickfixes > .studio-note')?.textContent).toMatch(/^Applies to remaining suggestions/);
    expect(screen.getByText('Source: Assign humanoid roles: neck')).toBeVisible();
    fireEvent.click(screen.getByRole('button',{name:'Review body roles'}));
    expect(screen.getByRole('tab',{name:/Body roles/})).toHaveAttribute('aria-selected','true');
  });
  it('refreshes follow suggestions with manual roles intact after a role edit',async()=>{
    render(<Harness/>);await check();
    const alternative=analysis.analysis.bones.find(b=>b.name!==analysis.suggestions.source!.roles.head)!;
    fireEvent.change(screen.getByLabelText('Source head'),{target:{value:alternative.name}});openPanel('Joint matches');
    expect(screen.getByText('Body roles changed. Refresh suggestions to use your current choices.')).toBeVisible();
    fireEvent.click(screen.getByRole('button',{name:'Refresh suggestions using my roles'}));
    await vi.waitFor(()=>expect(native.preparationSuggest).toHaveBeenCalledWith(expect.anything(),expect.objectContaining({source_roles:expect.objectContaining({head:alternative.name}),target_roles:analysis.suggestions.target.roles})));
  });
  it('re-detects body roles instead of pinning stale saved roles',async()=>{
    render(<Harness/>);await check();
    fireEvent.change(screen.getByLabelText('Target shin_R'),{target:{value:analysis.target[0].name}});
    openMenu(/^Notes/);
    fireEvent.click(screen.getByRole('button',{name:'Re-detect body mapping'}));
    await vi.waitFor(()=>expect(native.preparationSuggest).toHaveBeenCalledWith(expect.anything(),expect.objectContaining({source_roles:{},target_roles:{}})));
  });
  it('says No problems found over a reopened preparation without notes, and only there',async()=>{
    const reopen=async(warnings:string[])=>{
      native.preparationResume.mockResolvedValue({analysis,result:{...output,warnings}});
      const view=render(<Harness start={{...initial,preparation_source:'C:\\workspace\\source.blend',preparation_report:'C:\\report.json'}}/>);
      fireEvent.click(screen.getByRole('button',{name:'Reopen the last preparation'}));await screen.findByText('Prepared output');
      const line=screen.queryByRole('region',{name:'Review results'})?.textContent;view.unmount();return line;
    };
    expect(await reopen([])).toBe('No problems found.Review results');
    expect(await reopen(['Surface normals were recomputed.'])).toBeUndefined();
  });
  it('retains the saved choices when checking the original source again after reopening its preparation',async()=>{
    const options={mapping:analysis.suggestions.mapping,source_roles:analysis.suggestions.source!.roles,target_roles:analysis.suggestions.target.roles,influence_limit:3,shape_key_mode:'current_static',fit_mode:'preserve_proportions',preserve_physics_bones:true,physics_roots:['saved branch']};
    native.preparationResume.mockResolvedValue({analysis,result:{...output,dmx:'C:\\old.dmx'}});
    render(<Harness start={{...initial,preparation_source:'C:\\workspace\\source.blend',preparation_report:'C:\\report.json',preparation_options:options}}/>);
    fireEvent.click(screen.getByRole('button',{name:'Reopen the last preparation'}));await screen.findByText('Prepared output');
    await check();
    expect(native.preparationSuggest).toHaveBeenCalledWith(expect.anything(),expect.objectContaining(options));
    openPanel('Fit & review');
    expect(chosen('Model fitting')).toBe('preserve_proportions');
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('No problems found.');
    expect(native.preparationReview.mock.calls.at(-1)![2]).toMatchObject({influence_limit:3,shape_key_mode:'current_static',preserve_physics_bones:true,physics_roots:['saved branch']});
  });
  it('prepares in one click with the chosen fit, then continues to the next step',async()=>{
    const next=vi.fn();
    // Starts from a saved Match hero proportions (new models start from Settings → Default fit, see prepDefaults.test).
    render(<Harness start={{...initial,preparation_options:{fit_mode:'match_target'}}} next={next}/>);await check();openPanel('Fit & review');
    expect(chosen('Model fitting')).toBe('match_target');
    choose('Model fitting','preserve_proportions');
    expect(screen.getByText(/Keeps the source torso, neck, head and leg proportions/)).toBeVisible();
    openGroup('Arms & hands');
    expect(screen.getByLabelText('Align arms to hero joints (recommended)')).toBeChecked();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));
    await vi.waitFor(()=>expect(next).toHaveBeenCalledOnce());
    // Prepare checks the current choices again right before converting, and the click is the review.
    expect(native.preparationReview).toHaveBeenCalledOnce();
    expect(native.preparationConvert.mock.calls.at(-1)![2]).toMatchObject({fit_mode:'preserve_proportions',mapping:analysis.suggestions.mapping,reviewed:true});
    expect(native.preparationAccept).toHaveBeenCalledWith(expect.anything(),output);
    expect(current().dmx).toBe(output.dmx);
    expect(await screen.findByText('Your prepared model is in use')).toBeVisible();
  });
  it('says the check still holds after a conversion whose accepted choices come back in another key order',async()=>{
    // The backend saves the options it converted with, its keys in sorted order.
    native.preparationAccept.mockImplementation(async(project:Project,result:typeof output)=>{
      const sorted=Object.fromEntries(Object.entries(project.preparation_options as Record<string,unknown>).sort(([a],[b])=>a<b?-1:1));
      return {...project,dmx:result.dmx,preparation_report:result.report,preparation_blend:result.blend,preparation_options:sorted};
    });
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));
    expect(await screen.findByText('Your prepared model is in use')).toBeVisible();
    expect(screen.getByText('No problems found.')).toBeVisible();
    expect(screen.queryByText('Choices changed. Check again.')).toBeNull();
  });
  it('uses smooth twist weights for fresh inspection and sends a changed arm skinning',async()=>{
    render(<Harness/>);await check();openPanel('Fit & review');openGroup('Arms & hands');
    expect(chosen('Arm skinning')).toBe('smooth_twist');
    choose('Arm skinning','source');
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationConvert.mock.calls.at(-1)![2].arm_skinning).toBe('source');
  });
  it('lines up the ankles by default and sends a chosen Feet on the floor fit',async()=>{
    render(<Harness/>);await check();openPanel('Fit & review');openGroup('Feet');
    expect(chosen('Feet on the floor')).toBe('ankles');
    expect(radios('Feet on the floor').map(radio=>radio.value)).toEqual(['ankles','legs','lift']);
    choose('Feet on the floor','lift');
    expect(screen.getByText(/Moves the whole model up or down so the soles touch the floor/)).toBeVisible();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationConvert.mock.calls.at(-1)![2].fit_floor).toBe('lift');
  });
  it('offers Leg joints only with Preserve source proportions, sends it and shows what the conversion measured',async()=>{
    const legFit={policy:'leg-joint-fit-v1',mode:'joints',applied:true,ignored_reason:null,body_scale:1,length_scale:{thigh_L:0.9505,shin_L:0.8905,thigh_R:0.9505,shin_R:0.8905},lean_degrees:4.2,joint_offsets_inches:{hip_L:0,hip_R:0,knee_L:0,knee_R:0,ankle_L:0,ankle_R:0,spine:11.1,chest:12.3,neck:3.3,head:4.3},knee_gap_at_90_degrees_inches:0};
    native.preparationConvert.mockResolvedValue({...output,leg_fit:legFit});
    render(<Harness start={{...initial,preparation_options:{fit_mode:'match_target'}}}/>);await check();openPanel('Fit & review');
    openGroup('Legs');
    expect(screen.queryByLabelText('Leg joints')).toBeNull();
    openGroup('Proportions');choose('Model fitting','preserve_proportions');openGroup('Legs');
    expect(chosen('Leg joints')).toBe('pelvis');
    const choices=()=>radios('Leg joints').map(radio=>radio.value);
    // The default first, the recommended choice second, the two that resize the character last.
    expect(choices()).toEqual(['pelvis','joints','hips','scaled','scaled_joints']);
    expect(screen.getByRole('radio',{name:/legs on the hero’s joints \(no resizing\)\s*recommended/})).toBeInTheDocument();
    expect(screen.getByRole('radio',{name:/pelvis bone\)\s*default/})).toBeInTheDocument();
    choose('Leg joints','joints');
    expect(current().preparation_options.fit_leg_joints).toBe('joints');
    expect(screen.getByText(/without resizing the character. Thighs and shins are lengthened or shortened/)).toBeVisible();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationConvert.mock.calls.at(-1)![2]).toMatchObject({fit_mode:'preserve_proportions',fit_leg_joints:'joints'});
    expect(screen.getByLabelText('Leg joints measured')).toHaveTextContent('This conversion: knees 0.0 in from the hero’s knee joints. Character size 100%. Thighs 95%, shins 89% of their length.');
    // A changed choice needs a new conversion: the result of the old one is put aside.
    choose('Leg joints','hips');
    expect(screen.queryByLabelText('Leg joints measured')).toBeNull();
    expect(screen.queryByText('Prepared output')).toBeNull();
    // Match hero proportions ignores the choice and does not show it.
    openGroup('Proportions');choose('Model fitting','match_target');openGroup('Legs');
    expect(screen.queryByLabelText('Leg joints')).toBeNull();
  });
  it('shows the measured knee stretch of the default leg placement',async()=>{
    const legFit={policy:'leg-joint-fit-v1',mode:'pelvis',applied:true,body_scale:1,joint_offsets_inches:{knee_L:6.263,knee_R:6.263},knee_gap_at_90_degrees_inches:8.857};
    native.preparationConvert.mockResolvedValue({...output,leg_fit:legFit});
    render(<Harness start={{...initial,preparation_options:{fit_mode:'preserve_proportions'}}}/>);await check();openPanel('Fit & review');
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationConvert.mock.calls.at(-1)![2].fit_leg_joints).toBeUndefined();
    expect(screen.getByLabelText('Leg joints measured')).toHaveTextContent('This conversion: knees 6.3 in from the hero’s knee joints, about 8.9 in of stretch in a 90° bend. Character size 100%.');
  });
  it('suggests legs on the hero’s joints when the measured knees sit far from the hero’s, and changes nothing until chosen',async()=>{
    const legFit={policy:'leg-joint-fit-v1',mode:'pelvis',applied:true,body_scale:1,joint_offsets_inches:{knee_L:6.263,knee_R:6.1},knee_gap_at_90_degrees_inches:8.857};
    native.preparationConvert.mockResolvedValue({...output,leg_fit:legFit});
    render(<Harness start={{...initial,preparation_options:{fit_mode:'preserve_proportions'}}}/>);await check();openPanel('Fit & review');
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    const note=screen.getByText(/Your model’s knees sit 6\.3 in from the hero’s knee joints \(\d+\.\d% of the hero’s height\)/);
    expect(note).toHaveTextContent('“Hip joints, and legs on the hero’s joints (no resizing)” puts the knees on the hero’s joints. Then prepare the model again.');
    // Showing it chooses nothing.
    expect(current().preparation_options.fit_leg_joints).toBeUndefined();
    fireEvent.click(screen.getByRole('button',{name:'Choose “Hip joints, and legs on the hero’s joints (no resizing)”'}));
    expect(current().preparation_options.fit_leg_joints).toBe('joints');
    expect(chosen('Leg joints')).toBe('joints');
    expect(screen.queryByText(/Your model’s knees sit/)).toBeNull();
  });
  it('does not suggest it for knees close to the hero’s or a conversion that already put the legs on the joints',async()=>{
    native.preparationConvert.mockResolvedValue({...output,leg_fit:{policy:'leg-joint-fit-v1',mode:'pelvis',applied:true,body_scale:1,joint_offsets_inches:{knee_L:0.01,knee_R:0.01},knee_gap_at_90_degrees_inches:0.014}});
    render(<Harness start={{...initial,preparation_options:{fit_mode:'preserve_proportions'}}}/>);await check();openPanel('Fit & review');
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(screen.getByLabelText('Leg joints measured')).toBeVisible();
    expect(screen.queryByText(/Your model’s knees sit/)).toBeNull();
  });
  it('does not offer shortened legs with legs on the hero’s joints and sets Feet on the floor back visibly',async()=>{
    render(<Harness start={{...initial,preparation_options:{fit_mode:'preserve_proportions'}}}/>);await check();openPanel('Fit & review');
    const floorChoices=()=>{openGroup('Feet');return radios('Feet on the floor').map(radio=>radio.value);};
    expect(floorChoices()).toEqual(['ankles','legs','lift']);
    expect(screen.getByText(/Shorten the shins is offered when Leg joints puts the legs on the hero’s joints/)).toBeVisible();
    choose('Feet on the floor','legs');
    openGroup('Legs');choose('Leg joints','scaled_joints');
    // Set back to no choice of its own: the default, Shorten the shins with the legs on the hero's joints.
    expect(current().preparation_options).toMatchObject({fit_leg_joints:'scaled_joints'});
    expect(current().preparation_options.fit_floor).toBeUndefined();
    expect(screen.getByText(/Feet on the floor was set back to Shorten the shins: the way chosen before would take the legs off the hero’s joints again/)).toBeVisible();
    expect(floorChoices()).toEqual(['ankles','shins']);
    expect(chosen('Feet on the floor')).toBe('shins');
    expect(screen.getByText(/Shorten or lengthen the legs and Move the whole character up or down are not offered while Leg joints puts the legs on the hero’s joints/)).toBeVisible();
    // A lift is set back the same way.
    openGroup('Legs');choose('Leg joints','scaled');
    openGroup('Feet');choose('Feet on the floor','lift');
    openGroup('Legs');choose('Leg joints','joints');
    expect(current().preparation_options).toMatchObject({fit_leg_joints:'joints'});
    expect(current().preparation_options.fit_floor).toBeUndefined();
    // The shortened shins chosen (the default card already is), and back to choices that keep the model's leg
    // lengths: taken out, so Line up the ankles is used there.
    openGroup('Feet');expect(chosen('Feet on the floor')).toBe('shins');
    choose('Feet on the floor','ankles');choose('Feet on the floor','shins');
    expect(screen.getByText(/the feet turn about your model’s own ankles/)).toBeVisible();
    expect(current().preparation_options).toMatchObject({fit_floor:'shins'});
    openGroup('Legs');choose('Leg joints','scaled');
    expect(current().preparation_options).toMatchObject({fit_leg_joints:'scaled'});
    expect(current().preparation_options.fit_floor).toBeUndefined();
    expect(screen.getByText(/Feet on the floor was set back to Line up the ankles: Shorten the shins needs a Leg joints choice that puts the legs on the hero’s joints/)).toBeVisible();
    expect(floorChoices()).toEqual(['ankles','legs','lift']);
    openGroup('Legs');choose('Leg joints','joints');
    expect(screen.queryByText(/Feet on the floor was set back/)).toBeNull();
  });
  it('sends the shortened shins with legs on the hero’s joints, and sets them back for Match hero proportions',async()=>{
    render(<Harness start={{...initial,preparation_options:{fit_mode:'preserve_proportions'}}}/>);await check();openPanel('Fit & review');
    openGroup('Legs');choose('Leg joints','joints');
    openGroup('Feet');choose('Feet on the floor','ankles');choose('Feet on the floor','shins');
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationConvert.mock.calls.at(-1)![2]).toMatchObject({fit_floor:'shins',fit_leg_joints:'joints'});
    openGroup('Proportions');choose('Model fitting','match_target');
    expect(current().preparation_options).toMatchObject({fit_mode:'match_target'});
    expect(current().preparation_options.fit_floor).toBeUndefined();
    expect(screen.getByText(/Feet on the floor was set back to Line up the ankles: Shorten the shins needs/)).toBeVisible();
  });
  it('makes Shorten the shins the default with legs on the hero’s joints, and back again',async()=>{
    render(<Harness start={{...initial,preparation_options:{fit_mode:'preserve_proportions'}}}/>);await check();openPanel('Fit & review');
    const card=(value:string)=>radios('Feet on the floor').find(radio=>radio.value===value)!.closest('label')!;
    openGroup('Feet');expect(chosen('Feet on the floor')).toBe('ankles');
    expect(card('ankles')).toHaveTextContent('default');
    openGroup('Legs');choose('Leg joints','joints');
    openGroup('Feet');expect(chosen('Feet on the floor')).toBe('shins');
    expect(card('shins')).toHaveTextContent('default');expect(card('ankles')).not.toHaveTextContent('default');
    expect(current().preparation_options.fit_floor).toBeUndefined();
    expect(screen.queryByText(/Shorten the shins is recommended/)).toBeNull();
    openGroup('Legs');choose('Leg joints','scaled');
    openGroup('Feet');expect(chosen('Feet on the floor')).toBe('ankles');
    openGroup('Legs');choose('Leg joints','scaled_joints');
    openGroup('Feet');expect(chosen('Feet on the floor')).toBe('shins');
    expect(screen.queryByText(/Feet on the floor was set back/)).toBeNull();
    // The conversion gets no choice of its own: the app uses the default (Rust fitting::floor_in_use).
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationConvert.mock.calls.at(-1)![2].fit_floor).toBeUndefined();
    // A way the user chose stays, and Line up the ankles there gets one line recommending the shins.
    choose('Feet on the floor','ankles');
    expect(current().preparation_options.fit_floor).toBe('ankles');
    expect(screen.getByText('Shorten the shins is recommended while Leg joints puts the legs on the hero’s joints: with Line up the ankles, shoes taller than the hero’s feet reach below the floor.')).toBeVisible();
    openGroup('Legs');choose('Leg joints','scaled');
    openGroup('Feet');expect(chosen('Feet on the floor')).toBe('ankles');
    expect(screen.queryByText(/Shorten the shins is recommended/)).toBeNull();
  });
  it('keeps Line up the ankles as the default without the model’s own ankles',async()=>{
    for(const start of [{...initial,model_input_mode:'unrigged_humanoid'},{...initial,customization:{...initial.customization,enabled:true,physics:{enabled:true,hero_path:initial.original_model}}}] as Project[]){
      native.preparationInspect.mockResolvedValue({...analysis,analysis:{...analysis.analysis,suggested_mode:start.model_input_mode}});
      const {unmount}=render(<Harness start={{...start,preparation_options:{mapping:analysis.suggestions.mapping,source_roles:analysis.suggestions.source!.roles,target_roles:analysis.suggestions.target.roles,fit_mode:'preserve_proportions',fit_leg_joints:'joints'}}}/>);await check();
      expect(current().model_input_mode).toBe(start.model_input_mode);openPanel('Fit & review');
      openGroup('Feet');expect(chosen('Feet on the floor')).toBe('ankles');
      expect(screen.queryByText(/Shorten the shins is recommended/)).toBeNull();
      unmount();
    }
  });
  it('explains a saved combination of shortened legs and legs on the hero’s joints',async()=>{
    const saved={mapping:analysis.suggestions.mapping,source_roles:analysis.suggestions.source!.roles,target_roles:analysis.suggestions.target.roles,fit_mode:'preserve_proportions',fit_floor:'legs',fit_leg_joints:'joints'};
    render(<Harness start={{...initial,preparation_options:saved}}/>);await check();openPanel('Fit & review');
    expect(screen.getByText(/Feet on the floor → Shorten or lengthen the legs cannot be used with this Leg joints choice/)).toHaveAttribute('role','alert');
    openGroup('Legs');expect(chosen('Leg joints')).toBe('joints');
    openGroup('Feet');expect(chosen('Feet on the floor')).toBe('legs');
  });
  it('explains a saved lift with legs on the hero’s joints, and saved shortened shins without them',async()=>{
    const saved={mapping:analysis.suggestions.mapping,source_roles:analysis.suggestions.source!.roles,target_roles:analysis.suggestions.target.roles,fit_mode:'preserve_proportions',fit_floor:'lift',fit_leg_joints:'joints'};
    const {unmount}=render(<Harness start={{...initial,preparation_options:saved}}/>);await check();openPanel('Fit & review');
    expect(screen.getByText(/Feet on the floor → Move the whole character up or down cannot be used with this Leg joints choice/)).toHaveAttribute('role','alert');
    openGroup('Feet');expect(chosen('Feet on the floor')).toBe('lift');
    unmount();
    render(<Harness start={{...initial,preparation_options:{...saved,fit_floor:'shins',fit_leg_joints:'pelvis'}}}/>);await check();openPanel('Fit & review');
    expect(screen.getByText(/Feet on the floor → Shorten the shins needs a Leg joints choice that puts the legs on the hero’s joints/)).toHaveAttribute('role','alert');
    openGroup('Feet');expect(chosen('Feet on the floor')).toBe('shins');
  });
  it('follows all pelvis suggestions across pages and filters, then follows the other suggested joints',async()=>{
    const hips=analysis.suggestions.source!.roles.pelvis!,pelvis=analysis.suggestions.target.roles.pelvis!;
    const skull=analysis.suggestions.source!.roles.head!,head=analysis.suggestions.target.roles.head!;
    const names=Array.from({length:65},(_,i)=>`pelvis_extra_${i}`);
    const entries=[...names.map(source=>({source,target:null,group:'Pelvis extras',label:source,reason:'Review required.',automatic:false,follow:{anchor:hips,target:pelvis,group:'Pelvis extras',automatic:false,reason:'No independent motion.'}})),{source:'hair_extra',target:null,group:'Hair',label:'Hair',reason:'Review required.',automatic:false,follow:{anchor:skull,target:head,group:'Hair',automatic:false,reason:'No independent motion.'}}];
    native.preparationInspect.mockResolvedValue({...analysis,analysis:{...analysis.analysis,weighted_bones:[...names,'hair_extra']},suggestions:{...analysis.suggestions,assistance:{policy:'test',labels:{},warnings:[],anchors:{},entries}}});
    render(<Harness/>);await check();openPanel('Joint matches');
    fireEvent.change(screen.getByPlaceholderText('Name or label'),{target:{value:'pelvis_extra_0'}});
    fireEvent.click(screen.getByRole('button',{name:'Follow pelvis, keep offset for all (65)'}));
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('No problems found.');
    const choices=native.preparationReview.mock.calls.at(-1)![2];
    for(const name of names){expect(choices.mapping[name]).toBe(pelvis);expect(choices.mapping_anchors[name]).toBe(hips);}
    expect(choices.mapping.hair_extra).toBeUndefined();
    fireEvent.click(screen.getByRole('button',{name:'Follow suggested joints, keep offsets for all (1)'}));
    openPanel('Fit & review');
    expect(screen.getByText(/66 small bones follow a body joint and lose their own movement/)).toBeVisible();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    // Preparing accepts the following joints explicitly.
    expect(native.preparationConvert.mock.calls.at(-1)![2]).toMatchObject({follow_motion_reviewed:true,reviewed:true});
    expect(native.preparationConvert.mock.calls.at(-1)![2].mapping_anchors.hair_extra).toBe(skull);
  });
  it('stops at a missing shape key choice and prepares once it is made',async()=>{
    native.preparationInspect.mockResolvedValue({...analysis,analysis:{...analysis.analysis,morphs:[{name:'body/Smile',mesh:'body',shape:'Smile'}]},geometry_customization:{props:[],face:null}});
    native.preparationReview.mockImplementation(async(_project,_analysis,options)=>options.shape_key_mode?[]:[{tab:'shape keys',message:'Choose Shape key handling before conversion.'}]);
    render(<Harness/>);await check();openPanel('^Shape keys');
    expect(chosen('Shape key handling')).toBe('');
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText(/Choose Shape key handling before conversion/);
    expect(native.preparationConvert).not.toHaveBeenCalled();
    expect(screen.getByText('1 thing to fix before preparing')).toBeVisible();
    choose('Shape key handling','current_static');
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationConvert.mock.calls.at(-1)![2].shape_key_mode).toBe('current_static');
  });
  it('takes a shape key choice back to not chosen, so Prepare model asks again',async()=>{
    native.preparationInspect.mockResolvedValue({...analysis,analysis:{...analysis.analysis,morphs:[{name:'body/Smile',mesh:'body',shape:'Smile'}]},geometry_customization:{props:[],face:null}});
    native.preparationReview.mockImplementation(async(_project,_analysis,options)=>options.shape_key_mode?[]:[{tab:'shape keys',message:'Choose Shape key handling before conversion.'}]);
    render(<Harness/>);await check();openPanel('^Shape keys');
    // Nothing chosen: nothing to clear.
    expect(screen.queryByRole('button',{name:'Clear this choice'})).toBeNull();
    choose('Shape key handling','basis_static');
    expect(current().preparation_options.shape_key_mode).toBe('basis_static');
    expect(screen.getByRole('tab',{name:/^Shape keys/})).toHaveTextContent('Base shape');
    fireEvent.click(screen.getByRole('button',{name:'Clear this choice'}));
    // The key is gone (not an empty string), no card is chosen and the tab asks again.
    expect('shape_key_mode' in current().preparation_options).toBe(false);
    expect(chosen('Shape key handling')).toBe('');
    expect(screen.getByRole('tab',{name:/^Shape keys/})).toHaveTextContent('Needs your choice');
    expect(screen.queryByRole('button',{name:'Clear this choice'})).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText(/Choose Shape key handling before conversion/);
    expect(native.preparationConvert).not.toHaveBeenCalled();
  });
  it('resolves a secondary group to follow a body joint and saves choices after a passed check',async()=>{
    const anchor=analysis.suggestions.source!.roles.head!,target=analysis.suggestions.target.roles.head!,names=['extra_hair_a','extra_hair_b'];
    native.preparationInspect.mockResolvedValue({...analysis,analysis:{...analysis.analysis,weighted_bones:names},suggestions:{...analysis.suggestions,assistance:{policy:'test',labels:{},warnings:[],anchors:{},entries:names.map(source=>({source,target:null,group:'Hair',label:source,reason:'Review required.',automatic:false,follow:{anchor,target,group:`Hair → ${target}`,automatic:false,reason:'No new simulation.'}}))}}});
    render(<Harness/>);await check();openPanel('Joint matches');
    fireEvent.click(screen.getByRole('button',{name:`Make 2 bones follow ${target}`}));
    openPanel('Fit & review');
    expect(screen.getByText(/2 small bones follow a body joint/)).toBeVisible();
    expect(screen.getByRole('button',{name:'Save mapping preset'})).toBeDisabled();
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('No problems found.');
    const choices=native.preparationReview.mock.calls.at(-1)![2];expect(choices.mapping_anchors).toEqual({extra_hair_a:anchor,extra_hair_b:anchor});
    fireEvent.click(screen.getByRole('button',{name:'Save mapping preset'}));await screen.findByText('Mapping preset saved for this rig pair.');expect(native.preparationSaveMappingPreset).toHaveBeenCalledWith(expect.anything(),choices);
  });
  it('fills supported roles on inspection and updates role mappings together',async()=>{
    render(<Harness/>);await check();
    expect(screen.getByLabelText('Source pelvis')).toHaveValue(analysis.suggestions.source!.roles.pelvis);
    const alternate=analysis.analysis.bones.find(b=>b.name!==analysis.suggestions.source!.roles.head)!;
    fireEvent.change(screen.getByLabelText('Source head'),{target:{value:alternate.name}});
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('No problems found.');
    const choices=native.preparationReview.mock.calls.at(-1)![2];expect(choices.mapping[alternate.name]).toBe(choices.target_roles.head);
    expect(native.preparationConvert).not.toHaveBeenCalled();
  });
  it('groups unresolved weights and assigns an explicit shared target without converting',async()=>{
    const bone=analysis.analysis.bones[0];
    native.preparationInspect.mockResolvedValue({...analysis,analysis:{...analysis.analysis,weighted_bones:[bone.name]},suggestions:{...analysis.suggestions,mapping:{},assistance:{policy:'test',labels:{},warnings:[],entries:[{source:bone.name,target:null,group:'Extra deformation bones',label:bone.name,reason:'Review required.',automatic:false}]}}});
    render(<Harness/>);await check();openPanel('Joint matches');
    expect(screen.getByText('1 joint still need a match below. Everything else was matched automatically.')).toBeVisible();
    fireEvent.click(screen.getByLabelText(`Select bone ${bone.name}`));
    // The bulk tools are always shown now (a group named Assign multiple bones, no disclosure).
    expect(screen.getByRole('group',{name:'Assign multiple bones'})).toBeVisible();
    fireEvent.change(screen.getByLabelText('Target for selected bones'),{target:{value:analysis.target[0].name}});
    fireEvent.click(screen.getByRole('button',{name:`Assign ${analysis.target[0].name} to 1 selected bones`}));
    fireEvent.click(screen.getByRole('button',{name:'Check for problems'}));await screen.findByText('No problems found.');
    expect(native.preparationReview.mock.calls.at(-1)![2].mapping[bone.name]).toBe(analysis.target[0].name);
    expect(native.preparationConvert).not.toHaveBeenCalled();
  });
  it('shows the helper exclusion note without converting',async()=>{
    const warning='Excluded 284 MMD collision helper meshes from character geometry. The source file is unchanged. MMD physics is not converted to Deadlock cloth.';
    native.preparationInspect.mockResolvedValue({...analysis,analysis:{...analysis.analysis,warnings:[warning]}});
    render(<Harness/>);await check();openMenu(/^Notes/);fireEvent.click(screen.getByText('Inspection details & notes',{selector:'summary'}));
    expect(await screen.findByText(warning)).toBeVisible();
    expect(native.preparationConvert).not.toHaveBeenCalled();
  });
  it('re-exports corrections from the prepared Blender file',async()=>{
    render(<Harness/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));await screen.findByText('Prepared output');
    expect(native.preparationReview).toHaveBeenCalledOnce();expect(native.preparationConvert).toHaveBeenCalledOnce();
    expect(native.preparationReview.mock.calls[0]).toHaveLength(3);
    fireEvent.click(screen.getByRole('button',{name:'Re-export corrections'}));
    await vi.waitFor(()=>expect(native.preparationConvert).toHaveBeenCalledTimes(2));
    // The review before a corrected scene is the correction's (it keeps the way the model was prepared with).
    expect(native.preparationReview.mock.calls.at(-1)![3]).toBe(true);
    expect(native.preparationConvert.mock.calls.at(-1)![0]).toMatchObject({preparation_report:'C:\\report.json',preparation_blend:'C:\\prepared.blend'});
    expect(native.preparationConvert.mock.calls.at(-1)![3]).toBe(true);
    expect(native.preparationConvert.mock.calls.at(-1)![2]).toMatchObject({reviewed:true});
  });
  it('surfaces blocking native review issues without calling conversion',async()=>{
    native.preparationReview.mockResolvedValue([{tab:'Mapping',message:'Map weighted source bone mixamorig:Hips.'}]);
    render(<Harness/>);await check();fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));
    await screen.findByText(/Map weighted source bone/);fireEvent.click(screen.getByRole('button',{name:'Open section'}));expect(screen.getByRole('tab',{name:/Joint matches/})).toHaveAttribute('aria-selected','true');expect(native.preparationConvert).not.toHaveBeenCalled();
    expect(screen.getByText('Something needs your choice')).toBeVisible();
  });
});

describe('Automatic preparation',()=>{
  it('checks, prepares and uses a model chosen in step 1 without any clicks',async()=>{
    const next=vi.fn();
    render(<Harness start={{...initial,preparation_source:''}} next={next}/>);
    act(()=>{window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:{path:'C:\\models\\mine.blend',auto:true}}));});
    await vi.waitFor(()=>expect(next).toHaveBeenCalledOnce());
    expect(native.preparationInspect).toHaveBeenCalledWith(expect.anything(),'C:\\models\\mine.blend',[0,0,0]);
    expect(native.preparationConvert.mock.calls[0][2]).toMatchObject({reviewed:true,complete_mapping:true});
    expect(current().dmx).toBe(output.dmx);
  });
  it('hands the notes of a finished conversion on to the next step, both ways of preparing',async()=>{
    const report='C:\\work\\first\\preparation-report.json',lost=PREPARED_NOTES.findIndex(note=>note.startsWith('The material choices and Physics & preview settings of the project this copy'));
    const note=PREPARED_NOTES.slice(lost,lost+3).join(' ').replace('{file}',report);
    native.preparationConvert.mockResolvedValue({...output,warnings:['Surface normals were recomputed.',note]});
    const next=vi.fn();
    render(<Harness start={{...initial,preparation_source:''}} next={next}/>);
    act(()=>{window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:{path:'C:\\models\\mine.blend',auto:true}}));});
    await vi.waitFor(()=>expect(next).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByRole('button',{name:/^Prepare (model )?again$/}));
    await vi.waitFor(()=>expect(next).toHaveBeenCalledTimes(2));
    for(const [notes] of next.mock.calls){
      expect(notes).toEqual(['Surface normals were recomputed.',note]);
      expect(preparedEvent('Copy',notes).kind).toBe('warning');
    }
  });
  it('continues also after a conversion without notes',async()=>{
    const next=vi.fn();
    render(<Harness next={next}/>);await check();
    fireEvent.click(screen.getByRole('button',{name:'Prepare model'}));
    await vi.waitFor(()=>expect(next).toHaveBeenCalledExactlyOnceWith([]));
  });
  it('stops automatic preparation where a choice is needed',async()=>{
    const next=vi.fn();
    native.preparationReview.mockResolvedValue([{tab:'Mapping',message:'Map weighted source bone mixamorig:Hips.'}]);
    render(<Harness next={next}/>);
    act(()=>{window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:{path:analysis.source_original,auto:true}}));});
    await screen.findByText(/Map weighted source bone/);
    expect(native.preparationConvert).not.toHaveBeenCalled();expect(next).not.toHaveBeenCalled();
  });
  it('checks the model again by itself when the gun file changes',async()=>{
    render(<Harness/>);await check();
    expect(native.preparationInspect).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole('tab',{name:/Gun/}));
    fireEvent.change(screen.getByLabelText('Gun from another file (optional)'),{target:{value:'C:\\guns\\pair.blend'}});
    fireEvent.blur(screen.getByLabelText('Gun from another file (optional)'));
    await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledTimes(2));
    expect(native.preparationInspect.mock.calls[1][0].preparation_options.weapon_source).toContain('pair.blend');
  });
  it('stops saying that the gun file is loading once that check has failed, and says it again for another file',async()=>{
    // As in the app: the page is busy while the check runs, and a failure ends there.
    const Working=()=>{const[project,setProject]=useState(initial),[busy,setBusy]=useState(false);return <PreparationPage project={project} update={setProject} busy={busy} operate={async(_,task)=>{setBusy(true);try{return await task();}catch{return undefined;}finally{setBusy(false);}}}/>;};
    render(<Working/>);await check();
    fireEvent.click(screen.getByRole('tab',{name:/Gun/}));
    const choose=(path:string)=>{fireEvent.change(screen.getByLabelText('Gun from another file (optional)'),{target:{value:path}});fireEvent.blur(screen.getByLabelText('Gun from another file (optional)'));};
    native.preparationInspect.mockRejectedValue(new Error('no gun here'));
    choose('C:\\guns\\bad.blend');
    expect(await screen.findByText('Loading the gun file…')).toBeVisible();
    await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledTimes(2));
    await vi.waitFor(()=>expect(screen.queryByText('Loading the gun file…')).toBeNull());
    // The Gun tab still offers to load it.
    expect(screen.getByRole('button',{name:'Load the gun from this file'})).toBeEnabled();
    choose('C:\\guns\\other.blend');
    expect(await screen.findByText('Loading the gun file…')).toBeVisible();
    await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledTimes(3));
  });
  it('says that the gun file is loading for as long as that check runs, whoever starts it, and says another thing where the gun file goes',async()=>{
    const Working=()=>{const[project,setProject]=useState(initial),[busy,setBusy]=useState(false);return <PreparationPage project={project} update={setProject} busy={busy} operate={async(_,task)=>{setBusy(true);try{return await task();}catch{return undefined;}finally{setBusy(false);}}}/>;};
    render(<Working/>);await check();
    fireEvent.click(screen.getByRole('tab',{name:/Gun/}));
    const field=()=>screen.getByLabelText('Gun from another file (optional)'),choose=(path:string)=>{fireEvent.change(field(),{target:{value:path}});fireEvent.blur(field());};
    const LOADING='Loading the gun file…',wait=()=>act(async()=>{await new Promise(done=>setTimeout(done,400));});
    let end:(value:unknown)=>void=()=>undefined,stop:(error:unknown)=>void=()=>undefined;
    native.preparationInspect.mockImplementation(()=>new Promise((resolve,reject)=>{end=resolve;stop=reject;}));
    choose('C:\\guns\\bad.blend');
    await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledTimes(2));await wait();
    expect(screen.getByText(LOADING)).toBeVisible();
    await act(async()=>stop(new Error('no gun here')));await wait();
    expect(screen.queryByText(LOADING)).toBeNull();
    // The button of the Gun tab starts the same check again.
    fireEvent.click(screen.getByRole('button',{name:'Load the gun from this file'}));
    await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledTimes(3));await wait();
    expect(screen.getByText(LOADING)).toBeVisible();
    const gun=(source:string)=>({...analysis,weapon_file:{selection:{source}}});
    await act(async()=>end(gun('C:\\guns\\bad.blend')));await wait();
    expect(screen.queryByText(LOADING)).toBeNull();
    expect(native.preparationInspect).toHaveBeenCalledTimes(3);
    choose('');
    await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalledTimes(4));await wait();
    expect(screen.getByText('Checking your model again without the gun file…')).toBeVisible();
    expect(screen.queryByText(LOADING)).toBeNull();
    await act(async()=>end(analysis));await wait();
    expect(screen.queryByText('Checking your model again without the gun file…')).toBeNull();
  });
  it.each([['C:\\art\\picture.PNG','Cannot be used','Cannot be used','Your gun file is of a kind that cannot be used.'],[initial.preparation_source.toUpperCase(),'Cannot be used','This is your model file','Your gun file is your model file.'],['C:\\guns\\pair.BLEND',null,null,null]])('the Gun box says of %s: %s, the field: %s',async(weapon_source,word,mark,line)=>{
    render(<Harness start={{...initial,preparation_options:{weapon_source}}}/>);
    // Before the model is checked the field alone says it.
    const field=()=>[...document.querySelectorAll<HTMLElement>('.prep-source-gun .selected-file, .prep-gun-file .selected-file')].at(-1)!;
    if(mark)expect(field()).toHaveTextContent(mark);else expect(field().querySelector('.file-name-gone')).toBeNull();
    await check();
    const box=screen.getByRole('tab',{name:/^Gun/}),bar=document.querySelector('.studio-action-bar')!;
    if(word){expect(box).toHaveTextContent(word);expect(box).toHaveClass('attention');expect(bar).toHaveTextContent('The gun file cannot be used');expect(bar).toHaveTextContent(line!);}
    else{expect(box).not.toHaveTextContent('Cannot be used');expect(bar).not.toHaveTextContent('cannot be used');}
    fireEvent.click(box);
    if(mark)expect(field()).toHaveTextContent(mark);else expect(field().querySelector('.file-name-gone')).toBeNull();
  });
  it('says when the model is already prepared and offers to continue',async()=>{
    const next=vi.fn();
    render(<Harness start={{...initial,dmx:'C:\\prepared.dmx',preparation_report:'C:\\report.json'}} next={next}/>);
    expect(screen.getByText('Your model is prepared.')).toBeVisible();
    fireEvent.click(screen.getByRole('button',{name:/Continue to Appearance & weapons/}));
    expect(next).toHaveBeenCalledOnce();
    render(<Harness start={{...initial,dmx:'C:\\ready.dmx',preparation_report:''}}/>);
    expect(screen.getByText(/already game-ready \(DMX\)/)).toBeVisible();
  });
});

describe('Preparation workspace navigation',()=>{
  it('keeps choices across keyboard navigation and body-region filters without running native work',async()=>{
    render(<Harness/>);await check();fireEvent.click(screen.getByRole('tab',{name:/Body roles/}));
    const original=(screen.getByLabelText('Source pelvis') as HTMLSelectElement).value;
    fireEvent.click(screen.getByRole('button',{name:'Legs & feet'}));
    expect(screen.queryByLabelText('Source pelvis')).not.toBeInTheDocument();
    expect(screen.getByLabelText('Source shin_L')).toBeVisible();
    const roles=screen.getByRole('tab',{name:/Body roles/});roles.focus();fireEvent.keyDown(roles,{key:'ArrowLeft'});
    expect(screen.getByRole('tab',{name:/Fit & review/})).toHaveFocus();
    openGroup('Arms & hands');
    expect(screen.getByRole('radiogroup',{name:'Arm skinning'})).toBeVisible();
    fireEvent.keyDown(screen.getByRole('tab',{name:/Fit & review/}),{key:'ArrowRight'});
    fireEvent.click(screen.getByRole('button',{name:'All joints'}));
    expect((screen.getByLabelText('Source pelvis') as HTMLSelectElement).value).toBe(original);
    expect(native.preparationReview).not.toHaveBeenCalled();expect(native.preparationConvert).not.toHaveBeenCalled();
  });
});

describe('Simple view',()=>{
  it('collapses joint matching when everything matched and opens it on request',async()=>{
    render(<Harness expert={false}/>);await check();
    expect(screen.queryByRole('tab',{name:/Body roles/})).not.toBeInTheDocument();
    expect(screen.queryByRole('tab',{name:/Joint matches/})).not.toBeInTheDocument();
    expect(screen.getByRole('tab',{name:/Fit & review/})).toHaveAttribute('aria-selected','true');
    expect(screen.getByText(/bones matched to/)).toBeVisible();
    expect(screen.queryByLabelText('Preparation mode')).not.toBeInTheDocument();
    expect(screen.queryByRole('button',{name:/Preparation mode/})).not.toBeInTheDocument();
    // Customize fit is the Arms & hands group, closed until its chip is chosen.
    expect(screen.getByRole('tab',{name:/^Arms & hands/})).toHaveAttribute('aria-selected','false');
    fireEvent.click(screen.getByRole('button',{name:'Edit matches'}));
    expect(screen.getByRole('tab',{name:/Body roles/})).toHaveAttribute('aria-selected','true');
  });
  it('shows joint matching by itself when something needs a choice',async()=>{
    native.preparationInspect.mockResolvedValue({...analysis,suggestions:{...analysis.suggestions,source:{...analysis.suggestions.source,errors:['Assign humanoid roles: neck'],missing:['neck']}}});
    render(<Harness expert={false}/>);await check();
    expect(screen.getByRole('tab',{name:/Body roles/})).toHaveAttribute('aria-selected','true');
    expect(screen.queryByText(/bones matched to/)).not.toBeInTheDocument();
  });
  it('switches one 3D view between your model, the joint check and the result',async()=>{
    render(<Harness expert={false}/>);await check();
    const view=screen.getByRole('group',{name:'What the 3D view shows'});
    expect(screen.getByRole('button',{name:'Result'})).toBeDisabled();
    expect(screen.getByRole('button',{name:'Load model for mapping review'})).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'Your model'}));
    expect(screen.getByRole('button',{name:'Load your model'})).toBeInTheDocument();
    expect(view).toBeInTheDocument();
  });
});

describe('Prepare model heading',()=>{
  it('names no hero when the project has none',()=>{
    render(<Harness start={{...initial,hero_name:'',original_model:''} as Project}/>);
    expect(screen.getByText("Your model is fitted to the hero's skeleton so it moves with the hero's animations. Most models are ready in one click.")).toBeVisible();
    expect(screen.queryByText(/fitted to 's skeleton/)).toBeNull();
  });
});
