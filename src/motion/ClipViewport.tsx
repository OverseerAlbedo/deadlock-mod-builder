// i18n-area: motion
import { useEffect, useMemo, type MutableRefObject } from 'react';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import { Bone, BufferAttribute, BufferGeometry, Matrix4, MeshStandardMaterial, PerspectiveCamera, Skeleton, SkinnedMesh, Vector3 } from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { floatBuffer, indexBuffer, type PreviewScene } from '../preview/packet';
import { PreviewBoundary } from '../preview/PreviewBoundary';
import { packetLength, sampleClip } from './clipPacket';
import type { ClipPacket } from './motionTypes';
import { GAME_ASPECT, GAME_FADE, GAME_SHIFT, HERO_GRID, verticalFov, type SelectView } from './selectView';
import { clipBox, figurePoints, frameBox, unionBox, type Box } from './clipFraming';
import { useT } from '../i18n';
import { useViewColors, useViewStage } from '../theme/ViewBackdrop';

/** The player's time, shared by the controls and the render loop (never React state per frame). */
export interface PlayerClock {
  /** Seconds into the clip. */
  time: number;
  /** Seconds the shown clip lasts. */
  length: number;
  playing: boolean;
  speed: number;
  loop: boolean;
  /** Set by a seek, so a paused player draws once. */
  dirty: boolean;
  /** Called after each drawn frame (the controls move the time bar and the readout). */
  tick?: () => void;
  /** Called once when a clip without Loop reaches its end. */
  ended?: () => void;
}

/** The scene's geometry once (shared by both figures). */
function useGeometry(scene: PreviewScene) {
  const geometries = useMemo(() => scene.metadata.meshes.map(mesh => {
    const geometry = new BufferGeometry();
    geometry.setAttribute('position', new BufferAttribute(floatBuffer(scene, mesh.positions), 3));
    geometry.setAttribute('normal', new BufferAttribute(floatBuffer(scene, mesh.normals), 3));
    geometry.setIndex(new BufferAttribute(indexBuffer(scene, mesh.indices), 1));
    return geometry;
  }), [scene]);
  useEffect(() => () => geometries.forEach(g => g.dispose()), [geometries]);
  return geometries;
}

/** The prepared character on one skeleton whose bone matrices are a packet's rest-to-pose skins. */
function useFigure(scene: PreviewScene, geometries: BufferGeometry[], packet: ClipPacket, ghost: boolean) {
  const figure = useMemo(() => {
    const index = new Map(packet.header.bones.map((b, i) => [b.name, i]));
    const bones = packet.header.bones.map(() => { const bone = new Bone(); bone.matrixAutoUpdate = false; bone.matrixWorldAutoUpdate = false; return bone; });
    const skeleton = new Skeleton(bones, bones.map(() => new Matrix4()));
    const material = ghost
      ? new MeshStandardMaterial({color: '#9aa3ab', roughness: .8, metalness: 0, transparent: true, opacity: .28, depthWrite: false})
      : new MeshStandardMaterial({color: '#b9c3cc', roughness: .75, metalness: .02});
    const meshes = scene.metadata.meshes.map((mesh, m) => {
      const geometry = geometries[m].clone();
      const joints = new Uint16Array(mesh.vertex_count * 4), weights = new Float32Array(mesh.vertex_count * 4);
      if (mesh.skin) {
        const skin = floatBuffer(scene, mesh.skin.data), n = mesh.skin.influences;
        const palette = mesh.skin.joint_names.map(name => index.get(name) ?? 0);
        for (let v = 0; v < mesh.vertex_count; v++) {
          const rows: [number, number][] = [];
          for (let k = 0; k < n; k++) { const at = (v * n + k) * 2; if (skin[at + 1] > 1e-4) rows.push([palette[Math.round(skin[at])], skin[at + 1]]); }
          rows.sort((a, b) => b[1] - a[1]);
          const kept = rows.slice(0, 4), total = kept.reduce((s, r) => s + r[1], 0) || 1;
          kept.forEach(([joint, weight], k) => { joints[v * 4 + k] = joint; weights[v * 4 + k] = weight / total; });
          if (!kept.length) weights[v * 4] = 1;
        }
      } else {
        for (let v = 0; v < mesh.vertex_count; v++) weights[v * 4] = 1;
      }
      geometry.setAttribute('skinIndex', new BufferAttribute(joints, 4));
      geometry.setAttribute('skinWeight', new BufferAttribute(weights, 4));
      const object = new SkinnedMesh(geometry, material);
      object.frustumCulled = false;
      if (ghost) object.renderOrder = 1;
      object.bind(skeleton, new Matrix4());
      return object;
    });
    return {meshes, skeleton, bones, material, skins: new Float32Array(packet.header.bones.length * 12)};
  }, [scene, geometries, packet, ghost]);
  useEffect(() => () => { figure.meshes.forEach(m => m.geometry.dispose()); figure.material.dispose(); figure.skeleton.dispose(); }, [figure]);
  return figure;
}

