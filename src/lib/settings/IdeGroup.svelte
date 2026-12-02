<script lang="ts">
  // The group "IDE" of the "Git" section (guidelines, 9.18, "IDE"): the IDEs found, each shown in
  // the tab row or not, the programs added by hand, "Look again" and "Add another…".
  import { tick } from 'svelte';
  import { open as pick } from '@tauri-apps/plugin-dialog';
  import { ides } from '../git/ide.svelte';
  import { prefs, type Ide } from '../git/prefs.svelte';
  import { announcer } from '../ui/announce.svelte';
  import { focusBack } from '../ui/focus';
  import Switch from '../ui/Switch.svelte';
  import SettingRow from './SettingRow.svelte';

  let told = $state('');
  let refused = $state<{ text: string; reason?: string } | null>(null);
  let addButton = $state<HTMLButtonElement>();
  let section = $state<HTMLElement>();

  const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

  async function lookAgain() {
    refused = null;
    const fresh = await ides.look();
    told = fresh ? `${plural(fresh, 'new IDE')} found.` : 'No new IDE found.';
    announcer.say(told);
  }

  async function addAnother() {
    told = '';
    refused = null;
    let chosen: string | string[] | null;
    try {
      chosen = await pick({ title: 'Choose the program of your IDE', multiple: false, directory: false });
    } catch (e) {
      // What happened, what to do, then the reason as the system gave it (guidelines, 12).
      refused = { text: 'The file picker could not open. Try again, or put the program of your IDE in the PATH, then “Look again”.', reason: e instanceof Error ? e.message : String(e) };
      return;
    }
    if (typeof chosen !== 'string') return;
    try {
      const ide = await ides.add(chosen);
      told = `${ide.name} added.`;
      announcer.say(told);
    } catch (e) {
      refused = { text: typeof e === 'string' ? e : String(e) };
    }
  }

  /** "Remove": the keyboard goes to the switch of the row that takes its place, or of the one
   *  before, or to "Add another…" (guidelines, 11). */
  async function remove(ide: Ide, index: number) {
    ides.remove(ide);
    told = `${ide.name} removed.`;
    announcer.say(told);
    await tick();
    const switches = section ? [...section.querySelectorAll<HTMLElement>('[role="switch"]')] : [];
    focusBack(switches[index] ?? switches[index - 1] ?? addButton);
  }
</script>

<!-- The rows are children of the section: the line between two settings is drawn there (9.18). -->
<section class="group" aria-labelledby="group-ide" bind:this={section}>
  <h3 id="group-ide">IDE</h3>
  <p class="note">The IDEs that are on are offered at the right of the tabs. Every IDE found stays in the command palette.</p>
  {#if ides.found === null}
    <p class="note"><span class="spinner" aria-hidden="true"></span> Looking for the IDEs…</p>
  {:else if !ides.all.length}
    <p class="note">No IDE was found. Ramure looks for VS Code, the IDEs of JetBrains, Cursor, Zed and Sublime Text. If yours is elsewhere, add it with “Add another…”.</p>
  {:else}
    {#each ides.all as ide, index (ide.id)}
      <SettingRow id="set-ide-{index}" name={ide.name} help={ide.path} code>
        <div class="row-control">
          <Switch id="set-ide-{index}" describedby="set-ide-{index}-help" on={!prefs.ideHidden.includes(ide.id)} onchange={(on) => ides.show(ide, on)} />
          {#if ides.added(ide)}
            <button class="btn ghost small" type="button" aria-label="Remove {ide.name}" onclick={() => void remove(ide, index)}>Remove</button>
          {/if}
        </div>
      </SettingRow>
    {/each}
  {/if}
  <div class="actions">
    <!-- It keeps the width of its longer label: "Add another…" does not move (9.1). -->
    <button class="btn small labels" type="button" disabled={ides.looking} onclick={() => void lookAgain()}>
      <span class:off={ides.looking}>Look again</span><span class:off={!ides.looking}>Looking…</span>
    </button>
    <button class="btn small" type="button" bind:this={addButton} onclick={() => void addAnother()}>Add another…</button>
  </div>
  {#if refused}
    <p class="refused" role="alert">{refused.text}{#if refused.reason}<span class="reason mono">{refused.reason}</span>{/if}</p>
  {:else if told}
    <p class="told">{told}</p>
  {/if}
</section>

<style>
  .note {
    margin: 0;
    color: var(--muted);
    font-size: var(--fs-small);
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .row-control {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .actions {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }
  .told,
  .refused {
    margin: 8px 0 0;
    font-size: var(--fs-small);
  }
  .told {
    color: var(--muted);
  }
  .refused {
    color: var(--bad);
  }
  .reason {
    display: block;
    color: var(--muted);
  }
  /* The two labels in one cell: the button has the width of the longer. The one not shown is
     hidden from the eye and from the accessible name. */
  .labels {
    display: inline-grid;
  }
  .labels > span {
    grid-area: 1 / 1;
  }
  .labels > .off {
    visibility: hidden;
  }
</style>
