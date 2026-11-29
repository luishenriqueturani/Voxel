import { ChevronLeft, ChevronRight } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { MeshPaths } from "../../hooks/useGenerationRequest";
import type { ImageVersion } from "../../native/generation";
import { meshUrl } from "../../native/mesh";
import { Button } from "../ui/button";
import { ImageStage } from "./ImageStage";
import { MeshViewer } from "./MeshViewer";
import { MosaicPreview } from "./MosaicPreview";
import { WorkCard } from "./WorkCard";

type ImageViewerProps = {
  src: string | null;
  step: number;
  total: number;
  image?: number;
  images?: number;
  canSave: boolean;
  canRegenerate: boolean;
  canRemove?: boolean;
  removing?: boolean;
  transparent?: boolean;
  index?: number;
  count?: number;
  onPrevious?: () => void;
  onNext?: () => void;
  onSave: () => void;
  onCopy: () => void;
  onRegenerate: () => void;
  onEdit?: () => void;
  onRemoveBackground?: () => void;
  onSendTo3d?: () => void;
  meshFiles?: MeshPaths | null;
  canUndo?: boolean;
  onUndo?: () => void;
  mosaic?: boolean;
  onToggleMosaic?: () => void;
  generating?: boolean;
  versions?: ImageVersion[];
  versionIndex?: number;
  onSelectVersion?: (index: number) => void;
  viewOnly?: boolean;
  previousSrc?: string | null;
};

function Preparing() {
  const { t } = useTranslation();
  return (
    <p className="absolute bottom-3 left-3 z-10 max-w-sm rounded bg-black/70 px-3 py-2 text-sm text-white">
      {t("generation.preparing")}
    </p>
  );
}

function fileName(path: string): string {
  const parts = path.split(/[/\\]/);
  return parts[parts.length - 1] ?? path;
}

