import { useSyncExternalStore } from 'react';

/** `said`: a row that has to be prepared or made again, with a word about why. `refused`: one that a build refuses for another
 * reason, which is given. */
export type Mark = { said: string } | { refused: string };

/** What the app was told of some saved rows, by a name for each, for the session. Pages that show the rows follow it. */
export class SessionMarks {
  private readonly marked = new Map<string, Mark>();
  private readonly listeners = new Set<() => void>();
  private version = 0;
  /** When each row was last marked by what was done with it, counted in such marks; Infinity while that is under way. */
  private readonly settled = new Map<string, number>();
  private count = 0;
  /** Whether the row has to be prepared or made again. */
  has = (name: string) => 'said' in (this.marked.get(name) ?? {});
  /** What was said with that mark; '' without a mark or a word. */
  said = (name: string) => { const mark = this.marked.get(name); return mark && 'said' in mark ? mark.said : ''; };
  /** The other reason a build refuses the row for; '' without one. */
  refused = (name: string) => { const mark = this.marked.get(name); return mark && 'refused' in mark ? mark.refused : ''; };
  /** The answer of something done with this one row (it was prepared, made, shown). */
  mark(name: string, on: boolean, said = '') {
    this.settled.set(name, ++this.count);
    this.set(name, on ? { said } : null);
  }
  /** The answer about this one row that a build refuses it for another reason. */
  refuse(name: string, reason: string) {
    this.settled.set(name, ++this.count);
    this.set(name, { refused: reason });
  }
  /** Something is done with the row now: until its `mark` (or `release`) no answer about all rows changes it. */
  hold(name: string) { this.settled.set(name, Infinity); }
  release(name: string) { if (this.settled.get(name) === Infinity) this.settled.set(name, ++this.count); }
  /** Taken before a question about all rows; its answer gives it back to `tell`. */
  moment = () => this.count;
  /** The answer to a question about all rows asked at `moment`: a row marked since, or held, keeps what it has. */
  tell(name: string, mark: Mark | null, moment: number) {
    if ((this.settled.get(name) ?? 0) <= moment) this.set(name, mark);
  }
  private set(name: string, mark: Mark | null) {
    if (JSON.stringify(this.marked.get(name) ?? null) === JSON.stringify(mark)) return;
    if (mark) this.marked.set(name, mark); else this.marked.delete(name);
    this.version++;
    this.listeners.forEach(listener => listener());
  }
  /** Tests only. */
  forget() { this.marked.clear(); this.settled.clear(); this.version++; }
  private readonly listen = (listener: () => void) => { this.listeners.add(listener); return () => { this.listeners.delete(listener); }; };
  private readonly now = () => this.version;
  /** Draws the caller again when a mark is set or taken away. */
  use = () => useSyncExternalStore(this.listen, this.now);
}
