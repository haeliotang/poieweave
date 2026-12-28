#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Reproduce Round 54 (sustained operation and its critical conditions):
# round54.sh RESULTS_DIR.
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
K=12
LIMIT=6000000
# ROUND54_GRID=dev runs the pipeline on the worlds used to build the method.
"$run" sustain worlds "${ROUND54_GRID:-grid}" "$work/grid" > /dev/null
"$run" sustain worlds cases "$work/cases" > /dev/null
# `deep` and the smaller k for `hoard` are not for the search.
mkdir "$work/aside" "$work/k8"
mv "$work/cases/deep" "$work/aside/deep"
cp -R "$work/cases/hoard" "$work/k8/hoard"
"$run" sustain analyse "$work/k8" 8 $LIMIT > /dev/null
python3 $ref/sustain_ref.py analyse "$work/k8" 8 > "$out/verify-k8.json" || true
for set in grid cases; do
  "$run" sustain analyse "$work/$set" $K $LIMIT > /dev/null
  python3 $ref/sustain_ref.py analyse "$work/$set" $K > "$out/verify-$set.json" || true
  "$run" sustain lemmas "$work/$set" $K $LIMIT > "$out/lemmas-$set.json"
  python3 $ref/closure.py "$work/$set" serve | jq -c 'map_values(.served_jointly)' > "$out/closure-$set.json"
  jq -n '[inputs | {key: (input_filename | split("/")[-2]), value: .}] | from_entries' "$work/$set"/*/analysis.json > "$out/$set.json"
done
jq '{hoard: .}' "$work/k8/hoard/analysis.json" > "$out/k8.json"
python3 $ref/closure.py "$work/aside" serve | jq -c 'map_values(.served_jointly)' > "$out/closure-aside.json"
python3 $ref/score54.py "$out" "$work" "$run" > "$out/score.json"
