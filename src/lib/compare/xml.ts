// Formatting an XML text in the comparator (guidelines, 9.29). As for JSON and SQL, only the
// spaces and the line breaks change, and only where XML lets them change: between the elements
// and between the attributes of a tag. A text an element holds, a comment, a CDATA section, a
// processing instruction, the DOCTYPE and the values of the attributes stay as written. Each
// element starts its line, its children two spaces in, so that two files laid out alike show
// only what differs. Pure, so that `npm test` reads it as it is.

import { place, type Formatted } from './format.ts';

const INDENT = '  ';

/** Past this depth of elements, the text is not formatted. */
const MAX_DEPTH = 1000;

class Failure {
  readonly what: string;
  readonly offset: number;
  constructor(what: string, offset: number) {
    this.what = what;
    this.offset = offset;
  }
}

/** What an element holds, read once its end tag is: what is laid out, or kept as written. */
type Node =
  | { kind: 'element'; start: string; end: string; empty: boolean; kept: string | null; children: Node[] }
  | { kind: 'text'; text: string }
  | { kind: 'other'; text: string; cdata: boolean };

interface Open {
  name: string;
  /** Where its start tag starts, and where what it holds does. */
  at: number;
  inside: number;
  start: string;
  preserve: boolean;
  children: Node[];
}

const isSpace = (c: string | undefined) => c === ' ' || c === '\t' || c === '\n' || c === '\r' || c === '﻿';
const NAME_START = /[\p{L}_:]/u;
const NAME = /[\p{L}\p{N}_:.\-·]*/uy;

/** A text the comparator offers to format as XML: a declaration, a DOCTYPE or an element, the
 *  spaces and the comments before it skipped; not an HTML page, which may leave its tags open. */
export function looksLikeXml(text: string) {
  let at = 0;
  while (true) {
    while (at < text.length && (isSpace(text[at]) || text[at] === '\f' || text[at] === '\v')) at++;
    if (!text.startsWith('<!--', at)) break;
    const end = text.indexOf('-->', at + 4);
    if (end === -1) return false;
    at = end + 3;
  }
  const head = text.slice(at, at + 256);
  if (/^<\?xml[\s?-]/.test(head)) return true;
  if (/^<!DOCTYPE\s/i.test(head)) return !/^<!DOCTYPE\s+html\s*>/i.test(head);
  // An <html> without the namespace of XHTML is HTML.
  if (/^<html[\s>]/i.test(head)) return /^<html\s[^>]*\bxmlns\s*=/i.test(head);
  return /^<[\p{L}_:][\p{L}\p{N}_:.\-·]*(\s|\/?>)/u.test(head);
}

export function formatXml(text: string): Formatted {
  let tree: Node[];
  try {
    tree = read(text);
  } catch (e) {
    if (!(e instanceof Failure)) throw e;
    const { line, column } = place(text, e.offset);
    return { ok: false, message: `${e.what} at line ${line.toLocaleString('en-US')}, column ${column.toLocaleString('en-US')}`, offset: e.offset };
  }
  const out: string[] = [];
  for (const node of tree) write(node, 0, out);
  // A text that ended with a line break keeps one.
  return { ok: true, text: out.join('\n') + (/\n\s*$/.test(text) ? '\n' : '') };
}

/** The nodes of the text, outside any element first: a fragment may hold several elements. */
function read(text: string): Node[] {
  const top: Node[] = [];
  const stack: Open[] = [];
  const children = () => (stack.length ? stack[stack.length - 1].children : top);
  let at = 0;

  /** A run that starts at `at` and ends with `close`, kept as written. */
  const until = (close: string, from: number, what: string) => {
    const end = text.indexOf(close, from);
    if (end === -1) throw new Failure(`unclosed ${what}`, at);
    return end + close.length;
  };

  while (at < text.length) {
    if (text[at] !== '<') {
      const next = text.indexOf('<', at);
      const end = next === -1 ? text.length : next;
      const run = text.slice(at, end);
      if (!stack.length) {
        const word = run.search(/[^ \t\n\r﻿]/);
        if (word !== -1) throw new Failure('text outside an element', at + word);
      } else children().push({ kind: 'text', text: run });
      at = end;
      continue;
    }
    if (text.startsWith('<!--', at)) {
      const end = until('-->', at + 4, 'comment');
      children().push({ kind: 'other', text: text.slice(at, end), cdata: false });
      at = end;
      continue;
    }
    if (text.startsWith('<![CDATA[', at)) {
      const end = until(']]>', at + 9, 'CDATA section');
      children().push({ kind: 'other', text: text.slice(at, end), cdata: true });
      at = end;
      continue;
    }
    if (text.startsWith('<?', at)) {
      const end = until('?>', at + 2, 'processing instruction');
      children().push({ kind: 'other', text: text.slice(at, end), cdata: false });
      at = end;
      continue;
    }
    if (/^<!DOCTYPE/i.test(text.slice(at, at + 9))) {
      const end = doctype(text, at);
      children().push({ kind: 'other', text: text.slice(at, end), cdata: false });
      at = end;
      continue;
    }
    if (text[at + 1] === '/') {
      NAME.lastIndex = at + 2;
      const name = NAME.exec(text)![0];
      let i = at + 2 + name.length;
      while (isSpace(text[i])) i++;
      if (!name) throw new Failure('unexpected “</”', at);
      if (i >= text.length) throw new Failure('unclosed tag', at);
      if (text[i] !== '>') throw new Failure(`unexpected “${text[i]}”`, i);
      const open = stack.pop();
      if (!open) throw new Failure(`unexpected “</${name}>”`, at);
      if (open.name !== name) throw new Failure(`“</${name}>” does not close “<${open.name}>”`, at);
      children().push(close(open, text.slice(open.inside, at), `</${name}>`));
      at = i + 1;
      continue;
    }
    if (!NAME_START.test(text[at + 1] ?? '')) throw new Failure('unexpected “<”', at);
    const tag = startTag(text, at);
    if (tag.empty) {
      children().push({ kind: 'element', start: tag.text, end: '', empty: true, kept: null, children: [] });
    } else {
      if (stack.length >= MAX_DEPTH) throw new Failure(`nested more than ${MAX_DEPTH.toLocaleString('en-US')} levels deep`, at);
      const parent = stack[stack.length - 1];
      stack.push({ name: tag.name, at, inside: tag.end, start: tag.text, preserve: tag.preserve ?? parent?.preserve ?? false, children: [] });
    }
    at = tag.end;
  }
  const open = stack.pop();
  if (open) throw new Failure(`“<${open.name}>” never closed`, open.at);
  return top;
}

