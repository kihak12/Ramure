// Configurable keyboard shortcuts. Each shortcut triggers a command of the palette, named by its
// id; the user can replace it or remove it.

const STORAGE_KEY = 'ramure.keys';

/** Module where a shortcut acts; without a module, it acts everywhere (guidelines, section 11). */
export type Scope = 'git' | 'ssh' | 'files' | 'compare';

export interface Shortcut {
  /** Id of the command triggered (the same as in the palette). */
  id: string;
  title: string;
  group: string;
  /** Default shortcut, such as `Ctrl+Shift+F`; empty when there is none. */
  keys: string;
  scope?: Scope;
}

/** Two shortcuts get in each other's way if they can act in the same place. */
const overlap = (a: Shortcut, b: Shortcut) => !a.scope || !b.scope || a.scope === b.scope;

/**
 * Actions a shortcut can be given to, with their default shortcut. Each title says the same as
 * the palette command it triggers; a command whose title follows a state says both.
 */
export const SHORTCUTS: Shortcut[] = [
  { id: 'palette', group: 'General', title: 'Command palette', keys: 'Ctrl+K' },
  { id: 'view-git', group: 'General', title: 'Show repositories', keys: 'Ctrl+Shift+G' },
  { id: 'view-ssh', group: 'General', title: 'Show SSH terminal', keys: 'Ctrl+Shift+T' },
  { id: 'view-files', group: 'General', title: 'Show files', keys: 'Ctrl+Shift+L' },
  { id: 'view-compare', group: 'General', title: 'Show text comparison', keys: 'Ctrl+Shift+X' },
  { id: 'settings', group: 'General', title: 'Settings', keys: 'Ctrl+,' },
  { id: 'shortcuts', group: 'General', title: 'Keyboard shortcuts', keys: '' },
  { id: 'terminal-new', group: 'General', title: 'New local terminal', keys: 'Ctrl+Shift+N' },
  { id: 'toggle-sidebar', group: 'View', title: 'Show or hide branch list', keys: 'Ctrl+Shift+B', scope: 'git' },
  { id: 'toggle-detail', group: 'View', title: 'Show or hide detail panel', keys: 'Ctrl+Shift+E', scope: 'git' },
  { id: 'toggle-graph', group: 'View', title: 'Show or hide commit graph', keys: '', scope: 'git' },
  { id: 'toggle-sides', group: 'View', title: 'Show or hide side panels', keys: '', scope: 'git' },
  { id: 'toggle-terminal', group: 'View', title: 'Show or hide terminal', keys: 'Ctrl+Shift+J', scope: 'git' },
  { id: 'terminal-repo', group: 'View', title: 'New terminal in this repository', keys: '', scope: 'git' },
  { id: 'terminal-search', group: 'Terminal', title: 'Search the terminal', keys: 'Ctrl+Shift+F', scope: 'ssh' },
  { id: 'terminal-journal', group: 'Terminal', title: 'Record or stop terminal log', keys: '', scope: 'ssh' },
  { id: 'terminal-tunnels', group: 'Terminal', title: 'Show or hide tunnels', keys: '', scope: 'ssh' },
  { id: 'terminal-tab-next', group: 'Terminal', title: 'Next terminal tab', keys: 'Ctrl+PageDown', scope: 'ssh' },
  { id: 'terminal-tab-prev', group: 'Terminal', title: 'Previous terminal tab', keys: 'Ctrl+PageUp', scope: 'ssh' },
  { id: 'terminal-tab-close', group: 'Terminal', title: 'Close terminal tab', keys: 'Ctrl+Shift+W', scope: 'ssh' },
  { id: 'ssh-book', group: 'Terminal', title: 'Go to the host book', keys: 'Ctrl+Shift+H', scope: 'ssh' },
  { id: 'files-add-pane', group: 'Panes', title: 'Add pane', keys: '', scope: 'files' },
  { id: 'files-hidden', group: 'Panes', title: 'Show or hide hidden files', keys: '', scope: 'files' },
  { id: 'files-mkdir', group: 'Panes', title: 'New folder…', keys: '', scope: 'files' },
  { id: 'files-pane-next', group: 'Panes', title: 'Next pane', keys: 'Ctrl+Tab', scope: 'files' },
  { id: 'files-pane-prev', group: 'Panes', title: 'Previous pane', keys: 'Ctrl+Shift+Tab', scope: 'files' },
  { id: 'compare-format-both', group: 'Texts', title: 'Format both sides', keys: 'Alt+Shift+F', scope: 'compare' },
  { id: 'compare-copy-difference-right', group: 'Texts', title: 'Copy difference to the right', keys: 'Alt+ArrowRight', scope: 'compare' },
  { id: 'compare-copy-difference-left', group: 'Texts', title: 'Copy difference to the left', keys: 'Alt+ArrowLeft', scope: 'compare' },
  { id: 'compare-copy-all-right', group: 'Texts', title: 'Copy all differences to the right', keys: '', scope: 'compare' },
  { id: 'compare-copy-all-left', group: 'Texts', title: 'Copy all differences to the left', keys: '', scope: 'compare' },
  { id: 'compare-swap', group: 'Texts', title: 'Swap sides', keys: '', scope: 'compare' },
  { id: 'compare-whitespace', group: 'Texts', title: 'Ignore whitespace, or stop ignoring it', keys: '', scope: 'compare' },
  { id: 'compare-case', group: 'Texts', title: 'Ignore case, or stop ignoring it', keys: '', scope: 'compare' },
  // Named apart from those of the repositories, so that the settings do not show two "New tab".
  { id: 'compare-tab-new', group: 'Comparisons', title: 'New comparison', keys: 'Ctrl+T', scope: 'compare' },
  { id: 'compare-tab-close', group: 'Comparisons', title: 'Close comparison', keys: 'Ctrl+W', scope: 'compare' },
  { id: 'compare-tab-next', group: 'Comparisons', title: 'Next comparison', keys: 'Ctrl+Tab', scope: 'compare' },
  { id: 'compare-tab-prev', group: 'Comparisons', title: 'Previous comparison', keys: 'Ctrl+Shift+Tab', scope: 'compare' },
  { id: 'compare-tab-rename', group: 'Comparisons', title: 'Rename comparison', keys: '', scope: 'compare' },
  { id: 'compare-tab-reopen', group: 'Comparisons', title: 'Reopen closed comparison', keys: '', scope: 'compare' },
  { id: 'tab-new', group: 'Tabs', title: 'New tab', keys: 'Ctrl+T', scope: 'git' },
  { id: 'tab-close', group: 'Tabs', title: 'Close tab', keys: 'Ctrl+W', scope: 'git' },
  { id: 'tab-next', group: 'Tabs', title: 'Next tab', keys: 'Ctrl+Tab', scope: 'git' },
  { id: 'tab-prev', group: 'Tabs', title: 'Previous tab', keys: 'Ctrl+Shift+Tab', scope: 'git' },
  { id: 'open', group: 'Repository', title: 'Open repository…', keys: 'Ctrl+O', scope: 'git' },
  { id: 'clone', group: 'Repository', title: 'Clone repository…', keys: '', scope: 'git' },
  { id: 'init', group: 'Repository', title: 'Initialize repository…', keys: '', scope: 'git' },
  { id: 'reload', group: 'Repository', title: 'Reload repository', keys: 'F5', scope: 'git' },
  { id: 'open-ide', group: 'Repository', title: 'Open in the IDE', keys: 'Ctrl+Shift+O', scope: 'git' },
  { id: 'undo', group: 'Repository', title: 'Undo last action', keys: 'Ctrl+Z', scope: 'git' },
  { id: 'redo', group: 'Repository', title: 'Redo last action', keys: 'Ctrl+Shift+Z', scope: 'git' },
  { id: 'fetch', group: 'Sync', title: 'Fetch', keys: 'Ctrl+Shift+F', scope: 'git' },
  { id: 'pull', group: 'Sync', title: 'Pull', keys: 'Ctrl+Shift+D', scope: 'git' },
  { id: 'push', group: 'Sync', title: 'Push', keys: 'Ctrl+Shift+U', scope: 'git' },
  { id: 'push-force', group: 'Sync', title: 'Force push…', keys: '', scope: 'git' },
  { id: 'branch', group: 'Work in progress', title: 'Create branch…', keys: 'Ctrl+B', scope: 'git' },
  { id: 'wip', group: 'Work in progress', title: 'Show working changes', keys: 'Ctrl+Shift+M', scope: 'git' },
  { id: 'stage-all', group: 'Work in progress', title: 'Stage all', keys: 'Ctrl+Shift+A', scope: 'git' },
  { id: 'stash', group: 'Work in progress', title: 'Stash changes…', keys: 'Ctrl+Shift+S', scope: 'git' },
  { id: 'reword', group: 'Work in progress', title: 'Reword message', keys: '', scope: 'git' },
  { id: 'pop', group: 'Work in progress', title: 'Pop latest stash', keys: '', scope: 'git' },
  { id: 'op-continue', group: 'Work in progress', title: 'Continue operation in progress', keys: '', scope: 'git' },
  { id: 'conflict-window', group: 'Work in progress', title: 'Open conflict editor in a window, or return it', keys: 'Ctrl+Shift+W', scope: 'git' },
  { id: 'op-abort', group: 'Work in progress', title: 'Abort operation in progress…', keys: '', scope: 'git' },
];

