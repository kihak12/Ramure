// Formatting a JSON text in the comparator (guidelines, 9.29): only the spaces and the line breaks
// between its tokens change. Its strings, its numbers, the order and the repeats of its keys stay
// as written: a round trip through `JSON.parse` would change `1.0` or `9007199254740993` without a
// word, in a tool made to show differences. Pure, so that `npm test` reads it as it is.

export type Formatted =
  | { ok: true; text: string }
  | {
      ok: false;
      /** "unexpected “,” at line 3, column 14", without a capital: it follows "… is not valid JSON:". */
      message: string;
      /** Where the error is, from 0, for the caret. */
      offset: number;
    };

/** A text the comparator offers to format: an object or an array, spaces around left out. */
export const looksLikeJson = (text: string) => /^\s*[[{]/.test(text);

/** A number of JSON, read where it starts. */
const NUMBER = /-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?/y;

/** Past this depth of objects and arrays, the text is not formatted. */
const MAX_DEPTH = 1000;

class Failure {
  readonly what: string;
  readonly offset: number;
  constructor(what: string, offset: number) {
    this.what = what;
    this.offset = offset;
  }
}

/** The line and the column of `offset` in `text`, from 1. */
export function place(text: string, offset: number) {
  let line = 1;
  let start = 0;
  for (let i = text.indexOf('\n'); i !== -1 && i < offset; i = text.indexOf('\n', i + 1)) {
    line++;
    start = i + 1;
  }
  return { line, column: offset - start + 1 };
}

/** A character as an error names it: “,”, or a word for what cannot be seen. */
function named(c: string | undefined) {
  if (c === undefined) return 'end of text';
  if (c === '\n' || c === '\r') return 'line break';
  if (c === '\t') return 'tab';
  if (c < ' ') return 'control character';
  return `“${c}”`;
}

/** The text indented by `indent` at each level, one value per line; `{}` and `[]` stay empty. */
export function formatJson(text: string, indent = '  '): Formatted {
  let at = 0;
  const out: string[] = [];

  const space = () => {
    while (at < text.length && (text[at] === ' ' || text[at] === '\t' || text[at] === '\n' || text[at] === '\r' || text[at] === '﻿')) at++;
  };
  const unexpected = (): never => {
    throw new Failure(`unexpected ${named(text[at])}`, at);
  };
  const expect = (c: string) => {
    if (text[at] !== c) unexpected();
    at++;
  };

  function string() {
    const start = at;
    at++;
    while (true) {
      const c = text[at];
      if (c === undefined) throw new Failure('unexpected end of text in a string', at);
      if (c === '"') break;
      if (c < ' ') throw new Failure(`unexpected ${named(c)} in a string`, at);
      if (c === '\\') {
        const e = text[at + 1];
        if (e === 'u') {
          if (!/^[0-9a-fA-F]{4}$/.test(text.slice(at + 2, at + 6))) throw new Failure('invalid “\\u” escape', at);
          at += 6;
          continue;
        }
        if (e === undefined || !'"\\/bfnrt'.includes(e)) throw new Failure(`invalid escape “\\${e ?? ''}”`, at);
        at += 2;
        continue;
      }
      at++;
    }
    at++;
    out.push(text.slice(start, at));
  }

  function number() {
    NUMBER.lastIndex = at;
    const match = NUMBER.exec(text);
    if (!match) unexpected();
    out.push(match![0]);
    at += match![0].length;
  }

  function value(depth: number) {
    space();
    const c = text[at];
    if (c === '{' || c === '[') return container(depth + 1);
    if (c === '"') return string();
    if (c === '-' || (c >= '0' && c <= '9')) return number();
    for (const word of ['true', 'false', 'null']) {
      if (text.startsWith(word, at)) {
        out.push(word);
        at += word.length;
        return;
      }
    }
    unexpected();
  }

  /** An object or an array, `depth` levels deep, the outer one at 1. */
  function container(depth: number) {
    if (depth > MAX_DEPTH) throw new Failure(`nested more than ${MAX_DEPTH.toLocaleString('en-US')} levels deep`, at);
    const open = text[at];
    const close = open === '{' ? '}' : ']';
    at++;
    space();
    if (text[at] === close) {
      at++;
      out.push(open + close);
      return;
    }
    const inner = '\n' + indent.repeat(depth);
    out.push(open);
    while (true) {
      out.push(inner);
      if (open === '{') {
        space();
        if (text[at] !== '"') unexpected();
        string();
        space();
        expect(':');
        out.push(': ');
      }
      value(depth);
      space();
      if (text[at] === ',') {
        at++;
        out.push(',');
        continue;
      }
      if (text[at] !== close) unexpected();
      at++;
      out.push('\n' + indent.repeat(depth - 1) + close);
      return;
    }
  }

  try {
    space();
    if (text[at] !== '{' && text[at] !== '[') unexpected();
    container(1);
    space();
    if (at < text.length) unexpected();
  } catch (e) {
    if (!(e instanceof Failure)) throw e;
    const { line, column } = place(text, e.offset);
    return { ok: false, message: `${e.what} at line ${line.toLocaleString('en-US')}, column ${column.toLocaleString('en-US')}`, offset: e.offset };
  }
  // A text that ended with a line break keeps one.
  return { ok: true, text: out.join('') + (/\n\s*$/.test(text) ? '\n' : '') };
}
