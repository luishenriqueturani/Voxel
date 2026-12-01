import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { HardwareChangeNotice } from "./HardwareChangeNotice";

describe("aviso de hardware", () => {
  it("mostra a GPU nova e oferece refazer o setup", async () => {
    const user = userEvent.setup();
    const onRedo = vi.fn();
    const onDismiss = vi.fn();
    render(
      <HardwareChangeNotice
        change={{
          gpu: "RTX 4070",
          driver: null,
          rocm: null,
          profile: "avancado",
          previousProfile: "intermediario",
        }}
        onRedo={onRedo}
        onDismiss={onDismiss}
      />,
    );

    expect(screen.getByRole("status")).toHaveTextContent("GPU nova detectada: RTX 4070");
    expect(screen.getByRole("status")).toHaveTextContent("Novo perfil: Avançado");
    await user.click(screen.getByRole("button", { name: "Refazer setup de hardware" }));
    expect(onRedo).toHaveBeenCalledOnce();
    await user.click(screen.getByRole("button", { name: "Agora não" }));
    expect(onDismiss).toHaveBeenCalledOnce();
  });
});
