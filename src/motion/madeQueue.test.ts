import { describe, expect, it, vi } from 'vitest';
import { ASK_AGAIN, NewestQueue, isDropped, isReplaced } from './madeQueue';
import { MADE_SUPERSEDED } from './makeTypes';
import { TAKEN_SUPERSEDED } from './takenTypes';

const replaced = { kind: 'cancelled', message: MADE_SUPERSEDED };
describe('NewestQueue: a request that the engine answers as replaced', () => {
  it('is asked again while it is the newest one', async () => {
    expect(TAKEN_SUPERSEDED).toBe(MADE_SUPERSEDED);
    const run = vi.fn().mockRejectedValueOnce(replaced).mockResolvedValue('made');
    await expect(new NewestQueue().ask(run)).resolves.toBe('made');
    expect(run).toHaveBeenCalledTimes(2);
  });
  it('is not asked again without end', async () => {
    const run = vi.fn().mockRejectedValue(replaced), queue = new NewestQueue();
    const error = await queue.ask(run).catch((reason: unknown) => reason);
    expect(isReplaced(error)).toBe(true);
    expect(run).toHaveBeenCalledTimes(1 + ASK_AGAIN);
    // The next request starts to count anew.
    run.mockClear();
    await queue.ask(run).catch(() => undefined);
    expect(run).toHaveBeenCalledTimes(1 + ASK_AGAIN);
  });
  it('is dropped when a newer one waits, or when the queue is emptied', async () => {
    const queue = new NewestQueue();
    let answer: (error: unknown) => void = () => undefined;
    const old = vi.fn(() => new Promise((_resolve, reject) => { answer = reject; }));
    const first = queue.ask(old).catch((reason: unknown) => reason);
    await vi.waitFor(() => expect(old).toHaveBeenCalled());
    const second = queue.ask(async () => 'newer');
    answer(replaced);
    expect(isDropped(await first)).toBe(true);
    expect(await second).toBe('newer');
    const third = queue.ask(old).catch((reason: unknown) => reason);
    await vi.waitFor(() => expect(old).toHaveBeenCalledTimes(2));
    queue.drop();
    answer(replaced);
    expect(isDropped(await third)).toBe(true);
    expect(old).toHaveBeenCalledTimes(2);
  });
  it('fails at once for any other reason', async () => {
    const run = vi.fn().mockRejectedValue({ message: 'It cannot be made.' });
    await expect(new NewestQueue().ask(run)).rejects.toEqual({ message: 'It cannot be made.' });
    expect(run).toHaveBeenCalledTimes(1);
  });
});
