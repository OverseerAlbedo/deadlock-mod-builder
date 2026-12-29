import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
import type { Project } from '../models';
import type { PreviewScene } from './packet';
import type { MotionPacket } from './motion';
import { MIRROR_KEY, setLanguage } from '../i18n';

// The opt-in viewer frame of the 3D views: the same controls, placed in a Show column and a dock.
const mocks = vi.hoisted(() => ({previewImage: vi.fn(), fileStamps: vi.fn()}));
vi.mock('../api', () => ({api: mocks, basename: (s: string) => s}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open: vi.fn()}));
// WebGL cannot run here: the canvas renders nothing; the controls around it are real.
vi.mock('@react-three/fiber', () => ({Canvas: () => null, useThree: () => ({}), useFrame: () => undefined}));
import Viewport from './Viewport';
import MovementViewport from './MovementViewport';
import { textureStore } from './textures';

const project = {...structuredClone(reference.cases[0].expected), materials: {body: {textures: {}}}, customization: {enabled: true}} as unknown as Project;
const scene = {metadata: {schema_version: 1, source: 'my_character.dmx', source_sha256: 's', up_axis: 'Z', warnings: [], bounds: {min: [0, 0, 0], max: [1, 1, 1]}, bones: [],
  meshes: [{name: 'body', source_name: 'body', material: 'body', vertex_count: 0, index_count: 0, positions: {offset: 0, count: 0}, normals: {offset: 0, count: 0}, uvs: null, colors: null, indices: {offset: 0, count: 0}, skin: null}]}, buffer: new ArrayBuffer(0), dataOffset: 0} as unknown as PreviewScene;
const packet = {header: {bones: [{name: 'root', parent: -1, position: [0, 0, 0]}], clips: [{name: 'jump', sources: ['jump_start'], fps: 30, frames: 2, segments: [1, 1], offset: 0}, {name: 'run', sources: ['weapon_run_n'], fps: 30, frames: 1, segments: [1], offset: 24}]}, data: new Float32Array(36)} as unknown as MotionPacket;
const labels = {items: [{id: 'tail', text: 'Tails', bones: []}], select: () => undefined, legend: 'Moving parts', label: 'Moving part types', toggle: 'Moving part labels'};

beforeEach(() => { vi.clearAllMocks(); textureStore.clear(); });
afterEach(async () => { cleanup(); await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); });

describe('The still view in the viewer frame', () => {
  it('puts its checks, buttons and look in the Show column and its notes in the footer', () => {
    const foot = document.createElement('div');
    document.body.append(foot);
    const {container} = render(<Viewport framed scene={scene} project={project} labels={labels} footSlot={foot}/>);
    const show = container.querySelector('.studio-viewer-show') as HTMLElement;
    expect(show).not.toBeNull();
    for (const name of ['Skeleton', 'Wireframe', 'Moving part labels']) expect(within(show).getByRole('checkbox', {name})).toBeInTheDocument();
    expect(within(show).getByRole('button', {name: 'Reset view'})).toBeInTheDocument();
    expect(within(show).getByRole('button', {name: 'Show all meshes'})).toBeDisabled();
    const shading = within(show).getByLabelText('Preview shading');
    fireEvent.change(shading, {target: {value: 'textured'}});
    expect(shading).toHaveValue('textured');
    // The labels' tick still hides the labels.
    expect(screen.getByRole('button', {name: 'Tails'})).toBeInTheDocument();
    fireEvent.click(within(show).getByRole('checkbox', {name: 'Moving part labels'}));
    expect(screen.queryByRole('button', {name: 'Tails'})).toBeNull();
    // The notes and the mesh list are in the footer, not in the frame.
    expect(within(foot).getByText(/Drag to orbit · Right-drag to pan · Scroll to zoom/)).toBeInTheDocument();
    expect(within(foot).getByText('Inspect a mesh and preview details')).toBeInTheDocument();
    expect(container.querySelector('.viewport-toolbar')).toBeNull();
    foot.remove();
  });
  it('shows the weight bone list in the column when Skin weights is chosen', () => {
    const skinned = {...scene, metadata: {...scene.metadata, meshes: [{...scene.metadata.meshes[0], skin: {joint_names: ['spine']}}]}} as unknown as PreviewScene;
    const {container} = render(<Viewport framed scene={skinned} project={project}/>);
    const show = container.querySelector('.studio-viewer-show') as HTMLElement;
    fireEvent.change(within(show).getByLabelText('Preview shading'), {target: {value: 'weights'}});
    expect(within(show).getByLabelText('Weight bone')).toBeInTheDocument();
    expect(within(show).getByText(/Blue: zero influence/)).toBeInTheDocument();
  });
  it('is as before without the prop', () => {
    const {container} = render(<Viewport scene={scene} project={project}/>);
    expect(container.querySelector('.studio-viewer')).toBeNull();
    expect(container.querySelector('.viewport-toolbar')).not.toBeNull();
  });
});

