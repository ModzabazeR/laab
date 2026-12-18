# Laab on Linux — design

Date: 2026-12-18. Branch: `linux-port` in the fork `ModzabazeR/laab`.

## Intent

Laab is a LINE client for macOS (Tauri 2, Rust, React). The owner of this
fork wants Laab as his **main LINE app every day** on Linux. His machine is
CachyOS with Hyprland on Wayland. He may move to KDE later.

The port is for this fork only. Upstream (`softnetics/laab`) does not need
to merge it. The owner merges upstream releases into the fork often, so
the Linux code must keep those merges easy.

## Goals

- **Feature parity.** Every feature that works on macOS also works on
  Linux. The table in "Feature plan" is the list. "Done" means every row
  works on the owner's machine.
- **Safe data.** The app never loses chat history because of a key problem
  that it could detect.
- **Easy upstream merges.** Linux code lives in its own files. Upstream
  files change by as few lines as possible.
- **Works on more than one desktop.** Hyprland today, KDE or GNOME later,
  with no code change.

## Non-goals

- An upstream pull request.
- Automatic updates. The app only tells the owner that upstream has a new
  version.
- Packages for other people (AppImage, Flatpak, AUR). A local install is
  enough.
- Windows support.

## Anti-goals

These make the port a failure, even if it compiles and runs:

- The app makes a new database key while an old database exists, and the
  owner did not choose it. Chat history is then unreadable.
- The default login logs out LINE on the owner's Windows PC with no
  warning.
- The updater downloads a softnetics macOS build, or replaces the fork's
  build.
- The app sends analytics or crash data. (Local builds have no
  `LAAB_POSTHOG_KEY`, so nothing is sent today. Keep it that way.)

## Constraints

- Toolchain from `mise.toml`: Node 24, pnpm 12, Rust stable. These are
  the CI versions.
- `rust-ini` stays at 0.21.1 in `Cargo.lock`. Version 0.21.2 and later add
  fields to `ParseOption`, and `tauri-plugin-deep-link` 2.6.2 does not
  compile with them on Linux. Remove the pin when a newer deep-link plugin
  fixes this.
- System packages (already installed): `webkit2gtk-4.1`, `gnome-keyring`,
  `libsecret`. New runtime dependencies: `ffmpeg` (with `ffprobe`) and
  `libheif`.
- Secret Service on the owner's machine: gnome-keyring, unlocked at login
  through PAM (`/etc/pam.d/greetd`).
- Notification server: Noctalia (`org.freedesktop.Notifications`).

## Work already done

- `mise.toml` with the CI toolchain.
- `rust-ini` pinned to 0.21.1.
- `src-tauri/src/window_chrome.rs`: trait `OverlayTitle` with
  `overlay_title()`. It sets the overlay title bar on macOS and does
  nothing elsewhere. The three `WebviewWindowBuilder` call sites in
  `commands.rs` and `liff_devtools.rs` use it.
- `cargo check` passes on Linux with 12 warnings. All warnings are about
  macOS-only code that Linux does not use.

## Approaches (code layout)

| Approach | Result |
|---|---|
| A. Linux code inline in each upstream file, next to the macOS block | Simple. Every upstream edit to those files touches the same lines, so merges conflict often. |
| **B. Linux code in `src-tauri/src/linux/`** (chosen) | Upstream never edits these files. Each upstream file changes by one call per feature, so most merges are clean. |
| C. A patch set applied again to each release | Too much work for one person. |

The owner chose **B** because he merges upstream often.

### Rules for approach B

- New Rust code goes in `src-tauri/src/linux/`, one file per feature
  (`linux/keyring.rs`, `linux/notify.rs`, `linux/probe.rs`, and so on).
  `lib.rs` declares `#[cfg(target_os = "linux")] mod linux;`.
- In an upstream file, change the body of the existing
  `#[cfg(not(target_os = "macos"))]` stub to call `crate::linux::…`. Do not
  move or rename upstream code.
- If no stub exists, add the smallest possible hook: one `#[cfg]` line and
  one call.
- Frontend changes follow the same rule. New code goes in
  `src/linux/` or in a new file. Upstream components change by one import
  or one class name.
- New Cargo dependencies go under
  `[target.'cfg(target_os = "linux")'.dependencies]`.
- `window_chrome.rs` stays where it is. It is shared by macOS and Linux.

## Feature plan

