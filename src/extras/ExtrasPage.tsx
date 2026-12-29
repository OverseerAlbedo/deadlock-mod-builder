// i18n-area: extras
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { Project, ResourceReplacement } from "../models";
import { m, t, tc, tp, useT } from "../i18n";
import { shownHero, useGameNames } from "../i18n/gameNames";
import { sentences } from "../build/words";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { changeCustomization } from "../components/customization";
import { modelEnabled } from "../build/readiness";
import { api, basename } from "../api";
import { withoutIntegrityHead } from "../errorDetails";
import { showListNote, showViewOnlyReason } from "./viewOnlyReasons";
import { GameChangedList, GameChangedNotice } from "./GameChanged";
import { itemsFileOn } from "../build/itemsFileSwitch";
import { ExtraIcon } from "./Icons";
import { AssetPreview, AssetThumbnail } from "./AssetPreview";
import { ExtraDropzone } from "./Dropzone";
import { GoneFile } from "./GoneFile";
import { FILE_GONE, isFileGone, useGoneFiles } from "./goneFiles";
import { isCalled, useAskedRow } from "../askedRow";
import { HeroColors } from "./HeroColors";
import { colorAdapter } from "./colorAdapter";
import { Sounds } from "./Sounds";
import { Effects, EffectsReplaceBar, type EffectsView } from "./Effects";
import { effectEditCounts, pausedRows, savedRows } from "./effectEdits";
import { Items, itemsAttention, keptItemCount, readItems } from "./Items";
import { Objects, keptObjectCount, objectAttention, type Operate } from "./Objects";
import { useUnpreparedObjects } from "./preparedChecks";
import { useRowStates } from "../useRowStates";
import { mapFileGone, MapTextures } from "./MapTextures";
import { mapPictureCount } from "../build/MapTexturesRow";
import { useAcceptedNotices } from "../components/reachNotices";
import { mapTexturesOn } from "../build/mapTexturesSwitch";
import { objectCounts, pausedObjectRows, savedObjectRows } from "./objectRows";
import { itemNameCounts, pausedItemNames, savedItemNames } from "./itemNames";
import { heroTagCounts, pausedHeroTags, savedHeroTags } from "./heroTags";
import { namePictureCounts, pausedNamePictures, savedNamePictures } from "./namePicture";
import { clearExtraMediaCache, useIconFiles } from "./media";
import { StaleAssetsContext, useStaleAssetsReload, useUnreadReload } from "./staleAssets";
import { NOT_A_PICTURE, NOT_A_PICTURE_STATUS, isNotAPicture, usePictureChecks } from "./pictureChecks";
import { openTabs } from "./extrasTabs";
import { hasEdit } from "./soundEdit";
import {
  abilityPictures,
  assetItems,
  shownAssetLabel,
  shownPlace,
  iconGroups,
  namePictures,
  newReplacementRow,
  PICTURE_GROUPS,
  rosterEntry,
  searchText,
  sameTarget,
  detailNumber,
  duration,
  extraKinds,
  isSilenced,
  GAME_CHANGED,
  attentionOf,
  changedByGame,
  keepReplacements,
  replacementStatus,
  statusPill,
  specs,
  type AssetItem,
  type ExtraKind,
} from "./models";
import { StudioActionBar, StudioPageHead } from "../studio/Studio";
import { markedBoxes } from "../studio/markedBoxes";
import { StudioPlaces, type StudioPlace } from "../studio/StudioPlaces";
import { Explain, Explanations, useExplanations } from "../studio/Explanations";
import "./extras.css";
import "./extrasStudio.css";

/** Whole sentences per kind of asset (the kind is an identifier; these are only shown). */
const KIND_WORDS: Record<ExtraKind, { assets: string; library: string; search: string; placeholder: string; choose: string; selected: string; notAvailable: string; keepOriginal: string }> = {
  icons: {
    assets: m("Icons assets"), library: m("Icons library"), search: m("Search icons"), placeholder: m("Search icons…"),
    choose: m("Choose an icon from the library to compare it with your replacement."), selected: m("SELECTED ICON"),
    notAvailable: m("No action needed. Replacement is not available for this icon."),
    keepOriginal: m("Remove it or turn off “Include in build” below to keep using the original icon."),
  },
  audio: {
    assets: m("Sounds assets"), library: m("Sounds library"), search: m("Search sounds"), placeholder: m("Search sounds…"),
    choose: m("Choose a sound from the library to compare it with your replacement."), selected: m("SELECTED SOUND"),
    notAvailable: m("No action needed. Replacement is not available for this sound."),
    keepOriginal: m("Remove it or turn off “Include in build” below to keep using the original sound."),
  },
  effects: {
    assets: m("Effects assets"), library: m("Effects library"), search: m("Search effects"), placeholder: m("Search effects…"),
    choose: m("Choose an effect from the library to compare it with your replacement."), selected: m("SELECTED EFFECT"),
    notAvailable: m("No action needed. Replacement is not available for this effect."),
    keepOriginal: m("Remove it or turn off “Include in build” below to keep using the original effect."),
  },
};
/** Image fit choices: the value is saved; the label and hint are shown. */
const IMAGE_FITS = [
  ["contain", m("Fit inside"), m("Keep the full image")],
  ["cover", m("Fill & crop"), m("Fill the original frame")],
  ["stretch", m("Stretch"), m("Match its dimensions")],
] as const;

export interface ExtrasProps {
  project: Project;
  update: (project: Project) => void;
  disabled: boolean;
  fail: (title: string, error: unknown) => void;
  catalog?: ComponentCatalog | null;
  discover?: () => void | Promise<void>;
  discovering?: boolean;
  canDiscover?: boolean;
  openSetup?: () => void;
  reviewBuild?: () => void;
  /** Opens Prepare model (Colors with a replacement model that is not prepared yet). */
  openPreparation?: () => void;
  /** The app's operation runner (Objects prepares a file with it). */
  operate?: Operate;
  /** Settings → Appearance → Load 3D previews automatically (the Objects view). */
  autoPreviews?: boolean;
  /** Opens the Select screen page (where the roster picture is edited). */
  openSelectScreen?: () => void;
  /** Expert shows the game files of the app's own files (Items, Map textures). */
  expert?: boolean;
}

