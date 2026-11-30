import type { Dispatch, MutableRefObject, SetStateAction } from "react";
import type { EditPayload } from "../lib/edit";
import { applyEditResult } from "../lib/imageVersions";
import { openLocalPath } from "../native/files";
import type { GalleryImage } from "../native/generation";
import { isCancelled } from "../native/generation";
import { upscaleImages } from "../native/upscale";
import type { Frame } from "./useGenerationRequest";

type RunOptions = {
  generatingRef: MutableRefObject<boolean>;
  edit: EditPayload;
  slideIndex: number;
  holdEdit: () => void;
  commitEdit: () => void;
  discardEdit: () => void;
  restoreEdit: () => void;
  setGenerating: (value: boolean) => void;
  setSlides: Dispatch<SetStateAction<GalleryImage[]>>;
  setSlideIndex: Dispatch<SetStateAction<number>>;
  setFrame: Dispatch<SetStateAction<Frame | null>>;
  reportFailure: (error: unknown) => void;
};

export async function runUpscale({
  generatingRef,
  edit,
  slideIndex,
  holdEdit,
  commitEdit,
  discardEdit,
  restoreEdit,
  setGenerating,
  setSlides,
  setSlideIndex,
  setFrame,
  reportFailure,
}: RunOptions): Promise<void> {
  const source = edit.upscaleFolder ?? edit.sourcePath;
  if (source === null || source === undefined) {
    return;
  }
  const folder = edit.upscaleFolder !== null && edit.upscaleFolder !== undefined;
  holdEdit();
  generatingRef.current = true;
  setGenerating(true);
  setFrame({ step: 0, total: 100, preview: null, image: 1, images: 1, phase: null });
  try {
    const result = await upscaleImages(
      source,
      edit.upscaleStyle ?? "photo",
      edit.upscaleScale ?? 4,
      (percent) => {
        setFrame({
          step: percent,
          total: 100,
          preview: null,
          image: 1,
          images: 1,
          phase: null,
        });
      },
      edit.upscaleDest ?? null,
    );
    if (result === null) {
      restoreEdit();
      return;
    }
    if (folder || result.folder) {
      discardEdit();
      await openLocalPath(result.path);
      return;
    }
    if (result.src === null) {
      restoreEdit();
      return;
    }
    commitEdit();
    const slide: GalleryImage = {
      src: result.src,
      path: result.path,
      seed: null,
      transparent: result.transparent,
    };
    setSlides((current) => applyEditResult(current, slideIndex, [slide]).slides);
    setSlideIndex(slideIndex);
  } catch (error: unknown) {
    restoreEdit();
    if (!isCancelled(error)) {
      reportFailure(error);
    }
  } finally {
    discardEdit();
    generatingRef.current = false;
    setGenerating(false);
    setFrame(null);
  }
}
