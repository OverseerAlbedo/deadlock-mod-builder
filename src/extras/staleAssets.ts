import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { clearExtraMediaCache } from "./media";

/** The backend refuses a preview when the game's files changed since the hero's assets were loaded
 * (`catalogs.rs preview_extra`: a read that fails, a fingerprint that differs, no loaded catalog).
 * Loading the assets again is the cure; every other preview error is the preview's own. */
export const STALE_ASSET_MESSAGES = [
  "Reload character assets",
  "This game asset changed. Reload character assets.",
  "Load this character’s assets first",
] as const;
const fold = (text: string) => text.trim().toLowerCase().replace(/[’‘`]/g, "'").replace(/[.\s]+$/, "");
const STALE = STALE_ASSET_MESSAGES.map(fold);
export function isStaleAssets(message: string): boolean {
  return Boolean(message) && STALE.includes(fold(message));
}

/** What a page that loads the hero's assets tells its previews (none: as before, no reload). */
export interface StaleAssets {
  /** Raised after the assets were loaded again: every preview asks again. */
  epoch: number;
  /** A preview failed because the assets are stale. */
  report?: () => void;
  /** An automatic reload is about to start or is running: the box waits instead of failing. */
  waiting: boolean;
  /** Loads the assets again (the box's own Reload assets button); absent when the page cannot. */
  reload?: () => void;
  disabled: boolean;
}
export const StaleAssetsContext = createContext<StaleAssets>({ epoch: 0, waiting: false, disabled: false });
export const useStaleAssets = () => useContext(StaleAssetsContext);

type Lists = { unread?: number };
/** The half-read lists that `useUnreadReload` is loading anew, until the next lists are seen; any other load clears it. */
let ownLoad: Lists | null = null;
/** Lists that such a load brought back half-read again. Kept for the session, over pages: they are not asked about again,
 * as a file that is damaged for good would cost a whole load at every opening. New lists (Reload assets, another hero,
 * another game) start afresh. */
const settled = new WeakSet<Lists>();
/** The lists when they are half-read and more may be read by itself, else null. */
function halfRead(lists: Lists | null): Lists | null {
  if (ownLoad && lists !== ownLoad) {
    if (lists?.unread) settled.add(lists);
    ownLoad = null;
  }
  return lists?.unread && !settled.has(lists) ? lists : null;
}

/** The page side: the first stale preview loads the hero's assets again, once for all boxes and once
 * per page, and only when the page is free (`discover` takes the backend's operation lease). The
 * previews ask again after the load has finished: `preview_extra` takes no lease, so a preview asked
 * while the assets load would still read the old catalog. `before` runs at the start of every load
 * (Extras clears its own state there). Lists that are not complete (`catalog.unread`) are not loaded
 * again for a preview: its file is one of those that cannot be read, and `useUnreadReload` loads
 * them when they can be. */
export function useStaleAssetsReload({ catalog, discover, canDiscover, disabled, discovering, before }: {
  catalog: Lists | null;
  discover?: () => void | Promise<void>;
  canDiscover: boolean;
  disabled: boolean;
  discovering: boolean;
  before?: () => void;
}): StaleAssets {
  const [epoch, setEpoch] = useState(0);
  const [seen, setSeen] = useState(false);
  const [running, setRunning] = useState(false);
  const runningRef = useRef(false);
  const automatic = useRef(false);
  const latest = useRef({ discover, before });
  latest.current = { discover, before };
  const half = useRef(false);
  half.current = Boolean(catalog?.unread);
  const reload = useCallback(() => {
    const { discover: load, before: first } = latest.current;
    if (!load || runningRef.current) return;
    runningRef.current = true;
    ownLoad = null;
    // This load answers a preview that found the assets stale before it began.
    setSeen(false);
    setRunning(true);
    clearExtraMediaCache();
    first?.();
    let started: void | Promise<void>;
    try {
      started = load();
    } catch {
      started = undefined;
    }
    void Promise.resolve(started)
      .catch(() => undefined)
      .finally(() => {
        runningRef.current = false;
        setRunning(false);
        clearExtraMediaCache();
        setEpoch((v) => v + 1);
      });
  }, []);
  const report = useCallback(() => {
    if (!half.current && !runningRef.current && !automatic.current) setSeen(true);
  }, []);
  const able = Boolean(discover) && canDiscover;
  useEffect(() => {
    if (!seen || automatic.current || !able || disabled || discovering || runningRef.current) return;
    automatic.current = true;
    setSeen(false);
    reload();
  }, [seen, able, disabled, discovering, reload]);
  const waiting = running || discovering || (seen && able && !automatic.current);
  return useMemo(
    () => ({ epoch, report, waiting, reload: able ? reload : undefined, disabled: disabled || discovering || running }),
    [epoch, report, waiting, able, reload, disabled, discovering, running],
  );
}

/** Lists of the hero's assets made while some of the game's files could not be read (`unread` above 0): each time a place
 * opens (the page, a tab, the window coming back to the front), the backend is asked once whether more can be read now,
 * and then the assets load as Reload assets loads them. Returns whether the question of an opened place is not answered
 * yet: what the place itself reads waits for it, as both take the backend's one operation at a time. Whole lists ask
 * nothing, and neither do lists that such a load brought back half-read. */
export function useUnreadReload({ catalog, place, ask, reload, free }: {
  catalog: Lists | null;
  place: string;
  ask: () => Promise<boolean>;
  /** Absent when the page cannot load the assets. */
  reload?: () => void;
  /** No operation is running. */
  free: boolean;
}): boolean {
  const half = halfRead(catalog);
  const [opening, setOpening] = useState({ place, lists: half, back: false });
  if (opening.place !== place) setOpening({ place, lists: half, back: false });
  const open = Boolean(reload) && half !== null && opening.place === place && opening.lists === half;
  const latest = useRef({ ask, reload, half });
  latest.current = { ask, reload, half };
  useEffect(() => {
    const back = () => setOpening((old) => ({ ...old, lists: latest.current.half, back: old.lists === null || old.back }));
    window.addEventListener("focus", back);
    return () => { window.removeEventListener("focus", back); };
  }, []);
  // The load is over and brought no other lists (it failed): lists that come later are not its own.
  // After every render: a load that ends at once is never seen running here.
  useEffect(() => { if (free) ownLoad = null; });
  useEffect(() => {
    if (!open || !free) return;
    let current = true;
    const answered = (more: boolean) => {
      if (!current) return;
      if (more) {
        latest.current.reload?.();
        ownLoad = latest.current.half;
      }
      setOpening((old) => ({ ...old, lists: null }));
    };
    Promise.resolve().then(() => latest.current.ask()).then(answered, () => answered(false));
    return () => { current = false; };
  }, [open, free, place]);
  return open && !opening.back;
}
