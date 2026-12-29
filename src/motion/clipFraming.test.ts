import { describe, expect, it } from 'vitest';
import { PerspectiveCamera, Vector3 } from 'three';
import { clipBox, frameBox, type Box, type FigurePoints } from './clipFraming';
import type { ClipPacket } from './motionTypes';

// A standing figure 1.8 tall and 0.5 wide, all on one bone.
const corners: number[] = [];
for (const x of [-.25, .25]) for (const y of [-.15, .15]) for (const z of [0, 1.8]) corners.push(x, y, z);
const figure: FigurePoints = { at: Float32Array.from(corners), bone: new Int32Array(corners.length / 3) };
const rest: Box = { min: [-.25, -.15, 0], max: [.25, .15, 1.8] };

/** A one-bone packet whose frames are the given row-major 3 x 4 skins. */
function packet(frames: number[][]): ClipPacket {
  const clip = { name: 'clip', sources: [], fps: 30, frames: frames.length, segments: [], offset: 0, duration: (frames.length - 1) / 30, clip_frames: frames.length, additive: false };
  return { header: { bones: [{ name: 'root' } as never], clips: [clip as never] }, data: Float32Array.from(frames.flat()) };
}
const moved = (x: number, y: number, z: number) => [1, 0, 0, x, 0, 1, 0, y, 0, 0, 1, z];
/** Lying on the ground along +x: the figure's up becomes +x. */
const lying = [0, 0, 1, 0, 0, 1, 0, 0, -1, 0, 0, .25];

// A rising clip: from the floor up to 3 above it and back.
const rising = packet([0, .5, 1, 1.5, 2, 2.5, 3, 2, 1, 0].map(z => moved(0, 0, z)));
// A clip on the ground: lying from the first frame and sliding sideways a little.
const ground = packet([0, .1, .2, .3].map(y => { const m = [...lying]; m[7] = y; return m; }));

/** Every corner of `box` drawn by the real camera, in the picture's -1..1 range. */
function drawn(camera: PerspectiveCamera, box: Box) {
  const out: Vector3[] = [];
  for (let c = 0; c < 8; c++) out.push(new Vector3(c & 1 ? box.max[0] : box.min[0], c & 2 ? box.max[1] : box.min[1], c & 4 ? box.max[2] : box.min[2]).project(camera));
  return out;
}

describe('The clip player frames each clip on its own reach', () => {
  it('takes the highest point a rising clip reaches, not the rest pose', () => {
    const box = clipBox(figure, rising, rest);
    expect(box.max[2]).toBeCloseTo(4.8);
    expect(box.min[2]).toBeCloseTo(0);
  });

  it('takes the width of a clip on the ground', () => {
    const box = clipBox(figure, ground, rest);
    expect(box.max[0] - box.min[0]).toBeCloseTo(1.8);
    expect(box.max[2]).toBeLessThan(.6);
  });

  for (const [name, clip] of [['rising', rising], ['ground', ground]] as const) {
    for (const aspect of [.8, 1, 1.4]) {
      it(`keeps the whole ${name} clip inside the picture with a margin at aspect ${aspect}, and fills it`, () => {
        const camera = new PerspectiveCamera(35, aspect, .01, 1000);
        const box = clipBox(figure, clip, rest);
        frameBox(camera, box, aspect, .1);
        const points = drawn(camera, box);
        for (const p of points) {
          expect(Math.abs(p.x)).toBeLessThanOrEqual(.9 + 1e-6);
          expect(Math.abs(p.y)).toBeLessThanOrEqual(.9 + 1e-6);
          expect(p.z).toBeLessThan(1);
        }
        // Not lost in the middle: one side of the box touches the margin.
        const reach = Math.max(...points.map(p => Math.max(Math.abs(p.x), Math.abs(p.y))));
        expect(reach).toBeGreaterThan(.85);
      });
    }
  }

  it('frames again for another clip: the rising clip stands farther off than the rest pose', () => {
    const camera = new PerspectiveCamera(35, 1, .01, 1000);
    const center = frameBox(camera, rest, 1);
    const near = camera.position.distanceTo(center);
    const risingCenter = frameBox(camera, clipBox(figure, rising, rest), 1);
    expect(camera.position.distanceTo(risingCenter)).toBeGreaterThan(near * 1.5);
  });
});
