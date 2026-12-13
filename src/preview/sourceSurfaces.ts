import { DoubleSide, type Side, type Texture } from 'three';
import type { Material } from '../models';

/**
 * Surface values taken from the model's own file, as the 3D views draw them. The same switches and
 * numbers as `deadlock_project::source_surfaces` (Rust), which the build follows; a Rust test reads
 * this file, so change both together. All three are on in this version; with `two_sided` and
 * `color_alpha` off the views draw as they did without them.
 * - `two_sided`: a material preparation marked `two_sided` is drawn from both sides, as the build
 *   then draws it.
 * - `color_alpha`: a material marked `color_alpha` takes its transparency from its colour picture's
 *   alpha (`alphaKind`): hard edges cut out, soft ones see-through.
 * - `plain_metal` changes only what preparation writes; the views read nothing of it.
 */
export interface SourceSurfaceSwitches { plain_metal: boolean; two_sided: boolean; color_alpha: boolean }
export const SOURCE_SURFACES: SourceSurfaceSwitches = { plain_metal: true, two_sided: true, color_alpha: true };
/** An alpha at or below this is clear, at or above OPAQUE_ALPHA opaque, partly see-through between them. */
export const CLEAR_ALPHA = 8;
export const OPAQUE_ALPHA = 247;
/** Less than this share of pixels that are not opaque: the picture keeps no transparency. */
export const ALPHA_FLOOR = 0.01;
/** See-through only when at least this share is partly see-through and outnumbers the clear pixels. */
export const BLEND_FLOOR = 0.05;
/** The alpha below which a cut-out material is not drawn. */
export const ALPHA_TEST_REFERENCE = 0.5;

/** How a colour picture's alpha is carried: cut out (`test`) or see-through (`blend`). */
export type AlphaKind = 'test' | 'blend';
/** The kind of transparency of RGBA pixels (null when opaque or nearly), as the build decides it. */
export function alphaKind(rgba: ArrayLike<number>): AlphaKind | null {
  let all = 0, clear = 0, partial = 0;
  for (let i = 3; i < rgba.length; i += 4) {
    all++;
    const a = rgba[i];
    if (a <= CLEAR_ALPHA) clear++; else if (a < OPAQUE_ALPHA) partial++;
  }
  if (!all || clear + partial < ALPHA_FLOOR * all) return null;
  return partial >= BLEND_FLOOR * all && partial > clear ? 'blend' : 'test';
}

/** The kind a decoded colour picture's alpha gives, kept on the texture while `color_alpha` is on. */
export const textureAlphaKind = (texture: Texture | undefined): AlphaKind | null => (texture?.userData.alphaKind as AlphaKind | undefined) ?? null;

/** Whether a material is drawn from both sides because the model's file draws it so. */
export function twoSided(material: Material | undefined, switches: SourceSurfaceSwitches = SOURCE_SURFACES): boolean {
  return switches.two_sided && material?.two_sided === true;
}
/** The side a textured or solid surface is drawn with: both for a two-sided material, otherwise `side`. */
export function sourceSide(material: Material | undefined, side: Side, switches: SourceSurfaceSwitches = SOURCE_SURFACES): Side {
  return twoSided(material, switches) ? DoubleSide : side;
}
/** The transparency a textured material is drawn with from its colour picture's alpha: none unless
 * marked `color_alpha` with the switch on and the picture has transparency; a material made
 * see-through on purpose (the Transparent preset) or a face layer keeps its own. */
export function sourceAlphaLook(material: Material | undefined, kind: AlphaKind | null, switches: SourceSurfaceSwitches = SOURCE_SURFACES): {transparent?: boolean; depthWrite?: boolean; alphaTest?: number} {
  if (!switches.color_alpha || material?.color_alpha !== true || !kind || material.face_layer || material.preset === 'transparent') return {};
  return kind === 'blend' ? {transparent: true, depthWrite: false} : {alphaTest: ALPHA_TEST_REFERENCE};
}
