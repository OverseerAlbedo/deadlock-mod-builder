/** What the Appearance page's 3D view needs from the preview packet: where each material sits
 * (label anchors) and where the head is (the Face view). Computed once per packet. */
import { floatBuffer, type PreviewScene } from '../preview/packet';
import type { ViewFrame } from '../preview/Viewport';

/** The middle of each material's vertices (at most `samples` per material read), in model space. */
export function materialCenters(scene: PreviewScene, samples = 4000): Map<string, [number, number, number]> {
  const sums = new Map<string, [number, number, number, number]>();
  for (const mesh of scene.metadata.meshes) {
    if (!mesh.vertex_count) continue;
    const positions = floatBuffer(scene, mesh.positions);
    const step = Math.max(1, Math.floor(mesh.vertex_count / samples));
    const sum = sums.get(mesh.material) ?? [0, 0, 0, 0];
    for (let i = 0; i < mesh.vertex_count; i += step) { sum[0] += positions[i * 3]; sum[1] += positions[i * 3 + 1]; sum[2] += positions[i * 3 + 2]; sum[3]++; }
    sums.set(mesh.material, sum);
  }
  return new Map([...sums].filter(([, sum]) => sum[3] > 0).map(([material, [x, y, z, n]]) => [material, [x / n, y / n, z / n]]));
}

/** The head bone: a bone named "head" (any case, with a prefix or side word around it), the first
 * such bone that is not an end or helper bone. */
export function headBone(scene: PreviewScene) {
  const bones = scene.metadata.bones;
  const exact = bones.find(bone => /^(.*[_.: ])?head$/i.test(bone.name));
  return exact ?? bones.find(bone => /head/i.test(bone.name) && !/(end|top|tip|nub|helper|twist)/i.test(bone.name)) ?? null;
}

/** Where the Face view looks from: the model's front (+X in the game's model space, Z up), a little
 * turned to its side, slightly from above. */
export const FACE_FROM: [number, number, number] = [1, -.25, .12];

/** The top of the head: the highest vertex above the head bone within `reach` of it sideways (at most
 * `samples` vertices read per mesh); null when no vertex lies there. */
export function headTop(scene: PreviewScene, head: [number, number, number], reach: number, samples = 20000): number | null {
  let top: number | null = null;
  for (const mesh of scene.metadata.meshes) {
    if (!mesh.vertex_count) continue;
    const positions = floatBuffer(scene, mesh.positions);
    const step = Math.max(1, Math.floor(mesh.vertex_count / samples));
    for (let i = 0; i < mesh.vertex_count; i += step) {
      const z = positions[i * 3 + 2];
      if (z <= head[2] || Math.hypot(positions[i * 3] - head[0], positions[i * 3 + 1] - head[1]) > reach) continue;
      if (top === null || z > top) top = z;
    }
  }
  return top;
}

/** The camera frame of the Face view, looked at from the front (`from`). With the model's vertices: the
 * head from just under the head bone (the chin) to the top of the hair, in the middle of the view and
 * filling most of it. Without them: around the head bone, sized from the model's height. Null without a
 * head bone (the page then offers only the whole model). */
export function faceFrame(scene: PreviewScene): ViewFrame | null {
  const head = headBone(scene);
  if (!head) return null;
  const {min, max} = scene.metadata.bounds;
  const height = Math.max(max[2] - min[2], .01);
  const top = headTop(scene, head.position, height * .12);
  if (top !== null && top - head.position[2] > height * .02) {
    const chin = head.position[2] - height * .02, band = top - chin;
    return {center: [head.position[0], head.position[1], (chin + top) / 2], radius: band * .53, from: FACE_FROM};
  }
  return {center: [head.position[0], head.position[1], head.position[2] + height * .06], radius: height * .1, from: FACE_FROM};
}
