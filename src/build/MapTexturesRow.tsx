// i18n-area: build
// Installed mods → the app's map textures file (only while map textures are switched on): its row, and
// opened, the table of every applied map picture with the project it comes from (the same picture with the
// same content from several projects is one row naming them all), Use the game's own per row, Reset all to
// default… (two questions, as the items file's), Make a map texture pack… and the files that hold the same
// picture sheets. No sentence says which of two files the game uses.
import { useEffect, useState, type RefObject } from 'react';
import { askResetTwice } from './resetQuestions';
import { api } from '../api';
import { saveFor } from '../dialogs';
import type { InstalledMod, MapCheck, MapCounts, MapListRow, MapPicture, MapPictureList, MapSheet } from '../models';
import { m, t, tp, useLanguage, useT } from '../i18n';
import { StateLabel } from '../components/Primitives';
import { nameList } from './words';
import { megabytes, OWN_FILE } from './installedModsText';
import { APPLY_MAPS, mapsOutOfLine, mapsState, mapWrite, rewriteMapTexturesFile } from './mapTexturesCheck';
import { NOTHING_TO_PACK, PACK_NAME_NOTE, PACK_OTHER, RESET_ALL, sureQuestion } from './ItemsFileRow';
import { showMapReason } from '../extras/viewOnlyReasons';
import './itemsFile.css';

export const MAP_FILE_NAME = m('The app’s map textures file');
export const MAKE_MAP_PACK = m('Make a map texture pack…');
export const USE_GAME_OWN = m('Use the game’s own');
/** The note of a sheet stored uncompressed (Rust `map_pictures::STORED_UNCOMPRESSED`), and its causes. */
export const STORED_UNCOMPRESSED = m('Stored uncompressed, about four times the game’s size');
const CAUSES: Record<string, string> = {
  'no picture compiler is set up': m('no picture compiler is set up'),
  'the picture compiler failed (Logs hold its output)': m('the picture compiler failed (Logs hold its output)'),
};

/** "4 map pictures from 2 projects". */
export function mapCountsText(counts: MapCounts): string {
  if (!counts.pictures) return t('No map texture change is applied now');
  return tp(counts.projects, { one: '{what} from {count} project', other: '{what} from {count} projects' }, { what: tp(counts.pictures, { one: '{count} map picture', other: '{count} map pictures' }) });
}

// The app's list of map pictures, asked each time it opens (no operation lease; the app keeps it while the game is the same).
let kept: MapPictureList | null = null;
/** Tests: forget the kept list. */
export function forgetMapPictureList() { kept = null; }
/** How many pictures the list offers in this version (null before it was read). */
export const mapPictureCount = () => kept ? kept.sheets.reduce((n, sheet) => n + sheet.pictures.filter(p => !p.notes.includes('unverified')).length, 0) : null;
/** The list, asked at each opening: a game update can lock a sheet or change its size. The last one is shown until
 * the answer is there, and stays when it is the same or fails (null while none was read). `error`: why the last
 * reading failed (null: it did not); `again` reads anew. */
export function useMapPictureList(): { list: MapPictureList | null; error: unknown; loading: boolean; again: () => void } {
  const [list, setList] = useState<MapPictureList | null>(kept), [error, setError] = useState<unknown>(null), [loading, setLoading] = useState(true), [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let alive = true;
    setLoading(true); setError(null);
    void Promise.resolve().then(() => api.mapPictureList(attempt > 0)).then(value => { if (JSON.stringify(value ?? null) !== JSON.stringify(kept)) kept = value ?? null; if (alive) setList(kept); })
      .catch((cause: unknown) => { if (alive) setError(cause ?? ''); }).finally(() => { if (alive) setLoading(false); });
    return () => { alive = false; };
  }, [attempt]);
  return { list, error, loading, again: () => setAttempt(n => n + 1) };
}
/** A picture of the list with its sheet. */
export function findPicture(list: MapPictureList | null, id: string): { sheet: MapSheet; picture: MapPicture } | null {
  for (const sheet of list?.sheets ?? []) {
    const picture = sheet.pictures.find(p => p.id === id);
    if (picture) return { sheet, picture };
  }
  return null;
}
/** The picture's name in the interface language. */
export const pictureLabel = (picture: MapPicture, zh: boolean) => zh ? picture.label_zh : picture.label_en;
/** A list of places as the interface says it: each group (the words before the first colon) named once, wherever its
 * places stand, groups in the order of their first place. English: "Match map: Theater ×3, Broadway: Times Square ×2;
 * Hideout, main hall: near the piano". Chinese: 、 between places, · between a lane and its district, "；" before
 * another group ("对局地图：剧院 ×3、百老汇·时代广场 ×2；藏身处大厅：…"). */
