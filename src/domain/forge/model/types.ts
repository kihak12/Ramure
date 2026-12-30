// The instances of a forge, such as GitLab, as the core writes them
// (src-tauri/src/domain/forge/model/connection.rs).
import type { Unverified } from '../../hosts/model/types';

/** An instance that is connected, and who is signed in there. */
export interface Instance {
  /** It names the instance: `https://example.com/gitlab`. */
  address: string;
  /** The name of the account: `ada`. */
  username: string;
  /** The name of the person: `Ada Lovelace`. */
  name: string;
  version: string;
}

/** `tokenKept`: false when its token was removed from the keyring, or when the keyring is locked. */
export type Connected = Instance & { tokenKept: boolean };

export interface ForgeParams {
  address: string;
  token: string;
  /** The fingerprint of a certificate the user trusted, on the question that asked. */
  acceptCertificate: string | null;
}

/** Why an instance could not be connected, by what it is about. */
export type ForgeError =
  | { kind: 'address'; message: string }
  | { kind: 'token'; message: string }
  | ({ kind: 'certificate' } & Unverified)
  | { kind: 'canceled' }
  | { kind: 'other'; message: string };
