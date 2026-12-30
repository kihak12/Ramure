<script lang="ts">
  // The group "GitLab" of the "Git" section (guidelines, 9.18, "GitLab"): the instances connected, and
  // the form in place that connects one.
  import { onDestroy, onMount, tick } from 'svelte';
  import { inClear, serverOf, shortAddress } from '../../domain/forge/model/address';
  import type { Connected, ForgeError } from '../../domain/forge/model/types';
  import type { Unverified } from '../../domain/hosts/model/types';
  import { certificateReason } from '../app/certificate';
  import { ports } from '../app/ports';
  import { announcer } from '../ui/announce.svelte';
  import { date } from '../ui/dates';
  import { dialogs } from '../ui/dialogs.svelte';
  import { focusBack, focusLost } from '../ui/focus';
  import Icon from '../ui/Icon.svelte';
  import SettingRow from './SettingRow.svelte';

  const CLEAR = 'Your token travels unencrypted: anyone on the way can read it. Use https:// if your GitLab offers it.';
  const NO_TOKEN = 'Its token was not found in the system keyring. Unlock the keyring, or connect this instance again.';

  /** Null until they are read. */
  let instances = $state.raw<Connected[] | null>(null);
  let unread = $state('');
  /** Why an instance could not be disconnected. */
  let kept = $state('');

  let open = $state(false);
  let address = $state('');
  let token = $state('');
  let trying = $state(false);
  /** The try was started by the button that trusts a certificate, which then says so. */
  let trusting = $state(false);
  let wrong = $state<{ address?: string; token?: string; other?: string }>({});
  let certificate = $state.raw<Unverified | null>(null);
  /** The page of the token, when the browser did not open. */
  let page = $state<{ text: string; address?: string } | null>(null);
  /** A try that was stopped or replaced says nothing more. */
  let run = 0;

  let section = $state<HTMLElement>();
  let addButton = $state<HTMLButtonElement>();
  let formEl = $state<HTMLElement>();
  let addressEl = $state<HTMLInputElement>();
  let tokenEl = $state<HTMLInputElement>();
  let trustButton = $state<HTMLButtonElement>();
  let connectButton = $state<HTMLButtonElement>();

  const clear = $derived(inClear(address));
  $effect(() => {
    // A warning that comes is said (guidelines, 11).
    if (open && clear) announcer.say(CLEAR);
  });

  const said = (e: unknown) => (e instanceof Error ? e.message : String(e));

  async function read() {
    try {
      instances = await ports.forge.instances();
      unread = '';
    } catch (e) {
      unread = said(e);
    }
  }
  onMount(() => void read());

  // The page is left during a try: nothing would show what came of it.
  onDestroy(() => {
    if (trying) void ports.forge.cancel();
  });

  async function show() {
    open = true;
    kept = '';
    await tick();
    addressEl?.focus();
    reveal(formEl);
  }

  /** The group is low in the page: what comes under the window is brought into view. */
  const reveal = (element: Element | null | undefined) => element?.scrollIntoView({ block: 'nearest' });

  function forget() {
    run++;
    trying = trusting = false;
    address = '';
    token = '';
    wrong = {};
    certificate = null;
    page = null;
    open = false;
  }

  async function cancel() {
    if (trying) void ports.forge.cancel();
    forget();
    await tick();
    focusBack(addButton);
  }

  /** What was said of a field no longer stands once it changes; of the other one neither, when it is
   *  the address: another instance has other tokens, and another certificate. */
  function typed(field: 'address' | 'token') {
    if (field === 'token') {
      wrong = { address: wrong.address };
      return;
    }
    wrong = {};
    certificate = null;
    page = null;
  }

  async function connect(acceptCertificate: string | null = null) {
    if (trying) return;
    const mine = ++run;
    trying = true;
    trusting = !!acceptCertificate;
    // What was said of a field stays until the answer, and the page of the token as long as its
    // address: the button just pressed does not move (9.18).
    wrong = { ...wrong, other: undefined };
    if (!acceptCertificate) certificate = null;
    announcer.say('Connecting…');
    // Enter in a field: the button that says so may be under the window.
    reveal(acceptCertificate ? trustButton : connectButton);
    try {
      const instance = await ports.forge.connect({ address, token, acceptCertificate });
      // Stopped too late: it is connected all the same, and the list shows it.
      if (mine !== run) return void read();
      forget();
      announcer.say(`Connected to ${shortAddress(instance.address)} as ${instance.name}.`);
      await read();
      await tick();
      focusBack(addButton);
    } catch (e) {
      if (mine !== run) return;
      trying = trusting = false;
      certificate = null;
      await refuse(e as ForgeError | string);
      // After the keyboard, which only brings its own field into view: the whole form, its buttons
      // included, then what was said, in a window too low for both.
      reveal(formEl);
      reveal(formEl?.querySelector('#set-gitlab-address-error, #set-gitlab-token-error, .other, .ask'));
    }
  }

  /** Says why, where it is about, and gives the keyboard to what answers it. */
  async function refuse(error: ForgeError | string) {
    const refusal: ForgeError = typeof error === 'object' && error && 'kind' in error ? error : { kind: 'other', message: said(error) };
    // Emptied first: the same refusal, said again, is announced again.
    wrong = {};
    await tick();
    switch (refusal.kind) {
      case 'canceled':
        return;
      case 'address':
        wrong = { address: refusal.message };
        await tick();
        return addressEl?.focus();
      case 'token':
        wrong = { token: refusal.message };
        await tick();
        return tokenEl?.focus();
      case 'certificate':
        certificate = refusal;
        announcer.say(refusal.previous ? `Server certificate changed. ${changed()} ${why(refusal)}` : `Certificate not verified. ${why(refusal)} Check its fingerprint before you trust it.`);
        await tick();
        // One that changed is not the next thing to press: the keyboard stays where it was.
        if (trustButton) focusBack(trustButton);
        else if (focusLost()) focusBack(connectButton);
        return;
      default:
        wrong = { other: refusal.message };
        await tick();
        focusBack(connectButton);
    }
  }

  const why = (c: Unverified) => certificateReason(c, serverOf(address));
  const changed = () => `The certificate of ${serverOf(address)} is not the one you trusted, and this machine cannot verify the new one.`;

  /** As for an FTPS host (guidelines, 9.24): what is replaced, and how to go back. */
  async function trustChanged(cert: Unverified) {
    const sure = await dialogs.confirm({
      title: 'Trust the new certificate?',
      body: [
        `The certificate of ${serverOf(address)} is not the one you trusted, and this machine cannot verify it.`,
        'Trust it only if you know why it changed: who runs this GitLab renewed it, or moved it. Otherwise, someone may be intercepting the connection.',
        'It replaces the certificate you trusted, and your token is then sent to this server. Disconnecting the instances of this server forgets it.',
      ].join('\n'),
      confirmLabel: 'Trust new certificate',
      danger: true,
    });
    if (sure && certificate?.fingerprint === cert.fingerprint) await connect(cert.fingerprint);
  }

  async function openTokenPage() {
    page = null;
    let at: string;
    try {
      at = await ports.forge.tokenPage(address);
    } catch (e) {
      wrong = { ...wrong, address: undefined };
      await tick();
      wrong = { ...wrong, address: said(e) };
      await tick();
      addressEl?.focus();
      reveal(formEl?.querySelector('#set-gitlab-address-error'));
      return;
    }
    try {
      await ports.desktop.openWeb(at);
      tokenEl?.focus();
    } catch (e) {
      page = { text: `${said(e)} Open this page yourself:`, address: at };
      await tick();
      reveal(formEl?.querySelector('.unopened'));
    }
  }

  function onKey(event: KeyboardEvent) {
    if (event.key !== 'Enter' || !(event.target instanceof HTMLInputElement)) return;
    event.preventDefault();
    void connect();
  }

  /** The keyboard goes to the row that takes its place, or to the one before, or to the button that
   *  connects one (guidelines, 11). */
  async function disconnect(instance: Connected, index: number) {
    kept = '';
    const name = shortAddress(instance.address);
    const sure = await dialogs.confirm({
      title: `Disconnect ${name}?`,
      body: 'Its token is removed from the system keyring: connecting again takes a new one.\nThe token itself still works. If you no longer need it, revoke it on GitLab.',
      confirmLabel: 'Disconnect',
      danger: true,
    });
    if (!sure) return;
    try {
      await ports.forge.disconnect(instance.address);
    } catch (e) {
      kept = `${name} is not disconnected. ${said(e)}`;
      // Its token may be gone already: its row says so.
      return void read();
    }
    // The question of the form may be about the certificate just forgotten.
    certificate = null;
    announcer.say(`${name} disconnected.`);
    await read();
    await tick();
    const rows = section ? [...section.querySelectorAll<HTMLElement>('[data-disconnect]')] : [];
    focusBack(rows[index] ?? rows[index - 1] ?? addButton ?? addressEl);
  }
