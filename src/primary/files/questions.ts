// What the user is asked in the middle of a copy or of a send: what to do with what is already there
// (guidelines, 9.10 and 9.24).

import { dateTime } from '../ui/dates';
import { dialogs, type Version as Shown } from '../ui/dialogs.svelte';
import { shortDate } from './dates';
import { count } from '../../domain/hosts/model/types';
import type { Conflict, Version } from '../../domain/files/model/transfer';
import { nameOf, size, type Taken } from '../../domain/files/model/types';
import type { ChangedThere } from '../../domain/files/model/watch';

/** The names a copy finds already there. */
export async function askReplace({ taken, others, dest, label, onServer, example, versions }: Conflict): Promise<Taken | null> {
  // What the buttons answered; set from their callbacks, which TypeScript does not follow.
  const chosen: { answer: Taken | null } = { answer: null };
  const one = taken.length === 1;
  const folderOf = (path: string) => nameOf(path) || path;
  // The facts first: the two versions of one name, or the list of the names (9.10, 9.24).
  const version = (where: string, v: Version, mark?: string): Shown => ({
    label: `${where} ${folderOf(v.folder)}`,
    where: `${v.path} · ${v.label}`,
    size: v.size === null ? '' : size(v.size),
    date: v.modified ? shortDate(v.modified) : '—',
    mark,
  });
  // Then the consequences, one line each.
  const body = [
    'A replaced file cannot be recovered.',
    taken.some((t) => t.dir) ? 'A folder is merged: only the files of the same name inside it are replaced.' : '',
    others ? (others === 1 ? 'The other item is copied unless you cancel.' : `The ${others.toLocaleString('en-US')} other items are copied unless you cancel.`) : '',
  ]
    .filter(Boolean)
    .join('\n');
  const both = !one
    ? 'Copy them under free names and keep the ones there.'
    : example
      ? `Copy it as ${example} and keep the one there.`
      : 'Copy it under a free name and keep the one there.';
  const confirmed = await dialogs.confirm({
    title: `Replace ${one ? taken[0].name : count(taken.length, 'item')} in ${folderOf(dest)}${onServer ? ` on ${label}` : ''}?`,
    items: one ? undefined : taken,
    versions: versions ? [version('In', versions.there), version('From', versions.copied, versions.age ?? undefined)] : undefined,
    body,
    confirmLabel: 'Replace',
    danger: true,
    extra: [
      {
        label: one ? 'Skip it' : 'Skip them',
        title: one ? 'Keep the one there and do not copy it.' : 'Keep the ones there and do not copy them.',
        run: () => (chosen.answer = 'skip'),
      },
      { label: 'Keep both', title: both, run: () => (chosen.answer = 'keepBoth') },
    ],
  });
  return confirmed ? 'replace' : chosen.answer;
}

/** The file of a server that changed after it was opened, or that cannot be read (9.24). */
export async function askReplaceChanged({ watch: w, unread, when }: ChangedThere): Promise<'replace' | 'keepBoth' | null> {
  const chosen: { answer: 'keepBoth' | null } = { answer: null };
  const loss = unread
    ? `Ramure could not check whether ${w.name} changed on ${w.label} after you opened it. Replacing it would lose any such changes`
    : `The file changed on ${w.label} after you opened it${when ? ` (${dateTime(when * 1000)})` : ''}. Replacing it loses those changes`;
  const replace = await dialogs.confirm({
    title: `Replace ${w.name} on ${w.label}?`,
    body: `${loss}: a replaced file cannot be recovered. “Keep both” sends your copy beside it, under a new name.`,
    confirmLabel: 'Replace',
    danger: true,
    extra: { label: 'Keep both', run: () => (chosen.answer = 'keepBoth') },
  });
  return replace ? 'replace' : chosen.answer;
}
