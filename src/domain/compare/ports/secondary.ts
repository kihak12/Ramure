// Where a comparison is computed.
import type { Answer, Question } from '../model/work';

export interface DiffRunner {
  /** Compares two texts, apart from the window where it can be. One question at a time: the one
   *  still running is dropped, and its promise never settles. */
  compare(question: Question): Promise<Answer>;
}
