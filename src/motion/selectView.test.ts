import { describe, expect, it } from 'vitest';
import { GAME_ASPECT, GAME_FADE, GAME_SHIFT, HERO_GRID, onSelectScreen, verticalFov } from './selectView';

describe('the game view of the hero selection screen', () => {
  it('turns a field of view across the width into the one up and down', () => {
    // 90° across a square screen is 90° up and down; across a 16:9 screen it is far less.
    expect(verticalFov(90, 1)).toBeCloseTo(90, 9);
    expect(verticalFov(90)).toBeCloseTo(2 * Math.atan(9 / 16) * 180 / Math.PI, 9);
    expect(verticalFov(65)).toBeCloseTo(39.43, 1);
    expect(verticalFov(30)).toBeLessThan(verticalFov(100));
  });
  it('is offered for the clips of that screen only', () => {
    expect(onSelectScreen(['hover'])).toBe(true);
    expect(onSelectScreen(['click', 'shop'])).toBe(true);
    expect(onSelectScreen(['shop'])).toBe(false);
    expect(onSelectScreen([])).toBe(false);
    expect(onSelectScreen(undefined)).toBe(false);
  });
  it('keeps its frame marks inside the picture', () => {
    expect(GAME_ASPECT).toBeCloseTo(16 / 9, 9);
    expect(GAME_SHIFT).toBeGreaterThan(0);
    expect(GAME_SHIFT).toBeLessThan(.1);
    expect(GAME_FADE).toBeGreaterThan(GAME_SHIFT);
    expect(GAME_FADE).toBeLessThan(.5);
    expect(HERO_GRID.left + HERO_GRID.width).toBeLessThan(.5);
    expect(HERO_GRID.top + HERO_GRID.height).toBeLessThan(1);
  });
});
