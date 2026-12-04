import { useState } from 'react';
import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { PreparationPage } from './PreparationPage';
import { motionForKept } from './savedChoices';
import type { PreparationAnalysis, PreparationOptions } from './models';
import type { Customization, Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const names=(prefix:string,count:number)=>Array.from({length:count},(_,i)=>`${prefix}_${String(i).padStart(2,'0')}`);

describe('A moving part unticked on Prepare model leaves the Physics page’s own choices',()=>{
  // The Physics page saved 17 roots; Prepare model keeps 15 of them.
  const kept=names('hair',15),saved=[...kept.slice(0,3),'chest_L',...kept.slice(3),'chest_R'];
  const options:PreparationOptions={preserve_physics_bones:true,physics_roots:kept};
  const customization={enabled:true,secondary_motion:{enabled:true,preset:'automatic',roots:saved,profiles:{chest_L:'soft',hair_02:'stiff'},part_kinds:{chest_R:'breast',hair_04:'tail'},tuning:{hair:{stiffness:.2}}}} as Customization;
  it('drops the roots no longer kept with their profiles and part types, keeping every kept root in its order',()=>{
    expect(saved).toHaveLength(17);
    const next=motionForKept(customization,options);
    expect(next.secondary_motion).toEqual({enabled:true,preset:'automatic',roots:kept,profiles:{hair_02:'stiff'},part_kinds:{hair_04:'tail'},tuning:{hair:{stiffness:.2}}});
    expect(next.enabled).toBe(true);
  });
  it('changes nothing while every saved root is kept, with Keep existing physics bones off, or without these choices',()=>{
    const same={enabled:true,secondary_motion:{enabled:true,roots:kept.slice(0,4)}} as Customization;
    expect(motionForKept(same,options)).toBe(same);
    expect(motionForKept(customization,{...options,preserve_physics_bones:false})).toBe(customization);
    const none={enabled:true} as Customization;
    expect(motionForKept(none,options)).toBe(none);
    expect('secondary_motion' in motionForKept(none,options)).toBe(false);
  });
  it('drops the bones left out of a part with the part',()=>{
    const bones={enabled:true,secondary_motion:{enabled:true,left_out_bones:{hair_01:['hair_01_b'],chest_L:['chest_L_b']}}} as Customization;
    expect(motionForKept(bones,options).secondary_motion).toEqual({enabled:true,left_out_bones:{hair_01:['hair_01_b']}});
    const gone={enabled:true,secondary_motion:{enabled:true,left_out_bones:{chest_L:['chest_L_b']}}} as Customization;
    expect(motionForKept(gone,options).secondary_motion).toEqual({enabled:true});
  });
  it('removes a list or a map it empties, so every kept part moves',()=>{
    const gone={enabled:true,secondary_motion:{enabled:true,roots:['chest_L'],profiles:{chest_L:'soft' as const}}} as Customization;
    expect(motionForKept(gone,options).secondary_motion).toEqual({enabled:true});
  });
});

const native=vi.hoisted(()=>({preparationInspect:vi.fn(),preparationResume:vi.fn(),preparationSuggest:vi.fn(),preparationReview:vi.fn(),preparationConvert:vi.fn(),preparationAccept:vi.fn(),preparationSaveMappingPreset:vi.fn(),preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn(),previewSource:vi.fn(),discoverWeaponModels:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('./MappingViewport',()=>({default:()=><div data-testid="joint-view"/>}));
vi.mock('./WeaponViewport',()=>({default:()=><div>gun viewport</div>}));

const roles=(sourceFixture.cases[1].expected as unknown as {source:{roles:Record<string,string>}}).source.roles;
// Two hanging chains (kept moving parts) under the head and the hips.
const chains=[{name:'Hair_0',parent:roles.head,position:[0,.08,1.85]},{name:'Hair_1',parent:'Hair_0',position:[0,.12,1.7]},{name:'Hair_2',parent:'Hair_1',position:[0,.14,1.55]},
  {name:'Tail_0',parent:roles.pelvis,position:[0,.12,.95]},{name:'Tail_1',parent:'Tail_0',position:[0,.3,.8]},{name:'Tail_2',parent:'Tail_1',position:[0,.45,.6]}];
const inspection={...sourceFixture.inspection,bones:[...sourceFixture.inspection.bones,...chains],weighted_bones:[...sourceFixture.inspection.weighted_bones,...chains.map(b=>b.name)]};
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const base={...projectFixture.cases[0].expected,original_model:analysis.target_model,preparation_source:analysis.source_original,model_input_mode:'rigged_humanoid'} as unknown as Project;
beforeEach(()=>{vi.clearAllMocks();native.preparationInspect.mockResolvedValue(analysis);native.preparationSuggest.mockResolvedValue(analysis.suggestions);native.preparationReview.mockResolvedValue([]);native.validateAssetPath.mockImplementation(async(path:string)=>path);native.discoverWeaponModels.mockResolvedValue([]);});

describe('Unticking a part on the Moving parts tab',()=>{
  it('writes the preparation choice and the Physics page’s pruned choices in one step',async()=>{
    const initial={...base,preparation_options:{preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:['Hair_0','Tail_0'],physics_offered:['Hair_0','Tail_0']},
      customization:{...base.customization,enabled:true,secondary_motion:{enabled:true,preset:'automatic',roots:['Tail_0','Hair_0'],profiles:{Tail_0:'soft'},part_kinds:{Tail_0:'tail'}}}} as unknown as Project;
    const writes:Project[]=[];
    function Harness(){const[project,setProject]=useState(initial);return <PreparationPage project={project} update={value=>{writes.push(value);setProject(value);}} busy={false} operate={async(_,task)=>task()}/>;}
    render(<Harness/>);
    fireEvent.click(screen.getByRole('button',{name:'Load and check only'}));await screen.findByRole('tablist',{name:'Preparation review sections'});
    fireEvent.click(screen.getByRole('tab',{name:/Moving parts/}));
    const before=writes.length;
    // The check kept both parts and the Physics page's list as it was.
    expect(writes[before-1].customization.secondary_motion?.roots).toEqual(['Tail_0','Hair_0']);
    fireEvent.click(screen.getByLabelText('Tail_0 · 3 bones → '+analysis.suggestions.target.roles.pelvis));
    expect(writes).toHaveLength(before+1);
    const after=writes[before];
    expect(after.preparation_options.physics_roots).toEqual(['Hair_0']);
    expect(after.customization.secondary_motion).toEqual({enabled:true,preset:'automatic',roots:['Hair_0']});
  });
});
