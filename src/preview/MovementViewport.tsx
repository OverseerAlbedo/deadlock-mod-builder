import { useEffect, useLayoutEffect, useMemo, useRef, useState, type MutableRefObject } from 'react';
import { createPortal } from 'react-dom';
import { ModelLabels, ModelLabelTracker, useLabelLayer, type ModelLabelSet } from '../studio/ModelLabels';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import { Bone, BufferAttribute, BufferGeometry, GridHelper, Group, Matrix4, MeshStandardMaterial, PerspectiveCamera, Skeleton, SkinnedMesh, Vector3, type Texture } from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { surfaceSide } from './sides';
import { sourceAlphaLook, sourceSide, textureAlphaKind, twoSided } from './sourceSurfaces';
import { floatBuffer, indexBuffer, type PreviewScene } from './packet';
import { MotionRig, sampleSkins, travel, type MotionClip, type MotionPacket, type PreviewNode, type Tuning, type Vec3 } from './motion';
import { ClothPlayback, ClothRig, switchMovingParts } from './clothRig';
import { EASE_SECONDS, FALL_TOP_SPEED, JUMP_GRAVITY, MOTION_LABELS, clothJumpArc, clothMotion, speedsOf, type ClothMotion } from './clothMotion';
import type { ClothPacket } from './clothPacket';
import { PreviewBoundary } from './PreviewBoundary';
import { clipRise, MOVEMENT_FROM, movementFrame } from './framing';
import type { Project } from '../models';
import { hiddenFaceLayer, shownFaceLayer, type TextureState } from './textures';
import { TextureNote } from './TextureNote';
import { t, tc, tp, useT } from '../i18n';
import { useViewColors, useViewStage } from '../theme/ViewBackdrop';
import { sentences as joinSentences } from '../build/words';
import { Check } from '../components/CustomizationPages';
import { DockCard, DockTiles, StudioViewer, ViewerDock, ViewerShow } from '../studio/StudioViewer';
import './viewerFrame.css';
// i18n-area: preview

const LABELS: Record<string, string> = Object.fromEntries(MOTION_LABELS);
const ORDER = MOTION_LABELS.map(([name]) => name);
/** The cloth preview's jump: its height in metres (one decimal) and its time in the air in seconds
 * (two decimals), both from the clip's own arc. */
function jumpWords(clip: MotionClip): {metres: string; seconds: string} {
  const arc = clothJumpArc(clip), span = arc ? arc[1] - arc[0] : 0;
  return {metres: (JUMP_GRAVITY * span * span / 8 * .0254).toFixed(1), seconds: span.toFixed(2)};
}
/** Inches per second as metres per second (one decimal). */
const metres = (inches: number) => (inches * .0254).toFixed(1);
/** What the shown motion plays and what of it is measured or assumed, in a sentence or two
 * (whole sentences; empty for a motion without a note). */
