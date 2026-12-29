// i18n-area: selectscreen
// The hero's name area on the select screen made larger or moved (Rust `deadlock_project::name_area`,
// `customization.name_area`): each value in the game's layout units, absent for the game's.
import { m } from '../i18n';
import type { Project } from '../models';

/** The saved values (Rust `NameArea`): height, widest, up (below 0: down) and to the right. */
export interface NameAreaValues { height?: number; width?: number; bottom?: number; left?: number }
export type AreaKey = keyof NameAreaValues;
export type FullArea = Record<AreaKey, number>;
export const AREA_KEYS: readonly AreaKey[] = ['height', 'width', 'bottom', 'left'];
/** The ends of each value (Rust `name_area::LIMITS`): as far as the game is known to show the name. */
export type AreaLimits = Record<AreaKey, [number, number]>;
/** How the game fades the hero's name (Rust `name_area::Fade`): full up to `start` percent of its
 * width, then fainter to `opacity` percent at `end` percent. */
export interface NameFade { start: number; end: number; opacity: number }
/** The hero's area in the game (Rust `name_area::GameArea`); `space` is the width of the select
 * screen's info box, which holds the hero badge and the name side by side; `fade`, the game's fade of
 * this hero's name, when it has one. */
export interface GameArea extends FullArea { space: number; read: boolean; fade?: NameFade | null }
/** The game's values, with its space where it is known. */
type Game = FullArea & { space?: number };
/** What the page needs about the hero's name area (backend `name_area_state`). */
export interface NameAreaState {
  /** Whether this version of the app applies it; nothing is shown when not. */
  open: boolean;
  classes: string[];
  game: GameArea;
  limits: AreaLimits;
  reason?: string;
  /** Another installed mod whose area shows for this hero now. */
  other?: string;
}

/** The game's usual area and the ends of each value (Rust `name_area::USUAL`, `LIMITS`): only what keeps the drawing's place
 * while the hero's own area is awaited. */
export const USUAL_AREA: NameAreaState = { open: true, classes: [], game: { height: 160, width: 500, bottom: 0, left: 0, space: 600, read: true }, limits: { height: [140, 320], width: [500, 600], bottom: [-60, 20], left: [0, 120] } };

export const UNDER_TAGS = m('Moved down, the name goes under the tags: the game draws the tags over it.');
/** Whether the hero's own area was read from the game: only then can it be changed. The saved values are those that differ
 * from the game's, so a change made against the usual area would drop or keep the wrong ones. */
export const areaKnown = (state: NameAreaState) => !state.reason && state.game.read;
/** Said where the usual area stands in for the hero's own. */
export const AREA_UNREAD = m('The game’s name area for this hero could not be read, so the usual 500 × 160 is drawn and nothing can be changed here now. A name area you saved stays as it is.');
/** Said under the drawing: the game's box for the name, and what the game does at its edge. */
export const FIXED_SPACE = m('The game draws the name in a box {space} wide, beside the hero badge when it shows one, so the width and the move to the right together end at {space}. At that edge the game squeezes the name smaller; it does not cut it off.');
/** Said under the drawing of a hero whose name the game fades. */
export const FADED = m('The game fades this hero’s name toward its right end, to {opacity}% at the end; the drawing shows the fade.');
export const SAME_AREA = m('The same area is used for the hero’s name before and after a match, on the hero’s first showing and during play; the shop keeps the game’s.');

/** The saved values (absent and empty are both "the game's"). */
export function savedNameArea(project: Project): NameAreaValues {
  return project.customization.name_area ?? {};
}
/** The area shown: the saved values, the game's for the rest. */
export function shownArea(saved: NameAreaValues, game: FullArea): FullArea {
  return { height: saved.height ?? game.height, width: saved.width ?? game.width, bottom: saved.bottom ?? game.bottom, left: saved.left ?? game.left };
}
/** The ends of `key`: the limits, fitted to the game's box: the width and the move to the right
 * (`left`, the area's) together no more than the box's width, the move no more than the box leaves
 * beside the narrowest width. */
