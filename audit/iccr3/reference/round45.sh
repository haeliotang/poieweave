#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Reproduce Round 45: round45.sh RESULTS_DIR.
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=$1
mkdir -p "$out"
traces=$(mktemp -d)
trap 'rm -rf "$traces"' EXIT
target=${CARGO_TARGET_DIR:-target/evolution}
CARGO_TARGET_DIR=$target cargo build --release --locked --offline -q --manifest-path crates/poie-evolution/Cargo.toml
run=$target/release/poie-evolution
ref=audit/iccr3/reference
"$run" deep-fuzz 1 1000 150 "$traces/networks" > "$out/networks.json"
"$run" deep-fuzz 2001 200 150 "$traces/certificates" > /dev/null
"$run" causality 1 12 4 "$traces/causality" > "$out/causality.json"
python3 $ref/verify_batch.py fuzz "$traces/networks" > "$out/verify-networks.json" || true
python3 $ref/verify_batch.py runs "$traces/causality" > "$out/verify-causality.json" || true
"$run" crashes 2001 200 150 "$traces/crashes" > "$out/crashes.json" &
crashes=$!
python3 $ref/tamper.py "$traces/certificates" "$run" > "$out/tamper.json"
wait "$crashes"
python3 $ref/mutate.py run "$traces/networks" > "$out/mutants.json"
python3 $ref/reduce.py "$traces/networks" "$out/mutants.json" "$run" "$out/reduced.jsonl" > "$out/reduction.json"
python3 $ref/score45.py "$out" > "$out/score.json"
