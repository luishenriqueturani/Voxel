import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../native/settings", () => ({
  loadStoredSettings: vi.fn(async () => ({
    language: null,
    theme: null,
    inhibitSleep: true,
    queueFinish: "none",
    upscaleDir: null,
  })),
  saveStoredSettings: vi.fn(async () => undefined),
}));

vi.mock("../../native/upscale", () => ({
  pickUpscaleFolder: vi.fn(async () => "/tmp/ampliar"),
}));

import { loadStoredSettings, saveStoredSettings } from "../../native/settings";
import { pickUpscaleFolder } from "../../native/upscale";
import { UpscaleFolder } from "./UpscaleFolder";

describe("pasta padrão das ampliações", () => {
  beforeEach(() => {
    vi.mocked(loadStoredSettings).mockResolvedValue({
      language: null,
      theme: null,
      inhibitSleep: true,
      queueFinish: "none",
      upscaleDir: null,
    });
    vi.mocked(pickUpscaleFolder).mockResolvedValue("/tmp/ampliar");
  });

  it("grava a pasta escolhida e volta ao lado da origem", async () => {
    const user = userEvent.setup();
    render(<UpscaleFolder />);
    expect(await screen.findByText("Ao lado da imagem de origem")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Escolher pasta" }));
    expect(pickUpscaleFolder).toHaveBeenCalled();
    expect(saveStoredSettings).toHaveBeenCalledWith({ upscaleDir: "/tmp/ampliar" });
    expect(await screen.findByText("/tmp/ampliar")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Usar o lado da origem" }));
    expect(saveStoredSettings).toHaveBeenCalledWith({ upscaleDir: "" });
    expect(await screen.findByText("Ao lado da imagem de origem")).toBeInTheDocument();
  });
});
