// i18n-area: build
// The app's map textures file (backend `map_textures_file::check`, `rewrite_map_textures_file` and the list's
// writes): one check shared by Installed mods, the sidebar's notification and Extras → Map textures, so they
// never disagree. The check reads only and takes no operation lease; every write is an operation. The app
// never rewrites the file by itself. Nothing here asks the backend while the switch is off.
import { useSyncExternalStore } from 'react';
import { api } from '../api';
import type { ItemsNamedProject, MapCheck, MapReason } from '../models';
import { m, t, tp, useT } from '../i18n';
import { nameList } from './words';
import { neverByItself } from './heroTagsCheck';
import { mapTexturesOn } from './mapTexturesSwitch';
import { doubtText, isRefusal, isUnread, refusalText, WriteLine } from './writeFailure';
import { shownReason } from '../components/Notifications';
import './installedMods.css';

/** `writes`: how many writes have ended (Installed mods reads its list again after each). `lineState`: the
 *  file's state the check after the last write found; the line holds only while a check finds the same. */
interface Store { check: MapCheck | null; line: string | null; working: boolean; /** What the last write threw; null when it did not. */ error: unknown; writes: number; lineState?: string | null }
let store: Store = { check: null, line: null, working: false, error: null, writes: 0 };
const listeners = new Set<() => void>();
function set(next: Partial<Store>) { store = { ...store, ...next }; for (const listener of listeners) listener(); }
const subscribe = (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; };
/** The current check, the last write's line, whether a write runs and its failure. */
export const useMapTexturesFile = (): Store => useSyncExternalStore(subscribe, () => store);
/** Forget everything (tests). */
export function resetMapTexturesFile() { store = { check: null, line: null, working: false, error: null, writes: 0 }; }

let asked = 0;
/** Check again (only the latest answer counts; nothing while the switch is off). A check that fails leaves no claim. */
export async function refreshMapTexturesFile(): Promise<void> {
  if (!mapTexturesOn()) return;
  const mine = ++asked;
  try {
    const check = await Promise.resolve().then(() => api.checkMapTexturesFile());
    if (mine !== asked) return;
    // An install or another write changed the file since: the last write's line is no longer true.
    const stale = store.line != null && store.lineState != null && check?.state !== store.lineState;
    set(stale ? { check: check ?? null, line: null, lineState: null } : { check: check ?? null });
  } catch { if (mine === asked) set({ check: null }); }
}
/** One write of the map textures file (an operation), then a new check; its line stays until the next write
 *  or until a check finds the file changed. */
export async function mapWrite(work: () => Promise<string | null>, done?: string): Promise<boolean> {
  if (store.working) return false;
  set({ working: true, error: null, line: null, lineState: null });
  let ok = true;
  try {
    const line = await work();
    set({ line: line ?? done ?? null });
  } catch (cause) { ok = false; set({ error: cause ?? '' }); }
  finally { set({ working: false }); }
  await refreshMapTexturesFile();
  set({ writes: store.writes + 1, lineState: store.line != null ? store.check?.state ?? null : null });
  return ok;
}
/** Apply map texture changes on Installed mods: the file written again from the applied changes and the game as it is now. */
export const rewriteMapTexturesFile = () => mapWrite(() => api.rewriteMapTexturesFile(), t('The map textures file is up to date.'));

/** The button that writes the file (Extras → Map textures, Installed mods, the notice). */
export const APPLY_MAPS_WORDS = m('Apply map texture changes');
export const APPLY_MAPS = () => t(APPLY_MAPS_WORDS);

