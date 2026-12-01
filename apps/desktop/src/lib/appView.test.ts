import { describe, expect, it } from "vitest";
import { goBackView, goHomeView, goToView, INITIAL_NAV } from "./appView";

describe("histórico de telas", () => {
  it("empilha a tela atual e o Voltar a recupera", () => {
    const flows = goToView(INITIAL_NAV, "flows");
    const queue = goToView(flows, "queue");
    expect(queue).toEqual({ view: "queue", history: ["workspace", "flows"] });
    expect(goBackView(queue)).toEqual(flows);
    expect(goBackView(flows)).toEqual(INITIAL_NAV);
  });

  it("ignora a mesma tela e o logo esvazia o histórico", () => {
    const flows = goToView(INITIAL_NAV, "flows");
    expect(goToView(flows, "flows")).toBe(flows);
    expect(goHomeView()).toEqual(INITIAL_NAV);
    expect(goBackView(INITIAL_NAV)).toEqual(INITIAL_NAV);
  });
});
