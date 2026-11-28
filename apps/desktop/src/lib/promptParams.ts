export type OutputMode = "2d" | "3d";

export const ASPECTS = ["1:1", "4:3", "3:2", "16:9", "21:9", "3:4", "2:3", "9:16", "9:21"] as const;

export type AspectRatio = (typeof ASPECTS)[number];

const RATIOS: Record<AspectRatio, readonly [number, number]> = {
  "1:1": [1, 1],
  "4:3": [4, 3],
  "3:2": [3, 2],
  "16:9": [16, 9],
  "21:9": [21, 9],
  "3:4": [3, 4],
  "2:3": [2, 3],
  "9:16": [9, 16],
  "9:21": [9, 21],
};

const SIDE_MIN = 256;
const SIDE_MAX = 1024;
const SIDE_STEP = 64;

export function snapSide(value: number): number {
  const clamped = Math.min(SIDE_MAX, Math.max(SIDE_MIN, value));
  const rounded = Math.round(clamped / SIDE_STEP) * SIDE_STEP;
  return Math.min(SIDE_MAX, Math.max(SIDE_MIN, rounded));
}

export function frameSize(
  resolution: number,
  aspect: AspectRatio,
): { width: number; height: number } {
  const [widthRatio, heightRatio] = RATIOS[aspect];
  const longSide = Math.max(widthRatio, heightRatio);
  return {
    width: snapSide((resolution * widthRatio) / longSide),
    height: snapSide((resolution * heightRatio) / longSide),
  };
}

export type GenerationParams = {
  resolution: number;
  aspect: AspectRatio;
  width: number;
  height: number;
  steps: number;
  cfg: number;
  seed: string;
  count: number;
  optimizeMesh?: boolean;
  targetTriangles?: number;
  textureSize?: number;
};

export type PanelModel = {
  id: string;
  name: string;
};
