// i18n-area: build
// The app's shared hero tags file (backend `shared_tags::check` and `rebuild_hero_tags`): one
// check shared by Installed mods, the sidebar's notification and Select screen → Hero tags, so
// the three never disagree. The check reads only and takes no operation lease; Rebuild is an
// operation. The app never rewrites the file by itself.
import { useSyncExternalStore } from 'react';
import { api } from '../api';
import { shownReason } from '../components/Notifications';
import type { TagsCheck, TagsNamedMod, TagsOlderMod, TagsReason } from '../models';
import { t, tp, useT } from '../i18n';
import { shownHero } from '../i18n/gameNames';
import { nameList, sentences } from './words';
import { showTagsDoubt, shownWrite } from './writeLines';
import { askResetTwice } from './resetQuestions';
import './installedMods.css';

/** `writes`: how many resets and rebuilds have ended (Installed mods reads its list again after each). `kept`: the line
 * is a reset's, shown even while the file is out of line (a reset whose write stopped says why, as an install does).
 * `lineState`: the file's state the check right after the line's write found; a later check that finds
 * another state (the file written again by an install, or gone) drops the line, which then no longer holds. */
interface Store { check: TagsCheck | null; line: string | null; working: boolean; error: unknown; writes: number; kept: boolean; lineState?: string | null }
let store: Store = { check: null, line: null, working: false, error: null, writes: 0, kept: false };
const listeners = new Set<() => void>();
function set(next: Partial<Store>) { store = { ...store, ...next }; for (const listener of listeners) listener(); }
const subscribe = (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; };
/** The current check, the last Rebuild's line, whether Rebuild runs and its failure. */
export const useHeroTags = (): Store => useSyncExternalStore(subscribe, () => store);
/** Forget everything (tests). */
export function resetHeroTags() { store = { check: null, line: null, working: false, error: null, writes: 0, kept: false }; }
/** The line of the last Rebuild or reset under the notice; a line that says the tags are not applied is no success. */
function LastLine({ store: { check, line, error, kept } }: { store: Store }) {
  const failed = Boolean(line?.startsWith('Hero tags are not applied'));
  return <>{line && (kept || !outOfLine(check)) && <p role="status" className={`${failed ? 'hint' : 'ok-text'} tags-line`}>{shownWrite(line)}</p>}{error != null && <p role="alert" className="error-text tags-line">{shownReason(error)}</p>}</>;
}

let asked = 0;
/** Check again (only the latest answer counts). A check that fails leaves no claim. */
export async function refreshHeroTags(): Promise<void> {
  const mine = ++asked;
  try {
    const check = await Promise.resolve().then(() => api.checkHeroTags());
    if (mine !== asked) return;
    const stale = store.line != null && store.lineState != null && check?.state !== store.lineState;
    set(stale ? { check: check ?? null, line: null, kept: false, lineState: null } : { check: check ?? null });
  } catch { if (mine === asked) set({ check: null }); }
}
/** After a write and its check: the line holds while the file stays in the state that check found. */
const holdLine = () => set({ lineState: store.line != null ? store.check?.state ?? null : null });
/** Rebuild the tags file, then check again; the line it gave stays until the next check that
 * finds the file out of line. */
export async function rebuildHeroTags(): Promise<void> {
  if (store.working) return;
  set({ working: true, error: null, line: null, kept: false, lineState: null });
  try {
    const line = await api.rebuildHeroTags();
    set({ line: line ?? t('The hero tags file is up to date.') });
  } catch (cause) { set({ error: cause }); }
  finally { set({ working: false }); }
  await refreshHeroTags();
  holdLine();
  // A rebuild may write the file or remove it: the list is read again (as after a reset).
  set({ writes: store.writes + 1 });
}

/** Reset all to default…'s first question: how many mods' tags and colors go back (`count`), and, when
 * mods of an earlier version are loaded (`older`), that they keep their own tag words. */
export function firstResetQuestion(count: number, older: number): string {
  const first = tp(count, { one: 'The tag words and colors of {count} mod go back to the game’s on this PC. Your projects keep them; a mod’s tags and colors come back when you install it again.', other: 'The tag words and colors of {count} mods go back to the game’s on this PC. Your projects keep them; a mod’s tags and colors come back when you install it again.' });
  return older ? `${first} ${olderKeepText(older)}` : first;
}
/** Mods built by an earlier version are not reset: their own copy of the hero text keeps their words. */
export const olderKeepText = (older: number) => tp(older, { one: '{count} mod built by an earlier version of the app keeps its tag words until it is built again or removed.', other: '{count} mods built by an earlier version of the app keep their tag words until they are built again or removed.' });
/** Why Reset all to default… is greyed (its hover text), or undefined while it can be clicked: `busy`
 * another task runs; no check yet (still running, or it failed); or no loaded mod's tags or colors are in force (mods of an earlier
 * version are not reset; a missing or changed file is Rebuild's work, not the reset's). */
