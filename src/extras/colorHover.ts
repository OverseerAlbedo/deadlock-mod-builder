/** Pointing while a color can be picked: what a click at the pointer would recolor, worked out
 * before the click so the view can light it. Pure. A candidate is the range a click there would
 * make (its selection only, from colorPick.ts) on the material and the part under the pointer.
 * While the pointer moves the candidate stays as long as the pointer is still on the same part
 * and on nearly the same color, so the light does not change with every pixel; once the pointer
 * rests, the view reads the spot exactly as a click does and that reading replaces it. */
import type { HeroColorRange } from "../models";
import { hsv, rangeWeight, withDefaults } from "./heroColorRanges";
import { huelessPick, pickRange, type Bytes } from "./colorPick";
import { selectionKey } from "./colorCoverage";
import { uvPixel } from "./colorPixels";

export interface HoverCandidate {
  /** The material under the pointer. */
  id: string;
  /** The image's own color under the pointer. */
  from: Bytes;
  /** What a click there would select (and, for one part, the part's spot). */
  range: HeroColorRange;
  /** A grey, white or black spot: a click gives it the new color instead of shifting its hue. */
  grey: "grey" | "black" | null;
  /** How many pieces of the model the part joins (they share one image area); 0 without a part. */
  pieces: number;
}

/** How far the color under a moving pointer may differ from the candidate's before a new
 * candidate is made: hue in degrees, saturation and brightness as shares (0–1). */
export const HOVER_HUE = 8;
export const HOVER_SATURATION = 0.12;
export const HOVER_BRIGHTNESS = 0.15;
/** How long the pointer must stay still before the spot is read as a click reads it (ms). */
export const REST_MS = 120;

const unit = (bytes: Bytes): [number, number, number] => [bytes[0] / 255, bytes[1] / 255, bytes[2] / 255];

/** The candidate a click on this color would make. `part`: the spot's part (null: no part of the
 * model there; undefined: ranges are not made for one part); `pieces`: how many pieces it joins. */
export function candidateFor(id: string, bytes: Bytes, part: { u: number; v: number } | null | undefined, pieces: number): HoverCandidate {
  const { part: _none, ...selection } = pickRange(bytes, unit(bytes), [], null).range;
  return { id, from: bytes, grey: huelessPick(bytes), pieces: part ? pieces : 0, range: part ? { ...selection, part } : selection };
}

/** Two colors a click would treat alike: both black, both grey of about the same brightness, or
 * both colored with about the same hue, saturation and brightness. */
export function nearColor(a: Bytes, b: Bytes): boolean {
  const kind = huelessPick(a);
  if (kind !== huelessPick(b)) return false;
  if (kind === "black") return true;
  const [h1, s1, v1] = hsv(...unit(a)), [h2, s2, v2] = hsv(...unit(b));
  if (Math.abs(v1 - v2) > HOVER_BRIGHTNESS) return false;
  if (kind === "grey") return true;
  const turn = Math.abs(h1 - h2);
  return Math.min(turn, 360 - turn) <= HOVER_HUE && Math.abs(s1 - s2) <= HOVER_SATURATION;
}

/** The pointer is still on the candidate: the same material, a spot of the candidate's part
 * (`onPart`) and nearly its color. */
export function stays(candidate: HoverCandidate, id: string, bytes: Bytes, onPart: boolean): boolean {
  return candidate.id === id && onPart && nearColor(candidate.from, bytes);
}

/** Two candidates light and say the same. */
export function sameCandidate(a: HoverCandidate, b: HoverCandidate): boolean {
  return a.id === b.id && a.pieces === b.pieces && a.from[0] === b.from[0] && a.from[1] === b.from[1] && a.from[2] === b.from[2] && selectionKey(a.range) === selectionKey(b.range);
}

/** A range already selects this color at this spot (at least half): `onPart` says whether the
 * spot lies in the range's part (true for a range that is not for one part). */
export function covers(range: HeroColorRange, bytes: Bytes, onPart: boolean): boolean {
  return onPart && rangeWeight(withDefaults(range), hsv(...unit(bytes))) >= 0.5;
}

/** Whether a texture coordinate lies in a part's mask (true without a mask). */
export function inMask(mask: Uint8Array | null, width: number, height: number, u: number, v: number): boolean {
  if (!mask) return true;
  const at = uvPixel(u, v, width, height);
  return mask[at.y * width + at.x] === 1;
}
