// i18n-area: extras
import { useEffect, useSyncExternalStore } from "react";
import { api } from "../api";
import { m } from "../i18n";

/**
 * The user's own files of saved rows that are not on the disk now (moved, renamed or deleted), by path, for the
 * session. The page that lists the rows asks (`useGoneFiles`): when it is opened, when another part of it is shown
 * and when the window is back. Only an answer marks a file; a question that fails marks nothing. Analyze and the
 * build look at the files themselves.
 */
const gone = new Set<string>();
const listeners = new Set<() => void>();
let version = 0;

/** The status of a saved row a build would use whose file is not there. */
export const FILE_GONE = m("File not found");
/** What to do, by the name of the button the file's place has: Change file (`ExtraDropzone`), Change file… (Objects, a
 * clip made from an animation) or Replace… (a compiled clip file, a map picture). */
export const GONE_CHANGE_FILE = m("Your file is not where it was: it was moved, renamed or deleted. Put it back, or click Change file and choose it where it is now.");
export const GONE_CHANGE_FILE_DOTS = m("Your file is not where it was: it was moved, renamed or deleted. Put it back, or click Change file… and choose it where it is now.");
export const GONE_REPLACE = m("Your file is not where it was: it was moved, renamed or deleted. Put it back, or click Replace… and choose it where it is now.");

const key = (path: string) => path.trim().toLowerCase();
function mark(files: readonly string[], missing: readonly boolean[]) {
  let changed = false;
  files.forEach((file, i) => {
    if (missing[i] === true) { if (!gone.has(key(file))) { gone.add(key(file)); changed = true; } }
    else changed = gone.delete(key(file)) || changed;
  });
  if (!changed) return;
  version++;
  listeners.forEach((listener) => listener());
}
export const isFileGone = (path: string | null | undefined) => Boolean(path && gone.has(key(path)));
/** A file the app has just taken is there (the same file chosen again needs no new question). */
export const fileIsThere = (path: string) => mark([path], [false]);
/** Tests only. */
export const forgetGoneFiles = () => { gone.clear(); version++; };

/** Asks which of `files` are gone, in one question that names each once, when the page or another `part` of it is shown, when the files change
 * and when the window is back. Returns a number that changes with what is known, for memoised lists. */
export function useGoneFiles(files: readonly (string | null | undefined)[], part = ""): number {
  const wanted = JSON.stringify([...new Map(files.filter((file): file is string => Boolean(file?.trim())).map((file) => [key(file), file])).values()]);
  useEffect(() => {
    const asked = JSON.parse(wanted) as string[];
    if (!asked.length) return;
    let live = true, newest = 0;
    const ask = () => {
      const mine = ++newest;
      void Promise.resolve().then(() => api.filesGone(asked)).then((missing) => { if (live && mine === newest) mark(asked, missing); }).catch(() => undefined);
    };
    ask();
    window.addEventListener("focus", ask);
    return () => { live = false; window.removeEventListener("focus", ask); };
  }, [wanted, part]);
  return useSyncExternalStore((listener) => { listeners.add(listener); return () => { listeners.delete(listener); }; }, () => version);
}
