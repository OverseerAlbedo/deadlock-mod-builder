import { useEffect, useRef, useState } from "react";
import { api, errorText } from "../api";
import type { ExtraMedia, ExtraPreviewRequest } from "./models";
import { isNotAPicture, markPicture } from "./pictureChecks";
import { isStaleAssets, useStaleAssets } from "./staleAssets";

export function parseExtraMedia(data: ArrayBuffer): ExtraMedia {
  if (data.byteLength < 4) throw new Error("Incomplete asset preview.");
  const size = new DataView(data).getUint32(0, true);
  if (size > 65536 || size + 4 > data.byteLength)
    throw new Error("Invalid asset preview header.");
  const head = JSON.parse(
    new TextDecoder().decode(new Uint8Array(data, 4, size)),
  ) as { mime_type: string; details: Record<string, unknown> };
  if (!["image/png", "image/svg+xml", "audio/wav", "application/json"].includes(head.mime_type))
    throw new Error("Unsupported asset preview.");
  return { ...head, bytes: data.slice(4 + size) };
}

// A small shared queue prevents grids from flooding native workers. Cancelled
// cards are skipped before dispatch. Replacements are never cached by file path.
let running = 0;
const queue: (() => void)[] = [];
const cache = new Map<string, ExtraMedia>();
let cachedBytes = 0;
function requestMedia(
  request: ExtraPreviewRequest,
  key: string,
  signal: AbortSignal,
): Promise<ExtraMedia> {
  if (cache.has(key)) {
    const value = cache.get(key)!;
    cache.delete(key);
    cache.set(key, value);
    return Promise.resolve(value);
  }
  return new Promise((resolve, reject) => {
    const task = () => {
      if (signal.aborted) {
        reject(new DOMException("Preview cancelled", "AbortError"));
        next();
        return;
      }
      running++;
      void Promise.resolve()
        .then(() => api.previewExtra(request))
        .then(parseExtraMedia)
        .then((media) => {
          if (!request.source && ["image/png", "image/svg+xml"].includes(media.mime_type)) {
            const previous = cache.get(key);
            if (previous) cachedBytes -= previous.bytes.byteLength;
            cache.set(key, media);
            cachedBytes += media.bytes.byteLength;
            while (cache.size > 128 || cachedBytes > 24 * 1024 * 1024) {
              const first = cache.keys().next().value!;
              cachedBytes -= cache.get(first)!.bytes.byteLength;
              cache.delete(first);
            }
          }
          resolve(media);
        }, reject)
        .finally(() => {
          running--;
          next();
        });
    };
    queue.push(task);
    next();
  });
}
/** One request in the same queue, its answer not kept. */
function once<T>(ask: () => Promise<T>, signal: AbortSignal): Promise<T> {
  return new Promise((resolve, reject) => {
    queue.push(() => {
      if (signal.aborted) { reject(new DOMException("Preview cancelled", "AbortError")); next(); return; }
      running++;
      void Promise.resolve().then(ask).then(resolve, reject).finally(() => { running--; next(); });
    });
    next();
  });
}
/** The file's size and time; empty when they are not known (the backend says them of PNG and JPEG files). */
async function fileStamp(path: string): Promise<string> {
  try { const [stamp] = await api.fileStamps([path]); return stamp ? `${stamp.len}:${stamp.modified_ms}` : ""; } catch { return ""; }
}
function sameMedia(a: ExtraMedia, b: ExtraMedia): boolean {
  if (a.mime_type !== b.mime_type || a.bytes.byteLength !== b.bytes.byteLength || JSON.stringify(a.details) !== JSON.stringify(b.details)) return false;
  const one = new Uint8Array(a.bytes), other = new Uint8Array(b.bytes);
  return one.every((value, i) => value === other[i]);
}
function next() {
  while (running < 2 && queue.length) queue.shift()!();
}
export function clearExtraMediaCache() {
  cache.clear();
  cachedBytes = 0;
}
export function previewError(error: unknown) {
  if (
    error &&
    typeof error === "object" &&
    "message" in error &&
    typeof error.message === "string"
  )
    return error.message;
  return errorText(error);
}
export function useExtraMedia(
  request: ExtraPreviewRequest | null,
  identity: string,
) {
  const [state, setState] = useState<{
    key: string;
    media: ExtraMedia | null;
    url: string;
    loading: boolean;
    error: string;
  }>({ key: "", media: null, url: "", loading: false, error: "" });
  const serialized = JSON.stringify(request);
  // The page raises `epoch` after it loaded the hero's assets again (the game's files changed
  // under the old ones), so a failed preview asks again even when its picture is unchanged.
  const { epoch, report } = useStaleAssets();
  const key = `${serialized}:${identity}:${epoch}`;
  const reportRef = useRef(report);
  /** The picture read after the window came back, when its file gave another one. */
  const newer = useRef("");
  reportRef.current = report;
  // A replacement picture (icons, item icons): whether its file reads as a picture.
  const picture = request?.source && (request.kind === "icons" || request.kind === "items") ? request.source : "";
  const latest = useRef({ key, request, media: state.media });
  latest.current = { key, request, media: state.key === key ? state.media : null };
  // The window is back: the picture may have been saved again under its name. The one shown stays unless its file gives another.
  useEffect(() => {
    if (!picture) return;
    let stamp = "", current = true;
    const controller = new AbortController();
    const back = async () => {
      const { request: asked, media: shown } = latest.current;
      if (!asked || !shown) return;
      const now = await fileStamp(picture);
      if (!current || (now && now === stamp)) return;
      try {
        const media = parseExtraMedia(await once(() => api.previewExtra(asked), controller.signal));
        if (!current) return;
        stamp = now;
        if (latest.current.media !== shown || sameMedia(media, shown)) return;
        const url = URL.createObjectURL(new Blob([media.bytes], { type: media.mime_type }));
        setState((old) => ({ ...old, media, url }));
        if (newer.current) URL.revokeObjectURL(newer.current);
        newer.current = url;
      } catch { /* the picture shown stays; asked again next time */ }
    };
    const listener = () => void back();
    window.addEventListener("focus", listener);
    return () => { current = false; controller.abort(); window.removeEventListener("focus", listener); if (newer.current) URL.revokeObjectURL(newer.current); newer.current = ""; };
    // The key names the request.
  }, [key, picture]);
  useEffect(() => {
    const controller = new AbortController();
    let url = "";
    setState({
      key,
      media: null,
      url: "",
      loading: Boolean(request),
      error: "",
    });
    if (request)
      void requestMedia(request, key, controller.signal)
        .then((media) => {
          if (controller.signal.aborted) return;
          if (["image/png", "image/svg+xml"].includes(media.mime_type))
            url = URL.createObjectURL(
              new Blob([media.bytes], { type: media.mime_type }),
            );
          if (picture) markPicture(picture, true);
          setState({ key, media, url, loading: false, error: "" });
        })
        .catch((error) => {
          if (controller.signal.aborted) return;
          if (picture && isNotAPicture(previewError(error))) markPicture(picture, false);
          if (isStaleAssets(previewError(error))) reportRef.current?.();
          setState({
            key,
            media: null,
            url: "",
            loading: false,
            error: previewError(error),
          });
        });
    return () => {
      controller.abort();
      if (url) URL.revokeObjectURL(url);
    };
    // Serialized requests are the stable dependency, not object identity.
  }, [key]);
  return state.key === key
    ? state
    : { key, media: null, url: "", loading: Boolean(request), error: "" };
}
/** Per picture file, its stamp when it was last found to read as a picture or not (`useIconFiles`). */
const known = new Map<string, string>();
/** Tests only. */
export const forgetIconFiles = () => known.clear();
/** Finds which replacement pictures of Icons are no picture (`markPicture`) without their rows being opened: each file is read once, small, in the
 * queue of the list's own pictures, and again only when its size or time is another one on coming back to the page or the window. */
