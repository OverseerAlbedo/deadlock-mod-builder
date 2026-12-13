// i18n-area: prepare
import { m } from '../i18n';
/** Names of the Prepare model page's tabs and buttons that messages mention, in one place so a
 * rename is one edit here. The tab bar and the buttons use these labels; the Rust copies in
 * `deadlock-preparation/src/page_names.rs` must stay equal (its `tests/page_names.rs` reads this file).
 * The values stay English (Rust messages quote them); they are translated where they are drawn. */
export const TAB_NAMES={roles:m('Body roles'),physics:m('Moving parts'),mapping:m('Joint matches'),weapon:m('Gun'),shapes:m('Shape keys'),review:m('Fit & review')} as const;
/** The app's step names that messages mention (the sidebar and the page title use them too). */
export const STEP_NAMES={appearance:m('Appearance & weapons'),meshMapping:m('Mesh mapping')} as const;
/** Fit & review: the Feet group and its Feet on the floor cards, which the feet note names. */
export const FIT_NAMES={feet:m('Feet'),feetOnTheFloor:m('Feet on the floor')} as const;
export const BUTTON_NAMES={
  /** Joint matches tab: suggestions again from the current body roles. */
  refreshMatches:m('Refresh suggestions using my roles'),
  /** Moving parts tab: keep only the saved groups that are still detected. */
  useDetectedGroups:m('Use the detected groups'),
  /** Moving parts tab: the switch that keeps the hair, cloth and tail bones of the model's own rig. */
  keepPhysicsBones:m('Keep existing physics bones (rig only)'),
  /** Model file & orientation (open before a check, a top-bar menu after it): inspect the model file again. */
  loadAndCheck:m('Load and check only'),
  /** Check results: the one-click fix of stale body-following matches (the same refresh). */
  refreshTheMatches:m('Refresh the matches'),
  /** Prepared output: open the converted model in the 3D view. */
  showResult:m('Show the result in the 3D view'),
  /** The action bar before a preparation: check the choices, and prepare. */
  checkForProblems:m('Check for problems'),
  prepareModel:m('Prepare model'),
  /** Fit & review after a preparation: prepare again with the current choices. */
  prepareAgain:m('Prepare model again'),
} as const;
