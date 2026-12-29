// The icon of the application chosen in the settings (guidelines, 13.7 and 9.18): an image of the
// user's, read by the WebView, which knows every format it can show, and fitted in a square at
// every size that the core keeps (`src-tauri/src/domain/desktop/model/app_icon.rs`).
import { invoke } from '@tauri-apps/api/core';

/** The sizes the core keeps, in pixels, from the largest. */
export const SIZES = [512, 256, 128, 64, 48, 32, 16] as const;

/** The formats offered by the file picker, with the type that lets the WebView read each. */
const TYPES: Record<string, string> = {
  png: 'image/png',
  jpg: 'image/jpeg',
  jpeg: 'image/jpeg',
  svg: 'image/svg+xml',
  webp: 'image/webp',
  gif: 'image/gif',
  bmp: 'image/bmp',
  ico: 'image/x-icon',
  avif: 'image/avif',
};
export const EXTENSIONS = Object.keys(TYPES);

export const UNREADABLE = 'This file could not be read as an image. Choose a PNG, JPEG, SVG or WebP file.';

/** The icon in use: the name of the image, its preview and the icon of the start page, as PNG data
 *  URLs; `null` for the Ramure icon. */
export interface InUse {
  name: string;
  preview: string;
  mark: string;
}

/**
 * Where an image of `width` × `height` goes in a square of `side`: as large as it fits, centered,
 * never distorted nor cropped (13.7). An image with no size of its own, an SVG without one, fills
 * the square.
 */
export function fit(width: number, height: number, side: number): { x: number; y: number; w: number; h: number } {
  if (!(width > 0 && height > 0)) return { x: 0, y: 0, w: side, h: side };
  const scale = side / Math.max(width, height);
  const w = width * scale;
  const h = height * scale;
  return { x: (side - w) / 2, y: (side - h) / 2, w, h };
}

/** The name of the file of `path`, on Windows as elsewhere. */
export const fileName = (path: string) => path.split(/[\\/]/).pop() || path;

async function base64(canvas: HTMLCanvasElement): Promise<string> {
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, 'image/png'));
  if (!blob) throw new Error(UNREADABLE);
  const bytes = new Uint8Array(await blob.arrayBuffer());
  let binary = '';
  for (let at = 0; at < bytes.length; at += 0x8000) binary += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
  return btoa(binary);
}

/**
 * Draws the image of `bytes` at every size. Each size is drawn from the smallest one already
 * drawn, so that a small icon keeps its lines; the largest from the image itself.
 */
export async function draw(bytes: ArrayBuffer, name: string): Promise<{ size: number; png: string }[]> {
  const extension = name.split('.').pop()?.toLowerCase() ?? '';
  const url = URL.createObjectURL(new Blob([bytes], { type: TYPES[extension] ?? '' }));
  try {
    const image = new Image();
    image.src = url;
    try {
      await image.decode();
    } catch {
      throw new Error(UNREADABLE);
    }
    const drawn: { size: number; png: string }[] = [];
    let previous: HTMLCanvasElement | null = null;
    for (const side of SIZES) {
      const canvas = document.createElement('canvas');
      canvas.width = canvas.height = side;
      const context = canvas.getContext('2d');
      if (!context) throw new Error(UNREADABLE);
      context.imageSmoothingEnabled = true;
      context.imageSmoothingQuality = 'high';
      if (previous) context.drawImage(previous, 0, 0, side, side);
      else {
        const at = fit(image.naturalWidth, image.naturalHeight, side);
        context.drawImage(image, at.x, at.y, at.w, at.h);
      }
      // A canvas the WebView will not read back, an SVG that loads from elsewhere, is refused.
      try {
        drawn.push({ size: side, png: await base64(canvas) });
      } catch {
        throw new Error(UNREADABLE);
      }
      previous = canvas;
    }
    return drawn;
  } finally {
    URL.revokeObjectURL(url);
  }
}

/** What went wrong, in words: the core answers with a sentence, the drawing with an error. */
const reason = (e: unknown) => (typeof e === 'string' ? e : e instanceof Error ? e.message : String(e));

export const iconInUse = () => invoke<InUse | null>('app_icon_get');

/**
 * Makes the image at `path` the icon of the application. `launcher`: why the dock keeps the
 * Ramure icon, when the windows take the image but the launcher cannot.
 */
export async function chooseIcon(path: string): Promise<{ inUse: InUse | null; launcher: string | null }> {
  try {
    const bytes = await invoke<ArrayBuffer>('app_icon_read', { path });
    const name = fileName(path);
    const images = await draw(bytes, name);
    const applied = await invoke<{ launcher: string | null }>('app_icon_set', { name, images });
    return { inUse: await iconInUse(), launcher: applied.launcher };
  } catch (e) {
    throw new Error(reason(e));
  }
}

/** Brings back the Ramure icon. `keep`: the image is kept aside for the "Undo" of "Reset all". */
export async function clearIcon(keep = false): Promise<void> {
  try {
    await invoke('app_icon_clear', { keep });
  } catch (e) {
    throw new Error(reason(e));
  }
}

/** The "Undo" of "Reset all": the image kept aside becomes the icon again. */
export async function restoreIcon(): Promise<{ inUse: InUse | null; launcher: string | null }> {
  try {
    const applied = await invoke<{ launcher: string | null }>('app_icon_restore');
    return { inUse: await iconInUse(), launcher: applied.launcher };
  } catch (e) {
    throw new Error(reason(e));
  }
}
