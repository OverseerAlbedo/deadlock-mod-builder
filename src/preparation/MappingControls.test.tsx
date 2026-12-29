import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { PerspectiveCamera, Vector3 } from 'three';
import { angleFill, frameDistance, MovementDock, MOVEMENTS, SelectionStrip, VIEW_FROM, ViewTools } from './MappingControls';

const dock = (values: Partial<Parameters<typeof MovementDock>[0]> = {}) => {
  const props: Parameters<typeof MovementDock>[0] = {movement: null, choose: vi.fn(), preserved: [], joint: '', chooseJoint: vi.fn(), degrees: 30, setDegrees: vi.fn(), axis: 'Y', setAxis: vi.fn(), checking: false, checks: null, checkError: '', runChecks: vi.fn(), probe: vi.fn(), ...values};
  render(<MovementDock {...props}/>);
  return props;
};

describe('Try a movement', () => {
  it('offers the six movements as tiles and no angle or axis at rest', () => {
    const props = dock();
    const tiles = within(screen.getByRole('group', {name: 'Mapping movement tests'})).getAllByRole('button');
    expect(tiles.map(tile => tile.textContent)).toEqual(MOVEMENTS.map(move => move.label));
    expect(screen.getByRole('button', {name: 'Rest pose'})).toHaveAttribute('aria-pressed', 'true');
    expect(screen.queryByLabelText('Movement angle')).toBeNull();
    expect(screen.queryByRole('radiogroup', {name: 'Preview axis'})).toBeNull();
    expect(screen.queryByLabelText('Test preserved joint')).toBeNull();
    fireEvent.click(screen.getByRole('button', {name: 'Left knee'}));
    expect(props.choose).toHaveBeenCalledWith(4);
  });
  it('shows the angle and the axis while a movement is chosen', () => {
    const props = dock({movement: 'shin_L', degrees: -45, axis: 'X'});
    expect(screen.getByRole('button', {name: 'Left knee'})).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByLabelText('Movement angle')).toHaveValue('-45');
    expect(screen.getByText('-45°')).toBeInTheDocument();
    expect(screen.getByRole('radio', {name: 'X'})).toHaveAttribute('aria-checked', 'true');
    fireEvent.click(screen.getByRole('radio', {name: 'Z'}));
    expect(props.setAxis).toHaveBeenCalledWith('Z');
    fireEvent.change(screen.getByLabelText('Movement angle'), {target: {value: '12'}});
    expect(props.setDegrees).toHaveBeenCalledWith(12);
  });
  it('fills the angle from 0° to the thumb, on the thumb’s travel', () => {
    expect(angleFill(0)).toEqual({start: .5, width: 0});
    expect(angleFill(-45)).toEqual({start: .21875, width: .28125});
    expect(angleFill(70)).toEqual({start: .5, width: .4375});
    expect(angleFill(-80)).toEqual({start: 0, width: .5});
    expect(angleFill(120)).toEqual({start: .5, width: .5});
    dock({movement: 'shin_L', degrees: -45, axis: 'X'});
    const bar = document.querySelector<HTMLElement>('.mapping-scrub-bar')!;
    expect(bar.style.getPropertyValue('--fill-start')).toBe('0.21875');
    expect(bar.style.getPropertyValue('--fill-width')).toBe('0.28125');
    expect(bar.querySelector('.mapping-scrub-fill')).toHaveAttribute('aria-hidden', 'true');
  });
  it('offers a preserved joint only with kept moving parts, and nothing while the checks run', () => {
    dock({preserved: [{root: 'Tail_0', bones: ['Tail_0', 'Tail_1']}], checking: true});
    const joint = screen.getByLabelText('Test preserved joint');
    expect(within(joint).getAllByRole('option').map(option => option.textContent)).toEqual(['Choose a joint to bend…', 'Tail_0', 'Tail_1']);
    expect(joint).toBeDisabled();
    expect(screen.getByRole('button', {name: 'Left arm'})).toBeDisabled();
    expect(screen.getByRole('status')).toHaveTextContent('Checking head, torso, arms and legs…');
    expect(screen.queryByRole('button', {name: 'Run movement checks again'})).toBeNull();
  });
  it('sums up the checks with the two buttons', () => {
    const props = dock({checks: {cases: [{label: 'Left knee', role: 'shin_L', axis: 'X', degrees: -45, moved: 10, finite: true, severeEdges: 0}, {label: 'Turn head', role: 'head', axis: 'Y', degrees: 35, moved: 0, finite: true, severeEdges: 0}], sampledVertices: 100, sampledEdges: 50}});
    expect(screen.getByText('2 poses checked · 1 need visual review.')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', {name: 'Run movement checks again'}));
    expect(props.runChecks).toHaveBeenCalled();
    expect(screen.getByText('Show checked movements')).toBeInTheDocument();
  });
  it('ends the line of Try a movement and the checks\' line with what explains them (the "?" of Short)', () => {
    dock({moveHelp: <i data-testid="move help"/>, checksHelp: <i data-testid="checks help"/>, status: 'Left knee: X −45°', checks: {cases: [{label: 'Left knee', role: 'shin_L', axis: 'X', degrees: -45, moved: 10, finite: true, severeEdges: 0}], sampledVertices: 100, sampledEdges: 50}});
    expect(screen.getByText('Try a movement').parentElement!.lastElementChild).toBe(screen.getByTestId('move help'));
    const mark = screen.getByTestId('checks help'), sum = mark.closest('.mapping-checks-sum')!;
    expect(sum.lastElementChild!.lastElementChild).toBe(mark.parentElement);
  });
});

