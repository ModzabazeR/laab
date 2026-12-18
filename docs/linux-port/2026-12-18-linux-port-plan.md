# Laab on Linux — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the fork's Laab a complete daily LINE client on Linux, with every macOS feature working.

**Architecture:** All Linux code lives in `desktop/src-tauri/src/linux/` (Rust) and `desktop/src/linux/` (frontend). Upstream files change only at hook points: the body of an existing `#[cfg(not(target_os = "macos"))]` stub, or one new `#[cfg(target_os = "linux")]` line. Linux-only Tauri config goes in `tauri.linux.conf.json`, which Tauri merges over `tauri.conf.json`.

**Tech Stack:** Rust 2024, Tauri 2, GTK 3 / WebKitGTK 4.1, zbus 5, React 19 + Vite + Vitest, mise.

**Spec:** `docs/linux-port/2026-12-18-linux-port-design.md` (approved). Read it before each task. Feature numbers below (F1…F21) are the spec's.

## Global Constraints

- Toolchain: `mise.toml` pins Node 24, pnpm 12, Rust stable. Run every command through it: `mise exec -- <cmd>`.
- Rust commands run in `desktop/src-tauri`. Frontend commands run in `desktop`.
- `rust-ini` stays at 0.21.1 in `Cargo.lock`. Never run a bare `cargo update`.
- New Rust dependencies go under `[target.'cfg(target_os = "linux")'.dependencies]`. Match versions already in `Cargo.lock`: `gtk 0.18`, `webkit2gtk 2.0`, `cairo-rs 0.18`, `zbus 5`, `image 0.25`, `rfd 0.16`.
- Upstream files: change only hook points. Do not move, rename or reformat upstream code.
- User-facing text is Thai, in the style of the existing screens. Exact strings are given in the tasks.
- No network traffic to analytics. Do not set `LAAB_POSTHOG_KEY`.
- Manual app runs use `LAAB_DATA_DIR=$HOME/.cache/laab-dev` until Task 14, step "real account".
- Baseline: `cargo test` passes 138 tests on Linux. Every task keeps all of them passing.
- Commits: conventional commits, one per task at least, ending with the line `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Keyring locked at app start** (for example, Laab autostarts before the login keyring unlocks): Laab must show the keyring's unlock prompt and wait. It must not treat "locked" as "missing". Test in Task 3.
2. **"Start new" followed by the wrong-key path:** after the owner picks Start new, `open_store` meets a database that the new key cannot open. The owner must not see a second dialog. Test in Task 3.
3. **Notification server without actions:** a notification must still show, and nothing may block. Test in Task 6 (capabilities check).
4. **`ffmpeg` or `ffprobe` missing:** sending a video or audio clip must still work, with no size or duration. Test in Task 8.
5. **Photos with EXIF rotation or transparency:** width and height are as shown, and transparent pixels become white in the thumbnail, as on macOS. Test in Task 7.

---

### Task 1: Baseline commit and Linux module skeleton

**Files:**
- Commit (already changed): `mise.toml`, `desktop/src-tauri/Cargo.lock`, `desktop/src-tauri/src/{window_chrome.rs,commands.rs,liff_devtools.rs,lib.rs}`
- Create: `desktop/src-tauri/src/linux/mod.rs`
- Create: `desktop/src-tauri/tauri.linux.conf.json`
- Modify: `desktop/src-tauri/src/lib.rs` (one line after `mod window_chrome;`)
- Modify: `desktop/src-tauri/Cargo.toml` (new Linux dependency table)

**Interfaces:**
- Produces: module `crate::linux` (Linux only). Later tasks add `pub mod <name>;` lines to `linux/mod.rs`.

- [ ] **Step 1: Commit the work already done**

```bash
git add mise.toml desktop/src-tauri/Cargo.lock desktop/src-tauri/src/window_chrome.rs desktop/src-tauri/src/commands.rs desktop/src-tauri/src/liff_devtools.rs desktop/src-tauri/src/lib.rs
git commit -m "build: compile on Linux (mise toolchain, rust-ini pin, overlay_title)"
```

- [ ] **Step 2: Add the module and the config overlay**
  - `lib.rs`: add `#[cfg(target_os = "linux")] mod linux;`.
  - `linux/mod.rs`: a doc comment that says what the folder is, and no modules yet.
  - `Cargo.toml`: add an empty `[target.'cfg(target_os = "linux")'.dependencies]` table.
  - `tauri.linux.conf.json`: `{ "bundle": { "targets": ["deb"] } }`, so a Linux build never tries to make a DMG. (Task 14 uses `--no-bundle`; this only stops errors from a plain `tauri build`.)

- [ ] **Step 3: Install frontend dependencies and check both builds**

Run: `mise exec -- pnpm install` (in `desktop`), then `mise exec -- pnpm build`, then `mise exec -- cargo test` (in `desktop/src-tauri`).
Expected: the frontend build succeeds; `test result: ok. 138 passed`.

- [ ] **Step 4: Commit**

```bash
git add desktop/src-tauri/src/lib.rs desktop/src-tauri/Cargo.toml desktop/src-tauri/src/linux desktop/src-tauri/tauri.linux.conf.json
git commit -m "build: add the Linux module and Linux Tauri config"
```

---

### Task 2: Linux config file (F11 settings)

