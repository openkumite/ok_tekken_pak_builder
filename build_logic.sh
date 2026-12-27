#!/bin/sh
# Build the game's logic into logic/ (not in git), which the builder puts in the pak. The builder's first build runs it
# (build.rs); run it again after a change of the logic.
set -e
cd "$(dirname "$0")"
game=tekken
rustup target add wasm32-wasip1 >/dev/null 2>&1 || true
# (no path of this computer in what is published; the vector instructions, which every WebAssembly engine has: a step
# takes a third less time. The flags are apart by a 0x1f)
CARGO_ENCODED_RUSTFLAGS="$(printf -- '--remap-path-prefix=%s=~\037-Ctarget-feature=+simd128' "$HOME")" cargo build --locked --profile dist --target wasm32-wasip1 -p "${game}_pak"
built="${CARGO_TARGET_DIR:-target}/wasm32-wasip1/dist/${game}_pak.wasm"
mkdir -p logic
# (the same logic is not written again: the builder would be built again)
cmp -s "$built" "logic/$game.wasm" || cp "$built" "logic/$game.wasm"
