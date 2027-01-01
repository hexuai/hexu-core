#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
out=$(mktemp -d)
trap 'rm -f "$out"/tp1.bin "$out"/tp3.bin "$out"/tp1-c2s.bin "$out"/tp3-c2s.bin; rmdir "$out"' EXIT
bun scripts/tp-wire-fixture.ts write "$out"
cmp "$out/tp1.bin" testdata/tp1.bin
cmp "$out/tp3.bin" testdata/tp3.bin
TP1_C2S_OUT="$out/tp1-c2s.bin" TP3_C2S_OUT="$out/tp3-c2s.bin" \
    cargo test --locked --features paseo --lib turbopaseo::tests
bun scripts/tp-wire-fixture.ts read "$out"
