#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Reproduce Round 56 (what sustains the machine shop and the process plant,
# and what no schedule can sustain): round56.sh RESULTS_DIR.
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
# ROUND56_DRY=1 runs the pipeline on the points used to build the method.
seen=${ROUND56_DRY:+-seen}
"$run" sustain worlds "shop$seen" "$work/shop" > /dev/null
"$run" sustain worlds "plant$seen" "$work/plant" > /dev/null
for set in lean grid cases drift; do
  "$run" sustain worlds $set "$work/$set" > /dev/null
done
if [ -n "$seen" ]; then find "$work/lean" -mindepth 1 -maxdepth 1 ! -name l08-e2 ! -name l14-e5 ! -name l03-e8 -exec rm -r {} +; fi
# The small family, exactly: every schedule of every world.
"$run" sustain analyse "$work/lean" 12 6000000 > /dev/null
python3 $ref/sustain_ref.py analyse "$work/lean" 12 > "$out/verify-lean.json" || true
jq -n '[inputs | {key: (input_filename | split("/")[-2]), value: .}] | from_entries' "$work/lean"/*/analysis.json > "$out/lean.json"
# Random play against the constraints, whole and with a term left out.
"$run" sustain rate-rough ${ROUND56_DRY:+9}910000 2000 1000 whole > "$out/rough-whole.json" &
"$run" sustain rate-rough ${ROUND56_DRY:+9}910000 2000 1000 careless > "$out/rough-careless.json"
wait
python3 $ref/score56.py "$out" "$work" "$run" audit/iccr3/round54/results > "$out/score.json"
