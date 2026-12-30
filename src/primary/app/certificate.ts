// Why a certificate is not trusted, in words: the form of a host, the Files module and the settings of
// GitLab all say it.

import type { Unverified } from '../../domain/hosts/model/types';
import { date } from '../ui/dates';

/** Why a certificate could not be verified, in one sentence (guidelines, 9.24). */
export function certificateReason(c: Unverified, host: string): string {
  switch (c.reason) {
    case 'selfSigned':
      return 'It is self-signed.';
    case 'otherName':
      return `It is issued for ${c.names.length ? c.names.join(', ') : 'another name'}, not for ${host}.`;
    case 'expired':
      return c.validUntil ? `It expired on ${date(c.validUntil * 1000)}.` : 'It has expired.';
    case 'notYetValid':
      return c.validFrom ? `It is valid only from ${date(c.validFrom * 1000)}.` : 'It is not valid yet.';
    case 'unknownIssuer':
      return c.issuedBy ? `It is issued by ${c.issuedBy}, an authority this machine does not trust.` : 'It is issued by an authority this machine does not trust.';
    default:
      return `It could not be verified: ${c.detail}`;
  }
}
