// i18n-area: motion
// Framing for the clip player's free view: the box the shown clip reaches (from the frames the
// player has, not the rest pose), and the camera distance that keeps that box inside the picture.
import { Vector3, type PerspectiveCamera } from 'three';
import { floatBuffer, type PreviewScene } from '../preview/packet';
import type { ClipPacket } from './motionTypes';

export interface Box { min: [number, number, number]; max: [number, number, number] }

/** The points that stand for the character: up to `limit` vertices, each with its strongest bone. */
export interface FigurePoints { at: Float32Array; bone: Int32Array }

/** At most this many vertices and frames are looked at (enough for the outline of a clip). */
const POINTS = 3000, FRAMES = 64;

/** A spread of the scene's vertices with the bone that moves each most (by bone name in `bones`). */
export function figurePoints(scene: PreviewScene, bones: readonly string[], limit = POINTS): FigurePoints {
  const index = new Map(bones.map((name, i) => [name, i]));
  const total = scene.metadata.meshes.reduce((n, mesh) => n + mesh.vertex_count, 0);
  const step = Math.max(1, Math.ceil(total / limit));
  const at: number[] = [], bone: number[] = [];
  let seen = 0;
  for (const mesh of scene.metadata.meshes) {
    const positions = floatBuffer(scene, mesh.positions);
    const skin = mesh.skin ? floatBuffer(scene, mesh.skin.data) : null;
    const palette = mesh.skin ? mesh.skin.joint_names.map(name => index.get(name) ?? -1) : [];
    const n = mesh.skin?.influences ?? 0;
    for (let v = 0; v < mesh.vertex_count; v++, seen++) {
      if (seen % step) continue;
      let best = -1, weight = 0;
      if (skin) for (let k = 0; k < n; k++) {
        const o = (v * n + k) * 2;
        if (skin[o + 1] > weight) { weight = skin[o + 1]; best = palette[Math.round(skin[o])] ?? -1; }
      }
      at.push(positions[v * 3], positions[v * 3 + 1], positions[v * 3 + 2]);
      bone.push(best);
    }
  }
  return { at: Float32Array.from(at), bone: Int32Array.from(bone) };
}

/** The box the points reach over the packet's stored frames (rest-to-pose skins, row-major 3 x 4). */
export function clipBox(points: FigurePoints, packet: ClipPacket, fallback: Box): Box {
  const clip = packet.header.clips[0], stride = packet.header.bones.length * 12, d = packet.data;
  const count = points.bone.length;
  if (!clip || !count || clip.frames < 1) return fallback;
  const min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity];
  const frames = Math.min(clip.frames, FRAMES);
  for (let f = 0; f < frames; f++) {
    const frame = frames > 1 ? Math.round(f * (clip.frames - 1) / (frames - 1)) : 0;
    const base = clip.offset + frame * stride;
    for (let p = 0; p < count; p++) {
      const x = points.at[p * 3], y = points.at[p * 3 + 1], z = points.at[p * 3 + 2], b = points.bone[p];
      let wx = x, wy = y, wz = z;
      if (b >= 0) {
        const o = base + b * 12;
        wx = d[o] * x + d[o + 1] * y + d[o + 2] * z + d[o + 3];
        wy = d[o + 4] * x + d[o + 5] * y + d[o + 6] * z + d[o + 7];
        wz = d[o + 8] * x + d[o + 9] * y + d[o + 10] * z + d[o + 11];
      }
      if (!Number.isFinite(wx + wy + wz)) continue;
      if (wx < min[0]) min[0] = wx; if (wx > max[0]) max[0] = wx;
      if (wy < min[1]) min[1] = wy; if (wy > max[1]) max[1] = wy;
      if (wz < min[2]) min[2] = wz; if (wz > max[2]) max[2] = wz;
    }
  }
  if (!Number.isFinite(min[0])) return fallback;
  return { min: min as Box['min'], max: max as Box['max'] };
}

/** The union of two boxes (the clip and the game's clip shown beside it). */
export function unionBox(a: Box, b: Box | null): Box {
  if (!b) return a;
  return { min: [0, 1, 2].map(i => Math.min(a.min[i], b.min[i])) as Box['min'], max: [0, 1, 2].map(i => Math.max(a.max[i], b.max[i])) as Box['max'] };
}

/** Where the free view looks from (the side the player has always used), as a direction. */
export const VIEW_DIRECTION = new Vector3(1.7, -2.2, .4).normalize();

/** Puts `camera` on `VIEW_DIRECTION` from the box's middle, at the distance that keeps every corner
 * of the box inside the picture of this aspect, with `margin` (0.1 = a tenth of the picture) left
 * around it. Returns the point it looks at. */
export function frameBox(camera: PerspectiveCamera, box: Box, aspect: number, margin = .1): Vector3 {
  const center = new Vector3(...box.min).add(new Vector3(...box.max)).multiplyScalar(.5);
  const forward = VIEW_DIRECTION.clone().negate();
  const right = new Vector3().crossVectors(forward, new Vector3(0, 0, 1)).normalize();
  const up = new Vector3().crossVectors(right, forward).normalize();
  const tanV = Math.tan((camera.fov * Math.PI / 180) / 2) * (1 - margin);
  const tanH = tanV * Math.max(aspect, .01);
  let distance = .01;
  for (let c = 0; c < 8; c++) {
    const p = new Vector3(c & 1 ? box.max[0] : box.min[0], c & 2 ? box.max[1] : box.min[1], c & 4 ? box.max[2] : box.min[2]).sub(center);
    const depth = p.dot(forward);
    distance = Math.max(distance, depth + Math.abs(p.dot(up)) / tanV, depth + Math.abs(p.dot(right)) / tanH);
  }
  const size = new Vector3(...box.max).distanceTo(new Vector3(...box.min));
  camera.up.set(0, 0, 1);
  camera.aspect = aspect;
  camera.position.copy(center).addScaledVector(VIEW_DIRECTION, distance);
  camera.near = Math.max(size, .01) / 1000;
  camera.far = (distance + size) * 100;
  camera.lookAt(center);
  camera.updateProjectionMatrix();
  camera.updateMatrixWorld();
  return center;
}
