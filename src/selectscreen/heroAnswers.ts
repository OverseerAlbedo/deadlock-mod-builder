// What the Select screen page knows of the project's hero from the game's files (the name area, the colors, the tag
// words): asked when a card opens, read-only, without the app's one operation at a time.
import { useEffect, useState, useSyncExternalStore } from 'react';

let round = 0;
const listeners = new Set<() => void>();
const all = new Set<{clear: () => void}>();
const subscribe = (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; };

/** A place for the answers of one kind, kept for the session. */
export function keptAnswers<T>(): Map<string, T> {
  const kept = new Map<string, T>();
  all.add(kept);
  return kept;
}
/** The hero's assets were read from the game again (Reload assets, a game update): the kept answers are forgotten and
 * the open cards ask once more. */
export function askHeroAnswersAgain() {
  for (const kept of all) kept.clear();
  round++;
  for (const listener of listeners) listener();
}
/** Counts `askHeroAnswersAgain`. */
export const useHeroRound = () => useSyncExternalStore(subscribe, () => round);

/** `useHeroAnswer`, and whether the answer is still on its way (false once it came or the question failed). */
export function useHeroQuestion<T>(kept: Map<string, T>, key: string | null, ask: () => Promise<T>, whole: (value: T) => boolean): {value: T | null; waiting: boolean} {
  const [failed, setFailed] = useState<string | null>(null);
  const value = useHeroAnswer(kept, key, () => ask().then(answer => { setFailed(null); return answer; }, error => { setFailed(key); throw error; }), whole);
  return {value, waiting: key !== null && value === null && failed !== key};
}

/** The answer for `key` (null: not asked, not answered yet or failed). Only a `whole` answer is kept: what says that the
 * game's files could not be read is asked again when the card opens next and after the assets were read again; until
 * then the last answer stays shown. */
export function useHeroAnswer<T>(kept: Map<string, T>, key: string | null, ask: () => Promise<T>, whole: (value: T) => boolean): T | null {
  const now = useHeroRound();
  const [state, setState] = useState<{key: string | null; value: T | null}>(() => ({key, value: key === null ? null : kept.get(key) ?? null}));
  useEffect(() => {
    if (key === null) return;
    const held = kept.get(key);
    if (held !== undefined) { setState({key, value: held}); return; }
    let current = true;
    Promise.resolve().then(ask).then(
      value => { if (whole(value) && now === round) kept.set(key, value); if (current) setState({key, value}); },
      () => { /* nothing shown: what is saved stays as it is */ });
    return () => { current = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key and the round stand for the question
  }, [kept, key, now]);
  return key !== null && state.key === key ? state.value : null;
}
