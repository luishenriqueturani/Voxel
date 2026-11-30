import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { WorkCard, workPercent } from "./WorkCard";

describe("WorkCard", () => {
  it("mostra o percentual no centro", () => {
    expect(workPercent(45, 100)).toBe(45);
    expect(workPercent(2, 20)).toBe(10);
    expect(workPercent(1, 0)).toBe(0);
    render(<WorkCard step={45} total={100} />);
    expect(screen.getByRole("status")).toHaveTextContent("45%");
    expect(screen.getByText(/Trabalhando/)).toBeInTheDocument();
  });

  it("nomeia a fase corrente e as demais", () => {
    render(<WorkCard step={0} total={0} phase="model" />);
    const status = screen.getByRole("status");
    expect(status).toHaveTextContent("Carregando o modelo");
    expect(status).toHaveTextContent("38%");
    expect(status).toHaveTextContent("Abrindo o motor");
    expect(status).toHaveTextContent("Preparando o prompt");
    expect(status).toHaveTextContent("Amostrando");
    expect(screen.getByRole("listitem", { current: "step" })).toHaveTextContent(
      "Carregando o modelo",
    );
  });
});