export function resetAllWhyNot(check: TagsCheck | null, busy: boolean): string | undefined {
  if (busy) return t('Another task is running: wait until it finishes.');
  if (!check) return t('The hero tags file is not checked yet.');
  if (check.in_force) return undefined;
  const older = check.older?.length ?? 0;
  const missing = check.reasons.some(reason => reason.kind === 'missing_or_changed');
  return sentences(t('No mod of this app has tag words or colors in force now, so there is nothing to reset.'),
    missing ? t('The file is missing or was changed: {rebuild} writes it again.', { rebuild: REBUILD() }) : '',
    older > 0 ? olderKeepText(older) : '');
}
/** The second question ("are you sure?"), counted again just now. */
export const sureResetQuestion = (count: number) =>
  tp(count, { one: 'Are you sure? The tag words and colors of {count} mod go back to the game’s.', other: 'Are you sure? The tag words and colors of {count} mods go back to the game’s.' });
/** Reset all to default… of the hero tags file: two questions (the second counted again just now; nothing
 * to reset then cancels), the reset, a check, and the list read again. */
export async function resetAllHeroTags(): Promise<void> {
  if (store.working) return;
  const check = store.check;
  const count = check?.in_force ?? 0;
  if (!count) return;
  const sure = await askResetTwice('tags', firstResetQuestion(count, check?.older?.length ?? 0), async () => {
    const now = await api.checkHeroTags().catch(() => null);
    return now?.in_force ? sureResetQuestion(now.in_force) : null;
  });
  if (!sure) return;
  set({ working: true, error: null, line: null, kept: true, lineState: null });
  try {
    const done = await api.resetHeroTags();
    set({ line: done.line ?? t('The tag words and colors of your mods are the game’s again on this PC.') });
  } catch (cause) { set({ error: cause }); }
  finally { set({ working: false, writes: store.writes + 1 }); }
  await refreshHeroTags();
  holdLine();
}
/** The mods Reset all to default took back, and how they come back. */
export const takenBackText = (mods: TagsNamedMod[]) =>
  tp(mods.length, { one: 'Taken back: the tags and colors of {mods} are the game’s on this PC. Installing it again brings them back.', other: 'Taken back: the tags and colors of {mods} are the game’s on this PC. Installing one of them again brings its own back.' }, { mods: named(mods) });

