/**
 * How the description of a commit is shown in the detail panel (guidelines, 9.27): its paragraphs
 * joined to the width of the panel, and the trailers of git set apart. The message itself is not
 * changed: "Reword" edits it as written.
 */

export interface Paragraph {
  /** The paragraph joined, as written, or the line that leads a list ('' when none does). */
  text: string;
  /** Kept as written: a quote, a heading, a block of code. */
  pre: boolean;
  /** A list: one item per line, its indented lines joined to it. */
  items?: Item[];
}

export interface Item {
  /** The list sign as written: "-", "*", "•", "1.", "1)". */
  sign: string;
  text: string;
  /** 0 for an item of the list, 1 for an item indented under it, and so on. */
  depth: number;
}

export interface MessageView {
  paragraphs: Paragraph[];
  /** The trailers of git ("Co-Authored-By: …"), one per line. */
  trailers: string[];
}

/** A trailer: a token, a colon, a space, then a value. */
const TRAILER = /^[A-Za-z][A-Za-z0-9-]*: \S/;
/**
 * A line that keeps its paragraph as written, when the paragraph is not a list: indented by a
 * space or a tab, a list sign followed by a space, a quote (">"), a heading ("# ").
 */
const KEEP = /^([ \t]|[-*•]\s|\d+[.)]\s|>|#+\s)/;
/** An item of a list: its indentation, then a list sign followed by a space ("- ", "1. "…). */
const ITEM = /^([ \t]*)([-*•]|\d+[.)])[ \t]+(\S.*)$/;
/** A line that no list holds: a quote, a heading. */
const BLOCK = /^[ \t]*(>|#+\s)/;

/** The indentation of a line, a tab counting as four spaces. */
const indentOf = (space: string) => [...space].reduce((n, c) => n + (c === '\t' ? 4 : 1), 0);

/**
 * A paragraph read as a list (guidelines, 9.27): its items, each with the indented lines under it
 * joined to it, and the lines before the first item joined into the one that leads it. Null when
 * the paragraph is not a clean list, which then stays as written: no item, a quote or a heading,
 * an indented line with no item above it, a line that is not indented after an item.
 */
function readList(lines: string[]): { lead: string; items: Item[] } | null {
  const lead: string[] = [];
  const items: Item[] = [];
  const indents: number[] = []; // the indentation of the items open above, one per depth
  for (const line of lines) {
    if (BLOCK.test(line)) return null;
    const item = ITEM.exec(line);
    if (item) {
      const indent = indentOf(item[1]);
      while (indents.length > 1 && indent < indents.at(-1)!) indents.pop();
      if (!indents.length || indent > indents.at(-1)!) indents.push(indent);
      else indents[indents.length - 1] = indent;
      items.push({ sign: item[2], text: item[3].trim(), depth: indents.length - 1 });
    } else if (/^[ \t]/.test(line)) {
      // An indented line continues the item above it; with no item above, it is a block of code.
      if (!items.length) return null;
      items.at(-1)!.text += ` ${line.trim()}`;
    } else if (items.length) {
      return null;
    } else {
      lead.push(line.trim());
    }
  }
  return items.length ? { lead: lead.join(' '), items } : null;
}

/** Reads the description of a commit: the message without its subject line. */
export function readMessage(description: string): MessageView {
  const blocks = description
    .replace(/\r\n/g, '\n')
    .split(/\n[ \t]*\n/)
    .map((block) => block.replace(/^\n+|\n+$/g, ''))
    .filter((block) => block.trim() !== '');

  // The trailers close a description: alone, "Area: what changes" is the body of a merge of
  // GitHub, the title of the pull request, and not a trailer.
  let trailers: string[] = [];
  const last = blocks.length > 1 ? blocks.at(-1)!.split('\n') : null;
  if (last && last.every((line) => TRAILER.test(line))) {
    trailers = last;
    blocks.pop();
  }

  const paragraphs = blocks.map((block): Paragraph => {
    const lines = block.split('\n');
    const list = readList(lines);
    if (list) return { text: list.lead, pre: false, items: list.items };
    const pre = lines.some((line) => KEEP.test(line));
    return { text: pre ? block : lines.map((line) => line.trim()).join(' '), pre };
  });
  return { paragraphs, trailers };
}
