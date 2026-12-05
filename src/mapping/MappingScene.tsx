// i18n-area: mapping
import { useEffect, useMemo, useState } from 'react';
import { Canvas, useThree, type ThreeEvent } from '@react-three/fiber';
import { BufferAttribute, BufferGeometry, Color, DoubleSide, MeshStandardMaterial, PerspectiveCamera, Vector3 } from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { floatBuffer, indexBuffer, type PreviewMesh, type PreviewScene } from '../preview/packet';
import { useT } from '../i18n';
import { useViewColors, useViewStage } from '../theme/ViewBackdrop';
import { ownScenePieces, pieceKey, scenePieces } from './pieces';
import { ownPartKey } from '../build/MeshMapping';

/** How a part is drawn: your mesh shown in game, your mesh no part shows, the hero's part kept,
 * a hero part that still needs a choice, a hero part switched off (drawn faint only when asked),
 * or not drawn. */
export type PartLook = 'yours' | 'missing' | 'kept' | 'choice' | 'off' | 'hidden';
/** What the scene draws: a look per mesh of your model (by its source mesh name), per render
 * node of the hero and per own piece of a node the build keeps beside your meshes (`pieceKey`;
 * a piece without a look is not drawn), and the meshes and nodes lit (the row or the name the
 * pointer is on). */
export interface MappingDraw { yours: Record<string, PartLook>; hero: Record<string, PartLook>; pieces: Record<string, PartLook>; litMeshes: string[]; litNodes: string[];
  /** The separate parts of your meshes with a look of their own (`ownPartKey`; a part switched
   * off), the others drawn as their mesh; and the parts lit (the row the pointer is on). */
  parts?: Record<string, PartLook>; litParts?: string[] }
/** A click on a drawn part: your mesh by its source name, or a hero part by its render node. */
export type MappingPick = {kind: 'mesh' | 'node'; name: string};
/** A hero scene mesh as `hero_scene` gives it (`node`, and `default_hidden` for parts the game
 * does not show at first). */
type HeroMesh = PreviewMesh & {node?: string; default_hidden?: boolean};

/** The colours of the looks, read from the theme's tokens once per mount (no hard-coded accent). */
function themeColors() {
  const read = (css: string, fallback: string) => {
    if (typeof document === 'undefined' || !document.body) return fallback;
    const probe = document.createElement('span'); probe.style.color = css; document.body.append(probe);
    const value = getComputedStyle(probe).color; probe.remove();
    return value || fallback;
  };
  return {
    yours: read('var(--accent)', '#5fb39a'), missing: read('var(--problem-text)', '#e07a7a'), choice: read('var(--warn-text)', '#d9b860'),
    kept: read('hsl(calc(var(--hue) + 4) 12% 64%)', '#9aa3ab'), off: read('hsl(calc(var(--hue) + 4) 8% 48%)', '#70777e'),
    lit: read('var(--text)', '#ffffff'), grid: read('hsl(calc(var(--hue) + 4) 10% 26%)', '#3a4046'), grid2: read('hsl(calc(var(--hue) + 4) 10% 17%)', '#262b30'),
  };
}
type Colors = ReturnType<typeof themeColors>;

function geometryOf(scene: PreviewScene, mesh: PreviewMesh) {
  const geometry = new BufferGeometry();
  geometry.setAttribute('position', new BufferAttribute(floatBuffer(scene, mesh.positions), 3));
  geometry.setAttribute('normal', new BufferAttribute(floatBuffer(scene, mesh.normals), 3));
  geometry.setIndex(new BufferAttribute(indexBuffer(scene, mesh.indices), 1));
  geometry.computeBoundingSphere();
  return geometry;
}
/** One drawn mesh: its geometry, its own material (changed in place when the look changes) and
 * what a click on it picks; `piece` for one of the hero's own pieces (its `pieceKey`). */
