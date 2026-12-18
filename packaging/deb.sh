#!/bin/sh
set -eu

binary=${1:?Pass the release executable path}
output=${2:?Pass the output .deb path}
version=${3:-}

if [ -z "$version" ]; then
    script_dir="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
    if [ -f "$script_dir/../Cargo.toml" ]; then
        version="$(grep -m1 '^version' "$script_dir/../Cargo.toml" | sed -E 's/^version[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/')"
    else
        version="0.4.0"
    fi
fi

stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
mkdir -p "$stage/DEBIAN" "$stage/usr/bin" "$stage/usr/share/applications" "$stage/usr/share/icons/hicolor/scalable/apps"
install -m 755 "$binary" "$stage/usr/bin/logic-sketch"

cat > "$stage/DEBIAN/control" <<CONTROL
Package: logic-sketch
Version: ${version}
Architecture: amd64
Maintainer: Logic Sketch local build <local@localhost>
Depends: libc6 (>= 2.39), libgtk-3-0t64, libgl1, libegl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libwayland-client0
Section: graphics
Priority: optional
Description: Ultra-fast native Rust Excalidraw workspace with multi-tabs and Projects sidebar
CONTROL

cat > "$stage/usr/share/applications/logic-sketch.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Logic Sketch
Exec=logic-sketch %F
Icon=logic-sketch
Categories=Graphics;VectorGraphics;
Terminal=false
DESKTOP

cat > "$stage/usr/share/icons/hicolor/scalable/apps/logic-sketch.svg" <<'ICON'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="#232329"/><path d="m12 24 20-12 20 12-20 12z M12 35l20 12 20-12" fill="none" stroke="#e0dfff" stroke-linecap="round" stroke-linejoin="round" stroke-width="4"/></svg>
ICON

dpkg-deb --root-owner-group --build "$stage" "$output"
