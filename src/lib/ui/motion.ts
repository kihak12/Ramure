/**
 * Motion durations for the transitions of Svelte, read from the tokens of `app.css`.
 * One source only: when the system asks for less animation, the tokens drop to 1 ms
 * and these transitions follow.
 */
function ms(token: string): number {
  const raw = getComputedStyle(document.documentElement).getPropertyValue(token).trim();
  const value = parseFloat(raw);
  if (Number.isNaN(value)) return 0;
  return raw.endsWith('ms') ? value : value * 1000;
}

/**
 * The curve of a CSS `cubic-bezier(x1, y1, x2, y2)`: the progress at a fraction of the time, for a
 * motion written in script frame by frame.
 */
export function cubicBezier(x1: number, y1: number, x2: number, y2: number): (t: number) => number {
  // One coordinate of the curve at its parameter s, from 0 to 1, its ends at 0 and 1.
  const at = (p1: number, p2: number, s: number) => 3 * p1 * s * (1 - s) ** 2 + 3 * p2 * s * s * (1 - s) + s ** 3;
  return (t) => {
    if (t <= 0) return 0;
    if (t >= 1) return 1;
    // The parameter whose x is t, by halving: x only grows with s, its points being within 0 and 1.
    let low = 0;
    let high = 1;
    for (let i = 0; i < 30; i++) {
      const s = (low + high) / 2;
      if (at(x1, x2, s) < t) low = s;
      else high = s;
    }
    return at(y1, y2, (low + high) / 2);
  };
}

/** The curve of a token such as `--ease`; a value that is not a `cubic-bezier()` gives a line. */
export function curve(value: string): (t: number) => number {
  const points = /^cubic-bezier\(([^)]*)\)$/.exec(value.trim())?.[1].split(',').map(Number);
  if (!points || points.length !== 4 || points.some(Number.isNaN)) return (t) => Math.min(1, Math.max(0, t));
  const [x1, y1, x2, y2] = points;
  return cubicBezier(x1, y1, x2, y2);
}

export const motion = {
  /** Hover, press, disappearance; the rest of the pointer before a lane stands out. */
  get fast(): number {
    return ms('--t-fast');
  },
  /** Appearance, folding of a section, reordering. */
  get med(): number {
    return ms('--t-med');
  },
  /** Long move. */
  get slow(): number {
    return ms('--t-slow');
  },
  /** The only curve, `--ease`, for a motion written frame by frame. */
  get ease(): (t: number) => number {
    return curve(getComputedStyle(document.documentElement).getPropertyValue('--ease'));
  },
};