const DEFAULTS = new Map(SHORTCUTS.map((s) => [s.id, s.keys]));

/** Text editing combinations: they cannot be given to an action. */
const RESERVED = new Set(['Ctrl+C', 'Ctrl+V', 'Ctrl+X', 'Ctrl+A', 'Ctrl+Z', 'Ctrl+Y', 'Ctrl+Shift+Z']);

/** Keys that act inside a list, an editor or a field of a module, where they are: given to an
 *  action, they would stop doing it there (guidelines, 9.18 and 11). No scope: every module. */
const LOCAL: { combo: string; scope?: Scope; does: string }[] = [
  { combo: 'F2', does: 'F2 renames in the lists.' },
  { combo: 'F5', scope: 'files', does: 'F5 refreshes a pane of the Files module.' },
  { combo: 'Alt+ArrowUp', scope: 'files', does: 'Alt + ↑ goes up a folder in the Files module.' },
  { combo: 'F7', scope: 'git', does: 'F7 goes to the previous conflict in the conflict editor.' },
  { combo: 'Shift+F7', scope: 'git', does: 'Shift + F7 is used by the conflict editor.' },
  { combo: 'F8', scope: 'git', does: 'F8 goes to the next conflict in the conflict editor.' },
  { combo: 'Shift+F8', scope: 'git', does: 'Shift + F8 is used by the conflict editor.' },
  { combo: 'Ctrl+S', scope: 'git', does: 'Ctrl + S saves in the conflict editor.' },
  { combo: 'F8', scope: 'compare', does: 'F8 goes to the next difference in the text comparator.' },
  { combo: 'Shift+F8', scope: 'compare', does: 'Shift + F8 goes to the previous difference in the text comparator.' },
  { combo: 'Ctrl+Enter', scope: 'git', does: 'Ctrl + Enter commits from the commit message.' },
];

