import { describe, expect, it } from "vitest";
import { countTag, fileTags, matchesTags } from "./logTags";

const crash = { kind: "error", tags: ["native-crash"] };
const memory = { kind: "error", tags: ["out-of-memory"] };
const app = { kind: "app", tags: ["app"] };

describe("logTags", () => {
  it("sem seleção mostra todos; a tag escolhida filtra o tipo", () => {
    const files = [crash, memory, app];
    expect(files.filter((file) => matchesTags(file, []))).toHaveLength(3);
    expect(files.filter((file) => matchesTags(file, ["native-crash"]))).toEqual([crash]);
    expect(files.filter((file) => matchesTags(file, ["native-crash", "app"]))).toEqual([
      crash,
      app,
    ]);
    expect(countTag(files, "out-of-memory")).toBe(1);
    expect(fileTags({ kind: "error" })).toEqual(["unknown"]);
  });
});
