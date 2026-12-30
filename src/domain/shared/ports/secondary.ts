// What every context may need from outside.

export interface Clock {
  /** Now, in milliseconds since the epoch. */
  now(): number;
  /** Milliseconds from a point that does not move: to measure how long something takes, since the
   *  time of the system may be set meanwhile. */
  ticks(): number;
  /** Runs `run` every `ms` milliseconds. Answers with how to stop. */
  every(ms: number, run: () => void): () => void;
}

export interface Ids {
  /** A number that this window has not given yet. */
  next(): number;
  /** An identifier that no other window makes either. */
  unique(): string;
}