export function ExtrasWorkspace({
  project,
  update,
  disabled,
  catalog: incoming,
  discover,
  discovering = false,
  canDiscover = true,
  openSetup,
  reviewBuild,
  openPreparation,
  operate,
  autoPreviews = false,
  openSelectScreen,
  expert = false,
  fail,
}: ExtrasProps) {
  const t = useT();
  // Short: the empty preview's "?" ends its title's line.
  const shortEmpty = useExplanations()[0] === "short";
  const mapsOn = useAcceptedNotices().includes("every-match");
  const startExplain = () => <Explain label={t("Start with the original")}><ul>
    <li>
      <ExtraIcon name="check" size={16} />
      {t("Preview before you change anything")}
    </li>
    <li>
      <ExtraIcon name="check" size={16} />
      {t("Drop a file or browse your computer")}
    </li>
    <li>
      <ExtraIcon name="check" size={16} />
      {kind === "audio"
        ? t("Listen and adjust volume from 0–200%")
        : t("Pause or remove changes at any time")}
    </li>
  </ul></Explain>;
  useGameNames();
  // The tab last open for this project in this session (leaving the page and coming back keeps it).
  const remembered = openTabs.get(project.id);
  const [kind, setKind] = useState<ExtraKind>(() => extraKinds.find((k) => k === remembered) ?? "icons"),
    [colors, setColors] = useState(remembered === "colors"),
    // Extras → Items (Items.tsx): the game's item icons, read only when opened.
    [itemsTab, setItemsTab] = useState(remembered === "items"),
    // Extras → Map textures (MapTextures.tsx, only while map textures are switched on).
    [mapsTab, setMapsTab] = useState(remembered === "maps" && mapTexturesOn()),
    [, setItemsLoaded] = useState(0),
    // Extras → Objects (Objects.tsx): mounted when first opened, then kept (hidden) so its view never remounts.
    [objectsTab, setObjectsTab] = useState(remembered === "objects"),
    [objectsOpened, setObjectsOpened] = useState(remembered === "objects"),
    [, setObjectsLoaded] = useState(0),
    [selected, setSelected] = useState(""),
    [query, setQuery] = useState("");
  const [filter, setFilter] = useState("all"),
    [page, setPage] = useState(0),
    [revision, setRevision] = useState(0),
    [sourceRevision, setSourceRevision] = useState(0),
    [binding, setBinding] = useState<number | null>(null);
  const allTabs = [...extraKinds, "colors", "items", "objects", "maps"] as const;
  const shownTab: (typeof allTabs)[number] = objectsTab ? "objects" : mapsTab ? "maps" : itemsTab ? "items" : colors ? "colors" : kind;
  const attempted = useRef("");
  const projectRef = useRef(project);
  projectRef.current = project;
  // A replacement picture found unreadable shows on its row (replacementStatus).
  const pictureVersion = usePictureChecks();
  useUnpreparedObjects();
  useRowStates(project, "objects");
  // So does a file of the user's that is not on the disk now, asked here for every list at once.
  const { icons: iconRows, audio: soundRows, effects: effectRows } = project.customization;
  const goneVersion = useGoneFiles([...(iconRows ?? []), ...(soundRows ?? []), ...(effectRows ?? []), ...(project.customization.item_icons ?? []), ...savedObjectRows(project), ...(mapTexturesOn() ? project.customization.map_textures ?? [] : [])].map((row) => row.source), shownTab);
  const catalog =
    incoming?.hero_path === project.original_model ? incoming : null;
  // The roster picture (Rust `select_screen: "roster"`) is edited on the Select screen page, so
  // Icons lists every other picture; its saved row stays an ordinary `icons` row.
  const rosterAll = rosterEntry(catalog);
  const roster = kind === "icons" ? rosterAll : null;
  // The name picture moves there too, but only when this version can replace it (Rust offers the
  // English one as supported); otherwise Icons lists both name pictures as before, view only.
  const namesAll = namePictures(catalog);
  const namesMoved = namesAll.some((entry) => entry.supported) ? namesAll : [];
  // The ability pictures are edited there as well (`abilityPictures`: each ability's own picture),
  // with their saved rows ordinary `icons` rows; Icons leaves them out as it does the roster picture.
  const abilitiesAll = abilityPictures(catalog);
  const abilities = kind === "icons" ? abilitiesAll : [];
  const movedAll = [...(rosterAll ? [rosterAll] : []), ...namesMoved, ...abilitiesAll];
  const moved = kind === "icons" ? movedAll : [];
  const elsewhere = [...(rosterAll ? [rosterAll] : []), ...abilitiesAll];
  const rows = project.customization[kind] ?? [],
    items = assetItems(catalog?.[kind] ?? [], rows).filter((item) => !moved.some((entry) => sameTarget(item.entry.target, entry.target))),
    listedRows = kind === "icons" ? rows.filter((row) => !elsewhere.some((entry) => sameTarget(row.target ?? "", entry.target))) : rows,
    spec = specs[kind];
  const heroColors = project.customization.hero_materials?.materials ?? [];
  const itemRows = project.customization.item_icons ?? [];
  const mapRows = project.customization.map_textures ?? [];
  const changed = mapRows.length +
    extraKinds.reduce(
      (sum, key) => sum + (project.customization[key] ?? []).length,
      0,
    ) +
    heroColors.length +
    itemRows.length +
    itemNameCounts(project).saved +
    heroTagCounts(project).saved +
    namePictureCounts(project).saved +
    effectEditCounts(project).saved +
    objectCounts(project).saved;
  // Colors as the Colors page counts them: hero colors, or with a replacement model its
  // color rows (Surface changes). Shown, and enough to open Build & install; pausing uses `changed`.
  const colorState = colorAdapter(project, catalog);
  const colorChanges = colorState.changed;
  const shownChanges = changed - heroColors.length + colorChanges;
  const active = Boolean(project.customization.enabled);
  const enabled = mapRows.filter((r) => r.enabled !== false).length +
    extraKinds.reduce(
      (sum, key) =>
        sum +
        (project.customization[key] ?? []).filter((r) => r.enabled !== false)
          .length,
      0,
    ) +
    (project.customization.hero_materials?.enabled === false
      ? 0
      : heroColors.filter((r) => r.enabled !== false).length) +
    itemRows.filter((r) => r.enabled !== false).length +
    itemNameCounts(project).enabled +
    heroTagCounts(project).enabled +
    namePictureCounts(project).enabled +
    effectEditCounts(project).enabled +
    objectCounts(project).enabled;
  // Effects: Edit colors (Effects.tsx) or Replace a file (the shared layout below).
  const [effectsView, setEffectsView] = useState<EffectsView>("colors");
  const effectsColors: boolean = kind === "effects" && effectsView === "colors";
  const tabs = allTabs.filter((key) => key !== "maps" || mapTexturesOn());
  // Sounds has its own library (Sounds.tsx); annotated so the shared layout
  // below keeps its sound branches type-checked.
  const soundsTab: boolean = kind === "audio";
  const visibleRows = items.filter(
    (item) =>
      searchText(item).includes(query.toLowerCase()) &&
      (filter !== "changed" || item.row) &&
      (filter !== "available" || item.entry.supported),
  );
  // Icons: grouped as Rust labelled the pictures (hero, abilities 1 to 4, weapon, other).
  const groups = kind === "icons" ? iconGroups(visibleRows) : null;
  const visible = groups ? groups.flatMap((group) => group.items) : visibleRows;
  const pageSize = 48,
    pageCount = Math.max(1, Math.ceil(visible.length / pageSize)),
    shownPage = Math.min(page, pageCount - 1);
  const selection = items.find((item) => item.key === selected) ?? null;
  const gameChanged = changedByGame(items, active);
  // The tabs with a row whose file is gone (`FILE_GONE`) or that a game update changed (`GAME_CHANGED`): each marks its box, whichever is open.
  const elsewhereKey = movedAll.map((entry) => entry.target).join("|");
  const marked = useMemo(() => {
    const away = elsewhereKey.split("|");
    const of = (key: ExtraKind, saved: ResourceReplacement[] | undefined) =>
      attentionOf(assetItems(catalog?.[key] ?? [], saved ?? []).filter((item) => key !== "icons" || !away.some((target) => sameTarget(item.entry.target, target))), active);
    return { icons: of("icons", iconRows), audio: of("audio", soundRows), effects: of("effects", effectRows) };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `goneVersion`, `pictureVersion`: the files found gone or unreadable are read inside
  }, [catalog, active, elsewhereKey, iconRows, soundRows, effectRows, goneVersion, pictureVersion]);
  // Which files of the rows in Icons are no picture, for its box, whichever tab is open.
  const iconFiles = useMemo(() => {
    const away = elsewhereKey.split("|");
    return assetItems(catalog?.icons ?? [], iconRows ?? []).filter((item) => ["Replaced", NOT_A_PICTURE_STATUS].includes(replacementStatus(item, active)) && !/\.vsvg_c$/i.test(item.entry.target) && !away.some((target) => sameTarget(item.entry.target, target)))
      .map((item) => ({ target: item.entry.target, source: item.row?.source ?? "" }));
    // eslint-disable-next-line react-hooks/exhaustive-deps -- as in `marked`
  }, [catalog, active, elsewhereKey, iconRows, goneVersion, pictureVersion]);
  useIconFiles(project.original_model, iconFiles);
  // Only shown (the chip, the sentences and the tabs' own sentences): the game's name of the
  // hero in the interface language.
  const hero =
    shownHero(project.hero_name) ||
    basename(project.original_model).replace(/\.vmdl(_c)?$/, "");
  // Every asset read needs the hero: without one the page asks for it and loads nothing.
  const noHero = !project.original_model;
  useEffect(() => {
    setSelected("");
    setQuery("");
    setPage(0);
    setBinding(null);
    attempted.current = "";
  }, [project.id, project.original_model]);
  useEffect(() => {
    const key = `${project.id}:${project.original_model}`;
    if (
      !noHero &&
      !catalog &&
      discover &&
      canDiscover &&
      !disabled &&
      !discovering &&
      attempted.current !== key
    ) {
      attempted.current = key;
      void discover();
    }
  }, [
    noHero,
    catalog,
    discover,
    canDiscover,
    disabled,
    discovering,
    project.id,
    project.original_model,
  ]);
  useEffect(() => setPage(0), [query, filter, kind]);
  // A failure's help leads to the icon or effect file its message names, once the hero's assets are there.
  useAskedRow(!catalog ? null : shownTab === "icons" ? "Icon" : shownTab === "effects" && !effectsColors ? "Effect" : null, ".extras-asset.selected", (name) => {
    const found = items.find((item) => isCalled(item.row, item.index, name));
    if (!found) return false;
    if (query || filter !== "all") { setQuery(""); setFilter("all"); return false; }
    setBinding(null);
    setSelected(found.key);
    setPage(Math.max(0, Math.floor(visible.indexOf(found) / pageSize)));
    return true;
  });
  // The box of Items says that a game update changed a saved item icon's file: for that the game's items are read
  // beside the page, where a saved icon could be marked, and again after Reload assets. The open tab reads them itself.
  const itemsRead = useRef(-1);
  const itemsWanted = canDiscover && active && itemRows.some((row) => row.enabled !== false && row.original_sha256);
  useEffect(() => {
    if (itemsTab || (!revision && keptItemCount() !== null)) itemsRead.current = revision;
    if (!itemsWanted || itemsRead.current === revision) return;
    itemsRead.current = revision;
    void readItems().then(() => setItemsLoaded((n) => n + 1), () => undefined);
  }, [itemsWanted, itemsTab, revision]);
  const current = useRef({ update, kind });
  current.current = { update, kind };
  function changeRows(next: ResourceReplacement[], activate = true) {
    current.current.update(
      changeCustomization(
        projectRef.current,
        { [current.current.kind]: next },
        activate,
      ),
    );
  }
  function edit(item: AssetItem, changes: Partial<ResourceReplacement>) {
    const saved = projectRef.current.customization[kind] ?? [];
    if (item.index >= 0)
      changeRows(
        saved.map((row, index) =>
          index === item.index ? { ...row, ...changes } : row,
        ),
      );
  }
  function addSource(item: AssetItem, source: string) {
    const saved = projectRef.current.customization[kind] ?? [];
    if (item.index >= 0) edit(item, { source });
    else if (saved.length < 128)
      changeRows([...saved, newReplacementRow(kind, item.entry, source)]);
    setSourceRevision((v) => v + 1);
  }
  function select(item: AssetItem) {
    if (binding !== null && item.entry.supported && !item.row) {
      const saved = projectRef.current.customization[kind] ?? [];
      changeRows(
        saved.map((row, index) =>
          index === binding
            ? {
                ...row,
                target: item.entry.target,
                original_sha256: item.entry.original_sha256 ?? undefined,
                allow_shared: false,
              }
            : row,
        ),
      );
      setBinding(null);
    }
    setSelected(item.key);
  }
  // Reload assets, by hand or by itself once when a preview finds the hero's assets stale (a game
  // update while the project was open); the previews ask again when the load has finished.
  const staleAssets = useStaleAssetsReload({
    catalog,
    discover: noHero ? undefined : discover,
    canDiscover,
    disabled,
    discovering,
    before: () => setRevision((v) => v + 1),
  });
  function reload() {
    if (staleAssets.reload) staleAssets.reload();
    else {
      clearExtraMediaCache();
      setRevision((v) => v + 1);
      void discover?.();
    }
  }
  // Lists made while the game's files could not be read are read again when a tab opens and they can be.
  const asking = useUnreadReload({
    catalog,
    place: shownTab,
    ask: () => api.extrasReadable(project),
    reload: staleAssets.reload,
    free: !staleAssets.disabled,
  });
  // Until then, and while such lists load again, Colors and Effects do not read from them.
  const holding = asking || (Boolean(catalog?.unread) && staleAssets.waiting);
  function tab(next: (typeof allTabs)[number]) {
    openTabs.set(project.id, next);
    setColors(next === "colors");
    setItemsTab(next === "items");
    setMapsTab(next === "maps");
    setObjectsTab(next === "objects");
    if (next === "objects") setObjectsOpened(true);
    if (next !== "colors" && next !== "items" && next !== "objects" && next !== "maps") setKind(next);
    setSelected("");
    setQuery("");
    setPage(0);
    setBinding(null);
  }
  function pauseAll() {
    const value = !enabled;
    const changes: Record<string, unknown> = Object.fromEntries(
      extraKinds.map((key) => [
        key,
        (project.customization[key] ?? []).map((row) => ({
          ...row,
          enabled: value,
        })),
      ]),
    );
    if (project.customization.hero_materials)
      changes.hero_materials = {
        ...project.customization.hero_materials,
        enabled: true,
        materials: heroColors.map((row) => ({ ...row, enabled: value })),
      };
    if (project.customization.item_icons)
      changes.item_icons = itemRows.map((row) => ({ ...row, enabled: value }));
    if (project.customization.map_textures)
      changes.map_textures = mapRows.map((row) => ({ ...row, enabled: value }));
    if (savedItemNames(project).length)
      changes.item_names = pausedItemNames(savedItemNames(project), value);
    if (savedHeroTags(project).length)
      changes.hero_tags = pausedHeroTags(savedHeroTags(project), value);
    if (savedNamePictures(project).length)
      changes.name_pictures = pausedNamePictures(savedNamePictures(project), value);
    if (savedRows(project).length)
      changes.effect_edits = pausedRows(savedRows(project), value);
    if (savedObjectRows(project).length)
      changes.ability_objects = pausedObjectRows(savedObjectRows(project), value);
    update(changeCustomization(project, changes, value));
  }
  /** One tile of the list (a picture, a sound or an effect). */
  function tile(item: AssetItem) {
                  const status = replacementStatus(item, active),
                    seconds = detailNumber(item.entry, "duration");
                  return (
                    <div role="listitem" key={item.key}>
                      <button
                        className={`extras-asset ${selected === item.key ? "selected" : ""} ${item.row ? "has-replacement" : ""}`}
                        aria-pressed={selected === item.key}
                        title={shownPlace(item.entry) || undefined}
                        onClick={() => select(item)}
                      >
                        {kind === "icons" && !item.missing ? (
                          <AssetThumbnail
                            hero={project.original_model}
                            entry={item.entry}
                            revision={revision}
                          />
                        ) : (
                          <div className={`extra-asset-symbol ${kind}`}>
                            <ExtraIcon
                              name={spec.icon}
                              size={kind === "icons" ? 30 : 21}
                            />
                          </div>
                        )}
                        <div className="extra-asset-name">
                          <strong>{shownAssetLabel(item.entry)}</strong>
                          <span>
                            {item.missing
                              ? t("Saved destination unavailable")
                              : kind === "icons"
                                ? `${item.entry.width ?? "—"} × ${item.entry.height ?? "—"}`
                                : kind === "audio" && seconds !== null
                                  ? `${duration(seconds)} · ${detailNumber(item.entry, "channels") === 2 ? t("Stereo") : t("Mono")}`
                                  : item.entry.path.split("/").slice(-2, -1)[0]}
                          </span>
                          {kind === "icons" && item.entry.picture && !item.missing && (
                            <small className="extra-asset-place">{shownPlace(item.entry)}</small>
                          )}
                        </div>
                        <span
                          className={`extra-asset-state ${status === "Replaced" ? "changed" : status === "Needs attention" || status === GAME_CHANGED || status === FILE_GONE || status === NOT_A_PICTURE_STATUS ? "attention" : ""}`}
                        >
                          {item.row ? (
                            <>
                              <ExtraIcon
                                name={
                                  status === "Replaced"
                                    ? "check"
                                    : status === "Paused"
                                      ? "pause"
                                      : "warning"
                                }
                                size={13}
                              />
                              {t(status)}
                            </>
                          ) : !item.entry.supported ? (
                            t("View only")
                          ) : item.entry.shared ? (
                            t("Shared")
                          ) : (
                            ""
                          )}
                        </span>
                      </button>
                    </div>
                  );

  }
  // Why Apply waits on Items and Map textures while the buttons are greyed.
  const waiting = disabled ? (discovering ? t("Loading assets…") : t("Another operation is running")) : "";
  // The boxes: what goes into the hero's mod, then what the app applies for every hero on this PC
  // (Items and Map textures are written into the app's own shared files, never into the mod).
  type Tab = (typeof allTabs)[number];
  // Each box's one line: how many the game has ("—" until loaded), then how many are changed.
  const number = (count: number) => count.toLocaleString("en-US");
  const known = (count: number | null | undefined, words: (count: number) => string) =>
    count === null || count === undefined ? "—" : words(count);
  const listedIcons = (project.customization.icons ?? []).filter((row) => !elsewhere.some((entry) => sameTarget(row.target ?? "", entry.target))).length;
  const place = (id: Tab, label: string, count: string, changes: number, attention: string | null = null, mark: string = m("Contains replacements")): StudioPlace<Tab> => ({
    id,
    label,
    value: changes > 0 ? `${count} · ${tp(changes, { one: "{count} changed", other: "{count} changed" })}` : count,
    tone: attention ? "attention" : changes > 0 ? "changed" : "quiet",
    title: attention ? t(attention) : changes > 0 ? t(mark) : undefined,
  });
  const iconCount = catalog ? catalog.icons.length - (rosterAll ? 1 : 0) - namesMoved.length - abilitiesAll.length : null;
  const inMod: StudioPlace<Tab>[] = [
    place("icons", t(specs.icons.title), known(iconCount, (n) => tp(n, { one: "{count} found", other: "{count} found" }, { count: number(n) })), listedIcons, marked.icons),
    place("audio", t(specs.audio.title), known(catalog?.audio.length, (n) => tp(n, { one: "{count} found", other: "{count} found" }, { count: number(n) })), project.customization.audio?.length ?? 0, marked.audio),
    place("effects", t(specs.effects.title), known(catalog?.effects.length, (n) => tp(n, { one: "{count} file", other: "{count} files" }, { count: number(n) })), (project.customization.effects?.length ?? 0) + savedRows(project).length, marked.effects),
    place("colors", t("Colors"), known(modelEnabled(project) ? Object.keys(project.materials).length : catalog?.materials?.length, (n) => tp(n, { one: "{count} material", other: "{count} materials" }, { count: number(n) })), colorChanges, colorState.materials.some((material) => material.state === "game-changed") ? GAME_CHANGED : null, m("Contains color changes")),
    place("objects", t("Objects"), known(keptObjectCount(project.original_model), (n) => tp(n, { one: "{count} object", other: "{count} objects" }, { count: number(n) })), savedObjectRows(project).length, objectAttention(project)),
  ];
  // Map texture changes stay off on this PC until their notice is accepted (a project that holds some counts as accepted).
  const everyHero: StudioPlace<Tab>[] = [
    // The tab's name as the build's error help names it ("Extras → Items"): `${t("Items")}`.
    place("items", `${t("Items")}`, known(keptItemCount(), (n) => tp(n, { one: "{count} item", other: "{count} items" }, { count: number(n) })), itemRows.length + itemNameCounts(project).saved, itemsAttention(project)),
    ...(tabs.includes("maps") ? [place("maps", t("Map textures"), !mapsOn && !mapRows.length ? t("Off") : known(mapPictureCount(), (n) => tp(n, { one: "{count} picture", other: "{count} pictures" }, { count: number(n) })), mapRows.length, mapRows.some((row) => mapFileGone(project, row)) ? FILE_GONE : null)] : []),
  ];
  // The amber boxes, for the bar at the foot: which ones, and each one's word.
  const markedLine = markedBoxes([...inMod, ...everyHero].flatMap((box) => box.tone === "attention" && box.title ? { label: box.label, word: box.title } : []));
  return (
    <StaleAssetsContext.Provider value={staleAssets}>
    <div className="extras-shell extras-studio">
      <StudioPageHead
        className="extras-head"
        cardWide
        sideTogether
        step={t("CHARACTER CUSTOMIZATION")}
        title={t("Extras")}
        hero={hero || undefined}
        text={t("Replace the hero's icons, sounds and effects with your own files, or change its colors.")}
        explanations={<Explanations />}
        card={
          <>
            <div className="extras-guide">
              <span>
                <b>1</b>{t("Choose an asset")}
              </span>
              <i />
              <span>
                <b>2</b>{t("Preview & replace")}
              </span>
              <i />
              <span>
                <b>3</b>{t("Build & install")}
              </span>
            </div>
            <div className="extras-head-state">
              {shownChanges > 0 && (
                <span className="extra-change-count">
                  <span />
                  {tp(shownChanges, { one: "{count} change", other: "{count} changes" })}
                </span>
              )}
              <small>{t("Save your project to keep your changes")}</small>
              <button
                type="button"
                className="studio-action-box"
                onClick={reload}
                disabled={disabled || discovering || !discover || !canDiscover || noHero}
              >
                <ExtraIcon name="refresh" size={15} />
                {discovering
                  ? t("Loading assets…")
                  : catalog
                    ? t("Reload assets")
                    : t("Load character assets")}
              </button>
            </div>
          </>
        }
      />
      {!active && changed > 0 && (
        <div className="extra-banner">
          <ExtraIcon name="pause" />
          <div>
            <strong>{t("Your saved extras are paused")}</strong>
            <p>
              {t("Project customization is off. Enable it to include your saved changes in the next build.")}
            </p>
          </div>
          <button
            disabled={disabled}
            onClick={() => update(changeCustomization(project, {}))}
          >
            {t("Enable customization")}
          </button>
        </div>
      )}
      {noHero ? (
        <section className="extras-library" aria-label={t("Choose the hero first")}>
          <div className="extra-empty">
            <div className="extra-empty-symbol">
              <ExtraIcon name="image" size={32} />
            </div>
            <h3>{t("Choose the hero first")}</h3>
            <p>
              {t("Choose the hero your mod replaces in Character & model, then return here to load its icons, sounds, effects and colors.")}
            </p>
          </div>
        </section>
      ) : (
      <>
      <StudioPlaces
        className="extras-places"
        label={t("Extras categories")}
        base="extras"
        ids={{ tab: (id) => `extras-tab-${id}`, panel: (id) => (id === "objects" ? "extras-panel-objects" : "extras-panel") }}
        active={shownTab}
        onSelect={tab}
        groups={[
          { id: "mod", label: t("In the hero’s mod"), places: inMod },
          { id: "every-hero", label: t("For every hero · applied on this PC"), places: everyHero },
        ]}
      />
      {objectsOpened && (
        <Objects
          key={project.id}
          project={project}
          update={update}
          disabled={disabled}
          canLoad={canDiscover}
          hero={hero}
          revision={revision}
          shown={objectsTab}
          operate={operate}
          autoPreviews={autoPreviews}
          openSetup={openSetup}
          reviewBuild={reviewBuild}
          fail={fail}
          loaded={() => setObjectsLoaded((v) => v + 1)}
        />
      )}
      {objectsTab ? null : mapsTab ? (
        <MapTextures project={project} update={update} disabled={disabled} expert={expert} waiting={waiting} openSetup={openSetup} />
      ) : itemsTab ? (
        <Items
          project={project}
          update={update}
          disabled={disabled}
          canLoad={canDiscover}
          openSetup={openSetup}
          revision={revision}
          expert={expert}
          waiting={waiting}
          loaded={() => setItemsLoaded((v) => v + 1)}
        />
      ) : colors ? (
        <HeroColors
          project={project}
          update={update}
          disabled={disabled}
          catalog={holding ? null : catalog}
          discovering={discovering || holding}
          canDiscover={canDiscover && Boolean(discover)}
          reload={reload}
          openSetup={openSetup}
          openPreparation={openPreparation}
          revision={revision}
          heroName={hero}
        />
      ) : soundsTab ? (
        <Sounds
          key={`${project.id}:${project.original_model}`}
          project={project}
          update={update}
          disabled={disabled}
          catalog={catalog}
          discovering={discovering}
          canDiscover={canDiscover}
          canReload={Boolean(discover)}
          reload={reload}
          openSetup={openSetup}
          revision={revision}
          hero={hero}
        />
      ) : effectsColors ? (
        <Effects
          key={`${project.id}:${project.original_model}`}
          project={project}
          update={update}
          disabled={disabled}
          catalog={catalog}
          discovering={discovering || holding}
          canDiscover={canDiscover}
          canReload={Boolean(discover)}
          reload={reload}
          openSetup={openSetup}
          revision={revision}
          hero={hero}
          view={effectsView}
          setView={setEffectsView}
        />
      ) : (
      <>
      {kind === "effects" && (
        <EffectsReplaceBar project={project} revision={revision} view={effectsView} setView={setEffectsView} />
      )}
      <div
        id="extras-panel"
        role="tabpanel"
        aria-labelledby={`extras-tab-${kind}`}
        className={`extras-layout extras-layout-${kind}`}
      >
        {(roster || abilities.length > 0) && (
          <p className="extras-moved" role="note">
            <span aria-hidden="true">→ </span>
            {sentences(
              !roster
                ? t("{hero}’s ability pictures are on the Select screen page, with the hero tags and the menu animations.", { hero })
                : namesMoved.length
                ? t("{hero}’s roster picture and name picture are on the Select screen page, with the hero tags and the menu animations.", { hero })
                : t("{hero}’s roster picture ({label}) is on the Select screen page, with the hero tags and the menu animations.", { hero, label: shownAssetLabel(roster) }),
              roster && abilities.length > 0 ? t("The ability pictures are there too.") : "",
            )}
            {openSelectScreen && (
              <button type="button" className="studio-action-box" onClick={openSelectScreen}>
                {t("Open Select screen")}
              </button>
            )}
          </p>
        )}
        <section className="extras-library" aria-label={t(KIND_WORDS[kind].assets)}>
          <div className="extras-library-heading">
            <div>
              <h2>{t(KIND_WORDS[kind].library)}</h2>
              <Explain label={t(KIND_WORDS[kind].library)}><p>{t(spec.description)}</p></Explain>
            </div>
            <span className="extra-library-count">
              {catalog ? tp(items.length, { one: "{count} assets", other: "{count} assets" }) : t("From your game")}
            </span>
          </div>
          <div className="extras-search">
            <ExtraIcon name="search" size={18} />
            <input
              aria-label={t(KIND_WORDS[kind].search)}
              placeholder={t(KIND_WORDS[kind].placeholder)}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
            {query && (
              <button aria-label={t("Clear search")} onClick={() => setQuery("")}>
                <ExtraIcon name="close" size={16} />
              </button>
            )}
          </div>
          <div className="extras-filters">
            <div role="group" aria-label={t("Asset filter")}>
              {[
                ["all", t("All assets")],
                ["changed", t("Changed ({count})", { count: listedRows.length })],
                ["available", t("Replaceable")],
              ].map(([key, label]) => (
                <button
                  key={key}
                  aria-pressed={filter === key}
                  onClick={() => setFilter(key)}
                >
                  {label}
                </button>
              ))}
            </div>
            {binding !== null && (
              <button
                className="extra-text-button"
                onClick={() => setBinding(null)}
              >
                {t("Cancel destination change")}
              </button>
            )}
          </div>
          {binding !== null && (
            <p className="extra-inline-note">
              {t("Choose a replaceable asset without an existing replacement to assign your saved file.")}
            </p>
          )}
          <GameChangedList
            count={gameChanged.length}
            disabled={disabled}
            keep={() => changeRows(keepReplacements(projectRef.current.customization[kind] ?? [], gameChanged), false)}
          />
          {discovering ? (
            <div className="extra-empty">
              <span className="extra-spinner" />
              <h3>{t("Finding {hero}’s assets", { hero })}</h3>
              <p>
                {t("Reading icons, sound files and effects from your game archive.")}
              </p>
            </div>
          ) : !catalog && filter !== "changed" ? (
            <div className="extra-empty">
              <div className="extra-empty-symbol">
                <ExtraIcon name={spec.icon} size={32} />
              </div>
              <h3>
                {canDiscover
                  ? t("Load your character’s assets")
                  : t("Connect your game to get started")}
              </h3>
              <p>
                {canDiscover
                  ? t("Browse the original assets before choosing what to replace. Your saved replacements stay in Changed.")
                  : t("Choose the original game VPK in Settings, then return here to load this character’s icons, sounds and effects.")}
              </p>
              {canDiscover ? (
                <button
                  className="extra-primary"
                  onClick={reload}
                  disabled={disabled || !discover}
                >
                  {t("Load character assets")}
                  <ExtraIcon name="arrow" size={16} />
                </button>
              ) : (
                openSetup && (
                  <button className="extra-primary" onClick={openSetup}>
                    {t("Open Settings")}
                    <ExtraIcon name="arrow" size={16} />
                  </button>
                )
              )}
            </div>
          ) : visible.length === 0 ? (
            <div className="extra-empty">
              <ExtraIcon name={query ? "search" : spec.icon} size={32} />
              <h3>
                {query
                  ? t("No matching assets")
                  : filter === "changed"
                    ? t("No replacements yet")
                    : t("No assets found in this category")}
              </h3>
              <p>
                {query
                  ? t("Try another name or clear your filters.")
                  : filter === "changed"
                    ? t("Select an original asset in All assets, then drop in a replacement.")
                    : t("Discovery uses the selected model, known character aliases and linked game resources.")}
              </p>
              {(query || filter !== "all") && (
                <button
                  onClick={() => {
                    setQuery("");
                    setFilter("all");
                  }}
                >
                  {t("Show all assets")}
                </button>
              )}
            </div>
          ) : (
            groups ? (
              <div className="extras-assets extras-icon-groups">
                {(iconGroups(visible.slice(shownPage * pageSize, (shownPage + 1) * pageSize)) ?? []).map((group) => (
                  <section key={group.id} className="extras-icon-group" aria-label={t(PICTURE_GROUPS.find((g) => g.id === group.id)!.title, { hero })}>
                    <h3>{t(PICTURE_GROUPS.find((g) => g.id === group.id)!.title, { hero })}</h3>
                    <div className="extras-icon-grid" role="list">
                      {group.items.map((item) => tile(item))}
                    </div>
                  </section>
                ))}
              </div>
            ) : (
            <div
              className={`extras-assets ${kind === "icons" ? "extras-icon-grid" : "extras-asset-list"}`}
              role="list"
            >
              {visible
                .slice(shownPage * pageSize, (shownPage + 1) * pageSize)
                .map((item) => tile(item))}
            </div>
            )
          )}
          {visible.length > pageSize && (
            <div className="extras-pagination">
              <button
                aria-label={t("Previous assets page")}
                disabled={shownPage === 0}
                onClick={() => setPage(shownPage - 1)}
              >
                {tc("page", "Previous")}
              </button>
              <span>
                {t("Page {page} of {count}", { page: shownPage + 1, count: pageCount })}
              </span>
              <button
                aria-label={t("Next assets page")}
                disabled={shownPage + 1 >= pageCount}
                onClick={() => setPage(shownPage + 1)}
              >
                {tc("page", "Next")}
              </button>
            </div>
          )}
          {catalog && (
            <div className="extras-library-footer">
              <ExtraIcon name="folder" size={15} />
              <span>{t("Assets for {hero} · shared resources are labeled", { hero })}</span>
            </div>
          )}
        </section>
        <aside className="extras-inspector" aria-label={t("Replacement editor")}>
          {selection ? (
            <ReplacementEditor
              key={`${kind}:${selection.key}`}
              item={selection}
              kind={kind}
              hero={project.original_model}
              revision={revision}
              sourceRevision={sourceRevision}
              disabled={disabled}
              active={active}
              full={rows.length >= 128}
              edit={(changes) => edit(selection, changes)}
              add={(path) => addSource(selection, path)}
              remove={() =>
                changeRows(
                  rows.filter((_, i) => i !== selection.index),
                  false,
                )
              }
              chooseDestination={() => {
                setBinding(selection.index);
                setFilter("all");
                setQuery("");
              }}
            >
              {kind === "icons" && selection.entry.picture && !selection.missing && (
                <p className="extra-picture-place">
                  <strong>{t("Where the game shows it")}</strong>
                  {shownPlace(selection.entry)}
                </p>
              )}
            </ReplacementEditor>
          ) : (
            <div className="extra-editor-empty">
              <div className="extra-comparison-illustration" aria-hidden="true">
                <div>
                  <ExtraIcon name={spec.icon} size={32} />
                </div>
                <ExtraIcon name="arrow" size={24} />
                <div>
                  <ExtraIcon name="upload" size={30} />
                </div>
              </div>
              <span className="extras-eyebrow">{t("PREVIEW & REPLACE")}</span>
              {shortEmpty ? <div className="extra-empty-title"><h2>{t("Start with the original")}</h2>{startExplain()}</div> : <h2>{t("Start with the original")}</h2>}
              <p>
                {t(KIND_WORDS[kind].choose)}
              </p>
              {!shortEmpty && startExplain()}
            </div>
          )}
        </aside>
      </div>
      </>
      )}
      </>
      )}
      {catalog?.warnings.length ? (
        <details className="extras-discovery-notes">
          <summary>
            <ExtraIcon name="warning" size={16} />
            {t("Discovery notes ({count})", { count: catalog.warnings.length })}
          </summary>
          {catalog.warnings.map((warning, index) => (
            <p key={index}>{showListNote(warning)}</p>
          ))}
        </details>
      ) : null}
      <StudioActionBar
        atFoot
        tone={markedLine || (modelEnabled(project) && !project.dmx) ? "attention" : active && enabled > 0 ? "ok" : "quiet"}
        title={tp(active ? enabled : 0, { one: "{count} active change", other: "{count} active changes" })}
        text={sentences(markedLine,
              markedLine && !(modelEnabled(project) && !project.dmx) ? ""
                : modelEnabled(project) && !project.dmx
                // A model chosen and not prepared (a new one, or after a hero change) has no game-ready file yet.
                ? project.preparation_source
                  ? t("Your replacement model is not prepared yet: prepare it, or untick Include replacement model and textures in Build options to build only the extras")
                  : t("No replacement model is chosen yet: add one, or untick Include replacement model and textures in Build options to build only the extras")
                : modelEnabled(project)
                ? colorChanges > 0
                  // The header counts these (the replacement's color rows); Pause all never touches them.
                  ? tp(colorChanges, { one: "Your replacement model stays included, with its {count} color change, which Pause all extras does not pause", other: "Your replacement model stays included, with its {count} color changes, which Pause all extras does not pause" })
                  : t("Your replacement model stays included")
                : t("Extras-only project · original model stays included"))
        }
      >
          {changed > 0 && (
            <button
              type="button"
              className="studio-action-box"
              disabled={disabled}
              onClick={pauseAll}
            >
              {enabled ? t("Pause all extras") : t("Resume all extras")}
            </button>
          )}
          <details className="extras-settings">
            <summary className="studio-action-box">
              <ExtraIcon name="settings" size={17} />
              {t("Build options")}
            </summary>
            <div>
              <label>
                <input
                  type="checkbox"
                  checked={active}
                  disabled={disabled}
                  onChange={(e) =>
                    update(
                      changeCustomization(
                        project,
                        {
                          enabled: e.target.checked,
                          ...(!e.target.checked ? { model_enabled: true } : {}),
                        },
                        false,
                      ),
                    )
                  }
                />
                {t("Enable project customization")}
              </label>
              <p>
                {t("This shared setting also controls saved physics, surface and equipment changes.")}
              </p>
              <label>
                <input
                  type="checkbox"
                  checked={project.customization.model_enabled ?? true}
                  disabled={disabled}
                  onChange={(e) =>
                    update(
                      changeCustomization(
                        project,
                        { model_enabled: e.target.checked },
                        !e.target.checked || active,
                      ),
                    )
                  }
                />
                {t("Include replacement model and textures")}
              </label>
            </div>
          </details>
          {reviewBuild && (
            <button
              type="button"
              className="primary"
              disabled={disabled || !(changed || shownChanges)}
              onClick={reviewBuild}
            >
              {t("Build & install")}
            </button>
          )}
      </StudioActionBar>
    </div>
    </StaleAssetsContext.Provider>
  );
}

