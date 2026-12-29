// The clock and the identifiers of the browser.
import type { Clock, Ids } from '../../domain/shared/ports/secondary';

export const clock: Clock = {
  now: () => Date.now(),
  ticks: () => performance.now(),
  every(ms, run) {
    const timer = setInterval(run, ms);
    return () => clearInterval(timer);
  },
};

let last = 0;

export const ids: Ids = {
  next: () => ++last,
  unique: () => crypto.randomUUID(),
};
