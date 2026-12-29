// The camera of the gun-fit view while the drag handles are shown (the gun panel's view; the separate
// gun project's view keeps its own camera).
import { Box3, Vector3 } from 'three';

type Vec3 = [number, number, number];
const unit = (v: Vec3): Vec3 => { const length = Math.hypot(...v) || 1; return [v[0] / length, v[1] / length, v[2] / length]; };

/** Angled, with the handles: from the gun's side, a little in front of it and above it, so that none of
 * its three move arrows (forward, up, right, as shown) is seen much shorter than the others and the
 * gun lies long across the view; `mirror`: from the other side (the left hand's gun, from outside). */
export function gunAngle(forward: Vec3, up: Vec3, right: Vec3, mirror = false): Vec3 {
  const side = mirror ? -1 : 1;
  return unit([0, 1, 2].map(i => forward[i] * .7 + right[i] * side + up[i] * .7) as Vec3);
}

/** How much of the view the gun takes with Show = Gun and the handles: room for a margin. */
export const GUN_SHARE = .9;

/** The camera's right and up on the screen when it looks along -`from` with `up` up. */
function screenAxes(from: Vec3, up: Vec3) {
  const back = new Vector3(...from).normalize();
  const right = new Vector3(...up).cross(back).normalize();
  if (right.lengthSq() < 1e-9) right.set(1, 0, 0);
  return { back, right, up: back.clone().cross(right).normalize() };
}

function corners(shape: Box3 | Vector3[]): Vector3[] {
  if (!(shape instanceof Box3)) return shape;
  const list: Vector3[] = [];
  for (const x of [shape.min.x, shape.max.x]) for (const y of [shape.min.y, shape.max.y]) for (const z of [shape.min.z, shape.max.z]) list.push(new Vector3(x, y, z));
  return list;
}

/** How far from `center` (by default the middle of their box) the camera stands, looking along -`from`
 * with `up` up, so that the points, or a box's corners, as the camera sees them (nearer ones larger)
 * take `share` of the view's width or height, whichever is reached first. `fov`: the vertical field of
 * view in degrees; `aspect`: width / height. */
export function fitDistance(shape: Box3 | Vector3[], from: Vec3, up: Vec3, fov: number, aspect: number, share = .9, center?: Vector3): number {
  const axes = screenAxes(from, up), points = corners(shape);
  const middle = center ?? new Box3().setFromPoints(points).getCenter(new Vector3());
  const tanV = Math.tan(fov * Math.PI / 360), tanH = tanV * Math.max(aspect, .01);
  let distance = 1e-4;
  for (const point of points) {
    const p = point.clone().sub(middle), near = p.dot(axes.back);
    distance = Math.max(distance, Math.abs(p.dot(axes.right)) / (share * tanH) + near, Math.abs(p.dot(axes.up)) / (share * tanV) + near);
  }
  return distance;
}

/** Where the camera looks and how far it stands to frame `points` closely from `from`: the middle of
 * what it sees (not of their box, whose empty corners would put them off centre) and the distance at
 * which they take `share` of the view. */
export function gunFrame(points: Vector3[], from: Vec3, up: Vec3, fov: number, aspect: number, share = GUN_SHARE) {
  const axes = screenAxes(from, up);
  let center = points.reduce((sum, point) => sum.add(point), new Vector3()).divideScalar(Math.max(points.length, 1));
  // Seen from about where the camera will stand, the middle of the points' extent on the screen.
  for (let round = 0; round < 4; round++) {
    const distance = fitDistance(points, from, up, fov, aspect, share, center);
    const eye = center.clone().addScaledVector(axes.back, distance);
    let left = Infinity, right = -Infinity, low = Infinity, high = -Infinity;
    for (const point of points) {
      const p = point.clone().sub(eye), depth = Math.max(-p.dot(axes.back), 1e-6);
      const x = p.dot(axes.right) / depth, y = p.dot(axes.up) / depth;
      left = Math.min(left, x); right = Math.max(right, x); low = Math.min(low, y); high = Math.max(high, y);
    }
    center = center.clone().addScaledVector(axes.right, (left + right) / 2 * distance).addScaledVector(axes.up, (low + high) / 2 * distance);
  }
  return { center, distance: fitDistance(points, from, up, fov, aspect, share, center) };
}

