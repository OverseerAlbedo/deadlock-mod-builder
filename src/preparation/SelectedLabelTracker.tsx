import { useEffect, useMemo, useRef } from 'react';
import { useFrame, useThree } from '@react-three/fiber';
import { Vector3, type Bone, type Camera, type Object3D } from 'three';
import { glide, type LabelLayer } from '../studio/ModelLabels';
import { movedCorners, outerSide, outline, selectedPlace, type At, type Corner } from './selectedLabel';

/** Inside the Joint check canvas, in place of `ModelLabelTracker` where one bone is selected: moves that bone's label
 * (`id`) on every drawn frame to the outer side of its joint, clear of what the bone lights (`selectedPlace`), and its
 * dot onto the joint. `middle` writes a point of the body's middle line into `out`. */
export function SelectedLabelTracker({layer, id, bone, scene, middle}: {layer: LabelLayer; id: string; bone: Bone | undefined; scene: Object3D; middle: (out: Vector3) => void}) {
  const {invalidate} = useThree();
  const corners = useMemo(() => movedCorners(scene, bone), [scene, bone]);
  const point = useMemo(() => new Vector3(), []);
  const memory = useRef<{shown?: Corner; side?: 1 | -1}>({});
  // The view draws on demand: a few frames after a new selection, so the label lands on the settled camera and size.
  useEffect(() => {
    memory.current = {};
    let frames = 0, handle = 0;
    const tick = () => { invalidate(); if (++frames < 30) handle = requestAnimationFrame(tick); };
    tick();
    return () => cancelAnimationFrame(handle);
  }, [id, bone, invalidate]);
  useFrame(({camera, size}, delta) => {
    const button = layer.buttons.get(id), dot = layer.dots.get(id);
    if (!button) return;
    const seen = (at: Vector3, by: Camera): At | null => { at.project(by); return at.z > -1 && at.z < 1 ? {x: (at.x + 1) / 2 * size.width, y: (1 - at.y) / 2 * size.height} : null; };
    const joint = bone && seen(point.setFromMatrixPosition(bone.matrixWorld), camera);
    const shown = Boolean(joint && joint.x > -size.width * .1 && joint.x < size.width * 1.1 && joint.y > -size.height * .1 && joint.y < size.height * 1.1 && button.offsetWidth);
    for (const element of [button, dot]) if (element) element.style.visibility = shown ? 'visible' : 'hidden';
    if (!joint || !shown) { memory.current.shown = undefined; return; }
    middle(point);
    const line = seen(point, camera)?.x ?? size.width / 2, {side, central} = outerSide(joint.x, line, size.height, memory.current.side);
    const part = corners.map(corner => seen(point.copy(corner).applyMatrix4(bone!.matrixWorld), camera)).filter(at => at !== null);
    const to = selectedPlace(joint, outline([...part, joint]), side, central, [button.offsetWidth, button.offsetHeight], [size.width, size.height]);
    // It glides to a new place; after a long pause between frames, and at first, it is there at once.
    const before = memory.current.shown, at = before && delta <= .25 ? glide(before, to, 1 - Math.exp(-Math.max(delta, 1 / 240) / .14)) : to;
    memory.current = {shown: at, side};
    button.style.transform = `translate(${at.left.toFixed(1)}px, ${at.top.toFixed(1)}px)`;
    if (dot) dot.style.transform = `translate(${Math.round(joint.x - 3.5)}px, ${Math.round(joint.y - 3.5)}px)`;
    if (at.left !== to.left || at.top !== to.top) invalidate();
  });
  return null;
}
