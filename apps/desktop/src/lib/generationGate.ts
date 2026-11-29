import { inspectGeneration, type ModelCheck } from "../native/generation";
import { rememberCfgFamily } from "./cfgFamily";
import { isModelFamily, presetFor, requestPreset } from "./modelPreset";

export async function blockIfBadConfig(
  modelId: string,
  backend: string,
  reportFailure: (error: unknown) => void,
): Promise<boolean> {
  const preset = presetFor(modelId);
  let check: ModelCheck | null = null;
  try {
    check = await inspectGeneration(modelId, preset?.family ?? "", backend);
  } catch {
    return false;
  }
  if (check === null) {
    return false;
  }
  rememberCfgFamily(modelId, check.family);
  if (
    check.family !== null &&
    isModelFamily(check.family) &&
    preset !== null &&
    check.family !== preset.family
  ) {
    requestPreset({ family: check.family, reason: "mismatch" });
    return true;
  }
  if (check.backendMissing && check.advice) {
    reportFailure(new Error(check.advice));
    return true;
  }
  return false;
}
