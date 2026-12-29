// The command that takes a shell of a host into a folder, typed as the first command of a terminal
// opened from a pane of the Files module (guidelines, 9.24, "Open terminal here").

/** A word for a POSIX shell, in single quotes: nothing in it is expanded. */
export function quoted(word: string): string {
  return `'${word.replaceAll("'", `'\\''`)}'`;
}

/**
 * `cd` to `path` on a host. The home folder, `~` or `~/…`, keeps its tilde unquoted, so that
 * the shell expands it.
 */
export function cdCommand(path: string): string {
  if (path === '~') return 'cd ~';
  if (path.startsWith('~/')) return `cd ~/${quoted(path.slice(2))}`;
  return `cd -- ${quoted(path)}`;
}

/** What a session types once its shell is ready: the `cd`, then the startup command of its host. */
export function firstCommands(cwd: string, startup: string): string | null {
  const lines = [cwd ? cdCommand(cwd) : '', startup.trim()].filter(Boolean);
  return lines.length ? lines.join('\n') : null;
}
