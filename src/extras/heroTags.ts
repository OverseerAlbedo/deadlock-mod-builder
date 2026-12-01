/** The hero's tags on the select screen (`customization.hero_tags`, backend
 * `deadlock-project hero_tags.rs` and `deadlock-components hero_tags.rs`): the three short words
 * under the hero's name in the hero grid. Rows are `{slot, enabled, text}` built field by field
 * (the backend refuses unknown keys): one row per tag 1 to 3, a tag without a row keeps the
 * game's text, the text trimmed and checked by `cleanTag` with the same rules and messages as
 * Rust `clean_tag` (a Rust test reads this file), and the key is left out of the customization
 * when the last row goes. The tags belong to the project's hero (emptied when the hero changes). */
import type { Customization, Project } from "../models";
import { changeCustomization } from "../components/customization";

export interface HeroTagRow {
  /** Which tag: 1, 2 or 3, in the order the game shows them. */
  slot: number;
  enabled: boolean;
  text: string;
}

export const MAX_HERO_TAGS = 3;
export const MAX_TAG_CHARS = 24;
export const TAG_EMPTY = "Type a tag for the hero.";
export const TAG_TOO_LONG = "A hero tag is at most 24 characters.";
export const TAG_ONE_LINE = "A hero tag is one line without control characters.";
export const TAG_REFUSED_CHAR = "A hero tag cannot hold \" \\ < > { } or %: the game's text file and text display read them as their own codes.";
export const TAG_LEADING_HASH = "A hero tag cannot start with #: the game's text file reads that as a reference to another text.";
export const TAG_SLOT = "A hero tag row names tag 1, 2 or 3.";
/** Characters a tag may not hold (Rust `item_names::REFUSED_CHARS`, the same as item names). */
export const REFUSED_CHARS = ["\"","\\","<",">","{","}","%"] as const;

/** Why the tags cannot be set (backend `hero_tags::KEYS_*`, `TEXT_MISSING`): the answer's `reason`
 * is one of these, or a sentence naming a tag the game's English text lacks. */
export const KEYS_NO_DEFINITIONS = "The game's hero definitions could not be read, so this hero's tags are not known.";
export const KEYS_NOT_LOADED = "No hero of the installed game loads this project's hero model, so its tags are not known.";
export const KEYS_DISABLED = "The installed game has this hero switched off, so it shows no tags for it.";
export const KEYS_NOT_THREE = "The game's data does not give this hero three tags.";
export const KEYS_DIFFERENT = "The game's definitions for this hero name different tags.";
export const TEXT_MISSING = "The game's hero text was not found beside the game archive (resource/localization/citadel_heroes, with an English file that holds the hero tags). Check the Deadlock folder in Settings.";
/** Installed mods' note on a package that carries the heroes text (backend `hero_tags::ONE_COPY_NOTE`). */
export const ONE_COPY_NOTE = "It carries the game's hero text file: the game uses only one mod's copy of that file, so with two such mods one mod's hero tags and texts are not shown.";

/** Rust's `char::is_control`: the Unicode Cc category (C0, DEL and C1). */
const isControl = (c: string) => {
  const code = c.codePointAt(0) ?? 0;
  return code < 0x20 || (code >= 0x7f && code <= 0x9f);
};
/** Rust's `str::trim`: Unicode White_Space at both ends. */
const SPACE = "[\\t\\n\\v\\f\\r \\u0085\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000]";
const WHITE = new RegExp(`^${SPACE}+|${SPACE}+$`, "gu");

/** The tag as it is saved (trimmed), or the reason it is refused. */
export function cleanTag(text: string): { text: string } | { error: string } {
  const trimmed = text.replace(WHITE, "");
  const chars = [...trimmed];
  if (!chars.length) return { error: TAG_EMPTY };
  if (chars.some(isControl)) return { error: TAG_ONE_LINE };
  if (chars.length > MAX_TAG_CHARS) return { error: TAG_TOO_LONG };
  if (chars.some((c) => (REFUSED_CHARS as readonly string[]).includes(c))) return { error: TAG_REFUSED_CHAR };
  if (trimmed.startsWith("#")) return { error: TAG_LEADING_HASH };
  return { text: trimmed };
}