/** Combination of a keyboard event, such as `Ctrl+Shift+F`; empty for a modifier key alone. */
export function comboOf(event: KeyboardEvent): string {
  let key = event.key;
  // With Shift, the X11 keysym of Tab is ISO_Left_Tab, which WebKitGTK may not name: the key is
  // known by its place.
  if (event.code === 'Tab') key = 'Tab';
  if (['Control', 'Shift', 'Alt', 'Meta', 'AltGraph', 'Dead', 'Unidentified'].includes(key)) return '';
  if (key === ' ') key = 'Space';
  if (key.length === 1) key = key.toUpperCase();
  const parts = [];
  if (event.ctrlKey) parts.push('Ctrl');
  if (event.altKey) parts.push('Alt');
  if (event.shiftKey) parts.push('Shift');
  parts.push(key);
  return parts.join('+');
}

/** The combinations that edit text, which Undo and Redo may still take (guidelines, 9.18, 9.28). */
const UNDO_KEYS: Record<string, string[]> = { undo: ['Ctrl+Z'], redo: ['Ctrl+Shift+Z', 'Ctrl+Y'] };

/** Why a combination cannot be a shortcut of `id`; empty when it can. */
export function refusal(combo: string, id = ''): string {
  if (RESERVED.has(combo) && !UNDO_KEYS[id]?.includes(combo)) return 'This combination is used to edit text.';
  const functionKey = /^(Ctrl\+|Alt\+|Shift\+)*F\d{1,2}$/.test(combo);
  if (!functionKey && !combo.includes('Ctrl+') && !combo.includes('Alt+')) {
    return 'A shortcut must include Ctrl or Alt, or be a function key.';
  }
  return '';
}

