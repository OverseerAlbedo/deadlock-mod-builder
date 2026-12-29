import { describe, expect, it } from 'vitest';
import { PerspectiveCamera, Vector3 } from 'three';
import { BODY_SHARE, clipRise, frameBox, MOVEMENT_FROM, movementFrame, PART_DISTANCE, STILL_FROM, stillCamera } from './framing';
import { JUMP_HEIGHT, type MotionClip, type Vec3 } from './motion';

/** The camera a frame gives, as the views place it (z up, looking at the frame's centre). */
function cameraFor(frame: {center: Vec3; distance: number}, from: Vec3, fov: number, aspect: number) {
  const camera = new PerspectiveCamera(fov, aspect, .1, 10000);
  camera.up.set(0, 0, 1);
  camera.position.copy(new Vector3(...frame.center).add(new Vector3(...from).normalize().multiplyScalar(frame.distance)));
  camera.lookAt(new Vector3(...frame.center));
  camera.updateMatrixWorld(); camera.updateProjectionMatrix();
  return camera;
}
const shown = (camera: PerspectiveCamera, point: Vec3) => new Vector3(...point).project(camera);
// A character in its rest pose, in inches: T-pose arms across x, feet at 0, the head at 72.
const min: Vec3 = [-34, -10, 0], max: Vec3 = [34, 10, 72];

describe('The still view’s frame', () => {
  // The share of the view's height the model's height takes, and whether every corner of its box is inside the shares.
  const framed = (low: Vec3, high: Vec3, aspect: number) => {
    const camera = cameraFor(frameBox(low, high, STILL_FROM, 45, aspect), STILL_FROM, 45, aspect);
    const centre: [number, number] = [(low[0] + high[0]) / 2, (low[1] + high[1]) / 2];
    const body = (shown(camera, [...centre, high[2]]).y - shown(camera, [...centre, low[2]]).y) / 2;
    let inside = true, widest = 0;
    for (const x of [low[0], high[0]]) for (const y of [low[1], high[1]]) for (const z of [low[2], high[2]]) {
      const at = shown(camera, [x, y, z]);
      widest = Math.max(widest, Math.abs(at.x));
      if (Math.abs(at.x) > .94 + 1e-6 || Math.abs(at.y) > .96 + 1e-6) inside = false;
    }
    return {body, inside, widest};
  };
  it('makes a tall model about four fifths of a square view’s height, all of it in sight', () => {
    const tall = framed([-14, -8, 0], [14, 8, 72], 1);
    expect(tall.body).toBeGreaterThan(.76);
    expect(tall.body).toBeLessThanOrEqual(BODY_SHARE + .02);
    expect(tall.inside).toBe(true);
  });
  it('keeps a wide model (arms out with a gun) inside the width, at most four fifths high', () => {
    const wide = framed([-60, -30, 0], [60, 12, 72], 1);
    expect(wide.inside).toBe(true);
    expect(wide.widest).toBeGreaterThan(.9);
    expect(wide.body).toBeLessThanOrEqual(BODY_SHARE + .02);
  });
  it('keeps the model inside a narrow frame and a wide frame', () => {
    for (const aspect of [.5, .75, 2.2]) expect(framed(min, max, aspect).inside).toBe(true);
    // A wide frame does not shrink a tall model below its share of the height.
    expect(framed([-14, -8, 0], [14, 8, 72], 2.2).body).toBeGreaterThan(.76);
  });
});

describe('The movement view’s frame, per clip', () => {
  const clip = (name: string, segments: number[] = []): MotionClip => ({name, sources: [name], fps: 30, frames: 60, segments, offset: 0});
  const run = clip('run'), jump = clip('jump', [12, 24, 24]);
  const speeds = {forward: 260, back: 200, strafe: 200};
  it('lifts nothing for a clip on the ground and the jump’s own height for a jump', () => {
    for (const s of [null, speeds]) for (const name of ['stand', 'run', 'back', 'left', 'right', 'stop', 'fall']) expect(clipRise(clip(name, [20, 20, 20]), s)).toBe(0);
    expect(clipRise(jump, null)).toBeCloseTo(JUMP_HEIGHT, 0);
    expect(clipRise(jump, speeds)).toBeGreaterThan(20);
  });
  it('makes a clip on the ground about as large as the still view: about 70 % of the view’s height', () => {
    for (const aspect of [.8, 1, 1.4]) {
      const camera = cameraFor(movementFrame(min, max, clipRise(run, speeds), 35, aspect), MOVEMENT_FROM, 35, aspect);
      const body = (shown(camera, [0, 0, 72]).y - shown(camera, [0, 0, 0]).y) / 2;
      expect(body).toBeGreaterThan(.64);
      expect(body).toBeLessThan(.76);
      // The figure sits in the middle of the view, not low with empty room above.
      const middle = (shown(camera, [0, 0, 72]).y + shown(camera, [0, 0, 0]).y) / 2;
      expect(Math.abs(middle)).toBeLessThan(.15);
    }
  });
  it('keeps the head and raised hands in sight at the top of a jump, and the feet at rest', () => {
    for (const s of [null, speeds]) for (const aspect of [.8, 1, 1.4]) {
      const rise = clipRise(jump, s);
      const camera = cameraFor(movementFrame(min, max, rise, 35, aspect), MOVEMENT_FROM, 35, aspect);
      for (const point of [[0, 0, 72 + rise], [12, 8, 72 + rise + 10], [-12, -8, 72 + rise + 10], [34, 10, rise + 60], [0, 0, 0], [-34, -10, 0]] as Vec3[]) {
        const at = shown(camera, point);
        expect(Math.abs(at.y)).toBeLessThan(1);
        expect(Math.abs(at.x)).toBeLessThan(1);
      }
    }
  });
});

describe('The still view’s camera for a framed part', () => {
  const frame = {center: [10, 2, 60] as Vec3, radius: 8};
  it('stands where it always did without a direction', () => {
    const {center, position} = stillCamera(min, max, frame, 45, 1);
    expect(center).toEqual([10, 2, 60]);
    expect(position).toEqual([10 + 8 * 1.5, 2 - 8 * 2.6, 60 + 8 * 1.3]);
  });
  it('looks from the frame’s direction at the same distance', () => {
    const {position} = stillCamera(min, max, {...frame, from: [1, -.25, .12]}, 45, 1);
    expect(position[0]).toBeGreaterThan(10);
    expect(Math.hypot(position[0] - 10, position[1] - 2, position[2] - 60)).toBeCloseTo(8 * PART_DISTANCE, 6);
    expect(PART_DISTANCE).toBeCloseTo(3.27, 2);
    const unit = [1, -.25, .12].map(v => v / Math.hypot(1, -.25, .12));
    unit.forEach((v, i) => expect((position[i] - frame.center[i]) / (8 * PART_DISTANCE)).toBeCloseTo(v, 6));
  });
});
