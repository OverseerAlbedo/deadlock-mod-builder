// i18n-area: extras
import type { CatalogEntry, PictureGroup } from "../components/AssetCatalog";
import type { ResourceReplacement } from "../models";
import { m } from "../i18n";
import { FILE_GONE, isFileGone } from "./goneFiles";
import { NOT_A_PICTURE_STATUS, isUnreadablePicture } from "./pictureChecks";
import { showPictureName, showPicturePlace } from "./pictureTexts";
export type ExtraKind = "icons" | "audio" | "effects";
export interface ExtraPreviewRequest {
  hero_path: string;
  target: string;
  /** `items`: the game's item pictures (Extras → Items), not the hero's catalog. */
  kind: ExtraKind | "materials" | "items";
  source?: string;
  fit?: string;
  audio_fit?: string;
  max_dimension?: number;
  /** The name picture: how it sits in the hero's name area. */
  name_layout?: import("./namePicture").NameLayout;
  /** The name picture: the project's own name area (absent: the game's). */
  name_area?: import("../selectscreen/heroNameArea").NameAreaValues;
}
export interface ExtraMedia {
  mime_type: string;
  details: Record<string, unknown>;
  bytes: ArrayBuffer;
}
export interface AssetItem {
  entry: CatalogEntry;
  index: number;
  row?: ResourceReplacement;
  missing: boolean;
  key: string;
}
export const extraKinds: ExtraKind[] = ["icons", "audio", "effects"];
export const specs = {
  icons: {
    title: m("Icons"),
    singular: "icon",
    icon: "image",
    sourceKind: "icon",
    formats: "PNG · JPG",
    extensions: ["png", "jpg", "jpeg"],
    description: m("Portraits, abilities and character artwork."),
  },
  audio: {
    title: m("Sounds"),
    singular: "sound",
    icon: "audio",
    sourceKind: "audio",
    formats: "WAV · MP3 · FLAC · OGG · VSND",
    extensions: ["wav", "mp3", "flac", "ogg", "vsnd_c"],
    description: m("Voices, abilities and other character sounds."),
  },
  effects: {
    title: m("Effects"),
    singular: "effect",
    icon: "sparkles",
    sourceKind: "effect",
    formats: "Compiled VPCF",
    extensions: ["vpcf_c"],
    description: m("Particle effects and their game dependencies."),
  },
} as const;
export function assetItems(
  entries: CatalogEntry[],
  rows: ResourceReplacement[],
): AssetItem[] {
  const indexes = new Map<string, number>();
  rows.forEach((row, index) => {
    const key = (row.target ?? "").toLowerCase();
    if (!indexes.has(key) || row.enabled !== false) indexes.set(key, index);
  });
  const represented = new Set(
    entries.map((entry) => indexes.get(entry.target.toLowerCase())),
  );
  return [
    ...entries.map((entry) => {
      const index = indexes.get(entry.target.toLowerCase()) ?? -1;
      return {
        entry,
        index,
        row: rows[index],
        missing: false,
        key: entry.target,
      };
    }),
    ...rows.flatMap((row, index) =>
      represented.has(index)
        ? []
        : [
            {
              entry: {
                path: row.target ?? "",
                target: row.target ?? "",
                label: row.target?.split("/").pop() || "Unassigned replacement",
                supported: false,
              },
              index,
              row,
              missing: true,
              key: `saved:${index}`,
            },
          ],
    ),
  ];
}
/** Two game paths name the same file (case-blind, either slash). */
export const sameTarget = (a: string, b: string) =>
  a.replace(/\\/g, "/").toLowerCase() === b.replace(/\\/g, "/").toLowerCase();
/** The hero's roster picture in the icons catalog: the row Rust marks `select_screen: "roster"`
 * (`icon_catalog::select_screen_pictures`), or null. */
export const rosterEntry = (catalog: { icons?: CatalogEntry[] } | null | undefined) =>
  catalog?.icons?.find((entry) => entry.select_screen === "roster") ?? null;
