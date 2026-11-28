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
});
