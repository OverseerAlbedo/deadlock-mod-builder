// i18n-area: build
// Installed mods → the app's items file (only while the items file is switched on): its row, and opened,
// the table of every applied item change with the project it comes from (the same change from several
// projects is one row naming them all), Back to the game's own per row, Reset all to default… (two
// warnings), Make an item pack… (pictures and names, or pictures only) and the files that hold the same
// item files. No sentence says which of two files the game uses.
import { useEffect, useRef, useState, useSyncExternalStore, type RefObject } from 'react';
import { askResetTwice } from './resetQuestions';
import { api } from '../api';
import { saveFor } from '../dialogs';
import type { InstalledMod, ItemPackKind, ItemsCheck, ItemsCounts, ItemsHolder, ItemsListRow } from '../models';
import { m, t, tp, useT } from '../i18n';
import { shownItem, useGameNames } from '../i18n/gameNames';
import type { ItemCatalog } from '../extras/itemCatalog';
import { StateLabel } from '../components/Primitives';
import { nameList } from './words';
import { megabytes, OWN_FILE } from './installedModsText';
import { APPLY_ITEMS, itemsOutOfLine, itemsState, itemsWrite, rewriteItemsFile } from './itemsFileCheck';
import './itemsFile.css';

export const ITEMS_FILE_NAME = m('The app’s items file');
export const RESET_ALL = m('Reset all to default…');
export const MAKE_PACK = m('Make an item pack…');
export const BACK_TO_GAME = m('Back to the game’s own');
/** Why a pack button is greyed: nothing applied (the items file and the map textures file). */
export const NOTHING_TO_PACK = m('Nothing is applied now, so there is nothing to pack.');
/** The pack's note, as the choice shows it. */
export const PACK_NOTE = m('Packs every item change applied on this PC into one mod file to give away. Its names files hold the game’s whole item list as it is now: after a game update that adds items, the new items show without a name there until you make the pack again.');
export const PACK_PICTURES_NOTE = m('Packs the item pictures applied on this PC into one mod file to give away, without any names file, so nothing in it falls behind after a game update.');
export const PACK_OTHER = m('On another PC it is an ordinary mod: the app there never changes or removes it.');
export const PACK_NAME_NOTE = m('The game loads only files named pakNN_dir.vpk with a two-digit number; whoever gets it may change the number, not the rest of the name.');

/** "3 item pictures and 1 item name from 2 projects". */
export function countsText(counts: ItemsCounts): string {
  if (!counts.pictures && !counts.names) return t('No item change is applied now');
  const what = [
    counts.pictures ? tp(counts.pictures, { one: '{count} item picture', other: '{count} item pictures' }) : '',
    counts.names ? tp(counts.names, { one: '{count} item name', other: '{count} item names' }) : '',
  ].filter(Boolean);
  return tp(counts.projects, { one: '{what} from {count} project', other: '{what} from {count} projects' }, { what: what.length === 2 ? t('{pictures} and {names}', { pictures: what[0], names: what[1] }) : what[0] });
}

// The game's items, asked as soon as the items file's row shows (no operation lease; the app keeps them
// per game archive), so Details names each item at once; and again each time the row or Details opens, as items read while
// the game's files could not be read lack names without a word about it. The last answer is shown until then.
interface CatalogState { catalog: ItemCatalog | null; failed: boolean }
let catalogState: CatalogState = { catalog: null, failed: false };
let catalogLoading = false;
const catalogListeners = new Set<() => void>();
function setCatalog(next: CatalogState) { catalogState = next; for (const listener of catalogListeners) listener(); }
const subscribeCatalog = (listener: () => void) => { catalogListeners.add(listener); return () => { catalogListeners.delete(listener); }; };
const useItemsCatalog = () => useSyncExternalStore(subscribeCatalog, () => catalogState);
function loadItemsCatalog() {
  if (catalogLoading) return;
  catalogLoading = true;
  if (catalogState.failed) setCatalog({ catalog: null, failed: false });
  void Promise.resolve().then(() => api.itemCatalog(false))
    .then(value => setCatalog({ catalog: value ?? null, failed: !value }), () => { if (!catalogState.catalog) setCatalog({ catalog: null, failed: true }); })
    .finally(() => { catalogLoading = false; });
}
/** Tests: forget the kept catalog. */
export function forgetItemsFileCatalog() { catalogState = { catalog: null, failed: false }; catalogLoading = false; }
const fold = (value: string) => value.toLowerCase();
/** The item a row is about, as the game shows it in the interface language ("…" while the game's items
 * load; only when they cannot be read, the picture's file name). */
