// The words that say what deleting a branch would lose, shared by the clean-up and the delete of
// a single branch (guidelines, 9.30).

import type { Audited } from '../../domain/git/model/types';

/** How long an undo can bring a deleted branch back (9.28). */
export const UNDO_UNTIL = 'until you close the repository, pull, merge or rebase.';

/** "2 commits are found nowhere else, the last “Export to CSV”." */
export function lostText(b: Audited): string {
  return b.lost === 1 ? `1 commit is found nowhere else: “${b.lastLost}”.` : `${b.lost} commits are found nowhere else, the last “${b.lastLost}”.`;
}

/** What tells a branch whose work is in main: all its commits, or its changes only. */
export function landedText(b: Audited, main: string): string {
  return b.merged ? `All its commits are in ${main}.` : `Its changes are in ${main}, though its commits are not.`;
}

/** The text of a branch not in main whose commits are all held elsewhere. */
export const heldText = (main: string) => `Not in ${main}, but its commits are on other branches or on the remote.`;
