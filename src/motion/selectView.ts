/** The camera of the hero selection screen in the hero's own space (Rust `motion::SelectionView`):
 * inches, x forward, y left, z up from the hero's origin. `fov` spans the screen's width. */
export interface SelectView {
  position: [number, number, number];
  forward: [number, number, number];
  up: [number, number, number];
  fov: number;
  near: number;
  far: number;
}

/** The screen shape the game view is drawn at. */
export const GAME_ASPECT = 16 / 9;
/** How far right of the middle the game's layout draws the scene, as a share of the screen's width. */
export const GAME_SHIFT = 75 / 1920;
/** Where the hero grid lies on that screen, as shares of its width and height. */
export const HERO_GRID = { left: 75 / 1920, top: 153 / 1080, width: 737 / 1920, height: 652 / 1080 } as const;
/** The share of the width over which the game fades the scene in from the left edge. */
export const GAME_FADE = 1 / 3 + GAME_SHIFT;

/** The up-and-down field of view, in degrees, of a camera whose `fov` degrees span the width of a
 * screen of that shape. */
export function verticalFov(fov: number, aspect = GAME_ASPECT): number {
  return 2 * Math.atan(Math.tan(fov * Math.PI / 360) / aspect) * 180 / Math.PI;
}

/** Whether the game plays a clip on the hero selection screen (hovered or picked), from the places
 * the catalog gives for it. */
export function onSelectScreen(places: readonly string[] | undefined): boolean {
  return Boolean(places?.some(place => place === 'hover' || place === 'click'));
}
