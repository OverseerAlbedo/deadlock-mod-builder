import type { Project } from '../models';
import type { PreparationAnalysis } from './models';

/** The expression a preparation bakes (Prepare model → Shape keys → Choose an expression), as the
 * backend reads it (`provenance::customization_selection`): the face's weights while the project's
 * customization and the face are both on, else null. */
export function expressionOf(project:Project):Record<string,number>|null{
  const face=project.customization.face;
  return project.customization.enabled===true&&face?.enabled===true?face.weights??{}:null;
}

/** A shape key an expression can be made of: `name` is stored in the weights, `label` is shown. */
export interface OfferedKey {name:string;label:string}

/** The shape keys the expression sliders offer: the model file's own keys (an analysis saved
 * before the mark offers every listed key). Labelled by the key alone when all are on one mesh. */
export function offeredKeys(analysis:PreparationAnalysis):OfferedKey[]{
  const keys=(analysis.analysis.morphs??[]).filter(morph=>morph.own!==false);
  const oneMesh=new Set(keys.map(morph=>morph.mesh)).size<=1;
  return keys.map(morph=>({name:morph.name,label:oneMesh?morph.shape:morph.name}));
}
