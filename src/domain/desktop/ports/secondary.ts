// What the interface needs from the desktop: the core for the icon, the updates and the other
// programs, the pickers of the system, and the windows.
import type { Applied, Available, Drawn, Ide, InUse, UpdateInfo, UpdateProgress } from '../model/types';

/** The core, for what is about this machine. A call that fails rejects with a sentence for the
 *  user; those of the updates, with an `UpdateFailure`. */
export interface DesktopCore {
  // --- The other programs

  /** Opens a folder in the file manager. */
  openFolder(path: string): Promise<void>;
  /** Opens a file in `program`; without one, in `editor` when it is text, else in the program of
   *  the system. */
  openFile(path: string, program: string | null, editor: string | null): Promise<void>;
  /** Opens a web page in the browser of the system. */
  openWeb(address: string): Promise<void>;
  /** Whether a program of this name or at this path can be run. */
  programFound(program: string): Promise<boolean>;
  /** The IDEs found on the computer. */
  ides(): Promise<Ide[]>;
  /** The program at `path`, as an IDE; rejects when it cannot be run. */
  ideAt(path: string): Promise<Ide>;
  openInIde(command: string[], folder: string): Promise<void>;

  // --- The copies of the files of a server, opened from this machine

  /** A new folder for a copy. */
  newCopyFolder(): Promise<string>;
  /** Deletes the folders of copies that are no longer needed. */
  cleanCopies(folders: string[]): Promise<void>;
  /** What changes when a file is written; `null` when there is no file there. */
  fileStamp(path: string): Promise<string | null>;

  // --- This machine

  /** The home folder of the user. */
  homeFolder(): Promise<string>;
  /** The path of `name` in `folder`, with the separator of this machine. */
  pathIn(folder: string, name: string): Promise<string>;
  /** The text of the clipboard. */
  clipboardText(): Promise<string>;

  // --- The icon of the application

  /** `null` for the Ramure icon. */
  icon(): Promise<InUse | null>;
  /** The bytes of the image at `path`. */
  readImage(path: string): Promise<ArrayBuffer>;
  setIcon(name: string, images: Drawn[]): Promise<Applied>;
  /** Brings back the Ramure icon. `keep`: the image is kept aside, for `restoreIcon`. */
  clearIcon(keep: boolean): Promise<void>;
  restoreIcon(): Promise<Applied>;

  // --- The updates

  updateInfo(): Promise<UpdateInfo>;
  /** The newer version, if there is one. */
  checkUpdate(): Promise<Available | null>;
  /** Downloads and verifies the version found; `false` when it was canceled. */
  downloadUpdate(onprogress: (progress: UpdateProgress) => void): Promise<boolean>;
  cancelUpdate(): Promise<void>;
  /** Installs and restarts: answers only when it failed. */
  installUpdate(): Promise<void>;
}

/** The files a picker offers: "Images", and their extensions. */
export interface FileKind {
  name: string;
  extensions: string[];
}

/** The pickers of the system. They answer `null` when the user cancels, and reject when they cannot
 *  open. */
export interface FilePicker {
  file(ask: { title: string; kind?: FileKind; startIn?: string }): Promise<string | null>;
  folder(ask: { title: string; startIn?: string }): Promise<string | null>;
  /** Where to save a file, under the name proposed. */
  save(ask: { title: string; name: string; kind: FileKind }): Promise<string | null>;
}

/** Another window of the application. */
export interface OtherWindow {
  /** Shown again if it was minimized, and given the keyboard. */
  bringForward(): Promise<void>;
  /** Closes it at once: it is not asked. */
  close(): Promise<void>;
}

/** The window this page is in, the others, and what they say to one another. */
export interface AppWindow {
  /** The name of this window: `main` for the first one. */
  readonly label: string;
  /** Its title bar, light or dark; `null`: as the system says. Nothing is said where it cannot be. */
  setTheme(theme: 'light' | 'dark' | null): void;
  show(): Promise<void>;
  focus(): Promise<void>;
  bringForward(): Promise<void>;
  /** Asks for attention in the taskbar, without taking the keyboard. */
  askAttention(): void;
  /** Closes it at once: `onClosing` is not called. */
  close(): Promise<void>;
  /** The user closes the window: it closes unless `mayClose` answers `false`. Resolves with how to
   *  stop. */
  onClosing(mayClose: () => Promise<boolean>): Promise<() => void>;

  /** Opens another window, which shows itself once its page is ready; `failed`: why it could not. */
  open(asked: { label: string; url: string; title: string; width: number; height: number; minWidth: number; minHeight: number }, failed: (why: string) => void): void;
  find(label: string): Promise<OtherWindow | null>;
  /** Says something to the window `label`. */
  tell(label: string, name: string, said: unknown): Promise<void>;
  /** Hears what the other windows say under this name. Resolves once it listens, with how to stop. */
  hear<T>(name: string, run: (said: T) => void): Promise<() => void>;
}
