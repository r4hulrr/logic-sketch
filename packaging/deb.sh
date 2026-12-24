#!/bin/sh
set -eu

binary=${1:?Pass the release executable path}
output=${2:?Pass the output .deb path}
version=${3:-}

script_dir="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
if [ -z "$version" ]; then
    if [ -f "$script_dir/../Cargo.toml" ]; then
        version="$(grep -m1 '^version' "$script_dir/../Cargo.toml" | sed -E 's/^version[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/')"
    else
        version="0.4.0"
    fi
fi

stage=$(mktemp -d)
chmod 755 "$stage"
trap 'rm -rf -- "$stage"' EXIT
share="$stage/usr/share"
mkdir -p "$stage/DEBIAN"
install -Dm 755 "$binary" "$stage/usr/bin/logic-sketch"
install -Dm 644 "$script_dir/logic-sketch.desktop" "$share/applications/logic-sketch.desktop"
install -Dm 644 "$script_dir/logic-sketch.xml" "$share/mime/packages/logic-sketch.xml"
install -Dm 644 "$script_dir/logic-sketch.svg" "$share/icons/hicolor/scalable/apps/logic-sketch.svg"

cat > "$stage/DEBIAN/control" <<CONTROL
Package: logic-sketch
Version: ${version}
Architecture: amd64
Maintainer: Logic Sketch local build <local@localhost>
Depends: libc6 (>= 2.39), libgtk-3-0t64 | libgtk-3-0, libgl1, libegl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libwayland-client0
Section: graphics
Priority: optional
Description: Ultra-fast native Rust Excalidraw workspace with multi-tabs and Projects sidebar
CONTROL

dpkg-deb --root-owner-group --build "$stage" "$output"
