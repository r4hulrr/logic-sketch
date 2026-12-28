#!/bin/sh
# Installs Logic Sketch for the current user only (no sudo): binary in ~/.local/bin, plus the
# application-menu entry, icon and .excalidraw file association. Run with --uninstall to remove.
set -eu

here="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
bin="$HOME/.local/bin/logic-sketch"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
desktop="$share/applications/logic-sketch.desktop"
mime="$share/mime/packages/logic-sketch.xml"
icon="$share/icons/hicolor/scalable/apps/logic-sketch.svg"

if [ "${1:-}" = "--uninstall" ]; then
    rm -f -- "$bin" "$desktop" "$mime" "$icon"
else
    binary="${1:-$here/../target/release/logic-sketch}"
    if [ ! -f "$binary" ]; then
        echo "No executable at $binary. Run 'cargo build --release' first, or pass its path." >&2
        exit 1
    fi
    install -Dm 755 "$binary" "$bin"
    install -Dm 644 "$here/logic-sketch.xml" "$mime"
    install -Dm 644 "$here/logic-sketch.svg" "$icon"
    mkdir -p "$(dirname -- "$desktop")"
    # An absolute path works even when ~/.local/bin is not on the desktop session's PATH.
    sed "s|^Exec=.*|Exec=\"$bin\" %F|" "$here/logic-sketch.desktop" > "$desktop"
fi

# Desktops notice a changed icon by the theme folder's timestamp.
[ -d "$share/icons/hicolor" ] && touch "$share/icons/hicolor"

if command -v update-mime-database >/dev/null; then
    mkdir -p "$share/mime"
    update-mime-database "$share/mime" || true
fi
if command -v update-desktop-database >/dev/null; then
    update-desktop-database "$share/applications" 2>/dev/null || true
fi
[ "${1:-}" = "--uninstall" ] && echo "Removed." || echo "Installed $bin"