function motionNote(clip: MotionClip, packet: MotionPacket): string {
  const {speeds, fromGame} = speedsOf(packet.header);
  switch (clip.name) {
    case 'run': return fromGame
      ? t('Running forward at {speed} m/s, the hero’s top speed with sprint, with the hero’s own forward lean; the floor passes underneath.', {speed: metres(speeds.forward)})
      : t('Running forward at {speed} m/s, the hero’s top speed with sprint (the hero’s speeds could not be read from the game, so this is a general estimate), with the hero’s own forward lean; the floor passes underneath.', {speed: metres(speeds.forward)});
    case 'back': return fromGame
      ? t('Running backwards at {speed} m/s with the hero’s own lean; the game names no backward speed, so this uses the hero’s top speed without sprint.', {speed: metres(speeds.back)})
      : t('Running backwards at {speed} m/s with the hero’s own lean; the game names no backward speed, so this uses the hero’s top speed without sprint (the hero’s speeds could not be read from the game, so this is a general estimate).', {speed: metres(speeds.back)});
    case 'left': return fromGame
      ? t('Moving sideways to the left at {speed} m/s with the hero’s own lean; the game names no sideways speed, so this uses the hero’s top speed without sprint.', {speed: metres(speeds.strafe)})
      : t('Moving sideways to the left at {speed} m/s with the hero’s own lean; the game names no sideways speed, so this uses the hero’s top speed without sprint (the hero’s speeds could not be read from the game, so this is a general estimate).', {speed: metres(speeds.strafe)});
    case 'right': return fromGame
      ? t('Moving sideways to the right at {speed} m/s with the hero’s own lean; the game names no sideways speed, so this uses the hero’s top speed without sprint.', {speed: metres(speeds.strafe)})
      : t('Moving sideways to the right at {speed} m/s with the hero’s own lean; the game names no sideways speed, so this uses the hero’s top speed without sprint (the hero’s speeds could not be read from the game, so this is a general estimate).', {speed: metres(speeds.strafe)});
    case 'stop': return fromGame
      ? t('Running, then stopping: the speed and the lean ease out over {seconds} s.', {seconds: EASE_SECONDS})
      : t('Running, then stopping: the speed and the lean ease out over {seconds} s (the hero’s speeds could not be read from the game, so this is a general estimate).', {seconds: EASE_SECONDS});
    case 'jump': { const jump = jumpWords(clip); return t('A jump about {height} m high, about {seconds} s in the air, landing into the stand.', {height: jump.metres, seconds: jump.seconds}); }
    case 'fall': return t('A long fall with the jump’s gravity, shown with the character kept in view; the top speed of about {speed} m/s is an estimate.', {speed: metres(FALL_TOP_SPEED)});
    default: return '';
  }
}
/** Whole sentences shown one after the other (a space between them in English, none between two Chinese ones). */
const sentences = (parts: string[]) => joinSentences(...parts);
const SPEEDS = [1, .75, .5, .25];

/** Rest-pose middle of the vertices mostly weighted to each bone (where a breast or charm swings). */
function centroids(scene: PreviewScene, index: Map<string, number>): Map<number, Vec3> {
  const sums = new Map<number, [number, number, number, number]>();
  for (const mesh of scene.metadata.meshes) {
    if (!mesh.skin) continue;
    const positions = floatBuffer(scene, mesh.positions), skin = floatBuffer(scene, mesh.skin.data), n = mesh.skin.influences;
    for (let v = 0; v < mesh.vertex_count; v++) {
      for (let k = 0; k < n; k++) {
        const at = (v * n + k) * 2;
        if (skin[at + 1] < .5) continue;
        const bone = index.get(mesh.skin.joint_names[Math.round(skin[at])]);
        if (bone === undefined) continue;
        const sum = sums.get(bone) ?? [0, 0, 0, 0];
        sum[0] += positions[v * 3]; sum[1] += positions[v * 3 + 1]; sum[2] += positions[v * 3 + 2]; sum[3]++;
        sums.set(bone, sum);
      }
    }
  }
  return new Map([...sums].map(([bone, s]) => [bone, [s[0] / s[3], s[1] / s[3], s[2] / s[3]] as Vec3]));
}

/** The prepared character as skinned meshes on one skeleton whose bone matrices
 * are the rest-to-pose skins (bone inverses stay identity). */
function useCharacter(scene: PreviewScene, packet: MotionPacket) {
  return useMemo(() => {
    const index = new Map(packet.header.bones.map((b, i) => [b.name, i]));
    const bones = packet.header.bones.map(() => { const bone = new Bone(); bone.matrixAutoUpdate = false; bone.matrixWorldAutoUpdate = false; return bone; });
    const skeleton = new Skeleton(bones, bones.map(() => new Matrix4()));
    const material = new MeshStandardMaterial({color: '#b9c3cc', roughness: .75, metalness: .02});
    const meshes = scene.metadata.meshes.map(mesh => {
      const geometry = new BufferGeometry();
      geometry.setAttribute('position', new BufferAttribute(floatBuffer(scene, mesh.positions), 3));
      geometry.setAttribute('normal', new BufferAttribute(floatBuffer(scene, mesh.normals), 3));
      if (mesh.uvs) geometry.setAttribute('uv', new BufferAttribute(floatBuffer(scene, mesh.uvs), 2));
      geometry.setIndex(new BufferAttribute(indexBuffer(scene, mesh.indices), 1));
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
      object.bind(skeleton, new Matrix4());
      return object;
    });
    return {meshes, skeleton, bones, material, tips: centroids(scene, index)};
  }, [scene, packet]);
}