describe('The Joint check camera', () => {
  const [vx, vy, vz] = VIEW_FROM, across = Math.hypot(vx, vz), length = Math.hypot(vx, vy, vz);
  const tan = Math.tan(20 * Math.PI / 180);
  // The shares of the view's height and width the model's box takes from that distance.
  const shares = (size: {x: number; y: number; z: number}, aspect: number) => {
    const d = frameDistance(size, 40, aspect);
    return {body: size.y * across / length / (2 * d * tan), width: (size.x * vz + size.z * vx) / across / (2 * d * tan * aspect)};
  };
  it('frames a model in its rest pose at about 82 % of the view’s height in a square view', () => {
    const {body, width} = shares({x: 1, y: 1.1, z: .25}, 1);
    expect(body).toBeCloseTo(.82, 2);
    expect(width).toBeLessThanOrEqual(.94 + 1e-9);
  });
  it('keeps a model wider than tall inside the width, and the height share in a wide view', () => {
    const wide = shares({x: 1.6, y: 1, z: .25}, 1);
    expect(wide.width).toBeLessThanOrEqual(.94 + 1e-9);
    expect(wide.body).toBeLessThan(.82);
    expect(shares({x: 1, y: 1, z: .25}, 2).body).toBeCloseTo(.82, 2);
  });
  it('keeps every corner of the box inside the width as the camera sees it, also a long gun held out to the side', () => {
    // The farthest a corner reaches from the view's middle, as shares of the half width and half height.
    const reach = (size: {x: number; y: number; z: number}, aspect: number) => {
      const d = frameDistance(size, 40, aspect), camera = new PerspectiveCamera(40, aspect, .001, 1000);
      camera.position.set(...VIEW_FROM).normalize().multiplyScalar(d);camera.up.set(0, 1, 0);camera.lookAt(0, 0, 0);
      camera.updateMatrixWorld();camera.updateProjectionMatrix();
      let x = 0, y = 0;
      for (const sx of [-.5, .5]) for (const sy of [-.5, .5]) for (const sz of [-.5, .5]) {
        const p = new Vector3(sx * size.x, sy * size.y, sz * size.z).project(camera);
        x = Math.max(x, Math.abs(p.x));y = Math.max(y, Math.abs(p.y));
      }
      return {x, y};
    };
    // A T-pose holding a rifle across (wide and deep), a deep box, a tall one, in square and wide views.
    for (const [size, aspect] of [[{x: 2.4, y: 1.8, z: 1.4}, 1], [{x: 1.2, y: 1.8, z: 1.6}, 1], [{x: 2.4, y: 1.8, z: 1.4}, 1.6], [{x: .6, y: 1.8, z: .3}, 1]] as const) {
      const {x} = reach(size, aspect);
      expect(x).toBeLessThanOrEqual(.94 + 1e-6);
    }
    // Tight where the width decides: the widest corner touches the 94 %.
    expect(reach({x: 2.4, y: 1.8, z: 1.4}, 1).x).toBeCloseTo(.94, 2);
  });
});

