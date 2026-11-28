import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { ChoiceBlock, ChoiceGroup } from "./choice";

describe("ChoiceBlock", () => {
  it("marca o bloco escolhido com contorno e fundo", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    const { rerender } = render(
      <ChoiceGroup legend="Saída">
        <ChoiceBlock name="output" value="2d" checked label="2D" onChange={onChange} />
        <ChoiceBlock name="output" value="3d" checked={false} label="3D" onChange={onChange} />
      </ChoiceGroup>,
    );
    const twoD = screen.getByRole("radio", { name: "2D" });
    const threeD = screen.getByRole("radio", { name: "3D" });
    expect(twoD).toBeChecked();
    expect(twoD.parentElement).toHaveClass("border-navy-400");
    expect(twoD.parentElement).toHaveClass("bg-navy-500/25");
    expect(threeD.parentElement).toHaveClass("border-zinc-300");
    await user.click(threeD);
    expect(onChange).toHaveBeenCalledWith("3d");

    rerender(
      <ChoiceGroup legend="Saída">
        <ChoiceBlock name="output" value="2d" checked={false} label="2D" onChange={onChange} />
        <ChoiceBlock name="output" value="3d" checked label="3D" onChange={onChange} />
      </ChoiceGroup>,
    );
    expect(screen.getByRole("radio", { name: "3D" }).parentElement).toHaveClass(
      "dark:bg-navy-400/25",
    );
  });
});
