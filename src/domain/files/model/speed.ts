// The speed of a transfer and the time it has left (guidelines, 9.24, "Transfers"). The speed is
// measured on the bytes of the last seconds: it follows a change of pace without flickering.

import { size } from './sizes.ts';

/** The span the speed is measured over. */
export const SPAN = 3000;
/** Less than this measured: no speed yet. */
export const FIRST = 1000;
/** Without a byte or a file for this long, a copy is stalled. */
export const STALL = 5000;
/** The time left is said once the copy has run this long. */
export const SETTLE = 5000;

/** What the row of a transfer says of its pace, at a moment. */
export interface Pace {
  /** Bytes per second over the last seconds; null before the first second. */
  rate: number | null;
  /** No byte and no file for 5 seconds. */
  stalled: boolean;
  /** Seconds left at this pace; null before 5 seconds of copying, or while stalled. */
  left: number | null;
}

/**
 * The bytes and the files a copy has done, as they come, at the times they come (in ms, from
 * `performance.now()`). Counting is not timed: the first sample is the start of the copy.
 */
export class Meter {
  #samples: { at: number; bytes: number }[] = [];
  #start = 0;
  #moved = 0;
  #files = 0;

  add(at: number, bytes: number, files: number) {
    const last = this.#samples.at(-1);
    if (!last) {
      this.#start = at;
      this.#moved = at;
    } else if (bytes !== last.bytes || files !== this.#files) {
      this.#moved = at;
    }
    this.#files = files;
    this.#samples.push({ at, bytes });
    // The samples of the span, and the last one before it, from which the span is measured.
    while (this.#samples.length > 2 && this.#samples[1].at <= at - SPAN) this.#samples.shift();
  }

  /** How long the copy has run, at `now`; 0 before its first sample. */
  elapsed(now: number): number {
    return this.#samples.length ? now - this.#start : 0;
  }

  /** The pace at `now`, `total` being the bytes the copy has to do. */
  pace(now: number, total: number): Pace {
    const last = this.#samples.at(-1);
    if (!last || now - this.#start < FIRST) return { rate: null, stalled: false, left: null };
    const stalled = now - this.#moved >= STALL;
    // The bytes done since the last sample at the start of the span or before it. No sample comes
    // while nothing moves, so the span reaches `now`, and the speed falls as it should.
    const from = Math.max(this.#start, now - SPAN);
    let base = this.#samples[0];
    for (const sample of this.#samples) if (sample.at <= from) base = sample;
    const rate = now > base.at ? Math.max(0, (last.bytes - base.bytes) / ((now - base.at) / 1000)) : 0;
    const left = !stalled && rate > 0 && now - this.#start >= SETTLE ? Math.max(0, total - last.bytes) / rate : null;
    return { rate, stalled, left };
  }
}

/** "24.3 MB/s". */
export function speed(rate: number): string {
  return `${size(Math.round(rate))}/s`;
}

const UNITS: Record<string, string> = { B: 'bytes', kB: 'kilobytes', MB: 'megabytes', GB: 'gigabytes', TB: 'terabytes' };

/** What a screen reader says of a speed: "24.3 megabytes per second". */
export function spokenSpeed(rate: number): string {
  const [value, unit] = size(Math.round(rate)).split(' ');
  return `${value} ${UNITS[unit] ?? unit} per second`;
}

/** What a screen reader says of a pace: "24.3 megabytes per second, about 40 seconds left". */
export function spokenPace(rate: number, left: number | null): string {
  const after = left === null ? '' : `, ${timeLeft(left).replace(/^./, (c) => c.toLowerCase())}`;
  return `${spokenSpeed(rate)}${after}`;
}

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`;

/** "About 40 seconds left", "About 3 minutes left", "About 1 hour 10 minutes left". */
export function timeLeft(seconds: number): string {
  if (seconds < 10) return 'A few seconds left';
  if (seconds < 57.5) return `About ${Math.round(seconds / 5) * 5} seconds left`;
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `About ${plural(minutes, 'minute')} left`;
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return `About ${plural(hours, 'hour')}${rest ? ` ${plural(rest, 'minute')}` : ''} left`;
}

/** How long a copy took: "59 seconds", "1 minute 12 seconds", "1 hour 3 minutes". */
export function took(ms: number): string {
  const seconds = Math.max(1, Math.round(ms / 1000));
  if (seconds < 60) return plural(seconds, 'second');
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${plural(minutes, 'minute')}${seconds % 60 ? ` ${plural(seconds % 60, 'second')}` : ''}`;
  const hours = Math.floor(minutes / 60);
  return `${plural(hours, 'hour')}${minutes % 60 ? ` ${plural(minutes % 60, 'minute')}` : ''}`;
}
