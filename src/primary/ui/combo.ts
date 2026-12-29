// A key combination, as it is read.

/** A combination as the keyboard names it: `Ctrl+Shift+F` reads "Ctrl + Shift + F", and
 *  `Ctrl+PageDown` "Ctrl + Page Down" (guidelines, 12). A final `+` is the key itself: `Ctrl++` reads
 *  "Ctrl + +". */
export const display = (combo: string) =>
  combo
    .split(/\+(?!$)/)
    .map((key) => ({ PageDown: 'Page Down', PageUp: 'Page Up', ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→' })[key] ?? key)
    .join(' + ');
