import { describe, expect, it } from 'vitest';
import type { InspectionReport } from '../build/models';
import type { PreviewScene } from '../preview/packet';
import { meshesLeftOut } from './gameMeshes';
import { withoutMeshes } from './pieces';

const node = (name: string, lower_lod = false) => ({ name, filename: null, lower_lod });
const report = {
  model: { meshes: [node('body'), node('gun')], lod_groups: 1, attachments: 0, ag2: [] },
  dmx: { meshes: [{ name: 'Body', element: 'a' }, { name: 'Rope', element: 'b' }] },
  project_mappings: {},
} as unknown as InspectionReport;
const mesh = (name: string) => ({ name, source_name: name, material: name, vertex_count: 0, index_count: 0, positions: { offset: 0, count: 0 }, normals: { offset: 0, count: 0 }, uvs: null, colors: null, indices: { offset: 0, count: 0 } });
const scene = (...names: string[]) => ({ buffer: new ArrayBuffer(0), dataOffset: 0, metadata: { schema_version: 1, source: 'model.dmx', source_sha256: '', up_axis: 'Z', warnings: [], bounds: { min: [0, 0, 0], max: [1, 1, 1] }, bones: [], meshes: names.map(mesh) } }) as unknown as PreviewScene;
const shown = (value: PreviewScene, saved: Record<string, string | string[]>) => withoutMeshes(value, meshesLeftOut(value, report, saved)).metadata.meshes.map(item => item.source_name);

describe('The meshes Physics & preview leaves out', () => {
  it('leaves out a mesh no render node uses and keeps the mapped ones', () => {
    expect(shown(scene('Body', 'Rope'), { body: 'Body', gun: '@keep' })).toEqual(['Body']);
  });
  it('leaves nothing out while a render node still needs a choice', () => {
    expect(meshesLeftOut(scene('Body', 'Rope'), report, { body: 'Body' })).toEqual([]);
    expect(shown(scene('Body', 'Rope'), {})).toEqual(['Body', 'Rope']);
  });
  it('never leaves the view empty, and leaves nothing out without a model report', () => {
    expect(meshesLeftOut(scene('Body', 'Rope'), report, { body: '@disable', gun: '@keep' })).toEqual([]);
    expect(meshesLeftOut(scene('Body', 'Rope'), null, { body: 'Body', gun: '@keep' })).toEqual([]);
    expect(meshesLeftOut(null, report, { body: 'Body', gun: '@keep' })).toEqual([]);
  });
});
