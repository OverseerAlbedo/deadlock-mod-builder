/** The Colors page's images: each material's original base-color pixels (loaded once, at
 * preview size) and the textures the 3D view draws, recolored here from those pixels.
 * - Game hero: images through `useExtraMedia` (512 px, the Extras preview queue and cache);
 *   one loader per material, shared by the list thumbnail, the 3D view and the editor.
 * - Replacement: `api.previewImage(path, 1024)`, kept for the session per path while the file stays
 *   the same (`api.fileStamps`), until the project changes or the assets are loaded again.
 * These textures belong to the page (it disposes them); the shared preview store of the
 * Physics page is not used, so a color edit here never reloads or evicts its images.
 * While a control is dragged only the selected material is recolored, from its cached
 * original pixels, at most once per animation frame and at no more than 512 px; when the
 * drag ends it is drawn again at full size. The selection glow's map (what one color range
 * selects) is drawn at half the live size (at most 256 px) from the same original pixels, in the
 * same pass as a live recolor when both change. */
/** The selection map takes every second pixel of the live size in each direction. */
export const SELECTION_STEP = 2;
import { useEffect, useRef, useState } from "react";
import { CanvasTexture, RepeatWrapping, SRGBColorSpace, type Texture } from "three";
import { api } from "../api";
import { forgetWithAssets, useAssetRound } from "./assetRound";
import { previewError, useExtraMedia } from "./media";
import type { ExtraMedia, ExtraPreviewRequest } from "./models";
import { applyRecipe, isPlain, outlineSelection, recipeKey, selectionPixels, selectionSize, type PixelRecipe } from "./colorPixels";
import { selectionKey } from "./colorCoverage";
import type { ColorRange } from "./heroColorRanges";
import { rangeMasks, type MaterialParts } from "./colorParts";

export const LIVE_SIZE = 512;
export interface ImageState { url: string; loading: boolean; error: string; media: ExtraMedia | null }
const EMPTY: ImageState = { url: "", loading: false, error: "", media: null };

/** One hero material's image through the Extras preview queue; reports its state upward. */
export function HeroImageLoader({ id, request, identity, report }: { id: string; request: ExtraPreviewRequest; identity: string; report: (id: string, state: ImageState) => void }) {
  const { url, loading, error, media } = useExtraMedia(request, identity);
  useEffect(() => { report(id, { url, loading, error, media }); }, [id, url, loading, error, media, report]);
  useEffect(() => () => report(id, EMPTY), [id, report]);
  return null;
}

/** Replacement images: one load per path (1024 px, as the character preview reads them). `stamp`: the
 * file's size and time when it was read, null when unknown; then it is read again. */
interface FileImage { url: Promise<string>; stamp: string | null }
const files = new Map<string, FileImage>();
let filesOf = "";
const release = (url: Promise<string>) => void url.then((made) => URL.revokeObjectURL(made), () => undefined);
export function clearFileImages() {
  for (const { url } of files.values()) release(url);
  files.clear();
}
// They stay until the new ones are there: an open page still draws them.
forgetWithAssets(() => { for (const file of files.values()) file.stamp = null; });
async function fileStamps(paths: string[]): Promise<(string | null)[]> {
  try {
    const stamps = await api.fileStamps(paths);
    return paths.map((_, i) => (stamps[i] ? `${stamps[i].len}:${stamps[i].modified_ms}` : null));
  } catch {
    return paths.map(() => null);
  }
}
function fileImageUrl(path: string, stamp: string | null): Promise<string> {
  const known = files.get(path);
  if (known && stamp !== null && known.stamp === stamp) return known.url;
  const url = Promise.resolve().then(() => api.previewImage(path, 1024)).then((bytes) => URL.createObjectURL(new Blob([bytes], { type: "image/png" })));
  files.set(path, { url, stamp });
  url.catch(() => { if (files.get(path)?.url === url) files.delete(path); }).finally(() => { if (known) release(known.url); });
  return url;
}
/** The pictures of `paths` whose file was saved again since it was read (its size or time differs), read anew: each comes to `put`
 * when it is there. One that cannot be read now stays as it is, and is asked for again next time. */
