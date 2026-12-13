import { useEffect, useState } from 'react';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project } from '../models';
import type { InspectionReport } from '../build/models';
import type { PreviewScene } from '../preview/packet';
import { reviewedProject } from '../build/testFixtures';
import { MappingPage } from './MappingPage';
import { forgetScene, heroSceneKey } from '../extras/colorScenes';
import type { MappingDraw, MappingPick } from './MappingScene';
import { MIRROR_KEY, setLanguage } from '../i18n';

// The 3D view is replaced by a probe: it counts mounts and keeps the last draw it was given.
const probe = vi.hoisted(() => ({mounts: 0, draw: null as MappingDraw | null, pick: null as ((pick: MappingPick) => void) | null}));
vi.mock('./MappingScene', () => ({default: (props: {draw: MappingDraw; onPick: (pick: MappingPick) => void}) => {
  useEffect(() => { probe.mounts++; }, []);
  probe.draw = props.draw; probe.pick = props.onPick;
  return <div data-testid="mapping-scene"/>;
}}));
const native = vi.hoisted(() => ({heroScene: vi.fn(), discoverExtras: vi.fn()}));
vi.mock('../api', async original => ({...await original<typeof import('../api')>(), api: native}));

const node = (name: string, lower_lod = false, extra: Record<string, boolean> = {}) => ({name, filename: null, lower_lod, ...extra});
const report = {
  model: {meshes: [node('ghost'), node('gun'), node('ghost_lod1', true), node('gun_lod1', true)], lod_groups: 2, attachments: 0, ag2: []},
  dmx: {meshes: [{name: 'Body'}, {name: 'Face'}], bones: []},
  project_mappings: {}, unresolved_meshes: ['ghost', 'gun'], secondary_meshes_left_out: [],
} as unknown as InspectionReport;
const prepared = {metadata: {meshes: [{name: 'Body / skin', source_name: 'Body'}, {name: 'Face / skin', source_name: 'Face'}], bounds: {min: [0, 0, 0], max: [1, 1, 2]}}, buffer: new ArrayBuffer(0), dataOffset: 0} as unknown as PreviewScene;
const start = {...structuredClone(reviewedProject), meshes: {}, hero_name: 'Lady Geist', lod_strategy: 'reuse'} as unknown as Project;

type Props = Partial<Parameters<typeof MappingPage>[0]>;
/** The page as App holds it: the project, and whether the last Analyze saw it as it is. */
function Page({initial = start, analyzedAs = initial, ...props}: Props & {initial?: Project; analyzedAs?: Project | null}) {
  const [project, setProject] = useState(initial);
  const fresh = analyzedAs !== null && JSON.stringify(analyzedAs) === JSON.stringify(project);
  return <><MappingPage project={project} update={setProject} report={analyzedAs ? report : null} fresh={fresh} busy={false} analyze={vi.fn()} next={vi.fn()} preview={prepared} load={vi.fn()} {...props}/>
    <output data-testid="meshes">{JSON.stringify(project.meshes)}</output></>;
}
const saved = () => JSON.parse(screen.getByTestId('meshes').textContent!);
const row = (name: string) => document.querySelector<HTMLElement>(`tr[data-node="${name}"]`)!;
const scene = () => screen.findByTestId('mapping-scene');

beforeEach(() => { probe.mounts = 0; probe.draw = null; probe.pick = null; native.heroScene.mockReset(); native.discoverExtras.mockReset(); forgetScene(heroSceneKey(start)!); });

