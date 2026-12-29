// i18n-area: backend-extras
/** Hero, item and ability names and hero tags as the game itself writes them in the interface language.
 *
 * The names come from the read-only `game_names` command (`api.gameNames`), which reads the
 * game's own names files. They are only ever SHOWN: everything saved, sent to the backend,
 * compared, sorted on, used as a key, logged or copied for support keeps the English name, the
 * item token or the path. With empty maps (English, a game that is not set up, missing names
 * files, or before the answer arrives) every function returns the English it was given.
 *
 * - `useGameNamesSource(ready, pak)`: called once, in App.tsx. It asks the command when the
 *   interface language is not English and the settings are loaded (`ready`), again when the
 *   language changes and when the saved game archive (`pak`) changes. English clears the maps
 *   without asking. A failed call leaves the maps empty; the newest request wins.
 * - `askGameNamesAgain()`: names the game's files could not give at that moment are missing without a word about it, so
 *   they are asked for again when the window comes back to the front and after the hero's assets were read again (the
 *   backend keeps a whole answer, so this is cheap). Names already read stay when the new answer lacks them.
 * - `useGameNames()`: in a component that draws names; re-renders it when names arrive or the
 *   language changes.
 * - `shownHero(english)`, `shownHeroLabel(label)`, `shownItem(token, english)`, `shownAbility(record, english)`,
 *   `shownHeroTag(key, english)`: the name to draw.
 * - `heroMatches(english, query)`, `itemSearchWords(token)`: the searches, which also match the
 *   game's own search words (pinyin, nicknames); those are never shown, saved or sent. */
import { useEffect, useSyncExternalStore } from 'react';
import { api } from '../api';
import { getLanguage, mc, tc, useLanguage } from './index';

export type GameNames = {
  /** The language id the answer is for. */
  language: string;
  /** The app's English hero name (the roster's main name) → the game's name in that language. */
  heroes: Record<string, string>;
  /** Lower-case item token → the game's item name in that language. */
  items: Record<string, string>;
  /** The app's English hero name (keyed as `heroes`) → the game's own search words for that hero
   * in that language (pinyin, nicknames), as its file has them. Matched by the searches only. */
  hero_search?: Record<string, string>;
  /** Lower-case item token (keyed as `items`) → the game's own search words for that item. */
  item_search?: Record<string, string>;
  /** Lower-case ability record (the token of its name in the game's hero text) → the ability's name in
   * that language. A few other records named there (a weapon, a summon) are in it too. */
  abilities?: Record<string, string>;
  /** Lower-case hero tag text key (`citadel_<hero>_herotag_<n>`) → the tag in that language, exactly as the
   * game writes it (its Chinese tags keep the spaces the game puts between their characters). */
  hero_tags?: Record<string, string>;
  /** Names the game's files did not have (reports and tests only). */
  missing: string[];
};

const EMPTY: GameNames = { language: 'en', heroes: {}, items: {}, hero_search: {}, item_search: {}, abilities: {}, hero_tags: {}, missing: [] };
let names: GameNames = EMPTY;
let ticket = 0;
const listeners = new Set<() => void>();

function publish(next: GameNames) {
  names = next;
  for (const listener of [...listeners]) listener();
}
function subscribe(listener: () => void) { listeners.add(listener); return () => { listeners.delete(listener); }; }
const snapshot = () => names;

/** The names held now, when they are for the language shown (else the empty set). */
export function currentGameNames(): GameNames {
  return names.language === getLanguage() ? names : EMPTY;
}
const own = (map: Record<string, string>, key: string) => Object.prototype.hasOwnProperty.call(map, key) && map[key] ? map[key] : null;

/** The hero's name as the game shows it in the interface language, else the English name. */
export function shownHero(english: string): string {
  if (!english) return english;
  return own(currentGameNames().heroes, english) ?? english;
}
/** A hero label as the hero picker builds it ("Shiv", "Shiv · Shiv Ult", "Lady Geist · Not used
 * in game"): the main name shown in the interface language, the rest kept as it is. */
export function shownHeroLabel(label: string): string {
  const at = label.indexOf(' · ');
  if (at < 0) return shownHero(label);
  return shownHero(label.slice(0, at)) + label.slice(at);
}
/** The item's name as the game shows it in the interface language, else `english`. */
export function shownItem(token: string | null | undefined, english: string): string {
  if (!token) return english;
  return own(currentGameNames().items, token.toLowerCase()) ?? english;
}
/** The movement abilities every hero has, which the game names only in a text the app does not read
 * (`citadel_main`): the app's own name for them, used when the game's names have none. */
