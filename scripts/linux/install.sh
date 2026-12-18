#!/usr/bin/env bash
# Build Laab in release mode and install it into ~/.local. Safe to run again.
# It never deletes user data (~/.local/share/Laab is not touched).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
bin_dir="$HOME/.local/bin"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
icons_src="$root/desktop/src-tauri/icons"

# 1. Build dependencies stop the script. Runtime tools only warn.
if ! pkg-config --exists libheif webkit2gtk-4.1; then
  echo "error: build dependencies missing. Install libheif and webkit2gtk-4.1 (with pkg-config files)." >&2
  exit 1
fi
for tool in ffmpeg ffprobe grim slurp; do
  command -v "$tool" >/dev/null 2>&1 || echo "warning: runtime tool '$tool' not found; related features will be limited" >&2
done

# 2. Build.
cd "$root/desktop"
mise exec -- pnpm install --frozen-lockfile
mise exec -- pnpm tauri build --no-bundle

# 3. Binary.
mkdir -p "$bin_dir"
install -m 755 "$root/desktop/src-tauri/target/release/laab" "$bin_dir/laab"

# 4. Icons.
install_icon() { # <source file> <size>
  local dir="$data_dir/icons/hicolor/${2}x${2}/apps"
  mkdir -p "$dir"
  install -m 644 "$icons_src/$1" "$dir/laab.png"
}
install_icon 32x32.png 32
install_icon 128x128.png 128
install_icon 128x128@2x.png 256

# 5. Launcher entry. Exec uses the absolute path, because graphical
# sessions may not have ~/.local/bin on PATH.
apps_dir="$data_dir/applications"
mkdir -p "$apps_dir"
sed "s|@BIN@|$bin_dir/laab|" "$root/scripts/linux/laab.desktop.in" \
  > "$apps_dir/laab.desktop"

# 6. Register.
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps_dir"
xdg-mime default laab.desktop x-scheme-handler/laab
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$data_dir/icons/hicolor" || true

echo "Installed Laab to $bin_dir/laab"
