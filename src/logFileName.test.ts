import { describe, expect, it } from 'vitest';
import { logFileName } from './logFileName';

describe('the name offered for a saved log', () => {
  it('carries the local date and time, to the minute', () => {
    expect(logFileName(new Date(2026, 2, 4, 5, 6, 7))).toBe('deadlock-build-2026-03-04-0506.log');
    expect(logFileName(new Date(2026, 10, 23, 17, 45, 0))).toBe('deadlock-build-2026-11-23-1745.log');
  });
});
