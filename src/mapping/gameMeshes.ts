import type { InspectionReport } from '../build/models';
import { nodesNeedingChoice, unusedSourceMeshes } from '../build/MeshMapping';
import type { Project } from '../models';
import type { PreviewScene } from '../preview/packet';

/** Your meshes the game does not show with this mapping (no render node uses them), for Physics &
 * preview to leave out (`withoutMeshes`): none while a render node still needs a choice (the mapping
 * is not finished, so leaving out every mesh not yet placed could empty the view), none when that
 * would leave no mesh at all, and none without a model report. */
export function meshesLeftOut(scene: PreviewScene | null, report: InspectionReport | null, saved: Record<string, string | string[]>, strategy?: string): string[] {
  if (!scene || !report || nodesNeedingChoice(report, saved).length) return [];
  const left = unusedSourceMeshes(report, saved, strategy);
  if (!left.length) return [];
  const out = new Set(left);
  return scene.metadata.meshes.some(mesh => !out.has(mesh.source_name)) ? left : [];
}

/** Whether a material is drawn without a picture of its own (one kept as its source is left alone). */
const bare = (material: Project['materials'][string] | undefined) => material?.mode !== 'keep' && !material?.textures?.color;
/** The vertex streams that hold a UV map, by the names the preview reads. */
const UV_STREAMS = ['texcoord$0', 'textureCoordinates'];

/** The meshes of `plainShells` from the model report alone: it lists each mesh's vertex
 * streams and the materials its faces use. `shells` have neither a UV map nor an image. A report from an earlier version has no materials
 * per mesh, only those of the separate parts: there `unmapped` have no UV map, and the report does not say which of the
 * model's materials they use (a mesh in one piece, while some materials have an image and some have none). */
export function reportedShells(report: InspectionReport, materials: Project['materials'], shown: readonly string[]): {shells: string[]; unmapped: string[]} {
  const used = report.dmx.materials ?? [];
  const without = new Set(report.dmx.meshes.filter(mesh => mesh.vertex_attributes && !UV_STREAMS.some(name => mesh.vertex_attributes.includes(name))).map(mesh => mesh.name));
  const drawn = new Map(report.dmx.meshes.map(mesh => [mesh.name, mesh.materials]));
  const streams = new Map(report.dmx.meshes.map(mesh => [mesh.name, mesh.vertex_attributes?.length ?? 0]));
  const shells: string[] = [], unmapped: string[] = [];
  for (const name of shown) {
    if (!without.has(name)) continue;
    const known = drawn.get(name);
    if (known) {
      // Not one stream listed: the report could not read them, so it cannot say that the UV map is missing.
      if (streams.get(name)! > 0 && known.length > 0 && known.every(material => bare(materials[material]))) shells.push(name);
      continue;
    }
    const own = (report.own_parts?.[name] ?? []).flatMap(part => part.materials);
    const list = own.length ? own : used;
    if (list.length > 0 && list.every(material => bare(materials[material]))) shells.push(name);
    else if (!own.length && list.some(material => bare(materials[material]))) unmapped.push(name);
  }
  return {shells, unmapped};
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
    return Boolean(list?.length) && list!.every(part => !part.uvs && bare(materials[part.material]));
  });
}

/** The plain shells among your meshes, by one rule with and without the preview (`scene`): a mesh whose materials the
 * report names is judged by the report alone. The preview can tell it differently, since it also draws the separate parts
 * that are switched off and leaves out what the model hides. It is asked only for the meshes of a report from an earlier
 * version, which does not name their materials. */
export function shellsOf(report: InspectionReport, scene: PreviewScene | null, materials: Project['materials'], shown: readonly string[]): {shells: string[]; unmapped: string[]} {
  const reported = reportedShells(report, materials, shown);
  if (!scene) return reported;
  const told = new Set(report.dmx.meshes.filter(mesh => mesh.materials).map(mesh => mesh.name));
  const drawn = plainShells(scene, materials, shown.filter(name => !told.has(name)));
  return {shells: shown.filter(name => told.has(name) ? reported.shells.includes(name) : drawn.includes(name)), unmapped: []};
}