/** The handles' arrows, as a share of your gun's own length. */
export const GUN_ARROW = .3;

/** How long a geometry's points reach along `axis` (a unit direction): a gun's own length. */
export function lengthAlong(positions: ArrayLike<number>, axis: Vec3): number {
  let low = Infinity, high = -Infinity;
  for (let i = 0; i + 2 < positions.length; i += 3) { const d = positions[i] * axis[0] + positions[i + 1] * axis[1] + positions[i + 2] * axis[2]; low = Math.min(low, d); high = Math.max(high, d); }
  return high > low ? high - low : 0;
}

/** Up to `most` of a geometry's points (every so many), moved by `shift`: what the gun view frames. */
export function samplePoints(positions: ArrayLike<number>, shift: Vec3 = [0, 0, 0], most = 4000): Vector3[] {
  const count = Math.floor(positions.length / 3), step = Math.max(1, Math.ceil(count / most)), list: Vector3[] = [];
  for (let i = 0; i < count; i += step) list.push(new Vector3(positions[i * 3] + shift[0], positions[i * 3 + 1] + shift[1], positions[i * 3 + 2] + shift[2]));
  return list;
}

/** Where the camera looks and how far it stands when it turns around your gun: the middle of the gun
 * as the camera sees it (`pivot`, its points), far enough that all of `points` (the gun and its arrows)
 * take at most `share` of the view around that middle. */
export function gunFrameAround(points: Vector3[], pivot: Vector3[], from: Vec3, up: Vec3, fov: number, aspect: number, share = GUN_SHARE) {
  const axes = screenAxes(from, up), middle = pivot.length ? pivot : points;
  let center = gunFrame(middle, from, up, fov, aspect, share).center, distance = fitDistance(points, from, up, fov, aspect, share, center);
  // Seen from where the camera stands, the middle of the gun's extent on the screen.
  for (let round = 0; round < 6; round++) {
    const eye = center.clone().addScaledVector(axes.back, distance);
    let left = Infinity, right = -Infinity, low = Infinity, high = -Infinity;
    for (const point of middle) {
      const p = point.clone().sub(eye), depth = Math.max(-p.dot(axes.back), 1e-6);
      const x = p.dot(axes.right) / depth, y = p.dot(axes.up) / depth;
      left = Math.min(left, x); right = Math.max(right, x); low = Math.min(low, y); high = Math.max(high, y);
    }
    center = center.clone().addScaledVector(axes.right, (left + right) / 2 * distance).addScaledVector(axes.up, (low + high) / 2 * distance);
    distance = fitDistance(points, from, up, fov, aspect, share, center);
  }
  return { center, distance };
}

/** What the close view of a gun frames: your gun (where it is drawn now), the see-through original and the arrows, all
 * whole in the view (`points`), around your gun (`pivot`), which the camera turns around. Positions as geometries hold them. */
export function closeFrame(guns: { gun: ArrayLike<number>; shift: Vec3; original: ArrayLike<number> }[], arrows: Vector3[]) {
  const pivot = guns.flatMap(({ gun, shift }) => samplePoints(gun, shift));
  return { pivot, points: [...pivot, ...guns.flatMap(({ original }) => samplePoints(original)), ...arrows] };
}

/** The arrows' tips as framed: past the tips by this share of their length, the room their tags take. */
export const TAG_ROOM = .4;

/** How many times longer the handles' arrows are drawn so that the shortest one that can be dragged
 * is `floor` pixels on the screen (1: long enough already). `perInch`: pixels of an inch along each
 * arrow at the grip; `length`: the arrows' length in inches. An arrow seen nearly end-on (under a
 * quarter of the longest) is left out: it stays too short to be dragged. */
export function arrowScale(perInch: number[], length: number, floor: number): number {
  const seen = perInch.map(rate => rate * length), longest = Math.max(0, ...seen);
  const draggable = seen.filter(value => value > 0 && value >= longest * .25);
  const shortest = draggable.length ? Math.min(...draggable) : 0;
  return shortest > 0 && shortest < floor ? Math.min(floor / shortest, 100) : 1;
}
