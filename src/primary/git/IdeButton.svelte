<script lang="ts">
  // The IDE, at the right end of the tab row (guidelines, 9.7): the own icon of the IDE that a
  // click opens; from two IDEs shown, a chevron that lists them.
  import Icon from '../ui/Icon.svelte';
  import { keys } from '../app/keys.svelte';
  import { display } from '../ui/combo';
  import { menu, type MenuItem } from '../ui/menu.svelte';
  import { ides } from '../settings/ide.svelte';

  let { folder }: { folder: string } = $props();

  const ide = $derived(ides.current);
  const combo = $derived(keys.binding('open-ide'));
  let moreEl = $state<HTMLButtonElement>();

  function items(): MenuItem[] {
    return ides.shown.map((each) => ({
      label: `Open in ${each.name}`,
      image: each.icon ?? undefined,
      icon: each.icon ? undefined : 'code',
      keys: each.id === ide?.id ? combo : undefined,
      run: () => void ides.open(each, folder),
    }));
  }
</script>

{#if ide}
  <div class="ide">
    <button
      class="open"
      type="button"
      aria-label="Open in {ide.name}"
      title="Open this repository in {ide.name}{combo ? ` (${display(combo)})` : ''}"
      onclick={() => void ides.open(ide, folder)}
    >
      {#if ide.icon}<img src={ide.icon} alt="" width="18" height="18" />{:else}<Icon name="code" size={18} />{/if}
    </button>
    {#if ides.shown.length > 1}
      <button
        class="more"
        type="button"
        bind:this={moreEl}
        aria-label="Choose the IDE"
        aria-haspopup="menu"
        aria-expanded={menu.isUnder(moreEl)}
        title={menu.isUnder(moreEl) ? undefined : 'Open this repository in another IDE'}
        onclick={(event) => moreEl && menu.openUnder(moreEl, items, event.detail === 0)}
      >
        <Icon name="chevron" size={14} />
      </button>
    {/if}
  </div>
{/if}

<style>
  .ide {
    flex: none;
    display: flex;
    align-items: center;
  }
  /* --muted at rest, --ink on hover, as "View" (9.2): the angle brackets of an IDE with no icon of
     its own, and the chevron (7). */
  button {
    display: grid;
    place-items: center;
    height: 30px;
    border: 0;
    border-radius: var(--radius-s);
    background: none;
    color: var(--muted);
    cursor: pointer;
    transition:
      background var(--t-fast) var(--ease),
      color var(--t-fast) var(--ease),
      transform var(--t-fast) var(--ease);
  }
  .open {
    width: 30px;
  }
  .more {
    width: 24px;
  }
  button:hover,
  .more[aria-expanded='true'] {
    background: var(--hover-side);
    color: var(--ink);
  }
  button:active {
    transform: scale(0.97);
  }
  /* A button that opens a menu: its chevron turned down (9.1). */
  .more :global(svg) {
    transform: rotate(90deg);
  }
  img {
    width: 18px;
    height: 18px;
    object-fit: contain;
  }
</style>
