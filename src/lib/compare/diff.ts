// The comparison of two texts (guidelines, 9.29): the differences of their lines, the rows the two
// panes line up, the blanks that keep them aligned, and the words that changed inside a line. Pure,
// so that `npm test` reads it as it is.
import { diffLines } from '../git/threeway.ts';

/** A row of a difference: a line of each side facing the other, or a line facing a blank. */
export interface Row {
  /** Line of the left text, from 0; null for a blank. */
  a: number | null;
  /** Line of the right text, from 0; null for a blank. */
  b: number | null;
}

/** Lines `fromA` to `toA` (excluded) of the left text give way to `fromB` to `toB` of the right. */
export interface Difference {
  fromA: number;
  toA: number;
  fromB: number;
  toB: number;
  /** Its rows, in order: each line of both sides once, a line typed over facing the line it was. */
  rows: Row[];
}

/** Blank rows before line `line` of a side, from 0; `line` = its number of lines: at the end. */
export interface Blank {
  line: number;
  rows: number;
}

/** What does not count as a difference (guidelines, 9.29). */
export interface Options {
  /** Spaces and tabs at the ends of a line, and runs of them inside it, as `git diff -b`. */
  whitespace: boolean;
  case: boolean;
}

const COUNT_ALL: Options = { whitespace: false, case: false };

/** What a line, or a part of one, is compared by. */
export function keyOf(text: string, options: Options): string {
  let key = options.whitespace ? text.replace(/[ \t]+/g, ' ').trim() : text;
  if (options.case) key = key.toLowerCase();
  return key;
}

export interface Comparison {
  differences: Difference[];
  /** Lines of the left text in a difference, and of the right one. */
  removed: number;
  added: number;
  /** The blanks of each side. */
  left: Blank[];
  right: Blank[];
}

/**
 * What two lines share as one typed over: the characters alike at their start and at their end,
 * spaces around left out; 0 when that is less than half of the shorter, or nothing.
 */
function shared(a: string, b: string): number {
  const x = a.trim();
  const y = b.trim();
  let start = 0;
  while (start < x.length && start < y.length && x[start] === y[start]) start++;
  let end = 0;
  while (end < x.length - start && end < y.length - start && x[x.length - 1 - end] === y[y.length - 1 - end]) end++;
  const kept = start + end;
  return kept * 2 >= Math.min(x.length, y.length) && kept > 0 ? kept : 0;
}

/** Past this many lines on a side of a difference, its lines face one another in the same place. */
const MAX_ALIKE = 200;

/**
 * The rows of a difference: the lines alike face one another, those sharing the most, in order;
 * between them, the others face one another in the same place, and what is left faces a blank.
 */
function rowsOf(left: string[], right: string[], fromA: number, toA: number, fromB: number, toB: number): Row[] {
  const n = toA - fromA;
  const m = toB - fromB;
  const pairs: [number, number][] = [];
  if (n && m && n <= MAX_ALIKE && m <= MAX_ALIKE) {
    const score = new Int32Array(n * m);
    for (let i = 0; i < n; i++) for (let j = 0; j < m; j++) score[i * m + j] = shared(left[fromA + i], right[fromB + j]);
    // best[i][j]: the most characters shared by lines alike, in order, from line i and line j on.
    const best = Array.from({ length: n + 1 }, () => new Int32Array(m + 1));
    for (let i = n - 1; i >= 0; i--) {
      for (let j = m - 1; j >= 0; j--) {
        const s = score[i * m + j];
        best[i][j] = Math.max(best[i + 1][j], best[i][j + 1], s ? s + best[i + 1][j + 1] : 0);
      }
    }
    let i = 0;
    let j = 0;
    while (i < n && j < m) {
      const s = score[i * m + j];
      if (s && best[i][j] === s + best[i + 1][j + 1]) pairs.push([i++, j++]);
      else if (best[i + 1][j] >= best[i][j + 1]) i++;
      else j++;
    }
  }
  const rows: Row[] = [];
  let i = 0;
  let j = 0;
  for (const [pi, pj] of [...pairs, [n, m] as [number, number]]) {
    // Between two pairs: in the same place, then the rest of the longer side facing blanks.
    while (i < pi && j < pj) rows.push({ a: fromA + i++, b: fromB + j++ });
    while (i < pi) rows.push({ a: fromA + i++, b: null });
    while (j < pj) rows.push({ a: null, b: fromB + j++ });
    if (pi < n) rows.push({ a: fromA + i++, b: fromB + j++ });
  }
  return rows;
}