/** Readable form: `Ctrl+Shift+F` → `Ctrl + Shift + F`. A final `+` is the key itself: `Ctrl++` → `Ctrl + +`. */
/** A combination as the keyboard names it: `Ctrl+PageDown` reads "Ctrl + Page Down" (guidelines, 12). */
export const display = (combo: string) =>
  combo
    .split(/\+(?!$)/)
    .map((key) => ({ PageDown: 'Page Down', PageUp: 'Page Up', ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→' })[key] ?? key)
    .join(' + ');

/**
 * In a terminal, the Ctrl + letter combinations belong to the shell (Ctrl + K deletes the end of
 * the line, Ctrl + W the previous word). Only those a shell does not use go through: with Shift
 * or Alt, a function key, and Ctrl + Page Up / Page Down, the tabs of the terminals of the system.
 */
export const allowedInTerminal = (combo: string) => /Shift\+|Alt\+|(^|\+)F\d{1,2}$|^Ctrl\+Page(Up|Down)$/.test(combo);

function read(): Record<string, string> {
  try {
    return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}');
  } catch {
    return {};
  }
}

class Keys {
  /** Shortcuts changed by the user; an empty value removes the shortcut. */
  overrides = $state<Record<string, string>>(read());
  /** True while a new combination is being typed in the settings: no shortcut fires. */
  recording = $state(false);

  binding(id: string): string {
    return this.overrides[id] ?? DEFAULTS.get(id) ?? '';
  }

  isCustom(id: string): boolean {
    return id in this.overrides;
  }

  /** Command bound to a combination in the module `scope`, if there is one. */
  find(combo: string, scope: Scope): string | null {
    return SHORTCUTS.find((s) => this.binding(s.id) === combo && (!s.scope || s.scope === scope))?.id ?? null;
  }

  /** What `combo` already does inside the module of `id`, where it cannot be taken from; empty
   *  when it does nothing there. */
  local(id: string, combo: string): string {
    const own = SHORTCUTS.find((s) => s.id === id);
    const found = LOCAL.find((l) => l.combo === combo && (!own?.scope || !l.scope || l.scope === own.scope));
    return found?.does ?? '';
  }

  /** The action that would lose `combo` if it were given to `id`, if there is one. */
  rival(id: string, combo: string): Shortcut | null {
    const own = SHORTCUTS.find((s) => s.id === id);
    if (!own || !combo) return null;
    return SHORTCUTS.find((s) => s.id !== id && this.binding(s.id) === combo && overlap(own, s)) ?? null;
  }

  /** Gives `combo` to `id`. A combination has one role per module: it is taken from the action
   *  that had it wherever both act. */
  set(id: string, combo: string) {
    const next = { ...this.overrides };
    const own = SHORTCUTS.find((s) => s.id === id);
    if (combo && own) {
      for (const other of SHORTCUTS) {
        if (other.id !== id && this.binding(other.id) === combo && overlap(own, other)) next[other.id] = '';
      }
    }
    next[id] = combo;
    this.#save(next);
  }

  reset(id: string) {
    const next = { ...this.overrides };
    delete next[id];
    // The default shortcut coming back may have been given to another action in the meantime.
    const restored = DEFAULTS.get(id) ?? '';
    const own = SHORTCUTS.find((s) => s.id === id);
    if (restored && own) {
      for (const other of SHORTCUTS) {
        if (other.id !== id && (next[other.id] ?? DEFAULTS.get(other.id)) === restored && overlap(own, other)) next[other.id] = '';
      }
    }
    this.#save(next);
  }

  resetAll() {
    this.#save({});
  }

  /** Puts custom shortcuts back as they were, after a “Reset all” that was undone. */
  restore(overrides: Record<string, string>) {
    this.#save({ ...overrides });
  }

  #save(next: Record<string, string>) {
    // A value equal to the default is not a customization.
    for (const [id, combo] of Object.entries(next)) if (combo === DEFAULTS.get(id)) delete next[id];
    this.overrides = next;
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    } catch {
      /* storage unavailable: the shortcuts hold for this session */
    }
  }
}

export const keys = new Keys();
