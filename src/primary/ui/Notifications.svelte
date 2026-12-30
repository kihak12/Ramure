<script lang="ts">
  import { tick } from 'svelte';
  import { flip } from 'svelte/animate';
  import { focusBack, focusLost, rescue, usable } from './focus';
  import { fly } from 'svelte/transition';
  import Icon from './Icon.svelte';
  import { toasts, type ToastAction } from './toasts.svelte';
  import { motion } from './motion';

  /** The part of the window that is shown: it takes the keyboard when the place it came from is gone. */
  let { shown }: { shown?: () => HTMLElement | undefined } = $props();

  const ICON = { ok: 'check', warn: 'warning', err: 'warning' } as const;

  // In a title, a word that is too long (the name of a branch, a path) is cut in its middle: its
  // start and its end stay readable. The full title is in a tooltip, and read by screen readers.
  const LONG = 36;
  const HEAD = 24;
  const TAIL = 10;
  function clip(title: string) {
    return title
      .split(' ')
      .map((word) => (word.length > LONG ? `${word.slice(0, HEAD)}…${word.slice(-TAIL)}` : word))
      .join(' ');
  }

  /** Gives the focus to the action button as soon as it appears, when asked to. */
  function focused(node: HTMLButtonElement, wanted: boolean) {
    if (wanted) focusBack(node);
  }

  // Where the keyboard was before it came to the notifications: it goes back there once the
  // notification it is on goes, rather than nowhere (guidelines, 9.11 and 11). Null when it came
  // from nowhere, or from a dialog that closed: the part shown knows its last place.
  let cameFrom: HTMLElement | null = null;
  /** The notification that has the keyboard, or gets it back: its button is disabled for now, the
   *  window is left, or a dialog is open, the palette. */
  let holder = 0;
  function entering(event: FocusEvent, id: number) {
    const left = event.relatedTarget;
    const from = left instanceof HTMLElement && !left.closest('dialog') ? left : null;
    if (from ? !from.closest('.toasts') : holder !== id) cameFrom = from;
    holder = id;
    toasts.hold(id);
  }
  function leaving(event: FocusEvent, id: number) {
    const button = event.target as HTMLButtonElement;
    const toDialog = event.relatedTarget instanceof HTMLElement && event.relatedTarget.closest('dialog');
    if (!button.disabled && !toDialog && document.activeElement !== button) holder = 0;
    toasts.release(id);
  }
  /** `running`: an action runs, that may be what disables the place the keyboard came from. */
  async function giveBack(running = false) {
    await tick();
    // Gone while a dialog has the keyboard: the dialog would give it back to what is no longer there.
    const dialog = document.activeElement?.closest('dialog');
    if (dialog) return dialog.addEventListener('close', () => void giveBack(), { once: true });
    if (!focusLost()) return;
    let place = cameFrom;
    if (place && (!place.isConnected || place.closest('[inert]') || !place.getClientRects().length)) {
      // Drawn again meanwhile, the commit message after a look at another commit, it is known by its name.
      place = (place.id && usable(`#${CSS.escape(place.id)}`)) || null;
    }
    const disabled = !!(place as HTMLButtonElement | null)?.disabled;
    if (place && !disabled) focusBack(place);
    else if (!(disabled && running)) rescue(shown?.());
  }

  // Before the page changes: the keyboard is still on the notification that goes.
  $effect.pre(() => {
    const there = toasts.items.some((toast) => toast.id === holder);
    if (!holder || there) return;
    holder = 0;
    void giveBack();
  });

  /** Closes a notification, and runs its action when that is what was asked. */
  async function answer(id: number, action?: ToastAction) {
    const held = holder === id;
    if (held) holder = 0;
    toasts.dismiss(id);
    const running = action?.run();
    if (!held) return;
    await giveBack(!!running);
    // The action may also take that place away: the commit message, once nothing is left to commit.
    await running;
    await giveBack();
  }

  // What a notification offers no longer applies: it closes (guidelines, 9.11).
  $effect(() => {
    for (const { id, action } of toasts.items) if (action?.applies?.() === false) toasts.dismiss(id);
  });
</script>

<div class="toasts" aria-live="polite">
  {#each toasts.items as toast (toast.id)}
    {@const title = clip(toast.title)}
    <div
      class="toast k-{toast.kind}"
      role={toast.kind === 'err' ? 'alert' : 'status'}
      onpointerenter={() => toasts.hold(toast.id)}
      onpointerleave={() => toasts.release(toast.id)}
      onfocusin={(event) => entering(event, toast.id)}
      onfocusout={(event) => leaving(event, toast.id)}
      animate:flip={{ duration: motion.med }}
      in:fly={{ y: 10, duration: motion.med }}
      out:fly={{ y: 8, duration: motion.fast }}
    >
      <span class="badge"><Icon name={ICON[toast.kind]} size={14} /></span>
      <div class="text">
        {#if title === toast.title}
          <b>{title}</b>
        {:else}
          <b title={toast.title}><span aria-hidden="true">{title}</span><span class="spoken">{toast.title}</span></b>
        {/if}
        {#if toast.body}<pre class="mono">{toast.body}</pre>{/if}
      </div>
      {#if toast.action}
        {@const action = toast.action}
        {@const waits = action.waits?.()}
        <button
          class="btn small action"
          type="button"
          disabled={!!waits}
          title={waits}
          use:focused={action.focus === true}
          onclick={() => void answer(toast.id, action)}
        >
          {action.label}
        </button>
      {/if}
      <button class="close" type="button" aria-label="Close notification: {toast.title}" title="Close notification" onclick={() => void answer(toast.id)}>
        <Icon name="x" size={14} />
      </button>
    </div>
  {/each}
</div>

<style>
  .toasts {
    /* At the bottom, in the center: the place that hides the fewest controls. */
    position: fixed;
    left: 50%;
    bottom: 40px;
    transform: translateX(-50%);
    z-index: 60;
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: min(480px, calc(100vw - 96px));
    pointer-events: none;
  }
  .toast {
    pointer-events: auto;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    grid-auto-flow: column;
    gap: 10px;
    align-items: start;
    padding: 10px 10px 10px 12px;
    border-radius: var(--radius);
    /* The state is carried by the icon, not by a colored bar on the edge. */
    border: 1px solid var(--line);
    background: var(--raised);
    box-shadow: var(--shadow-pop);
    --c: var(--ok);
  }
  .k-warn {
    --c: var(--warn);
  }
  .k-err {
    --c: var(--bad);
  }
  .badge {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    color: var(--c);
    background: color-mix(in srgb, var(--c) var(--tint-letter), transparent);
  }
  .text {
    min-width: 0;
    padding-top: 2px;
  }
  .text b {
    font-weight: var(--fw-strong);
  }
  /* Off screen, but read: the whole title, when the one displayed is cut. */
  pre {
    margin: 4px 0 0;
    font-size: var(--fs-small);
    color: var(--muted);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    max-height: 180px;
    overflow: auto;
  }
  .action {
    min-height: 24px;
  }
  .close {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: var(--radius-s);
    background: none;
    color: var(--muted);
    cursor: pointer;
    transition:
      background var(--t-fast) var(--ease),
      transform var(--t-fast) var(--ease);
  }
  /* When pressed, a button shrinks to 97% (guidelines, sections 8 and 9.1). */
  .close:active {
    transform: scale(0.97);
  }
  .close:hover {
    background: var(--hover);
    color: var(--ink);
  }
</style>