const matrix = new Matrix4();
function pose(figure: ReturnType<typeof useFigure>, packet: ClipPacket, time: number) {
  const out = sampleClip(packet, Math.min(time, packetLength(packet.header.clips[0])), figure.skins);
  for (let i = 0; i < figure.bones.length; i++) {
    const o = i * 12;
    matrix.set(out[o], out[o + 1], out[o + 2], out[o + 3], out[o + 4], out[o + 5], out[o + 6], out[o + 7], out[o + 8], out[o + 9], out[o + 10], out[o + 11], 0, 0, 0, 1);
    figure.bones[i].matrixWorld.copy(matrix);
  }
}

function Figure({scene, geometries, packet, ghost, clock}: {scene: PreviewScene; geometries: BufferGeometry[]; packet: ClipPacket; ghost: boolean; clock: MutableRefObject<PlayerClock>}) {
  const figure = useFigure(scene, geometries, packet, ghost);
  // Drawn at the shared time; each figure holds at its own end.
  useFrame(() => pose(figure, packet, clock.current.time), ghost ? -1 : 0);
  return <group>{figure.meshes.map((mesh, i) => <primitive key={i} object={mesh}/>)}</group>;
}

/** Moves the shared clock (one per canvas). */
function Clock({clock}: {clock: MutableRefObject<PlayerClock>}) {
  const {invalidate} = useThree();
  useFrame((_, delta) => {
    const c = clock.current;
    if (c.playing) {
      c.time += Math.min(delta, .1) * c.speed;
      if (c.time > c.length) {
        if (c.loop && c.length > 0) c.time %= c.length;
        else { c.time = c.length; c.playing = false; c.ended?.(); }
      }
      c.tick?.();
    } else if (c.dirty) { c.dirty = false; c.tick?.(); }
    invalidate();
  }, -2);
  return null;
}

/** The free view's field of view (up and down, degrees). */
const FREE_FOV = 35;

function Camera({box, view}: {box: Box; view: SelectView | null}) {
  const {camera, gl, invalidate, size} = useThree();
  const aspect = size.height > 0 ? size.width / size.height : 1;
  useEffect(() => {
    if (view) {
      // The hero selection screen's own camera, fixed: where the game's map puts it, the scene a
      // little right of the middle as the game's layout draws it.
      camera.up.set(...view.up);
      camera.position.set(...view.position);
      camera.lookAt(new Vector3(...view.position).add(new Vector3(...view.forward)));
      if (camera instanceof PerspectiveCamera) {
        camera.fov = verticalFov(view.fov); camera.near = view.near; camera.far = view.far;
        camera.setViewOffset(GAME_ASPECT, 1, -GAME_SHIFT * GAME_ASPECT, 0, GAME_ASPECT, 1);
      }
      invalidate();
      return () => { if (camera instanceof PerspectiveCamera) camera.clearViewOffset(); };
    }
    // The free view frames the box this clip reaches (its highest and widest point over the frames the
    // player has), with a margin, for the picture's shape; a new clip or a new shape frames again.
    if (!(camera instanceof PerspectiveCamera)) return;
    camera.fov = FREE_FOV;
    const center = frameBox(camera, box, aspect);
    const controls = new OrbitControls(camera, gl.domElement);
    controls.target.copy(center); controls.update(); invalidate();
    return () => controls.dispose();
  }, [box, view, aspect, camera, gl, invalidate]);
  return null;
}

