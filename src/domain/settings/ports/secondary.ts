// Where the interface keeps what it finds again at the next launch.

/** What is kept, by name. */
export type Kept =
  | 'settings'
  | 'keys'
  /** The module shown last. */
  | 'module'
  /** The panes of the Files module. */
  | 'files'
  /** The repository tabs, and the repositories opened lately. */
  | 'tabs'
  | 'recents'
  /** The sections folded in the sidebar of a repository, and the size of its cards. */
  | 'sidebar'
  | 'layout'
  /** The folder the last repository was cloned into. */
  | 'cloneDir'
  /** The repository of the time when Ramure opened only one: read, no longer written. */
  | 'repo';

export interface SettingsStorage {
  /** What was kept under this name; `null` when nothing was, or when it cannot be read. It was
   *  written by any version of Ramure: who reads it checks it. */
  read(name: Kept): unknown;
  /** Keeps a value for the next launch. Where nothing can be kept, nothing is said: the value holds
   *  until Ramure closes. */
  write(name: Kept, value: unknown): void;
}
