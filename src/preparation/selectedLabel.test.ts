import { describe, expect, it } from 'vitest';
import { Bone, BoxGeometry, BufferAttribute, Group, Skeleton, SkinnedMesh } from 'three';
import { covers, movedCorners, outerSide, outline, selectedPlace, type At } from './selectedLabel';

const size: [number, number] = [150, 24];
const box = (left: number, top: number, right: number, bottom: number): At[] => [{x: left, y: top}, {x: right, y: top}, {x: right, y: bottom}, {x: left, y: bottom}];
/** The body of these views: its middle line and half the width of its chest. */
const views: [number, number][] = [[768, 645], [552, 478], [415, 294]];

describe('the selected bone\'s label', () => {
  it.each(views)('stands on the outer side of a forearm and of a hand, off the lit part, in a view of %i × %i', (width, height) => {
    const middle = width / 2, unit = height / 2;
    for (const side of [1, -1] as const) for (const [from, to] of [[.42, .7], [.7, .85]]) {
      const joint = {x: middle + side * from * unit * .9, y: height * .3}, end = middle + side * to * unit * .9;
      const part = outline(box(Math.min(joint.x, end), joint.y - 8, Math.max(joint.x, end), joint.y + 8));
      const outer = outerSide(joint.x, middle, height);
      expect(outer).toEqual({side, central: false});
      const at = selectedPlace(joint, part, outer.side, outer.central, size, [width, height]);
      expect(covers(at, size, part)).toBe(false);
      expect(at.left).toBeGreaterThanOrEqual(4);
      expect(at.left + size[0]).toBeLessThanOrEqual(width - 4);
      // The whole label on the joint's side of the body, near the joint.
      expect(side > 0 ? at.left - middle : middle - at.left - size[0]).toBeGreaterThan(height * .08);
      expect(Math.abs(at.top + 12 - joint.y)).toBeLessThan(40);
    }
  });
  it('stands level with a joint where nothing lit is beside it', () => {
    expect(selectedPlace({x: 500, y: 200}, outline(box(440, 190, 500, 210)), 1, false, size, [768, 645])).toEqual({left: 512, top: 188});
  });
  it('stands beside the head, on the side it was on before', () => {
    const joint = {x: 384, y: 134}, head = outline(box(350, 50, 420, 140));
    expect(outerSide(384, 384, 645)).toEqual({side: 1, central: true});
    expect(outerSide(380, 384, 645, -1)).toEqual({side: -1, central: true});
    const right = selectedPlace(joint, head, 1, true, size, [768, 645]), left = selectedPlace(joint, head, -1, true, size, [768, 645]);
    expect(right.left).toBeGreaterThanOrEqual(428); expect(right.top).toBe(122);
    expect(left.left + size[0]).toBeLessThanOrEqual(342);
  });
  it('stays in the view where no place is clear of the part', () => {
    const at = selectedPlace({x: 100, y: 100}, outline(box(0, 0, 200, 200)), 1, false, size, [200, 200]);
    expect(at.left).toBeGreaterThanOrEqual(4); expect(at.left + size[0]).toBeLessThanOrEqual(196);
  });
  it('reads a slanted part as slanted', () => {
    const arm = outline([{x: 0, y: 0}, {x: 20, y: 0}, {x: 220, y: 200}, {x: 200, y: 200}, {x: 110, y: 100}]);
    expect(arm).toHaveLength(4);
    expect(covers({left: 150, top: 10}, [40, 24], arm)).toBe(false);
    expect(covers({left: 90, top: 90}, [40, 24], arm)).toBe(true);
  });
  it('takes the box of the vertices a bone moves, in that bone\'s own space', () => {
    const geometry = new BoxGeometry(2, 1, 1), count = geometry.getAttribute('position').count;
    const joints = new Uint16Array(count * 4), weights = new Float32Array(count * 4);
    for (let i = 0; i < count; i++) { joints[i * 4] = geometry.getAttribute('position').getX(i) > 0 ? 1 : 0; weights[i * 4] = 1; }
    geometry.setAttribute('skinIndex', new BufferAttribute(joints, 4)); geometry.setAttribute('skinWeight', new BufferAttribute(weights, 4));
    const root = new Bone(), tip = new Bone(), idle = new Bone(); tip.position.set(1, 0, 0); root.add(tip, idle);
    const mesh = new SkinnedMesh(geometry), scene = new Group(); mesh.add(root); scene.add(mesh); scene.updateMatrixWorld(true); mesh.bind(new Skeleton([root, tip, idle]));
    const corners = movedCorners(scene, tip);
    expect(corners).toHaveLength(8);
    expect(new Set(corners.map(corner => corner.x))).toEqual(new Set([0]));
    expect(movedCorners(scene, idle)).toEqual([]);
    expect(movedCorners(scene, undefined)).toEqual([]);
  });
});