**Files:**
- Create: `desktop/src-tauri/src/linux/config.rs`
- Modify: `desktop/src-tauri/src/linux/mod.rs`, `desktop/src-tauri/Cargo.toml` (add `toml = "0.9"` to the Linux table)

**Interfaces:**
- Produces:
  - `pub enum Decorations { Auto, On, Off }` (serde, lowercase).
  - `pub struct Config { pub decorations: Decorations, pub upstream_notice: bool }`, `Default` = `Auto`, `true`.
  - `pub fn parse(text: &str) -> Config` — never fails. Unknown or bad values log a warning and use the default for that key.
  - `pub fn get() -> &'static Config` — reads `$XDG_CONFIG_HOME/laab/config.toml` (else `~/.config/laab/config.toml`) once, with `OnceLock`. A missing file gives the default.
  - `pub fn decorations_on(mode: Decorations, desktop: &str) -> bool` — `On` → true, `Off` → false, `Auto` → false when `desktop` (the value of `XDG_CURRENT_DESKTOP`, compared case-insensitively, split on `:`) contains `hyprland`, `sway`, `niri` or `i3`; else true.
  - `pub fn decorations() -> bool` — `decorations_on(get().decorations, &env XDG_CURRENT_DESKTOP or "")`.

- [ ] **Step 1: Write the failing tests** in `config.rs` `#[cfg(test)] mod tests`:

```rust
#[test] fn empty_file_gives_defaults() { let c = parse(""); assert_eq!(c.decorations, Decorations::Auto); assert!(c.upstream_notice); }
#[test] fn reads_both_keys() { let c = parse("decorations = \"off\"\nupstream_notice = false"); assert_eq!(c.decorations, Decorations::Off); assert!(!c.upstream_notice); }
#[test] fn unknown_value_falls_back_to_auto() { assert_eq!(parse("decorations = \"maybe\"").decorations, Decorations::Auto); }
#[test] fn broken_toml_gives_defaults() { assert_eq!(parse("decorations = ").decorations, Decorations::Auto); }
#[test] fn auto_hides_on_tiling() { for d in ["Hyprland", "sway", "niri", "i3", "KDE:Hyprland"] { assert!(!decorations_on(Decorations::Auto, d), "{d}"); } }
#[test] fn auto_shows_elsewhere() { for d in ["KDE", "GNOME", "ubuntu:GNOME", ""] { assert!(decorations_on(Decorations::Auto, d), "{d}"); } }
#[test] fn on_and_off_ignore_desktop() { assert!(decorations_on(Decorations::On, "Hyprland")); assert!(!decorations_on(Decorations::Off, "KDE")); }
```

- [ ] **Step 2: Run and see them fail.** Run: `mise exec -- cargo test linux::config`. Expected: compile errors (items not defined).

- [ ] **Step 3: Implement** the items in the Interfaces block. Parse each key on its own (a `toml::Table`), so one bad key does not reset the other.

- [ ] **Step 4: Run.** `mise exec -- cargo test linux::config` → 7 passed.

- [ ] **Step 5: Commit** `feat(linux): read ~/.config/laab/config.toml`.

---

### Task 3: Startup dialogs and the database key (F15, F1)

**Files:**
- Create: `desktop/src-tauri/src/linux/dialog.rs`, `desktop/src-tauri/src/linux/keyring.rs`
- Modify: `desktop/src-tauri/src/lib.rs` — `alert()` (one `#[cfg(target_os = "linux")]` line) and `open_store()` (one line in the `Err(e) if store::is_wrong_key(&e)` arm, before the rename)
- Modify: `desktop/src-tauri/src/keychain.rs` — body of the `#[cfg(not(target_os = "macos"))] database_key` stub
- Modify: `Cargo.toml` — Linux table: `rfd = { version = "0.16", default-features = false, features = ["gtk3"] }`, `secret-service = { version = "5", features = ["rt-tokio-crypto-rust"] }`, `rand = "0.9"` (or `getrandom`)

**Interfaces:**
- Produces (`linux::dialog`):
  - `pub fn alert(message: &str, info: &str)` — modal error dialog, one OK button.
  - `pub fn ask_start_new(title: &str, body: &str) -> bool` — modal dialog, buttons `ออก` (default, returns false) and `เริ่มใหม่` (returns true).
- Produces (`linux::keyring`):
  - `pub enum Lookup { Found(String), Missing }`
  - `pub enum Decision { Use(String), MakeNew, Ask, Fail(String) }`
  - `pub fn decide(lookup: anyhow::Result<Lookup>, db_exists: bool) -> Decision` — pure.
  - `pub fn database_key() -> anyhow::Result<String>` — the whole flow.
  - `pub fn confirm_set_aside() -> anyhow::Result<()>` — wrong-key hook.

Rules for `decide`:

| lookup | db_exists | Decision |
|---|---|---|
| `Ok(Found(k))`, k is 64 hex chars | any | `Use(k)` |
| `Ok(Found(k))`, bad format | any | `Fail("the keyring item tech.softnetics.laab/database-key is not a database key")` |
| `Ok(Missing)` | false | `MakeNew` |
| `Ok(Missing)` | true | `Ask` |
| `Err(e)` | any | `Fail(e.to_string())` |

