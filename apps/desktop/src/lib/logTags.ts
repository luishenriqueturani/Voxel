export const LOG_TAGS = [
  "app",
  "incompatible-kernel",
  "out-of-memory",
  "native-crash",
  "network",
  "unknown",
] as const;

export type LogTag = (typeof LOG_TAGS)[number];

export function fileTags(file: { kind: string; tags?: string[] }): string[] {
  if (file.tags && file.tags.length > 0) {
    return file.tags;
  }
  return [file.kind === "error" ? "unknown" : "app"];
}

export function matchesTags(
  file: { kind: string; tags?: string[] },
  selected: readonly string[],
): boolean {
  if (selected.length === 0) {
    return true;
  }
  const tags = fileTags(file);
  return selected.some((tag) => tags.includes(tag));
}

export function countTag(files: readonly { kind: string; tags?: string[] }[], tag: string): number {
  return files.filter((file) => fileTags(file).includes(tag)).length;
}
