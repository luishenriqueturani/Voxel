import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { GenerationProgress } from "../../native/generation";
import type { QueueJob } from "../../native/queue";
import { FlowPreview } from "./FlowPreview";
import { QueueLivePreview } from "./QueueLivePreview";

const smith: QueueJob["items"][number] = {
  id: "a",
  status: "done",
  prompt: "ferreiro",
  count: 2,
  mesh: "none",
  images: 2,
  meshes: 0,
  imagePaths: ["/tmp/a.png", "/tmp/b.png"],
};

const running: QueueJob = {
  id: "job-1",
  name: "f1",
  status: "running",
  endRetry: false,
  items: [
    smith,
    {
      id: "b",
      status: "images",
      prompt: "guarda",
      count: 1,
      mesh: "none",
      images: 0,
      meshes: 0,
    },
  ],
};

const finished: QueueJob = {
  ...running,
  status: "done",
  items: [
    smith,
    {
      id: "b",
      status: "done",
      prompt: "guarda",
      count: 1,
      mesh: "none",
      images: 1,
      meshes: 0,
      imagePaths: ["/tmp/c.png"],
    },
  ],
};

const store = vi.hoisted(() => ({
  job: null as QueueJob | null,
}));

vi.mock("../../native/queue", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../native/queue")>();
  return {
    ...actual,
    loadUnfinishedQueueJob: vi.fn(async () => {
      if (store.job === null || store.job.status === "done" || store.job.status === "cancelled") {
        return null;
      }
      return store.job;
    }),
    loadLatestQueueJob: vi.fn(async () => store.job),
    loadQueueThumbnails: vi.fn(async (paths: string[]) =>
      Object.fromEntries(paths.map((path) => [path, `data:image/jpeg;base64,${path}`])),
    ),
    loadQueuePreview: vi.fn(async (path: string) => `data:image/jpeg;base64,${path}`),
  };
});

const opened = vi.hoisted(() => ({ path: "" }));
const progress = vi.hoisted(() => ({
  emit: null as ((event: GenerationProgress) => void) | null,
}));

vi.mock("../../native/generation", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../native/generation")>();
  return {
    ...actual,
    listenToGenerationProgress: vi.fn(async (onProgress: (event: GenerationProgress) => void) => {
      progress.emit = onProgress;
      return () => {
        progress.emit = null;
      };
    }),
  };
});

vi.mock("../../native/files", () => ({
  openLocalPath: vi.fn(async (path: string) => {
    opened.path = path;
  }),
}));

