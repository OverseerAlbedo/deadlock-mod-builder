// Which notices before changes that reach beyond the hero were accepted on this PC (ReachNotice.tsx).
// One accept per kind of reach, kept in this PC's storage; Settings → "Show these notices again"
// forgets them all. A storage that cannot be read or written counts as nothing accepted this
// session, and an accept still opens the section until the app closes.
import { useSyncExternalStore } from 'react';
import type { BadgeKind } from './reach';

/** The storage key: a JSON list of the accepted kinds. */
export const NOTICES_ACCEPTED = 'dmb.reachNoticesAccepted';

let fallback: BadgeKind[] = [];
const listeners = new Set<() => void>();
let snapshot: string | null = null;

function read(): BadgeKind[] {
  try {
    const raw = localStorage.getItem(NOTICES_ACCEPTED);
    const value: unknown = raw ? JSON.parse(raw) : [];
    return Array.isArray(value) ? value.filter((v): v is BadgeKind => typeof v === 'string') : [];
  } catch {
    return fallback;
  }
}
function write(kinds: BadgeKind[]) {
  fallback = kinds;
  try {
    if (kinds.length) localStorage.setItem(NOTICES_ACCEPTED, JSON.stringify(kinds));
    else localStorage.removeItem(NOTICES_ACCEPTED);
  } catch { /* storage unavailable: kept for this session */ }
  snapshot = null;
  listeners.forEach(listener => listener());
}
function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}
function current(): string {
  if (snapshot === null) snapshot = JSON.stringify([...new Set(read())].sort());
  return snapshot;
}

/** The kinds accepted on this PC. */
export function acceptedNotices(): BadgeKind[] { return JSON.parse(current()) as BadgeKind[]; }
/** Accept the notice of `kind` on this PC (once; it stays until Settings shows the notices again). */
export function acceptNotice(kind: BadgeKind) {
  const kinds = acceptedNotices();
  if (!kinds.includes(kind)) write([...kinds, kind]);
}
/** Settings → "Show these notices again": every notice shows again until it is accepted. */
export function showNoticesAgain() { write([]); }
/** Forget what this module holds (tests: after clearing the storage). */
export function forgetReachNotices() { fallback = []; snapshot = null; }

/** The accepted kinds, re-rendering when an accept or Settings changes them. */
export function useAcceptedNotices(): BadgeKind[] {
  const value = useSyncExternalStore(subscribe, current, current);
  return JSON.parse(value) as BadgeKind[];
}
