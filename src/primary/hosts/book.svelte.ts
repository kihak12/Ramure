// The host book: its hosts, the keys of this machine, and the dialogs that open on them. The terminals
// and the file explorer read their hosts here.

import { tick } from 'svelte';
import { ports } from '../app/ports';
import { dialogs } from '../ui/dialogs.svelte';
import { focusWithRing } from '../ui/focus';
import { toasts } from '../ui/toasts.svelte';
import { lastOfAccount, passwordOf } from '../../domain/hosts/model/account';
import type { Host, ImportSource, KeyInfo } from '../../domain/hosts/model/types';
import { secretsHeld } from './secrets';

/** PuTTY keeps its sessions in the registry on Windows, in files on Linux. */
const onWindows = typeof navigator !== 'undefined' && /Windows/.test(navigator.userAgent);

/** The file picker of each source: its title and the kind of file. */
const PICKER: Record<ImportSource, { title: string; name: string; extensions: string[] }> = {
  ramure: { title: 'Choose a file of hosts', name: 'Hosts of Ramure', extensions: ['json'] },
  filezilla: { title: 'Choose a FileZilla export', name: 'FileZilla export', extensions: ['xml'] },
  putty: { title: 'Choose an export of the sessions of PuTTY', name: 'Registry export', extensions: ['reg'] },
};

const message = (e: unknown) => (typeof e === 'string' ? e : e instanceof Error ? e.message : String(e));

class Book {
  hosts = $state.raw<Host[]>([]);
  keys = $state.raw<KeyInfo[]>([]);
  /** User of the machine, offered when a host does not give one. */
  defaultUser = $state('');
  loaded = $state(false);

  /** Host being edited or added; the form opens when there is one. */
  editing = $state.raw<Host | null>(null);
  showKeys = $state(false);
  /** The dialog that exports to ~/.ssh/config: for the whole book, for one host (its id), or closed. */
  exporting = $state<'all' | string | null>(null);
  /** The file of hosts whose import is previewed (guidelines, 9.15). */
  importing = $state<{ source: ImportSource; path: string } | null>(null);
  /** The hosts written to a file of Ramure: all, or one host by its id. */
  exportingFile = $state<'all' | string | null>(null);

  groups = $derived([...new Set(this.hosts.map((h) => h.group).filter(Boolean))]);

  /** Who is told that a host was saved: its open sessions follow it. */
  #followers: ((saved: Host) => void)[] = [];
  /** What "Save and connect" does with the host being added. */
  #connect: (added: Host) => void = () => {};

  async load() {
    try {
      this.hosts = await ports.hosts.list();
    } catch (e) {
      toasts.err('The hosts could not be loaded', message(e));
    }
    try {
      this.defaultUser = await ports.hosts.defaultUser();
    } catch {
      /* the user will be typed in the form */
    }
    await this.loadKeys();
    this.loaded = true;
  }

  async loadKeys() {
    try {
      this.keys = await ports.hosts.keys();
    } catch {
      this.keys = [];
    }
  }

  find(id: string): Host | null {
    return this.hosts.find((h) => h.id === id) ?? null;
  }

  /** From now on, `told` is called with each host that is saved. */
  follow(told: (saved: Host) => void) {
    this.#followers.push(told);
  }

  /** Opens the form on a host of the book. */
  edit(host: Host) {
    this.editing = host;
  }

  /** Opens the form on a host to add. `connect`: what "Save and connect" does with it, since where it
   *  opens depends on what asked for it (guidelines, 9.21 and 9.24). */
  add(draft: Host, connect: (added: Host) => void) {
    this.#connect = connect;
    this.editing = draft;
  }

  /** The host being added is saved, and the form closed. */
  connect(added: Host) {
    this.#connect(added);
  }

  /** The saved host, or what kept it from being saved: the form says it itself, since a
   *  notification would stay under its veil (guidelines, 9.11). */
  async save(host: Host): Promise<Host | string> {
    try {
      const saved = await ports.hosts.save(host);
      this.hosts = await ports.hosts.list();
      for (const told of this.#followers) told(saved);
      return saved;
    } catch (e) {
      return `The host could not be saved: ${message(e)}`;
    }
  }

  /** True if the host was deleted. `failed`: who to tell the failure to, instead of a notification. */
  async remove(host: Host, failed?: (text: string) => void): Promise<boolean> {
    try {
      await ports.hosts.delete(host.id);
      this.hosts = this.hosts.filter((h) => h.id !== host.id);
      toasts.ok('Host deleted', host.alias);
      return true;
    } catch (e) {
      if (failed) failed(`The host could not be deleted: ${message(e)}`);
      else toasts.err('The host could not be deleted', message(e));
      return false;
    }
  }

  /**
   * Asks for confirmation, then deletes the host: from the right-click on its row, or from the
   * form itself. True if it was deleted.
   */
  async removeAsked(host: Host, failed?: (text: string) => void): Promise<boolean> {
    // The password kept for this account goes with its last host: the confirmation says so.
    const goes = host.auth === 'password' && lastOfAccount(host, this.hosts, this.defaultUser);
    const [kept] = goes ? await secretsHeld([passwordOf(host, this.defaultUser)]) : [false];
    const confirmed = await dialogs.confirm({
      title: `Delete ${host.alias}?`,
      body: `${
        kept
          ? 'The host is deleted, and the password the system keyring keeps for this account is forgotten: neither can be recovered.'
          : 'The host is deleted and cannot be recovered.'
      } ${host.protocol === 'ftp' ? 'The server and its files are left untouched.' : 'The server, its keys and ~/.ssh/config are left untouched.'}`,
      confirmLabel: 'Delete',
      danger: true,
    });
    return confirmed && (await this.remove(host, failed));
  }

  /**
   * The filter of the book takes the keyboard. After a deletion, the row of the host is gone, and with
   * it what had the focus: the filter is always there, even with no hosts (guidelines, section 9.21).
   * To be called once the dialogs are closed: as it closes, a dialog gives the focus back to what had
   * it before. `ring`: from a key, with its ring (guidelines, 11).
   */
  async focusBook(ring = false) {
    await tick();
    const filter = document.querySelector<HTMLElement>('.book input[type="search"]');
    if (ring) focusWithRing(filter);
    else filter?.focus();
  }

  /** "From a Ramure file…", "From FileZilla…", "From PuTTY…": the file picker, then the preview of the import. */
  async pickImport(source: ImportSource) {
    let path: string | null;
    const picker = PICKER[source];
    try {
      // On Linux, PuTTY keeps a file per session in ~/.putty/sessions: the folder is chosen.
      const folder = source === 'putty' && !onWindows;
      const home = folder ? await ports.desktop.homeFolder().catch(() => '') : '';
      path = folder
        ? await ports.picker.folder({ title: 'Choose the folder of the sessions of PuTTY', startIn: home ? `${home}/.putty/sessions` : undefined })
        : await ports.picker.file({ title: picker.title, kind: { name: picker.name, extensions: picker.extensions } });
    } catch (e) {
      toasts.err('The file picker could not open', message(e));
      return;
    }
    if (path) this.importing = { source, path };
  }

  async importConfig() {
    try {
      const report = await ports.hosts.importConfig();
      this.hosts = await ports.hosts.list();
      const added = report.added ? `${report.added} host${report.added === 1 ? '' : 's'} imported` : 'No new hosts';
      toasts.ok(added, report.skipped ? `${report.skipped} already listed.` : '');
    } catch (e) {
      toasts.err('~/.ssh/config could not be imported', message(e));
    }
  }
}

export const book = new Book();
