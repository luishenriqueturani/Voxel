import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { BrandMark } from "./BrandMark";

describe("BrandMark", () => {
  it("mostra o cubo e o nome quando pedido", () => {
    const { container, rerender } = render(<BrandMark />);
    const mark = container.querySelector("img");
    expect(mark).toHaveAttribute("width", "32");
    expect(screen.queryByText("Voxel")).not.toBeInTheDocument();

    rerender(<BrandMark size={48} withName />);
    expect(screen.getByText("Voxel")).toBeInTheDocument();
    expect(container.querySelector("img")).toHaveAttribute("width", "48");
  });
});
