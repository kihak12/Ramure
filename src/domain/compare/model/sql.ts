// Formatting a SQL text in the comparator (guidelines, 9.29). As for JSON, only the spaces and
// the line breaks between its tokens change: its words keep their case, its strings, its quoted
// names and its comments stay as written, and where two tokens touched, a line break may part
// them, never a space. Two queries laid out alike then show only what differs. The layout is the
// usual one: each clause starts its line, its items after it, two spaces in. Pure, so that
// `npm test` reads it as it is.

import { place, type Formatted } from './format.ts';

const INDENT = '  ';

// --- Reading the text ----------------------------------------------------------------------------

type Kind = 'word' | 'string' | 'name' | 'comment' | 'line' | 'open' | 'close' | 'comma' | 'semi' | 'other';

interface Token {
  kind: Kind;
  text: string;
  /** A word in capitals, to be told from a keyword; '' for the others. */
  up: string;
  /** Where it starts in the text. */
  at: number;
  /** Spaces came before it; `newline`: a line break among them. */
  space: boolean;
  newline: boolean;
}

class Failure {
  readonly what: string;
  readonly offset: number;
  constructor(what: string, offset: number) {
    this.what = what;
    this.offset = offset;
  }
}

const SPACE = /[ \t\n\r\f\v﻿]/;
const NUMBER = /(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?/y;
const WORD = /[\p{L}_@#][\p{L}\p{N}_$@#]*/uy;
const DOLLAR = /\$([A-Za-z_][A-Za-z0-9_]*)?\$/y;
const PARAMETER = /\$\d+/y;

/** The end of a quoted run opened at `at`, its quote doubled inside it; -1 when it never ends. */
function quoted(text: string, at: number, quote: string, backslash = false) {
  let i = at + 1;
  while (i < text.length) {
    const c = text[i];
    if (backslash && c === '\\') {
      i += 2;
      continue;
    }
    if (c === quote) {
      if (text[i + 1] === quote) {
        i += 2;
        continue;
      }
      return i + 1;
    }
    i++;
  }
  return -1;
}

/** The tokens of `text`. `backslashes`: a backslash escapes a quote in every string, as MySQL
 *  writes them; otherwise only in E'…', as PostgreSQL does. */
export function tokens(text: string, backslashes = false): Token[] {
  const out: Token[] = [];
  let at = 0;
  let space = false;
  let newline = false;
  const push = (kind: Kind, end: number) => {
    const t = text.slice(at, end);
    out.push({ kind, text: t, up: kind === 'word' ? t.toUpperCase() : '', at, space, newline });
    at = end;
    space = newline = false;
  };
  while (at < text.length) {
    const c = text[at];
    if (SPACE.test(c)) {
      space = true;
      if (c === '\n' || c === '\r') newline = true;
      at++;
      continue;
    }
    if (c === '-' && text[at + 1] === '-') {
      const end = text.indexOf('\n', at);
      push('line', end === -1 ? text.length : text[end - 1] === '\r' ? end - 1 : end);
      continue;
    }
    if (c === '/' && text[at + 1] === '*') {
      const end = text.indexOf('*/', at + 2);
      if (end === -1) throw new Failure('unclosed comment', at);
      push('comment', end + 2);
      continue;
    }
    if (c === "'") {
      // E'…' of PostgreSQL reads a backslash as an escape.
      const prev = out.at(-1);
      const escapes = backslashes || (!space && prev?.kind === 'word' && prev.up === 'E');
      const end = quoted(text, at, "'", escapes);
      if (end === -1) throw new Failure('unclosed string', at);
      push('string', end);
      continue;
    }
    if (c === '"' || c === '`') {
      const end = quoted(text, at, c);
      if (end === -1) throw new Failure('unclosed quoted name', at);
      push('name', end);
      continue;
    }
    if (c === '[') {
      // A name of SQL Server, "[order date]", kept whole; an array index too, which is harmless.
      const end = text.indexOf(']', at);
      const line = text.indexOf('\n', at);
      if (end !== -1 && (line === -1 || end < line)) {
        push('name', end + 1);
        continue;
      }
    }
    if (c === '$') {
      PARAMETER.lastIndex = at;
      const parameter = PARAMETER.exec(text);
      if (parameter) {
        push('word', at + parameter[0].length);
        continue;
      }
      // A string quoted by dollars, $$…$$ or $body$…$body$, as PostgreSQL writes a function.
      DOLLAR.lastIndex = at;
      const tag = DOLLAR.exec(text);
      if (tag) {
        const end = text.indexOf(tag[0], at + tag[0].length);
        if (end === -1) throw new Failure('unclosed string', at);
        push('string', end + tag[0].length);
        continue;
      }
    }
    if (c === '(') {
      push('open', at + 1);
      continue;
    }
    if (c === ')') {
      push('close', at + 1);
      continue;
    }
    if (c === ',') {
      push('comma', at + 1);
      continue;
    }
    if (c === ';') {
      push('semi', at + 1);
      continue;
    }
    NUMBER.lastIndex = at;
    const number = NUMBER.exec(text);
    if (number) {
      push('other', at + number[0].length);
      continue;
    }
    WORD.lastIndex = at;
    const word = WORD.exec(text);
    if (word) {
      push('word', at + word[0].length);
      continue;
    }
    // An operator or a mark: one character at a time, since nothing is ever put between two.
    push('other', at + c.length);
  }
  return out;
}

// --- Which texts read as SQL -----------------------------------------------------------------------

const STATEMENTS: RegExp[] = [
  /^select\b/i,
  /^with\s+(recursive\s+)?[^\s(;]+(\s*\([^)]*\))?\s+as\s*(not\s+)?(materialized\s+)?\(/i,
  /^insert\s+(into|ignore|or)\b/i,
  /^update\b[^;]*?\bset\b/i,
  /^delete\b[^;]*?\bfrom\b/i,
  /^merge\s+into\b/i,
  /^(create|alter|drop)\s+(or\s+replace\s+)?((global|local|temp|temporary|unlogged|unique|materialized|recursive)\s+)*(table|view|index|schema|database|function|procedure|trigger|sequence|type|extension|role|user|domain|policy)\b/i,
  /^truncate\s+(table\s+)?[^\s;]/i,
  /^explain\b/i,
  /^(grant|revoke)\b[^;]*?\b(on|to|from)\b/i,
];

/** A text the comparator offers to format as SQL: one that starts with a statement, the spaces,
 *  the comments and the parentheses before it left out. */
export function looksLikeSql(text: string) {
  let at = 0;
  while (at < text.length) {
    if (SPACE.test(text[at]) || text[at] === '(') {
      at++;
    } else if (text.startsWith('--', at)) {
      const end = text.indexOf('\n', at);
      if (end === -1) return false;
      at = end + 1;
    } else if (text.startsWith('/*', at)) {
      const end = text.indexOf('*/', at + 2);
      if (end === -1) return false;
      at = end + 2;
    } else {
      break;
    }
  }
  const rest = text.slice(at);
  return STATEMENTS.some((statement) => statement.test(rest));
}

// --- Laying it out -------------------------------------------------------------------------------

/** What the tokens are in: a query, whose clauses start their lines; the columns of a table, one
 *  per line; the parentheses of a function or a list, where nothing breaks; a CASE. */
interface Block {
  kind: 'query' | 'list' | 'inline' | 'case';
  /** The margin of its clauses (a query), of its items (a list), of its WHEN (a CASE). */
  base: number;
  /** The margin of its ")" or its END. */
  close: number;
  /** The clause it is in, "SELECT", "GROUP BY"; '' before the first. */
  clause: string;
  /** The tokens read in it, to tell a statement that starts it. */
  count: number;
  /** A BETWEEN waits for its AND, which does not start a line. */
  between: boolean;
  /** An UPDATE came: SET is a clause. */
  update: boolean;
  /** A statement whose words are not clauses: ALTER, DROP, GRANT… */
  plain: boolean;
  /** A MERGE: its WHEN start their lines. */
  merge: boolean;
  /** Where its "(" is, for a parenthesis never closed. */
  at: number;
}

/** The clauses that start their lines, one word or two. */
const CLAUSES = new Set(['SELECT', 'FROM', 'WHERE', 'HAVING', 'LIMIT', 'OFFSET', 'VALUES', 'RETURNING', 'WINDOW', 'QUALIFY', 'USING']);
/** The clauses where AND and OR start their lines: conditions, and the ON of the joins. */
const CONDITIONS = new Set(['WHERE', 'HAVING', 'FROM', 'QUALIFY', 'USING', 'UPDATE', 'DELETE', 'DELETE FROM', 'MERGE INTO']);
/** The words of a join before its JOIN. */
const JOINS = new Set(['NATURAL', 'INNER', 'LEFT', 'RIGHT', 'FULL', 'OUTER', 'CROSS']);
/** The statements whose words are not clauses. */
const LAYOUT = new Set(['SELECT', 'WITH', 'INSERT', 'UPDATE', 'DELETE', 'MERGE', 'CREATE', 'EXPLAIN', 'VALUES', 'REPLACE']);

const block = (kind: Block['kind'], base: number, close: number, at = 0): Block => ({
  kind,
  base,
  close,
  clause: '',
  count: 0,
  between: false,
  update: false,
  plain: false,
  merge: false,
  at,
});

/** The SQL text laid out, two spaces per level. */
export function formatSql(text: string): Formatted {
  let list: Token[];
  try {
    list = tokens(text);
  } catch (e) {
    // A string left open may be one of MySQL, its quote escaped by a backslash: 'it\'s'.
    try {
      list = tokens(text, true);
    } catch {
      return failed(text, e);
    }
  }

  const out: string[] = [];
  /** The margin of the line being written. */
  let margin = 0;
  /** A line break to make before the next token, at this margin; null for none. */
  let pending: number | null = null;
  /** A blank line too, between two statements. */
  let blank = false;
  /** A comment of a line was written: whatever comes next starts the next line, a "," too. */
  let ended = false;
  const stack: Block[] = [block('query', 0, 0)];
  /** The words of the statement before its first "(": they tell the columns of a CREATE TABLE. */
  let head: string[] = [];
  let opened = false;

  const top = () => stack[stack.length - 1];

  /** The margin of a line that a comment breaks, in what is being written. */
  const continued = () => {
    const b = top();
    if (b.kind === 'query') return b.clause ? b.base + 1 : b.base;
    if (b.kind === 'list') return b.base;
    if (b.kind === 'case') return b.base + 1;
    return margin + 1;
  };

  const breakLine = (at: number) => {
    out.push('\n' + (blank ? '\n' : '') + INDENT.repeat(at));
    margin = at;
    pending = null;
    blank = false;
  };

  /** Writes `t`: on a new line if one waits, else after a space if it had one; never a space
   *  before ",", ";" or ")", nor after "(", where taking one away cannot join two tokens. */
  const write = (t: Token) => {
    if (ended && pending === null) pending = continued();
    ended = false;
    if (pending !== null && out.length) breakLine(pending);
    else if (t.space && out.length && t.kind !== 'comma' && t.kind !== 'semi' && t.kind !== 'close' && !/[\s(]$/.test(out[out.length - 1])) out.push(' ');
    pending = null;
    out.push(t.text);
  };

  /** The next token that is not a comment, from `i`. */
  const next = (i: number) => {
    for (let j = i; j < list.length; j++) if (list[j].kind !== 'comment' && list[j].kind !== 'line') return j;
    return -1;
  };
  const word = (i: number) => (i >= 0 && i < list.length && list[i].kind === 'word' ? list[i].up : '');

  /** Starts clause `name` at the margin of its query, its words from `i` to `last`; its items
   *  follow on the next line, two spaces in. */
  const clause = (b: Block, name: string, i: number, last: number) => {
    pending = b.base;
    for (let j = i; j <= last; j++) write(list[j]);
    b.clause = name;
    b.between = false;
    pending = b.base + 1;
    return last;
  };

  let previous: Token | null = null;
  try {
    for (let i = 0; i < list.length; i++) {
      const t = list[i];
      const b = top();

      if (t.kind === 'comment' || t.kind === 'line') {
        // A comment on a line of its own keeps one; one after code stays after it.
        if ((t.newline || ended) && out.length) breakLine(pending ?? continued());
        else if (t.space && out.length) out.push(' ');
        ended = false;
        out.push(t.text);
        // What follows a comment of a line starts the next one.
        if (t.kind === 'line') ended = true;
        previous = t;
        continue;
      }
      // After a comment, a token that had its own line keeps it.
      if (previous && (previous.kind === 'comment' || previous.kind === 'line') && t.newline && pending === null && out.length) pending = continued();
      previous = t;

      if (stack.length === 1 && !opened && t.kind !== 'open') head.push(t.up || t.text);
      b.count++;

      switch (t.kind) {
        case 'semi': {
          if (!ended) pending = null;
          write(t);
          if (stack.length > 1) break;
          // The end of a statement: the next one starts a blank line further.
          stack[0] = block('query', 0, 0);
          head = [];
          opened = false;
          if (next(i + 1) !== -1) {
            pending = 0;
            blank = true;
          }
          break;
        }
        case 'comma': {
          if (!ended) pending = null;
          write(t);
          if (b.kind === 'list') pending = b.base;
          else if (b.kind === 'query' && b.clause && !b.plain) pending = b.base + 1;
          break;
        }
        case 'open': {
          write(t);
          const after = word(next(i + 1));
          if (after === 'SELECT' || after === 'WITH' || after === 'VALUES') {
            // A subquery: two spaces in from the line of its "(", its ")" back on its margin.
            stack.push(block('query', margin + 1, margin, t.at));
            pending = margin + 1;
          } else if (stack.length === 1 && !opened && isCreateTable(head)) {
            stack.push(block('list', margin + 1, margin, t.at));
            pending = margin + 1;
          } else {
            stack.push(block('inline', margin, margin, t.at));
          }
          if (stack.length === 2) opened = true;
          break;
        }
        case 'close': {
          // A CASE left open closes with its parentheses.
          while (stack.length > 1 && top().kind === 'case') stack.pop();
          if (stack.length === 1) throw new Failure('unexpected “)”', t.at);
          const closed = stack.pop()!;
          if (closed.kind === 'query' || closed.kind === 'list') {
            pending = closed.close;
            write(t);
          } else {
            if (!ended) pending = null;
            write(t);
          }
          break;
        }
        case 'word': {
          i = laidOut(i, t, b);
          break;
        }
        default:
          write(t);
      }
    }
    // A parenthesis that never closes: the innermost one.
    for (let i = stack.length - 1; i > 0; i--) if (stack[i].kind !== 'case') throw new Failure('unclosed “(”', stack[i].at);
  } catch (e) {
    return failed(text, e);
  }

  /** Writes word `t` of block `b`, a clause, a join, AND, CASE…; the last token it wrote. */
  function laidOut(i: number, t: Token, b: Block): number {
    const up = t.up;
    // A word after or before a dot is a name, "t.from", whatever it reads as.
    const before = list[i - 1];
    const after = list[i + 1];
    if ((before && !t.space && before.text === '.') || (after && !after.space && after.text === '.')) {
      write(t);
      return i;
    }
    if (b.kind === 'case') {
      if (up === 'WHEN' || up === 'ELSE') {
        pending = b.base;
        write(t);
        return i;
      }
      if (up === 'END') {
        stack.pop();
        pending = b.close;
        write(t);
        return i;
      }
    }
    if (up === 'CASE') {
      write(t);
      stack.push(block('case', margin + 1, margin));
      return i;
    }
    if (b.kind !== 'query') {
      write(t);
      return i;
    }
    // The first word of a statement says whether its words are clauses.
    if (b.count === 1 && stack.length === 1) {
      b.plain = !LAYOUT.has(up);
      b.merge = up === 'MERGE';
    }
    if (up === 'UPDATE') b.update = true;
    if (b.plain) {
      write(t);
      return i;
    }
    const first = b.count === 1 || b.clause === 'WITH';
    const n1 = next(i + 1);
    const w1 = word(n1);
    const prev = i > 0 ? list[i - 1] : null;

    if (up === 'SELECT') {
      // Its DISTINCT, ALL or TOP stay on its line: DISTINCT ON (a), TOP 10.
      let last = i;
      let j = n1;
      if (word(j) === 'DISTINCT' || word(j) === 'ALL') {
        last = j;
        j = next(j + 1);
        if (word(j) === 'ON' && list[next(j + 1)]?.kind === 'open') last = end(next(j + 1));
      } else if (word(j) === 'TOP') {
        last = next(j + 1);
        if (list[last]?.kind === 'open') last = end(last);
      }
      return clause(b, 'SELECT', i, last === -1 ? i : last);
    }
    if (up === 'FROM' && prev?.up === 'DISTINCT') {
      // IS DISTINCT FROM, a comparison.
      write(t);
      return i;
    }
    if (CLAUSES.has(up) && (up !== 'USING' || b.merge)) return clause(b, up, i, i);
    if ((up === 'GROUP' || up === 'ORDER') && w1 === 'BY') return clause(b, `${up} BY`, i, n1);
    if (up === 'UNION' || up === 'INTERSECT' || up === 'EXCEPT') {
      const last = w1 === 'ALL' || w1 === 'DISTINCT' ? n1 : i;
      pending = b.base;
      for (let j = i; j <= last; j++) write(list[j]);
      b.clause = '';
      pending = b.base;
      return last;
    }
    if (up === 'WITH' && b.count === 1) return clause(b, 'WITH', i, w1 === 'RECURSIVE' ? n1 : i);
    if (up === 'INSERT' && first) {
      // INSERT INTO, INSERT IGNORE INTO, INSERT OR REPLACE INTO.
      let last = i;
      for (let j = n1; j !== -1 && ['INTO', 'IGNORE', 'OR', 'REPLACE', 'ROLLBACK', 'ABORT', 'FAIL'].includes(word(j)); j = next(j + 1)) {
        last = j;
        if (word(j) === 'INTO') break;
      }
      return clause(b, 'INSERT INTO', i, last);
    }
    if (up === 'UPDATE' && first) return clause(b, 'UPDATE', i, i);
    if (up === 'DELETE' && first) return w1 === 'FROM' ? clause(b, 'DELETE FROM', i, n1) : clause(b, 'DELETE', i, i);
    if (up === 'MERGE' && first && w1 === 'INTO') return clause(b, 'MERGE INTO', i, n1);
    if (up === 'SET' && b.update) return clause(b, 'SET', i, i);
    if (up === 'WHEN' && b.merge) {
      pending = b.base;
      write(t);
      b.clause = '';
      return i;
    }
    if ((JOINS.has(up) || up === 'JOIN') && b.clause) {
      // A join, under its FROM: LEFT OUTER JOIN, CROSS JOIN, CROSS APPLY.
      let j = i;
      while (j !== -1 && JOINS.has(word(j))) j = next(j + 1);
      if (word(j) === 'JOIN' || (j !== i && word(j) === 'APPLY')) {
        pending = b.base + 1;
        for (let k = i; k <= j; k++) write(list[k]);
        return j;
      }
    }
    if (up === 'BETWEEN') b.between = true;
    if ((up === 'AND' || up === 'OR') && CONDITIONS.has(b.clause)) {
      if (up === 'AND' && b.between) {
        b.between = false;
      } else {
        pending = b.base + 1;
      }
    }
    write(t);
    return i;
  }

  /** The ")" that closes the "(" at `i`. */
  function end(i: number) {
    let depth = 0;
    for (let j = i; j < list.length; j++) {
      if (list[j].kind === 'open') depth++;
      else if (list[j].kind === 'close' && --depth === 0) return j;
    }
    return i;
  }

  // A text that ended with a line break keeps one.
  return { ok: true, text: out.join('').replace(/ +$/gm, '') + (/\n\s*$/.test(text) ? '\n' : '') };
}

/** CREATE TABLE and its name, before the "(" of its columns. */
function isCreateTable(words: string[]) {
  const table = words.indexOf('TABLE');
  return words[0] === 'CREATE' && table !== -1 && !words.includes('AS') && words.length > table + 1;
}

function failed(text: string, e: unknown): Formatted {
  if (!(e instanceof Failure)) throw e;
  const { line, column } = place(text, e.offset);
  return { ok: false, message: `${e.what} at line ${line.toLocaleString('en-US')}, column ${column.toLocaleString('en-US')}`, offset: e.offset };
}