describe('Mesh mapping, step 4 of 6', () => {
  it('the 3D card says what it is drawn from: before Analyze only while the mapping changed since the last one', async () => {
    const sub = () => document.querySelector('.mapping-view-sub')?.textContent;
    const {unmount} = render(<Page analyzedAs={null}/>);
    expect(sub()).toBe('your prepared model');
    unmount();
    render(<Page/>);
    await scene();
    expect(sub()).toBe('from this mapping');
    fireEvent.change(screen.getByLabelText('Action for gun'), {target: {value: '@keep'}});
    expect(sub()).toBe('from this mapping, before Analyze');
  });

  it('opens without writing the project or analyzing, and names the step', async () => {
    const update = vi.fn(), analyze = vi.fn();
    render(<MappingPage project={start} update={update} report={report} fresh busy={false} analyze={analyze} next={vi.fn()} preview={prepared} load={vi.fn()}/>);
    await scene();
    expect(screen.getByRole('heading', {level: 1, name: 'Mesh mapping'})).toBeInTheDocument();
    expect(screen.getByText('Step 4 of 6')).toBeVisible();
    expect(update).not.toHaveBeenCalled();
    expect(analyze).not.toHaveBeenCalled();
    expect(native.heroScene).not.toHaveBeenCalled();
    expect(native.discoverExtras).not.toHaveBeenCalled();
  });

  it('draws a tick and an Action change at once, with no Analyze, and never remounts the view', async () => {
    const analyze = vi.fn();
    render(<Page analyze={analyze}/>);
    await scene();
    // Before any choice: neither mesh is shown by a part, both hero parts need a choice.
    expect(probe.draw?.yours).toEqual({Body: 'missing', Face: 'missing'});
    expect(probe.draw?.hero).toMatchObject({ghost: 'choice', gun: 'choice'});
    fireEvent.change(screen.getByLabelText('Action for ghost'), {target: {value: 'map'}});
    expect(probe.draw?.yours).toEqual({Body: 'yours', Face: 'missing'});
    expect(probe.draw?.hero.ghost).toBe('hidden');
    fireEvent.click(within(screen.getByRole('group', {name: 'Replacement meshes for ghost'})).getByLabelText('Face'));
    expect(probe.draw?.yours).toEqual({Body: 'yours', Face: 'yours'});
    fireEvent.change(screen.getByLabelText('Action for gun'), {target: {value: '@keep'}});
    expect(probe.draw?.hero.gun).toBe('kept');
    fireEvent.change(screen.getByLabelText('Action for gun'), {target: {value: '@disable'}});
    expect(probe.draw?.hero.gun).toBe('off');
    expect(saved()).toMatchObject({ghost: ['Body', 'Face'], gun: '@disable'});
    expect(analyze).not.toHaveBeenCalled();
    expect(probe.mounts).toBe(1);
  });

  it('lights what a row shows and marks the row of a clicked part', async () => {
    render(<Page initial={{...start, meshes: {ghost: ['Body', 'Face'], gun: '@keep'}} as unknown as Project}/>);
    await scene();
    fireEvent.mouseEnter(row('ghost'));
    expect(probe.draw?.litMeshes).toEqual(['Body', 'Face']);
    fireEvent.mouseLeave(row('ghost'));
    expect(probe.draw?.litMeshes).toEqual([]);
    act(() => probe.pick?.({kind: 'node', name: 'gun'}));
    expect(row('gun')).toHaveClass('marked');
    expect(probe.draw?.litNodes).toEqual(['gun']);
    // Your mesh clicked: the first part that shows it.
    act(() => probe.pick?.({kind: 'mesh', name: 'Face'}));
    expect(row('ghost')).toHaveClass('marked');
    expect(probe.mounts).toBe(1);
  });

  it('keeps Apply suggested mapping green while it has something to apply, and plain once applied', async () => {
    render(<Page/>);
    const apply = screen.getByRole('button', {name: 'Apply suggested mapping'});
    expect(apply).toHaveClass('accept-all');
    expect(apply).toBeEnabled();
    // It sits above the explanation and the table.
    expect(apply.compareDocumentPosition(screen.getByText(/Map source meshes to each original render node/)) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    fireEvent.click(apply);
    expect(saved()).toMatchObject({ghost: ['Body', 'Face'], gun: '@keep'});
    expect(screen.getByRole('button', {name: 'Apply suggested mapping'})).not.toHaveClass('accept-all');
    expect(screen.getByRole('button', {name: 'Apply suggested mapping'})).toBeDisabled();
    await scene();
    expect(probe.mounts).toBe(1);
  });

  it('lists what is in game from the same rows, and a name marks its row', async () => {
    render(<Page initial={{...start, meshes: {ghost: 'Body', ghost_lod1: 'Body', gun: '@disable'}} as unknown as Project}/>);
    const list = within(screen.getByRole('region', {name: 'In game'}));
    expect(list.getByText('Not shown in game')).toBeInTheDocument();
    expect(list.getByRole('button', {name: 'Face'})).toBeInTheDocument();
    expect(list.getByRole('button', {name: 'Add it to ghost and its lower-detail levels'})).toBeInTheDocument();
    expect(list.getByText('Needs a choice')).toBeInTheDocument();
    expect(list.getByRole('button', {name: /gun_lod1/})).toBeInTheDocument();
    expect(list.getByText('Your meshes')).toBeInTheDocument();
    expect(list.getByRole('button', {name: 'Body'})).toBeInTheDocument();
    expect(list.getByText('Switched off')).toBeInTheDocument();
    // One button for the unused meshes on the page.
    expect(screen.getAllByRole('button', {name: /Add it to/})).toHaveLength(1);
    fireEvent.click(list.getByRole('button', {name: 'gun'}));
    expect(row('gun')).toHaveClass('marked');
    fireEvent.click(list.getByRole('button', {name: 'Add it to ghost and its lower-detail levels'}));
    expect(saved()).toMatchObject({ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face']});
    expect(within(screen.getByRole('region', {name: 'In game'})).queryByText('Not shown in game')).toBeNull();
  });

  it('names a shown mesh with no picture and no UV map, drawn in game as a plain shell, without changing anything', async () => {
    const uvs = {offset: 0, count: 0};
    const shells = {...prepared, metadata: {...prepared.metadata, meshes: [{name: 'Body / skin', source_name: 'Body', material: 'skin', uvs}, {name: 'Face / shell', source_name: 'Face', material: 'shell', uvs: null}]}} as unknown as PreviewScene;
    const materials = {skin: {mode: 'generate', textures: {color: 'skin.png'}}, shell: {mode: 'generate', textures: {}}};
    const update = vi.fn();
    const initial = {...start, materials, meshes: {ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], gun: '@disable', gun_lod1: '@disable'}} as unknown as Project;
    const view = render(<MappingPage project={initial} update={update} report={report} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={shells} load={vi.fn()}/>);
    await scene();
    expect(screen.getByText('Drawn in the game as a plain shell: Face. It has no image and no UV map. If it is a helper mesh (such as a shadow or outline shell), untick it in every row that shows it.')).toBeInTheDocument();
    // Not while the mesh is not shown, nor when its material has a picture.
    view.rerender(<MappingPage project={{...initial, meshes: {ghost: 'Body', ghost_lod1: 'Body', gun: '@disable', gun_lod1: '@disable'}} as unknown as Project} update={update} report={report} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={shells} load={vi.fn()}/>);
    expect(screen.queryByText(/plain shell/)).toBeNull();
    view.rerender(<MappingPage project={{...initial, materials: {...materials, shell: {mode: 'generate', textures: {color: 'shell.png'}}}} as unknown as Project} update={update} report={report} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={shells} load={vi.fn()}/>);
    expect(screen.queryByText(/plain shell/)).toBeNull();
    expect(update).not.toHaveBeenCalled();
  });

  it('Analyze and continue: green and analyzing while the mapping changed, plain and straight on when current', async () => {
    const next = vi.fn();
    const clean = {...report, unresolved_meshes: []} as unknown as InspectionReport;
    const analyze = vi.fn(async () => clean);
    const mapped = {...start, meshes: {ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], gun: '@keep', gun_lod1: '@keep'}} as unknown as Project;
    const view = render(<Page initial={mapped} analyzedAs={start} analyze={analyze} next={next}/>);
    expect(screen.getByText('Changed since the last analysis')).toBeInTheDocument();
    const button = () => screen.getByRole('button', {name: /Analyze and continue/});
    expect(button()).toHaveClass('primary');
    fireEvent.click(button());
    await waitFor(() => expect(next).toHaveBeenCalledTimes(1));
    expect(analyze).toHaveBeenCalledTimes(1);
    view.unmount();
    // Current: plain, and a click goes on without analyzing.
    render(<Page initial={mapped} analyzedAs={mapped} analyze={analyze} next={next}/>);
    expect(screen.getByText('Analysis is current')).toBeInTheDocument();
    expect(button()).not.toHaveClass('primary');
    fireEvent.click(button());
    await waitFor(() => expect(next).toHaveBeenCalledTimes(2));
    expect(analyze).toHaveBeenCalledTimes(1);
  });

  it('with a current analysis and a part without a choice, marks that row instead of going on', async () => {
    const next = vi.fn(), analyze = vi.fn();
    render(<Page analyze={analyze} next={next}/>);
    fireEvent.click(screen.getByRole('button', {name: /Analyze and continue/}));
    expect(row('ghost')).toHaveClass('marked');
    expect(next).not.toHaveBeenCalled();
    expect(analyze).not.toHaveBeenCalled();
  });

  it('is green while the mapping changed, also while a suggestion still waits', () => {
    render(<Page initial={{...start, meshes: {ghost: 'Body'}} as unknown as Project} analyzedAs={start}/>);
    expect(screen.getByRole('button', {name: 'Apply suggested mapping'})).toHaveClass('accept-all');
    expect(screen.getByRole('button', {name: /Analyze and continue/})).toHaveClass('primary');
  });

  it('stays on the page when the new analysis still lists parts without a choice', async () => {
    const next = vi.fn(), analyze = vi.fn(async () => report);
    render(<Page initial={{...start, meshes: {ghost: 'Body'}} as unknown as Project} analyzedAs={start} analyze={analyze} next={next}/>);
    fireEvent.click(screen.getByRole('button', {name: /Analyze and continue/}));
    await waitFor(() => expect(analyze).toHaveBeenCalled());
    await act(async () => undefined);
    expect(next).not.toHaveBeenCalled();
  });

  it('before any Analyze says what it lists and offers it', async () => {
    const analyze = vi.fn();
    render(<Page analyzedAs={null} analyze={analyze}/>);
    expect(screen.getByText('Not analyzed yet')).toBeInTheDocument();
    expect(screen.getByText(/The list of Lady Geist’s parts and the suggested mapping come from Analyze/)).toBeInTheDocument();
    expect(screen.queryByRole('button', {name: /Analyze and continue/})).toBeNull();
    fireEvent.click(screen.getByRole('button', {name: /^Analyze/}));
    expect(analyze).toHaveBeenCalledTimes(1);
    // The prepared model is drawn as it is (no part to colour it yet).
    await scene();
    expect(probe.draw?.yours).toEqual({Body: 'yours', Face: 'yours'});
  });

  it('loads the hero’s own parts only on a click, and keeps them out of the way of Analyze', async () => {
    let finish: (value: ArrayBuffer) => void = () => undefined;
    native.discoverExtras.mockResolvedValue({});
    native.heroScene.mockReturnValue(new Promise<ArrayBuffer>(resolve => { finish = resolve; }));
    render(<Page/>);
    await scene();
    expect(native.heroScene).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', {name: 'Show Lady Geist’s own parts'}));
    await waitFor(() => expect(native.heroScene).toHaveBeenCalledTimes(1));
    expect(native.discoverExtras).toHaveBeenCalledTimes(1);
    // While they load, Analyze waits (both take the backend's one operation at a time).
    expect(screen.getByRole('button', {name: /Analyze and continue/})).toBeDisabled();
    expect(screen.getByText('Loading Lady Geist’s own parts…')).toBeInTheDocument();
    finish(new ArrayBuffer(0));
    expect(probe.mounts).toBe(1);
  });
});

describe('Mesh mapping: the hero’s own pieces of a part', () => {
  const piece = (id: string, label: string, extra: Record<string, unknown> = {}) => ({id, label, vertices: 400, faces: 300, materials: [`models/sample/${id}.vmat`], ...extra});
  const piecesReport = {...report, model: {...report.model, meshes: [
    {...node('ghost'), pieces: [piece('crossbow:crossbow', 'crossbow (sample_crossbow)', {weapon: true}), piece('bag:bag', 'bag (sample_bag)'), piece('gun:weapon', 'weapon (sample_gun)', {weapon: true, gun_replaced: true})]},
    node('gun'), node('ghost_lod1', true), node('gun_lod1', true)]}} as unknown as InspectionReport;
  function PiecesPage({initial, analyze = vi.fn(), shown = piecesReport}: {initial: Project; analyze?: () => void; shown?: InspectionReport}) {
    const [project, setProject] = useState(initial);
    const [steps, setSteps] = useState(0);
    return <><MappingPage project={project} update={next => { setProject(next); setSteps(value => value + 1); }} report={shown} fresh busy={false} analyze={analyze} next={vi.fn()} preview={prepared} load={vi.fn()}/>
      <output data-testid="pieces">{JSON.stringify(project.mesh_pieces ?? null)}</output><output data-testid="steps">{steps}</output></>;
  }
  const mapped = {...start, meshes: {ghost: ['Body', 'Face'], gun: '@keep', ghost_lod1: ['Body', 'Face'], gun_lod1: '@keep'}} as unknown as Project;

  it('lists the pieces under a part that shows your meshes, weapons kept by default', async () => {
    render(<PiecesPage initial={mapped}/>);
    await scene();
    const list = screen.getByRole('list', {name: 'The hero’s own pieces in ghost'});
    expect(within(list).getByRole('switch', {name: 'Keep crossbow (sample_crossbow)'})).toBeChecked();
    expect(within(list).getByRole('switch', {name: 'Keep bag (sample_bag)'})).not.toBeChecked();
    // A weapon your fitted gun stands in for is off by default, and says why.
    expect(within(list).getByRole('switch', {name: 'Keep weapon (sample_gun)'})).not.toBeChecked();
    expect(within(list).getByText('Off by default: your fitted gun follows the same bones.')).toBeInTheDocument();
    expect(within(list).getAllByText('weapon')).toHaveLength(2);
    expect(screen.getByText('1 of 3 kept beside your meshes')).toBeInTheDocument();
    // Listed as kept from the hero and drawn as kept; nothing says it is not drawn while the hero's parts are not loaded.
    expect(screen.getByRole('group', {name: 'The hero’s own pieces kept beside your meshes'}).textContent).toContain('crossbow (sample_crossbow)');
    expect(probe.draw?.pieces).toEqual({'ghost\ncrossbow:crossbow': 'kept'});
    expect(screen.queryByText(/Not drawn here: the hero’s own pieces/)).toBeNull();
    expect(screen.getByTestId('pieces').textContent).toBe('null');
  });

  it('keeps a piece held in a hand by default, a fitted gun or not, and saves only a switch that turns it off', async () => {
    // A held piece is never one the fitted gun stands in for: only weapons are.
    const heldReport = {...report, model: {...report.model, meshes: [
      {...node('ghost'), pieces: [piece('satchel:satchel', 'satchel (sample_satchel)', {held: true}), piece('gun:weapon', 'weapon (sample_gun)', {weapon: true, gun_replaced: true})]},
      node('gun'), node('ghost_lod1', true), node('gun_lod1', true)]}} as unknown as InspectionReport;
    render(<PiecesPage initial={mapped} shown={heldReport}/>);
    await scene();
    const list = screen.getByRole('list', {name: 'The hero’s own pieces in ghost'});
    const satchel = within(list).getByRole('switch', {name: 'Keep satchel (sample_satchel)'});
    expect(satchel).toBeChecked();
    expect(within(list).getByText('held')).toBeInTheDocument();
    expect(within(list).getAllByText('weapon')).toHaveLength(1);
    expect(screen.getByText('1 of 2 kept beside your meshes')).toBeInTheDocument();
    expect(screen.getByTestId('pieces').textContent).toBe('null');
    // Turned off, the choice is saved; turned on again, the default needs no entry.
    fireEvent.click(satchel);
    expect(JSON.parse(screen.getByTestId('pieces').textContent!)).toEqual({ghost: {'satchel:satchel': false}});
    fireEvent.click(satchel);
    expect(screen.getByTestId('pieces').textContent).toBe('null');
  });

  /** The hero's own parts as a packet without meshes, holding the given pieces (each without faces). */
  const heroParts = (pieces: {node: string; id: string}[]) => {
    const json = new TextEncoder().encode(JSON.stringify({schema_version: 1, source: 'm/hero.vmdl', source_sha256: '', up_axis: 'Z', warnings: [], bounds: {min: [0, 0, 0], max: [1, 1, 2]}, meshes: [], bones: [], pieces: pieces.map(piece => ({...piece, parts: []}))}));
    const buffer = new ArrayBuffer(16 + Math.ceil(json.length / 4) * 4);
    const header = new DataView(buffer);
    header.setUint32(0, 0x50424d44, true); header.setUint32(4, 1, true); header.setUint32(8, json.length, true);
    new Uint8Array(buffer, 16).set(json);
    return buffer;
  };

  it('draws a kept piece at once with its switch, from the hero’s own parts and with no Analyze', async () => {
    native.discoverExtras.mockResolvedValue({});
    native.heroScene.mockResolvedValue(heroParts([{node: 'ghost', id: 'crossbow:crossbow'}]));
    const analyze = vi.fn();
    // No part of the hero is kept whole here: only the piece needs the hero's own parts.
    render(<PiecesPage initial={{...mapped, meshes: {...mapped.meshes, gun: '@disable', gun_lod1: '@disable'}} as unknown as Project} analyze={analyze}/>);
    await scene();
    expect(probe.draw?.pieces).toEqual({'ghost\ncrossbow:crossbow': 'kept'});
    // The crossbow is kept by default: the hero's own parts load by themselves, once.
    await waitFor(() => expect(native.heroScene).toHaveBeenCalledTimes(1));
    // Keeping another piece draws it as kept from the parts already loaded.
    fireEvent.click(screen.getByRole('switch', {name: 'Keep bag (sample_bag)'}));
    expect(probe.draw?.pieces).toEqual({'ghost\ncrossbow:crossbow': 'kept', 'ghost\nbag:bag': 'kept'});
    // The loaded parts hold faces for the crossbow, not for the bag: only the bag is said not to be drawn.
    expect(await screen.findByText(/Not drawn here: the hero’s own pieces kept beside your meshes \(bag \(sample_bag\)\)/)).toBeInTheDocument();
    // Switched off, a piece goes at once.
    fireEvent.click(screen.getByRole('switch', {name: 'Keep bag (sample_bag)'}));
    expect(probe.draw?.pieces).toEqual({'ghost\ncrossbow:crossbow': 'kept'});
    expect(screen.queryByText(/Not drawn here: the hero’s own pieces/)).toBeNull();
    fireEvent.click(screen.getByRole('switch', {name: 'Keep crossbow (sample_crossbow)'}));
    expect(probe.draw?.pieces).toEqual({});
    expect(analyze).not.toHaveBeenCalled();
    expect(native.heroScene).toHaveBeenCalledTimes(1);
    expect(probe.mounts).toBe(1);
  });

  it('a switch that keeps a piece loads the hero’s own parts when none was kept on opening', async () => {
    native.discoverExtras.mockResolvedValue({});
    native.heroScene.mockResolvedValue(heroParts([{node: 'ghost', id: 'bag:bag'}]));
    render(<PiecesPage initial={{...mapped, mesh_pieces: {ghost: {'crossbow:crossbow': false}}} as unknown as Project}/>);
    await scene();
    fireEvent.click(screen.getByRole('switch', {name: 'Keep bag (sample_bag)'}));
    await waitFor(() => expect(native.heroScene).toHaveBeenCalledTimes(1));
  });

  it('lists what is not drawn with the Chinese list mark, and with ", " in English', async () => {
    native.discoverExtras.mockResolvedValue({});
    native.heroScene.mockResolvedValue(heroParts([]));
    const shown = {...piecesReport, model: {...piecesReport.model, meshes: [...piecesReport.model.meshes, node('holster'), node('sword', false, {carried: true}), node('shield', false, {carried: true})]}} as unknown as InspectionReport;
    render(<PiecesPage shown={shown} initial={{...mapped, meshes: {...mapped.meshes, holster: '@keep', sword: '@keep', shield: '@keep'}} as unknown as Project}/>);
    await scene();
    fireEvent.click(screen.getByRole('switch', {name: 'Keep bag (sample_bag)'}));
    expect(await screen.findByText(/^Not drawn here: gun, holster\. /)).toBeInTheDocument();
    expect(screen.getByText(/^Not drawn here: sword, shield\. /)).toBeInTheDocument();
    expect(screen.getByText(/\(crossbow \(sample_crossbow\), bag \(sample_bag\)\)/)).toBeInTheDocument();
    await act(() => setLanguage('zh-CN'));
    expect(screen.getByText(/gun、holster/)).toBeInTheDocument();
    expect(screen.getByText(/sword、shield/)).toBeInTheDocument();
    expect(screen.getByText(/crossbow \(sample_crossbow\)、bag \(sample_bag\)/)).toBeInTheDocument();
    await act(() => setLanguage('en'));
    localStorage.removeItem(MIRROR_KEY);
  });

  it('saves a switch only where it differs from the default, one step per switch', async () => {    render(<PiecesPage initial={mapped}/>);
    await scene();
    fireEvent.click(screen.getByRole('switch', {name: 'Keep crossbow (sample_crossbow)'}));
    expect(JSON.parse(screen.getByTestId('pieces').textContent!)).toEqual({ghost: {'crossbow:crossbow': false}});
    fireEvent.click(screen.getByRole('switch', {name: 'Keep bag (sample_bag)'}));
    expect(JSON.parse(screen.getByTestId('pieces').textContent!)).toEqual({ghost: {'crossbow:crossbow': false, 'bag:bag': true}});
    expect(screen.getByTestId('steps').textContent).toBe('2');
    // Back to the defaults: nothing is saved.
    fireEvent.click(screen.getByRole('switch', {name: 'Keep crossbow (sample_crossbow)'}));
    fireEvent.click(screen.getByRole('switch', {name: 'Keep bag (sample_bag)'}));
    expect(screen.getByTestId('pieces').textContent).toBe('null');
  });

  it('lists no pieces under a part that keeps the hero’s own model, and the suggestion names what it keeps', async () => {
    render(<PiecesPage initial={{...mapped, meshes: {ghost: '@keep'}} as unknown as Project}/>);
    await scene();
    expect(screen.queryByRole('list', {name: 'The hero’s own pieces in ghost'})).toBeNull();
    // Without a choice for the part the suggestion puts your meshes on it, and keeps its weapon.
    cleanup();
    render(<PiecesPage initial={{...start, meshes: {}} as unknown as Project}/>);
    await scene();
    expect(screen.getByText('Kept from the hero beside your meshes: crossbow (sample_crossbow).')).toBeInTheDocument();
  });

  it('lists the pieces of a gun part kept whole, every one kept by default, and saves only a switch turned off', async () => {
    const gunReport = {...report, model: {...report.model, meshes: [
      node('ghost'), {...node('gun'), gun_pieces: [piece('hose:weapon_hose', 'weapon_hose (sample_hose)', {on_body: true}), piece('sight:weapon_sight', 'weapon_sight (sample_gun)')]},
      node('ghost_lod1', true), node('gun_lod1', true)]}} as unknown as InspectionReport;
    render(<PiecesPage initial={mapped} shown={gunReport}/>);
    await scene();
    const list = screen.getByRole('list', {name: 'The hero’s own pieces in gun'});
    const hose = within(list).getByRole('switch', {name: 'Keep weapon_hose (sample_hose)'});
    expect(hose).toBeChecked();
    expect(within(list).getByRole('switch', {name: 'Keep weapon_sight (sample_gun)'})).toBeChecked();
    expect(within(list).getAllByText('hangs on the body')).toHaveLength(1);
    expect(screen.getByText('2 of 2 kept')).toBeInTheDocument();
    expect(screen.getByTestId('pieces').textContent).toBe('null');
    fireEvent.click(hose);
    expect(JSON.parse(screen.getByTestId('pieces').textContent!)).toEqual({gun: {'hose:weapon_hose': false}});
    expect(screen.getByText('1 of 2 kept')).toBeInTheDocument();
    fireEvent.click(hose);
    expect(screen.getByTestId('pieces').textContent).toBe('null');
    // The gun showing your meshes, or a detail level: no rows.
    cleanup();
    render(<PiecesPage initial={{...mapped, meshes: {...mapped.meshes, gun: ['Body'], gun_lod1: ['Body']}} as unknown as Project} shown={gunReport}/>);
    await scene();
    expect(screen.queryByRole('list', {name: 'The hero’s own pieces in gun'})).toBeNull();
  });
});

describe('Mesh mapping: your model’s separate parts', () => {
  const part = (id: string, materials: string[], faces: number) => ({id, materials, pieces: 3, faces, vertices: faces * 2});
  const partsReport = {...report, own_parts: {Body: [part('cape+cape_trim', ['models/sample/cape.vmat', 'models/sample/cape_trim.vmat'], 2400), part('hat', ['models/sample/prepared/hat_0ae57f18.vmat'], 600)]}} as unknown as InspectionReport;
  const mapped = {...start, meshes: {ghost: ['Body', 'Face'], gun: '@keep', ghost_lod1: ['Body', 'Face'], gun_lod1: '@keep'}} as unknown as Project;
  function PartsPage({initial = mapped, shown = partsReport}: {initial?: Project; shown?: InspectionReport}) {
    const [project, setProject] = useState(initial);
    const [steps, setSteps] = useState(0);
    return <><MappingPage project={project} update={next => { setProject(next); setSteps(value => value + 1); }} report={shown} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={prepared} load={vi.fn()}/>
      <output data-testid="parts">{JSON.stringify(project.own_parts ?? null)}</output><output data-testid="steps">{steps}</output></>;
  }
  const list = () => screen.getByRole('list', {name: 'Separate parts of Body'});

  it('lists them folded with their count under the part that shows the mesh, every one kept, largest first', async () => {
    render(<PartsPage/>);
    await scene();
    const fold = document.querySelector<HTMLDetailsElement>('tr[data-own-parts="Body"] details')!;
    expect(fold.open).toBe(false);
    expect(fold.querySelector('summary')!.textContent).toContain('Your model’s separate parts');
    expect(fold.querySelector('summary')!.textContent).toContain('2 of 2 kept');
    // Under the first (not lower-detail) part that shows the mesh, never under a detail level.
    expect(row('ghost').nextElementSibling?.getAttribute('data-own-parts')).toBe('Body');
    expect(document.querySelectorAll('tr[data-own-parts]')).toHaveLength(1);
    const switches = within(list()).getAllByRole('switch');
    expect(switches.map(s => s.getAttribute('aria-label'))).toEqual(['Keep cape, cape_trim', 'Keep hat']);
    expect(switches.every(s => (s as HTMLInputElement).checked)).toBe(true);
    expect(within(list()).getByText('2400 faces')).toBeInTheDocument();
    expect(screen.getByTestId('parts').textContent).toBe('null');
    expect(probe.draw?.parts).toEqual({});
  });

  it('saves only a part switched off, one step per switch, draws it as switched off and stays open', async () => {
    render(<PartsPage/>);
    await scene();
    fireEvent.click(within(list()).getByRole('switch', {name: 'Keep cape, cape_trim'}));
    expect(JSON.parse(screen.getByTestId('parts').textContent!)).toEqual({Body: {'cape+cape_trim': false}});
    expect(screen.getByTestId('steps').textContent).toBe('1');
    expect(probe.draw?.parts).toEqual({'Body\ncape+cape_trim': 'off'});
    expect(document.querySelector<HTMLDetailsElement>('tr[data-own-parts="Body"] details')!.open).toBe(true);
    expect(document.querySelector('tr[data-own-parts="Body"] summary')!.textContent).toContain('1 of 2 kept');
    fireEvent.click(within(list()).getByRole('switch', {name: 'Keep cape, cape_trim'}));
    expect(screen.getByTestId('parts').textContent).toBe('null');
    expect(probe.draw?.parts).toEqual({});
  });

  it('opens unfolded while a part is off, and pointing at a row lights that part', async () => {
    render(<PartsPage initial={{...mapped, own_parts: {Body: {hat: false}}} as unknown as Project}/>);
    await scene();
    expect(document.querySelector<HTMLDetailsElement>('tr[data-own-parts="Body"] details')!.open).toBe(true);
    expect(within(list()).getByRole('switch', {name: 'Keep hat'})).not.toBeChecked();
    fireEvent.mouseEnter(within(list()).getByRole('switch', {name: 'Keep cape, cape_trim'}).closest('li')!);
    expect(probe.draw?.litParts).toEqual(['Body\ncape+cape_trim']);
    fireEvent.mouseLeave(within(list()).getByRole('switch', {name: 'Keep cape, cape_trim'}).closest('li')!);
    expect(probe.draw?.litParts).toEqual([]);
  });

  it('lists nothing for a mesh no part shows, nor for a report without parts', async () => {
    render(<PartsPage initial={{...mapped, meshes: {ghost: ['Face'], gun: '@keep', ghost_lod1: ['Face'], gun_lod1: '@keep'}} as unknown as Project}/>);
    await scene();
    expect(document.querySelector('tr[data-own-parts]')).toBeNull();
    cleanup();
    render(<PartsPage shown={report}/>);
    await scene();
    expect(document.querySelector('tr[data-own-parts]')).toBeNull();
  });
});

describe('Mesh mapping: the hero’s own parts load by themselves while a piece is kept', () => {
  const piece = (id: string, label: string, extra: Record<string, unknown> = {}) => ({id, label, vertices: 400, faces: 300, materials: [`models/sample/${id}.vmat`], ...extra});
  const piecesReport = {...report, model: {...report.model, meshes: [
    {...node('ghost'), pieces: [piece('crossbow:crossbow', 'crossbow (sample_crossbow)', {weapon: true}), piece('bag:bag', 'bag (sample_bag)')]},
    node('gun'), node('ghost_lod1', true), node('gun_lod1', true)]}} as unknown as InspectionReport;
  const mapped = {...start, meshes: {ghost: ['Body', 'Face'], gun: '@disable', ghost_lod1: ['Body', 'Face'], gun_lod1: '@disable'}} as unknown as Project;
  function KeptPage({initial, ...props}: Props & {initial: Project}) {
    const [project, setProject] = useState(initial);
    return <MappingPage project={project} update={setProject} report={piecesReport} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={prepared} load={vi.fn()} autoPreviews={false} {...props}/>;
  }
  /** Long enough for an automatic load to have started (it waits a short pause first). */
  const settle = () => act(() => new Promise(resolve => setTimeout(resolve, 200)));
  beforeEach(() => { native.discoverExtras.mockResolvedValue({}); });

  it('a weapon kept by default loads them on opening, with Load 3D previews automatically off, and Analyze waits', async () => {
    let finish: (value: ArrayBuffer) => void = () => undefined;
    native.heroScene.mockReturnValue(new Promise<ArrayBuffer>(resolve => { finish = resolve; }));
    render(<KeptPage initial={mapped}/>);
    await scene();
    await waitFor(() => expect(native.heroScene).toHaveBeenCalledTimes(1));
    expect(screen.getByText('Loading Lady Geist’s own parts…')).toBeInTheDocument();
    expect(screen.getByRole('button', {name: /Analyze and continue/})).toBeDisabled();
    finish(new ArrayBuffer(0));
    await settle();
    expect(native.heroScene).toHaveBeenCalledTimes(1);
  });

  it('a saved Keep switch loads them on opening, once, whatever the switches do next', async () => {
    native.heroScene.mockReturnValue(new Promise<ArrayBuffer>(() => undefined));
    render(<KeptPage initial={{...mapped, mesh_pieces: {ghost: {'crossbow:crossbow': false, 'bag:bag': true}}} as unknown as Project}/>);
    await scene();
    await waitFor(() => expect(native.heroScene).toHaveBeenCalledTimes(1));
    fireEvent.click(screen.getByRole('switch', {name: 'Keep crossbow (sample_crossbow)'}));
    fireEvent.click(screen.getByRole('switch', {name: 'Keep crossbow (sample_crossbow)'}));
    await settle();
    expect(native.heroScene).toHaveBeenCalledTimes(1);
  });

  it('a project without a kept piece loads nothing by itself', async () => {
    render(<KeptPage initial={{...mapped, mesh_pieces: {ghost: {'crossbow:crossbow': false}}} as unknown as Project}/>);
    await scene();
    await settle();
    expect(native.heroScene).not.toHaveBeenCalled();
    expect(native.discoverExtras).not.toHaveBeenCalled();
    expect(screen.getByRole('button', {name: 'Show Lady Geist’s own parts'})).toBeInTheDocument();
  });

  it('a failed load is not tried again by itself; Try again does', async () => {
    native.heroScene.mockRejectedValue({kind: 'io', message: 'The archive could not be read', details: ''});
    render(<KeptPage initial={mapped}/>);
    await scene();
    expect(await screen.findByText(/Lady Geist’s own parts could not be loaded/)).toBeInTheDocument();
    // A switch change is no new attempt either.
    fireEvent.click(screen.getByRole('switch', {name: 'Keep bag (sample_bag)'}));
    await settle();
    expect(native.heroScene).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole('button', {name: 'Try again'}));
    await waitFor(() => expect(native.heroScene).toHaveBeenCalledTimes(2));
  });
});

