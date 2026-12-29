// Extras → Objects: what shows where the hero's reload prop (Doorman's little door) was. ONE
// stored choice (`customization.reload_door`, Rust `deadlock_project::reload_door`): left out
// (the default, and every project saved before the choice), the game's door, or the user's own
// object. Mesh mapping's door line writes the same choice. The node rows follow at the next
// Analyze or build (`reload_doors::apply`). Shown only while the app's answer offers it
// (`ObjectCatalog.reload_door`, switch `RELOAD_DOOR_SWAP`).
// i18n-area: objects
import { useState } from "react";
import type { Project } from "../models";
import { api, basename } from "../api";
import { m, useT } from "../i18n";
import { openFor } from "../dialogs";
import { doorChoice, withDoorChoice, withDoorFit, type ReloadDoorShow } from "../build/reloadDoor";
import { acceptedSource, cleanFit, percentOf, turned, unturned, withScale, withSize, type TurnAxis } from "./objectRows";
import { OBJECT_SCALE_MAX, OBJECT_SCALE_MIN, OBJECT_SOURCE_SUFFIXES, OBJECT_UNSUPPORTED_FILE } from "./objectTypes";
import type { Operate } from "./Objects";
import { rowFailed, useAskedRow } from "../askedRow";

export const DOOR_PREPARE_FAILED = m("Your object file could not be prepared");
const CHOICES: [ReloadDoorShow, string][] = [["left_out", m("Left out")], ["game_door", m("The game's door")], ["own", m("Your own object")]];
const HINTS: Record<ReloadDoorShow, string> = {
  left_out: m("Nothing shows there: the game's door and its glowing outline are left out."),
  game_door: m("The game's door shows, with its glowing outline."),
  own: m("Your object shows where the door was, at a reload and at a parry. The glowing outline is left out."),
};
const TURNS: [TurnAxis, string][] = [["roll", m("⟲ Roll 90°")], ["tip", m("⤒ Tip up 90°")], ["turn", m("⟳ Turn round 90°")]];

const DOOR_ROW = "Reload door";
export function ReloadDoorCard({ project, update, busy, run, fail, shown = true }: {
  project: Project;
  /** The tab it is on is open. */
  shown?: boolean;
  update: (project: Project) => void;
  busy: boolean;
  run: Operate;
  fail: (title: string, error: unknown) => void;
}) {
  const t = useT();
  const [pickError, setPickError] = useState("");
  const show = doorChoice(project);
  const stored = project.customization.reload_door;
  const source = stored?.source ?? "";
  const fit = cleanFit(stored?.fit);
  const percent = percentOf(fit);
  const choose = (next: ReloadDoorShow) => { if (next !== show) update(withDoorChoice(project, undefined, next)); };
  const setFit = (next: typeof fit) => update(withDoorFit(project, next));

  // The help of its failure leads to this card.
  useAskedRow(shown ? DOOR_ROW : null, ".objects-door", () => true);

  async function chooseFile() {
    setPickError("");
    let picked: string | string[] | null = null;
    try {
      picked = await openFor("object-file", { title: t("Choose your object's model file"), multiple: false, directory: false, filters: [{ name: t("Blender, FBX, GLB or glTF"), extensions: [...OBJECT_SOURCE_SUFFIXES] }] });
    } catch (error) {
      fail(m("The file window could not be opened"), error);
      return;
    }
    const path = Array.isArray(picked) ? picked[0] : picked;
    if (!path) return;
    if (!acceptedSource(path)) { setPickError(OBJECT_UNSUPPORTED_FILE); return; }
    const next = withDoorChoice(project, undefined, "own", path);
    update(next);
    await run(DOOR_PREPARE_FAILED, () => api.prepareReloadDoor(next, path).catch((error: unknown) => { rowFailed(DOOR_ROW, "", error); throw error; }), true);
  }

  return (
    <section className="objects-door" aria-labelledby="objects-door-title">
      <h3 id="objects-door-title">{t("Reload door")}</h3>
      <p className="objects-door-lead">{t("What shows at a reload where the hero's little door was.")}</p>
      <div className="objects-seg" role="radiogroup" aria-labelledby="objects-door-title">
        {CHOICES.map(([value, label]) => (
          <button key={value} type="button" role="radio" aria-checked={show === value} className={show === value ? "selected" : undefined} disabled={busy} onClick={() => choose(value)}>{t(label)}</button>
        ))}
      </div>
      <p className="objects-door-hint">{t(HINTS[show])}</p>
      {show === "own" && (
        <>
          <p>
            {source ? <span className="objects-door-file" title={source}>{basename(source)} </span> : <span>{t("Choose your object's file: the build needs it.")} </span>}
            <button type="button" className="extra-secondary" disabled={busy} onClick={() => void chooseFile()}>{source ? t("Change file…") : t("Choose file…")}</button>
          </p>
          {pickError && <p role="alert">{t(pickError)}</p>}
          {source && (
            <>
              <div className="objects-fit-row">
                <span className="objects-fit-label" id="objects-door-size">{t("Size")}</span>
                <span className="objects-seg" role="group" aria-labelledby="objects-door-size">
                  <button type="button" aria-pressed={fit.size !== "keep"} disabled={busy} onClick={() => setFit(withSize(fit, "match"))}>{t("Match the game's object")}</button>
                  <button type="button" aria-pressed={fit.size === "keep"} disabled={busy} onClick={() => setFit(withSize(fit, "keep"))}>{t("Keep my size")}</button>
                </span>
              </div>
              <div className="objects-fit-row">
                <label className="objects-fit-label" htmlFor="objects-door-scale">{t("Adjust size")}</label>
                <span className="objects-percent">
                  <input id="objects-door-scale" aria-label={t("Adjust size percent")} type="number" min={Math.round(OBJECT_SCALE_MIN * 100)} max={Math.round(OBJECT_SCALE_MAX * 100)} step={1} value={percent} disabled={busy}
                    onChange={(e) => { const value = Number(e.target.value); if (value >= OBJECT_SCALE_MIN * 100 && value <= OBJECT_SCALE_MAX * 100) setFit(withScale(fit, value / 100)); }} />
                  %
                </span>
              </div>
              <div className="objects-fit-row">
                <span className="objects-fit-label">{t("Turn")}</span>
                <span className="objects-turns">
                  {TURNS.map(([axis, label]) => (
                    <button key={axis} type="button" className="extra-secondary" disabled={busy} onClick={() => setFit(turned(fit, axis))}>
                      {t(label)}
                      {fit.turns?.[axis] ? <small> ×{fit.turns[axis]}</small> : null}
                    </button>
                  ))}
                  <button type="button" className="extra-text-button" disabled={busy || !fit.turns} onClick={() => setFit(unturned(fit))}>{t("Reset turns")}</button>
                </span>
              </div>
            </>
          )}
        </>
      )}
    </section>
  );
}