function ends(key: AreaKey, limits: AreaLimits, game: Game, left = 0): [number, number] {
  const [low, high] = limits[key];
  if (game.space === undefined) return [low, high];
  if (key === 'width') return [low, Math.max(low, Math.min(high, game.space - left))];
  if (key === 'left') return [low, Math.max(low, Math.min(high, game.space - limits.width[0]))];
  return [low, high];
}
/** The ends a slider offers for the area `area`: the limits fitted to the game's box, widened to the
 * game's own value when it lies outside them. */
export function sliderEnds(key: AreaKey, limits: AreaLimits, game: Game, area: FullArea = game): [number, number] {
  const [low, high] = ends(key, limits, game, area.left);
  return [Math.min(low, game[key]), Math.max(high, game[key])];
}
/** How wide the game draws the name at most: the area's width, squeezed to what the game's box leaves
 * beside the move to the right (the move is a space at the area's left, in the box). */
export function nameRoom(area: FullArea, space?: number): number {
  return Math.max(0, Math.min(area.width, (space ?? Infinity) - area.left));
}
/** Whole values within the limits fitted to the game's box (the move first, then the width beside
 * it); a value outside them is kept only when it is the game's own. */
export function clampArea(area: FullArea, limits: AreaLimits, game: Game): FullArea {
  const out = { ...area };
  for (const key of ['height', 'bottom', 'left', 'width'] as AreaKey[]) {
    const value = Math.round(area[key]);
    const [low, high] = ends(key, limits, game, out.left);
    out[key] = value === game[key] ? value : Math.min(high, Math.max(low, value));
  }
  return out;
}

/** How large the game draws a picture of the shape `picture` (its page's width and height) in the
 * area: the scale that fits it whole in the area's height and the room the box leaves. */
function fitScale(area: FullArea, picture: readonly [number, number], space?: number): number {
  return Math.min(nameRoom(area, space) / picture[0], area.height / picture[1]);
}
/** The largest area for `area`'s place: as high as the limits allow and as wide as the box leaves. */
function largest(area: FullArea, limits: AreaLimits, game: Game): FullArea {
  return clampArea({ ...area, height: limits.height[1], width: limits.width[1] }, limits, game);
}
/** The name card's Size, in percent: how large the picture is drawn against the game's own area (100:
 * as large as the game's area holds it). `layoutSize` is the picture's size inside the area (30 to 100). */
export function nameSize(layoutSize: number, area: FullArea, picture: readonly [number, number], game: GameArea): number {
  return Math.round(layoutSize * fitScale(area, picture, game.space) / fitScale(game, picture, game.space));
}
/** Where the Size ends: the largest the game draws the picture in the largest area the limits and the
 * game's box allow (100 when no larger area draws it larger). */
export function nameSizeMax(area: FullArea, picture: readonly [number, number], game: GameArea, limits: AreaLimits): number {
  return Math.max(100, nameSize(100, largest(area, limits, game), picture, game));
}
/** The picture's size inside the area and the area for the Size `size`: up to 100 the picture inside the
 * game's height and width; past it the area grows with the picture, in the picture's shape, to the
 * limits; the area's place stays. */
export function sizedName(size: number, area: FullArea, picture: readonly [number, number], game: GameArea, limits: AreaLimits): { size: number; area: FullArea } {
  const whole = Math.round(size);
  const plain = { ...area, height: game.height, width: game.width };
  if (whole <= 100) return { size: Math.max(30, whole), area: plain };
  const most = largest(area, limits, game);
  const max = nameSize(100, most, picture, game);
  const wanted = Math.min(whole, max);
  // At the end, the largest the box draws it; else the Size's own scale. Whole units a little over it
  // or under it, the first that reads back as the same Size (the area in the picture's shape).
  const k = wanted === max ? fitScale(most, picture, game.space) : fitScale(game, picture, game.space) * wanted / 100;
  const near = (value: number, round: (v: number) => number) => round(value - 1e-9 * Math.sign(value));
  const tries = [Math.ceil, Math.floor].flatMap(h => [Math.ceil, Math.floor].map(w =>
    clampArea({ ...area, height: Math.max(game.height, near(k * picture[1], h)), width: Math.max(game.width, near(k * picture[0], w)) }, limits, game)));
  return { size: 100, area: tries.find(a => nameSize(100, a, picture, game) === wanted) ?? tries[0] };
}
/** The project with the area `area` (null: the game's). Only the values that differ from the game's
 * are kept; none left, the field goes. */
