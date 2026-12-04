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
/** The hero's area in the game (Rust `name_area::GameArea`); `space` is the width of the select
 * screen's info box, which holds the hero badge and the name side by side. */
export interface GameArea extends FullArea { space: number; read: boolean }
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

export const UNDER_TAGS = m('Moved down, the name goes under the tags: the game draws the tags over it.');
/** Said under the drawing: the game fits the name into its space, whatever the area asks. */
export const FIXED_SPACE = m('The game fits the name into a fixed space {space} wide, so the largest sizes can show smaller than their numbers: a move to the right comes off the name’s width, and the hero badge, when the game shows it, takes room beside the name.');
export const SAME_AREA = m('The same area is used for the hero’s name before and after a match, on the hero’s first showing and during play; the shop keeps the game’s.');

/** The saved values (absent and empty are both "the game's"). */
export function savedNameArea(project: Project): NameAreaValues {
  return project.customization.name_area ?? {};
}
/** The area shown: the saved values, the game's for the rest. */
export function shownArea(saved: NameAreaValues, game: FullArea): FullArea {
  return { height: saved.height ?? game.height, width: saved.width ?? game.width, bottom: saved.bottom ?? game.bottom, left: saved.left ?? game.left };
}
/** The ends of `key`: the limits, the width no wider than the game's space. */
function ends(key: AreaKey, limits: AreaLimits, game: Game): [number, number] {
  const [low, high] = limits[key];
  return key === 'width' && game.space !== undefined ? [low, Math.max(low, Math.min(high, game.space))] : [low, high];
}
/** The ends a slider offers: the limits (the width within the game's space), widened to the game's
 * own value when it lies outside them. */
export function sliderEnds(key: AreaKey, limits: AreaLimits, game: Game): [number, number] {
  const [low, high] = ends(key, limits, game);
  return [Math.min(low, game[key]), Math.max(high, game[key])];
}
/** How wide the game draws the name at most: the area's width within the space, less the move to the
 * right (the move is a space at the name's left inside the area). */
export function nameRoom(area: FullArea, space?: number): number {
  return Math.max(0, Math.min(area.width, space ?? area.width) - area.left);
}
/** Whole values within the limits (the width within the game's space); a value outside them is kept only when it is the game's own. */
export function clampArea(area: FullArea, limits: AreaLimits, game: Game): FullArea {
  const out = { ...area };
  for (const key of AREA_KEYS) {
    const value = Math.round(area[key]);
    const [low, high] = ends(key, limits, game);
    out[key] = value === game[key] ? value : Math.min(high, Math.max(low, value));
  }
  return out;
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
/** The ready-made area the shown area is, if any. */
export function presetOf(area: FullArea, list: Preset[]): PresetId | null {
  return list.find(p => AREA_KEYS.every(key => p.area[key] === area[key]))?.id ?? null;
}