</script>

{#snippet label(text: string, busy: boolean)}
  <!-- It keeps the width of its longer label: what follows does not move (9.1). -->
  <span class="labels"><span class:off={busy}>{text}</span><span class:off={!busy}><span class="spinner" aria-hidden="true"></span>Connecting…</span></span>
{/snippet}

<!-- It breaks after a colon only, never inside a byte. -->
{#snippet print(fingerprint: string)}<p class="print mono">{#each fingerprint.split(':') as byte, i (i)}{#if i}:<wbr />{/if}{byte}{/each}</p>{/snippet}

<!-- The rows are children of the section: the line between two settings is drawn there (9.18). -->
<!-- The Enter key is only watched: the fields stay the interactive elements. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="group" aria-labelledby="group-gitlab" bind:this={section}>
  <h3 id="group-gitlab">GitLab</h3>
  <p class="note">An instance is connected once, for all its repositories. Ramure only reads from it.</p>
  {#if unread}
    <p class="refused" role="alert">{unread}</p>
  {/if}
  {#each instances ?? [] as instance, index (instance.address)}
    <SettingRow id="set-gitlab-{index}" name={instance.address} help="{instance.name} (@{instance.username}) · GitLab {instance.version}" fact>
      <div class="row-control">
        <button
          class="btn ghost bad small"
          type="button"
          data-disconnect
          aria-label="Disconnect {shortAddress(instance.address)}…"
          onclick={() => void disconnect(instance, index)}>Disconnect…</button
        >
      </div>
    </SettingRow>
    {#if !instance.tokenKept}
      <p class="lost"><Icon name="warning" size={14} /><span>{NO_TOKEN}</span></p>
    {/if}
  {/each}
  {#if kept}
    <p class="refused" role="alert">{kept}</p>
  {/if}

  {#if open}
    <div class="form" class:apart={!!instances?.length} role="group" aria-label="Connect a GitLab instance" bind:this={formEl} onkeydown={onKey}>
      <SettingRow id="set-gitlab-address" name="Address" help="The web address of your GitLab, with its path if it has one." error={wrong.address}>
        <input
          id="set-gitlab-address"
          class="field mono"
          class:invalid={!!wrong.address}
          type="text"
          inputmode="url"
          spellcheck="false"
          autocomplete="off"
          placeholder="https://gitlab.example.com"
          aria-describedby={wrong.address ? 'set-gitlab-address-error' : 'set-gitlab-address-help'}
          aria-invalid={wrong.address ? 'true' : undefined}
          readonly={trying}
          bind:this={addressEl}
          bind:value={address}
          oninput={() => typed('address')}
        />
      </SettingRow>
      {#if clear}
        <p class="warning"><Icon name="warning" /><span>{CLEAR}</span></p>
      {/if}
      <SettingRow id="set-gitlab-token" name="Access token" help="A personal access token with the scope read_api. It is kept in the system keyring." error={wrong.token}>
        <input
          id="set-gitlab-token"
          class="field mono"
          class:invalid={!!wrong.token}
          type="password"
          spellcheck="false"
          autocomplete="off"
          aria-describedby={wrong.token ? 'set-gitlab-token-error' : 'set-gitlab-token-help'}
          aria-invalid={wrong.token ? 'true' : undefined}
          readonly={trying}
          bind:this={tokenEl}
          bind:value={token}
          oninput={() => typed('token')}
        />
        {#snippet after()}
          <div class="row-control">
            <button class="btn small" type="button" disabled={trying} onclick={() => void openTokenPage()}>Open token page</button>
          </div>
          {#if page}
            <p class="refused unopened" role="alert">{page.text}{#if page.address}<span class="page mono">{page.address}</span>{/if}</p>
          {/if}
        {/snippet}
      </SettingRow>
      <div class="actions">
        <button class="btn small" type="button" disabled={trying} bind:this={connectButton} onclick={() => void connect()}>{@render label('Connect', trying && !trusting)}</button>
        <button class="btn ghost small" type="button" onclick={() => void cancel()}>Cancel</button>
      </div>
      {#if wrong.other}
        <p class="refused other" role="alert"><Icon name="warning" size={14} /><span>{wrong.other}</span></p>
      {/if}
      {#if certificate}
        {@const cert = certificate}
        <!-- A certificate this machine cannot verify, asked about as that of an FTPS host is (9.21, 9.24). -->
        <div class="ask" role="group" aria-label={cert.previous ? 'Server certificate changed' : 'Certificate not verified'}>
          {#if cert.previous}
            <p><b class="bad">Server certificate changed.</b> {changed()} {why(cert)}</p>
          {:else}
            <p><b>Certificate not verified.</b> {why(cert)} Check its fingerprint before you trust it.</p>
          {/if}
          {#if cert.issuedBy || cert.validUntil}
            <dl>
              {#if cert.issuedBy}<dt>Issued by</dt><dd>{cert.issuedBy}</dd>{/if}
              {#if cert.validUntil}<dt>Valid until</dt><dd>{date(cert.validUntil * 1000)}</dd>{/if}
            </dl>
          {/if}
          {#if cert.previous}
            <div><p class="muted">Trusted</p>{@render print(cert.previous)}</div>
            <div><p class="muted">New</p>{@render print(cert.fingerprint)}</div>
          {:else}
            {@render print(cert.fingerprint)}
          {/if}
          <p class="muted">Your token has not been sent.</p>
          <div class="row-control">
            {#if cert.previous}
              <button class="btn ghost bad small" type="button" disabled={trying} onclick={() => void trustChanged(cert)}>{@render label('Trust the new certificate…', trusting)}</button>
            {:else}
              <button class="btn small" type="button" disabled={trying} bind:this={trustButton} onclick={() => void connect(cert.fingerprint)}>{@render label('Trust and connect', trusting)}</button>
            {/if}
          </div>
        </div>
      {/if}
    </div>
  {:else if instances || unread}
    <div class="actions">
      <button class="btn small" type="button" bind:this={addButton} onclick={() => void show()}>{instances?.length ? 'Connect another instance' : 'Connect an instance'}</button>
    </div>
  {/if}
</section>

<style>
  .note,
  .refused,
  .lost,
  .ask p {
    margin: 0;
    font-size: var(--fs-small);
  }
  .note,
  .muted {
    color: var(--muted);
  }
  b.bad {
    color: var(--bad);
  }
  .refused {
    color: var(--bad);
    overflow-wrap: anywhere;
  }
  .page {
    display: block;
    color: var(--muted);
    user-select: text;
  }
  .lost,
  .other {
    display: flex;
    align-items: flex-start;
    gap: 6px;
  }
  .lost {
    color: var(--warn);
  }
  .lost :global(svg),
  .other :global(svg) {
    flex: none;
    margin-top: 1px;
  }
  .form {
    display: grid;
    gap: 12px;
    scroll-margin-bottom: 12px;
  }
  /* Parted from the instances above, as two rows are; its fields are one thing (9.18). */
  .form.apart {
    padding-top: 12px;
    border-top: 1px solid var(--line-soft);
  }
  .row-control,
  .actions {
    display: flex;
    gap: 8px;
  }
  /* A warning box (guidelines, 9.10): the icon in --warn, the text in --ink. */
  .warning {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    margin: 0;
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--warn-soft);
    color: var(--warn);
  }
  .warning span {
    color: var(--ink);
  }
  /* The question about a certificate, as in the test of a host (guidelines, 9.21). */
  .ask {
    display: grid;
    gap: 8px;
    padding: 10px 12px;
    border-radius: var(--radius-s);
    background: var(--bg);
    font-size: var(--fs-small);
  }
  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 2px 12px;
    margin: 0;
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .print {
    overflow-wrap: anywhere;
    user-select: text;
  }
  /* The two labels in one cell: the button has the width of the longer. The one not shown is
     hidden from the eye and from the accessible name. */
  .labels {
    display: inline-grid;
  }
  .labels > span {
    grid-area: 1 / 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }
  .labels > .off {
    visibility: hidden;
  }
  /* A ring that waits for nothing does not turn (guidelines, 8). */
  .labels > .off .spinner {
    animation: none;
  }
</style>
