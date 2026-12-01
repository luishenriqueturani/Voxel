import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { ExtraViewHeader } from "./ExtraViewHeader";

describe("cabeçalho das telas extras", () => {
  it("volta à tela anterior e o logo abre a inicial", async () => {
    const user = userEvent.setup();
    const onBack = vi.fn();
    const onHome = vi.fn();
    render(<ExtraViewHeader onBack={onBack} onHome={onHome} />);

    await user.click(screen.getByRole("button", { name: "Voltar" }));
    expect(onBack).toHaveBeenCalledOnce();
    await user.click(screen.getByRole("button", { name: "Tela inicial" }));
    expect(onHome).toHaveBeenCalledOnce();
  });
});
