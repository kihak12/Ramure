// What the user can choose, the values by default, and how what an older version kept is read
// (guidelines, 9.18). Many of these choices are about what another context does: its own words are
// taken from there.
import type { Ide } from '../../desktop/model/types';
import type { OpenWith } from '../../files/model/opening';
import type { PullMode } from '../../git/model/types';

/** The modules of the application, in the order of the rail. */
export const MODULES = ['git', 'ssh', 'files', 'compare'] as const;
export type Module = (typeof MODULES)[number];

/** `ribbon`: author dots and colored ribbons. `classic`: points and curves, more compact. */
export type GraphStyle = 'ribbon' | 'classic';
export type DiffMode = 'unified' | 'split';
/** The changed files of the Git module, as a list or as a tree (guidelines, 9.6). */
export type ChangesView = 'list' | 'tree';
/** `system`: light or dark, as the system says. */
export type ThemeChoice = 'system' | 'light' | 'dark';
/** Color theme (guidelines, section 2.5). */
export type Palette = 'slate' | 'ink' | 'undergrowth' | 'ember';
/** The order of a date, and the clock (guidelines, 9.18). */
export type DateFormat = 'mdy' | 'dmy' | 'ymd' | 'text';
export type Clock = '24' | '12';
/** The style of the icons of the files (guidelines, 7 and 9.18): an outline, or filled. */
export type FileIcons = 'outline' | 'solid';
/** The colors of the terminals: those of the app, or dark whatever the app (guidelines, 9.15). */
export type TerminalColors = 'app' | 'dark';
/** The module shown when Ramure opens: the one shown last, or always the same (guidelines, 9.18). */
export type StartModule = 'last' | Module;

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

export const DEFAULTS: Readonly<Settings> = { limit: 10000, autoFetch: 5, pullMode: 'ff-only', graphStyle: 'ribbon', diffMode: 'unified', changesView: 'list', theme: 'system', palette: 'slate', terminalColors: 'app', sshReconnect: true, journalDir: '', updateCheck: true, dateFormat: 'mdy', clock: '24', fileIcons: 'outline', textEditor: '', openWith: [], ideHidden: [], ideAdded: [], ideLast: '', startModule: 'last' };

/** The values of "Module at startup", in the order of its list. */
export const START_MODULES: readonly StartModule[] = ['last', ...MODULES];

const FILE_ICONS: readonly FileIcons[] = ['outline', 'solid'];

/** Bounds of the automatic fetch, in minutes. */
export const AUTO_FETCH = { min: 0, max: 60 } as const;

/** The names of the color themes before the interface moved to English (#147): a setting saved
 *  under one of them is read under its new name. */
const FORMER_PALETTES: Readonly<Record<string, Palette>> = { ardoise: 'slate', encre: 'ink', 'sous-bois': 'undergrowth', braise: 'ember' };

/** The settings, from what any version of Ramure kept; `null` when it kept nothing. */
export function settingsFrom(kept: unknown): Settings {
  const settings: Settings = { ...DEFAULTS, ...(kept as Partial<Settings> | null) };
  settings.palette = FORMER_PALETTES[settings.palette] ?? settings.palette;
  if (!START_MODULES.includes(settings.startModule)) settings.startModule = DEFAULTS.startModule;
  if (!FILE_ICONS.includes(settings.fileIcons)) settings.fileIcons = DEFAULTS.fileIcons;
  return settings;
}

/** The module to show at launch: the one chosen in the settings, else `last`, the one kept as shown
 *  last. */
export function moduleAtLaunch({ startModule }: Pick<Settings, 'startModule'>, last: unknown): Module {
  if (startModule !== 'last') return startModule;
  return MODULES.find((module) => module === last) ?? 'git';
}
