import { DoubleSide, FrontSide, type Side } from 'three';

/**
 * The sides a Physics & preview view draws a surface with in a shading mode. The game draws every
 * face of the model from its front only, so textured and solid surfaces do too: a lining made as an
 * inward-facing copy of an outer layer is not seen from outside, and faces that point the wrong way
 * show as holes, as in the game. The weight view and the wireframe keep both sides, to look inside.
 */
export function surfaceSide(mode: string, wireframe = false): Side {
  return mode === 'weights' || wireframe ? DoubleSide : FrontSide;
}