export function ImageViewer({
  src,
  step,
  total,
  image = 0,
  images = 0,
  canSave,
  canRegenerate,
  canRemove = false,
  removing = false,
  transparent = false,
  index = 0,
  count = 0,
  onPrevious,
  onNext,
  onSave,
  onCopy,
  onRegenerate,
  onEdit,
  onRemoveBackground,
  onSendTo3d,
  meshFiles = null,
  canUndo = false,
  onUndo,
  mosaic = false,
  onToggleMosaic,
  generating = false,
  versions = [],
  versionIndex = 0,
  onSelectVersion,
  viewOnly = false,
  previousSrc = null,
}: ImageViewerProps) {
  const { t } = useTranslation();
  const [percent, setPercent] = useState(100);
  const [showMesh, setShowMesh] = useState(true);
  const [wireframe, setWireframe] = useState(false);
  const [textured, setTextured] = useState(true);
  const [triangles, setTriangles] = useState<number | null>(null);
  const [meshGeneration, setMeshGeneration] = useState(meshFiles?.glb ?? "");
  const [shownSrc, setShownSrc] = useState(src);
  const [comparing, setComparing] = useState(() => previousSrc !== null || versionIndex > 0);

  if (src !== shownSrc) {
    setShownSrc(src);
    setComparing(versionIndex > 0 || previousSrc !== null);
  }

  const shownMesh = meshFiles?.optimizedGlb || meshFiles?.glb || "";
  if (meshGeneration !== shownMesh) {
    setMeshGeneration(shownMesh);
    setShowMesh(shownMesh !== "");
    setWireframe(false);
    setTextured(true);
    setTriangles(null);
  }
  const viewingMesh = meshFiles !== null && showMesh;
  const previousVersion = versionIndex > 0 ? versions[versionIndex - 1] : undefined;
  const otherSrc = previousVersion?.src ?? (previousSrc || null);
  const compareSrc = comparing && !generating ? otherSrc : null;
  const canCompare = Boolean(otherSrc);
  const meshAddress = viewingMesh ? meshUrl(shownMesh) : null;

  return (
    <div className="flex h-full w-full min-h-0 gap-4">
      <div
        className={`flex min-h-0 min-w-0 flex-1 ${src || viewingMesh ? "" : "items-center justify-center"}`}
      >
        {viewingMesh ? (
          <MeshViewer
            url={meshAddress}
            wireframe={wireframe}
            textured={textured}
            onTriangles={setTriangles}
          />
        ) : src && mosaic ? (
          <MosaicPreview src={src} />
        ) : src ? (
          <ImageStage
            src={src}
            alt={t("generation.preview")}
            transparent={transparent}
            compareSrc={compareSrc}
            onPercent={setPercent}
          >
            {generating ? (
              total > 0 ? (
                <WorkCard step={step} total={total} image={image} images={images} />
              ) : (
                <Preparing />
              )
            ) : null}
          </ImageStage>
        ) : (
          <div className="relative flex h-full min-h-0 w-full flex-col items-center justify-center gap-1 text-sm text-zinc-500">
            {generating && total > 0 ? (
              <WorkCard step={step} total={total} image={image} images={images} />
            ) : (
              <>
                {generating && images > 1 ? (
                  <p>{t("generation.image", { image, images })}</p>
                ) : null}
                <p>{generating ? t("generation.preparing") : t("main.empty")}</p>
              </>
            )}
          </div>
        )}
      </div>
      {src || viewingMesh ? (
        <aside className="flex w-52 shrink-0 flex-col gap-2 overflow-y-auto">
          {count > 1 ? (
            <div className="flex items-center justify-between gap-1">
              <Button
                variant="ghost"
                className="px-2"
                aria-label={t("viewer.previous")}
                disabled={index <= 0}
                onClick={onPrevious}
              >
                <ChevronLeft aria-hidden="true" size={16} />
              </Button>
              <span className="text-sm text-zinc-500">
                {t("viewer.position", { current: index + 1, total: count })}
              </span>
              <Button
                variant="ghost"
                className="px-2"
                aria-label={t("viewer.next")}
                disabled={index >= count - 1}
                onClick={onNext}
              >
                <ChevronRight aria-hidden="true" size={16} />
              </Button>
            </div>
          ) : null}
          {versions.length > 1 ? (
            <div className="flex flex-col gap-1">
              <span className="text-sm text-zinc-500">
                {t("viewer.version", { current: versionIndex + 1, total: versions.length })}
              </span>
              <div className="flex items-center justify-between gap-1">
                <Button
                  variant="ghost"
                  className="px-2"
                  aria-label={t("viewer.previousVersion")}
                  disabled={versionIndex <= 0}
                  onClick={() => onSelectVersion?.(versionIndex - 1)}
                >
                  <ChevronLeft aria-hidden="true" size={16} />
                </Button>
                <Button
                  variant="ghost"
                  className="px-2"
                  aria-label={t("viewer.nextVersion")}
                  disabled={versionIndex >= versions.length - 1}
                  onClick={() => onSelectVersion?.(versionIndex + 1)}
                >
                  <ChevronRight aria-hidden="true" size={16} />
                </Button>
              </div>
            </div>
          ) : null}
          {canCompare ? (
            <Button
              variant="ghost"
              className="w-full"
              aria-pressed={comparing}
              onClick={() => setComparing((current) => !current)}
            >
              {t("viewer.compare")}
            </Button>
          ) : null}
          {generating ? null : total > 0 ? (
            <p className="text-sm text-zinc-500">{t("generation.step", { step, total })}</p>
          ) : null}
          {viewingMesh ? (
            <>
              {triangles !== null ? (
                <p className="text-sm text-zinc-500">
                  {t("viewer.polygons", { count: triangles })}
                </p>
              ) : null}
              <Button
                variant="ghost"
                className="w-full"
                aria-pressed={wireframe}
                onClick={() => setWireframe((current) => !current)}
              >
                {t("viewer.wireframe")}
              </Button>
              <Button
                variant="ghost"
                className="w-full"
                aria-pressed={textured}
                onClick={() => setTextured((current) => !current)}
              >
                {t("viewer.texture")}
              </Button>
              <p className="text-sm text-zinc-500">{t("viewer.meshGesture")}</p>
            </>
          ) : (
            <>
              <span className="text-sm text-zinc-500">{t("viewer.zoom", { value: percent })}</span>
              <p className="text-sm text-zinc-500">{t("viewer.gesture")}</p>
            </>
          )}
          {meshFiles ? (
            <Button
              variant="ghost"
              className="w-full"
              onClick={() => setShowMesh((current) => !current)}
            >
              {viewingMesh ? t("viewer.showImage") : t("viewer.showMesh")}
            </Button>
          ) : null}
          {!viewOnly && onToggleMosaic ? (
            <Button
              variant="ghost"
              className="w-full"
              aria-pressed={mosaic}
              onClick={onToggleMosaic}
            >
              {t("viewer.mosaic")}
            </Button>
          ) : null}
          {!viewOnly && onUndo ? (
            <Button variant="ghost" className="w-full" disabled={!canUndo} onClick={onUndo}>
              {t("viewer.undo")}
            </Button>
          ) : null}
          {!viewOnly && onEdit && src && !generating && !viewingMesh ? (
            <Button variant="ghost" className="w-full" onClick={onEdit}>
              {t("viewer.edit")}
            </Button>
          ) : null}
          {viewOnly ? null : (
            <Button
              variant="ghost"
              className="w-full whitespace-normal"
              disabled={!canRemove || removing}
              onClick={onRemoveBackground}
            >
              {removing ? t("viewer.removing") : t("viewer.removeBackground")}
            </Button>
          )}
          {!viewOnly && onSendTo3d ? (
            <Button variant="ghost" className="w-full whitespace-normal" onClick={onSendTo3d}>
              {t("viewer.sendTo3d")}
            </Button>
          ) : null}
          {meshFiles ? (
            <>
              <p
                className="text-xs break-all text-zinc-500"
                title={`${meshFiles.glb}\n${meshFiles.obj}`}
              >
                {t("viewer.meshFiles", {
                  glb: fileName(meshFiles.glb),
                  obj: fileName(meshFiles.obj),
                })}
              </p>
              {meshFiles.references && meshFiles.references.length > 0 ? (
                <p className="text-xs break-all text-zinc-500">
                  {t("viewer.references", {
                    files: meshFiles.references.map(fileName).join(", "),
                  })}
                </p>
              ) : null}
              {meshFiles.optimizedGlb && meshFiles.optimizedObj && meshFiles.optimizedFbx ? (
                <p className="text-xs break-all text-zinc-500">
                  {t("viewer.optimizedFiles", {
                    glb: fileName(meshFiles.optimizedGlb),
                    obj: fileName(meshFiles.optimizedObj),
                    fbx: fileName(meshFiles.optimizedFbx),
                  })}
                </p>
              ) : null}
            </>
          ) : null}
          <Button variant="ghost" className="w-full" disabled={!canSave} onClick={onSave}>
            {t("viewer.save")}
          </Button>
          <Button variant="ghost" className="w-full" disabled={src === null} onClick={onCopy}>
            {t("viewer.copy")}
          </Button>
          {viewOnly ? null : (
            <Button
              variant="ghost"
              className="w-full whitespace-normal"
              disabled={!canRegenerate}
              onClick={onRegenerate}
            >
              {t("viewer.regenerate")}
            </Button>
          )}
        </aside>
      ) : null}
    </div>
  );
}
