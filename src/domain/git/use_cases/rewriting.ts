// Rewriting the history of the current branch.
import type { OpenRepository } from '../model/repository';
import type { TodoItem } from '../model/types';
import { add, clear, moved } from '../model/undo.ts';
import type { RewriteHistory } from '../ports/primary';
import type { GitCore } from '../ports/secondary';
import { Asking } from './asking.ts';

export class Rewriting implements RewriteHistory {
  #asking: Asking;

  constructor(git: GitCore) {
    this.#asking = new Asking(git);
  }

  async reword(tab: OpenRepository, sha: string, message: string) {
    const before = await this.#asking.mark(tab);
    const done = await this.#asking.answer(tab, (git) => git.reword(sha, message));
    add(tab.steps, moved('reword', message, before, await this.#asking.mark(tab)));
    return done;
  }

  async rebase(tab: OpenRepository, base: string | null, todo: TodoItem[]) {
    const outcome = await this.#asking.answer(tab, (git) => git.rebaseInteractive(base, todo));
    clear(tab.steps);
    return outcome;
  }
}
