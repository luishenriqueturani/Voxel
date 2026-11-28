import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { openLocalPath } from "../../native/files";
import { LogsSection } from "./LogsSection";

vi.mock("../../native/files", () => ({
  openLocalPath: vi.fn(async () => undefined),
}));

const snapshot = {
  report: "Voxel — diagnóstico\nISA: gfx1102\n",
  logs: [
    {
      name: "erro_crash.log",
      path: "/tmp/erro_crash.log",
      kind: "error",
      tags: ["native-crash"],
      bytes: 12,
    },
    {
      name: "erro_mem.log",
      path: "/tmp/erro_mem.log",
      kind: "error",
      tags: ["out-of-memory"],
      bytes: 24,
    },
  ],
  logsDir: "/tmp/logs",
  debugDir: "/tmp/debug",
};

describe("LogsSection", () => {
  it("copia o relatório e abre a pasta e o arquivo", async () => {
    const user = userEvent.setup();
    const writeText = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
    render(<LogsSection onLoad={async () => snapshot} />);

    expect(await screen.findByText(/ISA: gfx1102/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Copiar relatório" }));
    expect(writeText).toHaveBeenCalledWith("Voxel — diagnóstico\nISA: gfx1102\n");
    expect(await screen.findByRole("button", { name: "Copiado" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Abrir pasta de logs" }));
    expect(openLocalPath).toHaveBeenCalledWith("/tmp/logs");
    await user.click(screen.getByRole("button", { name: /erro_crash\.log/ }));
    expect(openLocalPath).toHaveBeenCalledWith("/tmp/erro_crash.log");
  });

  it("filtra a lista pelas tags marcadas", async () => {
    const user = userEvent.setup();
    render(<LogsSection onLoad={async () => snapshot} />);
    expect(await screen.findByText("erro_crash.log")).toBeInTheDocument();
    expect(screen.getByText("erro_mem.log")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Crash nativo · 1" }));
    expect(screen.getByText("erro_crash.log")).toBeInTheDocument();
    expect(screen.queryByText("erro_mem.log")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Crash nativo · 1" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });
});
