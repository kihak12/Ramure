<script lang="ts">
  import { tick } from 'svelte';
  import Icon from './Icon.svelte';
  import FileIcon from './FileIcon.svelte';
  import Select from './Select.svelte';
  import { veil } from './veil';
  import { closeDialog } from './focus';
  import { dialogs, type Answers, type Field } from './dialogs.svelte';
  import { open as pick } from '@tauri-apps/plugin-dialog';

  let element = $state<HTMLDialogElement>();
  let values = $state<Answers>({});

  const open = $derived(dialogs.current);
  const spec = $derived(open?.spec ?? null);
  const fields = $derived(spec?.fields ?? []);
  /** The first field takes the refusal of `check` under it; without a text field, the last line does. */
  const textFirst = $derived(fields.length > 0 && !['checkbox', 'select', 'textarea', 'number'].includes(fields[0].type));
  const valid = $derived(fields.every((f) => !f.required || String(values[f.name] ?? '').trim() !== ''));

  /** Why `check` refused what was typed: said under the first field. */
  let refusal = $state('');
  let busy = $state(false);
  let firstField = $state<HTMLInputElement>();
  // What the dialog says, in the order it shows it, for screen readers.
  const described = $derived(
    spec
      ? [
          spec.items?.length && 'dialog-items',
          spec.versions?.length && 'dialog-versions',
          spec.body && 'dialog-body',
          spec.warning && 'dialog-warning',
          spec.note && 'dialog-note',
        ]
          .filter(Boolean)
          .join(' ') || undefined
      : undefined,
  );

  const initial = (field: Field) => field.value ?? (field.type === 'checkbox' ? false : field.type === 'number' ? 0 : '');

  // `showModal()` brings the focus trap, the Escape key and the backdrop veil.
  $effect(() => {
    if (!element) return;
    if (open && !element.open) {
      values = Object.fromEntries((open.spec.fields ?? []).map((f) => [f.name, initial(f)]));
      refusal = '';
      busy = false;
      element.showModal();
      // A name is selected up to its extension: typing replaces the name and keeps the extension.
      const range = open.spec.select;
      if (range) queueMicrotask(() => firstField?.setSelectionRange(range[0], range[1]));
    } else if (!open && element.open) {
      closeDialog(element);
    }
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!valid || busy) return;
    const answers: Answers = {};
    for (const field of fields) {
      const value = values[field.name];
      answers[field.name] = typeof value === 'string' ? value.trim() : value;
    }
    const check = spec?.check;
    if (check) {
      const asked = open;
      busy = true;
      const reason = await check(answers).catch((e: unknown) => String(e));
      busy = false;
      // The dialog was closed meanwhile (Escape): what the check says no longer has a place.
      if (dialogs.current !== asked) return;
      if (reason) {
        refusal = reason;
        // The keyboard goes back to the field to correct, or else to the main button.
        if (firstField) firstField.focus();
        else void tick().then(() => element?.querySelector<HTMLElement>('footer .btn:last-child')?.focus());
        return;
      }
    }
    dialogs.close(answers);
  }
</script>

<!-- `oncancel`: Escape. A click on the veil closes too. -->
<!-- The dialog names itself by its title and describes itself by what it says (guidelines, 9.10 and 11). -->
<dialog
  bind:this={element}
  aria-labelledby="dialog-title"
  aria-describedby={described}
  oncancel={(e) => {
    e.preventDefault();
    // An action that runs in the dialog lasts an instant and cannot stop halfway: neither Escape
    // nor the veil closes it meanwhile (guidelines, 9.10).
    if (!busy) dialogs.close(null);
  }}
  use:veil={() => !busy && dialogs.close(null)}
  onkeydown={(e) => {
    // An Enter held from what opened the dialog, a menu item, repeats: it never answers the dialog,
    // above all a delete whose button has the focus (guidelines, 9.10).
    if (e.key === 'Enter' && e.repeat) e.preventDefault();
  }}