interface Drawn { geometry: BufferGeometry; material: MeshStandardMaterial; pick: MappingPick; key: string; piece?: string; part?: string }
function drawnOf(scene: PreviewScene | null, kind: 'mesh' | 'node'): Drawn[] {
  if (!scene) return [];
  // Your meshes' separate parts are drawn on their own (to switch them off and light them): the
  // mesh is drawn without their triangles.
  const own = kind === 'mesh' ? ownScenePieces(scene) : [];
  const taken = new Map<number, Set<string>>();
  for (const part of own) for (const slice of part.parts) {
    const set = taken.get(slice.mesh) ?? new Set<string>(); taken.set(slice.mesh, set);
    const indices = indexBuffer(scene, slice.indices);
    for (let at = 0; at + 2 < indices.length; at += 3) set.add(`${indices[at]},${indices[at + 1]},${indices[at + 2]}`);
  }
  const drawn = (scene.metadata.meshes as HeroMesh[]).flatMap((mesh, index) => {
    // The hero's parts the game does not show at first (a gun placed by animation, a glow layer) are never drawn.
    if (kind === 'node' && (mesh.default_hidden || !mesh.node)) return [];
    const name = kind === 'node' ? mesh.node! : mesh.source_name;
    const without = taken.get(index);
    let geometry = geometryOf(scene, mesh);
    if (without) {
      const indices = indexBuffer(scene, mesh.indices), rest: number[] = [];
      for (let at = 0; at + 2 < indices.length; at += 3) if (!without.has(`${indices[at]},${indices[at + 1]},${indices[at + 2]}`)) rest.push(indices[at], indices[at + 1], indices[at + 2]);
      geometry.setIndex(new BufferAttribute(new Uint32Array(rest), 1));
    }
    return [{geometry, material: new MeshStandardMaterial({roughness: .72, metalness: 0, side: DoubleSide}), pick: {kind, name}, key: `${kind}:${index}`}];
  });
  const parts = own.flatMap((part, at) => part.parts.flatMap((slice, index) => {
    const mesh = scene.metadata.meshes[slice.mesh];
    if (!mesh) return [];
    return [{geometry: geometryOf(scene, {...mesh, indices: slice.indices}), material: new MeshStandardMaterial({roughness: .72, metalness: 0, side: DoubleSide}), pick: {kind: 'mesh' as const, name: mesh.source_name}, part: ownPartKey(part.mesh, part.id), key: `part:${at}:${index}`}];
  }));
  return [...drawn, ...parts];
}
/** The hero's own pieces: each part is some triangles of one hero mesh, over that mesh's vertices.
 * A click on one picks its render node. */
function drawnPieces(scene: PreviewScene | null): Drawn[] {
  if (!scene) return [];
  return scenePieces(scene).flatMap((piece, at) => piece.parts.flatMap((part, index) => {
    const mesh = scene.metadata.meshes[part.mesh];
    if (!mesh) return [];
    return [{geometry: geometryOf(scene, {...mesh, indices: part.indices}), material: new MeshStandardMaterial({roughness: .72, metalness: 0, side: DoubleSide}), pick: {kind: 'node' as const, name: piece.node}, piece: pieceKey(piece.node, piece.id), key: `piece:${at}:${index}`}];
  }));
}
/** Applies a look to a material in place (never through React state per frame). */
function style(material: MeshStandardMaterial, look: PartLook, lit: boolean, colors: Colors, showOff: boolean): boolean {
  const visible = look !== 'hidden' && (look !== 'off' || showOff);
  const color = new Color(look === 'hidden' ? colors.off : colors[look]);
  material.color.copy(color);
  material.wireframe = look === 'missing';
  material.transparent = look === 'missing' || look === 'off';
  material.opacity = look === 'missing' ? .55 : look === 'off' ? .16 : 1;
  material.depthWrite = !material.transparent;
  material.emissive.copy(lit ? color : new Color(0, 0, 0));
  material.emissiveIntensity = lit ? .55 : 0;
  material.needsUpdate = true;
  return visible;
}

function Controls({frame, reset}: {frame: {center: Vector3; radius: number} | null; reset: number}) {
  const {camera, gl, invalidate} = useThree();
  useEffect(() => {
    if (!frame) return;
    const {center, radius} = frame;
    camera.up.set(0, 0, 1);
    // From the front and a little to the side: the hero faces +X in its model space.
    camera.position.copy(center).add(new Vector3(radius * 2.5, -radius * 1.3, radius * .55));
    if (camera instanceof PerspectiveCamera) { camera.near = Math.max(radius / 10000, .00001); camera.far = radius * 1000; camera.updateProjectionMatrix(); }
    const controls = new OrbitControls(camera, gl.domElement);
    controls.target.copy(center); controls.enableDamping = false; controls.minDistance = radius * .05; controls.maxDistance = radius * 50;
    const redraw = () => invalidate();
    controls.addEventListener('change', redraw); controls.update(); invalidate();
    return () => { controls.removeEventListener('change', redraw); controls.dispose(); };
  }, [camera, gl, invalidate, frame, reset]);
  return null;
}

