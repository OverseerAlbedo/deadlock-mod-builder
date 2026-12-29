/** Extras → Colors: the material list (left), the character in 3D or the flat texture (middle)
 * and the editor with its three tabs (right), under a top bar with the mode, the counts, Undo, Redo
 * and Reset all colors. Without a replacement model it recolors the game hero's own materials
 * (Hero colors); with one it edits the replacement's materials (the Surface changes rows of the
 * Appearance page). Both through one `ColorAdapter` (colorAdapter.ts). Undo and Redo are the
 * app's project history (history/useProjectHistory.tsx): a drag is one step there.
 * Pointing at a material in the list makes it pulse on the character; pointing at a part of the
 * character marks its row. With the Recolor parts tab open the character is ready: pointing at
 * a color lights what a click there would recolor (colorHover.ts), a click picks it (on another
 * material too, which then becomes the chosen one) and the editor asks for the new color
 * (colorPick.ts). */
import { lazy, Suspense, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import type { HeroColorRange, HeroMaterial, Project } from "../models";
import type { ComponentCatalog, HeroMaterialEntry } from "../components/AssetCatalog";
import { changeCustomization } from "../components/customization";
import { floatBuffer, indexBuffer } from "../preview/packet";
import { ExtraIcon } from "./Icons";
import { colorSwitches, withDefaults } from "./heroColorRanges";
import { MaterialParts, type PartMesh } from "./colorParts";
import { colorAdapter, RANGE_LIMIT, savedHeroColors, type ColorEdit, type ColorKey, type ColorMaterial, type Rgb } from "./colorAdapter";
import { ColorMaterialList, type ListFilter, type WeaponMaterials } from "./ColorMaterialList";
import { ColorEditor, firstStep, stepUsable, type PickState, type StepNumber } from "./ColorEditor";
import { ColorTextureView, type TexturePick, type TexturePoint } from "./ColorTextureView";
import { HeroImageLoader, useColorTextures, useFileImages, usePixels, type ImageState, type Pixels } from "./colorImages";
import { flatImage, recipeColor, recipeFor, uvAverage, uvPixel, zeroUvs } from "./colorPixels";
import { shownReason } from "../components/Notifications";
import { OpenSettings } from "../components/OpenSettings";
import { forgetScene, GUN_AWAY_REASON, heroSceneKey, loadHeroScene, loadReplacementScene, replacementSceneKey, useScene, type HeroSceneMesh } from "./colorScenes";
import type { Highlight, ScenePick, ScenePoint } from "./ColorScene";
import { candidateFor, covers, sameCandidate, stays, type HoverCandidate } from "./colorHover";
import { huelessPick, pickRange, shownColorName, type Bytes } from "./colorPick";
import { cachedCoverage, percentText, selectionKey, useCoverages } from "./colorCoverage";
import { glowColorFor } from "./colorGlow";
import { rangeColors } from "./ColorRangeCard";
import { cssColor, rememberColor, sameColor } from "./colorMath";
import { useConfirmBox } from "./confirmBox";
import { useHistory } from "../history/useProjectHistory";
import { m, t, tc, tp, useLanguage, useT } from "../i18n";
import { showHiddenReason } from "./viewOnlyReasons";
import { STEP_NAMES } from "../preparation/pageNames";
import { nameList } from "../build/words";
import "./colors.css";
import { followingHeight, useRoomToBar } from "./roomToBar";
import { ViewLookButton } from "../theme/ViewBackdrop";
// i18n-area: colors

export { heroColorItems, type HeroColorItem } from "./colorAdapter";
export { activeRanges, coverPixel } from "./colorPixels";
const ColorScene = lazy(() => import("./ColorScene"));

/** Approximates the build: the tint multiplies the base color; saturation and
 * brightness scale the material's own albedo adjustment. */
export function heroColorFilter(entry: HeroMaterialEntry, row?: HeroMaterial) {
  const albedo = entry.albedo ?? [1, 1, 1];
  return `saturate(${albedo[1] * (row?.saturation ?? 1)}) brightness(${albedo[2] * (row?.brightness ?? 1)})`;
}
const fold = (value: string) => value.toLowerCase();
const NO_IMAGE: ImageState = { url: "", loading: false, error: "", media: null };
/** A material's typical color: the mean of a sample of its pixels. */
function averageColor(pixels: Pixels | undefined): Rgb | null {
  if (!pixels) return null;
  const data = pixels.small.data;
  let r = 0, g = 0, b = 0, n = 0;
  const stride = Math.max(4, Math.floor(data.length / 4 / 4096) * 4);
  for (let i = 0; i < data.length; i += stride) { if (data[i + 3] < 8) continue; r += data[i]; g += data[i + 1]; b += data[i + 2]; n++; }
  return n ? [r / n / 255, g / n / 255, b / n / 255] : null;
}
const multiply = (a: Rgb, b: Rgb): Rgb => [a[0] * b[0], a[1] * b[1], a[2] * b[2]];
/** The spot saved for a range for one part: its texture coordinates to six decimals (far below
 * `colorParts.SPOT_REACH`, so the saved spot is on the same part). */
const partSpot = ({ u, v }: { u: number; v: number }) => ({ u: Math.round(u * 1e6) / 1e6, v: Math.round(v * 1e6) / 1e6 });
const toBytes = (color: Rgb): Bytes => color.map((v) => Math.round(Math.min(1, Math.max(0, v)) * 255)) as Bytes;
const fromBytes = (bytes: Bytes): Rgb => [bytes[0] / 255, bytes[1] / 255, bytes[2] / 255];

/** The reason shown for a hidden part when the scene gives none (English; shown in the language shown). */
const NOT_SHOWN = m("Not shown in game by default");
const shownHidden = (reason: string) => (reason === NOT_SHOWN ? t(NOT_SHOWN) : showHiddenReason(reason));
/** A line under the view, kept as what it says (built in the language shown when drawn). */
type Notice = { kind: "other"; part: string | null; material: string } | { kind: "no-uvs" } | { kind: "loading" } | null;
/** Why a material's colors cannot be picked now ("" when they can): no color ranges for it (or
 * it cannot be edited), it already holds every range it may, or its image is one flat color. */
type PickBlock = "" | "unavailable" | "full" | "flat";
/** What the pointer is on while a color can be picked: a color a click would recolor (and what
 * the click does), or a material whose colors a click cannot pick. */
type Hover =
  | { kind: "color"; candidate: HoverCandidate }
  | { kind: "plain"; id: string; why: Exclude<PickBlock, ""> | "other" | "own-full" };
const sameHover = (a: Hover | null, b: Hover | null) =>
  a === b || Boolean(a && b && (a.kind === "color" ? b.kind === "color" && sameCandidate(a.candidate, b.candidate) : b.kind === "plain" && a.id === b.id && a.why === b.why));
type Tab = "character" | "texture";
type View = "original" | "yours";
/** The line under the view while the Weapon filter draws weapon parts the view hides at first. */
export const weaponShownNote = (count: number) =>
  tp(count, { one: "Weapon: {count} part the game places by animation is shown where the model keeps it.", other: "Weapon: {count} parts the game places by animation are shown where the model keeps them." });

/** A page-side identity for each color range of one material (the saved ranges have none), so a
 * range card and an open pick stay with their own range when another one is removed, or when Undo
 * and Redo change the list. In order: the identity this range object already had; else, while the
 * list keeps its length (a range edited in place makes a new object), the identity at its place;
 * else a new one. It errs towards forgetting (a new identity), never towards another range. */
export function useRangeIds(owner: string, ranges: HeroColorRange[]): number[] {
  const memory = useRef({ known: new WeakMap<HeroColorRange, number>(), next: 1, owner: "", ids: [] as number[] });
  return useMemo(() => {
    const held = memory.current;
    const samePlaces = held.owner === owner && held.ids.length === ranges.length;
    const used = new Set<number>();
    const ids: (number | undefined)[] = ranges.map((range) => {
      const id = range && typeof range === "object" ? held.known.get(range) : undefined;
      if (id === undefined || used.has(id)) return undefined;
      used.add(id);
      return id;
    });
    for (let i = 0; i < ids.length; i++) {
      if (ids[i] !== undefined) continue;
      const placed = samePlaces ? held.ids[i] : undefined;
      ids[i] = placed !== undefined && !used.has(placed) ? placed : held.next++;
      used.add(ids[i]!);
    }
    ranges.forEach((range, i) => { if (range && typeof range === "object") held.known.set(range, ids[i]!); });
    held.owner = owner;
    held.ids = ids as number[];
    return held.ids;
  }, [owner, ranges]);
}

export function HeroColors({
  project,
  update,
  disabled,
  catalog,
  discovering,
  canDiscover,
  reload,
  openSetup,
  openPreparation,
  revision,
  heroName = "",
}: {
  project: Project;
  update: (project: Project) => void;
  disabled: boolean;
  catalog: ComponentCatalog | null;
  discovering: boolean;
  canDiscover: boolean;
  reload: () => void;
  openSetup?: () => void;
  /** Opens Prepare model (replacement mode without a prepared model). */
  openPreparation?: () => void;
  revision: number;
  /** The hero's name as the Extras page shows it. */
  heroName?: string;
}) {
  const language = useLanguage();
  const t = useT();
  // Built again when the language changes: the adapter's texts are in the language shown.
  // eslint-disable-next-line react-hooks/exhaustive-deps -- the language is read inside
  const adapter = useMemo(() => colorAdapter(project, catalog, revision), [project, catalog, revision, language]);
  const { mode, materials } = adapter;
  const hero = mode === "hero";
  const [selected, setSelected] = useState("");
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<ListFilter>("all");
  const [tab, setTab] = useState<Tab>("character");
  const [view, setView] = useState<View>("yours");
  // The pick as it was opened; `pick` below is where it stands in the material's ranges now.
  const [heldPick, setPick] = useState<PickState | null>(null);
  // The editor's tab the user opened, and for which material (another material keeps it when it
  // has that setting; otherwise it opens on its own first tab).
  const [option, setOption] = useState<{ step: StepNumber; for: string } | null>(null);
  const [showHidden, setShowHidden] = useState(false);
  const [resetView, setResetView] = useState(0);
  const [dragging, setDragging] = useState(false);
  const confirm = useConfirmBox();
  const [notice, setNotice] = useState<Notice>(null);
  const [attempt, setAttempt] = useState(0);
  // Pointing: a row of the list (lights the material), a part of the character (marks the row),
  // a range card or a dragged "selects" slider (lights what the range selects).
  const [pointedRow, setPointedRow] = useState<string | null>(null);
  const [pointedPart, setPointedPart] = useState<string | null>(null);
  const [litRange, setLitRange] = useState<number | null>(null);
  // What the pointer is on while a color can be picked. The label at the pointer is moved from
  // the pointing callback itself (not through state): its text changes far less often.
  const [hover, setHover] = useState<Hover | null>(null);
  const hoverNow = useRef<Hover | null>(null);
  const hoverMask = useRef<{ mask: Uint8Array | null; width: number; height: number } | null>(null);
  const pointLabel = useRef<HTMLSpanElement>(null);
  const pointAtSpot = useRef<{ x: number; y: number } | null>(null);
  const stageBox = useRef<HTMLDivElement>(null);
  const room = useRef<HTMLDivElement>(null);
  // The stage, the lines under it (and the list beside it) end above the page's foot bar: `--colors-room` on the tab.
  useRoomToBar(stageBox, { name: "--colors-room", host: room, below: followingHeight });
  const showHover = (next: Hover | null) => { if (!sameHover(hoverNow.current, next)) { hoverNow.current = next; setHover(next); } };
  const litTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const selectDragging = useRef(false);
  useEffect(() => { setSelected(""); setPick(null); setNotice(null); setLitRange(null); }, [mode, project.id, project.original_model]);
  useEffect(() => () => clearTimeout(litTimer.current), []);
  const material = materials.find((m) => fold(m.id) === fold(selected)) ?? null;
  const select = (id: string) => { if (fold(id) !== fold(selected)) { setPick(null); setNotice(null); setLitRange(null); showHover(null); } setSelected(id); };

  // Undo and Redo: the app's one project history (Ctrl+Z / Ctrl+Y are handled there too).
  const history = useHistory();
  function apply(next: Project | null, _ids: string[]) {
    if (next) update(next);
  }
  function travel(direction: "undo" | "redo") {
    setPick(null);
    if (direction === "undo") history?.undo(); else history?.redo();
  }
  // A drag of a slider is one step of the history; a drag still open when the page goes ends there.
  const dragOpen = useRef(false);
  const drag = (active: boolean) => { setDragging(active); dragOpen.current = active; history?.gesture(active); };
  const historyRef = useRef(history);
  historyRef.current = history;
  useEffect(() => () => { if (dragOpen.current) historyRef.current?.gesture(false); }, []);

  // The character: the hero's own model (after the catalog is loaded) or the prepared replacement.
  const sceneKey = hero ? (catalog ? heroSceneKey(project) : null) : replacementSceneKey(project);
  // A prepared model may have been prepared again under the same path: read it again each time the page opens.
  useEffect(() => { const key = replacementSceneKey(project); if (key) forgetScene(key); // eslint-disable-next-line react-hooks/exhaustive-deps -- once per opening
  }, []);
  const scene = useScene(sceneKey, hero ? () => loadHeroScene(project, true) : loadReplacementScene(project), true, attempt);
  useEffect(() => { if (scene.status === "failed") setTab("texture"); }, [scene.status]);
  const ids = useMemo(() => new Map(materials.map((m) => [fold(m.id), m.id])), [materials]);
  const meshes = (scene.scene?.metadata.meshes ?? []) as HeroSceneMesh[];
  const meshMaterials = useMemo(() => {
    const paths = new Map(materials.flatMap((m) => (m.entry ? [[fold(m.entry.path), m.id] as const] : [])));
    return meshes.map((mesh) => (hero ? ids.get(fold(mesh.target ?? "")) ?? paths.get(fold(mesh.material)) ?? null : ids.get(fold(mesh.material)) ?? null));
  }, [meshes, ids, materials, hero]);
  const hiddenMeshes = useMemo(() => meshes.flatMap((mesh, index) => (mesh.default_hidden ? [index] : [])), [meshes]);
  // The weapon's materials, from the meshes Rust marks as weapon parts (none: no Weapon filter).
  const weaponMaterials = useMemo<WeaponMaterials | undefined>(() => {
    const weapon = new Set<string>(), body = new Set<string>();
    meshes.forEach((mesh, index) => { const id = meshMaterials[index]; if (id) (mesh.weapon ? weapon : body).add(id); });
    return weapon.size ? { weapon, body } : undefined;
  }, [meshes, meshMaterials]);
  const weaponFilter = filter === "weapon" && Boolean(weaponMaterials);
  // With the Weapon filter on, weapon parts the view hides at first (a gun the game moves into
  // the hand only while playing) are drawn too, where the model stores them, and can be clicked.
  // Weapon effect layers (glass, glow) stay hidden: drawn solid they would cover the gun.
  const weaponShown = useMemo(() => (weaponFilter && !showHidden ? hiddenMeshes.filter((index) => meshes[index].weapon && meshes[index].hidden_reason === GUN_AWAY_REASON) : []), [weaponFilter, showHidden, hiddenMeshes, meshes]);
  const hidden = useMemo(() => new Set(showHidden ? [] : hiddenMeshes.filter((index) => !weaponShown.includes(index))), [showHidden, hiddenMeshes, weaponShown]);
  // Those parts can lie outside what the view frames (a gun stored at the model's origin): frame
  // the drawn parts with them while they are drawn.
  const weaponFrame = useMemo(() => {
    const packet = scene.scene;
    if (!packet || !weaponShown.length) return undefined;
    const { min, max } = packet.metadata.bounds;
    const lo: [number, number, number] = [...min], hi: [number, number, number] = [...max];
    for (const index of weaponShown) {
      const positions = floatBuffer(packet, meshes[index].positions);
      for (let i = 0; i + 2 < positions.length; i += 3) for (let k = 0; k < 3; k++) { lo[k] = Math.min(lo[k], positions[i + k]); hi[k] = Math.max(hi[k], positions[i + k]); }
    }
    return { min: lo, max: hi };
  }, [scene.scene, meshes, weaponShown]);
  const hiddenReasons = useMemo(() => {
    const counts = new Map<string, number>();
    for (const index of hiddenMeshes) { const reason = meshes[index].hidden_reason || NOT_SHOWN; counts.set(reason, (counts.get(reason) ?? 0) + 1); }
    return [...counts];
  }, [hiddenMeshes, meshes]);
  const noUvs = useMemo(() => scene.scene ? meshes.map((mesh) => zeroUvs(mesh.uvs ? floatBuffer(scene.scene!, mesh.uvs) : null)) : [], [scene.scene, meshes]);
  const shownIds = useMemo(() => new Set(meshMaterials.filter((id, index): id is string => Boolean(id) && !hidden.has(index))), [meshMaterials, hidden]);
  const character = tab === "character" && scene.status === "ready";
  // Hero materials no mesh of the shown model uses (smoke, effect-only materials).
  const notOnModel = useMemo(() => {
    const rows = (scene.scene?.metadata as { rows_without_mesh?: string[] } | undefined)?.rows_without_mesh ?? [];
    return rows.map((target) => materials.find((m) => fold(m.id) === fold(target))?.label ?? target.split("/").pop()!.replace(/\.vmat_c$/, ""));
  }, [scene.scene, materials]);

  // Images: thumbnails when a row is seen, every shown material for the 3D view, the selected one.
  const [seen, setSeen] = useState<Set<string>>(() => new Set());
  const markSeen = useCallback((id: string) => setSeen((current) => (current.has(id) ? current : new Set(current).add(id))), []);
  const wanted = useMemo(() => new Set([...seen, ...(material ? [material.id] : []), ...(character ? shownIds : [])]), [seen, material, character, shownIds]);
  const [heroImages, setHeroImages] = useState<Record<string, ImageState>>({});
  const report = useCallback((id: string, state: ImageState) => setHeroImages((current) => {
    const old = current[id];
    return old && old.url === state.url && old.loading === state.loading && old.error === state.error && old.media === state.media ? current : { ...current, [id]: state };
  }), []);
  const filePaths = hero ? [] : materials.flatMap((m) => (wanted.has(m.id) && m.texture?.kind === "file" ? [m.texture.path] : []));
  const files = useFileImages(filePaths, project.id);
  const imageOf = (m: ColorMaterial): ImageState => (!m.texture ? NO_IMAGE : m.texture.kind === "hero" ? heroImages[m.id] ?? NO_IMAGE : files[m.texture.path] ?? NO_IMAGE);
  const thumbnails = Object.fromEntries(materials.map((m) => [m.id, imageOf(m).url]));
  const pixelUrls: Record<string, string> = {};
  for (const m of materials) if ((character && shownIds.has(m.id)) || m.id === material?.id) { const url = imageOf(m).url; if (url) pixelUrls[m.id] = url; }
  const pixels = usePixels(pixelUrls);
  const own = material ? pixels[material.id] ?? null : null;

  // Picking: the range a pick would make, and how much each range (and the pick) selects.
  const ranges = useMemo(() => material?.values?.ranges ?? [], [material]);
  const rangeIds = useRangeIds(material?.id ?? "", ranges);
  /** A pick on range `index`: it keeps that range's identity, so it follows the range. */
  const onRange = (index: number | null) => (index === null ? { index } : { index, range: rangeIds[index] });
  // The open pick on the range it was opened on, wherever a Remove, Undo or Redo has moved that
  // range; none once the range is gone (it never passes to another range). A pick for a new range
  // is none once the material holds every range it can (one added by hand, or brought by Redo).
  const pick = useMemo((): PickState | null => {
    if (!heldPick) return null;
    if (heldPick.index === null) return ranges.length < RANGE_LIMIT ? heldPick : null;
    const at = heldPick.range === undefined ? (heldPick.index < ranges.length ? heldPick.index : -1) : rangeIds.indexOf(heldPick.range);
    return at < 0 ? null : at === heldPick.index ? heldPick : { ...heldPick, index: at };
  }, [heldPick, rangeIds, ranges.length]);
  // Such a pick is dropped for good (an Undo or Redo that brings the range or the room back does not reopen it).
  useEffect(() => { if (heldPick && !pick) setPick(null); }, [heldPick, pick]);
  // The parts of a material (colorParts.ts), for ranges that change one part: worked out from the
  // shown model's meshes once per material and scene, only for materials that need them.
  const partsCache = useMemo(() => new Map<string, MaterialParts | null>(), [scene.scene, meshMaterials]);
  const partsOf = useCallback((id: string | undefined): MaterialParts | null => {
    if (!id || !scene.scene) return null;
    if (!partsCache.has(id)) {
      const found: PartMesh[] = [];
      meshes.forEach((mesh, index) => {
        if (meshMaterials[index] !== id || !mesh.uvs || !mesh.indices) return;
        found.push({ positions: floatBuffer(scene.scene!, mesh.positions), uvs: floatBuffer(scene.scene!, mesh.uvs), indices: indexBuffer(scene.scene!, mesh.indices) });
      });
      partsCache.set(id, found.length ? new MaterialParts(found) : null);
    }
    return partsCache.get(id) ?? null;
  }, [partsCache, scene.scene, meshes, meshMaterials]);
  const switches = colorSwitches();
  const ownParts = material && (switches.part_only || ranges.some((r) => r.part)) ? partsOf(material.id) : null;
  // The editor's tab, and whether the character is ready for a click on a color.
  const selectedImage = material ? imageOf(material) : NO_IMAGE;
  const rangesUnsupported = hero && typeof selectedImage.media?.details.ranges_unsupported === "string" ? (selectedImage.media.details.ranges_unsupported as string) : "";
  const rangesOk = Boolean(material?.capabilities.ranges) && !rangesUnsupported;
  const step: StepNumber | null = !material ? null
    : option && (option.for === material.id || stepUsable(material, option.step, rangesOk)) ? option.step
    : firstStep(material, rangesOk);
  /** A material's image is one flat color: nothing in it to pick out by color. */
  const flat = (id: string | undefined) => Boolean(id && pixels[id] && flatImage(pixels[id].small));
  const pickBlock = (m: ColorMaterial): PickBlock => {
    const unsupported = hero && typeof imageOf(m).media?.details.ranges_unsupported === "string";
    if (disabled || !m.editable || m.missing || m.state === "view-only" || !m.capabilities.ranges || unsupported) return "unavailable";
    if ((m.values?.ranges?.length ?? 0) >= RANGE_LIMIT) return "full";
    return flat(m.id) ? "flat" : "";
  };
  /** Ready: the Recolor parts tab is open on a material whose colors can be picked, so a click on
   * a color picks it at once. */
  const armed = Boolean(material) && !pick && step === 1 && pickBlock(material!) === "";
  const pickingHere = Boolean(pick) || armed;
  // On the character a click also picks on another material (it becomes the chosen one) while
  // Recolor parts is the tab asked for, even where the chosen material's own colors cannot be picked.
  const picking = pickingHere || (option?.step ?? 1) === 1;
  /** Before any material is chosen the character is ready as well: a click chooses the material
   * and picks the color there. */
  const unchosen = !material && picking;
  const pickResult = useMemo(() => {
    if (pick?.stage !== "choose") return null;
    const result = pickRange(pick.from, pick.to, ranges, pick.index, pick.keep);
    // This part only (switch part_only): the range keeps the clicked spot; Everywhere drops it.
    if (pick.scope === "part" && pick.part) result.range = { ...result.range, part: pick.part };
    else if (pick.scope === "everywhere") { const { part: _part, ...rest } = result.range; result.range = rest; }
    return result;
  }, [pick, ranges]);
  const coverageRanges = useMemo(() => {
    const all = pickResult ? [...ranges, pickResult.range] : [...ranges];
    // Ranges for one part (and a pick on a part) also measured everywhere, for the choice's shares.
    const everywhere = all.map((range) => { const { part: _part, ...rest } = range; return rest; });
    const choosePart = pick?.stage === "choose" && pick.part && pickResult ? [{ ...pickResult.range, part: pick.part }] : [];
    return [...all, ...everywhere, ...choosePart];
  }, [ranges, pickResult, pick]);
  const coverageAll = useCoverages(own ? own.small : null, coverageRanges, ownParts);
  const coverages = coverageAll.slice(0, ranges.length);
  const pickCoverage = pickResult ? coverageAll[ranges.length] ?? null : null;
  const counted = ranges.length + (pickResult ? 1 : 0);
  const everywhereCoverages = coverageAll.slice(counted, counted + ranges.length);
  const pickShares = pick?.stage === "choose" && pick.part && pickResult
    ? { part: coverageAll[2 * counted] ?? null, everywhere: coverageAll[counted + ranges.length] ?? null }
    : null;
  // While choosing, your view shows the range the pick would make.
  const shownValues = (m: ColorMaterial) => {
    if (!pickResult || m.id !== material?.id) return m.values;
    const at = pick!.index ?? ranges.length;
    if (at > ranges.length) return m.values;
    const next = [...ranges];
    next[at] = pickResult.range;
    return { ...(m.values ?? {}), ranges: next };
  };

  // What lights up: what a click at the pointer would recolor, else the pick's selection, a
  // pointed or dragged range, or a pointed material.
  const litValues: HeroColorRange | null = pickResult ? pickResult.range : litRange !== null ? ranges[litRange] ?? null : null;
  const litCoverage = pickResult ? pickCoverage : litRange !== null ? coverages[litRange] ?? null : null;
  const litFrom = litValues ? (pick?.stage === "choose" ? fromBytes(pick.from) : rangeColors(litValues, litCoverage).from) : null;
  const hoverCandidate = hover?.kind === "color" ? hover.candidate : null;
  const hoverMaterial = hover ? materials.find((m) => m.id === (hover.kind === "color" ? hover.candidate.id : hover.id)) ?? null : null;
  const selectionGlow = useMemo(() => {
    if (hoverCandidate) return { id: hoverCandidate.id, range: withDefaults(hoverCandidate.range), color: glowColorFor(fromBytes(hoverCandidate.from)), soft: true, key: "" };
    if (!material || !litValues) return null;
    return { id: material.id, range: withDefaults(litValues), color: glowColorFor(litFrom), soft: false, key: pickResult ? `pick:${selectionKey(litValues)}` : "" };
  },
    // eslint-disable-next-line react-hooks/exhaustive-deps -- keyed by the values
    [hoverCandidate, material?.id, JSON.stringify(litValues), litFrom?.join(), Boolean(pickResult)]);
  // The share of its material the pointed color covers (for the label and the legend).
  const hoverPixels = hoverCandidate ? pixels[hoverCandidate.id] ?? null : null;
  const hoverParts = hoverCandidate?.range.part ? partsOf(hoverCandidate.id) : null;
  useCoverages(hoverPixels ? hoverPixels.small : null, hoverCandidate ? [hoverCandidate.range] : [], hoverParts);
  const hoverCoverage = hoverCandidate && hoverPixels ? cachedCoverage(hoverPixels.small, hoverCandidate.range, hoverParts) ?? null : null;
  const glowCache = useRef(new WeakMap<Pixels, Rgb | null>());
  const pointedMaterial = pointedRow ? materials.find((m) => m.id === pointedRow) ?? null : null;
  const pointedColor = useMemo(() => {
    if (!pointedMaterial) return null;
    const source = pixels[pointedMaterial.id];
    let average: Rgb | null = null;
    if (source) {
      if (!glowCache.current.has(source)) glowCache.current.set(source, averageColor(source));
      average = glowCache.current.get(source) ?? null;
    }
    const tint = view === "yours" && pointedMaterial.values?.color ? pointedMaterial.values.color : pointedMaterial.originalTint;
    return glowColorFor(multiply(average ?? pointedMaterial.baseColor ?? [1, 1, 1], tint));
  }, [pointedMaterial, pixels, view]);
  // Once a new color is chosen the pick's light goes (a new pick still pulses first), so the new
  // color shows on the character as it is.
  const pickSame = pick?.stage === "choose" && !pick.keep && sameColor(fromBytes(pick.from), pick.to);
  const pickRecolored = Boolean(pickResult) && !pickSame;
  const pickSteady = pickResult && !hoverCandidate && (dragging || pickRecolored) ? 0 : undefined;
  const highlight: Highlight | null = useMemo(() => {
    if (selectionGlow) return { kind: "selection", id: selectionGlow.id, color: selectionGlow.color, soft: selectionGlow.soft, key: selectionGlow.key, steady: pickSteady };
    if (pointedMaterial && pointedColor) return { kind: "material", id: pointedMaterial.id, color: pointedColor };
    return null;
  }, [selectionGlow, pointedMaterial, pointedColor, pickSteady]);
  /** Light range `index` now; with `ms`, let it fade that long after (null index: let go). */
  const holdRange = (index: number | null, ms: number | null) => {
    clearTimeout(litTimer.current);
    if (index !== null) setLitRange(index);
    if (ms !== null) litTimer.current = setTimeout(() => setLitRange(null), ms);
  };

  // What the 3D view draws: each material's recipe and tint, in the chosen view.
  const recipes = Object.fromEntries(Object.keys(pixels).map((id) => {
    const m = materials.find((item) => item.id === id)!;
    return [id, recipeFor(mode, view, m ? shownValues(m) : null, m?.entry)];
  }));
  const live = dragging && material ? material.id : null;
  // The parts of every material drawn with a range for one part (and of the one being picked on).
  const drawnParts: Record<string, MaterialParts | null> = {};
  for (const id of Object.keys(pixels)) {
    const m = materials.find((item) => item.id === id);
    const values = m ? shownValues(m) : null;
    if (values?.ranges?.some((range) => range.part) || (selectionGlow?.id === id && selectionGlow.range.part)) drawnParts[id] = partsOf(id);
  }
  const { textures, selection, version } = useColorTextures(character ? pixels : {}, recipes, live, character && selectionGlow ? { id: selectionGlow.id, range: selectionGlow.range, outline: selectionGlow.soft } : null, drawnParts);
  const colors: Record<string, Rgb> = {};
  for (const m of materials) {
    const tint = view === "yours" && m.capabilities.tint ? m.values?.color ?? m.originalTint : m.originalTint;
    // A plain base color (no image) changes as the build changes it.
    colors[m.id] = m.baseColor ? multiply(recipeColor(m.baseColor, recipeFor(mode, view, m.values, m.entry)), tint) : tint;
  }

  function edit(changes: ColorEdit, removed: ColorKey[] = []) {
    if (!material) return;
    apply(adapter.edit(material.id, changes, removed), [material.id]);
  }
  /** A click picked a color of `target`: the selected material, or another one, which then
   * becomes the selected one (a pick that was open on the old one is dropped). */
  function picked(target: ColorMaterial, bytes: Bytes, spot: { x: number; y: number; w: number } | null, uv?: { u: number; v: number }) {
    const moved = target.id !== material?.id;
    const open = moved ? null : pick;
    const at = onRange(open?.index ?? null);
    showHover(null);
    if (moved) { setSelected(target.id); setLitRange(null); }
    setNotice(null);
    if (flat(target.id)) { setPick({ stage: "point", ...at, keep: false, note: "flat" }); return; }
    const grey = huelessPick(bytes);
    // Grey, white and black are given a new color only with the switch set_colour.
    if (grey && !switches.set_colour) { setPick({ stage: "point", ...at, keep: false, note: grey }); return; }
    // This part only (switch part_only): the spot's part, if the model has one there.
    const spotPart = switches.part_only && uv ? (partsOf(target.id)?.at(uv.u, uv.v) ? partSpot(uv) : null) : undefined;
    setPick({
      stage: "choose", ...at, keep: false, from: bytes, // Another click while a new color is chosen keeps that new color (not one never chosen).
      to: open?.stage === "choose" && !open.keep && !sameColor(fromBytes(open.from), open.to) ? open.to : fromBytes(bytes), spot,
      ...(spotPart !== undefined ? { part: spotPart, scope: spotPart ? "part" : "everywhere" } : {}),
    });
  }
  function pickOnModel(hit: ScenePick) {
    const target = material && hit.id === material.id ? material : materials.find((m) => m.id === hit.id) ?? null;
    if (!target) { if (!material) select(hit.id); return; }
    if (target !== material) {
      // A click on another material while Range N is picked again belongs to no one: say so.
      if (material && pick && pick.index !== null) { setNotice({ kind: "other", part: target.label, material: material.label }); return; }
      // Otherwise it becomes the chosen material, and the click picks there if its colors can be picked.
      if (pickBlock(target)) { select(target.id); return; }
    } else if (!pick && pickBlock(target)) return;
    const source = pixels[target.id];
    if (noUvs[hit.mesh] || !source) {
      if (target !== material) select(target.id);
      if (noUvs[hit.mesh]) { setNotice({ kind: "no-uvs" }); setTab("texture"); } else setNotice({ kind: "loading" });
      return;
    }
    // The average over the small area read around the click on the clicked part.
    picked(target, uvAverage(source.full, hit.samples?.length ? hit.samples : [{ u: hit.u, v: hit.v }]), { x: hit.x, y: hit.y, w: hit.w }, { u: hit.u, v: hit.v });
  }
  /** What the pointer is on (while a color can be picked): the color a click there would recolor,
   * a material whose colors cannot be picked, or nothing to say. */
  function hoverFor(spot: ScenePoint & { color?: Bytes }): Hover | null {
    const target = material && spot.id === material.id ? material : materials.find((m) => m.id === spot.id) ?? null;
    if (!target) return null;
    const own = target === material;
    if (!own) {
      if (pick && pick.index !== null) return { kind: "plain", id: target.id, why: "other" };
      const block = pickBlock(target);
      if (block) return { kind: "plain", id: target.id, why: block };
    }
    else if (!pick) {
      // The chosen material's own colors cannot be picked: its tab says why, and the pointer says
      // it too where every range is in use (a click there would otherwise do nothing, unexplained).
      const block = pickBlock(target);
      if (block === "full") return { kind: "plain", id: target.id, why: "own-full" };
      if (block) return null;
    }
    const source = pixels[target.id];
    if (!source || noUvs[spot.mesh] || flat(target.id)) return null;
    // At rest the color is read as a click reads it; while moving, from the working-size image.
    const resting = Boolean(spot.samples);
    const bytes = spot.color ?? uvAverage(resting || !source.scaled ? source.full : source.small, spot.samples?.length ? spot.samples : [{ u: spot.u, v: spot.v }]);
    const small = source.small;
    const at = uvPixel(spot.u, spot.v, small.width, small.height);
    const pixel = at.y * small.width + at.x;
    // On what is being recolored already, only the pick's own preview shows.
    if (own && pickResult && pick?.stage === "choose") {
      const part = pickResult.range.part;
      const mask = part ? partsOf(target.id)?.mask(part.u, part.v, small.width, small.height) ?? null : null;
      if (covers(pickResult.range, bytes, !part || Boolean(mask && mask[pixel] === 1))) return null;
    }
    const now = hoverNow.current, held = hoverMask.current;
    if (!resting && now?.kind === "color" && held && held.width === small.width && held.height === small.height
      && stays(now.candidate, target.id, bytes, held.mask ? held.mask[pixel] === 1 : !switches.part_only)) return now;
    // While a new color is being chosen, another color lights only once the pointer rests on it
    // (the pointer crosses the character on its way to the editor).
    if (!resting && pick?.stage === "choose") return null;
    const grey = huelessPick(bytes);
    if (grey && !switches.set_colour) return null;
    const parts = switches.part_only ? partsOf(target.id) : null;
    const pieces = parts ? parts.piecesAt(spot.u, spot.v).length : 0;
    const part = switches.part_only ? (pieces ? partSpot(spot) : null) : undefined;
    hoverMask.current = { mask: part && parts ? parts.mask(part.u, part.v, small.width, small.height) : null, width: small.width, height: small.height };
    return { kind: "color", candidate: candidateFor(target.id, bytes, part, pieces) };
  }
  /** Puts the label beside the pointer: right of it and below where that fits in the window
   * (it may reach past the view's edge, over the editor), else on the other side. */
  const placeLabel = () => {
    const element = pointLabel.current, at = pointAtSpot.current, stage = stageBox.current;
    if (!element || !at || !stage) return;
    const area = stage.getBoundingClientRect(), frame = (element.offsetParent ?? stage).getBoundingClientRect();
    const width = element.offsetWidth, height = element.offsetHeight;
    const x = area.left + at.x, y = area.top + at.y;
    const right = document.documentElement.clientWidth - 8, bottom = Math.min(document.documentElement.clientHeight, area.bottom) - 6;
    const left = x + 18 + width > right ? Math.max(8, x - 12 - width) : x + 18;
    const top = y + 18 + height > bottom ? Math.max(area.top + 6, y - 10 - height) : y + 18;
    element.style.transform = `translate(${Math.round(left - frame.left)}px, ${Math.round(top - frame.top)}px)`;
  };
  function pointAt(spot: ScenePoint | null) {
    pointAtSpot.current = spot ? { x: spot.x, y: spot.y } : null;
    placeLabel();
    showHover(spot ? hoverFor(spot) : null);
  }
  /** The same on the Texture tab: the image is read under the pointer exactly as a click reads it. */
  function pointOnImage(spot: TexturePoint | null) {
    const area = stageBox.current?.getBoundingClientRect();
    pointAtSpot.current = spot && area ? { x: spot.clientX - area.left, y: spot.clientY - area.top } : null;
    placeLabel();
    showHover(spot && material ? hoverFor({ id: material.id, mesh: -1, u: spot.u, v: spot.v, x: 0, y: 0, w: 0, ...(spot.resting ? { samples: [{ u: spot.u, v: spot.v }] } : {}), color: spot.color }) : null);
  }
  // The label's size changes with its text: place it again after every draw.
  useLayoutEffect(placeLabel);
  // Nothing is pointed at once no color can be picked, or the view shows something else.
  useEffect(() => { if (!picking) showHover(null); // eslint-disable-next-line react-hooks/exhaustive-deps -- showHover reads refs
  }, [picking]);
  useEffect(() => { showHover(null); // eslint-disable-next-line react-hooks/exhaustive-deps -- showHover reads refs
  }, [selected, tab, scene.scene]);
  function changeColor(index: number) {
    const range = ranges[index];
    if (!range) return;
    const { from, to } = rangeColors(range, coverages[index]);
    // A range for one part keeps its part (its card switches it to Everywhere).
    setPick({ stage: "choose", ...onRange(index), keep: true, from: toBytes(from), to, spot: null, ...(range.part ? { part: range.part, scope: "part" as const } : {}) });
  }
  /** Keeps the color being chosen (nothing to keep while the new color equals the picked one). */
  function finishPick() {
    if (!pickResult || !pick || pick.stage !== "choose" || pickSame || disabled || !material?.editable) return;
    // Never past the end: a range picked again that is no longer in the list ends the pick unsaved.
    const at = pick.index ?? ranges.length;
    if (at > ranges.length || (pick.index !== null && !ranges[at])) { cancelPick(); return; }
    const next = [...ranges];
    next[at] = pickResult.range;
    edit({ ranges: next });
    rememberColor(pick.to);
    setPick(null);
  }
  const cancelPick = () => { setPick(null); setNotice(null); };
  /** Opens a tab. Leaving Recolor parts ends an open pick: one that has its new color is kept, as
   * Done keeps it, and one without is dropped, so no pick stays open where its chooser is not shown. */
  function openStep(next: StepNumber) {
    if (!material) return;
    if (pick && next !== 1) {
      if (pick.stage === "choose" && pickResult && !pickSame && !disabled && material.editable) finishPick();
      else cancelPick();
    }
    setOption({ step: next, for: material.id });
  }
  // Esc cancels picking at any point (a field that uses Esc itself keeps it); Enter keeps the
  // color being chosen, as Done does (a field, button or link that uses Enter itself keeps it).
  const finishNow = useRef(finishPick);
  finishNow.current = finishPick;
  useEffect(() => {
    if (!pick) return;
    const key = (event: globalThis.KeyboardEvent) => {
      if (event.defaultPrevented) return;
      if (event.key === "Escape") { setPick(null); setNotice(null); }
      else if (event.key === "Enter" && pick.stage === "choose" && !(event.target instanceof Element && event.target.closest("input:not([type=range]), textarea, select, button, a, summary, [contenteditable]"))) { event.preventDefault(); finishNow.current(); }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [pick]);
  const root = useRef<HTMLDivElement>(null);

  const image = selectedImage;
  const average = (material && (averageColor(pixels[material.id]) ?? material.baseColor ?? material.originalTint)) || ([0.6, 0.6, 0.6] as Rgb);
  const originalLabel = hero ? t("Game") : tc("own colors", "Original");
  const pickHint = character
    ? material ? t("Click a color on {material} on the character (or on the {original} image on the Texture tab).", { material: material.label, original: originalLabel }) : t("Click a color on the material on the character (or on the {original} image on the Texture tab).", { original: originalLabel })
    : t("Click a color on the {original} or Yours image.", { original: originalLabel });
  // What the Recolor parts tab says while the character is ready.
  const readyHint = character
    ? t("Point at the character: what a click recolors lights up. Click it and choose its new color here.")
    : t("Point at the {original} or Yours image: what a click recolors is outlined. Click it and choose its new color here.", { original: originalLabel });
  const noticeText = !notice ? "" : notice.kind === "no-uvs" ? t("This part has no texture coordinates to pick from: pick on the Texture tab instead.")
    : notice.kind === "loading" ? t("The texture is still loading.")
    : notice.part !== null ? t("That part is {part}: click {material} to pick its color.", { part: notice.part, material: notice.material })
    : t("That part is another material: click {material} to pick its color.", { material: notice.material });
  const heroRows = savedHeroColors(project);
  const changed = adapter.changed;
  const loaders = hero
    ? materials.filter((m) => m.texture?.kind === "hero" && wanted.has(m.id)).map((m) => {
        const texture = m.texture as Extract<ColorMaterial["texture"], { kind: "hero" }>;
        return <HeroImageLoader key={m.id} id={m.id} request={texture.request} identity={texture.identity} report={report} />;
      })
    : null;

  const listEmpty = hero && discovering ? (
    <div className="color-list-empty"><span className="extra-spinner" /><strong>{t("Finding the hero's materials")}</strong><p>{t("Reading the hero's model and the game models that share its materials.")}</p></div>
  ) : hero && !catalog ? (
    <div className="color-list-empty">
      <ExtraIcon name="palette" size={28} />
      <strong>{canDiscover ? t("Load your character's assets") : t("Connect your game to get started")}</strong>
      <p>{canDiscover ? t("The hero's materials come from your game files.") : t("Choose the original game VPK in Settings, then return here.")}</p>
      {canDiscover ? (
        <button className="extra-primary" onClick={reload} disabled={disabled}>{t("Load character assets")}<ExtraIcon name="arrow" size={16} /></button>
      ) : openSetup && <button className="extra-primary" onClick={openSetup}>{t("Open Settings")}<ExtraIcon name="arrow" size={16} /></button>}
    </div>
  ) : undefined;

  // A material whose image is one flat color is said to be so as soon as picking starts (or
  // its image arrives), before any click.
  const shownPick: PickState | null = pick?.stage === "point" && !pick.note && flat(material?.id) ? { ...pick, note: "flat" } : pick;
  // The view's chip and legend: what the view is showing now.
  const litName = pickResult ? "this color" : litRange !== null ? `Range ${litRange + 1}` : "";
  const chip = ((armed || unchosen) && !litName) || (shownPick?.stage === "point" && !shownPick.note) ? (material ? t("Click a color on {material}", { material: material.label }) : t("Click a color on the character"))
    : litName ? (pickRecolored ? t("Showing its new color") : pickResult ? t("Showing what this color covers") : t("Showing what Range {number} covers", { number: (litRange ?? 0) + 1 }))
    : material ? t("{material} selected", { material: material.label }) : "";
  const legend = hoverCandidate && hoverMaterial
    ? hoverCoverage ? t("what a click here recolors · {share} of {material}", { share: percentText(hoverCoverage.fraction), material: hoverMaterial.label }) : t("what a click here recolors")
    : selectionGlow && litName && material
    ? litCoverage
      ? pickRecolored ? t("recolored now · {share} of {material}", { share: percentText(litCoverage.fraction), material: material.label }) : pickResult ? t("what this color covers · {share} of {material}", { share: percentText(litCoverage.fraction), material: material.label }) : t("what Range {number} covers · {share} of {material}", { number: (litRange ?? 0) + 1, share: percentText(litCoverage.fraction), material: material.label })
      : pickRecolored ? t("recolored now") : pickResult ? t("what this color covers") : t("what Range {number} covers", { number: (litRange ?? 0) + 1 })
    : highlight?.kind === "material" && pointedMaterial ? t("{material} · what you are pointing at", { material: pointedMaterial.label }) : "";
  const glowCss = highlight ? cssColor(highlight.color) : undefined;
  // The label at the pointer: what a click here recolors and what it does (pointer feedback only;
  // the legend under the view says the same for everyone else).
  const pointedName = hoverCandidate ? shownColorName(fromBytes(hoverCandidate.from)) : "";
  // What a click on the pointed color does, as things stand now (a pick may have ended meanwhile).
  const pointedAction = !hoverCandidate ? "" : hoverCandidate.id !== material?.id ? "other"
    : pick?.stage === "choose" ? (pick.index === null ? "instead" : "range") : pick && pick.index !== null ? "range" : "new";
  const pointer = hover && hoverMaterial && (character || tab === "texture") ? (
    <span className="color-point-label" ref={pointLabel} aria-hidden="true">
      {hover.kind === "color" ? (
        <>
          <span className="color-point-what">
            <span className="color-inline-swatch" style={{ background: cssColor(fromBytes(hover.candidate.from)) }} />
            <b>{!hover.candidate.range.part ? t("This {color} everywhere", { color: pointedName })
              : hover.candidate.pieces > 1 ? tp(hover.candidate.pieces, { other: "This {color} on these {count} parts" }, { color: pointedName })
              : t("This {color} on this part", { color: pointedName })}</b>
            {hoverCoverage && <span>{t("{share} of {material}", { share: percentText(hoverCoverage.fraction), material: hoverMaterial.label })}</span>}
          </span>
          {hover.candidate.pieces > 1 && <span>{t("These parts share one image area, so they change together.")}</span>}
          {hover.candidate.grey && <span>{t("It has no hue of its own, so it is given the new color.")}</span>}
          <span>{pointedAction === "other" ? t("Click to recolor {material}: it becomes the chosen material.", { material: hoverMaterial.label })
            : pointedAction === "instead" ? t("Click to pick this color instead.")
            : pointedAction === "range" ? t("Click to use this color for Range {number}.", { number: (pick?.index ?? 0) + 1 })
            : t("Click to choose its new color.")}</span>
        </>
      ) : (
        <>
          <span className="color-point-what"><b>{hoverMaterial.label}</b></span>
          <span>{hover.why === "other" ? t("Another material: a click here picks nothing for Range {number}.", { number: (pick?.index ?? 0) + 1 })
            : hover.why === "flat" ? t("One flat color: there is no color in it to pick out. Click to choose it.")
            : hover.why === "full" ? tp(RANGE_LIMIT, { other: "It already holds {count} color ranges. Click to choose it." })
            : hover.why === "own-full" ? tp(RANGE_LIMIT, { other: "All {count} of its color ranges are in use. Remove one to recolor another color." })
            : t("Its colors cannot be picked. Click to choose it.")}</span>
        </>
      )}
    </span>
  ) : null;

  function stage() {
    if (tab === "texture") {
      if (!material) return <div className="color-stage-message"><strong>{t("Choose a material")}</strong><p>{hero ? t("Its base-color image is shown here, game and yours side by side.") : t("Its base-color image is shown here, original and yours side by side.")}</p></div>;
      if (material.missing) return <div className="color-stage-message"><strong>{material.blocked}</strong></div>;
      if (!material.texture) return <div className="color-stage-message"><strong>{t("No base-color image")}</strong><p>{hero ? t("This material has no base-color texture to show.") : t("This material has a plain base color; the 3D view shows it.")}</p></div>;
      return (
        <>
          <ColorTextureView
            label={material.label}
            originalLabel={originalLabel}
            url={image.url}
            pixels={own}
            original={recipeFor(mode, "original", material.values, material.entry)}
            yours={recipeFor(mode, "yours", shownValues(material), material.entry)}
            tint={material.values?.color ?? material.originalTint}
            originalTint={material.originalTint}
            picking={pickingHere}
            point={pickingHere ? pointOnImage : undefined}
            pick={(hit: TexturePick) => picked(material, hit.color, { x: hit.x, y: hit.y, w: hit.w }, hit.u !== undefined && hit.v !== undefined ? { u: hit.u, v: hit.v } : undefined)}
            parts={ownParts}
            loading={image.loading}
            error={image.error}
            live={dragging}
            approximate={material.approximate}
            cssFilter={(shown) => (material.entry ? heroColorFilter(material.entry, shown === "yours" ? (material.values as HeroMaterial | null) ?? undefined : undefined) : undefined)}
            selection={selectionGlow && selectionGlow.id === material.id ? { range: selectionGlow.range, color: selectionGlow.color, soft: selectionGlow.soft } : null}
          />
        </>
      );
    }
    if (hero && !catalog) return <div className="color-stage-message"><strong>{t("The hero appears here")}</strong><p>{t("Load the character's assets to see the hero in 3D.")}</p></div>;
    if (!hero && !project.dmx) return (
      <div className="color-stage-message">
        <strong>{t("No prepared model yet")}</strong>
        <p>{t("Prepare your model first: the 3D view shows the prepared replacement with your colors.")}</p>
        <div className="row-actions">
          {openPreparation && <button className="extra-primary" onClick={openPreparation}>{t("Open Prepare model")}<ExtraIcon name="arrow" size={16} /></button>}
          <button className="extra-secondary" disabled={disabled} onClick={() => update(changeCustomization(project, { model_enabled: false }))}>
            {heroName ? t("Recolor the game's own {hero} instead", { hero: heroName }) : t("Recolor the game's own hero instead")}
          </button>
        </div>
        <p>{t("The build then changes the colors of the game's own model and includes no replacement model.")}</p>
      </div>
    );
    if (scene.status === "failed") return (
      <div className="color-stage-message" role="alert">
        <strong>{hero ? t("The hero's model could not be shown") : t("Your model could not be shown")}</strong>
        <p>{shownReason(scene.error)}</p>
        <p>{t("The Texture tab still shows each material's base color, and every setting can be changed.")}</p>
        <div className="row-actions">
          <button className="extra-secondary" onClick={() => setAttempt((v) => v + 1)}>{t("Try again")}</button>
          <OpenSettings error={scene.error} open={openSetup} className="extra-secondary" />
          <button className="extra-secondary" onClick={() => setTab("texture")}>{t("Show the Texture tab")}</button>
        </div>
      </div>
    );
    if (scene.status !== "ready" || !scene.scene) return (
      <div className="color-stage-message" role="status">
        <span className="extra-spinner" />
        <strong>{hero ? t("Loading the hero's model…") : t("Loading your model…")}</strong>
        <p>{hero ? t("The first time, the hero's model is read from your game files; this can take a minute. You can change colors meanwhile.") : t("Reading the prepared model.")}</p>
      </div>
    );
    return (
      <>
        <Suspense fallback={<div className="color-stage-message" role="status"><span className="extra-spinner" /><strong>{t("Loading the 3D view…")}</strong></div>}>
          <ColorScene
            scene={scene.scene}
            materialOf={(index) => meshMaterials[index] ?? null}
            textures={textures}
            colors={colors}
            hidden={hidden}
            selected={material?.id ?? null}
            select={select}
            picking={picking}
            pick={pickOnModel}
            hover={setPointedPart}
            point={picking ? pointAt : undefined}
            highlight={highlight}
            selection={selection}
            reset={resetView}
            frame={weaponFrame}
            version={version}
          />
        </Suspense>
      </>
    );
  }
  const foot = tab === "texture"
    ? pick ? t("Click a color in the image to pick it, exactly as on the character. Press Esc to cancel.") : armed ? t("Point at a color in the image to see what a click recolors, then click it.") : ""
    : pick ? t("Click a color: everything that color covers lights up before you choose. Press Esc to cancel.")
    : picking ? (hero ? t("Point at a color to see what a click recolors, then click it · approximate: the game's lighting and shaders differ") : t("Point at a color to see what a click recolors, then click it · the game's lighting differs"))
    : hero ? t("Click a part of the character to choose its material · approximate: the game's lighting and shaders differ") : t("Click a part of the character to choose its material · the game's lighting differs");

  return (
    <div id="extras-panel" role="tabpanel" aria-labelledby="extras-tab-colors" className="colors-studio" ref={(element) => { root.current = element; room.current = element; }}>
      {loaders}
      <header className="colors-head colors-topbar">
        <h2>{t("Colors")}</h2>
        <span className="color-mode-badge">{hero ? t("Game hero") : t("Your model")}</span>
        {(!hero || catalog) && <span className="colors-stat">{hero ? tp(materials.length, { one: "{count} material from your game", other: "{count} materials from your game" }) : tp(materials.length, { one: "{count} material", other: "{count} materials" })}</span>}
        {changed > 0 && <span className="color-count">{tp(changed, { one: "{count} changed", other: "{count} changed" })}</span>}
        <span className="color-picker-spacer" />
        <button type="button" className="extra-secondary small color-history" disabled={disabled || !history?.canUndo} aria-keyshortcuts="Control+Z" title={t("Undo ({keys})", { keys: "Ctrl+Z" })} onClick={() => travel("undo")}>
          <span aria-hidden="true">↶ </span>{t("Undo")}
        </button>
        <button type="button" className="extra-secondary small color-history" disabled={disabled || !history?.canRedo} aria-keyshortcuts="Control+Y Control+Shift+Z" title={t("Redo ({keys})", { keys: "Ctrl+Y" })} onClick={() => travel("redo")}>
          <span aria-hidden="true">↷ </span>{t("Redo")}
        </button>
        <span className="color-reset-all" onKeyDown={confirm.onKeyDown}>
          <button type="button" ref={confirm.opener} className="extra-text-button" disabled={disabled || !changed} aria-expanded={confirm.open} onClick={() => confirm.setOpen(!confirm.open)}>{t("Reset all colors…")}</button>
          {confirm.open && (
            <div className="color-confirm" role="dialog" tabIndex={-1} aria-label={t("Reset all colors")}>
              <p>{hero
                ? changed === 1 ? t("Remove your colors from the one material you changed? The hero keeps the game's colors. Undo brings them back.") : tp(changed, { other: "Remove your colors from all {count} materials? The hero keeps the game's colors. Undo brings them back." })
                : changed === 1 ? t("Remove your colors from the one material you changed? Other surface changes stay. Undo brings them back.") : tp(changed, { other: "Remove your colors from all {count} materials? Other surface changes stay. Undo brings them back." })}</p>
              <div className="row-actions">
                <button type="button" className="studio-action-box color-confirm-remove" onClick={() => { apply(adapter.resetAll(), materials.filter((m) => m.values).map((m) => m.id)); confirm.setOpen(false); setPick(null); }}>{t("Reset all")}</button>
                <button type="button" className="studio-action-box" autoFocus onClick={confirm.cancel}>{t("Cancel")}</button>
              </div>
            </div>
          )}
        </span>
      </header>
      {!hero && heroRows > 0 && (
        <div className="extra-banner" role="note">
          <ExtraIcon name="warning" />
          <div>
            <strong>{tp(heroRows, { one: "{count} saved hero color not used with a replacement model", other: "{count} saved hero colors not used with a replacement model" })}</strong>
            <p>{t("This page now edits your replacement model's colors. Hero colors recolor the game's own model and apply only when you build without a replacement model.")}</p>
          </div>
          <button disabled={disabled} onClick={() => update(changeCustomization(project, { model_enabled: false }))}>
            {t("Build without a replacement model")}
          </button>
        </div>
      )}
      <div className="colors-grid">
        <ColorMaterialList
          materials={materials}
          mode={mode}
          selected={material?.id ?? ""}
          select={select}
          filter={filter}
          setFilter={setFilter}
          weapon={weaponMaterials}
          query={query}
          setQuery={setQuery}
          thumbnails={thumbnails}
          seen={markSeen}
          empty={listEmpty}
          keep={(ids) => apply(adapter.keep(ids), ids)}
          disabled={disabled}
          point={setPointedRow}
          pointed={character ? pointedPart ?? (highlight?.kind === "material" ? pointedRow : null) : null}
        />
        <section className="color-view" aria-label={t("Preview")}>
          <div className="color-view-tools">
            <div className="color-segmented" role="radiogroup" aria-label={t("Preview")}>
              {(["character", "texture"] as const).map((key) => (
                <button key={key} type="button" role="radio" aria-checked={tab === key} onClick={() => setTab(key)}>{key === "character" ? tc("color view", "Character") : t("Texture")}</button>
              ))}
            </div>
            {tab === "character" && (
              <div className="color-segmented" role="radiogroup" aria-label={t("Colors shown")}>
                {(["original", "yours"] as const).map((key) => (
                  <button key={key} type="button" role="radio" aria-checked={view === key} onClick={() => setView(key)}>{key === "original" ? originalLabel : t("Yours")}</button>
                ))}
              </div>
            )}
            <span className="color-picker-spacer" />
            {chip && <span className={`color-view-chip ${litName || pick || armed || unchosen ? "lit" : ""}`} role="status" title={chip} style={glowCss && litName ? ({ "--glow": glowCss } as CSSProperties) : undefined}>{chip}</span>}
            {tab === "character" && hiddenMeshes.length > 0 && (
              <label className="hero-color-check" title={hiddenReasons.map(([reason, count]) => `${shownHidden(reason)} (${count})`).join("\n")}>
                <input type="checkbox" checked={showHidden} onChange={(e) => setShowHidden(e.target.checked)} />
                {t("Show hidden parts ({count})", { count: hiddenMeshes.length })}
              </label>
            )}
            {character && <ViewLookButton/>}
            {character && <button type="button" className="extra-secondary small" onClick={() => setResetView((v) => v + 1)}>{t("Reset view")}</button>}
          </div>
          {tab === "character" && showHidden && hiddenReasons.length > 0 && (
            <ul className="color-hidden-reasons" aria-label={t("Why these parts are hidden")}>
              {hiddenReasons.map(([reason, count]) => <li key={reason}>{count > 1 ? tp(count, { other: "{reason} ({count} parts)" }, { reason: shownHidden(reason) }) : shownHidden(reason)}</li>)}
            </ul>
          )}
          {character && weaponShown.length > 0 && (
            <p className="hint color-view-notice" role="status">{weaponShownNote(weaponShown.length)}</p>
          )}
          {character && notOnModel.length > 0 && (
            <p className="hint color-view-notice">{t("Not on the model in 3D (they still change in game): {materials}. Use the Texture tab for them.", { materials: nameList(notOnModel) })}</p>
          )}
          {tab === "texture" && scene.status === "failed" && (
            <p className="hint color-view-notice" role="status">
              {hero ? t("The hero's model could not be shown in 3D: {message}", { message: shownReason(scene.error) }) : t("Your model could not be shown in 3D: {message}", { message: shownReason(scene.error) })}{" "}
              <span className="again-or-settings">
                <button type="button" className="extra-text-button" onClick={() => { setAttempt((v) => v + 1); setTab("character"); }}>{t("Try again")}</button>
                <OpenSettings error={scene.error} open={openSetup} className="extra-text-button" />
              </span>
            </p>
          )}
          <div className={`color-stage ${tab}`} ref={stageBox} style={glowCss ? ({ "--glow": glowCss } as CSSProperties) : undefined}>
            {stage()}
            {legend && (character || tab === "texture") && <span className={`color-stage-legend ${tab === "texture" ? "right" : ""}`}><i aria-hidden="true" />{legend}</span>}
          </div>
          {pointer}
          {foot && <p className="color-view-foot">{foot}</p>}
          {noticeText && <p className="hint color-view-notice" role="status">{noticeText}</p>}
        </section>
        <aside className="color-inspector" aria-label={t("Color editor")}>
          {material ? (
            <ColorEditor
              key={material.id}
              material={material}
              mode={mode}
              disabled={disabled}
              average={average}
              thumbnail={thumbnails[material.id] ?? ""}
              edit={edit}
              remove={() => { apply(adapter.remove(material.id), [material.id]); setPick(null); }}
              keep={() => apply(adapter.keep([material.id]), [material.id])}
              coverages={coverages}
              pickCoverage={pickCoverage}
              pick={shownPick}
              pickResult={pickResult}
              step={step ?? 1}
              setStep={openStep}
              ready={armed}
              flat={flat(material.id)}
              readyHint={readyHint}
              startPick={(index) => { setOption({ step: 1, for: material.id }); setPick({ stage: "point", ...onRange(index), keep: false, note: "" }); setNotice(null); }}
              changeColor={changeColor}
              setPickColor={(to) => setPick((current) => (current?.stage === "choose" ? { ...current, to } : current))}
              finishPick={finishPick}
              cancelPick={cancelPick}
              pickHint={pickHint}
              rangesUnsupported={rangesUnsupported}
              onDrag={drag}
              litRange={litValues && !pickResult ? litRange : null}
              pointRange={(index, active) => {
                if (active) holdRange(index, null);
                else if (!selectDragging.current) holdRange(null, 300);
              }}
              selectRange={(index, active) => {
                if (active === true) { selectDragging.current = true; holdRange(index, null); }
                else if (active === false) { selectDragging.current = false; holdRange(index, 700); }
                else if (!selectDragging.current) holdRange(index, 900);
              }}
              everywhereCoverages={everywhereCoverages}
              pickShares={pickShares}
              setPickScope={(scope) => setPick((current) => (current?.stage === "choose" ? { ...current, scope } : current))}
              rangeIds={rangeIds}
            />
          ) : (
            <div className="extra-editor-empty">
              <span className="extras-eyebrow">{hero ? t("HERO COLORS") : t("YOUR MODEL'S COLORS")}</span>
              <h2>{t("Choose a material")}</h2>
              <p>
                {hero
                  ? t("Click a color on the character to recolor it, or pick one of the hero's materials in the list to change the whole material or its tint. For black clothes, set the tint to black or the brightness to 0%.")
                  : t("Click a color on the character to recolor it, or pick one of your model's materials in the list to change the whole material's hue, saturation, brightness or tint.")}
              </p>
              <ul>
                {hero ? (
                  <>
                    <li><ExtraIcon name="check" size={16} />{t("The game's textures and model stay unchanged")}</li>
                    <li><ExtraIcon name="check" size={16} />{t("Only the changed materials go into the mod")}</li>
                    <li><ExtraIcon name="check" size={16} />{t("Materials other game models use are marked Also used before you change them")}</li>
                  </>
                ) : (
                  <>
                    <li><ExtraIcon name="check" size={16} />{t("The same changes as {page} → Materials → Changes on top", { page: t(STEP_NAMES.appearance) })}</li>
                    <li><ExtraIcon name="check" size={16} />{t("Your image files stay unchanged; the build recolors copies")}</li>
                    <li><ExtraIcon name="check" size={16} />{t("The preview uses the build's own color math")}</li>
                  </>
                )}
              </ul>
            </div>
          )}
        </aside>
      </div>
    </div>
  );
}
