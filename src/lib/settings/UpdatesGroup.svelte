<script module lang="ts">
  /** What the answer of the last check said, kept while the settings come and go. */
  let told = '';
</script>

<script lang="ts">
  import { tick } from 'svelte';
  import { focusBack } from '../ui/focus';
  import { prefs, savePrefs } from '../git/prefs.svelte';
  import { workspace } from '../git/workspace.svelte';
  import { mayRestart, restartLosses } from '../ssh/guard';
  import { files } from '../files/files.svelte';
  import { ssh } from '../ssh/ssh.svelte';
  import Switch from '../ui/Switch.svelte';
  import { date } from '../ui/dates';
  import Icon from '../ui/Icon.svelte';
  import ProgressBar from '../ui/ProgressBar.svelte';
  import { updates } from '../ui/updates.svelte';
  import SettingRow from './SettingRow.svelte';
  import { announcer } from '../ui/announce.svelte';

  // The group "Updates" of the settings (guidelines, section 9.23): the version that runs, the
  // check, and the box of a version that waits, whose install takes two steps.

  const RELEASES = 'github.com/kihak12/Ramure/releases';

  const info = $derived(updates.info);
  const found = $derived(updates.found);
  const phase = $derived(updates.phase);
  const checked = $derived(updates.checked);

  // The answer to "Check for updates", and a version found: said once each, not again when the
  // page is shown again (11). The box then says its changes in its own region.
  $effect(() => {
    if (updates.checking || !checked || checked.failure || !checked.manual) return;
    const answer = found ? `Version ${found.version} is available.` : 'Ramure is up to date.';
    if (told === `${checked.at}:${answer}`) return;
    told = `${checked.at}:${answer}`;
    announcer.say(answer);
  });

  // "Checked 5 min ago": the words follow the clock.
  let now = $state(Date.now());
  $effect(() => {
    const timer = window.setInterval(() => (now = Date.now()), 30_000);
    return () => window.clearInterval(timer);
  });

  function ago(at: number) {
    const minutes = Math.floor((now - at) / 60_000);
    if (minutes < 1) return 'just now';
    if (minutes < 60) return `${minutes} min ago`;
    const hours = Math.floor(minutes / 60);
    return hours < 24 ? `${hours} h ago` : `${Math.floor(hours / 24)} d ago`;
  }

  const megabytes = (bytes: number) => (bytes / 1_048_576).toFixed(1);

  /** Why "Check for updates" is disabled while a version is on its way; empty when it is not. */
  const settled = $derived(
    !found || phase === 'idle' || phase === 'available'
      ? ''
      : phase === 'ready'
        ? `Version ${found.version} is ready to install.`
        : phase === 'installing'
          ? `Version ${found.version} is installing.`
          : `Version ${found.version} is downloading.`,
  );

  const percent = $derived(updates.progress.total ? Math.min(100, (updates.progress.done / updates.progress.total) * 100) : null);
  const received = $derived(
    updates.progress.total ? `${megabytes(updates.progress.done)} of ${megabytes(updates.progress.total)} MB` : `${megabytes(updates.progress.done)} MB`,
  );

  // The button of a step gives way to the next one: the focus follows, so that the keyboard does
  // not lose its place in the box. A step that ends later, a download, takes it only from the box,
  // or from nowhere: never from the setting or the field it went to meanwhile (9.23).
  let box = $state<HTMLElement>();
  async function follow() {
    await tick();
    const active = document.activeElement;
    if (active && active !== document.body && active.isConnected && !box?.contains(active)) return;
    focusBack(box?.querySelector<HTMLButtonElement>('button'));
  }

  function download() {
    void updates.download().then(follow);
    void follow();
  }

  async function cancel() {
    await updates.cancel();
    await follow();
  }

  /** "Restart and install…": always asks, and says what the restart would close. */
  async function restart() {
    if (!found || !info) return;
    const sessions = [...ssh.sessions, ...workspace.tabs.flatMap((tab) => tab.repo.terminals.sessions)];
    const live = ['starting', 'listening', 'waiting'];
    const tunnels = ssh.sessions
      .filter((session) => session.kind === 'ssh')
      .reduce((n, session) => n + ssh.tunnelsOf(session).filter((row) => live.includes(row.state.state)).length, 0);
    const repos = workspace.tabs
      .filter((tab) => tab.repo.path)
      .map((tab) => ({ name: workspace.title(tab), message: tab.repo.message.trim() !== '', busy: tab.repo.busy !== '' }));
    if (await mayRestart(found.version, info.installer, await restartLosses(sessions, tunnels, repos, files.running, files.unsent))) {
      void updates.install().then(follow);
    } else {
      await follow();
    }
  }

  let checkButton = $state<HTMLButtonElement>();
</script>

