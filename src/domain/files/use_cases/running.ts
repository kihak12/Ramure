// Runs a copy, its row telling how far it is, then lists the folder it went to.
import type { Clock } from '../../shared/ports/secondary';
import { paneOf, type Explorer } from '../model/explorer.ts';
import { placeOf } from '../model/pane.ts';
import { FIRST, Meter } from '../model/speed.ts';
import { lostBy, type Transfer, type TransferState } from '../model/transfer.ts';
import { fsMessage, isLost, nameOf, type Progress, type Taken } from '../model/types.ts';
import type { FilesCore } from '../ports/secondary';
import { Folders } from './folders.ts';

export class Running {
  #files: FilesCore;
  #folders: Folders;
  #clock: Clock;

  constructor(files: FilesCore, clock: Clock) {
    this.#files = files;
    this.#folders = new Folders(files);
    this.#clock = clock;
  }

  /** Answers with how it ended. */
  async run(explorer: Explorer, t: Transfer, taken: Taken): Promise<TransferState> {
    // The pace is measured from the first bytes, counting left out, and written once a second:
    // the speed does not flicker (guidelines, 9.24).
    const meter = new Meter();
    t.pace = undefined;
    t.average = undefined;
    const progress = (p: Progress) => {
      t.progress = p;
      if (t.state === 'counting' && !p.counting) t.state = 'copying';
      if (!p.counting) meter.add(this.#clock.ticks(), p.bytesDone, p.filesDone);
    };
    const stop = this.#clock.every(1000, () => {
      if (t.state !== 'copying') return;
      const was = t.pace?.stalled;
      t.pace = meter.pace(this.#clock.ticks(), t.progress.bytesTotal);
      // A copy that stalls is said once, as an operation that stopped (guidelines, 11).
      if (t.pace.stalled && !was) explorer.talk.stalled(t);
    });
    try {
      const summary = await this.#files.transfer({ id: t.id, from: t.from.place, to: t.to.place, sources: t.sources, dest: t.dest, taken }, progress);
      t.summary = summary;
      t.state = summary.failed.length ? 'incomplete' : 'done';
      const ms = meter.elapsed(this.#clock.ticks());
      if (t.state === 'done' && ms >= FIRST) t.average = { rate: t.progress.bytesDone / (ms / 1000), ms };
    } catch (e) {
      if ((e as { kind?: string })?.kind === 'canceled') {
        t.state = 'canceled';
      } else {
        t.state = 'failed';
        t.error = isLost(e) ? `The connection to ${lostBy(t, explorer.panes)} was lost. Connect again, then retry.` : fsMessage(e);
      }
    }
    stop();
    t.pace = undefined;
    // The folder it went to is listed again, and what was copied becomes its selection, under the
    // new names of what was kept beside a name already there.
    const target = paneOf(explorer, t.to.paneKey);
    if (target && target.path === t.dest && placeOf(target)) {
      const renamed = new Map(t.summary?.renamed ?? []);
      await this.#folders.list(explorer, target, target.path, { select: t.sources.map((s) => renamed.get(nameOf(s)) ?? nameOf(s)) });
    }
    return t.state;
  }
}
