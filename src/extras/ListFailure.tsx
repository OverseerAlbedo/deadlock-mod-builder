// i18n-area: items
import { shownReason } from "../components/Notifications";
import { OpenSettings } from "../components/OpenSettings";
import { useT } from "../i18n";
import { ExtraIcon } from "./Icons";

/** In place of a list that could not be read: what (`title`, translated), why, and the ways on. A greyed page cannot
 * be used, so there the page draws it above its notice (`alone`) and not in the list. */
export function ListFailure({ title, error, loading, again, openSetup, alone = false }: { title: string; error: unknown; loading: boolean; again: () => void; openSetup?: () => void; alone?: boolean }) {
  const t = useT();
  return (
    <div className={alone ? "extra-empty alone" : "extra-empty"} role="alert">
      <ExtraIcon name="warning" size={32} />
      <h3>{title}</h3>
      <p>{shownReason(error)}</p>
      <div className="again-or-settings">
        <button type="button" className="extra-primary" disabled={loading} onClick={again}>
          {t("Try again")}
        </button>
        <OpenSettings error={error} open={openSetup} className="extra-secondary" />
      </div>
    </div>
  );
}

/** Under a list read earlier, which stays: why it could not be read anew, and the ways on. */
export function NotReadAnew({ error, loading, again, openSetup }: { error: unknown; loading: boolean; again: () => void; openSetup?: () => void }) {
  const t = useT();
  return (
    <p className="extra-error" role="alert">
      {shownReason(error)}{" "}
      <span className="again-or-settings">
        <button type="button" className="extra-text-button" disabled={loading} onClick={again}>
          {t("Try again")}
        </button>
        <OpenSettings error={error} open={openSetup} className="extra-text-button" />
      </span>
    </p>
  );
}