describe('The Show column of the joint view', () => {
  const tools = (lit?: boolean) => render(<ViewTools markers wireframe={false} setMarkers={vi.fn()} setWireframe={vi.fn()} lit={lit} setLit={vi.fn()} reset={vi.fn()} labelled={false} ink={colour => colour}/>);
  it('offers Show what it moves only where the open tab selects something', () => {
    tools();
    expect(screen.queryByLabelText('Show what it moves')).toBeNull();
    for (const name of ['Role markers', 'Wireframe']) expect(screen.getByLabelText(name)).toBeInTheDocument();
    expect(screen.getByRole('button', {name: 'Reset view'})).toBeInTheDocument();
  });
  it('names the five marker colours and how to move the view', () => {
    tools(true);
    expect(screen.getByLabelText('Show what it moves')).toBeChecked();
    expect(screen.getAllByRole('listitem').map(item => item.getAttribute('aria-label'))).toEqual(['White: selected role', 'Green: left', 'Orange: right', 'Blue: torso', 'Pink: selected weighted bone']);
    expect(screen.getAllByRole('listitem').map(item => item.textContent)).toEqual(['Selected role', 'Left', 'Right', 'Torso', 'Selected weighted bone']);
    expect(screen.getByText('Drag to orbit')).toBeInTheDocument();
  });
  it('folds the legend behind Colors where the view is narrow (the button opens it)', () => {
    tools();
    const colors = screen.getByRole('button', {name: 'Colors'});
    expect(colors).toHaveAttribute('aria-expanded', 'false');
    const legend = document.getElementById(colors.getAttribute('aria-controls')!)!;
    expect(legend).not.toHaveClass('open');
    fireEvent.click(colors);
    expect(colors).toHaveAttribute('aria-expanded', 'true');
    expect(legend).toHaveClass('open');
  });
});

describe('The strip over the Joint check view', () => {
  const options = {source_roles: {pelvis: 'Hips'}, target_roles: {pelvis: 'pelvis'}, mapping: {Skirt_1: 'pelvis'}, mapping_anchors: {Skirt_1: 'Hips'}};
  const strip = (values: Partial<Parameters<typeof SelectionStrip>[0]> = {}) => render(<SelectionStrip options={options} selected="pelvis" selectedBone="" roleLine={false} kept={false} {...values}/>).container.querySelector('.mapping-head')!;
  it('names the selected role, then the selected bone with its target and what it follows', () => {
    const lines = strip({selectedBone: 'Skirt_1'}).children;
    expect(lines[0]).toHaveTextContent(/ · Hips → pelvis$/);
    expect(lines[1]).toHaveTextContent(/^Selected weighted bone: Skirt_1 → pelvis · follows Hips, keeping its offset$/);
  });
  it('says that a kept bone moves on its own and that an unmatched bone needs a target', () => {
    expect(strip({selectedBone: 'Skirt_1', kept: true}).children[1]).toHaveTextContent(/^Selected weighted bone: Skirt_1 → Kept as an independent bone$/);
    expect(strip({selectedBone: 'Tail_1'}).children[1]).toHaveTextContent(/^Selected weighted bone: Tail_1 → Needs a target$/);
  });
  it('names the selected role alone on Body roles, and on Joint matches while no bone is selected', () => {
    const role = strip({roleLine: true, selectedBone: 'Skirt_1'}).textContent;
    expect(role).toMatch(/ · Hips → pelvis$/);
    expect(strip().textContent).toBe(role);
  });
  it('says what is lit beside it', () => {
    strip({selectedBone: 'Skirt_1', lit: {text: 'Lit: what Skirt_1 moves.', moved: true}});
    expect(screen.getByRole('status')).toHaveTextContent('Lit: what Skirt_1 moves.');
  });
});
