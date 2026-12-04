// Extras → Map textures (only while map textures are switched on): pictures of the map itself, the same in
// every match and in the hideout. One entry per picture (a picture on a sheet is painted into its place on
// the game's sheet), in two groups (Hideout pictures, Match map), with search and four filter chips; the
// chosen entry's panel (where it hangs, its notes, Fit / Fill / Stretch, the game's and your picture, the
// size it writes); Apply map texture changes above the list. The tab opens at once; the thumbnails fill in
// sheet by sheet. Nothing here asks the backend while the switch is off (the tab is not there).
// i18n-area: maps
import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import type { MapFit, MapPicture, MapPictureList, MapProjectState, MapSheet, MapTextureRow, Project } from "../models";
import { api } from "../api";
import { openFor } from "../dialogs";
import { m, t, tc, tp, useLanguage, useT } from "../i18n";
import { nameList } from "../build/words";
import { changeCustomization } from "../components/customization";
import { ReachBadge } from "../components/ReachBadge";
import { ReachNotice } from "../components/ReachNotice";
import { kindBadge } from "../components/reach";
import { useAcceptedNotices } from "../components/reachNotices";
import { megabytes } from "../build/installedModsText";
import { APPLY_MAPS_WORDS, MapsLine, MapTexturesNotice, mapsOutOfLine, mapWrite, refreshMapTexturesFile, useMapTexturesFile } from "../build/mapTexturesCheck";
import { findPicture, placesShort, placesText, pictureLabel, useMapPictureList } from "../build/MapTexturesRow";
import { statusSentence } from "./ItemsApply";
import "./items.css";
import "./mapTextures.css";

const MATCH = kindBadge("map_textures");
/** The file's size after applying above which the large notice shows. */
export const LARGE_BYTES = 250 * 1048576;
/** The notice before the first map texture change on this PC. */
export const MAPS_NOTICE = {
  title: m("Changes here change the map on this PC"),
  sentences: [
    m("Map textures are pictures of the map itself: the hideout’s pictures, and the posters, ads and banners of the match map. A change shows in every match and in the hideout, on any hero, for whoever plays on this PC, while it is applied."),
    m("Other players see the game’s own pictures."),
    m("They are never put into a hero mod. The app writes them, with the map texture changes of all your projects, into one map textures file of its own in the game’s addons folder."),
    m("A mod file you give to someone else does not carry them. To give them away, make a map texture pack on Installed mods."),
    m("A changed picture is written with its whole sheet, as large as the game’s own. Each entry shows its size, and the total shows before you apply."),
    m("To undo one change, click “Use the game’s own” and apply again; “Reset all to default…” on Installed mods undoes them all."),
  ],
  accept: m("Turn on map texture changes"),
  held: m("This project already has map texture changes, so it counts as accepted: they stay and can be changed, and its next install applies them. Other projects show the notice until it is accepted on this PC."),
};
/** Expert: the files the notice is about. */
const MAP_FILES = "materials/…, models/hideout/materials/… (.vtex_c)";
/** One sentence per note of the list (the companion notes come with the list in both languages). */
const NOTES: Record<string, string> = {
  crop_varies: m("A few of those places show a little less at the edges: keep faces and words away from them."),
  mixed_orientation: m("Some of its places show it mirrored (the back of a banner or of a paper): words read backwards there."),
  tiles: m("The game repeats this picture side by side across its surface: yours repeats the same way."),
  lies_flat: m("It lies flat, so you see it from above and at an angle."),
  vote_face: m("The game shows one of six stickers at this spot: yours shows when the game picks this one."),
};
const USE_OWN = m("Use the game’s own");
const FITS: [MapFit, string][] = [["fit", m("Fit")], ["fill", m("Fill")], ["stretch", m("Stretch")]];
type Group = "all" | "hideout" | "match_map";

/** Whether a picture is in this version (the list's `unverified` note leaves it out). */
const listed = (picture: MapPicture) => !picture.notes.includes("unverified");
/** The project's map rows. */
const rowsOf = (project: Project): MapTextureRow[] => project.customization.map_textures ?? [];
const fold = (value: string) => value.toLowerCase();

