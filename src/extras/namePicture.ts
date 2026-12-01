/** The hero's name picture (`customization.name_pictures`, backend `deadlock-project
 * name_pictures.rs` and `deadlock-components name_pictures.rs`): the lettering of the hero's name
 * on the select screen, a compiled vector picture the build writes from the user's SVG. One row
 * names the game's English name picture; the build writes it and its twin for other languages.
 * Whether this version writes it is the backend's switch: the catalog offers the English picture
 * (`supported`) only when it does. Only the row helpers live here; no SVG work is done in the page. */
import type { Customization, Project } from "../models";
import type { CatalogEntry } from "../components/AssetCatalog";
import { changeCustomization } from "../components/customization";

/** One replaced name picture (backend `NamePictureRow`). */
export interface NamePictureRow {
  target: string;
  /** Absent means included. */
  enabled?: boolean;
  /** The user's `.svg` file. */
  source: string;
  original_sha256?: string;
}

/** The saved rows (an absent key or an emptied list are both "none"). */
export function savedNamePictures(project: Project): NamePictureRow[] {
  const rows = project.customization.name_pictures;
  return Array.isArray(rows) ? (rows as NamePictureRow[]) : [];
}
/** The row for the game picture `entry`, made from the SVG `source` (a file the page has checked
 * is an `.svg`). An existing row keeps whether it is included. */
export function namePictureRow(entry: CatalogEntry, source: string, existing?: NamePictureRow | null): NamePictureRow {
  return {
    target: entry.target,
    ...(existing?.enabled === false ? { enabled: false } : {}),
    source,
    ...(entry.original_sha256 ? { original_sha256: entry.original_sha256 } : {}),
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
