import { describe, expect, it } from 'vitest';
import { indexBuffer, type PreviewScene } from '../preview/packet';
import { ownScenePieces, withoutMeshes, withoutOffParts } from './pieces';

/** A scene of one mesh of two triangles; the second is a separate part (`hat`) of the user's mesh `body`. */
function scene(): PreviewScene {
  const floats = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 1, 0]);
  const indices = new Uint32Array([0, 1, 2, 1, 3, 2, 1, 3, 2]);
  const buffer = new ArrayBuffer(16 + floats.byteLength * 2 + indices.byteLength);
  new Float32Array(buffer, 16, 12).set(floats);
  new Float32Array(buffer, 16 + 48, 12).set(floats);
  new Uint32Array(buffer, 16 + 96, 9).set(indices);
  const mesh = {name: 'body', source_name: 'body', material: 'skin', vertex_count: 4, index_count: 6, positions: {offset: 0, count: 12}, normals: {offset: 48, count: 12}, uvs: null, colors: null, indices: {offset: 96, count: 6}};
  const metadata = {schema_version: 1, source: 'model.dmx', source_sha256: '', up_axis: 'Z', warnings: [], bounds: {min: [0, 0, 0], max: [1, 1, 0]}, meshes: [mesh], bones: [],
    own_parts: [{mesh: 'body', id: 'hat', parts: [{mesh: 0, indices: {offset: 120, count: 3}}]}]};
  return {metadata, buffer, dataOffset: 16} as unknown as PreviewScene;
}

describe('withoutOffParts', () => {
  it('leaves a switched-off separate part out of the preview and keeps the rest', () => {
    const shown = withoutOffParts(scene(), {body: {hat: false}})!;
    expect(shown.metadata.meshes[0].index_count).toBe(3);
    expect([...indexBuffer(shown, shown.metadata.meshes[0].indices)]).toEqual([0, 1, 2]);
    // The vertices are the same ones.
    expect(shown.metadata.meshes[0].positions).toEqual({offset: 0, count: 12});
  });
  it('gives the scene as it is while every part is kept', () => {
    const whole = scene();
    expect(withoutOffParts(whole, {})).toBe(whole);
    expect(withoutOffParts(whole, {body: {hat: true}})).toBe(whole);
    expect(withoutOffParts(whole, undefined)).toBe(whole);
    expect(withoutOffParts(null, {body: {hat: false}})).toBeNull();
  });
});

/** A scene of two meshes of one triangle each: `body` (with a separate part `hat`) after `rope`. */
function twoMeshes(): PreviewScene {
  const floats = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]);
  const buffer = new ArrayBuffer(16 + floats.byteLength * 2 + 12);
  new Float32Array(buffer, 16, 9).set(floats);
  new Float32Array(buffer, 16 + 36, 9).set(floats);
  new Uint32Array(buffer, 16 + 72, 3).set([0, 1, 2]);
  const mesh = (name: string) => ({name, source_name: name, material: name, vertex_count: 3, index_count: 3, positions: {offset: 0, count: 9}, normals: {offset: 36, count: 9}, uvs: null, colors: null, indices: {offset: 72, count: 3}});
  const metadata = {schema_version: 1, source: 'model.dmx', source_sha256: '', up_axis: 'Z', warnings: [], bounds: {min: [0, 0, 0], max: [1, 1, 0]}, meshes: [mesh('rope'), mesh('body')], bones: [],
    own_parts: [{mesh: 'body', id: 'hat', parts: [{mesh: 1, indices: {offset: 72, count: 3}}]}]};
  return {metadata, buffer, dataOffset: 16} as unknown as PreviewScene;
}

describe('withoutMeshes', () => {
  it('leaves a mesh no render node uses out of the preview and keeps the mapped ones', () => {
    const shown = withoutMeshes(twoMeshes(), ['rope'])!;
    expect(shown.metadata.meshes.map(mesh => mesh.source_name)).toEqual(['body']);
    // The separate part of the kept mesh points at that mesh's new place.
    expect(ownScenePieces(shown)).toEqual([{mesh: 'body', id: 'hat', parts: [{mesh: 0, indices: {offset: 72, count: 3}}]}]);
  });
  it('gives the scene as it is while every mesh is used', () => {
    const whole = twoMeshes();
    expect(withoutMeshes(whole, [])).toBe(whole);
    expect(withoutMeshes(whole, ['another'])).toBe(whole);
    expect(withoutMeshes(null, ['rope'])).toBeNull();
  });
});
