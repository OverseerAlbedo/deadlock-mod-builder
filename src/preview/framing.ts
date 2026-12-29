import { travel, type MotionClip, type Vec3 } from './motion';
import { travelInLoop, type MotionSpeeds } from './clothMotion';

/** Shares of the view a framed model takes (the rule of Prepare model's joint view): its height about
 * 82 % of the view's height, its box never more than 96 % of the height nor 94 % of the width. */
export const BODY_SHARE = .82, BOX_HEIGHT = .96, BOX_WIDTH = .94;

/** The camera's right and up axes for a camera looking from `from` (a direction from the target) with z up. */
function axes(from: Vec3): {back: Vec3; right: Vec3; up: Vec3} {
  const length = Math.hypot(...from);
  const back: Vec3 = [from[0] / length, from[1] / length, from[2] / length];
  // right = worldUp × back, normalised; up = back × right.
  const rx = -back[1], ry = back[0], rl = Math.hypot(rx, ry) || 1;
  const right: Vec3 = [rx / rl, ry / rl, 0];
  const up: Vec3 = [back[1] * right[2] - back[2] * right[1], back[2] * right[0] - back[0] * right[2], back[0] * right[1] - back[1] * right[0]];
  return {back, right, up};
}
const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

/** Where the camera looks and how far it stands, so the box `min`–`max` (z up) seen from the direction
 * `from` fills the view by the shares above: a vertical field of view of `fov` degrees and the view's
 * width / height `aspect`. */
export function frameBox(min: Vec3, max: Vec3, from: Vec3, fov: number, aspect: number): {center: Vec3; distance: number} {
  const center: Vec3 = [(min[0] + max[0]) / 2, (min[1] + max[1]) / 2, (min[2] + max[2]) / 2];
  const {back, right, up} = axes(from);
  const tanV = Math.tan(fov * Math.PI / 360), tanH = tanV * Math.max(aspect, .01);
  const corners: Vec3[] = [];
  for (const x of [min[0], max[0]]) for (const y of [min[1], max[1]]) for (const z of [min[2], max[2]]) corners.push([x - center[0], y - center[1], z - center[2]]);
  // The body: its height (head to feet, z) as the view shows it, the rule of Prepare model's `frameDistance`.
  const tall = (max[2] - min[2]) * up[2];
  let distance = Math.max(tall / (2 * BODY_SHARE * tanV), 1e-4);
  // The box: every corner inside the view, nearer corners seen larger.
  const fits = (d: number) => corners.every(c => {
    const depth = d - dot(c, back);
    return depth > 0 && Math.abs(dot(c, up)) / depth <= BOX_HEIGHT * tanV && Math.abs(dot(c, right)) / depth <= BOX_WIDTH * tanH;
  });
  if (!fits(distance)) {
    let low = distance, high = distance * 2;
    while (!fits(high)) high *= 2;
    for (let step = 0; step < 40; step++) { const mid = (low + high) / 2; if (fits(mid)) high = mid; else low = mid; }
    distance = high;
  }
  return {center, distance};
}

/** The still view looks from here (from the model's centre toward the camera). */
export const STILL_FROM: Vec3 = [1.5, -2.6, 1.3];
/** The movement view looks from here. */
export const MOVEMENT_FROM: Vec3 = [1.7, -2.2, .4];
/** Head room above the rest pose for raised arms in the movement view (a share of the model's height). */
export const ARMS_RAISED = .15;

/** How high a clip lifts the whole character above the ground at its highest point: a jump's rise (from the
 * offsets the view draws: the cloth preview's arc with `speeds`, else the simple swing's), none for a clip on the
 * ground. */
export function clipRise(clip: MotionClip, speeds: MotionSpeeds | null): number {
  const seconds = clip.frames / Math.max(clip.fps, 1);
  let top = 0;
  for (let step = 0; step <= 240; step++) {
    const time = seconds * step / 240;
    const z = speeds ? (clip.name === 'jump' ? travelInLoop(clip, time, speeds)[2] : 0) : travel(clip, time)[2];
    top = Math.max(top, z);
  }
  return top;
}

/** The movement view's frame for one clip: the rest pose's box grown up by that clip's own rise (`rise`) and
 * room for raised arms, so the clip never leaves the view and a clip on the ground fills it as the still view does. */
export function movementFrame(min: Vec3, max: Vec3, rise: number, fov: number, aspect: number) {
  const top: Vec3 = [max[0], max[1], max[2] + Math.max(rise, 0) + (max[2] - min[2]) * ARMS_RAISED];
  return frameBox(min, top, MOVEMENT_FROM, fov, aspect);
}

/** The length of the offset a framed part of the model is seen from: the distance and zoom of a framed part. */
export const PART_DISTANCE = Math.hypot(1.5, -2.6, 1.3);
/** Where the still view's camera looks at and stands: a framed part (`frame`: centre, radius and, optionally, the
 * direction it is seen from) at its own distance; the whole model (no frame) by the share rule above. */
export function stillCamera(min: Vec3, max: Vec3, frame: {center: Vec3; radius: number; from?: Vec3} | null | undefined, fov: number, aspect: number): {center: Vec3; position: Vec3} {
  if (frame) {
    const radius = Math.max(frame.radius, .01), c = frame.center;
    if (frame.from) {
      const length = Math.hypot(...frame.from) || 1, d = radius * PART_DISTANCE / length;
      return {center: c, position: [c[0] + frame.from[0] * d, c[1] + frame.from[1] * d, c[2] + frame.from[2] * d]};
    }
    return {center: c, position: [c[0] + radius * 1.5, c[1] - radius * 2.6, c[2] + radius * 1.3]};
  }
  const {center, distance} = frameBox(min, max, STILL_FROM, fov, aspect), length = Math.hypot(...STILL_FROM);
  return {center, position: [center[0] + STILL_FROM[0] / length * distance, center[1] + STILL_FROM[1] / length * distance, center[2] + STILL_FROM[2] / length * distance]};
}