const row = (slot: number, enabled: boolean, text: string): HeroTagRow => ({ slot, enabled, text });
const validSlot = (slot: number) => Number.isInteger(slot) && slot >= 1 && slot <= MAX_HERO_TAGS;

/** The saved rows (an absent key or an emptied list are both "none"). */
export function savedHeroTags(project: Project): HeroTagRow[] {
  const rows = project.customization.hero_tags;
  return Array.isArray(rows) ? (rows as HeroTagRow[]) : [];
}
export const heroTagOf = (rows: HeroTagRow[], slot: number) => rows.find((r) => r.slot === slot) ?? null;

/** The rows with tag `slot` set to `text`, in tag order. A new row is `{slot, enabled: true, text}`;
 * an existing row keeps whether it is included. Refused (rows unchanged, with the reason) for a
 * slot other than 1 to 3 or a text `cleanTag` refuses. */
export function withHeroTag(rows: HeroTagRow[], slot: number, text: string): { rows: HeroTagRow[]; error?: string } {
  if (!validSlot(slot)) return { rows, error: TAG_SLOT };
  const clean = cleanTag(text);
  if ("error" in clean) return { rows, error: clean.error };
  const existing = heroTagOf(rows, slot);
  const next = [...rows.filter((r) => r.slot !== slot), row(slot, existing ? existing.enabled !== false : true, clean.text)];
  return { rows: next.sort((a, b) => a.slot - b.slot) };
}
/** Switch one tag on or off (nothing happens without a row). */
export function withHeroTagEnabled(rows: HeroTagRow[], slot: number, enabled: boolean): HeroTagRow[] {
  return rows.map((r) => (r.slot === slot ? row(r.slot, enabled, r.text) : r));
}
/** The game's tag back ("Use the game's tag"): the row goes. */
export const withoutHeroTag = (rows: HeroTagRow[], slot: number) => rows.filter((r) => r.slot !== slot);
/** Pause all extras (false) / Resume all extras (true). */
export const pausedHeroTags = (rows: HeroTagRow[], enabled: boolean) => rows.map((r) => row(r.slot, enabled, r.text));
/** The project with these rows; the key is left out when there are none. */
export function withHeroTagRows(project: Project, rows: HeroTagRow[], activate: boolean): Project {
  const next = changeCustomization(project, { hero_tags: rows }, activate);
  if (rows.length) return next;
  const { hero_tags: _drop, ...customization } = next.customization;
  return { ...next, customization: customization as Customization };
}
/** Counts for the Extras page header, tab dot and Pause all. */
export function heroTagCounts(project: Project) {
  const rows = savedHeroTags(project);
  return { saved: rows.length, enabled: rows.filter((r) => r.enabled !== false).length };
}

/** `api.heroTagsState` (backend `hero_tags.rs HeroTagsState`): read-only, no lease, kept per game
 * archive, hero and heroes text folder; to be asked by the page only, never at project open. */
export interface HeroTagsState {
  /** Whether the tags can be renamed for this hero now. */
  settable: boolean;
  /** Why not (absent when they can): one of the `KEYS_*` sentences, `TEXT_MISSING`, or a missing tag. */
  reason?: string;
  /** The hero's three text keys in the game's text (`Citadel_Vindicta_HeroTag_1` …), empty when not known. */
  keys: string[];
  /** The game's English text of each tag, in order (placeholders), empty when not known. */
  tags: string[];
  /** The languages a build writes one heroes text file for. */
  languages: string[];
  /** `MAX_HERO_TAGS` and `MAX_TAG_CHARS`, as the backend has them. */
  max_tags: number;
  max_tag_chars: number;
}
