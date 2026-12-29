// The dates of the files, as the Files module writes them (guidelines, 9.24).

import { dateTime, fullDateTime } from '../ui/dates';

/**
 * "Nov 9, 2026, 11:35 PM", and its tooltip "Monday, November 9, 2026 at 11:35:12 PM": two versions
 * of the same day are told apart (guidelines, 9.24 and 12).
 */
export const shortDate = (seconds: number | null) => (seconds === null ? '' : dateTime(seconds * 1000));
export const fullDate = (seconds: number | null) => (seconds === null ? '' : fullDateTime(seconds * 1000));
