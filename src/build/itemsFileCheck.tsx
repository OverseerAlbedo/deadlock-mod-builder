// i18n-area: build
// The app's items file (backend `items_file::check`, `rewrite_items_file` and the list's writes): one
// check shared by Installed mods, the sidebar's notification and Extras → Items, so they never disagree.
// The check reads only and takes no operation lease; every write is an operation. The app never
// rewrites the file by itself. Nothing here asks the backend while the switch is off.
import { useSyncExternalStore } from 'react';
import { api } from '../api';
import type { ItemsCheck, ItemsNamedProject, ItemsReason } from '../models';
import { t, tp, useT } from '../i18n';
import { nameList } from './words';
import { neverByItself } from './heroTagsCheck';
import { itemsFileOn } from './itemsFileSwitch';
import { doubtText, isRefusal, isUnread, refusalText, WriteLine } from './writeFailure';
import { shownReason } from '../components/Notifications';
import './installedMods.css';

/** `writes`: how many writes have ended (Installed mods reads its list again after each). `lineState`: the
 *  file's state the check after the last write found; the line holds only while a check finds the same. */
interface Store { check: ItemsCheck | null; line: string | null; working: boolean; /** What the last write threw; null when it did not. */ error: unknown; writes: number; lineState?: string | null }
let store: Store = { check: null, line: null, working: false, error: null, writes: 0 };
const listeners = new Set<() => void>();
function set(next: Partial<Store>) { store = { ...store, ...next }; for (const listener of listeners) listener(); }
const subscribe = (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; };
/** The current check, the last write's line, whether a write runs and its failure. */
export const useItemsFile = (): Store => useSyncExternalStore(subscribe, () => store);
/** Forget everything (tests). */
export function resetItemsFile() { store = { check: null, line: null, working: false, error: null, writes: 0 }; }

let asked = 0;
/** Check again (only the latest answer counts; nothing while the switch is off). A check that fails leaves no claim. */
export async function refreshItemsFile(): Promise<void> {
  if (!itemsFileOn()) return;
  const mine = ++asked;
  try {
    const check = await Promise.resolve().then(() => api.checkItemsFile());
    if (mine !== asked) return;
    // An install or another write changed the file since: the last write's line is no longer true.
    const stale = store.line != null && store.lineState != null && check?.state !== store.lineState;
    set(stale ? { check: check ?? null, line: null, lineState: null } : { check: check ?? null });
  } catch { if (mine === asked) set({ check: null }); }
}
/** One write of the items file (an operation), then a new check; its line stays until the next write or
 *  until a check finds the file changed. */
export async function itemsWrite(work: () => Promise<string | null>, done?: string): Promise<boolean> {
  if (store.working) return false;
  set({ working: true, error: null, line: null, lineState: null });
  let ok = true;
  try {
    const line = await work();
    set({ line: line ?? done ?? null });
  } catch (cause) { ok = false; set({ error: cause ?? '' }); }
  finally { set({ working: false }); }
  await refreshItemsFile();
  set({ writes: store.writes + 1, lineState: store.line != null ? store.check?.state ?? null : null });
  return ok;
}
/** Apply item changes on Installed mods: the file written again from the applied changes and the game as it is now. */
export const rewriteItemsFile = () => itemsWrite(() => api.rewriteItemsFile(), t('The items file is up to date.'));

