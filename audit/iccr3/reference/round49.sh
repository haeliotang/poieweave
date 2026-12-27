#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Reproduce Round 49: round49.sh RESULTS_DIR.
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=$1
mkdir -p "$out"
traces=$(mktemp -d)
trap 'rm -rf "$traces"' EXIT
export POIE_REFERENCE=limits_ref.py
target=${CARGO_TARGET_DIR:-target/evolution}
CARGO_TARGET_DIR=$target cargo build --release --locked --offline -q --manifest-path crates/poie-evolution/Cargo.toml
run=$target/release/poie-evolution
ref=audit/iccr3/reference
"$run" limited-fuzz 1 1000 150 "$traces/networks" > "$out/networks.json"
"$run" crashes 2001 200 150 "$traces/crashes" limited-fuzz > "$out/crashes.json" &
crashes=$!
python3 $ref/verify_batch.py fuzz "$traces/networks" > "$out/verify-networks.json" || true
python3 $ref/mutate.py run "$traces/networks" > "$out/mutants.json"
wait "$crashes"
python3 $ref/score49.py "$out" > "$out/score.json"
