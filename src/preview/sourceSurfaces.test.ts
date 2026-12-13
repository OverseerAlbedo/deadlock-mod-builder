import { describe, expect, it } from 'vitest';
import { DoubleSide, FrontSide, Texture } from 'three';
import type { Material } from '../models';
import { ALPHA_TEST_REFERENCE, alphaKind, CLEAR_ALPHA, OPAQUE_ALPHA, SOURCE_SURFACES, sourceAlphaLook, sourceSide, textureAlphaKind, twoSided, type SourceSurfaceSwitches } from './sourceSurfaces';

/** RGBA pixels of a 100-pixel picture with this many clear and partly see-through ones. */
function picture(clear: number, partial: number): Uint8ClampedArray {
  const data = new Uint8ClampedArray(400).fill(255);
  for (let i = 0; i < clear + partial; i++) data[i * 4 + 3] = i < clear ? 0 : 128;
  return data;
}
const ON: SourceSurfaceSwitches = {plain_metal: true, two_sided: true, color_alpha: true};

describe('surfaces from the model file in the 3D views', () => {
  it('draw both sides and a picture’s transparency, as those switches are on in this version', () => {
    expect(SOURCE_SURFACES).toEqual({plain_metal: true, two_sided: true, color_alpha: true});
    const marked: Material = {two_sided: true, color_alpha: true};
    expect(twoSided(marked)).toBe(true);
    expect(sourceSide(marked, FrontSide)).toBe(DoubleSide);
    expect(sourceAlphaLook(marked, 'blend')).toEqual({transparent: true, depthWrite: false});
    // An unmarked material is drawn as before.
    expect(twoSided({})).toBe(false);
    expect(sourceSide({}, FrontSide)).toBe(FrontSide);
    expect(sourceAlphaLook({}, 'blend')).toEqual({});
  });

  it('decide a picture’s transparency as the build does', () => {
    expect(alphaKind(picture(0, 0))).toBeNull();
    expect(alphaKind(new Uint8ClampedArray(0))).toBeNull();
    // Mostly clear: cut out; mostly partly see-through: see-through; a trace: opaque.
    expect(alphaKind(picture(87, 13))).toBe('test');
    expect(alphaKind(picture(6, 90))).toBe('blend');
    expect(alphaKind(picture(0, 3))).toBe('test');
    expect(alphaKind(picture(0, 5))).toBe('blend');
    expect(alphaKind(picture(5, 5))).toBe('test');
    expect(alphaKind(new Uint8ClampedArray([0, 0, 0, CLEAR_ALPHA, 0, 0, 0, CLEAR_ALPHA + 1, 0, 0, 0, OPAQUE_ALPHA - 1, 0, 0, 0, OPAQUE_ALPHA]))).toBe('blend');
  });

  it('draw a marked material from both sides and with its picture’s alpha only with the switch on', () => {
    expect(twoSided({two_sided: true}, ON)).toBe(true);
    expect(sourceSide({two_sided: true}, FrontSide, ON)).toBe(DoubleSide);
    expect(sourceSide({}, FrontSide, ON)).toBe(FrontSide);
    expect(sourceSide({two_sided: true}, FrontSide, {...ON, two_sided: false})).toBe(FrontSide);
    expect(sourceAlphaLook({color_alpha: true}, 'test', ON)).toEqual({alphaTest: ALPHA_TEST_REFERENCE});
    expect(sourceAlphaLook({color_alpha: true}, 'blend', ON)).toEqual({transparent: true, depthWrite: false});
    // No transparency in the picture, no mark, a face layer, the Transparent preset, the switch off.
    expect(sourceAlphaLook({color_alpha: true}, null, ON)).toEqual({});
    expect(sourceAlphaLook({}, 'test', ON)).toEqual({});
    expect(sourceAlphaLook({color_alpha: true, face_layer: 'blush'}, 'test', ON)).toEqual({});
    expect(sourceAlphaLook({color_alpha: true, preset: 'transparent'}, 'blend', ON)).toEqual({});
    expect(sourceAlphaLook({color_alpha: true}, 'test', {...ON, color_alpha: false})).toEqual({});
    // The kind travels with the decoded picture.
    const texture = new Texture();
    expect(textureAlphaKind(texture)).toBeNull();
    texture.userData.alphaKind = 'blend';
    expect(textureAlphaKind(texture)).toBe('blend');
    expect(textureAlphaKind(undefined)).toBeNull();
  });
});
