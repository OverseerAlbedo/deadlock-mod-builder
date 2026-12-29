import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { KEPT_FOR_ANOTHER_HERO, withKeptChoices } from './heroChange';
import type { Project } from '../models';

const project=(original_model:string,preparation_options:object)=>({original_model,preparation_options}) as unknown as Project;
it('keeps the choices that a copy for another hero carries',()=>{
  const source=readFileSync(resolve(__dirname,'../../src-tauri/crates/deadlock-project/src/hero_copy.rs'),'utf8'),table=source.slice(source.indexOf('pub const PREPARATION_KEYS'));
  const carried=[...table.slice(0,table.indexOf('];')).matchAll(/\("(\w+)", Carried\)/g)].map(found=>found[1]);
  expect([...KEPT_FOR_ANOTHER_HERO].sort()).toEqual(carried.sort());
});
it('keeps what is of the model and leaves what is of the hero, with the turn that the change read',()=>{
  const before=project('a',{fit_mode:'preserve_proportions',physics_roots:['Hair'],source_roles:{pelvis:'Hips'},target_roles:{pelvis:'p'},mapping:{Hips:'p'},weapon:{enabled:true},face_blink:{},reviewed:true,unknown:1});
  expect(withKeptChoices(before,project('b',{source_rotation:[0,0,90]})).preparation_options).toEqual({fit_mode:'preserve_proportions',physics_roots:['Hair'],source_roles:{pelvis:'Hips'},target_roles:{},source_rotation:[0,0,90]});
  expect(withKeptChoices(project('a',{fit_mode:'match_target'}),project('b',{})).preparation_options).toEqual({fit_mode:'match_target'});
});
it('changes nothing for the same hero',()=>{const same=project('a',{});expect(withKeptChoices(project('a',{fit_mode:'match_target'}),same)).toBe(same);});
