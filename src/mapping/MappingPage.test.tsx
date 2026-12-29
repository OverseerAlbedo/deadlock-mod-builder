import { readFileSync } from 'node:fs';
import { useEffect, useState } from 'react';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project } from '../models';
import { ARCHIVE, archiveUnread, expectBeside, FAILURES } from '../components/archiveUnread';
import { SettingsDoor } from '../components/OpenSettings';
import type { InspectionReport } from '../build/models';
import type { PreviewScene } from '../preview/packet';
import { reviewedProject } from '../build/testFixtures';
import { MappingPage } from './MappingPage';
import { forgetScene, heroSceneKey } from '../extras/colorScenes';
import type { MappingDraw, MappingPick } from './MappingScene';
import { MIRROR_KEY, setLanguage } from '../i18n';
import { StudioModeProvider } from '../studio/Explanations';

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
const row = (name: string) => document.querySelector<HTMLElement>(`[data-node="${name}"]`)!;
/** Chooses a part's Action among its three choices. */
const ACTIONS: Record<string, string> = {map: 'Map replacement meshes', '@keep': 'Keep original', '@disable': 'Disable'};
const choose = (node: string, value: string) => fireEvent.click(within(screen.getByRole('radiogroup', {name: `Action for ${node}`})).getByRole('radio', {name: ACTIONS[value]}));
const scene = () => screen.findByTestId('mapping-scene');
/** Opens a part on the board (a press on its card) and returns the opened part under the board. */
const openPart = (name: string) => { fireEvent.click(row(name)); return opened(); };
const opened = () => document.querySelector<HTMLElement>('.mapping-drawer')!;
const lane = (key: string) => document.querySelector<HTMLElement>(`[data-lane="${key}"]`)!;
const inLane = (key: string) => [...lane(key).querySelectorAll<HTMLElement>('[data-node]')].map(card => card.dataset.node);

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
    choose('gun', '@keep');
    expect(sub()).toBe('from this mapping, before Analyze');
  });

  it('keeps a part opened the moment the analysis is drawn: the page\'s own first part does not replace it', async () => {
    let arrive: () => void = () => undefined;
    function Analyzed() {
      const [there, setThere] = useState(false);
      useEffect(() => { arrive = () => setThere(true); }, []);
      return <MappingPage project={start} update={vi.fn()} report={there ? report : null} fresh={there} busy={false} analyze={vi.fn()} next={vi.fn()} preview={prepared} load={vi.fn()}/>;
    }
    const {container} = render(<Analyzed/>);
    let pressed = false;
    // Runs right after the drawing, before the page's effects.
    const seen = new MutationObserver(() => { if (!pressed && row('gun')) { pressed = true; row('gun').click(); } });
    seen.observe(container, {childList: true, subtree: true});
    setTimeout(() => arrive());
    await waitFor(() => expect(opened()).not.toBeNull());
    seen.disconnect();
    await act(async () => {});
    expect(pressed).toBe(true);
    expect(opened().dataset.opened).toBe('gun');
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
    choose('ghost', 'map');
    expect(probe.draw?.yours).toEqual({Body: 'yours', Face: 'missing'});
    expect(probe.draw?.hero.ghost).toBe('hidden');
    fireEvent.click(within(screen.getByRole('group', {name: 'Replacement meshes for ghost'})).getByLabelText('Face'));
    expect(probe.draw?.yours).toEqual({Body: 'yours', Face: 'yours'});
    choose('gun', '@keep');
    expect(probe.draw?.hero.gun).toBe('kept');
    choose('gun', '@disable');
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

  it('says what pointing and clicking do over the view, once, and what it does not draw under it', async () => {
    const {rerender} = render(<Page/>); await scene();
    expect(document.querySelector('.mapping-view-pill')).toHaveTextContent('Point at a card to light its parts · Click a part to find its card');
    const notes = document.querySelector('.mapping-view-notes')!;
    expect(notes.textContent).toMatch(/^Changes show here at once.*Lower detail levels are not drawn\./);
    expect(notes.textContent).not.toMatch(/Point at|click a part/i);
    // The opened part has no separate parts to point at.
    expect(document.querySelector('.mapping-drawer-hint')).toBeNull();
    // Changed since the last Analyze: the head says that the view follows at once.
    fireEvent.click(within(row('gun')).getByRole('radio', {name: 'Keep original'}));
    expect(document.querySelector('.mapping-source')).toHaveTextContent('What each part shows, here and in the 3D view, follows your changes at once.');
    expect(notes.textContent).toMatch(/^Lower detail levels are not drawn\./);
    // No model in the view: nothing to point at.
    rerender(<Page preview={null}/>);
    expect(document.querySelector('.mapping-view-pill')).toBeNull();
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

  it('lays the parts in lanes by what is in game, from the same rows, and a press on a card opens it', async () => {
    render(<Page initial={{...start, meshes: {ghost: 'Body', ghost_lod1: 'Body', gun: '@disable'}} as unknown as Project}/>);
    // A lower-detail level with a choice follows its part; one that needs a choice is a card of its own.
    expect(inLane('choice')).toEqual(['gun_lod1']);
    expect(inLane('yours')).toEqual(['ghost']);
    expect(inLane('kept')).toEqual([]);
    expect(inLane('off')).toEqual(['gun']);
    expect(within(lane('missing')).getByText('Not shown in game')).toBeInTheDocument();
    expect(within(lane('missing')).getByRole('button', {name: 'Face'})).toBeInTheDocument();
    // In "Your meshes" a card names the meshes it shows.
    expect(within(row('ghost')).getByText('Body')).toBeInTheDocument();
    // One button for the unused meshes on the page.
    expect(screen.getAllByRole('button', {name: /Add it to/})).toHaveLength(1);
    // The part opened first is the first showing your meshes; a press on another card opens it instead.
    expect(within(opened()).getByRole('heading', {name: 'ghost'})).toBeInTheDocument();
    expect(within(openPart('gun')).getByRole('heading', {name: 'gun'})).toBeInTheDocument();
    expect(row('gun')).toHaveClass('open');
    expect(row('ghost')).not.toHaveClass('open');
    fireEvent.click(within(lane('missing')).getByRole('button', {name: 'Add it to ghost and its lower-detail levels'}));
    expect(saved()).toMatchObject({ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face']});
    expect(document.querySelector('[data-lane="missing"]')).toBeNull();
  });

  it('moves a card to its new lane at once when one of its three buttons is pressed, the same choice as the cards under the board', async () => {
    render(<Page initial={{...start, meshes: {ghost: ['Body'], ghost_lod1: ['Body']}} as unknown as Project}/>);
    await scene();
    const actions = within(screen.getByRole('radiogroup', {name: 'Action for gun'}));
    expect(actions.getAllByRole('radio').map(radio => radio.textContent)).toEqual(['Yours', 'Keep', 'Off']);
    fireEvent.click(actions.getByRole('radio', {name: 'Keep original'}));
    expect(saved()).toMatchObject({gun: '@keep'});
    expect(inLane('kept')).toEqual(['gun']);
    expect(within(screen.getByRole('radiogroup', {name: 'Action for gun'})).getByRole('radio', {name: 'Keep original'})).toBeChecked();
    // The arrow keys move along the three and choose.
    fireEvent.keyDown(within(screen.getByRole('radiogroup', {name: 'Action for gun'})).getByRole('radio', {name: 'Keep original'}), {key: 'ArrowRight'});
    expect(saved()).toMatchObject({gun: '@disable'});
    expect(inLane('off')).toEqual(['gun']);
    // The opened part's choice cards are the same choice.
    const cards = within(within(openPart('gun')).getByRole('radiogroup', {name: 'Action'}));
    expect(cards.getByRole('radio', {name: /Disable/})).toBeChecked();
    fireEvent.click(cards.getByRole('radio', {name: /Map replacement meshes/}));
    expect(saved()).toMatchObject({gun: 'Body'});
    expect(inLane('yours')).toEqual(['ghost', 'gun']);
  });

  it('names a shown mesh with no picture and no UV map, drawn in game as a plain shell, without changing anything', async () => {
    const uvs = {offset: 0, count: 0};
    const shells = {...prepared, metadata: {...prepared.metadata, meshes: [{name: 'Body / skin', source_name: 'Body', material: 'skin', uvs}, {name: 'Face / shell', source_name: 'Face', material: 'shell', uvs: null}]}} as unknown as PreviewScene;
    const materials = {skin: {mode: 'generate', textures: {color: 'skin.png'}}, shell: {mode: 'generate', textures: {}}};
    const update = vi.fn();
    const initial = {...start, materials, meshes: {ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], gun: '@disable', gun_lod1: '@disable'}} as unknown as Project;
    const view = render(<MappingPage project={initial} update={update} report={report} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={shells} load={vi.fn()}/>);
    await scene();
    expect(screen.getByText('Drawn in the game as a plain shell: Face. It has no image and no UV map. If it is a helper mesh (such as a shadow or outline shell), untick it in every part that shows it (click a part to open it).')).toBeInTheDocument();
    // Not while the mesh is not shown, nor when its material has a picture.
    view.rerender(<MappingPage project={{...initial, meshes: {ghost: 'Body', ghost_lod1: 'Body', gun: '@disable', gun_lod1: '@disable'}} as unknown as Project} update={update} report={report} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={shells} load={vi.fn()}/>);
    expect(screen.queryByText(/Drawn in the game as a plain shell/)).toBeNull();
    view.rerender(<MappingPage project={{...initial, materials: {...materials, shell: {mode: 'generate', textures: {color: 'shell.png'}}}} as unknown as Project} update={update} report={report} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={shells} load={vi.fn()}/>);
    expect(screen.queryByText(/Drawn in the game as a plain shell/)).toBeNull();
    expect(update).not.toHaveBeenCalled();
  });

  it('names a plain shell on arrival, before the 3D view is loaded, without loading it', () => {
    const load = vi.fn(), update = vi.fn();
    const known = {...report, dmx: {...report.dmx, meshes: [{name: 'Body', vertex_attributes: ['position$0', 'texcoord$0']}, {name: 'Face', vertex_attributes: ['position$0']}], materials: ['skin', 'shell']}, own_parts: {Face: [{id: 'a', materials: ['shell'], pieces: 1, faces: 1, vertices: 3}]}} as unknown as InspectionReport;
    const initial = {...start, dmx: 'model.dmx', materials: {skin: {mode: 'generate', textures: {color: 'skin.png'}}, shell: {mode: 'generate', textures: {}}}, meshes: {ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], gun: '@disable', gun_lod1: '@disable'}} as unknown as Project;
    const page = (value: InspectionReport, project = initial) => <MappingPage project={project} update={update} report={value} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={null} load={load}/>;
    const view = render(page(known));
    expect(within(screen.getByRole('region', {name: 'Worth a look'})).getByRole('note')).toHaveTextContent('Drawn in the game as a plain shell: Face. It has no image and no UV map.');
    view.rerender(page({...known, own_parts: undefined}));
    expect(screen.getByRole('note')).toHaveTextContent('Drawn in the game as a plain shell: Face. It has no UV map, so no image can be laid on it.');
    // Unticked in the part: gone from its reused lower-detail level too, whatever that row still names.
    const unticked = {...initial, meshes: {...initial.meshes, ghost: 'Body'}} as unknown as Project;
    view.rerender(page(known, unticked));
    expect(screen.queryByRole('region', {name: 'Worth a look'})).toBeNull();
    // Where the levels keep their own rows, it is still shown there: the note stays and says where.
    view.rerender(page(known, {...unticked, lod_strategy: 'custom'} as unknown as Project));
    expect(screen.getAllByRole('note').map(note => note.textContent)).toEqual([expect.stringMatching(/^Drawn in the game as a plain shell: Face\./), 'Face: still shown in 1 lower-detail row, under Lower detail of ghost.']);
    view.rerender(page(known, {...initial, meshes: {...initial.meshes, ghost: 'Body', ghost_lod1: 'Body'}} as unknown as Project));
    expect(screen.queryByRole('region', {name: 'Worth a look'})).toBeNull();
    expect(load).not.toHaveBeenCalled(); expect(update).not.toHaveBeenCalled();
  });

  it('Apply suggested mapping does not bring back a plain shell the user unticked; the button under Not shown in game does', () => {
    const meshes = ['Body', 'Face', 'Hair'].map(name => ({name, vertex_attributes: name === 'Face' ? ['position$0'] : ['position$0', 'texcoord$0']}));
    const known = {...report, dmx: {...report.dmx, meshes, materials: ['skin', 'shell']}, own_parts: {Face: [{id: 'a', materials: ['shell'], pieces: 1, faces: 1, vertices: 3}]}} as unknown as InspectionReport;
    const materials = {skin: {mode: 'generate', textures: {color: 'skin.png'}}, shell: {mode: 'generate', textures: {}}};
    let saved: Project | null = null;
    function Page({first}: {first: Record<string, unknown>}) {
      const [project, setProject] = useState({...start, materials, meshes: {gun: '@disable', gun_lod1: '@disable', ...first}} as unknown as Project);
      saved = project;
      return <MappingPage project={project} update={setProject} report={known} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={null} load={vi.fn()}/>;
    }
    const head = () => document.querySelector('.mapping-apply-text')!.textContent, fold = () => document.querySelector('.mapping-apply details')!;
    render(<Page first={{ghost: 'Body', ghost_lod1: 'Body'}}/>);
    expect(head()).toBe('Suggested mapping: adds 1 of your meshes that no part shows to ghost and its lower-detail level.');
    expect(fold()).toHaveTextContent('Not added (no image and no UV map): Face.');
    fireEvent.click(screen.getByRole('button', {name: 'Apply suggested mapping'}));
    expect(saved!.meshes).toMatchObject({ghost: ['Body', 'Hair'], ghost_lod1: ['Body', 'Hair']});
    expect(screen.queryByRole('region', {name: 'Worth a look'})).toBeNull();
    // The shell is the only mesh left over: nothing to suggest, and the fold still says why.
    expect(head()).toMatch(/^Nothing left to suggest: every part of .* has a choice\.$/);
    expect(screen.getByRole('button', {name: 'Apply suggested mapping'})).toBeDisabled();
    expect(fold()).toHaveTextContent('Not added (no image and no UV map): Face.');
    // Its chip carries the mark and the reason, and it is the user's own press that adds it.
    const chip = screen.getByRole('button', {name: 'Face'});
    expect(chip).toHaveTextContent('Faceplain shell');
    expect(chip).toHaveAttribute('title', 'The game draws this mesh as a plain shell: it has no image and no UV map. The suggestion does not add it.');
    fireEvent.click(screen.getByRole('button', {name: /^Add it to ghost/}));
    expect(saved!.meshes).toMatchObject({ghost: ['Body', 'Hair', 'Face'], ghost_lod1: ['Body', 'Hair', 'Face']});
    expect(screen.getByRole('region', {name: 'Worth a look'})).toBeInTheDocument();
    expect(fold()).not.toHaveTextContent('Not added');
  });

  it('a mesh in one piece is a plain shell before the 3D view is loaded, by the materials the analysis names for it', () => {
    const meshes = (named: boolean) => [{name: 'Body', vertex_attributes: ['texcoord$0'], materials: ['skin']}, {name: 'Face', vertex_attributes: ['position$0'], materials: ['shell']}]
      .map(({materials, ...mesh}) => named ? {...mesh, materials} : mesh);
    const known = (named: boolean) => ({...report, dmx: {...report.dmx, meshes: meshes(named), materials: ['skin', 'shell']}}) as unknown as InspectionReport;
    const project = {...start, materials: {skin: {mode: 'generate', textures: {color: 'skin.png'}}, shell: {mode: 'generate', textures: {}}}, meshes: {ghost: 'Body', ghost_lod1: 'Body', gun: '@disable', gun_lod1: '@disable'}} as unknown as Project;
    const page = (named: boolean) => <MappingPage project={project} update={vi.fn()} report={known(named)} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={null} load={vi.fn()}/>;
    const view = render(page(true));
    expect(screen.getByRole('button', {name: 'Face'})).toHaveTextContent('Faceplain shell');
    expect(screen.getByRole('button', {name: 'Apply suggested mapping'})).toBeDisabled();
    expect(document.querySelector('.mapping-apply details')).toHaveTextContent('Not added (no image and no UV map): Face.');
    // A report from an earlier version does not say it: no mark, and the suggestion adds the mesh.
    view.rerender(page(false));
    expect(screen.getByRole('button', {name: 'Face'})).not.toHaveTextContent('plain shell');
    expect(screen.getByRole('button', {name: 'Apply suggested mapping'})).toBeEnabled();
  });

  it('the button under Not shown in game adds the others when a plain shell stands beside them; the fold names it first', async () => {
    const meshes = ['Body', 'Hair', 'Rope', 'Face'].map(name => ({name, vertex_attributes: name === 'Face' ? [] : ['texcoord$0']}));
    const known = {...report, dmx: {...report.dmx, meshes, materials: ['skin', 'shell']}, own_parts: {Face: [{id: 'a', materials: ['shell'], pieces: 1, faces: 1, vertices: 3}]}} as unknown as InspectionReport;
    const materials = {skin: {mode: 'generate', textures: {color: 'skin.png'}}, shell: {mode: 'generate', textures: {}}};
    const update = vi.fn();
    render(<MappingPage project={{...start, materials, meshes: {ghost: 'Body', ghost_lod1: 'Body', gun: '@disable', gun_lod1: '@disable'}} as unknown as Project} update={update} report={known} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={null} load={vi.fn()}/>);
    const lane = document.querySelector<HTMLElement>('[data-lane=missing]')!;
    expect([...lane.querySelectorAll('.mapping-chip')].map(chip => chip.textContent)).toEqual(['Faceplain shell', 'Hair', 'Rope']);
    expect(document.querySelector('.mapping-apply .disclosure-content')!.firstElementChild).toHaveTextContent('Not added (no image and no UV map): Face.');
    fireEvent.click(within(lane).getByRole('button', {name: 'Add the other 2 to ghost and its lower-detail levels'}));
    expect((update.mock.calls[0][0] as Project).meshes).toMatchObject({ghost: ['Body', 'Hair', 'Rope'], ghost_lod1: ['Body', 'Hair', 'Rope']});
    // The count that opens every mesh, where the page's fit folds them.
    const more = lane.querySelector('.mapping-more')!;
    expect(lane).not.toHaveAttribute('data-all'); expect(more).toHaveAttribute('aria-expanded', 'false');
    fireEvent.click(more);
    expect(lane).toHaveAttribute('data-all'); expect(more).toHaveTextContent('Show fewer');
    fireEvent.click(more);
    expect(lane).not.toHaveAttribute('data-all');
    await act(() => setLanguage('zh-CN'));
    expect(within(lane).getByRole('button', {name: '将其余 2 个添加到 ghost 及其低细节层级'})).toBeInTheDocument();
    expect(lane.querySelector('.mapping-chip')).toHaveTextContent('Face单色外壳');
    await act(() => setLanguage('en'));
  });

  it('a main part without a choice still gets every mesh, a plain shell too', () => {
    const known = {...report, project_mappings: {}, dmx: {...report.dmx, meshes: [{name: 'Body', vertex_attributes: ['texcoord$0']}, {name: 'Face', vertex_attributes: []}], materials: ['shell']}} as unknown as InspectionReport;
    const update = vi.fn();
    render(<MappingPage project={{...start, materials: {shell: {mode: 'generate', textures: {}}}, meshes: {}} as unknown as Project} update={update} report={known} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={null} load={vi.fn()}/>);
    expect(document.querySelector('.mapping-apply details')).not.toHaveTextContent('Not added');
    fireEvent.click(screen.getByRole('button', {name: 'Apply suggested mapping'}));
    expect((update.mock.calls[0][0] as Project).meshes.ghost).toEqual(['Body', 'Face']);
  });

  it('the suggestion is one short sentence of counts; the names stand in the fold, a row per part', async () => {
    const names = Array.from({length: 22}, (_, at) => `Mesh_${at + 1}`), levels = ['body_lod1', 'body_lod2', 'body_lod3'];
    const large = {...report, dmx: {...report.dmx, meshes: names.map(name => ({name}))}, model: {...report.model, meshes: [{...node('body'), pieces: Array.from({length: 6}, (_, at) => ({id: `p${at}`, label: `page_${at} (sample_book)`, held: true, faces: 1}))}, node('hat'), ...levels.map(name => node(name, true))]}} as unknown as InspectionReport;
    const some = names.slice(0, 10);
    render(<MappingPage project={{...start, meshes: {body: some, ...Object.fromEntries(levels.map(name => [name, some])), hat: '@disable'}} as unknown as Project} update={vi.fn()} report={large} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={null} load={vi.fn()}/>);
    const head = document.querySelector('.mapping-apply-text')!;
    expect(head).toHaveTextContent(/^Suggested mapping: adds 12 of your meshes that no part shows to body and its 3 lower-detail levels\. 6 of the hero’s own pieces stay beside your meshes\.$/);
    const fold = document.querySelector('.mapping-apply details')!;
    expect(fold).not.toHaveAttribute('open');
    expect([...fold.querySelectorAll('dt')].map(item => item.textContent)).toEqual(['body and its 3 lower-detail levels']);
    expect(fold.querySelector('dd')!.textContent).toBe(`adds ${names.slice(10).join(', ')}`);
    expect(fold).toHaveTextContent('page_5 (sample_book)');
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

  describe('an attached prop that no part shows', () => {
    const PROP = 'prop_01_Hat';
    const meshes = [{name: 'Body'}, {name: 'Face'}, {name: PROP}];
    const known = (left: string[]) => ({...report, dmx: {...report.dmx, meshes}, unresolved_meshes: [], attached_props: [PROP], ...(left.length ? {attached_props_left_out: left} : {})}) as unknown as InspectionReport;
    const rows = (list: string[]) => ({...start, meshes: {ghost: list, ghost_lod1: list, gun: '@keep', gun_lod1: '@keep'}}) as unknown as Project;
    const go = () => fireEvent.click(screen.getByRole('button', {name: /Analyze and continue/}));
    const chip = () => within(lane('missing')).getByRole('button', {name: /prop_01_Hat/});
    const bar = () => document.querySelector<HTMLElement>('.studio-action-bar')!;

    it('keeps the page open with a current analysis, and brings its mesh into sight, whatever the board shows', () => {
      const next = vi.fn(), analyze = vi.fn();
      // A page of 900 with a bar of 100 at its foot; the prop's mesh stands at 850 and is 30 high.
      const box = vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) { const mesh = (this as HTMLElement).dataset?.mesh === PROP; return {top: mesh ? 850 - document.querySelector('main')!.scrollTop : 0, height: mesh ? 30 : 0} as DOMRect; });
      try {
        render(<main><Page initial={rows(['Body', 'Face'])} report={known([PROP])} analyze={analyze} next={next}/></main>);
        const main = document.querySelector('main')!;
        Object.defineProperty(main, 'clientHeight', {value: 900}); main.style.setProperty('--studio-foot-h', '100px');
        fireEvent.click(lane('kept').querySelector('.mapping-lane-head')!);
        expect(lane('missing')).toBeNull();
        go();
        expect(next).not.toHaveBeenCalled(); expect(analyze).not.toHaveBeenCalled();
        expect(chip()).toHaveClass('marked'); expect(main.scrollTop).toBe(80);
        // A second press shows it again.
        main.scrollTop = 0; go(); expect(main.scrollTop).toBe(80); expect(next).not.toHaveBeenCalled();
      } finally { box.mockRestore(); }
    });

    it('keeps it open after a new analysis too, and goes on once a part shows it', async () => {
      const next = vi.fn();
      const view = render(<Page initial={rows(['Body', 'Face'])} analyzedAs={start} report={known([PROP])} analyze={vi.fn(async () => known([PROP]))} next={next}/>);
      go();
      await waitFor(() => expect(chip()).toHaveClass('marked'));
      expect(next).not.toHaveBeenCalled(); view.unmount();
      render(<Page initial={rows(['Body', 'Face', PROP])} report={known([])} next={next}/>);
      go(); expect(next).toHaveBeenCalledOnce();
    });

    it('is amber in the bar and in the row of meshes not shown, and named first there', async () => {
      render(<Page initial={rows(['Body'])} report={known([PROP])}/>);
      expect(bar()).toHaveTextContent('Analysis is current · 1 attached prop not shown');
      expect(bar()).toHaveClass('attention');
      expect(lane('missing')).toHaveClass('attention');
      expect([...lane('missing').querySelectorAll('.mapping-chip')].map(item => item.textContent)).toEqual([`${PROP}attached prop`, 'Faceplain shell']);
      expect(chip()).toHaveAttribute('title', `No part of the hero shows your attached prop: ${PROP}. Add it in Mesh mapping.`);
      await act(() => setLanguage('zh-CN'));
      try { expect(bar()).toHaveTextContent('分析结果为最新 · 1 个附加的道具未显示'); expect(chip()).toHaveTextContent('附加的道具'); } finally { await act(() => setLanguage('en')); }
    });

    it('is not amber for another mesh that no part shows', () => {
      render(<Page initial={rows(['Body', PROP])} report={known([])}/>);
      expect(bar()).not.toHaveClass('attention');
      expect(lane('missing')).not.toHaveClass('attention');
    });

    it('is counted as not shown the moment it is unticked, also while the lower-detail levels still name it', () => {
      render(<Page initial={rows(['Body', 'Face', PROP])} report={known([])}/>);
      fireEvent.click(within(screen.getByRole('group', {name: 'Replacement meshes for ghost'})).getByRole('checkbox', {name: PROP}));
      expect(saved().ghost_lod1).toEqual(['Body', 'Face', PROP]);
      expect(document.querySelector('.mapping-summary')).toHaveTextContent('2 of your meshes shown');
      expect(chip()).toBeVisible();
      expect(bar()).toHaveTextContent('Changed since the last analysis · 1 attached prop not shown');
      expect(lane('missing')).toHaveClass('attention');
      // The button puts it back.
      fireEvent.click(within(lane('missing')).getByRole('button', {name: /^Add it to ghost/}));
      expect(saved().ghost).toEqual(['Body', 'Face', PROP]);
      expect(document.querySelector('.mapping-summary')).toHaveTextContent('3 of your meshes shown');
    });
  });

  it('goes on with a current analysis that left out meshes with moving parts: Physics & preview is where that can be changed too', () => {
    const next = vi.fn();
    const known = {...report, unresolved_meshes: [], secondary_meshes_left_out: ['Face']} as unknown as InspectionReport;
    render(<Page initial={{...start, meshes: {ghost: 'Body', ghost_lod1: 'Body', gun: '@keep', gun_lod1: '@keep'}} as unknown as Project} report={known} next={next}/>);
    fireEvent.click(screen.getByRole('button', {name: /Analyze and continue/}));
    expect(next).toHaveBeenCalledOnce();
  });

  it('stays after a new analysis that left out meshes with moving parts, and brings into sight which they are and why', async () => {
    const next = vi.fn(), left = {...report, unresolved_meshes: [], secondary_meshes_left_out: ['Face'], dmx: {...report.dmx, meshes: [{name: 'Body'}, {name: 'Cape'}, {name: 'Face'}]}} as unknown as InspectionReport;
    const chips = () => [...lane('missing').querySelectorAll<HTMLElement>('.mapping-chip')], face = () => chips().find(chip => chip.dataset.mesh === 'Face')!;
    const box = vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) { const mesh = (this as HTMLElement).dataset?.mesh === 'Face'; return {top: mesh ? 850 - document.querySelector('main')!.scrollTop : 0, height: mesh ? 30 : 0} as DOMRect; });
    try {
      const rows = {...start, meshes: {ghost: 'Body', ghost_lod1: 'Body', gun: '@keep', gun_lod1: '@keep'}} as unknown as Project;
      render(<main><Page initial={rows} analyzedAs={start} report={left} analyze={vi.fn(async () => left)} next={next}/></main>);
      const main = document.querySelector('main')!;
      Object.defineProperty(main, 'clientHeight', {value: 900}); main.style.setProperty('--studio-foot-h', '100px');
      expect(face()).not.toHaveClass('marked');
      fireEvent.click(screen.getByRole('button', {name: /Analyze and continue/}));
      // The page is moved in an effect, which can run a moment after the mark is drawn.
      await waitFor(() => expect(main.scrollTop).toBe(80));
      expect(face()).toHaveClass('marked'); expect(next).not.toHaveBeenCalled();
      // Before the other meshes, with the reason on it.
      expect(chips().map(chip => chip.dataset.mesh)).toEqual(['Face', 'Cape']);
      expect(face()).toHaveTextContent('Facemoving parts');
      expect(face()).toHaveAttribute('title', 'Moving-part bones kept from your rig are only in meshes left out of the build: Face. Add it in Mesh mapping.');
      await act(() => setLanguage('zh-CN'));
      try { expect(face()).toHaveTextContent('活动部件'); } finally { await act(() => setLanguage('en')); }
    } finally { box.mockRestore(); }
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
    expect(within(list).getAllByText('weapon', {selector: '.mapping-piece-tag'})).toHaveLength(2);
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
    expect(within(list).getAllByText('weapon', {selector: '.mapping-piece-tag'})).toHaveLength(1);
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
    openPart('gun');
    const list = screen.getByRole('list', {name: 'The hero’s own pieces in gun'});
    const hose = within(list).getByRole('switch', {name: 'Keep weapon_hose (sample_hose)'});
    expect(hose).toBeChecked();
    expect(within(list).getByRole('switch', {name: 'Keep weapon_sight (sample_gun)'})).toBeChecked();
    expect(within(list).getAllByText('hangs on the body')).toHaveLength(1);
    expect(within(opened()).getByText('2 of 2 kept')).toBeInTheDocument();
    expect(screen.getByTestId('pieces').textContent).toBe('null');
    fireEvent.click(hose);
    expect(JSON.parse(screen.getByTestId('pieces').textContent!)).toEqual({gun: {'hose:weapon_hose': false}});
    expect(within(opened()).getByText('1 of 2 kept')).toBeInTheDocument();
    fireEvent.click(hose);
    expect(screen.getByTestId('pieces').textContent).toBe('null');
    // The gun showing your meshes, or a detail level: no rows.
    cleanup();
    render(<PiecesPage initial={{...mapped, meshes: {...mapped.meshes, gun: ['Body'], gun_lod1: ['Body']}} as unknown as Project} shown={gunReport}/>);
    await scene();
    openPart('gun');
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
    const fold = document.querySelector<HTMLDetailsElement>('[data-own-parts="Body"] details')!;
    expect(fold.open).toBe(false);
    expect(fold.querySelector('summary')!.textContent).toContain('Your model’s separate parts');
    expect(fold.querySelector('summary')!.textContent).toContain('2 of 2 kept');
    // Under the first (not lower-detail) part that shows the mesh, never under a detail level.
    expect(opened().dataset.opened).toBe('ghost');
    expect(opened().querySelector('[data-own-parts]')?.getAttribute('data-own-parts')).toBe('Body');
    expect(document.querySelectorAll('[data-own-parts]')).toHaveLength(1);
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
    expect(document.querySelector<HTMLDetailsElement>('[data-own-parts="Body"] details')!.open).toBe(true);
    expect(document.querySelector('[data-own-parts="Body"] summary')!.textContent).toContain('1 of 2 kept');
    fireEvent.click(within(list()).getByRole('switch', {name: 'Keep cape, cape_trim'}));
    expect(screen.getByTestId('parts').textContent).toBe('null');
    expect(probe.draw?.parts).toEqual({});
  });

  it('opens unfolded while a part is off, and pointing at a row lights that part', async () => {
    render(<PartsPage initial={{...mapped, own_parts: {Body: {hat: false}}} as unknown as Project}/>);
    await scene();
    expect(document.querySelector<HTMLDetailsElement>('[data-own-parts="Body"] details')!.open).toBe(true);
    expect(within(list()).getByRole('switch', {name: 'Keep hat'})).not.toBeChecked();
    fireEvent.mouseEnter(within(list()).getByRole('switch', {name: 'Keep cape, cape_trim'}).closest('li')!);
    expect(probe.draw?.litParts).toEqual(['Body\ncape+cape_trim']);
    expect(document.querySelector('.mapping-drawer-hint')).toHaveTextContent('Point at a part to light it in the 3D view');
    fireEvent.mouseLeave(within(list()).getByRole('switch', {name: 'Keep cape, cape_trim'}).closest('li')!);
    expect(probe.draw?.litParts).toEqual([]);
  });

  it('lists nothing for a mesh no part shows, nor for a report without parts', async () => {
    render(<PartsPage initial={{...mapped, meshes: {ghost: ['Face'], gun: '@keep', ghost_lod1: ['Face'], gun_lod1: '@keep'}} as unknown as Project}/>);
    await scene();
    expect(document.querySelector('[data-own-parts]')).toBeNull();
    cleanup();
    render(<PartsPage shown={report}/>);
    await scene();
    expect(document.querySelector('[data-own-parts]')).toBeNull();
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

  it.each(FAILURES)('the hero’s own parts that failed offer Settings beside Try again where the help %s', async (_, page, there) => {
    native.heroScene.mockRejectedValue(archiveUnread(page));
    const open = vi.fn();
    render(<SettingsDoor value={open}><MappingPage project={mapped} update={vi.fn()} report={piecesReport} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={prepared} load={vi.fn()} autoPreviews={false}/></SettingsDoor>);
    const line = await screen.findByText(/own parts could not be loaded/), button = expectBeside(line, there);
    expect(line).toHaveTextContent(ARCHIVE);
    if (button) { fireEvent.click(button); expect(open).toHaveBeenCalledTimes(1); }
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

describe('Mesh mapping: the parts as cards', () => {
  const order = () => [...document.querySelectorAll<HTMLElement>('[data-node]')].map(card => card.dataset.node);

  it('shows a reused lower-detail level as its part, with nothing to choose there, and says why', async () => {
    render(<Page initial={{...start, meshes: {ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], gun: '@keep', gun_lod1: '@keep'}} as unknown as Project}/>);
    const fold = () => opened().querySelector<HTMLElement>('.mapping-lod-fold')!;
    const ticks = () => within(within(fold()).getByRole('group', {name: 'Replacement meshes for ghost_lod1'}));
    fireEvent.click(within(screen.getByRole('group', {name: 'Replacement meshes for ghost'})).getByRole('checkbox', {name: /Face/}));
    // The row still names both; the level is drawn as the build makes it.
    expect(saved().ghost_lod1).toEqual(['Body', 'Face']);
    expect(ticks().getByRole('checkbox', {name: /Body/})).toBeChecked();
    expect(ticks().getByRole('checkbox', {name: /Face/})).not.toBeChecked();
    expect(ticks().getByRole('checkbox', {name: /Face/})).toBeDisabled();
    for (const radio of within(within(fold()).getByRole('radiogroup', {name: 'Action for ghost_lod1'})).getAllByRole('radio')) expect(radio).toBeDisabled();
    expect(fold()).toHaveTextContent('These levels show what ghost shows. To choose for each level, set LOD strategy to Use custom mesh mappings.');
    fireEvent.click(within(screen.getByRole('radiogroup', {name: 'Action for ghost'})).getByRole('radio', {name: 'Keep original'}));
    expect(within(fold()).getByText('Original geometry retained', {selector: '.mapping-drawer-none'})).toBeInTheDocument();
    await act(() => setLanguage('zh-CN'));
    try { expect(fold()).toHaveTextContent('这些层级显示与 ghost 相同的内容。要为每个层级单独选择，请将“LOD 策略”设为“使用自定义网格映射”。'); } finally { await act(() => setLanguage('en')); }
    fireEvent.change(screen.getByLabelText('LOD strategy'), {target: {value: 'custom'}});
    expect(ticks().getByRole('checkbox', {name: /Face/})).toBeChecked();
    expect(ticks().getByRole('checkbox', {name: /Face/})).toBeEnabled();
    expect(fold()).not.toHaveTextContent('These levels show');
  });

  it('brings the opened lower-detail levels into sight in a part that scrolls', async () => {
    render(<Page initial={{...start, meshes: {ghost: ['Body'], ghost_lod1: ['Body'], gun: '@keep', gun_lod1: '@keep'}} as unknown as Project}/>);
    const fold = opened().querySelector<HTMLDetailsElement>('.mapping-lod-fold')!, part = fold.closest<HTMLElement>('.mapping-drawer')!;
    part.style.overflowY = 'auto';
    Object.defineProperty(part, 'clientHeight', {value: 200}); Object.defineProperty(part, 'scrollHeight', {value: 500});
    part.getBoundingClientRect = () => ({top: 0, bottom: 200, height: 200} as DOMRect);
    fold.getBoundingClientRect = () => ({top: 180 - part.scrollTop, bottom: 480 - part.scrollTop, height: 300} as DOMRect);
    const frames = () => act(async () => { await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(done)))); });
    fold.open = true; fireEvent(fold, new Event('toggle')); await frames();
    expect(part.scrollTop).toBe(180);
    part.scrollTop = 0; fold.open = false; fireEvent(fold, new Event('toggle')); await frames();
    expect(part.scrollTop).toBe(0);
  });

  it('folds a lower-detail level with a choice into its part, and opens it there with its own Action and meshes', async () => {
    render(<Page initial={{...start, lod_strategy: 'custom', meshes: {ghost: ['Body'], ghost_lod1: ['Body']}} as unknown as Project}/>);
    await scene();
    expect(order()).toEqual(['gun', 'gun_lod1', 'ghost']);
    expect(within(row('ghost')).getByText('Lower detail')).toBeInTheDocument();
    // Nothing is chosen for a part without a choice; the other choices show what is saved.
    expect(within(screen.getByRole('radiogroup', {name: 'Action for gun'})).getAllByRole('radio').some(radio => radio.getAttribute('aria-checked') === 'true')).toBe(false);
    expect(within(screen.getByRole('radiogroup', {name: 'Action for ghost'})).getByRole('radio', {name: 'Map replacement meshes'})).toBeChecked();
    const lower = within(opened()).getByText('Lower detail', {selector: 'summary strong'}).closest('details')!;
    fireEvent.click(within(lower).getByLabelText('Face'));
    expect(saved()).toMatchObject({ghost_lod1: ['Body', 'Face']});
    fireEvent.click(within(within(lower).getByRole('radiogroup', {name: 'Action for ghost_lod1'})).getByRole('radio', {name: /Disable/}));
    expect(saved()).toMatchObject({ghost_lod1: '@disable'});
    choose('gun', '@keep');
    expect(saved()).toMatchObject({gun: '@keep'});
    expect(within(openPart('gun')).getByText('Original geometry retained', {selector: '.mapping-drawer-none'})).toBeInTheDocument();
  });

  it('keeps the end of a long part name apart from its start, with the whole name in the title', async () => {
    const long = 'sample_character_face_model_lod2';
    const named = {...report, model: {...report.model, meshes: [...report.model.meshes, {name: long, filename: null, lower_lod: false}]}} as unknown as InspectionReport;
    render(<MappingPage project={start} update={vi.fn()} report={named} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={prepared} load={vi.fn()}/>);
    await scene();
    const name = row(long).querySelector<HTMLElement>('.mapping-lane-card-name')!;
    expect(name.textContent).toBe(long);
    expect(name.title).toBe(long);
    expect(name.querySelector('.end')).toHaveTextContent('e_model_lod2');
    expect(row('ghost').querySelector('.end')).toBeNull();
  });

  it('marks the lane of the parts that need a choice only while it holds one', async () => {
    const page = (meshes: object) => <MappingPage project={{...start, meshes} as unknown as Project} update={vi.fn()} report={report} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={prepared} load={vi.fn()}/>;
    const lane = () => document.querySelector('.mapping-lane[data-lane="choice"]')!, meshes = {ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], gun: '@disable'};
    const view = render(page(meshes)); await scene();
    expect(lane()).toHaveTextContent('Needs a choice1'); expect(lane()).toHaveClass('attention');
    // A search that hides the part does not settle it.
    fireEvent.change(screen.getByRole('searchbox', {name: 'Find a part…'}), {target: {value: 'nothing'}});
    expect(lane()).toHaveClass('attention');
    view.rerender(page({...meshes, gun_lod1: '@disable'}));
    expect(lane()).toHaveTextContent('Needs a choice0'); expect(lane()).not.toHaveClass('attention');
    const amber = readFileSync('src/mapping/mappingLanes.css', 'utf8').split('\n').filter(rule => /\.mapping-lane\.choice/.test(rule) && rule.includes('--warn'));
    expect(amber).toHaveLength(2); for (const rule of amber) expect(rule).toContain('.mapping-lane.choice.attention');
  });

  it('filters by state and by name and writes nothing', async () => {
    const update = vi.fn();
    const initial = {...start, meshes: {ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], gun: '@disable'}} as unknown as Project;
    render(<MappingPage project={initial} update={update} report={report} fresh busy={false} analyze={vi.fn()} next={vi.fn()} preview={prepared} load={vi.fn()}/>);
    await scene();
    const counts = () => [...document.querySelectorAll('.mapping-all, .mapping-lane-head')].map(head => head.textContent);
    expect(counts()).toEqual(['All 3', 'Needs a choice1', 'Your meshes1', 'Kept from Lady Geist0', 'Switched off1', 'Not shown in game0'].filter(text => !text.startsWith('Not shown')));
    fireEvent.click(screen.getByRole('button', {name: /^Switched off/}));
    expect(order()).toEqual(['gun']);
    fireEvent.click(screen.getByRole('button', {name: /^All/}));
    fireEvent.change(screen.getByRole('searchbox', {name: 'Find a part…'}), {target: {value: 'LOD'}});
    expect(order()).toEqual(['gun_lod1', 'ghost']);
    fireEvent.change(screen.getByRole('searchbox', {name: 'Find a part…'}), {target: {value: 'nothing'}});
    expect(order()).toEqual([]);
    // Nothing found says so in one line at the top of the lanes, naming what was typed.
    expect(document.querySelector('.mapping-lanes')!.firstElementChild).toHaveTextContent('No part matches “nothing”.');
    // A part is found by the names its card shows too: "face" finds the parts your Face mesh is ticked for, in any case.
    fireEvent.change(screen.getByRole('searchbox', {name: 'Find a part…'}), {target: {value: 'face'}});
    expect(order()).toEqual(['ghost']);
    // The lanes keep counting every part: a search only changes what is in sight.
    expect(counts()).toEqual(['All 3', 'Needs a choice1', 'Your meshes1', 'Kept from Lady Geist0', 'Switched off1']);
    expect(update).not.toHaveBeenCalled();
  });

  it('starts the lanes at their top when a search changes what is in sight, and only then', async () => {
    render(<Page initial={{...start, meshes: {ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], gun: '@disable'}} as unknown as Project}/>);
    await scene();
    const box = document.querySelector<HTMLElement>('.mapping-lanes')!;
    const find = screen.getByRole('searchbox', {name: 'Find a part…'});
    expect(find).toHaveAttribute('title', expect.stringContaining('the hero’s pieces'));
    box.scrollTop = 40;
    fireEvent.change(find, {target: {value: 'g'}});
    expect(box.scrollTop).toBe(40);
    fireEvent.change(find, {target: {value: 'gx'}});
    expect(box.scrollTop).toBe(0);
    // A choice made while nothing is searched for leaves the box where it is.
    fireEvent.change(find, {target: {value: ''}});
    box.scrollTop = 40;
    choose('gun', '@keep');
    expect(box.scrollTop).toBe(40);
  });

  it('brings a part marked from the view into sight, and a chip whose last part changed gives way to All', async () => {
    render(<Page initial={{...start, meshes: {ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], gun: '@disable'}} as unknown as Project}/>);
    await scene();
    fireEvent.click(screen.getByRole('button', {name: /^Switched off/}));
    act(() => probe.pick?.({kind: 'node', name: 'ghost'}));
    expect(row('ghost')).toHaveClass('marked');
    // A part clicked in the view is opened under the board.
    expect(opened().dataset.opened).toBe('ghost');
    expect(screen.getByRole('button', {name: /^All/})).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(screen.getByRole('button', {name: /^Needs a choice/}));
    expect(order()).toEqual(['gun_lod1']);
    choose('gun_lod1', '@disable');
    expect(saved()).toMatchObject({gun_lod1: '@disable'});
    expect(screen.getByRole('button', {name: /^All/})).toHaveAttribute('aria-pressed', 'true');
    // The level now has a choice: it follows its part.
    expect(order()).toEqual(['ghost', 'gun']);
  });

  it('Short folds the explanations behind a “?”, never a status or a note', async () => {
    localStorage.setItem('dmb.explanations', 'short');
    try {
      render(<StudioModeProvider expert><Page initial={{...start, meshes: {ghost: 'Body'}} as unknown as Project} analyzedAs={start}/></StudioModeProvider>);
      await scene();
      expect(screen.queryByText(/Map source meshes to each original render node/)).toBeNull();
      expect(screen.queryByText(/No simplified geometry is generated/)).toBeNull();
      expect(screen.getByRole('button', {name: 'Parts of Lady Geist'})).toHaveTextContent('?');
      expect(screen.getByRole('button', {name: 'Detail levels'})).toHaveTextContent('?');
      expect(screen.getByText('Changed since the last analysis')).toBeInTheDocument();
      expect(screen.getByText(/The parts and the suggestion come from the last Analyze/)).toBeInTheDocument();
      expect(screen.getByRole('radiogroup', {name: 'Explanations'})).toBeInTheDocument();
    } finally { localStorage.setItem('dmb.explanations', 'full'); }
  });

  it('names its new words in Chinese', async () => {
    render(<Page/>);
    await scene();
    await act(() => setLanguage('zh-CN'));
    try {
      expect(screen.getByRole('button', {name: /^全部/})).toBeInTheDocument();
      expect(screen.getByRole('searchbox', {name: '查找部件…'})).toBeInTheDocument();
      expect(within(screen.getByRole('radiogroup', {name: 'ghost 的操作'})).getAllByRole('radio').map(radio => radio.textContent)).toEqual(['你的', '保留', '关闭']);
      expect(screen.getByText('它显示的你的网格')).toBeInTheDocument();
    } finally {
      await act(() => setLanguage('en'));
      localStorage.removeItem(MIRROR_KEY);
    }
  });
});

