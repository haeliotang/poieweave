#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Reproduce Round 48: round48.sh RESULTS_DIR. Traces are verified
# and deleted a few seeds at a time; progress goes to RESULTS_DIR.progress.
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=$1
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
target=${CARGO_TARGET_DIR:-target/evolution}
CARGO_TARGET_DIR=$target cargo build --release --locked --offline -q --manifest-path crates/poie-evolution/Cargo.toml
run=$target/release/poie-evolution
ref=audit/iccr3/reference
: > "$out.progress"
# name organisations sites endowment shocks seeds cycles batch
campaign() {
  mkdir -p "$work/$1"
  for ((first = 1; first <= $6; first += $8)); do
    "$run" federate "$2" "$3" "$4" "$5" "$first" "$8" "$7" "$work/traces" > "$work/$1/$(printf %02d "$first").json"
    python3 $ref/verify_batch.py runs "$work/traces" > "$work/verify-$1-$first.json" || true
    if [[ $1 == two || $1 == four ]]; then
      python3 $ref/closure.py "$work/traces" > "$work/closure-$1-$first.json"
      [[ $1-$first != four-1 ]] || python3 $ref/closure.py controls "$work/traces/specialist-4-uneven-none-1/spec.json" > "$out/closure-controls.json"
    fi
    rm -rf "$work/traces"
    echo "$(date +%T) $1 seeds $first-$((first + $8 - 1)) $(jq -c '[.verdict, .checked, .entries]' "$work/verify-$1-$first.json")" >> "$out.progress"
  done
  jq -s 'add' "$work/$1"/*.json > "$out/$1.json"
}
campaign two autarky,open,specialist,isolated 2 uneven none 32 200 16
campaign four autarky,open,specialist,isolated 4 uneven none 32 200 8
campaign four-even autarky,open,specialist 4 even none 32 200 8
campaign eight open,specialist,concentrated 8 uneven none,hub,other,roads 32 200 4
campaign eight-autarky autarky 8 uneven none,hub 32 200 16
campaign sixteen autarky,open,specialist 16 uneven none 8 100 4
campaign thirty-two autarky,open,specialist 32 uneven none 8 100 2
jq -s '{checked: (map(.checked) | add), divergent: (map(.divergent) | add), entries: (map(.entries) | add)}' "$work"/verify-*.json > "$out/verify.json"
jq -s 'add | with_entries(select(.key | test("^(specialist|isolated)-")))' "$work"/closure-*.json > "$out/closure.json"
python3 $ref/score48.py "$out" > "$out/score.json"
