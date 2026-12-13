// i18n-area: build
/** Notes of Analyze project's checks under Build & install → Analysis details, as `deadlock-pipeline` `inspect.rs`
 * and `deadlock-dmx` `limits.rs` write them (the custom skeleton, the hero's own cloth, the animation graph, the
 * detail levels and what the vertex count counts), shown in the interface language where they are drawn. Display
 * only: the report and Copy for support keep the English. */
import { m } from '../i18n';
import { backendTexts } from '../i18n/backendText';

export const ANALYSIS_NOTES = [
  m('Custom skeleton: {count} weighted or ancestor bones require source and compiled binding checks; motion needs an in-game check.'),
  m('Original runtime cloth is present; source ModelDoc alone does not retain its compiled simulation.'),
  m('AG2 is compiled by the Community SDK (Reduced CSDK 13), which also compiles the materials. Original graph identifiers are verified after compilation.'),
  m('AG2 uses the selected native model toolset. Original graph identifiers are verified after compilation; CSDK compiles materials.'),
  // One for each way of the detail levels (`lod_warning`).
  m('Reusing full-detail geometry at lower LODs increases rendering cost.'),
  m('Choose a LOD strategy before building.'),
  m('Single LOD retains full detail at all distances; no simplification is performed.'),
  m('Original lower LODs may restore original appearance at a distance.'),
  m('Disabled lower LOD meshes may disappear at a distance.'),
  m('Check every custom LOD mapping for appearance and performance.'),
  m("DMX source positions; indexed entries are a conservative seam warning, not Valve's compiled count"),
];
/** An analysis note in the interface language (a note that matches none comes back as it came). */
export const analysisNote = backendTexts(ANALYSIS_NOTES);