/** The hero's ability pictures, edited on the Select screen page: the rows Rust marks
 * `select_screen: "ability"` (`icon_catalog::select_screen_pictures`: each ability's own picture), in
 * the order of their places. The other pictures an ability reaches (a buff icon) are not marked and
 * stay in Icons. */
export const abilityPictures = (catalog: { icons?: CatalogEntry[] } | null | undefined) =>
  (catalog?.icons ?? [])
    .filter((entry) => entry.select_screen === "ability")
    .sort((a, b) => (a.picture?.slot ?? 0) - (b.picture?.slot ?? 0));
/** The hero's name pictures (`select_screen: "name"`). */
export const namePictures = (catalog: { icons?: CatalogEntry[] } | null | undefined) =>
  catalog?.icons?.filter((entry) => entry.select_screen === "name") ?? [];
/** The groups of the Icons list in their order, with their headings (English; drawn with `t`;
 * the hero's heading takes `{hero}`). */
export const PICTURE_GROUPS: readonly { id: PictureGroup; title: string }[] = [
  { id: "hero", title: m("{hero}’s pictures") },
  { id: "ability", title: m("Abilities") },
  { id: "weapon", title: m("Weapon") },
  { id: "other", title: m("Other pictures") },
];
/** The Icons list grouped as Rust labelled it (`picture`): the hero's pictures, the abilities in
 * their order 1 to 4, the weapon, then everything else (pictures the data does not name, saved
 * rows whose picture is gone). Inside a group, Rust's order, then the list's own. `null` when no
 * entry carries a use (a catalog of an older app): the list stays as it is. */
export function iconGroups(items: AssetItem[]): { id: PictureGroup; items: AssetItem[] }[] | null {
  if (!items.some((item) => item.entry.picture)) return null;
  const rank = (item: AssetItem) => PICTURE_GROUPS.findIndex((g) => g.id === (item.missing ? "other" : item.entry.picture?.group ?? "other"));
  const order = (item: AssetItem) => (item.missing ? Number.MAX_SAFE_INTEGER : item.entry.picture?.order ?? Number.MAX_SAFE_INTEGER);
  const sorted = items.map((item, index) => ({ item, index })).sort((a, b) => rank(a.item) - rank(b.item) || order(a.item) - order(b.item) || a.index - b.index);
  return PICTURE_GROUPS.map((g) => ({ id: g.id, items: sorted.filter(({ item }) => PICTURE_GROUPS[rank(item)].id === g.id).map(({ item }) => item) })).filter((g) => g.items.length > 0);
}
/** What the search looks through for a row: its label, its game path (also with its file name's
 * words apart, so the old labels made from file names still find it) and the user's file. */
export function searchText(item: AssetItem): string {
  const shown = `${shownAssetLabel(item.entry)} ${shownPlace(item.entry)}`;
  return `${assetLabel(item.entry)} ${item.entry.path} ${item.entry.path.replace(/[_/.]+/g, " ")} ${item.entry.picture?.place ?? ""} ${item.row?.source ?? ""} ${shown}`.toLowerCase();
}
/** A new replacement row for a picked file, as Extras writes it (the icon fit, the sound defaults). */
export function newReplacementRow(kind: ExtraKind, entry: CatalogEntry, source: string): ResourceReplacement {
  return {
    enabled: true,
    source,
    target: entry.target,
    allow_shared: false,
    ...(entry.original_sha256 ? { original_sha256: entry.original_sha256 } : {}),
    ...(kind === "icons" ? { fit: "contain" as const } : {}),
    ...(kind === "audio" ? { volume_percent: 100, audio_fit: "pad" as const } : {}),
  };
}
/** The row's name as shown: a name Rust gave from the game's data (`picture`) in the interface
 * language, any other as `assetLabel` gives it. Display and search only. */
