import { describe, expect, it } from "vitest";
import type { AppSettings, ConversionSummary } from "../types/conversion";
import {
  addPathsToTask,
  applyFileStatus,
  applySummary,
  canStartConversion,
  createEmptyTaskState,
  detectFileKind,
} from "./useConverterTask";

describe("detectFileKind", () => {
  it("returns null for unknown extension", () => {
    expect(detectFileKind("C:/media/readme.txt")).toBeNull();
  });

  it("detects uppercase extensions", () => {
    expect(detectFileKind("C:/media/TRACK.MP3")).toBe("audio");
  });

  it("supports Windows backslash paths when replaceAll is unavailable", () => {
    const originalDescriptor = Object.getOwnPropertyDescriptor(
      String.prototype,
      "replaceAll",
    );
    Reflect.deleteProperty(String.prototype as unknown as Record<string, unknown>, "replaceAll");

    try {
      expect(detectFileKind("C:\\media\\TRACK.MP3")).toBe("audio");
    } finally {
      if (originalDescriptor) {
        Object.defineProperty(String.prototype, "replaceAll", originalDescriptor);
      }
    }
  });
});

describe("addPathsToTask", () => {
  it("keeps same-kind files and ignores duplicates", () => {
    const initial = createEmptyTaskState();
    const result = addPathsToTask(initial, [
      "C:/media/track.mp3",
      "C:/media/track.mp3",
      "C:/media/podcast.wav",
    ]);

    expect(result.state.kind).toBe("audio");
    expect(result.state.items).toHaveLength(2);
    expect(result.duplicates).toEqual(["C:/media/track.mp3"]);
    expect(result.unsupported).toEqual([]);
    expect(result.mixedKind).toBe(false);
  });

  it("clears previous progress when files are added to the task", () => {
    const initial = {
      ...createEmptyTaskState(),
      progressCompleted: 1,
      progressTotal: 2,
    };

    const result = addPathsToTask(initial, ["C:/media/track.mp3"]);

    expect(result.state).toMatchObject({
      progressCompleted: 0,
      progressTotal: 0,
    });
  });

  it("deduplicates Windows paths that differ only by case", () => {
    const initial = createEmptyTaskState();
    const result = addPathsToTask(initial, [
      "C:/Media/Track.mp3",
      "c:/media/track.mp3",
    ]);

    expect(result.state.kind).toBe("audio");
    expect(result.state.items).toHaveLength(1);
    expect(result.duplicates).toEqual(["c:/media/track.mp3"]);
    expect(result.unsupported).toEqual([]);
    expect(result.mixedKind).toBe(false);
  });

  it("rejects mixed file kinds", () => {
    const initial = createEmptyTaskState();
    const result = addPathsToTask(initial, [
      "C:/media/clip.mp4",
      "C:/media/poster.png",
    ]);

    expect(result.state.items).toHaveLength(0);
    expect(result.mixedKind).toBe(true);
  });
});

describe("applyFileStatus", () => {
  it("updates the targeted Windows item when event id differs only by case", () => {
    const initial = addPathsToTask(createEmptyTaskState(), [
      "C:/Media/Track.mp3",
      "C:/Media/Podcast.wav",
    ]).state;
    const target = initial.items[1];
    const untouched = initial.items[0];

    const next = applyFileStatus(initial, {
      id: "c:/media/podcast.wav",
      status: "success",
      message: "converted",
      outputPath: "D:/converted/podcast.wav",
      completed: 1,
      total: 2,
    });

    expect(next.items[1]).toMatchObject({
      id: target.id,
      status: "success",
      message: "converted",
      outputPath: "D:/converted/podcast.wav",
    });
    expect(next.items[0]).toEqual(untouched);
  });

  it("stores event progress in task state", () => {
    const initial = addPathsToTask(createEmptyTaskState(), [
      "C:/media/track.mp3",
      "C:/media/podcast.wav",
    ]).state;

    const next = applyFileStatus(initial, {
      id: initial.items[0].id,
      status: "running",
      message: null,
      outputPath: null,
      completed: 1,
      total: 2,
    });

    expect(next).toMatchObject({
      progressCompleted: 1,
      progressTotal: 2,
    });
  });
});

describe("applySummary", () => {
  it("writes summary and stops running state", () => {
    const summary: ConversionSummary = {
      total: 2,
      success: 1,
      failed: 1,
      skipped: 0,
      outputDirectories: ["D:/converted"],
    };
    const runningState = {
      ...addPathsToTask(createEmptyTaskState(), ["C:/media/track.mp3"]).state,
      isRunning: true,
      summary: null,
    };

    const next = applySummary(runningState, summary);

    expect(next.summary).toEqual(summary);
    expect(next.isRunning).toBe(false);
  });

  it("marks progress as complete when summary arrives", () => {
    const summary: ConversionSummary = {
      total: 3,
      success: 2,
      failed: 1,
      skipped: 0,
      outputDirectories: ["D:/converted"],
    };

    const next = applySummary(createEmptyTaskState(), summary);

    expect(next).toMatchObject({
      progressCompleted: 3,
      progressTotal: 3,
    });
  });
});

describe("canStartConversion", () => {
  it("returns false when outputStrategy is missing even if files and outputFormat exist", () => {
    const initial = createEmptyTaskState();
    const withFiles = addPathsToTask(initial, ["C:/media/track.mp3"]).state;
    const configuredSettings: AppSettings = { defaultOutputDir: "D:/converted" };

    expect(
      canStartConversion(
        {
          ...withFiles,
          outputFormat: "flac",
        },
        configuredSettings,
      ),
    ).toBe(false);
  });

  it("requires output format, output strategy and default directory when needed", () => {
    const initial = createEmptyTaskState();
    const withFiles = addPathsToTask(initial, ["C:/media/track.mp3"]).state;
    const emptySettings: AppSettings = { defaultOutputDir: null };
    const configuredSettings: AppSettings = { defaultOutputDir: "D:/converted" };

    expect(canStartConversion(withFiles, configuredSettings)).toBe(false);
    expect(
      canStartConversion(
        {
          ...withFiles,
          outputFormat: "flac",
          outputStrategy: "defaultDirectory",
        },
        emptySettings,
      ),
    ).toBe(false);
    expect(
      canStartConversion(
        {
          ...withFiles,
          outputFormat: "flac",
          outputStrategy: "defaultDirectory",
        },
        configuredSettings,
      ),
    ).toBe(true);
  });

  it("returns false when default output directory is only whitespace", () => {
    const withFiles = addPathsToTask(createEmptyTaskState(), ["C:/media/track.mp3"]).state;

    expect(
      canStartConversion(
        {
          ...withFiles,
          outputFormat: "flac",
          outputStrategy: "defaultDirectory",
        },
        { defaultOutputDir: "   " },
      ),
    ).toBe(false);
  });

  it("returns false when task directory is only whitespace", () => {
    const withFiles = addPathsToTask(createEmptyTaskState(), ["C:/media/track.mp3"]).state;

    expect(
      canStartConversion(
        {
          ...withFiles,
          outputFormat: "flac",
          outputStrategy: "taskDirectory",
          taskDirectory: "   ",
        },
        { defaultOutputDir: "D:/converted" },
      ),
    ).toBe(false);
  });
});
