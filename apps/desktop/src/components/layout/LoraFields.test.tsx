import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { LoraFields } from "./LoraFields";

describe("LoraFields", () => {
  it("adiciona, ajusta a força e herda do fluxo", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    const onInherit = vi.fn();
    const { rerender } = render(
      <LoraFields
        options={[{ id: "estilo", name: "Estilo do jogo" }]}
        value={[]}
        onChange={onChange}
      />,
    );
    await user.click(screen.getByRole("combobox", { name: "Adicionar LoRA" }));
    await user.click(screen.getByRole("option", { name: "Estilo do jogo" }));
    expect(onChange).toHaveBeenCalledWith([{ id: "estilo", strength: 1 }]);

    rerender(
      <LoraFields
        options={[{ id: "estilo", name: "Estilo do jogo" }]}
        value={[{ id: "estilo", strength: 1 }]}
        inherited
        onChange={onChange}
        onInherit={onInherit}
      />,
    );
    expect(screen.getByText("Usa os LoRAs do fluxo")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Nenhum neste item" }));
    expect(onChange).toHaveBeenCalledWith([]);
  });

  it("só oferece o LoRA compatível e avisa do escolhido que não serve", async () => {
    const user = userEvent.setup();
    render(
      <LoraFields
        options={[
          { id: "anime", name: "Anime Qwen", compatible: true },
          { id: "kafka", name: "Kafka Flux", compatible: false },
        ]}
        value={[{ id: "kafka", strength: 1 }]}
        onChange={vi.fn()}
      />,
    );
    expect(screen.getByText("Kafka Flux")).toBeInTheDocument();
    expect(screen.getByText(/o motor vai ignorar este LoRA/)).toBeInTheDocument();
    await user.click(screen.getByRole("combobox", { name: "Adicionar LoRA" }));
    expect(screen.getByRole("option", { name: "Anime Qwen" })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: "Kafka Flux" })).not.toBeInTheDocument();
  });

  it("guarda o nome longo no title e não deixa o controle na mesma linha", () => {
    const name = "Moss-image-nsfw-uncensored-lora · mergec-m-muito-longo";
    render(
      <LoraFields
        options={[{ id: "moss", name }]}
        value={[{ id: "moss", strength: 1 }]}
        onChange={vi.fn()}
      />,
    );
    const label = screen.getByText(name);
    expect(label).toHaveAttribute("title", name);
    expect(label.className).toContain("truncate");
    expect(label.parentElement).toHaveClass("flex-col");
  });
});
