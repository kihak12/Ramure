<script lang="ts" generics="T extends string | number">
  import type { Snippet } from 'svelte';
  import Icon, { type IconName } from './Icon.svelte';

  /**
   * A choice: a few options, all in view, one of which is always selected (guidelines, section 9.19).
   * It is a group of radio buttons: the arrows move the choice, which applies at once.
   * `rows`: one option per line, with what it entails. `tiles`: side by side, with a preview.
   * `segments`: two or three short options side by side in one control, in the column of a field.
   * `compact`: segments 28 px high, for the header of a list. `iconsOnly`: their names given up to
   * their icons, when they do not fit on the line (9.19).
   */
  let {
    name,
    value,
    options,
    layout = 'rows',
    compact = false,
    iconsOnly = false,
    labelledby,
    label,
    describedby,
    preview,
    onchange,
  }: {
    /** Name of the group of radio buttons, unique in the page. */
    name: string;
    value: T;
    options: readonly { value: T; label: string; help?: string; icon?: IconName }[];
    layout?: 'rows' | 'tiles' | 'segments';
    compact?: boolean;
    iconsOnly?: boolean;
    /** The id of what names the group; or `label`, its name, where no text on screen does. */
    labelledby?: string;
    label?: string;
    describedby?: string;
    /** What is better shown than said: the preview of an option. */
    preview?: Snippet<[T]>;
    onchange: (value: T) => void;
  } = $props();

  // The focus ring only shows from the keyboard. It is tracked here: `:focus-visible` does not
  // respond, in every engine, on a radio button reached with the arrows. A focus that arrives just
  // after a mouse press comes from the mouse; any other comes from the keyboard.
  const POINTER_WINDOW = 500; // ms between the mouse press and the focus it gives
  let keyboard = $state(false);
  let pointerAt = -Infinity;
</script>

<!-- The group does not take the focus itself: its radio buttons take it. -->
<!-- svelte-ignore a11y_interactive_supports_focus -->
<div
  class="choice {layout}"
  class:compact
  class:icons-only={iconsOnly}
  class:keyboard
  role="radiogroup"
  aria-labelledby={labelledby}
  aria-label={labelledby ? undefined : label}
  aria-describedby={describedby}
  style:--count={options.length}
  onpointerdown={() => {
    pointerAt = performance.now();
    keyboard = false;
  }}
  onfocusin={() => (keyboard = performance.now() - pointerAt > POINTER_WINDOW)}
  onkeydown={() => (keyboard = true)}
>
  {#each options as option (option.value)}
    {@const on = option.value === value}
    <label class="option" class:on title={compact ? option.label : undefined}>
      <input type="radio" {name} value={option.value} checked={on} onchange={() => onchange(option.value)} />
      <span class="ring"></span>
      {#if preview}<span class="preview" aria-hidden="true">{@render preview(option.value)}</span>{/if}
      <span class="text">
        {#if option.icon}<span class="icon"><Icon name={option.icon} size={14} /></span>{/if}
        <!-- `data-text`: the width of the name in bold, kept chosen or not (9.19). -->
        <span class="name" class:spoken={iconsOnly && !!option.icon} data-text={option.label}>{option.label}</span>
        {#if option.help}<span class="help">{option.help}</span>{/if}
      </span>
      <!-- The check mark keeps its place on the options not selected: an option does not change size.
           Segments have none: the weight and the tint of the chosen one say it, in their place. -->
      {#if layout !== 'segments'}<span class="mark" aria-hidden="true"><Icon name="check" size={14} /></span>{/if}
    </label>
  {/each}
</div>

<style>
  /* Rows, 6 px apart, each with the border of a tile: a control (guidelines, 9.19). */
  .choice {
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .rows .option {
    border: 1px solid var(--line);
  }
  .tiles {
    grid-template-columns: repeat(var(--count), minmax(0, 1fr));
    gap: 8px;
  }
  .option {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 6px 8px;
    min-height: 28px;
    padding: 6px 8px;
    border-radius: var(--radius);
    cursor: pointer;
    transition: background var(--t-fast) var(--ease);
  }
  .tiles .option {
    align-content: start;
    padding: 6px;
    border: 1px solid var(--line);
  }
  /* Segments: one control of 32 px, as high as a field, its options side by side (guidelines,
     9.19). The 2 px inside the border and the 4 px corners of an option follow from it. */
  .segments {
    grid-template-columns: repeat(var(--count), minmax(0, 1fr));
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
  }
  .segments .option {
    grid-template-columns: minmax(0, 1fr);
    justify-items: center;
    min-height: 26px;
    padding: 0 8px;
    border-radius: var(--radius-xs);
  }
  .option:hover {
    background: var(--hover);
  }
  .option.on {
    background: var(--sel);
  }
  /* The radio button stays there for the keyboard and screen readers; the whole line draws it. */
  input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    pointer-events: none;
  }
  /* Keyboard focus: an inner ring on the option, as on a row of a list. */
  .ring {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    pointer-events: none;
  }
  .keyboard input:focus + .ring {
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
  .preview {
    grid-column: 1 / -1;
    display: block;
    height: 64px;
    overflow: hidden;
    border-radius: var(--radius-s);
  }
  .text {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .tiles .text {
    padding-left: 2px;
  }
  .on .name {
    font-weight: var(--fw-strong);
  }
  /* An icon before the name of a segment, in the color of the name. */
  .segments .text {
    grid-auto-flow: column;
    align-items: center;
    gap: 6px;
  }
  .icon {
    display: grid;
  }
  /* Compact: for the header of a list, 28 px high, 1 px inside the border, segments of 24 px, the
     target of a small button (guidelines, 9.19 and 11). */
  .segments.compact {
    gap: 1px;
    padding: 1px;
    /* As wide as its options, never squeezed: a line too narrow for it overflows, which is
       measured, and the names give way (9.19). */
    grid-template-columns: repeat(var(--count), auto);
    min-width: max-content;
  }
  /* The text of a small button; each name keeps the width it has in bold, so that the control
     never changes size when the choice changes (guidelines, 1 and 9.19). */
  .segments.compact .name {
    display: inline-grid;
    white-space: nowrap;
    font-size: var(--fs-label);
  }
  .segments.compact .name::after {
    content: attr(data-text);
    height: 0;
    overflow: hidden;
    visibility: hidden;
    font-weight: var(--fw-strong);
  }
  .segments.compact .option {
    min-height: 24px;
  }

  .help {
    color: var(--muted);
    font-size: var(--fs-small);
  }
  .mark {
    display: grid;
    color: var(--accent);
    visibility: hidden;
  }
  .on .mark {
    visibility: visible;
  }
</style>
