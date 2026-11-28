import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { frameSize, type GenerationParams, PromptPanel } from "./PromptPanel";

const params: GenerationParams = {
  resolution: 1024,
  aspect: "1:1",
  width: 1024,
  height: 1024,
  steps: 25,
  cfg: 7,
  seed: "",
  count: 1,
};

async function pickAspect(user: ReturnType<typeof userEvent.setup>, value: string) {
  await user.click(screen.getByRole("combobox", { name: "Proporção" }));
  await user.click(screen.getByRole("option", { name: value }));
}

function renderPanel(onParamsChange = vi.fn()) {
  render(
    <PromptPanel
      prompt=""
      onPromptChange={vi.fn()}
      negativePrompt=""
      onNegativePromptChange={vi.fn()}
      models={[]}
      modelId=""
      onModelChange={vi.fn()}
      params={params}
      onParamsChange={onParamsChange}
      outputMode="2d"
      onOutputModeChange={vi.fn()}
      generating={false}
      onGenerate={vi.fn()}
    />,
  );
  return onParamsChange;
}

describe("frameSize", () => {
  it("encaixa a proporção na grade de 64, com o lado longo na resolução", () => {
    expect(frameSize(1024, "16:9")).toEqual({ width: 1024, height: 576 });
    expect(frameSize(1024, "9:16")).toEqual({ width: 576, height: 1024 });
    expect(frameSize(1024, "3:2")).toEqual({ width: 1024, height: 704 });
    expect(frameSize(1024, "2:3")).toEqual({ width: 704, height: 1024 });
    expect(frameSize(1024, "21:9")).toEqual({ width: 1024, height: 448 });
    expect(frameSize(1024, "9:21")).toEqual({ width: 448, height: 1024 });
    expect(frameSize(512, "21:9")).toEqual({ width: 512, height: 256 });
    expect(frameSize(512, "3:2")).toEqual({ width: 512, height: 320 });
    expect(frameSize(512, "4:3")).toEqual({ width: 512, height: 384 });
    expect(frameSize(512, "3:4")).toEqual({ width: 384, height: 512 });
    expect(frameSize(768, "16:9")).toEqual({ width: 768, height: 448 });
  });
});

