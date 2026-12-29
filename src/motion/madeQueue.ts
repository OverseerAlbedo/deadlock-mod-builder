/** One request at a time for the report or the preview of a clip the app makes: while one runs, only the newest
 * waiting request is kept (an older waiting one is answered with `DROPPED` and never sent), and an
 * answer that is not for the newest request asked is also answered with `DROPPED`; the page shows
 * nothing for it. The engine has one place for each kind of request in the whole app: a request of
 * another card can take it, and this one is then answered as superseded. While it is still the newest
 * of its queue it is asked again, `ASK_AGAIN` times at most (two cards could replace each other
 * without end), then it fails with `REPLACED`. */
// i18n-area: motion
import { shownReason } from '../components/Notifications';
import { m, t } from '../i18n';
import { isMessage } from './madeRows';
import { MADE_SUPERSEDED } from './makeTypes';

export const DROPPED = 'dropped';

export class DroppedError extends Error {
  constructor() { super(DROPPED); this.name = 'DroppedError'; }
}
export const isDropped = (error: unknown) => error instanceof DroppedError;
export const ASK_AGAIN = 3;
export const REPLACED = m('Other requests kept taking the place of this one.');
export class ReplacedError extends Error {
  constructor() { super(REPLACED); this.name = 'ReplacedError'; }
}
export const isReplaced = (error: unknown) => error instanceof ReplacedError;
/** The reason of a failed request in the interface language. */
export const queueReason = (error: unknown) => (isReplaced(error) ? t(REPLACED) : shownReason(error));

interface Waiting { id: number; run: () => Promise<unknown>; resolve: (value: unknown) => void; reject: (error: unknown) => void }

export class NewestQueue {
  private running = false;
  private waiting: Waiting | null = null;
  private latest = 0;
  /** Ask; the promise settles with the answer, or rejects with a DroppedError when a newer request came. */
  ask<T>(run: () => Promise<T>): Promise<T> {
    const id = ++this.latest;
    return new Promise<T>((resolve, reject) => {
      this.waiting?.reject(new DroppedError());
      this.waiting = { id, run, resolve: resolve as (value: unknown) => void, reject };
      this.next();
    });
  }
  /** Forget what was asked: a waiting request is dropped and a running one's answer too. */
  drop() {
    this.latest++;
    this.waiting?.reject(new DroppedError());
    this.waiting = null;
  }
  private next() {
    if (this.running || !this.waiting) return;
    const { id, run, resolve, reject } = this.waiting;
    this.waiting = null;
    this.running = true;
    const attempt = (left: number): Promise<unknown> => Promise.resolve().then(run).catch(error => {
      if (id !== this.latest || !isMessage(error, MADE_SUPERSEDED)) throw error;
      if (!left) throw new ReplacedError();
      return attempt(left - 1);
    });
    void attempt(ASK_AGAIN)
      .then(
        value => { if (id === this.latest) resolve(value); else reject(new DroppedError()); },
        error => { if (id === this.latest) reject(error); else reject(new DroppedError()); },
      )
      .finally(() => { this.running = false; this.next(); });
  }
}
