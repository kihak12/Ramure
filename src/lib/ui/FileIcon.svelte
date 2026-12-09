<script lang="ts" module>
  // The icons of the files, in the two styles of the setting "File icons" (guidelines, 7 and 9.18):
  // each is a file of `./file-icons/`, written into the page so that the theme colors it.
  const SVGS = import.meta.glob<string>('./file-icons/*/*.svg', { eager: true, query: '?raw', import: 'default' });
</script>

<script lang="ts">
  import { prefs } from '../git/prefs.svelte';
  import { fileHue, fileIcon } from './fileKind';

  /** `name`: the name or the path of the file. */
  let { name, size = 16 }: { name: string; size?: number } = $props();

  const icon = $derived(fileIcon(name));
  const svg = $derived(SVGS[`./file-icons/${prefs.fileIcons}/${icon}.svg`] ?? '');
  // The color of its family, a branch color or the gray of the theme (guidelines, 2.2 and 7).
  const hue = $derived(`var(${fileHue(icon)})`);
</script>

<!-- Its name says what the file is: the icon is hidden from screen readers (guidelines, 7). The
     markup comes from the files of `./file-icons/`, part of the application, never from a file. -->
<span
  class="file-icon"
  class:outline={prefs.fileIcons === 'outline'}
  class:solid={prefs.fileIcons === 'solid'}
  style:--hue={hue}
  style:width="{size}px"
  style:height="{size}px"
  aria-hidden="true"
>
  {@html svg}
</span>

<style>
  .file-icon {
    flex: none;
    display: block;
  }

  /* The sheet of an outline icon is drawn in the gray of the theme; a solid one is filled with the
     color of its family. The files mark the rest: `fill-hue` and `stroke-hue` take that color,
     `fill-on` and `stroke-on` the one that reads on it. */
  .file-icon :global(svg) {
    display: block;
    width: 100%;
    height: 100%;
    overflow: visible;
    color: var(--muted);
  }
  .solid :global(svg) {
    color: var(--hue);
  }
  .file-icon :global(.fill-hue) {
    fill: var(--hue);
  }
  .file-icon :global(.stroke-hue) {
    stroke: var(--hue);
  }
  .file-icon :global(.fill-on) {
    fill: var(--on-accent);
  }
  .file-icon :global(.stroke-on) {
    stroke: var(--on-accent);
  }

  /* Drawn for 40 px, a line would be 0.6 px at 16 px, too faint to be seen: the outline sheet takes
     the stroke of the application's set, 1.4 px at 16 px (guidelines, 7), passing its box by less
     than half a pixel, and the picture of a family 1 px, which keeps its details. */
  .outline :global(svg [stroke='currentColor']) {
    stroke-width: 3.5;
  }
  .file-icon :global(.stroke-hue),
  .file-icon :global(.stroke-on) {
    stroke-width: 2.5;
  }
</style>
