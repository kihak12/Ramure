// The comparison of the text comparator, apart from the interface: the window never waits for it
// (guidelines, 9.29). One question at a time; a newer one stops this worker and starts another.
import { work, type Sent } from '../../domain/compare/model/work.ts';

/** The scope of a worker, as much of it as is used: the DOM library names `self` a window. */
const scope = self as unknown as {
  onmessage: ((event: MessageEvent<Sent>) => void) | null;
  postMessage(message: unknown, transfer: Transferable[]): void;
};

scope.onmessage = (event) => {
  // Each text comes whole (`Sent`), and is cut into its lines here, apart from the interface.
  const { left, right } = event.data;
  const answer = work({ ...event.data, left: left.split('\n'), right: right.split('\n') });
  scope.postMessage(answer, [answer.partners.left.buffer, answer.partners.right.buffer]);
};
