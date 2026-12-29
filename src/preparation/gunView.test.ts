import { describe, expect, it } from 'vitest';
import { PerspectiveCamera, Vector3 } from 'three';
import { arrowScale, closeFrame, GUN_ARROW, gunAngle, gunFrame, gunFrameAround, TAG_ROOM } from './gunView';

type Vec3 = [number, number, number];
const cross = (a: Vec3, b: Vec3): Vec3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];

/** A gun `length` inches long along `forward`, 6 in tall along `up`, 2 in wide, its grip 8 in from the
 * back; the handles' arrows (a share of its length) start at the grip, as the gun view draws them. */
function scene(forward: Vec3, up: Vec3, length: number) {
  const right = cross(forward, up), grip = new Vector3(5, -20, 40);
  const along = (p: Vector3, axis: Vec3, s: number) => p.clone().add(new Vector3(...axis).multiplyScalar(s));
  const corners: Vector3[] = [];
  for (const f of [-8, length - 8]) for (const u of [-4, 2]) for (const r of [-1, 1]) corners.push(along(along(along(grip, forward, f), up, u), right, r));
  const arrow = length * GUN_ARROW;
  const tips = [forward, up, right].map(axis => along(grip, axis, arrow));
  return { grip, tips, back: along(grip, forward, -8), front: along(grip, forward, length - 8), corners, right, points: [...corners, grip, ...tips] };
}

/** The camera as the gun view places it: Angled with the handles, the gun's up up, the points framed closely. */
function camera(points: Vector3[], from: Vec3, up: Vec3, width: number, height: number) {
  const cam = new PerspectiveCamera(40, width / height, .01, 10000);
  const { center, distance } = gunFrame(points, from, up, 40, width / height);
  cam.up.set(...up);
  cam.position.copy(center).add(new Vector3(...from).normalize().multiplyScalar(distance));
  cam.lookAt(center);
  cam.updateMatrixWorld();
  const on = (p: Vector3) => { const v = p.clone().project(cam); return new Vector3((v.x + 1) / 2 * width, (1 - v.y) / 2 * height, v.z); };
  return { on };
}

// Guns as held: level along the hero's front, turned and tilted in the hand, and pointing up.
const guns: [string, Vec3, Vec3][] = [
  ['level', [1, 0, 0], [0, 0, 1]],
  ['turned and tilted', [.8, .5, .33], [-.25, -.2, .95]],
  ['raised', [.6, -.2, .77], [-.75, 0, .66]],
];
const sizes: [number, number][] = [[548, 340], [400, 300], [1100, 560], [890, 417]];
const unit = (v: Vec3): Vec3 => { const l = Math.hypot(...v); return [v[0] / l, v[1] / l, v[2] / l]; };
const orthogonal = (f: Vec3, u: Vec3): [Vec3, Vec3] => { const ff = unit(f), d = u[0] * ff[0] + u[1] * ff[1] + u[2] * ff[2]; return [ff, unit([u[0] - d * ff[0], u[1] - d * ff[1], u[2] - d * ff[2]])]; };

