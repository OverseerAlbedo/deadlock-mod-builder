/** The Colors page's 3D view: the character with each material's (recolored) base color and
 * its tint as the material color. Click a part to choose its material; while a color is being
 * picked, a click reads the texture coordinates of the small area under it on the clicked part
 * instead (through a layer of another material just in front of the selected one: colorSample.ts). Pointing at a part reports its
 * material (the list marks the row); while a color can be picked it also reports the spot under
 * the pointer as a pick (`point`): from one ray per frame while the pointer moves and, once it
 * rests, read exactly as a click reads it. A highlighted material, or the pixels a color range
 * selects, pulses in a bright color while the rest dims a little (a `soft` highlight is steady
 * and dims less: what the pointer is on): written into the materials from the render loop
 * (`useFrame`), never through React state per frame. Loaded on demand. */
import { Component, useEffect, useMemo, useRef, type ReactNode } from "react";
import { Canvas, useFrame, useThree, type ThreeEvent } from "@react-three/fiber";
import { useViewColors, useViewStage } from "../theme/ViewBackdrop";
import { BufferAttribute, BufferGeometry, Color, DataTexture, DoubleSide, PerspectiveCamera, Raycaster, SRGBColorSpace, Vector2, Vector3, type Mesh, type MeshStandardMaterial, type Texture } from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { floatBuffer, indexBuffer, type PreviewScene } from "../preview/packet";
import type { Rgb } from "./colorAdapter";
import { DIM, dimLevel, FADE_IN, fadeOut, glowLevel, POINT_DIM, pointLevel, prefersReducedMotion, pulsing, STEADY } from "./colorGlow";
import { choosePick, samplesAround, SHELL_DEPTH_SHARE, type Cast } from "./colorSample";
import { REST_MS } from "./colorHover";
import { T } from "../i18n/T";
// i18n-area: colors

/** `x`, `y`: where the click was in the view (px); `w`, `h`: the view's size. `samples`: the
 * texture coordinates of the small area around the click on the same part (the click's own
 * first); `behind`: the selected material was picked through a layer of another one in front. */
export interface ScenePick { id: string; mesh: number; u: number; v: number; x: number; y: number; w: number; h?: number; samples?: { u: number; v: number }[]; behind?: boolean }
/** The spot under the pointer while a color can be picked, as the pick a click there would be.
 * Without `samples` it was read from one ray (the pointer is moving); with them, as a click
 * reads it (the pointer rests). */
export type ScenePoint = ScenePick;
/** What lights up: a whole material, or what one color range selects in it (`selection`).
 * `soft`: steady and dimming the rest less (what the pointer is on, before a click). `key`: a
 * highlight that comes back with the same key after a soft one does not pulse again. `steady`:
 * the level it keeps after its pulses (the usual one when absent); a change is eased. */
export interface Highlight { kind: "material" | "selection"; id: string; color: Rgb; soft?: boolean; key?: string; steady?: number }
export interface ColorSceneProps {
  scene: PreviewScene;
  /** The material id each mesh shows (null: not one of the page's materials). */
  materialOf: (index: number) => string | null;
  textures: Record<string, Texture>;
  /** Each material's tint (the material color); white when absent. */
  colors: Record<string, Rgb>;
  /** Meshes not drawn (and not clickable). */
  hidden: Set<number>;
  selected: string | null;
  select: (id: string) => void;
  picking: boolean;
  pick: (hit: ScenePick) => void;
  /** The material under the pointer (null when it leaves the character). */
  hover?: (id: string | null) => void;
  /** While a color can be picked: the spot under the pointer (null: off the character, or the
   * view is being turned). */
  point?: (spot: ScenePoint | null) => void;
  highlight?: Highlight | null;
  /** The selection map (what the range selects) for a `selection` highlight. */
  selection?: Texture;
  /** Bumped by Reset view. */
  reset: number;
  /** What the camera frames instead of the scene's own bounds (the parts shown at first), for
   * example with weapon parts drawn that lie outside them; framed again when it changes. */
  frame?: PreviewScene["metadata"]["bounds"];
  /** Bumped whenever a texture was redrawn. */
  version: number;
}

