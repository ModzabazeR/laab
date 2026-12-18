import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "0.5.4" }));

async function load() {
  vi.resetModules();
  return import("../../linux/upstream");
}

describe("upstream", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("stores a newer version", async () => {
    invoke.mockResolvedValue("0.5.5");
    const m = await load();
    await m.checkUpstream();
    expect(m.upstreamStore.state).toBe("0.5.5");
  });

  it("ignores errors", async () => {
    invoke.mockImplementation(() => Promise.reject("offline"));
    const m = await load();
    await expect(m.checkUpstream()).resolves.toBeUndefined();
    expect(m.upstreamStore.state).toBeNull();
  });

  it("reports through say", async () => {
    invoke.mockResolvedValue(null);
    const m = await load();
    const say = vi.fn();
    await m.checkUpstreamNow(say);
    expect(say).toHaveBeenLastCalledWith("LAAB 0.5.4 เป็นเวอร์ชันล่าสุดแล้ว");
  });
});