/** The prepared character playing one clip, with the game's clip as a see-through second figure in
 * Both. The clip plays in place (root motion is not applied). With `gameView` the picture is the
 * hero selection screen's: its camera, a 16:9 frame, the game's fade on the left and the place of
 * the hero grid marked; the view cannot be turned then. */
export default function ClipViewport({scene, main, ghost, clock, gameView = null}: {scene: PreviewScene; main: ClipPacket; ghost: ClipPacket | null; clock: MutableRefObject<PlayerClock>; gameView?: SelectView | null}) {
  const t = useT(), view = useViewColors(), stage = useViewStage();
  const geometries = useGeometry(scene);
  const {min, max} = scene.metadata.bounds;
  const box = useMemo(() => {
    const whole: Box = {min: [...min] as Box['min'], max: [...max] as Box['max']};
    const reach = (packet: ClipPacket) => clipBox(figurePoints(scene, packet.header.bones.map(b => b.name)), packet, whole);
    return unionBox(reach(main), ghost ? reach(ghost) : null);
  }, [scene, main, ghost]);
  const center = new Vector3(...min).add(new Vector3(...max)).multiplyScalar(.5);
  const span = Math.max(new Vector3(...max).distanceTo(new Vector3(...min)), .01);
  const floor = Math.min(min[2], 0);
  // The backdrop fills the whole card in the free view, and only the screen's frame in the game view.
  const {style: backdrop, ...look} = stage;
  const share = (value: number) => `${(value * 100).toFixed(2)}%`;
  return <PreviewBoundary><div className={gameView ? 'clip-canvas game-view' : 'clip-canvas'} data-testid="clip-canvas" {...look} style={gameView ? undefined : backdrop}>
    <div className="clip-frame" style={gameView ? backdrop : undefined}>
    <Canvas frameloop="always" camera={{fov: FREE_FOV}} dpr={[1, 1.5]} fallback={<div className="empty-state">{t('A WebGL 2 capable graphics driver is required for this preview.')}</div>}>
      <hemisphereLight args={['#f4f7f9', view.ground, 1.4]}/>
      <directionalLight position={[60, -40, 120]} intensity={1.8}/>
      <directionalLight position={[-60, 50, 40]} intensity={.5}/>
      <Camera box={box} view={gameView}/>
      <Clock clock={clock}/>
      <Figure scene={scene} geometries={geometries} packet={main} ghost={false} clock={clock}/>
      {ghost && <Figure scene={scene} geometries={geometries} packet={ghost} ghost clock={clock}/>}
      {/* The selection screen shows no floor, and its camera sees the hero's floor tilted. */}
      {!gameView && <gridHelper args={[span * 3, 30, view.grid[0], view.grid[1]]} position={[center.x, center.y, floor]} rotation={[Math.PI / 2, 0, 0]}/>}
    </Canvas>
    {gameView && <div className="clip-frame-marks" aria-hidden="true" style={{background: `linear-gradient(90deg, ${view.edge} 0%, transparent ${share(GAME_FADE)})`}}>
      <span className="clip-frame-grid" style={{left: share(HERO_GRID.left), top: share(HERO_GRID.top), width: share(HERO_GRID.width), height: share(HERO_GRID.height)}}>{t('Hero grid')}</span>
    </div>}
    </div>
  </div></PreviewBoundary>;
}
