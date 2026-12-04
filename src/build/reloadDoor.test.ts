import { describe, expect, it } from 'vitest';
import { doorChoice, withDoorChoice, withDoorFit, withDoorNodes } from './reloadDoor';
import type { ReloadDoorOffer } from './models';
import type { Project } from '../models';

const offer: ReloadDoorOffer = {
  nodes: ['reload_door', 'parry_door', 'reload_door_lod1', 'parry_door_lod1'],
  pieces: [{node: 'doorman', id: 'doorman_door:door_hinge'}],
};
const off = {reload_door: '@disable', parry_door: '@disable', reload_door_lod1: '@disable', parry_door_lod1: '@disable', doorman: 'body'};
const kept = {reload_door: '@keep', parry_door: '@keep', reload_door_lod1: '@keep', parry_door_lod1: '@keep', doorman: 'body'};
const project = (extra: Partial<Project> = {}, door?: object) =>
  ({meshes: off, customization: {enabled: false, ...(door ? {reload_door: door} : {})}, ...extra}) as unknown as Project;

describe('the little door at a reload: one stored choice', () => {
  it('a project saved before the choice existed is left out', () => {
    expect(doorChoice(project())).toBe('left_out');
    expect(doorChoice(project({}, {}))).toBe('left_out');
    expect(doorChoice(project({}, {show: 'game_door'}))).toBe('game_door');
    expect(doorChoice(project({}, {show: 'own', source: 'C:/a.glb'}))).toBe('own');
  });

  it('the game’s door: the choice stored, every level kept and the door’s piece of the body, in one change', () => {
    const next = withDoorChoice(project(), offer, 'game_door');
    expect(next.customization.reload_door).toEqual({show: 'game_door'});
    expect(next.meshes).toEqual(kept);
    expect(next.mesh_pieces).toEqual({doorman: {'doorman_door:door_hinge': true}});
  });

  it('left out: the nodes off and the piece choice dropped, other choices kept', () => {
    const shown = project({meshes: kept, mesh_pieces: {doorman: {'doorman_door:door_hinge': true, 'doorman_gun:weapon_offset': false}}}, {show: 'game_door'});
    const next = withDoorChoice(shown, offer, 'left_out');
    expect(next.customization.reload_door).toEqual({show: 'left_out'});
    expect(next.meshes).toEqual(off);
    expect(next.mesh_pieces).toEqual({doorman: {'doorman_gun:weapon_offset': false}});
    expect('mesh_pieces' in withDoorChoice(project({mesh_pieces: {doorman: {'doorman_door:door_hinge': true}}}), offer, 'left_out')).toBe(false);
  });

  it('your own object: the game’s door is never shown as well, and the file is kept across choices', () => {
    const own = withDoorChoice(project({meshes: kept}, {show: 'game_door'}), offer, 'own', 'C:/sign.glb');
    expect(own.customization.reload_door).toEqual({show: 'own', source: 'C:/sign.glb'});
    expect(own.meshes).toEqual(off);
    const back = withDoorChoice(own, undefined, 'left_out');
    expect(back.customization.reload_door).toEqual({show: 'left_out', source: 'C:/sign.glb'});
    expect(back.meshes).toBe(own.meshes);
  });

  it('a default fit is not stored', () => {
    const fitted = withDoorFit(project({}, {show: 'own'}), {turns: {turn: 1}});
    expect(fitted.customization.reload_door).toEqual({show: 'own', fit: {turns: {turn: 1}}});
    expect(withDoorFit(fitted, {size: 'match', scale: 1}).customization.reload_door).toEqual({show: 'own'});
  });

  it('the nodes alone, as Analyze writes them', () => {
    expect(withDoorNodes(offer, off, {}, true)).toEqual({meshes: kept, pieces: {doorman: {'doorman_door:door_hinge': true}}});
    expect(withDoorNodes(offer, kept, {doorman: {'doorman_door:door_hinge': true}}, false)).toEqual({meshes: off, pieces: {}});
  });
});
