import { describe, expect, it } from "vitest";
import { OUTLINE_SECOND, outlineSelection } from "./colorPixels";

/** A selection map of `width` × `height` pixels where `selected(x, y)` holds, as RGBA weights. */
function map(width: number, height: number, selected: (x: number, y: number) => boolean) {
  const data = new Uint8ClampedArray(width * height * 4);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    const at = (y * width + x) * 4;
    data[at] = data[at + 1] = data[at + 2] = selected(x, y) ? 255 : 0;
    data[at + 3] = 255;
  }
  return data;
}
const red = (data: Uint8ClampedArray, width: number, x: number, y: number) => data[(y * width + x) * 4];

describe("Colors: the outline of what a click would recolor", () => {
  it("keeps the border, dims one pixel further in and leaves the inside faint", () => {
    // A block of 5 × 5 pixels in a map of 9 × 9.
    const data = map(9, 9, (x, y) => x >= 2 && x <= 6 && y >= 2 && y <= 6);
    outlineSelection(data, 9, 9, 0.1);
    const second = Math.round(OUTLINE_SECOND * 255);
    expect(red(data, 9, 0, 0)).toBe(0);
    expect(red(data, 9, 1, 4)).toBe(0);
    expect(red(data, 9, 2, 2)).toBe(255);
    expect(red(data, 9, 2, 4)).toBe(255);
    expect(red(data, 9, 6, 6)).toBe(255);
    expect(red(data, 9, 3, 3)).toBe(second);
    expect(red(data, 9, 3, 4)).toBe(second);
    expect(red(data, 9, 4, 4)).toBe(Math.round(0.1 * 255));
    // Every channel carries the weight and the map stays opaque.
    const at = (4 * 9 + 2) * 4;
    expect([data[at + 1], data[at + 2], data[at + 3]]).toEqual([255, 255, 255]);
  });
  it("treats weights under a half as not selected", () => {
    const data = map(5, 5, () => false);
    for (let i = 0; i < data.length; i += 4) data[i] = data[i + 1] = data[i + 2] = 100;
    outlineSelection(data, 5, 5, 0.1);
    expect([...data].filter((_, i) => i % 4 === 0).every((value) => value === 0)).toBe(true);
  });
  it("has no edge at the map's own border, where the texture repeats", () => {
    // Two whole rows selected: their ends meet around the map, so only the rows' long sides are a border.
    const data = map(6, 6, (_, y) => y === 2 || y === 3);
    outlineSelection(data, 6, 6, 0.1);
    for (let x = 0; x < 6; x++) {
      expect(red(data, 6, x, 2)).toBe(255);
      expect(red(data, 6, x, 3)).toBe(255);
      expect(red(data, 6, x, 1)).toBe(0);
    }
    // A map selected everywhere has no border at all.
    const all = map(4, 4, () => true);
    outlineSelection(all, 4, 4, 0.2);
    expect(red(all, 4, 0, 0)).toBe(Math.round(0.2 * 255));
    expect(red(all, 4, 3, 3)).toBe(Math.round(0.2 * 255));
  });
});
