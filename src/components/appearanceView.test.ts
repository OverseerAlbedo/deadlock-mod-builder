import { describe, expect, it } from 'vitest';
import type { PreviewScene } from '../preview/packet';
import { faceFrame, headBone } from './appearanceView';

/** A model 70 tall (Z up) with a head bone at 60. */
const scene = (bones: {name: string; position: [number, number, number]}[]) => ({
  metadata: {bounds: {min: [-10, -8, 0], max: [10, 8, 70]}, meshes: [], bones: bones.map(bone => ({...bone, parent: -1}))},
}) as unknown as PreviewScene;

describe('The Face view of Appearance & weapons', () => {
  it('looks at the front of the head (the model’s +X), around the head and shoulders', () => {
    const frame = faceFrame(scene([{name: 'pelvis', position: [0, 0, 35]}, {name: 'head_0', position: [1, 0, 60]}]))!;
    expect(frame.from).toEqual([1, -.25, .12]);
    // Mostly from the front, not from the side: the camera's direction leans on +X.
    expect(frame.from![0]).toBeGreaterThan(Math.abs(frame.from![1]) * 3);
    expect(frame.center).toEqual([1, 0, 60 + 70 * .06]);
    expect(frame.radius).toBeCloseTo(7);
  });
  it('puts the head, from the chin to the top of the hair, in the middle of the view and fills most of it', () => {
    // A body up to the shoulders at 56 and a head from 59 (the bone) to the hair's top at 70; a raised hand
    // beside the head (farther out sideways) reaches 69 and is not part of the head.
    const points: number[] = [];
    for (let z = 0; z <= 56; z += 2) points.push(0, 6, z, 0, -6, z);
    for (let z = 59; z <= 70; z += 1) points.push(1 + Math.sin(z), Math.cos(z), z);
    points.push(0, -14, 69);
    const positions = new Float32Array(points);
    const meshed = {...scene([{name: 'pelvis', position: [0, 0, 35]}, {name: 'head', position: [1, 0, 59]}]), buffer: positions.buffer, dataOffset: 0} as unknown as PreviewScene;
    meshed.metadata.meshes = [{name: 'body', material: 'skin', vertex_count: positions.length / 3, positions: {offset: 0, count: positions.length}}] as never;
    const frame = faceFrame(meshed)!;
    const chin = 59 - 70 * .02, top = 70;
    // The middle of the view is the middle of the head.
    expect(frame.center[2]).toBeCloseTo((chin + top) / 2, 5);
    expect(frame.center[0]).toBe(1);
    // The view (about 2.7 radii tall from the part distance) shows the head with a little room above and below.
    const shown = frame.radius * 2.71;
    expect((top - chin) / shown).toBeGreaterThan(.6);
    expect((top - chin) / shown).toBeLessThan(.8);
    expect(frame.from).toEqual([1, -.25, .12]);
  });
  it('finds no frame without a head bone, and skips helper bones named after the head', () => {
    expect(faceFrame(scene([{name: 'pelvis', position: [0, 0, 35]}]))).toBeNull();
    expect(headBone(scene([{name: 'head_end', position: [0, 0, 68]}, {name: 'HeadBone', position: [0, 0, 60]}]))?.name).toBe('HeadBone');
  });
});
