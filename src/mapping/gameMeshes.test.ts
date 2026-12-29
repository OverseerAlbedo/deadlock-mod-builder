import { describe, expect, it } from 'vitest';
import type { InspectionReport } from '../build/models';
import type { PreviewScene } from '../preview/packet';
import { meshesLeftOut, plainShells, reportedShells, shellsOf } from './gameMeshes';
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

describe('The plain shells the model report knows of', () => {
  const uv = ['position$0', 'texcoord$0'], none = ['position$0', 'normal$0'];
  const of = (meshes: Record<string, string[]>, materials: string[], own_parts?: Record<string, { materials: string[] }[]>) =>
    ({ dmx: { meshes: Object.entries(meshes).map(([name, vertex_attributes]) => ({ name, vertex_attributes })), materials }, own_parts }) as unknown as InspectionReport;
  const materials = { skin: { mode: 'generate', textures: { color: 'skin.png' } }, shade: { mode: 'generate', textures: {} }, source: { mode: 'keep' } };

  it('names a mesh with no UV map whose separate parts use only materials without an image', () => {
    const parts = { Shade: [{ materials: ['shade'] }, { materials: ['shade'] }], Coat: [{ materials: ['shade'] }, { materials: ['skin'] }], Kept: [{ materials: ['source'] }] };
    const report = of({ Body: uv, Shade: none, Coat: none, Kept: none }, ['skin', 'shade', 'source'], parts);
    expect(reportedShells(report, materials, ['Body', 'Shade', 'Coat', 'Kept'])).toEqual({ shells: ['Shade'], unmapped: [] });
    expect(reportedShells(report, materials, ['Body'])).toEqual({ shells: [], unmapped: [] });
  });
  it('says only that the UV map is missing when the report does not tell which material a mesh uses', () => {
    expect(reportedShells(of({ Body: uv, Shade: none }, ['skin', 'shade']), materials, ['Body', 'Shade'])).toEqual({ shells: [], unmapped: ['Shade'] });
    expect(reportedShells(of({ Shade: none }, ['shade']), materials, ['Shade'])).toEqual({ shells: ['Shade'], unmapped: [] });
    expect(reportedShells(of({ Shade: none }, ['skin']), materials, ['Shade'])).toEqual({ shells: [], unmapped: [] });
  });
  it('reads each mesh’s own materials where the report names them', () => {
    const report = of({ Body: uv, Shade: none, Coat: none, Lining: none, Kept: none, Empty: none }, ['skin', 'shade', 'source'], { Lining: [{ materials: ['shade'] }] });
    const drawn: Record<string, string[]> = { Body: ['shade'], Shade: ['shade'], Coat: ['shade', 'skin'], Lining: ['skin', 'shade'], Kept: ['source'], Empty: [] };
    for (const mesh of report.dmx.meshes) mesh.materials = drawn[mesh.name];
    // Lining: its separate part has no image, its main body has one.
    expect(reportedShells(report, materials, Object.keys(drawn))).toEqual({ shells: ['Shade'], unmapped: [] });
    for (const mesh of report.dmx.meshes) delete mesh.materials;
    expect(reportedShells(report, materials, ['Body', 'Shade', 'Coat', 'Lining'])).toEqual({ shells: ['Lining'], unmapped: ['Shade', 'Coat'] });
  });
  it('knows both names of a UV map, and says nothing of a mesh whose streams are not listed', () => {
    const report = { dmx: { meshes: [{ name: 'Old', vertex_attributes: ['positions', 'textureCoordinates'] }, { name: 'Unlisted' }], materials: ['shade'] } } as unknown as InspectionReport;
    expect(reportedShells(report, materials, ['Old', 'Unlisted'])).toEqual({ shells: [], unmapped: [] });
  });
  it('says the same with and without the preview, also where the preview tells a mesh differently', () => {
    const report = of({ Coat: none, Hidden: none, Hollow: none, Unread: [], Shade: none }, ['skin', 'shade']);
    const drawn: Record<string, string[]> = { Coat: ['shade'], Hidden: ['shade'], Hollow: ['skin'], Unread: ['shade'], Shade: ['shade'] };
    for (const mesh of report.dmx.meshes) mesh.materials = drawn[mesh.name];
    const names = Object.keys(drawn), part = (name: string, material: string, uvs = false) => ({ ...mesh(name), material, uvs: uvs ? { offset: 0, count: 1 } : null });
    // The view draws a switched-off separate part of Coat, which has an image, leaves out Hidden, and draws only the bare part of Hollow.
    const view = scene();
    view.metadata.meshes = [part('Coat', 'shade'), part('Coat', 'skin'), part('Hollow', 'shade'), part('Unread', 'shade', true), part('Shade', 'shade')] as typeof view.metadata.meshes;
    expect(plainShells(view, materials, names)).toEqual(['Hollow', 'Shade']);
    const told = { shells: ['Coat', 'Hidden', 'Shade'], unmapped: [] };
    expect(shellsOf(report, null, materials, names)).toEqual(told);
    expect(shellsOf(report, view, materials, names)).toEqual(told);
    // A report from an earlier version names no materials per mesh: there the preview decides once it is loaded.
    for (const mesh of report.dmx.meshes) delete mesh.materials;
    expect(shellsOf(report, view, materials, names)).toEqual({ shells: ['Hollow', 'Shade'], unmapped: [] });
  });
});
