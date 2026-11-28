import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Select } from "./select";

const options = [
  { value: "sd15", label: "Stable Diffusion 1.5" },
  { value: "triposr", label: "TripoSR" },
];

describe("Select", () => {
  it("abre a lista e troca o valor pelo bloco marcado", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Select aria-label="Modelo" value="sd15" options={options} onChange={onChange} />);
    const trigger = screen.getByRole("combobox", { name: "Modelo" });
    expect(trigger).toHaveTextContent("Stable Diffusion 1.5");
    expect(trigger).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByRole("option")).not.toBeInTheDocument();

    await user.click(trigger);
    expect(trigger).toHaveAttribute("aria-expanded", "true");
    const picked = screen.getByRole("option", { name: "TripoSR" });
    expect(screen.getByRole("option", { name: "Stable Diffusion 1.5" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    expect(picked).toHaveAttribute("aria-selected", "false");
    await user.click(picked);
    expect(onChange).toHaveBeenCalledWith("triposr");
  });
});
