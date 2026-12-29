/** For the tests: what the backend answers when one of the game's numbered files is held by another program or missing
 * (app.rs `From<CoreError> for AppError`, troubleshooting.rs its help and the Chinese). */
import chinese from "../../src-tauri/src/troubleshooting.zh-CN.json";
import { EFFECTS_UNREAD } from "./effectTypes";

export const HELD_FILE = "pak01_010.vpk";
const zh = (text: string) => (chinese as Record<string, string>)[text];
const help = {
  cause: "One of the game's files is missing, or another program has it open. Both happen while Steam updates the game.",
  steps: ["Wait until Steam has finished updating the game.", "Then do the same again. For a list in Extras, click Reload assets.", "If it still happens, let Steam verify the game files."],
  action: null,
};
export const HELD_CHINESE = zh(EFFECTS_UNREAD);
export const gameFileHeld = () => ({
  kind: "validation", message: EFFECTS_UNREAD,
  details: `C:\\Deadlock\\game\\citadel\\${HELD_FILE}: The process cannot access the file because it is being used by another process. (os error 32)`,
  help, translations: { "zh-CN": { message: HELD_CHINESE, help: { cause: zh(help.cause), steps: help.steps.map(zh), action: null } } },
});
/** The reason that was given because the file could not be read: the second line of the details, never drawn as the reason. */
export const HELD_REASON = "Integrity check failed: The game names no name picture for this hero.";
/** A refused Analyze, Build or Install (`unread::whole`). */
export const gameFileHeldAtWork = () => ({ ...gameFileHeld(), details: `${EFFECTS_UNREAD}\n${HELD_REASON}` });
export const HELD_STEPS = help.steps, HELD_STEPS_CHINESE = help.steps.map(zh);
/** What of the details must not stand on a page, in any language. */
export const HELD_DETAILS = /pak01_|citadel|os error|another process/;
