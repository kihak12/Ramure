<script lang="ts">
  import { tick } from 'svelte';
  import FilesSection from './FilesSection.svelte';
  import GeneralSection from './GeneralSection.svelte';
  import GitSection, { type OpenRepositories } from './GitSection.svelte';
  import KeysSection from './KeysSection.svelte';
  import SshSection from './SshSection.svelte';
  import { updates } from '../app/updates.svelte';
  import { SECTIONS, settingsPage } from '../app/settingsPage.svelte';

  // The settings page (guidelines, section 9.18): the navigation on the left, the section on the right.
  let { repositories }: { repositories: OpenRepositories } = $props();

  let nav = $state<HTMLElement>();

  // On opening, the focus goes to the entry of the current section.
  $effect(() => {
    if (!settingsPage.open) return;
    void tick().then(() => nav?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  });

  /** The arrows move from one section to the next, and the section shows at once. */
  function onNavKey(event: KeyboardEvent) {
    const index = SECTIONS.findIndex((s) => s.id === settingsPage.section);
    const moves: Record<string, number> = { ArrowDown: index + 1, ArrowUp: index - 1, Home: 0, End: SECTIONS.length - 1 };
    if (!(event.key in moves)) return;
    event.preventDefault();
    const next = SECTIONS[Math.max(0, Math.min(SECTIONS.length - 1, moves[event.key]))];
    settingsPage.section = next.id;
    void tick().then(() => nav?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
  }
</script>

<div class="page">
  <!-- svelte-ignore a11y_no_noninteractive_element_to_interactive_role -->
  <nav class="nav" bind:this={nav} role="tablist" aria-label="Settings sections" aria-orientation="vertical" onkeydown={onNavKey}>
    <span class="label">Settings</span>
    {#each SECTIONS as section (section.id)}
      {@const current = section.id === settingsPage.section}
      <button
        type="button"
        role="tab"
        id="settings-tab-{section.id}"
        aria-selected={current}
        aria-controls="settings-panel"
        tabindex={current ? 0 : -1}
        onclick={() => (settingsPage.section = section.id)}
      >
        {section.title}
        <!-- An update waits: the dot leads to the group "Updates" (guidelines, 9.23). -->
        {#if section.id === 'general' && updates.waiting}<span class="dot" aria-hidden="true"></span><span class="spoken">Update available</span>{/if}
      </button>
    {/each}
  </nav>

  <div class="content" id="settings-panel" role="tabpanel" aria-labelledby="settings-tab-{settingsPage.section}">
    <div class="column">
      {#if settingsPage.section === 'general'}
        <GeneralSection />
      {:else if settingsPage.section === 'git'}
        <GitSection {repositories} />
      {:else if settingsPage.section === 'ssh'}
        <SshSection />
      {:else if settingsPage.section === 'files'}
        <FilesSection />
      {:else}
        <KeysSection />
      {/if}
    </div>
  </div>
</div>

<style>
  .page {
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr);
    gap: 8px;
    height: 100%;
    padding: 8px;
  }
  .nav,
  .content {
    min-width: 0;
    min-height: 0;
    border-radius: var(--radius-card);
    background: var(--panel);
  }
  .nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 12px 6px;
    overflow-y: auto;
  }
  .nav .label {
    padding: 0 8px 6px;
  }
  .nav button {
    height: 28px;
    padding: 0 8px;
    border: 0;
    border-radius: var(--radius);
    background: none;
    text-align: left;
    cursor: pointer;
    transition: background var(--t-fast) var(--ease);
  }
  .nav button:hover {
    background: var(--hover);
  }
  .nav button {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-pill);
    background: var(--accent);
  }
  .nav button[aria-selected='true'] {
    background: var(--sel);
    font-weight: var(--fw-strong);
  }
  /* Keyboard focus: an inner ring on the row, as in every list (section 9.6). */
  .nav button:focus-visible {
    outline: none;
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
  .content {
    overflow-y: auto;
    container-type: inline-size;
  }
  /* The groups of a section, 24 px apart (guidelines, 9.18). */
  .column {
    display: grid;
    gap: 24px;
    max-width: 640px;
    padding: 24px;
  }
  /* A group of settings: its title, then its rows, 12 px apart; two settings of a group are
     parted by a --line-soft line, 12 px from each (guidelines, 9.18). */
  .column :global(.group) {
    display: grid;
    gap: 12px;
  }
  .column :global(.group > .setting + .setting) {
    padding-top: 12px;
    border-top: 1px solid var(--line-soft);
  }
  .column :global(.group h3) {
    margin: 0;
    font-size: var(--fs-label);
    font-weight: var(--fw-strong);
    color: var(--muted);
  }
  /* A field is 32 px high (section 4.3); a list already is (ui/Select). */
  .column :global(.field) {
    height: 32px;
  }
</style>
