import { useState } from 'react';
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { MovingParts } from './SecondaryMotion';
import { carrierOf, forParts, leftOutOf, withBone, type PartBones } from './partBones';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
import type { Project, SecondaryMotionChoices } from '../models';
vi.mock('../api',()=>({api:{validateAssetPath:vi.fn()},basename:(s:string)=>s}));

const original=structuredClone(reference.cases[0].expected) as unknown as Project;
/** A strand of five bones with a side piece, and a part of one bone. */
const PARTS:PartBones[]=[
  {root:'hair_0',bones:[{name:'hair_0',parent:null},{name:'hair_1',parent:'hair_0'},{name:'bow',parent:'hair_1'},{name:'hair_2',parent:'hair_1'},{name:'hair_3',parent:'hair_2'}]},
  {root:'tail',bones:[{name:'tail',parent:null}]},
];
const hair=PARTS[0];
function project(motion:SecondaryMotionChoices={}):Project{
  return {...original,preparation_options:{preserve_physics_bones:true,physics_roots:['hair_0','tail']},customization:{enabled:true,secondary_motion:{enabled:true,...motion}}};
}
/** The Moving parts tab with no Analyze recorded (as when Analyze stopped), saving what it changes. */
function Harness({start,load}:{start:Project;load:(p:Project)=>Promise<PartBones[]>}){
  const [p,set]=useState(start);
  const update=(values:Partial<SecondaryMotionChoices>)=>set(now=>({...now,customization:{...now.customization,secondary_motion:{...now.customization.secondary_motion,...values}}}));
  return <><MovingParts project={p} update={update} disabled={false} report={null} fresh={false} loadBones={load}/><output data-testid="saved">{JSON.stringify(p.customization.secondary_motion)}</output></>;
}
const saved=()=>JSON.parse(screen.getByTestId('saved').textContent!) as SecondaryMotionChoices;
async function shown(start:Project,load=vi.fn(async()=>PARTS)){
  render(<Harness start={start} load={load}/>);
  await act(async()=>{});
  return load;
}
const row=(root:string)=>document.querySelector<HTMLElement>(`[data-root="${root}"]`)!;

describe('A tick per bone on Moving parts',()=>{
  it('keeps the saved bones of the parts and bones that are still there',()=>{
    expect([...leftOutOf(hair,{hair_0:['hair_0','hair_2','gone'],tail:['x']})]).toEqual(['hair_2']);
    expect(carrierOf(hair,'hair_3',new Set(['hair_2','hair_3']))).toBe('hair_1');
    expect(carrierOf(hair,'bow',new Set(['bow']))).toBe('hair_1');
    expect(withBone(undefined,'hair_0','hair_2',true)).toEqual({hair_0:['hair_2']});
    expect(withBone({hair_0:['hair_2']},'hair_0','hair_2',false)).toBeUndefined();
    expect(withBone({hair_0:['hair_2'],tail:['t']},'hair_0','hair_2',false)).toEqual({tail:['t']});
    expect(forParts({hair_0:['hair_2'],tail:['t']},['hair_0'])).toEqual({hair_0:['hair_2']});
    expect(forParts({tail:['t']},['hair_0'])).toBeUndefined();
  });
  it('lists each part\'s bones without an Analyze and leaves one out at a click',async()=>{
    const load=await shown(project());
    expect(load).toHaveBeenCalledTimes(1);
    // A part of one bone has nothing to leave out.
    expect(within(row('tail')).queryByRole('button',{name:/Bones/})).toBeNull();
    const toggle=within(row('hair_0')).getByRole('button',{name:/Bones/});
    expect(toggle).toHaveAttribute('aria-expanded','false');
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded','true');
    const list=within(row('hair_0')).getByRole('group',{name:'Bones of hair_0'});
    expect(within(list).getByText(/Untick a bone to leave it out: it then moves with the bone above it/)).toBeVisible();
    // The first bone stays: the part is unticked instead.
    expect(within(list).getByRole('checkbox',{name:'hair_0'})).toBeDisabled();
    expect(within(list).getByText('first bone: untick the whole part above instead')).toBeVisible();
    fireEvent.click(within(list).getByRole('checkbox',{name:'hair_2'}));
    expect(saved().left_out_bones).toEqual({hair_0:['hair_2']});
    expect(within(list).getByRole('checkbox',{name:'hair_2'})).not.toBeChecked();
    expect(within(list).getByText('left out: moves with hair_1')).toBeVisible();
    expect(within(row('hair_0')).getByText('1 of 5 bones left out')).toBeVisible();
    // A bone below a left-out bone moves with the nearest bone that is not left out.
    fireEvent.click(within(list).getByRole('checkbox',{name:'hair_3'}));
    expect(within(list).getAllByText('left out: moves with hair_1')).toHaveLength(2);
    expect(within(row('hair_0')).getByText('2 of 5 bones left out')).toBeVisible();
    // Ticked again: nothing is left out and the choice is gone from the project.
    fireEvent.click(within(list).getByRole('checkbox',{name:'hair_2'}));
    fireEvent.click(within(list).getByRole('checkbox',{name:'hair_3'}));
    expect(saved().left_out_bones).toBeUndefined();
    expect(within(row('hair_0')).queryByText(/bones? left out/)).toBeNull();
  });
  it('shows a saved choice, counts a part with bones left out as changed and drops the bones of an unticked part',async()=>{
    await shown(project({left_out_bones:{hair_0:['bow','gone']}}));
    expect(within(row('hair_0')).getByText('1 of 5 bones left out')).toBeVisible();
    expect(screen.getByRole('radio',{name:'Changed 1'})).toBeInTheDocument();
    // A tick changed: the bone the part no longer has is dropped from the saved choice.
    fireEvent.click(within(row('hair_0')).getByRole('button',{name:/Bones/}));
    fireEvent.click(within(row('hair_0')).getByRole('checkbox',{name:'hair_3'}));
    expect(saved().left_out_bones).toEqual({hair_0:['bow','hair_3']});
    // The part's own tick (the first bone's tick in the open list has the same name).
    fireEvent.click(row('hair_0').querySelector<HTMLInputElement>('.moving-parts-name > label input')!);
    expect(saved().roots).toEqual(['tail']);
    expect(saved().left_out_bones).toBeUndefined();
  });
  it('says so when the prepared model\'s bones cannot be read',async()=>{
    await shown(project(),vi.fn(async()=>{throw new Error('unreadable');}));
    fireEvent.click(within(row('hair_0')).getByRole('button',{name:/Bones/}));
    expect(within(row('hair_0')).getByText(/The bones of this part could not be read from the prepared model/)).toBeVisible();
  });
});