function Controls({ scene, reset, frame }: { scene: PreviewScene; reset: number; frame?: PreviewScene["metadata"]["bounds"] }) {
  const { camera, gl, invalidate, size } = useThree();
  const bounds = frame ?? scene.metadata.bounds;
  const aspect = size.width / Math.max(1, size.height);
  useEffect(() => {
    const center = new Vector3(...bounds.min).add(new Vector3(...bounds.max)).multiplyScalar(0.5);
    const radius = Math.max(new Vector3(...bounds.max).distanceTo(new Vector3(...bounds.min)) * 0.5, 0.01);
    camera.up.set(0, 0, 1);
    // Facing the character from the front (game models face +X), a little from the side and
    // above, far enough for the whole height (and width, in a narrow view) to fit.
    const height = bounds.max[2] - bounds.min[2], width = Math.max(bounds.max[0] - bounds.min[0], bounds.max[1] - bounds.min[1]);
    const fov = camera instanceof PerspectiveCamera ? camera.fov : 35;
    const distance = Math.max(radius * 0.5, (Math.max(height, width / Math.max(aspect, 0.2)) / 2 / Math.tan((fov * Math.PI) / 360)) * 1.12 + width / 2);
    camera.position.copy(center).add(new Vector3(2.3, -0.7, 0.3).normalize().multiplyScalar(distance));
    if (camera instanceof PerspectiveCamera) { camera.near = Math.max(radius / 10000, 0.00001); camera.far = radius * 1000; camera.updateProjectionMatrix(); }
    const controls = new OrbitControls(camera, gl.domElement);
    controls.target.copy(center);
    controls.enableDamping = false;
    controls.minDistance = radius * 0.05;
    controls.maxDistance = radius * 20;
    const redraw = () => invalidate();
    controls.addEventListener("change", redraw);
    controls.update();
    invalidate();
    return () => { controls.removeEventListener("change", redraw); controls.dispose(); };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- framed again on Reset view, not on every resize
  }, [camera, gl, invalidate, bounds, reset]);
  return null;
}

const tintColor = (rgb: Rgb | undefined) => new Color().setRGB(...(rgb ?? [1, 1, 1]), SRGBColorSpace);
const now = () => performance.now() / 1000;
/** Seconds since the glow started: real time, or (development builds only) a fixed moment a
 * layout harness sets (`__dmbGlowAt`) to capture the pulse at its peak. */
const since = (start: number) => {
  const fixed = import.meta.env.DEV ? (globalThis as { __dmbGlowAt?: number }).__dmbGlowAt : undefined;
  return typeof fixed === "number" ? fixed : now() - start;
};
/** How strongly the glow color is added: a whole material, and the (thinner) selection. */
const GAIN = { material: 0.55, selection: 2.2 };
/** How far a lit material's own color turns toward the glow color at full level (white parts
 * would not show an added glow). */
const TOWARD = 0.65;

