import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { EditControls, editReady } from "./EditControls";

describe("EditControls", () => {
  it("mostra a intensidade ao variar e exige imagem e máscara para pintar", async () => {
    const user = userEvent.setup();
    const onModeChange = vi.fn();
    const { rerender } = render(
      <EditControls
        mode="new"
        onModeChange={onModeChange}
        strength={0.75}
        onStrengthChange={vi.fn()}
        hasSource={false}
        hasMask={false}
      />,
    );
    expect(screen.queryByRole("slider", { name: "Intensidade" })).not.toBeInTheDocument();
    expect(screen.queryByRole("radio", { name: "Variar" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: "Edição" }));
    expect(onModeChange).toHaveBeenCalledWith("inpaint");

    rerender(
      <EditControls
        mode="inpaint"
        onModeChange={onModeChange}
        strength={0.75}
        onStrengthChange={vi.fn()}
        hasSource={false}
        hasMask={false}
      />,
    );
    await user.click(screen.getByRole("radio", { name: "Variar" }));
    expect(onModeChange).toHaveBeenCalledWith("vary");

    rerender(
      <EditControls
        mode="vary"
        onModeChange={onModeChange}
        strength={0.4}
        onStrengthChange={vi.fn()}
        hasSource={false}
        hasMask={false}
      />,
    );
    expect(screen.getByRole("textbox", { name: "O que mudar" })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Intensidade" })).toHaveValue("0.4");
    expect(screen.getByText("40%")).toBeInTheDocument();
    expect(screen.getByText(/Abra ou gere uma imagem/)).toBeInTheDocument();
    expect(editReady("vary", false, false)).toBe(false);
    expect(editReady("vary", true, false)).toBe(true);
    expect(editReady("inpaint", true, false)).toBe(false);
    expect(editReady("inpaint", true, true)).toBe(true);
    expect(editReady("tile", false, false)).toBe(true);
    expect(editReady("upscale", true, true)).toBe(true);
    expect(editReady("upscale", false, false)).toBe(false);
    expect(editReady("upscale", false, false, false, true)).toBe(true);
  });

  it("descreve cada modo e usa a intensidade da referência", async () => {
    const user = userEvent.setup();
    const onPickReference = vi.fn();
    const onClearReference = vi.fn();
    const props = {
      onModeChange: vi.fn(),
      strength: 0.75,
      onStrengthChange: vi.fn(),
      hasSource: false,
      hasMask: false,
      onPickReference,
      onClearReference,
    };
    const { rerender } = render(<EditControls {...props} mode="new" referencePath={null} />);

    expect(screen.getByRole("radio", { name: "Nova imagem" })).toHaveAccessibleDescription(
      /sem a imagem aberta/,
    );
    expect(screen.getByRole("radio", { name: "Edição" })).toHaveAccessibleDescription(
      /imagem já gerada/,
    );
    expect(screen.queryByRole("radio", { name: "Variar" })).not.toBeInTheDocument();

    rerender(<EditControls {...props} mode="inpaint" referencePath={null} />);
    expect(screen.getByRole("radio", { name: "Variar" })).toHaveAccessibleDescription(
      /imagem atual/,
    );
    expect(screen.getByRole("radio", { name: "Pintar" })).toHaveAccessibleDescription(
      /área pintada/,
    );
    expect(screen.getByRole("radio", { name: "Textura" })).toHaveAccessibleDescription(
      /sem emenda/,
    );
    expect(screen.getByRole("radio", { name: "Ampliar" })).toHaveAccessibleDescription(/resolução/);
    expect(document.getElementById("edit-mode-vary-tip")).toHaveTextContent(/imagem atual/);
    await user.click(screen.getByRole("button", { name: "Escolher imagem" }));
    expect(onPickReference).toHaveBeenCalledOnce();

    rerender(<EditControls {...props} mode="new" referencePath="/tmp/gato.png" />);
    expect(screen.getByRole("slider", { name: "Intensidade" })).toBeInTheDocument();
    expect(screen.getByText("gato.png")).toBeInTheDocument();
    expect(screen.getByText(/parte deste arquivo/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Tirar referência" }));
    expect(onClearReference).toHaveBeenCalledOnce();
    expect(editReady("vary", false, false, true)).toBe(true);
  });

  it("mostra ampliar com foto, anime e a escala", async () => {
    const user = userEvent.setup();
    const onModeChange = vi.fn();
    const onStyle = vi.fn();
    const onScale = vi.fn();
    const onFolder = vi.fn();
    const { rerender } = render(
      <EditControls
        mode="inpaint"
        onModeChange={onModeChange}
        strength={0.75}
        onStrengthChange={vi.fn()}
        hasSource
        hasMask
      />,
    );
    await user.click(screen.getByRole("radio", { name: "Ampliar" }));
    expect(onModeChange).toHaveBeenCalledWith("upscale");

    rerender(
      <EditControls
        mode="upscale"
        onModeChange={onModeChange}
        strength={0.75}
        onStrengthChange={vi.fn()}
        hasSource
        hasMask
        onUpscaleStyleChange={onStyle}
        onUpscaleScaleChange={onScale}
        onPickFolder={onFolder}
        defaultDest="/tmp/origem_4x.png"
      />,
    );
    expect(screen.getByRole("radio", { name: "Foto" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "4×" })).toBeChecked();
    await user.click(screen.getByRole("radio", { name: "Anime" }));
    expect(onStyle).toHaveBeenCalledWith("anime");
    await user.click(screen.getByRole("radio", { name: "2×" }));
    expect(onScale).toHaveBeenCalledWith(2);
    await user.click(screen.getByRole("radio", { name: "8×" }));
    expect(onScale).toHaveBeenCalledWith(8);
    await user.click(screen.getByRole("button", { name: "Escolher pasta" }));
    expect(onFolder).toHaveBeenCalledOnce();
    expect(screen.getByRole("button", { name: "Escolher destino" })).toBeEnabled();
    expect(screen.getByText("origem_4x.png")).toBeInTheDocument();
    expect(screen.getByText(/pode passar de 100 MB/)).toBeInTheDocument();
    expect(screen.getByText(/pergunta de novo/)).toBeInTheDocument();
    expect(screen.queryByText(/ainda não/)).not.toBeInTheDocument();
  });
});
