// Copying a difference from one text to the other (guidelines, 9.29): the changes that put the
// lines of one side in place of those of the other. Pure, so that `npm test` reads it as it is.
import type { Difference } from './diff';

/** What a copy needs of the text it changes: its lines, from 1, as CodeMirror's `Text` has them. */
export interface Doc {
  readonly lines: number;
  readonly length: number;
  line(n: number): { from: number; to: number };
}

/** Lines `from` to `to` (excluded), from 0, of the text changed, give way to `lines`. */
export interface Copy {
  from: number;
  to: number;
  lines: string[];
}

/** A change of the text, in its characters before any change. */
export interface Change {
  from: number;
  to: number;
  insert: string;
}

/** The copy of difference `d` to side `to`, the lines of the other side given by `slice`. */
export function copyOf(d: Difference, to: 'left' | 'right', slice: (from: number, to: number) => string[]): Copy {
  return to === 'right' ? { from: d.fromB, to: d.toB, lines: slice(d.fromA, d.toA) } : { from: d.fromA, to: d.toA, lines: slice(d.fromB, d.toB) };
}

/**
 * The changes of `copies`, in the order of the text, which they must follow, and where the caret
 * goes once they are made: at the end of the lines the last one puts in place, or where the lines
 * it removes were. A line given way to is replaced whole, its line break kept; lines removed take
 * their line break with them, the last line of the text the one before them.
 */
export function changesOf(doc: Doc, copies: Copy[]): { changes: Change[]; caret: number } {
  const changes: Change[] = [];
  /** What the changes before the last one added to the length of the text. */
  let shift = 0;
  let caret = 0;
  for (const { from, to, lines } of copies) {
    let change: Change;
    /** Where the caret goes, from the start of the change. */
    let end: number;
    const text = lines.join('\n');
    if (to > from && lines.length) {
      change = { from: doc.line(from + 1).from, to: doc.line(to).to, insert: text };
      end = text.length;
    } else if (to > from) {
      // Removed: with the line break after them, or before them at the end of the text.
      if (to < doc.lines) change = { from: doc.line(from + 1).from, to: doc.line(to + 1).from, insert: '' };
      else if (from > 0) change = { from: doc.line(from).to, to: doc.length, insert: '' };
      else change = { from: 0, to: doc.length, insert: '' };
      end = 0;
    } else if (lines.length) {
      // Put before line `from`, or after the last line.
      if (from < doc.lines) {
        const at = doc.line(from + 1).from;
        change = { from: at, to: at, insert: `${text}\n` };
        end = text.length;
      } else {
        change = { from: doc.length, to: doc.length, insert: `\n${text}` };
        end = text.length + 1;
      }
    } else {
      continue;
    }
    caret = change.from + shift + end;
    shift += change.insert.length - (change.to - change.from);
    changes.push(change);
  }
  return { changes, caret };
}
