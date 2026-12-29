<script lang="ts">
  // The changed files as a list or as a tree: one choice for every list, in the header of a list
  // (guidelines, 9.6 and 9.19).
  import Choice from '../ui/Choice.svelte';
  import { prefs, savePrefs } from '../settings/prefs.svelte';
  import type { ChangesView } from '../../domain/settings/model/settings';

  const uid = $props.id();
  const VIEWS = [
    { value: 'list', label: 'List', icon: 'rows' },
    { value: 'tree', label: 'Tree', icon: 'tree' },
  ] as const satisfies readonly { value: ChangesView; label: string; icon: 'rows' | 'tree' }[];

  // In a line that does not wrap (`data-fit`), the names give way to the icons when they do not
  // fit, and come back once the line is as wide as it was with them (9.19).
  let box = $state<HTMLElement>();
  let iconsOnly = $state(false);
  $effect(() => {
    const line = box?.closest<HTMLElement>('[data-fit]');
    if (!line) return;
    let needed = 0;
    const fit = () => {
      if (!iconsOnly && line.scrollWidth > line.clientWidth) {
        needed = line.scrollWidth;
        iconsOnly = true;
      } else if (iconsOnly && line.clientWidth >= needed) {
        iconsOnly = false;
      }
    };
    const watch = new ResizeObserver(fit);
    watch.observe(line);
    for (const part of line.children) watch.observe(part);
    return () => watch.disconnect();
  });
</script>

<span class="view" bind:this={box}>
  <Choice
    name="changes-view-{uid}"
    layout="segments"
    compact
    {iconsOnly}
    label="Changed files"
    value={prefs.changesView}
    options={VIEWS}
    onchange={(changesView: ChangesView) => savePrefs({ changesView })}
  />
</span>

<style>
  .view {
    display: contents;
  }
</style>
