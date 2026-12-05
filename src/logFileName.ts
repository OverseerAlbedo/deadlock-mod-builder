/** The file name the Logs page offers for a saved log: the local date and time of the save
 * are part of it, so logs saved at different times do not share one name. The file's own
 * first line carries the time with seconds and the UTC time (written by the backend). */
export function logFileName(now: Date): string {
  const two = (value: number) => String(value).padStart(2, '0');
  const day = `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
  return `deadlock-build-${day}-${two(now.getHours())}${two(now.getMinutes())}.log`;
}
