/** The autosaves the user answered with "Not now", and those of changes given up in words (Discard changes, Close without saving).
 * The files stay: they may be the only copy of that work. A declined one is offered again after another abnormal end, until its
 * project was opened and left with nothing unsaved: from then on it is old, as those given up are at once, and old ones are not
 * offered. A newer autosave of the same project is offered as ever. Kept on this PC. */
import type { Autosave } from './models';

const KEY = 'dmb.declinedAutosaves';
type Declined = Record<string, {saved_ms: number; old?: boolean}>;
function read(): Declined {
  try { const value: unknown = JSON.parse(localStorage.getItem(KEY) ?? '{}'); return value && typeof value === 'object' ? value as Declined : {}; } catch { return {}; }
}
function write(value: Declined) { try { localStorage.setItem(KEY, JSON.stringify(value)); } catch { /* storage unavailable */ } }

/** The newest autosave to offer; also drops what is kept about autosaves that are gone. */
export function autosaveToOffer(autosaves: readonly Autosave[]): Autosave | undefined {
  const declined = read(), kept = Object.fromEntries(Object.entries(declined).filter(([id]) => autosaves.some(autosave => autosave.id === id)));
  if (Object.keys(kept).length !== Object.keys(declined).length) write(kept);
  return autosaves.find(({id, saved_ms}) => !(kept[id]?.old && saved_ms <= kept[id].saved_ms));
}
export function declineAutosave({id, saved_ms}: Autosave) { write({...read(), [id]: {saved_ms}}); }
/** The project was left (closed, or another one opened) with nothing unsaved. */
export function leftSaved(id: string) { const declined = read(); if (declined[id] && !declined[id].old) write({...declined, [id]: {...declined[id], old: true}}); }
/** The changes that the project's autosaves up to now hold were given up. */
export function giveUpAutosaves(id: string) { write({...read(), [id]: {saved_ms: Date.now(), old: true}}); }
/** Whether the project has an autosave that was declined or given up, and whose file stays. */
export const keepsAutosave = (id: string) => id in read();
