#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Reproduce Round 52 (technology in the process plant): round52.sh RESULTS_DIR.
# Traces are verified and deleted eight seeds at a time.
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=$1
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
target=${CARGO_TARGET_DIR:-target/evolution}
CARGO_TARGET_DIR=$target cargo build --release --locked --offline -q --manifest-path crates/poie-evolution/Cargo.toml
run=$target/release/poie-evolution
for env in crowded roomy; do
  for first in 1 9 17 25; do
    "$run" plant-evolve $env $first 8 600 "$work/traces" > "$work/$env-$first.json"
    python3 audit/iccr3/reference/verify_batch.py runs "$work/traces" > "$work/verify-$env-$first.json" || true
    rm -rf "$work/traces"
  done
  jq -s 'add' "$work/$env"-{1,9,17,25}.json > "$out/$env.json"
  jq -s '{checked: (map(.checked) | add), divergent: (map(.divergent) | add), entries: (map(.entries) | add)}' \
    "$work/verify-$env"-*.json > "$out/verify-$env.json"
done
python3 audit/iccr3/reference/score52.py "$out" > "$out/score.json"
