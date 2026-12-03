type ChoiceModel = {
  id: string;
  name: string;
  installed: boolean;
  kind: string;
  architecture: string | null;
};

export function selectableModels(
  library: readonly ChoiceModel[],
  unknownLabel: string,
): { id: string; name: string }[] {
  return library
    .filter(
      (model) =>
        model.installed &&
        model.kind !== "mesh" &&
        model.kind !== "background" &&
        model.kind !== "upscale" &&
        model.kind !== "lora",
    )
    .map((model) => ({
      id: model.id,
      name:
        model.kind === "unknown" || model.architecture === "unknown"
          ? `${model.name} · ${unknownLabel}`
          : model.name,
    }));
}

export function selectableMeshModels(
  library: readonly ChoiceModel[],
): { id: string; name: string }[] {
  return library
    .filter((model) => model.installed && model.kind === "mesh")
    .map((model) => ({ id: model.id, name: model.name }));
}

export function preferredModelId(current: string, models: readonly { id: string }[]): string {
  if (models.some((model) => model.id === current)) {
    return current;
  }
  return models[0]?.id ?? current;
}