describe("prévia da fila no fluxo", () => {
  it("pede para executar quando não há fila", async () => {
    store.job = null;
    render(<FlowPreview queued={false} />);
    expect(await screen.findByRole("complementary", { name: "Prévia" })).toBeInTheDocument();
    expect(
      screen.getByText("Execute o fluxo para ver o progresso e as imagens."),
    ).toBeInTheDocument();
  });

  it("mostra o cartão de fases com a fila em execução e os itens ainda pendentes", async () => {
    store.job = {
      ...running,
      items: running.items.map((entry) => ({
        ...entry,
        status: "pending",
        images: 0,
        imagePaths: undefined,
      })),
    };
    render(<FlowPreview queued />);
    expect(await screen.findByRole("status")).toBeInTheDocument();
    expect(screen.getByRole("listitem", { current: "step" })).toHaveTextContent("Abrindo o motor");
  });

  it("mostra o progresso e o item em geração", async () => {
    store.job = running;
    render(<FlowPreview queued />);
    expect(await screen.findByText("1/2")).toBeInTheDocument();
    expect(screen.getByRole("status")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Item 1: ferreiro/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Item 2: guarda/ })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByText(/Imagens · 0\/1/)).toBeInTheDocument();
  });

  it("mostra o frame ao vivo atrás do cartão", async () => {
    store.job = running;
    render(<FlowPreview queued />);
    expect(await screen.findByRole("status")).toBeInTheDocument();
    act(() => {
      progress.emit?.({
        step: 14,
        total: 200,
        preview: "aaa",
        phase: "sample",
        index: 0,
        count: 1,
      });
    });
    expect(screen.getByRole("img", { name: "Prévia da geração" })).toHaveAttribute(
      "src",
      "data:image/png;base64,aaa",
    );
  });

  it("depois de terminar deixa escolher o item e ver as imagens", async () => {
    store.job = finished;
    const user = userEvent.setup();
    render(<FlowPreview queued={false} />);
    expect(await screen.findByText("2/2")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Item 1: ferreiro/ }));
    expect(await screen.findByRole("img", { name: "Prévia da geração" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Imagem 1" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Imagem 2" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Item 2: guarda/ }));
    expect(screen.queryByRole("button", { name: "Imagem 2" })).not.toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Prévia da geração" })).toHaveAttribute(
      "src",
      "data:image/jpeg;base64,/tmp/c.png",
    );
    expect(opened.path).toBe("/tmp");
  });

  it("a miniatura troca a imagem e a escolha resiste à recarga da fila", async () => {
    const user = userEvent.setup();
    const copy = (): QueueJob => structuredClone({ ...finished, status: "running" });
    const { rerender } = render(<QueueLivePreview job={copy()} />);
    act(() => {
      progress.emit?.({ step: 3, total: 20, preview: "aaa", phase: "sample" });
    });
    await user.click(screen.getByRole("button", { name: /Item 1: ferreiro/ }));
    await user.click(await screen.findByRole("button", { name: "Imagem 2" }));
    const preview = () => screen.getByRole("img", { name: "Prévia da geração" });
    await vi.waitFor(() =>
      expect(preview()).toHaveAttribute("src", "data:image/jpeg;base64,/tmp/b.png"),
    );
    rerender(<QueueLivePreview job={copy()} />);
    await act(async () => {});
    expect(screen.getByRole("button", { name: "Imagem 2" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(preview()).toHaveAttribute("src", "data:image/jpeg;base64,/tmp/b.png");
  });

  it("a lista mostra a imagem em geração, não fica em pendente 0", async () => {
    render(
      <QueueLivePreview
        job={{
          id: "job-live",
          name: "f",
          status: "running",
          endRetry: false,
          items: [
            {
              id: "a",
              status: "pending",
              prompt: "ferreiro",
              count: 5,
              mesh: "none",
              images: 0,
              meshes: 0,
            },
          ],
        }}
      />,
    );
    expect(await screen.findByRole("button", { name: /Pendente · 0\/5/ })).toBeInTheDocument();
    act(() => {
      progress.emit?.({
        step: 2,
        total: 20,
        preview: null,
        phase: "sample",
        index: 0,
        count: 5,
      });
    });
    expect(screen.getByRole("button", { name: /Imagens · 1\/5/ })).toBeInTheDocument();
  });

  it("abre a pasta ao clicar num item concluído", async () => {
    store.job = finished;
    opened.path = "";
    const user = userEvent.setup();
    render(<FlowPreview queued={false} />);
    await user.click(await screen.findByRole("button", { name: /Item 1: ferreiro/ }));
    expect(opened.path).toBe("/tmp");
  });

  it("aproxima com ctrl e scroll e arrasta com o botão do meio", async () => {
    store.job = finished;
    const user = userEvent.setup();
    render(<FlowPreview queued={false} />);
    await user.click(await screen.findByRole("button", { name: /Item 1: ferreiro/ }));
    const stage = await screen.findByTestId("viewer-stage");
    expect(screen.getByText(/Zoom 100%/)).toBeInTheDocument();
    fireEvent.wheel(stage, { ctrlKey: true, deltaY: -100 });
    expect(screen.getByText(/Zoom 110%/)).toBeInTheDocument();
    fireEvent.pointerDown(stage, { button: 1, clientX: 10, clientY: 10, pointerId: 1 });
    fireEvent.pointerMove(stage, { clientX: 30, clientY: 50, pointerId: 1 });
    expect(screen.getByRole("img", { name: "Prévia da geração" }).getAttribute("style")).toContain(
      "20px",
    );
    expect(screen.getByRole("img", { name: "Prévia da geração" }).getAttribute("style")).toContain(
      "40px",
    );
  });
});
