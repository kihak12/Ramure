// Actions of the menus, the buttons and the keys of a pane that ask something first: a name, a
// confirmation (guidelines, 9.24).

import { ports } from '../app/ports';
import { dialogs } from '../ui/dialogs.svelte';
import { toasts } from '../ui/toasts.svelte';
import { files } from './files.svelte';
import { count } from '../../domain/hosts/model/types';
import type { Pane } from '../../domain/files/model/pane';
import { fsMessage, joinPath, nameOf, type Entry } from '../../domain/files/model/types';

/** "New folder…": its name in a dialog; a name that is taken is said there. */
export function newFolder(pane: Pane) {
  return create(pane, 'folder');
}

/** "New file…": an empty file; it never replaces one that is there (guidelines, 9.24). */
export function newFile(pane: Pane) {
  return create(pane, 'file');
}

async function create(pane: Pane, what: 'folder' | 'file') {
  const place = files.place(pane);
  if (!place) return;
  let made = '';
  const answers = await dialogs.ask({
    title: what === 'folder' ? 'New folder' : 'New file',
    body: `In ${pane.path}`,
    fields: [{ name: 'name', label: 'Name', type: 'text', required: true }],
    confirmLabel: what === 'folder' ? 'Create folder' : 'Create file',
    busyLabel: 'Creating…',
    check: async (a) => {
      try {
        const name = String(a.name);
        made = nameOf(await (what === 'folder' ? ports.files.createFolder(place, pane.path, name) : ports.files.createFile(place, pane.path, name)));
        return null;
      } catch (e) {
        return fsMessage(e);
      }
    },
  });
  if (answers) await files.refresh(pane, [made]);
}

/** "Rename…": the name selected up to its extension, so that typing keeps the extension. */
export async function rename(pane: Pane, entry: Entry) {
  const place = files.place(pane);
  if (!place) return;
  const dot = entry.dir ? -1 : entry.name.lastIndexOf('.');
  let renamed = '';
  const answers = await dialogs.ask({
    title: `Rename ${entry.name}`,
    fields: [{ name: 'name', label: 'New name', type: 'text', value: entry.name, required: true }],
    select: [0, dot > 0 ? dot : entry.name.length],
    confirmLabel: 'Rename',
    busyLabel: 'Renaming…',
    check: async (a) => {
      try {
        renamed = nameOf(await ports.files.rename(place, joinPath(pane.path, entry.name), String(a.name)));
        return null;
      } catch (e) {
        return fsMessage(e);
      }
    },
  });
  if (answers) await files.refresh(pane, [renamed]);
}

/** "Delete…": always asks, and says that nothing can be recovered (guidelines, 9.24). */
export async function remove(pane: Pane, names: string[]) {
  const place = files.place(pane);
  if (!place || !names.length) return;
  const what = names.length === 1 ? names[0] : count(names.length, 'item');
  const local = place.kind === 'local';
  const one = names.length === 1;
  // What a folder holds is named only when a folder goes (guidelines, 9.24).
  const folders = names.filter((name) => pane.entries.find((e) => e.name === name)?.dir).length;
  const holds = !folders ? '' : one ? ', with what it holds' : folders === 1 ? ', with what the folder holds' : ', with what the folders hold';
  const confirmed = await dialogs.ask({
    title: `Delete ${what} from ${local ? 'this machine' : files.label(pane)}?`,
    body: local
      ? `${one ? 'It is' : 'They are'} deleted for good${holds}: ${one ? 'it does' : 'they do'} not go to the trash and cannot be recovered.`
      : `${one ? 'It is' : 'They are'} deleted from the server for good${holds}: ${one ? 'it' : 'they'} cannot be recovered.`,
    confirmLabel: 'Delete',
    busyLabel: 'Deleting…',
    danger: true,
    // The user chose what goes and confirms with Enter: "Delete" has the focus (guidelines, 9.10).
    confirmFirst: true,
    check: async () => {
      try {
        await ports.files.remove(place, names.map((n) => joinPath(pane.path, n)));
        return null;
      } catch (e) {
        await files.refresh(pane);
        return fsMessage(e);
      }
    },
  });
  if (confirmed) await files.refresh(pane);
}

export async function copyPath(pane: Pane, entry: Entry) {
  const path = joinPath(pane.path, entry.name);
  try {
    await navigator.clipboard.writeText(path);
    toasts.ok('Path copied', path);
  } catch (e) {
    toasts.err('The path could not be copied', fsMessage(e));
  }
}

/** "Trust the new certificate…": a certificate trusted for good was replaced by another that
 *  cannot be verified; the user confirms before it takes its place (guidelines, 9.24). */
export async function trustChanged(pane: Pane) {
  if (pane.phase.step !== 'certificate') return;
  const { cert } = pane.phase;
  const host = files.host(pane);
  const confirmed = await dialogs.confirm({
    title: 'Trust the new certificate?',
    // What is replaced, and how to go back (guidelines, 9.10 and 9.24).
    body: [
      `The certificate of ${host?.hostname ?? 'this server'} is not the one you trusted, and this machine cannot verify it.`,
      'Trust it only if you know why it changed: your provider renewed it, or moved your account. Otherwise, someone may be intercepting the connection.',
      `It replaces the certificate you trusted${host?.auth === 'anonymous' ? '' : ', and your password is then sent to this server'}. “Forget certificate”, in the form of the host, removes it.`,
    ].join('\n'),
    confirmLabel: 'Trust new certificate',
    danger: true,
  });
  if (confirmed && pane.phase.step === 'certificate' && pane.phase.cert.fingerprint === cert.fingerprint) {
    await files.connect(pane, { accept: cert.fingerprint, remember: true });
  }
}
