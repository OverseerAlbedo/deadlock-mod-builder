/** What the page keeps of the hero's assets for the session (the 3D views, the small pictures of Colors), and when it is
 * forgotten: when the assets were loaded again (Reload assets), when a load follows one that could not read some of the
 * game's files, and when the game changed. The first load of another project of the same hero forgets nothing. */
import { useSyncExternalStore } from "react";
import type { ComponentCatalog } from "../components/AssetCatalog";

let round = 0;
const listeners = new Set<() => void>(), kept = new Set<() => void>();
const subscribe = (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; };
/** `forget` runs when what is kept may be old. */
export function forgetWithAssets(forget: () => void) { kept.add(forget); }
/** Counts how often it was forgotten: an open page then asks again. */
export const useAssetRound = () => useSyncExternalStore(subscribe, () => round);

/** What the last load of a hero's assets gave: the game's files by their sums, and whether some could not be read. */
interface Read { files: string; half: boolean }
const reads = new Map<string, Read>();
let game = "";
type Lists = Partial<ComponentCatalog> | null | undefined;
/** Notes a load of a hero's assets; true when it is not the same as the one before it. */
export function noteHeroAssets(lists: Lists): boolean {
  if (!lists?.hero_path) return false;
  const rows: { original_sha256?: string | null }[] = [...(lists.materials ?? []), ...(lists.icons ?? []), ...(lists.effects ?? []), ...(lists.audio ?? [])];
  const now: Read = { files: rows.map((row) => row.original_sha256 ?? "").join(), half: Boolean(lists.unread) };
  const before = reads.get(lists.hero_path);
  reads.set(lists.hero_path, now);
  return before !== undefined && (before.half || before.files !== now.files);
}
/** A load of the hero's assets has ended. `again`: the page already had the lists of this project. */
export function heroAssetsLoaded(lists: Lists, pak: string, again: boolean) {
  const changed = noteHeroAssets(lists), moved = game !== "" && game !== pak;
  game = pak;
  if (!again && !changed && !moved) return;
  for (const forget of kept) forget();
  round++;
  for (const listener of listeners) listener();
}
