import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { ErrorModal } from "./ErrorModal";

const props = {
  summary: "O processo de geração foi encerrado pelo driver da GPU.",
  log: "HSA_STATUS_ERROR_INVALID_ISA\nmiopen Asm",
  copied: false,
  onCopy: vi.fn(),
  onOpenLog: vi.fn(),
  onOpenDiagnosis: vi.fn(),
  onClose: vi.fn(),
};

describe("ErrorModal", () => {
  it("mostra o resumo, o log rolável e as ações", async () => {
    const user = userEvent.setup();
    const onCopy = vi.fn();
    const onOpenLog = vi.fn();
    const onOpenDiagnosis = vi.fn();
    const onClose = vi.fn();
    render(
      <ErrorModal
        {...props}
        onCopy={onCopy}
        onOpenLog={onOpenLog}
        onOpenDiagnosis={onOpenDiagnosis}
        onClose={onClose}
      />,
    );

    expect(screen.getByRole("dialog", { name: "A geração falhou" })).toBeInTheDocument();
    expect(screen.getByText(props.summary)).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Tentar novamente com configuração segura" }),
    ).not.toBeInTheDocument();
    const log = screen.getByLabelText("Log");
    expect(log).toHaveClass("overflow-auto");
    expect(log).toHaveTextContent("HSA_STATUS_ERROR_INVALID_ISA");

    await user.click(screen.getByRole("button", { name: "Copiar" }));
    await user.click(screen.getByRole("button", { name: "Abrir arquivo de log" }));
    await user.click(screen.getByRole("button", { name: "Abrir diagnóstico" }));
    await user.click(screen.getByRole("button", { name: "Fechar" }));

    expect(onCopy).toHaveBeenCalledOnce();
    expect(onOpenLog).toHaveBeenCalledOnce();
    expect(onOpenDiagnosis).toHaveBeenCalledOnce();
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("troca o botão depois de copiar e fecha pelo fundo ou pelo Escape", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(<ErrorModal {...props} copied onClose={onClose} />);

    expect(screen.getByRole("button", { name: "Copiado" })).toBeInTheDocument();
    await user.click(screen.getByRole("dialog"));
    expect(onClose).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Fechar o aviso" }));
    expect(onClose).toHaveBeenCalledOnce();

    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("oferece tentar de novo com configuração segura", async () => {
    const user = userEvent.setup();
    const onSafeRetry = vi.fn();
    render(<ErrorModal {...props} onSafeRetry={onSafeRetry} />);
    await user.click(
      screen.getByRole("button", { name: "Tentar novamente com configuração segura" }),
    );
    expect(onSafeRetry).toHaveBeenCalledOnce();
  });

  it("oferece voltar ao backend recomendado", async () => {
    const user = userEvent.setup();
    const onRestoreRecommended = vi.fn();
    render(<ErrorModal {...props} onRestoreRecommended={onRestoreRecommended} />);
    await user.click(screen.getByRole("button", { name: "Voltar ao recomendado" }));
    expect(onRestoreRecommended).toHaveBeenCalledOnce();
  });

  it("pesquisa o erro só quando a configuração bateu", async () => {
    const user = userEvent.setup();
    const log = `configuração: ok
consulta: rocm RX 7600 gfx1102 SIGSEGV libamdhip64
`;
    render(<ErrorModal {...props} log={log} />);
    expect(screen.getByText("A configuração do modelo estava certa.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Pesquisar este erro" }));
    expect(
      screen.getByText(
        "A busca abre o navegador com GPU, driver e o trecho do erro. Não envia o prompt nem a imagem.",
      ),
    ).toBeInTheDocument();
  });

  it("não oferece busca quando a família diverge", () => {
    render(
      <ErrorModal
        {...props}
        log="configuração: Este arquivo é Qwen Image. O preset está como Flux."
      />,
    );
    expect(screen.queryByRole("button", { name: "Pesquisar este erro" })).not.toBeInTheDocument();
    expect(screen.getAllByText(/Qwen Image/).length).toBeGreaterThan(0);
  });
});
