import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { STALE_ASSET_MESSAGES, isStaleAssets } from "./staleAssets";

describe("stale asset messages", () => {
  it("are the backend's own refusals of a preview read after the game's files changed", () => {
    const rust = readFileSync(join(process.cwd(), "src-tauri/src/catalogs.rs"), "utf8");
    for (const message of STALE_ASSET_MESSAGES) expect(rust).toContain(`AppError::validation("${message}"`);
  });
  it("match with either apostrophe and a closing stop, and nothing else", () => {
    expect(isStaleAssets("Load this character's assets first.")).toBe(true);
    expect(isStaleAssets("Load this character’s assets first")).toBe(true);
    expect(isStaleAssets("reload character assets")).toBe(true);
    expect(isStaleAssets("This game asset changed. Reload character assets.")).toBe(true);
    for (const other of ["", "Preview unavailable", "This asset is too large to preview", "Another operation is running"])
      expect(isStaleAssets(other)).toBe(false);
  });
});
