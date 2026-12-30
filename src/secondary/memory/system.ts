// A clock that only moves when it is told to, and identifiers that count.
import type { Clock, Ids } from '../../domain/shared/ports/secondary';

export class MemoryClock implements Clock {
  #now = 1_000_000;
  #timers = new Set<{ at: number; ms: number; run: () => void }>();

  now = () => this.#now;
  ticks = () => this.#now;

  every(ms: number, run: () => void) {
    const timer = { at: this.#now + ms, ms, run };
    this.#timers.add(timer);
    return () => void this.#timers.delete(timer);
  }

  /** How many timers run: none is left once nothing needs one. */
  get running() {
    return this.#timers.size;
  }

  /** Lets `ms` go by: the timers run at their times, and what they start is waited for. */
  async pass(ms: number) {
    const end = this.#now + ms;
    for (;;) {
      const next = [...this.#timers].filter((timer) => timer.at <= end).sort((a, b) => a.at - b.at)[0];
      if (!next) break;
      this.#now = next.at;
      next.at += next.ms;
      next.run();
      await settled();
    }
    this.#now = end;
    await settled();
  }
}

/** Once what was started has gone as far as it can without the time moving. */
export const settled = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

export class MemoryIds implements Ids {
  #last = 0;
  next = () => ++this.#last;
  unique = () => `id-${++this.#last}`;
}
