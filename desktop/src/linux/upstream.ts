import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { createStore, useStore } from "@tanstack/react-store";

/** A newer upstream release (without the "v"), or null. */
export const upstreamStore = createStore<string | null>(null);

/** Asks the Rust side for a newer upstream release. Errors are ignored. */
export async function checkUpstream(): Promise<void> {
  try {
    const v = await invoke<string | null>("upstream_release");
    if (v) upstreamStore.setState(() => v);
  } catch {
    // offline or GitHub down: try again at the next check
  }
}

/** "Check for updates" in the menu on Linux. */
export async function checkUpstreamNow(say: (line: string) => void) {
  say("กำลังตรวจหาอัปเดต…");
  let v: string | null;
  try {
    v = await invoke<string | null>("upstream_release");
  } catch (e) {
    return say(`ตรวจหาอัปเดตไม่ได้: ${e instanceof Error ? e.message : String(e)}`);
  }
  if (v) {
    upstreamStore.setState(() => v);
    return say(`LAAB ${v} ออกแล้วที่ upstream`);
  }
  say(`LAAB ${await getVersion()} เป็นเวอร์ชันล่าสุดแล้ว`);
}

export const useUpstreamVersion = () => useStore(upstreamStore, (v) => v);