// The thumbnails, kept per sheet for the session (one decode per sheet in the backend).
const thumbs = new Map<string, string>();
const asked = new Set<string>();
/** Tests: forget the kept thumbnails. */
export function forgetMapThumbnails() { thumbs.clear(); asked.clear(); }
/** The backend's packed answer: per picture, u32 LE id length, the id, u32 LE PNG length, the PNG. */
export function packedThumbnails(buffer: ArrayBuffer): [string, Uint8Array][] {
  const bytes = new Uint8Array(buffer);
  const view = new DataView(buffer);
  const out: [string, Uint8Array][] = [];
  let at = 0;
  const decoder = new TextDecoder();
  while (at + 4 <= bytes.length) {
    const idLength = view.getUint32(at, true); at += 4;
    if (at + idLength + 4 > bytes.length) break;
    const id = decoder.decode(bytes.subarray(at, at + idLength)); at += idLength;
    const pngLength = view.getUint32(at, true); at += 4;
    if (at + pngLength > bytes.length) break;
    out.push([id, bytes.slice(at, at + pngLength)]); at += pngLength;
  }
  return out;
}
const pictureUrl = (data: Uint8Array | ArrayBuffer) => {
  try { return URL.createObjectURL(new Blob([data as BlobPart], { type: "image/png" })); } catch { return ""; }
};

// The user's pictures as they will be painted (the fit applied), kept per picture, file and fit: the chosen
// entry's panel puts its preview here, the list asks for the rest, one at a time.
const yoursKept = new Map<string, string>();
const yoursAsked = new Set<string>();
const yoursListeners = new Set<() => void>();
let yoursQueue: Promise<unknown> = Promise.resolve();
const yoursKey = (id: string, source: string, fit: MapFit) => `${id}\n${source}\n${fit}`;
function keepYours(key: string, url: string) { yoursKept.set(key, url); for (const listener of yoursListeners) listener(); }
/** Tests: forget the kept pictures. */
export function forgetMapYours() { yoursKept.clear(); yoursAsked.clear(); }
/** A changed entry's own picture in the list (the fit applied), from the panel's preview or asked once. */
function YoursThumb({ id, source, fit }: { id: string; source: string; fit: MapFit }) {
  const key = yoursKey(id, source, fit);
  const [, setSeen] = useState(0);
  useEffect(() => {
    const listener = () => setSeen(n => n + 1);
    yoursListeners.add(listener);
    if (!yoursKept.has(key) && !yoursAsked.has(key)) {
      yoursAsked.add(key);
      yoursQueue = yoursQueue.then(() => api.mapPicturePreview(id, source, fit, 64)).then(png => {
        const url = png && png.byteLength ? pictureUrl(png) : "";
        if (url) keepYours(key, url);
      }).catch(() => undefined);
    }
    return () => { yoursListeners.delete(listener); };
  }, [key, id, source, fit]);
  const url = yoursKept.get(key);
  return <span className="map-thumb yours">{url && <img src={url} alt=""/>}</span>;
}

/** A small drawing of how a picture fills a frame (Fit, Fill or Stretch): the frame black, the picture with a
 * circle in it, so a squeeze shows. Without the user's picture, a picture of the other shape stands in. */
export function FitDrawing({ mode, frame, picture }: { mode: MapFit; frame: [number, number]; picture: [number, number] | null }) {
  const [fw, fh] = frame;
  const [pw, ph] = picture ?? (fw > fh ? [9, 16] : [16, 9]);
  let x = 0, y = 0, w = fw, h = fh;
  if (mode !== "stretch") {
    const scale = mode === "fit" ? Math.min(fw / pw, fh / ph) : Math.max(fw / pw, fh / ph);
    w = pw * scale; h = ph * scale; x = (fw - w) / 2; y = (fh - h) / 2;
  }
  const r = 0.3 * Math.min(pw, ph);
  const height = 38, width = Math.max(12, Math.min(60, Math.round(height * fw / fh)));
  return <svg className="map-fit-drawing" width={width} height={height} viewBox={`0 0 ${fw} ${fh}`} aria-hidden="true" preserveAspectRatio="none">
    <rect width={fw} height={fh} fill="#000"/>
    <rect x={x} y={y} width={w} height={h} fill="#2a8a8a"/>
    <ellipse cx={x + w / 2} cy={y + h / 2} rx={r * w / pw} ry={r * h / ph} fill="#e5c84a"/>
  </svg>;
}

