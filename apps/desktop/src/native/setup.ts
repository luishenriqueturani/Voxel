import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export const SETUP_EVENT = "setup://progress";

export const SETUP_TEST_PROMPT = "a red apple on a white background";

export type SetupStep = {
  id: string;
  state: string;
  detail: string;
};

export type ModelSuggestion = {
  id: string;
  bytes: number;
  license: string;
  optional: boolean;
};

export type ProfileCatalog = {
  profile: string;
  models: ModelSuggestion[];
};

export type SetupStatus = {
  completed: boolean;
  profile: string | null;
  backend: string | null;
  steps: SetupStep[];
  catalog: ProfileCatalog[];
};

export type SetupChoices = {
  models: string[];
  profile: string | null;
  backend: string | null;
};

export type HardwareChange = {
  gpu: string | null;
  driver: string | null;
  rocm: string | null;
  profile: string;
  previousProfile: string | null;
};

export type SetupConfirmation = {
  completed: boolean;
  image: string | null;
  outcome: string;
  detail: string;
};

let inflight: Promise<SetupStatus | null> | null = null;

function asStatus(value: unknown): SetupStatus | null {
  if (typeof value !== "object" || value === null || !("completed" in value)) {
    return null;
  }
  const status = value as SetupStatus;
  if (typeof status.completed !== "boolean") {
    return null;
  }
  return {
    completed: status.completed,
    profile: typeof status.profile === "string" ? status.profile : null,
    backend: typeof status.backend === "string" ? status.backend : null,
    steps: Array.isArray(status.steps) ? status.steps : [],
    catalog: Array.isArray(status.catalog) ? status.catalog : [],
  };
}

function asConfirmation(value: unknown): SetupConfirmation | null {
  if (typeof value !== "object" || value === null || !("outcome" in value)) {
    return null;
  }
  const confirmation = value as SetupConfirmation;
  if (typeof confirmation.outcome !== "string" || typeof confirmation.completed !== "boolean") {
    return null;
  }
  return {
    completed: confirmation.completed,
    image: typeof confirmation.image === "string" ? confirmation.image : null,
    outcome: confirmation.outcome,
    detail: typeof confirmation.detail === "string" ? confirmation.detail : "",
  };
}

export async function loadSetupStatus(): Promise<SetupStatus | null> {
  if (!isTauri()) {
    return null;
  }
  return asStatus(await invoke("setup_status"));
}

export async function runSetup(): Promise<SetupStatus | null> {
  if (!isTauri()) {
    return null;
  }
  inflight ??= invoke("run_setup").then(asStatus);
  return inflight;
}

export async function confirmSetup(choices: SetupChoices): Promise<SetupConfirmation | null> {
  if (!isTauri()) {
    return null;
  }
  return asConfirmation(await invoke("confirm_setup", { choices }));
}

export async function resetSetup(): Promise<void> {
  inflight = null;
  if (!isTauri()) {
    return;
  }
  await invoke("reset_setup");
}

function asHardwareChange(value: unknown): HardwareChange | null {
  if (typeof value !== "object" || value === null) {
    return null;
  }
  const row = value as HardwareChange;
  if (typeof row.profile !== "string") {
    return null;
  }
  return {
    gpu: typeof row.gpu === "string" && row.gpu !== "" ? row.gpu : null,
    driver: typeof row.driver === "string" && row.driver !== "" ? row.driver : null,
    rocm: typeof row.rocm === "string" && row.rocm !== "" ? row.rocm : null,
    profile: row.profile,
    previousProfile: typeof row.previousProfile === "string" ? row.previousProfile : null,
  };
}

export async function inspectHardware(): Promise<HardwareChange | null> {
  if (!isTauri()) {
    return null;
  }
  return asHardwareChange(await invoke("inspect_hardware"));
}

export async function listenToSetup(onStep: (step: SetupStep) => void): Promise<() => void> {
  if (!isTauri()) {
    return () => undefined;
  }
  return listen<SetupStep>(SETUP_EVENT, (event) => {
    onStep(event.payload);
  });
}
