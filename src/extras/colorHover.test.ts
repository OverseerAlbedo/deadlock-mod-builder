import { describe, expect, it } from "vitest";
import { candidateFor, covers, inMask, nearColor, sameCandidate, stays } from "./colorHover";
import { pickRange, selectionAround, greySelectionAround, type Bytes } from "./colorPick";
import { selectionKey } from "./colorCoverage";

const RED: Bytes = [200, 40, 40];
const NEAR_RED: Bytes = [205, 46, 44];
const BLUE: Bytes = [40, 60, 200];
const DARK_RED: Bytes = [90, 18, 18];
const LIGHT_GREY: Bytes = [210, 210, 212];
const MID_GREY: Bytes = [110, 110, 110];
const BLACK: Bytes = [6, 6, 6];
const unit = (bytes: Bytes): [number, number, number] => [bytes[0] / 255, bytes[1] / 255, bytes[2] / 255];

describe("Colors: what a click would recolor, before the click", () => {
  it("makes the selection a pick of the same color makes", () => {
    const candidate = candidateFor("coat", RED, undefined, 0);
    expect(candidate.id).toBe("coat");
    expect(candidate.grey).toBeNull();
    expect(candidate.pieces).toBe(0);
    expect(candidate.range.part).toBeUndefined();
    expect(selectionKey(candidate.range)).toBe(selectionKey(pickRange(RED, unit(RED), [], null).range));
    const around = selectionAround(RED);
    expect(candidate.range.hue).toBe(around.hue);
    expect(candidate.range.hue_width).toBe(around.hue_width);
    expect(candidate.range.saturation_range).toEqual(around.saturation_range);
    expect(candidate.range.brightness_range).toEqual(around.brightness_range);
  });
  it("keeps the part's spot and how many pieces it joins, and no pieces without a part", () => {
    const part = { u: 0.25, v: 0.75 };
    const onPart = candidateFor("coat", RED, part, 2);
    expect(onPart.range.part).toEqual(part);
    expect(onPart.pieces).toBe(2);
    const noPart = candidateFor("coat", RED, null, 3);
    expect(noPart.range.part).toBeUndefined();
    expect(noPart.pieces).toBe(0);
    expect(selectionKey(onPart.range)).not.toBe(selectionKey(noPart.range));
  });
  it("selects a grey or black spot as a pick does", () => {
    const grey = candidateFor("collar", LIGHT_GREY, undefined, 0);
    expect(grey.grey).toBe("grey");
    expect(grey.range.saturation_range).toEqual(greySelectionAround(LIGHT_GREY).saturation_range);
    expect(grey.range.hue_width).toBe(180);
    expect(candidateFor("boots", BLACK, undefined, 0).grey).toBe("black");
  });
  it("treats nearly the same color alike and a different one apart", () => {
    expect(nearColor(RED, NEAR_RED)).toBe(true);
    expect(nearColor(RED, BLUE)).toBe(false);
    expect(nearColor(RED, DARK_RED)).toBe(false);
    expect(nearColor(RED, LIGHT_GREY)).toBe(false);
    expect(nearColor(LIGHT_GREY, [214, 213, 210])).toBe(true);
    expect(nearColor(LIGHT_GREY, MID_GREY)).toBe(false);
    expect(nearColor(BLACK, [3, 9, 4])).toBe(true);
    expect(nearColor(BLACK, MID_GREY)).toBe(false);
    // Hues on both sides of 0° are close.
    expect(nearColor([200, 40, 44], [200, 44, 40])).toBe(true);
  });
  it("keeps a candidate only on its own material and part, and near its color", () => {
    const candidate = candidateFor("coat", RED, { u: 0.2, v: 0.2 }, 1);
    expect(stays(candidate, "coat", NEAR_RED, true)).toBe(true);
    expect(stays(candidate, "coat", NEAR_RED, false)).toBe(false);
    expect(stays(candidate, "trousers", NEAR_RED, true)).toBe(false);
    expect(stays(candidate, "coat", BLUE, true)).toBe(false);
  });
  it("tells two candidates apart by material, color, selection and pieces", () => {
    const first = candidateFor("coat", RED, { u: 0.2, v: 0.2 }, 1);
    expect(sameCandidate(first, candidateFor("coat", RED, { u: 0.2, v: 0.2 }, 1))).toBe(true);
    expect(sameCandidate(first, candidateFor("coat", NEAR_RED, { u: 0.2, v: 0.2 }, 1))).toBe(false);
    expect(sameCandidate(first, candidateFor("coat", RED, { u: 0.6, v: 0.2 }, 1))).toBe(false);
    expect(sameCandidate(first, candidateFor("coat", RED, { u: 0.2, v: 0.2 }, 2))).toBe(false);
    expect(sameCandidate(first, candidateFor("hair", RED, { u: 0.2, v: 0.2 }, 1))).toBe(false);
  });
  it("knows when a range already selects the color under the pointer", () => {
    const range = pickRange(RED, [0.1, 0.6, 0.6], [], null).range;
    expect(covers(range, RED, true)).toBe(true);
    expect(covers(range, NEAR_RED, true)).toBe(true);
    expect(covers(range, RED, false)).toBe(false);
    expect(covers(range, BLUE, true)).toBe(false);
  });
  it("looks a texture coordinate up in a part's mask, wrapped like the texture", () => {
    // 4 × 2 pixels; only the pixel in column 1 of row 1 belongs to the part.
    const mask = new Uint8Array([0, 0, 0, 0, 0, 1, 0, 0]);
    expect(inMask(mask, 4, 2, 0.3, 0.6)).toBe(true);
    expect(inMask(mask, 4, 2, 0.3, 0.2)).toBe(false);
    expect(inMask(mask, 4, 2, 1.3, -0.4)).toBe(true);
    expect(inMask(null, 4, 2, 0.9, 0.9)).toBe(true);
  });
});