/** An element whose end tag was read: laid out when it holds elements alone, else kept as
 *  written, its text and all that it holds between its two tags. */
function close(open: Open, inside: string, end: string): Node {
  const held = open.children.filter((n) => !(n.kind === 'text' && /^[ \t\n\r﻿]*$/.test(n.text)));
  const text = open.preserve || held.some((n) => n.kind === 'text' || (n.kind === 'other' && n.cdata));
  return { kind: 'element', start: open.start, end, empty: false, kept: text ? inside : null, children: held };
}

/** A start tag, its attributes one space apart, nothing around their "=" or before its end. */
function startTag(text: string, at: number) {
  NAME.lastIndex = at + 1;
  const name = NAME.exec(text)![0];
  const parts: string[] = [];
  let i = at + 1 + name.length;
  while (true) {
    while (isSpace(text[i])) i++;
    const c = text[i];
    if (c === undefined) throw new Failure('unclosed tag', at);
    if (c === '>' || (c === '/' && text[i + 1] === '>')) break;
    if (c === '"' || c === "'") {
      const end = text.indexOf(c, i + 1);
      if (end === -1) throw new Failure('unclosed attribute value', i);
      parts.push(text.slice(i, end + 1));
      i = end + 1;
      continue;
    }
    if (c === '=') {
      parts.push('=');
      i++;
      continue;
    }
    // A name, or a value without quotes, which XML does not allow and which is kept as written.
    let j = i;
    while (j < text.length && !isSpace(text[j]) && text[j] !== '=' && text[j] !== '>' && text[j] !== '"' && text[j] !== "'" && !(text[j] === '/' && text[j + 1] === '>')) j++;
    parts.push(text.slice(i, j));
    i = j;
  }
  const empty = text[i] === '/';
  let written = '<' + name;
  let preserve: boolean | undefined;
  parts.forEach((part, k) => {
    written += part === '=' || parts[k - 1] === '=' ? part : ' ' + part;
    if (part === '=' && parts[k - 1] === 'xml:space' && parts[k + 1]) preserve = parts[k + 1].slice(1, -1) === 'preserve';
  });
  written += empty ? '/>' : '>';
  return { name, text: written, empty, preserve, end: i + (empty ? 2 : 1) };
}

/** The end of a DOCTYPE, its internal subset and its quoted names included. */
function doctype(text: string, at: number) {
  let i = at + 9;
  let depth = 0;
  while (i < text.length) {
    const c = text[i];
    if (c === '"' || c === "'") {
      const end = text.indexOf(c, i + 1);
      if (end === -1) break;
      i = end + 1;
      continue;
    }
    if (c === '[') depth++;
    else if (c === ']') depth--;
    else if (c === '>' && depth <= 0) return i + 1;
    i++;
  }
  throw new Failure('unclosed DOCTYPE', at);
}

/** A node at `depth`, its first line indented, on lines of its own. */
function write(node: Node, depth: number, out: string[]) {
  const margin = INDENT.repeat(depth);
  if (node.kind !== 'element') {
    if (node.kind === 'other') out.push(margin + node.text);
    return;
  }
  if (node.empty) out.push(margin + node.start);
  else if (node.kept !== null) out.push(margin + node.start + node.kept + node.end);
  else if (!node.children.length) out.push(margin + node.start + node.end);
  else {
    out.push(margin + node.start);
    for (const child of node.children) write(child, depth + 1, out);
    out.push(margin + node.end);
  }
}