`database_key()`:
1. Look up the item with attributes `service = tech.softnetics.laab`, `account = database-key` in the default collection. If the collection is locked, call its unlock (this shows the keyring prompt) and wait. A refused unlock is an `Err`, never `Missing`.
2. `db_exists` = `paths::Paths::root_for(false)?.join("laab.sqlite").exists()`.
3. `MakeNew` → 32 random bytes, hex, store with label `Laab database key`, return. `Ask` → `ask_start_new("ไม่พบกุญแจฐานข้อมูล", "ไม่พบกุญแจของฐานข้อมูล LAAB ใน keyring จึงอ่านประวัติแชทเดิมไม่ได้\nถ้าเริ่มใหม่ ไฟล์เดิมจะถูกเก็บแยกไว้ ไม่ถูกลบ")`: true → set a static `STARTED_NEW` flag, then do as `MakeNew`; false → `bail!("ผู้ใช้เลือกออก")`. `Fail(m)` → `bail!(m)`.

`confirm_set_aside()`: if `STARTED_NEW` is set, return `Ok(())` with no dialog. Else `ask_start_new("กุญแจไม่ตรงกับฐานข้อมูล", "กุญแจใน keyring เปิดฐานข้อมูล LAAB นี้ไม่ได้\nถ้าเริ่มใหม่ ไฟล์เดิมจะถูกเก็บแยกไว้ ไม่ถูกลบ")`: true → `Ok`, false → `bail!("ผู้ใช้เลือกออก")`.

- [ ] **Step 1: Write the failing tests** for `decide` (one test per table row, plus):

```rust
#[test] fn locked_keyring_is_an_error_not_missing() {
    // Review Focus 1: an unlock refusal comes in as Err and must never make a key.
    assert!(matches!(decide(Err(anyhow::anyhow!("the keyring is locked")), true), Decision::Fail(m) if m.contains("locked")));
    assert!(matches!(decide(Err(anyhow::anyhow!("the keyring is locked")), false), Decision::Fail(_)));
}
#[test] fn start_new_skips_the_second_dialog() {
    // Review Focus 2.
    STARTED_NEW.store(true, Ordering::SeqCst);
    assert!(confirm_set_aside().is_ok());
    STARTED_NEW.store(false, Ordering::SeqCst);
}
```

- [ ] **Step 2: Run and see them fail.** `mise exec -- cargo test linux::keyring` → compile errors.

- [ ] **Step 3: Implement** `linux::dialog` with `rfd::MessageDialog` (`set_level(Error)`, `set_buttons(OkCancelCustom("ออก", "เริ่มใหม่"))` for `ask_start_new`), then `linux::keyring` per the rules above.

- [ ] **Step 4: Wire the hooks.**
  - `keychain.rs` stub body: `crate::linux::keyring::database_key()` (keep the `bail!` for other non-macOS targets behind `#[cfg(not(target_os = "linux"))]`).
  - `lib.rs::alert`: add `#[cfg(target_os = "linux")] crate::linux::dialog::alert(message, info);`.
  - `lib.rs::open_store`, wrong-key arm, first line: `#[cfg(target_os = "linux")] crate::linux::keyring::confirm_set_aside()?;`.

- [ ] **Step 5: Run.** `mise exec -- cargo test` → all pass (138 + new).

- [ ] **Step 6: Manual check.** `LAAB_DATA_DIR=$HOME/.cache/laab-dev mise exec -- pnpm tauri dev`.
  - First run: the window opens and `secret-tool search service tech.softnetics.laab` shows one item.
  - Quit. `secret-tool clear service tech.softnetics.laab account database-key`. Run again → the "ไม่พบกุญแจฐานข้อมูล" dialog. Pick `ออก` → the app exits and `laab.sqlite` is unchanged. Run again, pick `เริ่มใหม่` → one dialog only, the app opens, and `laab.sqlite.unreadable-*` exists.

- [ ] **Step 7: Commit** `feat(linux): keep the database key in Secret Service`.

---

### Task 4: One instance (F16)

**Files:**
- Modify: `desktop/src-tauri/Cargo.toml` — Linux table: `tauri-plugin-single-instance = { version = "2", features = ["deep-link"] }`
- Modify: `desktop/src-tauri/src/lib.rs` — one `#[cfg(target_os = "linux")]` statement before `.plugin(tauri_plugin_deep_link::init())`
- Create: `desktop/src-tauri/src/linux/instance.rs`

**Interfaces:**
- Produces: `pub fn plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R>` — the single-instance plugin. Its callback shows, unminimizes and focuses the `main` window. URLs reach the existing `on_open_url` handler through the plugin's `deep-link` feature.
- The single-instance plugin must be registered **first**, before every other plugin. Because the builder is a chain, write it as `let builder = tauri::Builder::default(); #[cfg(target_os = "linux")] let builder = builder.plugin(crate::linux::instance::plugin()); builder.plugin(tauri_plugin_deep_link::init())…`.

- [ ] **Step 1: Implement** `instance.rs` and the hook.
- [ ] **Step 2: Build.** `mise exec -- cargo check` → no errors.
- [ ] **Step 3: Manual check.** Start the dev app. Run the built binary again (`target/debug/laab`) → no second window; the first one gets focus; `pgrep -c laab` stays 1.
- [ ] **Step 4: Commit** `feat(linux): keep one instance and forward laab:// links`.

---

### Task 5: Window chrome (F11, F21)