export function shownAssetLabel(entry: CatalogEntry) {
  const label = assetLabel(entry);
  return entry.picture ? showPictureName(label, entry.picture.name_record) : label;
}
/** Where the game shows the picture (`picture.place`), in the interface language; "" without one. */
export const shownPlace = (entry: CatalogEntry) => (entry.picture ? showPicturePlace(entry.picture.place, entry.picture.place_record) : "");
export function assetLabel(entry: CatalogEntry) {
  // A label Rust made from the game's data (`picture`) is shown as it is.
  if (entry.picture && entry.label) return entry.label;
  return (
    entry.label
      .replace(/ \(potentially shared\)$/, "")
      .replace(/\.(vtex|vsnd|vpcf)(_c)?$/, "")
      .replace(/[_-]+/g, " ")
      .trim() || "Untitled asset"
  );
}
export function duration(seconds: number) {
  return `${Math.floor(seconds / 60)}:${Math.floor(seconds % 60)
    .toString()
    .padStart(2, "0")}`;
}
export function detailNumber(entry: CatalogEntry, key: string): number | null {
  const meta = entry.metadata as Record<string, unknown> | undefined;
  const value = meta?.[key];
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}
/**
 * A sound row that silences its game file (Rust `ResourceReplacement::silenced`):
 * `silence` without a file. A file wins, as an older app may have added one.
 */
export function isSilenced(row: ResourceReplacement | undefined): boolean {
  return row?.silence === true && !(row.source ?? "").trim();
}
/** The status of a saved row whose game file is not the one it was made for (a game update). */
export const GAME_CHANGED = m("Changed by a game update");
/** The status words `replacementStatus` and the Sounds rows give (identifiers, compared in
 * English); they are translated where they are drawn, with `t(status)`. */
export const STATUS_WORDS = [m("Original"), m("Paused"), m("Needs attention"), m("Silenced"), m("Replaced"), m("Changed"), m("View only"), m("Shared"), GAME_CHANGED, FILE_GONE] as const;
/** The game's file as loaded now is another than the one `saved` was made for. Without either fingerprint nothing is said. */
export const gameFileChanged = (saved: { original_sha256?: string | null } | null | undefined, now: { original_sha256?: string | null }) =>
  Boolean(saved?.original_sha256 && now.original_sha256 && saved.original_sha256 !== now.original_sha256);
/** The rows a list marks with `GAME_CHANGED`. */
export const changedByGame = (items: AssetItem[], active: boolean) => items.filter((item) => replacementStatus(item, active) === GAME_CHANGED);
/** What a list's box says first of its rows: a file that is gone, then one that is no picture (both stop a build), then a
 * game update; null for none of them. */
export function attentionOf(items: AssetItem[], active: boolean): string | null {
  const states = items.map((item) => replacementStatus(item, active));
  return [FILE_GONE, NOT_A_PICTURE_STATUS, GAME_CHANGED].find((word) => states.includes(word)) ?? null;
}
/** The saved rows with these items' rows kept for the game's files as they are loaded now: only their fingerprint is written. */
export const keepReplacements = (rows: ResourceReplacement[], items: AssetItem[]): ResourceReplacement[] =>
  rows.map((row, index) => {
    const now = items.find((item) => item.index === index)?.entry.original_sha256;
    return now ? { ...row, original_sha256: now } : row;
  });
/** The look of the badge that shows a status in an editor's head (`.extra-pill`), as the row's. */
export const statusPill = (status: string | null) =>
  status === "Replaced" || status === "Silenced" ? "ready" : status && [FILE_GONE, GAME_CHANGED, "Needs attention", NOT_A_PICTURE_STATUS].includes(status) ? "attention" : "";
export function replacementStatus(item: AssetItem, active: boolean) {
  if (!item.row) return "Original";
  if (!active || item.row.enabled === false) return "Paused";
  // A silenced sound (`silence`) has no source file.
  const silenced = isSilenced(item.row);
  if (
    item.missing ||
    !item.entry.supported ||
    (!item.row.source && !silenced && !item.row.taken) ||
    (item.entry.shared && !item.row.allow_shared)
  )
    return "Needs attention";
  // Before a game update's mark: that one asks to compare your file with the game's, which needs the file.
  if (isFileGone(item.row.source)) return FILE_GONE;
  if (gameFileChanged(item.row, item.entry)) return GAME_CHANGED;
  // A picture whose file its preview could not read (a text file named .png).
  if (isUnreadablePicture(item.row.source)) return NOT_A_PICTURE_STATUS;
  return silenced ? "Silenced" : "Replaced";
}
