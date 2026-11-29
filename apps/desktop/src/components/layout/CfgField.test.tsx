import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { CfgField } from "./CfgField";

describe("CfgField", () => {
  it("corta o valor no teto da família e bloqueia teclas fora da máscara", () => {
    const onChange = vi.fn();
    render(<CfgField family="qwen" value={4} onChange={onChange} className="" aria-label="CFG" />);
    const field = screen.getByRole("spinbutton", { name: "CFG" });
    expect(field).toHaveAttribute("min", "1");
    expect(field).toHaveAttribute("max", "4");
    fireEvent.change(field, { target: { value: "700" } });
    expect(onChange).toHaveBeenCalledWith(4);
    fireEvent.keyDown(field, { key: "e" });
    expect(field).toHaveValue(4);
  });

  it("ajusta o CFG do painel quando a família muda", () => {
    const onChange = vi.fn();
    render(<CfgField family="qwen" value={7} onChange={onChange} className="" aria-label="CFG" />);
    expect(onChange).toHaveBeenCalledWith(4);
  });
});