describe('Mesh mapping, live counts and focus', () => {
  const mapped = {...start, meshes: {ghost: ['Body', 'Face'], ghost_lod1: ['Body', 'Face'], gun: '@keep', gun_lod1: '@keep'}} as unknown as Project;
  const summary = () => document.querySelector('.mapping-summary')?.textContent;
  const legend = (label: string) => [...document.querySelectorAll<HTMLElement>('.mapping-legend li')].find(item => item.textContent?.startsWith(label))?.querySelector('.mapping-count')?.textContent;

  it('counts a mesh as shown only while a part ticks it, as the view draws it (its lower-detail levels do not count)', async () => {
    render(<Page initial={mapped}/>);
    await scene();
    expect(summary()).toMatch(/^2 of your meshes shown/);
    expect(legend('Your meshes')).toBe('2');
    fireEvent.click(within(screen.getByRole('group', {name: 'Replacement meshes for ghost'})).getByRole('checkbox', {name: /Face/}));
    expect(saved().ghost_lod1).toEqual(['Body', 'Face']);
    expect(summary()).toMatch(/^1 of your meshes shown/);
    expect(legend('Your meshes')).toBe('1');
    // Each of your meshes is in one of the two counts, and drawn as it is counted.
    expect(legend('Not shown in game')).toBe('1');
    expect(probe.draw?.yours).toEqual({Body: 'yours', Face: 'missing'});
    fireEvent.click(within(screen.getByRole('radiogroup', {name: 'Action for ghost'})).getByRole('radio', {name: 'Keep original'}));
    expect(summary()).toMatch(/^0 of your meshes shown/);
    expect(legend('Your meshes')).toBe('0');
  });

  it('keeps the focus on the card\'s chosen button when the card moves to another lane, by a press or an arrow key', async () => {
    render(<Page initial={mapped}/>);
    await scene();
    const acts = () => within(row('ghost').querySelector<HTMLElement>('.mapping-lane-acts')!);
    fireEvent.click(acts().getByRole('radio', {name: 'Keep original'}));
    expect(inLane('kept')).toContain('ghost');
    expect(document.activeElement).toBe(acts().getByRole('radio', {name: 'Keep original'}));
    fireEvent.keyDown(document.activeElement!, {key: 'ArrowRight'});
    expect(inLane('off')).toContain('ghost');
    expect(document.activeElement).toBe(acts().getByRole('radio', {name: 'Disable'}));
    expect(document.activeElement?.getAttribute('aria-checked')).toBe('true');
    fireEvent.keyDown(document.activeElement!, {key: 'Home'});
    expect(inLane('yours')).toContain('ghost');
    expect(document.activeElement).toBe(acts().getByRole('radio', {name: 'Map replacement meshes'}));
  });
});
