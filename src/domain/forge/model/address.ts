// The address of an instance, as it is typed or shown. The core reads it for good
// (src-tauri/src/domain/forge/model/address.rs).

/** Whether a token sent to this address would travel unencrypted. */
export const inClear = (typed: string) => /^\s*http:\/\//i.test(typed);

/** An address without what goes without saying: `example.com/gitlab`. `http://` stays: it tells an
 *  instance from the same one in `https://`. */
export const shortAddress = (address: string) =>
  address
    .trim()
    .replace(/^https:\/\//i, '')
    .replace(/\/+$/, '');

/** The server alone, which its certificate names: `example.com`. */
export const serverOf = (address: string) =>
  shortAddress(address)
    .replace(/^http:\/\//i, '')
    .replace(/[/?#].*$/, '')
    .replace(/:\d+$/, '');
