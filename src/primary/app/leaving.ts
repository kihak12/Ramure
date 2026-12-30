// Before Ramure ends, with its window or to install an update: what would stop, said once for all the
// modules (guidelines, 9.15 and 9.23). None of them is known here: App.svelte says what they have under
// way.

import { ramure } from './ports';
import { dialogs } from '../ui/dialogs.svelte';
import type { OpenSession } from '../../domain/sessions/model/session';
import { connectionsCut, type Carrying } from '../../domain/sessions/model/tunnels';

/** What is under way in the modules, and would stop with Ramure. */
export interface UnderWay {
  /** Every terminal: those of the SSH module, and those of the repositories. */
  terminals: Pick<OpenSession, 'kind' | 'localId'>[];
  /** The SSH sessions that are not over, and the tunnels that run with them. */
  remote: number;
  tunnels: number;
  /** The sessions whose tunnels carry open connections. */
  carrying: Carrying[];
  /** The transfers of the Files module that run. */
  transfers: number;
  /** One line for each file opened in another program whose changes were not sent (9.24). */
  unsent: string[];
  /** The files whose choices are not saved in the conflict editor, in its window or in the main one
   *  (9.26). */
  editors: string[];
  repos: OpenRepo[];
}

/** What a restart would close in one repository tab. */
export interface OpenRepo {
  name: string;
  /** A commit message is typed and not committed. */
  message: boolean;
  /** Git is working: a fetch, a commit, a rebase. */
  busy: boolean;
}

export const LOST = 'and its output lost';

/** The line of the local terminals; empty when none would lose anything. Without a way to know what runs
 *  in a shell, the line says that it is open. */
async function terminalsStopped(terminals: UnderWay['terminals']): Promise<string> {
  const { programs, unknown } = await ramure.terminals.running(terminals);
  if (programs) {
    return programs === 1
      ? `A program is running in a terminal. It will be stopped ${LOST}.`
      : `Programs are running in ${programs} terminals. They will be stopped and their output lost.`;
  }
  if (!unknown) return '';
  return unknown === 1
    ? `A terminal is open. Whatever runs in it will be stopped ${LOST}.`
    : `${unknown} terminals are open. Whatever runs in them will be stopped and its output lost.`;
}

/** The line of "Quit Ramure?" and of the restart, once for all the sessions whose tunnels carry
 *  connections; empty when none does. */
function carriedCut(carrying: Carrying[]): string {
  const connections = carrying.reduce((n, c) => n + c.connections, 0);
  if (!connections) return '';
  return connectionsCut(connections, carrying.length === 1 ? carrying[0].title : `${carrying.length} SSH sessions`);
}

/** The line of the transfers; empty when none runs. */
function transfersStopped(n: number): string {
  if (!n) return '';
  return n === 1
    ? 'A transfer is running. It will be stopped; the files already copied stay.'
    : `${n} transfers are running. They will be stopped; the files already copied stay.`;
}

/** The line of the choices not saved in the conflict editor, whose own window closes with the main one
 *  (guidelines, 9.26, "Choices not saved"); empty when there are none. */
export function choicesLost(editors: string[]): string {
  return editors.length ? `The choices not saved in the conflict editor will be lost for good: ${editors.join(', ')}.` : '';
}

/** Closing the window: asks when something would stop. */
export async function mayQuit({ terminals, carrying, transfers, editors, unsent }: UnderWay): Promise<boolean> {
  const lines = [
    await terminalsStopped(terminals),
    carriedCut(carrying),
    transfersStopped(transfers),
    choicesLost(editors),
    // The changes not sent of the files opened elsewhere stay in their copies (guidelines, 9.24).
    ...unsent,
  ].filter(Boolean);
  if (!lines.length) return true;
  // One line per thing that stops or stays (9.10, 9.15).
  return dialogs.confirm({ title: 'Quit Ramure?', body: lines.join('\n'), confirmLabel: 'Quit', danger: true });
}

/**
 * What installing an update would lose, one line each (guidelines, 9.23): the restart closes SSH
 * sessions and their tunnels, with the connections they carry, local terminals, the conflict
 * editor, and what a repository tab does not keep.
 */
async function restartLosses({ terminals, remote, tunnels, carrying, transfers, editors, unsent, repos }: UnderWay): Promise<string[]> {
  const sessions = remote === 1 ? '1 SSH session will be closed' : `${remote} SSH sessions will be closed`;
  const withThem = tunnels ? `, and ${tunnels} tunnel${tunnels === 1 ? '' : 's'} with ${remote === 1 ? 'it' : 'them'}` : '';
  return [
    remote ? `${sessions}${withThem}.` : '',
    // With the words of "Quit Ramure?" (9.15, "Tunnels").
    carriedCut(carrying),
    await terminalsStopped(terminals),
    transfersStopped(transfers),
    choicesLost(editors),
    ...unsent,
    ...repos.flatMap((repo) => [
      repo.busy ? `Git is working in ${repo.name}. Restarting now would stop it.` : '',
      repo.message ? `The commit message in ${repo.name} will be lost.` : '',
    ]),
  ].filter(Boolean);
}

/** "Restart and install…": always asks, and says what the restart would lose. */
export async function mayRestart(version: string, installer: string | null, underWay: UnderWay): Promise<boolean> {
  const losses = await restartLosses(underWay);
  const system =
    installer === 'deb' ? 'Ubuntu will ask for your administrator password.' : installer === 'nsis' ? 'The installer opens, then Ramure starts again.' : '';
  return dialogs.confirm({
    title: `Restart and install ${version}?`,
    body: 'Ramure closes, installs the update and opens again. Your repository tabs come back.',
    warning: losses.join('\n') || undefined,
    note: system || undefined,
    confirmLabel: 'Restart and install',
    danger: losses.length > 0,
  });
}
