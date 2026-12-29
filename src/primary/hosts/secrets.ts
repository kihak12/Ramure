// The system keyring, as the interface sees it: whether it responds, what it keeps, and
// forgetting. The value of a secret never goes through here: the core reads it when it
// authenticates (guidelines, section 9.15).

import { ports } from '../app/ports';
import type { SecretRef } from '../../domain/hosts/model/types';

/** Does the keyring respond? Without it, keeping a secret is not offered, and the interface says so. */
export const keyringAvailable = () => ports.hosts.keyringAvailable().catch(() => false);

/** For each secret, in order: true if it is kept. */
export const secretsHeld = (secrets: SecretRef[]) =>
  secrets.length ? ports.hosts.secretsHeld(secrets).catch(() => secrets.map(() => false)) : Promise.resolve([]);

export const forgetSecret = (secret: SecretRef) => ports.hosts.forgetSecret(secret);

/** What is said when the keyring does not respond, for a password or a passphrase. */
export const NO_KEYRING = {
  password: 'The system keyring does not respond: this password will be asked for every time you connect.',
  passphrase: 'The system keyring does not respond: this passphrase will be asked for every time you connect.',
} as const;