>
  {#if spec}
    <form onsubmit={submit}>
      <!-- The content scrolls if the window is too low; the last line stays in view (guidelines, 9.10). -->
      <div class="content">
      <h2 id="dialog-title">{spec.title}</h2>
      <!-- The facts first: the items asked about, or the two versions of one (9.10). -->
      {#if spec.items?.length}
        <!-- Past six rows and a half it scrolls: a stop of the tab order, so that the keyboard reaches every name (9.10). -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <ul class="items" id="dialog-items" role="list" aria-label="Names" tabindex={spec.items.length > 6 ? 0 : undefined}>
          {#each spec.items as item, i (i)}
            <li class:dir={item.dir} title={item.name}>{#if item.dir}<Icon name="folder" size={16} />{:else}<FileIcon name={item.name} />{/if}<span>{item.name}</span></li>
          {/each}
        </ul>
      {/if}
      {#if spec.versions?.length}
        <table class="versions" id="dialog-versions">
          <tbody>
            {#each spec.versions as version, i (i)}
              <tr>
                <th scope="row" title={version.where}><span>{version.label}</span></th>
                <td class="size">{version.size}</td>
                <td>{version.date}</td>
                <td class="mark">{version.mark ?? ''}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
      <!-- Several things said, one line each, apart from the next: a line that wraps is not read as two (9.10). -->
      {#if spec.body}<div class="body lines" id="dialog-body">{#each spec.body.split('\n') as line, i (i)}<p>{line}</p>{/each}</div>{/if}
      {#if spec.warning}
        <!-- One line per thing to warn of, apart from the next: a line that wraps is not read as two. -->
        <div class="warning" id="dialog-warning">
          <Icon name="warning" />
          <div class="lines">{#each spec.warning.split('\n') as line, i (i)}<p>{line}</p>{/each}</div>
        </div>
      {/if}
      {#if spec.note}<p class="body" id="dialog-note">{spec.note}</p>{/if}

      {#each fields as field, i (field.name)}
        {#if field.type === 'checkbox'}
          <label class="check">
            <input type="checkbox" bind:checked={values[field.name] as boolean} />
            <span>{field.label}</span>
          </label>
        {:else}
          <label class="row">
            <span class="label">{field.label}</span>
            {#if field.type === 'textarea'}
              <textarea class="field" class:mono={field.mono} rows="4" placeholder={field.placeholder} bind:value={values[field.name]}></textarea>
            {:else if field.type === 'select'}
              <Select bind:value={values[field.name]}>
                {#each field.options ?? [] as option (option.value)}
                  <option value={option.value}>{option.label}</option>
                {/each}
              </Select>
            {:else if field.type === 'number'}
              <input class="field" type="number" min={field.min} max={field.max} bind:value={values[field.name]} />
            {:else}
              <!-- svelte-ignore a11y_autofocus -->
              {#if i === 0}
                <span class="with-browse">
                <input
                  class="field"
                  class:mono={field.mono}
                  class:invalid={!!refusal}
                  type="text"
                  placeholder={field.placeholder}
                  spellcheck="false"
                  autocomplete="off"
                  autofocus={!spec.danger}
                  aria-invalid={refusal ? 'true' : undefined}
                  aria-describedby={refusal ? 'dialog-refusal' : undefined}
                  bind:this={firstField}
                  bind:value={values[field.name]}
                  oninput={() => (refusal = '')}
                />
                <!-- A file of this machine: the picker of the system fills the field (guidelines, 9.10). -->
                {#if field.browse}
                  <button
                    class="btn small"
                    type="button"
                    disabled={busy}
                    onclick={async (e) => {
                      // Inside the label, a click would also go to the field.
                      e.preventDefault();
                      const chosen = await pick({ title: field.browse, multiple: false, directory: false }).catch((err: unknown) => {
                        refusal = `The file picker could not open. Type it instead. (${err instanceof Error ? err.message : String(err)})`;
                        return null;
                      });
                      if (typeof chosen === 'string') {
                        values[field.name] = chosen;
                        refusal = '';
                      }
                      firstField?.focus();
                    }}><Icon name="folder" size={14} /> Browse…</button
                  >
                {/if}
                </span>
              {:else}
                <input
                  class="field"
                  class:mono={field.mono}
                  type="text"
                  placeholder={field.placeholder}
                  spellcheck="false"
                  autocomplete="off"
                  bind:value={values[field.name]}
                />
              {/if}
            {/if}
            <!-- What the action refused, under the field, announced at once (guidelines, 9.3). -->
            {#if i === 0 && textFirst && refusal}<small class="refusal" id="dialog-refusal" role="alert">{refusal}</small>{/if}
            {#if field.hint}<small>{field.hint}</small>{/if}
          </label>
        {/if}
      {/each}
      </div>

      <footer>
        <!-- What the action refused, on the left of the last line, the buttons staying where they
             are (guidelines, 9.1 and 9.21). -->
        {#if refusal && !textFirst}<p class="failure" role="alert"><Icon name="warning" size={14} /> <span>{refusal}</span></p>{/if}
        <!-- The way out, the secondary actions, then the main one, at the right (guidelines, 9.1, "Hierarchy"). -->
        <!-- Destructive action: the focus lands on "Cancel", so that Enter destroys nothing, the delete of
             the Files module apart (guidelines, 9.10). -->
        <!-- svelte-ignore a11y_autofocus -->
        <button class="btn" type="button" autofocus={!!spec.danger && !spec.confirmFirst} disabled={busy} onclick={() => dialogs.close(null)}>{spec.cancelLabel ?? 'Cancel'}</button>
        {#each spec.extra ? [spec.extra].flat() : [] as extra (extra.label)}
          <button
            class="btn"
            type="button"
            disabled={busy}
            title={extra.title}
            onclick={() => {
              // Closing the dialog empties `spec`: the action is kept beforehand, or it can no longer be read.
              const run = extra.run;
              dialogs.close(null);
              run();
            }}>{extra.label}</button
          >
        {/each}
        <!-- svelte-ignore a11y_autofocus -->
        <button class="btn {spec.danger ? 'danger' : 'primary'}" type="submit" disabled={!valid || busy} autofocus={fields.length === 0 && (!spec.danger || !!spec.confirmFirst)}>
          {busy && spec.busyLabel ? spec.busyLabel : spec.confirmLabel}
        </button>
      </footer>
    </form>
  {/if}
</dialog>

<style>
  dialog {
    width: min(460px, calc(100vw - 48px));
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--raised);
    color: var(--ink);
    box-shadow: var(--shadow-pop);
  }
  dialog[open] {
    display: flex;
    flex-direction: column;
    animation: pop-in var(--t-med) var(--ease);
  }
  dialog::backdrop {
    background: var(--scrim);
    backdrop-filter: blur(2px);
    animation: fade-in var(--t-med) var(--ease);
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    padding: 16px 20px;
  }
  /* 4 px of margin given back: the focus halo of a field (3 px) is not clipped by the scrolling. */
  .content {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    margin: -4px;
    padding: 4px;
    overflow-y: auto;
  }
  /* A name longer than the line wraps anywhere: a title never makes the dialog wider (9.10). */
  h2 {
    margin: 0;
    font-size: var(--fs-title);
    font-weight: var(--fw-strong);
    overflow-wrap: anywhere;
  }
  /* The items asked about: rows of a pane, not clicked; past six rows and a half, they scroll. */
  .items {
    max-height: 156px;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }
  .items li {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    color: var(--ink);
  }
  .items li :global(.icon) {
    flex: none;
    color: var(--muted);
  }
  .items li.dir :global(.icon) {
    color: var(--accent);
  }
  .items span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* Two versions of one item: where, size, date, and a word that compares them. */
  .versions {
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  .versions th,
  .versions td {
    padding: 2px 12px 2px 0;
    color: var(--ink);
    white-space: nowrap;
  }
  .versions th {
    font-weight: inherit;
    text-align: left;
    color: var(--muted);
  }
  .versions th span {
    display: block;
    max-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .versions .size {
    text-align: right;
  }
  .versions .mark {
    padding-right: 0;
    color: var(--muted);
  }
  .body {
    margin: 0;
    color: var(--muted);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .warning {
    display: flex;
    gap: 8px;
    margin: 0;
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--warn-soft);
    color: var(--warn);
  }
  .lines {
    display: grid;
    gap: 4px;
  }
  .warning .lines {
    color: var(--ink);
  }
  .lines p {
    margin: 0;
  }
  .row {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .row small {
    color: var(--muted);
    font-size: var(--fs-small);
  }
  /* A field and its "Browse…", on one line, the field taking the room. */
  .with-browse {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .with-browse input {
    flex: 1;
    min-width: 0;
  }
  .row small.refusal {
    color: var(--bad);
  }
  textarea {
    resize: vertical;
    min-height: 70px;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  /* Too many buttons for one line: they wrap to the next line, the main one stays last,
     at the bottom right (guidelines, 9.1, "Hierarchy"). */
  footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 4px;
  }
  /* It wraps under itself, on the left: the buttons stay at the top of the line (guidelines, 9.1). */
  .failure {
    flex: 1 1 0;
    min-width: 0;
    align-self: flex-start;
    display: flex;
    gap: 6px;
    align-items: flex-start;
    margin: 0;
    color: var(--bad);
    font-size: var(--fs-small);
    overflow-wrap: anywhere;
  }
  .failure :global(.icon) {
    margin-top: 1px;
  }
</style>
