import { usedPropFiles } from './components/Equipment';
import { textureGone } from './components/MaterialEditor';
import { isFileGone, useGoneFiles } from './extras/goneFiles';
import { gunUnusable } from './gunFile';
import type { Project } from './models';

/** The gun file that preparing the model reads. */
const gunFile = (project: Project) => { const gun = project.preparation_source ? project.preparation_options.weapon_source : undefined; return typeof gun === 'string' ? gun : ''; };
const garmentFile = (project: Project) => project.customization.clothing?.enabled ? project.customization.clothing.source : '';
/** The steps that say of a file of the project that it is not found, or of the gun file that it cannot be used: they are not done, whichever page is open. */
export function useGoneSteps(project: Project | undefined): { prepare: boolean; appearance: boolean; physics: boolean } {
  const materials = Object.values(project?.materials ?? {});
  useGoneFiles(project ? [gunFile(project), garmentFile(project), ...usedPropFiles(project), ...materials.flatMap(material => Object.values(material.textures ?? {}))] : []);
  return {
    prepare: Boolean(project && (isFileGone(gunFile(project)) || gunUnusable(gunFile(project), project.preparation_source))),
    appearance: Boolean(project && (materials.some(textureGone) || usedPropFiles(project).some(isFileGone))),
    physics: Boolean(project && isFileGone(garmentFile(project))),
  };
}