/** Fills the thumbnails sheet by sheet, in the list's order (one call at a time). */
function useThumbnails(list: MapPictureList | null): Map<string, string> {
  const [, setFilled] = useState(0);
  useEffect(() => {
    if (!list) return;
    let alive = true;
    void (async () => {
      for (const sheet of list.sheets) {
        if (!alive) return;
        if (asked.has(sheet.texture) || list.states[sheet.texture]?.state === "locked") continue;
        asked.add(sheet.texture);
        try {
          const packed = await Promise.resolve().then(() => api.mapSheetThumbnails(sheet.texture, 64));
          for (const [id, png] of packed ? packedThumbnails(packed) : []) { const url = pictureUrl(png); if (url) thumbs.set(id, url); }
        } catch { /* that sheet keeps its blank squares */ }
        if (alive) setFilled(n => n + 1);
      }
    })();
    return () => { alive = false; };
  }, [list]);
  return thumbs;
}

/** The project's map rows against what is applied on this PC: asked at once for a new project and when its
 * rows change, again when an operation ends (the question reads only). `refresh` resolves once it is in. */
function useMapsProjectState(project: Project, disabled: boolean) {
  const [state, setState] = useState<MapProjectState | null>(null);
  const projectRef = useRef(project);
  projectRef.current = project;
  const rows = JSON.stringify([project.id, rowsOf(project)]);
  const count = useRef(0);
  const refresh = useCallback((): Promise<void> => {
    const mine = ++count.current;
    return Promise.resolve().then(() => api.projectMapTexturesState(projectRef.current)).then(
      value => { if (mine === count.current) setState(value ?? null); },
      () => { if (mine === count.current) setState(null); });
  }, []);
  useEffect(() => { void refresh(); }, [rows, refresh]);
  const was = useRef(disabled);
  useEffect(() => { if (was.current && !disabled) void refresh(); was.current = disabled; }, [disabled, refresh]);
  return { state, refresh };
}

/** "2048" for a square sheet, "1024 × 4096" otherwise. */
const sheetSide = (sheet: MapSheet) => sheet.width === sheet.height ? `${sheet.width}` : `${sheet.width} × ${sheet.height}`;
/** The picture's frame upright (before the list's turn). */
function frame(picture: MapPicture): [number, number] {
  const [x0, y0, x1, y1] = picture.rect;
  const w = x1 - x0, h = y1 - y0;
  return (picture.turn ?? 0) % 180 === 90 ? [h, w] : [w, h];
}
/** "16 : 9" (exact, up to 16), or the nearest ratio of numbers up to 9 with "about". */
export function ratioText(w: number, h: number): { ratio: string; exact: boolean } {
  for (let b = 1; b <= 16; b++) for (let a = 1; a <= 16; a++) if (Math.abs(a * h - b * w) < 1e-9) return { ratio: `${a} : ${b}`, exact: true };
  let best = { a: 1, b: 1, miss: Infinity };
  for (let b = 1; b <= 9; b++) for (let a = 1; a <= 9; a++) {
    const miss = Math.abs(a / b - w / h);
    if (miss < best.miss - 1e-9) best = { a, b, miss };
  }
  return { ratio: `${best.a} : ${best.b}`, exact: false };
}
/** Square within 3 %, else wide or tall. */
const shapeWord = (w: number, h: number) => Math.abs(w / h - 1) < 0.03 ? t("square") : w > h ? t("wide") : t("tall");
function shapeOf(w: number, h: number): string {
  const { ratio, exact } = ratioText(w, h);
  return exact ? t("{shape}, {ratio}", { shape: shapeWord(w, h), ratio }) : t("{shape}, about {ratio}", { shape: shapeWord(w, h), ratio });
}
/** What each fit does to this picture in this frame. */
function fitWords(fit: MapFit, frameRatio: number, pictureRatio: number | null): string {
  const wider = pictureRatio !== null && pictureRatio > frameRatio + 0.01, taller = pictureRatio !== null && pictureRatio < frameRatio - 0.01;
  if (fit === "fit") return wider ? t("All of it shows; black bars above and below") : taller ? t("All of it shows; black bars at the sides") : t("All of it shows");
  if (fit === "fill") return wider ? t("Fills the frame; the sides are cut off") : taller ? t("Fills the frame; the top and bottom are cut off") : t("Fills the frame");
  return t("Fills the frame; squeezed to its shape");
}

