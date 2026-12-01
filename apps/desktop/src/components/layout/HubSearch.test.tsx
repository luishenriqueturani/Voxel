import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { HUB_KIND_KEY, HUB_SEARCHES_KEY, loadHubKind, rememberHubSearch } from "../../lib/hubPrefs";
import type { HubPackage } from "../../native/models";
import { HubSearch } from "./HubSearch";

function card(repo: string, name: string, thumbnail: string): HubPackage {
  return {
    repo,
    name,
    folder: "",
    license: "mit",
    gated: false,
    opener: name,
    directory: false,
    marker: "",
    thumbnail,
    parts: [
      {
        repo,
        filename: name,
        bytes: 2048,
        sha256: "aa",
        role: "file",
        shardIndex: null,
        shardCount: null,
      },
    ],
  };
}

afterEach(() => {
  localStorage.removeItem(HUB_KIND_KEY);
  localStorage.removeItem(HUB_SEARCHES_KEY);
});

describe("HubSearch", () => {
  it("busca ao abrir, sem texto nem filtro", async () => {
    const onSearch = vi.fn().mockResolvedValue([]);
    render(<HubSearch hfTokenConfigured={false} onSearch={onSearch} />);
    await waitFor(() => expect(onSearch).toHaveBeenCalledWith("", "all"));
    expect(screen.getByRole("radio", { name: "Todos" })).toBeChecked();
  });

  it("filtra 3D, lembra a escolha e busca de novo", async () => {
    const user = userEvent.setup();
    const onSearch = vi.fn().mockResolvedValue([]);
    render(<HubSearch hfTokenConfigured={false} onSearch={onSearch} />);
    await waitFor(() => expect(onSearch).toHaveBeenCalled());
    await user.click(screen.getByRole("radio", { name: "3D" }));
    await waitFor(() => expect(onSearch).toHaveBeenCalledWith("", "3d"));
    expect(loadHubKind()).toBe("3d");
  });

  it("mostra as últimas buscas ao focar o campo", async () => {
    rememberHubSearch("qwen");
    rememberHubSearch("flux");
    const user = userEvent.setup();
    const onSearch = vi.fn().mockResolvedValue([]);
    render(<HubSearch hfTokenConfigured={false} onSearch={onSearch} />);
    await waitFor(() => expect(onSearch).toHaveBeenCalled());
    await user.click(screen.getByRole("combobox", { name: "Buscar" }));
    await user.click(screen.getByRole("option", { name: "flux" }));
    await waitFor(() => expect(onSearch).toHaveBeenCalledWith("flux", "all"));
    expect(screen.getByRole("combobox", { name: "Buscar" })).toHaveValue("flux");
  });

  it("mostra uma miniatura por repositório, não por arquivo", async () => {
    const onSearch = vi
      .fn()
      .mockResolvedValue([
        card(
          "lab/gato",
          "a.safetensors",
          "https://cdn-thumbnails.huggingface.co/social-thumbnails/models/lab/gato.png",
        ),
        card(
          "lab/gato",
          "b.safetensors",
          "https://cdn-thumbnails.huggingface.co/social-thumbnails/models/lab/gato.png",
        ),
        card(
          "lab/cao",
          "c.safetensors",
          "https://cdn-thumbnails.huggingface.co/social-thumbnails/models/lab/cao.png",
        ),
      ]);
    render(<HubSearch hfTokenConfigured={false} onSearch={onSearch} />);
    expect(await screen.findByText("a.safetensors")).toBeInTheDocument();
    const gato = screen.getByText("lab/gato").parentElement?.querySelector("img");
    const cao = screen.getByText("lab/cao").parentElement?.querySelector("img");
    expect(gato).toHaveAttribute(
      "src",
      "https://cdn-thumbnails.huggingface.co/social-thumbnails/models/lab/gato.png",
    );
    expect(gato).toHaveClass("w-full", "aspect-[1.91/1]");
    expect(cao).toHaveAttribute(
      "src",
      "https://cdn-thumbnails.huggingface.co/social-thumbnails/models/lab/cao.png",
    );
    expect(screen.getByText("a.safetensors").closest("li")?.querySelector("img")).toBeNull();
    expect(document.querySelectorAll("img")).toHaveLength(2);
  });

  it("mostra formato e recusa mlx pelo nome", async () => {
    const onSearch = vi
      .fn()
      .mockResolvedValue([
        card("lab/qwen", "qwen-image-2.1-UC-Q4_K_M.gguf", ""),
        card("lab/qwen", "qwen-image-2.1-UC-MLX-4bit.safetensors", ""),
      ]);
    render(<HubSearch hfTokenConfigured={false} onSearch={onSearch} />);
    expect(await screen.findByText("GGUF · Q4_K_M")).toBeInTheDocument();
    expect(screen.getByText("Safetensors · MLX-4bit")).toBeInTheDocument();
    expect(screen.getByText("Requer MLX — esta máquina não é Apple Silicon.")).toBeInTheDocument();
  });
});