describe("PromptPanel", () => {
  it("coloca o tipo de saída antes do modelo", () => {
    renderPanel();
    const output = screen.getByRole("group", { name: "Saída" });
    const model = screen.getByRole("combobox", { name: "Modelo" });
    expect(output.compareDocumentPosition(model) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(screen.getByRole("radio", { name: "Nova imagem" })).toBeChecked();
    expect(screen.queryByRole("radio", { name: "Variar" })).not.toBeInTheDocument();
  });

  it("mantém o prompt e gerar fora da rolagem dos recentes", () => {
    renderPanel();
    const generate = screen.getByRole("button", { name: "Gerar" });
    const prompt = screen.getByRole("textbox", { name: "Prompt" });
    const search = screen.getByRole("searchbox", { name: "Buscar prompts" });
    expect(generate.closest(".overflow-y-auto")).toBeNull();
    expect(prompt.closest(".overflow-y-auto")).toBeNull();
    expect(search.closest(".overflow-y-auto")).toBeNull();
    const empty = screen.getByText("Nenhum prompt recente");
    expect(empty.parentElement).toHaveClass("overflow-y-auto");
    expect(empty.parentElement?.contains(generate)).toBe(false);
  });

  it("deixa o prompt crescer na vertical", () => {
    renderPanel();
    const prompt = screen.getByRole("textbox", { name: "Prompt" });
    expect(prompt).toHaveClass("resize-y");
    expect(prompt).not.toHaveClass("flex-1");
  });

  it("separa as proporções horizontais e verticais", async () => {
    const user = userEvent.setup();
    const onParamsChange = renderPanel();
    await user.click(screen.getByRole("button", { name: "Configurações do modelo" }));
    await user.click(screen.getByRole("combobox", { name: "Proporção" }));
    expect(screen.getByText("Horizontal")).toBeInTheDocument();
    expect(screen.getByText("Vertical")).toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: "16:9" }));
    expect(onParamsChange).toHaveBeenCalledWith(
      expect.objectContaining({ aspect: "16:9", width: 1024, height: 576 }),
    );

    const stepsTip = screen.getByText(/Mais passos detalham mais/).closest("[role='tooltip']");
    expect(stepsTip).toHaveClass("invisible");
    await user.click(screen.getByRole("button", { name: "Sobre Passos" }));
    expect(stepsTip).toHaveClass("visible");
    expect(stepsTip).not.toHaveClass("invisible");

    await pickAspect(user, "9:16");
    expect(onParamsChange).toHaveBeenCalledWith(
      expect.objectContaining({ aspect: "9:16", width: 576, height: 1024 }),
    );
    await pickAspect(user, "3:2");
    expect(onParamsChange).toHaveBeenCalledWith(
      expect.objectContaining({ aspect: "3:2", width: 1024, height: 704 }),
    );
    await pickAspect(user, "2:3");
    expect(onParamsChange).toHaveBeenCalledWith(
      expect.objectContaining({ aspect: "2:3", width: 704, height: 1024 }),
    );
    await pickAspect(user, "21:9");
    expect(onParamsChange).toHaveBeenCalledWith(
      expect.objectContaining({ aspect: "21:9", width: 1024, height: 448 }),
    );
    await pickAspect(user, "9:21");
    expect(onParamsChange).toHaveBeenCalledWith(
      expect.objectContaining({ aspect: "9:21", width: 448, height: 1024 }),
    );
  });

  it("aceita mais de quatro imagens", async () => {
    const user = userEvent.setup();
    const onParamsChange = renderPanel();
    await user.click(screen.getByRole("button", { name: "Configurações do modelo" }));
    const field = screen.getByLabelText("Quantidade de imagens");
    expect(field).not.toHaveAttribute("max");
    fireEvent.change(field, { target: { value: "8" } });
    expect(onParamsChange).toHaveBeenCalledWith(expect.objectContaining({ count: 8 }));
  });

  it("troca gerar por cancelar enquanto a imagem está saindo", async () => {
    const user = userEvent.setup();
    const onCancel = vi.fn();
    render(
      <PromptPanel
        prompt=""
        onPromptChange={vi.fn()}
        negativePrompt=""
        onNegativePromptChange={vi.fn()}
        models={[]}
        modelId=""
        onModelChange={vi.fn()}
        params={params}
        onParamsChange={vi.fn()}
        outputMode="2d"
        onOutputModeChange={vi.fn()}
        generating
        onGenerate={vi.fn()}
        onCancel={onCancel}
      />,
    );
    await user.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onCancel).toHaveBeenCalledOnce();
  });

  it("aceita uma imagem arrastada para o painel em 3D", () => {
    const onImageDrop = vi.fn();
    render(
      <PromptPanel
        prompt=""
        onPromptChange={vi.fn()}
        negativePrompt=""
        onNegativePromptChange={vi.fn()}
        models={[]}
        modelId=""
        onModelChange={vi.fn()}
        params={params}
        onParamsChange={vi.fn()}
        outputMode="3d"
        onOutputModeChange={vi.fn()}
        generating={false}
        onGenerate={vi.fn()}
        onImageDrop={onImageDrop}
      />,
    );
    expect(
      screen.getByText("Arraste uma imagem para escolher as vistas do 3D"),
    ).toBeInTheDocument();
    const panel = screen.getByText(
      "Arraste uma imagem para escolher as vistas do 3D",
    ).parentElement;
    if (panel === null) {
      throw new Error("painel sem área de soltar");
    }
    fireEvent.drop(panel, { dataTransfer: { getData: () => "/tmp/notas.txt /tmp/gato.png" } });
    expect(onImageDrop).toHaveBeenCalledWith(["/tmp/gato.png"]);
  });

  it("deixa a otimização 3D desligada até ser marcada", async () => {
    const user = userEvent.setup();
    const onParamsChange = renderPanel();
    await user.click(screen.getByRole("button", { name: "Configurações do modelo" }));
    expect(screen.queryByRole("checkbox", { name: "Otimizar para jogos" })).not.toBeInTheDocument();

    render(
      <PromptPanel
        prompt=""
        onPromptChange={vi.fn()}
        negativePrompt=""
        onNegativePromptChange={vi.fn()}
        models={[]}
        modelId=""
        onModelChange={vi.fn()}
        params={params}
        onParamsChange={onParamsChange}
        outputMode="3d"
        onOutputModeChange={vi.fn()}
        generating={false}
        onGenerate={vi.fn()}
      />,
    );
    const settings = screen.getAllByRole("button", { name: "Configurações do modelo" });
    const threeD = settings[1];
    if (threeD === undefined) {
      throw new Error("painel 3D sem configurações");
    }
    await user.click(threeD);
    const toggle = screen.getByRole("checkbox", { name: "Otimizar para jogos" });
    expect(toggle).not.toBeChecked();
    expect(screen.queryByRole("spinbutton", { name: "Triângulos" })).not.toBeInTheDocument();
    await user.click(toggle);
    expect(onParamsChange).toHaveBeenCalledWith(
      expect.objectContaining({ optimizeMesh: true, targetTriangles: 10_000, textureSize: 1024 }),
    );
  });

  it("separa texto e imagens no modo 3D", async () => {
    const user = userEvent.setup();
    const onMeshOriginChange = vi.fn();
    const props = {
      prompt: "",
      onPromptChange: vi.fn(),
      negativePrompt: "",
      onNegativePromptChange: vi.fn(),
      models: [],
      modelId: "",
      onModelChange: vi.fn(),
      params,
      onParamsChange: vi.fn(),
      onOutputModeChange: vi.fn(),
      generating: false,
      onGenerate: vi.fn(),
      onMeshOriginChange,
    };
    const { rerender } = render(<PromptPanel {...props} outputMode="2d" />);
    expect(screen.queryByRole("radio", { name: "Texto" })).not.toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Nova imagem" })).toBeInTheDocument();

    rerender(<PromptPanel {...props} outputMode="3d" meshOrigin="text" />);
    expect(screen.queryByRole("radio", { name: "Nova imagem" })).not.toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Texto" })).toBeChecked();
    expect(
      screen.getByText("O texto gera as imagens. A malha espera a seleção."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Gerar" })).toBeEnabled();
    await user.click(screen.getByRole("radio", { name: "Imagens" }));
    expect(onMeshOriginChange).toHaveBeenCalledWith("images");

    rerender(<PromptPanel {...props} outputMode="3d" meshOrigin="images" />);
    expect(screen.getByRole("button", { name: "Escolher vistas" })).toBeDisabled();

    rerender(<PromptPanel {...props} outputMode="3d" meshOrigin="images" hasMeshViews />);
    expect(screen.getByRole("button", { name: "Escolher vistas" })).toBeEnabled();
  });

  it("não bloqueia o 3D pela edição 2D", () => {
    render(
      <PromptPanel
        prompt=""
        onPromptChange={vi.fn()}
        negativePrompt=""
        onNegativePromptChange={vi.fn()}
        models={[]}
        modelId=""
        onModelChange={vi.fn()}
        params={params}
        onParamsChange={vi.fn()}
        outputMode="3d"
        onOutputModeChange={vi.fn()}
        generating={false}
        onGenerate={vi.fn()}
        editMode="inpaint"
        hasSource={false}
        hasMask={false}
      />,
    );
    expect(screen.getByRole("button", { name: "Gerar" })).toBeEnabled();
  });
});
