import { EXTENSION_TO_KIND } from "../constants/formats";
import type {
  AppSettings,
  ConversionItem,
  ConversionSummary,
  ConversionTaskState,
  FileKind,
  FileStatusEvent,
} from "../types/conversion";

function normalisePath(inputPath: string): string {
  return inputPath.split("\\").join("/");
}

function pathKey(inputPath: string): string {
  const normalised = normalisePath(inputPath);
  return /^[a-zA-Z]:\//.test(normalised) || normalised.startsWith("//")
    ? normalised.toLowerCase()
    : normalised;
}

function fileNameFromPath(inputPath: string): string {
  const parts = normalisePath(inputPath).split("/");
  return parts[parts.length - 1] ?? inputPath;
}

function extensionFromPath(inputPath: string): string {
  const fileName = fileNameFromPath(inputPath);
  const lastDot = fileName.lastIndexOf(".");
  return lastDot === -1 ? "" : fileName.slice(lastDot + 1).toLowerCase();
}

export function detectFileKind(inputPath: string): FileKind | null {
  const extension = extensionFromPath(inputPath);
  return EXTENSION_TO_KIND[extension] ?? null;
}

function buildItem(inputPath: string, kind: FileKind): ConversionItem {
  return {
    id: normalisePath(inputPath),
    inputPath,
    fileName: fileNameFromPath(inputPath),
    extension: extensionFromPath(inputPath),
    kind,
    status: "queued",
    message: null,
    outputPath: null,
  };
}

export function createEmptyTaskState(): ConversionTaskState {
  return {
    kind: null,
    outputFormat: "",
    outputStrategy: 'sourceDirectory',
    taskDirectory: null,
    items: [],
    isRunning: false,
    summary: null,
    error: null,
    progressCompleted: 0,
    progressTotal: 0,
  };
}

export function addPathsToTask(
  state: ConversionTaskState,
  incomingPaths: string[],
): {
  state: ConversionTaskState;
  duplicates: string[];
  unsupported: string[];
  mixedKind: boolean;
} {
  const next: ConversionTaskState = {
    ...state,
    items: [...state.items],
    summary: null,
    error: null,
    progressCompleted: 0,
    progressTotal: 0,
  };

  const duplicates: string[] = [];
  const unsupported: string[] = [];
  const accepted: ConversionItem[] = [];
  const existingIds = new Set(next.items.map((item) => pathKey(item.inputPath)));
  let incomingKind: FileKind | null = null;

  for (const inputPath of incomingPaths) {
    const id = pathKey(inputPath);
    if (existingIds.has(id)) {
      duplicates.push(inputPath);
      continue;
    }

    const kind = detectFileKind(inputPath);
    if (!kind) {
      unsupported.push(inputPath);
      continue;
    }

    if (!incomingKind) {
      incomingKind = kind;
    } else if (incomingKind !== kind) {
      return { state, duplicates, unsupported, mixedKind: true };
    }

    if (state.kind && state.kind !== kind) {
      return { state, duplicates, unsupported, mixedKind: true };
    }

    accepted.push(buildItem(inputPath, kind));
    existingIds.add(id);
  }

  if (accepted.length > 0) {
    next.kind = next.kind ?? accepted[0].kind;
    next.items.push(...accepted);
  }

  return {
    state: next,
    duplicates,
    unsupported,
    mixedKind: false,
  };
}

export function canStartConversion(
  state: ConversionTaskState,
  settings: AppSettings,
): boolean {
  if (state.items.length === 0 || state.isRunning || !state.kind) {
    return false;
  }

  if (!state.outputFormat || !state.outputStrategy) {
    return false;
  }

  if (
    state.outputStrategy === "defaultDirectory" &&
    !settings.defaultOutputDir?.trim()
  ) {
    return false;
  }

  if (state.outputStrategy === "taskDirectory" && !state.taskDirectory?.trim()) {
    return false;
  }

  return true;
}

export function applyFileStatus(
  state: ConversionTaskState,
  event: FileStatusEvent,
): ConversionTaskState {
  const eventPathKey = pathKey(event.id);

  return {
    ...state,
    progressCompleted: event.completed,
    progressTotal: event.total,
    items: state.items.map((item) =>
      pathKey(item.id) === eventPathKey
        ? {
            ...item,
            status: event.status,
            message: event.message,
            outputPath: event.outputPath,
          }
        : item,
    ),
  };
}

export function applySummary(
  state: ConversionTaskState,
  summary: ConversionSummary,
): ConversionTaskState {
  return {
    ...state,
    isRunning: false,
    summary,
    progressCompleted: summary.total,
    progressTotal: summary.total,
  };
}
