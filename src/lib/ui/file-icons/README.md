# File icons

The icons of the files, by their type, in two styles: `outline/` and `solid/`, the same names in
each. The maintainer of Ramure provided them (issue #406); they are not part of the application's
own set (`../Icon.svelte`). Section 7 of `docs/design-guidelines.md` says where they show, and
`../fileKind.ts` which icon each file takes and in which color. Every icon named there exists in
both styles, as `scripts/filekind.test.mjs` checks.

`../FileIcon.svelte` writes them into the page, so that the theme gives their colors, those of
the application (guidelines, 2.2 and 7):

- the sheet is drawn in `currentColor`: the gray of the theme in `outline/`, the color of the
  family of the file in `solid/`;
- a part in the color of the family is marked `fill-hue` or `stroke-hue`, and a part that reads
  on it `fill-on` or `stroke-on`. The colors still written in the files are those of the set as it
  was given; the theme replaces every one of them.

The set was changed for the application:

- the letters of the label of an icon (PDF, JS, PNG…) were taken out: at 16 px they were text far
  under the 10.5 px the guidelines allow (section 1), and could not be read;
- in `solid/`, an icon with a label of its own was then a bare sheet: it was given the picture of
  what the file holds, that of its family in the set (code, image, spreadsheet, sound, video,
  document), or one drawn for Ramure in the same line (braces, a database, a feed, a pen nib, a
  printer, a board, a box, a window, a disc). Section 7 lists them;
- the clip of `video.svg` was taken out, which changed no pixel: an icon holds no `id`, which two
  icons of a list would share;
- `FileIcon.svelte` thickens the lines, too thin at 16 px.

An icon therefore holds a drawing only: no script, no link, no text and no `id`, and every color
in it is marked; in `solid/`, every icon but the empty sheet holds a picture. The same tests check
it.
