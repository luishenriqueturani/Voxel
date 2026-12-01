import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App";

const menuActions = vi.hoisted(() => ({
  current: undefined as ((id: string) => void) | undefined,
}));

vi.mock("./native/menu", () => ({
  syncNativeMenu: vi.fn(async () => undefined),
  listenToMenu: vi.fn(async (onAction: (id: string) => void) => {
    menuActions.current = onAction;
    return () => undefined;
  }),
}));

vi.mock("./native/models", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./native/models")>();
  function listed(id: string, name: string, kind: string) {
    return {
      id,
      name,
      license: "",
      bytes: 1,
      filename: `${id}.bin`,
      installed: true,
      catalog: true,
      compatibility: "compatible" as const,
      reason: null,
      architecture: null,
      kind,
      path: `/${id}`,
    };
  }
  return {
    ...actual,
    loadModels: vi.fn(async () => [
      listed("sd15", "Stable Diffusion 1.5", "image"),
      listed("triposr", "TripoSR", "mesh"),
    ]),
  };
});

describe("App", () => {
  it("mostra o painel, a área principal e a barra de estado", () => {
    render(<App />);

    expect(screen.getByRole("heading", { level: 1, name: "Voxel" })).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Prompt" })).toHaveFocus();
    expect(screen.getByRole("main", { name: "Área principal" })).toBeInTheDocument();
    const bar = screen.getByRole("contentinfo");
    expect(bar).toHaveTextContent("GPU: —");
    expect(bar).toHaveClass("shrink-0", "bg-zinc-50");
    expect(bar.parentElement).toHaveClass("overflow-hidden");
    expect(screen.getByText("Nenhum prompt recente")).toBeInTheDocument();
  });

  it("mantém o prompt ao gerar com Ctrl+Enter", async () => {
    const user = userEvent.setup();
    render(<App />);

    const prompt = screen.getByRole("textbox", { name: "Prompt" });
    await user.type(prompt, "orc");
    await user.keyboard("{Control>}{Enter}{/Control}");

    expect(prompt).toHaveValue("orc");
  });

  it("abre o prompt negativo e as configurações do modelo", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByText("Prompt negativo"));
    const negative = screen.getByRole("textbox", { name: "Prompt negativo" });
    await user.type(negative, "fundo");
    expect(negative).toHaveValue("fundo");

    await user.click(screen.getByRole("button", { name: "Configurações do modelo" }));
    expect(screen.getByRole("spinbutton", { name: "Passos" })).toHaveValue(25);
  });

  it("alterna 2D e 3D", async () => {
    const user = userEvent.setup();
    render(<App />);

    const threeD = screen.getByRole("radio", { name: "3D" });
    await user.click(threeD);
    expect(threeD).toBeChecked();
    await user.click(screen.getByRole("radio", { name: "2D" }));
    expect(screen.getByRole("radio", { name: "2D" })).toBeChecked();
  });

  it("lista malhas no seletor quando a saída é 3D", async () => {
    const user = userEvent.setup();
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole("combobox", { name: "Modelo" })).toHaveTextContent(
        "Stable Diffusion 1.5",
      );
    });
    await user.click(screen.getByRole("radio", { name: "3D" }));
    expect(screen.getByRole("combobox", { name: "Modelo" })).toHaveTextContent("TripoSR");
    await user.click(screen.getByRole("radio", { name: "2D" }));
    expect(screen.getByRole("combobox", { name: "Modelo" })).toHaveTextContent(
      "Stable Diffusion 1.5",
    );
  });

  it("reage aos itens do menu que já têm função", async () => {
    render(<App />);
    await waitFor(() => expect(menuActions.current).toBeTypeOf("function"));
    const onAction = menuActions.current;
    if (onAction === undefined) {
      throw new Error("menu sem ação");
    }

    await act(() => onAction("edit.preferences"));
    expect(screen.getByRole("heading", { level: 1, name: "Configurações" })).toBeInTheDocument();

    await act(() => onAction("view.theme"));
    expect(document.documentElement).toHaveClass("dark");
    await act(() => onAction("view.theme"));
    expect(document.documentElement).not.toHaveClass("dark");

    await act(() => onAction("generate.run"));
    await act(() => onAction("help.about"));

    await act(() => onAction("models.manage"));
    expect(screen.getByRole("heading", { name: "Recomendados" })).toBeInTheDocument();

    await act(() => onAction("help.diagnostics"));
    expect(screen.getByRole("heading", { level: 2, name: "Logs" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copiar relatório" })).toBeInTheDocument();

    await act(() => onAction("edit.preferences"));
    expect(screen.getByRole("combobox", { name: "Idioma" })).toBeInTheDocument();

    await act(() => onAction("file.templates"));
    expect(screen.getByRole("heading", { name: "Gerenciar templates" })).toBeInTheDocument();

    await act(() => onAction("file.newFlow"));
    expect(await screen.findByRole("heading", { name: "Gerenciar fluxos" })).toBeInTheDocument();
    expect(
      await screen.findByRole("button", { name: "Novo fluxo", pressed: true }),
    ).toBeInTheDocument();

    await act(() => onAction("flows.manage"));
    expect(screen.getByRole("heading", { name: "Gerenciar fluxos" })).toBeInTheDocument();
  });

  it("abre as configurações, troca o idioma e o tema, e volta", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole("button", { name: "Preferências" }));
    expect(screen.getByRole("heading", { level: 1, name: "Configurações" })).toBeInTheDocument();

    for (const section of ["Geral", "Hardware", "Modelos", "Ambiente 3D", "Execução", "Logs"]) {
      expect(screen.getByRole("button", { name: section })).toBeInTheDocument();
    }

    await user.selectOptions(screen.getByRole("combobox", { name: "Idioma" }), "en");
    expect(await screen.findByRole("heading", { level: 1, name: "Settings" })).toBeInTheDocument();
    expect(document.documentElement.lang).toBe("en");

    await user.click(screen.getByRole("radio", { name: "Dark" }));
    expect(document.documentElement).toHaveClass("dark");
    await user.click(screen.getByRole("radio", { name: "Light" }));
    expect(document.documentElement).not.toHaveClass("dark");
    expect(localStorage.getItem("voxel.theme")).toBe("light");
    expect(localStorage.getItem("voxel.language")).toBe("en");

    await user.click(screen.getByRole("button", { name: "Hardware" }));
    expect(screen.getByRole("combobox", { name: "Image backend" })).toBeInTheDocument();
    expect(screen.getByText("Recommended by setup: Vulkan")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("button", { name: "Generate" })).toBeInTheDocument();
  });

  it("volta à tela anterior e o logo abre a área de trabalho", async () => {
    const user = userEvent.setup();
    render(<App />);
    await waitFor(() => expect(menuActions.current).toBeTypeOf("function"));
    const onAction = menuActions.current;
    if (onAction === undefined) {
      throw new Error("menu sem ação");
    }

    await act(() => onAction("flows.manage"));
    expect(await screen.findByRole("heading", { name: "Gerenciar fluxos" })).toBeInTheDocument();
    await act(() => onAction("flows.queue"));
    expect(await screen.findByRole("heading", { name: "Fila de execução" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Voltar" }));
    expect(screen.getByRole("heading", { name: "Gerenciar fluxos" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Tela inicial" }));
    expect(screen.getByRole("button", { name: "Gerar" })).toBeInTheDocument();
  });
});
