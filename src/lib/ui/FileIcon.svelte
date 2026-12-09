<script lang="ts" module>
  // The icons of the files, in the two styles of the setting "File icons" (guidelines, 7 and 9.18):
  // each is a file of `./file-icons/`, written into the page so that the theme can color its sheet.
  const SVGS = import.meta.glob<string>('./file-icons/*/*.svg', { eager: true, query: '?raw', import: 'default' });

  // The icons that the set draws in a neutral gray, the sheet of the solid ones and the label of
  // the outline ones (whose files draw it in `currentColor`): they take the gray of the theme. So
  // does the empty sheet, a file of no type known, which "Solid" fills with the color of the images.
  const NEUTRAL = new Set(['rar', 'txt', 'zip', 'empty']);
</script>

<script lang="ts">
  import { prefs } from '../git/prefs.svelte';
  import { fileIcon } from './fileKind';

  /** `name`: the name or the path of the file. */
  let { name, size = 16 }: { name: string; size?: number } = $props();

  const icon = $derived(fileIcon(name));
  const svg = $derived(SVGS[`./file-icons/${prefs.fileIcons}/${icon}.svg`] ?? '');
  // The sheet of an outline icon, or of a neutral solid one, is drawn in the theme's gray: it then
  // reads on every background, a selected row included. The labels keep the colors of the set.
  const outline = $derived(prefs.fileIcons === 'outline');
  const themed = $derived(outline || NEUTRAL.has(icon));
</script>

<!-- Its name says what the file is: the icon is hidden from screen readers (guidelines, 7). The
     markup comes from the files of `./file-icons/`, part of the application, never from a file. -->
<span class="file-icon" class:outline class:themed style:width="{size}px" style:height="{size}px" aria-hidden="true">
  {@html svg}
</span>

<style>
  .file-icon {
    flex: none;
    display: block;
  }

  .file-icon :global(svg) {
    display: block;
    width: 100%;
    height: 100%;
  }

  .themed :global(svg) {
    color: var(--muted);
  }

  /* Drawn for 40 px, the lines of an outline icon would be 0.6 px at 16 px, too faint to be seen:
     the sheet takes the stroke of the application's set, 1.4 px at 16 px (guidelines, 7), and may
     pass its box by less than half a pixel; the picture of a family, 1 px, which keeps its
     details. */
  .outline :global(svg) {
    overflow: visible;
  }
  .outline :global(svg [stroke='currentColor']) {
    stroke-width: 3.5;
  }
  .outline :global(svg [stroke]:not([stroke='currentColor'])) {
    stroke-width: 2.5;
  }
</style>
