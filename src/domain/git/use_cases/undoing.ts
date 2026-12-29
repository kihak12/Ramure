// Runs the last action back (an undo) or forth (a redo); a refusal changes nothing (guidelines, 9.28).
import type { OpenRepository } from '../model/repository';
import { backward, clear, forward } from '../model/undo.ts';
import type { Travel, UndoActions } from '../ports/primary';
import type { GitCore } from '../ports/secondary';
import { Asking } from './asking.ts';

export class Undoing implements UndoActions {
  #asking: Asking;

  constructor(git: GitCore) {
    this.#asking = new Asking(git);
  }

  async undo(tab: OpenRepository): Promise<Travel | null> {
    const entry = tab.steps.done.at(-1);
    if (!entry) return null;
    const { refused } = await this.#asking.answer(tab, (git) => git.undo(entry.step, false));
    if (refused) return this.#refused(tab, entry, refused);
    backward(tab.steps, entry);
    let said = entry.undone;
    // The message of a commit undone goes back to the commit box, unless something is typed there.
    if (entry.message !== undefined && !tab.message.trim()) tab.message = entry.message;
    else if (entry.message !== undefined && entry.undoneKept) said = entry.undoneKept;
    return { entry, refused: false, said, revert: null };
  }

  async redo(tab: OpenRepository): Promise<Travel | null> {
    const entry = tab.steps.undone.at(-1);
    if (!entry) return null;
    const { refused } = await this.#asking.answer(tab, (git) => git.undo(entry.step, true));
    if (refused) return this.#refused(tab, entry, refused);
    forward(tab.steps, entry);
    if (entry.message !== undefined && tab.message === entry.message) tab.message = '';
    return { entry, refused: false, said: entry.redone, revert: null };
  }

  #refused(tab: OpenRepository, entry: Travel['entry'], refused: { why: 'moved' | 'pushed' | 'changes'; message: string }): Travel {
    // The repository moved: the history no longer applies.
    if (refused.why === 'moved') clear(tab.steps);
    // A revert is offered for a commit, not for an amend, a reword or a reset.
    const revert = (refused.why === 'pushed' && entry.revert) || null;
    return { entry, refused: true, said: revert ? `${refused.message} To take it back, revert it.` : refused.message, revert };
  }
}