**Files:**
- Modify: `desktop/src-tauri/src/window_chrome.rs` — the non-macOS `overlay_title` body
- Modify: `desktop/src-tauri/src/lib.rs` — one line in `setup`, after `notify::setup(...)`
- Modify: `desktop/src-tauri/src/commands.rs` — `open_viewer`: add `.overlay_title()` to the builder chain; add a `#[cfg(target_os = "linux")]` call next to the macOS `dark_title_bar(&w)` call
- Create: `desktop/src-tauri/src/linux/chrome.rs`
- Create: `desktop/src/linux/platform.ts`, `desktop/src/linux/linux.css`
- Modify: `desktop/src/main.tsx` — one import line

**Interfaces:**
- Consumes: `linux::config::decorations() -> bool` (Task 2).
- Produces:
  - `linux::chrome::main_window(w: &tauri::WebviewWindow)` — `w.set_decorations(decorations())`.
  - `linux::chrome::dark_title_bar(w: &tauri::WebviewWindow)` — does nothing when `decorations()` is false. Else, on the main thread: if `gtk_window().titlebar()` is `None`, set a plain `gtk::HeaderBar` (`show_close_button(true)`, the window title). Add a `gtk::CssProvider` to that header bar's style context only, with `headerbar { background: #1c1c1e; color: #ffffff; border: none; box-shadow: none; }`. Do not use `set_theme` or `gtk-application-prefer-dark-theme`: both change every window.
  - `overlay_title()` on Linux: `self.decorations(crate::linux::config::decorations())`.
  - Frontend: `src/linux/platform.ts` exports `export const isLinux: boolean` (from `navigator.userAgent` containing `Linux` and not `Android`) and, as a side effect, sets `document.documentElement.dataset.platform = "linux"` when true, and imports `./linux.css`.
  - `linux.css`: scoped to `html[data-platform="linux"]`. Hide empty title-bar spacers: `div[data-tauri-drag-region]:empty { display: none }`. Reduce the top padding kept for the traffic lights: `[data-rail]` (`pt-[44px]` → 12px), and the list headers in `ListPages.tsx` (`pt-[34px]`, `pt-[38px]` → 12px). Target them with attribute or class selectors; do not edit the components.

- [ ] **Step 1: Write the failing frontend test** `desktop/src/lib/__tests__/platform.test.ts`: with `navigator.userAgent` stubbed to a WebKitGTK Linux string, importing `../../linux/platform` gives `isLinux === true` and sets `data-platform="linux"`; with a macOS Safari string, `false` and no attribute.
- [ ] **Step 2: Run and see it fail.** `mise exec -- pnpm test platform` → fails (module missing).
- [ ] **Step 3: Implement** the items in the Interfaces block and the hooks.
- [ ] **Step 4: Run.** `mise exec -- pnpm test` → all pass. `mise exec -- cargo check` → no errors.
- [ ] **Step 5: Manual check.** With no config file on Hyprland: the main, chat, viewer and DevTools windows have no title bar, and no empty bands at the top of the rail or lists. With `decorations = "on"`: each has a GTK title bar; the image viewer's is dark.
- [ ] **Step 6: Commit** `feat(linux): title bar setting and no macOS button space`.

---

### Task 6: Notifications and the unread count (F2, F3)

**Files:**
- Create: `desktop/src-tauri/src/linux/notify.rs`
- Modify: `desktop/src-tauri/src/notify.rs` — body of the non-macOS `post` stub; the `#[cfg(not(target_os = "macos"))]` line in `update_badge`
- Modify: `Cargo.toml` — Linux table: `notify-rust = { version = "4", default-features = false, features = ["d"] }`, `zbus = "5"`

**Interfaces:**
- Produces:
  - `pub fn post(app: tauri::AppHandle, title: String, subtitle: Option<String>, text: String, chat_id: String)` — same signature as the stub.
  - `pub fn body(subtitle: Option<&str>, text: &str) -> String` — pure: `"{subtitle}\n{text}"` when subtitle is some and not empty, else `text`.
  - `pub fn badge(count: Option<String>)` — sends `com.canonical.Unity.LauncherEntry.Update` on path `/com/canonical/unity/launcherentry/laab`, args `("application://laab.desktop", {"count": i64, "count-visible": bool})`. `"99+"` sends count 99 (the label is display only). `None` sends `count-visible = false`.
  - `pub fn launcher_props(count: Option<&str>) -> (i64, bool)` — pure helper for the above.

`post` details: app name `Laab`, icon `laab`, sound hint `message-new-instant`. Ask the server's capabilities once (`notify_rust::get_capabilities`); add action `default` / `เปิด` only when `actions` is listed. On a background thread, `wait_for_action`; on `default`, show and focus `main` and emit `open-chat` with `{ "chatId": chat_id }` (same as macOS). Never block the caller.

