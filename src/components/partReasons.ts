// i18n-area: backend-prepare
import { getLanguage, m, t, tc } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { closed } from '../build/words';

/** Why Analyze gave a moving part its type (`deadlock-cloth-authoring` `parts.rs`, `long_skirt.rs`,
 * `sheets.rs`), as it writes them: a reason, then any of the notes it adds after "; ". Shown in the
 * interface language only under the part; the analysis keeps the English. */
export const PART_REASONS = [
  m('Selected part type'),
  m('Closed ring (halo, crown or hat band); follows its bone without motion'),
  m('Hangs from the fitted gun; light charm swing'),
  m('Ribbon or tassel name on a long, round cord; streamer motion'),
  m('Ribbon name, but geometry is not a thin, elongated chain; using cloth support'),
  m('Consistent hair/tail names within the preserved physics group'),
  m('Part name checked against its weighted mesh and attachment hierarchy'),
  m('Unnamed strand on the head; hair motion'),
  m('Long hanging sleeve; streamer motion'),
  m('Long thin strip whose mesh only joins small parts (a cuff or band); streamer motion'),
  m('Weighted mesh joins adjacent moving groups into one cloth panel'),
  m('Unnamed long round strand on the hips; tail motion'),
  m('Thin, elongated weighted mesh on one connected joint chain'),
  m('No unambiguous part identity; conservative accessory support'),
  m('Hair bun (one round piece of hair, or a bun name); stays still'),
  m('Breast part; Breast motion is off, so it stays still'),
  m('Short stiff piece standing out from the shoulder; follows its bone without motion'),
  m('A longer part hangs from this {carrier} bone (reaching {reach} in); it moves with that part, not as a {carrier}'),
  m('Same type as its mirror twin {twin}: a thin, elongated chain whose mesh also touches a moving group the other side does not have'),
  m('Same type as its mirror twin {twin}, a cloth panel'),
  m('Waist-height weighted fabric extends down the legs; source mesh verifies neighboring skirt panels'),
  m("One column of a cloth sheet, joined to its neighbours along the model's own physics joints"),
  // Notes added after a reason.
  m('{reason}; shared hair movement and twist protection need one non-collapsed chain of at least two weighted bones'),
  m('{reason}; twist protection needs one non-collapsed chain of at least two weighted bones'),
  m('{reason}; forks into {count} strands, each moving as hair of its own length'),
  m('{reason}; {count} long hanging strip{s} move{v} like streamers'),
  m('{reason}; straight, level tail in the rest pose: it hangs under gravity'),
];

const none = () => '';
const shown: (reason: string) => string = backendTexts(PART_REASONS, {
  values: { reason: value => shown(value), carrier: value => tc('part kind', value), s: none, v: none },
});
/** The reason Analyze gives every part of the Reference hair and cloth preset. It stays word for word in the
 * analysis (the motion plan a build checks holds it), and the page shows the plain words after it instead. */
const REFERENCE_PART = 'Complete accepted TangTang rig and streamer reference';
const REFERENCE_PART_SHOWN = m('Complete accepted reference rig and streamers');
/** A part's reason in the interface language (as it came when it is not known). */
export const partReason = (reason: string) => (reason === REFERENCE_PART ? t(REFERENCE_PART_SHOWN) : getLanguage() === 'en' ? reason : shown(reason));
/** The reason as the sentence the part's line starts with: closed with the stop of its own language. */
export const partReasonSentence = (reason: string) => {
  const text = partReason(reason);
  return text === reason ? closed(reason) : closed(text, tc('sentence end', '.'));
};
