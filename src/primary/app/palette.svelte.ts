// Command palette: one search over the actions available (Ctrl + K). How it finds and orders
// them is in `rank.ts`.
import type { IconName } from '../ui/Icon.svelte';

export interface Command {
  id: string;
  title: string;
  /** Group the command is listed under: “Actions”, “Branches”… */
  group: string;
  icon?: IconName;
  /** Detail shown on the right: keyboard shortcut, path, state; for a command that cannot run,
   *  why, as a lower-case fragment ("no remote branch"). */
  hint?: string;
  /** The hint in full, in its tooltip, when it is cut or a fragment of a longer reason. */
  detail?: string;
  /** Keyboard shortcut bound to the command, already formatted (`Ctrl + Shift + F`). */
  shortcut?: string;
  /** Extra words for the search (other words for an action, for instance). */
  keywords?: string;
  disabled?: boolean;
  run: () => void;
  /** What the shortcut does, when it does more than the palette (the terminal of a repository). */
  key?: () => void;
  /** What the shortcut of a disabled command says of why it cannot run, when it says it
   *  (guidelines, 9.29: eight comparisons are open). */
  refused?: () => void;
}

class Palette {
  commands = $state.raw<Command[] | null>(null);

  /** Opens the palette on the list of commands of the moment. */
  show(commands: Command[]) {
    this.commands = commands;
  }

  hide() {
    this.commands = null;
  }
}

export const palette = new Palette();