function itemName(row: ItemsListRow, items: ItemCatalog | null, waiting: boolean): string {
  if (!items && waiting) return '…';
  const entries = items?.items ?? [];
  if (row.kind === 'picture') {
    const entry = entries.find(e => fold(e.target) === fold(row.key));
    if (entry) return shownItem(entry.items[0], entry.names[0] ?? entry.label);
    return row.key.split('/').pop()?.replace(/(_psd)?\.vtex_c$/i, '') ?? row.key;
  }
  for (const entry of entries) {
    const at = entry.items.findIndex(token => fold(token) === fold(row.key));
    if (at >= 0) return shownItem(entry.items[at], entry.names[at] ?? row.key);
  }
  return shownItem(row.key, row.key);
}
/** The projects of a row; a project whose file is gone is marked. */
const projectsText = (row: ItemsListRow) => nameList(row.projects.map(p => p.found ? p.name : t('{project} · project not found', { project: p.name })));
/** A loaded file holding the same files as the items file. */
function holderText(holder: ItemsHolder): string {
  const what = holder.pictures && holder.names ? t('item pictures and the item names') : holder.names ? t('the item names') : t('item pictures');
  return holder.older
    ? t('{file} (an earlier build of {project} by this app) holds the same files as the items file: {what}.', { file: holder.file, project: holder.older, what })
    : t('{file} (not made by this app) holds the same files as the items file: {what}.', { file: holder.file, what });
}

/** The items file as its own row: no label, no Update, never "not made by this app". */
export function ItemsOwnRow({ file, mod, check, open, disabled, toggle, pack }: {
  file: string; mod: InstalledMod | null; check: ItemsCheck | null; open: boolean; disabled: boolean; toggle: () => void; pack: () => void;
}) {
  const t = useT();
  useEffect(() => { loadItemsCatalog(); }, []);
  const state = itemsState(check);
  const where = !mod ? check?.state === 'switched_off' ? t('Switched off by a mod manager') : t('Not found in the addons folder') : megabytes(mod.bytes);
  return <li className={`installed-row own-row items-file-row${itemsOutOfLine(check) ? ' stale' : ''}${open ? ' open' : ''}`}>
    <div className="installed-file"><b className="mono">{file}</b><small>{where}</small></div>
    <div className="installed-hero"><b>{t(ITEMS_FILE_NAME)}</b><span className="installed-badge">{t(OWN_FILE)}</span></div>
    <div className="installed-what"><span>{check ? countsText(check.counts) : ''}</span><small>{t('Written by this app when item changes are applied')}</small></div>
    <div className="installed-state"><StateLabel tone={state.tone}>{state.label}</StateLabel></div>
    <div className="installed-actions">
      {/* Emphasised only while there is something to apply (the file out of date, missing or changed). */}
      <button type="button" className={itemsOutOfLine(check) ? 'primary' : undefined} disabled={disabled} title={t('Writes the items file again from the item changes applied on this PC and the game as it is now.')} onClick={() => void rewriteItemsFile()}>{APPLY_ITEMS()}</button>
      <button type="button" disabled={disabled || !check?.rows.length} title={check && !check.rows.length ? t(NOTHING_TO_PACK) : undefined} onClick={pack}>{t(MAKE_PACK)}</button>
      <button type="button" className="installed-details-button" aria-expanded={open} aria-controls="installed-details" onClick={toggle}>{t('Details')} <span aria-hidden="true">{open ? '▴' : '▾'}</span></button>
    </div>
  </li>;
}