describe('The movement view in the viewer frame', () => {
  it('plays its motions from dock tiles, with Play and Speed beside them and the look in the Show column', () => {
    const shading = vi.fn();
    const {container} = render(<MovementViewport framed scene={scene} packet={packet} nodes={[]} tuning={{}} shading="solid" onShading={shading} shared={{status: 'idle', textures: {}, message: '', failures: []} as never} labels={labels}/>);
    const tiles = within(screen.getByRole('radiogroup', {name: 'Animation'}));
    expect(tiles.getAllByRole('radio').map(tile => tile.textContent)).toEqual(['Run', 'Jump']);
    expect(tiles.getByRole('radio', {name: 'Run'})).toHaveAttribute('aria-checked', 'true');
    // A clip's source names are its tile's tooltip, not a line of the dock.
    expect(tiles.getByRole('radio', {name: 'Run'})).toHaveAttribute('title', 'weapon_run_n');
    expect(container.querySelector('.studio-dock-status')).toBeNull();
    fireEvent.click(tiles.getByRole('radio', {name: 'Jump'}));
    expect(tiles.getByRole('radio', {name: 'Jump'})).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByText(/A jump of about 1.4 m, landing into the stand/)).toBeInTheDocument();
    // Arrow keys move and choose.
    fireEvent.keyDown(tiles.getByRole('radio', {name: 'Jump'}), {key: 'ArrowLeft'});
    expect(tiles.getByRole('radio', {name: 'Run'})).toHaveAttribute('aria-checked', 'true');
    fireEvent.click(screen.getByRole('button', {name: 'Pause'}));
    expect(screen.getByRole('button', {name: 'Play'})).toBeInTheDocument();
    const speed = within(screen.getByRole('group', {name: 'Speed'}));
    fireEvent.click(speed.getByRole('button', {name: '0.5×'}));
    expect(speed.getByRole('button', {name: '0.5×'})).toHaveAttribute('aria-pressed', 'true');
    const show = container.querySelector('.studio-viewer-show') as HTMLElement;
    expect(within(show).getByRole('checkbox', {name: 'Moving parts'})).toBeChecked();
    expect(within(show).getByRole('checkbox', {name: 'Moving part labels'})).toBeChecked();
    fireEvent.click(within(within(show).getByRole('group', {name: 'Look'})).getByRole('button', {name: 'Textures'}));
    expect(shading).toHaveBeenCalledWith('textured');
    expect(container.querySelector('[role=toolbar]')).toBeNull();
  });
  it('names its frame in Chinese', async () => {
    await act(() => setLanguage('zh-CN'));
    const {container} = render(<MovementViewport framed scene={scene} packet={packet} nodes={[]} tuning={{}}/>);
    expect(within(screen.getByRole('radiogroup', {name: '动画'})).getAllByRole('radio').map(tile => tile.textContent)).toEqual(['奔跑', '跳跃']);
    expect(screen.getByRole('button', {name: '暂停'})).toBeInTheDocument();
    expect(within(container.querySelector('.studio-viewer-show') as HTMLElement).getByText('显示')).toBeInTheDocument();
  });
});