/** Per-material textured materials on the skinned meshes (the grey material where a material has no
 * image), made once per texture set, never per frame. Hidden face layers are not drawn when textured;
 * shown ones are alpha-blended. Opaque otherwise and drawn from the front only, as the game draws them
 * (`surfaceSide`), like the grey material and the still view on this page. */
function useLooks(scene: PreviewScene, character: ReturnType<typeof useCharacter>, textures: Record<string, Texture> | null, face: Looks) {
  // Made and assigned in a layout effect (before the frame is drawn, so no grey flash); its cleanup
  // puts the grey material back and frees what it made, so no mesh keeps a disposed material.
  useLayoutEffect(() => {
    const byMaterial = new Map<string, MeshStandardMaterial>();
    // A material the model's file draws from both sides (sourceSurfaces.ts) is drawn so in grey too.
    let bothSides: MeshStandardMaterial | null = null;
    scene.metadata.meshes.forEach((mesh, i) => {
      const object = character.meshes[i];
      object.visible = !(textures && face.hidden.has(mesh.material));
      const map = textures?.[mesh.material];
      const own = face.materials?.[mesh.material];
      if (!map) {
        if (twoSided(own)) { bothSides ??= Object.assign(character.material.clone(), {side: sourceSide(own, character.material.side)}); object.material = bothSides; } else object.material = character.material;
        return;
      }
      let look = byMaterial.get(mesh.material);
      if (!look) {
        look = new MeshStandardMaterial({map, color: '#ffffff', roughness: .75, metalness: .02, side: sourceSide(own, surfaceSide('textured')), ...(face.shown.has(mesh.material) ? {transparent: true, depthWrite: false} : sourceAlphaLook(own, textureAlphaKind(map)))});
        byMaterial.set(mesh.material, look);
      }
      object.material = look;
    });
    return () => {
      for (const object of character.meshes) { object.material = character.material; object.visible = true; }
      byMaterial.forEach(look => look.dispose());
      bothSides?.dispose();
    };
  }, [scene, character, textures, face]);
}

/** What the looks follow besides the pictures: face layers hidden and shown (by material), and the
 * project's materials (surfaces from the model's file, sourceSurfaces.ts). */
type Looks = {hidden: Set<string>; shown: Set<string>; materials?: Project['materials']};

/** The latest pose the player drew (rest-to-pose skins and the body's offset), for the labels. */
type Posed = {skins: Float32Array | null; offset: Vec3};
/** The cloth preview's motions of a movement packet, by clip name, at the hero's speeds. */
function clothMotions(packet: MotionPacket): Map<string, ClothMotion> {
  const {speeds} = speedsOf(packet.header);
  return new Map(packet.header.clips.map(clip => [clip.name, clothMotion(packet, clip, speeds, (c, time, out) => sampleSkins(packet, c, time, out))]));
}

