<script lang="ts">
  import type { Snippet } from 'svelte';
  import { announcer } from '../ui/announce.svelte';

  /**
   * The row of a setting: its name and its help on the left, its control on the right (guidelines,
   * section 9.18).
   * `error`: the value entered is not valid, and it has not been applied.
   * `busy`: the setting is being applied, and what that is doing.
   * `group`: the control is a choice (section 9.19). It sits under the name, on the whole width,
   * and `{id}-name` is what names it.
   * `fact`: the name states something and labels no field: its control, a button, names itself.
   * `named`: the control is named by `aria-labelledby` pointing to `{id}-name`, on the right of the
   * name, as a choice in segments: the name is no `<label>`.
   * `after`: what goes with the control, under its error.
   */
  let {
    id,
    name,
    help = '',
    error = '',
    busy = '',
    group = false,
    fact = false,
    named = false,
    code = false,
    children,
    after,
  }: { id: string; name: string; help?: string; error?: string; busy?: string; group?: boolean; fact?: boolean; named?: boolean; code?: boolean; children?: Snippet; after?: Snippet } = $props();

  // What the setting is doing, said through the region kept in the page (guidelines, 11).
  $effect(() => {
    if (busy) announcer.say(busy);
  });
</script>

<div class="setting" class:group>
  <div class="text">
    {#if group || fact || named}
      <span class="name" id="{id}-name">{name}</span>
    {:else}
      <label class="name" for={id}>{name}</label>
    {/if}
    <!-- `code`: the help is the path of a program, in the code font, cut at its start so that the
         name of the program stays, whole in its tooltip (9.18, "IDE"). The marks of a left-to-right
         text at both ends keep its slashes in place in a block written from the right. -->
    {#if help}<p id="{id}-help" class:mono={code} class:path={code} title={code ? help : undefined}>{code ? `\u200e${help}\u200e` : help}</p>{/if}
  </div>
  <div class="control">
    {@render children?.()}
    {#if error}
      <p class="error" id="{id}-error" role="alert">{error}</p>
    {:else if busy}
      <p class="busy"><span class="spinner" aria-hidden="true"></span>{busy}</p>
    {/if}
    {@render after?.()}
  </div>
</div>

<style>
  .setting {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 240px;
    gap: 16px;
    align-items: start;
  }
  .text {
    display: grid;
    gap: 2px;
    /* The name is level with the control: 32 px, like a field. */
    padding-top: 6px;
  }
  /* A long word, the address of a server, breaks rather than leaving its column. */
  .name {
    font-size: var(--fs-body);
    overflow-wrap: anywhere;
  }
  .group {
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  .group .text {
    padding-top: 0;
  }
  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--fs-small);
  }
  p.path {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl;
    text-align: left;
  }
  .control {
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .error {
    color: var(--bad);
    overflow-wrap: anywhere;
  }
  .busy {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  /* Narrow column: the control goes under its name. */
  @container (max-width: 480px) {
    .setting {
      grid-template-columns: minmax(0, 1fr);
      gap: 6px;
    }
  }
</style>