| # | Feature | macOS uses | Linux plan | Upstream hook |
|---|---|---|---|---|
| 1 | Database key | Keychain | Secret Service | `keychain::database_key` stub |
| 2 | Message notifications | `mac_notification_sys` | freedesktop notifications; a click opens the chat | `notify::post` stub |
| 3 | Unread count | Dock badge | Unity `LauncherEntry` D-Bus signal | `notify::update_badge` |
| 4 | Photo size and thumbnail | ImageIO | `image` crate, EXIF orientation | `probe::mac::image` stub |
| 5 | Video length and first frame | AVFoundation | `ffprobe` and `ffmpeg` | `probe::mac::video` stub |
| 6 | HEIC to JPEG | `sips` | libheif | `media::convert_heic` stub |
| 7 | QR code from an image | Vision | `rqrr` crate | `scan::read_code` stub |
| 8 | LIFF screenshots | WebKit snapshot | WebKitGTK snapshot | `liff_control::screenshot` |
| 9 | LIFF back, forward, pin, reload | buttons in the title bar | GTK header bar on LIFF windows | `liff_titlebar::{add, refresh, forget}` stubs |
| 10 | Fold slide | AppKit frame steps | already works: upstream's non-macOS `fold.rs` uses `set_size` steps | none (manual check only) |
| 11 | Window title bar | traffic lights | config setting `decorations` | main window setup, `window_chrome.rs` |
| 12 | Upstream updates | auto-install | notice only | `src/lib/updater.ts` |
| 13 | Login warning | — | warning under password login | `LoginView.tsx` |
| 14 | Install | DMG | `mise run install` | `mise.toml` |
| 15 | Startup error dialog | `NSAlert` in `lib.rs::alert` | native dialog (`rfd` or GTK) | `lib.rs::alert` |
| 16 | One instance | macOS keeps one app instance | `tauri-plugin-single-instance`, which forwards `laab://` links | `lib.rs` builder |
| 17 | Scan a screen region | `screencapture -i` | screenshot portal, then `grim` + `slurp` | `scan::capture_region` |
| 18 | Audio duration | `afinfo` | `ffprobe` | `commands::audio_duration_ms` |
| 19 | `laab mcp` starts the app | `open` and the `.app` path | start `~/.local/bin/laab` | `mcp_bridge.rs` |
| 20 | LIFF language | `defaults` (system locale) | `LC_ALL`, `LC_MESSAGES`, `LANG` | `liff::mac_locale` |
| 21 | Dark title bar on the image viewer | AppKit appearance | GTK `prefer-dark` on that window | `commands::dark_title_bar` |

### 1. Database key

Upstream stores 32 random bytes, hex-encoded, in the Keychain (service
`tech.softnetics.laab`, account `database-key`). `lib.rs::open_store`
opens the database with the key. If the key is wrong, it renames the
database to `*.unreadable-<ms>` and starts an empty one. Chats then sync
again from LINE, but local-only data is gone from view.

Linux behavior:

- Store the key in Secret Service, default collection, with attributes
  `service = tech.softnetics.laab` and `account = database-key`. Label:
  "Laab database key".
- Tell apart three results: **key found**, **no such item**, and
  **error** (service not reachable, collection locked and unlock refused,
  D-Bus error).
- **Key found:** check the format (64 hex characters), as macOS does.
- **No such item, and no database file:** this is the first start. Make a
  new key with a secure random source, store it, and return it.
- **No such item, but a database file exists:** do not make a key yet.
  This happens when the keyring changes, for example a move to KDE and
  KWallet. Show a modal dialog (feature 15) that says the key is missing
  and the history cannot be read. It has two buttons *(the owner chose
  this)*:
  - **Quit** (default): exit and change nothing. The owner can move the
    key with `secret-tool` and start again.
  - **Start new**: make and store a new key. Upstream's set-aside logic
    then renames the old file to `*.unreadable-<ms>` and starts empty.
- **Key found, but it does not open the database:** show the same dialog
  before upstream's set-aside logic runs. *(My call: same risk, same
  choice.)* This needs one hook in `lib.rs::open_store`.
- **Error:** return an error. Do not make a key. The app shows the error
  and stops. The error text names the cause, for example "Secret Service is
  not running" or "the keyring is locked".
- If the collection is locked, ask Secret Service to unlock it. That shows
  the keyring's own prompt. Wait for the result.
- The old service name `app.laab.mac` is macOS history. Linux does not
  read it.

### 2. Message notifications

