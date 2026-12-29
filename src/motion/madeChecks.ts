import { useEffect, useState } from 'react';
import { api } from '../api';
import { isFileGone } from '../extras/goneFiles';
import type { Project, ResourceReplacement } from '../models';
import { SessionMarks } from '../sessionMarks';
import { madeOf } from './madeRows';

/** Clips made from an animation that a build would refuse (`NOT_MADE`): not made yet, or the animation file, its animation
 * or the prepared model changed since. Told by `useRowStates`, by making the clip and by the report its card asks for. */
export const madeAgain = new SessionMarks();
/** What a made clip is made from: the other options of the row change nothing about whether it is made. Null for another row. */
export function madeName(project: Project, row: ResourceReplacement | null | undefined): string | null {
  const made = madeOf(row);
  return made && row?.source ? JSON.stringify([project.id, project.dmx, row.source, made.action, made.mode]) : null;
}
/** The one clip that is made: why it cannot be made or built is said of it alone, whatever other clips are made from the same animation. */
export function clipName(project: Project, row: ResourceReplacement | null | undefined): string | null {
  const name = madeName(project, row);
  return name === null ? null : JSON.stringify([name, (row?.target ?? '').toLowerCase()]);
}
export function mustMakeAgain(project: Project, row: ResourceReplacement | null | undefined) { const name = madeName(project, row); return name !== null && madeAgain.has(name); }
/** The reason a build refuses the clip for where making it again would not help; '' without one. */
export function clipRefused(project: Project, row: ResourceReplacement | null | undefined) { const name = clipName(project, row); return name === null ? '' : madeAgain.refused(name); }
/** What the engine answered of this clip: made, or to be made again. Either way it is not refused. */
export function markMakeAgain(project: Project, row: ResourceReplacement, must: boolean) {
  const name = madeName(project, row), clip = clipName(project, row);
  if (name) madeAgain.mark(name, must);
  if (clip) madeAgain.mark(clip, false);
}
/** The clip's own card was told that it cannot be made at all. */
export function markRefused(project: Project, row: ResourceReplacement, reason: string) { const clip = clipName(project, row); if (clip) madeAgain.refuse(clip, reason); }
export const useMakeAgain = madeAgain.use;
/** Tests only. */
export const forgetMakeAgain = () => madeAgain.forget();

/** Counts how often `source` changed: when the window is back its size and time are looked at, with those of the files a glTF
 * names. Where they cannot be told every return counts, so the engine is asked. */
export function useFileChanges(source: string): number {
  const [changes, setChanges] = useState(0);
  useEffect(() => {
    if (!source) return;
    let live = true, known: string | null | undefined;
    const look = async () => { try { const [found] = await api.fileStamps([source], 'prop'); return found ? `${found.len}:${found.modified_ms}` : null; } catch { return null; } };
    void look().then(now => { if (live && known === undefined) known = now; });
    const back = () => void look().then(now => {
      if (!live) return;
      const before = known;
      known = now;
      if (now ? before !== undefined && now !== before : !isFileGone(source)) setChanges(value => value + 1);
    });
    window.addEventListener('focus', back);
    return () => { live = false; window.removeEventListener('focus', back); };
  }, [source]);
  return changes;
}
