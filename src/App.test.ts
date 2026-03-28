import { flushPromises, mount } from "@vue/test-utils";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App.vue";

vi.mock("./services/tauri", () => ({
  loadSettings: vi.fn(async () => ({ defaultOutputDir: "D:/converted" })),
  saveDefaultOutputDir: vi.fn(async (path: string | null) => ({ defaultOutputDir: path })),
  pickFiles: vi.fn(async () => ["C:/media/one.mp3", "C:/media/two.wav"]),
  pickFolder: vi.fn(async () => "D:/task-output"),
  revealOutput: vi.fn(async () => undefined),
  runConversion: vi.fn(async () => ({
    total: 2,
    success: 2,
    failed: 0,
    skipped: 0,
    outputDirectories: ["D:/task-output"],
  })),
  listenForDragDrop: vi.fn(async () => () => {}),
  listenForFileStatus: vi.fn(async () => () => {}),
  listenForTaskSummary: vi.fn(async () => () => {}),
}));

describe("App", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("imports files and enables start after format and strategy are selected", async () => {
    const wrapper = mount(App);
    await flushPromises();

    await wrapper.get('[data-test="drop-zone"]').trigger("click");
    await flushPromises();

    expect(wrapper.text()).toContain("one.mp3");
    expect(wrapper.text()).toContain("two.wav");

    await wrapper.get('[data-test="format-select"]').setValue("flac");
    await wrapper.get('[data-test="strategy-select"]').setValue("defaultDirectory");

    expect(wrapper.get('[data-test="start-button"]').attributes("disabled")).toBeUndefined();
  });

  it("shows the task directory picker only for taskDirectory strategy", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await wrapper.get('[data-test="drop-zone"]').trigger("click");
    await flushPromises();

    expect(wrapper.text()).not.toContain("选择本次输出目录");

    await wrapper.get('[data-test="strategy-select"]').setValue("taskDirectory");

    expect(wrapper.text()).toContain("选择本次输出目录");
  });
});
