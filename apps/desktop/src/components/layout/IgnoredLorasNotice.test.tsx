import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { IgnoredLorasNotice } from "./IgnoredLorasNotice";

const events = vi.hoisted(() => ({
  emit: null as ((files: string[]) => void) | null,
}));

vi.mock("../../native/generation", () => ({
  listenToIgnoredLoras: vi.fn(async (onIgnored: (files: string[]) => void) => {
    events.emit = onIgnored;
    return () => {
      events.emit = null;
    };
  }),
}));

describe("aviso de LoRA ignorado", () => {
  it("junta os nomes de várias imagens e some ao dispensar", async () => {
    const user = userEvent.setup();
    render(<IgnoredLorasNotice />);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    await vi.waitFor(() => expect(events.emit).not.toBeNull());
    act(() => events.emit?.(["Kafka_honkai_flux"]));
    expect(screen.getByRole("status")).toHaveTextContent("ignorou o LoRA Kafka_honkai_flux");
    act(() => events.emit?.(["Kafka_honkai_flux", "anime_v1"]));
    expect(screen.getByRole("status")).toHaveTextContent(
      "ignorou os LoRAs Kafka_honkai_flux, anime_v1",
    );
    await user.click(screen.getByRole("button", { name: "Entendi" }));
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });
});
