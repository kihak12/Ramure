// The comparisons, computed in a worker: the window never waits for them (guidelines, 9.29).
import type { DiffRunner } from '../../domain/compare/ports/secondary';
import { work, type Answer, type Sent } from '../../domain/compare/model/work';
import CompareWorker from './compare.worker.ts?worker';

/** The worker, shared by the comparisons; `null` where none can start. */
let worker: Worker | null | undefined;
/** The question the worker is on, if any: a newer one stops it. */
let working = 0;
/** Who waits for the answer to each question. */
const waiting = new Map<number, { answer: (answer: Answer) => void; fail: (why: unknown) => void }>();

export const diff: DiffRunner = {
  /** Asks the worker; where none can start, compares at once. A question the worker is still on is
   *  dropped with the worker, which a new one replaces: its promise never settles. */
  compare(question) {
    if (worker && working) {
      worker.terminate();
      worker = undefined;
      waiting.clear();
    }
    if (worker === undefined) {
      try {
        const started = new CompareWorker();
        started.onmessage = (event: MessageEvent<Answer>) => {
          working = 0;
          const wait = waiting.get(event.data.id);
          waiting.delete(event.data.id);
          wait?.answer(event.data);
        };
        // A comparison that fails gives no answer, and the next question starts a new worker.
        started.onerror = (event) => {
          event.preventDefault();
          started.terminate();
          if (worker === started) worker = undefined;
          const wait = waiting.get(working);
          working = 0;
          waiting.clear();
          wait?.fail(event.message);
        };
        worker = started;
      } catch {
        worker = null;
      }
    }
    const running = worker;
    if (!running) {
      try {
        return Promise.resolve(work(question));
      } catch (e) {
        return Promise.reject(e);
      }
    }
    return new Promise((answer, fail) => {
      waiting.set(question.id, { answer, fail });
      working = question.id;
      // Each text whole: one string is copied to the worker much faster than its lines one by one.
      const sent: Sent = { ...question, left: question.left.join('\n'), right: question.right.join('\n') };
      running.postMessage(sent);
    });
  },
};
