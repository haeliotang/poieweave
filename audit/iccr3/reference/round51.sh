#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Reproduce Round 51 (the process plant): round51.sh RESULTS_DIR.
# Traces go to a temporary directory and are deleted as each part is verified.
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=$1
mkdir -p "$out"
traces=$(mktemp -d)
trap 'rm -rf "$traces"' EXIT
target=${CARGO_TARGET_DIR:-target/evolution}
CARGO_TARGET_DIR=$target cargo build --release --locked --offline -q --manifest-path crates/poie-evolution/Cargo.toml
run=$target/release/poie-evolution
verify() { python3 audit/iccr3/reference/verify_batch.py runs "$traces/$1" > "$out/verify-$1.json" || true; rm -rf "${traces:?}/$1"; }
metabolism() {
  "$run" plant-metabolism "$1" 1 32 1000 150 "$traces/$1" > "$out/$1.json"
  verify "$1"
}
# Two lanes keep the cores busy without exhausting memory or disk.
{
  metabolism lean
  metabolism kit
} &
lane=$!
metabolism kit-and-spares
metabolism fuel-reserve
"$run" plant-generations 10 4200 "$traces/generations" > "$out/generations.json"
verify generations
wait "$lane"
python3 audit/iccr3/reference/score51.py "$out" > "$out/score.json"
