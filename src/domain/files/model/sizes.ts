// Sizes in bytes, as the Files module writes them (guidelines, 9.24): units of 1,000 bytes.

const numbers = new Intl.NumberFormat('en-US', { maximumFractionDigits: 1 });

/** A size in bytes, in kB, MB and GB of 1,000 bytes (guidelines, 9.24): "12.4 MB". */
export function size(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  const units = ['kB', 'MB', 'GB', 'TB'];
  let value = bytes / 1000;
  let unit = 0;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  return `${numbers.format(value)} ${units[unit]}`;
}

/** "18.4 of 60 MB": both in the unit of the total, so that they read together. */
export function sizeOf(done: number, total: number): string {
  if (total < 1000) return `${done} of ${total} B`;
  const units = ['kB', 'MB', 'GB', 'TB'];
  let divisor = 1000;
  let unit = 0;
  while (total / divisor >= 1000 && unit < units.length - 1) {
    divisor *= 1000;
    unit++;
  }
  return `${numbers.format(done / divisor)} of ${numbers.format(total / divisor)} ${units[unit]}`;
}
