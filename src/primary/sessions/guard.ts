// Before closing a tab: is a program running in its local terminal, or a connection open through its
// tunnels? Closing it stops the shell, and with it a development server or a long build (guidelines,
// sections 9.15 and 9.20). Are choices not saved in the conflict editor of the repository (9.26)?
// Quitting and restarting ask in app/leaving.ts.

import { ramure } from '../app/ports';
import { choicesLost, LOST } from '../app/leaving';
import { dialogs } from '../ui/dialogs.svelte';
import { connectionsCut } from '../../domain/sessions/model/tunnels';
import type { Session } from './ssh.svelte';

/**
 * Ending an SSH session, by its tab (`close`) or "Disconnect": ask when its tunnels carry open
 * connections, which a program may be using out of sight (guidelines, 9.15, "Tunnels").
 */
export async function mayEndSession(session: Session, connections: number, how: 'close' | 'disconnect'): Promise<boolean> {
  if (!connections) return true;
  const close = how === 'close';
  return dialogs.confirm({
    title: close ? `Close ${session.title}?` : `Disconnect from ${session.title}?`,
    body: connectionsCut(connections, 'this session'),
    confirmLabel: close ? 'Close tab' : 'Disconnect',
    danger: true,
  });
}

/** The cross of a tab of the SSH module: a local terminal asks for its program, a session for the
 *  connections of its tunnels. */
export function mayCloseTab(session: Session, connections: number): Promise<boolean> {
  return session.kind === 'local' ? mayCloseTerminal(session) : mayEndSession(session, connections, 'close');
}

/** Closing the tab of a local terminal: ask only when a program is known to run in it. Without a way
 *  to know, it closes: the user is looking at it. */
export async function mayCloseTerminal(session: Session): Promise<boolean> {
  const { programs } = await ramure.terminals.running([session]);
  if (!programs) return true;
  return dialogs.confirm({
    title: 'Close this terminal?',
    body: `A program is running in this terminal. It will be stopped ${LOST}.`,
    confirmLabel: 'Close terminal',
    danger: true,
  });
}

/** The line of the terminals of a repository; empty when none would lose anything. */
async function repoTerminalsStopped(sessions: Session[]): Promise<string> {
  const { programs, unknown } = await ramure.terminals.running(sessions);
  if (programs) {
    return programs === 1
      ? `A program is running in the terminal of this repository. It will be stopped ${LOST}.`
      : `Programs are running in ${programs} terminals of this repository. They will be stopped and their output lost.`;
  }
  if (!unknown) return '';
  return unknown === 1
    ? `A terminal is open in this repository. Whatever runs in it will be stopped ${LOST}.`
    : `${unknown} terminals are open in this repository. Whatever runs in them will be stopped and its output lost.`;
}

/**
 * Closing the tab of a repository stops its terminals, which are not always in view. Ask when a
 * program runs in them, and also when there is no way to know and a shell is open. `editors`: the
 * files whose choices are not saved in its conflict editor, lost with the tab (guidelines, 9.26).
 */
export async function mayCloseRepo(name: string, sessions: Session[], editors: string[]): Promise<boolean> {
  const lines = [await repoTerminalsStopped(sessions), choicesLost(editors)].filter(Boolean);
  if (!lines.length) return true;
  return dialogs.confirm({
    title: `Close repository ${name}?`,
    body: lines.join('\n'),
    confirmLabel: 'Close repository',
    danger: true,
  });
}
