// i18n-area: items
// Extras → Items while the items file is switched on: the notice before the first item change (the
// ReachNotice of "Every hero"), Apply item changes with how many of this project's changes are not
// applied yet, the changes taken back on Installed mods with a way to apply them again, and the line
// for a project whose installed mod was built by an earlier version with its item changes inside.
import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from '../api';
import type { ItemsProjectState, Project } from '../models';
import { m, t, tp, useLanguage, useT } from '../i18n';
import { Explain } from '../studio/Explanations';

/** An Apply bar's status before its explaining sentence: in Chinese it ends with "。" and no space follows it. */
export function statusSentence(status: string, zh: boolean): string {
  return zh && status && !/[。！？…]$/.test(status) ? `${status}。` : status;
}
import { shownItem } from '../i18n/gameNames';
import { nameList } from '../build/words';
import { itemsFileOn } from '../build/itemsFileSwitch';
import { ItemsLine, itemsOutOfLine, itemsWrite, useItemsFile } from '../build/itemsFileCheck';
import { isRefusal } from '../build/writeFailure';
import type { ItemCatalog } from './itemCatalog';
import { savedItemNames } from './itemNames';

/** The notice before the first item change on this PC: the sentences of this packing. */
export const ITEMS_NOTICE = {
  title: m('Changes here are for every hero'),
  sentences: [
    m('Item pictures and item names are the same for every hero. What you change here shows on every hero, in every match, while it is applied.'),
    m('They are never put into this project’s mod file. The app writes them, with the item changes of all your projects, into one items file of its own in the game’s addons folder.'),
    m('A mod file you give to someone else does not carry them. To give them away, make an item pack on Installed mods.'),
    m('To undo one change, remove it here and apply the item changes, or use “Back to the game’s own” on Installed mods; “Reset all to default…” there undoes them all.'),
  ],
  accept: m('Turn on item changes'),
  held: m('This project already has item changes, so it counts as accepted: they stay and can be changed, and its next install applies them. Other projects show the notice until it is accepted on this PC.'),
};
/** A project whose installed mod still carries its item changes (built by an earlier version). */
export const OLDER_BUILD = m('This project’s mod {file} was built by an earlier version with its item changes inside: they keep working, and its next build and install moves them into the items file.');

/** The project's item rows against what is applied on this PC, asked at once for a new project (a copy
 * for another hero too) and when its rows change, again when an operation ends (nothing while the switch
 * is off). The question reads only and takes no operation lease, so it is asked during an operation too.
 * `refresh` resolves once the answer is in. */
export function useItemsProjectState(project: Project, disabled: boolean) {
  const [state, setState] = useState<ItemsProjectState | null>(null);
  const projectRef = useRef(project);
  projectRef.current = project;
  const rows = JSON.stringify([project.id, project.customization.item_icons ?? [], savedItemNames(project)]);
  const asked = useRef(0);
  const refresh = useCallback((): Promise<void> => {
    if (!itemsFileOn()) return Promise.resolve();
    const mine = ++asked.current;
    return Promise.resolve().then(() => api.projectItemsState(projectRef.current)).then(
      value => { if (mine === asked.current) setState(value ?? null); },
      () => { if (mine === asked.current) setState(null); });
  }, []);
  useEffect(() => { void refresh(); }, [rows, refresh]);
  // An operation that ended may have applied or taken back changes of this project.
  const was = useRef(disabled);
  useEffect(() => { if (was.current && !disabled) void refresh(); was.current = disabled; }, [disabled, refresh]);
  return { state, refresh };
}

const fold = (value: string) => value.toLowerCase();
/** An item a picture path or item token names, as the game shows it in the interface language. */
function itemLabel(key: string, catalog: ItemCatalog | null): string {
  for (const entry of catalog?.items ?? []) {
    if (fold(entry.target) === fold(key)) return shownItem(entry.items[0], entry.names[0] ?? entry.label);
    const at = entry.items.findIndex(token => fold(token) === fold(key));
    if (at >= 0) return shownItem(entry.items[at], entry.names[at] ?? key);
  }
  return shownItem(key, key.split('/').pop() ?? key);
}

/** Above the items once the notice is accepted (or the project holds item changes): Apply item changes,
 * what is not applied yet, and the changes taken back on Installed mods. */
export function ItemsApplyBar({ project, disabled, catalog, state, refresh, waiting = '' }: {
  project: Project; disabled: boolean; catalog: ItemCatalog | null; state: ItemsProjectState | null; refresh: () => Promise<void>;
  /** Why the buttons wait while `disabled` (the words the page uses for that wait). */
  waiting?: string;
}) {
  useT();
  const { working, check, line } = useItemsFile();
  const zh = useLanguage() === 'zh-CN';
  // From the click until the new state is in: the old count would read as if nothing happened.
  const [settling, setSettling] = useState(false);
  const pending = state?.not_applied ?? 0;
  const taken = state?.taken_back ?? [];
  const rows = (project.customization.item_icons ?? []).length + savedItemNames(project).length;
  async function apply(again: string[] = []) {
    setSettling(true);
    try {
      await itemsWrite(() => api.applyProjectItems(project, again));
      await refresh();
    } finally { setSettling(false); }
  }
  const busy = working || settling;
  // With a change taken back, or the file missing, changed or out of date (its notice says so), "every change is
  // applied" would contradict the line under it.
  const status = busy ? t('Applying…') : state === null ? '' : pending > 0 ? tp(pending, { one: '{count} change not applied yet', other: '{count} changes not applied yet' })
    // Nor while the file could not be checked, or was not written just now.
    : taken.length > 0 || itemsOutOfLine(check) || check?.state === 'unknown' || isRefusal(line) ? '' : rows > 0 ? t('Every item change of this project is applied.') : t('This project changes no item.');
  return <div className="items-apply-bar" role="group" aria-label={t('Apply item changes')}>
    <div className="items-apply-row">
      <button type="button" className="primary" disabled={disabled || busy || rows === 0} onClick={() => void apply()}>{busy ? t('Applying…') : t('Apply item changes')}</button>
      <p>
        <strong role="status">{statusSentence(status, zh)}</strong>{zh || !status ? '' : ' '}
        <Explain>{t('Writes the app’s items file again from the item changes of all your projects. No hero mod is built again.')}</Explain>
      </p>
      {disabled && !busy && waiting && <small className="items-apply-wait" role="status">{waiting}</small>}
    </div>
    {taken.length > 0 && <div className="items-apply-row">
      <p>{tp(taken.length, { one: 'Taken back on Installed mods: {items}. It stays out until you apply it again.', other: 'Taken back on Installed mods: {items}. They stay out until you apply them again.' }, { items: nameList(taken.map(key => itemLabel(key, catalog))) })}</p>
      <button type="button" disabled={disabled || busy} onClick={() => void apply(taken)}>{tp(taken.length, { one: 'Apply it again', other: 'Apply them again' })}</button>
    </div>}
    <ItemsLine/>
  </div>;
}
