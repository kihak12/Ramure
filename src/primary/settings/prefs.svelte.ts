// Ramure's settings, shared by every open repository. They are changed on the settings page
// (src/primary/settings/) and kept at once.

import type { Module } from '../app/modules.svelte';

const STORAGE_KEY = 'ramure.settings';

export type PullMode = 'ff-only' | 'rebase' | 'merge';
/** `ribbon`: author dots and colored ribbons. `classic`: points and curves, more compact. */
export type GraphStyle = 'ribbon' | 'classic';
export type DiffMode = 'unified' | 'split';
/** The changed files of the Git module, as a list or as a tree (guidelines, 9.6). */
export type ChangesView = 'list' | 'tree';
/** `system`: light or dark, as the system says. */
export type ThemeChoice = 'system' | 'light' | 'dark';
/** Color theme (guidelines, section 2.5). */
export type Palette = 'slate' | 'ink' | 'undergrowth' | 'ember';
/** The order of a date, and the clock (guidelines, 9.18): see `src/primary/ui/dates.ts`. */
export type DateFormat = 'mdy' | 'dmy' | 'ymd' | 'text';
export type Clock = '24' | '12';
/** The style of the icons of the files (guidelines, 7 and 9.18): an outline, or filled. */
export type FileIcons = 'outline' | 'solid';
export const FILE_ICONS: readonly FileIcons[] = ['outline', 'solid'];
/** The colors of the terminals: those of the app, or dark whatever the app (guidelines, 9.15). */
export type TerminalColors = 'app' | 'dark';
/** The module shown when Ramure opens: the one shown last, or always the same (guidelines, 9.18). */
export type StartModule = 'last' | Module;
/** A file whose extension or name is `match` opens in `program` (guidelines, 9.18, "Files"). */
export interface OpenWith {
  match: string;
  program: string;
}
/** The names of the color themes before the interface moved to English (#147): a setting saved
 *  under one of them is read under its new name. */
const FORMER_PALETTES: Readonly<Record<string, Palette>> = { ardoise: 'slate', encre: 'ink', 'sous-bois': 'undergrowth', braise: 'ember' };

export interface Settings {
  /** Commits loaded; 0 for the whole history. */
  limit: number;
  /** Automatic fetch, in minutes; 0 to turn it off. */
  autoFetch: number;
  pullMode: PullMode;
  graphStyle: GraphStyle;
  /** Diff in one column, or old and new side by side. */
  diffMode: DiffMode;
  /** The changed files, unstaged, staged and of a commit, as a list or as a tree (guidelines, 9.6). */
  changesView: ChangesView;
  theme: ThemeChoice;
  palette: Palette;
  terminalColors: TerminalColors;
  /** A lost SSH connection opens again on its own (guidelines, section 9.15). */
  sshReconnect: boolean;
  /** The folder of session logs; empty for the default one (guidelines, 9.15, 9.18). */
  journalDir: string;
  /** Ramure asks GitHub at startup, then once a day, whether a newer version exists (guidelines, 9.23). */
  updateCheck: boolean;
  /** How every date of the application is written, and its time (guidelines, 9.18 and 12). */
  dateFormat: DateFormat;
  clock: Clock;
  fileIcons: FileIcons;
  /** The program of the text files, empty for that of the system; the exceptions, in their order
   *  (guidelines, 9.18 and 9.24). */
  textEditor: string;
  openWith: OpenWith[];
  /** The IDEs found that the tab row does not offer, by key; the programs added by hand; the one
   *  used last (guidelines, 9.7 and 9.18, "IDE"). */
  ideHidden: string[];
  ideAdded: Ide[];
  ideLast: string;
  /** The module shown when Ramure opens (guidelines, 9.18, "Startup"). */
  startModule: StartModule;
}

/** An IDE that can be opened (`src-tauri/src/domain/desktop/model/ide.rs`): `command` holds `{folder}`. */
export interface Ide {
  id: string;
  name: string;
  short: string;
  command: string[];
  path: string;
  /** Its own icon, read from the system, as a `data:` URL (guidelines, 7). */
  icon: string | null;
}

export const DEFAULTS: Readonly<Settings> = { limit: 10000, autoFetch: 5, pullMode: 'ff-only', graphStyle: 'ribbon', diffMode: 'unified', changesView: 'list', theme: 'system', palette: 'slate', terminalColors: 'app', sshReconnect: true, journalDir: '', updateCheck: true, dateFormat: 'mdy', clock: '24', fileIcons: 'outline', textEditor: '', openWith: [], ideHidden: [], ideAdded: [], ideLast: '', startModule: 'last' };

/** The values of "Module at startup", in the order of its list. */
export const START_MODULES: readonly StartModule[] = ['last', 'git', 'ssh', 'files', 'compare'];

/** Bounds of the automatic fetch, in minutes. */
export const AUTO_FETCH = { min: 0, max: 60 } as const;

function read(): Settings {
  try {
    const saved: Settings = { ...DEFAULTS, ...JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}') };
    saved.palette = FORMER_PALETTES[saved.palette] ?? saved.palette;
    if (!START_MODULES.includes(saved.startModule)) saved.startModule = DEFAULTS.startModule;
    if (!FILE_ICONS.includes(saved.fileIcons)) saved.fileIcons = DEFAULTS.fileIcons;
    return saved;
  } catch {
    return { ...DEFAULTS };
  }
}

export const prefs = $state<Settings>(read());

/** Saves one or more settings. */
export function savePrefs(next: Partial<Settings>) {
  Object.assign(prefs, next);
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    /* storage unavailable: the settings hold for this session */
  }
}
