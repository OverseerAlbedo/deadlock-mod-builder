// The badge of a row whose change reaches beyond this hero (the kinds and their reach: `reach.ts`). One fixed word
// pair and one fixed hover sentence per kind; the hover sentence is also read out after the word.
// i18n-area: common
import { m, t, useT } from '../i18n';
import type { BadgeKind } from './reach';
import './reachBadge.css';

/** The word of each badge. */
export const BADGE_WORDS: Record<BadgeKind, string> = {
  'all-mods': m('All your mods'),
  'every-hero': m('Every hero'),
  'also-used': m('Also used'),
  'every-match': m('Every match'),
};
/** The one hover sentence of each badge. */
export const BADGE_SENTENCES: Record<BadgeKind, string> = {
  'all-mods': m('Kept in one file for all your mods from this app, which merges them; a mod file you give to someone else does not carry it.'),
  'every-hero': m('The game uses one file for every hero, so this shows on every hero while this mod is installed.'),
  'also-used': m('The game uses this file for other heroes too, so they show your change.'),
  'every-match': m('The map is the same in every match and in the hideout, so this picture shows there on any hero, for whoever plays on this PC. Other players see the game’s own.'),
};

/** The hover sentence of "Also used" where the other users are game models rather than heroes (a hero material). */
export const ALSO_USED_BY_MODELS = m('The game uses this material for other models too, so they show your change.');

/** The hover sentence of "Also used" on an effect whose other users are not other heroes (this hero's other
 * effects, items, other game data). */
export const ALSO_USED_ELSEWHERE = m('The game uses this effect in other places too, so they show your change.');

/** The hover sentence of "Every hero" on an item picture or name while the app applies item changes in its
 * items file (no mod carries them). */
export const EVERY_HERO_ITEMS = m('Item pictures and names are the same for every hero: the app applies them on this PC in its items file, so this shows on every hero while it is applied.');

/** The badge of `kind`. `users` ("Also used by: …", as the page has it) follows the sentence of "Also used";
 * `models` says the other users are game models, not heroes; `elsewhere` says an effect's other users are not
 * heroes; `items`: an item change kept in the app's items file. */
export function ReachBadge({ kind, users, models, elsewhere, items }: { kind: BadgeKind; users?: string; models?: boolean; elsewhere?: boolean; items?: boolean }) {
  useT();
  const own = kind === 'also-used'
    ? models ? t(ALSO_USED_BY_MODELS) : elsewhere ? t(ALSO_USED_ELSEWHERE) : t(BADGE_SENTENCES[kind])
    : kind === 'every-hero' && items ? t(EVERY_HERO_ITEMS) : t(BADGE_SENTENCES[kind]);
  const sentence = kind === 'also-used' && users ? `${own} ${users}` : own;
  return (
    <span className={`reach-badge reach-${kind}`} title={sentence} data-reach={kind}>
      <i aria-hidden="true" />
      {t(BADGE_WORDS[kind])}
      <span className="sr-only">: {sentence}</span>
    </span>
  );
}