function Parts({drawn, draw, showOff, colors, onPick}: {drawn: Drawn[]; draw: MappingDraw; showOff: boolean; colors: Colors; onPick: (pick: MappingPick) => void}) {
  const {invalidate} = useThree();
  const litMeshes = useMemo(() => new Set(draw.litMeshes), [draw.litMeshes]);
  const litNodes = useMemo(() => new Set(draw.litNodes), [draw.litNodes]);
  const litParts = useMemo(() => new Set(draw.litParts ?? []), [draw.litParts]);
  // The looks change only when the mapping, the pointer or the switch changes: the materials are
  // set here, and the canvas draws one frame.
  const visible = useMemo(() => drawn.map(part => {
    // A separate part of your mesh switched off is drawn as switched off while its mesh is drawn.
    const mesh = part.pick.kind === 'mesh' ? draw.yours[part.pick.name] : undefined;
    const own = part.part && mesh && mesh !== 'hidden' ? draw.parts?.[part.part] : undefined;
    const look = (part.piece ? draw.pieces[part.piece] : own ?? (part.pick.kind === 'mesh' ? draw.yours : draw.hero)[part.pick.name]) ?? 'hidden';
    const lit = part.part && litParts.has(part.part) ? true : part.pick.kind === 'mesh' ? litMeshes.has(part.pick.name) : litNodes.has(part.pick.name);
    return style(part.material, look, lit, colors, showOff);
  }), [drawn, draw, litMeshes, litNodes, litParts, colors, showOff]);
  useEffect(() => { invalidate(); }, [visible, invalidate]);
  return <>{drawn.map((part, index) => <mesh key={part.key} geometry={part.geometry} material={part.material} visible={visible[index]} renderOrder={part.material.transparent ? 1 : 0}
    onClick={(event: ThreeEvent<MouseEvent>) => { if (!visible[index]) return; event.stopPropagation(); if (event.delta <= 4) onPick(part.pick); }}/>)}</>;
}

/** The mapping preview's 3D view: your prepared model's meshes and the hero's own parts, each
 * drawn by its look; nothing is loaded or written here. The frame follows the drawn model and
 * changes only when another model is shown or on Reset view. */
export default function MappingScene({yours, hero, draw, showOff, reset, onPick}: {yours: PreviewScene | null; hero: PreviewScene | null; draw: MappingDraw; showOff: boolean; reset: number; onPick: (pick: MappingPick) => void}) {
  const t = useT();
  const [themed] = useState(themeColors);
  // The looks as they read on the 3D view's backdrop (a white 'lit' turns dark on the light one).
  const view = useViewColors(), stage = useViewStage();
  const colors = useMemo(() => {
    const inked = (css: string) => view.ink(`#${new Color(css).getHexString()}`);
    return {yours: inked(themed.yours), missing: inked(themed.missing), choice: inked(themed.choice), kept: inked(themed.kept), off: inked(themed.off), lit: inked(themed.lit), grid: view.grid[0], grid2: view.grid[1]};
  }, [themed, view]);
  const own = useMemo(() => drawnOf(yours, 'mesh'), [yours]);
  const theirs = useMemo(() => [...drawnOf(hero, 'node'), ...drawnPieces(hero)], [hero]);
  useEffect(() => () => own.forEach(part => { part.geometry.dispose(); part.material.dispose(); }), [own]);
  useEffect(() => () => theirs.forEach(part => { part.geometry.dispose(); part.material.dispose(); }), [theirs]);
  const drawn = useMemo(() => [...own, ...theirs], [own, theirs]);
  const bounds = (yours ?? hero)?.metadata.bounds;
  const boundsKey = bounds ? JSON.stringify(bounds) : '';
  const frame = useMemo(() => {
    if (!bounds) return null;
    const min = new Vector3(...bounds.min), max = new Vector3(...bounds.max);
    return {center: min.clone().add(max).multiplyScalar(.5), radius: Math.max(min.distanceTo(max) * .5, .01)};
  }, [boundsKey]); // eslint-disable-line react-hooks/exhaustive-deps -- the same bounds keep the camera where the user put it
  const span = frame ? frame.radius * 4 : 100;
  return <div className="view-stage" {...stage}><Canvas frameloop="demand" dpr={[1, 1.5]} gl={{antialias: true}} camera={{position: [2, -4, 2], up: [0, 0, 1], fov: 40}}
    fallback={<div className="empty-state">{t('A WebGL 2 capable graphics driver is required for this preview.')}</div>}>
    <ambientLight intensity={.65}/><directionalLight position={[span, -span, span * 2]} intensity={2}/><directionalLight position={[-span, span, span]} intensity={.6}/>
    {/* The game's floor is at height 0 (the prepared model stands on it). */}
    <gridHelper args={[span, 24, colors.grid, colors.grid2]} position={[frame?.center.x ?? 0, frame?.center.y ?? 0, 0]} rotation={[Math.PI / 2, 0, 0]}/>
    <Parts drawn={drawn} draw={draw} showOff={showOff} colors={colors} onPick={onPick}/>
    <Controls frame={frame} reset={reset}/>
  </Canvas></div>;
}