<section class="group" aria-labelledby="group-updates">
  <h3 id="group-updates">Updates</h3>
  {#if info}
    <SettingRow
      id="set-version"
      name="Version {info.version}"
      help={info.canUpdate ? '' : `This copy was built from the sources and cannot update itself. New versions are on ${RELEASES}.`}
      fact
    >
      {#if info.canUpdate}
        <!-- While it runs, the button says so (guidelines, 9.1). A version that downloads, is ready
             or installs is not looked for again: the box is the reason, and the tooltip says it. -->
        <button
          class="btn small check"
          type="button"
          bind:this={checkButton}
          disabled={updates.checking || settled !== ''}
          title={settled}
          onclick={async () => {
            // Disabled while it checks, it drops the keyboard: it gets it back after (guidelines, 11).
            const keyboard = document.activeElement === checkButton;
            await updates.check(true);
            await tick();
            const active = document.activeElement;
            if (keyboard && (!active || active === document.body) && checkButton && !checkButton.disabled) focusBack(checkButton);
          }}
        >
          {updates.checking ? 'Checking…' : 'Check for updates'}
        </button>
        {#if !updates.checking && checked}
          {#if checked.failure}
            <!-- Announced when it follows a click; a check that failed on its own waits to be read. -->
            <p class="result" role={checked.manual ? 'alert' : undefined}>
              <span class="bad"><Icon name="warning" size={14} /></span>
              <span>
                <!-- A failure with no reason from the system is not the network: it says itself what to do. -->
                {#if checked.manual || !checked.failure.reason}{checked.failure.message}{:else}The last automatic check failed {ago(checked.at)}. Check your connection, then try again.{/if}
              </span>
            </p>
            {#if checked.failure.reason}<p class="reason mono">{checked.failure.reason}</p>{/if}
          {:else if !found}
            <p class="result">
              <span class="ok"><Icon name="check" size={14} /></span>
              <span>Ramure is up to date. <span class="muted">Checked {ago(checked.at)}.</span></span>
            </p>
          {/if}
        {/if}
      {/if}
    </SettingRow>

    {#if found}
      <div class="box" bind:this={box}>
        <!-- The state of the version, announced as it changes. -->
        <div class="text" role="status">
          {#if phase === 'downloading' || phase === 'verifying'}
            <p class="head">Downloading version {found.version}…</p>
            {#if phase === 'verifying'}
              <p class="wait"><span class="spinner" aria-hidden="true"></span>Verifying…</p>
            {:else}
              <!-- On one line, as high as a line of text: the button under it keeps its place from
                   one state to the next. The figures change with every chunk: they are not read. -->
              <div class="progress">
                <ProgressBar {percent} />
                <p class="figures" aria-hidden="true">{received}</p>
              </div>
            {/if}
          {:else if phase === 'ready'}
            <p class="head">Version {found.version} is ready to install</p>
            <p>Nothing changes until you restart. You can keep working.</p>
          {:else if phase === 'installing'}
            <p class="head">Installing version {found.version}…</p>
            <p class="wait"><span class="spinner" aria-hidden="true"></span>Ramure restarts when it is done.</p>
          {:else}
            <p class="head">Version {found.version} is available</p>
            <p>{found.published ? `Published ${date(found.published)}. ` : ''}What changed is on {RELEASES}.</p>
          {/if}
        </div>
        {#if phase === 'available'}
          <div><button class="btn small" type="button" onclick={download}>Download update</button></div>
        {:else if phase === 'downloading' || phase === 'verifying'}
          <!-- While it verifies, nothing is left to stop: the button keeps its place. -->
          <div><button class="btn small" type="button" disabled={phase === 'verifying'} onclick={() => void cancel()}>Stop downloading</button></div>
        {:else if phase === 'ready'}
          <div><button class="btn small" type="button" onclick={() => void restart()}>Restart and install…</button></div>
        {/if}
      </div>
      <!-- Under the box, on the card: the color of a failure does not read on the tint. -->
      {#if updates.failed}
        <div class="failure">
          <p class="result" role="alert">
            <span class="bad"><Icon name="warning" size={14} /></span>
            <span>{updates.failed.message}</span>
          </p>
          {#if updates.failed.reason}<p class="reason mono">{updates.failed.reason}</p>{/if}
        </div>
      {/if}
    {/if}

    {#if info.canUpdate}
      <SettingRow
        id="set-update-check"
        name="Automatic update check"
        help="At startup, then once a day, Ramure asks GitHub whether a newer version exists; nothing is downloaded or installed on its own. Off, Ramure never contacts the network on its own: use “Check for updates”."
      >
        <Switch id="set-update-check" describedby="set-update-check-help" on={prefs.updateCheck} onchange={(on) => savePrefs({ updateCheck: on })} />
      </SettingRow>
    {/if}

  {/if}
</section>

<style>
  /* A small button, 24 px: 2 px lower, it is level with the name. */
  .check {
    justify-self: start;
    margin-top: 2px;
  }
  p {
    margin: 0;
    font-size: var(--fs-small);
  }
  /* A result: its icon, in the color of the state, then the words in --ink. */
  .result {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    overflow-wrap: anywhere;
  }
  .result :global(svg) {
    flex: none;
    margin-top: 1px;
  }
  .ok {
    color: var(--ok);
  }
  .bad {
    color: var(--bad);
  }
  .muted,
  .reason {
    color: var(--muted);
  }
  .reason {
    overflow-wrap: anywhere;
  }
  /* The box of a version that waits: a sign, as the strip of uncommitted changes (9.22). */
  .box {
    display: grid;
    gap: 8px;
    padding: 10px;
    border-radius: var(--radius);
    background: var(--accent-soft);
  }
  .text {
    display: grid;
    gap: 6px;
  }
  /* In --ink: the only text color that reads on the tint (guidelines, 2.4). */
  .text p {
    overflow-wrap: anywhere;
  }
  .text .head {
    font-size: var(--fs-body);
    font-weight: var(--fw-strong);
  }
  .failure {
    display: grid;
    gap: 2px;
  }
  .progress {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
  }
  .figures {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .wait {
    display: flex;
    align-items: center;
    gap: 6px;
  }
</style>
