import { fireEvent,render,screen,waitFor,within } from '@testing-library/react';
import { beforeEach,describe,expect,it,vi } from 'vitest';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
import type { Project } from '../models';
import { PhysicsPage,changeCustomization } from './CustomizationPages';
import { heroLabel } from './HeroPicker';
const api=vi.hoisted(()=>({includedPhysics:vi.fn(),validateAssetPath:vi.fn()}));
vi.mock('../api',()=>({api}));
vi.mock('@tauri-apps/plugin-dialog',()=>({open:vi.fn()}));
beforeEach(()=>vi.clearAllMocks());
describe('Persisted customization choices',()=>{
  it('preserves unknown and unedited options when activating one section',()=>{const project=structuredClone(reference.cases[0].expected) as unknown as Project;project.customization={future:{nested:7},physics:{source:'reference.vmdl_c',enabled:false},audio:[{source:'clip.wav',target:'sounds/test.vsnd_c',allow_shared:true}]};const result=changeCustomization(project,{physics:{...project.customization.physics,enabled:true}});expect(result.customization.audio).toEqual(project.customization.audio);expect(result.customization.future).toEqual({nested:7});expect(result.customization.physics?.source).toBe('reference.vmdl_c');expect(project.customization.physics?.enabled).toBe(false);});
  it('uses the hash-checked backend result for included cloth without inventing a path',async()=>{const project=structuredClone(reference.cases[1].expected) as unknown as Project;const update=vi.fn(),fail=vi.fn();const physics={source:'C:\\Bundled\\accepted.vmdl_c',hero_path:project.original_model,enabled:true};api.includedPhysics.mockResolvedValue(physics);render(<PhysicsPage project={project} update={update} disabled={false} fail={fail} summary={null}/>);fireEvent.click(screen.getByRole('tab',{name:/^Tested cloth setup/}));fireEvent.click(screen.getByRole('button',{name:'Use included Vindicta cloth setup'}));await waitFor(()=>expect(update).toHaveBeenCalledOnce());expect(api.includedPhysics).toHaveBeenCalledWith(project.original_model);expect(update.mock.calls[0][0].customization.physics).toEqual(physics);expect(fail).not.toHaveBeenCalled();});
  it('hides the included Vindicta cloth choice in a build without the private reference',()=>{const project=structuredClone(reference.cases[1].expected) as unknown as Project;render(<PhysicsPage project={project} update={vi.fn()} disabled={false} fail={vi.fn()} summary={null} vindictaReference={false}/>);expect(screen.queryByRole('button',{name:'Use included Vindicta cloth setup'})).toBeNull();expect(api.includedPhysics).not.toHaveBeenCalled();});
  it('keeps discovered model identity separate from its friendly label',()=>{const hero={name:'hornet',path:'models/heroes_staging/hornet_v3/hornet.vmdl_c',likely_hero:true};expect(heroLabel(hero)).toBe('Vindicta');expect(hero.path).toBe('models/heroes_staging/hornet_v3/hornet.vmdl_c');});
});
describe('Preserve original physics with kept moving parts',()=>{
  const project=(customization:object)=>({...structuredClone(reference.cases[1].expected),preparation_options:{preserve_physics_bones:true,physics_roots:['hair_a','skirt_1','tail_1']},customization} as unknown as Project);
  it('turns the status line and the action card into a note that the hero’s cloth moves none of them, with a way to Automatic',()=>{
    const update=vi.fn();
    render(<PhysicsPage project={project({enabled:true})} update={update} disabled={false} fail={vi.fn()} summary={null}/>);
    expect(screen.getByText('3 moving parts of your model stay still: the hero’s cloth moves none of them')).toBeInTheDocument();
    const bar=document.querySelector('.studio-action-bar')!;
    expect(bar).toHaveClass('attention');
    expect(bar).toHaveTextContent('Your model has 3 moving parts that will not move');
    expect(bar).toHaveTextContent('moves only parts on the hero’s cloth joints, none of your model’s');
    expect(screen.getByText('Preserve original physics',{selector:'.studio-badge'})).toHaveClass('attention');
    expect(screen.getByRole('radio',{name:/moves only parts on the hero’s own cloth joints/})).toBeChecked();
    fireEvent.click(within(bar as HTMLElement).getByRole('button',{name:'Use Automatic secondary motion'}));
    expect(update.mock.calls[0][0].customization.secondary_motion).toMatchObject({enabled:true});
  });
  it('stays a quiet card when the model kept no moving parts, and is gone in Automatic mode',()=>{
    const {unmount}=render(<PhysicsPage project={{...project({enabled:true}),preparation_options:{}} as unknown as Project} update={vi.fn()} disabled={false} fail={vi.fn()} summary={null}/>);
    expect(document.querySelector('.studio-action-bar')).toHaveClass('quiet');
    expect(screen.getByText('The hero’s own hair and cloth move; your model’s own parts stay still')).toBeInTheDocument();
    unmount();
    render(<PhysicsPage project={project({enabled:true,secondary_motion:{enabled:true}})} update={vi.fn()} disabled={false} fail={vi.fn()} summary={null}/>);
    expect(screen.queryByText(/that will not move/)).toBeNull();
  });
});
describe('The Default tag on the Physics mode tab',()=>{
  const project=(preparation_options:object,customization:object={enabled:true})=>({...structuredClone(reference.cases[1].expected),preparation_options,customization} as unknown as Project);
  const tagged=()=>[...document.querySelectorAll('.studio-option-title')].filter(item=>item.querySelector('small')?.textContent==='Default').map(item=>item.firstChild?.textContent);
  const kept={preserve_physics_bones:true,physics_roots:['hair_a','tail_1'],automatic_secondary_motion:true};
  it('sits on Automatic secondary motion when the model keeps moving parts that Prepare model adds motion to',()=>{
    render(<PhysicsPage project={project(kept)} update={vi.fn()} disabled={false} fail={vi.fn()} summary={null}/>);
    expect(tagged()).toEqual(['Automatic secondary motion']);
    // The order of the three choices stays.
    expect([...document.querySelectorAll('.studio-option-title')].map(item=>item.firstChild?.textContent)).toEqual(['Preserve original physics','Replacement cloth setup','Automatic secondary motion']);
  });
  it('sits on Preserve original physics without kept moving parts, without their motion, or with the hero’s own model',()=>{
    for(const options of [{},{preserve_physics_bones:false,physics_roots:['hair_a'],automatic_secondary_motion:true},{...kept,physics_roots:[]},{...kept,automatic_secondary_motion:false}]){
      const {unmount}=render(<PhysicsPage project={project(options)} update={vi.fn()} disabled={false} fail={vi.fn()} summary={null}/>);
      expect(tagged()).toEqual(['Preserve original physics']);
      unmount();
    }
    render(<PhysicsPage project={project(kept,{enabled:true,model_enabled:false})} update={vi.fn()} disabled={false} fail={vi.fn()} summary={null}/>);
    expect(tagged()).toEqual(['Preserve original physics']);
  });
  it('only tags: a project with nothing saved stays in Preserve and the page writes nothing',()=>{
    const update=vi.fn();
    render(<PhysicsPage project={project(kept,{})} update={update} disabled={false} fail={vi.fn()} summary={null}/>);
    expect(tagged()).toEqual(['Automatic secondary motion']);
    expect(screen.getByRole('radio',{name:/^Preserve original physics/})).toBeChecked();
    expect(update).not.toHaveBeenCalled();
  });
});
describe('The Physics mode cards',()=>{
  // The highlighted card and the checked radio both come from the one mode the project holds, also while Analyze runs.
  const project=(customization:object)=>({...structuredClone(reference.cases[1].expected),preparation_options:{preserve_physics_bones:true,physics_roots:['hair_a']},customization} as unknown as Project);
  const same=()=>{
    const cards=[...document.querySelectorAll('[role=radiogroup][aria-label="Physics mode"] .studio-option')];
    const selected=cards.filter(card=>card.classList.contains('selected')),checked=cards.filter(card=>card.querySelector<HTMLInputElement>('input[type=radio]')!.checked);
    expect(selected).toHaveLength(1);
    expect(checked).toEqual(selected);
    return selected[0].querySelector('.studio-option-title strong')!.textContent;
  };
  it('keeps the checked radio on the highlighted card after choosing Automatic and analyzing again',()=>{
    const update=vi.fn();
    const props={update,fail:vi.fn(),summary:null};
    const {rerender}=render(<PhysicsPage project={project({enabled:true})} disabled={false} {...props}/>);
    expect(same()).toBe('Preserve original physics');
    fireEvent.click(screen.getByRole('radio',{name:/^Automatic secondary motion/}));
    const automatic=update.mock.calls[0][0] as Project;
    // Analyze runs: the page is disabled and has no analysis; then the analysis comes back empty.
    rerender(<PhysicsPage project={automatic} disabled={true} {...props}/>);
    expect(same()).toBe('Automatic secondary motion');
    rerender(<PhysicsPage project={automatic} disabled={false} report={null} fresh={false} {...props}/>);
    expect(same()).toBe('Automatic secondary motion');
  });
});
