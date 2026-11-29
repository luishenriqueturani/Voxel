import { useEffect, useState } from "react";
import { inspectGeneration } from "../native/generation";
import { isModelFamily, presetFor } from "./modelPreset";

const detectedByModel = new Map<string, string>();

export function cfgFamilyOf(
  detected: string | null | undefined,
  runFamily: string | null | undefined,
): string | null {
  if (typeof detected === "string" && isModelFamily(detected)) {
    return detected;
  }
  if (typeof runFamily === "string" && isModelFamily(runFamily)) {
    return runFamily;
  }
  return null;
}

export function rememberCfgFamily(modelId: string, family: string | null): void {
  if (family !== null && isModelFamily(family)) {
    detectedByModel.set(modelId, family);
    return;
  }
  detectedByModel.delete(modelId);
}

export function cfgFamilyFor(modelId: string): string | null {
  return cfgFamilyOf(detectedByModel.get(modelId), presetFor(modelId)?.family);
}

export function useCfgFamily(modelId: string): string | null {
  const [detected, setDetected] = useState<string | null>(
    () => detectedByModel.get(modelId) ?? null,
  );

  useEffect(() => {
    if (modelId === "") {
      setDetected(null);
      return;
    }
    let cancelled = false;
    setDetected(detectedByModel.get(modelId) ?? null);
    void inspectGeneration(modelId, "", "")
      .then((check) => {
        if (cancelled) {
          return;
        }
        rememberCfgFamily(modelId, check?.family ?? null);
        setDetected(check?.family ?? null);
      })
      .catch(() => {
        if (!cancelled) {
          setDetected(detectedByModel.get(modelId) ?? null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [modelId]);

  return cfgFamilyOf(detected, presetFor(modelId)?.family);
}
