#!/bin/sh
set -eu

ROOT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
cd "$ROOT_DIR"

if [ -d "$HOME/.cargo/bin" ]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi

VERSION="$(grep -m1 '^version' Cargo.toml | sed -E 's/^version[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/')"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT_DIR/target}"

cargo test --locked --release --target-dir "$TARGET_DIR"
cargo build --locked --release --target-dir "$TARGET_DIR"

mkdir -p "$ROOT_DIR/dist"
OUT_DEB="$ROOT_DIR/dist/logic-sketch_${VERSION}_amd64.deb"
sh "$ROOT_DIR/packaging/deb.sh" "$TARGET_DIR/release/logic-sketch" "$OUT_DEB" "$VERSION"
ls -lh "$OUT_DEB"
