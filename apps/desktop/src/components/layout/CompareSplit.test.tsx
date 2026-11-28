import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { CompareSplit, splitFromPointer } from "./CompareSplit";

describe("CompareSplit", () => {
  it("mostra as duas imagens e move o divisor", () => {
    expect(splitFromPointer(25, 0, 100)).toBe(25);
    expect(splitFromPointer(-10, 0, 100)).toBe(0);
    expect(splitFromPointer(200, 0, 100)).toBe(100);
    render(
      <div className="relative h-40 w-40">
        <CompareSplit before="data:before" after="data:after" transform="none" />
      </div>,
    );
    expect(screen.getByRole("img", { name: "Antes" })).toHaveAttribute("src", "data:before");
    expect(screen.getByRole("img", { name: "Depois" })).toHaveAttribute("src", "data:after");
    const slider = screen.getByRole("slider", { name: "Divisor da comparação" });
    expect(slider).toHaveAttribute("aria-valuenow", "50");
    fireEvent.keyDown(slider, { key: "ArrowRight" });
    expect(slider).toHaveAttribute("aria-valuenow", "52");
  });
});
