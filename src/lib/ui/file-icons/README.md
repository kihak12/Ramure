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
- the picture of an icon in `outline/`, in the color of the family, is marked `stroke-hue`; the
  fold and the picture of an icon in `solid/`, which read on that color, `fill-on` and
  `stroke-on`. The colors still written in the files are those of the set as it was given; the
  theme replaces every one of them.

The set was changed for the application:

- an icon with a label of its own (PDF, JS, PNG…) lost its label: its letters were text far under
  the 10.5 px the guidelines allow at 16 px (section 1), and could not be read. It is drawn as the
  icons of the families instead, its sheet and the picture of what the file holds: that of its
  family in the set (code, image, spreadsheet, sound, video, document), or one drawn for Ramure in
  the same line (braces, a database, a feed, a pen nib, a printer, a board, a box, a window, a
  disc). Section 7 lists them;
- the clip of `video.svg` was taken out, which changed no pixel: an icon holds no `id`, which two
  icons of a list would share;
- `FileIcon.svelte` thickens the lines, too thin at 16 px.

An icon therefore holds a drawing only: no script, no link, no text and no `id`, and every color
in it is marked; every icon but the empty sheet holds a picture. The same tests check it.