export function placesText(places: MapPicture['places'], zh: boolean): string {
  const [colon, place, group] = zh ? ['：', '、', '；'] : [': ', ', ', '; '];
  const groups = new Map<string, string[]>();
  for (const p of places) {
    const where = zh ? p.where_zh : p.where_en;
    const at = where.indexOf(colon);
    const name = at < 0 ? '' : where.slice(0, at);
    const rest = at < 0 ? where : where.slice(at + colon.length);
    const shown = (zh ? rest.replace(/：/g, '·') : rest) + (p.count > 1 ? ` ×${p.count}` : '');
    const list = groups.get(name);
    if (list) list.push(shown);
    else groups.set(name, [shown]);
  }
  return [...groups].map(([name, list]) => `${name ? `${name}${colon}` : ''}${list.join(place)}`).join(group);
}
/** Where a picture hangs, short: "Times Square ×6, Theater ×2 +1". */
export function placesShort(picture: MapPicture, zh: boolean, shown = 2): string {
  const head = placesText(picture.places.slice(0, shown), zh);
  const rest = picture.places.length - shown;
  return rest > 0 ? `${head} +${rest}` : head;
}
/** A sheet's note as the interface says it: the Rust note "Stored uncompressed…: <cause>." translated. */
export function sheetNoteText(note: string): string {
  const match = /^Stored uncompressed, about four times the game['’]s size: (.*?)\.?$/.exec(note);
  if (!match) return note;
  const cause = CAUSES[match[1]] ? t(CAUSES[match[1]]) : match[1];
  return `${t(STORED_UNCOMPRESSED)}: ${cause}.`;
}

/** The map textures file as its own row: no label, no Update, never "not made by this app". */
export function MapsOwnRow({ file, mod, check, open, disabled, toggle, pack }: {
  file: string; mod: InstalledMod | null; check: MapCheck | null; open: boolean; disabled: boolean; toggle: () => void; pack: () => void;
}) {
  const t = useT();
  const state = mapsState(check);
  const where = !mod ? check?.state === 'switched_off' ? t('Switched off by a mod manager') : t('Not found in the addons folder') : megabytes(mod.bytes);
  return <li className={`installed-row own-row items-file-row${mapsOutOfLine(check) ? ' stale' : ''}${open ? ' open' : ''}`}>
    <div className="installed-file"><b className="mono">{file}</b><small>{where}</small></div>
    <div className="installed-hero"><b>{t(MAP_FILE_NAME)}</b><span className="installed-badge">{t(OWN_FILE)}</span></div>
    <div className="installed-what"><span>{check ? mapCountsText(check.counts) : ''}</span><small>{t('Written by this app when map texture changes are applied')}</small></div>
    <div className="installed-state"><StateLabel tone={state.tone}>{state.label}</StateLabel></div>
    <div className="installed-actions">
      {/* Emphasised only while there is something to apply (the file out of date, missing or changed). */}
      <button type="button" className={mapsOutOfLine(check) ? 'primary' : undefined} disabled={disabled} title={t('Writes the map textures file again from the map texture changes applied on this PC and the game as it is now.')} onClick={() => void rewriteMapTexturesFile()}>{APPLY_MAPS()}</button>
      <button type="button" disabled={disabled || !check?.rows.length} title={check && !check.rows.length ? t(NOTHING_TO_PACK) : undefined} onClick={pack}>{t(MAKE_MAP_PACK)}</button>
      <button type="button" className="installed-details-button" aria-expanded={open} aria-controls="installed-details" onClick={toggle}>{t('Details')} <span aria-hidden="true">{open ? '▴' : '▾'}</span></button>
    </div>
  </li>;
}

/** Reset all to default…: two questions (`askResetTwice`, as the items file's), the second with what goes
 * (counted again just now). Only a plain yes to both goes on. */
async function resetAll() {
  const sure = await askResetTwice('map', t('Every changed picture goes back to the game’s own, in every match and in the hideout, and the app removes its map textures file. Your projects keep their map texture changes, marked as taken back: each can be applied again from its Map textures tab.'), async () => {
    const counts = await api.mapTexturesCounts().catch(() => null);
    return counts ? sureQuestion(counts.pictures, mapCountsText(counts)) : null;
  });
  if (!sure) return;
  await mapWrite(async () => (await api.resetMapTextures())[1]);
}

/** Make a map texture pack…: the note with the real size, and the save window. */
function PackPanel({ size, disabled, close }: { size: number; disabled: boolean; close: () => void }) {
  const t = useT();
  async function make() {
    const dest = await saveFor('map-pack', { title: t('Save the map texture pack'), defaultPath: 'pak50_dir.vpk', filters: [{ name: t('VPK archive'), extensions: ['vpk'] }] }).catch(() => null);
    if (!dest) return;
    await mapWrite(async () => {
      const pack = await api.makeMapTexturePack(dest);
      return tp(pack.entries.length, { one: 'The map texture pack was saved as {path} ({count} file).', other: 'The map texture pack was saved as {path} ({count} files).' }, { path: pack.path });
    });
  }
  return <div className="items-pack" role="group" aria-label={t(MAKE_MAP_PACK)}>
    <p>{t('Packs every map texture change applied on this PC into one mod file to give away: about {size}, as large as the app’s map textures file.', { size: megabytes(size) })}</p>
    <p>{t(PACK_OTHER)} {t(PACK_NAME_NOTE)}</p>
    <div className="row">
      <button type="button" className="primary" disabled={disabled} onClick={() => void make()}>{t('Save the pack…')}</button>
      <button type="button" className="ghost" onClick={close}>{t('Cancel')}</button>
    </div>
  </div>;
}

/** The opened map textures file: the table, the files holding the same sheets, what game updates do. */
export function MapsDetails({ file, check, expert, detailsRef, reveal, close, disabled, pack, setPack }: {
  file: string; check: MapCheck | null; expert: boolean; detailsRef: RefObject<HTMLDivElement | null>;
  reveal?: () => void; close: () => void; disabled: boolean; pack: boolean; setPack: (open: boolean) => void;
}) {
  const t = useT();
  const zh = useLanguage() === 'zh-CN';
  // Without the list a picture shows its id and no place.
  const { list } = useMapPictureList();
  const rows = check?.rows ?? [];
  const sheets = new Map((check?.sheets ?? []).map(sheet => [sheet.texture, sheet]));
  // Of one picture, how many contents differ (only then does "applied later" say anything).
  const several = (row: MapListRow) => rows.filter(r => r.picture === row.picture).length > 1;
  // The size column: a sheet's written size on the first shown row of it, "+0 MB" on the next ones.
  const sized = new Set<string>();
  const sizeText = (row: MapListRow) => {
    if (!row.shows) return '—';
    if (sized.has(row.texture)) return t('+0 MB (same sheet)');
    sized.add(row.texture);
    const bytes = sheets.get(row.texture)?.bytes ?? list?.sizes[row.texture] ?? 0;
    const onSheet = (findPicture(list, row.picture)?.sheet.pictures.length ?? 1) > 1;
    return onSheet ? t('{size} (its sheet)', { size: megabytes(bytes) }) : megabytes(bytes);
  };
  // Two projects with pictures on one sheet: the app paints both into the one sheet it writes.
  const shared = [...new Set(rows.map(r => r.texture))].some(texture => new Set(rows.filter(r => r.texture === texture).flatMap(r => r.projects.map(p => p.project))).size > 1);
  const takeBack = (row: MapListRow) => void mapWrite(() => api.takeBackMapTexture(row.projects.map(p => p.project), row.picture));
  const projectsText = (row: MapListRow) => nameList(row.projects.map(p => p.found ? p.name : t('{project} · project not found', { project: p.name })));
  const uncompressed = (check?.sheets ?? []).filter(sheet => !sheet.compressed);
  return <div className="installed-details items-file-details" id="installed-details" ref={detailsRef} role="region" aria-label={t('Details of {file}', { file })}>
    <div className="installed-details-head">
      <h3 className="mono">{file}</h3><span className="installed-badge">{t(OWN_FILE)}</span>
      <span className="installed-spacer"/>
      <button type="button" disabled={disabled || !rows.length} onClick={() => void resetAll()}>{t(RESET_ALL)}</button>
      {reveal && <button type="button" onClick={reveal}>{t('Show in folder')}</button>}
      <button type="button" className="ghost" onClick={close}>{t('Close')}</button>
    </div>
    {pack && <PackPanel size={check?.size ?? 0} disabled={disabled} close={() => setPack(false)}/>}
    {rows.length === 0 ? <p className="muted">{t('No map texture change is applied now')}</p> : <table className="items-file-table">
      <thead><tr><th>{t('Picture')}</th><th>{t('Where')}</th><th>{t('Project')}</th><th>{t('Size')}</th><th>{t('In the game')}</th><th><span className="sr-only">{t('Actions')}</span></th></tr></thead>
      <tbody>{rows.map(row => {
        const found = findPicture(list, row.picture);
        const label = found ? pictureLabel(found.picture, zh) : row.picture;
        const lost = row.projects.some(p => !p.found);
        const [x0, y0, x1, y1] = found?.picture.rect ?? [0, 0, 0, 0];
        return <tr key={`${row.picture}|${row.sha256}|${row.fit}`} className={row.shows ? '' : 'items-file-hidden'}>
          <td>{label}{row.locked && <small className="muted">{showMapReason(row.locked)}</small>}
            {expert && found && <small className="mono muted">{`${row.texture} · x ${x0}–${x1}, y ${y0}–${y1}`}</small>}</td>
          <td>{found ? placesShort(found.picture, zh) : ''}</td>
          <td className={lost ? 'items-file-gone' : ''}>{projectsText(row)}</td>
          <td>{sizeText(row)}</td>
          <td>{row.shows
            ? <span className="items-file-shows">{several(row) ? t('Shows now (applied later)') : t('Shows')}</span>
            : <span className="muted">{t('Not shown: {project}’s picture shows', { project: row.shown_by ?? '' })}</span>}</td>
          <td><button type="button" disabled={disabled} aria-label={`${t(USE_GAME_OWN)}: ${label}`} onClick={() => takeBack(row)}>{t(USE_GAME_OWN)}</button></td>
        </tr>;
      })}</tbody>
    </table>}
    {shared && <p className="items-file-other">{t('Two projects changed pictures of one sheet: the app paints both into the one sheet it writes.')}</p>}
    {uncompressed.map(sheet => <p key={sheet.texture} className="items-file-other">{`${sheet.texture.split('/').pop()}: ${megabytes(sheet.bytes)}. ${sheet.note ? sheetNoteText(sheet.note) : t(STORED_UNCOMPRESSED) + '.'}`}</p>)}
    {(check?.holders ?? []).map(holder => <p key={holder.file} className="items-file-other">{t('{file} (not made by this app) changes some of the same map pictures as the map textures file.', { file: holder.file })}</p>)}
    {expert && <p className="mono muted items-file-files">{t('each row: the sheet’s texture (materials/… or models/hideout/materials/…, .vtex_c) and the picture’s rectangle; one sheet is written once with every project’s pictures painted in')}</p>}
    <dl className="installed-kv">
      <dt>{t('Good to know')}</dt><dd><ul className="own-facts">
        <li>{t('Your map texture changes stay in your projects. A project’s changes are written into this file when you click Apply map texture changes on its Map textures tab or install its mod; when two projects change the same picture, the one applied later shows.')}</li>
        <li>{t('Use the game’s own takes one change back at once; its project keeps it, marked as taken back, and applies it again only when you ask on its Map textures tab.')}</li>
        <li>{t('When a game update changes a picture sheet and the app knows the new one, Apply map texture changes paints your pictures on it again. A sheet the app does not know yet is left out of the file: its pictures show the game’s own until a version of the app knows it.')}</li>
        <li>{t('A map texture pack you gave away cannot bring itself up to date: make it again after a game update.')}</li>
      </ul></dd>
    </dl>
  </div>;
}
