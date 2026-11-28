import { afterEach, describe, expect, it } from "vitest";
import {
  HUB_KIND_KEY,
  HUB_SEARCHES_KEY,
  loadHubKind,
  loadHubSearches,
  rememberHubSearch,
  saveHubKind,
} from "./hubPrefs";

afterEach(() => {
  localStorage.removeItem(HUB_KIND_KEY);
  localStorage.removeItem(HUB_SEARCHES_KEY);
});

describe("hubPrefs", () => {
  it("guarda o tipo 2D ou 3D", () => {
    expect(loadHubKind()).toBe("all");
    saveHubKind("3d");
    expect(loadHubKind()).toBe("3d");
    saveHubKind("2d");
    expect(loadHubKind()).toBe("2d");
  });

  it("guarda as últimas cinco buscas, sem vazio e sem repetir", () => {
    expect(rememberHubSearch("  ")).toEqual([]);
    expect(rememberHubSearch("qwen")).toEqual(["qwen"]);
    expect(rememberHubSearch("flux")).toEqual(["flux", "qwen"]);
    rememberHubSearch("a");
    rememberHubSearch("b");
    rememberHubSearch("c");
    expect(rememberHubSearch("qwen")).toEqual(["qwen", "c", "b", "a", "flux"]);
    expect(loadHubSearches()).toHaveLength(5);
  });
});
