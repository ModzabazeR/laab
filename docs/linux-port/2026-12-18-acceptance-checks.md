# Laab on Linux — owner acceptance checks

These checks need a person at the screen or a LINE account. Agents did not run them. Do them in order. Use `LAAB_DATA_DIR=$HOME/.cache/laab-dev` until the real-account step of Task 14.

## Task 3

- [ ] **Step 6: Manual check.** `LAAB_DATA_DIR=$HOME/.cache/laab-dev mise exec -- pnpm tauri dev`.
  - First run: the window opens and `secret-tool search service tech.softnetics.laab` shows one item.
  - Quit. `secret-tool clear service tech.softnetics.laab account database-key`. Run again → the "ไม่พบกุญแจฐานข้อมูล" dialog. Pick `ออก` → the app exits and `laab.sqlite` is unchanged. Run again, pick `เริ่มใหม่` → one dialog only, the app opens, and `laab.sqlite.unreadable-*` exists.

### Task 3 — added by controller after review
- Review Focus 1 (locked keyring): lock the login collection (e.g. `secret-tool lock --collection=login` or Seahorse), start the dev app → the keyring unlock prompt shows. Refuse it → the error alert mentions "locked", the app stops, and `secret-tool search service tech.softnetics.laab` shows no new item.
- WARNING: the keyring item `tech.softnetics.laab/database-key` is shared by dev runs and the real data folder (`LAAB_DATA_DIR` does not change it). Run the `secret-tool clear` step ONLY while `~/.local/share/Laab/laab.sqlite` does not exist, i.e. before the real-account step of Task 14.

## Task 4

- [ ] **Step 3: Manual check.** Start the dev app. Run the built binary again (`target/debug/laab`) → no second window; the first one gets focus; `pgrep -c laab` stays 1.

## Task 5
- [ ] **Step 5: Manual check.** With no config file on Hyprland: the main, chat, viewer and DevTools windows have no title bar, and no empty bands at the top of the rail or lists. With `decorations = "on"`: each has a GTK title bar; the image viewer's is dark.

## Task 6
- [ ] **Step 5: Manual check (Review Focus 3).** Run `notify-send --print-id -A default=x test` to see if Noctalia lists actions. Then, logged in to a test account in the dev app, receive a message in a chat you do not have open → a notification shows with the chat name. Click it → Laab focuses and opens that chat. `dbus-monitor "interface='com.canonical.Unity.LauncherEntry'"` shows an `Update` with the unread count.

## Task 9
- [ ] In the dev app, use the scan button "จับภาพหน้าจอ" over a QR shown on screen → Laab reads it. Press Escape instead → nothing happens, no error.

## Task 10
Open a LIFF app from a chat (any official account's menu). The window has the header bar in every `decorations` mode. Back is disabled at first, enabled after a navigation; back and forward work; reload works; pin keeps the window on top. With MCP on, the LIFF screenshot tool returns a PNG.
(Also watch the terminal for a GTK warning "gtk_window_set_titlebar() called on a realized window"; see task-10-report.md.)

## Task 11
- [ ] **Step 5: Manual check.** Quit Laab; turn MCP on beforehand. Run `~/.local/bin/laab mcp` (after Task 14) or `target/debug/laab mcp` → Laab starts and the bridge connects.

## Task 12
- Manual check. Temporarily set `version` in `tauri.conf.json` to `0.0.1`, build a release (`mise exec -- pnpm tauri build --no-bundle`), run it → the upstream bar shows the latest upstream version; the menu item says the same. Put the version back. With `upstream_notice = false` → no bar.

## Task 13
- Task 13: check the upstream note under the password form shows on Linux.

## Task 14
- [ ] **Step 2 (window class).** `hyprctl clients` shows class `laab` for the window (fix `StartupWMClass` if the class differs). The launcher shows LAAB with its icon.
- [ ] **Step 3: Acceptance run (scratch data).** Start from the launcher with `LAAB_DATA_DIR` set. Check every spec feature once: F1 key, F2 notification + click, F3 count, F4 photo send (rotated JPEG and a HEIC), F5 video send, F7 QR from image, F8 LIFF screenshot, F9 LIFF buttons, F10 fold on a floating window, F11 title bar modes, F12 notice, F13 warning, F15 dialog, F16 second launch, F17 screen scan, F18 audio duration, F19 `laab mcp`, F20 LIFF language, F21 dark viewer title bar. Write any failure as a new task; do not mark this step done with a failure open.
- [ ] **Step 4: Real account.** The owner starts Laab without `LAAB_DATA_DIR` and signs in with the QR code. Check that the Windows PC stays signed in.

## Final review
- [ ] **(a) Notification lifetime.** Run `dbus-monitor "interface='org.freedesktop.Notifications',member='NotificationClosed'"`. Let a Laab notification expire in Noctalia and see whether NotificationClosed arrives. Receive about 20 messages and confirm `ls /proc/$(pgrep -x laab)/task | wc -l` does not grow per message.
- [ ] **(b) Focus on Hyprland.** After a notification click, and after a second launch, Laab really gets focus (Hyprland `misc:focus_on_activate` is off by default).
- [ ] **(c) Dev runs.** Quit the daily Laab before `pnpm tauri dev`. Both share the single-instance name and the keyring item.
- [ ] **(d) Screen scan.** Check whether xdg-desktop-portal-hyprland honors `interactive=true` for the scan, and that a full-screen shot still reads the QR.
- [ ] **(e) Cold-start link.** With Laab not running, `xdg-open 'laab://chat/<id>'` opens that chat. (Known risk: the window shows, but the `open-chat` event may arrive before the page listens; see final-fix-report.md, finding 5.)
