import { afterEach, expect, it, vi } from 'vitest';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke, isTauri: () => true }));
import { api } from './api';
import type { Project } from './models';

afterEach(() => invoke.mockReset());

it('gives a list the backend counted as the array itself, with the number of files that could not be read', async () => {
  for (const [ask, command] of [[() => api.heroes(true), 'get_heroes'], [() => api.takenClipHeroes({} as Project), 'taken_clip_heroes']] as const) {
    invoke.mockResolvedValueOnce({ rows: [{ name: 'One' }], unread: 2 });
    const list = await ask();
    expect(invoke.mock.lastCall?.[0]).toBe(command);
    expect(Array.isArray(list)).toBe(true);
    expect([...list]).toEqual([{ name: 'One' }]);
    expect(list.unread).toBe(2);
  }
});
