import { useCallback, useEffect, useState } from "react";
import { flushSync } from "react-dom";
import type { AppView } from "../lib/appView";
import { mergeStep } from "../lib/shell";
import {
  confirmSetup,
  type HardwareChange,
  inspectHardware,
  listenToSetup,
  loadSetupStatus,
  type ProfileCatalog,
  resetSetup,
  runSetup,
  type SetupChoices,
  type SetupStep,
} from "../native/setup";

export function useSetupSession(
  view: AppView,
  setView: (view: AppView) => void,
): {
  steps: SetupStep[];
  catalog: ProfileCatalog[];
  backend: string | null;
  confirming: boolean;
  image: string | null;
  outcome: string | null;
  detail: string;
  change: HardwareChange | null;
  onConfirm: (choices: SetupChoices) => Promise<void>;
  onContinue: () => void;
  redoSetup: () => Promise<void>;
  dismissChange: () => void;
} {
  const [steps, setSteps] = useState<SetupStep[]>([]);
  const [catalog, setCatalog] = useState<ProfileCatalog[]>([]);
  const [backend, setBackend] = useState<string | null>(null);
  const [image, setImage] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [outcome, setOutcome] = useState<string | null>(null);
  const [detail, setDetail] = useState("");
  const [setupRun, setSetupRun] = useState(0);
  const [armed, setArmed] = useState(true);
  const [change, setChange] = useState<HardwareChange | null>(null);

  const redoSetup = useCallback(async () => {
    setArmed(false);
    setConfirming(false);
    setCatalog([]);
    setImage(null);
    setOutcome(null);
    setDetail("");
    setSteps([{ id: "hardware", state: "running", detail: "" }]);
    setView("welcome");
    const found = await inspectHardware();
    if (found !== null) {
      setChange(found);
    }
    await resetSetup();
    setArmed(true);
    setSetupRun((current) => current + 1);
  }, [setView]);

  useEffect(() => {
    let cancelled = false;
    void loadSetupStatus().then(async (status) => {
      if (cancelled || status === null) {
        return;
      }
      if (!status.completed) {
        setView("welcome");
        return;
      }
      const found = await inspectHardware();
      if (!cancelled) {
        setChange(found);
      }
    });
    return () => {
      cancelled = true;
    };
  }, [setView]);

  useEffect(() => {
    if (view !== "welcome" || !armed) {
      return;
    }
    const generation = setupRun;
    let cancelled = false;
    const stopPromise = listenToSetup((step) => {
      if (!cancelled) {
        setSteps((current) => mergeStep(current, step));
      }
    });
    void runSetup().then((status) => {
      if (!cancelled && generation === setupRun && status !== null && status.steps.length > 0) {
        setSteps(status.steps);
        setCatalog(status.catalog);
        setBackend(status.backend);
      }
    });
    return () => {
      cancelled = true;
      void stopPromise.then((stop) => stop());
    };
  }, [view, setupRun, armed]);

  const onConfirm = useCallback(async (choices: SetupChoices) => {
    flushSync(() => {
      setConfirming(true);
      setOutcome(null);
      setSteps((current) =>
        mergeStep(current, { id: "test", state: "running", detail: "devices" }),
      );
    });
    const result = await confirmSetup(choices);
    setConfirming(false);
    if (result === null) {
      setSteps((current) => mergeStep(current, { id: "test", state: "failed", detail: "" }));
      return;
    }
    setOutcome(result.outcome);
    setDetail(result.detail);
    setSteps((current) =>
      mergeStep(current, {
        id: "test",
        state: result.outcome === "passed" ? "passed" : "failed",
        detail: "",
      }),
    );
    if (result.image !== null) {
      setImage(result.image);
    }
  }, []);

  return {
    steps,
    catalog,
    backend,
    confirming,
    image,
    outcome,
    detail,
    change,
    onConfirm,
    onContinue: () => {
      setChange(null);
      setView("workspace");
    },
    redoSetup,
    dismissChange: () => setChange(null),
  };
}
