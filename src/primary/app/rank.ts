// How the command palette finds and orders its commands (guidelines, 9.12). Pure, so that
// `npm test` reads it as it is.
import { fold, SEPARATORS } from '../ui/match.ts';

/** What the palette reads of a command to find it. */
export interface Findable {
  title: string;
  /** Group the command is listed under: “Actions”, “Branches”… */
  group: string;
  keywords?: string;
  hint?: string;
  disabled?: boolean;
}

/** A letter or a digit: what words are made of. Any other mark, a separator of 9.3, "(" or
 *  "…", stands between two words. */
const LETTER = /[\p{L}\p{N}]/u;
const between = (char: string | undefined) => char === undefined || !LETTER.test(char);

/** Where a word starts in `text`: at its start, or after a mark that is not a letter. */
const startsWord = (text: string, at: number) => between(text[at - 1]);

/** Where a word found at `at` ends: at the end of `text`, or before a mark ("Force push…"). */
const endsWord = (text: string, at: number) => between(text[at]);

/**
 * How well a word matches a title: at its start (the best), at the start of one of its words,
 * inside a word; the word whole counts more than its start. 0 when it is not there.
 */
function inTitle(title: string, word: string): number {
  let best = 0;
  for (let at = title.indexOf(word); at >= 0; at = title.indexOf(word, at + 1)) {
    // The word whole, from the start of a word to its end; "ain", the end of "main", is not.
    const start = startsWord(title, at);
    const points = (at === 0 ? 100 : start ? 60 : 40) + (start && endsWord(title, at + word.length) ? 10 : 0);
    best = Math.max(best, points);
  }
  return best;
}

/** Whether a word of `text` starts with `word`: "nt" is not in "current branch". */
function startsAWord(text: string, word: string): boolean {
  for (let at = text.indexOf(word); at >= 0; at = text.indexOf(word, at + 1)) if (startsWord(text, at)) return true;
  return false;
}

/**
 * Whether the letters of a word are found in the title, in order, each at the start of a word of
 * the title or right after the letter before it: "nt" in "new terminal", "swm" in "switch to
 * main". Letters scattered inside a word do not count: "main" is not in "new terminal in…".
 */
export function initials(title: string, word: string): boolean {
  const failed = new Set<number>();
  // `w` letters of the word found, the last one just before `from` in the title.
  const find = (w: number, from: number): boolean => {
    if (w === word.length) return true;
    const key = w * (title.length + 1) + from;
    if (failed.has(key)) return false;
    for (let at = title.indexOf(word[w], from); at >= 0; at = title.indexOf(word[w], at + 1)) {
      if ((startsWord(title, at) || (w > 0 && at === from)) && find(w + 1, at + 1)) return true;
    }
    failed.add(key);
    return false;
  };
  return find(0, 0);
}

/**
 * How well a command matches a search, from its words already folded; 0 if it does not. Each
 * word must be found, from the best match to the weakest: at the start of the title, at the start
 * of one of its words, letter by letter at the starts of its words (see `initials`), inside one of
 * its words, at the start of one of the other words or of a word of the hint.
 */
export function score(command: Findable, words: string[]): number {
  const title = fold(command.title);
  const extra = fold(`${command.keywords ?? ''} ${command.hint ?? ''}`);
  let total = 0;
  for (const word of words) {
    // Letters at the starts of words span two of them at least, else the word would be found
    // whole: they say more than a word found inside another one.
    const found = inTitle(title, word);
    const points = (found >= 60 ? found : Math.max(found, initials(title, word) ? 50 : 0)) || (startsAWord(extra, word) ? 25 : 0);
    if (!points) return 0;
    total += points;
  }
  return total;
}

/**
 * The commands a search finds, in the order the palette lists them. What is typed is cut into
 * words at spaces and at the separators of 9.3: "feature/graph" looks for "feature" and "graph".
 * While nothing is typed, the commands as they come, by group, in the order the groups first come.
 * Once something is typed, the group of the best match that can be run first, then the others in
 * the same way, those with no command that can be run last; in a group, the best match first. For
 * an equal match, the shortest title, the most precise, then the group order, then the order of
 * the commands. The first command that can be run, the one Enter runs, is thus the best match
 * among those that can be, whatever its group; one that cannot be run stays in its group.
 */
export function rank<T extends Findable>(commands: T[], query: string): T[] {
  const words = fold(query).split(SEPARATORS).filter(Boolean);
  const order = new Map<string, number>();
  for (const command of commands) if (!order.has(command.group)) order.set(command.group, order.size);
  const byGroup = (a: T, b: T) => order.get(a.group)! - order.get(b.group)!;

  if (!words.length) {
    return commands.map((command, index) => ({ command, index })).sort((a, b) => byGroup(a.command, b.command) || a.index - b.index).map((entry) => entry.command);
  }

  type Entry = { command: T; index: number; points: number; length: number };
  const found: Entry[] = commands
    .map((command, index) => ({ command, index, points: score(command, words), length: Math.min(command.title.length, 60) }))
    .filter((entry) => entry.points > 0);
  // How well two matches compare: the more points, then the shorter title.
  const better = (a: Entry, b: Entry) => b.points - a.points || a.length - b.length;
  // The best match of each group, one that can be run when there is one.
  const best = new Map<string, Entry>();
  for (const entry of found) {
    const group = entry.command.group;
    const held = best.get(group);
    const runs = !entry.command.disabled;
    if (!held || (runs && held.command.disabled) || (runs === !held.command.disabled && better(entry, held) < 0)) best.set(group, entry);
  }
  const groups = (a: Entry, b: Entry) => {
    const [x, y] = [best.get(a.command.group)!, best.get(b.command.group)!];
    return Number(!!x.command.disabled) - Number(!!y.command.disabled) || better(x, y);
  };

  return found
    .sort((a, b) => groups(a, b) || byGroup(a.command, b.command) || better(a, b) || a.index - b.index)
    .map((entry) => entry.command);
}
