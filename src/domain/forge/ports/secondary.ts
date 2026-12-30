// What the interface needs from the forges, which the core reads and keeps.
import type { Connected, ForgeParams, Instance } from '../model/types';

export interface ForgeCore {
  /** The instances connected, by address. */
  instances(): Promise<Connected[]>;
  /** The page of the instance that makes a token, with what Ramure needs filled in; rejects with
   *  what is wrong with the address. */
  tokenPage(address: string): Promise<string>;
  /** Checks an instance, then keeps it; rejects with a `ForgeError`. */
  connect(params: ForgeParams): Promise<Instance>;
  /** Stops the connection being tried. */
  cancel(): Promise<void>;
  /** Forgets an instance, its token and its certificate. */
  disconnect(address: string): Promise<void>;
}
