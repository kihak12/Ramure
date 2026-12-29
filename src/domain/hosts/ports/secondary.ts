// What the interface needs from the host book, the keys and the secrets, which the core keeps. A
// call that fails rejects with a sentence for the user.
import type { ExportRow, Exported, Host, ImportPreview, ImportReport, ImportSource, Imported, KeyInfo, SecretRef } from '../model/types';

export interface HostsCore {
  list(): Promise<Host[]>;
  /** Adds the host, or changes the one with its id; answers with the host as it was saved. */
  save(host: Host): Promise<Host>;
  delete(id: string): Promise<void>;
  /** The user of this machine, proposed for a new host. */
  defaultUser(): Promise<string>;

  // --- Importing and exporting (guidelines, 9.15)

  /** Adds the hosts of `~/.ssh/config` that are not in the book. */
  importConfig(): Promise<ImportReport>;
  /** Reads a file of hosts, and says what it would add; `applyImport` then adds what is chosen. */
  previewImport(source: ImportSource, path: string): Promise<ImportPreview>;
  applyImport(chosen: number[], rememberPasswords: boolean): Promise<Imported>;
  /** Writes hosts in a file of Ramure; answers with how many. */
  exportFile(ids: string[], path: string): Promise<number>;
  /** What an export to `~/.ssh/config` would change; `null` for every host. */
  previewExport(ids: string[] | null): Promise<ExportRow[]>;
  exportConfig(ids: string[]): Promise<Exported>;
  undoExport(done: Exported): Promise<void>;

  // --- The keys

  keys(): Promise<KeyInfo[]>;
  generateKey(name: string, passphrase: string, comment: string): Promise<KeyInfo>;
  importKey(path: string): Promise<KeyInfo>;

  // --- The secrets, whose value never comes here, and the certificates trusted for good

  /** Whether the keyring of the system responds. */
  keyringAvailable(): Promise<boolean>;
  /** For each secret, in order: whether it is kept. */
  secretsHeld(secrets: SecretRef[]): Promise<boolean[]>;
  forgetSecret(secret: SecretRef): Promise<void>;
  certificateTrusted(host: string, port: number): Promise<boolean>;
  forgetCertificate(host: string, port: number): Promise<void>;
}
