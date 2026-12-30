// What the panel shows of the selected commit: its whole message and its files.

import { tick } from 'svelte';
import { ramure } from '../app/ports';
import type { Repo } from './repo.svelte';
import type { CommitDetail } from '../../domain/git/model/types';

const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

export class SelectedDetail {
  data = $state.raw<CommitDetail | null>(null);
  /** The commit that `data` belongs to (`currentKey` when it was read). */
  of = $state('');
  error = $state('');
  /** The timings of its files: git, then the whole wait until they are shown (guidelines, 9.13). */
  perf = $state<{ git: number; shown: number } | null>(null);

  #repo: Repo;
  #timer = 0;

  constructor(repo: Repo) {
    this.#repo = repo;
  }

  /**
   * To call when the selection changes. The loading waits for a short pause, so as not to run
   * git for every row passed over from the keyboard.
   */
  load() {
    window.clearTimeout(this.#timer);
    this.#repo.diff.close();
    this.data = null;
    this.of = '';
    this.error = '';
    this.perf = null;
    const commit = this.#repo.current;
    if (!commit || commit.wip || !this.#repo.result) return;
    const key = this.#repo.currentKey;
    this.#timer = window.setTimeout(async () => {
      try {
        const start = performance.now();
        const reply = await ramure.repository.ask(this.#repo, (git) => git.commitDetail(commit.sha, commit.parents[0] ?? null), true);
        // Another commit was selected meanwhile: its files are the ones to show.
        if (key !== this.#repo.currentKey) return;
        this.data = reply.data;
        this.of = key;
        const git = reply.commands.reduce((sum, c) => sum + c.ms, 0);
        await tick();
        // Two frames later, the files are really on screen.
        requestAnimationFrame(() =>
          requestAnimationFrame(() => {
            if (key === this.#repo.currentKey) this.perf = { git, shown: performance.now() - start };
          }),
        );
      } catch (e) {
        if (key === this.#repo.currentKey) this.error = errorText(e);
      }
    }, 120);
  }
}
