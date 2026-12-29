import { useEffect, useSyncExternalStore } from 'react';
import { ROW_TITLE } from './components/errorTitles';

/** The saved row a failure's message names, while a help button leads to it. `name`: what `row_names.rs` calls the row
 * (the game's file, else the file of the user, else its number in the saved list), a material, an attached prop's number, or a path field of Settings. */
export interface AskedRow { kind: string; name: string }
const TEXTURE = /^The texture chosen for (.+) \(\w+\) cannot be opened: /;
/** The path of Settings that a message is about: the program chosen as Blender, or a Workspace folder that gives Blender or the game's tools too long paths
 * (`Blender: it has`: a chosen file's own path, which that folder does not change). */
const WORKSPACE = /\bis too long for (?:Blender: (?!it has )|the game's tools: |Blender once copied into the workspace\b)|\bchoose a shorter Workspace folder in Settings\b/i;
/** The SDK's own folder gives the game's tools too long paths (error.rs `tools_folder`). */
const SDK = /^The Community SDK folder is too deep for the game's tools: /;
/** The game's archive chosen there could not be read (unread.rs `GAME_ARCHIVE`). */
const PAK = /\bCould not read the game archive\b/;
/** The archive below the folder chosen there, which an install and the items file read (unread.rs `INSTALLED_ARCHIVE`). */
const DEADLOCK = /\bCould not read the game's own archive in the Deadlock installation\b/;
const BLENDER = /\bas Blender in Settings\b|\bblender\.exe in Settings\b|^Blender is not found at its path in Settings\b/;
/** Is `message` about the program chosen as Blender? */
export const namesBlender = (message: string) => BLENDER.test(message);
const PROP = /\battached prop (\d+)\b/i;
const DOES_SOMETHING = ['pointerdown', 'keydown', 'wheel'];
let asked: AskedRow | null = null;
const listeners = new Set<() => void>();

function set(next: AskedRow | null) {
  if (next === asked) return;
  asked = next;
  for (const event of DOES_SOMETHING) if (next) window.addEventListener(event, forget, true); else window.removeEventListener(event, forget, true);
  listeners.forEach(listener => listener());
}
/** The page may read its list first. Once the user does something, nothing is chosen for them any more. */
const forget = () => set(null);
/** The row whose work failed with this error, where its message does not name it. */
const rowsOfErrors = new WeakMap<object, AskedRow>();
/** A list's part says of which row `error` is, before it passes it on. */
export function rowFailed(kind: string, name: string, error: unknown) { if (error && typeof error === 'object') rowsOfErrors.set(error, {kind, name}); }
/** That row, for the record of the failure (`ErrorRecord.row`). */
export const failedRow = (error: unknown): AskedRow | undefined => error && typeof error === 'object' ? rowsOfErrors.get(error) : undefined;
/** Asks the page that opens now for the row `title` (a failure's English message) names, or for `known`, the row
 * the failure is of; without either for nothing. */
export function askRow(title: string | null | undefined, known?: AskedRow) {
  const setting = WORKSPACE.test(title ?? '') ? 'workspace' : SDK.test(title ?? '') ? 'csdk' : PAK.test(title ?? '') ? 'pak' : DEADLOCK.test(title ?? '') ? 'deadlock' : BLENDER.test(title ?? '') ? 'blender' : '';
  if (setting) return set({kind: 'Setting', name: setting});
  const row = ROW_TITLE.exec(title ?? ''), material = row ? null : TEXTURE.exec(title ?? ''), prop = row || material ? null : PROP.exec(title ?? '');
  set(row ? {kind: row[1], name: row[2]} : material ? {kind: 'Material', name: material[1]} : prop ? {kind: 'Attached prop', name: prop[1]} : known ? {...known} : null);
}

/** Whether `name` (of a message) means this saved row, the `index`th of its list. */
export const isCalled = (row: { target?: string | null; source?: string | null } | null | undefined, index: number, name: string): boolean => {
  const target = row?.target?.trim(), called = target || row?.source?.trim().split(/[\\/]/).pop() || String(index + 1);
  return Boolean(row) && (called.toLowerCase() === name.toLowerCase() || index >= 0 && name === String(index + 1));
};

/** A list's part: `take` chooses the asked row of `kind` and says whether it did (false: the list is not read yet, or shows
 * something else until the next render). Then the row, `selector`, is brought into sight. Null: the list is not shown. */
export function useAskedRow(kind: string | null, selector: string, take: (name: string) => boolean) {
  const row = useSyncExternalStore(listener => { listeners.add(listener); return () => { listeners.delete(listener); }; }, () => asked);
  useEffect(() => {
    if (!row || row !== asked || row.kind !== kind || !take(row.name)) return;
    set(null);
    // After the page that opens has drawn its tab with the row in it.
    requestAnimationFrame(() => requestAnimationFrame(() => revealRow(selector)));
  });
}

/** Brings a row into sight: inside its own list, then on the page, above the bar at its foot. What is in sight stays where it is.
 * What is taller than its list shows its start. `near`: the page moves no further than needed; otherwise the row comes to the middle. */
export function revealRow(selector: string, near = false) {
  const row = document.querySelector<HTMLElement>(selector);
  if (!row) return;
  for (let box = row.parentElement; box; box = box.parentElement) {
    if (box instanceof HTMLDetailsElement) box.open = true;
    const page = box.tagName === 'MAIN';
    if (!page && (!/auto|scroll/.test(getComputedStyle(box).overflowY) || box.scrollHeight <= box.clientHeight)) continue;
    // (`--part-rest`: the strip at the edge of Mesh mapping's opened part.)
    const height = box.clientHeight - (parseFloat(box.style.getPropertyValue(page ? '--studio-foot-h' : '--part-rest')) || 0);
    const at = row.getBoundingClientRect(), top = at.top - box.getBoundingClientRect().top - box.clientTop;
    if (page) { if (top < 0 || top + at.height > height) box.scrollTop += top - (near ? top < 0 ? 0 : Math.max(0, height - at.height) : Math.max(0, (height - at.height) / 2)); return; }
    if (top < 0) box.scrollTop += top; else if (top + at.height > height) box.scrollTop += Math.min(top, top + at.height - height);
  }
}
