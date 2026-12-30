// Lists a folder in a pane.
import type { Explorer } from '../model/explorer';
import { lose, placeOf, show, type Pane } from '../model/pane.ts';
import { fsMessage, isLost } from '../model/types.ts';
import type { BrowseFiles, Listing } from '../ports/primary';
import type { FilesCore } from '../ports/secondary';

export class Folders implements BrowseFiles {
  #files: FilesCore;

  constructor(files: FilesCore) {
    this.#files = files;
  }

  async list(explorer: Explorer, pane: Pane, path: string, { select, fallback, keep }: Listing = {}): Promise<string | null> {
    const place = placeOf(pane);
    if (!place) return null;
    const asked = ++pane.seq;
    pane.loading = true;
    try {
      const listing = await this.#files.list(place, path);
      if (pane.seq !== asked) return null;
      show(pane, listing, select);
      explorer.save();
    } catch (e) {
      if (pane.seq !== asked) return null;
      if (isLost(e)) {
        lose(pane);
      } else if (keep) {
        return fsMessage(e);
      } else if (fallback !== undefined && fallback !== path) {
        pane.loading = false;
        return this.list(explorer, pane, fallback, { select });
      } else {
        pane.path = path || pane.path;
        pane.entries = [];
        pane.selected = [];
        pane.current = null;
        pane.error = fsMessage(e);
      }
    } finally {
      if (pane.seq === asked) pane.loading = false;
    }
    return null;
  }
}