/** A mod with its heroes: "Sample mod (Haze)". */
const named = (mods: TagsNamedMod[]) => nameList(mods.map(mod => mod.heroes.length ? t('{mod} ({heroes})', { mod: mod.source, heroes: nameList(mod.heroes.map(shownHero)) }) : mod.source));
/** Whether the check asks for a rebuild. */
export const outOfLine = (check: TagsCheck | null) => check?.state === 'out_of_line';
const missing = (check: TagsCheck) => check.reasons.some(reason => reason.kind === 'missing_or_changed');
/** The notice's title. */
export function noticeTitle(check: TagsCheck): string {
  if (check.state === 'switched_off') return t('The hero tags file is switched off');
  return missing(check) ? t('The hero tags file is missing or was changed') : t('The hero tags file is out of date');
}
/** One plain sentence per reason. */
export function reasonText(reason: TagsReason): string {
  switch (reason.kind) {
    case 'game_updated': return t('Deadlock was updated after this file was written. Until you rebuild it, the file hides the game’s new hero text (for example a changed hero description).');
    case 'mod_removed': return tp(reason.mods.length, { one: '{mods} was removed or switched off, but its tag words are still in the file, so they still show in the game until you rebuild it.', other: '{mods} were removed or switched off, but their tag words are still in the file, so they still show in the game until you rebuild it.' }, { mods: named(reason.mods) });
    case 'missing_or_changed': return t('The hero tags file is not in the addons folder, or something other than this app changed it. Your mods’ tag words may not show until you rebuild it.');
    case 'install_stopped': return reason.mods.length
      ? tp(reason.mods.length, { one: '{mods} is installed, but its tag words are not in the file yet (an install stopped before the file was written, or the mod was switched on again). They do not show until you rebuild it.', other: '{mods} are installed, but their tag words are not in the file yet (an install stopped before the file was written, or the mods were switched on again). They do not show until you rebuild it.' }, { mods: named(reason.mods) })
      : t('An install was stopped before the hero tags file was written. Rebuild it so it holds the tag words of your installed mods.');
    case 'taken_back': return tp(reason.mods.length, { one: '{mods} was reset to the game’s, but the reset could not finish and the file still holds its tags or colors. Rebuild takes them out.', other: '{mods} were reset to the game’s, but the reset could not finish and the file still holds their tags or colors. Rebuild takes them out.' }, { mods: named(reason.mods) });
  }
}
export const switchedOffText = () => t('It is switched off in your mod manager. Tag words from your mods do not show in the game until you switch it on again; the app leaves the file alone.');
/** Under the reasons. */
export const neverByItself = () => t('The app checks this when it starts and when Installed mods opens. It never rewrites the file by itself.');
/** The one line on Select screen → Hero tags. */
export function shortLine(check: TagsCheck): string {
  if (check.state === 'switched_off') return t('The hero tags file is switched off in your mod manager: tag words do not show in the game until it is switched on again.');
  if (missing(check)) return t('The hero tags file is missing or was changed.');
  switch (check.reasons[0]?.kind) {
    case 'game_updated': return t('The hero tags file is out of date: the game was updated.');
    case 'mod_removed': return t('The hero tags file is out of date: a removed mod’s tag words still show.');
    case 'taken_back': return t('The hero tags file is out of date: a reset could not finish.');
    default: return t('The hero tags file is out of date: a mod’s tag words are not in it yet.');
  }
}
/** The state column of the app's own row. */
export function ownState(check: TagsCheck | null): { label: string; tone: 'ready' | 'attention' | 'neutral' } {
  switch (check?.state) {
    case 'out_of_line': return missing(check) ? { label: t('Missing or changed'), tone: 'attention' } : { label: t('Out of date'), tone: 'attention' };
    case 'switched_off': return { label: t('Switched off in a mod manager'), tone: 'neutral' };
    case 'unknown': case undefined: return { label: t('Not checked'), tone: 'neutral' };
    default: return { label: t('Up to date'), tone: 'ready' };
  }
}
export const REBUILD = () => t('Rebuild the tags file');

/** The notice above the Installed mods list: title, one reason per case, the button and its line. */
export function HeroTagsNotice({ busy = false }: { busy?: boolean }) {
  useT();
  const all = useHeroTags();
  const { check, working } = all;
  const result = <LastLine store={all}/>;
  // No file of the app, so no row and no Details: the taken-back mods are said here, in one line.
  if (check?.state === 'none' && check.taken_back?.length) return <>{result}<p className="hint tags-line" role="status">{takenBackText(check.taken_back)}</p></>;
  if (!check || check.state === 'none' || check.state === 'in_line') return result;
  if (check.state === 'unknown') return <>{result}<p className="hint tags-line" role="status">{t('The hero tags file could not be checked: {reason}', { reason: showTagsDoubt(check.doubt ?? '') })}</p></>;
  const off = check.state === 'switched_off';
  return <>
    <div className={`tags-notice${off ? ' off' : ''}`} role="status">
      <span className="tags-notice-mark" aria-hidden="true">{off ? '—' : '!'}</span>
      <div className="tags-notice-text">
        <strong>{noticeTitle(check)}</strong>
        {off ? <p>{switchedOffText()}</p> : check.reasons.map(reason => <p key={reason.kind}>{reasonText(reason)}</p>)}
        {!off && <small>{neverByItself()}</small>}
      </div>
      {!off && <button type="button" className="primary" disabled={busy || working} onClick={() => void rebuildHeroTags()}>{working ? t('Rebuilding…') : REBUILD()}</button>}
    </div>
    {result}
  </>;
}

/** The sidebar notification's short title while the file is out of date. */
export const notificationTitle = (check: TagsCheck) => missing(check) ? t('Hero tags file missing') : t('Rebuild hero tags');
/** The sidebar notification's content: the same reasons and button as on Installed mods. */
export function HeroTagsNotificationBody({ busy = false, go }: { busy?: boolean; go: (page: string) => void }) {
  useT();
  const { check, working, error } = useHeroTags();
  if (!check || !outOfLine(check)) return null;
  return <>
    {check.reasons.map(reason => <p key={reason.kind}>{reasonText(reason)}</p>)}
    <p>{neverByItself()}</p>
    {error != null && <p className="notice-found">{shownReason(error)}</p>}
    <div className="notice-actions">
      <button type="button" className="primary" disabled={busy || working} onClick={() => void rebuildHeroTags()}>{working ? t('Rebuilding…') : REBUILD()}</button>
      <button type="button" onClick={() => go('build')}>{t('Open Installed mods')}</button>
    </div>
  </>;
}

