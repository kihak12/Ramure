// What the application announces to screen readers, from two regions kept in the page: a region
// created already filled is often not read, one that is filled is (guidelines, 11). A modal
// dialog hides the rest of the page from a screen reader: while one is open, the same is said
// through two regions of that dialog.

type Kind = 'polite' | 'urgent';

/** The modal dialog on top, if one is open. */
function modalOnTop() {
  const open = [...document.querySelectorAll<HTMLDialogElement>('dialog[open]')].filter((dialog) => {
    try {
      return dialog.matches(':modal');
    } catch {
      return true;
    }
  });
  return open.at(-1) ?? null;
}

/** The region of `dialog` for `kind`, created empty the first time; `fresh`: just created. */
function regionIn(dialog: HTMLDialogElement, kind: Kind) {
  const role = kind === 'urgent' ? 'alert' : 'status';
  let region = dialog.querySelector<HTMLElement>(`:scope > .spoken[data-announce="${role}"]`);
  const fresh = !region;
  if (!region) {
    region = document.createElement('div');
    region.className = 'spoken';
    region.dataset.announce = role;
    region.setAttribute('role', role);
    dialog.append(region);
  }
  return { region, fresh };
}

class Announcer {
  polite = $state('');
  urgent = $state('');
  // What is to be said on the next frame: two news of the same instant are said one after the
  // other, not the last one alone.
  #next: Record<Kind, string[]> = { polite: [], urgent: [] };

  /** Says `text`: as news, or at once for an error. The same text said again is said again. */
  say(text: string, urgentToo = false) {
    if (!text) return;
    const kind: Kind = urgentToo ? 'urgent' : 'polite';
    const queue = this.#next[kind];
    if (!queue.includes(text)) queue.push(text);
    if (queue.length > 1) return;
    const dialog = modalOnTop();
    const target = dialog ? regionIn(dialog, kind) : null;
    // Emptied, then filled on the next frame: a reader notices the change. A region just created
    // in a dialog is given a moment to be known first.
    if (target) target.region.textContent = '';
    else this[kind] = '';
    const fill = () => {
      const said = queue.join(' ');
      this.#next[kind] = [];
      if (target) target.region.textContent = said;
      else this[kind] = said;
    };
    if (target?.fresh) setTimeout(fill, 150);
    else requestAnimationFrame(fill);
  }
}

export const announcer = new Announcer();
