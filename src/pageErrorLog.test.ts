import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it, vi } from 'vitest';
import type { LogEntry } from './models';
import { forgetSentPageErrors, ownLogText, pageErrorEntry, sendPageError, withoutTwice } from './pageErrorLog';

const entry = (sequence: number): LogEntry => ({ sequence, timestamp_utc: 't', level: 'info', message: `line ${sequence}` });
const now = new Date('2026-01-02T03:04:05Z'), stack = '\n    at Broken\n    at Page\n';

it('stands after the last entry and before the next one, with the message and the components', () => {
  const made = pageErrorEntry([entry(0), entry(1)], 'logs', new Error('x is undefined'), stack, now)!;
  expect(made).toEqual({ sequence: expect.any(Number), timestamp_utc: now.toISOString(), level: 'error', message: 'Stopped because of an error (logs): x is undefined\n    at Broken\n    at Page' });
  expect([entry(2), made, entry(1)].sort((a, b) => a.sequence - b.sequence)).toEqual([entry(1), made, entry(2)]);
  const second = pageErrorEntry([entry(1), made], 'motion', 'plain text', '', now)!;
  expect(second.sequence).toBeGreaterThan(made.sequence); expect(second.sequence).toBeLessThan(2); expect(second.message).toBe('Stopped because of an error (motion): plain text');
  expect(ownLogText([entry(1), made, second, entry(2)])).toBe(`${now.toISOString()}  ${made.message}\n${now.toISOString()}  ${second.message}\n`);
  expect(pageErrorEntry([], 'logs', new Error('x'), '', now)!.sequence).toBeLessThan(0);
});
it('writes the same error once', () => {
  const made = pageErrorEntry([entry(1)], 'logs', new Error('x'), stack, now)!;
  expect(pageErrorEntry([entry(1), made, entry(2)], 'logs', new Error('x'), stack)).toBeNull();
  expect(pageErrorEntry([entry(1), made], 'motion', new Error('x'), stack)).not.toBeNull();
});
it('hides the profile folder', () => {
  for (const path of ['C:\\Users\\sample\\a.blend', 'c:/users/sample/a.blend', 'C:\\\\Users\\\\sample\\\\a'])
    expect(pageErrorEntry([], 'logs', new Error(`no file ${path}`), '')!.message).toMatch(/users[\\/]+<you>[\\/]+a/i);
});
it('stands once where the back end wrote the same line', () => {
  // The back end keeps the message as one line (page_errors.rs `page_error_line`).
  const made = pageErrorEntry([entry(1)], 'logs', new Error('x'), stack, now)!, line = 'Stopped because of an error (logs): x | at Broken | at Page';
  const written: LogEntry = { ...made, sequence: 2, message: line };
  expect(withoutTwice([entry(1), made, written, entry(3)])).toEqual([entry(1), written, entry(3)]);
  expect(withoutTwice([entry(1), made, entry(3)])).toEqual([entry(1), made, entry(3)]);
  expect(ownLogText([entry(1), made], `t  ${line}\n`)).toBe(''); expect(ownLogText([entry(1), made], 't  line 1\n')).toContain(made.message);
});
it('knows the back end\'s line of a message with other control characters, and of one that was cut', () => {
  const once = (message: string, line: string) => {
    const made = pageErrorEntry([entry(1)], 'logs', new Error(message), '', now)!, written = { ...made, sequence: 2, message: `${line}\n` };
    expect(withoutTwice([entry(1), made, written])).toEqual([entry(1), written]);
  };
  once('a\r\n\n\tb\u0007c\n', 'Stopped because of an error (logs): a | b c');
  const start = 'Stopped because of an error (logs): ';
  once('字'.repeat(4000 - start.length), start + '字'.repeat(4000 - start.length));
  once('😀'.repeat(4001 - start.length), start + '😀'.repeat(4000 - start.length) + '...');
});
it('is sent by a command that the back end has under the same name and with the same value', () => {
  const read = (path: string) => readFileSync(resolve(process.cwd(), path), 'utf8');
  const [, name, value] = /logPageError:[^\n]*invoke<void>\('(\w+)',\s*\{\s*(\w+)\s*\}\)/.exec(read('src/api.ts'))!;
  const handlers = /generate_handler!\[([\s\S]*?)\n\s*\]\)/.exec(read('src-tauri/src/desktop.rs'))![1];
  const path = new RegExp(`crate::(\\w+)::commands::${name}\\b`).exec(handlers);
  expect(path).not.toBeNull();
  expect(read(`src-tauri/src/${path![1]}.rs`)).toMatch(new RegExp(`#\\[tauri::command\\]\\s*pub fn ${name}\\([^)]*State<[^)]*\\b${value}: String\\)`));
});
it('sends each error once, without the profile folder, and swallows every failure', async () => {
  forgetSentPageErrors(); const write = vi.fn(async (_message: string) => undefined);
  sendPageError(write, 'logs', new Error('no file C:\\Users\\sample\\a'), stack); sendPageError(write, 'logs', new Error('no file C:\\Users\\sample\\a'), stack);
  expect(write).toHaveBeenCalledExactlyOnceWith('Stopped because of an error (logs): no file C:\\Users\\<you>\\a\n    at Broken\n    at Page');
  // Refused, thrown at once, and a back end without the command: an unhandled rejection would fail this run.
  sendPageError(vi.fn(async () => { throw new Error('no log'); }), 'motion', 'a', ''); sendPageError(() => { throw new Error('no log'); }, 'motion', 'b', ''); sendPageError(undefined, 'motion', 'c', '');
  await new Promise(done => setTimeout(done));
});