- [ ] **Step 1: Write the failing tests** for `body` (`(Some("ก"), "ข") → "ก\nข"`, `(Some(""), "ข") → "ข"`, `(None, "ข") → "ข"`) and `launcher_props` (`None → (0,false)`, `Some("3") → (3,true)`, `Some("99+") → (99,true)`).
- [ ] **Step 2: Run and see them fail.** `mise exec -- cargo test linux::notify`.
- [ ] **Step 3: Implement** and wire both hooks (`update_badge`: replace `let _ = (w, label);` on Linux with `crate::linux::notify::badge(label); let _ = w;`).
- [ ] **Step 4: Run.** `mise exec -- cargo test` → all pass.
- [ ] **Step 5: Manual check (Review Focus 3).** Run `notify-send --print-id -A default=x test` to see if Noctalia lists actions. Then, logged in to a test account in the dev app, receive a message in a chat you do not have open → a notification shows with the chat name. Click it → Laab focuses and opens that chat. `dbus-monitor "interface='com.canonical.Unity.LauncherEntry'"` shows an `Update` with the unread count.
- [ ] **Step 6: Commit** `feat(linux): message notifications and unread count`.

---

### Task 7: Photo probe and HEIC (F4, F6)

**Files:**
- Create: `desktop/src-tauri/src/linux/image_probe.rs`, `desktop/src-tauri/src/linux/heic.rs`
- Create: test fixtures in `desktop/src-tauri/tests/fixtures/linux/`: `rotated-6.jpg` (EXIF orientation 6, stored 40×20), `transparent.png` (20×20, fully transparent), `photo.heic` (small, any size; make it with `heif-enc`)
- Modify: `desktop/src-tauri/src/probe.rs` — body of the non-macOS `mac::image` stub; make `oriented`, `thumb_side`, `THUMB_PIXELS` `pub(crate)` if the Linux code needs them (visibility only)
- Modify: `desktop/src-tauri/src/media.rs` — body of the non-macOS `convert_heic` stub
- Modify: `Cargo.toml` — Linux table: `image = { version = "0.25", default-features = false, features = ["jpeg", "png", "gif", "webp", "bmp", "tiff"] }`, `libheif-rs = "2"`

**Interfaces:**
- Produces:
  - `linux::heic::decode(data: &[u8]) -> Option<image::DynamicImage>` — libheif, orientation already applied by libheif.
  - `linux::heic::to_jpeg(data: &[u8]) -> Option<Vec<u8>>` — `decode`, then JPEG quality 90.
  - `linux::image_probe::image(path: &Path) -> crate::probe::Probe` — width and height as shown, `preview` = JPEG at quality 80, longest side `thumb_side(w, h)`, flattened onto white. HEIC/HEIF files (by `media::sniff_mime` or extension) go through `heic::decode`. Other files: `image::ImageReader` with format guessing, `decoder.orientation()` then `apply_orientation`. Unreadable → `Probe::default()`.

- [ ] **Step 1: Write the failing tests** in `image_probe.rs`:

```rust
#[test] fn exif_rotation_swaps_size() { let p = image(fixture("rotated-6.jpg")); assert_eq!((p.width, p.height), (Some(20), Some(40))); }
#[test] fn transparent_becomes_white() { let p = image(fixture("transparent.png")); let px = image::load_from_memory(&p.preview.unwrap()).unwrap().to_rgb8().get_pixel(10, 10).0; assert!(px.iter().all(|c| *c > 245)); }
#[test] fn heic_has_size_and_preview() { let p = image(fixture("photo.heic")); assert!(p.width.is_some() && p.preview.is_some()); }
#[test] fn unreadable_gives_default() { assert_eq!(image(Path::new("/nonexistent")), Probe::default()); }
#[test] fn preview_stays_within_thumb_pixels() { /* a 2000×2000 generated PNG in a tempdir → preview w*h <= 250_000 */ }
```

and in `heic.rs`: `to_jpeg(fixture bytes)` starts with `[0xFF, 0xD8]`; `to_jpeg(b"not heic")` is `None`.

- [ ] **Step 2: Run and see them fail.** `mise exec -- cargo test linux::`.
- [ ] **Step 3: Implement**, then wire the two stubs.
- [ ] **Step 4: Run.** `mise exec -- cargo test` → all pass.
- [ ] **Step 5: Commit** `feat(linux): photo size, thumbnail and HEIC conversion`.

---

### Task 8: Video and audio with ffmpeg (F5, F18)

**Files:**
- Create: `desktop/src-tauri/src/linux/ffmpeg.rs`
- Modify: `desktop/src-tauri/src/probe.rs` — body of the non-macOS `mac::video` stub
- Modify: `desktop/src-tauri/src/commands.rs` — `audio_duration_ms`: one `#[cfg(target_os = "linux")] return crate::linux::ffmpeg::duration_ms(path).await;` as the first line

**Interfaces:**
- Produces:
  - `pub struct Info { pub width: Option<u32>, pub height: Option<u32>, pub duration_ms: Option<u64> }`
  - `pub fn parse_ffprobe(json: &str) -> Info` — pure. Uses the first video stream's `width`/`height`; swaps them when the rotation is ±90 or ±270 (from `side_data_list[].rotation` or `tags.rotate`); duration from `format.duration` (seconds string) via `probe::millis`.
  - `pub fn video(path: &Path) -> Probe` — run `ffprobe -v error -print_format json -show_format -show_streams <path>`; then `ffmpeg -v error -i <path> -frames:v 1 -vf "scale='if(gt(iw,ih),min(640,iw),-2)':'if(gt(iw,ih),-2,min(640,ih))'" -f image2pipe -vcodec mjpeg -` for the preview (640 = `PREVIEW_MAX`).
  - `pub async fn duration_ms(path: &Path) -> Option<u64>` — `ffprobe`, `parse_ffprobe(..).duration_ms`.
  - Missing tool: log one warning per run (`OnceLock`), return what is known. Never panic, never error.

