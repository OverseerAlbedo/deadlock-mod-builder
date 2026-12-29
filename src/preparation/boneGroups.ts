// i18n-area: prepare
import { m } from '../i18n';
import { backendTexts } from '../i18n/backendText';

/** The groups of bones on Joint matches, as `automap.rs` and `following.rs` name them. A group's English name is its
 * filter value; only what is shown is translated. */
export const BONE_GROUPS = [
  m('Extra deformation bones'),
  m('Other bones'),
  m('Hair'),
  m('Clothing'),
  m('Face'),
  m('Body'),
  m('Left hand'),
  m('Right hand'),
  m('Left hand / extras'),
  m('Right hand / extras'),
  m('Head / secondary bones'),
  m('Neck / secondary bones'),
  m('Pelvis / secondary bones'),
  m('Spine / secondary bones'),
  m('Chest / secondary bones'),
  m('Left upper arm / secondary bones'),
  m('Right upper arm / secondary bones'),
  m('Left forearm / secondary bones'),
  m('Right forearm / secondary bones'),
  m('Left thigh / secondary bones'),
  m('Right thigh / secondary bones'),
  m('Left shin / secondary bones'),
  m('Right shin / secondary bones'),
  m('Left foot / secondary bones'),
  m('Right foot / secondary bones'),
  m('Other / secondary bones'),
  m('Body helpers'),
  m('Static face → {target}'),
  m('Hair → {target}'),
  m('Clothing → {target}'),
  m('Face → {target}'),
  m('Secondary bones → {target}'),
  m('Unattached bones → {target}'),
];
/** A group's name in the interface language (one that is not known comes back as it came). */
export const boneGroupName = backendTexts(BONE_GROUPS);
