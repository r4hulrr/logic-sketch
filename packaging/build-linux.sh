#!/bin/sh
set -eu
export PATH="$HOME/.cargo/bin:$PATH"
cd "/mnt/c/Users/Admin/Documents/Projects/Logic Sketch"
cargo test --locked --release --target-dir /tmp/ls-linux
cargo build --locked --release --target-dir /tmp/ls-linux
mkdir -p dist
sh packaging/deb.sh /tmp/ls-linux/release/logic-sketch dist/logic-sketch_0.4.0_amd64.deb
ls -lh dist/logic-sketch_0.4.0_amd64.deb