`notify.rs` already decides when to notify (`should_notify`,
`should_notify_reaction`). Only `post()` is platform code.

- Send through `org.freedesktop.Notifications` with app name "Laab", the
  app icon, title, body (subtitle and text joined), and the default sound
  hint.
- Add a `default` action. When the server reports that action for the
  notification, show and focus the main window and emit `open-chat` with
  `{ chatId }`, as macOS does.
- Wait for the action on a background thread or task. Do not block the
  caller.
- If the server does not support actions, the notification still shows.

### 3. Unread count

- `update_badge` computes the label ("99+" above 99, none at 0). On Linux,
  send the `com.canonical.Unity.LauncherEntry.Update` signal with
  `count` and `count-visible`, and the app URI
  `application://laab.desktop`.
- KDE's task manager shows it. On Hyprland it shows only if the bar
  supports `LauncherEntry`. That is a known limit, not a defect.

### 4. Photo size and thumbnail

- Return the same `Probe` as macOS: `width`, `height` as shown (EXIF
  orientation applied, use the existing `oriented` helper), and a JPEG
  `preview`.
- Use the existing constants `THUMB_PIXELS`, `THUMB_QUALITY` and
  `thumb_side` so the sizes match macOS.
- HEIC and HEIF photos also get a size and a preview: decode them with
  libheif (feature 6), then use the same thumbnail path. *(My call: parity
  means iPhone photos must send with a thumbnail.)*
- `THUMB_QUALITY` is an `f64` (0.8) for ImageIO. Map it to the `image`
  crate's JPEG quality (80).
- If the file cannot be read, return `Probe::default()`, as macOS does.

### 5. Video length and first frame

- Use `ffprobe` for width, height (rotation applied) and `duration_ms`.
- Use `ffmpeg` for the first frame, scaled so the longest side is at most
  `PREVIEW_MAX`, encoded as JPEG.
- Find the tools on `PATH`. If they are missing, return what is known and
  log one warning. Do not fail the send.

### 6. HEIC to JPEG

- Convert with the `libheif-rs` crate (link to the system `libheif`).
  *(My call: a library call is faster and gives clear errors. `libheif`
  becomes a build and runtime dependency.)*
- Return `None` on failure, as macOS does.

### 7. QR code from an image

- Decode with `rqrr` after converting the image to grayscale with the
  `image` crate. Return the first non-empty payload.

### 8. LIFF screenshots

- Use `WebviewWindow::with_webview` to reach the WebKitGTK web view. Call
  the snapshot API for the visible region and encode PNG.
- Return the same bytes type as macOS.

### 9. LIFF window buttons

- On Linux, give each LIFF window a GTK `HeaderBar` as its title bar. It
  holds back and forward at the start and pin and reload at the end.
- The buttons call the same actions as on macOS: navigation through
  `liff_devtools::Nav`, pin through `set_always_on_top`, and reload.
- `refresh` enables or disables back and forward. `forget` drops the
  window's buttons.
- The LIFF header bar shows in every `decorations` mode. It is part of the
  window's controls, not a decoration.

### 10. Fold slide

- Upstream's `#[cfg(not(target_os = "macos"))]` versions of `start`,
  `set_width` and `finish` already use `set_size`, and the loop in
  `resize_window` runs on every platform. No new code. Check it by hand.
- When the compositor tiles the window, the size does not change. That is
  expected. On a floating window the slide works.

### 11. Window title bar setting

Config file: `$XDG_CONFIG_HOME/laab/config.toml`
(`~/.config/laab/config.toml`). Laab reads it once at start. Changes
apply on restart. A missing file or a missing key uses the defaults.

```toml
# auto: no title bar on tiling compositors, a title bar elsewhere.
# on:   always a title bar.
# off:  never a title bar.
decorations = "auto"

# Tell me when upstream has a newer release.
upstream_notice = true
```

- `auto` turns decorations off when `XDG_CURRENT_DESKTOP` contains
  `Hyprland`, `sway`, `niri` or `i3`, and on otherwise.
- Apply it to the main window, chat windows, aux windows, the image viewer
  (`open_viewer`), and the LIFF DevTools window.
- On Linux, remove the empty space that the UI keeps for the macOS window
  buttons, in every mode. The frontend learns the platform from Tauri's OS
  plugin or a command; the builder picks one.
- An unknown value logs a warning and uses `auto`.

### 12. Upstream update notice

