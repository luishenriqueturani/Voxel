import { describe, expect, it } from "vitest";
import { moveProgressFrom, progressFrom } from "./models";

describe("progressFrom", () => {
  it("aceita o evento de download", () => {
    expect(progressFrom({ modelId: "sd15", received: 10, total: 40 })).toEqual({
      modelId: "sd15",
      received: 10,
      total: 40,
    });
  });

  it("repassa a fase da verificação", () => {
    expect(progressFrom({ modelId: "sd15", received: 20, total: 80, phase: "verify" })).toEqual({
      modelId: "sd15",
      received: 20,
      total: 80,
      phase: "verify",
    });
  });

  it("ignora um evento incompleto", () => {
    expect(progressFrom({ modelId: "sd15" })).toBeNull();
    expect(progressFrom(null)).toBeNull();
  });
});

describe("moveProgressFrom", () => {
  it("aceita o evento da troca de pasta", () => {
    expect(moveProgressFrom({ received: 10, total: 40 })).toEqual({
      received: 10,
      total: 40,
    });
  });

  it("ignora um evento incompleto", () => {
    expect(moveProgressFrom({ received: 10 })).toBeNull();
    expect(moveProgressFrom(null)).toBeNull();
  });
});
