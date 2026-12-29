import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import { WeaponModels } from './WeaponModels';
import { SeparateGun } from '../preparation/SeparateGun';
import { PreparationPage } from '../preparation/PreparationPage';
import type { Project } from '../models';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
// The path the pages ask `select_hero` for: src-tauri/tests/weapon_project.rs asks the app itself for `asked`.
import paths from '../../src-tauri/tests/fixtures/weapon-model-paths.json';

const native=vi.hoisted(()=>({discoverWeaponModels:vi.fn(),newProject:vi.fn(),selectHero:vi.fn(),saveProject:vi.fn(),save:vi.fn(),preparationHandoffCheck:vi.fn(),preparationInspect:vi.fn(),projectLinkedBy:vi.fn(async()=>[]),openProject:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
vi.mock('@tauri-apps/plugin-dialog',()=>({open:vi.fn(),save:native.save}));
const blank={...projectFixture.cases[0].expected,preparation_options:{},preparation_report:'',preparation_source:'',dmx:''} as unknown as Project;
const parent={...blank,name:'sample',original_model:paths.hero,hero_name:'Sample',preparation_source:'C:\\sample.blend',preparation_options:{source_rotation:[0,0,90]}} as unknown as Project;
beforeEach(()=>{
  vi.clearAllMocks();
  native.discoverWeaponModels.mockResolvedValue([{path:paths.offered,target:paths.offered,label:'x',hero:'Sample',supported:true,requires_model_project:true,kind:'weapon'}]);
  native.newProject.mockResolvedValue({path:null,project:{...blank,id:'child'}});
  native.selectHero.mockImplementation(async(project:Project)=>({...project,original_model:paths.listed}));
  native.save.mockResolvedValue('C:\\mods\\sample_weapon.dmb.json');
  native.saveProject.mockImplementation(async(path:string,project:Project)=>({path,project}));
  native.preparationInspect.mockRejectedValue(new Error('stop here'));
});
const operate=async(_:unknown,task:()=>Promise<void>)=>{await task().catch(()=>undefined);};
const create=()=>fireEvent.click(screen.getByRole('button',{name:'Create weapon project'}));

it.each([['found by the app',undefined],['typed as the app lists it',paths.offered],['typed as the game archive lists it',paths.listed]])('Create weapon project asks for the gun model %s in the form the app takes',async(_,typed)=>{
  const change=vi.fn(),fail=vi.fn();render(<WeaponModels project={parent} variants={[]} change={change} disabled={false} fail={fail}/>);
  fireEvent.click(screen.getByText('Weapon model (0)'));
  if(typed)fireEvent.change(screen.getByPlaceholderText('models/…/weapon.vmdl'),{target:{value:typed}});
  else{fireEvent.click(screen.getByRole('button',{name:"Find this hero's weapon models"}));await screen.findByRole('option',{name:/sample_gun/});}
  create();await vi.waitFor(()=>expect(change).toHaveBeenCalled());expect(fail).not.toHaveBeenCalled();
  expect(native.selectHero).toHaveBeenCalledExactlyOnceWith(expect.anything(),paths.asked);
});
it('Use my gun instead of the hero\'s asks for the gun model in the form the app takes',async()=>{
  render(<SeparateGun analysis={null as never} change={vi.fn()} project={parent} options={parent.preparation_options as never} busy={false} operate={operate as never} projectPath="C:\mods\sample.dmb.json" updateProject={vi.fn()}/>);
  const use=await screen.findByRole('button',{name:/Use my gun instead of/});await vi.waitFor(()=>expect(use).toBeEnabled());fireEvent.click(use);
  await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalled());
  expect(native.selectHero).toHaveBeenCalledExactlyOnceWith(expect.anything(),paths.asked);
});
it('the first check of a weapon project made from the character\'s file reads that file in the turn of the character',async()=>{
  const change=vi.fn(),view=render(<WeaponModels project={parent} variants={[]} change={change} disabled={false} fail={vi.fn()}/>);
  fireEvent.click(screen.getByText('Weapon model (0)'));fireEvent.change(screen.getByPlaceholderText('models/…/weapon.vmdl'),{target:{value:paths.offered}});
  create();await vi.waitFor(()=>expect(change).toHaveBeenCalled());view.unmount();
  const made=JSON.parse(JSON.stringify(native.saveProject.mock.calls[0][1])) as Project;
  expect(made).toMatchObject({original_model:paths.listed,model_input_mode:'weapon',preparation_options:{source_rotation:[0,0,90]}});
  render(<PreparationPage expert project={made} update={vi.fn()} busy={false} operate={operate as never} next={()=>undefined}/>);
  fireEvent.click((await screen.findAllByRole('button',{name:'Load and check only'}))[0]);
  await vi.waitFor(()=>expect(native.preparationInspect).toHaveBeenCalled());
  const [sent,file,turn]=native.preparationInspect.mock.calls[0];
  expect([(sent as Project).model_input_mode,file,turn]).toEqual(['weapon','C:\\sample.blend',[0,0,90]]);
});