async function readChanged(paths: string[], put: (path: string, url: string) => boolean) {
  const stamps = await fileStamps(paths);
  await Promise.all(paths.map(async (path, i) => {
    const known = files.get(path), stamp = stamps[i];
    if (!known || stamp === null || known.stamp === stamp) return;
    try {
      const url = URL.createObjectURL(new Blob([await api.previewImage(path, 1024)], { type: "image/png" }));
      // Another read of this file came first, or the page is gone.
      if (files.get(path) !== known || !put(path, url)) { URL.revokeObjectURL(url); return; }
      files.set(path, { url: Promise.resolve(url), stamp });
      release(known.url);
    } catch { /* the picture shown stays */ }
  }));
}
/** The image of each of these paths (loading and failures included), for the paths wanted. Each is
 * asked for once per opening of the page, and once more when the assets were loaded again. */
export function useFileImages(paths: string[], project: string): Record<string, ImageState> {
  const [state, setState] = useState<Record<string, ImageState>>({});
  const key = [...new Set(paths)].sort().join("\n");
  const round = useAssetRound();
  const asked = useRef({ round, paths: new Set<string>() });
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  useEffect(() => {
    if (filesOf !== project) clearFileImages();
    filesOf = project;
    asked.current = { round: asked.current.round, paths: new Set() };
    setState({});
  }, [project]);
  useEffect(() => {
    if (asked.current.round !== round) asked.current = { round, paths: new Set() };
    const mine = asked.current;
    const wanted = (key ? key.split("\n") : []).filter((path) => !mine.paths.has(path));
    if (!wanted.length) return;
    for (const path of wanted) mine.paths.add(path);
    setState((current) => ({ ...current, ...Object.fromEntries(wanted.filter((path) => !current[path]?.url).map((path) => [path, { ...EMPTY, loading: true }])) }));
    const put = (path: string, value: ImageState) => { if (mounted.current && asked.current === mine) setState((current) => ({ ...current, [path]: value })); };
    void fileStamps(wanted).then((stamps) => {
      if (asked.current !== mine) return;
      wanted.forEach((path, i) => fileImageUrl(path, stamps[i]).then(
        (url) => put(path, { url, loading: false, error: "", media: null }),
        (error) => { mine.paths.delete(path); put(path, { url: "", loading: false, error: previewError(error), media: null }); },
      ));
    });
  }, [key, project, round]);
  // The window is back: a picture may have been painted in another program meanwhile.
  useEffect(() => {
    const back = () => {
      const mine = asked.current;
      if (mine.paths.size) void readChanged([...mine.paths], (path, url) => {
        if (!mounted.current || asked.current !== mine) return false;
        setState((current) => ({ ...current, [path]: { url, loading: false, error: "", media: null } }));
        return true;
      });
    };
    window.addEventListener("focus", back);
    return () => window.removeEventListener("focus", back);
  }, []);
  return state;
}

/** Original pixels of one image: the decoded image in a canvas, and its RGBA bytes at full size
 * and (for live edits) at most 512 px, read only when a recipe needs them. */