/** Projects named in a reason. */
const named = (projects: ItemsNamedProject[]) => nameList(projects.map(p => p.name));
export const itemsOutOfLine = (check: ItemsCheck | null) => check?.state === 'out_of_line';
const missing = (check: ItemsCheck) => check.reasons.some(reason => reason.kind === 'missing_or_changed');
export function itemsNoticeTitle(check: ItemsCheck): string {
  if (check.state === 'switched_off') return t('The items file is switched off');
  return missing(check) ? t('The items file is missing or was changed') : t('The items file is out of date');
}
/** One plain sentence per reason. */
export function itemsReasonText(reason: ItemsReason): string {
  switch (reason.kind) {
    case 'game_updated': return t('Deadlock was updated after the items file was written. It holds the game’s item names as they were then, so items the game added or renamed show without their new names; a picture whose item the game changed is left out. Apply item changes writes it again from the game as it is now.');
    case 'mod_removed': return tp(reason.mods.length, { one: 'A change of {projects} was taken back, but it is still in the file, so it still shows in the game until you apply the item changes.', other: 'Changes of {projects} were taken back, but they are still in the file, so they still show in the game until you apply the item changes.' }, { projects: named(reason.mods) });
    case 'missing_or_changed': return t('The items file is not in the addons folder, or something other than this app changed it. Your item changes may not show until you apply them.');
    case 'install_stopped': return reason.mods.length
      ? tp(reason.mods.length, { one: 'Item changes of {projects} are applied, but not in the file yet (a write stopped). They do not show until you apply the item changes.', other: 'Item changes of {projects} are applied, but not in the file yet (a write stopped). They do not show until you apply the item changes.' }, { projects: named(reason.mods) })
      : t('A write of the items file was stopped. Apply the item changes so it holds every applied change.');
  }
}
export const itemsSwitchedOffText = () => t('It is switched off in your mod manager. Your item changes do not show in the game until you switch it on again; the app leaves the file alone.');
export const APPLY_ITEMS = () => t('Apply item changes');
/** The state column of the items file's row. */
export function itemsState(check: ItemsCheck | null): { label: string; tone: 'ready' | 'attention' | 'neutral' } {
  switch (check?.state) {
    case 'out_of_line': return missing(check) ? { label: t('Missing or changed'), tone: 'attention' } : { label: t('Out of date'), tone: 'attention' };
    case 'switched_off': return { label: t('Switched off in a mod manager'), tone: 'neutral' };
    case 'unknown': case undefined: return { label: t('Not checked'), tone: 'neutral' };
    default: return { label: t('Up to date'), tone: 'ready' };
  }
}

/** The line under a write (its result or its failure). */
export function ItemsLine() {
  const { check, line, error } = useItemsFile();
  return <WriteLine file="items" line={line} stale={itemsOutOfLine(check)} error={error}/>;
}

/** The notice above the Installed mods list and on Extras → Items: title, one reason per case, the button.
 * `line`: also the last write's line (off where the page shows that line already). */
export function ItemsFileNotice({ busy = false, line = true }: { busy?: boolean; line?: boolean }) {
  useT();
  const { check, working, line: said } = useItemsFile();
  const written = line ? <ItemsLine/> : null;
  if (!itemsFileOn() || !check || check.state === 'none' || check.state === 'in_line') return written;
  // The refused write above (or on the page's own bar) gives the same reason: it stands once.
  if (check.state === 'unknown' && isRefusal(said) && isUnread(said) && isUnread(check.doubt)) return written;
  if (check.state === 'unknown') return <>{written}<p className="hint tags-line" role="status">{t('The items file could not be checked: {reason}', { reason: doubtText('items', check.doubt) })}</p></>;
  const off = check.state === 'switched_off';
  return <>
    <div className={`tags-notice${off ? ' off' : ''}`} role="status">
      <span className="tags-notice-mark" aria-hidden="true">{off ? '—' : '!'}</span>
      <div className="tags-notice-text">
        <strong>{itemsNoticeTitle(check)}</strong>
        {off ? <p>{itemsSwitchedOffText()}</p> : check.reasons.map(reason => <p key={reason.kind}>{itemsReasonText(reason)}</p>)}
        {!off && <small>{neverByItself()}</small>}
      </div>
      {!off && <button type="button" className="primary" disabled={busy || working} onClick={() => void rewriteItemsFile()}>{working ? t('Applying…') : APPLY_ITEMS()}</button>}
    </div>
    {written}
  </>;
}

/** The sidebar notification's short title while the file is out of date. */
export const itemsNotificationTitle = (check: ItemsCheck) => missing(check) ? t('Items file missing') : t('Apply item changes');
/** The sidebar notification's content: the same reasons and button as on Installed mods. */
export function ItemsFileNotificationBody({ busy = false, go }: { busy?: boolean; go: (page: string) => void }) {
  useT();
  const { check, working, line, error } = useItemsFile();
  if (!check || !itemsOutOfLine(check)) return null;
  return <>
    {check.reasons.map(reason => <p key={reason.kind}>{itemsReasonText(reason)}</p>)}
    <p>{neverByItself()}</p>
    {line && isRefusal(line) && <p className="notice-found">{refusalText('items', line)}</p>}
    {error != null && <p className="notice-found">{shownReason(error)}</p>}
    <div className="notice-actions">
      <button type="button" className="primary" disabled={busy || working} onClick={() => void rewriteItemsFile()}>{working ? t('Applying…') : APPLY_ITEMS()}</button>
      <button type="button" onClick={() => go('build')}>{t('Open Installed mods')}</button>
    </div>
  </>;
}
