// Connecting a pane to its host: what is sent, why it cannot be, and what the pane asks when the
// server refuses (guidelines, 9.24).
import type { Host } from '../../hosts/model/types';
import { isFtp, usualPort } from '../../hosts/model/types.ts';
import { explain } from '../../sessions/model/reasons.ts';
import type { Auth, SshError } from '../../sessions/model/types';
import type { Attempt, Phase } from './pane';
import type { FtpError, FtpParams, SftpParams } from './types';

/** Why a host cannot be connected to, before anything is tried; empty when it can. */
export function whyNotConnect(host: Host | null, defaultUser: string): string {
  if (!host) return 'This host is no longer in the book. Choose another location.';
  const noUser = 'This host has no user: edit the host to add one.';
  if (isFtp(host)) return host.auth === 'anonymous' || host.user.trim() ? '' : noUser;
  if (host.proxyJump) return 'This host goes through a bastion (ProxyJump). Connecting through a bastion is not supported yet.';
  return host.user || defaultUser ? '' : noUser;
}

export function sftpParams(host: Host, defaultUser: string, attempt: Attempt): SftpParams {
  const keyPath = attempt.keyPath ?? (host.auth === 'keyFile' ? host.keyPath : '');
  const auth: Auth =
    host.auth === 'password'
      ? { kind: 'password', password: attempt.password ?? null }
      : keyPath
        ? { kind: 'keyFile', path: keyPath, passphrase: attempt.passphrase ?? null }
        : { kind: 'auto' };
  return {
    host: host.hostname,
    port: host.port || 22,
    user: host.user || defaultUser,
    auth,
    acceptFingerprint: attempt.accept ?? null,
    rememberHost: attempt.remember ?? false,
    rememberSecret: attempt.keep ?? false,
  };
}

export const ftpParams = (host: Host, attempt: Attempt): FtpParams => ({
  host: host.hostname,
  port: host.port || usualPort('ftp', host.encryption),
  security: host.encryption,
  user: host.user,
  anonymous: host.auth === 'anonymous',
  password: attempt.password ?? null,
  acceptCertificate: attempt.accept ?? null,
  rememberCertificate: attempt.remember ?? false,
  rememberSecret: attempt.keep ?? false,
});

/** What the pane shows after a refusal, and the typed secret that did not work: it is asked again. */
export interface Refused {
  phase: Phase;
  forget?: 'password' | 'passphrase';
}

const other = (e: unknown) => ({ kind: 'other' as const, message: String(e) });
const isError = (e: unknown) => !!e && typeof e === 'object' && 'kind' in e;
const FORGOTTEN = 'The server refused the remembered password. It has been forgotten.';

export function sshRefused(e: unknown, host: Host): Refused {
  const problem: SshError = isError(e) ? (e as SshError) : other(e);
  switch (problem.kind) {
    case 'hostKeyUnknown':
      return { phase: { step: 'hostKey', fingerprint: problem.fingerprint, algorithm: problem.algorithm } };
    case 'hostKeyChanged':
      return { phase: { step: 'hostKeyChanged', fingerprint: problem.fingerprint, line: problem.line } };
    case 'needPassphrase': {
      const error =
        problem.refused === 'typed'
          ? 'This passphrase does not unlock the key.'
          : problem.refused === 'retained'
            ? 'The remembered passphrase no longer unlocks the key. It has been forgotten.'
            : '';
      return { phase: { step: 'passphrase', path: problem.path, error }, forget: 'passphrase' };
    }
    case 'needPassword':
      return { phase: { step: 'password', error: problem.refused ? FORGOTTEN : '' }, forget: 'password' };
    case 'auth':
      if (host.auth === 'password') return { phase: { step: 'password', error: problem.message }, forget: 'password' };
      return { phase: { step: 'failed', message: problem.message } };
    default:
      return { phase: { step: 'failed', message: explain(problem.message) } };
  }
}

export function ftpRefused(e: unknown, host: Host): Refused {
  const problem: FtpError = isError(e) ? (e as FtpError) : other(e);
  if (problem.kind === 'certificate') {
    const { kind: _, ...cert } = problem;
    return { phase: { step: 'certificate', cert, changed: !!cert.previous } };
  }
  if (problem.kind === 'needPassword') return { phase: { step: 'password', error: problem.refused ? FORGOTTEN : '' }, forget: 'password' };
  if (problem.kind === 'auth' && host.auth !== 'anonymous') return { phase: { step: 'password', error: problem.message }, forget: 'password' };
  // An anonymous sign-in refused has no password to ask for: it fails, and says why.
  return { phase: { step: 'failed', message: problem.message } };
}
