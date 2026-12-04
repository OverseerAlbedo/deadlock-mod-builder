import { describe, expect, it } from 'vitest';
import { DoubleSide, FrontSide } from 'three';
import { surfaceSide } from './sides';

describe('Which sides the Physics & preview views draw', () => {
  it('draws textured and solid surfaces from the front only, as the game does', () => {
    // A lining made as an inward-facing copy of an outer layer is then not seen from outside.
    expect(surfaceSide('textured')).toBe(FrontSide);
    expect(surfaceSide('solid')).toBe(FrontSide);
  });
  it('keeps both sides for the weight view and the wireframe, to look inside a model', () => {
    expect(surfaceSide('weights')).toBe(DoubleSide);
    expect(surfaceSide('textured', true)).toBe(DoubleSide);
    expect(surfaceSide('solid', true)).toBe(DoubleSide);
  });
});
