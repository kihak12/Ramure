// The rewording of a commit, in the detail panel (guidelines, 9.25).

import { tick } from 'svelte';
import { ramure } from '../app/ports';
import { announcer } from '../ui/announce.svelte';
import { focusWithRing } from '../ui/focus';
import { toasts } from '../ui/toasts.svelte';
import { revealDetail } from './layout.svelte';
import type { Repo } from './repo.svelte';
import { rewordCheck, type RewordCheck } from '../../domain/git/model/history';
import type { CommitRow, Reworded } from '../../domain/git/model/types';

const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));
const plural = (n: number, word: string) => `${n.toLocaleString('en-US')} ${word}${n === 1 ? '' : 's'}`;

export class Rewording {
  /** The message being reworded in the detail panel (guidelines, 9.25), kept as a draft while
   *  another commit is looked at. `text` is null until the whole message is known. */
  draft = $state<{ sha: string; text: string | null; original: string } | null>(null);
  /** Where the focus goes back when the rewording ends: the row of the graph, or the button. */
  #from: HTMLElement | null = null;
  /** Counts the requests to reword: each one gives the keyboard to the field, a draft kept too. */
  asked = $state(0);
  /** The last request that the field has answered by taking the keyboard. */
  served = 0;
  /** Counts the requests to reword a commit that cannot be: its reason is brought forward. */
  refused = $state(0);

  #repo: Repo;

  constructor(repo: Repo) {
    this.#repo = repo;
  }

  /** A draft of a commit that is no longer there goes with it. */
  follow(commits: CommitRow[]) {
    if (this.draft && !commits.some((c) => c.sha === this.draft?.sha)) this.draft = null;
  }

  /** What rewording `commit` would do, or why it cannot be done: said before any click. */
  check(commit: CommitRow): RewordCheck {
    return rewordCheck(commit, this.#repo);
  }

  /** Opens the rewording of `commit`, the selected one by default, in the detail panel, which
   *  comes back if it was hidden. True if it opened. */
  start(of?: CommitRow) {
    if (of && of.sha !== this.#repo.current?.sha) {
      const index = this.#repo.commits.findIndex((c) => c.sha === of.sha);
      if (index < 0) return false;
      this.#repo.selected = index;
      this.#repo.reveal(index);
    }
    const commit = this.#repo.current;
    revealDetail();
    if (!commit || this.#repo.locked) return false;
    const refusal = this.check(commit).reason;
    if (refusal) {
      this.refused++;
      // Said each time, the detail panel shown or not (guidelines, 9.25 and 11).
      announcer.say(refusal);
      return false;
    }
    const from = document.activeElement;
    this.#from = from instanceof HTMLElement && from !== document.body ? from : null;
    // The draft of this commit, if one was left: it is taken up again.
    if (this.draft?.sha !== commit.sha) this.draft = { sha: commit.sha, text: null, original: '' };
    this.asked++;
    return true;
  }

  /** The focus goes back to where the rewording started. */
  #back() {
    const from = this.#from;
    this.#from = null;
    void tick().then(() => {
      // "Reword" gives way to the form while it is open: the button of the panel shown now takes
      // the focus back. Otherwise the graph does.
      const view = document.querySelector('section.view:not(.hidden)');
      const button = from?.classList.contains('reword-open') ? view?.querySelector<HTMLElement>('button.reword-open') : null;
      const graph = view?.querySelector<HTMLElement>('[aria-label="Commit history"]');
      focusWithRing(from?.isConnected ? from : (button ?? graph));
    });
  }

  /** "Cancel" or Escape: the draft is dropped, as in a dialog. */
  cancel() {
    this.draft = null;
    this.#back();
  }

  /** "Save message": the commit gets its new message, and stays selected under its new SHA. */
  async save() {
    const draft = this.draft;
    if (!this.#repo.result || this.#repo.busy || !draft || draft.text === null || !draft.text.trim()) return;
    this.#repo.busy = 'reword';
    let done: Reworded | null = null;
    try {
      done = await ramure.rewriting.reword(this.#repo, draft.sha, draft.text);
    } catch (e) {
      toasts.err('The commit could not be reworded', errorText(e));
    } finally {
      this.#repo.busy = '';
    }
    if (!done) {
      // A rebase that stopped leaves its banner: the history is read again.
      await this.#repo.reload();
      return;
    }
    this.draft = null;
    const detail = [`New SHA ${done.sha.slice(0, 7)}.`];
    if (done.replayed) detail.push(`${plural(done.replayed, 'later commit')} ${done.replayed === 1 ? 'was' : 'were'} replayed.`);
    if (done.pushed) detail.push('Force push to update the remote.');
    toasts.ok('Commit reworded', detail.join(' '));
    await this.#repo.reload();
    this.#repo.selectSha(done.sha);
    this.#back();
  }
}
