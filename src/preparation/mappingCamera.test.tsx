import {afterEach, expect, it, vi} from 'vitest';
import {cleanup, render} from '@testing-library/react';
import {Box3, PerspectiveCamera, Vector3} from 'three';

const three = vi.hoisted(() => ({state: {} as Record<string, unknown>}));
vi.mock('@react-three/fiber', () => ({Canvas: () => null, useFrame: () => undefined, useThree: () => three.state}));
import {Controls} from './MappingViewport';

afterEach(cleanup);
const joint = new Vector3(.2, 1.4, .05);
/** Where the joint is on the view, as the labels read it (nothing between the camera's change and the read). */
const seen = (camera: PerspectiveCamera) => joint.clone().project(camera).toArray();
/** Where it is once the camera's matrices are worked out from its place and turn. */
const drawn = (camera: PerspectiveCamera) => { const at = camera.clone(); at.updateMatrixWorld(true); return joint.clone().project(at).toArray(); };

it('has the camera ready for the labels as soon as it is placed, also after the view changes its size', () => {
  const camera = new PerspectiveCamera(40, 1, .1, 1000), invalidate = vi.fn(), domElement = document.createElement('canvas');
  const size = (width: number, height: number) => { camera.aspect = width / height; camera.updateProjectionMatrix(); three.state = {camera, gl: {domElement}, invalidate, size: {width, height}}; };
  const bounds = new Box3(new Vector3(-.8, 0, -.2), new Vector3(.8, 1.8, .2));
  size(760, 600);
  const view = render(<Controls bounds={bounds} reset={0}/>);
  expect(seen(camera)).toEqual(drawn(camera));
  const before = seen(camera);
  size(300, 600);
  view.rerender(<Controls bounds={bounds} reset={0}/>);
  expect(seen(camera)).not.toEqual(before);
  expect(seen(camera)).toEqual(drawn(camera));
});
