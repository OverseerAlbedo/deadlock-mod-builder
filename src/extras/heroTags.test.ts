import { describe, expect, it } from "vitest";
import type { Project } from "../models";
import {
  MAX_TAG_CHARS,
  REFUSED_CHARS,
  TAG_EMPTY,
  TAG_LEADING_HASH,
  TAG_ONE_LINE,
  TAG_REFUSED_CHAR,
  TAG_SLOT,
  TAG_TOO_LONG,
  cleanTag,
  heroTagCounts,
  heroTagOf,
  pausedHeroTags,
  savedHeroTags,
  withHeroTag,
  withHeroTagEnabled,
  withHeroTagRows,
  withoutHeroTag,
  type HeroTagRow,
} from "./heroTags";

const project = (customization: Project["customization"]) => ({ customization }) as unknown as Project;

describe("hero tags", () => {
  it("cleans a tag with the same rules as the backend", () => {
    expect(cleanTag("  Brawler  ")).toEqual({ text: "Brawler" });
    expect(cleanTag("　狙击手 ")).toEqual({ text: "狙击手" });
    expect(cleanTag("é".repeat(MAX_TAG_CHARS))).toEqual({ text: "é".repeat(MAX_TAG_CHARS) });
    expect(cleanTag("Mid # sign")).toEqual({ text: "Mid # sign" });
    expect(cleanTag("   ")).toEqual({ error: TAG_EMPTY });
    expect(cleanTag("a".repeat(MAX_TAG_CHARS + 1))).toEqual({ error: TAG_TOO_LONG });
    for (const text of ["two\nlines", "tab\there", "bell\u0007", "c1\u0085x"]) expect(cleanTag(text)).toEqual({ error: TAG_ONE_LINE });
    for (const c of REFUSED_CHARS) expect(cleanTag(`a${c}b`)).toEqual({ error: TAG_REFUSED_CHAR });
    expect(cleanTag("  #a")).toEqual({ error: TAG_LEADING_HASH });
  });

  it("sets, switches off and removes a tag in tag order, dropping the key with the last one", () => {
    let rows: HeroTagRow[] = [];
    rows = withHeroTag(rows, 3, " Third ").rows;
    rows = withHeroTag(rows, 1, "First").rows;
    expect(rows).toEqual([{ slot: 1, enabled: true, text: "First" }, { slot: 3, enabled: true, text: "Third" }]);
    rows = withHeroTagEnabled(rows, 3, false);
    rows = withHeroTag(rows, 3, "Changed").rows;
    expect(heroTagOf(rows, 3)).toEqual({ slot: 3, enabled: false, text: "Changed" }); // keeps its switch
    expect(withHeroTag(rows, 4, "A")).toEqual({ rows, error: TAG_SLOT });
    expect(withHeroTag(rows, 2, "<b>")).toEqual({ rows, error: TAG_REFUSED_CHAR });
    expect(pausedHeroTags(rows, true).every((r) => r.enabled)).toBe(true);

    const p = withHeroTagRows(project({ enabled: false }), rows, true);
    expect(p.customization.enabled).toBe(true);
    expect(savedHeroTags(p)).toEqual(rows);
    expect(heroTagCounts(p)).toEqual({ saved: 2, enabled: 1 });
    const emptied = withHeroTagRows(p, withoutHeroTag(withoutHeroTag(rows, 1), 3), false);
    expect("hero_tags" in emptied.customization).toBe(false);
    expect(savedHeroTags(emptied)).toEqual([]);
  });
});
