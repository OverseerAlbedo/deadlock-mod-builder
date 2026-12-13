import type { InspectionReport } from '../build/models';
import { nodesNeedingChoice, unusedSourceMeshes } from '../build/MeshMapping';
import type { Project } from '../models';
import type { PreviewScene } from '../preview/packet';

/** Your meshes the game does not show with this mapping (no render node uses them), for Physics &
 * preview to leave out (`withoutMeshes`): none while a render node still needs a choice (the mapping
 * is not finished, so leaving out every mesh not yet placed could empty the view), none when that
 * would leave no mesh at all, and none without a model report. */
export function meshesLeftOut(scene: PreviewScene | null, report: InspectionReport | null, saved: Record<string, string | string[]>): string[] {
  if (!scene || !report || nodesNeedingChoice(report, saved).length) return [];
  const left = unusedSourceMeshes(report, saved);
  if (!left.length) return [];
  const out = new Set(left);
  return scene.metadata.meshes.some(mesh => !out.has(mesh.source_name)) ? left : [];
}

/** Your meshes a render node shows (`shown`, Mesh mapping's "yours") that the game draws as a plain
 * shell: every part of the mesh in your model's preview has no UV map, and its generated material no
 * base-color image (a material kept as its source is left alone). Often a helper mesh, such as a
 * shadow or outline shell, that is better switched off. Only a note: nothing is changed. */
export function plainShells(scene: PreviewScene | null, materials: Project['materials'], shown: readonly string[]): string[] {
  if (!scene) return [];
  const parts = new Map<string, PreviewScene['metadata']['meshes']>();
  for (const mesh of scene.metadata.meshes) parts.set(mesh.source_name, [...parts.get(mesh.source_name) ?? [], mesh]);
  return shown.filter(name => {
    const list = parts.get(name);
    return Boolean(list?.length) && list!.every(part => {
      const material = materials[part.material];
      return !part.uvs && material?.mode !== 'keep' && !material?.textures?.color;
    });
  });
}
