// i18n-area: selectscreen
// The colours of the hero's tags and ability icons on the select screen (Rust `deadlock_project::hero_colors`,
// `customization.hero_colors`): each `#rrggbb` (saved in lower case) or absent for the game's colour.
import { m } from '../i18n';
import type { HeroTagColors, Project } from '../models';
import { parseHex } from '../extras/colorMath';
import type { Rgb } from '../extras/colorAdapter';

export type TagColorKey = keyof HeroTagColors;
/** The three colours in the page's order, with their row labels. */
export const TAG_COLOR_KEYS: readonly TagColorKey[] = ['tag_background', 'tag_words', 'ability_icons'];
export const TAG_COLOR_LABELS: Record<TagColorKey, string> = {
  tag_background: m('Tag background'),
  tag_words: m('Tag words'),
  ability_icons: m('Ability icons'),
};
/** Words against background below 3 : 1 (WCAG contrast): a plain notice, nothing is blocked. */
export const LOW_CONTRAST = m('The tag words may be hard to read on this background.');
export const CONTRAST_LIMIT = 3;
/** When the colour of a key is not known, the page draws this neutral grey for "the game's". */
export const UNKNOWN_GAME: Rgb = [0.5, 0.5, 0.5];

/** What the page needs about the hero's colours (backend `hero_colors_state`). */
export interface HeroColorsState {
  /** Whether this version of the app applies them; nothing is shown when not. */
  open: boolean;
  classes: string[];
  game: HeroTagColors;
  reason?: string;
  /** Another installed mod whose colours show for this hero now. */
  other?: string;
}

/** The saved colours (absent and empty are both "none"). */
export function savedTagColors(project: Project): HeroTagColors {
  return project.customization.hero_colors ?? {};
}
/** The project with colour `key` set to `hex` (lower case), or back to the game's (`null`). No colour left: the field goes. */
export function withTagColor(project: Project, key: TagColorKey, hex: string | null): Project {
  const next: HeroTagColors = { ...savedTagColors(project) };
  if (hex) next[key] = hex.toLowerCase(); else delete next[key];
  const customization = { ...project.customization };
  if (Object.keys(next).length) customization.hero_colors = next; else delete customization.hero_colors;
  return { ...project, customization };
}
/** The project with every colour back to the game's (the field goes). */
export function withoutTagColors(project: Project): Project {
  const { hero_colors: _drop, ...customization } = project.customization;
  return { ...project, customization: customization as Project['customization'] };
}
/** How many colours are set. */
export const tagColorCount = (project: Project) => TAG_COLOR_KEYS.filter(key => savedTagColors(project)[key]).length;

const linear = (c: number) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const luminance = ([r, g, b]: Rgb) => 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
/** The WCAG contrast ratio of two colours (1 to 21). */
export function contrast(a: Rgb, b: Rgb): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}
/** The colour shown for `key`: yours, else the game's, else null when neither is known. */
export function shownColor(saved: HeroTagColors, game: HeroTagColors, key: TagColorKey): Rgb | null {
  return parseHex(saved[key] ?? '') ?? parseHex(game[key] ?? '');
}
/** Whether the words may be hard to read: both colours known and below `CONTRAST_LIMIT`, with one of them yours. */
export function lowContrast(saved: HeroTagColors, game: HeroTagColors): boolean {
  if (!saved.tag_background && !saved.tag_words) return false;
  const back = shownColor(saved, game, 'tag_background'), words = shownColor(saved, game, 'tag_words');
  return Boolean(back && words && contrast(back, words) < CONTRAST_LIMIT);
}