- On Linux, do not call the Tauri updater's `check()` or `download()`.
- Instead, at the same times upstream checks (launch, every 30 minutes,
  focus after that long, and the manual "check for updates" item in
  `Rail.tsx` → `checkNow`), ask a new Rust command to read
  `https://api.github.com/repos/softnetics/laab/releases/latest`. The
  request goes through Rust (`reqwest`), because the CSP blocks a frontend
  `fetch` to GitHub. Compare the tag with the app version.
- If upstream is newer, show a notice in the existing `UpdateBar`: "Laab
  X.Y.Z is available upstream. Merge it into your fork." It has a link to
  the release page and no restart button.
- Show each version once per run. Skip the check when
  `upstream_notice = false`. Ignore network errors.

### 13. Login warning

- Keep both logins. QR login uses `AndroidSecondary` and does not affect
  other devices.
- Under the email and password login, add: "This logs out LINE on your
  Windows PC. Use the QR code to keep it signed in." Match the language of
  the existing screen text (Thai).

### 14. Install

`mise run install` does these steps:

1. Build the release binary (`pnpm tauri build --no-bundle`, or the
   equivalent).
2. Copy the binary to `~/.local/bin/laab`.
3. Copy the icons to `~/.local/share/icons/hicolor/<size>/apps/laab.png`.
4. Write `~/.local/share/applications/laab.desktop` with
   `Exec=laab %u`, `Icon=laab`, `StartupWMClass` matching the window, and
   `MimeType=x-scheme-handler/laab;`.
5. Run `update-desktop-database` and `xdg-mime default laab.desktop
   x-scheme-handler/laab`.

Set `bundle.targets` so that a Linux build does not try to make a DMG.

### 15. Startup error dialog

`lib.rs::alert()` shows `NSAlert` on macOS. On Linux it only logs, and no
window is open yet, so the owner sees nothing. On Linux, show a native
modal dialog with the same text (for example with `rfd`). The key errors
of feature 1 depend on this.

### 16. One instance

macOS keeps one instance of an app. Linux does not. A second launch or a
`laab://` link would start a second process on the same database, a second
LINE connection and a second MCP socket. Add
`tauri-plugin-single-instance` (Linux only, with its `deep-link` feature).
A second launch focuses the main window and passes its `laab://` URL to the
first instance. *(My call: two processes on one database is a data risk.)*

### 17. Scan a screen region

Use the `org.freedesktop.portal.Screenshot` portal with
`interactive = true`. If the portal is missing or fails, use
`slurp` to pick the region and `grim` to capture it. Decode the result with
feature 7. *(My call: the portal works on KDE and GNOME. `grim` and
`slurp` cover wlroots and Hyprland setups where the portal is not
interactive.)*

### 18 to 21. Small parity items

- **Audio duration:** `ffprobe`, same tool as feature 5.
- **`laab mcp` starts the app:** start `~/.local/bin/laab` (or the binary
  next to the bridge) detached, then wait for the socket as macOS does.
- **LIFF language:** read `LC_ALL`, then `LC_MESSAGES`, then `LANG`. Turn
  `th_TH.UTF-8` into `th_TH`. Keep upstream's fallback order.
- **Dark title bar:** on the image viewer window, set GTK's
  `gtk-application-prefer-dark-theme` for that window, or the header bar's
  dark style. It only matters when `decorations` is on.

## Verification

Each feature has a check the builder can run:

- Unit tests for pure logic: key format, config parsing and `auto`
  detection, version comparison, `ffprobe` output parsing, QR decode on a
  fixture image, image probe on fixture images with EXIF orientations.
- `cargo test` and the frontend build pass on Linux. `cargo check` with
  `--target aarch64-apple-darwin` is not required; CI on the fork is not
  required either.
- Manual checks on the owner's machine, with `LAAB_DATA_DIR` pointed at a
  scratch folder until the last step: start, QR login, receive a message
  with a notification, click it, send a photo and a video, read a QR image,
  open a LIFF app and use its buttons, fold, and see the update notice with
  a lowered version.
- Last: the owner logs in with his real account.

## Left to the builder

- Crate choices inside each feature (for example `secret-service` or
  `keyring` with Secret Service; `notify-rust` or `zbus` directly).
- Order of the work, after feature 1. Feature 1 must come first, because
  the app cannot start without it.
- How the frontend learns the platform and the `decorations` mode.
- Small UI wording, in the style of the existing Thai text.
