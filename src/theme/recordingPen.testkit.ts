/** For tests: a 2D context that records what is drawn (method calls and property changes), so drawing
 * is checked without pixels. */
import type { Pen } from './backdropEffects';

export interface Call { name: string; args: unknown[] }
export function recordingPen(): {pen: Pen; calls: Call[]} {
  const calls: Call[] = [];
  const gradient = {addColorStop: (...args: unknown[]) => { calls.push({name: 'addColorStop', args}); }};
  const pen = new Proxy({} as Record<string, unknown>, {
    get: (target, key: string) => key in target ? target[key] : (...args: unknown[]) => { calls.push({name: key, args}); return key.startsWith('create') ? gradient : undefined; },
    set: (target, key: string, value) => { target[key] = value; calls.push({name: `set ${key}`, args: [value]}); return true; },
  });
  return {pen: pen as unknown as Pen, calls};
}
