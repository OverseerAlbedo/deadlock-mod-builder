import { describe, expect, it } from 'vitest';
import type { PreviewScene } from './packet';
import { surfaceGeometry } from './surfaceGeometry';

/** One triangle with positions, normals, UVs, a pure-green colour per vertex and three indices. */
function scene(): PreviewScene {
  const floats = [
    0, 0, 0, 1, 0, 0, 0, 1, 0, // positions
    0, 0, 1, 0, 0, 1, 0, 0, 1, // normals
    0, 0, 1, 0, 0, 1, // uvs
    0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, // colours (RGBA)
  ];
  const buffer = new ArrayBuffer(floats.length * 4 + 12);
  new Float32Array(buffer, 0, floats.length).set(floats);
  new Uint32Array(buffer, floats.length * 4, 3).set([0, 1, 2]);
  return {
    buffer, dataOffset: 0,
    metadata: {
      schema_version: 1, source: 'body.dmx', source_sha256: 'a'.repeat(64), up_axis: 'Z', warnings: [],
      bounds: { min: [0, 0, 0], max: [1, 1, 0] }, bones: [],
      meshes: [{
        name: 'body', source_name: 'body', material: 'body', vertex_count: 3, index_count: 3,
        positions: { offset: 0, count: 9 }, normals: { offset: 36, count: 9 }, uvs: { offset: 72, count: 6 },
        colors: { offset: 96, count: 12 }, indices: { offset: floats.length * 4, count: 3 },
      }],
    },
  };
}

describe('The still view’s mesh geometry', () => {
  it('leaves the vertex colours out, so a colour mask does not tint the model', () => {
    const value = scene();
    const geometry = surfaceGeometry(value, value.metadata.meshes[0]);
    expect(geometry.getAttribute('color')).toBeUndefined();
    expect(geometry.getAttribute('position').count).toBe(3);
    expect(geometry.getAttribute('normal').count).toBe(3);
    expect(geometry.getAttribute('uv').count).toBe(3);
    expect(geometry.getIndex()?.count).toBe(3);
    expect(geometry.boundingSphere).not.toBeNull();
  });
  it('draws a mesh without UVs without a UV attribute', () => {
    const value = scene();
    const geometry = surfaceGeometry(value, { ...value.metadata.meshes[0], uvs: null });
    expect(geometry.getAttribute('uv')).toBeUndefined();
  });
});
