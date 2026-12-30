// The commands of the core for git (src-tauri/src/primary/tauri/git.rs).
import { Channel, invoke } from '@tauri-apps/api/core';
import type { GitCore, Repository } from '../../domain/git/ports/secondary';

const at = (repo: string): Repository => ({
  log: (limit) => invoke('git_log', { repo, limit }),
  status: () => invoke('git_status', { repo }),
  refs: () => invoke('git_refs', { repo }),
  lastFetch: () => invoke('git_last_fetch', { repo }),
  commitDetail: (sha, parent) => invoke('git_commit_detail', { repo, sha, parent }),
  fileDiff: ({ path, oldPath, kind }, staged) => invoke('git_diff_file', { repo, path, oldPath, staged, untracked: kind === 'untracked' }),
  commitDiff: (sha, parent, { path, oldPath }) => invoke('git_diff_commit', { repo, sha, parent, path, oldPath }),
  stashDiff: (index) => invoke('git_stash_show', { repo, index }),
  headMessage: () => invoke('git_head_message', { repo }),

  stage: (paths) => invoke('git_stage', { repo, paths }),
  unstage: (paths) => invoke('git_unstage', { repo, paths }),
  applyLines: (diff, lines, staged) => invoke('git_apply_lines', { repo, diff, lines, staged }),
  discard: (tracked, untracked) => invoke('git_discard', { repo, tracked, untracked }),
  commit: (message, amend) => invoke('git_commit', { repo, message, amend }),

  conflict: (path) => invoke('git_conflict_read', { repo, path }),
  writeConflict: (path, content, versions) => invoke('git_conflict_write', { repo, path, content, versions }),
  resolve: (path, side) => invoke('git_resolve', { repo, path, side }),

  sync: (action, pullMode) => invoke('git_sync', { repo, action, pullMode }),
  refOp: (op) => invoke('git_ref_op', { repo, op }),
  remoteRelation: (remote) => invoke('git_remote_relation', { repo, remote }),
  switchBlockers: (name, remote) => invoke('git_switch_blockers', { repo, name, remote }),
  history: (op) => invoke('git_history', { repo, op }),
  operate: (action) => invoke('git_operate', { repo, action }),
  auditBranches: (only) => invoke('git_branches_audit', { repo, only }),
  deleteBranches: (branches) => invoke('git_branches_delete', { repo, branches }),

  rebasePlan: (sha) => invoke('git_rebase_plan', { repo, sha }),
  rebaseInteractive: (base, todo) => invoke('git_rebase_interactive', { repo, base, todo }),
  reword: (sha, message) => invoke('git_reword', { repo, sha, message }),

  mark: ({ index, snapshot, name }) => invoke('git_undo_mark', { repo, index, snapshot, name }),
  snapshot: (tracked, untracked) => invoke('git_undo_files', { repo, tracked, untracked }),
  undo: (step, redo) => invoke('git_undo', { repo, step, redo }),
});

export const git: GitCore = {
  at,
  init: (path) => invoke('git_init', { path }),
  clone: (url, dest, onprogress) => invoke('git_clone', { url, dest, onProgress: new Channel(onprogress) }),
  cancelClone: () => invoke('git_clone_cancel'),
};
