/** An error that no page's boundary holds (one in the window around the pages and the two bars) empties the window: React takes everything away. What was
 * unsaved is autosaved then, and offered at the next start: the empty window closes like any other, so that start sees no crash. */
const KEY = 'dmb.windowLost';
let keep: () => boolean = () => false;
/** `task` autosaves the open project; whether there was anything to keep. */
export function onWindowLost(task: () => boolean) { keep = task; }
export const rootOptions = { onUncaughtError(error: unknown) {
  console.error(error);
  if (keep()) try { localStorage.setItem(KEY, '1'); } catch { /* storage unavailable */ }
} };
/** Whether the window was lost with unsaved changes since this was last asked. */
export function takeWindowLost(): boolean {
  try { const lost = localStorage.getItem(KEY) === '1'; localStorage.removeItem(KEY); return lost; } catch { return false; }
}