- [ ] **Step 1: Write the failing tests** for `parse_ffprobe` with inline JSON: a 1920×1080 stream with `"duration": "12.3456"` → `(1920, 1080, 12346)`; the same with `side_data_list: [{"rotation": -90}]` → `(1080, 1920, …)`; with `tags: {"rotate": "270"}` → swapped; an audio-only file → width `None`, duration set; `"{}"` → all `None`. Plus (Review Focus 4): `video(path)` with `PATH` set to an empty temp dir returns a `Probe` without panic.
- [ ] **Step 2: Run and see them fail.** `mise exec -- cargo test linux::ffmpeg`.
- [ ] **Step 3: Implement** and wire both hooks.
- [ ] **Step 4: Run.** `mise exec -- cargo test` → all pass. If `ffmpeg` is installed, also run one ignored test that probes a generated clip (`ffmpeg -f lavfi -i testsrc=d=1:s=320x240 clip.mp4` in a tempdir) → width 320, duration ≈ 1000.
- [ ] **Step 5: Commit** `feat(linux): video and audio info with ffmpeg`.

---

### Task 9: QR codes and screen-region scan (F7, F17)

**Files:**
- Create: `desktop/src-tauri/src/linux/scan.rs`
- Create: fixture `desktop/src-tauri/tests/fixtures/linux/qr.png` (QR for `https://line.me/ti/p/test`, make with `qrencode`)
- Modify: `desktop/src-tauri/src/scan.rs` — body of the non-macOS `read_code` stub; `capture_region`: one `#[cfg(target_os = "linux")] return crate::linux::scan::capture_region().await;` as the first line
- Modify: `Cargo.toml` — Linux table: `rqrr = "0.10"`, `ashpd = { version = "0.12", default-features = false, features = ["tokio"] }` (screenshot portal)

**Interfaces:**
- Produces:
  - `pub fn read_code(path: &Path) -> Option<String>` — grayscale with `image`, `rqrr::PreparedImage`, first grid that decodes to non-empty text.
  - `pub async fn capture_region() -> Option<PathBuf>` — portal `Screenshot` with `interactive(true)`; its URI → path. On portal error or no portal: `slurp` → geometry, then `grim -g <geometry> <temp png>`. User cancel (portal cancel, or `slurp` exit code ≠ 0) → `None`. Temp file name: `laab-scan-<ms>.png` in `std::env::temp_dir()`, as macOS does.

- [ ] **Step 1: Write the failing tests:** `read_code(fixture("qr.png")) == Some("https://line.me/ti/p/test")`; `read_code(fixture("transparent.png")) == None`.
- [ ] **Step 2: Run and see them fail.** `mise exec -- cargo test linux::scan`.
- [ ] **Step 3: Implement** and wire both hooks.
- [ ] **Step 4: Run.** `mise exec -- cargo test` → all pass.
- [ ] **Step 5: Manual check.** In the dev app, use the scan button "จับภาพหน้าจอ" over a QR shown on screen → Laab reads it. Press Escape instead → nothing happens, no error.
- [ ] **Step 6: Commit** `feat(linux): read QR codes and capture a screen region`.

---

### Task 10: LIFF windows (F8, F9)

**Files:**
- Create: `desktop/src-tauri/src/linux/liff.rs`
- Modify: `desktop/src-tauri/src/liff_control.rs` — `screenshot`: in the `#[cfg(not(target_os = "macos"))]` block, `#[cfg(target_os = "linux")] return crate::linux::liff::screenshot(w).await;`
- Modify: `desktop/src-tauri/src/liff_titlebar.rs` — bodies of the non-macOS `add`, `refresh`, `forget` stubs
- Modify: `Cargo.toml` — Linux table: `gtk = "0.18"`, `webkit2gtk = { version = "2.0", features = ["v2_40"] }`, `cairo-rs = { version = "0.18", features = ["png"] }`

**Interfaces:**
- Consumes: `crate::liff_devtools::{navigate, Nav}` — `navigate(app: &AppHandle, label: &str, nav: Nav) -> tauri::Result<()>`.
- Produces:
  - `pub async fn screenshot(w: &WebviewWindow) -> Result<Vec<u8>, String>` — `with_webview`, `webkit2gtk::WebViewExt::snapshot(SnapshotRegion::Visible, SnapshotOptions::NONE, …)`, cairo surface → PNG bytes, through a oneshot channel with the same 10 s timeout and the same error text as macOS.
  - `pub fn add(window: &WebviewWindow)` — on the main thread, build a `gtk::HeaderBar` (`show_close_button(true)`, title = window title). Start: back, forward (`go-previous-symbolic`, `go-next-symbolic`). End: reload (`view-refresh-symbolic`), pin (`ToggleButton`, `view-pin-symbolic`). Set it with `gtk_window().set_titlebar(Some(&bar))`, then `show_all`. Keep `(back, forward)` per label in a `thread_local!` map (GTK objects are main-thread only).
  - `pub fn refresh(window: &WebviewWindow)` — `with_webview`, read `can_go_back()` / `can_go_forward()`, set the two buttons' sensitivity.
  - `pub fn forget(app: &AppHandle, label: &str)` — remove the label from the map on the main thread.
  - Back/forward/reload call `navigate` with `Nav::Back`/`Forward`/`Reload`. Pin toggles `set_always_on_top`. These match the macOS buttons.

