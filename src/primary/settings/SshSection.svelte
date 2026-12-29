<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { DEFAULTS, prefs, savePrefs, type TerminalColors } from '../git/prefs.svelte';
  import Choice from '../ui/Choice.svelte';
  import Icon from '../ui/Icon.svelte';
  import { journalDir } from '../ssh/journal';
  import Switch from '../ui/Switch.svelte';
  import SectionHeader from './SectionHeader.svelte';
  import SettingRow from './SettingRow.svelte';

  const changed = $derived(
    prefs.terminalColors !== DEFAULTS.terminalColors || prefs.sshReconnect !== DEFAULTS.sshReconnect || prefs.journalDir !== DEFAULTS.journalDir,
  );
  /** The colors of every terminal: those of the app, or dark whatever the app (guidelines, 9.15). */
  const COLORS = [
    { value: 'app', label: 'Like the app' },
    { value: 'dark', label: 'Always dark' },
  ] as const satisfies readonly { value: TerminalColors; label: string }[];
  const setReconnect = (on: boolean) => savePrefs({ sshReconnect: on });

  // The log folder: the one chosen, or the default one, shown as it will be used (9.18).
  let folder = $state('');
  let folderError = $state('');
  $effect(() => {
    void prefs.journalDir;
    void journalDir().then((dir) => (folder = dir));
  });

  async function browse() {
    folderError = '';
    try {
      const picked = await open({ title: 'Choose the log folder', directory: true, multiple: false, defaultPath: folder || undefined });
      if (typeof picked === 'string') savePrefs({ journalDir: picked });
    } catch (e) {
      folderError = `The folder picker could not open. Try again, or keep the default folder. (${e instanceof Error ? e.message : String(e)})`;
    }
  }

  async function openFolder() {
    folderError = '';
    try {
      await invoke('journal_open_dir', { path: folder });
    } catch (e) {
      folderError = typeof e === 'string' ? e : String(e);
    }
  }
</script>

<SectionHeader
  title="Terminal and SSH"
  {changed}
  onreset={() => {
    const before = { terminalColors: prefs.terminalColors, sshReconnect: prefs.sshReconnect, journalDir: prefs.journalDir };
    savePrefs({ terminalColors: DEFAULTS.terminalColors, sshReconnect: DEFAULTS.sshReconnect, journalDir: DEFAULTS.journalDir });
    return () => savePrefs(before);
  }}
/>

<section class="group" aria-labelledby="group-terminal-look">
  <h3 id="group-terminal-look">Appearance</h3>
  <SettingRow id="set-terminal-colors" name="Terminal colors" help="Always dark keeps the terminals dark when the app is light, in the colors of its theme." named>
    <Choice
      name="set-terminal-colors"
      layout="segments"
      labelledby="set-terminal-colors-name"
      describedby="set-terminal-colors-help"
      value={prefs.terminalColors}
      options={COLORS}
      onchange={(terminalColors: TerminalColors) => savePrefs({ terminalColors })}
    />
  </SettingRow>
</section>

<section class="group" aria-labelledby="group-connection">
  <h3 id="group-connection">Connection</h3>
  <SettingRow
    id="set-reconnect"
    name="Automatic reconnection"
    help="A lost connection is retried five times, 2 to 30 s apart. Off, the tab waits for a click on “Reconnect”. A session closed by you or by the server never reopens on its own."
  >
    <Switch id="set-reconnect" describedby="set-reconnect-help" on={prefs.sshReconnect} onchange={setReconnect} />
  </SettingRow>
</section>

<section class="group" aria-labelledby="group-logs">
  <h3 id="group-logs">Session logs</h3>
  <SettingRow id="set-log-folder" name="Log folder" help="Where Ramure writes one file per recorded session." error={folderError}>
    <div class="folder">
      <input id="set-log-folder" class="field mono" type="text" readonly value={folder} title={folder} aria-describedby={folderError ? 'set-log-folder-help set-log-folder-error' : 'set-log-folder-help'} />
      <div class="actions">
        <button class="btn small" type="button" onclick={() => void browse()}><Icon name="folder" size={14} /> Browse…</button>
        <button class="btn ghost small" type="button" onclick={() => void openFolder()}>Open folder</button>
      </div>
    </div>
  </SettingRow>
</section>

<style>
  .folder {
    display: grid;
    gap: 6px;
  }
  .folder input {
    text-overflow: ellipsis;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
</style>
