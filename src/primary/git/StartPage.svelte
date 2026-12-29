<script lang="ts">
  import { onMount, tick } from 'svelte';
  import Icon, { type IconName } from '../ui/Icon.svelte';
  import { focusBack } from '../ui/focus';
  import Logo from '../ui/Logo.svelte';
  import { appIcon, readAppIcon } from '../settings/appIconState.svelte';
  import type { Repo } from './repo.svelte';
  import { workspace } from './workspace.svelte';

  let { repo }: { repo: Repo } = $props();

  const recents = $derived(workspace.recents);
  // The icon chosen in the settings takes the place of the Ramure icon, as it is (13.7). Until the
  // core has said which is in use, the place stays empty: neither shows only to give way.
  const own = $derived(appIcon.inUse?.mark ?? null);
  onMount(() => {
    if (!appIcon.read) void readAppIcon();
  });
  const relative = new Intl.RelativeTimeFormat('en-US', { numeric: 'auto' });

  function ago(at: number) {
    const minutes = Math.round((at - Date.now()) / 60_000);
    if (minutes === 0) return 'just now';
    if (Math.abs(minutes) < 60) return relative.format(minutes, 'minute');
    const hours = Math.round(minutes / 60);
    if (Math.abs(hours) < 24) return relative.format(hours, 'hour');
    return relative.format(Math.round(hours / 24), 'day');
  }

  let startEl = $state<HTMLElement>();

  /** "Remove from the list": the row goes with its cross; the keyboard goes to the row that takes
   *  its place, the previous one, else to "Open repository…" (guidelines, 11). */
  async function forget(path: string, at: number) {
    workspace.forget(path);
    await tick();
    const rows = startEl?.querySelectorAll<HTMLElement>('button.recent') ?? [];
    focusBack(rows[Math.min(at, rows.length - 1)] ?? startEl?.querySelector<HTMLElement>('button.action'));
  }
</script>

