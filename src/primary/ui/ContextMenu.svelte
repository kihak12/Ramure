<script lang="ts">
  import Icon from './Icon.svelte';
  import { display } from '../app/keys.svelte';
  import { menu, type MenuItem } from './menu.svelte';
  import { announcer } from './announce.svelte';

  let element = $state<HTMLDivElement>();
  let veil = $state<HTMLDivElement>();
  let position = $state({ x: 0, y: 0 });
  /** The corner it grows from, nearest the button that dropped it; empty: that of the style. */
  let origin = $state('');
  // The menu is being browsed from the keyboard: the item that has the focus shows it. The mouse takes over again by moving.
  let keyboard = $state(false);
  /** The item that has the focus, by its place in the menu. */
  let current = $state(-1);
  // The pointer has not moved since the menu opened: the item under it, if any, is not hovered.
  let still = $state(true);

  const open = $derived(menu.current);
  // The checkable items of a drop-down menu follow their state while it is open.
  const items = $derived(!open ? [] : typeof open.items === 'function' ? open.items() : open.items);
  // A disabled item reached from the keyboard says why at the foot of the menu: its tooltip only
  // comes on hover (guidelines, 9.9).
  const why = $derived.by(() => {
    const item = keyboard ? items[current] : undefined;
    return item && !('separator' in item) && item.disabled ? (item.hint ?? '') : '';
  });
  // The line of the reason makes the menu taller: it stays inside the window.
  $effect(() => {
    if (!why) return;
    queueMicrotask(() => {
      if (!element) return;
      const bottom = window.innerHeight - 6;
      if (position.y + element.offsetHeight > bottom) position = { ...position, y: Math.max(4, bottom - element.offsetHeight) };
    });
  });

  // The menu opens under the pointer, or under its button and aligned on its right edge, then is
  // brought back inside the window if it overflows it.
  $effect(() => {
    if (!open) return;
    keyboard = !!open.keyboard;
    current = -1;
    still = true;
    position = { x: open.x, y: open.y };
    queueMicrotask(() => {
      if (!element) return;
      // offsetWidth and offsetHeight: the true size, which the appearing animation does not shrink.
      const { offsetWidth: width, offsetHeight: height } = element;
      // Dropped by a button, its right edge on the right edge of the button; near the left of the
      // window, its left edge on the left edge of the button. With no room below the button, as
      // in the foot of the host book, it opens above it, 4 px from it (guidelines, 9.9).
      const box = open.anchor?.getBoundingClientRect();
      const x = box ? (open.x - width >= 4 ? open.x - width : box.left) : open.x;
      let y = open.y;
      if (box && y + height > window.innerHeight - 6) {
        const above = box.top - 4 - height;
        if (above >= 4) y = above;
      }
      position = {
        x: Math.max(4, Math.min(x, window.innerWidth - width - 6)),
        y: Math.max(4, Math.min(y, window.innerHeight - height - 6)),
      };
      // It grows from the corner nearest its button.
      origin = box ? `${y < open.y ? 'bottom' : 'top'} ${x === box.left && open.x - width < 4 ? 'left' : 'right'}` : '';
      // Opened from the keyboard, the first item takes the focus. With the mouse, the menu does: no
      // item is current until one has been hovered or reached, and Space checks nothing.
      if (keyboard) element.querySelector<HTMLButtonElement>(ENABLED)?.focus();
      else element.focus();
    });
  });

  // The tooltip of the element that opened the menu keeps quiet while it is open (guidelines, 9.9):
  // the veil covers it. But WebKitGTK only reads the tooltip again on a move of the pointer, and a
  // right-click given while the mouse is still moving opens the menu before the tooltip of the row
  // arrives: it would show on top until the next move. The veil scrolls by one pixel once the button
  // is released: WebKit then simulates a move, finds the veil under the pointer, and the tooltip
  // keeps quiet.
  $effect(() => {
    if (!open) return;
    const nudge = () =>
      setTimeout(() => {
        if (veil) veil.scrollTop = veil.scrollTop ? 0 : 1;
      });
    nudge();
    window.addEventListener('mouseup', nudge, { capture: true, once: true });
    return () => window.removeEventListener('mouseup', nudge, { capture: true });
  });

  // A disabled item is reached by the arrows and says why it cannot be chosen (guidelines, 9.9).
  const ENABLED = 'button:not([aria-disabled="true"])';

  /** `pointer`: chosen with a click, not from the keyboard (Enter or Space give a click without `detail`). */
  function pick(item: MenuItem, pointer = false) {
    if ('separator' in item) return;
    if (item.disabled) {
      // Chosen anyway: its reason is said again, and the menu stays open.
      if (item.hint) announcer.say(item.hint);
      return;
    }
    // A checkable item applies at once and leaves the menu open: several can be changed in a row.
    if (item.checked === undefined) menu.close(false, pointer);
    item.run();
  }

  // The hovered item takes the focus: Space and Enter act on the one seen highlighted.
  function onKey(event: KeyboardEvent) {
    if (!element) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      menu.close(true);
      return;
    }
    // Tab leaves the menu, as Escape does: the focus goes back to whoever had it, with its ring
    // (guidelines, 9.9).
    // With Shift, WebKitGTK may not name Tab (ISO_Left_Tab): it is known by its place.
    if (event.key === 'Tab' || event.code === 'Tab') {
      event.preventDefault();
      menu.close(true);
      return;
    }
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
    event.preventDefault();
    keyboard = true;
    // Home and End: the first and the last item that can be chosen. The arrows reach every item,
    // a disabled one too, which says why.
    if (event.key === 'Home' || event.key === 'End') {
      const enabled = [...element.querySelectorAll<HTMLButtonElement>(ENABLED)];
      enabled[event.key === 'Home' ? 0 : enabled.length - 1]?.focus();
      return;
    }
    const buttons = [...element.querySelectorAll<HTMLButtonElement>('button')];
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    // No current item: ↓ goes to the first, ↑ to the last.
    const from = at < 0 && event.key === 'ArrowUp' ? 0 : at;
    const next = (from + (event.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length;
    buttons[next]?.focus();
  }
</script>

<svelte:window onblur={() => menu.close()} onresize={() => menu.close()} />

{#if open}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="veil"
    bind:this={veil}
    onmousedown={(e) => {
      // A click on the veil does not move the focus: the menu gives it back to whoever had it.
      e.preventDefault();
      menu.close(false, true);
    }}
    oncontextmenu={(e) => {
      e.preventDefault();
      menu.close(false, true);
    }}
    onwheel={() => menu.close(false, true)}
  >
    <div class="room"></div>
  </div>
  <div
    class="menu"
    class:under={!!open.anchor}
    class:keyboard
    class:still
    role="menu"
    tabindex="-1"
    bind:this={element}
    style:left="{position.x}px"
    style:top="{position.y}px"
    style:transform-origin={origin || undefined}
    onkeydown={onKey}
    onpointermove={(e) => {
      // A move of the pointer, not one WebKit simulates when the menu appears or changes under a
      // pointer at rest: that one gives no focus, and a menu opened from the keyboard keeps its
      // first item (guidelines, 9.9).
      if (!e.movementX && !e.movementY) return;
      keyboard = false;
      still = false;
      // The item under the pointer takes the focus: Space and Enter act on the one seen highlighted.
      const button = e.target instanceof Element ? e.target.closest<HTMLButtonElement>('button') : null;
      if (button && button.getAttribute('aria-disabled') !== 'true' && document.activeElement !== button) button.focus();
    }}
  >
    {#each items as item, i (i)}
      {#if 'separator' in item}
        <hr />
      {:else}
        <button
          type="button"
          role={item.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
          aria-checked={item.checked}
          class:danger={item.danger}
          aria-disabled={item.disabled ? 'true' : undefined}
          aria-describedby={item.disabled && item.hint ? `menu-why-${i}` : undefined}
          title={item.hint}
          onclick={(e) => pick(item, e.detail > 0)}
          onfocus={() => (current = i)}
        >
          <span class="glyph">{#if item.image}<img class="image" src={item.image} alt="" width="16" height="16" />{:else if item.icon}<Icon name={item.icon} size={16} />{/if}</span>
          <span class="text">{item.label}</span>
          {#if item.keys}
            <span class="keys">{#each display(item.keys).split(' + ') as part, n (n)}<kbd>{part}</kbd>{/each}</span>
          {/if}
          <!-- The place of the check mark is kept on unchecked items: an item does not change size. -->
          {#if item.checked !== undefined}
            <span class="check">{#if item.checked}<Icon name="check" size={16} />{/if}</span>
          {/if}
        </button>
        {#if item.disabled && item.hint}<span hidden id="menu-why-{i}">{item.hint}</span>{/if}
      {/if}
    {/each}
    <!-- Seen only: a screen reader reads it as the description of the item. -->
    {#if why}<p class="why" aria-hidden="true">{why}</p>{/if}
  </div>
{/if}

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: 70;
    overflow: hidden;
  }
  /* One pixel more than the veil: enough to make it scroll (see above). */
  .room {
    height: calc(100% + 1px);
  }
  .menu {
    position: fixed;
    z-index: 71;
    min-width: 220px;
    max-width: 380px;
    padding: 4px;
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--raised);
    box-shadow: var(--shadow-pop);
    transform-origin: top left;
    animation: pop-in var(--t-fast) var(--ease);
  }
  /* Dropped down under a button, it comes from that button: its top right corner. */
  .menu.under {
    transform-origin: top right;
  }
  .menu:focus {
    outline: none;
  }
  button {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 6px 10px 6px 6px;
    border: 0;
    border-radius: var(--radius-s);
    background: none;
    cursor: pointer;
    text-align: left;
    transition: background var(--t-fast) var(--ease);
  }
  button:hover:not([aria-disabled='true']),
  button:focus-visible,
  .keyboard button:focus {
    background: var(--accent-soft);
    outline: none;
  }
  /* Its content is dimmed, not its background: reached by the arrows, it shows it is current. */
  button[aria-disabled='true'] {
    cursor: not-allowed;
  }
  button[aria-disabled='true'] > * {
    opacity: 0.45;
  }
  button.danger {
    color: var(--bad);
  }
  button.danger:hover:not([aria-disabled='true']),
  button.danger:focus-visible,
  .keyboard button.danger:focus {
    background: var(--bad-soft);
  }
  /* From the keyboard, only the item that has the focus is highlighted: the pointer left on another
     no longer counts; and until the pointer moves, the item under it is not hovered (9.9). */
  .keyboard button:hover:not(:focus),
  .still button:hover:not(:focus) {
    background: none;
  }
  .glyph {
    display: grid;
    place-items: center;
    width: 18px;
    color: var(--muted);
  }
  .danger .glyph {
    color: inherit;
  }
  .image {
    width: 16px;
    height: 16px;
    object-fit: contain;
  }
  .text {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .keys {
    flex: none;
    display: flex;
    gap: 2px;
    margin-left: 12px;
  }
  .check {
    flex: none;
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    color: var(--accent);
  }
  hr {
    margin: 4px 6px;
    border: 0;
    border-top: 1px solid var(--line);
  }
  /* The reason of a disabled item reached from the keyboard, under a rule: aligned on the labels
     (32 px, derived: the 6 px of an item, its 18 px glyph and the 8 px gap), never wider than the
     menu, whose width it does not change (9.9). */
  .why {
    width: 0;
    min-width: calc(100% - 12px);
    margin: 4px 6px 0;
    padding: 6px 4px 2px 26px;
    border-top: 1px solid var(--line);
    color: var(--muted);
    font-size: var(--fs-label);
  }
</style>