function Player({scene, packet, nodes, tuning, clip, playing, speed, simulate, textures, face, posed, cloth}: {scene: PreviewScene; packet: MotionPacket; nodes: PreviewNode[]; tuning: Record<string, Tuning | undefined>; clip: string; playing: boolean; speed: number; simulate: boolean; textures: Record<string, Texture> | null; face: Looks; posed?: MutableRefObject<Posed>; cloth: ClothRig | null}) {
  const character = useCharacter(scene, packet), view = useViewColors();
  useLooks(scene, character, textures, face);
  const rig = useMemo(() => new MotionRig(packet.header, cloth ? [] : nodes, tuning, character.tips), [packet, nodes, tuning, character, cloth]);
  const time = useRef(0), drawn = useRef(false), lastLoop = useRef(0);
  const group = useRef<Group>(null), grid = useRef<GridHelper>(null);
  const shown = packet.header.clips.find(c => c.name === clip) ?? packet.header.clips[0];
  const skins = useMemo(() => new Float32Array(packet.header.bones.length * 12), [packet]);
  const posedSkins = useMemo(() => new Float32Array(packet.header.bones.length * 12), [packet]);
  const matrix = useMemo(() => new Matrix4(), []);
  // The cloth model: one simulation and one clock per packet (a slider rewrites its values in
  // place); a new motion blends in from the current pose and speed.
  const motions = useMemo(() => clothMotions(packet), [packet]);
  const playback = useMemo(() => {
    const first = shown && motions.get(shown.name);
    if (!cloth || !first) return null;
    const p = new ClothPlayback(cloth, first, packet.header.bones.length);
    p.reset();
    return p;
    // eslint-disable-next-line react-hooks/exhaustive-deps -- a new clip is played on the same clock (below)
  }, [cloth, packet, motions]);
  // Paused, a new motion shows its first pose at once; playing, it blends in.
  useEffect(() => { const m = shown && motions.get(shown.name); if (playback && m) { playback.play(m, !playing); drawn.current = false; } }, [playback, motions, shown, playing]);
  useEffect(() => { cloth?.setTuning(tuning); });
  const {min, max} = scene.metadata.bounds;
  const center = new Vector3(...min).add(new Vector3(...max)).multiplyScalar(.5);
  const span = Math.max(new Vector3(...max).distanceTo(new Vector3(...min)), .01), cell = span * 3 / 30;
  useEffect(() => { time.current = 0; rig.reset(); drawn.current = false; }, [clip, rig]);
  useEffect(() => { drawn.current = false; }, [playback]);
  // Moving parts switched on or off: drawn again at once, also while paused, on the animated pose.
  const simulated = useRef(simulate);
  useEffect(() => { if (simulated.current !== simulate) { simulated.current = simulate; switchMovingParts(playback, rig, drawn); } }, [simulate, playback, rig]);
  useEffect(() => () => { character.meshes.forEach(m => m.geometry.dispose()); character.material.dispose(); character.skeleton.dispose(); }, [character]);
  useFrame((_, delta) => {
    if (!shown || (!playing && drawn.current)) return;
    drawn.current = true;
    if (cloth && playback) {
      const frame = playback.advance(delta, speed, playing);
      // The view stays with the character: the floor passes underneath; a jump shows its
      // height, a fall keeps the character in view (no floor).
      const offset: Vec3 = frame.offset;
      const out = simulate ? cloth.pose(frame.alpha, frame.skins, posedSkins) : frame.skins;
      const bones = packet.header.bones.length;
      for (let i = 0; i < bones; i++) {
        const o = i * 12;
        matrix.set(out[o], out[o + 1], out[o + 2], out[o + 3], out[o + 4], out[o + 5], out[o + 6], out[o + 7], out[o + 8], out[o + 9], out[o + 10], out[o + 11], 0, 0, 0, 1);
        character.bones[i].matrixWorld.copy(matrix);
      }
      if (posed) { posed.current.skins = out; posed.current.offset = offset; }
      if (group.current) group.current.position.z = offset[2];
      if (grid.current) { grid.current.visible = frame.floor; grid.current.position.x = center.x - (offset[0] % cell); grid.current.position.y = center.y - (offset[1] % cell); }
      return;
    }
    const dt = playing ? Math.min(delta, .1) * speed : 0;
    time.current += dt;
    const loop = time.current % (shown.frames / shown.fps);
    // A jump ends settled in the stand and starts again from the take-off (a stop from the
    // stand into the run, a fall from its start): that restart is a cut, not a motion, so
    // the parts start the loop afresh.
    if (['jump', 'stop', 'fall'].includes(shown.name) && loop < lastLoop.current) rig.reset();
    lastLoop.current = loop;
    sampleSkins(packet, shown, loop, skins);
    // A run keeps going forward (the floor passes under the character); a jump
    // rises and lands within each loop.
    const offset = travel(shown, shown.name === 'run' ? time.current : loop);
    const out = rig.step(skins, offset, dt, simulate);
    const bones = packet.header.bones.length;
    for (let i = 0; i < bones; i++) {
      const o = i * 12;
      matrix.set(out[o], out[o + 1], out[o + 2], out[o + 3], out[o + 4], out[o + 5], out[o + 6], out[o + 7], out[o + 8], out[o + 9], out[o + 10], out[o + 11], 0, 0, 0, 1);
      character.bones[i].matrixWorld.copy(matrix);
    }
    if (posed) { posed.current.skins = out; posed.current.offset = offset; }
    if (group.current) group.current.position.z = offset[2];
    if (grid.current) grid.current.position.x = center.x - (offset[0] % cell);
  });
  return <>
    <group ref={group}>{character.meshes.map((mesh, i) => <primitive key={i} object={mesh}/>)}</group>
    <gridHelper ref={grid} args={[span * 3, 30, view.grid[0], view.grid[1]]} position={[center.x, center.y, min[2]]} rotation={[Math.PI / 2, 0, 0]}/>
  </>;
}