describe('Mesh mapping: the little door at a reload', () => {
  const doorReport = {
    ...report,
    model: {...report.model, meshes: [node('doorman'), node('reload_door'), node('reload_door_lod1', true)]},
    reload_door: {nodes: ['reload_door', 'reload_door_lod1'], pieces: [{node: 'doorman', id: 'doorman_door:door_hinge'}]},
  } as unknown as InspectionReport;
  const doorProject = {...start, hero_name: 'Doorman', meshes: {doorman: 'Body', reload_door: '@disable', reload_door_lod1: '@disable'}} as unknown as Project;
  function DoorPage({withOffer = true, door}: {withOffer?: boolean; door?: object}) {
    const [project, setProject] = useState(door ? {...doorProject, customization: {...doorProject.customization, reload_door: door}} as Project : doorProject);
    const [updates, setUpdates] = useState(0);
    const shown = withOffer ? doorReport : {...doorReport, reload_door: undefined} as InspectionReport;
    return <><MappingPage project={project} update={next => { setProject(next); setUpdates(n => n + 1); }} report={shown} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={prepared} load={vi.fn()}/>
      <output data-testid="door-project">{JSON.stringify({meshes: project.meshes, pieces: project.mesh_pieces ?? null, show: project.customization.reload_door?.show ?? null, updates})}</output></>;
  }
  const state = () => JSON.parse(screen.getByTestId('door-project').textContent!);

  it('says nothing while the app keeps the choice switched off (no offer in the report)', () => {
    render(<DoorPage withOffer={false}/>);
    expect(screen.queryByRole('region', {name: 'The little door at a reload'})).toBeNull();
  });

  it('shows the game’s door whole in one change, and leaves it out again', () => {
    render(<DoorPage/>);
    const section = screen.getByRole('region', {name: 'The little door at a reload'});
    expect(section.textContent).toContain('Doorman opens a little door at a reload and at a parry. Your model leaves it out, and its glowing outline too.');
    fireEvent.click(within(section).getByRole('button', {name: 'Show the game’s door'}));
    expect(state()).toEqual({meshes: {doorman: 'Body', reload_door: '@keep', reload_door_lod1: '@keep'}, pieces: {doorman: {'doorman_door:door_hinge': true}}, show: 'game_door', updates: 1});
    expect(section.textContent).toContain('The game’s door shows at a reload and at a parry, whole and with its glowing outline.');
    fireEvent.click(within(section).getByRole('button', {name: 'Leave the door out'}));
    expect(state()).toEqual({meshes: {doorman: 'Body', reload_door: '@disable', reload_door_lod1: '@disable'}, pieces: null, show: 'left_out', updates: 2});
  });

  it('names your own object chosen on Objects, and its button swaps it for the game’s door (the same stored choice)', () => {
    render(<DoorPage door={{show: 'own', source: 'C:/sign.glb'}}/>);
    const section = screen.getByRole('region', {name: 'The little door at a reload'});
    expect(section.textContent).toContain('Your own object takes the door’s place at a reload and at a parry (Extras, Objects). The glowing outline is left out.');
    fireEvent.click(within(section).getByRole('button', {name: 'Show the game’s door'}));
    expect(state()).toEqual({meshes: {doorman: 'Body', reload_door: '@keep', reload_door_lod1: '@keep'}, pieces: {doorman: {'doorman_door:door_hinge': true}}, show: 'game_door', updates: 1});
  });
});
