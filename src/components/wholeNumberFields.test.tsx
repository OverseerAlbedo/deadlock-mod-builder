import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { BuildPage } from '../build/BuildPage';
import { FitPanel } from '../preparation/panels/FitPanel';
import { FLOOR_CHOICES, type PreparationAnalysis } from '../preparation/models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import type { Project } from '../models';
import { Appearance } from './Appearance';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
// What the project takes: src-tauri/crates/deadlock-project/tests/whole_number_fields.rs reads the same file.
import fields from '../../src-tauri/crates/deadlock-project/tests/fixtures/whole-number-fields.json';

vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:{preparationHandoffCheck:vi.fn(async()=>({state:'passes'}))}}));
const project={...projectFixture.cases[1].expected,auto_split:true} as unknown as Project;
const analysis={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const type=(label:string,value=fields.typed)=>fireEvent.change(screen.getByLabelText(label),{target:{value}});

it('VPK slot saves the whole number of what is typed',()=>{
  const update=vi.fn();
  render(<BuildPage project={project} update={update} inspect={vi.fn()} prepare={vi.fn()} validateOriginal={vi.fn()} build={vi.fn()} install={vi.fn()} chooseFreeSlot={vi.fn()} prepared={null} original={null} busy={false} result={null} installed={null} report={null} fresh={false}/>);
  fireEvent.click(screen.getByRole('tab',{name:/^Customize build/}));
  type('VPK slot');
  expect(update.mock.calls.at(-1)![0].vpk_number).toBe(fields.saved);
});
it('Target vertices per mesh part saves the whole number of what is typed',()=>{
  const update=vi.fn();
  render(<Appearance document={{path:null,project}} summary={null} choose={vi.fn()} analyze={vi.fn()} busy={false} drag={null} update={update} fail={vi.fn()} preview={null} loadPreview={vi.fn()} importPackage={vi.fn()} analyzeMaterials={vi.fn()}/>);
  fireEvent.click(screen.getByRole('button',{name:/^Mesh options/}));
  type('Target vertices per mesh part');
  expect(update.mock.calls.at(-1)![0].split_target).toBe(fields.saved);
});
it('Maximum skin influences keeps the whole number of what is typed',()=>{
  const noop=()=>undefined,later=async()=>undefined,changeOptions=vi.fn();
  render(<FitPanel hero="Hero" weaponOnly={false} busy={false} changeOptions={changeOptions} floorChoices={FLOOR_CHOICES} floor="ankles" floorDefaultWay="ankles" setFloorReset={noop} legsOnJoints={false} floorConflict={false} floorReset={false} preserving legJoints="pelvis" changeLegJoints={noop} legMeasured={null} analysis={analysis} followingCount={0} result={null} review={later} prepareModel={later} group="arms" setGroup={noop} options={{fit_mode:'preserve_proportions'}} project={project}/>);
  type('Maximum skin influences','2.5');
  expect(changeOptions.mock.calls.at(-1)![0].influence_limit).toBe(2);
});