/** The camera, framed for the shown clip (`rise`: how high it lifts the character); framed again when the clip or the view's size changes. */
function Camera({scene, rise}: {scene: PreviewScene; rise: number}) {
  const {camera, gl, invalidate, size} = useThree();
  useEffect(() => {
    const {min, max} = scene.metadata.bounds;
    // Framed with room above the rest pose for this clip's own rise and raised arms, so it never leaves the view.
    const frame = movementFrame(min as Vec3, max as Vec3, rise, camera instanceof PerspectiveCamera ? camera.fov : 35, size.width / Math.max(size.height, 1));
    const center = new Vector3(...frame.center);
    const radius = Math.max(new Vector3(...max).distanceTo(new Vector3(...min)) * .5, .01) * 1.15;
    camera.up.set(0, 0, 1);
    camera.position.copy(center).add(new Vector3(...MOVEMENT_FROM).normalize().multiplyScalar(frame.distance));
    if (camera instanceof PerspectiveCamera) { camera.near = radius / 1000; camera.far = radius * 100; camera.updateProjectionMatrix(); }
    const controls = new OrbitControls(camera, gl.domElement);
    controls.target.copy(center); controls.update(); invalidate();
    return () => controls.dispose();
  }, [scene, rise, camera, gl, invalidate, size.width, size.height]);
  return null;
}

/** The prepared character playing the hero's stand, run and jump clips, with its
 * moving parts swinging. The floor passes under a running character and a jump
 * shows its height, so the moving parts react as they would in game. */
/** `shading`/`onShading`/`shared`: the Solid / Textures choice and the textures shared with the still view. */
/** `toolbarSlot`/`footSlot`: elements of a surrounding view card that take the toolbar and the notes
 * (through a portal), so they read as the card's bar and footer. `labels`: labels on the moving parts,
 * following the moving pose (placed from the render loop, never through React state). */
/** `cloth`: the game's cloth model from the last Analyze (simulated in place of the simple swing);
 * `clothNote`: the quiet line saying why the simple swing is shown, with Analyze again (`onAnalyze`)
 * when that is the fix. */
