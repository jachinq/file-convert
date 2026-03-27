import type { FileKind } from "../types/conversion";

export const FORMAT_OPTIONS: Record<FileKind, string[]> = {
  audio: ["mp3", "wav", "flac"],
  video: ["mp4", "mkv", "webm"],
  image: ["png", "jpg", "webp"],
};

export const EXTENSION_TO_KIND: Record<string, FileKind> = {
  mp3: "audio",
  wav: "audio",
  flac: "audio",
  aac: "audio",
  m4a: "audio",
  ogg: "audio",
  mp4: "video",
  mkv: "video",
  mov: "video",
  avi: "video",
  webm: "video",
  png: "image",
  jpg: "image",
  jpeg: "image",
  webp: "image",
  bmp: "image",
  gif: "image",
};