interface Entry { sheet: MapSheet; picture: MapPicture }

export function MapTextures({ project, update, disabled, expert, waiting = "" }: {
  project: Project; update: (project: Project) => void; disabled: boolean; expert: boolean;
  /** Why the buttons wait while `disabled` (the words the page uses for that wait). */
  waiting?: string;
}) {
  useT();
  const zh = useLanguage() === "zh-CN";
  const list = useMapPictureList();
  const thumbnails = useThumbnails(list);
  const { check, working } = useMapTexturesFile();
  // The file's check (its sheets count in the size after applying); read only, asked once when not in yet.
  useEffect(() => { if (!check) void refreshMapTexturesFile(); }, [check]);
  const { state, refresh } = useMapsProjectState(project, disabled);
  const [query, setQuery] = useState("");
  const [group, setGroup] = useState<Group>("all");
  const [changedOnly, setChangedOnly] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);
  const [settling, setSettling] = useState(false);
  const projectRef = useRef(project);
  projectRef.current = project;
  const rows = rowsOf(project);
  const rowOf = (id: string) => rows.find(row => row.picture === id) ?? null;
  const acceptedReach = useAcceptedNotices();
  // A project that held map changes when it was opened counts as accepted (decided once per project).
  const [heldBy, setHeldBy] = useState(() => ({ id: project.id, holds: rows.length > 0 }));
  if (heldBy.id !== project.id) setHeldBy({ id: project.id, holds: rows.length > 0 });
  const held = heldBy.id === project.id && heldBy.holds;

  const entries: Entry[] = useMemo(() => (list?.sheets ?? []).flatMap(sheet => sheet.pictures.filter(listed).map(picture => ({ sheet, picture }))), [list]);
  const unlisted = (list?.sheets ?? []).reduce((n, sheet) => n + sheet.pictures.filter(p => !listed(p)).length, 0);
  // Sheets already changed: in the app's file, or by another switched-on row of this project.
  const fileSheets = new Set((check?.sheets ?? []).map(sheet => sheet.texture));
  const changedSheets = new Set(rows.filter(row => row.enabled !== false).map(row => findPicture(list, row.picture)?.sheet.texture).filter((s): s is string => Boolean(s)));
  // The first switched-on row of each sheet carries the sheet's size; a further one adds nothing.
  const firstOnSheet = new Map<string, string>();
  for (const row of rows) {
    const texture = row.enabled !== false ? findPicture(list, row.picture)?.sheet.texture : undefined;
    if (texture && !firstOnSheet.has(texture)) firstOnSheet.set(texture, row.picture);
  }
  const sizeOf = (texture: string) => list?.sizes[texture] ?? 0;
  const addsNothing = (entry: Entry) => rowOf(entry.picture.id)
    ? firstOnSheet.has(entry.sheet.texture) && firstOnSheet.get(entry.sheet.texture) !== entry.picture.id
    : changedSheets.has(entry.sheet.texture) || fileSheets.has(entry.sheet.texture);
  const sizeText = (entry: Entry) => {
    if (addsNothing(entry)) return t("+0 MB: its sheet is already changed");
    return entry.sheet.pictures.length > 1
      ? t("on a {side} sheet · {size}", { side: sheetSide(entry.sheet), size: megabytes(sizeOf(entry.sheet.texture)) })
      : `${entry.sheet.width} × ${entry.sheet.height} · ${megabytes(sizeOf(entry.sheet.texture))}`;
  };
  // The file after applying: its sheets as written, plus this project's other sheets at the game's size.
  const taken = state?.taken_back ?? [];
  const after = new Map((check?.sheets ?? []).map(sheet => [sheet.texture, sheet.bytes]));
  for (const row of rows) {
    if (row.enabled === false || taken.includes(row.picture)) continue;
    const found = findPicture(list, row.picture);
    if (found && !after.has(found.sheet.texture)) after.set(found.sheet.texture, sizeOf(found.sheet.texture));
  }
  const total = [...after.values()].reduce((sum, bytes) => sum + bytes, 0);

  const needle = fold(query.trim());
  const matches = (entry: Entry) => !needle || [entry.picture.label_en, entry.picture.label_zh, ...entry.picture.places.flatMap(p => [p.where_en, p.where_zh])].some(text => fold(text).includes(needle));
  const shown = entries.filter(entry => (group === "all" || entry.sheet.group === group) && (!changedOnly || rowOf(entry.picture.id)) && matches(entry));
  const choice = entries.find(entry => entry.picture.id === selected) ?? null;

  function setRows(next: MapTextureRow[], activate = true) { update(changeCustomization(projectRef.current, { map_textures: next }, activate)); }
  async function replace(entry: Entry) {
    const path = await openFor("map-picture", { title: t("Choose your picture for {picture}", { picture: pictureLabel(entry.picture, zh) }), multiple: false, filters: [{ name: t("PNG or JPEG picture"), extensions: ["png", "jpg", "jpeg"] }] }).catch(() => null);
    if (typeof path !== "string") return;
    const current = rowsOf(projectRef.current);
    const row = current.find(r => r.picture === entry.picture.id);
    setRows(row ? current.map(r => r === row ? { ...r, source: path } : r) : [...current, { picture: entry.picture.id, source: path }]);
  }
  const useGameOwn = (id: string) => setRows(rowsOf(projectRef.current).filter(row => row.picture !== id), false);
  function chooseFit(id: string, fit: MapFit) {
    setRows(rowsOf(projectRef.current).map(row => {
      if (row.picture !== id) return row;
      const { fit: _old, ...rest } = row;
      return fit === "fill" ? rest : { ...rest, fit };
    }));
  }
  async function apply(again: string[] = []) {
    setSettling(true);
    try {
      await mapWrite(() => api.applyProjectMapTextures(projectRef.current, again));
      await refresh();
    } finally { setSettling(false); }
  }

  const busy = working || settling;
  const pending = state?.not_applied ?? 0;
  const status = busy ? t("Applying…") : state === null ? "" : pending > 0
    ? tp(pending, { one: "{count} change not applied yet · the map textures file after applying: about {size}", other: "{count} changes not applied yet · the map textures file after applying: about {size}" }, { size: megabytes(total) })
    // Never "applied" over a taken-back line, or while the file is missing, changed or out of date (its notice says so).
    : taken.length > 0 || mapsOutOfLine(check) ? "" : rows.length > 0 ? t("Every map texture change of this project is applied.") : t("This project changes no map picture.");
  const labelOf = (id: string) => { const found = findPicture(list, id); return found ? pictureLabel(found.picture, zh) : id; };
  const bar = <div className="items-apply-bar" role="group" aria-label={t(APPLY_MAPS_WORDS)}>
    <div className="items-apply-row">
      <button type="button" className="primary" disabled={disabled || busy || rows.length === 0} onClick={() => void apply()}>{busy ? t("Applying…") : t(APPLY_MAPS_WORDS)}</button>
      <p><strong role="status">{statusSentence(status, zh)}</strong>{zh || !status ? "" : " "}{t("Writes the app’s map textures file again from the map texture changes of all your projects. No hero mod is built again.")}</p>
      {disabled && !busy && waiting && <small className="items-apply-wait" role="status">{waiting}</small>}
    </div>
    {taken.length > 0 && <div className="items-apply-row">
      <p>{tp(taken.length, { one: "Taken back on Installed mods: {pictures}. It stays out until you apply it again.", other: "Taken back on Installed mods: {pictures}. They stay out until you apply them again." }, { pictures: nameList(taken.map(labelOf)) })}</p>
      <button type="button" disabled={disabled || busy} onClick={() => void apply(taken)}>{tp(taken.length, { one: "Apply it again", other: "Apply them again" })}</button>
    </div>}
    <MapsLine/>
  </div>;
  const large = total > LARGE_BYTES && <p className="map-large" role="note">{tp(after.size, {
    one: "Large: the map textures file would be about {size} after applying ({count} changed sheet or picture). It takes that much room in the addons folder, and a map texture pack is as large. More pictures on a sheet you already changed add nothing.",
    other: "Large: the map textures file would be about {size} after applying ({count} changed sheets and pictures). It takes that much room in the addons folder, and a map texture pack is as large. More pictures on a sheet you already changed add nothing.",
  }, { size: megabytes(total) })}</p>;

  const groups: [Exclude<Group, "all">, string][] = [["hideout", t("Hideout pictures")], ["match_map", t("Match map")]];
  const chip = (value: Group, label: string) => <button type="button" key={value} className="map-chip" aria-pressed={group === value} onClick={() => setGroup(value)}>{label}</button>;
  const entryRow = (entry: Entry) => {
    const row = rowOf(entry.picture.id);
    const locked = list?.states[entry.sheet.texture]?.state === "locked";
    const companions = entry.sheet.companions.map(c => zh ? c.note_zh : c.note_en);
    return <li key={entry.picture.id} className={`map-row${selected === entry.picture.id ? " selected" : ""}${locked ? " locked" : ""}`}>
      <button type="button" className="map-row-pick" aria-pressed={selected === entry.picture.id} onClick={() => setSelected(entry.picture.id)}>
        <span className="map-thumbs" aria-hidden="true">
          <span className="map-thumb">{thumbnails.get(entry.picture.id) && <img src={thumbnails.get(entry.picture.id)} alt=""/>}</span>
          {row && <><span className="map-arrow">→</span>{row.source ? <YoursThumb id={entry.picture.id} source={row.source} fit={row.fit ?? "fill"}/> : <span className="map-thumb yours"/>}</>}
        </span>
        <span className="map-row-text">
          <b>{row && <i className="map-changed-dot" aria-hidden="true"/>}{pictureLabel(entry.picture, zh)}</b>
          <small>{placesShort(entry.picture, zh, 3)}</small>
          {locked && <small className="map-locked">{list?.states[entry.sheet.texture]?.state === "locked" ? (list.states[entry.sheet.texture] as { reason: string }).reason : ""}</small>}
        </span>
      </button>
      {companions.map(note => <small key={note} className="map-entry-note">{note}</small>)}
      <span className="map-row-side">
        <small className="map-size">{sizeText(entry)}</small>
        <span className="map-row-buttons">
          {row && <button type="button" disabled={disabled} onClick={() => useGameOwn(entry.picture.id)}>{t(USE_OWN)}</button>}
          <button type="button" disabled={disabled || locked} onClick={() => void replace(entry)}>{t("Replace…")}</button>
        </span>
      </span>
    </li>;
  };
  const layout = <div className="map-layout">
    <section className="map-library" aria-label={t("Map pictures")}>
      <div className="map-filter">
        <input type="search" aria-label={t("Search pictures, rooms or districts…")} placeholder={t("Search pictures, rooms or districts…")} value={query} onChange={event => setQuery(event.target.value)}/>
        <div className="map-chips" role="group" aria-label={t("Show")}>
          {chip("all", tc("filter", "All"))}{/* the filter word, as Installed mods has it */}
          {groups.map(([value, label]) => chip(value, label))}
          <button type="button" className="map-chip" aria-pressed={changedOnly} onClick={() => setChangedOnly(v => !v)}>{t("Changed only")}</button>
        </div>
      </div>
      {!list ? <p className="muted">{t("Reading the list of map pictures…")}</p> : <>
        {groups.map(([value, label]) => {
          const inGroup = shown.filter(entry => entry.sheet.group === value);
          if (!inGroup.length) return null;
          return <div key={value} className="map-group">
            <h3>{label}<small>{tp(inGroup.length, { one: "{count} entry", other: "{count} entries" })}</small></h3>
            <ul>{inGroup.map(entryRow)}</ul>
          </div>;
        })}
        {shown.length === 0 && <p className="muted">{t("No map picture matches.")}</p>}
        {unlisted > 0 && <details className="map-more"><summary>{t("More kinds exist: not in this version")}</summary>
          <p>{tp(unlisted, { one: "{count} more picture: where the game shows it is not checked yet.", other: "{count} more pictures: where the game shows them is not checked yet." })}</p></details>}
      </>}
    </section>
    <aside className="map-inspector" aria-label={t("Map picture")}>
      {choice ? <ChosenEntry key={choice.picture.id} entry={choice} row={rowOf(choice.picture.id)} zh={zh} expert={expert} disabled={disabled}
        thumbnail={thumbnails.get(choice.picture.id) ?? ""} sheetChanged={addsNothing(choice)}
        size={sizeOf(choice.sheet.texture)} written={(check?.sheets ?? []).find(sheet => sheet.texture === choice.sheet.texture) ?? null}
        replace={() => void replace(choice)} useOwn={() => useGameOwn(choice.picture.id)} fit={fit => chooseFit(choice.picture.id, fit)}/>
        : <p className="muted map-pick">{t("Pick a picture to see where it hangs and to replace it.")}</p>}
    </aside>
  </div>;
  const opened = acceptedReach.includes("every-match") || held;
  return <div id="extras-panel" role="tabpanel" aria-labelledby="extras-tab-maps" className="items-file-panel map-panel">
    {opened && bar}
    {opened && <MapTexturesNotice busy={disabled} line={false}/>}
    {opened && large}
    <ReachNotice kind="every-match" title={MAPS_NOTICE.title} sentences={MAPS_NOTICE.sentences} accept={MAPS_NOTICE.accept} held={held ? MAPS_NOTICE.held : null}
      files={expert ? `${check?.file ? t("the app’s map textures file {file}", { file: check.file }) : t("the app’s map textures file")} · ${MAP_FILES}` : undefined}>
      {layout}
    </ReachNotice>
  </div>;
}

