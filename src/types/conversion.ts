export type FileKind = "audio" | "video" | "image";
export type FileStatus = "queued" | "running" | "success" | "failed" | "skipped";
export type OutputStrategy = "defaultDirectory" | "sourceDirectory" | "taskDirectory";

export interface ConversionItem {
  id: string;
  inputPath: string;
  fileName: string;
  extension: string;
  kind: FileKind;
  status: FileStatus;
  message: string | null;
  outputPath: string | null;
}

export interface AppSettings {
  defaultOutputDir: string | null;
}

export interface FileStatusEvent {
  id: string;
  status: FileStatus;
  message: string | null;
  outputPath: string | null;
  completed: number;
  total: number;
}

export interface ConversionSummary {
  total: number;
  success: number;
  failed: number;
  skipped: number;
  outputDirectories: string[];
}

export interface ConvertRequest {
  inputPaths: string[];
  targetFormat: string;
  outputStrategy: OutputStrategy;
  taskDirectory: string | null;
}

export interface ConversionTaskState {
  kind: FileKind | null;
  outputFormat: string;
  outputStrategy: OutputStrategy | null;
  taskDirectory: string | null;
  items: ConversionItem[];
  isRunning: boolean;
  summary: ConversionSummary | null;
  error: string | null;
  progressCompleted: number;
  progressTotal: number;
}
