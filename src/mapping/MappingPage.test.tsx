import { useEffect, useState } from 'react';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project } from '../models';
import type { InspectionReport } from '../build/models';
import type { PreviewScene } from '../preview/packet';
import { reviewedProject } from '../build/testFixtures';
import { MappingPage } from './MappingPage';
import type { MappingDraw, MappingPick } from './MappingScene';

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

beforeEach(() => { probe.mounts = 0; probe.draw = null; probe.pick = null; native.heroScene.mockReset(); native.discoverExtras.mockReset(); });

describe('Mesh mapping, step 4 of 6', () => {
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
  function PiecesPage({initial}: {initial: Project}) {
    const [project, setProject] = useState(initial);
    const [steps, setSteps] = useState(0);
    return <><MappingPage project={project} update={next => { setProject(next); setSteps(value => value + 1); }} report={piecesReport} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={prepared} load={vi.fn()}/>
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
    // Listed as kept from the hero, and said not to be drawn in the preview.
    expect(screen.getByRole('group', {name: 'The hero’s own pieces kept beside your meshes'}).textContent).toContain('crossbow (sample_crossbow)');
    expect(screen.getByText(/Not drawn here: the hero’s own pieces kept beside your meshes \(crossbow \(sample_crossbow\)\)/)).toBeInTheDocument();
    expect(screen.getByTestId('pieces').textContent).toBe('null');
  });

  it('saves a switch only where it differs from the default, one step per switch', async () => {
    render(<PiecesPage initial={mapped}/>);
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
});