/** The chosen entry's panel. */
function ChosenEntry({ entry, row, zh, expert, disabled, thumbnail, sheetChanged, size, written, replace, useOwn, fit }: {
  entry: Entry; row: MapTextureRow | null; zh: boolean; expert: boolean; disabled: boolean; thumbnail: string; sheetChanged: boolean; size: number;
  written: { compressed: boolean } | null; replace: () => void; useOwn: () => void; fit: (fit: MapFit) => void;
}) {
  useT();
  const { sheet, picture } = entry;
  const [fw, fh] = frame(picture);
  const chosen: MapFit = row?.fit ?? "fill";
  // The radio group's own name: one shared name would let another mounted copy of this panel uncheck it.
  const group = `map-fit-${useId()}`;
  const source = row?.source ?? null;
  const [game, setGame] = useState(thumbnail);
  const [yours, setYours] = useState("");
  const [own, setOwn] = useState<[number, number] | null>(null);
  useEffect(() => {
    let alive = true;
    void Promise.resolve().then(() => api.mapPicturePreview(picture.id, null, "fill", 256)).then(png => { const url = png && png.byteLength ? pictureUrl(png) : ""; if (alive && url) setGame(url); }).catch(() => undefined);
    return () => { alive = false; };
  }, [picture.id]);
  useEffect(() => {
    let alive = true;
    setYours("");
    if (!source) return;
    void Promise.resolve().then(() => api.mapPicturePreview(picture.id, source, chosen, 256)).then(png => {
      const url = png && png.byteLength ? pictureUrl(png) : "";
      if (alive) setYours(url);
      // The list's row shows the same picture.
      if (url) keepYours(yoursKey(picture.id, source, chosen), url);
    }).catch(() => undefined);
    return () => { alive = false; };
  }, [picture.id, source, chosen]);
  // The size of the user's own picture (read by the backend; the shape line needs it).
  useEffect(() => {
    let alive = true;
    setOwn(null);
    if (!source) return;
    void Promise.resolve().then(() => api.mapSourceSize(source)).then(size => { if (alive && size) setOwn([size[0], size[1]]); }).catch(() => undefined);
    return () => { alive = false; };
  }, [source]);
  const others = sheet.pictures.length - 1;
  const where = placesText(picture.places, zh);
  const hangs = picture.places.reduce((n, p) => n + p.count, 0);
  const notes = [...sheet.companions.map(c => zh ? c.note_zh : c.note_en), ...picture.notes.filter(n => NOTES[n]).map(n => t(NOTES[n]))];
  const [x0, y0, x1, y1] = picture.rect;
  const writer = !written ? t("not written yet") : written.compressed ? t("written in the game’s format by the picture compiler") : t("written uncompressed (RGBA8888)");
  return <div className="map-chosen">
    <h2>{pictureLabel(picture, zh)}</h2>
    <div className="map-chosen-head"><span className="extras-eyebrow">{t("Map picture")}</span>{MATCH && <ReachBadge kind={MATCH}/>}</div>
    {others > 0 && <p className="map-box">{tp(others, { one: "Part of a sheet of {pictures} pictures: the app paints yours into its place; the other stays the game’s.", other: "Part of a sheet of {pictures} pictures: the app paints yours into its place; the other {count} stay the game’s." }, { pictures: sheet.pictures.length })}</p>}
    {hangs > 0 && <div className="map-box">
      <p>{tp(hangs, { one: "Hangs in one place: {places}.", other: "Hangs in {count} places: {places}. One change shows in all {count}." }, { places: where })}</p>
      {notes.map(note => <p key={note} className="map-note">{note}</p>)}
    </div>}
    {hangs === 0 && notes.map(note => <p key={note} className="map-box map-note">{note}</p>)}
    <div className="map-pair">
      <figure><span className="map-frame">{game && <img src={game} alt=""/>}</span><figcaption>{t("The game’s")}</figcaption></figure>
      <figure><span className="map-frame">{yours && <img src={yours} alt=""/>}</span><figcaption>{source ? t("Yours ({fit})", { fit: t(FITS.find(([k]) => k === chosen)![1]) }) : t("Yours")}</figcaption></figure>
    </div>
    <div className="map-box">
      <p>{own ? t("The frame is {frame} ({frameShape}). Your picture is {picture} ({pictureShape}).", { frame: `${fw} × ${fh}`, frameShape: shapeOf(fw, fh), picture: `${own[0]} × ${own[1]}`, pictureShape: shapeOf(own[0], own[1]) })
        : t("The frame is {frame} ({frameShape}).", { frame: `${fw} × ${fh}`, frameShape: shapeOf(fw, fh) })}</p>
      <div className="map-fits" role="radiogroup" aria-label={t("How your picture fills the frame")}>
        {FITS.map(([value, label]) => <label key={value} className={chosen === value ? "on" : ""}>
          <input type="radio" name={group} checked={chosen === value} disabled={disabled || !row} onChange={() => fit(value)}/>
          <FitDrawing mode={value} frame={[fw, fh]} picture={own}/>
          <span><b>{t(label)}{value === "fill" && <small>{zh ? `（${t("default")}）` : ` (${t("default")})`}</small>}</b><small>{fitWords(value, fw / fh, own ? own[0] / own[1] : null)}</small></span>
        </label>)}
      </div>
    </div>
    <p className="map-box">{sheetChanged ? t("+0 MB: its sheet is already changed")
      : others > 0 ? t("Writes its whole sheet: {side}, about {size}. Other pictures of this sheet then add nothing.", { side: `${sheet.width} × ${sheet.height}`, size: megabytes(size) })
        : t("Writes the whole picture: {side}, about {size}.", { side: `${sheet.width} × ${sheet.height}`, size: megabytes(size) })}</p>
    <div className="map-acts">
      <button type="button" disabled={disabled} onClick={replace}>{t("Replace…")}</button>
      {row && <button type="button" disabled={disabled} onClick={useOwn}>{t(USE_OWN)}</button>}
    </div>
    {expert && <p className="mono muted map-expert">{[sheet.material, sheet.texture, `${sheet.width} × ${sheet.height}`, writer, others > 0 ? `x ${x0}–${x1}, y ${y0}–${y1}` : "", ...sheet.companions.map(c => `${c.input}: ${c.texture}`)].filter(Boolean).join(" · ")}</p>}
  </div>;
}
