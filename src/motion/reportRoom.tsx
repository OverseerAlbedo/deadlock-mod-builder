import { useEffect, useRef, type ReactNode } from 'react';

/** The lines a card draws from the engine's report, while the report of another choice is read: they
 * are not true any more, so they are not seen (nor read out), but they stay in their place. What lies
 * below them, buttons too, does not move up and back with every click. */
export const UNSEEN = { visibility: 'hidden' } as const;
/** `value`, or while `waiting` the last one drawn before (null when there was none). */
export function useBefore<Value>(value: Value, waiting: boolean): Value {
  const last = useRef(value);
  useEffect(() => { if (!waiting) last.current = value; });
  return waiting ? last.current : value;
}
/** A line of the report that keeps its place, unseen, while the next report is read. */
export function KeptLine({ line, waiting, children }: { line: string; waiting: boolean; children: (line: string) => ReactNode }) {
  const shown = useBefore(line, waiting);
  return shown ? <div style={waiting ? UNSEEN : undefined}>{children(shown)}</div> : null;
}
