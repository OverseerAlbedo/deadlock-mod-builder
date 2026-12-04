/** The hero's name picture (`customization.name_pictures`, backend `deadlock-project
 * name_pictures.rs` and `deadlock-components name_pictures.rs`): the lettering of the hero's name
 * on the select screen, a compiled vector picture the build writes from the user's SVG. One row
 * names the game's English name picture; the build writes it and its twin for other languages.
 * Whether this version writes it is the backend's switch: the catalog offers the English picture
 * (`supported`) only when it does. Only the row helpers live here; no SVG work is done in the page. */
import type { Customization, Project } from "../models";
import type { CatalogEntry } from "../components/AssetCatalog";
import { changeCustomization } from "../components/customization";

/** How the picture sits in the hero's name area (backend `NameLayout`). */
export type NameMode = "fit" | "fill" | "stretch" | "as_drawn";
export type NamePlace = "top_left" | "top" | "top_right" | "left" | "center" | "right" | "bottom_left" | "bottom" | "bottom_right";
export const NAME_MODES: NameMode[] = ["fit", "fill", "stretch", "as_drawn"];
export const NAME_PLACES: NamePlace[] = ["top_left", "top", "top_right", "left", "center", "right", "bottom_left", "bottom", "bottom_right"];
/** The size is a share of the largest, in percent. */
export const MIN_NAME_SIZE = 30;
export const FULL_NAME_SIZE = 100;
/** Only what differs from the default is saved: Fit, 100 %, the middle. */
export interface NameLayout {
  mode?: NameMode;
  size?: number;
  place?: NamePlace;
}
export interface FullNameLayout {
  mode: NameMode;
  size: number;
  place: NamePlace;
}
/** Size and place change the picture only for Fit and As drawn: Fill and Stretch cover the area. */
export const nameModeSized = (mode: NameMode) => mode === "fit" || mode === "as_drawn";
/** The way saved in `row` (or the default) with every part present. */
export function nameLayout(row: { layout?: NameLayout } | null | undefined): FullNameLayout {
  const layout = row?.layout ?? {};
  return { mode: layout.mode ?? "fit", size: layout.size ?? FULL_NAME_SIZE, place: layout.place ?? "center" };
}
/** The saved form: size and place only where they apply, only what is not the default; `undefined` for the default. */
export function savedNameLayout(layout: FullNameLayout): NameLayout | undefined {
  const sized = nameModeSized(layout.mode);
  const saved: NameLayout = {
    ...(layout.mode !== "fit" ? { mode: layout.mode } : {}),
    ...(sized && layout.size !== FULL_NAME_SIZE ? { size: Math.round(Math.min(FULL_NAME_SIZE, Math.max(MIN_NAME_SIZE, layout.size))) } : {}),
    ...(sized && layout.place !== "center" ? { place: layout.place } : {}),
  };
  return Object.keys(saved).length ? saved : undefined;
}
/** The rows with the way `layout` (the default leaves no `layout` key). */
export function withNameLayout(rows: NamePictureRow[], layout: FullNameLayout): NamePictureRow[] {
  const saved = savedNameLayout(layout);
  return rows.map(({ layout: _drop, ...row }) => (saved ? { ...row, layout: saved } : row));
}

/** One replaced name picture (backend `NamePictureRow`). */
export interface NamePictureRow {
  target: string;
  /** Absent means included. */
  enabled?: boolean;
  /** The user's `.svg` file. */
  source: string;
  original_sha256?: string;
  /** How it sits in the name area; absent means Fit at full size in the middle. */
  layout?: NameLayout;
}

/** The saved rows (an absent key or an emptied list are both "none"). */
export function savedNamePictures(project: Project): NamePictureRow[] {
  const rows = project.customization.name_pictures;
  return Array.isArray(rows) ? (rows as NamePictureRow[]) : [];
}
/** The row for the game picture `entry`, made from the SVG `source` (a file the page has checked
 * is an `.svg`). An existing row keeps whether it is included and how it sits in the name area. */
export function namePictureRow(entry: CatalogEntry, source: string, existing?: NamePictureRow | null): NamePictureRow {
  return {
    target: entry.target,
    ...(existing?.enabled === false ? { enabled: false } : {}),
    source,
    ...(entry.original_sha256 ? { original_sha256: entry.original_sha256 } : {}),
    ...(existing?.layout ? { layout: existing.layout } : {}),
  };
}
/** Include the row in the build (true) or not. An included row writes no `enabled` key. */
export function withNamePictureEnabled(rows: NamePictureRow[], enabled: boolean): NamePictureRow[] {
  return rows.map(({ enabled: _drop, ...row }) => (enabled ? row : { ...row, enabled: false }));
}
/** Pause all extras (false) / Resume all extras (true). */
export const pausedNamePictures = withNamePictureEnabled;
/** The project with these rows; the key is left out when there are none. */
export function withNamePictureRows(project: Project, rows: NamePictureRow[], activate: boolean): Project {
  const next = changeCustomization(project, { name_pictures: rows }, activate);
  if (rows.length) return next;
  const { name_pictures: _drop, ...customization } = next.customization;
  return { ...next, customization: customization as Customization };
}
/** Counts for the Extras page header and Pause all. */
export function namePictureCounts(project: Project) {
  const rows = savedNamePictures(project);
  return { saved: rows.length, enabled: rows.filter((r) => r.enabled !== false).length };
}
