import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { ListedModel } from "../native/models";
import { usePanelModels } from "./usePanelModels";

function model(id: string, kind: string, installed = true): ListedModel {
  return {
    id,
    name: id,
    license: "",
    bytes: 1,
    filename: `${id}.bin`,
    installed,
    catalog: true,
    compatibility: "compatible",
    reason: null,
    architecture: null,
    kind,
    path: `/${id}`,
  };
}

const library = [
  model("sd15", "image"),
  model("qwen", "image"),
  model("triposr", "mesh"),
  model("sf3d", "mesh"),
  model("u2net", "background"),
];

describe("usePanelModels", () => {
  it("lista malhas no 3D e imagens no 2D, sem misturar", () => {
    const { result, rerender } = renderHook(
      ({ mode }: { mode: "2d" | "3d" }) => usePanelModels(library, "desconhecida", mode),
      { initialProps: { mode: "2d" as "2d" | "3d" } },
    );
    expect(result.current.models.map((item) => item.id)).toEqual(["sd15", "qwen"]);
    expect(result.current.modelId).toBe("sd15");

    rerender({ mode: "3d" });
    expect(result.current.models.map((item) => item.id)).toEqual(["triposr", "sf3d"]);
    expect(result.current.modelId).toBe("triposr");
    expect(result.current.imageModelId).toBe("sd15");

    act(() => {
      result.current.onModelChange("sf3d");
    });
    expect(result.current.meshModelId).toBe("sf3d");

    rerender({ mode: "2d" });
    expect(result.current.modelId).toBe("sd15");
    expect(result.current.meshModelId).toBe("sf3d");
  });
});