/** The blanks of a side: each run of rows with no line of it, before the line that follows. */
function blanksOf(differences: Difference[], side: 'a' | 'b'): Blank[] {
  const blanks: Blank[] = [];
  for (const d of differences) {
    let run = 0;
    let next = side === 'a' ? d.fromA : d.fromB;
    for (const row of d.rows) {
      const line = row[side];
      if (line === null) {
        run++;
        continue;
      }
      if (run) blanks.push({ line, rows: run });
      run = 0;
      next = line + 1;
    }
    if (run) blanks.push({ line: next, rows: run });
  }
  return blanks;
}

/** The comparison of the lines of two texts, what `options` ignores left out. */
export function compare(left: string[], right: string[], options: Options = COUNT_ALL): Comparison {
  const plain = !options.whitespace && !options.case;
  const a = plain ? left : left.map((line) => keyOf(line, options));
  const b = plain ? right : right.map((line) => keyOf(line, options));
  const differences = diffLines(a, b).map((h) => ({ ...h, rows: rowsOf(a, b, h.fromA, h.toA, h.fromB, h.toB) }));
  return {
    differences,
    removed: differences.reduce((sum, d) => sum + d.toA - d.fromA, 0),
    added: differences.reduce((sum, d) => sum + d.toB - d.fromB, 0),
    left: blanksOf(differences, 'a'),
    right: blanksOf(differences, 'b'),
  };
}

/** A part of a line, from character `from` to `to` (excluded). */
export interface Span {
  from: number;
  to: number;
}

/** Past this length, a changed line is tinted whole: its words are not compared. */
const MAX_WORDS_LINE = 2000;

/** Words, runs of spaces, and each other character on its own. */
const TOKEN = /[\p{L}\p{N}_]+|\s+|[^\p{L}\p{N}_\s]/gu;

/**
 * The parts of two lines facing one another that differ, word by word; none past 2,000
 * characters. What `options` ignores is not marked: a run of spaces against another, a word
 * against the same in another case.
 */
export function changedWords(a: string, b: string, options: Options = COUNT_ALL): { a: Span[]; b: Span[] } {
  if (a.length > MAX_WORDS_LINE || b.length > MAX_WORDS_LINE) return { a: [], b: [] };
  const ta = a.match(TOKEN) ?? [];
  const tb = b.match(TOKEN) ?? [];
  const key = (token: string) => (options.whitespace && /^\s+$/.test(token) ? ' ' : options.case ? token.toLowerCase() : token);
  const offsets = (tokens: string[]) => {
    const at = [0];
    for (const t of tokens) at.push(at[at.length - 1] + t.length);
    return at;
  };
  const oa = offsets(ta);
  const ob = offsets(tb);
  const spans = { a: [] as Span[], b: [] as Span[] };
  /** A part that changed; ignoring whitespace, without the spaces at its ends, none if only spaces. */
  const push = (into: Span[], text: string, from: number, to: number) => {
    if (options.whitespace) {
      while (from < to && /\s/.test(text[from])) from++;
      while (to > from && /\s/.test(text[to - 1])) to--;
    }
    if (to > from) into.push({ from, to });
  };
  for (const h of diffLines(ta.map(key), tb.map(key))) {
    if (h.toA > h.fromA) push(spans.a, a, oa[h.fromA], oa[h.toA]);
    if (h.toB > h.fromB) push(spans.b, b, ob[h.fromB], ob[h.toB]);
  }
  return spans;
}
