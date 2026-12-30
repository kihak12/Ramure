// What runs in the terminals of this machine: closing them stops it, a development server or a long
// build (guidelines, 9.15 and 9.20).
import type { OpenSession } from '../model/session';
import type { RunLocalTerminals } from '../ports/primary';
import type { SessionsCore } from '../ports/secondary';

export class LocalTerminals implements RunLocalTerminals {
  #sessions: SessionsCore;

  constructor(sessions: SessionsCore) {
    this.#sessions = sessions;
  }

  async running(sessions: Pick<OpenSession, 'kind' | 'localId'>[]) {
    const open = sessions.flatMap((s) => (s.kind === 'local' && s.localId !== undefined ? [s.localId] : []));
    if (!open.length) return { programs: 0, unknown: 0 };
    try {
      const busy = await this.#sessions.busy(open);
      return { programs: busy.filter((b) => b === true).length, unknown: busy.filter((b) => b === null).length };
    } catch {
      // The core does not answer: there is no way to know, as on Windows.
      return { programs: 0, unknown: open.length };
    }
  }
}
