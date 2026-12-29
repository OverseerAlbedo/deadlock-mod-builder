import { describe, expect, it } from 'vitest';
import { equipmentCount } from './Equipment';
import type { Project } from '../models';

const with_=(equipment:Record<string,unknown>)=>({customization:{equipment}}) as unknown as Project;

describe('the Accessories & props box value', () => {
  it('counts only the rows that change something', () => {
    expect(equipmentCount(with_({meshes:[{}, {target:'hat'}, {target:'hat',action:'keep'}, {target:'hat',action:'replace'}, {action:'hide'}]}))).toBe(0);
    expect(equipmentCount(with_({meshes:[{target:'hat',action:'hide'}, {target:'coat',action:'replace',sources:['coat_new']}]}))).toBe(2);
    expect(equipmentCount(with_({props:[{}, {source:''}, {source:'C:/props/lamp.fbx',enabled:false}, {source:'C:/props/lamp.fbx'}]}))).toBe(1);
    expect(equipmentCount(with_({variants:[{}, {model:'models/heroes/x_alt.vmdl',enabled:false}, {model:'models/heroes/x_alt.vmdl'}]}))).toBe(1);
  });
});
