// Mirror of the structures of the desktop: the icon, the updates and the other programs
// (src-tauri/src/domain/desktop/model).

/** How this copy was installed. `null`: built from the sources. */
export type Installer = 'deb' | 'appimage' | 'nsis';

/** What this copy of Ramure is. */
export interface UpdateInfo {
  version: string;
  canUpdate: boolean;
  installer: Installer | null;
}

/** A newer version, as its release announces it. */
export interface Available {
  version: string;
  /** In milliseconds since the epoch, when the release says it. */
  published: number | null;
}

/** Why a step of an update failed: what happened and what to do, then the reason of the system as
 *  it is. */
export interface UpdateFailure {
  message: string;
  reason: string | null;
  /** The download is gone: the version is available again, not ready. */
  discarded?: boolean;
}

/** The download of a version: bytes received, and the size when the server gives it. */
export interface UpdateProgress {
  done: number;
  total: number | null;
  verifying: boolean;
}

/** An IDE that can be opened (`src-tauri/src/domain/desktop/model/ide.rs`): `command` holds `{folder}`. */
export interface Ide {
  id: string;
  name: string;
  short: string;
  command: string[];
  path: string;
  /** Its own icon, read from the system, as a `data:` URL (guidelines, 7). */
  icon: string | null;
}

/** The icon in use: the name of the image, its preview and the icon of the start page, as PNG data
 *  URLs; `null` for the Ramure icon. */
export interface InUse {
  name: string;
  preview: string;
  mark: string;
}

/** An image drawn at one size, in pixels: a PNG in base 64. */
export interface Drawn {
  size: number;
  png: string;
}

/** An icon was set. `launcher`: why the dock keeps the Ramure icon, when the windows take the image
 *  but the launcher cannot. */
export interface Applied {
  launcher: string | null;
}