{#snippet action(icon: IconName, title: string, text: string, run: () => void)}
  <button class="action" type="button" onclick={run}>
    <span class="glyph"><Icon name={icon} size={20} /></span>
    <span class="words"><b>{title}</b><small>{text}</small></span>
  </button>
{/snippet}

<div class="start" bind:this={startEl}>
  <div class="inner">
    <header>
      <span class="mark" class:tile={appIcon.read && !own}>
        {#if own}
          <img src={own} alt="" width="62" height="62" />
        {:else if appIcon.read}
          <Logo size={42} />
        {/if}
      </span>
      <div>
        <h1>Ramure</h1>
        <p>Open a repository to see its graph.</p>
      </div>
    </header>

    {#if repo.error}
      <p class="error" role="alert"><Icon name="warning" /> <span>{repo.error}</span></p>
    {/if}

    <div class="actions">
      {@render action('folder', 'Open repository…', 'A folder on this computer', () => void workspace.pick())}
      {@render action('cloud', 'Clone repository…', 'From an HTTPS or SSH URL', () => (workspace.cloning = true))}
      {@render action('plus', 'Initialize repository…', 'In an existing folder', () => void workspace.init())}
    </div>

    {#if recents.length}
      <section>
        <span class="label">Recent repositories</span>
        <ul>
          {#each recents as recent, i (recent.path)}
            <li style:--i={i}>
              <button class="recent" type="button" onclick={() => void workspace.openPath(recent.path)} title={recent.path}>
                <Icon name="branch" size={16} />
                <b>{recent.name}</b>
                <span class="path mono">{recent.path}</span>
                <span class="when">{ago(recent.at)}</span>
              </button>
              <button class="forget" type="button" aria-label="Remove {recent.name} from the list" title="Remove from the list" onclick={() => void forget(recent.path, i)}>
                <Icon name="x" size={14} />
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>
</div>

<style>
  .start {
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: grid;
    place-items: start center;
    margin: 8px;
    padding: 9vh 24px 32px;
    border-radius: var(--radius-card);
    background: var(--panel);
  }
  .inner {
    width: min(680px, 100%);
    display: grid;
    gap: 24px;
    animation: rise var(--t-slow) var(--ease) both;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
  header {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  /* The icon of the application: the symbol in white on its blue tile, or the image chosen in the
     settings, as it is, with no tile (13.7). */
  .mark {
    display: grid;
    flex: none;
    place-items: center;
    width: 62px;
    height: 62px;
  }
  .mark.tile {
    border-radius: var(--radius-card);
    color: var(--on-brand);
    background: var(--brand);
  }
  .mark img {
    display: block;
    width: 100%;
    height: 100%;
  }
  h1 {
    margin: 0;
    font-size: var(--fs-display);
    font-weight: var(--fw-strong);
    letter-spacing: -0.01em;
  }
  header p {
    margin: 2px 0 0;
    color: var(--muted);
    font-size: var(--fs-body);
  }
  .error {
    display: flex;
    gap: 8px;
    margin: 0;
    padding: 10px 12px;
    border-radius: var(--radius);
    background: var(--bad-soft);
    color: var(--bad);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .error span {
    color: var(--ink);
  }
  .actions {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  .action {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border: 1px solid var(--line);
    /* A large standard button: the corners of everything that can be clicked (guidelines, sections 5 and 9.1). */
    border-radius: var(--radius-s);
    background: var(--raised);
    box-shadow: var(--shadow-soft);
    cursor: pointer;
    text-align: left;
    transition:
      transform var(--t-fast) var(--ease),
      background var(--t-fast) var(--ease),
      border-color var(--t-fast) var(--ease);
  }
  /* A button: on hover, the --hover background and a stronger border; it does not float (section 9.1). */
  .action:hover {
    background: var(--hover);
    border-color: color-mix(in srgb, var(--muted) 45%, var(--line));
  }
  .action:active {
    transform: scale(0.97);
  }
  /* The icon alone, with no square behind it: a --hover background would blend with --raised in
     dark, and with the hovered button. It informs: no accent, which is kept for the primary, the
     focus and the active element (guidelines, sections 2.3 and 9.1). */
  .glyph {
    flex: none;
    display: grid;
    color: var(--muted);
  }
  .words {
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.3;
  }
  .words small {
    color: var(--muted);
    font-size: var(--fs-small);
  }
  section {
    display: grid;
    gap: 8px;
  }
  ul {
    list-style: none;
    margin: 0 -6px;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    border-radius: var(--radius);
    animation: rise var(--t-slow) var(--ease) both;
    animation-delay: calc(var(--i) * var(--t-step) + var(--t-fast));
    transition: background var(--t-fast) var(--ease);
  }
  /* The background follows the pointer, and the keyboard focus: a click leaves no hover behind (guidelines, 9.6). */
  li:hover,
  li:has(:focus-visible),
  li:has(:global(.focus-ring)) {
    background: var(--hover);
  }
  .recent {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border: 0;
    /* The ring of the keyboard follows the corners of the row (guidelines, 9.6). */
    border-radius: var(--radius);
    background: none;
    cursor: pointer;
    text-align: left;
    color: var(--ink);
  }
  .recent :global(svg) {
    color: var(--muted);
  }
  .recent b {
    flex: none;
    max-width: 40%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--muted);
    font-size: var(--fs-small);
  }
  .when {
    flex: none;
    color: var(--muted);
    font-size: var(--fs-small);
  }
  .forget {
    flex: none;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    margin-right: 6px;
    border: 0;
    border-radius: var(--radius-s);
    background: none;
    color: var(--muted);
    cursor: pointer;
    opacity: 0;
    transition:
      background var(--t-fast) var(--ease),
      opacity var(--t-fast) var(--ease),
      transform var(--t-fast) var(--ease);
  }
  /* When pressed, a button shrinks to 97% (guidelines, sections 8 and 9.1). */
  .forget:active {
    transform: scale(0.97);
  }
  /* The cross shows with the row, on hover and while the row holds the keyboard (9.6). */
  li:hover .forget,
  li:has(:focus-visible) .forget,
  li:has(:global(.focus-ring)) .forget {
    opacity: 1;
  }
  .forget:hover {
    background: var(--line);
    color: var(--ink);
  }
</style>
