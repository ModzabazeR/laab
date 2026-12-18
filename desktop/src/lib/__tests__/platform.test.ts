import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const LINUX = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15";
const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15";
const ANDROID = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 Chrome/120.0 Mobile Safari/537.36";

let dataset: Record<string, string | undefined> = {};

async function load(userAgent: string) {
  vi.resetModules();
  vi.stubGlobal("navigator", { userAgent });
  vi.stubGlobal("document", { documentElement: { dataset } });
  return import("../../linux/platform");
}

describe("platform", () => {
  beforeEach(() => {
    dataset = {};
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("marks a Linux WebKitGTK page", async () => {
    const { isLinux } = await load(LINUX);
    expect(isLinux).toBe(true);
    expect(dataset.platform).toBe("linux");
  });

  it("leaves macOS alone", async () => {
    const { isLinux } = await load(MAC);
    expect(isLinux).toBe(false);
    expect(dataset.platform).toBeUndefined();
  });

  it("does not count Android as Linux", async () => {
    const { isLinux } = await load(ANDROID);
    expect(isLinux).toBe(false);
    expect(dataset.platform).toBeUndefined();
  });
});
