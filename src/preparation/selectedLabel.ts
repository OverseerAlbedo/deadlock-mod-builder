/** Where the label of the selected bone stands in the Joint check view (pure, for `SelectedLabelTracker`): on the outer
 * side of its joint, away from the body's middle line, clear of the part of the model the bone lights, inside the view. */
import { Box3, SkinnedMesh, Vector3, type Bone, type Object3D } from 'three';
import { boneWeights, skinStreams } from './boneHighlight';

export interface At { x: number; y: number }
export interface Corner { left: number; top: number }
/** Kept clear between the label and the lit part, and between the label and the view's edge (px). */
const CLEAR = 8, EDGE = 4;

/** The outline round some points, as a convex polygon. */
export function outline(points: At[]): At[] {
  const sorted = [...points].sort((a, b) => a.x - b.x || a.y - b.y);
  const half = (from: At[]) => {
    const out: At[] = [];
    for (const p of from) {
      while (out.length > 1) { const a = out[out.length - 2], b = out[out.length - 1]; if ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) > 0) break; out.pop(); }
      out.push(p);
    }
    return out.slice(0, -1);
  };
  return sorted.length < 3 ? sorted : [...half(sorted), ...half(sorted.reverse())];
}
/** Whether a label (its box grown by `CLEAR`) touches a convex outline. */
export function covers(at: Corner, [w, h]: [number, number], shape: At[]): boolean {
  const box = [{x: at.left - CLEAR, y: at.top - CLEAR}, {x: at.left + w + CLEAR, y: at.top - CLEAR}, {x: at.left + w + CLEAR, y: at.top + h + CLEAR}, {x: at.left - CLEAR, y: at.top + h + CLEAR}];
  const axes = [{x: 1, y: 0}, {x: 0, y: 1}, ...shape.map((p, i) => { const q = shape[(i + 1) % shape.length]; return {x: p.y - q.y, y: q.x - p.x}; }).filter(axis => axis.x || axis.y)];
  // Two convex shapes are apart when some side's direction separates them.
  return shape.length > 0 && axes.every(axis => {
    const span = (points: At[]) => { const along = points.map(p => p.x * axis.x + p.y * axis.y); return [Math.min(...along), Math.max(...along)]; };
    const [a, b] = [span(box), span(shape)];
    return a[0] < b[1] && b[0] < a[1];
  });
}
/** Which side of the body a joint is on (1 = the view's right), and whether it is on the middle line, where the side it
 * was on before stays (the right one at first). */
export function outerSide(joint: number, middle: number, height: number, before?: 1 | -1): {side: 1 | -1; central: boolean} {
  const off = joint - middle, central = Math.abs(off) < height * .02;
  return {side: central ? before ?? 1 : off > 0 ? 1 : -1, central};
}
/** The label's place. Level with the joint where that is clear of the lit part (`shape`); else past the part's outer
 * edge, over it or under it, whichever is nearest to the joint. A joint on the middle line (the head) has its label past
 * the outer edge where it fits. */
export function selectedPlace(joint: At, shape: At[], side: 1 | -1, central: boolean, size: [number, number], view: [number, number]): Corner {
  const [w, h] = size, [width, height] = view;
  const most = {left: Math.max(EDGE, width - w - EDGE), top: Math.max(EDGE, height - h - EDGE)};
  const inside = (at: Corner) => ({left: Math.min(most.left, Math.max(EDGE, at.left)), top: Math.min(most.top, Math.max(EDGE, at.top))});
  /** Steps from a place in one direction until it is clear of the part; null where the view ends first. */
  const clear = (from: Corner, dx: number, dy: number): Corner | null => {
    for (let at = from; ; at = {left: at.left + dx, top: at.top + dy}) {
      const kept = inside(at);
      if (kept.left !== at.left || kept.top !== at.top) return null;
      if (!covers(at, size, shape)) return at;
    }
  };
  const beside = inside({left: side > 0 ? joint.x + 12 : joint.x - 12 - w, top: joint.y - h / 2});
    const past = clear(beside, 2 * side, 0), over = clear(beside, 0, -2), under = clear(beside, 0, 2);
  if (central) return past ?? over ?? under ?? beside;
  const away = (at: Corner) => Math.hypot(Math.max(at.left - joint.x, 0, joint.x - at.left - w), Math.max(at.top - joint.y, 0, joint.y - at.top - h));
  return [past, over, under].filter(at => at !== null).sort((a, b) => away(a) - away(b))[0] ?? beside;
}

/** The corners, in the bone's own space, of the box round the vertices it moves (from half their weight on; none for a
 * bone that moves nothing): with the bone's matrix they follow the part as it is posed. */
export function movedCorners(scene: Object3D, bone: Bone | undefined): Vector3[] {
  const box = new Box3(), at = new Vector3();
  if (bone) scene.traverse(object => {
    if (!(object instanceof SkinnedMesh)) return;
    const joint = object.skeleton.bones.indexOf(bone);
    if (joint < 0) return;
    const position = object.geometry.getAttribute('position'), weights = new Float32Array(position.count);
    boneWeights(skinStreams(object.geometry), position.count, joint, weights);
    weights.forEach((weight, i) => { if (weight >= .5) box.expandByPoint(at.fromBufferAttribute(position, i).applyMatrix4(object.bindMatrix).applyMatrix4(object.skeleton.boneInverses[joint])); });
  });
  if (box.isEmpty()) return [];
  const {min, max} = box;
  return [min.x, max.x].flatMap(x => [min.y, max.y].flatMap(y => [min.z, max.z].map(z => new Vector3(x, y, z))));
}
