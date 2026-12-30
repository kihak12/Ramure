// The account of a host on its server, which a kept password belongs to (guidelines, 9.15).
import { usualPort, type Host, type SecretRef } from './types.ts';

/** The password a host may have in the keyring: that of FTPS is apart from that of plain FTP, and from
 *  that of SSH. `defaultUser`: the user of a host that gives none. */
export function passwordOf(host: Host, defaultUser: string): SecretRef {
  if (host.protocol === 'ftp') {
    const port = host.port || usualPort('ftp', host.encryption);
    return { kind: 'ftpPassword', user: host.user, host: host.hostname, port, tls: host.encryption !== 'none' };
  }
  return { kind: 'password', user: host.user || defaultUser, host: host.hostname, port: host.port || 22 };
}

/** Whether no other host of the book uses the account of `host`: its password goes with it. */
export function lastOfAccount(host: Host, hosts: Host[], defaultUser: string): boolean {
  const account = (of: Host) => JSON.stringify(passwordOf(of, defaultUser));
  return !hosts.some((other) => other.id !== host.id && account(other) === account(host));
}
