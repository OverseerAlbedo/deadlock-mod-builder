/** The Colors page's material list: All / Changed (and Weapon when the hero's weapon is known), search, groups with small headings, and rows
 * with a thumbnail of the base color, a dot of your color, what changed and a state pill. A
 * listbox: arrow keys, Home and End move the selection; thumbnails load when a row is seen.
 * Pointing at a row (or moving to it with the keys) reports it with `point`, so the 3D view can
 * light that material; `pointed` marks the row of the part the pointer is on in the 3D view. */
import { useEffect, useId, useMemo, useRef, type KeyboardEvent, type ReactNode } from "react";
import { ExtraIcon } from "./Icons";
import { GameChangedList } from "./GameChanged";
import { useVisible } from "./media";
import { changeSummary, type ColorMaterial, type ColorMode, type Rgb } from "./colorAdapter";
import { cssColor } from "./colorMath";
import { rangeSwatches } from "./ColorRangeCard";
import { m, t, tc, tp, useT } from "../i18n";
import { ReachBadge } from "../components/ReachBadge";
import { Explain, useExplanations } from "../studio/Explanations";
import { rowBadge } from "../components/reach";
// i18n-area: colors

export type ListFilter = "all" | "changed" | "weapon";
/** Which materials the weapon is drawn with, and which of them the body uses as well. The page
 * takes both from the 3D view's meshes, whose weapon mark comes from Rust. */
export interface WeaponMaterials { weapon: ReadonlySet<string>; body: ReadonlySet<string> }
/** The line a material used by both the weapon and the body shows. */
export const WEAPON_AND_BODY = m("Used by the weapon and the body");
export const onWeaponAndBody = (id: string, weapon?: WeaponMaterials) => Boolean(weapon?.weapon.has(id) && weapon.body.has(id));
/** The state pills; a material other models use shows the "Also used" badge instead (`MATERIAL_BADGE`). */
export const STATE_PILLS: Record<ColorMaterial["state"], string> = {
  changed: m("Changed"), "game-changed": m("Changed by a game update"), paused: m("Paused"), shared: "", "view-only": m("View only"), missing: m("Unavailable"), original: "",
};
/** The badge of a material the game's data names for other models (reach table, `hero_materials`). */
export const MATERIAL_BADGE = rowBadge("hero_materials", "proven");
/** Whether the material's row and editor show `MATERIAL_BADGE`. */
export const materialAlsoUsed = (material: ColorMaterial) => material.sharedWith.length > 0 && !material.missing;
/** The second line of a row: what changed, or the material's state (in the language shown). */
export function stateLine(material: ColorMaterial, mode: ColorMode): string {
  if (material.values) return changeSummary(material.values);
  if (material.missing) return t("Saved material unavailable");
  if (material.state === "view-only") return t("Cannot be recolored");
  if (material.sharedWith.length) return tp(material.sharedWith.length, { one: "Also used by {count} other model", other: "Also used by {count} other models" });
  return mode === "hero" ? t("Game colors") : t("Original colors");
}
/** The second line as a row writes it beside the "Also used" badge: the badge says what the shared state's line
 * would, so that line is left out (the badge's hover names the other models). */
export function rowLine(material: ColorMaterial, mode: ColorMode): string {
  const line = stateLine(material, mode);
  return materialAlsoUsed(material) && MATERIAL_BADGE && !material.values && material.state !== "view-only" ? "" : line;
}
const MATERIAL_USERS = m("Also used by: {models}.");
/** "Also used by: …" with the other models' names (the editor's line and the badge's hover). */
export const materialUsers = (material: ColorMaterial) => t(MATERIAL_USERS, { models: material.sharedWith.join(tc("list separator", ", ")) });
/** The color the small dot shows: your tint, else what your first color range turns its color into. */
export function yourColor(material: ColorMaterial): Rgb | null {
  if (!material.values) return null;
  if (material.values.color) return material.values.color;
  const range = material.values.ranges?.find((r) => r.enabled !== false);
  return range ? rangeSwatches(range).to : null;
}
/** The rows shown for a filter and a search, in their groups (each group once, in list order). */
export function visibleGroups(materials: ColorMaterial[], filter: ListFilter, query: string, weapon?: WeaponMaterials) {
  const text = query.trim().toLowerCase();
  const kept = (m: ColorMaterial) => (filter === "changed" ? Boolean(m.values) : filter === "weapon" ? Boolean(weapon?.weapon.has(m.id)) : true);
  const shown = materials.filter((m) => kept(m) && (!text || `${m.label} ${m.id}`.toLowerCase().includes(text)));
  const groups = new Map<string, ColorMaterial[]>();
  for (const material of shown) groups.set(material.group, [...(groups.get(material.group) ?? []), material]);
  return [...groups.entries()].map(([name, items]) => ({ name, items }));
}