const APP_ABILITY_NAMES: Record<string, string> = {
  citadel_ability_sprint: mc('movement ability', 'Sprint'),
  citadel_ability_zip_line: mc('movement ability', 'Zipline'),
  citadel_ability_zipline_boost: mc('movement ability', 'Zipline boost'),
};
/** The name of the ability (or other record) `record` as the game shows it in the interface language,
 * else the app's own name for a movement ability, else `english` (the name the page was given). */
export function shownAbility(record: string | null | undefined, english: string): string {
  if (!record) return english;
  const key = record.toLowerCase();
  const game = own(currentGameNames().abilities ?? {}, key);
  if (game) return game;
  if (getLanguage() !== 'en' && Object.prototype.hasOwnProperty.call(APP_ABILITY_NAMES, key)) return tc('movement ability', APP_ABILITY_NAMES[key]);
  return english;
}
/** A hero tag (text key `key`, the game's English `english`) as the game shows it in the interface
 * language, spacing as the game writes it, else `english`. */
export function shownHeroTag(key: string | null | undefined, english: string): string {
  if (!key) return english;
  return own(currentGameNames().hero_tags ?? {}, key.toLowerCase()) ?? english;
}

/** Whether a hero matches a search: the query (outer spaces trimmed, case ignored) is part of the
 * hero's English roster name, its name as shown, or the game's search words for it. An empty
 * query matches. The one test every hero list's search uses; in English it is the English name. */
export function heroMatches(english: string, query: string): boolean {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  const words = own(currentGameNames().hero_search ?? {}, english) ?? '';
  return [english, shownHero(english), words].some(text => text.toLowerCase().includes(q));
}
/** The game's search words for an item in the interface language (matched, never shown), else ''. */
export function itemSearchWords(token: string | null | undefined): string {
  if (!token) return '';
  return own(currentGameNames().item_search ?? {}, token.toLowerCase()) ?? '';
}

/** Re-renders the component when names arrive or the language changes; returns the names in use. */
export function useGameNames(): GameNames {
  useLanguage();
  useSyncExternalStore(subscribe, snapshot, snapshot);
  return currentGameNames();
}

/** Asks the command for `language` now (the newest request wins; English clears without asking).
 * `again`: for the same game, so what is held stays where the answer has nothing. */
export async function loadGameNames(language: string, again = false): Promise<void> {
  const mine = ++ticket;
  if (language === 'en') { publish(EMPTY); return; }
  if (names.language !== language) publish({ ...EMPTY, language });
  let answer: GameNames | null | undefined = null;
  try {
    answer = await Promise.resolve().then(() => api.gameNames(language));
  } catch {
    answer = null;
  }
  if (mine !== ticket) return;
  const before = again && names.language === language ? names : EMPTY;
  const map = (key: 'heroes' | 'items' | 'hero_search' | 'item_search' | 'abilities' | 'hero_tags') => {
    const value = answer?.[key];
    return { ...before[key], ...(value && typeof value === 'object' ? value : {}) };
  };
  const next: GameNames = {
    language,
    heroes: map('heroes'),
    items: map('items'),
    hero_search: map('hero_search'),
    item_search: map('item_search'),
    abilities: map('abilities'),
    hero_tags: map('hero_tags'),
    missing: answer && Array.isArray(answer.missing) ? answer.missing : before.missing,
  };
  // The same names again: nothing is drawn anew.
  if (before === names && JSON.stringify(next) === JSON.stringify(names)) return;
  publish(next);
}

/** App.tsx: keeps the names in step with the interface language and the saved game archive.
 * `ready`: the settings have been read. */
export function useGameNamesSource(ready: boolean, pak: string): void {
  const language = useLanguage();
  useEffect(() => {
    if (language === 'en') { ticket++; if (names !== EMPTY) publish(EMPTY); return; }
    if (!ready) return;
    void loadGameNames(language);
    asking = language;
    window.addEventListener('focus', askGameNamesAgain);
    return () => { asking = ''; window.removeEventListener('focus', askGameNamesAgain); };
  }, [ready, language, pak]);
}
/** The language whose names are asked for (none in English and before the settings are read). */
let asking = '';
/** Ask for the names once more, while they are used at all. */
export function askGameNamesAgain(): void {
  if (asking) void loadGameNames(asking, true);
}

/** Tests: forget the names held. */
export function forgetGameNames() {
  ticket++;
  publish(EMPTY);
}
