/** A saved replacement whose game file a game update changed: its row carries `GAME_CHANGED` as its status
 * (`replacementStatus`), and Analyze and the build refuse it. Keeping it writes the loaded file's fingerprint
 * into the saved row (`keepReplacements`), nothing else; loading the assets again keeps nothing by itself. */
// i18n-area: extras
import { ExtraIcon } from "./Icons";
import { GAME_CHANGED } from "./models";
import { tp, useT } from "../i18n";

/** In the editor of a marked row: what happened, and the button that keeps it. `applied`: an item picture that
 * goes into the app's items file, never into the mod, so it is Apply item changes that stops. */
export function GameChangedNotice({ keep, disabled, colors = false, applied = false }: { keep: () => void; disabled: boolean; colors?: boolean; applied?: boolean }) {
  const t = useT();
  return (
    <div className="extra-editor-notice" role="note">
      <ExtraIcon name="warning" />
      <strong>{t(GAME_CHANGED)}</strong>
      <p>
        {colors
          ? t("Check your color on the material as it is now. Until you keep it or remove it, Analyze and the build stop here.")
          : applied
            ? t("Compare it with the original as it is now. Until you keep it or remove it, Apply item changes stops here.")
            : t("Compare it with the original as it is now. Until you keep it or remove it, Analyze and the build stop here.")}
      </p>
      <button type="button" disabled={disabled} onClick={keep}>{colors ? t("Keep my color") : t("Keep my replacement")}</button>
    </div>
  );
}

/** Over a list that holds several marked rows: one button that keeps all of them. */
export function GameChangedList({ count, keep, disabled, colors = false }: { count: number; keep: () => void; disabled: boolean; colors?: boolean }) {
  const t = useT();
  if (count < 2) return null;
  return (
    <div className="sounds-binding game-changed-list" role="note">
      <p className="extra-inline-note">
        {colors
          ? tp(count, { other: "A game update changed {count} materials you recolored." })
          : tp(count, { other: "A game update changed {count} files you replaced." })}
      </p>
      <button type="button" className="extra-text-button" disabled={disabled} onClick={keep}>
        {colors ? t("Keep my {count} colors", { count }) : t("Keep my {count} replacements", { count })}
      </button>
    </div>
  );
}