describe('the gun view with the drag handles', () => {
  it('frames your gun (20 to 48 in long, 6 in tall) so that its length takes at least half of the view width, whole and with a margin', () => {
    for (const [name, f, u] of guns) for (const hand of [false, true]) for (const [width, height] of sizes) for (const length of [20, 30, 48]) {
      const [forward, up] = orthogonal(f, u), s = scene(forward, up, length);
      const { on } = camera(s.points, gunAngle(forward, up, s.right as Vec3, hand), up, width, height);
      const back = on(s.back), front = on(s.front);
      expect(Math.hypot(front.x - back.x, front.y - back.y), `${name} ${length} in, ${width} x ${height}`).toBeGreaterThanOrEqual(width * .5);
      for (const point of [...s.corners, s.grip, ...s.tips].map(on)) {
        expect(point.x).toBeGreaterThan(width * .04);
        expect(point.x).toBeLessThan(width * .96);
        expect(point.y).toBeGreaterThan(height * .04);
        expect(point.y).toBeLessThan(height * .96);
      }
    }
  });

  it('holds the original gun whole beside yours, however it is placed and shaped, and turns around yours', () => {
    const flat = (points: Vector3[]) => points.flatMap(p => [p.x, p.y, p.z]);
    for (const [name, f, u] of guns) for (const [width, height] of [...sizes, [958, 733], [690, 360]]) for (const hand of [false, true]) {
      const [forward, up] = orthogonal(f, u), s = scene(forward, up, 30), other = scene(forward, up, 24);
      // The original: a gun beside yours with a long rod across it.
      const beside = [other.back.clone().add(new Vector3(...up).multiplyScalar(-8)), other.front.clone().add(new Vector3(...up).multiplyScalar(-8))];
      const rod = [-25, 25].map(at => other.grip.clone().add(new Vector3(...(other.right as Vec3)).multiplyScalar(at)).add(new Vector3(...up).multiplyScalar(-6)));
      const { points, pivot } = closeFrame([{ gun: flat(s.corners), shift: [1, 0, 0], original: flat([...beside, ...rod]) }], [s.grip, ...s.tips]);
      expect(pivot).toHaveLength(s.corners.length);
      const from = gunAngle(forward, up, s.right as Vec3, hand), { center, distance } = gunFrameAround(points, pivot, from, up, 40, width / height);
      const cam = new PerspectiveCamera(40, width / height, .01, 10000);
      cam.up.set(...up); cam.position.copy(center).add(new Vector3(...from).normalize().multiplyScalar(distance)); cam.lookAt(center); cam.updateMatrixWorld();
      for (const point of [...beside, ...rod, ...s.corners.map(p => p.clone().add(new Vector3(1, 0, 0)))]) {
        const seen = point.clone().project(cam);
        expect(Math.max(Math.abs(seen.x), Math.abs(seen.y)), `${name}, ${width} x ${height}`).toBeLessThanOrEqual(.92);
      }
    }
  });

  it('sees none of the three move arrows much shorter than the longest', () => {
    for (const [, f, u] of guns) for (const hand of [false, true]) for (const [width, height] of sizes) {
      const [forward, up] = orthogonal(f, u), s = scene(forward, up, 30);
      const { on } = camera(s.points, gunAngle(forward, up, s.right as Vec3, hand), up, width, height);
      const grip = on(s.grip), lengths = s.tips.map(tip => { const p = on(tip); return Math.hypot(p.x - grip.x, p.y - grip.y); });
      expect(Math.min(...lengths) / Math.max(...lengths)).toBeGreaterThanOrEqual(.6);
    }
  });

  it('a 0.25 in step of a 30 in gun moves its grip about 2 px or more at the panel size', () => {
    const [forward, up] = orthogonal([1, 0, 0], [0, 0, 1]), s = scene(forward, up, 30);
    for (const [width, height] of [[548, 340], [1100, 560]] as [number, number][]) {
      const { on } = camera(s.points, gunAngle(forward, up, s.right as Vec3), up, width, height);
      const grip = on(s.grip);
      for (const axis of [forward, up, s.right as Vec3]) {
        const moved = on(s.grip.clone().add(new Vector3(...axis).multiplyScalar(.25)));
        expect(Math.hypot(moved.x - grip.x, moved.y - grip.y)).toBeGreaterThanOrEqual(2);
      }
    }
  });

  it('looks from the outside of the hand that holds the gun', () => {
    const forward: Vec3 = [1, 0, 0], up: Vec3 = [0, 0, 1], right = cross(forward, up);
    expect(gunAngle(forward, up, right)[1]).toBeLessThan(0);
    expect(gunAngle(forward, up, right, true)[1]).toBeGreaterThan(0);
  });
});

describe('the handles at Whole body', () => {
  it('draws the arrows long enough to be grabbed when the view is far, and leaves near ones and end-on ones alone', () => {
    expect(arrowScale([8, 10, 12], 2, 40)).toBeCloseTo(40 / 16);
    expect(arrowScale([40, 50, 60], 2.5, 40)).toBe(1);
    // An arrow at the camera (1 px of 30) does not set the scale.
    expect(arrowScale([.5, 10, 15], 2, 40)).toBeCloseTo(2);
    expect(arrowScale([0, 0, 0], 2, 40)).toBe(1);
  });
});

describe('turning around the gun and room for the tags', () => {
  it('turns around the middle of your gun and keeps the gun, its arrows and their tags in the view', () => {
    for (const [name, f, u] of guns) for (const [width, height] of sizes) {
      const [forward, up] = orthogonal(f, u), s = scene(forward, up, 30), from = gunAngle(forward, up, s.right as Vec3);
      const tagged = s.tips.map(tip => s.grip.clone().add(tip.clone().sub(s.grip).multiplyScalar(1 + TAG_ROOM)));
      const { center, distance } = gunFrameAround([...s.corners, s.grip, ...tagged], s.corners, from, up, 40, width / height);
      const cam = new PerspectiveCamera(40, width / height, .01, 10000);
      cam.up.set(...up); cam.position.copy(center).add(new Vector3(...from).normalize().multiplyScalar(distance)); cam.lookAt(center); cam.updateMatrixWorld();
      const on = (p: Vector3) => { const v = p.clone().project(cam); return [(v.x + 1) / 2 * width, (1 - v.y) / 2 * height]; };
      // The gun's own middle is the middle of the view: an orbit turns around it.
      const xs = s.corners.map(p => on(p)[0]), ys = s.corners.map(p => on(p)[1]);
      expect(Math.abs((Math.min(...xs) + Math.max(...xs)) / 2 - width / 2), name).toBeLessThan(width * .02);
      expect(Math.abs((Math.min(...ys) + Math.max(...ys)) / 2 - height / 2), name).toBeLessThan(height * .02);
      for (const [x, y] of [...s.corners, ...tagged].map(on)) {
        expect(x).toBeGreaterThan(0); expect(x).toBeLessThan(width);
        expect(y).toBeGreaterThan(0); expect(y).toBeLessThan(height);
      }
    }
  });
});
