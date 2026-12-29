/** Extras → Effects: recolor the hero's ability and weapon particle effects. The effect list
 * (left), the selected effect's parts with their game and edited color strips (middle) and
 * the editor (right; Simple or Advanced, this page's own switch). Every color calculation is
 * done in Rust: `api.effectPreview` answers what an edit does, and a picked color comes back
 * as the shift to save. Saved as `customization.effect_edits` (effectEdits.ts). The second
 * view of the tab, Replace a file, is the shared replacement library in ExtrasPage. */
// i18n-area: effects
import { useCallback, useEffect, useId, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from "react";
import { m, t, tc, tp, useT } from "../i18n";
import { shownHero, useGameNames } from "../i18n/gameNames";
import { T } from "../i18n/T";
import type { Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { api, errorHelp, errorTranslations } from "../api";
import { shownBackendMessage, shownHelp, shownReason } from "../components/Notifications";
import { ExtraIcon } from "./Icons";
import { ColorPicker } from "./ColorPicker";
import { GradientSlider, percentUnit, shiftUnit } from "./GradientSlider";
import { cssColor, fromHsb, textOn, toHsb } from "./colorMath";
import { OpenSettings } from "../components/OpenSettings";
import { previewError } from "./media";
import { treesKey, useEffectTrees, loadedTrees, readTreesAnew } from "./effectTreesLoad";
import type { AmbientPart, EffectEdit, EffectEditRow, EffectPart, EffectPartGroup, EffectPartSetting, EffectPick, EffectPickRequest, EffectPreview, EffectSiteCounts, EffectTag, EffectTree, Rgb } from "./effectTypes";
import { useHistory } from "../history/useProjectHistory";
import { EFFECTS_GAME_CHANGED, EFFECTS_NOT_LOADED, EFFECTS_UNREAD, EFFECT_UNKNOWN_PREFIX, LIGHT_MAX, LIGHT_MIN, NO_OWN_COLOR_NOTE } from "./effectTypes";
import {
  FACTOR_MAX,
  KIND_TEXT,
  MAX_ROWS,
  MULTIPLIERS,
  MULTIPLIER_MAX,
  MULTIPLIER_MIN,
  PRESETS,
  TAGS,
  BY_NAME,
  OTHER_EFFECTS,
  tagName,
  advancedText,
  byFileName,
  afterStops,
  alsoPartOf,
  changesSomething,
  cleanEdit,
  editKey,
  gameStops,
  groupTrees,
  isFiltering,
  shownGroups,
  type ShownGroup,
  hasShift,
  hexOf,
  isReplaced,
  mainIndex,
  partUnreached,
  partUsers,
  type PartUser,
  matches,
  reachText,
  replacedPaths,
  replacementConflicts,
  replacementOf,
  rememberMode,
  rowActive,
  rowOf,
  sameRgb,
  savedMode,
  savedRows,
  stripBackground,
  stripText,
  tagCounts,
  toByte,
  toUnit,
  treeNames,
  treeSwatches,
  unreachedReason,
  withColor,
  withEdit,
  withEnabled,
  withPart,
  leftOut,
  sharedLeftOut,
  alsoUsedReach,
  withPick,
  withRows,
  withoutRow,
  withoutShift,
  hiddenParts,
  ownSizeText,
  partSetting,
  withPartSetting,
  ambientNote,
  withAmbientHidden,
  ambientList,
  shownPartEffects,
  withPartEffectsShown,
  withPartEffectsHidden,
  partEffectsHidden,
  partEffectsApply,
  partGroupKept,
  joinAnd,
  type EffectsMode,
  type StripStop,
} from "./effectEdits";
import { EffectPlayer, desktopBridge, type PlayerBridge } from "./EffectPlayer";
import { closed, nameList, sentences } from "../build/words";
import "./effects.css";
import { Explain, useExplanations } from "../studio/Explanations";
import { showAlsoUsed, showEffectGroup, showGroupNote, showPartEffectText, showPartKind, showPartNote, showPickText, showStripRole, shownTreeName } from "./effectTexts";
import { ReachBadge } from "../components/ReachBadge";
import { rowBadge } from "../components/reach";
import { useConfirmBox } from "./confirmBox";
import { useRoomToBar } from "./roomToBar";
import { showListNote } from "./viewOnlyReasons";

/** The badge of an effect (reach table, `effect_edits`): "Every hero" when one of the game's records that use it
 * is every hero's, "Also used" when the game's data names other users, else none. */
export const effectBadge = (tree: Pick<EffectTree, "also_used_by">) => {
  if (!tree.also_used_by) return null;
  return rowBadge("effect_edits", tree.also_used_by.records.some((record) => record.kind === "every_hero") ? "every-hero" : "proven");
};
/** Whether an effect's other users include another hero: a game record of kind `hero` (an ability other heroes
 * hold). Items, other game data and the parent effects of `effects` are not heroes, so without such a record the
 * "Also used" badge speaks of other places (`ALSO_USED_ELSEWHERE`), not of other heroes. */
export const effectUsersAreHeroes = (tree: Pick<EffectTree, "also_used_by">) => Boolean(tree.also_used_by?.records.some((record) => record.kind === "hero"));

/** The desktop app's player bridge (null outside it: the page shows the strips only). */
let defaultBridge: PlayerBridge | null | undefined;
const appBridge = () => (defaultBridge === undefined ? (defaultBridge = desktopBridge()) : defaultBridge);

export type EffectsView = "colors" | "replace";
/** The end of the "Also used by" note: whether the change shows there (shared parts left out keep the game's look). */
const ALSO_USED = {
  shows: m("Your change shows there too."),
  kept: m("The parts they share with this effect lie outside the hero's own folders and stay as the game has them unless you tick them in Advanced."),
  partly: m("Your change shows there too where the game uses the same parts; parts outside the hero's own folders stay as the game has them unless you tick them in Advanced."),
} as const;
/** Who else uses a part outside the hero's folders (`partUsers`), as one phrase each; joined in the sentence. */
const PART_USERS: Record<PartUser, string> = { heroes: m("other heroes"), items: m("items"), other: m("other game effects"), data: m("other game data") };
const OUTSIDE_TEXT = {
  left: m("Left out: {users} use this part too, so it keeps the game's look. Ticking it changes it for them too."),
  "left-simple": m("Left out: {users} use this part too, so it keeps the game's look (Advanced can include it)."),
  included: m("Included: {users} use this part too, and your change shows on theirs as well."),
} as const;
const OUTSIDE_ALONE = {
  left: m("Left out: this part lies outside the hero's own folders, so it keeps the game's look. No other user of it is known; ticking it changes it wherever the game uses it."),
  "left-simple": m("Left out: this part lies outside the hero's own folders, so it keeps the game's look (Advanced can include it)."),
  included: m("Included: this part lies outside the hero's own folders. No other user of it is known; your change shows wherever the game uses it."),
} as const;
const ITEM_REACH = m("An item's effect shows on every hero who buys the item.");
/** Why a part outside the hero's folders is left out or what including it does, true for what the game's data
 * names: other heroes, items (shown on every hero who buys one), other game effects, other game data, or no one. */
function outsideText(users: PartUser[], state: keyof typeof OUTSIDE_TEXT): string {
  if (!users.length) return t(OUTSIDE_ALONE[state]);
  const text = t(OUTSIDE_TEXT[state], { users: joinAnd(users.map((u) => t(PART_USERS[u]))) });
  return users.includes("items") ? sentences(text, t(ITEM_REACH)) : text;
}
/** The page's own notice (kept English in state, drawn translated). */
const TOO_MANY_EFFECTS = `At most ${MAX_ROWS} effects can be changed. Reset one before changing another.`;
const fold = (value: string) => value.toLowerCase();
/** A group's name as shown: the catalog's through `showEffectGroup` (ability names as they come); the
 * page's own group for unknown ones translated. */
const shownName = (group: { key: string; name: string }) => (group.key ? showEffectGroup(group) : group.name === OTHER_EFFECTS ? t(OTHER_EFFECTS) : group.name);
const unit = (rgb: Rgb) => toUnit(rgb);

/** Edit colors | Replace a file (the old Effects library). Shown above both views. */
export function EffectsViewSwitch({ view, setView }: { view: EffectsView; setView: (view: EffectsView) => void }) {
  const t = useT();
  return (
    <div className="effects-view-switch" role="radiogroup" aria-label={t("Effects view")}>
      {(["colors", "replace"] as const).map((key) => (
        <button key={key} type="button" role="radio" data-view={key} aria-checked={view === key} onClick={() => setView(key)}>
          {key === "colors" ? t("Edit colors") : t("Replace a file")}
        </button>
      ))}
    </div>
  );
}

/** The Replace a file view's bar: the switch, and the files that also belong to a recolored effect. */
export function EffectsReplaceBar({ project, revision, view, setView }: { project: Project; revision: number; view: EffectsView; setView: (view: EffectsView) => void }) {
  const t = useT();
  const conflicts = replacementConflicts(project, loadedTrees(treesKey(project, revision)));
  return (
    <div className="effects-replace-bar">
      <div className="effects-replace-bar-row">
        <EffectsViewSwitch view={view} setView={setView} />
        <p><T text="Replace one of the hero's effect files with your own compiled <code>.vpcf_c</code>." /></p>
      </div>
      {conflicts.length > 0 && (
        <div className="effects-conflict" role="note">
          <ExtraIcon name="warning" size={16} />
          <div>
            <strong>{t("Also in a recolored effect")}</strong>
            <ul>
              {conflicts.map((c) => (
                <li key={`${c.tree.target}:${c.path}`}>
                  <T text="Your file is used for <b>{part}</b>; the color edit of <b>{effect}</b> changes that effect's other parts." tags={{ b: (chunk) => <b>{chunk}</b> }} values={{ part: c.part, effect: c.tree.name || c.tree.label }} />
                </li>
              ))}
            </ul>
          </div>
        </div>
      )}
    </div>
  );
}

export interface EffectsProps {
  project: Project;
  update: (project: Project) => void;
  disabled: boolean;
  catalog: ComponentCatalog | null;
  discovering: boolean;
  canDiscover: boolean;
  canReload: boolean;
  reload: () => void;
  openSetup?: () => void;
  revision: number;
  hero: string;
  view: EffectsView;
  setView: (view: EffectsView) => void;
  /** The moving preview's bridge: omitted, the desktop app's; null, no player (strips only). */
  playerBridge?: PlayerBridge | null;
}

interface PreviewRequest {
  target: string;
  edit: EffectEdit;
  pick?: EffectPickRequest;
  /** The user's chosen main color (sent on every call; the answer's `main` follows it). */
  main?: Rgb | null;
}
const frame = (callback: () => void) =>
  typeof requestAnimationFrame === "function" ? requestAnimationFrame(callback) : (setTimeout(callback, 16) as unknown as number);
const cancelFrame = (handle: number) =>
  typeof cancelAnimationFrame === "function" ? cancelAnimationFrame(handle) : clearTimeout(handle);

/** `api.effectPreview` at most once per animation frame; the latest request's answer wins.
 * A pick's answer is handed to `picked` (which saves its shift) even when a newer request
 * without a pick followed it. */
function usePreviewer(project: Project, picked: (request: PreviewRequest, pick: EffectPick) => void) {
  const [answer, setAnswer] = useState<{ key: string; preview: EffectPreview } | null>(null);
  const [error, setError] = useState<{ target: string; cause: unknown; reload: boolean; n: number } | null>(null);
  const projectRef = useRef(project);
  projectRef.current = project;
  const pickedRef = useRef(picked);
  pickedRef.current = picked;
  const pending = useRef<PreviewRequest | null>(null);
  const scheduled = useRef(false);
  const handle = useRef(0);
  const seq = useRef(0);
  const lastPick = useRef(0);
  const flush = useCallback(() => {
    scheduled.current = false;
    const request = pending.current;
    pending.current = null;
    if (!request) return;
    const n = ++seq.current;
    api.effectPreview(projectRef.current, request.target, cleanEdit(request.edit), request.pick ?? null, request.main ?? null).then(
      (preview) => {
        let shown = request.edit;
        if (request.pick && preview.pick && n > lastPick.current) {
          lastPick.current = n;
          shown = withPick(request.edit, preview.pick);
          pickedRef.current(request, preview.pick);
        }
        if (n !== seq.current) return;
        setAnswer({ key: editKey(request.target, shown, request.main), preview });
        setError(null);
      },
      (cause) => {
        const message = previewError(cause);
        // The backend's effect list was lost or is stale (another hero, Reload assets, a game update).
        const reload = message === EFFECTS_NOT_LOADED || message === EFFECTS_GAME_CHANGED || message.startsWith(EFFECT_UNKNOWN_PREFIX);
        if (n === seq.current) setError({ target: request.target, cause, reload, n });
      },
    );
  }, []);
  const request = useCallback(
    (next: PreviewRequest) => {
      const waiting = pending.current;
      // A pick still waiting is not dropped by a plain request for the same effect.
      pending.current = waiting?.pick && !next.pick && fold(waiting.target) === fold(next.target) ? { ...next, pick: waiting.pick } : next;
      if (!scheduled.current) {
        scheduled.current = true;
        handle.current = frame(flush);
      }
    },
    [flush],
  );
  // A request still waiting for its frame is dropped when the page goes away.
  useEffect(
    () => () => {
      if (scheduled.current) cancelFrame(handle.current);
      scheduled.current = false;
      pending.current = null;
    },
    [],
  );
  return { answer, error, request };
}

/** What the page shows before any answer (and for an edit that changes nothing): the game's colors. */
function identity(tree: EffectTree): EffectPreview {
  return {
    target: tree.target,
    edit: { hue: 0, saturation: 1, brightness: 1, excluded: [], shared: [], colors: [], size: 1, glow: 1, opacity: 1 },
    parts: tree.parts.map((part) => ({
      path: part.path,
      excluded: part.outside_hero,
      left_out: part.outside_hero ? ("shared" as const) : null,
      strips: part.strips.map((strip) => ({
        id: strip.id,
        kind: strip.kind,
        role: strip.role,
        stops: strip.stops.map((s) => ({ position: s.position, alpha: s.alpha, before: s.rgb, before_hex: s.hex, after: s.rgb, after_hex: s.hex, slot: s.slot, rule: "unchanged" as const })),
      })),
      multipliers: [],
      hidden: false,
      controls: [],
    })),
    palette: tree.palette.map((s) => ({ before: s.rgb, before_hex: s.hex, after: s.rgb, after_hex: s.hex })),
    main: tree.main ? { before: tree.main.rgb, before_hex: tree.main.hex, after: tree.main.rgb, after_hex: tree.main.hex } : null,
    changed: { colors: 0, multiplied: 0, not_multiplied: 0, hidden: 0, part_settings: 0 },
  };
}

type Draft = { edit: EffectEdit; main: Rgb | null };

export function Effects({ project, update, disabled, catalog, discovering, canDiscover, canReload, reload, openSetup, revision, hero, view, setView, playerBridge }: EffectsProps) {
  const t = useT();
  const short = useExplanations()[0] === "short";
  const stageNote = <Explain label={t("Selected effect")}><p>{t("Each part shows the game's colors and yours, so you can see what follows your color.")}</p></Explain>;
  // The game's names in the interface language: the search and the names below follow them.
  const gameNames = useGameNames();
  const bridge = playerBridge === undefined ? appBridge() : playerBridge;
  const projectRef = useRef(project);
  // The list's box ends above the page's foot bar; its rows scroll inside it.
  const listBox = useRef<HTMLElement>(null);
  useRoomToBar(listBox);
  projectRef.current = project;
  const updateRef = useRef(update);
  updateRef.current = update;
  const [attempt, setAttempt] = useState(0);
  const key = catalog ? treesKey(project, revision) : null;
  const halfRead = catalog?.unread ? catalog : null;
  const trees = useEffectTrees(project, key, Boolean(catalog) && !discovering && !disabled, attempt, halfRead);
  const data = trees.data;
  const [mode, setModeState] = useState<EffectsMode>(savedMode);
  const setMode = (next: EffectsMode) => { setModeState(next); rememberMode(next); };
  const advanced = mode === "advanced";
  const [query, setQuery] = useState("");
  const [tags, setTags] = useState<EffectTag[]>([]);
  const [changedOnly, setChangedOnly] = useState(false);
  const [selected, setSelected] = useState("");
  const [drafts, setDrafts] = useState<Record<string, Draft>>({});
  const [picked, setPicked] = useState<{ target: string; color: [number, number, number] } | null>(null);
  const [pickInfo, setPickInfo] = useState<{ target: string; pick: EffectPick } | null>(null);
  const [swatch, setSwatch] = useState<{ target: string; index: number } | null>(null);
  const confirm = useConfirmBox();
  // The page's own notice, kept English (only one kind today) and drawn translated.
  const [notice, setNotice] = useState("");
  /** Folded groups the user opened. */
  const [opened, setOpened] = useState<ReadonlySet<string>>(() => new Set());
  useEffect(() => { setDrafts({}); setPicked(null); setPickInfo(null); setSelected(""); setSwatch(null); setOpened(new Set()); }, [project.id, project.original_model]);

  const active = Boolean(project.customization.enabled);
  const rows = savedRows(project);
  const filter = { query, tags, changedOnly };
  const all = data?.trees ?? [];
  // An answer without effects for a hero that has effect files (or whose effect files could not be listed) is no hero
  // without effects: the game's files were changing while they were read.
  const unread = Boolean(data) && !all.length && (Boolean(catalog?.effects.length) || Boolean(catalog?.warnings.some((w) => w.startsWith("effects discovery:"))));
  const visible = useMemo(() => all.filter((tree) => matches(tree, filter, rows)), [all, query, tags, changedOnly, rows, gameNames]); // eslint-disable-line react-hooks/exhaustive-deps
  const filtering = isFiltering(filter);
  const grouped = useMemo(() => (data ? groupTrees(data, visible, filtering) : []), [data, visible, filtering]);
  const groups = shownGroups(grouped, opened, filtering, rows, selected);
  const counts = useMemo(() => tagCounts(all, filter, rows), [all, query, tags, changedOnly, rows, gameNames]); // eslint-disable-line react-hooks/exhaustive-deps
  const names = useMemo(() => treeNames(data), [data, gameNames]); // eslint-disable-line react-hooks/exhaustive-deps
  const flat = groups.flatMap((g) => g.trees);
  const tree = all.find((tid) => fold(tid.target) === fold(selected)) ?? flat[0] ?? null;
  const target = tree?.target ?? "";
  const replaced = replacedPaths(project);

  /** The edit and main colour shown for a tree: the page's draft while it agrees with the
   * saved row (a draft also keeps parts left out and a chosen main colour that change
   * nothing yet), else the saved row. */
  function shownFor(tid: string): Draft {
    const row = rowOf(savedRows(projectRef.current), tid);
    const draft = drafts[fold(tid)];
    if (draft) {
      const kept = changesSomething(draft.edit) ? JSON.stringify(cleanEdit(draft.edit)) : null;
      const saved = row ? JSON.stringify(cleanEdit(row.edit ?? {})) : null;
      if (kept === saved) return draft;
    }
    return { edit: row?.edit ?? {}, main: row?.main ?? null };
  }
  const shown = tree ? shownFor(tree.target) : { edit: {}, main: null };
  const shownRef = useRef<(tid: string) => Draft>(shownFor);
  shownRef.current = shownFor;
  const edit = shown.edit;

  function commit(tid: string, next: EffectEdit, main: Rgb | null = shownRef.current(tid).main) {
    setDrafts((d) => ({ ...d, [fold(tid)]: { edit: next, main } }));
    setNotice("");
    const current = projectRef.current;
    const before = savedRows(current);
    if (!rowOf(before, tid) && before.length >= MAX_ROWS && changesSomething(next)) {
      setNotice(TOO_MANY_EFFECTS);
      return;
    }
    const after = withEdit(before, tid, next, main);
    if (JSON.stringify(after) === JSON.stringify(before)) return;
    const project2 = withRows(current, after, changesSomething(next));
    projectRef.current = project2;
    updateRef.current(project2);
  }
  const previewer = usePreviewer(project, (request, pick) => {
    commit(request.target, withPick(shownRef.current(request.target).edit, pick));
    setPickInfo({ target: request.target, pick });
  });
  const currentKey = tree ? editKey(tree.target, edit, shown.main) : "";
  const neutralEdit = !changesSomething(edit);
  const [previewRetry, setPreviewRetry] = useState(0);
  useEffect(() => {
    if (!tree || neutralEdit) return;
    if (previewer.answer?.key === currentKey) return;
    previewer.request({ target: tree.target, edit, main: shown.main });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key stands for the edit; new trees or Try again ask again
  }, [currentKey, neutralEdit, tree?.target, trees.answers, previewRetry]);
  // A failed preview: the picked color was not saved; when the backend lost its effect index,
  // ask for the trees again once (the preview follows when they arrive).
  const reloadedFor = useRef("");
  // The player was refused for want of the backend's list: ask for the trees once per list key (the player
  // plays again on their answer). The page may show a kept list while the backend has none (after Open…).
  const playerAsked = useRef("");
  const playerUnlisted = useCallback(() => {
    if (!key || playerAsked.current === key) return;
    playerAsked.current = key;
    setAttempt((v) => v + 1);
  }, [key]);
  useEffect(() => {
    const failure = previewer.error;
    if (!failure) return;
    setPicked(null);
    if (failure.reload && reloadedFor.current !== currentKey) {
      reloadedFor.current = currentKey;
      setAttempt((v) => v + 1);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- once per failure
  }, [previewer.error]);
  function retryPreview() {
    setPicked(null);
    setAttempt((v) => v + 1);
    setPreviewRetry((v) => v + 1);
  }
  const preview = useMemo(
    () => (!tree ? null : !neutralEdit && previewer.answer && fold(previewer.answer.preview.target) === fold(tree.target) ? previewer.answer.preview : identity(tree)),
    [tree, neutralEdit, previewer.answer],
  );
  const stale = Boolean(tree && !neutralEdit && previewer.answer?.key !== currentKey);
  const previewFailed = previewer.error && tree && fold(previewer.error.target) === fold(tree.target) ? shownReason(previewer.error.cause) : "";

  function select(tid: string) {
    if (fold(tid) === fold(target)) return;
    setSelected(tid);
    setPicked(null);
    setNotice("");
    confirm.setOpen(false);
  }
  function pick(color: [number, number, number]) {
    if (!tree) return;
    setPicked({ target: tree.target, color });
    previewer.request({ target: tree.target, edit, pick: { color: toByte(color), main: shown.main }, main: shown.main });
  }
  function clearPick() {
    setPicked(null);
    setPickInfo(null);
  }
  function resetEffect() {
    if (!tree) return;
    setDrafts((d) => { const { [fold(tree.target)]: _drop, ...rest } = d; return rest; });
    clearPick();
    const current = projectRef.current;
    const next = withRows(current, withoutRow(savedRows(current), tree.target), false);
    projectRef.current = next;
    update(next);
  }
  function resetAll() {
    setDrafts({});
    clearPick();
    confirm.setOpen(false);
    update(withRows(projectRef.current, [], false));
  }
  function setIncluded(value: boolean) {
    if (!tree) return;
    update(withRows(projectRef.current, withEnabled(savedRows(projectRef.current), tree.target, value), value));
  }
  function chooseMain(index: number) {
    if (!tree) return;
    const rgb = tree.palette[index]?.rgb;
    if (!rgb) return;
    const main = tree.main && sameRgb(tree.main.rgb, rgb) ? null : ([...rgb] as Rgb);
    const yours = yoursMain;
    commit(tree.target, edit, main);
    // Keep the color the user made the old main color: the new one becomes it.
    if (hasShift(edit) && yours) previewer.request({ target: tree.target, edit, pick: { color: yours, main }, main });
  }

  const row = tree ? rowOf(rows, tree.target) : null;
  const mainAt = tree ? mainIndex(tree, shown.main) : null;
  const gameMain = tree && mainAt !== null ? tree.palette[mainAt]?.rgb ?? tree.main?.rgb ?? null : null;
  // The answer's `main` follows the chosen main color (sent with every preview).
  const yoursMain = !neutralEdit && preview?.main ? preview.main.after : gameMain;
  const pickerValue = picked && tree && fold(picked.target) === fold(tree.target) ? picked.color : unit(yoursMain ?? [128, 128, 128]);
  const info = pickInfo && tree && fold(pickInfo.target) === fold(tree.target) && hasShift(edit) ? pickInfo.pick : null;
  const conflicts = tree ? tree.parts.filter((p) => isReplaced(replaced, p.path)) : [];

  // Effects of hero parts the replacement model removes: asked once the trees are here, again
  // only when the model, its mapping, the hero's kept pieces or the loaded assets change. A
  // failure shows no note.
  const modelOn = partEffectsApply(project);
  const ambientKey = data && key && modelOn && project.dmx ? JSON.stringify([key, project.dmx, project.meshes ?? {}, project.mesh_pieces ?? {}]) : "";
  const [ambient, setAmbient] = useState<{ key: string; parts: AmbientPart[] }>({ key: "", parts: [] });
  useEffect(() => {
    if (!ambientKey) return;
    let live = true;
    Promise.resolve()
      .then(() => api.ambientEffects(projectRef.current))
      .then((parts) => { if (live) setAmbient({ key: ambientKey, parts: Array.isArray(parts) ? parts : [] }); }, () => undefined);
    return () => { live = false; };
  }, [ambientKey]);
  const ambientShown = ambientKey && ambient.key === ambientKey ? ambientNote(all, ambient.parts, rows, active) : null;
  function setAmbientHidden(hide: boolean) {
    if (!ambientShown) return;
    const targets = new Set(ambientShown.effects.map((e) => fold(e.tree.target)));
    setDrafts((d) => Object.fromEntries(Object.entries(d).filter(([k]) => !targets.has(k))));
    setNotice("");
    const next = withAmbientHidden(projectRef.current, ambientShown.effects, hide);
    projectRef.current = next;
    updateRef.current(next);
  }
  // Effects on a part of the hero (a jetpack's fire): hidden with a replacement model unless turned on.
  const partGroups = modelOn ? data?.part_groups ?? [] : [];
  // Shown by default when Mesh mapping keeps the hero's part; a saved choice is used as saved.
  const shownParts = new Set(partGroups.flatMap((g) => shownPartEffects(project, g)).map(fold));
  const hiddenGroup = tree ? partGroups.find((g) => g.effects.some((e) => fold(e.target) === fold(tree.target) && !shownParts.has(fold(e.target)))) : undefined;
  // What a build hides of the selected effect by default: the moving preview plays that, and Advanced says so.
  const defaultHidden = tree && hiddenGroup ? partEffectsHidden(project, data, tree.target) : [];
  const byDefault = hiddenGroup ? { group: showPartEffectText(hiddenGroup.name), parts: new Set(defaultHidden.map(fold)) } : undefined;
  // Parts outside the hero's folders that keep the game's look (a part the mod hides by default is not one).
  const sharedKept = tree ? sharedLeftOut(tree, edit).filter((p) => !byDefault?.parts.has(fold(p.path))).length : 0;
  function setPartEffects(group: EffectPartGroup, targets: string[], shown: boolean) {
    const next = withPartEffectsShown(projectRef.current, targets, shown, group);
    if (next === projectRef.current) return;
    projectRef.current = next;
    updateRef.current(next);
  }

  // ── States of the list ──
  // In Full the notes stand under the list; in Short their "?" end the last tag's line and the list's title line.
  const tagsNote = TAGS.reduce((sum, tag) => sum + (counts.get(tag.key) ?? 0), 0) > visible.length ? <Explain label={t("Show only")}><p className="effects-list-note">{t("An effect can have more than one tag, so these numbers can add up to more than the list holds.")}</p></Explain> : null;
  const listNote = data && all.length > 0 ? <Explain label={t("Effects")}><p className="effects-list-note">{t("Effects from {hero}'s own folders, grouped by ability.", { hero: shownHero(data.hero_name) || hero })}</p></Explain> : null;
  const tryAgain = <button type="button" className="extra-secondary" onClick={() => { if (key) readTreesAnew(key, halfRead, trees.error); setAttempt((v) => v + 1); }}>{t("Try again")}</button>;
  function listBody() {
    if (discovering) return <div className="color-list-empty" role="status"><span className="extra-spinner" /><strong>{t("Finding {hero}'s assets", { hero })}</strong><p>{t("Reading icons, sounds and effects from your game archive.")}</p></div>;
    if (!catalog) return (
      <div className="color-list-empty">
        <ExtraIcon name="sparkles" size={28} />
        <strong>{canDiscover ? t("Load your character's assets") : t("Connect your game to get started")}</strong>
        <p>{canDiscover ? t("The hero's effects come from your game files. Your saved effect colors are kept.") : t("Choose the original game VPK in Settings, then return here.")}</p>
        {canDiscover ? (
          <button className="extra-primary" onClick={reload} disabled={disabled || !canReload}>{t("Load character assets")}<ExtraIcon name="arrow" size={16} /></button>
        ) : openSetup && <button className="extra-primary" onClick={openSetup}>{t("Open Settings")}<ExtraIcon name="arrow" size={16} /></button>}
      </div>
    );
    if (trees.status === "loading" || trees.status === "idle") return (
      <div className="color-list-empty" role="status">
        <span className="extra-spinner" />
        <strong>{t("Reading {hero}'s effects…", { hero })}</strong>
        <p>{t("The first time, every effect and its parts are read from your game files; this takes a few seconds.")}</p>
        {trees.status === "loading" && <button type="button" className="extra-secondary" onClick={() => void api.cancel().catch(() => undefined)}>{t("Cancel")}</button>}
      </div>
    );
    if (trees.status === "cancelled") return (
      <div className="color-list-empty">
        <ExtraIcon name="pause" size={24} />
        <strong>{t("Effects not loaded")}</strong>
        <p>{(trees.error as { kind?: string })?.kind === "busy" ? t("Another operation was running. Load them again when it is done.") : t("Loading was cancelled.")}</p>
        <button type="button" className="extra-secondary" onClick={() => setAttempt((v) => v + 1)}>{t("Load effects")}</button>
      </div>
    );
    if (trees.status === "failed") {
      const help = errorHelp(trees.error);
      const message = previewError(trees.error);
      // Drawn in the interface language when the backend sent it; the reload hint reads the English.
      const translations = errorTranslations(trees.error), shown = shownHelp(help, translations);
      const reloadHint = message === EFFECTS_UNREAD || /reload assets|load this character/i.test(`${message} ${help?.steps.join(" ") ?? ""} ${(trees.error as { code?: string })?.code ?? ""}`) || /EFFECTS_(NOT_LOADED|GAME_CHANGED)/.test(JSON.stringify(trees.error ?? ""));
      // The title line, then the help as the error notice draws it (cause, What to do, the steps), each
      // sentence closed: a backend title or step may come without its stop (a Chinese one with the
      // Chinese stop, an English one, not translated, with its own).
      const stop = (text: string) => closed(text, /[㐀-鿿][”’）]*$/.test(text) ? tc("sentence end", ".") : ".");
      return (
        <div className="color-list-empty">
          <div className="effects-error" role="alert">
            <p className="effects-error-line"><strong>{t("The effects could not be read.")}</strong> {stop(shownBackendMessage(message, translations))}</p>
            {shown && (shown.cause || shown.steps.length > 0) && <div className="effects-error-help">
              {shown.cause && <p className="effects-error-cause">{stop(shown.cause)}</p>}
              {shown.steps.length > 0 && <><p className="effects-error-title">{t("What to do")}</p><ol>{shown.steps.map((step, index) => <li key={help?.steps[index] ?? step}>{stop(step)}</li>)}</ol></>}
            </div>}
          </div>
          <div className="row-actions">
            {tryAgain}
            <OpenSettings error={trees.error} open={openSetup} className="extra-secondary" />
            {reloadHint && <button type="button" className="extra-secondary" disabled={disabled || !canReload} onClick={reload}>{t("Reload assets")}</button>}
          </div>
        </div>
      );
    }
    if (unread) return (
      <div className="color-list-empty">
        <div className="effects-error" role="alert">
          <p className="effects-error-line"><strong>{t("The effects could not be read.")}</strong> {t("The game's files may have been changing, for example during an update. Read them again when the update is done.")}</p>
        </div>
        {/* The page's own list of effect files is empty too: only Reload assets reads that one. */}
        {catalog.effects.length ? tryAgain : <button type="button" className="extra-secondary" disabled={disabled || !canReload} onClick={reload}>{t("Reload assets")}</button>}
      </div>
    );
    if (!all.length) return <div className="color-list-empty"><ExtraIcon name="sparkles" size={24} /><strong>{t("No effects found")}</strong><p>{t("{hero} has no particle effects this page can recolor in this game version.", { hero: shownHero(data?.hero_name ?? "") || hero })}</p></div>;
    if (!flat.length && !groups.some((g) => g.hidden)) return (
      <div className="color-list-empty">
        <ExtraIcon name="search" size={24} />
        <strong>{changedOnly && !query && !tags.length ? t("No changed effects yet") : t("No matching effects")}</strong>
        <p>{changedOnly && !query && !tags.length ? t("Choose an effect and give it a color.") : t("Try another name or clear your filters.")}</p>
        <button type="button" className="extra-secondary" onClick={() => { setQuery(""); setTags([]); setChangedOnly(false); }}>{t("Show all effects")}</button>
      </div>
    );
    const toggleGroup = (key: string) => setOpened((list) => { const next = new Set(list); if (next.has(key)) next.delete(key); else next.add(key); return next; });
    return <EffectList groups={groups} rows={rows} active={active} selected={tree?.target ?? ""} select={select} toggleGroup={toggleGroup} />;
  }

  return (
    <div id="extras-panel" role="tabpanel" aria-labelledby="extras-tab-effects" className="colors-studio effects-studio">
      <header className="colors-head">
        <div>
          <h2>{t("Effects")}</h2>
          <p>{t("Recolor and adjust the hero's ability and weapon effects")}{data && !unread ? ` · ${tp(all.length, { one: "{count} effect from your game", other: "{count} effects from your game" })}${catalog ? ` ${t("({files})", { files: tp(catalog.effects.length, { one: "{count} file on Replace a file", other: "{count} files on Replace a file" }) })}` : ""}` : ""}</p>
        </div>
        <EffectsViewSwitch view={view} setView={setView} />
        <span className="color-picker-spacer" />
        {rows.length > 0 && <span className="color-count">{tp(rows.length, { one: "{count} changed", other: "{count} changed" })}</span>}
        <span className="color-reset-all" onKeyDown={confirm.onKeyDown}>
          <button type="button" ref={confirm.opener} className="extra-text-button" disabled={disabled || !rows.length} aria-expanded={confirm.open} onClick={() => confirm.setOpen(!confirm.open)}>{t("Reset all…")}</button>
          {confirm.open && (
            <div className="color-confirm" role="dialog" tabIndex={-1} aria-label={t("Reset all effects")}>
              <p>{rows.length === 1 ? t("Remove your changes from the one effect you changed? It keeps the game's colors and sizes. Files you replaced stay.") : tp(rows.length, { other: "Remove your changes from all {count} effects? They keep the game's colors and sizes. Files you replaced stay." })}</p>
              <div className="row-actions">
                <button type="button" className="studio-action-box color-confirm-remove" onClick={resetAll}>{t("Reset all")}</button>
                <button type="button" className="studio-action-box" autoFocus onClick={confirm.cancel}>{t("Cancel")}</button>
              </div>
            </div>
          )}
        </span>
      </header>
      {data && data.warnings.length > 0 && (
        <details className="effects-warnings">
          <summary><ExtraIcon name="warning" size={15} />{t("Notes about these effects ({count})", { count: data.warnings.length })}</summary>
          {data.warnings.map((w, i) => <p key={i}>{showListNote(w)}</p>)}
        </details>
      )}
      {ambientShown && (() => {
        const count = ambientShown.effects.reduce((n, e) => n + e.parts.length, 0);
        const effects = ambientList(ambientShown.effects);
        const name = shownHero(data?.hero_name ?? "") || hero;
        return (
          <div className={`effects-ambient-note ${ambientShown.hidden ? "done" : ""}`} role="status">
            <p>
              {ambientShown.hidden
                ? tp(count, { one: "{count} effect part that hung from a part of {hero} your replacement model leaves out is hidden: {effects}.", other: "{count} effect parts that hung from parts of {hero} your replacement model leaves out are hidden: {effects}." }, { hero: name, effects })
                : tp(count, { one: "Your replacement model leaves out the part of {hero} that {count} effect part hangs from, so it would float where that part was: {effects}.", other: "Your replacement model leaves out the parts of {hero} that {count} effect parts hang from, so they would float where those parts were: {effects}." }, { hero: name, effects })}
            </p>
            <button type="button" className="extra-secondary" disabled={disabled} onClick={() => setAmbientHidden(!ambientShown.hidden)}>
              {ambientShown.hidden ? t("Show them again") : t("Hide them")}
            </button>
          </div>
        );
      })()}
      {partGroups.map((group) => {
        const allOn = group.effects.every((e) => shownParts.has(fold(e.target)));
        const name = showPartEffectText(group.name);
        const kept = partGroupKept(project, group);
        return (
          <div key={group.id} className="effects-ambient-note effects-part-group" role="group" aria-label={name}>
            <div className="effects-part-group-text">
              <strong>{name}</strong>
              <p>{kept ? t("Shown by default: Mesh mapping keeps this part of the hero. Turn off any of them to hide it in your mod.") : t("Hidden by default in a mod with a replacement model, which has no such part. Turn on any of them to keep it as the game has it.")}</p>
              <div className="effects-part-group-switches">
                {group.effects.map((effect) => {
                  const on = shownParts.has(fold(effect.target));
                  return (
                    <button key={effect.target} type="button" role="switch" aria-checked={on} className="sounds-filter" disabled={disabled} onClick={() => setPartEffects(group, [effect.target], !on)}>
                      {showPartEffectText(effect.label)}
                    </button>
                  );
                })}
              </div>
            </div>
            <button type="button" className="extra-secondary" disabled={disabled} onClick={() => setPartEffects(group, group.effects.map((e) => e.target), !allOn)}>
              {allOn ? t("Turn all off") : t("Turn all on")}
            </button>
          </div>
        );
      })}
      <div className="colors-grid">
        <section ref={listBox} className="color-list effects-list" aria-label={t("Effects")}>
          <div className="color-list-head">
            {short && listNote ? <span className="color-list-title"><h3>{t("Effects")}</h3>{listNote}</span> : <h3>{t("Effects")}</h3>}
            <div className="color-segmented small" role="radiogroup" aria-label={t("Show effects")}>
              <button type="button" role="radio" aria-checked={!changedOnly} onClick={() => setChangedOnly(false)}>{t("All {count}", { count: all.length })}</button>
              <button type="button" role="radio" aria-checked={changedOnly} onClick={() => setChangedOnly(true)}>{t("Changed {count}", { count: rows.length })}</button>
            </div>
          </div>
          <div className="extras-search color-search">
            <ExtraIcon name="search" size={16} />
            <input aria-label={t("Search effects")} placeholder={t("Search effects…")} value={query} onChange={(e) => setQuery(e.target.value)} />
            {query && <button aria-label={t("Clear search")} onClick={() => setQuery("")}><ExtraIcon name="close" size={14} /></button>}
          </div>
          <div className="effects-tags" role="group" aria-label={t("Show only")}>
            {TAGS.map((tag, index) => {
              const chip = (
                <button key={tag.key} type="button" className="sounds-filter" aria-pressed={tags.includes(tag.key)} onClick={() => setTags((list) => (list.includes(tag.key) ? list.filter((tid) => tid !== tag.key) : [...list, tag.key]))}>
                  <i className={`sounds-dot ${tag.key}`} aria-hidden="true" />
                  {tagName(tag.label)}
                  <small>{counts.get(tag.key) ?? 0}</small>
                </button>
              );
              // Short: the numbers' "?" stays beside the last tag, on its line.
              return short && tagsNote && index === TAGS.length - 1 ? <span key={tag.key} className="effects-tag-last">{chip}{tagsNote}</span> : chip;
            })}
          </div>
          {listBody()}
          {!short && <>{tagsNote}{listNote}</>}
        </section>
        <section className="color-view effects-view" aria-label={t("Selected effect")}>
          {tree && preview ? (
            <EffectDetails
              tree={tree}
              preview={preview}
              stale={stale}
              previewFailed={previewFailed}
              previewCause={previewer.error?.cause}
              openSetup={openSetup}
              retry={retryPreview}
              edit={edit}
              advanced={advanced}
              disabled={disabled}
              names={names}
              replaced={replaced}
              conflicts={conflicts.length}
              rows={rows}
              status={row ? (rowActive(row, active) ? "Changed" : "Paused") : ""}
              toggle={(part, on) => commit(tree.target, withPart(edit, part, on))}
              setPart={(path, patch) => commit(tree.target, withPartSetting(edit, path, patch))}
              byDefault={byDefault}
              player={bridge && trees.status === "ready" ? <EffectPlayer key={`${project.id}:${project.original_model}:${revision}`} project={project} tree={tree} edit={cleanEdit(withPartEffectsHidden(edit, defaultHidden))} bridge={bridge} listed={trees.answers ?? 0} onUnlisted={playerUnlisted} /> : null}
            />
          ) : (
            <div className="color-stage-message effects-stage-empty">
              {/* Short: the "?" ends the title's line. */}
              <div className="effects-stage-title"><strong>{data ? t("Choose an effect") : t("The effect's parts appear here")}</strong>{short && stageNote}</div>
              {!short && stageNote}
            </div>
          )}
        </section>
        <aside className="color-inspector effects-inspector" aria-label={t("Effect editor")}>
          {tree && preview ? (
            <div className="color-editor">
              <div className="color-editor-head">
                <h3>{t("Colors")}</h3>
                {row && <span className={`color-pill ${rowActive(row, active) ? "changed" : ""}`}>{rowActive(row, active) ? t("Changed") : t("Paused")}</span>}
                <span className="color-picker-spacer" />
                <div className="color-segmented small" role="radiogroup" aria-label={t("Editor")}>
                  {(["simple", "advanced"] as const).map((choice) => (
                    <button key={choice} type="button" role="radio" aria-checked={mode === choice} onClick={() => setMode(choice)}>{choice === "simple" ? tc("effects editor", "Simple") : t("Advanced")}</button>
                  ))}
                </div>
              </div>
              {!advanced && advancedText(edit) && (
                <p className="effects-advanced-line" role="note">
                  {advancedText(edit)}{" "}
                  <button type="button" className="extra-text-button" onClick={() => setMode("advanced")}>{t("Show in Advanced")}</button>
                </p>
              )}
              {hiddenGroup && (
                <p className="effects-advanced-line" role="note">{t("Hidden in your mod: {group} above turns it on.", { group: showPartEffectText(hiddenGroup.name) })}</p>
              )}
              {!advanced && sharedKept > 0 && (
                <p className="effects-advanced-line" role="note">
                  {tp(sharedKept, { one: "{count} part keeps the game's look because it lies outside the hero's own folders; Advanced can include it.", other: "{count} parts keep the game's look because they lie outside the hero's own folders; Advanced can include them." })}{" "}
                  <button type="button" className="extra-text-button" onClick={() => setMode("advanced")}>{t("Show in Advanced")}</button>
                </p>
              )}
              <Presets
                tree={tree}
                main={gameMain}
                yours={yoursMain}
                hasShift={hasShift(edit)}
                disabled={disabled}
                pick={(rgb) => pick(unit(rgb))}
                title={advanced ? t("Whole effect") : t("Make it…")}
                hint={advanced ? t("the same change as Simple, with exact numbers") : t("click a color and the whole effect follows")}
              />
              {advanced ? (
                <ShiftSliders
                  edit={edit}
                  main={gameMain}
                  disabled={disabled || !gameMain}
                  change={(next) => { clearPick(); commit(tree.target, next); }}
                />
              ) : (
                <section className="color-section">
                  <h4>{t("Or pick any color")}<small>{t("the effect's main color becomes this one; the others follow")}</small></h4>
                  {gameMain ? (
                    <ColorPicker
                      label={m("Main color")}
                      value={pickerValue}
                      original={unit(gameMain)}
                      originalLabel={t("Game")}
                      changed={hasShift(edit)}
                      disabled={disabled}
                      onChange={pick}
                      onReset={() => { clearPick(); commit(tree.target, withoutShift(edit)); }}
                      square
                    />
                  ) : (
                    <p className="hint">{t("This effect has no main color to follow: its colors are black, white or grey, or its parts have no color of their own.")} {tree.palette.length ? t("Choose one of its colors below as the main color, or use Advanced to change single colors.") : ""}</p>
                  )}
                </section>
              )}
              {info && <PickResult pick={info} />}
              <MainColor
                key={tree.target}
                tree={tree}
                index={mainAt}
                chosen={Boolean(shown.main)}
                yours={yoursMain}
                disabled={disabled}
                choose={chooseMain}
                open={!gameMain}
              />
              {advanced && (
                <Palette
                  tree={tree}
                  preview={preview}
                  edit={edit}
                  mainAt={mainAt}
                  selected={swatch && fold(swatch.target) === fold(tree.target) ? swatch.index : null}
                  select={(index) => setSwatch({ target: tree.target, index })}
                  disabled={disabled}
                  change={(next) => commit(tree.target, next)}
                  chooseMain={chooseMain}
                />
              )}
              <Multipliers tree={tree} edit={edit} advanced={advanced} disabled={disabled} byDefault={byDefault} change={(next) => commit(tree.target, next)} />
              {conflicts.length > 0 && (
                <p className="effects-conflict-line" role="note">
                  <ExtraIcon name="warning" size={15} />
                  {t("Your own file is used for {parts} (Replace a file); this edit changes the effect's other parts.", { parts: nameList(conflicts.map((p) => p.label)) })}
                </p>
              )}
              {notice && <p className="effects-error-line" role="alert">{notice === TOO_MANY_EFFECTS ? t("At most {count} effects can be changed. Reset one before changing another.", { count: MAX_ROWS }) : notice}</p>}
              <div className="extra-replacement-actions effects-actions">
                <label className="extra-toggle">
                  <input type="checkbox" checked={Boolean(row) && row!.enabled !== false} disabled={disabled || !row} onChange={(e) => setIncluded(e.target.checked)} />
                  <span aria-hidden="true" />
                  <strong>{t("Include in build")}</strong>
                </label>
                <button type="button" className="extra-text-button" disabled={disabled || (!row && !drafts[fold(tree.target)])} onClick={resetEffect}>{t("Reset effect")}</button>
              </div>
              {!row && <p className="hint effects-foot">{t("Nothing changed yet: this effect keeps the game's colors.")}</p>}
            </div>
          ) : (
            <div className="extra-editor-empty">
              <span className="extras-eyebrow">{t("EFFECT COLORS")}</span>
              <h2>{t("Choose an effect")}</h2>
              <p>{t("Pick one of the hero's effects to give it a new color. Simple maps the whole effect to one color; Advanced changes single colors and leaves parts out.")}</p>
              <ul>
                <li><ExtraIcon name="check" size={16} />{t("The game's own effect files stay unchanged")}</li>
                <li><ExtraIcon name="check" size={16} />{t("Only the effects you change go into the mod")}</li>
                <li><ExtraIcon name="check" size={16} />{t("Parts that keep their own colors are named")}</li>
              </ul>
            </div>
          )}
        </aside>
      </div>
    </div>
  );
}

function EffectList({ groups, rows, active, selected, select, toggleGroup }: { groups: ShownGroup[]; rows: EffectEditRow[]; active: boolean; selected: string; select: (target: string) => void; toggleGroup: (key: string) => void }) {
  const t = useT();
  const prefix = useId();
  const box = useRef<HTMLDivElement>(null);
  const flat = groups.flatMap((g) => g.trees);
  const optionId = (target: string) => `${prefix}-${flat.findIndex((tid) => fold(tid.target) === fold(target))}`;
  useEffect(() => {
    const list = box.current;
    const el = [...(list?.querySelectorAll<HTMLElement>("[data-target]") ?? [])].find((item) => fold(item.dataset.target ?? "") === fold(selected));
    if (!list || !el) return;
    const top = el.offsetTop - list.offsetTop, bottom = top + el.offsetHeight;
    // Arrow keys scroll as little as needed. A selection from elsewhere (opening the page,
    // a click, a harness) puts the row near the top: the list is often taller than the part
    // of it in the window, so a row at its bottom edge can sit below the window.
    const byKey = stepped.current;
    stepped.current = false;
    if (byKey) {
      if (top < list.scrollTop) list.scrollTop = top - 28;
      else if (bottom > list.scrollTop + list.clientHeight) list.scrollTop = bottom - list.clientHeight + 4;
    } else if (top < list.scrollTop || bottom > list.scrollTop + list.clientHeight * 0.5) list.scrollTop = Math.max(0, top - 28);
  }, [selected]);
  const stepped = useRef(false);
  function keys(event: KeyboardEvent<HTMLDivElement>) {
    const at = flat.findIndex((tid) => fold(tid.target) === fold(selected));
    const next = ({ ArrowDown: at + 1, ArrowUp: at < 0 ? 0 : at - 1, Home: 0, End: flat.length - 1, PageDown: at + 8, PageUp: at - 8 } as Record<string, number>)[event.key];
    if (next === undefined || !flat.length) return;
    event.preventDefault();
    stepped.current = true;
    select(flat[Math.max(0, Math.min(flat.length - 1, next))].target);
  }
  return (
    <div ref={box} className="color-list-scroll" role="listbox" aria-label={t("Effects")} tabIndex={0} aria-activedescendant={flat.some((tid) => fold(tid.target) === fold(selected)) ? optionId(selected) : undefined} onKeyDown={keys}>
      {groups.map((group) => (
        <div role="group" aria-label={shownName(group)} key={group.key || group.name} className="color-list-group">
          {group.folded ? (
            <div className="color-list-group-name effects-group-fold">
              <button type="button" aria-expanded={group.open} aria-label={tp(group.trees.length + group.hidden, { one: "{name}, {count} effects", other: "{name}, {count} effects" }, { name: shownName(group) })} onClick={() => toggleGroup(group.key)}>
                <i className="effects-fold-caret" aria-hidden="true" />
                <span>{shownName(group)}<em> · {group.trees.length + group.hidden}</em></span>
              </button>
            </div>
          ) : (
            <div className="color-list-group-name" aria-hidden="true">{shownName(group)}<em> · {group.trees.length}</em></div>
          )}
          {group.note && <p className="effects-group-note">{showGroupNote(group.note)}</p>}
          {group.byName && <p className="effects-group-note">{t("Grouped by their file names.")}</p>}
          {group.trees.map((tree) => {
            const row = rowOf(rows, tree.target);
            const swatches = treeSwatches(tree);
            const on = fold(tree.target) === fold(selected);
            return (
              <div key={tree.target} id={optionId(tree.target)} data-target={tree.target} role="option" aria-selected={on} className={`color-row effects-row ${on ? "selected" : ""}`} onClick={() => { stepped.current = true; select(tree.target); }}>
                <span className="effects-row-swatch" role="img" aria-label={swatches.length ? t("Game colors {colors}", { colors: nameList(swatches.map((s) => s.hex)) }) : t("No colors")} title={swatches.map((s) => s.hex).join(" · ") || t("No colors")}>
                  {swatches.length ? swatches.map((s, i) => <i key={i} style={{ background: s.hex }} />) : <i className="none" />}
                </span>
                <div className="color-row-text" title={`${shownTreeName(tree)}${byFileName(tree) && !group.byName ? `\n${t(BY_NAME)}` : ""}${tree.also_used_by ? `\n${showAlsoUsed(tree.also_used_by)}` : ""}`}>
                  <strong>{tree.label}</strong>
                  <small>{tp(tree.parts.length, { one: "{count} part", other: "{count} parts" })}</small>
                </div>
                {effectBadge(tree) && <ReachBadge kind={effectBadge(tree)!} users={tree.also_used_by && showAlsoUsed(tree.also_used_by)} elsewhere={!effectUsersAreHeroes(tree)} />}
                {row && <span className={`color-pill ${rowActive(row, active) ? "changed" : ""}`}>{rowActive(row, active) ? t("Changed") : t("Paused")}</span>}
              </div>
            );
          })}
          {group.hidden > 0 && (
            <button type="button" className="extra-text-button effects-group-more" onClick={() => toggleGroup(group.key)}>
              {group.trees.length
                ? tp(group.hidden, { one: "Show {count} more effect", other: "Show {count} more effects" })
                : tp(group.hidden, { one: "Show {count} effect", other: "Show {count} effects" })}
            </button>
          )}
        </div>
      ))}
    </div>
  );
}

function Strip({ label, kind, stops, dim }: { label: string; kind: EffectTree["parts"][number]["strips"][number]["kind"]; stops: StripStop[]; dim?: boolean }) {
  const t = useT();
  const text = stripText(kind, stops);
  return (
    <div className="effects-strip-row">
      <span className="effects-strip-label">{label}</span>
      <span className={`effects-strip ${dim ? "dim" : ""}`} role="img" aria-label={t("{label}: {text}", { label, text })} title={text} style={{ "--strip": stripBackground(kind, stops) } as CSSProperties}>
        {kind === "gradient" && stops.length > 1 && stops.map((s, i) => <i key={i} className="effects-strip-tick" style={{ left: `${Math.round(s.position * 1000) / 10}%` }} />)}
      </span>
    </div>
  );
}

function EffectDetails({ tree, preview, stale, previewFailed, previewCause, openSetup, retry, edit, advanced, disabled, names, replaced, conflicts, status, rows, toggle, setPart, player, byDefault }: {
  tree: EffectTree; preview: EffectPreview; stale: boolean; previewFailed: string; /** That failure as it came. */ previewCause: unknown; openSetup?: () => void; retry: () => void; edit: EffectEdit; advanced: boolean; disabled: boolean;
  names: Map<string, string>; replaced: Set<string>; conflicts: number; status: string; rows: EffectEditRow[]; toggle: (part: EffectPart, on: boolean) => void;
  setPart: (path: string, patch: Partial<EffectPartSetting> | null) => void;
  player?: ReactNode;
  /** The effect is hidden in the mod by default (an effect on a hero part): its group's name and the parts its row hides. */
  byDefault?: { group: string; parts: Set<string> };
}) {
  const t = useT();
  const after = new Map(preview.parts.map((p) => [fold(p.path), p]));
  // Saved order decides which of two edited effects writes a part they share.
  const order = new Map(rows.filter((r) => r.enabled !== false).map((r, i) => [fold(r.target), i]));
  const self = order.get(fold(tree.target));
  const hidden = advanced ? hiddenParts(tree, edit).length : 0;
  return (
    <div className="effects-details">
      <header className="effects-details-head">
        <h3>{shownTreeName(tree)}</h3>
        <span className="color-count">{tp(tree.parts.length, { one: "{count} part", other: "{count} parts" })}</span>
        {status && <span className={`color-pill ${status === "Changed" ? "changed" : ""}`}>{t(status)}</span>}
        {hidden > 0 && <span className="effects-hidden-count">{tp(hidden, { one: "{count} part hidden", other: "{count} parts hidden" })}</span>}
      </header>
      {byFileName(tree) && <p className="effects-note effects-by-name">{t("Grouped by its file name: the game's data does not link it to {group}.", { group: showEffectGroup({ key: tree.group, name: tree.group_name }) })}</p>}
      {tree.also_used_by && <p className="effects-note">{sentences(t("{sentence}.", { sentence: showAlsoUsed(tree.also_used_by) }), t(ALSO_USED[alsoUsedReach(tree, edit)]))}</p>}
      {tree.missing.length > 0 && <p className="effects-note">{tp(tree.missing.length, { one: "{count} part is not in your game files and cannot be shown: {files}.", other: "{count} parts are not in your game files and cannot be shown: {files}." }, { files: nameList(tree.missing.map((path) => path.split("/").pop() ?? path)) })}</p>}
      {/* The moving preview (with its Compare with the game switch), above the parts. */}
      {player}
      <div className="effects-parts-head">
        <h4>{t("Parts and their colors")}</h4>
        <small>{advanced ? t("untick a part to keep its game colors · hide a part, or adjust a 3D part by itself") : t("the game's colors, and yours below them")}</small>
        {stale && <span className="effects-updating" role="status">{t("Updating…")}</span>}
      </div>
      {previewFailed && (
        <p className="effects-error-line" role="alert">
          {t("The preview could not be made: {error}", { error: previewFailed })}{" "}
          <span className="again-or-settings">
            <button type="button" className="extra-text-button" onClick={retry}>{t("Try again")}</button>
            <OpenSettings error={previewCause} open={openSetup} className="extra-text-button" />
          </span>
        </p>
      )}
      {conflicts > 0 && <p className="effects-note">{t("For a part you replaced on Replace a file, your own file is used.")}</p>}
      <ul className="effects-parts">
        {tree.parts.map((part) => {
          const others = part.in_trees.filter((tid) => fold(tid) !== fold(tree.target)).map((tid, i) => {
            const at = order.get(fold(tid));
            return { name: alsoPartOf(names, tree, [tid])[0] ?? String(i), edited: at !== undefined && self !== undefined, earlier: at !== undefined && self !== undefined && at < self };
          });
          return (
          <PartRow
            key={part.path}
            tree={tree}
            part={part}
            after={after.get(fold(part.path))}
            left={leftOut(edit, part)}
            users={partUsers(tree, part)}
            advanced={advanced}
            disabled={disabled}
            others={others}
            replaced={isReplaced(replaced, part.path)}
            toggle={(on) => toggle(part, on)}
            setting={partSetting(edit, part.path)}
            setPart={(patch) => setPart(part.path, patch)}
            byDefault={byDefault?.parts.has(fold(part.path)) && !Object.keys(edit.parts ?? {}).some((p) => fold(p) === fold(part.path)) ? byDefault.group : undefined}
          />
          );
        })}
      </ul>
    </div>
  );
}

function PartRow({ part, users, after, left, advanced, disabled, others, replaced, toggle, setting, setPart, byDefault }: {
  tree: EffectTree; part: EffectPart; users: PartUser[]; after: EffectPreview["parts"][number] | undefined; left: "user" | "shared" | null; advanced: boolean; disabled: boolean;
  others: { name: string; edited: boolean; earlier: boolean }[]; replaced: boolean; toggle: (on: boolean) => void;
  setting: EffectPartSetting; setPart: (patch: Partial<EffectPartSetting> | null) => void;
  /** Hidden in the mod by default: the name of the group whose switch turns it on. */
  byDefault?: string;
}) {
  const t = useT();
  const excluded = left !== null;
  // Advanced only: the part's kind, its Shown / Hidden switch and a 3D part's own settings.
  const offers = part.controls;
  const own = advanced && Boolean(offers) && (offers.size.offered || offers.opacity.offered || offers.tint.offered || Boolean(offers.light?.offered));
  const hidden = advanced && Boolean(setting.hidden) && !excluded && Boolean(offers?.hide.offered);
  const [open, setOpen] = useState(() => setting.size !== undefined || setting.opacity !== undefined || Boolean(setting.tint) || setting.light !== undefined);
  const strips = part.strips;
  const quiet = !strips.length;
  const quietText = !part.visible ? (part.children.length ? t("Draws nothing itself; holds the parts below") : t("Draws nothing")) : t("No color setting of its own");
  const summary = quiet ? quietText : [...new Set(strips.map((s) => KIND_TEXT[s.kind]))].map((kind) => t(kind)).join(" · ");
  const notes: { tone: string; text: string }[] = [];
  if (left === "user") notes.push({ tone: "kept", text: t("Left out: keeps the game's look (its colors, size, brightness and opacity).") });
  // The selected effect's own note says it in Simple; Advanced says it on each part it hides.
  if (byDefault) { if (advanced) notes.push({ tone: "fixed", text: t("Hidden in your mod: {group} above turns it on.", { group: byDefault }) }); }
  else if (left === "shared") notes.push({ tone: "kept", text: outsideText(users, advanced ? "left" : "left-simple") });
  else if (part.outside_hero) notes.push({ tone: "fixed", text: outsideText(users, "included") });
  if (part.does_not_follow.length) notes.push({ tone: "fixed", text: t("This part keeps its own colors: {reasons}.", { reasons: [...new Set(part.does_not_follow.map((n) => showPartNote(n.reason)))].join("; ") }) });
  if (part.may_not_follow.length) notes.push({ tone: "maybe", text: t("May keep its colors: {reasons}.", { reasons: [...new Set(part.may_not_follow.map((n) => showPartNote(n.reason)))].join("; ") }) });
  if (part.size_limit !== undefined) notes.push({ tone: "", text: t("Size limited by the game: it grows to at most {percent}% of the screen.", { percent: Math.round(part.size_limit * 1000) / 10 }) });
  // A part left out gets no change at all; the left-out note says so. Otherwise say which sliders do not reach it.
  // Advanced: a 3D part with settings of its own says so in its panel instead.
  if (!excluded && !own) for (const why of partUnreached(part)) notes.push({ tone: "", text: why });
  else for (const why of new Set((after?.multipliers ?? []).filter((m) => !m.applied && m.reason).map((m) => m.reason))) notes.push({ tone: "", text: showPartNote(why) });
  // The build's rules for a part two changes meet in: the user's own file wins; of two
  // edited effects, the one changed first (earlier in the saved list) wins.
  const first = others.filter((o) => o.edited && o.earlier).map((o) => o.name);
  const later = others.filter((o) => o.edited && !o.earlier).map((o) => o.name);
  const plain = others.filter((o) => !o.edited).map((o) => o.name);
  if (first.length) notes.push({ tone: "fixed", text: t("Also part of {effects}, which was changed first: that effect's edit is used for this part.", { effects: nameList(first) }) });
  if (later.length) notes.push({ tone: "", text: t("Also part of {effects}, changed later: this effect's edit is used for this part.", { effects: nameList(later) }) });
  if (plain.length) notes.push({ tone: "", text: t("Also part of {effects}.", { effects: nameList(plain) }) });
  if (replaced) notes.push({ tone: "fixed", text: t("Your own file is used for this part (Replace a file); the color edit changes the effect's other parts.") });
  const afterStrips = new Map((after?.strips ?? []).map((s) => [s.id, s]));
  // "No color of its own" explains the Tint; while This part is open the Tint is right below, so its panel says it instead.
  const kindNote = advanced && !(open && part.kind?.note === NO_OWN_COLOR_NOTE) ? part.kind?.note : undefined;
  return (
    <li className={`effects-part ${quiet ? "quiet" : ""} ${excluded ? "excluded" : ""} ${advanced ? "advanced-row" : ""} ${hidden ? "hidden-part" : ""}`} style={{ "--depth": Math.max(0, part.depth - 1) } as CSSProperties}>
      <div className="effects-part-name">
        {advanced && (!quiet || (part.outside_hero && part.visible)) ? (
          <input type="checkbox" aria-label={t("Recolor {part}", { part: part.label })} checked={!excluded} disabled={disabled || Boolean(byDefault)} onChange={(e) => toggle(e.target.checked)} />
        ) : advanced ? <span className="effects-part-nobox" aria-hidden="true" /> : null}
        <div>
          <strong title={part.path}>
            {part.label}
            {advanced && part.kind && part.kind.kind !== "none" && <span className="effects-kind" title={part.kind.mixed ? t("Draws more than one kind of thing: {kinds}", { kinds: showPartKind(part.kind.label) }) : undefined}>{showPartKind(part.kind.label)}</span>}
          </strong>
          <small>{summary}</small>
        </div>
      </div>
      {advanced && offers && (offers.hide.offered || own) && (
        <div className="effects-part-switches">
          {offers.hide.offered && (
            <button
              type="button"
              className="effects-shown"
              aria-pressed={Boolean(setting.hidden || byDefault)}
              aria-label={setting.hidden || byDefault ? t("Hidden: {part}", { part: part.label }) : t("Shown: {part}", { part: part.label })}
              title={byDefault ? t("Hidden in your mod: {group} above turns it on.", { group: byDefault }) : excluded ? t("Left out of the edit: it keeps the game's look") : setting.hidden ? t("Show this part again") : t("Hide this part")}
              disabled={disabled || excluded || Boolean(byDefault)}
              onClick={() => setPart({ hidden: setting.hidden ? undefined : true })}
            >
              <i aria-hidden="true" className={setting.hidden || byDefault ? "off" : "on"} />
              {setting.hidden || byDefault ? t("Hidden") : t("Shown")}
            </button>
          )}
          {own && (
            <button type="button" className="effects-this-part" aria-expanded={open} disabled={excluded && !open} onClick={() => setOpen(!open)}>
              {t("This part")}<i aria-hidden="true" className="effects-fold-caret" />
            </button>
          )}
        </div>
      )}
      {(hidden || kindNote) && (
        <div className="effects-part-lines">
          {hidden && <p className="effects-hidden-line" role="note">{part.children.length ? t("Hidden: this part is not drawn. The rest of the effect is unchanged; the parts below it keep working.") : t("Hidden: this part is not drawn. The rest of the effect is unchanged.")}</p>}
          {kindNote && <p className="effects-kind-line">{showPartNote(kindNote)}</p>}
        </div>
      )}
      {!quiet && (
        <div className={`effects-part-strips ${hidden ? "dimmed" : ""}`}>
          {strips.map((strip) => {
            const yours = afterStrips.get(strip.id);
            return (
              <div className="effects-strip-pair" key={strip.id}>
                {strips.length > 1 && <span className="effects-strip-role">{showStripRole(strip.role)}</span>}
                <Strip label={t("Game")} kind={strip.kind} stops={gameStops(strip.stops)} />
                <Strip label={t("Yours")} kind={strip.kind} stops={yours ? afterStops(yours.stops) : gameStops(strip.stops)} dim={excluded || hidden} />
              </div>
            );
          })}
        </div>
      )}
      {own && open && <PartPanel part={part} after={after} setting={setting} excluded={excluded} disabled={disabled} setPart={setPart} />}
      {notes.length > 0 && (
        <ul className="effects-part-notes">
          {notes.map((n, i) => <li key={i} className={n.tone}>{n.text}</li>)}
        </ul>
      )}
    </li>
  );
}

const WHITE: Rgb = [255, 255, 255];
const NOT_IN_PLAYER = m("The moving preview does not show this.");

/** "This part" (Advanced): a 3D part's own Size and Opacity, and a Tint when its file gives
 * it no color. What the part takes, and why not, comes from Rust (`part.controls`). A slider
 * or color drag is one step of the project's undo history. */
function PartPanel({ part, after, setting, excluded, disabled, setPart }: {
  part: EffectPart; after: EffectPreview["parts"][number] | undefined; setting: EffectPartSetting; excluded: boolean; disabled: boolean;
  setPart: (patch: Partial<EffectPartSetting> | null) => void;
}) {
  const t = useT();
  const history = useHistory();
  const historyRef = useRef(history);
  historyRef.current = history;
  const dragging = useRef(false);
  const drag = (on: boolean) => { if (dragging.current === on) return; dragging.current = on; historyRef.current?.gesture(on); };
  useEffect(() => () => { if (dragging.current) historyRef.current?.gesture(false); }, []);
  const offers = part.controls;
  const any = setting.size !== undefined || setting.opacity !== undefined || Boolean(setting.tint) || Boolean(setting.hidden) || setting.light !== undefined;
  // The effect-wide Size multiplies a size this part's file already sets; elsewhere it does not reach a 3D part.
  const wideReaches = part.multipliers.some((m) => m.multiplier !== "glow" && m.status === "changes");
  const why = (key: "size" | "opacity" | "tint" | "light") => after?.controls?.find((c) => c.control === key && !c.applied && c.status !== "left_out")?.reason;
  // A part that is only a light shows no 3D settings.
  const model = offers.size.offered || offers.opacity.offered || offers.tint.offered;
  const light = offers.light?.offered ? offers.light : null;
  const id = useId();
  return (
    <div className="effects-part-panel" role="group" aria-labelledby={`${id}-title`}>
      <div className="effects-part-panel-head">
        <strong id={`${id}-title`}>{t("This part")}</strong>
        <span className="color-picker-spacer" />
        <button type="button" className="extra-text-button" disabled={disabled || !any} onClick={() => setPart(null)}>{t("Reset this part")}</button>
      </div>
      {excluded && <p className="hint">{t("Left out of the edit: this part keeps the game's look, so these settings do nothing until it is ticked again.")}</p>}
      {offers.tint.offered && (
        <div className="effects-part-tint">
          <ColorPicker
            label={m("Tint")}
            value={toUnit(setting.tint ?? WHITE)}
            original={toUnit(WHITE)}
            originalLabel={t("No tint")}
            yoursLabel={t("Tint")}
            changed={Boolean(setting.tint)}
            disabled={disabled || excluded}
            quick={false}
            onDrag={drag}
            onChange={(c) => setPart({ tint: toByte(c) })}
            onReset={() => setPart({ tint: undefined })}
            square
          />
          <div className="row-actions">
            <button type="button" className="extra-secondary" disabled={disabled || excluded || !setting.tint} onClick={() => setPart({ tint: undefined })}>{t("Remove tint")}</button>
          </div>
          {setting.tint && !offers.tint.player_shows && <small className="effects-player-gap">{t(NOT_IN_PLAYER)}</small>}
          {why("tint") && <small className="effects-reach none">{showPartNote(why("tint")!)}{tc("sentence end", ".")}</small>}
        </div>
      )}
      {model && (["size", "opacity"] as const).map((key) => {
        const label = key === "size" ? t("Size") : t("Opacity");
        if (!offers[key].offered) return <p key={key} className="hint">{t("{setting}: {reason}.", { setting: label, reason: showPartNote(offers[key].reason ?? "") })}</p>;
        return (
          <div key={key} className="effects-multiplier">
            <GradientSlider
              label={label}
              name={key === "size" ? t("{part} size", { part: part.label }) : t("{part} opacity", { part: part.label })}
              value={Math.round((setting[key] ?? 1) * 1000) / 1000}
              min={MULTIPLIER_MIN}
              max={MULTIPLIER_MAX}
              step={0.05}
              fine={0.01}
              unit={percentUnit}
              track="linear-gradient(90deg, var(--surface-secondary), var(--accent))"
              handle="var(--accent)"
              disabled={disabled || excluded}
              onDrag={drag}
              onChange={(v) => setPart({ [key]: v })}
            />
            {setting[key] !== undefined && !offers[key].player_shows && <small className="effects-player-gap">{t(NOT_IN_PLAYER)}</small>}
            {why(key) && <small className="effects-reach none">{why(key)}.</small>}
          </div>
        );
      })}
      {model && (
        <p className="hint">
          {wideReaches
            ? t("The effect's Size and Opacity on the right also change this part where its file sets them; these multiply on top.")
            : t("3D parts are not reached by the effect's Size and Opacity sliders on the right, so they have their own here.")}
          {offers.tint.offered ? " " + (part.kind?.note === NO_OWN_COLOR_NOTE ? t("The game's files give this part no color of its own; the tint colors the whole object, on top of the material the game draws it with.") : t("The tint colors the whole object, on top of the material the game draws it with.")) : ""}
        </p>
      )}
      {light && (
        <div className="effects-multiplier">
          <GradientSlider
            label={t("Light brightness")}
            name={t("{part} light brightness", { part: part.label })}
            value={Math.round((setting.light ?? 1) * 1000) / 1000}
            min={LIGHT_MIN}
            max={LIGHT_MAX}
            step={0.05}
            fine={0.01}
            unit={percentUnit}
            track="linear-gradient(90deg, var(--surface-secondary), var(--accent))"
            handle="var(--accent)"
            disabled={disabled || excluded}
            onDrag={drag}
            onChange={(v) => setPart({ light: v })}
          />
          {setting.light !== undefined && !light.player_shows && <small className="effects-player-gap">{t(NOT_IN_PLAYER)}</small>}
          {light.note && <small className="effects-reach none">{showPartNote(light.note)}{tc("sentence end", ".")}</small>}
          <p className="hint">{t("Changes how strongly this light shines on its surroundings. At 0 the light is dimmer but may not go out; to remove it, hide the part.")}</p>
        </div>
      )}
    </div>
  );
}

function Presets({ tree, main, yours, hasShift: shifted, disabled, pick, title, hint }: { tree: EffectTree; main: Rgb | null; yours: Rgb | null; hasShift: boolean; disabled: boolean; pick: (rgb: Rgb) => void; title: string; hint: string }) {
  const t = useT();
  return (
    <section className="color-section">
      <h4>{title}<small>{hint}</small></h4>
      <div className="effects-presets" role="group" aria-label={t("Color presets")}>
        {PRESETS.map((p) => {
          const on = shifted && Boolean(yours) && sameRgb(yours, p.rgb);
          return (
            <button key={p.name} type="button" className="effects-preset" aria-pressed={on} aria-label={`${t(p.name)} ${hexOf(p.rgb)}`} title={`${t(p.name)} ${hexOf(p.rgb)}`} disabled={disabled || !main} style={{ background: cssColor(unit(p.rgb)) }} onClick={() => pick(p.rgb)} />
          );
        })}
      </div>
      {!main && tree.palette.length > 0 && <p className="hint">{t("Choose a main color below first.")}</p>}
    </section>
  );
}

function ShiftSliders({ edit, main, disabled, change }: { edit: EffectEdit; main: Rgb | null; disabled: boolean; change: (edit: EffectEdit) => void }) {
  const t = useT();
  const hue = edit.hue ?? 0, saturation = edit.saturation ?? 1, brightness = edit.brightness ?? 1;
  // The tracks show what each value does to the main color: the middle of Shift hue and
  // the 100% marks are the game's main color.
  const [h, s, b] = toHsb(unit(main ?? [128, 128, 128]));
  const at = (hsb: [number, number, number]) => cssColor(fromHsb(hsb));
  const shiftTrack = `linear-gradient(90deg, ${[0, 1, 2, 3, 4, 5, 6].map((k) => `${at([h - 180 + 60 * k, Math.max(s, 0.6), Math.max(b, 0.6)])} ${Math.round((k / 6) * 10000) / 100}%`).join(", ")})`;
  const satTrack = `linear-gradient(90deg, ${at([h, 0, b])}, ${at([h, s, b])} 25%, ${at([h, 1, b])})`;
  const briTrack = `linear-gradient(90deg, #000, ${at([h, s, b])} 25%, ${at([h, s * 0.4, 1])})`;
  return (
    <div className="color-sliders-block">
      <GradientSlider label={t("Shift hue")} name={t("Shift hue")} value={Math.round(((((hue + 180) % 360) + 360) % 360 - 180) * 10) / 10} min={-180} max={180} step={1} fine={0.1} unit={shiftUnit} track={shiftTrack} disabled={disabled} onChange={(v) => change({ ...edit, hue: v })} />
      <GradientSlider label={t("Saturation")} name={t("Effect saturation")} value={Math.round(saturation * 1000) / 1000} min={0} max={FACTOR_MAX} step={0.05} fine={0.01} unit={percentUnit} track={satTrack} disabled={disabled} onChange={(v) => change({ ...edit, saturation: v })} />
      <GradientSlider label={t("Brightness")} name={t("Effect brightness")} value={Math.round(brightness * 1000) / 1000} min={0} max={FACTOR_MAX} step={0.05} fine={0.01} unit={percentUnit} track={briTrack} disabled={disabled} onChange={(v) => change({ ...edit, brightness: v })} />
      <p className="hint">{t("The middle of Shift hue and 100% leave the colors as the game has them.")}</p>
    </div>
  );
}

function PickResult({ pick }: { pick: EffectPick }) {
  const t = useT();
  return (
    <div className={`effects-pick ${pick.exact ? "" : "inexact"}`} role="status">
      {!pick.exact && (
        <p>
          <span className="effects-chip" style={{ background: cssColor(unit(pick.result)), color: textOn(unit(pick.result)) }}>{pick.result_hex}</span>
          {pick.reason ? t("The main color can only get to {hex}: {reason}", { hex: pick.result_hex, reason: showPickText(pick.reason) }) : t("The main color can only get to {hex}.", { hex: pick.result_hex })}
        </p>
      )}
      {pick.warning && <p className="effects-warning"><ExtraIcon name="warning" size={14} />{showPickText(pick.warning)}</p>}
    </div>
  );
}

function MainColor({ tree, index, chosen, yours, disabled, choose, open: startOpen }: { tree: EffectTree; index: number | null; chosen: boolean; yours: Rgb | null; disabled: boolean; choose: (index: number) => void; open: boolean }) {
  const t = useT();
  const [open, setOpen] = useState(startOpen);
  const main = index !== null ? tree.palette[index] : null;
  if (!tree.palette.length) return null;
  return (
    <section className="color-section effects-main">
      <div className="effects-main-row">
        <span className="color-section-label">{t("Main color")}</span>
        {main ? (
          <>
            <span className="effects-chip" style={{ background: main.hex, color: textOn(unit(main.rgb)) }} title={t("Game {hex}", { hex: main.hex })}>{t("Game {hex}", { hex: main.hex })}</span>
            {yours && !sameRgb(yours, main.rgb) && <span className="effects-chip" style={{ background: cssColor(unit(yours)), color: textOn(unit(yours)) }} title={t("Yours {hex}", { hex: hexOf(yours) })}>{t("Yours {hex}", { hex: hexOf(yours) })}</span>}
            <small>{chosen ? t("your choice") : tree.main ? t("found: {percent}% of the colorful parts", { percent: Math.round(tree.main.share * 100) }) : ""}</small>
          </>
        ) : <small>{t("none found")}</small>}
        <span className="color-picker-spacer" />
        <button type="button" className="extra-text-button" aria-expanded={open} onClick={() => setOpen(!open)}>{open ? t("Done") : t("Not the main color?")}</button>
      </div>
      {open && (
        <div className="effects-main-choose">
          <p className="hint">{t("Use one of the effect's colors as the main color: picking a color then maps this one onto it.")}</p>
          <div className="effects-swatches" role="group" aria-label={t("Choose the main color")}>
            {tree.palette.map((s, i) => (
              <button key={i} type="button" className="effects-swatch" aria-pressed={i === index} aria-label={t("Use {hex} as the main color", { hex: s.hex })} title={`${s.hex} · ${Math.round(s.weight * 100)}%${s.neutral ? ` · ${s.neutral}` : ""}`} disabled={disabled} style={{ background: s.hex }} onClick={() => choose(i)} />
            ))}
          </div>
        </div>
      )}
    </section>
  );
}

function Palette({ tree, preview, edit, mainAt, selected, select, disabled, change, chooseMain }: {
  tree: EffectTree; preview: EffectPreview; edit: EffectEdit; mainAt: number | null; selected: number | null; select: (index: number) => void;
  disabled: boolean; change: (edit: EffectEdit) => void; chooseMain: (index: number) => void;
}) {
  const t = useT();
  if (!tree.palette.length) return <section className="color-section"><h4>{t("Colors in this effect")}</h4><p className="hint">{t("This effect has no colors of its own to change.")}</p></section>;
  const swatch = selected !== null ? tree.palette[selected] : null;
  const replacement = swatch ? replacementOf(edit, swatch.rgb) : null;
  const yours = selected !== null ? preview.palette[selected]?.after ?? swatch?.rgb : null;
  const partNames = new Map(tree.parts.map((p) => [fold(p.path), p.label]));
  return (
    <section className="color-section">
      <h4>{t("Colors in this effect")}<small>{t("select one to change only that color")}</small></h4>
      <div className="effects-swatches" role="group" aria-label={t("Colors in this effect")}>
        {tree.palette.map((s, i) => {
          const r = replacementOf(edit, s.rgb);
          return (
            <button key={i} type="button" className="effects-swatch" aria-pressed={i === selected} aria-label={r ? (i === mainAt ? t("{hex}, changed to {to}, main color", { hex: s.hex, to: hexOf(r.to) }) : t("{hex}, changed to {to}", { hex: s.hex, to: hexOf(r.to) })) : i === mainAt ? t("{hex}, main color", { hex: s.hex }) : s.hex} title={`${t("{hex} · {percent}% of the color", { hex: s.hex, percent: Math.round(s.weight * 1000) / 10 })}${s.neutral ? ` · ${s.neutral}` : ""}${r ? ` → ${hexOf(r.to)}` : ""}`} disabled={disabled} style={{ background: s.hex }} onClick={() => select(i)}>
              {r && <u style={{ background: cssColor(unit(r.to)) }} />}
              {i === mainAt && <b aria-hidden="true">M</b>}
            </button>
          );
        })}
      </div>
      {swatch && selected !== null ? (
        <div className="effects-one-color">
          <p className="effects-one-head">
            <T text="<strong>{hex}</strong> used by {parts}" values={{ hex: swatch.hex, parts: nameList(swatch.parts.map((p) => partNames.get(fold(p)) ?? p.split("/").pop() ?? p)) }} />
          </p>
          <ColorPicker
            label={m("Replacement color")}
            value={unit(replacement?.to ?? yours ?? swatch.rgb)}
            original={unit(swatch.rgb)}
            originalLabel={t("Game")}
            changed={Boolean(replacement)}
            disabled={disabled}
            onChange={(c) => change(withColor(edit, swatch.rgb, toByte(c)))}
            onReset={() => change(withColor(edit, swatch.rgb, swatch.rgb))}
            square
          />
          <label className="hero-color-check">
            <input type="checkbox" checked={Boolean(replacement?.near)} disabled={disabled || !replacement} onChange={(e) => replacement && change(withColor(edit, swatch.rgb, replacement.to, e.target.checked))} />
            {t("Also change colors close to it")}
          </label>
          <div className="row-actions">
            <button type="button" className="extra-secondary" disabled={disabled || !replacement} onClick={() => change(withColor(edit, swatch.rgb, null))}>{t("Follow the whole-effect change")}</button>
            <button type="button" className="extra-secondary" disabled={disabled || selected === mainAt} onClick={() => chooseMain(selected)}>{t("Use this as the main color")}</button>
          </div>
          <p className="hint">{t("“Game color” keeps this color as the game has it, whatever the whole-effect change does.")}</p>
        </div>
      ) : (
        (edit.colors?.length ?? 0) > 0 && <p className="hint">{tp(edit.colors!.length, { one: "{count} color has a color of its own (marked with a dot).", other: "{count} colors have a color of its own (marked with a dot)." })}</p>
      )}
    </section>
  );
}

function Multipliers({ tree, edit, advanced = false, disabled, byDefault, change }: { tree: EffectTree; edit: EffectEdit; advanced?: boolean; disabled: boolean; byDefault?: { group: string; parts: Set<string> }; change: (edit: EffectEdit) => void }) {
  // Advanced: under Size, the 3D parts that have a Size of their own.
  const t = useT();
  const own = advanced ? ownSizeText(tree) : "";
  // The counts describe the default edit: parts outside the hero's folders are not reached until ticked in.
  // A part the mod hides by default (an effect on a hero part that is off) is neither left out nor reached.
  const mine = (p: EffectPart) => p.outside_hero && p.visible && !byDefault?.parts.has(fold(p.path));
  const outside = tree.parts.filter(mine).length;
  const ticked = tree.parts.filter((p) => mine(p) && leftOut(edit, p) === null).length;
  const none = (counts: EffectSiteCounts | undefined) => !counts || counts.visible_parts === 0;
  const allHidden = Boolean(byDefault) && outside === 0 && tree.parts.some((p) => p.visible && byDefault!.parts.has(fold(p.path)));
  return (
    <section className="color-section">
      <h4>{t("Shape and strength")}<small>{t("applies to every part that has the setting")}</small></h4>
      {MULTIPLIERS.map(({ key, label }) => {
        const counts = tree.multipliers?.[key];
        const reason = none(counts) && allHidden ? t("Hidden in your mod: {group} above turns it on.", { group: byDefault!.group }) : unreachedReason(key, counts, { outside, included: ticked });
        const value = edit[key] ?? 1;
        return (
          <div key={key} className="effects-multiplier">
            <GradientSlider
              label={t(label)}
              name={key === "size" ? t("Effect size") : key === "glow" ? t("Effect brightness") : t("Effect opacity")}
              value={Math.round(value * 1000) / 1000}
              min={MULTIPLIER_MIN}
              max={MULTIPLIER_MAX}
              step={0.05}
              fine={0.01}
              unit={percentUnit}
              track="linear-gradient(90deg, var(--surface-secondary), var(--accent))"
              handle="var(--accent)"
              disabled={disabled || Boolean(reason)}
              onChange={(v) => change({ ...edit, [key]: v })}
            />
            <small className={reason ? "effects-reach none" : "effects-reach"}>{reason ?? (none(counts) ? tp(ticked, { one: "the {count} part you included from outside the hero's folders", other: "the {count} parts you included from outside the hero's folders" }) : reachText(counts))}{!reason && outside && !none(counts) ? (ticked ? tp(ticked, { one: ", plus {count} you included from outside the hero's folders", other: ", plus {count} you included from outside the hero's folders" }) : tp(outside, { one: " ({count} outside the hero's folders is left out)", other: " ({count} outside the hero's folders are left out)" })) : ""}{key === "size" && own ? ` · ${own}` : ""}</small>
          </div>
        );
      })}
    </section>
  );
}