export function withNameArea(project: Project, area: FullArea | null, game: FullArea): Project {
  const next: NameAreaValues = {};
  if (area) for (const key of AREA_KEYS) if (area[key] !== game[key]) next[key] = area[key];
  const customization = { ...project.customization };
  if (Object.keys(next).length) customization.name_area = next; else delete customization.name_area;
  return { ...project, customization };
}
/** How many values are set (0 or 1 change for the page's count). */
export const nameAreaSet = (project: Project) => Object.keys(savedNameArea(project)).length > 0;

export type PresetId = 'game' | 'taller' | 'larger' | 'lower';
export interface Preset { id: PresetId; label: string; what: string; area: FullArea }
/** The ready-made areas, each one click: the game's, taller, larger and lower to the right, each
 * within the limits. */
export function presets(game: Game, limits: AreaLimits): Preset[] {
  const fit = (area: FullArea) => clampArea(area, limits, game);
  const plain: FullArea = { height: game.height, width: game.width, bottom: game.bottom, left: game.left };
  return [
    { id: 'game', label: m('Game’s area'), what: '', area: plain },
    { id: 'taller', label: m('Taller'), what: m('Grows upward over the hero'), area: fit({ ...plain, height: Math.max(220, game.height + 60) }) },
    { id: 'larger', label: m('Larger'), what: m('As wide as the game’s space'), area: fit({ ...plain, width: ends('width', limits, game)[1], height: Math.max(300, game.height) }) },
    { id: 'lower', label: m('Lower, to the right'), what: m('Goes under the tags'), area: fit({ ...plain, left: limits.left[1], bottom: limits.bottom[0] }) },
  ];
}
/** The tags and ability icons under the name on the game's select screen, in its layout units (the
 * select screen's, the tags' and the abilities' stylesheets; 2 screen pixels a unit at 3840 × 2160).
 * The tags flow in a row: each as wide as its word (at most 200 and its padding; a word of about seven
 * letters is 180), 11 apart, the middle one 10 lower, their backs 38 tall and 6 under the name area.
 * The four ability icons are 76 across, 99 apart, their tops 82 under the tags' tops. All centred. */
export const UNDER_NAME = {
  tag: { width: 180, height: 38, gap: 11, drop: 10, below: 6 },
  icon: { size: 76, pitch: 99, below: 82 },
} as const;
export interface Box { x: number; y: number; width: number; height: number }
export interface Ring { cx: number; cy: number; r: number }
/** The three tags and four icons under a name area centred on `centre` whose bottom is at `bottom`
 * (layout units, y down), and where the icons end. */
export function underName(centre: number, bottom: number): { tags: Box[]; icons: Ring[]; end: number } {
  const { tag, icon } = UNDER_NAME;
  const top = bottom + tag.below;
  const row = 3 * tag.width + 2 * tag.gap;
  const tags = [0, 1, 2].map(i => ({ x: centre - row / 2 + i * (tag.width + tag.gap), y: top + (i === 1 ? tag.drop : 0), width: tag.width, height: tag.height }));
  const r = icon.size / 2;
  const icons = [0, 1, 2, 3].map(i => ({ cx: centre + (i - 1.5) * icon.pitch, cy: top + icon.below + r, r }));
  return { tags, icons, end: top + icon.below + icon.size };
}
/** How wide the tags' row is, in layout units. */
export const TAG_ROW = 3 * UNDER_NAME.tag.width + 2 * UNDER_NAME.tag.gap;

/** The ready-made area the shown area is, if any. */
export function presetOf(area: FullArea, list: Preset[]): PresetId | null {
  return list.find(p => AREA_KEYS.every(key => p.area[key] === area[key]))?.id ?? null;
}
