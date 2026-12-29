<script lang="ts">
  import { onMount } from 'svelte';
  import { open as pick } from '@tauri-apps/plugin-dialog';
  import ramureIcon from '../../../docs/logo/ramure-icon-small.svg?url';
  import { focusBack } from '../ui/focus';
  import { chooseIcon, clearIcon, EXTENSIONS, restoreIcon, type InUse } from './appIcon';
  import { appIcon, readAppIcon } from './appIconState.svelte';
  import { DEFAULTS, prefs, savePrefs, START_MODULES, type Clock, type DateFormat, type FileIcons, type Palette, type StartModule, type ThemeChoice } from '../git/prefs.svelte';
  import Choice from '../ui/Choice.svelte';
  import FileIcon from '../ui/FileIcon.svelte';
  import { date, time } from '../ui/dates';
  import Select from '../ui/Select.svelte';
  import SectionHeader from './SectionHeader.svelte';
  import SettingRow from './SettingRow.svelte';
  import { updates } from '../ui/updates.svelte';
  import { theme } from './theme.svelte';
  import ThemePreview from './ThemePreview.svelte';
  import UpdatesGroup from './UpdatesGroup.svelte';

  const THEMES = [
    { value: 'system', label: 'System' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
  ] as const satisfies readonly { value: ThemeChoice; label: string }[];

  // Each color theme says what sets it apart; Undergrowth and Ember also say their limit
  // (guidelines, section 2.5).
  const PALETTES = [
    { value: 'slate', label: 'Slate', help: 'Neutral grays, blue accent. The default.' },
    { value: 'ink', label: 'Ink', help: 'Grays close to black or white, indigo accent.' },
    { value: 'undergrowth', label: 'Undergrowth', help: 'Dark green or paper, moss accent: the color of success.' },
    { value: 'ember', label: 'Ember', help: 'Charcoal or cream, amber accent, close to the warning color.' },
  ] as const satisfies readonly { value: Palette; label: string; help: string }[];

  // Each format shows itself on the same moment, an afternoon, so that the clocks differ
  // (guidelines, 9.18).
  const SAMPLE = new Date(2026, 10, 25, 14, 30, 5).getTime();
  // A plain value: a list, each format read by its example first (guidelines, 9.3 and 9.18).
  const DATE_FORMATS = (['mdy', 'dmy', 'ymd', 'text'] as const).map((value) => ({
    value,
    label: `${date(SAMPLE, value)} · ${{ mdy: 'MM-DD-YYYY', dmy: 'DD-MM-YYYY', ymd: 'YYYY-MM-DD', text: 'Written out' }[value]}`,
  })) satisfies { value: DateFormat; label: string }[];
  // The modules by the names of the buttons of the rail, after "Last used" (guidelines, 9.18).
  const MODULE_NAMES: Record<StartModule, string> = { last: 'Last used', git: 'Repositories', ssh: 'SSH terminal', files: 'Files', compare: 'Compare texts' };

  // The two styles of the icons of the files, and the files that show them under the choice (7, 9.18).
  const FILE_ICON_STYLES = [
    { value: 'outline', label: 'Outline' },
    { value: 'solid', label: 'Solid' },
  ] as const satisfies readonly { value: FileIcons; label: string }[];
  const FILE_SAMPLES = ['report.pdf', 'main.js', 'photo.png', 'clip.mp4', 'budget.xlsx', 'backup.zip', 'notes.md'];

  const CLOCKS = [
    { value: '24', label: '24-hour' },
    { value: '12', label: '12-hour' },
  ] as const satisfies readonly { value: Clock; label: string }[];

  // The automatic check is a setting only on a copy that can update itself: elsewhere it is not shown.
  const checkShown = $derived(updates.info?.canUpdate ?? false);
  // --- The icon of the application: an image of the user's, or the Ramure icon (13.7) -----------
  const onWindows = typeof navigator !== 'undefined' && /Windows/.test(navigator.userAgent);
  const ICON_HELP = onWindows
    ? 'The icon of the windows and the taskbar; the Start menu keeps Ramure’s. A square image fits best.'
    : 'The icon of the windows, the taskbar and the dock. A square image fits best.';
  // Shared with the start page, which shows it (13.7).
  const icon = $derived(appIcon.inUse);
  let iconError = $state('');
  let iconBusy = $state(false);
  let chooseButton = $state<HTMLButtonElement>();
  onMount(() => void readAppIcon());

  /** An image applied: the preview follows, and what the launcher could not take is said. */
  function applied(result: { inUse: InUse | null; launcher: string | null }) {
    appIcon.inUse = result.inUse;
    iconError = result.launcher ?? '';
  }

  async function chooseImage() {
    iconError = '';
    let path: string | null;
    try {
      const picked = await pick({ title: 'Choose an image', multiple: false, directory: false, filters: [{ name: 'Images', extensions: EXTENSIONS }] });
      path = typeof picked === 'string' ? picked : null;
    } catch (e) {
      iconError = `The file picker could not open. Try again. (${e instanceof Error ? e.message : String(e)})`;
      return;
    }
    if (!path) return;
    iconBusy = true;
    try {
      applied(await chooseIcon(path));
    } catch (e) {
      iconError = e instanceof Error ? e.message : String(e);
    } finally {
      iconBusy = false;
    }
  }

  /** "Use Ramure’s": the button, disabled now, gives the keyboard to "Choose image…" (11). */
  async function useRamure() {
    iconError = '';
    try {
      await clearIcon();
      appIcon.inUse = null;
      focusBack(chooseButton);
    } catch (e) {
      iconError = e instanceof Error ? e.message : String(e);
    }
  }

  const changed = $derived(
    icon !== null ||
    prefs.theme !== DEFAULTS.theme ||
      prefs.fileIcons !== DEFAULTS.fileIcons ||
      prefs.palette !== DEFAULTS.palette ||
      prefs.dateFormat !== DEFAULTS.dateFormat ||
      prefs.clock !== DEFAULTS.clock ||
      prefs.startModule !== DEFAULTS.startModule ||
      (checkShown && prefs.updateCheck !== DEFAULTS.updateCheck),
  );

  function setTheme(choice: ThemeChoice) {
    savePrefs({ theme: choice });
    theme.apply();
  }

  function setPalette(palette: Palette) {
    savePrefs({ palette });
    theme.apply();
  }
</script>

<SectionHeader
  title="General"
  {changed}
  onreset={() => {
    const before = { theme: prefs.theme, palette: prefs.palette, fileIcons: prefs.fileIcons, updateCheck: prefs.updateCheck, dateFormat: prefs.dateFormat, clock: prefs.clock, startModule: prefs.startModule };
    // The image is kept aside, for the "Undo" to bring it back.
    const hadIcon = icon !== null;
    if (hadIcon) {
      iconError = '';
      clearIcon(true)
        .then(() => (appIcon.inUse = null))
        .catch((e: Error) => (iconError = e.message));
    }
    setTheme(DEFAULTS.theme);
    setPalette(DEFAULTS.palette);
    savePrefs({ fileIcons: DEFAULTS.fileIcons, dateFormat: DEFAULTS.dateFormat, clock: DEFAULTS.clock, startModule: DEFAULTS.startModule });
    if (checkShown) savePrefs({ updateCheck: DEFAULTS.updateCheck });
    return () => {
      if (hadIcon) restoreIcon().then(applied, (e: Error) => (iconError = e.message));
      setTheme(before.theme);
      setPalette(before.palette);
      savePrefs({ fileIcons: before.fileIcons, updateCheck: before.updateCheck, dateFormat: before.dateFormat, clock: before.clock, startModule: before.startModule });
    };
  }}
/>

<section class="group" aria-labelledby="group-look">
  <h3 id="group-look">Appearance</h3>
  <SettingRow id="set-theme" name="Theme" help="“System” follows the light or dark setting of your computer." group>
    <Choice name="set-theme" layout="tiles" labelledby="set-theme-name" describedby="set-theme-help" value={prefs.theme} options={THEMES} onchange={setTheme}>
      {#snippet preview(choice: ThemeChoice)}<ThemePreview {choice} palette={prefs.palette} />{/snippet}
    </Choice>
  </SettingRow>
  <SettingRow id="set-palette" name="Colors" help="Changes the colors only: the layout, the shapes and the text stay the same." group>
    <Choice name="set-palette" layout="tiles" labelledby="set-palette-name" describedby="set-palette-help" value={prefs.palette} options={PALETTES} onchange={setPalette}>
      {#snippet preview(palette: Palette)}<ThemePreview choice={prefs.theme} {palette} />{/snippet}
    </Choice>
  </SettingRow>
  <SettingRow id="set-icon" name="App icon" help={ICON_HELP} error={iconError} busy={iconBusy ? 'Applying the icon…' : ''} named>
    <div class="app-icon" role="group" aria-labelledby="set-icon-name" aria-describedby={iconError ? 'set-icon-help set-icon-error' : 'set-icon-help'}>
      <div class="in-use">
        <img src={icon?.preview ?? ramureIcon} alt="" width="32" height="32" />
        <span class="name" title={icon?.name ?? 'Ramure'}>{icon?.name ?? 'Ramure'}</span>
      </div>
      <div class="actions">
        <button class="btn small" type="button" bind:this={chooseButton} disabled={iconBusy} onclick={() => void chooseImage()}>Choose image…</button>
        <button
          class="btn ghost small"
          type="button"
          disabled={iconBusy || !icon}
          title={icon ? 'Use the icon of the application again' : 'The Ramure icon is in use'}
          onclick={() => void useRamure()}>Use Ramure’s</button
        >
      </div>
    </div>
  </SettingRow>
  <SettingRow id="set-file-icons" name="File icons" help="The icon of each file, by its type, in the Files module, in the changed files of a repository and in the lists of a dialog." named>
    <div class="file-icons">
      <Choice name="set-file-icons" layout="segments" labelledby="set-file-icons-name" describedby="set-file-icons-help" value={prefs.fileIcons} options={FILE_ICON_STYLES} onchange={(fileIcons: FileIcons) => savePrefs({ fileIcons })} />
      <!-- A few files in the style chosen: the choice is seen before it is read (9.18). -->
      <div class="samples" aria-hidden="true">
        {#each FILE_SAMPLES as sample (sample)}<FileIcon name={sample} />{/each}
      </div>
    </div>
  </SettingRow>
</section>

<section class="group" aria-labelledby="group-dates">
  <h3 id="group-dates">Date and time</h3>
  <SettingRow id="set-date" name="Date format" help="Every date of the application: the files, the commits, the graph.">
    <Select id="set-date" aria-describedby="set-date-help" value={prefs.dateFormat} onchange={(e) => savePrefs({ dateFormat: e.currentTarget.value as DateFormat })}>
      {#each DATE_FORMATS as format (format.value)}<option value={format.value}>{format.label}</option>{/each}
    </Select>
  </SettingRow>
  <SettingRow id="set-clock" name="Clock" help={`The time that goes with a date, to the second: ${time(SAMPLE, '24')} or ${time(SAMPLE, '12')}.`} named>
    <Choice name="set-clock" layout="segments" labelledby="set-clock-name" describedby="set-clock-help" value={prefs.clock} options={CLOCKS} onchange={(clock: Clock) => savePrefs({ clock })} />
  </SettingRow>
</section>

<section class="group" aria-labelledby="group-startup">
  <h3 id="group-startup">Startup</h3>
  <SettingRow id="set-start" name="Module at startup" help="Shown the next time Ramure opens. “Last used” is the module that was shown when it closed.">
    <Select id="set-start" aria-describedby="set-start-help" value={prefs.startModule} onchange={(e) => savePrefs({ startModule: e.currentTarget.value as StartModule })}>
      {#each START_MODULES as module (module)}<option value={module}>{MODULE_NAMES[module]}</option>{/each}
    </Select>
  </SettingRow>
</section>

<UpdatesGroup />

<style>
  .app-icon {
    display: grid;
    gap: 6px;
  }
  .in-use {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    /* The height of a field, as the control of the setting above and below. */
    min-height: 32px;
  }
  /* The image as it is: no tile, no corner, no frame (guidelines, 13.7). */
  .in-use img {
    flex: none;
    width: 32px;
    height: 32px;
    object-fit: contain;
  }
  .name {
    min-width: 0;
    font-size: var(--fs-body);
    color: var(--ink);
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  /* The segments fill the column, as those of "Clock"; the samples stay at its start. */
  .file-icons {
    display: grid;
    gap: 8px;
  }
  .samples {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
</style>
