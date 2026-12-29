// The choices of the user that the shared components follow: how a date is written, how the icon of
// a file is drawn. These components know no settings (docs/architecture.md): the settings give them
// these as they load.

export interface Look {
  /** The order of a date, and the clock (guidelines, 9.18 and 12). */
  dateFormat: 'mdy' | 'dmy' | 'ymd' | 'text';
  clock: '24' | '12';
  /** The style of the icons of the files: an outline, or filled (guidelines, 7 and 9.18). */
  fileIcons: 'outline' | 'solid';
}

let chosen: Look = { dateFormat: 'mdy', clock: '24', fileIcons: 'outline' };

/** What is chosen now. */
export const look = (): Look => chosen;

/** Called once, with an object that follows the settings: a component that reads it is drawn again
 *  when they change. */
export function followLook(settings: Look) {
  chosen = settings;
}
