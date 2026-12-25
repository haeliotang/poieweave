#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Reproduce Round 44: round44.sh RESULTS_DIR. Traces go to a temporary
# directory (under 1 GB each, deleted as each part is verified).
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=$1
mkdir -p "$out"
traces=$(mktemp -d)
trap 'rm -rf "$traces"' EXIT
target=${CARGO_TARGET_DIR:-target/evolution}
CARGO_TARGET_DIR=$target cargo build --release --locked --offline -q --manifest-path crates/poie-evolution/Cargo.toml
run=$target/release/poie-evolution
verify() { python3 audit/iccr3/reference/verify_batch.py "$1" "$traces/$2" > "$out/verify-$2.json" || true; rm -rf "${traces:?}/$2"; }
metabolism() {
  "$run" metabolism "$1" 1 32 1000 150 "$traces/$1" > "$out/$1.json"
  verify runs "$1"
}
# Two lanes keep the cores busy without exhausting memory or disk.
{
  metabolism lean
  metabolism kit
} &
lane=$!
metabolism kit-and-spares
"$run" generations 10 1400 "$traces/generations" > "$out/generations.json"
verify runs generations
"$run" fuzz 1 1000 150 "$traces/fuzz" > "$out/fuzz.json"
verify fuzz fuzz
wait "$lane"
python3 audit/iccr3/reference/score.py "$out" > "$out/score.json"
