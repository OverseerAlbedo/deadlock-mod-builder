/** Settings → General → App volume: how loud the app itself plays sounds, 0 to 100 %.
 *
 * Output only. It is an interface preference kept on this PC (`localStorage`, like the Simple/Expert
 * mode), never a project value: it does not reach a sound's own Volume edit, a saved project or a
 * built file. Every sound the app plays goes through `appOutput(context)`, one master gain per audio
 * context in front of the speakers, so a change is heard at once, also by a sound that is playing. */
import { useSyncExternalStore } from 'react';

export const APP_VOLUME_KEY = 'dmb.appVolume';
export const DEFAULT_APP_VOLUME = 100;

/** A whole percent from 0 to 100; anything unreadable is the default. */
export function clampAppVolume(value: unknown): number {
  if (value === null || value === undefined || value === '') return DEFAULT_APP_VOLUME;
  const number = Number(value);
  if (!Number.isFinite(number)) return DEFAULT_APP_VOLUME;
  return Math.round(Math.min(100, Math.max(0, number)));
}

// The value of this session when the PC's storage cannot be written.
let unsaved: number | null = null;

/** The saved app volume in percent (100 when nothing is saved). */
export function appVolume(): number {
  if (unsaved !== null) return unsaved;
  try { return clampAppVolume(localStorage.getItem(APP_VOLUME_KEY)); } catch { return DEFAULT_APP_VOLUME; }
}

const listeners = new Set<() => void>();
const masters = new Map<BaseAudioContext, GainNode>();
/** Seconds the master gain takes to follow a change (no click while the slider moves). */
const FOLLOW = 0.015;

/** Saves the app volume at once and applies it to every sound that is playing. */
export function setAppVolume(value: number) {
  const next = clampAppVolume(value);
  try { localStorage.setItem(APP_VOLUME_KEY, String(next)); unsaved = null; } catch { unsaved = next; }
  for (const [context, master] of masters) master.gain.setTargetAtTime(next / 100, context.currentTime, FOLLOW);
  for (const listener of listeners) listener();
}

/** Where a sound of the app connects instead of `context.destination`: the context's master gain
 * at the app volume (made on first use, then the same node). */
export function appOutput(context: BaseAudioContext): AudioNode {
  let master = masters.get(context);
  if (!master) {
    master = context.createGain();
    master.gain.value = appVolume() / 100;
    master.connect(context.destination);
    masters.set(context, master);
  }
  return master;
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}
/** The app volume for the Settings slider, and how to change it. */
export function useAppVolume(): [number, (value: number) => void] {
  const value = useSyncExternalStore(subscribe, appVolume, () => DEFAULT_APP_VOLUME);
  return [value, setAppVolume];
}

/** Tests: forget the kept masters (each test file makes its own audio contexts). */
export function forgetAppOutput() {
  masters.clear();
  unsaved = null;
}
