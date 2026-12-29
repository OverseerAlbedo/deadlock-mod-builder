// i18n-area: extras
import { useEffect, useLayoutEffect, useRef, type RefObject } from "react";

/** The bar's space above it when it cannot be read (its usual top margin). */
const BAR_GAP = 14;

/** The bar's top margin as the page's CSS gives it (without the room the kit adds above it on a short page). */
function barGap(bar: HTMLElement | null): number {
  if (!bar) return BAR_GAP;
  const margin = parseFloat(getComputedStyle(bar).marginTop);
  return Number.isFinite(margin) ? Math.max(0, margin - (Number(bar.dataset.footTop) || 0)) : BAR_GAP;
}

/** The room an element has from its top down to the page's foot bar, as the page stands at its top
 * position: the scroll area's height less the bar's height (`--studio-foot-h`, set only while the bar
 * sticks), less the element's top in the page, less what closes the element's boxes below it (their
 * bottom padding, border and margin up to the box that holds the bar), less the bar's top margin and less
 * `below(element)` (for example a control row under a view). `edge`: the room down to the bar itself, where the
 * boxes around the element may go on behind the bar (their ends and the bar's top margin do not count). */
export function roomToBar(element: HTMLElement, below = 0, edge = false): number | null {
  const area = element.closest("main");
  if (!area) return null;
  const foot = parseFloat(area.style.getPropertyValue("--studio-foot-h"));
  if (!foot || !element.getClientRects().length) return null;
  const top = element.getBoundingClientRect().top - area.getBoundingClientRect().top - area.clientTop + area.scrollTop;
  if (edge) return Math.floor(area.clientHeight - foot - top - below);
  const bar = Array.from(area.querySelectorAll<HTMLElement>(".studio-action-bar.at-foot")).find((b) => b.getClientRects().length) ?? null;
  let closing = 0;
  for (let node: HTMLElement | null = element; node && node !== area && !(bar && node.contains(bar)); node = node.parentElement) {
    const style = getComputedStyle(node);
    closing += (parseFloat(style.marginBottom) || 0) + (node === element ? 0 : (parseFloat(style.paddingBottom) || 0) + (parseFloat(style.borderBottomWidth) || 0));
  }
  return Math.floor(area.clientHeight - foot - barGap(bar) - top - closing - below);
}

/** While the page's foot bar sticks, writes `roomToBar` of `ref`'s element as the CSS property `name`
 * (in px) on `host` (the element itself by default) and marks the host with `data-room`; both are
 * removed when the bar does not stick. Measured again after each render and when the page, the window
 * or the bar changes. */
export function useRoomToBar(ref: RefObject<HTMLElement | null>, options: { name?: string; host?: RefObject<HTMLElement | null>; below?: (element: HTMLElement) => number; edge?: boolean } = {}) {
  const latest = useRef(options);
  latest.current = options;
  const watch = useRef<{ element: HTMLElement; update: () => void; stop: () => void } | null>(null);
  useLayoutEffect(() => {
    const element = ref.current;
    if (watch.current?.element === element) { watch.current?.update(); return; }
    watch.current?.stop();
    watch.current = element ? follow(element, latest) : null;
  });
  useEffect(() => () => { watch.current?.stop(); watch.current = null; }, []);
}

function follow(element: HTMLElement, options: { current: { name?: string; host?: RefObject<HTMLElement | null>; below?: (element: HTMLElement) => number; edge?: boolean } }) {
  const area = element.closest("main");
  let frame = 0, written: HTMLElement | null = null, writtenName = "";
  const clear = () => { if (written) { written.style.removeProperty(writtenName); delete written.dataset.room; written = null; } };
  const update = () => {
    frame = 0;
    const { name = "--room-to-bar", host, below, edge } = options.current;
    const into = host?.current ?? element;
    if (written && (written !== into || writtenName !== name)) clear();
    const room = roomToBar(element, below ? below(element) : 0, edge);
    if (room === null) { clear(); return; }
    const value = `${room}px`;
    if (into.style.getPropertyValue(name) !== value) into.style.setProperty(name, value);
    if (into.dataset.room === undefined) into.dataset.room = "";
    written = into; writtenName = name;
  };
  const later = () => { if (!frame) frame = requestAnimationFrame(update); };
  update();
  const resize = typeof ResizeObserver === "function" ? new ResizeObserver(later) : null;
  const styles = typeof MutationObserver === "function" ? new MutationObserver(later) : null;
  if (area) {
    resize?.observe(area);
    for (const child of Array.from(area.children)) resize?.observe(child);
    styles?.observe(area, { attributes: true, attributeFilter: ["style"] });
  }
  resize?.observe(element);
  window.addEventListener("resize", later);
  return { element, update, stop: () => { if (frame) cancelAnimationFrame(frame); resize?.disconnect(); styles?.disconnect(); window.removeEventListener("resize", later); clear(); } };
}

/** The height the element's later siblings take below it in its box (their heights and margins, and the box's
 * gap between rows), for a view whose own notes stand under it. Siblings drawn out of the flow do not count. */
export function followingHeight(element: HTMLElement): number {
  const parent = element.parentElement;
  if (!parent) return 0;
  const gap = parseFloat(getComputedStyle(parent).rowGap) || 0;
  let total = 0;
  for (let next = element.nextElementSibling as HTMLElement | null; next; next = next.nextElementSibling as HTMLElement | null) {
    const style = getComputedStyle(next);
    if (style.position === "absolute" || style.position === "fixed" || !next.getClientRects().length) continue;
    total += next.getBoundingClientRect().height + (parseFloat(style.marginTop) || 0) + (parseFloat(style.marginBottom) || 0) + gap;
  }
  return total;
}