export class Pixels {
  private fullData?: ImageData;
  private smallData?: ImageData;
  constructor(readonly source: HTMLCanvasElement) {}
  get width() { return this.source.width; }
  get height() { return this.source.height; }
  /** The live size is smaller than the full one. */
  get scaled() { return Math.max(this.width, this.height) > LIVE_SIZE; }
  get full(): ImageData {
    this.fullData ??= this.source.getContext("2d", { willReadFrequently: true })!.getImageData(0, 0, this.width, this.height);
    return this.fullData;
  }
  get small(): ImageData {
    if (!this.scaled) return this.full;
    if (!this.smallData) {
      const scale = LIVE_SIZE / Math.max(this.width, this.height);
      const w = Math.max(1, Math.round(this.width * scale)), h = Math.max(1, Math.round(this.height * scale));
      const ctx = context(w, h)!;
      ctx.imageSmoothingQuality = "high";
      ctx.drawImage(this.source, 0, 0, w, h);
      this.smallData = ctx.getImageData(0, 0, w, h);
    }
    return this.smallData;
  }
}
const pixelCache = new Map<string, Promise<Pixels | null>>();
const canDraw = () => typeof document !== "undefined" && typeof Image !== "undefined" && !(globalThis as { process?: { env?: { VITEST?: string } } }).process?.env?.VITEST;
function context(width: number, height: number) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  return canvas.getContext("2d", { willReadFrequently: true });
}
/** The pixels behind an image URL (null without a 2D canvas, as in tests). */
export function loadPixels(url: string): Promise<Pixels | null> {
  if (!url || !canDraw()) return Promise.resolve(null);
  let known = pixelCache.get(url);
  if (!known) {
    known = (async () => {
      const image = new Image();
      image.src = url;
      await image.decode();
      const width = image.naturalWidth, height = image.naturalHeight;
      const ctx = width && height ? context(width, height) : null;
      if (!ctx) return null;
      ctx.drawImage(image, 0, 0);
      return new Pixels(ctx.canvas);
    })().catch(() => null);
    pixelCache.set(url, known);
    // Keep the cache bounded (the page holds at most a few dozen images).
    while (pixelCache.size > 160) pixelCache.delete(pixelCache.keys().next().value!);
  }
  return known;
}
/** Pixels for each id's URL, as they finish loading. */
export function usePixels(urls: Record<string, string>): Record<string, Pixels> {
  const [pixels, setPixels] = useState<Record<string, { url: string; pixels: Pixels }>>({});
  const key = JSON.stringify(Object.entries(urls).sort());
  useEffect(() => {
    let live = true;
    for (const [id, url] of Object.entries(urls)) {
      if (!url) continue;
      void loadPixels(url).then((result) => {
        if (live && result) setPixels((current) => (current[id]?.url === url ? current : { ...current, [id]: { url, pixels: result } }));
      });
    }
    return () => { live = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key stands for the URLs
  }, [key]);
  return Object.fromEntries(Object.entries(pixels).filter(([id, value]) => urls[id] === value.url).map(([id, value]) => [id, value.pixels]));
}

/** How strongly the inside of an outlined selection is lit, as a share of its border. */
export const OUTLINE_INSIDE = 0.05;
/** What a selection map on screen was made for. */
const mapKey = (select: ColorRange, parts: MaterialParts | null, outline: boolean) => selectionKey(select) + (parts && select.part ? "|parts" : "") + (outline ? "|outline" : "");
/** One material's textures: full size and live size, each a canvas the recipe is drawn into. */
type Slot = "plain" | "full" | "small";
function canvasTexture(canvas: HTMLCanvasElement) {
  const texture = new CanvasTexture(canvas);
  texture.colorSpace = SRGBColorSpace;
  texture.flipY = false;
  // Some hero meshes use texture coordinates beyond 0–1.
  texture.wrapS = texture.wrapT = RepeatWrapping;
  return texture;
}
class MaterialTexture {
  private canvases: Partial<Record<Slot, HTMLCanvasElement>> = {};
  private textures: Partial<Record<Slot, CanvasTexture>> = {};
  private drawn: Partial<Record<Slot, string>> = {};
  private selection?: { canvas: HTMLCanvasElement; image: ImageData; texture: CanvasTexture; key: string };
  shown: Slot = "plain";
  constructor(readonly pixels: Pixels) {}
  /** Draw `recipe` (nothing when already drawn) and, with `select`, the map of what that range
   * selects; the time it took in ms. A plain recipe shows the original image itself; `small`
   * draws at the live size. */
  draw(size: "full" | "small", recipe: PixelRecipe, select: ColorRange | null = null, parts: MaterialParts | null = null, outline = false): number {
    const start = performance.now();
    // Ranges for one part are drawn with their part's mask once the material's parts are known.
    const selectKey = select ? mapKey(select, parts, outline) : "";
    let overlay = select && this.selection?.key !== selectKey ? this.selectionBuffer() : null;
    const selectMask = (source: ImageData) => (select ? rangeMasks([select], parts, source.width, source.height)?.[0] ?? null : null);
    let drew = false;
    if (isPlain(recipe)) {
      this.shown = "plain";
      if (!this.textures.plain) { this.textures.plain = canvasTexture(this.pixels.source); this.textures.plain.needsUpdate = true; drew = true; }
    } else {
      const slot: Slot = size === "small" && this.pixels.scaled ? "small" : "full";
      this.shown = slot;
      const key = recipeKey(recipe) + (parts && recipe.ranges.some((range) => range.part) ? "|parts" : "");
      const source = slot === "small" ? this.pixels.small : this.pixels.full;
      const ctx = this.drawn[slot] === key ? null : this.canvas(slot, source).getContext("2d");
      if (ctx) {
        const copy = new ImageData(new Uint8ClampedArray(source.data), source.width, source.height);
        // One pass for both when the selection map has the size being drawn (a live drag).
        const together = overlay && source === this.pixels.small;
        const reach = rangeMasks(recipe.ranges, parts, source.width, source.height);
        applyRecipe(copy.data, recipe, together ? { range: select!, out: overlay!.image.data, width: source.width, step: SELECTION_STEP, mask: selectMask(source) } : undefined, reach);
        if (together) { this.finishSelection(selectKey, outline); overlay = null; }
        ctx.putImageData(copy, 0, 0);
        const texture = (this.textures[slot] ??= canvasTexture(this.canvases[slot]!));
        texture.needsUpdate = true;
        this.drawn[slot] = key;
        drew = true;
      }
    }
    if (overlay) {
      selectionPixels({ range: select!, out: overlay.image.data, width: this.pixels.small.width, step: SELECTION_STEP, mask: selectMask(this.pixels.small) }, this.pixels.small.data);
      this.finishSelection(selectKey, outline);
      drew = true;
    }
    return drew ? Math.max(0.001, performance.now() - start) : 0;
  }
  private canvas(slot: Slot, source: ImageData) {
    let canvas = this.canvases[slot];
    if (!canvas) {
      canvas = document.createElement("canvas");
      canvas.width = source.width;
      canvas.height = source.height;
      this.canvases[slot] = canvas;
    }
    return canvas;
  }
  private selectionBuffer() {
    if (!this.selection) {
      const small = this.pixels.small;
      const size = selectionSize(small.width, small.height, SELECTION_STEP);
      const canvas = document.createElement("canvas");
      canvas.width = size.width;
      canvas.height = size.height;
      const texture = new CanvasTexture(canvas);
      texture.flipY = false;
      texture.wrapS = texture.wrapT = RepeatWrapping;
      this.selection = { canvas, image: new ImageData(size.width, size.height), texture, key: "" };
    }
    return this.selection;
  }
  private finishSelection(key: string, outline: boolean) {
    const selection = this.selection!;
    if (outline) outlineSelection(selection.image.data, selection.image.width, selection.image.height, OUTLINE_INSIDE);
    selection.canvas.getContext("2d")?.putImageData(selection.image, 0, 0);
    selection.texture.needsUpdate = true;
    selection.key = key;
  }
  get texture(): Texture | undefined {
    return this.textures[this.shown];
  }
  /** The selection map of `select`, once drawn. */
  selectionTexture(select: ColorRange, parts: MaterialParts | null = null, outline = false): Texture | undefined {
    return this.selection && this.selection.key === mapKey(select, parts, outline) ? this.selection.texture : undefined;
  }
  /** The selection map last put on screen, whatever it was made for. */
  get drawnSelection(): Texture | undefined {
    return this.selection?.key ? this.selection.texture : undefined;
  }
  dispose() {
    Object.values(this.textures).forEach((texture) => texture?.dispose());
    this.selection?.texture.dispose();
  }
}

export interface LiveStats { lastMs: number; updates: number; size: string }
/** The 3D view's textures: every material with pixels drawn with its recipe. `live` is the
 * material being dragged (drawn small, once per frame); the rest are drawn at full size,
 * a few per frame so a view switch never stalls the page. */
export function useColorTextures(pixels: Record<string, Pixels>, recipes: Record<string, PixelRecipe>, live: string | null, select: { id: string; range: ColorRange; outline?: boolean } | null = null, parts: Record<string, MaterialParts | null> = {}): { textures: Record<string, Texture>; selection: Texture | undefined; version: number; stats: LiveStats } {
  const store = useRef(new Map<string, MaterialTexture>());
  const latest = useRef({ pixels, recipes, live, select, parts });
  latest.current = { pixels, recipes, live, select, parts };
  const partsSignature = Object.keys(parts).filter((id) => parts[id]).sort().join("|");
  const frame = useRef(0);
  /** The material whose selection map was handed out last. */
  const held = useRef<string | null>(null);
  const [version, setVersion] = useState(0);
  const stats = useRef<LiveStats>({ lastMs: 0, updates: 0, size: "" });
  useEffect(() => () => { cancelAnimationFrame(frame.current); store.current.forEach((t) => t.dispose()); store.current.clear(); }, []);
  const recipeSignature = JSON.stringify(recipes);
  const selectSignature = select ? `${select.id}:${selectionKey(select.range)}:${select.outline ? "outline" : ""}` : "";
  useEffect(() => {
    // Drop textures of images no longer used.
    for (const [id, texture] of store.current) if (pixels[id] !== texture.pixels) { texture.dispose(); store.current.delete(id); }
    for (const [id, value] of Object.entries(pixels)) if (!store.current.has(id)) store.current.set(id, new MaterialTexture(value));
    cancelAnimationFrame(frame.current);
    const step = () => {
      const { recipes: wanted, live: dragged, select: lit, parts: known } = latest.current;
      let changed = false;
      const started = performance.now();
      const order = [...store.current.keys()].sort((a, b) => Number(b === dragged) - Number(a === dragged));
      for (const id of order) {
        const texture = store.current.get(id)!;
        const recipe = wanted[id];
        if (!recipe) continue;
        const ms = texture.draw(id === dragged ? "small" : "full", recipe, lit && lit.id === id ? lit.range : null, known[id] ?? null, Boolean(lit?.outline));
        if (ms > 0) {
          changed = true;
          stats.current = { lastMs: ms, updates: stats.current.updates + 1, size: `${id === dragged ? "live" : "full"} ${texture.shown === "small" ? `${texture.pixels.small.width}×${texture.pixels.small.height}` : `${texture.pixels.width}×${texture.pixels.height}`}` };
          // Development builds only, read by a layout harness to report the time per update.
          if (import.meta.env.DEV) {
            const log = ((globalThis as { __dmbColorStats?: LiveStats[] }).__dmbColorStats ??= []);
            log.push(stats.current);
            if (log.length > 200) log.shift();
          }
        }
        // Keep each frame short; the rest is drawn on the next ones.
        if (performance.now() - started > 24) { frame.current = requestAnimationFrame(step); break; }
      }
      if (changed) setVersion((v) => v + 1);
    };
    frame.current = requestAnimationFrame(step);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the signatures stand for the recipes and the selection
  }, [pixels, recipeSignature, live, selectSignature, partsSignature]);
  const textures: Record<string, Texture> = {};
  for (const [id, texture] of store.current) if (texture.texture) textures[id] = texture.texture;
  // While the selection changes within one material (the pointer moves from color to color), the
  // map drawn last stays until the new one is drawn, so the light never blinks off for a frame.
  const entry = select ? store.current.get(select.id) : undefined;
  const selection = select && entry ? entry.selectionTexture(select.range, parts[select.id] ?? null, Boolean(select.outline)) ?? (held.current === select.id ? entry.drawnSelection : undefined) : undefined;
  if (!select) held.current = null;
  else if (selection) held.current = select.id;
  return { textures, selection, version, stats: stats.current };
}
