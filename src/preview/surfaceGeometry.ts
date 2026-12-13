import { BufferAttribute, BufferGeometry } from 'three';
import { floatBuffer, indexBuffer, type PreviewMesh, type PreviewScene } from './packet';

/** The still view's geometry of one prepared mesh: positions, normals, UVs (when present) and the index.
 * The packet's vertex colours are left out on purpose: a model often keeps a shader mask in them, and the
 * materials the app generates do not use them, so multiplying them in would draw colours the game never shows. */
export function surfaceGeometry(scene: PreviewScene, mesh: PreviewMesh): BufferGeometry {
  const geometry = new BufferGeometry();
  geometry.setAttribute('position', new BufferAttribute(floatBuffer(scene, mesh.positions), 3));
  geometry.setAttribute('normal', new BufferAttribute(floatBuffer(scene, mesh.normals), 3));
  if (mesh.uvs) geometry.setAttribute('uv', new BufferAttribute(floatBuffer(scene, mesh.uvs), 2));
  geometry.setIndex(new BufferAttribute(indexBuffer(scene, mesh.indices), 1));
  geometry.computeBoundingSphere();
  return geometry;
}
