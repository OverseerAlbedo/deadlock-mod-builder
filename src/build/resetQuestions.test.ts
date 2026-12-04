import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { askResetTwice, RESET_GAP_MS, setResetGap } from './resetQuestions';

const api = vi.hoisted(() => ({ logResetQuestion: vi.fn() }));
vi.mock('../api', () => ({ api }));
const dialog = vi.hoisted(() => ({ ask: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask: dialog.ask }));

const logged = () => api.logResetQuestion.mock.calls.map(call => call.join(' '));

beforeEach(() => {
  vi.clearAllMocks();
  setResetGap(null);
  api.logResetQuestion.mockResolvedValue(undefined);
  dialog.ask.mockResolvedValue(true);
});
afterEach(() => { vi.useRealTimers(); setResetGap(null); });

describe('Reset all to default…: the two questions', () => {
  it('asks the first, then the second with its own title, and logs each question asked and answered', async () => {
    setResetGap(0);
    const second = vi.fn(async () => 'Are you sure? 2 pictures go back.');
    expect(await askResetTwice('map', 'First words.', second)).toBe(true);
    expect(dialog.ask.mock.calls.map(call => [call[0], call[1].title])).toEqual([
      ['First words.', 'Reset all to default'],
      ['Are you sure? 2 pictures go back.', 'Reset all to default: are you sure?'],
    ]);
    expect(second).toHaveBeenCalledTimes(1);
    expect(logged()).toEqual(['map first asked', 'map first yes', 'map second asked', 'map second yes']);
  });

  it('opens the second question no sooner than 700 ms after the first was answered, the counting inside that wait', async () => {
    expect(RESET_GAP_MS).toBe(700);
    vi.useFakeTimers();
    const second = vi.fn(async () => { await vi.advanceTimersByTimeAsync(200); return 'Sure?'; });
    const done = askResetTwice('items', 'First.', second);
    await vi.advanceTimersByTimeAsync(0);
    expect(dialog.ask).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(498);
    expect(dialog.ask).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(2);
    expect(dialog.ask).toHaveBeenCalledTimes(2);
    expect(await done).toBe(true);
  });

  it('stops at a no, a closed or other answer, and a question that cannot be shown, and logs which', async () => {
    setResetGap(0);
    dialog.ask.mockResolvedValueOnce(false);
    expect(await askResetTwice('items', 'First.', async () => 'Sure?')).toBe(false);
    dialog.ask.mockResolvedValueOnce(true).mockResolvedValueOnce(null);
    expect(await askResetTwice('items', 'First.', async () => 'Sure?')).toBe(false);
    dialog.ask.mockResolvedValueOnce(true).mockRejectedValueOnce(new Error('no dialog'));
    expect(await askResetTwice('map', 'First.', async () => 'Sure?')).toBe(false);
    expect(logged()).toEqual([
      'items first asked', 'items first no',
      'items first asked', 'items first yes', 'items second asked', 'items second no',
      'map first asked', 'map first yes', 'map second asked', 'map second not_shown',
    ]);
  });

  it('asks no second question when its words cannot be had, and runs one reset at a time', async () => {
    setResetGap(0);
    expect(await askResetTwice('map', 'First.', async () => null)).toBe(false);
    expect(dialog.ask).toHaveBeenCalledTimes(1);
    let release: (value: unknown) => void = () => undefined;
    dialog.ask.mockImplementationOnce(() => new Promise(resolve => { release = resolve; }));
    const one = askResetTwice('map', 'First.', async () => 'Sure?');
    expect(await askResetTwice('map', 'First.', async () => 'Sure?')).toBe(false);
    await vi.waitFor(() => expect(dialog.ask).toHaveBeenCalledTimes(2));
    release(true);
    expect(await one).toBe(true);
    expect(dialog.ask).toHaveBeenCalledTimes(3);
  });

  it('still asks when the log line cannot be written', async () => {
    setResetGap(0);
    api.logResetQuestion.mockRejectedValue(new Error('no log'));
    expect(await askResetTwice('items', 'First.', async () => 'Sure?')).toBe(true);
  });
});
