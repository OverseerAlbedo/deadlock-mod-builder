// Extras → Items: the side panel's heading. For an item that can be renamed the
// heading is always the name field (the saved name, else the game's), with Save
// and Cancel under it. Typing and Cancel write nothing; Save and "Use the game's
// name" each ask the page for one change.
// i18n-area: items
import { useState } from "react";
import { m, t, useT } from "../i18n";
import { ExtraIcon } from "./Icons";
import { FILE_GONE } from "./goneFiles";
import { GAME_CHANGED, statusPill } from "./models";
import { NOT_A_PICTURE_STATUS } from "./pictureChecks";
import { cleanName, MAX_NAME_CHARS, type ItemNameRow } from "./itemNames";
import { ReachBadge } from "../components/ReachBadge";
import { kindBadge } from "../components/reach";
import { itemsFileOn } from "../build/itemsFileSwitch";

/** The reach badge of an item name ("Every hero", from the reach table). */
const ITEM_NAMES_BADGE = kindBadge("item_names");

/** Said under the name field (that the name shows on every hero is the badge beside the game's name). */
const SORT_NOTE = m("The shop sorts items by name, so a renamed item moves.");
/** After a game update: with the items file on, its names come from Apply item changes; off, from the mod's build. */
const UPDATE_APPLY_NOTE = m("After a game update that adds items, apply the item changes again: until then the new items show without a name.");
const UPDATE_BUILD_NOTE = m("After a game update that adds items, build the mod again: until then the new items show without a name.");
export const itemNameNotes = () => [SORT_NOTE, itemsFileOn() ? UPDATE_APPLY_NOTE : UPDATE_BUILD_NOTE];
export const USE_GAME_NAME = m("Use the game's name");
/** An icon's state word (`replacementStatus` or the heading's own, English) as shown; a word
 * from elsewhere is shown as it comes. */
export function statusWord(status: string) {
  switch (status) {
    case "Original": return t("Original");
    case "Paused": return t("Paused");
    case "Replaced": return t("Replaced");
    case "Needs attention": return t("Needs attention");
    case "New icon": return t("New icon");
    case GAME_CHANGED: return t(GAME_CHANGED);
    case FILE_GONE: return t(FILE_GONE);
    case NOT_A_PICTURE_STATUS: return t(NOT_A_PICTURE_STATUS);
    default: return status;
  }
}

export interface ItemHeadingProps {
  /** The game's English name of the item. */
  gameName: string;
  /** The game's name of the item in the interface language (only shown; `gameName` when the
   * game has none in that language). */
  shownName?: string;
  /** The saved rename of this item, if any. */
  row: ItemNameRow | null;
  /** Whether the item can be renamed (the game's names file names it). */
  renamable: boolean;
  /** The icon's status (`replacementStatus`). */
  status: string;
  /** Whether project customization is on (a renamed item applies only then). */
  active: boolean;
  disabled: boolean;
  /** Save this name (already checked); returns a sentence when it was refused. */
  save: (name: string) => string | undefined;
  /** Remove the rename. */
  useGame: () => void;
}

export function ItemHeading({ gameName, shownName = gameName, row, renamable, status, active, disabled, save, useGame }: ItemHeadingProps) {
  const t = useT();
  // The unsaved draft; null while the field shows the saved name.
  const [draft, setDraft] = useState<string | null>(null);
  const [refused, setRefused] = useState("");
  // The saved name exactly as typed, else the name the game shows in the interface language.
  const shown = row?.name ?? shownName;
  // Any outside change of the saved name (an undo, a redo, Remove all…) puts it
  // into the field and drops an unsaved draft (the game's names arriving later do not).
  const saved = row?.name ?? gameName;
  const [base, setBase] = useState(saved);
  if (base !== saved) {
    setBase(saved);
    setDraft(null);
    setRefused("");
  }
  const nameOn = active && row?.enabled !== false;
  const iconPill = status === "Replaced" ? "New icon" : status === "Original" ? (row ? "" : "Original") : status;
  const pills = (
    <div className="items-pills">
      {row && <span className={`extra-pill ${nameOn ? "ready" : ""}`}>{nameOn ? t("Renamed") : t("Name paused")}</span>}
      {iconPill && <span className={`extra-pill ${statusPill(status)}`}>{statusWord(iconPill)}</span>}
    </div>
  );

  if (!renamable) {
    return (
      <header className="extra-inspector-heading items-heading">
        <div>
          <span className="extras-eyebrow">{t("SELECTED ITEM")}</span>
          <div className="items-title-row">
            <h2>{shown}</h2>
          </div>
          {row && <p className="items-subtitle">{t("{name} in the game", { name: shownName })}</p>}
        </div>
        {pills}
      </header>
    );
  }

  const value = draft ?? shown;
  const clean = cleanName(value);
  const error = "error" in clean ? clean.error : refused;
  const cleaned = "name" in clean ? clean.name : "";
  // Unchanged: the name shown now, or the game's own name while nothing is saved.
  const unchanged = cleaned === shown;
  const canSave = !disabled && !error && !unchanged;
  const canCancel = value !== shown;
  const length = [...value.trim()].length;
  function cancel() {
    setDraft(null);
    setRefused("");
  }
  function commit() {
    if (!canSave) return;
    const reason = save(cleaned);
    if (reason) setRefused(reason);
    else cancel();
  }
  return (
    <header className="extra-inspector-heading items-heading editing">
      <div>
        <div className="items-eyebrow-row">
          <span className="extras-eyebrow">{t("SELECTED ITEM")}</span>
          {pills}
        </div>
        <h2 className="sr-only">{shown}</h2>
        <div className="items-name-field">
          <input
            aria-label={t("Item name")}
            value={value}
            spellCheck={false}
            aria-invalid={Boolean(error)}
            aria-describedby={`items-name-count${error ? " items-name-error" : ""}`}
            onChange={(event) => {
              setDraft(event.target.value);
              setRefused("");
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                commit();
              } else if (event.key === "Escape" && canCancel) {
                event.preventDefault();
                event.stopPropagation();
                cancel();
              }
            }}
          />
          <span id="items-name-count" className={`items-name-count ${length > MAX_NAME_CHARS ? "over" : ""}`}>
            {length} / {MAX_NAME_CHARS}
          </span>
        </div>
        {error && (
          <p id="items-name-error" className="items-name-error" role="alert">
            {error}
          </p>
        )}
        <div className="items-name-under">
          <span className="items-subtitle">{t("{name} in the game", { name: shownName })}</span>
          {ITEM_NAMES_BADGE && <ReachBadge kind={ITEM_NAMES_BADGE} items={itemsFileOn()} />}
          <span className="items-name-buttons">
            <button type="button" className="extra-secondary" disabled={!canCancel} onClick={cancel}>
              {t("Cancel")}
            </button>
            <button type="button" className="extra-primary" disabled={!canSave} onClick={commit}>
              {t("Save")}
            </button>
          </span>
        </div>
        {row && (
          <button
            type="button"
            className="extra-text-button items-name-reset"
            disabled={disabled}
            onClick={() => {
              useGame();
              cancel();
            }}
          >
            <ExtraIcon name="undo" size={14} />
            {t(USE_GAME_NAME)}
          </button>
        )}
        <ul className="items-name-notes">
          {itemNameNotes().map((note) => (
            <li key={note} className="items-note">
              {t(note)}
            </li>
          ))}
        </ul>
      </div>
    </header>
  );
}
