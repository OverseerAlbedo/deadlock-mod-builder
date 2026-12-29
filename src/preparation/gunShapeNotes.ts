// i18n-area: prepare
import { m } from '../i18n';

/** The notes of a gun's fit on how its direction, roll and size were found, as `weapon.rs` writes them. */
export const GUN_SHAPE_NOTES = [
  m('The gun looks symmetric around its barrel; its roll is a guess - check it in the preview.'),
  m('The barrel direction was read from the part names (front and rear parts).'),
  m('The gun is nearly as wide as it is long; check the barrel direction.'),
  m("Muzzle end was judged from the gun's shape (thinner end)."),
  m('Barrel direction flipped by you.'),
  m("Body scale is unavailable here, so the gun was matched to the original gun's size."),
  m("Estimated from the hero's weapon and muzzle bones (no original gun mesh). Check the roll in the preview."),
];