/** The second question of Reset all to default… ("1 item picture … goes back", "3 … go back"); `changes`: how many. */
export const sureQuestion = (changes: number, what: string) =>
  tp(changes, { one: 'Are you sure? {what} goes back to the game’s own.', other: 'Are you sure? {what} go back to the game’s own.' }, { what });

/** Reset all to default…: two warnings, the second with what goes (counted again just now). Only a plain
 * yes to both goes on: a no, a closed dialog, any other answer and a dialog that cannot be shown cancel. */
async function resetAll() {
  const sure = await askResetTwice('items', t('Every item picture and item name applied on this PC goes back to the game’s own, and the app removes its items file. Your projects keep their item changes, marked as taken back: each can be applied again from its Items page.'), async () => {
    const counts = await api.itemsCounts().catch(() => null);
    return counts ? sureQuestion(counts.pictures + counts.names, countsText(counts)) : null;
  });
  if (!sure) return;
  await itemsWrite(async () => (await api.resetItems())[1]);
}

/** Make an item pack…: the one choice, the note, and the save window. */
function PackPanel({ disabled, close }: { disabled: boolean; close: () => void }) {
  const t = useT();
  const [kind, setKind] = useState<ItemPackKind>('pictures_and_names');
  async function make() {
    const dest = await saveFor('item-pack', { title: t('Save the item pack'), defaultPath: 'pak50_dir.vpk', filters: [{ name: t('VPK archive'), extensions: ['vpk'] }] }).catch(() => null);
    if (!dest) return;
    await itemsWrite(async () => {
      const [pack, notes] = await api.makeItemPack(dest, kind);
      const saved = tp(pack.entries.length, { one: 'The item pack was saved as {path} ({count} file).', other: 'The item pack was saved as {path} ({count} files).' }, { path: pack.path });
      return [saved, ...notes].join(' ');
    });
  }
  return <div className="items-pack" role="group" aria-label={t(MAKE_PACK)}>
    <div className="items-pack-choice" role="radiogroup" aria-label={t('What the pack holds')}>
      <label><input type="radio" name="items-pack-kind" checked={kind === 'pictures_and_names'} onChange={() => setKind('pictures_and_names')}/>{t('Pictures and names')}</label>
      <label><input type="radio" name="items-pack-kind" checked={kind === 'pictures_only'} onChange={() => setKind('pictures_only')}/>{t('Pictures only')}</label>
    </div>
    <p>{t(kind === 'pictures_only' ? PACK_PICTURES_NOTE : PACK_NOTE)}</p>
    <p>{t(PACK_OTHER)} {t(PACK_NAME_NOTE)}</p>
    <div className="row">
      <button type="button" className="primary" disabled={disabled} onClick={() => void make()}>{t('Save the pack…')}</button>
      <button type="button" className="ghost" onClick={close}>{t('Cancel')}</button>
    </div>
  </div>;
}