- [ ] **Step 1: Implement** (GTK UI has no unit test seam; the checks are manual).
- [ ] **Step 2: Build.** `mise exec -- cargo check` → no errors; `cargo test` → all pass.
- [ ] **Step 3: Manual check.** Open a LIFF app from a chat (any official account's menu). The window has the header bar in every `decorations` mode. Back is disabled at first, enabled after a navigation; back and forward work; reload works; pin keeps the window on top. With MCP on, the LIFF screenshot tool returns a PNG.
- [ ] **Step 4: Commit** `feat(linux): LIFF window buttons and screenshots`.

---

### Task 11: LIFF language and the MCP bridge (F20, F19)

**Files:**
- Create: `desktop/src-tauri/src/linux/locale.rs`, `desktop/src-tauri/src/linux/launch.rs`
- Modify: `desktop/src-tauri/src/liff.rs` — `mac_locale`: first line `#[cfg(target_os = "linux")] return crate::linux::locale::system_locale();`
- Modify: `desktop/src-tauri/src/mcp_bridge.rs` — `connect`: replace the `launched` value on Linux with `crate::linux::launch::start_app()` (one `#[cfg]` pair)

**Interfaces:**
- Produces:
  - `pub fn locale_from(vars: [Option<&str>; 3]) -> Option<String>` — pure: first non-empty of `LC_ALL`, `LC_MESSAGES`, `LANG`; skip `C` and `POSIX`; strip `.encoding` and `@modifier`; pass the rest to `crate::liff::normalize_locale` (make it `pub(crate)` if needed).
  - `pub fn system_locale() -> Option<String>` — reads the three variables once (`OnceLock`).
  - `pub fn start_app() -> bool` — spawn, detached (`setsid`-style: new process group, null stdio), the first of: `$HOME/.local/bin/laab`, then the bridge's own `current_exe()` without the `mcp` argument. True when the spawn succeeds. The existing wait loop then waits for the socket.

- [ ] **Step 1: Write the failing tests:** `locale_from([None, None, Some("th_TH.UTF-8")]) == Some("th_TH")`; `[Some("en_US.UTF-8@euro"), …] → Some("en_US")`; `[Some("C"), None, Some("ja_JP.UTF-8")] → Some("ja_JP")`; `[None, None, None] → None`.
- [ ] **Step 2: Run and see them fail.** `mise exec -- cargo test linux::locale`.
- [ ] **Step 3: Implement** and wire both hooks.
- [ ] **Step 4: Run.** `mise exec -- cargo test` → all pass.
- [ ] **Step 5: Manual check.** Quit Laab; turn MCP on beforehand. Run `~/.local/bin/laab mcp` (after Task 14) or `target/debug/laab mcp` → Laab starts and the bridge connects.
- [ ] **Step 6: Commit** `feat(linux): system locale for LIFF and start Laab from the MCP bridge`.

---

### Task 12: Upstream update notice (F12)

**Files:**
- Create: `desktop/src-tauri/src/upstream.rs` (cross-platform file; the command must exist for `generate_handler!`)
- Modify: `desktop/src-tauri/src/lib.rs` — `mod upstream;` and `upstream::upstream_release` in `generate_handler!`
- Create: `desktop/src/linux/upstream.ts`, `desktop/src/linux/UpstreamBar.tsx`
- Modify: `desktop/src/lib/updater.ts` — first line of `checkOnce`: `if (isLinux) return checkUpstream();`; first line of `checkNow` (after the DEV line): `if (isLinux) return checkUpstreamNow(say);`
- Modify: `desktop/src/components/UpdateBar.tsx` — first line of `UpdateBar`: `if (isLinux) return <UpstreamBar />;`

**Interfaces:**
- Produces (Rust):
  - `pub fn is_newer(tag: &str, current: &str) -> bool` — pure. Strip a leading `v`. Compare dot-separated numeric parts; a missing part is 0; any non-numeric part → false.
  - `#[tauri::command] pub async fn upstream_release() -> Result<Option<String>, String>` — on non-Linux, `Ok(None)`. On Linux: if `!linux::config::get().upstream_notice` → `Ok(None)`. GET `https://api.github.com/repos/softnetics/laab/releases/latest` with `User-Agent: laab-fork` (no user data) and a 10 s timeout; read `tag_name`; return `Some(tag without "v")` when `is_newer(tag, env!("CARGO_PKG_VERSION"))`. Network errors → `Err(text)`.
- Produces (TS):
  - `upstream.ts`: `checkUpstream(): Promise<void>` (invokes the command, puts a newer version in a store, errors ignored), `checkUpstreamNow(say)`, `useUpstreamVersion(): string | null`.
  - `UpstreamBar`: same look as `UpdateBar`. Text: `LAAB ${v} ออกแล้วที่ upstream — merge เข้า fork ของคุณ`. Button `ดูรีลีส` opens `https://github.com/softnetics/laab/releases/tag/v${v}` with the opener plugin. No restart button.
  - `checkUpstreamNow(say)`: `say("กำลังตรวจหาอัปเดต…")`; newer → `say(\`LAAB ${v} ออกแล้วที่ upstream\`)`; none → the existing text `LAAB ${current} เป็นเวอร์ชันล่าสุดแล้ว`; error → `ตรวจหาอัปเดตไม่ได้: ${message}`.
  - The Tauri updater's `check()`, `download()` and `install()` are never called on Linux.

- [ ] **Step 1: Write the failing tests.** Rust: `is_newer("v0.5.5","0.5.4")`, `is_newer("0.6","0.5.9")`, `!is_newer("v0.5.4","0.5.4")`, `!is_newer("v0.5.3","0.5.4")`, `!is_newer("nightly","0.5.4")`, `is_newer("v1.0.0","0.99.99")`. Vitest `src/lib/__tests__/upstream.test.ts`: with `invoke` mocked to return `"0.5.5"`, `checkUpstream()` sets `useUpstreamVersion` to `"0.5.5"`; mocked to reject, the store stays `null` and nothing throws.
- [ ] **Step 2: Run and see them fail.** `mise exec -- cargo test upstream` and `mise exec -- pnpm test upstream`.
- [ ] **Step 3: Implement** and wire the hooks.
- [ ] **Step 4: Run.** Both test suites pass.
- [ ] **Step 5: Manual check.** Temporarily set `version` in `tauri.conf.json` to `0.0.1`, build a release (`mise exec -- pnpm tauri build --no-bundle`), run it → the upstream bar shows the latest upstream version; the menu item says the same. Put the version back. With `upstream_notice = false` → no bar.
- [ ] **Step 6: Commit** `feat(linux): tell me when upstream has a new release`.

---

### Task 13: Login warning (F13)

**Files:**
- Create: `desktop/src/linux/PasswordWarning.tsx`
- Modify: `desktop/src/components/LoginView.tsx` — one line inside `PasswordLogin`'s form, under the password field: `{isLinux && <PasswordWarning />}`

**Interfaces:**
- Consumes: `isLinux` from `src/linux/platform.ts` (Task 5).
- Produces: `PasswordWarning` — one line of small secondary text: `การเข้าสู่ระบบด้วยรหัสผ่านจะทำให้ LINE บน Windows PC ออกจากระบบ ใช้ QR code ถ้าต้องการใช้ทั้งสองเครื่อง`.

- [ ] **Step 1: Implement.**
- [ ] **Step 2: Run.** `mise exec -- pnpm build` → succeeds; `mise exec -- pnpm test` → all pass.
- [ ] **Step 3: Manual check.** Sign-in screen → switch to password → the warning shows under the field. The QR screen has no warning.
- [ ] **Step 4: Commit** `feat(linux): warn that password login signs out LINE for Windows`.

---

### Task 14: Install task and acceptance

**Files:**
- Modify: `mise.toml` — add `[tasks.install]`
- Create: `scripts/linux/install.sh`, `scripts/linux/laab.desktop.in`

**Interfaces:**
- Produces: `mise run install` — runs `scripts/linux/install.sh`, which:
  1. Stops with a clear message if `pkg-config --exists libheif webkit2gtk-4.1` fails (build dependencies). Checks the runtime tools `ffmpeg`, `ffprobe`, `grim`, `slurp`; prints a warning per missing tool and continues.
  2. `cd desktop && pnpm install --frozen-lockfile && pnpm tauri build --no-bundle`.
  3. Installs `desktop/src-tauri/target/release/laab` to `~/.local/bin/laab`.
  4. Installs `icons/32x32.png`, `128x128.png`, `128x128@2x.png` (as 256) to `~/.local/share/icons/hicolor/<size>x<size>/apps/laab.png`.
  5. Writes `~/.local/share/applications/laab.desktop` from the template: `Name=LAAB`, `Exec=laab %u`, `Icon=laab`, `Type=Application`, `Categories=Network;InstantMessaging;`, `StartupWMClass=laab`, `MimeType=x-scheme-handler/laab;`.
  6. Runs `update-desktop-database ~/.local/share/applications` and `xdg-mime default laab.desktop x-scheme-handler/laab`.
  - The script is idempotent and never deletes user data.

- [ ] **Step 1: Implement**, then run `mise run install`.
- [ ] **Step 2: Check the install.** `~/.local/bin/laab` exists; the launcher shows LAAB with its icon; `xdg-mime query default x-scheme-handler/laab` prints `laab.desktop`; `hyprctl clients` shows class `laab` for the window (fix `StartupWMClass` if the class differs).
- [ ] **Step 3: Acceptance run (scratch data).** Start from the launcher with `LAAB_DATA_DIR` set. Check every spec feature once: F1 key, F2 notification + click, F3 count, F4 photo send (rotated JPEG and a HEIC), F5 video send, F7 QR from image, F8 LIFF screenshot, F9 LIFF buttons, F10 fold on a floating window, F11 title bar modes, F12 notice, F13 warning, F15 dialog, F16 second launch, F17 screen scan, F18 audio duration, F19 `laab mcp`, F20 LIFF language, F21 dark viewer title bar. Write any failure as a new task; do not mark this step done with a failure open.
- [ ] **Step 4: Real account.** The owner starts Laab without `LAAB_DATA_DIR` and signs in with the QR code. Check that the Windows PC stays signed in.
- [ ] **Step 5: Commit** `build(linux): mise run install`.
