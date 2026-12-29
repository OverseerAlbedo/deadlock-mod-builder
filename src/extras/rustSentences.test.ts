import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setLanguage } from "../i18n";
import { missingInRust } from "../i18n/backendTextRust";
import { forgetGameNames, loadGameNames } from "../i18n/gameNames";
import { ALSO_USED_NAMES, EFFECT_TEXTS, showAlsoUsed, showGroupNote } from "./effectTexts";
import type { EffectAlsoUsed } from "./effectTypes";
import { OBJECT_KIND_TEXTS, OBJECT_LINES, OBJECT_REASONS, PLACED_TEXTS, showFoundBy, showKeptItem, shownObjectName, showObjectLine, showObjectReason } from "./objectKindTexts";
import { reasonText } from "./soundTags";
import { EFFECT_REASONS, FILE_NOTES, HIDDEN_REASONS, IMAGE_NOTES, MAP_REASONS, MATERIAL_REASONS, SOUND_REASONS, showHiddenReason, showListNote, showMapReason, showViewOnlyReason } from "./viewOnlyReasons";
import zh from "../i18n/locales/zh-CN/backend-extras.json";

const native = vi.hoisted(() => ({ gameNames: vi.fn() }));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));

const CRATE = "src-tauri/crates/deadlock-components/src/";
/** A Rust source without its tests. */
const rust = (path: string) => readFileSync(resolve(process.cwd(), path), "utf8").split(/^#\[cfg\(test\)\]/m)[0];
const OBJECTS = rust(`${CRATE}ability_objects.rs`), TREES = rust(`${CRATE}effect_trees.rs`), CATALOG = rust(`${CRATE}effect_catalog.rs`);
const constant = (source: string, name: string) => new RegExp(`pub const ${name}: &str =\\s*"([^"]*)";`).exec(source)![1];
/** The sentences given to `fail("…")` or `fail(format!("…"))` in a part of a source. */
const failures = (source: string) => [...source.matchAll(/fail\(\s*(?:format!\(\s*)?"([^"]*)"/g)].map((found) => found[1]);
const between = (source: string, from: string, to: string) => source.slice(source.indexOf(from), source.indexOf(to));
/** Shown in Chinese: no English word is left outside `kept` (names and technical words). */
const englishLeft = (text: string, kept: RegExp) => text.replace(kept, "").match(/[A-Za-z]{2,}/g) ?? [];

beforeEach(() => native.gameNames.mockResolvedValue({ language: "zh-CN", heroes: { "Test hero": "测试甲", "Other hero": "测试乙" }, items: { upgrade_test: "测试物品" }, abilities: { ability_test: "测试技能" }, missing: [] }));
afterEach(async () => { forgetGameNames(); await setLanguage("en"); });

describe("Extras: the sentences are the ones the back end writes", () => {
  it("objects: every reason, the placed name, the looks, the collision and the kept parts", () => {
    expect(OBJECT_REASONS).toEqual([...OBJECTS.matchAll(/pub const REASON_\w+: &str = "([^"]*)";/g)].map((found) => found[1]));
    expect(OBJECT_REASONS).toContain("The game's file of this model could not be read.");
    expect(PLACED_TEXTS).toEqual(["NAMED_AS_PLACED", "FOUND_BY_FILE_NAME"].map((name) => constant(OBJECTS, name).replace("{}", "{name}")));
    expect(OBJECT_LINES.slice(0, 2)).toEqual([constant(OBJECTS, "GAME_LOOK_ALWAYS"), constant(OBJECTS, "GAME_LOOK_SOMETIMES")]);
    for (const line of OBJECT_LINES.slice(2)) expect(OBJECTS).toContain(`format!("${line}")`);
    expect(OBJECT_KIND_TEXTS).toContain(constant(rust(`${CRATE}object_morphs.rs`), "KEPT_SHAPE"));
    expect(OBJECTS).toContain(`format!("Its {}, kept as the game's own"`);
  });
  it("effects: the notes of the groups and who else uses an effect", () => {
    const notes = between(TREES, "pub fn unlinked_note", "const NOTE_NAMES");
    expect(EFFECT_TEXTS.groupNotes).toEqual([...notes.matchAll(/^ {4}(?:format!\()?"([^"]*)"/gm)].map((found) => found[1]));
    expect(TREES).toContain(`const NOTE_NAMES: usize = ${ALSO_USED_NAMES};`);
    for (const part of ['format!("{} (effect)", e.label)', 'format!("Also used by: {}", names[..shown].join(", "))', 'format!(" and {} more", names.len() - shown)']) expect(TREES).toContain(part);
    for (const part of ['format!("{} ({})", self.name, self.heroes.join(", "))', 'format!("{} (every hero)", self.name)', 'format!("{} (item)", self.name)', `format!("{} (game {})", self.name, self.file.as_deref().unwrap_or("data").replace('_', " "))`]) expect(CATALOG).toContain(part);
  });
  it("sounds, effect files, hero materials, hidden parts, pictures and map pictures", () => {
    const audio = rust(`${CRATE}audio.rs`), resources = rust(`${CRATE}resources.rs`), materials = rust(`${CRATE}materials.rs`), icons = rust(`${CRATE}icon_catalog.rs`);
    expect(SOUND_REASONS).toEqual(failures(audio.slice(0, audio.indexOf("pub fn metadata"))));
    expect(EFFECT_REASONS).toEqual(failures(resources).filter((line) => /^(Particle definition|Resource DATA)/.test(line)));
    expect(missingInRust(MATERIAL_REASONS, [`${CRATE}materials.rs`])).toEqual([]);
    expect(materials).toContain('if shader.is_empty() { "unknown" } else { shader }');
    expect(missingInRust(HIDDEN_REASONS, ["src-tauri/src/catalogs.rs"])).toEqual([]);
    expect(IMAGE_NOTES.map((note) => note.replace("{error}", "{e}"))).toEqual([...icons.matchAll(/warnings\.push\(format!\("([^"]*)"/g)].map((found) => found[1]));
    expect(TREES).toContain(`warnings.push(format!("${FILE_NOTES[0].replace("{file}", "{}").replace("{error}", "{e}")}", row.target))`);
    expect(MAP_REASONS).toEqual(["SHEET_CHANGED", "UNKNOWN_PICTURE", "NOT_IN_THIS_VERSION"].map((name) => constant(rust(`${CRATE}map_pictures.rs`), name)));
  });
});

const record = (kind: "hero" | "every_hero" | "item" | "other", id: string, name: string, rest: object = {}) => ({ kind, record: id, name, text: name, parts: [], ...rest });
describe("Extras: the sentences in Chinese and in English", () => {
  it("shows every one in Chinese, and as it came in English", async () => {
    const all: [(line: string) => string, readonly string[]][] = [
      [showObjectReason, OBJECT_REASONS], [showObjectLine, OBJECT_LINES], [showFoundBy, [PLACED_TEXTS[1]]], [showGroupNote, EFFECT_TEXTS.groupNotes],
      [showViewOnlyReason, [...SOUND_REASONS, ...EFFECT_REASONS, ...MATERIAL_REASONS]], [showHiddenReason, HIDDEN_REASONS], [showMapReason, MAP_REASONS], [showListNote, [...IMAGE_NOTES, ...FILE_NOTES]],
    ];
    for (const [show, lines] of all) for (const line of lines) expect(show(line)).toBe(line);
    await setLanguage("zh-CN");
    for (const [show, lines] of all) for (const line of lines) {
      const filled = line.replace(/\{\w+\}/g, "7");
      expect(show(filled), line).toBe((zh as Record<string, string>)[line].replace(/\{\w+\}/g, "7"));
      expect(englishLeft(show(filled), /CTRL|DATA|Xing\/Info|MP3|PCM|MiB|pbr\.vfx/g), line).toEqual([]);
    }
  });
  it("names the users by the game's names, at most six, and counts the rest", async () => {
    const used: EffectAlsoUsed = {
      records: [
        record("hero", "ability_test", "Borrowed test", { heroes: ["Test hero", "Other hero"] }), record("every_hero", "ability_other", "Mantle"),
        record("item", "upgrade_test", "Test item"), record("other", "x", "Neutral attack", { file: "game_modifiers" }),
      ],
      effects: ["One", "Two", "Three", "Four"].map((label) => ({ path: label, label, parts: [] })),
      note: "Also used by: Borrowed test (Test hero, Other hero), Mantle (every hero) and 6 more",
    };
    expect(showAlsoUsed(used)).toBe(used.note);
    await setLanguage("zh-CN");
    await loadGameNames("zh-CN");
    expect(showAlsoUsed(used)).toBe("也被以下内容使用：测试技能（测试甲、测试乙）、Mantle（所有英雄）、测试物品（物品）、Neutral attack（游戏数据：game modifiers）、One（特效）、Two（特效），另有 2 项");
    expect(showAlsoUsed({ ...used, effects: [] })).not.toContain("另有");
    expect(showGroupNote("No ability of Test hero names these, but other game effects or definitions do (see Also used by).")).toContain("测试甲");
  });
  it("names an object found by its file name, a kept part, an unknown shader and a sound's reason", async () => {
    await setLanguage("zh-CN");
    expect(shownObjectName({ name: "Wall, as placed", found_by: "x" })).toBe("Wall（放置时）");
    expect(shownObjectName({ name: "Wall, as placed" })).toBe("Wall, as placed");
    expect(showKeptItem("Its range markers, kept as the game's own")).toBe("它的部件“range markers”，保持游戏原有的样子");
    expect(showViewOnlyReason("Body uses the unknown shader. Hero colors support pbr.vfx materials only.")).toBe("Body 使用未知着色器。英雄颜色仅支持 pbr.vfx 材质。");
    expect(reasonText("View only: This procedural sound container cannot be replaced by one audio file.")).not.toContain("procedural");
    expect(showListNote("a.vpcf_c could not be read: Some of the game's files could not be read, for example because the game is being updated")).toMatch(/^无法读取 a\.vpcf_c：无法读取游戏的某些文件/);
  });
});
