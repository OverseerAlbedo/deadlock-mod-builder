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

/** The page side: the first stale preview loads the hero's assets again, once for all boxes and once
 * per page, and only when the page is free (`discover` takes the backend's operation lease). The
 * previews ask again after the load has finished: `preview_extra` takes no lease, so a preview asked
 * while the assets load would still read the old catalog. `before` runs at the start of every load
 * (Extras clears its own state there). */
export function useStaleAssetsReload({ discover, canDiscover, disabled, discovering, before }: {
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
  const reload = useCallback(() => {
    const { discover: load, before: first } = latest.current;
    if (!load || runningRef.current) return;
    runningRef.current = true;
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
    if (!runningRef.current && !automatic.current) setSeen(true);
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
