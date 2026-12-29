// Asks git something for a tab, and keeps the commands it ran in the log of that tab.
import { record, type OpenRepository } from '../model/repository.ts';
import type { CommandLog, Done, Mark } from '../model/types';
import type { AskRepository } from '../ports/primary';
import type { GitCore, Repository } from '../ports/secondary';

const NOTHING: Mark = { head: null, branch: null, index: null, snapshot: null, named: null, upstream: null };

export class Asking implements AskRepository {
  #git: GitCore;

  constructor(git: GitCore) {
    this.#git = git;
  }

  async ask<T>(tab: OpenRepository, question: (git: Repository) => Promise<Done<T>>, unnamed = false): Promise<Done<T>> {
    try {
      if (!tab.folder) throw new Error('No repository is open.');
      const reply = await question(this.#git.at(tab.folder));
      record(tab, reply.commands, unnamed);
      return reply;
    } catch (e) {
      if (e && typeof e === 'object' && 'message' in e) {
        const failed = e as { message: string; commands?: CommandLog[] };
        record(tab, failed.commands ?? [], unnamed);
        throw new Error(failed.message);
      }
      throw new Error(String(e));
    }
  }

  /** `ask`, for the answer alone. */
  async answer<T>(tab: OpenRepository, question: (git: Repository) => Promise<Done<T>>, unnamed = false): Promise<T> {
    return (await this.ask(tab, question, unnamed)).data;
  }

  /** The state of the repository, as an undo needs it: out of the command log. An action goes on
   *  without it, and is then not in the history. */
  async mark(tab: OpenRepository, also: { index?: boolean; snapshot?: boolean; name?: string } = {}): Promise<Mark> {
    if (!tab.folder) return NOTHING;
    return this.#git
      .at(tab.folder)
      .mark({ index: !!also.index, snapshot: !!also.snapshot, name: also.name ?? null })
      .then((reply) => reply.data)
      .catch(() => NOTHING);
  }
}
