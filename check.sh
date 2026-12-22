#!/bin/sh
# Every check of this project.
set -e
cd "$(dirname "$0")"
cargo fmt --check -p ok_tekken_pak_builder -p tekken_pak -p tekken_sim
cargo clippy --workspace --all-targets --release -- -D warnings
sh build_logic.sh --check
cargo test --workspace --release