function Model({ scene, materialOf, textures, colors, hidden, selected, select, picking, pick, hover, point, highlight, selection, version }: ColorSceneProps) {
  const { invalidate, gl, camera } = useThree();
  const geometries = useMemo(() => scene.metadata.meshes.map((mesh) => {
    const geometry = new BufferGeometry();
    geometry.setAttribute("position", new BufferAttribute(floatBuffer(scene, mesh.positions), 3));
    geometry.setAttribute("normal", new BufferAttribute(floatBuffer(scene, mesh.normals), 3));
    if (mesh.uvs) geometry.setAttribute("uv", new BufferAttribute(floatBuffer(scene, mesh.uvs), 2));
    geometry.setIndex(new BufferAttribute(indexBuffer(scene, mesh.indices), 1));
    geometry.computeBoundingSphere();
    return geometry;
  }), [scene]);
  useEffect(() => () => geometries.forEach((geometry) => geometry.dispose()), [geometries]);
  // Every material keeps an emissive map bound (white, or the selection map), so lighting a
  // part never switches shaders.
  const white = useMemo(() => { const t = new DataTexture(new Uint8Array([255, 255, 255, 255]), 1, 1); t.needsUpdate = true; return t; }, []);
  useEffect(() => () => white.dispose(), [white]);
  useEffect(() => { invalidate(); }, [version, textures, colors, hidden, invalidate]);

  // The glow: what is lit, since when, and what fades out after it was let go.
  const materials = useRef<(MeshStandardMaterial | null)[]>([]);
  const latest = useRef({ colors, selection, materialOf, selected });
  latest.current = { colors, selection, materialOf, selected };
  const reduced = useMemo(prefersReducedMotion, []);
  const glow = useRef<{ lit: Highlight | null; since: number; fading: Highlight | null; fadingSince: number; fadeFrom: number; fadeDim: number; level: number; dim: number; steady: number; pulsed: { key: string; since: number } | null }>({ lit: null, since: 0, fading: null, fadingSince: 0, fadeFrom: 0, fadeDim: 0, level: 0, dim: 0, steady: STEADY, pulsed: null });
  const keyOf = (lit: Highlight | null | undefined) => (lit ? `${lit.kind}:${lit.id}:${lit.soft ? "soft" : ""}:${lit.key ?? ""}` : "");
  const litKey = keyOf(highlight);
  useEffect(() => {
    const state = glow.current;
    const key = keyOf(state.lit);
    if (key === litKey) { if (highlight) state.lit = highlight; }
    else {
      if (state.lit) { state.fading = state.lit; state.fadingSince = now(); state.fadeFrom = state.level; state.fadeDim = state.dim; }
      // A highlight with a key that gives way to a soft one and then comes back keeps its time:
      // it does not pulse again each time the pointer crosses the character.
      if (state.lit && !state.lit.soft && state.lit.key && highlight?.soft) state.pulsed = { key, since: state.since };
      const back = highlight && !highlight.soft && state.lit?.soft && state.pulsed?.key === litKey ? state.pulsed.since : null;
      if (!highlight?.soft) state.pulsed = null;
      state.lit = highlight ?? null;
      state.since = back ?? now();
      state.steady = highlight?.steady ?? STEADY;
    }
    invalidate();
    // eslint-disable-next-line react-hooks/exhaustive-deps -- keyed by what is lit; its color is read live
  }, [litKey, highlight?.color.join(), highlight?.steady, invalidate]);
  // Pointing at a part: one raycast per animation frame while the pointer moves (not one per
  // pointer event, and none while a button is held to turn the view). While a color can be
  // picked the spot is reported too, and read again as a click reads it once the pointer rests.
  const meshes = useRef<(Mesh | null)[]>([]);
  const hoverRef = useRef(hover);
  hoverRef.current = hover;
  const pointRef = useRef(point);
  pointRef.current = point;
  const readRef = useRef(readAt);
  readRef.current = readAt;
  // Where the button went down, as exactly as the pointer reports it (a click reports whole pixels).
  const pressedAt = useRef<{ x: number; y: number } | null>(null);
  const watching = Boolean(hover) || Boolean(point);
  useEffect(() => {
    if (!watching) return;
    const element = gl.domElement;
    let frame = 0, rest: ReturnType<typeof setTimeout> | undefined, last: PointerEvent | null = null, current: string | null = null;
    let pointed = false, pressed: { x: number; y: number } | null = null;
    const report = (resting: boolean) => {
      if (!last) return;
      const started = performance.now();
      const spots = Boolean(pointRef.current);
      const read = readRef.current(last.clientX, last.clientY, resting && spots);
      // The row marked is the material a click would act on: the nearest part, or (while a color
      // can be picked) the selected material just behind a layer in front of it.
      const id = read ? latest.current.materialOf(spots ? read.hit.mesh : read.first.mesh) : null;
      // Development builds only, read by a layout harness: the time one pointing raycast takes.
      if (import.meta.env.DEV && !resting) (globalThis as { __dmbHoverMs?: number[] }).__dmbHoverMs?.push(performance.now() - started);
      if (id !== current) { current = id; hoverRef.current?.(id); }
      if (!spots) return;
      pointed = Boolean(read && id);
      pointRef.current!(read && id ? { id, mesh: read.hit.mesh, u: read.hit.u, v: read.hit.v, x: read.x, y: read.y, w: read.w, h: read.h, behind: read.behind, ...(read.samples ? { samples: read.samples } : {}) } : null);
    };
    const run = () => {
      frame = 0;
      clearTimeout(rest);
      report(false);
      if (last && pointRef.current) rest = setTimeout(() => report(true), REST_MS);
    };
    const move = (event: PointerEvent) => {
      if (event.buttons) {
        // Turning the view (a press that moved further than a click may): nothing is pointed at meanwhile.
        if (pointed && pressed && Math.hypot(event.clientX - pressed.x, event.clientY - pressed.y) > 5) { pointed = false; clearTimeout(rest); pointRef.current?.(null); }
        return;
      }
      last = event;
      if (!frame) frame = requestAnimationFrame(run);
    };
    const down = (event: PointerEvent) => { pressed = { x: event.clientX, y: event.clientY }; pressedAt.current = pressed; clearTimeout(rest); };
    // The wheel moves the character under a resting pointer.
    const wheel = () => { if (last && !frame) frame = requestAnimationFrame(run); };
    const leave = () => {
      last = null;
      clearTimeout(rest);
      if (current !== null) { current = null; hoverRef.current?.(null); }
      if (pointed) { pointed = false; pointRef.current?.(null); }
    };
    element.addEventListener("pointermove", move);
    element.addEventListener("pointerdown", down);
    element.addEventListener("pointerleave", leave);
    element.addEventListener("wheel", wheel, { passive: true });
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(rest);
      element.removeEventListener("pointermove", move);
      element.removeEventListener("pointerdown", down);
      element.removeEventListener("pointerleave", leave);
      element.removeEventListener("wheel", wheel);
    };
  }, [gl, camera, watching]);
  const caster = useMemo(() => ({ ray: new Raycaster(), point: new Vector2() }), []);
  const scratch = useMemo(() => new Color(), []);
  useFrame(() => {
    const state = glow.current;
    const t = now();
    const { colors: tints, selection: map, materialOf: of } = latest.current;
    const on = state.lit ? since(state.since) : 0;
    const off = state.fading ? fadeOut(t - state.fadingSince) : 0;
    if (state.fading && off <= 0) state.fading = null;
    const soft = Boolean(state.lit?.soft);
    // The level kept after the pulses moves toward what the highlight asks for now.
    const steady = state.lit?.steady ?? STEADY;
    state.steady = Math.abs(steady - state.steady) < 0.004 ? steady : state.steady + (steady - state.steady) * 0.2;
    const level = state.lit ? (soft ? pointLevel(on) : glowLevel(on, reduced, state.steady)) : 0;
    // The rest darkens as far as the light is kept (not at all for a light that goes after its
    // pulses), and what fades out lets go of the darkening it had.
    const dim = Math.max(state.lit ? (soft ? POINT_DIM : DIM * Math.min(1, state.steady / STEADY)) * dimLevel(on) : 0, state.fadeDim * off);
    state.level = level;
    state.dim = dim;
    const shown = state.lit ?? state.fading;
    const strength = state.lit ? level : off * state.fadeFrom;
    materials.current.forEach((material, index) => {
      if (!material) return;
      const id = of(index);
      const lit = Boolean(shown && id === shown.id);
      const tint: Rgb = (id && tints[id]) || [1, 1, 1];
      material.color.setRGB(tint[0], tint[1], tint[2], SRGBColorSpace);
      if (!lit || shown!.kind === "selection") material.color.multiplyScalar(1 - dim);
      else material.color.lerp(scratch.setRGB(...shown!.color, SRGBColorSpace), TOWARD * strength);
      const wanted = lit && shown!.kind === "selection" && map ? map : white;
      if (material.emissiveMap !== wanted) material.emissiveMap = wanted;
      if (lit && (shown!.kind === "material" || map)) {
        material.emissive.copy(scratch.setRGB(...shown!.color, SRGBColorSpace));
        material.emissiveIntensity = strength * GAIN[shown!.kind];
      } else {
        material.emissiveIntensity = 0;
      }
    });
    if ((state.lit && (soft ? on < FADE_IN : pulsing(on, reduced) || state.steady !== steady)) || state.fading) invalidate();
  });

  const min = scene.metadata.bounds.min, max = scene.metadata.bounds.max;
  const span = Math.max(new Vector3(...max).distanceTo(new Vector3(...min)), 0.01);
  const center = new Vector3(...min).add(new Vector3(...max)).multiplyScalar(0.5);
  const grid = useViewColors().grid;
  function click(event: ThreeEvent<MouseEvent>, index: number) {
    // A drag that orbits the camera is not a click.
    if (event.delta > 5) return;
    event.stopPropagation();
    const id = materialOf(index);
    const view = event.nativeEvent.target as HTMLElement | null;
    const where = { x: event.nativeEvent.offsetX, y: event.nativeEvent.offsetY, w: view?.clientWidth ?? 0, h: view?.clientHeight ?? 0 };
    if (picking) {
      // Read the click as it is seen: the selected material through a layer in front of it, and
      // the small area around the click on that same part (rays at click time only).
      // A click that did not move is read where the pointer was, to the fraction of a pixel, so
      // it picks exactly what was lit there.
      const at = { x: event.nativeEvent.clientX, y: event.nativeEvent.clientY }, down = pressedAt.current;
      const exact = down && Math.abs(down.x - at.x) < 1 && Math.abs(down.y - at.y) < 1 ? down : at;
      const read = readAt(exact.x, exact.y, true);
      if (read) {
        const pickedId = materialOf(read.hit.mesh);
        if (pickedId) pick({ id: pickedId, mesh: read.hit.mesh, u: read.hit.u, v: read.hit.v, ...where, samples: read.samples, behind: read.behind });
        return;
      }
      if (id && event.uv) pick({ id, mesh: index, u: event.uv.x, v: event.uv.y, ...where });
      return;
    }
    if (id) select(id);
  }
  /** What a pick at this point of the window reads: the surface it uses (the selected material
   * through a layer in front of it), the nearest surface, where the point is in the view and,
   * with `around`, the texture coordinates of the small area around it on the same part. */
  function readAt(clientX: number, clientY: number, around: boolean) {
    const box = gl.domElement.getBoundingClientRect();
    if (!box.width || !box.height) return null;
    const shown = meshes.current.filter((mesh): mesh is Mesh => Boolean(mesh));
    const { ray, point: at } = caster;
    const cast: Cast = (dx, dy) => {
      at.set(((clientX + dx - box.left) / box.width) * 2 - 1, -((clientY + dy - box.top) / box.height) * 2 + 1);
      ray.setFromCamera(at, camera);
      return ray.intersectObjects(shown, false).flatMap((hit) => {
        const mesh = meshes.current.indexOf(hit.object as Mesh);
        return mesh >= 0 ? [{ mesh, distance: hit.distance, u: hit.uv?.x ?? 0, v: hit.uv?.y ?? 0 }] : [];
      });
    };
    const depth = SHELL_DEPTH_SHARE * Math.max(max[2] - min[2], 0.01);
    const hits = cast(0, 0);
    const chosen = choosePick(hits, latest.current.materialOf, latest.current.selected, depth);
    if (!chosen) return null;
    return { ...chosen, first: hits[0], x: clientX - box.left, y: clientY - box.top, w: box.width, h: box.height, samples: around ? samplesAround(cast, chosen.hit, chosen.behind, depth) : undefined };
  }
  return (
    <>
      <ambientLight intensity={0.75} />
      <directionalLight position={[center.x + span * 0.4, center.y - span, center.z + span]} intensity={2} />
      <directionalLight position={[center.x - span, center.y + span, center.z + span * 0.5]} intensity={0.6} />
      <group>
        {geometries.map((geometry, index) => {
          if (hidden.has(index)) return null;
          const id = materialOf(index);
          const map = id ? textures[id] : undefined;
          return (
            <mesh key={index} ref={(mesh: Mesh | null) => { meshes.current[index] = mesh; }} geometry={geometry} onClick={(event) => click(event, index)}>
              <meshStandardMaterial
                key={map ? map.uuid : "plain"}
                ref={(material: MeshStandardMaterial | null) => { materials.current[index] = material; }}
                map={map ?? null}
                emissiveMap={white}
                emissiveIntensity={0}
                color={tintColor(id ? colors[id] : undefined)}
                roughness={0.75}
                metalness={0}
                side={DoubleSide}
              />
            </mesh>
          );
        })}
      </group>
      <gridHelper args={[span * 1.4, 14, grid[0], grid[1]]} position={[center.x, center.y, min[2]]} rotation={[Math.PI / 2, 0, 0]} />
    </>
  );
}
class SceneBoundary extends Component<{ children: ReactNode; fallback: (message: string) => ReactNode }, { message: string | null }> {
  state: { message: string | null } = { message: null };
  static getDerivedStateFromError(error: Error) { return { message: error.message }; }
  render() { return this.state.message ? this.props.fallback(this.state.message) : this.props.children; }
}
export default function ColorScene(props: ColorSceneProps) {
  const stage = useViewStage();
  return (
    <div className="view-stage" {...stage}><SceneBoundary fallback={(message) => <div className="color-stage-message" role="alert"><strong><T text="The 3D view could not render" /></strong><p>{message}</p></div>}>
      <Canvas
        className={props.picking ? "picking" : ""}
        frameloop="demand"
        dpr={[1, 1.5]}
        gl={{ antialias: true, alpha: true }}
        camera={{ position: [2, -4, 2], up: [0, 0, 1], fov: 35 }}
        fallback={<div className="color-stage-message"><T text="A WebGL 2 capable graphics driver is required for the 3D view." /></div>}
      >
        <Model {...props} />
        <Controls scene={props.scene} reset={props.reset} frame={props.frame} />
      </Canvas>
    </SceneBoundary></div>
  );
}
