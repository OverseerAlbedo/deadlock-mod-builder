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
/** The model in use was made with other choices: the bar at the foot, the card before the preparation is opened and
 * Prepared output (title and text; `earlier` is Prepared output's). */
export const CHOICES_CHANGED={
  title:m('Your choices changed since this model was prepared'),
  text:m('{prepare} makes it again with your choices and uses it.'),
  earlier:m('This model was made with your earlier choices.'),
  /** The last conversion, after the gun was moved, turned or resized: said on its card. */
  gun:m('Made before you adjusted the gun.'),
  gunText:m('{prepare} makes it again with the gun as it is.'),
} as const;
/** The model in use cannot be used as it is for another reason (`choicesChanged.ts` gives it): title and what the main
 * button does. */
export const PREPARE_AGAIN={
  title:m('This model has to be prepared again'),
  read:m('{prepare} reads your model file again, prepares it with your choices and uses it.'),
  noModel:m('Your model file is not where it was. Choose it again and the app prepares it.'),
  unknownModel:m('Choose your model file and the app prepares it.'),
  noGun:m('Your gun file is not where it was. Choose it again first.'),
  /** The file is there, and is of a kind the app reads no model from. */
  badModel:m('Your model file is of a kind that cannot be used. Choose another one and the app prepares it.'),
  badGun:m('Your gun file is of a kind that cannot be used. Choose another one, or clear the field, first.'),
  ownGun:m('Your gun file is your model file. Choose another one, or clear the field, first.'),
  gunTitle:m('The gun file cannot be used'),
  /** Under the name of a gun file that is the model file. */
  ownGunMark:m('This is your model file'),
  output:m('This model cannot be used as it is.'),
  /** Said too where the model was made by an earlier version and the app prepares one like it better now. */
  earlier:m('An earlier version of the app made it, so the new one also gets the improvements since then.'),
} as const;
export const BUTTON_NAMES={
  /** Start: load, check and prepare in one go. */
  prepareAutomatically:m('Prepare automatically'),
  /** The model in use cannot be used and its model file or gun file is missing. */
  chooseModelFile:m('Choose the model file'),
  chooseGunFile:m('Choose the gun file'),
  /** Joint matches tab: suggestions again from the current body roles. */
  refreshMatches:m('Refresh suggestions using my roles'),
  /** Moving parts tab: keep only the saved groups that are still detected. */
  useDetectedGroups:m('Use the detected groups'),
  /** In its place where the model has no group left: on the Moving parts tab, and in the check results (which prepares too). */
  withoutParts:m('Go on without moving parts'),
  prepareWithoutParts:m('Prepare without moving parts'),
  /** Moving parts tab: add the groups found since the choices were saved. */
  addNow:m('Add now'),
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
