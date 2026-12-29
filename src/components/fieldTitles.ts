// i18n-area: common
/** Failure titles that hold the name of a field or a hero ("Could not select gun from another file (optional)"), in the
 * interface language. Display only: the notification keeps the English title. */
import { getLanguage, m, t } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { shownHero } from '../i18n/gameNames';

/** Every field that takes a file (`FilePathInput`), by its English name. */
export const FIELD_NAMES = [
  m('Texture folder'), m('Tested compiled model'), m('Garment model'), m('New icon {index}'), m('New animation {index}'), m('New effect {index}'), m('New sound {index}'),
  m('Prop model {index}'), m('Project for alternate form {index}'), m('Weapon project for {name}'), m('Gun from another file (optional)'), m('Gun file'),
  m('Base color'), m('Normal'), m('Roughness'), m('Metalness'), m('Ambient occlusion'), m('Emission'), m('Opacity'),
];
const lower = (text: string) => text.toLowerCase();
/** The titles hold the names in small letters. */
const NAMES = FIELD_NAMES.map(name => ({ name, show: new RegExp(`^${lower(name).replace(/[()]/g, '\\$&').replace(/\\?\{(\w+)\}/, '(.+)')}$`), value: /\{(\w+)\}/.exec(name)?.[1] }));
export function shownField(field: string): string {
  for (const { name, show, value } of NAMES) {
    const match = show.exec(lower(field));
    if (match) return t(name, value ? { [value]: match[1] } : undefined);
  }
  return field;
}
const TITLES = [m('Could not select {field}'), m("Could not find {hero}'s gun model"), m("{hero}'s gun model could not be made from your gun")];
const showTitle = backendTexts(TITLES, { values: { field: shownField, hero: shownHero } });
/** An event's title that `t` has no text for; as it came where it is none of these. */
export const shownFieldTitle = (title: string) => getLanguage() === 'en' ? title : showTitle(title);

/** What the app says of a file of a kind that the field does not take (Rust `intake.rs`; the kinds are its `AssetKind`). */
const KINDS: Record<string, string> = {
  TextureDirectory: m('Texture folder'), Texture: m('a picture of a material'), Physics: m('a tested cloth setup'), Garment: m('a garment'), Icon: m('an icon'),
  VectorPicture: m('a name picture'), Animation: m('an animation clip'), Effect: m('an effect'), Audio: m('a sound'), Prop: m('a prop'),
  VariantProject: m('a linked project'), Weapon: m('a gun'),
};
export const INTAKE_REASONS = [m('{path} is not supported for {kind}'), m('Choose a Unicode filename.')];
const showReason = backendTexts(INTAKE_REASONS, { values: { kind: kind => (Object.prototype.hasOwnProperty.call(KINDS, kind) ? t(KINDS[kind]) : kind) } });
/** What stopped an operation (`ErrorRecord.reason`), in the interface language where the app has words for it. */
export const shownIntakeReason = (reason: string) => showReason(reason);
