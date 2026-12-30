// Short-lived notifications, shown at the bottom, in the center of the window.

export type ToastKind = 'ok' | 'warn' | 'err';

/** The action a notification can offer: undoing what was just done. */
export interface ToastAction {
  label: string;
  run: () => void | Promise<unknown>;
  /** Whether what it offers still applies: once it does not, the notification closes (9.11). */
  applies?: () => boolean;
  /** Why it has to wait: its button is then disabled, with this as its tooltip (9.11). */
  waits?: () => string | undefined;
  /** What it undoes was just run from the keyboard: the focus goes to its button. */
  focus?: boolean;
}

export interface Toast {
  id: number;
  kind: ToastKind;
  title: string;
  body: string;
  action?: ToastAction;
  /** A question: it stays until it is answered or closed (guidelines, 9.11). */
  question?: boolean;
}

/** The wordy outputs of git (push, fetch) are cut down to their last lines. */
const MAX_LINES = 8;

class Toasts {
  items = $state<Toast[]>([]);
  #next = 1;
  /** Timers of the notifications that go away on their own. */
  #timers = new Map<number, number>();

  push(kind: ToastKind, title: string, body = '', action?: ToastAction, question = false) {
    const id = this.#next++;
    const lines = body.trim().split('\n');
    const text = kind === 'ok' ? lines.slice(-MAX_LINES).join('\n') : lines.join('\n');
    // Five at most: the oldest go first, a question last, since it waits on an answer (9.11).
    const items = [...this.items, { id, kind, title, body: text, action, question }];
    while (items.length > 5) {
      const oldest = items.findIndex((t) => !t.question);
      items.splice(oldest < 0 ? 0 : oldest, 1);
    }
    this.items = items;
    this.#arm(id);
    return id;
  }

  /** A warning that asks, with the button that answers: it stays until it is answered or closed,
   *  closing it meaning "not now" (guidelines, 9.11). */
  ask(title: string, body: string, action: ToastAction) {
    return this.push('warn', title, body, action, true);
  }

  /** Whether notification `id` is still shown. */
  shown(id: number | null): boolean {
    return id !== null && this.items.some((t) => t.id === id);
  }

  /** A success goes away on its own; a warning more slowly; an error stays until it is clicked.
   *  A notification that offers an action leaves the time to read it and to click. */
  #arm(id: number) {
    const toast = this.items.find((t) => t.id === id);
    if (!toast || toast.kind === 'err' || toast.question) return;
    const delay = toast.kind === 'ok' && !toast.action ? 4500 : 9000;
    this.#timers.set(
      id,
      window.setTimeout(() => this.dismiss(id), delay),
    );
  }

  /** The mouse or the focus is on the notification: it stays for as long as they are there. */
  hold(id: number) {
    window.clearTimeout(this.#timers.get(id));
    this.#timers.delete(id);
  }

  /** They have left it: its delay starts again from zero. */
  release(id: number) {
    if (!this.#timers.has(id)) this.#arm(id);
  }

  ok(title: string, body = '', action?: ToastAction) {
    return this.push('ok', title, body, action);
  }
  /** `action`: the way out a refusal names, "Revert" for an undo refused (guidelines, 9.11, 9.28). */
  warn(title: string, body = '', action?: ToastAction) {
    return this.push('warn', title, body, action);
  }
  err(title: string, body = '') {
    return this.push('err', title, body);
  }

  dismiss(id: number) {
    this.hold(id);
    this.items = this.items.filter((t) => t.id !== id);
  }
}

export const toasts = new Toasts();
