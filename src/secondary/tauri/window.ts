// The windows of the application, and what they say to one another.
import { emitTo, listen } from '@tauri-apps/api/event';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import { getCurrentWindow, UserAttentionType, type Window } from '@tauri-apps/api/window';
import type { AppWindow } from '../../domain/desktop/ports/secondary';

async function bringForward(window: Window) {
  await window.unminimize();
  await window.setFocus();
}

export const appWindow: AppWindow = {
  get label() {
    return getCurrentWindow().label;
  },
  setTheme(theme) {
    try {
      void getCurrentWindow()
        .setTheme(theme)
        .catch(() => {
          /* a system without a window theme: the page itself has already changed */
        });
    } catch {
      /* outside Tauri (a preview in a browser): there is no window to set */
    }
  },
  show: () => getCurrentWindow().show(),
  focus: () => getCurrentWindow().setFocus(),
  bringForward: () => bringForward(getCurrentWindow()),
  askAttention: () => void getCurrentWindow().requestUserAttention(UserAttentionType.Informational).catch(() => {}),
  close: () => getCurrentWindow().destroy(),
  onClosing: (mayClose) =>
    getCurrentWindow().onCloseRequested(async (event) => {
      if (!(await mayClose())) event.preventDefault();
    }),

  open({ label, ...asked }, failed) {
    // It shows once its page has painted (guidelines, 4.2).
    const opened = new WebviewWindow(label, { ...asked, visible: false });
    void opened.once('tauri://error', (event) => failed(String(event.payload)));
  },
  async find(label) {
    const found = await WebviewWindow.getByLabel(label);
    return found && { bringForward: () => bringForward(found), close: () => found.destroy() };
  },
  tell: (label, name, said) => emitTo(label, name, said),
  hear: <T>(name: string, run: (said: T) => void) => listen<T>(name, (event) => run(event.payload)),
};