export function useIconFiles(hero: string, rows: readonly { target: string; source: string }[]) {
  const wanted = JSON.stringify(rows.map(({ target, source }) => ({ target, source })));
  useEffect(() => {
    const files = JSON.parse(wanted) as { target: string; source: string }[];
    if (!files.length) return;
    let round = new AbortController();
    const look = async () => {
      round.abort();
      const mine = round = new AbortController();
      let stamps: Awaited<ReturnType<typeof api.fileStamps>>;
      try { stamps = await api.fileStamps(files.map((file) => file.source)); } catch { return; }
      if (mine.signal.aborted) return;
      files.forEach(({ target, source }, i) => {
        const now = stamps[i] && `${stamps[i]!.len}:${stamps[i]!.modified_ms}`;
        if (!now || known.get(source) === now) return;
        once(() => api.previewExtra({ hero_path: hero, target, kind: "icons", source, max_dimension: 32 }), mine.signal).then(
          () => { known.set(source, now); markPicture(source, true); },
          (error) => { if (isNotAPicture(previewError(error))) { known.set(source, now); markPicture(source, false); } },
        );
      });
    };
    const listener = () => void look();
    void look();
    window.addEventListener("focus", listener);
    return () => { round.abort(); window.removeEventListener("focus", listener); };
  }, [hero, wanted]);
}
export function useVisible() {
  const ref = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(
    typeof IntersectionObserver === "undefined",
  );
  useEffect(() => {
    if (visible || !ref.current || typeof IntersectionObserver === "undefined")
      return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setVisible(true);
          observer.disconnect();
        }
      },
      { rootMargin: "120px" },
    );
    observer.observe(ref.current);
    return () => observer.disconnect();
  }, [visible]);
  return { ref, visible };
}
