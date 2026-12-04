// i18n-area: backend-prepare
/** The items of Prepare model's check list that the review (Rust `service::review_issues`,
 * `algorithms::review_issues_for`, `fitting::mode`) writes, shown in the interface language where the list is
 * drawn (`CheckResults`). The issue itself keeps the English: it is what is compared, thrown and logged.
 * Templates here are the items new in this version and the Shape keys item; every other item comes as it is. */
import { lookup, m, t } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { nameList } from '../build/words';

export const REVIEW_ISSUE_TEXTS = [
  m('This source has {count} shape keys. On the {tab} tab, choose Keep the saved shape (static), Use the base shape (static) or Choose an expression (static). Animated morphs are not exported; the original source keeps its shape keys.'),
  m("These bones carry the skin of the arms but follow another joint, so the arms would stay behind while the hands go with the hero's: {list}. Each starts at an arm joint beside the arm bone. On the {tab} tab, press {button} so they follow the arms."),
  m("Model fitting: Feet on the floor → Shorten the shins needs a model with its own skeleton, because the feet then turn about the model's own ankles. In Fit & review → Feet, choose another Feet on the floor option."),
  m("Model fitting: Feet on the floor → Shorten the shins works only with Preserve source proportions and a Leg joints choice that puts the legs on the hero's joints. In Fit & review → Legs, choose Hip joints, and legs on the hero's joints, or choose another Feet on the floor option, then prepare the model again."),
  m("Model fitting: Feet on the floor → Shorten or lengthen the legs and Move the whole character up or down cannot be used with a Leg joints choice that puts the legs on the hero's joints; they would take them off the joints again. In Fit & review → Feet, choose Line up the ankles or Shorten the shins, then prepare the model again."),
];
/** "a → b, c → d and 2 more" (Rust `arm_twins_message`): the list mark and the rest in the interface language. */
const MORE = m('{list} and {count} more');
function boneList(value: string): string {
  const more = / and (\d+) more$/.exec(value);
  const list = nameList((more ? value.slice(0, more.index) : value).split(', '));
  return more ? t(MORE, { list, count: more[1] }) : list;
}
const pageName = (name: string) => lookup(name, name);
/** A check-list item as shown. */
export const shownIssue = backendTexts(REVIEW_ISSUE_TEXTS, { values: { tab: pageName, button: pageName, list: boneList } });
