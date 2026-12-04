import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { PreviewScene } from './packet';
import type { MotionPacket } from './motion';
import type { ModelLabelSet } from '../studio/ModelLabels';

vi.mock('../api', () => ({api: {previewImage: vi.fn(), fileStamps: vi.fn()}, basename: (s: string) => s}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open: vi.fn()}));
// WebGL cannot run here: the canvas renders nothing; the controls and the labels around it are real.
vi.mock('@react-three/fiber', () => ({Canvas: () => null, useThree: () => ({}), useFrame: () => undefined}));
import Viewport from './Viewport';
import MovementViewport from './MovementViewport';

const scene = {metadata: {schema_version: 1, source: 'model.dmx', source_sha256: 's', up_axis: 'Z', warnings: [], bounds: {min: [0, 0, 0], max: [1, 1, 1]}, bones: [{name: 'root', parent: -1, position: [0, 0, 0]}],
  meshes: [{name: 'body', source_name: 'body', material: 'body', vertex_count: 0, index_count: 0, positions: {offset: 0, count: 0}, normals: {offset: 0, count: 0}, uvs: null, colors: null, indices: {offset: 0, count: 0}, skin: null}]}, buffer: new ArrayBuffer(0), dataOffset: 0} as unknown as PreviewScene;
const packet = {header: {bones: [{name: 'root', parent: -1, position: [0, 0, 0]}], clips: [{name: 'run', sources: ['weapon_run_n'], fps: 30, frames: 1, segments: [1], offset: 0}]}, data: new Float32Array(12)} as unknown as MotionPacket;
const labels: ModelLabelSet = {items: [{id: 'tail', text: 'Tails', bones: ['root']}], select: vi.fn(), legend: 'Moving parts · click a label to fine-tune that type', label: 'Moving part types', toggle: 'Moving part labels'};

afterEach(cleanup);

/** As the Physics page's preview holds it: one choice for both views. */
function Both() {
  const [mode, setMode] = useState<'still' | 'movement'>('still');
  const [shown, setShown] = useState(true);
  return <>
    <button onClick={() => setMode(mode === 'still' ? 'movement' : 'still')}>switch view</button>
    {mode === 'still' ? <Viewport scene={scene} labels={labels} showLabels={shown} onShowLabels={setShown}/>
      : <MovementViewport scene={scene} packet={packet} nodes={[]} tuning={{}} labels={labels} showLabels={shown} onShowLabels={setShown}/>}
  </>;
}

describe('The labels switch of the character views', () => {
  it('the Movement view has the same switch, and hiding the labels hides their legend too', () => {
    render(<Both/>);
    fireEvent.click(screen.getByRole('button', {name: 'switch view'}));
    const box = screen.getByRole('checkbox', {name: 'Moving part labels'});
    expect(box).toBeChecked();
    expect(screen.getByRole('button', {name: 'Tails'})).toBeInTheDocument();
    expect(screen.getByText('Moving parts · click a label to fine-tune that type')).toBeInTheDocument();
    fireEvent.click(box);
    expect(screen.queryByRole('button', {name: 'Tails'})).toBeNull();
    expect(screen.queryByText('Moving parts · click a label to fine-tune that type')).toBeNull();
    // Hidden in Movement stays hidden in Still, and back.
    fireEvent.click(screen.getByRole('button', {name: 'switch view'}));
    expect(screen.getByRole('checkbox', {name: 'Moving part labels'})).not.toBeChecked();
    expect(screen.queryByRole('button', {name: 'Tails'})).toBeNull();
    fireEvent.click(screen.getByRole('checkbox', {name: 'Moving part labels'}));
    expect(screen.getByRole('button', {name: 'Tails'})).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', {name: 'switch view'}));
    expect(screen.getByRole('checkbox', {name: 'Moving part labels'})).toBeChecked();
    expect(screen.getByRole('button', {name: 'Tails'})).toBeInTheDocument();
  });
  it('labels without a switch of their own are always drawn in the Movement view', () => {
    render(<MovementViewport scene={scene} packet={packet} nodes={[]} tuning={{}} labels={{...labels, toggle: undefined}} showLabels={false}/>);
    expect(screen.queryByRole('checkbox', {name: 'Moving part labels'})).toBeNull();
    expect(screen.getByRole('button', {name: 'Tails'})).toBeInTheDocument();
  });
});
