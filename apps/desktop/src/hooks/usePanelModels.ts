import { useEffect, useState } from "react";
import type { OutputMode } from "../components/layout/PromptPanel";
import { preferredModelId, selectableMeshModels, selectableModels } from "../lib/modelChoice";
import type { ListedModel } from "../native/models";

type PanelModel = { id: string; name: string };

export function usePanelModels(
  library: readonly ListedModel[],
  unknownLabel: string,
  outputMode: OutputMode,
): {
  models: PanelModel[];
  modelId: string;
  onModelChange: (id: string) => void;
  imageModelId: string;
  meshModelId: string;
} {
  const imageModels = selectableModels(library, unknownLabel);
  const meshModels = selectableMeshModels(library);
  const [imageModelId, setImageModelId] = useState("sd15");
  const [meshModelId, setMeshModelId] = useState("triposr");

  useEffect(() => {
    setImageModelId((current) =>
      preferredModelId(current, selectableModels(library, unknownLabel)),
    );
    setMeshModelId((current) => preferredModelId(current, selectableMeshModels(library)));
  }, [library, unknownLabel]);

  if (outputMode === "3d") {
    return {
      models: meshModels,
      modelId: meshModelId,
      onModelChange: setMeshModelId,
      imageModelId,
      meshModelId,
    };
  }
  return {
    models: imageModels,
    modelId: imageModelId,
    onModelChange: setImageModelId,
    imageModelId,
    meshModelId,
  };
}
