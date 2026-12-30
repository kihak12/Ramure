// Copies between two places, and moves on one (guidelines, 9.24, "Transfers").
import { count } from '../../hosts/model/types.ts';
import type { Clock, Ids } from '../../shared/ports/secondary';
import { paneOf, type Explorer } from '../model/explorer.ts';
import { placeOf, sameLocation, SYSTEM, type Pane } from '../model/pane.ts';
import { ageOf, dismiss, newTransfer, sideOf, type Conflict, type Side, type Transfer } from '../model/transfer.ts';
import { freeName, fsMessage, joinPath, nameOf, parentPath, type Existing, type Taken } from '../model/types.ts';
import type { TransferFiles } from '../ports/primary';
import type { FilesCore } from '../ports/secondary';
import { Folders } from './folders.ts';
import { Running } from './running.ts';

/** Where a copy takes its items: a pane, or the folders of this machine they were dropped from.
 *  `entries`: what is known of them: a folder told from a file, its size and date. */
interface Origin {
  side: Side;
  entries: Existing[];
}

const folderOf = (path: string) => parentPath(path) ?? path;

export class Transfers implements TransferFiles {
  #files: FilesCore;
  #folders: Folders;
  #running: Running;
  #ids: Ids;

  constructor(files: FilesCore, clock: Clock, ids: Ids) {
    this.#files = files;
    this.#folders = new Folders(files);
    this.#running = new Running(files, clock);
    this.#ids = ids;
  }

  async copy(explorer: Explorer, source: Pane, target: Pane, names: string[], dest: string) {
    const from = placeOf(source);
    if (!from) return;
    const origin = { side: sideOf(explorer, source, from), entries: source.entries };
    await this.#copy(explorer, origin, target, names.map((n) => joinPath(source.path, n)), dest);
  }

  async upload(explorer: Explorer, target: Pane, sources: string[], dest: string) {
    const twice = sources.map(nameOf).find((name, i, all) => all.indexOf(name) !== i);
    if (twice !== undefined) return twice;
    // Read where they are: no pane has listed them.
    const folders = [...new Set(sources.map(folderOf))];
    const read = (dir: string) => this.#files.existing({ kind: 'local' }, dir, sources.filter((s) => folderOf(s) === dir).map(nameOf)).catch(() => []);
    const entries = (await Promise.all(folders.map(read))).flat();
    await this.#copy(explorer, { side: { paneKey: SYSTEM, place: { kind: 'local' }, label: 'This machine', color: '' }, entries }, target, sources, dest);
    return null;
  }

  async retry(explorer: Explorer, t: Transfer) {
    dismiss(explorer, t);
    const target = paneOf(explorer, t.to.paneKey);
    if (t.from.paneKey === SYSTEM) {
      if (!target || !placeOf(target)) throw new Error(`Connect ${t.to.label} first.`);
      await this.upload(explorer, target, t.sources, t.dest);
      return;
    }
    const source = paneOf(explorer, t.from.paneKey);
    if (!source || !target || !placeOf(source) || !placeOf(target)) throw new Error('Connect both panes first.');
    const dir = parentPath(t.sources[0]) ?? source.path;
    const names = t.sources.map(nameOf);
    if (dir !== source.path) await this.#folders.list(explorer, source, dir, { select: names });
    await this.copy(explorer, source, target, names, t.dest);
  }

  async #copy(explorer: Explorer, origin: Origin, target: Pane, sources: string[], dest: string) {
    const to = placeOf(target);
    if (!to) return;
    const names = sources.map(nameOf);
    let taken: Taken = 'skip';
    try {
      const there = await this.#files.existing(to, dest, names);
      if (there.length) {
        const answer = await explorer.talk.replace(await this.#conflict(origin, target, sideOf(explorer, target, to), sources, dest, there));
        // Given up, or everything is already there and skipped: nothing to do.
        if (!answer || (answer === 'skip' && there.length === names.length)) return;
        taken = answer;
      }
    } catch (e) {
      throw new Error(fsMessage(e));
    }
    const title = names.length === 1 ? names[0] : count(names.length, 'item');
    explorer.transfers.push(newTransfer({ id: this.#ids.next(), title, from: origin.side, to: sideOf(explorer, target, to), sources, dest }, 'counting'));
    await this.#running.run(explorer, explorer.transfers.at(-1)!, taken);
  }

  /** What the copy would replace: the facts of the question. */
  async #conflict(origin: Origin, target: Pane, to: Side, sources: string[], dest: string, there: Existing[]): Promise<Conflict> {
    const names = sources.map(nameOf);
    const listed = (name: string) => origin.entries.find((e) => e.name === name);
    const isDir = (e: Existing) => e.dir || !!listed(e.name)?.dir;
    const conflict: Conflict = {
      taken: there.map((e) => ({ name: e.name, dir: isDir(e) })),
      others: names.length - there.length,
      dest,
      label: to.label,
      onServer: to.place.kind === 'remote',
      example: null,
      versions: null,
    };
    if (there.length > 1) return conflict;
    const [first] = there;
    const dir = isDir(first);
    const path = sources[names.indexOf(first.name)];
    const folder = folderOf(path);
    // The copied file as it is now, not as the pane listed it: it may have changed since.
    const [now] = await this.#files.existing(origin.side.place, folder, [first.name]).catch((): Existing[] => []);
    const mine = now ?? listed(first.name);
    return {
      ...conflict,
      example: target.path === dest ? freeName(first.name, dir, [...target.entries.map((e) => e.name), ...names]) : null,
      versions: {
        there: { folder: dest, path: joinPath(dest, first.name), label: to.label, size: dir ? null : first.size, modified: first.modified },
        copied: { folder, path, label: origin.side.label, size: mine && !mine.dir ? mine.size : null, modified: mine?.modified ?? null },
        age: ageOf(mine?.modified, first.modified),
      },
    };
  }

  /** On one place, a drop moves: a rename. What the folder has already stays where it is. */
  async move(explorer: Explorer, source: Pane, names: string[], dest: string) {
    const place = placeOf(source);
    if (!place) return [];
    const { path } = source;
    try {
      return (await this.#files.move(place, names.map((n) => joinPath(path, n)), dest)).taken;
    } catch (e) {
      throw new Error(fsMessage(e));
    } finally {
      // Every pane that shows one of the two folders.
      await this.#folders.list(explorer, source, source.path);
      for (const pane of explorer.panes) {
        if (pane.key === source.key || !sameLocation(pane.location, source.location) || (pane.path !== dest && pane.path !== source.path)) continue;
        await this.#folders.list(explorer, pane, pane.path, { select: pane.path === dest ? names : undefined });
      }
    }
  }
}
