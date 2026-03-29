import { flushPromises, mount } from "@vue/test-utils";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App.vue";
import FileList from "./components/FileList.vue";
import * as tauri from "./services/tauri";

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

const loadSettingsMock = vi.mocked(tauri.loadSettings);
const saveDefaultOutputDirMock = vi.mocked(tauri.saveDefaultOutputDir);
const pickFilesMock = vi.mocked(tauri.pickFiles);
const pickFolderMock = vi.mocked(tauri.pickFolder);
const revealOutputMock = vi.mocked(tauri.revealOutput);
const runConversionMock = vi.mocked(tauri.runConversion);
const listenForDragDropMock = vi.mocked(tauri.listenForDragDrop);
const listenForFileStatusMock = vi.mocked(tauri.listenForFileStatus);
const listenForTaskSummaryMock = vi.mocked(tauri.listenForTaskSummary);

function createDeferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });

  return { promise, resolve, reject };
}

async function addAudioFiles(wrapper: ReturnType<typeof mount>) {
  await wrapper.get('[data-test="drop-zone"]').trigger("click");
  await flushPromises();
}

async function configureRunnableTask(wrapper: ReturnType<typeof mount>) {
  await addAudioFiles(wrapper);
  await wrapper.get('[data-test="format-select"]').setValue("flac");
  await wrapper.get('[data-test="strategy-select"]').setValue("defaultDirectory");
}

function getButtonByText(wrapper: ReturnType<typeof mount>, text: string) {
  const button = wrapper
    .findAll("button")
    .find((candidate) => candidate.text() === text);

  expect(button).toBeDefined();
  return button!;
}

describe("App", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    loadSettingsMock.mockResolvedValue({ defaultOutputDir: "D:/converted" });
    saveDefaultOutputDirMock.mockImplementation(async (path: string | null) => ({ defaultOutputDir: path }));
    pickFilesMock.mockResolvedValue(["C:/media/one.mp3", "C:/media/two.wav"]);
    pickFolderMock.mockResolvedValue("D:/task-output");
    revealOutputMock.mockResolvedValue(undefined);
    runConversionMock.mockResolvedValue({
      total: 2,
      success: 2,
      failed: 0,
      skipped: 0,
      outputDirectories: ["D:/task-output"],
    });
    listenForDragDropMock.mockResolvedValue(() => {});
    listenForFileStatusMock.mockResolvedValue(() => {});
    listenForTaskSummaryMock.mockResolvedValue(() => {});
  });

  it("imports files and enables start after format and strategy are selected", async () => {
    const wrapper = mount(App);
    await flushPromises();

    await addAudioFiles(wrapper);

    expect(wrapper.text()).toContain("one.mp3");
    expect(wrapper.text()).toContain("two.wav");

    await wrapper.get('[data-test="format-select"]').setValue("flac");
    await wrapper.get('[data-test="strategy-select"]').setValue("defaultDirectory");

    expect(wrapper.get('[data-test="start-button"]').attributes("disabled")).toBeUndefined();
  });

  it("shows the task directory picker only for taskDirectory strategy", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await addAudioFiles(wrapper);

    expect(wrapper.text()).not.toContain("选择本次输出目录");

    await wrapper.get('[data-test="strategy-select"]').setValue("taskDirectory");

    expect(wrapper.text()).toContain("选择本次输出目录");
  });

  it("stores null when the strategy select returns the placeholder value", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await addAudioFiles(wrapper);

    await wrapper.get('[data-test="strategy-select"]').setValue("taskDirectory");
    expect(wrapper.getComponent({ name: "TaskConfigPanel" }).props("outputStrategy")).toBe("taskDirectory");

    await wrapper.get('[data-test="strategy-select"]').setValue("");

    expect(wrapper.getComponent({ name: "TaskConfigPanel" }).props("outputStrategy")).toBeNull();
  });

  it("prevents removing files while conversion is running", async () => {
    const deferred = createDeferred<Awaited<ReturnType<typeof tauri.runConversion>>>();
    runConversionMock.mockReturnValueOnce(deferred.promise);

    const wrapper = mount(App);
    await flushPromises();
    await configureRunnableTask(wrapper);

    await wrapper.get('[data-test="start-button"]').trigger("click");
    await flushPromises();

    const fileList = wrapper.getComponent(FileList);
    const removeButton = fileList.find("button");
    const [firstItem] = fileList.props("items") as Array<{ id: string }>;

    expect(removeButton.attributes("disabled")).toBeDefined();

    fileList.vm.$emit("remove", firstItem.id);
    await flushPromises();

    expect(wrapper.text()).toContain("one.mp3");
    expect(wrapper.text()).toContain("two.wav");

    deferred.resolve({
      total: 2,
      success: 2,
      failed: 0,
      skipped: 0,
      outputDirectories: ["D:/task-output"],
    });
    await flushPromises();
  });

  it("shows progress immediately after conversion starts", async () => {
    const deferred = createDeferred<Awaited<ReturnType<typeof tauri.runConversion>>>();
    runConversionMock.mockReturnValueOnce(deferred.promise);

    const wrapper = mount(App);
    await flushPromises();
    await configureRunnableTask(wrapper);

    await wrapper.get('[data-test="start-button"]').trigger("click");
    await flushPromises();

    expect(wrapper.text()).toContain("已完成 0 / 2");

    deferred.resolve({
      total: 2,
      success: 2,
      failed: 0,
      skipped: 0,
      outputDirectories: ["D:/task-output"],
    });
    await flushPromises();
  });

  it("shows initialization errors and still registers later listeners", async () => {
    loadSettingsMock.mockRejectedValueOnce(new Error("load settings failed"));

    const wrapper = mount(App);
    await flushPromises();

    expect(wrapper.text()).toContain("load settings failed");
    expect(listenForDragDropMock).toHaveBeenCalledTimes(1);
    expect(listenForFileStatusMock).toHaveBeenCalledTimes(1);
    expect(listenForTaskSummaryMock).toHaveBeenCalledTimes(1);
  });

  it("continues listener registration when an earlier listener setup fails", async () => {
    listenForDragDropMock.mockRejectedValueOnce(new Error("drag listener failed"));

    const wrapper = mount(App);
    await flushPromises();

    expect(wrapper.text()).toContain("drag listener failed");
    expect(listenForFileStatusMock).toHaveBeenCalledTimes(1);
    expect(listenForTaskSummaryMock).toHaveBeenCalledTimes(1);
  });

  it("shows an error when saving the default directory fails", async () => {
    saveDefaultOutputDirMock.mockRejectedValueOnce(new Error("save default failed"));

    const wrapper = mount(App);
    await flushPromises();

    await getButtonByText(wrapper, "设置默认目录").trigger("click");
    await flushPromises();

    expect(wrapper.text()).toContain("save default failed");
  });

  it("shows an error when clearing the default directory fails", async () => {
    saveDefaultOutputDirMock.mockRejectedValueOnce(new Error("clear default failed"));

    const wrapper = mount(App);
    await flushPromises();

    await getButtonByText(wrapper, "清空默认目录").trigger("click");
    await flushPromises();

    expect(wrapper.text()).toContain("clear default failed");
  });

  it("shows an error when opening the first output directory fails", async () => {
    revealOutputMock.mockRejectedValueOnce(new Error("reveal failed"));

    const wrapper = mount(App);
    await flushPromises();
    await configureRunnableTask(wrapper);

    await wrapper.get('[data-test="start-button"]').trigger("click");
    await flushPromises();

    await getButtonByText(wrapper, "打开输出目录").trigger("click");
    await flushPromises();

    expect(wrapper.text()).toContain("reveal failed");
  });
});
