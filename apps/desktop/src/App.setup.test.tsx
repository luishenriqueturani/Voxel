import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { act } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import {
  confirmSetup,
  inspectHardware,
  loadSetupStatus,
  resetSetup,
  type SetupConfirmation,
} from "./native/setup";

const menuActions = vi.hoisted(() => ({
  current: undefined as ((id: string) => void) | undefined,
}));

vi.mock("./native/setup", () => ({
  SETUP_TEST_PROMPT: "a red apple on a white background",
  loadSetupStatus: vi.fn(async () => ({
    completed: false,
    profile: null,
    backend: null,
    steps: [],
  })),
  runSetup: vi.fn(async () => ({
    completed: false,
    profile: "intermediario",
    backend: "vulkan",
    steps: [
      { id: "hardware", state: "done", detail: "AMD Radeon RX 7600 · 32 GiB" },
      { id: "vulkan", state: "passed", detail: "" },
      { id: "profile", state: "done", detail: "intermediario" },
    ],
    catalog: [
      {
        profile: "intermediario",
        models: [
          { id: "sd15", bytes: 4_265_146_304, license: "CreativeML OpenRAIL-M", optional: false },
        ],
      },
    ],
  })),
  confirmSetup: vi.fn(async () => ({
    completed: true,
    image: "iVBORw0KGgo",
    outcome: "passed",
    detail: "",
  })),
  resetSetup: vi.fn(async () => undefined),
  inspectHardware: vi.fn(async () => null),
  listenToSetup: vi.fn(async () => () => undefined),
}));

vi.mock("./native/errors", () => ({
  listenToErrors: vi.fn(async () => () => undefined),
}));

vi.mock("./native/menu", () => ({
  syncNativeMenu: vi.fn(async () => undefined),
  listenToMenu: vi.fn(async (onAction: (id: string) => void) => {
    menuActions.current = onAction;
    return () => undefined;
  }),
}));

describe("setup na abertura", () => {
  beforeEach(() => {
    vi.mocked(resetSetup).mockClear();
  });

  it("mostra o progresso e entra no app ao continuar", async () => {
    const user = userEvent.setup();
    render(<App />);

    expect(await screen.findByRole("heading", { name: "Bem-vindo ao Voxel" })).toBeInTheDocument();
    expect(await screen.findByText("Vulkan")).toBeInTheDocument();
    expect(await screen.findByText(/CreativeML OpenRAIL-M/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Gerar imagem de teste" }));
    expect(confirmSetup).toHaveBeenCalled();
    expect(await screen.findByRole("img", { name: "Imagem de teste" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Continuar" }));
    expect(screen.getByRole("textbox", { name: "Prompt" })).toBeInTheDocument();
  });

  it("refaz o setup pelo menu", async () => {
    render(<App />);
    expect(await screen.findByRole("heading", { name: "Bem-vindo ao Voxel" })).toBeInTheDocument();
    let release = () => {};
    vi.mocked(resetSetup).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          release = () => resolve();
        }),
    );
    await act(() => menuActions.current?.("help.redoSetup"));
    expect(screen.getByText("Detectando o hardware")).toBeInTheDocument();
    await act(() => release());
    expect(resetSetup).toHaveBeenCalled();
    expect(screen.getByRole("heading", { name: "Bem-vindo ao Voxel" })).toBeInTheDocument();
  });

  it("mostra o progresso enquanto a imagem de teste corre", async () => {
    const user = userEvent.setup();
    let finish = (_value: SetupConfirmation) => {};
    vi.mocked(confirmSetup).mockImplementationOnce(
      () =>
        new Promise<SetupConfirmation | null>((resolve) => {
          finish = (value) => resolve(value);
        }),
    );
    render(<App />);
    expect(await screen.findByRole("button", { name: "Gerar imagem de teste" })).toBeEnabled();
    await user.click(screen.getByRole("button", { name: "Gerar imagem de teste" }));
    expect(screen.getByRole("status")).toHaveTextContent("Gerando a imagem de teste");
    expect(screen.getByText("Prompt: a red apple on a white background")).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Listando os dispositivos");
    await act(() =>
      finish({
        completed: true,
        image: "iVBORw0KGgo",
        outcome: "passed",
        detail: "",
      }),
    );
    expect(await screen.findByRole("img", { name: "Imagem de teste" })).toBeInTheDocument();
  });

  it("avisa a troca de GPU e o refazer abre o setup", async () => {
    const user = userEvent.setup();
    vi.mocked(loadSetupStatus).mockResolvedValueOnce({
      completed: true,
      profile: "intermediario",
      backend: "vulkan",
      steps: [],
      catalog: [],
    });
    vi.mocked(inspectHardware).mockResolvedValueOnce({
      gpu: "RTX 4070",
      driver: null,
      rocm: null,
      profile: "avancado",
      previousProfile: "intermediario",
    });
    render(<App />);
    expect(await screen.findByRole("status")).toHaveTextContent("GPU nova detectada: RTX 4070");
    await user.click(screen.getByRole("button", { name: "Refazer setup de hardware" }));
    expect(resetSetup).toHaveBeenCalled();
    expect(await screen.findByRole("heading", { name: "Bem-vindo ao Voxel" })).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Deseja baixar os modelos recomendados?");
  });
});
