// Connects a pane to its host, by SFTP or by FTP, and shows the folder it opens on.
import { isFtp } from '../../hosts/model/types.ts';
import { ftpParams, ftpRefused, sftpParams, sshRefused, whyNotConnect } from '../model/connecting.ts';
import type { Explorer } from '../model/explorer';
import { lose, type Attempt, type Pane } from '../model/pane.ts';
import type { SftpOpened } from '../model/types';
import type { Connected, ConnectToHost } from '../ports/primary';
import type { FilesCore } from '../ports/secondary';
import { Folders } from './folders.ts';

export class Connections implements ConnectToHost {
  #files: FilesCore;
  #folders: Folders;

  constructor(files: FilesCore) {
    this.#files = files;
    this.#folders = new Folders(files);
  }

  follow(explorer: Explorer) {
    void this.#files.onClosed((id) => {
      const pane = explorer.panes.find((p) => p.remoteId === id);
      if (pane) lose(pane);
    });
  }

  async connect(explorer: Explorer, pane: Pane, next: Attempt = {}): Promise<Connected | null> {
    const host = explorer.host(pane);
    const why = whyNotConnect(host, explorer.defaultUser);
    if (!host || why) {
      pane.phase = { step: 'failed', message: why };
      return null;
    }
    const ftp = isFtp(host);
    pane.attempt = { ...pane.attempt, ...next };
    pane.phase = { step: 'connecting' };
    this.disconnect(pane);
    const asked = pane.seq;
    let opened: SftpOpened;
    try {
      opened = await (ftp ? this.#files.connectFtp(ftpParams(host, pane.attempt)) : this.#files.connectSftp(sftpParams(host, explorer.defaultUser, pane.attempt)));
    } catch (e) {
      if (pane.seq !== asked) return null;
      const { phase, forget } = (ftp ? ftpRefused : sshRefused)(e, host);
      if (forget) pane.attempt[forget] = undefined;
      pane.phase = phase;
      return null;
    }
    // The pane was given another location meanwhile: this connection has no place.
    if (pane.seq !== asked || pane.location?.kind !== 'host') {
      void this.#files.disconnect(opened.id).catch(() => {});
      return null;
    }
    pane.remoteId = opened.id;
    pane.phase = { step: 'ready' };
    // Secrets do not outlive the opening of the connection.
    pane.attempt = {};
    return { opened, folderRefused: await this.#enter(explorer, pane, opened.home, (host.defaultFolder ?? '').trim()) };
  }

  /** A pane that has no folder yet, the host just chosen, opens on its default folder; a pane restored
   *  at launch or connected again keeps the folder it shows (guidelines, 9.24). */
  async #enter(explorer: Explorer, pane: Pane, home: string, folder: string) {
    if (pane.path) await this.#folders.list(explorer, pane, pane.path, { fallback: home });
    else if (!folder) await this.#folders.list(explorer, pane, home);
    else {
      const refused = await this.#folders.list(explorer, pane, folder, { keep: true });
      if (refused !== null) await this.#folders.list(explorer, pane, home);
      return refused;
    }
    return null;
  }

  disconnect(pane: Pane) {
    if (pane.remoteId !== null) void this.#files.disconnect(pane.remoteId).catch(() => {});
    pane.remoteId = null;
  }
}
