import { describe, expect, it } from 'vitest';
import { boneLimit, limitHold } from './travelLimits';
import type { PreviewNode } from '../preview/motion';

const node = (bone: string, kind: string, travel: number, max_travel?: number, goal = 0.1): PreviewNode => ({ bone, root: 'root', kind, goal, drag: 0.1, gravity: 0, travel, ...(max_travel === undefined ? {} : { max_travel }) });

describe('which limit holds a part type back', () => {
  it('a skirt panel the body capped is held by that cap until Swing range widens it past half its free travel', () => {
    const panel = node('panel_2', 'long_skirt', 0.5);
    expect(boneLimit(panel, undefined, 4)).toBe('body');
    // Swing +100% gives 2.5 times the travel: 1.25 in, still under half of 4 in.
    expect(boneLimit(panel, { swing: 1 }, 4)).toBe('body');
    expect(boneLimit(panel, { swing: 1 }, 2)).toBeNull();
    // Stiffness does not change the limit.
    expect(boneLimit(panel, { stiffness: -0.5 }, 4)).toBe('body');
    // A bone the body did not shorten is held by its pull.
    expect(boneLimit(panel, undefined, undefined)).toBeNull();
  });
  it('a held root and a capped upper joint are fixed limits; Swing range below automatic loosens nothing', () => {
    expect(boneLimit(node('strand1', 'hair', 0.03, 0.03), undefined, undefined)).toBe('fixed');
    expect(boneLimit(node('strand2', 'hair', 1.2, 1.2), { swing: 1 }, undefined)).toBe('fixed');
    // Below automatic the shortened travel is the user's own choice, not the cap; a held root keeps its limit.
    expect(boneLimit(node('strand2', 'hair', 1.2, 1.2), { swing: -0.5 }, undefined)).toBeNull();
    expect(boneLimit(node('strand1', 'hair', 0.03, 0.03), { swing: -0.5 }, undefined)).toBe('fixed');
  });
  it('a breast is held by its cap only once Swing range reaches it', () => {
    const breast = node('breast_L', 'breast', 0.9, 1.8);
    expect(boneLimit(breast, undefined, undefined)).toBeNull();
    expect(boneLimit(breast, { swing: 1 }, undefined)).toBe('fixed');
  });
  it('a bone that swings freely is never held by a limit', () => {
    expect(boneLimit(node('tip', 'cloth', 0), { swing: 1 }, 1)).toBeNull();
  });
  it('speaks for a type only when most of its bones are held, naming the limit most of them have', () => {
    const skirt = [node('a1', 'long_skirt', 0.3), node('a2', 'long_skirt', 0.5), node('a3', 'long_skirt', 0.8), node('h1', 'hair', 0.03, 0.03)];
    const before = { a1: 2, a2: 3, a3: 5 };
    expect(limitHold(skirt, 'long_skirt', undefined, before)).toEqual({ limit: 'body', held: 3, of: 3 });
    // One of three held: no line.
    expect(limitHold(skirt, 'long_skirt', undefined, { a1: 2 })).toBeNull();
    // Exactly half is not most.
    expect(limitHold([...skirt, node('a4', 'long_skirt', 1)], 'long_skirt', undefined, { a1: 2, a2: 3 })).toBeNull();
    // A single held root on a four-joint strand is not most; with its two capped joints it is.
    const strand = [node('s1', 'hair', 0.03, 0.03), node('s2', 'hair', 1, 1), node('s3', 'hair', 1.5, 1.5), node('s4', 'hair', 3)];
    expect(limitHold(strand, 'hair', undefined, undefined)).toEqual({ limit: 'fixed', held: 3, of: 4 });
    expect(limitHold([strand[0], node('s2', 'hair', 1), node('s3', 'hair', 1.5), strand[3]], 'hair', undefined, undefined)).toBeNull();
    // A type with no recorded bones says nothing.
    expect(limitHold(skirt, 'tail', undefined, before)).toBeNull();
  });
  it('a single-bone part follows its one bone', () => {
    expect(limitHold([node('pin', 'accessory', 0.4)], 'accessory', undefined, { pin: 3 })).toEqual({ limit: 'body', held: 1, of: 1 });
    expect(limitHold([node('pin', 'accessory', 0.4)], 'accessory', undefined, undefined)).toBeNull();
  });
});