/** A replacement picture whose file does not read as a picture: said plainly, the cause under it.
 * Other preview failures keep the usual "Preview unavailable". */
function pictureError(error: string) {
  if (!isNotAPicture(error)) return null;
  return (
    <div className="extra-preview-placeholder extra-error" role="status">
      <ExtraIcon name="warning" size={26} />
      <strong>{t(NOT_A_PICTURE)}</strong>
      <p>{error}</p>
    </div>
  );
}
export function ReplacementEditor({
  item,
  kind,
  hero,
  revision,
  sourceRevision,
  disabled,
  active,
  full,
  edit,
  add,
  remove,
  chooseDestination,
  children,
  previewKind,
  eyebrow,
  title,
  association,
  silence,
  silenceRefusal = "",
  soundEdit,
  previewError,
  heading,
}: {
  /** Items only: its own heading (the item's name with Rename) in place of the eyebrow, title and status. */
  heading?: ReactNode;
  /** Sounds only: the way into the sound editor; an edited sound shows only it, not the old volume and timing. */
  soundEdit?: ReactNode;
  /** Sounds only: shown instead of a replacement preview error when it returns something. */
  previewError?: (error: string) => ReactNode;
  /** Sounds only: "Silence this sound" (a row without a file). Others leave it out. */
  silence?: () => void;
  /** Why this sound cannot be silenced ("" when it can). */
  silenceRefusal?: string;
  /** The heading as given (item names keep their hyphens). */
  title?: string;
  /** Shown under the heading (Sounds: tags, variation picker, Replace all). */
  children?: ReactNode;
  /** Previews of another catalog than the hero's (Items: the game's item pictures). */
  previewKind?: "items";
  /** Replaces "SELECTED ICON" and the like. */
  eyebrow?: string;
  /** Replaces the Association line of File details. */
  association?: ReactNode;
  item: AssetItem;
  kind: ExtraKind;
  hero: string;
  revision: number;
  sourceRevision: number;
  disabled: boolean;
  active: boolean;
  full: boolean;
  edit: (changes: Partial<ResourceReplacement>) => void;
  add: (path: string) => void;
  remove: () => void;
  chooseDestination: () => void;
}) {
  const t = useT();
  useGameNames();
  usePictureChecks();
  const { entry, row } = item,
    volume = row?.volume_percent ?? 100,
    source = row?.source ?? "",
    [volumeDraft, setVolumeDraft] = useState(String(volume));
  useEffect(() => setVolumeDraft(String(volume)), [volume]);
  const request = {
    hero_path: hero,
    target: entry.target,
    kind: previewKind ?? kind,
    max_dimension: 512,
  };
  const identity = `${entry.original_sha256 ?? ""}:${revision}`;
  const status = replacementStatus(item, active),
    length = detailNumber(entry, "duration"),
    previewOnly = !entry.supported && !item.missing,
    silenced = kind === "audio" && isSilenced(row),
    soundEdited = kind === "audio" && !silenced && hasEdit(row);
  const setVolume = (value: number) => {
    if (Number.isFinite(value))
      edit({ volume_percent: Math.min(200, Math.max(0, Math.round(value))) });
  };
  return (
    <>
      {heading ?? (
      <header className="extra-inspector-heading">
        <div>
          <span className="extras-eyebrow">
            {eyebrow ?? t(KIND_WORDS[kind].selected)}
          </span>
          <h2>{title ?? shownAssetLabel(entry)}</h2>
        </div>
        <span className={`extra-pill ${statusPill(status)}`}>
          {t(status)}
        </span>
      </header>
      )}
      {children}
      {status === GAME_CHANGED && (
        <GameChangedNotice disabled={disabled} applied={previewKind === "items" && itemsFileOn()} keep={() => edit({ original_sha256: entry.original_sha256 ?? undefined })} />
      )}
      {item.missing ? (
        <div className="extra-editor-notice">
          <ExtraIcon name="warning" />
          <strong>{t("Choose an available game destination")}</strong>
          <p>
            {silenced
              ? t("This silenced sound is not in the loaded catalog. It stays silenced once you choose where it goes.")
              : t("This saved replacement is not in the loaded catalog. Your source file is retained.")}
          </p>
          <button disabled={disabled} onClick={chooseDestination}>
            {t("Choose destination")}
          </button>
        </div>
      ) : (
        <>
          <div
            className={`extra-comparison ${kind === "audio" ? "audio" : ""} ${previewOnly && !row ? "original-only" : ""}`}
          >
            <section>
              <div className="extra-preview-label">
                <span>{t("Original")}</span>
                <small>
                  {kind === "icons"
                    ? `${entry.width ?? "—"} × ${entry.height ?? "—"}`
                    : length !== null
                      ? t("{value}s", { value: length.toFixed(2) })
                      : ""}
                </small>
              </div>
              <AssetPreview
                request={request}
                identity={identity}
                kind={kind}
                label="Original"
                disabled={disabled}
              />
            </section>
            {(!previewOnly || row) && <section>
              <div className="extra-preview-label">
                <span>{t("Your replacement")}</span>
                {row && (
                  <small>
                    {silenced ? t("Silenced") : soundEdited ? t("Edited") : kind === "audio" ? t("{volume}% volume", { volume }) : t("Preview")}
                  </small>
                )}
              </div>
              {silenced ? (
                <div className="extra-media extra-media-audio">
                  <div className="extra-preview-placeholder extra-silenced" role="status">
                    <ExtraIcon name="volume" size={34} />
                    <span>{t("Silenced: the game plays nothing for this sound.")}</span>
                  </div>
                </div>
              ) : isFileGone(source) ? (
                <GoneFile kind={kind} change={entry.supported} />
              ) : soundEdited ? (
                <div className="extra-media extra-media-audio">
                  <div className="extra-preview-placeholder" role="status">
                    <ExtraIcon name="volume" size={34} />
                    <span>{t("Edited: listen to exactly what the game will play in the editor.")}</span>
                  </div>
                </div>
              ) : <AssetPreview
                request={
                  source
                    ? {
                        ...request,
                        source,
                        fit: row?.fit ?? "contain",
                        audio_fit: row?.audio_fit ?? "exact",
                      }
                    : null
                }
                identity={`${identity}:${sourceRevision}`}
                kind={kind}
                label="Replacement"
                errorView={previewError ?? (kind === "icons" ? pictureError : undefined)}
                volume={volume}
                disabled={disabled}
              />}
            </section>}
          </div>
          {kind === "effects" && (
            <p className="extra-inline-note">
              {t("This viewer shows particle structure. Check the animated effect in game after building.")}
            </p>
          )}
          {previewOnly && !row && (
            <p className="extra-original-kept">
              <strong>{t("Original kept")}</strong>
              {t(KIND_WORDS[kind].notAvailable)}
            </p>
          )}
          {previewOnly && row && (
            <div className="extra-editor-notice">
              <ExtraIcon name="warning" />
              <strong>{t("This saved replacement is unavailable")}</strong>
              <p>
                {t(KIND_WORDS[kind].keepOriginal)}
              </p>
            </div>
          )}
        </>
      )}
      <div className="extra-edit-controls">
        {entry.supported && <ExtraDropzone
          kind={kind}
          source={source}
          disabled={
            disabled || item.missing || !entry.supported || (!row && full)
          }
          change={add}
        />}
        {entry.supported && !row && full && (
          <p className="extra-error">
            {t("This category already has {count} replacements. Remove one before adding another.", { count: 128 })}
          </p>
        )}
        {silence && entry.supported && !item.missing && !silenced && (
          <div className="extra-silence">
            <button
              type="button"
              className="extra-secondary"
              disabled={disabled || (!row && full) || Boolean(silenceRefusal)}
              onClick={silence}
            >
              <ExtraIcon name="volume" size={16} />
              {t("Silence this sound")}
            </button>
            <small>
              {silenceRefusal ||
                (row
                  ? t("Instead of your file: the game plays nothing for this sound.")
                  : t("No file needed: the game plays nothing for this sound."))}
            </small>
          </div>
        )}
        {entry.supported && row && kind === "icons" && (
          <fieldset className="extra-image-fit">
            <legend>{t("Image fit")}</legend>
            <div>
              {IMAGE_FITS.map(([value, label, hint]) => (
                <button
                  key={value}
                  type="button"
                  aria-pressed={(row.fit ?? "contain") === value}
                  disabled={disabled}
                  onClick={() =>
                    edit({ fit: value as ResourceReplacement["fit"] })
                  }
                >
                  <strong>{t(label)}</strong>
                  <small>{t(hint)}</small>
                </button>
              ))}
            </div>
          </fieldset>
        )}
        {entry.supported && row && kind === "audio" && !silenced && soundEdit}
        {entry.supported && row && kind === "audio" && !silenced && !(soundEdit && soundEdited) && (
          <div className="extra-volume">
            <div className="extra-volume-heading">
              <label htmlFor="replacement-volume">
                <ExtraIcon name="volume" size={18} />
                {t("Replacement volume")}
              </label>
              <div>
                <input
                  aria-label={t("Replacement volume percent")}
                  type="number"
                  min="0"
                  max="200"
                  step="1"
                  value={volumeDraft}
                  disabled={disabled}
                  onChange={(e) => {
                    setVolumeDraft(e.target.value);
                    if (
                      e.target.value !== "" &&
                      Number(e.target.value) >= 0 &&
                      Number(e.target.value) <= 200
                    )
                      setVolume(Number(e.target.value));
                  }}
                  onBlur={() => {
                    const value =
                      volumeDraft === "" ? 100 : Number(volumeDraft);
                    setVolume(value);
                    setVolumeDraft(
                      String(
                        Math.max(
                          0,
                          Math.min(
                            200,
                            Math.round(Number.isFinite(value) ? value : 100),
                          ),
                        ),
                      ),
                    );
                  }}
                />
                <span>%</span>
                <button
                  className="extra-text-button"
                  disabled={disabled || volume === 100}
                  onClick={() => setVolume(100)}
                >
                  {t("Reset")}
                </button>
              </div>
            </div>
            <input
              id="replacement-volume"
              type="range"
              min="0"
              max="200"
              step="1"
              value={volume}
              disabled={disabled}
              onChange={(e) => setVolume(Number(e.target.value))}
            />
            <div className="extra-volume-scale">
              <span>{t("0% · Silent")}</span>
              <span>{t("100% · Original level")}</span>
              <span>200% · 2×</span>
            </div>
            <p>{t("Applied to your replacement preview and the built mod.")}</p>
            <div className="extra-audio-timing">
              <label htmlFor="extra-audio-fit">{t("Sound timing")}</label>
              <select
                id="extra-audio-fit"
                value={row.audio_fit ?? "exact"}
                disabled={disabled}
                onChange={(e) =>
                  edit({
                    audio_fit: e.target
                      .value as ResourceReplacement["audio_fit"],
                  })
                }
              >
                <option value="pad">
                  {t("Match original timing · pad shorter audio")}
                </option>
                <option value="trim">
                  {t("Match original timing · allow trimming longer audio")}
                </option>
                <option value="exact">{t("Exact source format and length")}</option>
              </select>
              <small>
                {sentences(t("Preserves the original game timing and loop points."), length !== null ? t("Target: {seconds} seconds.", { seconds: length.toFixed(2) }) : "")}
              </small>
            </div>
          </div>
        )}
        {entry.shared && (entry.supported || row) && (
          <div className="extra-shared">
            <ExtraIcon name="warning" size={18} />
            <div>
              <strong>{t("Shared game resource")}</strong>
              <p>
                {t("Replacing this asset can also change other characters that use it.")}
              </p>
              {row && (
                <label>
                  <input
                    type="checkbox"
                    checked={row.allow_shared ?? false}
                    disabled={disabled}
                    onChange={(e) => edit({ allow_shared: e.target.checked })}
                  />
                  {t("Include this shared replacement")}
                </label>
              )}
            </div>
          </div>
        )}
        {row && (
          <div className="extra-replacement-actions">
            <label className="extra-toggle">
              <input
                type="checkbox"
                checked={row.enabled !== false}
                disabled={disabled}
                onChange={(e) => edit({ enabled: e.target.checked })}
              />
              <span aria-hidden="true" />
              <strong>{t("Include in build")}</strong>
            </label>
            <button
              className="extra-remove"
              disabled={disabled}
              onClick={remove}
            >
              <ExtraIcon name="close" size={15} />
              {silenced ? t("Remove silence") : t("Remove replacement")}
            </button>
          </div>
        )}
        <details className="extra-file-details">
          <summary>
            {t("File details")}
            <ExtraIcon name="folder" size={15} />
          </summary>
          <dl>
            {previewOnly && <>
              <dt>{t("Why replacement is unavailable")}</dt>
              <dd>
                {entry.reason
                  ? showViewOnlyReason(withoutIntegrityHead(entry.reason))
                  : t("This format is not supported for replacement yet.")}
              </dd>
            </>}
            <dt>{t("Game destination")}</dt>
            <dd>{entry.target || t("Not assigned")}</dd>
            {source && (
              <>
                <dt>{t("Replacement source")}</dt>
                <dd>{source}</dd>
              </>
            )}
            {silenced && (
              <>
                <dt>{t("Replacement")}</dt>
                <dd>{t("Silence (no file)")}</dd>
              </>
            )}
            <dt>{t("Association")}</dt>
            <dd>
              {association ?? (entry.association === "other_hero_voice"
                ? t("Another hero’s voice line about this hero · shared")
                : entry.shared
                  ? t("Linked resource · potentially shared")
                  : t("Selected character’s assets"))}
            </dd>
          </dl>
        </details>
      </div>
    </>
  );
}
