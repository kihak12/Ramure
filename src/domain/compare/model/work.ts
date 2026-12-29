// What a comparison computes, apart from the interface (guidelines, 9.29): the differences, who
// faces whom, what alone differs. Run by `compare.worker.ts`, or at once where no worker can start.
import { compare, type Comparison, type Options } from './diff.ts';

export interface Question {
  /** The number of the question: an answer to an older one is dropped. */
  id: number;
  left: string[];
  right: string[];
  options: Options;
  /** The size of the two texts, in characters. */
  size: number;
}

/** A question as it goes to the worker: each text whole, in lines joined by "\n". */
export interface Sent extends Omit<Question, 'left' | 'right'> {
  left: string;
  right: string;
}

export interface Answer {
  id: number;
  comparison: Comparison;
  /** For each line of a text: -2 the same, -1 facing a blank, else the line facing it. */
  partners: { left: Int32Array; right: Int32Array };
  /** What alone differs, when ignoring it would leave nothing. */
  onlyDiffers: 'whitespace' | 'case' | 'both' | null;
  /** No difference, and the same characters too. */
  exact: boolean;
}

/** Past this size, what alone differs is not looked for: it would take as long again. */
const MAX_ONLY = 2_000_000;

export function work({ id, left, right, options, size }: Question): Answer {
  const comparison = compare(left, right, options);
  let onlyDiffers: Answer['onlyDiffers'] = null;
  if (comparison.differences.length && size <= MAX_ONLY) {
    const none = (o: Options) => !compare(left, right, o).differences.length;
    if (!options.whitespace && none({ ...options, whitespace: true })) onlyDiffers = 'whitespace';
    else if (!options.case && none({ ...options, case: true })) onlyDiffers = 'case';
    else if (!options.whitespace && !options.case && none({ whitespace: true, case: true })) onlyDiffers = 'both';
  }
  const exact = !comparison.differences.length && (!(options.whitespace || options.case) || left.join('\n') === right.join('\n'));
  const partners = { left: new Int32Array(left.length).fill(-2), right: new Int32Array(right.length).fill(-2) };
  for (const d of comparison.differences) {
    for (const r of d.rows) {
      if (r.a !== null) partners.left[r.a] = r.b ?? -1;
      if (r.b !== null) partners.right[r.b] = r.a ?? -1;
    }
  }
  return { id, comparison, partners, onlyDiffers, exact };
}
