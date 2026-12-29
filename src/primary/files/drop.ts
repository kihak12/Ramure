import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

// Files dragged onto the window from the system: Explorer, the Files of Ubuntu, any other program
// (guidelines, 9.24, "A drop from the system"). The page sees the drag, but the webview hides the
// paths of its files: they are read beside it, in src-tauri/src/primary/tauri/dropped.rs.

/** What the page posts with the files of a drop, on Windows. Kept in step with `dropped.rs`. */
const DROPPED = 'ramure:dropped-files';

/** The WebView2 of Windows, which hands the files of a drop to the Rust side. */
interface WebView2 {
  postMessageWithAdditionalObjects?: (message: string, objects: FileList) => void;
}

function webview2(): WebView2 | undefined {
  return (window as unknown as { chrome?: { webview?: WebView2 } }).chrome?.webview;
}

/** A drag that brings files from outside the page. A drag between two panes brings text only. */
export function fromSystem(e: DragEvent): boolean {
  const types = e.dataTransfer?.types ?? [];
  return types.includes('Files') || types.includes('text/uri-list');
}

/** How many files a drag from the system brings, on Windows, where their names come only with the
 *  drop; null elsewhere. */
export function countOnWindows(e: DragEvent): number | null {
  if (!webview2()) return null;
  return Array.from(e.dataTransfer?.items ?? []).filter((item) => item.kind === 'file').length;
}

/** The drop that waits for its paths, on Windows. */
let waiting: ((paths: string[]) => void) | null = null;

/** Listens to the paths of the drags from the system: those of a drag that enters the window, on
 *  Linux, and those of a drop, on Windows. */
export function listenDrops(entered: (paths: string[]) => void) {
  void listen<string[]>('files-dragged', (event) => entered(event.payload));
  void listen<string[]>('files-dropped', (event) => {
    waiting?.(event.payload);
    waiting = null;
  });
}

/**
 * The paths of the files of a drop from the system, empty when they cannot be read. Called in the
 * `drop` event itself: WebView2 takes the files of a drop only while it lasts.
 */
export function droppedPaths(e: DragEvent): Promise<string[]> {
  const webview = webview2();
  if (!webview) return invoke<string[]>('files_dragged').catch(() => []);
  const dropped = e.dataTransfer?.files;
  // A WebView2 too old to hand files over: nothing to read.
  if (!webview.postMessageWithAdditionalObjects || !dropped?.length) return Promise.resolve([]);
  // An earlier drop still waiting gets nothing: its paths would be these.
  waiting?.([]);
  const paths = new Promise<string[]>((resolve) => {
    const done = (paths: string[]) => {
      clearTimeout(late);
      resolve(paths);
    };
    const late = setTimeout(() => {
      if (waiting === done) waiting = null;
      resolve([]);
    }, 5000);
    waiting = done;
  });
  webview.postMessageWithAdditionalObjects(DROPPED, dropped);
  return paths;
}
