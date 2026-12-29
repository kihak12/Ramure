// What a filter field finds (guidelines, 9.3): case and accents ignored, and a space standing for
// any separator of a name, so that "add a" finds `add-a-modal`. Pure, so that `npm test` reads it
// as it is.

/** The text in lower case and without accents: "Équipe" → "equipe". */
export const fold = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/** The separators of a name, a run of them counting as one: a space, -, _, /, ., the : of
 *  "On main: …" and the + of "Ctrl + F". Any other character is searched as it is. The palette
 *  cuts what is typed into words at them (9.12). */
export const SEPARATORS = /[\s\-_/.:+]+/g;

/** Whether `char` is one of the separators of a name. */
export const isSeparator = (char: string) => /^[\s\-_/.:+]$/.test(char);

/** A text as a filter reads it: folded, each run of separators one space. */
const read = (text: string) => fold(text).replace(SEPARATORS, ' ');

/** What a filter field looks for, from what is typed in it, the separators at both ends left out
 *  ("origin/" looks for "origin"); empty when nothing is typed, or only separators, and then every
 *  row is kept. */
export const needleOf = (typed: string) => read(typed).trim();

/** Whether one of `texts` holds `needle` (from `needleOf`); every row holds an empty one. */
export const matches = (needle: string, ...texts: string[]) => !needle || texts.some((text) => read(text).includes(needle));