/** The notice of the first start that finds mods of an earlier version with hero tags: shown once,
 * remembered on this PC (`ONE_FILE_SHOWN`). */
export const ONE_FILE_SHOWN = 'dmb.heroTagsOneFile';
export function oneFileSeen(): boolean { try { return localStorage.getItem(ONE_FILE_SHOWN) === '1'; } catch { return false; } }
export function markOneFileSeen() { try { localStorage.setItem(ONE_FILE_SHOWN, '1'); } catch { /* storage unavailable */ } }
/** Whether the check found mods of an earlier version that carry their own hero text. */
export const oneFileDue = (check: TagsCheck | null) => Boolean(check?.older?.length);
export const oneFileTitle = () => t('Hero tags: one file now');
/** "pak22 (Haze)": the file's number and the mod's heroes. */
const olderNamed = (mod: TagsOlderMod) => {
  const file = mod.file.replace(/_dir\.vpk$/i, '');
  return mod.heroes.length ? t('{mod} ({heroes})', { mod: file, heroes: nameList(mod.heroes.map(shownHero)) }) : file;
};
/** The notice's content: what changed, the earlier mods, what happens to their words, and the buttons
 * (Rebuild only when the file can go in front of them). It stays open after Rebuild and shows its line. */
export function OneFileBody({ busy = false, go }: { busy?: boolean; go: (page: string) => void }) {
  useT();
  const { check, line, working, error } = useHeroTags();
  const older = check?.older ?? [];
  if (!check || !older.length) return null;
  const front = check.build_again ?? null;
  const room = check.room ?? true;
  const hidden = older.filter(mod => !mod.shows);
  const showing = older.find(mod => mod.shows);
  const where = front
    ? t('No number is free in front of {file}, so the new file cannot go before it. Build {mod} again and install it over {file}; then the tag words of every mod show.', { file: front.file.replace(/_dir\.vpk$/i, ''), mod: front.source })
    : !room
      ? showing
        ? t('Its own copy keeps showing its tag words, and nothing changes. To show the tag words of another hero as well, build {mod} again first.', { mod: showing.source })
        : t('Another mod with the hero text has a lower number, so the new file cannot go before it and these tag words do not show.')
      : hidden.length
        ? t('The tag words of {mods} do not show today, because the game reads only one copy. Their tag words go into the new file when it is written.', { mods: nameList(hidden.map(olderNamed)) })
        : t('Their tag words go into the new file when it is written.');
  return <>
    <p>{t('This version keeps the hero tags of all your mods in one file, so the tag words of every mod show at once.')}</p>
    <p>{tp(older.length, { one: '{mods} is from an earlier version and carries its own copy.', other: '{count} mods from an earlier version carry their own copy: {mods}.' }, { mods: nameList(older.map(olderNamed)) })}</p>
    <p>{where}</p>
    <p>{t('Nothing in the addons folder changes until you click, or until your next install.')}</p>
    {line && <p className="notice-found">{shownWrite(line)}</p>}
    {error != null && <p className="notice-found">{shownReason(error)}</p>}
    <div className="notice-actions">
      {room && !front && <button type="button" className="primary" disabled={busy || working} onClick={() => void rebuildHeroTags()}>{working ? t('Rebuilding…') : REBUILD()}</button>}
      <button type="button" onClick={() => go('build')}>{t('Open Installed mods')}</button>
    </div>
  </>;
}

/** The one line on Select screen → Hero tags, with the same button. For a project (`project`: its id)
 * whose installed mod Reset all to default took back, the line says so. */
export function HeroTagsLine({ busy = false, project }: { busy?: boolean; project?: string }) {
  useT();
  const all = useHeroTags();
  const { check, working } = all;
  const after = <LastLine store={all}/>;
  const taken = Boolean(project) && (check?.taken_back ?? []).some(mod => mod.project_id === project);
  if (taken && !outOfLine(check)) return <><p className="hint tags-line" role="status">{t('This mod’s tags and colors were taken back on Installed mods, so the game shows its own. Installing the mod again applies them.')}</p>{after}</>;
  if (!check || (check.state !== 'out_of_line' && check.state !== 'switched_off')) return after;
  const off = check.state === 'switched_off';
  return <>
    <div className={`tags-short${off ? ' off' : ''}`} role="status">
      {!off && <b aria-hidden="true">!</b>}<span>{shortLine(check)}</span>
      {!off && <button type="button" className="primary" disabled={busy || working} onClick={() => void rebuildHeroTags()}>{working ? t('Rebuilding…') : REBUILD()}</button>}
    </div>
    {after}
  </>;
}