function Thumbnail({ material, url, seen }: { material: ColorMaterial; url: string; seen: (id: string) => void }) {
  const { ref, visible } = useVisible();
  useEffect(() => { if (visible) seen(material.id); }, [visible, material.id, seen]);
  const dot = yourColor(material);
  return (
    <div ref={ref} className="color-thumb" style={{ background: cssColor(material.baseColor ?? material.originalTint) }} aria-hidden="true">
      {url && <img src={url} alt="" loading="lazy" decoding="async" />}
      {dot && <u style={{ background: cssColor(dot) }} />}
    </div>
  );
}

export function ColorMaterialList({ materials, mode, selected, select, filter: chosen, setFilter, query, setQuery, thumbnails, seen, empty, point, pointed, weapon, keep, disabled = false }: {
  materials: ColorMaterial[]; mode: ColorMode; selected: string; select: (id: string) => void;
  /** The weapon's materials; the Weapon filter shows only when one of the listed materials is one. */
  weapon?: WeaponMaterials;
  /** A row is pointed at or focused (null: none). */
  point?: (id: string | null) => void;
  /** The material under the pointer in the 3D view. */
  pointed?: string | null;
  filter: ListFilter; setFilter: (filter: ListFilter) => void; query: string; setQuery: (query: string) => void;
  thumbnails: Record<string, string>; seen: (id: string) => void;
  /** Shown instead of the rows (loading, no catalog …). */
  empty?: ReactNode;
  /** Keeps every color whose material a game update changed. */
  keep?: (ids: string[]) => void;
  disabled?: boolean;
}) {
  const t = useT();
  // How pointing works: in Full the line under the list; in Short its "?" ends the list's title line.
  const short = useExplanations()[0] === "short";
  const weaponCount = weapon ? materials.filter((m) => weapon.weapon.has(m.id)).length : 0;
  const filter: ListFilter = chosen === "weapon" && !weaponCount ? "all" : chosen;
  const groups = useMemo(() => visibleGroups(materials, filter, query, weapon), [materials, filter, query, weapon]);
  const flat = groups.flatMap((group) => group.items);
  const changed = materials.filter((m) => m.values).length;
  const gameChanged = materials.filter((m) => m.state === "game-changed").map((m) => m.id);
  const prefix = useId();
  const box = useRef<HTMLDivElement>(null);
  const optionId = (id: string) => `${prefix}-${flat.findIndex((m) => m.id === id)}`;
  const active = flat.some((m) => m.id === selected) ? selected : "";
  useEffect(() => {
    if (!active) return;
    // Scroll only the list (scrollIntoView would scroll the page too).
    const list = box.current;
    const row = [...(list?.querySelectorAll<HTMLElement>("[data-id]") ?? [])].find((item) => item.dataset.id === active);
    if (!list || !row) return;
    const top = row.offsetTop - list.offsetTop, bottom = top + row.offsetHeight;
    if (top < list.scrollTop) list.scrollTop = top - 28;
    else if (bottom > list.scrollTop + list.clientHeight) list.scrollTop = bottom - list.clientHeight + 4;
  }, [active]);
  function keys(event: KeyboardEvent<HTMLDivElement>) {
    if (!flat.length) return;
    const at = flat.findIndex((m) => m.id === active);
    const next = ({ ArrowDown: at + 1, ArrowUp: at < 0 ? 0 : at - 1, Home: 0, End: flat.length - 1, PageDown: at + 8, PageUp: at - 8 } as Record<string, number>)[event.key];
    if (next === undefined) return;
    event.preventDefault();
    const id = flat[Math.max(0, Math.min(flat.length - 1, next))].id;
    select(id);
    point?.(id);
  }
  const pointNote = point && !empty && flat.length > 0 ? <Explain><p className="color-list-note">{t("Point at a material to see it light up on the character. Pointing at a part of the character marks its material here.")}</p></Explain> : null;
  return (
    <section className="color-list" aria-label={t("Materials")}>
      <div className="color-list-head">
        {short && pointNote ? <span className="color-list-title"><h3>{t("Materials")}</h3>{pointNote}</span> : <h3>{t("Materials")}</h3>}
        <div className="color-segmented small" role="radiogroup" aria-label={t("Show materials")}>
          <button type="button" role="radio" aria-checked={filter === "all"} onClick={() => setFilter("all")}>{t("All {count}", { count: materials.length })}</button>
          <button type="button" role="radio" aria-checked={filter === "changed"} onClick={() => setFilter("changed")}>{t("Changed {count}", { count: changed })}</button>
          {weaponCount > 0 && <button type="button" role="radio" aria-checked={filter === "weapon"} onClick={() => setFilter("weapon")}>{t("Weapon {count}", { count: weaponCount })}</button>}
        </div>
      </div>
      <div className="extras-search color-search">
        <ExtraIcon name="search" size={16} />
        <input aria-label={t("Search materials")} placeholder={t("Search materials…")} value={query} onChange={(e) => setQuery(e.target.value)} />
        {query && <button aria-label={t("Clear search")} onClick={() => setQuery("")}><ExtraIcon name="close" size={14} /></button>}
      </div>
      {keep && <GameChangedList colors count={gameChanged.length} disabled={disabled} keep={() => keep(gameChanged)} />}
      {empty ?? (flat.length === 0 ? (
        <div className="color-list-empty">
          <ExtraIcon name="search" size={24} />
          <strong>{query ? t("No matching materials") : filter === "changed" ? t("No changed materials yet") : t("No materials found")}</strong>
          <p>{query ? t("Try another name.") : filter === "changed" ? t("Choose a material and change its colors.") : mode === "hero" ? t("The hero's model lists no materials in this game version.") : t("Prepare your model and analyze its materials on Appearance & weapons.")}</p>
        </div>
      ) : (
        <div
          ref={box}
          className="color-list-scroll"
          role="listbox"
          aria-label={t("Materials")}
          tabIndex={0}
          aria-activedescendant={active ? optionId(active) : undefined}
          onKeyDown={keys}
          onFocus={(event) => { if (event.target === event.currentTarget && active) point?.(active); }}
          onBlur={() => point?.(null)}
          onPointerLeave={() => point?.(null)}
        >
          {groups.map((group) => (
            <div role="group" aria-label={group.name} key={group.name} className="color-list-group">
              <div className="color-list-group-name" aria-hidden="true">{group.name}</div>
              {group.items.map((material) => {
                const pill = STATE_PILLS[material.state];
                return (
                  <div
                    key={material.id}
                    id={optionId(material.id)}
                    data-id={material.id}
                    role="option"
                    aria-selected={material.id === active}
                    className={`color-row ${material.id === active ? "selected" : ""} ${material.id === pointed ? "pointed" : ""} ${material.state === "view-only" || material.missing ? "dim" : ""}`}
                    onClick={() => select(material.id)}
                    onPointerEnter={() => point?.(material.id)}
                  >
                    <Thumbnail material={material} url={thumbnails[material.id] ?? ""} seen={seen} />
                    <div className="color-row-text" title={`${material.label}\n${stateLine(material, mode)}`}>
                      {/* A name the column cuts: its full name, and its file to tell two of one name apart. */}
                      <strong title={material.id && material.id !== material.label ? `${material.label}\n${material.id}` : material.label}>{material.label}</strong>
                      {/* The name has the first line to itself; the "Also used" badge sits on the second. */}
                      <div className="color-row-line">
                        {rowLine(material, mode) && <small>{rowLine(material, mode)}</small>}
                        {materialAlsoUsed(material) && MATERIAL_BADGE && <ReachBadge kind={MATERIAL_BADGE} models users={materialUsers(material)} />}
                      </div>
                      {onWeaponAndBody(material.id, weapon) && <small>{t(WEAPON_AND_BODY)}</small>}
                    </div>
                    {pill && (
                      <span className="color-row-marks">
                        <span className={`color-pill ${material.state}`}>{t(pill)}</span>
                      </span>
                    )}
                  </div>
                );
              })}
            </div>
          ))}
        </div>
      ))}
      {!short && pointNote}
    </section>
  );
}