/** The opened items file: the table, the files holding the same item files, what game updates do. */
export function ItemsDetails({ file, check, expert, detailsRef, reveal, close, disabled, pack, setPack }: {
  file: string; check: ItemsCheck | null; expert: boolean; detailsRef: RefObject<HTMLDivElement | null>;
  reveal?: () => void; close: () => void; disabled: boolean; pack: boolean; setPack: (open: boolean) => void;
}) {
  const t = useT();
  useGameNames();
  const { catalog: items, failed } = useItemsCatalog();
  // Asked each time Details opens; a failed read is asked once more while Details is open.
  const tries = useRef(0);
  useEffect(() => {
    if (tries.current >= 2 || (tries.current > 0 && (items || !failed))) return;
    tries.current += 1;
    loadItemsCatalog();
  }, [items, failed]);
  const rows = check?.rows ?? [];
  // Of one picture or item, how many changes differ (only then does "applied later" say anything).
  const several = (row: ItemsListRow) => rows.filter(r => r.kind === row.kind && fold(r.key) === fold(row.key)).length > 1;
  const takeBack = (row: ItemsListRow) => void itemsWrite(() => api.takeBackItem(row.projects.map(p => p.project), row.kind, row.key));
  return <div className="installed-details items-file-details" id="installed-details" ref={detailsRef} role="region" aria-label={t('Details of {file}', { file })}>
    <div className="installed-details-head">
      <h3 className="mono">{file}</h3><span className="installed-badge">{t(OWN_FILE)}</span>
      <span className="installed-spacer"/>
      <button type="button" disabled={disabled || !rows.length} onClick={() => void resetAll()}>{t(RESET_ALL)}</button>
      {reveal && <button type="button" onClick={reveal}>{t('Show in folder')}</button>}
      <button type="button" className="ghost" onClick={close}>{t('Close')}</button>
    </div>
    {pack && <PackPanel disabled={disabled} close={() => setPack(false)}/>}
    {rows.length === 0 ? <p className="muted">{t('No item change is applied now')}</p> : <table className="items-file-table">
      <thead><tr><th>{t('Item')}</th><th>{t('Change')}</th><th>{t('Project')}</th><th>{t('In the game')}</th><th><span className="sr-only">{t('Actions')}</span></th></tr></thead>
      <tbody>{rows.map(row => {
        const item = itemName(row, items, !failed);
        const change = row.kind === 'picture' ? t('picture') : t('name “{name}”', { name: row.value });
        const lost = row.projects.some(p => !p.found);
        return <tr key={`${row.kind}|${row.key}|${row.value}`} className={row.shows ? '' : 'items-file-hidden'}>
          <td>{item}</td>
          <td>{change}</td>
          <td className={lost ? 'items-file-gone' : ''}>{projectsText(row)}</td>
          <td>{row.shows
            ? <span className="items-file-shows">{several(row) ? t('Shows now (applied later)') : t('Shows')}</span>
            : <span className="muted">{row.kind === 'picture' ? t('Not shown: {project}’s picture shows', { project: row.shown_by ?? '' }) : t('Not shown: {project}’s name shows', { project: row.shown_by ?? '' })}</span>}</td>
          <td><button type="button" disabled={disabled} aria-label={t('{action}: {item}, {change}', { action: t(BACK_TO_GAME), item, change })} onClick={() => takeBack(row)}>{t(BACK_TO_GAME)}</button></td>
        </tr>;
      })}</tbody>
    </table>}
    {(check?.holders ?? []).map(holder => <p key={holder.file} className="items-file-other">{holderText(holder)}</p>)}
    {expert && <p className="mono muted items-file-files">{t('each row: panorama/images/items/…vtex_c, or the item’s token in citadel_gc_mod_names_*.txt (every language)')}</p>}
    <dl className="installed-kv">
      <dt>{t('Good to know')}</dt><dd><ul className="own-facts">
        <li>{t('Your item changes stay in your projects. A project’s changes are written into this file when you click Apply item changes on its Items page or install its mod; when two projects change the same item, the one applied later shows.')}</li>
        <li>{t('Back to the game’s own takes one change back at once; its project keeps it, marked as taken back, and applies it again only when you ask on its Items page.')}</li>
        <li>{t('After a game update: a changed picture keeps replacing its item as long as the game keeps that item’s picture; an item the game adds shows the game’s own picture; a picture whose item is gone no longer shows anywhere.')}</li>
        <li>{t('The item names here are the game’s whole item list as it was when the file was written, so after an update that adds or renames items it is behind: the app notices it and says so here, and Apply item changes brings it up to date.')}</li>
        <li>{t('An item pack you gave away cannot bring itself up to date: make it again after a game update.')}</li>
      </ul></dd>
    </dl>
  </div>;
}
