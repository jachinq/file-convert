import { describe, expect, it } from "vitest";
import type { AppSettings } from "../types/conversion";
import {
  addPathsToTask,
  canStartConversion,
  createEmptyTaskState,
} from "./useConverterTask";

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
});