export default function MovementViewport({scene, packet, nodes, tuning, project, shading = 'solid', onShading, shared, toolbarSlot, footSlot, labels: given, cloth = null, clothNote = null, onAnalyze, showLabels: heldLabels, onShowLabels, framed = false}: {/** The studio viewer frame (opt-in): the checks and the look in a Show column inside the view's right edge, the motions as dock tiles with Play and Speed at its foot, the notes in `footSlot`; `toolbarSlot` is then not used. Absent, the view is as before. */framed?: boolean; /** The labels' tick held by the caller (one choice for Still and Movement); absent, this view keeps its own. */showLabels?: boolean; onShowLabels?: (shown: boolean) => void; scene: PreviewScene; packet: MotionPacket; nodes: PreviewNode[]; tuning: Record<string, Tuning | undefined>; project?: Project; shading?: string; onShading?: (mode: string) => void; shared?: TextureState; toolbarSlot?: HTMLElement | null; footSlot?: HTMLElement | null; labels?: ModelLabelSet | null; cloth?: ClothPacket | null; clothNote?: {text: string; analyze: boolean} | null; onAnalyze?: () => void}) {
  const clips = packet.header.clips, stage = useViewStage(), view = useViewColors();
  // One cloth simulation per packet and skeleton; the sliders only rewrite its values.
  const clothRig = useMemo(() => {
    if (!cloth) return null;
    try { return ClothRig.create(cloth, packet.header, tuning); } catch { return 'frames' as const; }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- tuning reaches a running rig through setTuning
  }, [cloth, packet]);
  const simulation = clothRig instanceof ClothRig ? clothRig : null;
  const t = useT();
  const note = clothRig && !simulation ? {text: t('Moving parts swing by a simple approximation: the cloth data of the last Analyze does not fit this prepared model. Analyze again to see the game’s cloth simulation.'), analyze: true} : simulation ? null : clothNote;
  const [clip, setClip] = useState(clips.find(c => c.name === 'run')?.name ?? clips[0]?.name ?? '');
  const [playing, setPlaying] = useState(true), [speed, setSpeed] = useState(1), [simulate, setSimulate] = useState(true);
  // How high the shown clip lifts the character, from the offsets the view draws (the cloth preview's or the simple swing's).
  const rise = useMemo(() => { const shown = clips.find(c => c.name === clip); return shown ? clipRise(shown, simulation ? speedsOf(packet.header).speeds : null) : 0; }, [clips, clip, simulation, packet]);
  const textured = shading === 'textured' && Boolean(shared);
  const textures = textured && shared && Object.keys(shared.textures).length ? shared.textures : null;
  const materials = project?.materials, layers = project?.customization.face_layers;
  const face = useMemo(() => {
    const names = scene.metadata.meshes.map(mesh => mesh.material);
    return {hidden: new Set(project ? names.filter(name => hiddenFaceLayer(project, name)) : []), shown: new Set(project ? names.filter(name => shownFaceLayer(project, name)) : []), materials};
    // eslint-disable-next-line react-hooks/exhaustive-deps -- only the materials and face layer choices matter
  }, [scene, materials, layers]);
  const posed = useRef<Posed>({skins: null, offset: [0, 0, 0]});
  const boneIndex = useMemo(() => new Map(packet.header.bones.map((b, i) => [b.name, i])), [packet]);
  const layer = useLabelLayer();
  // Labels with a tick box of their own (`ModelLabelSet.toggle`) are drawn, with their legend, while it is ticked.
  const [ownLabels, setOwnLabels] = useState(true);
  const showLabels = heldLabels ?? ownLabels;
  const setShowLabels = (shown: boolean) => { if (heldLabels === undefined) setOwnLabels(shown); onShowLabels?.(shown); };
  const labels = given && (showLabels || !given.toggle) ? given : null;
  if (!clips.length) return <p className="hint">{t('This hero\'s files have no stand, run or jump clips to play.')}</p>;
  const shown = clips.find(c => c.name === clip);
  const ordered = [...clips].sort((a, b) => (ORDER.indexOf(a.name) + 1 || 99) - (ORDER.indexOf(b.name) + 1 || 99));
  // A label sits at the middle of its moving bones as they are drawn (rest pose until the first frame).
  const anchor = (id: string, out: Vector3) => {
    const bones = labels?.items.find(item => item.id === id)?.bones ?? [];
    const {skins, offset} = posed.current;
    let n = 0, sx = 0, sy = 0, sz = 0;
    for (const name of bones) {
      const i = boneIndex.get(name);
      if (i === undefined) continue;
      const [x, y, z] = packet.header.bones[i].position, o = i * 12;
      if (skins) { sx += skins[o] * x + skins[o + 1] * y + skins[o + 2] * z + skins[o + 3]; sy += skins[o + 4] * x + skins[o + 5] * y + skins[o + 6] * z + skins[o + 7]; sz += skins[o + 8] * x + skins[o + 9] * y + skins[o + 10] * z + skins[o + 11] + offset[2]; }
      else { sx += x; sy += y; sz += z; }
      n++;
    }
    if (!n) return false;
    out.set(sx / n, sy / n, sz / n);
    return true;
  };
  const inBar = Boolean(toolbarSlot);
  const group = inBar ? 'studio-view-group' : 'movement-group';
  const caption = (text: string) => inBar ? null : <span aria-hidden="true">{text}</span>;
  const toolbar = <div className={inBar ? 'studio-view-tools' : 'prep-weapon-view'} role="toolbar" aria-label={t('Movement')}>
    <span className={group} role="group" aria-label={t('Animation')}>{caption(t('Animation'))}{ordered.map(c => <button key={c.name} type="button" aria-pressed={clip === c.name} title={c.sources.join(' → ')} onClick={() => setClip(c.name)}>{LABELS[c.name] ? tc('motion', LABELS[c.name]) : c.name}</button>)}</span>
    <span className={group} role="group" aria-label={t('Play')}>{caption(t('Play'))}<button type="button" aria-pressed={playing} onClick={() => setPlaying(!playing)}>{playing ? t('Pause') : t('Play')}</button></span>
    <span className={group} role="group" aria-label={t('Speed')}>{caption(t('Speed'))}{SPEEDS.map(s => <button key={s} type="button" aria-pressed={speed === s} onClick={() => setSpeed(s)}>{s}×</button>)}</span>
    <span className={inBar ? 'studio-view-check' : 'movement-group'}><label className="checkbox"><input type="checkbox" checked={simulate} onChange={event => setSimulate(event.target.checked)}/>{t('Moving parts')}</label></span>
    {given?.toggle && <span className={inBar ? 'studio-view-check' : 'movement-group'}><label className="checkbox"><input type="checkbox" checked={showLabels} onChange={event => setShowLabels(event.target.checked)}/>{given.toggle}</label></span>}
    {onShading && inBar && <span className="studio-view-label studio-view-push" aria-hidden="true">{t('Look')}</span>}
    {onShading && <span className={group} role="group" aria-label={t('Look')}>{caption(t('Look'))}<button type="button" aria-pressed={!textured} onClick={() => onShading('solid')}>{t('Solid')}</button><button type="button" aria-pressed={textured} onClick={() => onShading('textured')}>{t('Textures')}</button></span>}
  </div>;
  const notes = <>
    {textured && shared?.status === 'loading' && <p className="hint" role="status">{t('Loading textures…')}</p>}
    {textured && shared?.status !== 'loading' && shared?.message && <TextureNote message={shared.message} failures={shared.failures}/>}
    {simulation
      ? <p className="hint">{sentences([textured ? t('Colours from your assigned base-color images; the game’s lighting and shaders differ.') : '', tp(simulation.model.count - simulation.model.staticNodes, {other: 'The game’s cloth model from your last Analyze ({count} moving points) moves with your Fine-tune values (changes show right away).'}), shown ? motionNote(shown, packet) : '', t('An estimate of the game’s cloth from the same data: check the result in game.')])}</p>
      : <p className="hint">{sentences([textured ? t('Colours from your assigned base-color images; the game’s lighting and shaders differ.') : '', nodes.length ? tp(nodes.length, {other: '{count} moving bones swing with your Fine-tune values (changes show right away).'}) : t('Analyze on Build & install to swing the moving parts here.'), shown?.name === 'run' ? t('Running at about hero speed, the floor passing underneath; an approximation of the game\'s cloth: check the result in game.') : shown?.name === 'jump' ? t('A jump of about 1.4 m, landing into the stand; an approximation of the game\'s cloth: check the result in game.') : shown && shown.name !== 'idle' ? t('Played in place; an approximation of the game\'s cloth: check the result in game.') : t('An approximation of the game\'s cloth: check the result in game.')])}</p>}
    {packet.header.own_arms_at_rest && <p className="hint movement-own-arms-note" role="note">{t('Your model’s own arms are shown at rest here: how they follow the hero’s hands could not be read. Prepare the model again to see them move.')}</p>}
    {note && <p className="hint movement-cloth-note" role="note">{note.text}{note.analyze && onAnalyze && <> <button type="button" className="compact" onClick={onAnalyze}>{t('Analyze again')}</button></>}</p>}
  </>;
  const canvas = <div className="movement-canvas" {...stage}>
    <Canvas frameloop="always" camera={{fov: 35}} dpr={[1, 1.5]}>
      <hemisphereLight args={['#f4f7f9', view.ground, 1.4]}/>
      <directionalLight position={[60, -40, 120]} intensity={1.8}/>
      <directionalLight position={[-60, 50, 40]} intensity={.5}/>
      <Camera scene={scene} rise={rise}/>
      <Player scene={scene} packet={packet} nodes={nodes} tuning={tuning} clip={clip} playing={playing} speed={speed} simulate={simulate} textures={textures} face={face} posed={posed} cloth={simulation}/>
      {labels && <ModelLabelTracker layer={layer} ids={labels.items.map(item => item.id)} anchor={anchor}/>}
    </Canvas>
    {labels && <ModelLabels layer={layer} set={labels}/>}
  </div>;
  // The viewer frame of the studio design (opt-in, `framed`): what is drawn and the look in a Show
  // column inside the view's right edge, the motions as tiles in a dock at its foot with Play and
  // Speed beside them; the notes go to the card's footer as above.
  if (framed) {
    const show = <ViewerShow label={t('Show')}>
      <Check label={t('Moving parts')} value={simulate} onChange={setSimulate} disabled={false}/>
      {given?.toggle && <Check label={given.toggle} value={showLabels} onChange={setShowLabels} disabled={false}/>}
      {onShading && <><span className="studio-viewer-label view-framed-sub" aria-hidden="true">{t('Look')}</span>
        <span className="view-framed-choice" role="group" aria-label={t('Look')}><button type="button" aria-pressed={!textured} onClick={() => onShading('solid')}>{t('Solid')}</button><button type="button" aria-pressed={textured} onClick={() => onShading('textured')}>{t('Textures')}</button></span></>}
    </ViewerShow>;
    const play = <DockCard title={t('Play')}>
      <button type="button" aria-pressed={playing} onClick={() => setPlaying(!playing)}>{playing ? t('Pause') : t('Play')}</button>
      <span className="studio-viewer-label view-framed-sub" aria-hidden="true">{t('Speed')}</span>
      <span className="view-framed-choice" role="group" aria-label={t('Speed')}>{SPEEDS.map(s => <button key={s} type="button" aria-pressed={speed === s} onClick={() => setSpeed(s)}>{s}×</button>)}</span>
    </DockCard>;
    // A clip's source names are its tile's tooltip, not a line of the dock.
    const dock = <ViewerDock title={t('Movement')} aside={play}>
      <DockTiles label={t('Animation')} value={clip} onChange={setClip} tiles={ordered.map(c => ({id: c.name, label: LABELS[c.name] ? tc('motion', LABELS[c.name]) : c.name, title: c.sources.join(' → '), icon: <MotionIcon name={c.name}/>}))}/>
    </ViewerDock>;
    return <PreviewBoundary><div className="movement-preview view-framed">
      <StudioViewer show={show} dock={dock}>{canvas}</StudioViewer>
      {footSlot ? createPortal(notes, footSlot) : notes}
    </div></PreviewBoundary>;
  }
  return <PreviewBoundary><div className="movement-preview">
    {toolbarSlot ? createPortal(toolbar, toolbarSlot) : toolbar}
    <div className="movement-canvas" {...stage}>
      <Canvas frameloop="always" camera={{fov: 35}} dpr={[1, 1.5]}>
        <hemisphereLight args={['#f4f7f9', view.ground, 1.4]}/>
        <directionalLight position={[60, -40, 120]} intensity={1.8}/>
        <directionalLight position={[-60, 50, 40]} intensity={.5}/>
        <Camera scene={scene} rise={rise}/>
        <Player scene={scene} packet={packet} nodes={nodes} tuning={tuning} clip={clip} playing={playing} speed={speed} simulate={simulate} textures={textures} face={face} posed={posed} cloth={simulation}/>
        {labels && <ModelLabelTracker layer={layer} ids={labels.items.map(item => item.id)} anchor={anchor}/>}
      </Canvas>
      {labels && <ModelLabels layer={layer} set={labels}/>}
    </div>
    {footSlot ? createPortal(notes, footSlot) : notes}
  </div></PreviewBoundary>;
}

/** A small drawing for a motion's dock tile: a standing figure, with a mark for where it goes. */
function MotionIcon({name}: {name: string}) {
  const mark: Record<string, string> = {run: 'M19 12h5m-2-2 2 2-2 2', back: 'M9 12H4m2-2-2 2 2 2', left: 'M9 12H4m2-2-2 2 2 2', right: 'M19 12h5m-2-2 2 2-2 2', stop: 'M20 9v6', jump: 'M22 10V3m-2 2 2-2 2 2', fall: 'M22 3v7m-2-2 2 2 2-2'};
  const legs = name === 'run' || name === 'back' ? 'M14 16l-3 6m3-6 4 5' : name === 'jump' ? 'M14 16l-3 4m3-4 3 4' : 'M14 16l-2 7m2-7 2 7';
  return <svg width="28" height="28" viewBox="0 0 28 28" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <circle cx="14" cy="6" r="2.4"/><path d={`M14 8.5v7.5m-4-5 4-1 4 1${name === 'jump' || name === 'fall' ? 'm-8 0-1-3m9 3 1-3' : ''}`}/><path d={legs}/>{mark[name] && <path d={mark[name]}/>}
  </svg>;
}
