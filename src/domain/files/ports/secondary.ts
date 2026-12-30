// What the interface needs from the files of this machine and of the servers, which the core reads
// and copies.
import type { Existing, FtpParams, FtpTested, Listing, Moved, Place, Progress, SftpOpened, SftpParams, Summary, TransferParams } from '../model/types';

/** Where nothing else is said, a call that fails rejects with an `FsError`. */
export interface FilesCore {
  // --- The connections of the panes

  /** Rejects with an `SshError`. */
  connectSftp(params: SftpParams): Promise<SftpOpened>;
  /** Rejects with an `FtpError`. */
  connectFtp(params: FtpParams): Promise<SftpOpened>;
  /** Signs in, lists `folder`, and leaves. Rejects with an `FtpError`. */
  testFtp(params: FtpParams, folder: string): Promise<FtpTested>;
  disconnect(id: number): Promise<void>;
  /** A connection was lost. Resolves once it listens, with how to stop. */
  onClosed(run: (id: number) => void): Promise<() => void>;

  // --- The folders

  home(place: Place): Promise<string>;
  list(place: Place, path: string): Promise<Listing>;
  /** Those of `names` that are already in `dir`. */
  existing(place: Place, dir: string, names: string[]): Promise<Existing[]>;
  /** What changes when a file is written; `null` when there is no file there. */
  stamp(place: Place, path: string): Promise<string | null>;
  /** The three answer with the path made. */
  createFolder(place: Place, dir: string, name: string): Promise<string>;
  createFile(place: Place, dir: string, name: string): Promise<string>;
  rename(place: Place, path: string, name: string): Promise<string>;
  move(place: Place, sources: string[], dest: string): Promise<Moved>;
  remove(place: Place, paths: string[]): Promise<void>;

  // --- The copies

  transfer(params: TransferParams, onprogress?: (progress: Progress) => void): Promise<Summary>;
  cancelTransfer(id: number): Promise<void>;

  // --- What is dragged from the system (guidelines, 9.24, "A drop from the system")

  /** The paths of the drag over the window, on Linux. */
  dragged(): Promise<string[]>;
  /** The paths of a drag that enters the window, on Linux. */
  onDragged(run: (paths: string[]) => void): Promise<() => void>;
  /** The paths of a drop, on Windows. */
  onDropped(run: (paths: string[]) => void): Promise<() => void>;
}

/** The copies of the files of a server, on this machine, and the programs that open them. A call that
 *  fails rejects with a sentence for the user. */
export interface LocalCopies {
  /** A new folder for a copy. */
  newCopyFolder(): Promise<string>;
  /** Deletes the folders of copies that are no longer needed. */
  cleanCopies(folders: string[]): Promise<void>;
  /** What changes when a file is written; `null` when there is no file there. */
  fileStamp(path: string): Promise<string | null>;
  /** Opens a file in `program`; without one, in `editor` when it is text, else in the program of
   *  the system. */
  openFile(path: string, program: string | null, editor: string | null): Promise<void>;
}
