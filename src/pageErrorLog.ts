import type { LogEntry } from './models';

/** The user's profile folder is not shown in a log, which is shared (as `privacy::scrub` does for the session log). */
const scrub = (text: string) => text.replace(/([a-z]:(?:\\{1,2}|\/)users(?:\\{1,2}|\/))[^\\/:*?"<>|\r\n]+/gi, '$1<you>');

/** The log line of an error that stopped a page or a bar: its message and the components it came from, nothing of the project.
 * It stands after the last entry of `entries`; null when the same line is there already. */
export function pageErrorEntry(entries: readonly LogEntry[], place: string, cause: unknown, where: string, now = new Date()): LogEntry | null {
  const message = scrub([`Stopped because of an error (${place}): ${cause instanceof Error ? cause.message : String(cause)}`, where.replace(/^\s*\n/, '').trimEnd()].filter(Boolean).join('\n'));
  if (entries.some(entry => entry.level === 'error' && entry.message === message)) return null;
  // Between the back end's numbers, which are whole: its next entry stands after it.
  return { sequence: (entries.at(-1)?.sequence ?? -1) + 1 / 1024, timestamp_utc: now.toISOString(), level: 'error', message };
}
/** The message as the back end writes it (page_errors.rs `page_error_line`): one line, cut at 4,000 characters. */
function writtenLine(message: string): string {
  const line = message.split(/[\n\r]/).map(part => part.trim()).filter(Boolean).join(' | ').replace(/\p{Cc}/gu, ' ');
  const characters = [...line];
  return characters.length > 4000 ? `${characters.slice(0, 4000).join('')}...` : line;
}
const own = (entry: LogEntry) => !Number.isInteger(entry.sequence);
/** `entries` without the window's own entries that the back end has written too. */
export function withoutTwice(entries: LogEntry[]): LogEntry[] {
  if (!entries.some(own)) return entries;
  const written = entries.filter(entry => !own(entry) && entry.message.includes('Stopped because of an error'));
  return entries.filter(entry => !own(entry) || !written.some(other => other.message.includes(writtenLine(entry.message))));
}
/** The entries that only the window made, as the session log's text writes a line; not those that `text` holds already. */
export const ownLogText = (entries: readonly LogEntry[], text = '') => entries.filter(entry => own(entry) && !text.includes(writtenLine(entry.message))).map(entry => `${entry.timestamp_utc}  ${entry.message}\n`).join('');

/** The messages sent to the back end's log: each once, as in the list. */
const sent = new Set<string>();
/** Writes the error into the back end's log too, which "Save complete log…" saves. `write` may be missing or fail: a page
 * that stopped must not stop again over its log. */
export function sendPageError(write: ((message: string) => Promise<unknown>) | undefined, place: string, cause: unknown, where: string) {
  try {
    const message = pageErrorEntry([], place, cause, where)!.message;
    if (sent.has(message)) return;
    sent.add(message);
    Promise.resolve(write?.(message)).catch(() => undefined);
  } catch { /* the window's own list and Notifications have it */ }
}
/** Tests: forget what was sent. */
export function forgetSentPageErrors() { sent.clear(); }
