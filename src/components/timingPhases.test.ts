import { describe, expect, it } from 'vitest';
import type { TimingReport, TimingStep } from '../models';
import { PHASES, PHASE_OF, SHARED_STEPS, shortDuration, summarize, utcNs } from './timingPhases';
import { STEP_TEMPLATES } from './stepNames';

const at = (seconds: number) => new Date(Date.UTC(2026, 11, 5, 14, 0, 0) + seconds * 1000).toISOString().replace('Z', '000Z');
/** A step that starts `from` seconds into the run and lasts `length` seconds. */
function timed(id: string, name: string, from: number, length: number, extra: Partial<TimingStep> = {}): TimingStep {
  return {id, name, parent_id: null, status: 'succeeded', started_utc: at(from), finished_utc: at(from + length), inclusive_ns: length * 1e9, exclusive_ns: length * 1e9, error: null, reason: null, ...extra};
}
const run = (steps: TimingStep[], total: number, extra: Partial<TimingReport> = {}): TimingReport =>
  ({schema_version: 1, operation: 'Build project', run_id: 'run', started_utc: at(0), finished_utc: at(total), status: 'succeeded', total_ns: total * 1e9, steps, events: [], ...extra});

describe('Summary numbers', () => {
  it('use one shorter style', () => {
    expect(shortDuration(53.64e9)).toBe('53.6 s');
    expect(shortDuration(145.67e9)).toBe('2m 25.7s');
    expect(shortDuration(59.96e9)).toBe('1m 0.0s');
    expect(shortDuration(0.24e9)).toBe('240 ms');
    expect(shortDuration(100)).toBe('<1 ms');
    expect(shortDuration(0)).toBe('0 ms');
    expect(shortDuration(NaN)).toBe('Unavailable');
  });
  it('read the report times below a microsecond', () => {
    expect(Math.abs(utcNs('2026-12-05T04:28:26.428197800Z')! - utcNs('2026-12-05T04:28:26Z')! - 428197800)).toBeLessThan(1000);
    expect(utcNs(undefined)).toBeNull();
    expect(utcNs('yesterday')).toBeNull();
  });
});

describe('the phase table', () => {
  it('names only steps the back end has, and only known phases', () => {
    const known = new Set<string>(STEP_TEMPLATES);
    const ids = new Set(PHASES.map(item => item.id));
    expect(Object.keys(PHASE_OF).filter(name => !known.has(name))).toEqual([]);
    expect(Object.keys(SHARED_STEPS).filter(name => !known.has(name))).toEqual([]);
    expect([...Object.values(PHASE_OF), ...Object.values(SHARED_STEPS)].filter(id => !ids.has(id))).toEqual([]);
    expect(Object.keys(SHARED_STEPS).filter(name => name in PHASE_OF)).toEqual([]);
  });
  it('spans phases from first start to last finish, never adding overlapping steps, and finds the unmeasured time', () => {
    const summary = summarize(run([
      timed('a', 'Save project before build', 0, 1),
      timed('b', 'Analyze replacement', 1, 50),
      timed('c', 'Analyze original model', 4, 10),
      timed('d', 'Build materials', 51, 100),
      timed('e', 'Validate compiled skeleton and meshes', 151, 20),
      timed('f', 'Validate frozen models and components', 171, 10),
      timed('g', 'Validate compiled skeleton and meshes', 175, 10),
      timed('h', 'A step from a newer back end', 185, 5),
      timed('i', 'Save final project state', 220, 2),
    ], 222));
    expect(summary.phases.map(item => [item.phase.id, item.steps.length, item.span! / 1e9])).toEqual([['analyze', 3, 51], ['compile', 2, 120], ['package', 3, 51], ['other', 1, 5]]);
    expect(summary.phaseOf.get('e')!.id).toBe('compile');
    expect(summary.phaseOf.get('g')!.id).toBe('package');
    expect(summary.notMeasured! / 1e9).toBe(30);
    expect(summary.phases.map(item => [item.phase.id, item.share! / 1e9])).toEqual([['analyze', 51], ['compile', 120], ['package', 16], ['other', 5]]);
    expect(summary.phases.reduce((sum, item) => sum + item.share!, 0) + summary.notMeasured!).toBe(summary.total);
    expect(summary.pieces.map(piece => [piece.phase?.id ?? null, (piece.to - piece.from) / 1e9])).toEqual([['analyze', 51], ['compile', 120], ['package', 14], ['other', 5], [null, 30], ['package', 2]]);
  });
  it('lets a running step reach the time so far', () => {
    const summary = summarize(run([timed('a', 'Build materials', 0, 3), timed('b', 'Compile model', 3, 0, {status: 'running', finished_utc: null})], 9, {status: 'running', finished_utc: null}));
    expect(summary.running).toBe(true);
    expect(summary.phases[0].running).toBe(true);
    expect(summary.phases[0].span! / 1e9).toBe(9);
    expect(summary.notMeasured).toBe(0);
  });
  it('draws no times for a report without start times', () => {
    const summary = summarize(run([{...timed('a', 'Compile model', 0, 4), started_utc: undefined as unknown as string}], 5));
    expect(summary.timed).toBe(false);
    expect(summary.phases[0].span).toBeNull();
    expect(summary.notMeasured).toBeNull();
    expect(summary.pieces).toEqual([]);
  });
});
