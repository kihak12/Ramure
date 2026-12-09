# File icons

The icons of the files, by their type, in two styles: `outline/` and `solid/`, the same names in
each. The maintainer of Ramure provided them (issue #406); they are not part of the application's
own set (`../Icon.svelte`). Section 7 of `docs/design-guidelines.md` says where they show, and
`../fileKind.ts` which name each file takes. Every icon named there exists in both styles, as
`scripts/filekind.test.mjs` checks.

`../FileIcon.svelte` writes them into the page, so that the theme can color the gray sheet of an
icon through the `color` of its root, which its sheet draws in `currentColor`. An icon therefore
holds a drawing only: no script, no link and no `id`, which two icons of a list would share (the
clip of `video.svg` was removed for this; it changed no pixel). The same test checks it. The gray
label of `outline/rar.svg`, `outline/txt.svg` and `outline/zip.svg` is drawn in `currentColor`
too, so that it takes the gray of the theme; and the component thickens the lines of the outline
icons, too thin at 16 px.