/** Projects named in a reason. */
const named = (projects: ItemsNamedProject[]) => nameList(projects.map(p => p.name));
export const mapsOutOfLine = (check: MapCheck | null) => check?.state === 'out_of_line';
const missing = (check: MapCheck) => check.reasons.some(reason => reason.kind === 'missing_or_changed');
export function mapsNoticeTitle(check: MapCheck): string {
  if (check.state === 'switched_off') return t('The map textures file is switched off');
  return missing(check) ? t('The map textures file is missing or was changed') : t('The map textures file is out of date');
}
/** One plain sentence per reason. */
export function mapsReasonText(reason: MapReason): string {
  switch (reason.kind) {
    case 'game_updated': return tp(reason.sheets.length, {
      one: 'Deadlock was updated and changed {count} picture sheet the map textures file holds. This version of the app does not know where its pictures are now: Apply map texture changes writes the file again without it, and its pictures show the game’s own.',
      other: 'Deadlock was updated and changed {count} picture sheets the map textures file holds. This version of the app does not know where their pictures are now: Apply map texture changes writes the file again without them, and their pictures show the game’s own.',
    });
    case 'sheets_ready': return tp(reason.sheets.length, {
      one: 'The game changed {count} picture sheet that your map texture changes are on, and the app knows where its pictures are now. Apply map texture changes paints yours on it.',
      other: 'The game changed {count} picture sheets that your map texture changes are on, and the app knows where their pictures are now. Apply map texture changes paints yours on them.',
    });
    case 'mod_removed': return tp(reason.mods.length, { one: 'A change of {projects} was taken back, but it is still in the file, so it still shows in the game until you apply the map texture changes.', other: 'Changes of {projects} were taken back, but they are still in the file, so they still show in the game until you apply the map texture changes.' }, { projects: named(reason.mods) });
    case 'missing_or_changed': return t('The map textures file is not in the addons folder, or something other than this app changed it. Your map texture changes may not show until you apply them.');
    case 'install_stopped': return reason.mods.length
      ? tp(reason.mods.length, { one: 'Map texture changes of {projects} are applied, but not in the file yet (a write stopped). They do not show until you apply the map texture changes.', other: 'Map texture changes of {projects} are applied, but not in the file yet (a write stopped). They do not show until you apply the map texture changes.' }, { projects: named(reason.mods) })
      : t('A write of the map textures file was stopped. Apply the map texture changes so it holds every applied change.');
  }
}
export const mapsSwitchedOffText = () => t('It is switched off in your mod manager. Your map texture changes do not show in the game until you switch it on again; the app leaves the file alone.');
/** The state column of the map textures file's row (the items file's words). */
export function mapsState(check: MapCheck | null): { label: string; tone: 'ready' | 'attention' | 'neutral' } {
  switch (check?.state) {
    case 'out_of_line': return missing(check) ? { label: t('Missing or changed'), tone: 'attention' } : { label: t('Out of date'), tone: 'attention' };
    case 'switched_off': return { label: t('Switched off in a mod manager'), tone: 'neutral' };
    case 'unknown': case undefined: return { label: t('Not checked'), tone: 'neutral' };
    default: return { label: t('Up to date'), tone: 'ready' };
  }
}

/** The line under a write (its result or its failure). */
export function MapsLine() {
  const { check, line, error } = useMapTexturesFile();
  return <WriteLine file="maps" line={line} stale={mapsOutOfLine(check)} error={error}/>;
}

/** The notice above the Installed mods list and on Extras → Map textures: title, one reason per case, the
 * button. `line`: also the last write's line (off where the page shows that line already). */
export function MapTexturesNotice({ busy = false, line = true }: { busy?: boolean; line?: boolean }) {
  useT();
  const { check, working, line: said } = useMapTexturesFile();
  const written = line ? <MapsLine/> : null;
  if (!mapTexturesOn() || !check || check.state === 'none' || check.state === 'in_line') return written;
  // The refused write above (or on the page's own bar) gives the same reason: it stands once.
  if (check.state === 'unknown' && isRefusal(said) && isUnread(said) && isUnread(check.doubt)) return written;
  if (check.state === 'unknown') return <>{written}<p className="hint tags-line" role="status">{t('The map textures file could not be checked: {reason}', { reason: doubtText('maps', check.doubt) })}</p></>;
  const off = check.state === 'switched_off';
  return <>
    <div className={`tags-notice${off ? ' off' : ''}`} role="status">
      <span className="tags-notice-mark" aria-hidden="true">{off ? '—' : '!'}</span>
      <div className="tags-notice-text">
        <strong>{mapsNoticeTitle(check)}</strong>
        {off ? <p>{mapsSwitchedOffText()}</p> : check.reasons.map(reason => <p key={reason.kind}>{mapsReasonText(reason)}</p>)}
        {!off && <small>{neverByItself()}</small>}
      </div>
      {!off && <button type="button" className="primary" disabled={busy || working} onClick={() => void rewriteMapTexturesFile()}>{working ? t('Applying…') : APPLY_MAPS()}</button>}
    </div>
    {written}
  </>;
}

/** The sidebar notification's short title while the file is out of date. */
export const mapsNotificationTitle = (check: MapCheck) => missing(check) ? t('Map textures file missing') : APPLY_MAPS();
/** The sidebar notification's content: the same reasons and button as on Installed mods. */
export function MapTexturesNotificationBody({ busy = false, go }: { busy?: boolean; go: (page: string) => void }) {
  useT();
  const { check, working, line, error } = useMapTexturesFile();
  if (!check || !mapsOutOfLine(check)) return null;
  return <>
    {check.reasons.map(reason => <p key={reason.kind}>{mapsReasonText(reason)}</p>)}
    <p>{neverByItself()}</p>
    {line && isRefusal(line) && <p className="notice-found">{refusalText('maps', line)}</p>}
    {error != null && <p className="notice-found">{shownReason(error)}</p>}
    <div className="notice-actions">
      <button type="button" className="primary" disabled={busy || working} onClick={() => void rewriteMapTexturesFile()}>{working ? t('Applying…') : APPLY_MAPS()}</button>
      <button type="button" onClick={() => go('build')}>{t('Open Installed mods')}</button>
    </div>
  </>;
}
